use axum::{
    extract::{Path, Query, State},
    http::HeaderMap,
    response::Response,
};
use maud::Html;

use serde::Deserialize;

use crate::{
    cache::revalidated,
    chat, db,
    error::AppError,
    format::{iso, slug, today_bogota},
    order,
    security::{self, ClientIp},
    state::AppState,
    views,
};

fn public(headers: &HeaderMap, page: Html) -> Response {
    revalidated(headers, "text/html; charset=utf-8", page.into_string())
}

pub async fn home(State(app): State<AppState>, headers: HeaderMap) -> Result<Response, AppError> {
    let today = iso(today_bogota());
    let (settings, content, catalog, faqs, banners) = tokio::try_join!(
        db::settings(&app.db),
        db::content(&app.db),
        db::catalog(&app.db),
        db::faqs(&app.db),
        db::banners(&app.db, &today)
    )?;
    Ok(public(&headers, views::home::page(&app.config, &settings, &content, &catalog, &faqs, &banners)))
}

pub async fn catalog(State(app): State<AppState>, headers: HeaderMap) -> Result<Response, AppError> {
    let (settings, catalog) = tokio::try_join!(db::settings(&app.db), db::catalog(&app.db))?;
    Ok(public(&headers, views::catalog::list(&app.config, &settings, &catalog)))
}

pub async fn product(
    State(app): State<AppState>,
    Path(slug): Path<String>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let (settings, catalog) = tokio::try_join!(db::settings(&app.db), db::catalog(&app.db))?;
    let product = catalog.products.iter().find(|p| p.slug == slug).ok_or(AppError::NotFound)?;
    Ok(public(&headers, views::catalog::detail(&app.config, &settings, product)))
}

/// Página de entregas de una ciudad, con sus datos reales: domicilio, franjas, anticipación y productos.
pub async fn city(
    State(app): State<AppState>,
    Path(city): Path<String>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let (settings, catalog, slots) =
        tokio::try_join!(db::settings(&app.db), db::catalog(&app.db), order::slots(&app.db, None))?;
    let zone = settings.zones.iter().find(|z| slug(&z.name) == city).ok_or(AppError::NotFound)?;
    Ok(public(&headers, views::city::page(&app.config, &settings, &catalog, &slots, zone)))
}

pub async fn privacy(State(app): State<AppState>, headers: HeaderMap) -> Result<Response, AppError> {
    let (settings, content) = tokio::try_join!(db::settings(&app.db), db::content(&app.db))?;
    Ok(public(&headers, views::privacy(&app.config, &settings, content.get("privacy_text"))))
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
