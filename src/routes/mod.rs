use axum::{
    Router,
    extract::DefaultBodyLimit,
    http::StatusCode,
    middleware::from_fn_with_state,
    routing::get,
};
use tower_http::{compression::CompressionLayer, timeout::TimeoutLayer, trace::TraceLayer};

use crate::{admin, assets, chat, error::AppError, photos, security, state::AppState};

mod booking;
mod pages;
mod seo;

pub fn app(state: AppState) -> Router {
    let slow = |secs| {
        TimeoutLayer::with_status_code(StatusCode::REQUEST_TIMEOUT, std::time::Duration::from_secs(secs))
    };
    let public = Router::new()
        .route("/", get(pages::home))
        .route("/catalogo", get(pages::catalog))
        .route("/producto/{slug}", get(pages::product))
        .route("/foto/{id}/{size}", get(photos::serve))
        .route("/privacidad", get(pages::privacy))
        .route("/ayuda", get(pages::help))
        .route("/reservar", get(booking::form).post(booking::submit))
        .route("/pedido/{token}", get(booking::placed))
        .route("/api/franjas", get(booking::availability))
        .route("/api/chat", get(chat::starters).post(chat::ask))
        .route("/robots.txt", get(seo::robots))
        .route("/sitemap.xml", get(seo::sitemap))
        .route("/a/{version}/{name}", get(assets::serve))
        .route("/salud", get(|| async { "ok" }))
        .fallback(|| async { AppError::NotFound })
        .layer(DefaultBodyLimit::max(32 * 1024))
        .layer(slow(15));
    // Subir una foto desde un celular con mala señal toma más tiempo.
    let admin = admin::router(&state).layer(slow(120));

    public
        .merge(admin)
        .layer(from_fn_with_state(state.clone(), security::same_origin))
        .layer(CompressionLayer::new())
        .layer(from_fn_with_state(state.clone(), security::headers))
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}
