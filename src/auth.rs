//! Administradores y sesiones del panel.

use std::sync::LazyLock;

use argon2::{
    Algorithm, Argon2, Params, PasswordHash, PasswordHasher, PasswordVerifier, Version,
    password_hash::SaltString,
};
use axum::http::{HeaderMap, HeaderValue};
use sha2::{Digest, Sha256};
use sqlx::SqlitePool;

use crate::{
    error::AppError,
    security::{cookie, is_token, random_token},
    state::AppState,
};

const IDLE: i64 = 2 * 3600;
const MAX_AGE: i64 = 12 * 3600;
pub const MIN_PASSWORD: usize = 12;
const MAX_PASSWORD: usize = 128;

pub fn now() -> i64 {
    time::OffsetDateTime::now_utc().unix_timestamp()
}

/// Parámetros recomendados por OWASP para Argon2id: 19 MiB, 2 pasadas, 1 hilo.
fn hasher() -> Result<Argon2<'static>, AppError> {
    let params =
        Params::new(19 * 1024, 2, 1, None).map_err(|e| AppError::Internal(e.to_string()))?;
    Ok(Argon2::new(Algorithm::Argon2id, Version::V0x13, params))
}

pub fn hash_password(password: &str) -> Result<String, AppError> {
    let mut salt = [0u8; 16];
    getrandom::fill(&mut salt).map_err(|e| AppError::Internal(e.to_string()))?;
    let salt = SaltString::encode_b64(&salt).map_err(|e| AppError::Internal(e.to_string()))?;
    hasher()?
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| AppError::Internal(e.to_string()))
}

/// Se compara contra esto cuando el usuario no existe, para que la respuesta tarde lo mismo.
static DECOY: LazyLock<String> =
    LazyLock::new(|| hash_password("ninguna-cuenta-usa-esto").unwrap_or_default());

/// Argon2 ocupa memoria y CPU a propósito: va en un hilo aparte y con turnos limitados.
async fn verify(app: &AppState, hash: Option<String>, password: String) -> Result<bool, AppError> {
    let _turn = app.heavy.acquire().await.map_err(|e| AppError::Internal(e.to_string()))?;
    tokio::task::spawn_blocking(move || {
        let known = hash.is_some();
        let hash = hash.unwrap_or_else(|| DECOY.clone());
        let ok = PasswordHash::new(&hash).is_ok_and(|h| {
            hasher().is_ok_and(|a| a.verify_password(password.as_bytes(), &h).is_ok())
        });
        ok && known
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))
}

pub fn check_new_password(password: &str) -> Result<(), String> {
    let n = password.chars().count();
    if !(MIN_PASSWORD..=MAX_PASSWORD).contains(&n) {
        return Err(format!("La contraseña debe tener entre {MIN_PASSWORD} y {MAX_PASSWORD} caracteres."));
    }
    Ok(())
}

pub fn normalize_username(s: &str) -> String {
    s.trim().to_lowercase()
}

#[derive(Clone, Debug)]
pub struct Session {
    pub admin_id: i64,
    pub username: String,
    pub csrf: String,
    token_hash: String,
}

fn cookie_name(app: &AppState) -> &'static str {
    if app.config.https() { "__Host-sesion" } else { "sesion" }
}

