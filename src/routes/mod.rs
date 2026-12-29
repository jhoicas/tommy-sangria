use axum::{
    Router,
    extract::DefaultBodyLimit,
    http::StatusCode,
    middleware::from_fn_with_state,
    response::{IntoResponse, Response},
    routing::get,
};
use tower_http::{catch_panic::CatchPanicLayer, compression::CompressionLayer, timeout::TimeoutLayer, trace::TraceLayer};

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
        .route("/entregas/{city}", get(pages::city))
        .route("/privacidad", get(pages::privacy))
        .route("/ayuda", get(pages::help))
        .route("/reservar", get(booking::form).post(booking::submit))
        .route("/pedido/{token}", get(booking::placed))
        .route("/api/franjas", get(booking::availability))
        .route("/api/chat", get(chat::starters).post(chat::ask))
        .route("/robots.txt", get(seo::robots))
        .route("/llms.txt", get(seo::llms))
        .route("/sitemap.xml", get(seo::sitemap))
        .route("/a/{version}/{name}", get(assets::serve))
        .route("/salud", get(|| async { "ok" }))
        .fallback(|| async { AppError::NotFound })
        .layer(DefaultBodyLimit::max(32 * 1024))
        .layer(slow(15));
    // Subir una foto desde un celular con mala señal toma más tiempo.
    let admin = admin::router(&state).layer(slow(120));

    shared(public.merge(admin), state)
}

/// Un fallo inesperado se registra y responde 500: no tumba el programa ni muestra detalles.
fn on_panic(cause: Box<dyn std::any::Any + Send>) -> Response {
    let detail = cause
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| cause.downcast_ref::<&str>().map(|s| (*s).to_owned()))
        .unwrap_or_default();
    AppError::Internal(format!("pánico: {detail}")).into_response()
}

fn shared(router: Router<AppState>, state: AppState) -> Router {
    router
        .layer(CatchPanicLayer::custom(on_panic))
        .layer(from_fn_with_state(state.clone(), security::same_origin))
        .layer(CompressionLayer::new())
        .layer(from_fn_with_state(state.clone(), security::headers))
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tower::ServiceExt;

    #[tokio::test]
    async fn a_panic_becomes_a_clean_500() {
        let path = std::env::temp_dir().join(format!("tommy-panico-{}.db", std::process::id()));
        let db = crate::db::open(&path).await.unwrap();
        let config = crate::config::Config {
            bind: "127.0.0.1:0".parse().unwrap(),
            base_url: "https://ejemplo.co".into(),
            database_path: path.clone(),
            client_ip_header: None,
            trusted_proxies: Vec::new(),
            indexable: true,
        };
        async fn boom() -> &'static str {
            panic!("detalle secreto")
        }
        let app = shared(Router::new().route("/", get(boom)), AppState::new(config, db));
        let req = || axum::http::Request::get("/").body(axum::body::Body::empty()).unwrap();
        for _ in 0..2 {
            let r = app.clone().oneshot(req()).await.unwrap();
            assert_eq!(r.status(), StatusCode::INTERNAL_SERVER_ERROR);
            assert!(r.headers().contains_key("content-security-policy"));
            let body = axum::body::to_bytes(r.into_body(), 1 << 20).await.unwrap();
            assert!(!String::from_utf8_lossy(&body).contains("secreto"));
        }
        for suffix in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{suffix}", path.display()));
        }
    }
}
