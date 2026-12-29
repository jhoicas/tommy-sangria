use axum::{
    Extension,
    extract::{Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use maud::{Html, html};

use super::{Fields, Flash, Problems, Screen, csrf, number, save_button, saved, screen, tick};
use crate::{
    auth::{self, Session},
    db,
    error::AppError,
    format::{cop, iso, long_date, parse_cop, parse_iso, slug, today_bogota},
    state::AppState,
};

const DAYS: [&str; 7] = ["Lunes", "Martes", "Miércoles", "Jueves", "Viernes", "Sábado", "Domingo"];

struct Row {
    id: Option<i64>,
    name: String,
    /// Domicilio en pesos para las ciudades; cupo para las franjas.
    value: String,
    /// Solo ciudades: texto de su página de entregas.
    intro: String,
    active: bool,
}

struct Model {
    zones: Vec<Row>,
    slots: Vec<Row>,
    lead: i64,
    horizon: i64,
    closed: Vec<bool>,
}

fn blank() -> Row {
    Row { id: None, name: String::new(), value: String::new(), intro: String::new(), active: true }
}

async fn load(app: &AppState) -> Result<Model, AppError> {
    let zones = sqlx::query!(r#"SELECT id, name, fee_cop, intro, active AS "active: bool" FROM zones ORDER BY position, id"#).fetch_all(&app.db).await?;
    let slots = sqlx::query!(r#"SELECT id, label, capacity, active AS "active: bool" FROM time_slots ORDER BY position, id"#).fetch_all(&app.db).await?;
    let settings = db::settings(&app.db).await?;
    let closed: Vec<&str> = settings.get("closed_weekdays").split(',').collect();
    Ok(Model {
        zones: zones
            .into_iter()
            .map(|z| Row { id: Some(z.id), name: z.name, value: z.fee_cop.map(|f| cop(f).replace('$', "")).unwrap_or_default(), intro: z.intro, active: z.active })
            .chain([blank()])
            .collect(),
        slots: slots
            .into_iter()
            .map(|s| Row { id: Some(s.id), name: s.label, value: s.capacity.to_string(), intro: String::new(), active: s.active })
            .chain([blank()])
            .collect(),
        lead: settings.int("lead_days", 2),
        horizon: settings.int("horizon_days", 60),
        closed: (1..=7).map(|d| closed.contains(&d.to_string().as_str())).collect(),
    })
}

fn rows(prefix: &str, list: &[Row], name: &str, value: &str) -> Html {
    html! {
        @for (i, r) in list.iter().enumerate() {
            div.variant {
                input type="hidden" name={ (prefix) (i) "_id" } value=[r.id];
                div.field { label for={ (prefix) (i) "_nombre" } { @if r.id.is_none() { "Agregar: " } (name) } input id={ (prefix) (i) "_nombre" } name={ (prefix) (i) "_nombre" } type="text" maxlength="60" value=(r.name); }
                div.field.short { label for={ (prefix) (i) "_valor" } { (value) } input id={ (prefix) (i) "_valor" } name={ (prefix) (i) "_valor" } type="text" inputmode="numeric" maxlength="12" value=(r.value); }
                (tick("Activa", &format!("{prefix}{i}_activa"), r.active))
                @if prefix == "z" {
                    div.field.whole {
                        label for={ "z" (i) "_texto" } { "Texto de la página de entregas (opcional)" }
                        textarea id={ "z" (i) "_texto" } name={ "z" (i) "_texto" } rows="2" maxlength="600" { (r.intro) }
                    }
                }
            }
        }
    }
}

async fn view(app: &AppState, s: &Session, m: &Model, flash: Option<u8>, problems: &[String]) -> Result<Html, AppError> {
    let today = iso(today_bogota());
    let blocked = sqlx::query!("SELECT date, reason FROM blocked_dates WHERE date >= ? ORDER BY date", today).fetch_all(&app.db).await?;
    Ok(screen(s, Screen { title: "Entregas", section: "/admin/entregas", flash, problems }, html! {
        form.sheet method="post" action="/admin/entregas" {
            (csrf(s))
            fieldset {
                legend { "Ciudades y domicilio" }
                p.hint { "Si dejas el domicilio vacío, el cliente verá que se confirma por WhatsApp. Escribe 0 si es gratis. Cada ciudad activa tiene su propia página para buscadores: cuenta allí algo útil y propio, como barrios que cubres o puntos de encuentro." }
                (rows("z", &m.zones, "Ciudad", "Domicilio"))
            }
            fieldset {
                legend { "Franjas" }
                p.hint { "El cupo es cuántos pedidos recibes por día en esa franja." }
                (rows("f", &m.slots, "Franja", "Cupo"))
            }
            fieldset {
                legend { "Anticipación" }
                div.two {
                    (number("Días mínimos antes de la entrega", "anticipacion", m.lead, 0, 60))
                    (number("Hasta cuántos días adelante", "horizonte", m.horizon, 1, 365))
                }
            }
            fieldset {
                legend { "Días sin entrega cada semana" }
                div.ticks { @for (i, d) in DAYS.iter().enumerate() { (tick(d, &format!("cerrado{}", i + 1), m.closed.get(i) == Some(&true))) } }
            }
            (save_button())
        }
        section.sheet {
            h2 { "Fechas bloqueadas" }
            p.hint { "Para festivos, vacaciones o días que ya no puedes atender." }
            ul.log {
                @for b in &blocked {
                    li {
                        span { (parse_iso(&b.date).map(long_date).unwrap_or_default()) @if !b.reason.is_empty() { small { (b.reason) } } }
                        form method="post" action="/admin/entregas/desbloquear" { (csrf(s)) input type="hidden" name="fecha" value=(b.date); button.link type="submit" aria-label={ "Desbloquear " (b.date) } { "Desbloquear" } }
                    }
                }
            }
            form method="post" action="/admin/entregas/bloquear" {
                (csrf(s))
                div.two {
                    div.field { label for="fecha" { "Fecha" } input id="fecha" name="fecha" type="date" min=(today) required; }
                    div.field { label for="motivo" { "Motivo (solo lo ves tú)" } input id="motivo" name="motivo" type="text" maxlength="80"; }
                }
                p.actions { button.btn type="submit" { "Bloquear fecha" } }
            }
        }
    }))
}

pub async fn page(State(app): State<AppState>, Extension(s): Extension<Session>, Query(q): Query<Flash>) -> Result<Html, AppError> {
    view(&app, &s, &load(&app).await?, q.ok, &[]).await
}

fn read_rows(f: &Fields, prefix: &str, what: &str, bad: &mut Problems) -> Vec<Row> {
    let mut out = Vec::new();
    for i in 0..30 {
        let key = |k: &str| format!("{prefix}{i}_{k}");
        let id: Option<i64> = f.get(&key("id")).parse().ok();
        if id.is_none() && f.get(&key("nombre")).trim().is_empty() {
            continue;
        }
        let name = f.line(&key("nombre"), what, 1, 60, bad);
        let intro = f.text(&key("texto"), "Texto de la ciudad", 0, 600, bad);
        out.push(Row { id, name, value: f.get(&key("valor")).trim().to_owned(), intro, active: f.on(&key("activa")) });
    }
    if !out.iter().any(|r| r.active) {
        bad.push(format!("Deja al menos una opción activa en «{what}»."));
    }
    out
}

pub async fn save(State(app): State<AppState>, f: Fields) -> Result<Response, AppError> {
    let mut bad = Vec::new();
    let mut m = Model {
        zones: read_rows(&f, "z", "Ciudad", &mut bad),
        slots: read_rows(&f, "f", "Franja", &mut bad),
        lead: f.int("anticipacion", "Días mínimos", 0, 60, &mut bad),
        horizon: f.int("horizonte", "Hasta cuántos días", 1, 365, &mut bad),
        closed: (1..=7).map(|d| f.on(&format!("cerrado{d}"))).collect(),
    };
    let mut fees = Vec::new();
    for z in &m.zones {
        let fee = if z.value.is_empty() { None } else { parse_cop(&z.value) };
        if fee.is_none() && !z.value.is_empty() {
            bad.push(format!("Revisa el domicilio de {}. Escríbelo en pesos o déjalo vacío.", z.name));
        }
        if m.zones.iter().filter(|o| slug(&o.name) == slug(&z.name)).count() > 1 {
            bad.push(format!("La ciudad {} está repetida.", z.name));
        }
        fees.push(fee);
    }
    let mut caps = Vec::new();
    for s in &m.slots {
        let cap: Option<i64> = s.value.parse().ok().filter(|c| (0..=500).contains(c));
        if cap.is_none() {
            bad.push(format!("El cupo de «{}» debe ser un número de 0 a 500.", s.name));
        }
        caps.push(cap.unwrap_or(0));
    }
    if m.horizon <= m.lead {
        bad.push("El plazo máximo debe ser mayor que los días mínimos.".into());
    }
    if m.closed.iter().all(|c| *c) {
        bad.push("Deja al menos un día de la semana con entregas.".into());
    }
    if !bad.is_empty() {
        bad.dedup();
        m.zones.push(blank());
        m.slots.push(blank());
        return Ok((StatusCode::UNPROCESSABLE_ENTITY, view(&app, &f.session, &m, None, &bad).await?).into_response());
    }
    let mut tx = app.db.begin_with("BEGIN IMMEDIATE").await?;
    for (i, (z, fee)) in m.zones.iter().zip(&fees).enumerate() {
        let pos = i64::try_from(i).unwrap_or(0);
        match z.id {
            Some(id) => sqlx::query!("UPDATE zones SET name = ?, fee_cop = ?, intro = ?, active = ? WHERE id = ?", z.name, fee, z.intro, z.active, id).execute(&mut *tx).await?,
            None => sqlx::query!("INSERT INTO zones (name, fee_cop, intro, active, position) VALUES (?, ?, ?, ?, ?)", z.name, fee, z.intro, z.active, pos).execute(&mut *tx).await?,
        };
    }
    for (i, (s, cap)) in m.slots.iter().zip(&caps).enumerate() {
        let pos = i64::try_from(i).unwrap_or(0) + 1;
        match s.id {
            Some(id) => sqlx::query!("UPDATE time_slots SET label = ?, capacity = ?, active = ? WHERE id = ?", s.name, cap, s.active, id).execute(&mut *tx).await?,
            None => sqlx::query!("INSERT INTO time_slots (label, capacity, active, position) VALUES (?, ?, ?, ?)", s.name, cap, s.active, pos).execute(&mut *tx).await?,
        };
    }
    let closed: Vec<String> = m.closed.iter().enumerate().filter(|(_, c)| **c).map(|(i, _)| (i + 1).to_string()).collect();
    for (k, v) in [("lead_days", m.lead.to_string()), ("horizon_days", m.horizon.to_string()), ("closed_weekdays", closed.join(","))] {
        sqlx::query!("UPDATE settings SET value = ? WHERE key = ?", v, k).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    auth::audit(&app.db, &f.session.username, "Cambió ciudades, franjas o anticipación").await?;
    Ok(saved("/admin/entregas"))
}

pub async fn block(State(app): State<AppState>, f: Fields) -> Result<Response, AppError> {
    let mut bad = Vec::new();
    let reason = f.line("motivo", "Motivo", 0, 80, &mut bad);
    let Some(date) = parse_iso(f.get("fecha")).filter(|_| bad.is_empty()) else {
        bad.push("Elige una fecha válida para bloquear.".into());
        return Ok((StatusCode::UNPROCESSABLE_ENTITY, view(&app, &f.session, &load(&app).await?, None, &bad).await?).into_response());
    };
    let date = iso(date);
    sqlx::query!("INSERT INTO blocked_dates (date, reason) VALUES (?, ?) ON CONFLICT (date) DO UPDATE SET reason = excluded.reason", date, reason)
        .execute(&app.db)
        .await?;
    auth::audit(&app.db, &f.session.username, &format!("Bloqueó el {date}")).await?;
    Ok(saved("/admin/entregas"))
}

pub async fn unblock(State(app): State<AppState>, f: Fields) -> Result<Response, AppError> {
    let date = f.get("fecha");
    sqlx::query!("DELETE FROM blocked_dates WHERE date = ?", date).execute(&app.db).await?;
    auth::audit(&app.db, &f.session.username, "Desbloqueó una fecha").await?;
    Ok(saved("/admin/entregas"))
}
