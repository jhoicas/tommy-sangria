use axum::{
    Extension,
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use maud::{Html, html};
use serde::Deserialize;

use super::{Fields, Flash, Problems, Screen, area, csrf, field, number, save_button, saved, screen, tick};
use crate::{
    auth::{self, Session},
    chat,
    error::AppError,
    state::AppState,
};

#[derive(Default)]
struct Faq {
    id: Option<i64>,
    question: String,
    answer: String,
    keywords: String,
    on_home: bool,
    active: bool,
    position: i64,
}

#[derive(Deserialize)]
pub struct Try {
    ok: Option<u8>,
    probar: Option<String>,
}

pub async fn list(State(app): State<AppState>, Extension(s): Extension<Session>, Query(q): Query<Try>) -> Result<Html, AppError> {
    let rows = sqlx::query!(
        r#"SELECT id, question, active AS "active: bool", on_home AS "on_home: bool" FROM faqs ORDER BY position, id"#
    )
    .fetch_all(&app.db)
    .await?;
    let tried = match q.probar.as_deref().filter(|t| !t.trim().is_empty()) {
        Some(t) => Some((t, chat::reply(&app, t).await?.answer)),
        None => None,
    };
    Ok(screen(&s, Screen { title: "Preguntas y chat", section: "/admin/preguntas", flash: q.ok, problems: &[] }, html! {
        p { "El chat responde solo con estas respuestas y con los productos activos. Si no encuentra una, pasa a la persona a WhatsApp." }
        form.sheet method="get" action="/admin/preguntas" {
            h2 { "Probar el chat" }
            div.field { label for="probar" { "Escribe una pregunta como lo haría un cliente" } input id="probar" name="probar" type="text" maxlength="300" value=[tried.as_ref().map(|t| t.0)]; }
            @if let Some((_, answer)) = &tried {
                p.good role="status" { @if let Some(a) = answer { "Respondería: " (a) } @else { "No sabría responder: ofrecería WhatsApp. Puedes agregar la pregunta o sus palabras clave abajo." } }
            }
            p.actions { button.btn type="submit" { "Probar" } }
        }
        p.actions { a.btn href="/admin/preguntas/nueva" { "Agregar pregunta" } }
        ul.rows {
            @for r in &rows {
                li { a.row href={ "/admin/preguntas/" (r.id) } {
                    span.row-main { strong { (r.question) } }
                    @if !r.active { span.tag.tag-cancelado { "Pausada" } } @else if !r.on_home { span.tag { "Solo chat" } }
                } }
            }
        }
    }))
}

fn form(s: &Session, m: &Faq, flash: Option<u8>, problems: &[String]) -> Html {
    let action = m.id.map_or("/admin/preguntas/nueva".to_owned(), |id| format!("/admin/preguntas/{id}"));
    screen(s, Screen { title: if m.id.is_some() { "Editar pregunta" } else { "Pregunta nueva" }, section: "/admin/preguntas", flash, problems }, html! {
        form.sheet method="post" action=(action) {
            (csrf(s))
            (field("Pregunta", "pregunta", &m.question, 160, true, ""))
            (area("Respuesta", "respuesta", &m.answer, 800, true, "El chat la muestra tal como la escribas."))
            (field("Otras palabras que usan los clientes (opcional)", "claves", &m.keywords, 300, false, "Separadas por espacios. Por ejemplo: envío domicilio despacho"))
            (number("Orden", "orden", m.position, 0, 999))
            (tick("Usar en el chat", "activa", m.active))
            (tick("Mostrar también en la portada", "portada", m.on_home))
            (save_button())
        }
        @if let Some(id) = m.id {
            form method="post" action={ "/admin/preguntas/" (id) "/borrar" } data-confirm="¿Borrar esta pregunta?" { (csrf(s)) button.link type="submit" { "Borrar pregunta" } }
        }
    })
}

pub async fn new(Extension(s): Extension<Session>) -> Html {
    form(&s, &Faq { active: true, on_home: true, position: 50, ..Faq::default() }, None, &[])
}

pub async fn edit(State(app): State<AppState>, Extension(s): Extension<Session>, Path(id): Path<i64>, Query(q): Query<Flash>) -> Result<Html, AppError> {
    let r = sqlx::query!(
        r#"SELECT question, answer, keywords, position, on_home AS "on_home: bool", active AS "active: bool" FROM faqs WHERE id = ?"#,
        id
    )
    .fetch_optional(&app.db)
    .await?
    .ok_or(AppError::NotFound)?;
    let m = Faq {
        id: Some(id), question: r.question, answer: r.answer, keywords: r.keywords,
        on_home: r.on_home, active: r.active, position: r.position,
    };
    Ok(form(&s, &m, q.ok, &[]))
}

fn parse(f: &Fields, id: Option<i64>) -> (Faq, Problems) {
    let mut bad = Vec::new();
    let m = Faq {
        id,
        question: f.line("pregunta", "Pregunta", 5, 160, &mut bad),
        answer: f.text("respuesta", "Respuesta", 2, 800, &mut bad),
        keywords: f.line("claves", "Otras palabras", 0, 300, &mut bad),
        position: f.int("orden", "Orden", 0, 999, &mut bad),
        on_home: f.on("portada"),
        active: f.on("activa"),
    };
    (m, bad)
}

pub async fn create(State(app): State<AppState>, f: Fields) -> Result<Response, AppError> {
    let (m, bad) = parse(&f, None);
    if !bad.is_empty() {
        return Ok((StatusCode::UNPROCESSABLE_ENTITY, form(&f.session, &m, None, &bad)).into_response());
    }
    sqlx::query!(
        "INSERT INTO faqs (question, answer, keywords, position, on_home, active) VALUES (?, ?, ?, ?, ?, ?)",
        m.question, m.answer, m.keywords, m.position, m.on_home, m.active
    )
    .execute(&app.db)
    .await?;
    auth::audit(&app.db, &f.session.username, "Agregó una pregunta").await?;
    Ok(saved("/admin/preguntas"))
}

pub async fn update(State(app): State<AppState>, Path(id): Path<i64>, f: Fields) -> Result<Response, AppError> {
    let (m, bad) = parse(&f, Some(id));
    if !bad.is_empty() {
        return Ok((StatusCode::UNPROCESSABLE_ENTITY, form(&f.session, &m, None, &bad)).into_response());
    }
    let n = sqlx::query!(
        "UPDATE faqs SET question = ?, answer = ?, keywords = ?, position = ?, on_home = ?, active = ? WHERE id = ?",
        m.question, m.answer, m.keywords, m.position, m.on_home, m.active, id
    )
    .execute(&app.db)
    .await?
    .rows_affected();
    if n == 0 {
        return Err(AppError::NotFound);
    }
    auth::audit(&app.db, &f.session.username, "Cambió una pregunta").await?;
    Ok(saved(&format!("/admin/preguntas/{id}")))
}

pub async fn delete(State(app): State<AppState>, Path(id): Path<i64>, f: Fields) -> Result<Response, AppError> {
    sqlx::query!("DELETE FROM faqs WHERE id = ?", id).execute(&app.db).await?;
    auth::audit(&app.db, &f.session.username, "Borró una pregunta").await?;
    Ok(saved("/admin/preguntas"))
}
