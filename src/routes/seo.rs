use axum::{
    extract::State,
    http::header,
    response::{IntoResponse, Response},
};

use crate::{db, error::AppError, state::AppState};

pub async fn robots(State(app): State<AppState>) -> String {
    if app.config.indexable {
        format!(
            "User-agent: *\nAllow: /\nDisallow: /pedido/\nDisallow: /reservar\nDisallow: /api/\n\nSitemap: {}/sitemap.xml\n",
            app.config.base_url
        )
    } else {
        "User-agent: *\nDisallow: /\n".to_owned()
    }
}

pub async fn sitemap(State(app): State<AppState>) -> Result<Response, AppError> {
    let catalog = db::catalog(&app.db).await?;
    let base = &app.config.base_url;
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n",
    );
    let fixed = ["/", "/catalogo"].map(String::from);
    let products = catalog.products.iter().map(|p| format!("/producto/{}", p.slug));
    for path in fixed.into_iter().chain(products) {
        xml += &format!("  <url><loc>{base}{path}</loc></url>\n");
    }
    xml += "</urlset>\n";
    Ok(([(header::CONTENT_TYPE, "application/xml; charset=utf-8")], xml).into_response())
}
