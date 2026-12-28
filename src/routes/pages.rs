use axum::{
    extract::{Path, State},
    http::header,
    response::{IntoResponse, Response},
};
use maud::Html;

use crate::{db, error::AppError, state::AppState, views};

/// Páginas iguales para todos: se pueden guardar un minuto en el navegador o en la CDN.
fn public(page: Html) -> Response {
    ([(header::CACHE_CONTROL, "public, max-age=60, stale-while-revalidate=300")], page)
        .into_response()
}

pub async fn home(State(app): State<AppState>) -> Result<Response, AppError> {
    let (settings, content, catalog, faqs) = tokio::try_join!(
        db::settings(&app.db),
        db::content(&app.db),
        db::catalog(&app.db),
        db::faqs(&app.db)
    )?;
    Ok(public(views::home::page(&app.config, &settings, &content, &catalog, &faqs)))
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
