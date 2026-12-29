use axum::{
    extract::{Path, Query, State},
    http::header,
    response::{IntoResponse, Response},
};
use maud::Html;

use serde::Deserialize;

use crate::{
    chat, db,
    error::AppError,
    format::{iso, today_bogota},
    security::{self, ClientIp},
    state::AppState,
    views,
};

/// Páginas iguales para todos. Se revalidan siempre para que un cambio del panel se vea de inmediato.
fn public(page: Html) -> Response {
    ([(header::CACHE_CONTROL, "public, no-cache")], page)
        .into_response()
}

pub async fn home(State(app): State<AppState>) -> Result<Response, AppError> {
    let today = iso(today_bogota());
    let (settings, content, catalog, faqs, banners) = tokio::try_join!(
        db::settings(&app.db),
        db::content(&app.db),
        db::catalog(&app.db),
        db::faqs(&app.db),
        db::banners(&app.db, &today)
    )?;
    Ok(public(views::home::page(&app.config, &settings, &content, &catalog, &faqs, &banners)))
}

pub async fn catalog(State(app): State<AppState>) -> Result<Response, AppError> {
    let (settings, catalog) = tokio::try_join!(db::settings(&app.db), db::catalog(&app.db))?;
    Ok(public(views::catalog::list(&app.config, &settings, &catalog)))
}

pub async fn product(
    State(app): State<AppState>,
    Path(slug): Path<String>,
) -> Result<Response, AppError> {
    let (settings, catalog) = tokio::try_join!(db::settings(&app.db), db::catalog(&app.db))?;
    let product = catalog.products.iter().find(|p| p.slug == slug).ok_or(AppError::NotFound)?;
    Ok(public(views::catalog::detail(&app.config, &settings, product)))
}

pub async fn privacy(State(app): State<AppState>) -> Result<Response, AppError> {
    let settings = db::settings(&app.db).await?;
    Ok(public(views::privacy(&app.config, &settings)))
}

#[derive(Deserialize)]
pub struct Question {
    q: Option<String>,
}

/// La misma ayuda del chat, para navegadores sin JS.
pub async fn help(
    State(app): State<AppState>,
    ClientIp(ip): ClientIp,
    Query(q): Query<Question>,
) -> Result<Html, AppError> {
    let asked = q.q.unwrap_or_default();
    let reply = if asked.trim().is_empty() {
        None
    } else {
        security::check_limit(&app.limits.chat, ip)?;
        Some(chat::reply(&app, &asked).await?)
    };
    let (settings, content) = tokio::try_join!(db::settings(&app.db), db::content(&app.db))?;
    Ok(views::help(&app.config, &settings, content.get("chat_greeting"), &asked, reply.as_ref()))
}
