use axum::{
    extract::State,
    http::HeaderMap,
    response::Response,
};

use crate::{cache::revalidated, db, error::AppError, order, seo, state::AppState};

const TEXT: &str = "text/plain; charset=utf-8";

pub async fn robots(State(app): State<AppState>, headers: HeaderMap) -> Response {
    let body = if app.config.indexable {
        format!(
            "User-agent: *\nAllow: /\nDisallow: /admin\nDisallow: /api/\nDisallow: /pedido/\nDisallow: /reservar\n\nSitemap: {}/sitemap.xml\n",
            app.config.base_url
        )
    } else {
        "User-agent: *\nDisallow: /\n".to_owned()
    };
    revalidated(&headers, TEXT, body)
}

pub async fn sitemap(State(app): State<AppState>, headers: HeaderMap) -> Result<Response, AppError> {
    let (settings, catalog) = tokio::try_join!(db::settings(&app.db), db::catalog(&app.db))?;
    let base = &app.config.base_url;
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\" xmlns:image=\"http://www.google.com/schemas/sitemap-image/1.1\">\n",
    );
    let fixed = ["/", "/catalogo", "/privacidad"].map(String::from);
    for path in fixed.into_iter().chain(settings.zones.iter().map(db::Zone::path)) {
        xml += &format!("  <url><loc>{base}{path}</loc></url>\n");
    }
    for p in &catalog.products {
        let photo = p.photo.as_ref().map(|f| format!("<image:image><image:loc>{base}{}</image:loc></image:image>", f.url("l")));
        xml += &format!(
            "  <url><loc>{base}/producto/{}</loc><lastmod>{}</lastmod>{}</url>\n",
            p.slug, p.updated_at, photo.unwrap_or_default()
        );
    }
    xml += "</urlset>\n";
    Ok(revalidated(&headers, "application/xml; charset=utf-8", xml))
}

pub async fn llms(State(app): State<AppState>, headers: HeaderMap) -> Result<Response, AppError> {
    let (settings, content, catalog, faqs, slots) = tokio::try_join!(
        db::settings(&app.db),
        db::content(&app.db),
        db::catalog(&app.db),
        db::faqs(&app.db),
        order::slots(&app.db, None)
    )?;
    Ok(revalidated(&headers, TEXT, seo::llms(&app.config, &settings, &content, &catalog, &faqs, &slots)))
}
