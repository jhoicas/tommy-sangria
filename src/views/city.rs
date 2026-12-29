use maud::{Html, html};

use super::{Page, buy, layout, picture};
use crate::{
    config::Config,
    db::{Catalog, Settings, Zone},
    order::Slot,
    seo,
};

pub fn page(config: &Config, settings: &Settings, catalog: &Catalog, slots: &[Slot], z: &Zone) -> Html {
    let path = z.path();
    let title = format!("Sangría a domicilio en {} | Tommy Sangría", z.name);
    let description = format!(
        "Sangría artesanal, tablas de quesos y regalos a domicilio en {}. {}. {}.",
        z.name, seo::fee(z), seo::notice(settings)
    );
    let page = Page {
        title: &title,
        description: &description,
        path: &path,
        json_ld: vec![
            seo::delivery(config, settings, z),
            seo::crumbs(config, &[(&format!("Entregas en {}", z.name), &path)]),
        ],
        ..Page::default()
    };
    layout(config, settings, page, html! {
        div.wrap.plain {
            h1 { "Sangría a domicilio en " (z.name) }
            @if z.intro.is_empty() {
                p.lead { "Llevamos sangría artesanal, tablas de quesos y regalos personalizados a " (z.name) "." }
            } @else { p.lead.multiline { (z.intro) } }
            p.actions { a.btn href="/reservar" { "Reservar" } }
            section.city-facts aria-labelledby="entrega" {
                h2 id="entrega" { "Cómo entregamos en " (z.name) }
                ul {
                    li { (seo::fee(z)) "." }
                    li { (seo::notice(settings)) "." }
                    li { "Franjas: " @for (i, s) in slots.iter().enumerate() { @if i > 0 { "; " } (s.label) } }
                }
            }
            @for c in &catalog.categories {
                @if catalog.in_category(&c.slug).next().is_some() {
                    section.shelf aria-labelledby={ "t-" (c.slug) } {
                        div.block-head { h2 id={ "t-" (c.slug) } { (c.name) } p { (c.intro) } }
                        div.shelf-items {
                            @for p in catalog.in_category(&c.slug) {
                                article.item {
                                    div.item-art { (picture(p, "", "(min-width: 900px) 16vw, 32vw", false)) }
                                    div { h3 { a href={ "/producto/" (p.slug) } { (p.name) } } p { (p.summary) } (buy(p)) }
                                }
                            }
                        }
                    }
                }
            }
            @if settings.zones.len() > 1 {
                p.more-cities { "También entregamos en "
                    @for (i, o) in settings.zones.iter().filter(|o| o.id != z.id).enumerate() { @if i > 0 { ", " } a href=(o.path()) { (o.name) } }
                    "." }
            }
        }
    })
}
