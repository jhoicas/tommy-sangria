use axum::{
    Router,
    extract::DefaultBodyLimit,
    http::StatusCode,
    middleware::{from_fn_with_state},
    routing::get,
};
use tower_http::{compression::CompressionLayer, timeout::TimeoutLayer, trace::TraceLayer};

use crate::{assets, error::AppError, security, state::AppState};

mod booking;
mod pages;
mod seo;

pub fn app(state: AppState) -> Router {
    Router::new()
        .route("/", get(pages::home))
        .route("/catalogo", get(pages::catalog))
        .route("/producto/{slug}", get(pages::product))
        .route("/privacidad", get(pages::privacy))
        .route("/reservar", get(booking::form).post(booking::submit))
        .route("/pedido/{token}", get(booking::placed))
        .route("/api/franjas", get(booking::availability))
        .route("/robots.txt", get(seo::robots))
        .route("/sitemap.xml", get(seo::sitemap))
        .route("/a/{version}/{name}", get(assets::serve))
        .route("/salud", get(|| async { "ok" }))
        .fallback(|| async { AppError::NotFound })
        .layer(DefaultBodyLimit::max(32 * 1024))
        .layer(from_fn_with_state(state.clone(), security::same_origin))
        .layer(TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            std::time::Duration::from_secs(15),
        ))
        .layer(CompressionLayer::new())
        .layer(from_fn_with_state(state.clone(), security::headers))
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}
