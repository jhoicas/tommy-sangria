//! CSS, JS y fuentes van dentro del binario y se sirven con el hash en la ruta,
//! así el navegador los guarda un año. No hay lectura de disco: no hay path traversal posible.

use std::sync::LazyLock;

use axum::{
    extract::Path,
    http::header,
    response::{IntoResponse, Response},
};
use sha2::{Digest, Sha256};

use crate::error::AppError;

struct Asset {
    name: &'static str,
    mime: &'static str,
    body: &'static [u8],
}

const ASSETS: &[Asset] = &[
    Asset { name: "site.css", mime: "text/css; charset=utf-8", body: include_bytes!("../static/site.css") },
    Asset { name: "flow.js", mime: "text/javascript; charset=utf-8", body: include_bytes!("../static/flow.js") },
    Asset { name: "shop.js", mime: "text/javascript; charset=utf-8", body: include_bytes!("../static/shop.js") },
    Asset { name: "chat.js", mime: "text/javascript; charset=utf-8", body: include_bytes!("../static/chat.js") },
    Asset { name: "admin.css", mime: "text/css; charset=utf-8", body: include_bytes!("../static/admin.css") },
    Asset { name: "admin.js", mime: "text/javascript; charset=utf-8", body: include_bytes!("../static/admin.js") },
    Asset { name: "caprasimo.woff2", mime: "font/woff2", body: include_bytes!("../static/fonts/caprasimo.woff2") },
    Asset { name: "figtree.woff2", mime: "font/woff2", body: include_bytes!("../static/fonts/figtree.woff2") },
    Asset { name: "icon.svg", mime: "image/svg+xml", body: include_bytes!("../static/icon.svg") },
    Asset { name: "og.png", mime: "image/png", body: include_bytes!("../static/og.png") },
];

/// Un hash para todo el conjunto: el CSS puede apuntar a las fuentes con rutas relativas.
static VERSION: LazyLock<String> = LazyLock::new(|| {
    let mut h = Sha256::new();
    ASSETS.iter().for_each(|a| h.update(a.body));
    h.finalize().iter().take(6).map(|b| format!("{b:02x}")).collect()
});

pub fn url(name: &str) -> String {
    format!("/a/{}/{name}", *VERSION)
}

pub async fn serve(Path((version, name)): Path<(String, String)>) -> Result<Response, AppError> {
    let asset = ASSETS.iter().find(|a| a.name == name).ok_or(AppError::NotFound)?;
    let cache = if version == *VERSION { "public, max-age=31536000, immutable" } else { "no-store" };
    Ok(([(header::CONTENT_TYPE, asset.mime), (header::CACHE_CONTROL, cache)], asset.body)
        .into_response())
}
