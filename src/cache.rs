//! Validación con ETag: si el navegador ya tiene la misma versión, se responde 304 sin cuerpo.

use axum::{
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use sha2::{Digest, Sha256};

pub fn matches(headers: &HeaderMap, etag: &str) -> bool {
    let plain = |t: &str| t.trim().trim_start_matches("W/").to_owned();
    headers
        .get_all(header::IF_NONE_MATCH)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(','))
        .any(|t| t.trim() == "*" || plain(t) == plain(etag))
}

/// Contenido público que cambia desde el panel: siempre se revalida, así un cambio se ve de inmediato.
pub fn revalidated(headers: &HeaderMap, mime: &'static str, body: String) -> Response {
    let hash: String = Sha256::digest(body.as_bytes()).iter().take(12).map(|b| format!("{b:02x}")).collect();
    let etag = format!("W/\"{hash}\"");
    let common = [(header::CACHE_CONTROL, "public, no-cache".to_owned()), (header::ETAG, etag.clone())];
    if matches(headers, &etag) {
        return (StatusCode::NOT_MODIFIED, common).into_response();
    }
    (common, [(header::CONTENT_TYPE, mime)], body).into_response()
}
