use axum::{
    Extension, Form,
    extract::{Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Redirect, Response},
};
use maud::{Html, html};

use super::{Fields, Flash, Screen, csrf, save_button, screen, shell};
use crate::{
    art,
    auth::{self, MIN_PASSWORD, Session},
    error::AppError,
    format::local_time,
    security::{self, ClientIp, Csrf},
    state::AppState,
};

fn login_form(token: &str, message: &str) -> Html {
    shell("Entrar", html! {
        main.login id="contenido" {
            (art::mark())
            h1 { "Panel de Tommy Sangría" }
            @if !message.is_empty() { p.error role="alert" { (message) } }
            form method="post" action="/admin/entrar" {
                input type="hidden" name="csrf" value=(token);
                div.field { label for="usuario" { "Usuario" } input id="usuario" name="usuario" type="text" autocomplete="username" autocapitalize="none" spellcheck="false" maxlength="40" required; }
                div.field { label for="clave" { "Contraseña" } input id="clave" name="clave" type="password" autocomplete="current-password" maxlength="128" required; }
                button.btn.btn-wide type="submit" { "Entrar" }
            }
        }
    })
}

fn login_response(app: &AppState, headers: &HeaderMap, status: StatusCode, message: &str) -> Result<Response, AppError> {
    let token = Csrf::issue(app, headers)?;
    let mut res = (status, login_form(&token.token, message)).into_response();
    if let Some(c) = token.set_cookie {
        res.headers_mut().insert(header::SET_COOKIE, c);
    }
    Ok(res)
}

pub async fn login_page(State(app): State<AppState>, headers: HeaderMap) -> Result<Response, AppError> {
    if auth::current(&app, &headers).await?.is_some() {
        return Ok(Redirect::to("/admin").into_response());
    }
    login_response(&app, &headers, StatusCode::OK, "")
}

pub async fn login(
    State(app): State<AppState>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Form(pairs): Form<Vec<(String, String)>>,
) -> Result<Response, AppError> {
    let get = |k: &str| pairs.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str()).unwrap_or_default();
    Csrf::verify(&app, &headers, get("csrf"))?;
    let user: String = auth::normalize_username(get("usuario")).chars().take(40).collect();
    if security::check_limit(&app.limits.login, ip).is_err()
        || security::check_limit(&app.limits.account, user.clone()).is_err()
    {
        return login_response(&app, &headers, StatusCode::TOO_MANY_REQUESTS, "Demasiados intentos. Espera un minuto y vuelve a probar.");
    }
    match auth::login(&app, &headers, &user, get("clave")).await? {
        Some(cookie) => {
            let mut res = Redirect::to("/admin").into_response();
            res.headers_mut().insert(header::SET_COOKIE, cookie);
            Ok(res)
        }
        None => {
            tracing::warn!(%ip, "intento de acceso fallido");
            login_response(&app, &headers, StatusCode::UNAUTHORIZED, "El usuario o la contraseña no coinciden.")
        }
    }
}

pub async fn logout(State(app): State<AppState>, f: Fields) -> Result<Response, AppError> {
    auth::end(&app, &f.session).await?;
    let mut res = Redirect::to("/admin/entrar").into_response();
    res.headers_mut().insert(header::SET_COOKIE, auth::session_cookie(&app, "", 0)?);
    Ok(res)
}

async fn view(app: &AppState, s: &Session, flash: Option<u8>, problems: &[String]) -> Result<Html, AppError> {
    let log = sqlx::query!("SELECT username, action, created_at FROM audit_log ORDER BY id DESC LIMIT 40")
        .fetch_all(&app.db)
        .await?;
    Ok(screen(s, Screen { title: "Mi cuenta", section: "/admin/cuenta", flash, problems }, html! {
        form.sheet method="post" action="/admin/cuenta" {
            (csrf(s))
            h2 { "Cambiar contraseña" }
            p.hint { "Usa al menos " (MIN_PASSWORD) " caracteres. Al cambiarla se cierran las demás sesiones." }
            input type="text" name="usuario" value=(s.username) autocomplete="username" hidden;
            @for (id, label, auto) in [("actual", "Contraseña actual", "current-password"), ("nueva", "Contraseña nueva", "new-password"), ("repetida", "Repite la nueva", "new-password")] {
                div.field { label for=(id) { (label) } input id=(id) name=(id) type="password" autocomplete=(auto) maxlength="128" required; }
            }
            (save_button())
        }
        section.sheet {
            h2 { "Actividad reciente" }
            ul.log { @for l in &log { li { span { (l.action) } small { (l.username) ", " (local_time(&l.created_at)) } } } }
        }
    }))
}

pub async fn page(State(app): State<AppState>, Extension(s): Extension<Session>, Query(q): Query<Flash>) -> Result<Html, AppError> {
    view(&app, &s, q.ok, &[]).await
}

pub async fn change(State(app): State<AppState>, f: Fields) -> Result<Response, AppError> {
    // Comparte límite con el inicio de sesión: aquí también se puede adivinar la clave actual.
    security::check_limit(&app.limits.account, f.session.username.clone())?;
    let mut bad = Vec::new();
    if let Err(m) = auth::check_new_password(f.get("nueva")) {
        bad.push(m);
    }
    if f.get("nueva") != f.get("repetida") {
        bad.push("Las dos contraseñas nuevas no coinciden.".into());
    }
    if bad.is_empty() {
        if let Some(cookie) = auth::change_password(&app, &f.session, f.get("actual"), f.get("nueva")).await? {
            let mut res = super::saved("/admin/cuenta");
            res.headers_mut().insert(header::SET_COOKIE, cookie);
            return Ok(res);
        }
        bad.push("La contraseña actual no es correcta.".into());
    }
    Ok((StatusCode::UNPROCESSABLE_ENTITY, view(&app, &f.session, None, &bad).await?).into_response())
}
