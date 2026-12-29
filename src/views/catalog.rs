use maud::{Html, html};

use super::{Page, buy, layout, picture};
use crate::{
    config::Config,
    db::{Catalog, Product, Settings},
    format::cop,
    seo,
};

pub fn list(config: &Config, settings: &Settings, catalog: &Catalog) -> Html {
    let places = settings.places();
    let page = Page {
        title: &format!("Sangrías, tablas de quesos y regalos en {places} | Tommy Sangría"),
        description: &format!("Precios de sangría artesanal, tablas de quesos y regalos personalizados con entrega en {places}."),
        path: "/catalogo",
        json_ld: vec![seo::listing(config, catalog), seo::crumbs(config, &[("Catálogo", "/catalogo")])],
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

pub fn detail(config: &Config, settings: &Settings, p: &Product) -> Html {
    let title = format!("{} en {} | Tommy Sangría", p.name, settings.places());
    let path = format!("/producto/{}", p.slug);
    let description = format!("{} Desde {}. Reserva con entrega en {}.", p.summary, cop(p.from_price()), settings.places());
    let page = Page {
        title: &title, description: &description, path: &path,
        json_ld: vec![
            seo::product(config, settings, p),
            seo::crumbs(config, &[("Catálogo", "/catalogo"), (&p.name, &path)]),
        ],
        image: p.photo.as_ref().filter(|f| f.share).map(|f| f.url("compartir.jpg")),
        ..Page::default()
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
