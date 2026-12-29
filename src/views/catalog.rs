use maud::{Html, html};
use serde_json::json;

use super::{Page, buy, layout, picture};
use crate::{
    config::Config,
    db::{Catalog, Product, Texts},
    format::cop,
};

pub fn list(config: &Config, settings: &Texts, catalog: &Catalog) -> Html {
    let page = Page {
        title: "Sangrías, tablas de quesos y regalos en Cali | Tommy Sangría",
        description: "Catálogo de Tommy Sangría: sangría artesanal, tablas de quesos y regalos personalizados con entrega en Cali, Jamundí y Yumbo.",
        path: "/catalogo",
        ..Page::default()
    };
    layout(config, settings, page, html! {
        div.wrap.plain {
            h1 { "Catálogo" }
            @for c in &catalog.categories {
                section.shelf id=(c.slug) aria-labelledby={ "t-" (c.slug) } {
                    div.block-head { h2 id={ "t-" (c.slug) } { (c.name) } p { (c.intro) } }
                    div.shelf-items {
                        @for p in catalog.in_category(&c.slug) {
                            article.item {
                                div.item-art { (picture(p, "", "(min-width: 900px) 16vw, 32vw", false)) }
                                div {
                                    h3 { a href={ "/producto/" (p.slug) } { (p.name) } }
                                    p { (p.summary) }
                                    (buy(p))
                                }
                            }
                        }
                    }
                }
            }
        }
    })
}

pub fn detail(config: &Config, settings: &Texts, p: &Product) -> Html {
    let title = format!("{} en Cali, Jamundí y Yumbo | Tommy Sangría", p.name);
    let path = format!("/producto/{}", p.slug);
    let description = format!("{} Desde {}. Reserva con entrega en Cali, Jamundí y Yumbo.", p.summary, cop(p.from_price()));
    let url = format!("{}{path}", config.base_url);
    let mut data = json!({
        "@context": "https://schema.org",
        "@type": "Product",
        "name": p.name,
        "description": p.description,
        "url": url,
        "brand": {"@type": "Brand", "name": settings.get("business_name")},
        "offers": p.variants.iter().map(|v| json!({
            "@type": "Offer", "name": v.label, "price": v.price_cop, "priceCurrency": "COP",
            "availability": "https://schema.org/InStock", "url": url,
            "seller": {"@id": format!("{}/#negocio", config.base_url)}
        })).collect::<Vec<_>>()
    });
    if let Some(f) = &p.photo {
        data["image"] = json!(format!("{}{}", config.base_url, f.url("l")));
    }
    let page = Page {
        title: &title, description: &description, path: &path, json_ld: vec![data], ..Page::default()
    };
    layout(config, settings, page, html! {
        div.wrap.plain.detail {
            div class=(if p.photo.is_some() { "detail-photo" } else { "detail-art" }) { (picture(p, &p.name, "(min-width: 900px) 44vw, 92vw", true)) }
            div {
                p.crumb { a href="/catalogo" { "Volver al catálogo" } }
                h1 { (p.name) }
                p.lead { (p.description) }
                (buy(p))
                @if p.personalizable { p.hint { "Al reservar puedes escribir el mensaje de la tarjeta." } }
                @if p.alcoholic { p.hint { "Contiene alcohol. Solo para mayores de 18 años." } }
            }
        }
    })
}