fn token_hash(token: &str) -> String {
    Sha256::digest(token.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

pub fn session_cookie(app: &AppState, token: &str, max_age: i64) -> Result<HeaderValue, AppError> {
    let secure = if app.config.https() { "; Secure" } else { "" };
    HeaderValue::from_str(&format!(
        "{}={token}; Path=/; HttpOnly; SameSite=Strict; Max-Age={max_age}{secure}",
        cookie_name(app)
    ))
    .map_err(|e| AppError::Internal(e.to_string()))
}

async fn start(app: &AppState, admin_id: i64) -> Result<HeaderValue, AppError> {
    let (token, csrf, at) = (random_token()?, random_token()?, now());
    let hash = token_hash(&token);
    let (idle, old) = (at - IDLE, at - MAX_AGE);
    sqlx::query!("DELETE FROM sessions WHERE last_seen < ? OR created_at < ?", idle, old)
        .execute(&app.db)
        .await?;
    sqlx::query!(
        "INSERT INTO sessions (token_hash, admin_id, csrf, created_at, last_seen) VALUES (?, ?, ?, ?, ?)",
        hash, admin_id, csrf, at, at
    )
    .execute(&app.db)
    .await?;
    session_cookie(app, &token, MAX_AGE)
}

/// Devuelve la cookie de una sesión nueva, o `None` si los datos no coinciden.
/// La sesión que traía el navegador se descarta: el identificador siempre rota al entrar.
pub async fn login(
    app: &AppState,
    headers: &HeaderMap,
    username: &str,
    password: &str,
) -> Result<Option<HeaderValue>, AppError> {
    let username = normalize_username(username);
    if password.len() > MAX_PASSWORD * 4 {
        return Ok(None);
    }
    let admin = sqlx::query!("SELECT id, password_hash FROM admins WHERE username = ?", username)
        .fetch_optional(&app.db)
        .await?;
    let (id, hash) = admin.map_or((None, None), |a| (Some(a.id), Some(a.password_hash)));
    let ok = verify(app, hash, password.to_owned()).await?;
    let (true, Some(id)) = (ok, id) else {
        return Ok(None);
    };
    if let Some(old) = current(app, headers).await? {
        end(app, &old).await?;
    }
    audit(&app.db, &username, "Inició sesión").await?;
    Ok(Some(start(app, id).await?))
}

pub async fn current(app: &AppState, headers: &HeaderMap) -> Result<Option<Session>, AppError> {
    let Some(token) = cookie(headers, cookie_name(app)).filter(|t| is_token(t)) else {
        return Ok(None);
    };
    let (hash, at) = (token_hash(&token), now());
    let (idle, old) = (at - IDLE, at - MAX_AGE);
    let row = sqlx::query!(
        "SELECT s.admin_id, s.csrf, s.last_seen, a.username
           FROM sessions s JOIN admins a ON a.id = s.admin_id
          WHERE s.token_hash = ? AND s.last_seen >= ? AND s.created_at >= ?",
        hash, idle, old
    )
    .fetch_optional(&app.db)
    .await?;
    let Some(row) = row else { return Ok(None) };
    if at - row.last_seen > 60 {
        sqlx::query!("UPDATE sessions SET last_seen = ? WHERE token_hash = ?", at, hash)
            .execute(&app.db)
            .await?;
    }
    Ok(Some(Session {
        admin_id: row.admin_id,
        username: row.username,
        csrf: row.csrf,
        token_hash: hash,
    }))
}

pub async fn end(app: &AppState, s: &Session) -> Result<(), AppError> {
    sqlx::query!("DELETE FROM sessions WHERE token_hash = ?", s.token_hash).execute(&app.db).await?;
    Ok(())
}

/// Cambia la clave, cierra todas las sesiones y abre una nueva para quien la cambió.
pub async fn change_password(
    app: &AppState,
    s: &Session,
    old: &str,
    new: &str,
) -> Result<Option<HeaderValue>, AppError> {
    let hash = sqlx::query_scalar!("SELECT password_hash FROM admins WHERE id = ?", s.admin_id)
        .fetch_optional(&app.db)
        .await?;
    if !verify(app, hash, old.to_owned()).await? {
        return Ok(None);
    }
    set_password(&app.db, &s.username, new).await?;
    audit(&app.db, &s.username, "Cambió su contraseña").await?;
    Ok(Some(start(app, s.admin_id).await?))
}

async fn set_password(db: &SqlitePool, username: &str, password: &str) -> Result<bool, AppError> {
    let plain = password.to_owned();
    let hash = tokio::task::spawn_blocking(move || hash_password(&plain))
        .await
        .map_err(|e| AppError::Internal(e.to_string()))??;
    let changed = sqlx::query!("UPDATE admins SET password_hash = ? WHERE username = ?", hash, username)
        .execute(db)
        .await?
        .rows_affected();
    sqlx::query!(
        "DELETE FROM sessions WHERE admin_id IN (SELECT id FROM admins WHERE username = ?)",
        username
    )
    .execute(db)
    .await?;
    Ok(changed == 1)
}

pub async fn audit(db: &SqlitePool, username: &str, action: &str) -> Result<(), AppError> {
    sqlx::query!("INSERT INTO audit_log (username, action) VALUES (?, ?)", username, action)
        .execute(db)
        .await?;
    Ok(())
}

/// Órdenes de consola: `admin crear <usuario>` y `admin clave <usuario>`.
pub async fn cli(db: &SqlitePool, verb: &str, username: &str, password: &str) -> Result<String, String> {
    let fail = |e: AppError| format!("{e:?}");
    let username = normalize_username(username);
    let valid = (3..=40).contains(&username.len())
        && username.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'));
    if !valid {
        return Err("El usuario debe tener de 3 a 40 letras sin tildes, números, punto o guion.".into());
    }
    check_new_password(password)?;
    match verb {
        "crear" => {
            let (hash, at) = (hash_password(password).map_err(fail)?, now());
            let r = sqlx::query!(
                "INSERT INTO admins (username, password_hash, created_at) VALUES (?, ?, ?) ON CONFLICT DO NOTHING",
                username, hash, at
            )
            .execute(db)
            .await
            .map_err(|e| e.to_string())?;
            if r.rows_affected() == 0 {
                return Err(format!("El usuario {username} ya existe. Usa «admin clave {username}»."));
            }
            Ok(format!("Administrador {username} creado."))
        }
        "clave" => match set_password(db, &username, password).await.map_err(fail)? {
            true => Ok(format!("Contraseña de {username} cambiada. Se cerraron sus sesiones.")),
            false => Err(format!("No existe el usuario {username}.")),
        },
        _ => Err("Usa «admin crear <usuario>» o «admin clave <usuario>».".into()),
    }
}
