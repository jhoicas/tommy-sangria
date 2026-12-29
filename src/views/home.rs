use maud::{Html, html};
use serde_json::json;

use super::{Page, buy, flow, layout, picture};
use crate::{
    art,
    config::Config,
    db::{Banner, Catalog, Faq, Texts},
};

const RIGHT: &str = "M96 0C96 25 94.500 25 94.500 50C94.500 75 96 75 96 100";
const LEFT: &str = "M4 0C4 25 5.500 25 5.500 50C5.500 75 4 75 4 100";
const RIGHT_M: &str = "M98.300 0C98.300 25 97.800 25 97.800 50C97.800 75 98.300 75 98.300 100";
const LEFT_M: &str = "M1.700 0C1.700 25 2.200 25 2.200 50C2.200 75 1.700 75 1.700 100";

pub fn page(
    config: &Config,
    settings: &Texts,
    content: &Texts,
    catalog: &Catalog,
    faqs: &[Faq],
    banners: &[Banner],
) -> Html {
    let t = |k: &str| content.get(k).to_owned();
    let areas = ["Cali", "Jamundí", "Yumbo"].map(|c| {
        json!({
            "@type": "City", "name": c,
            "containedInPlace": {"@type": "AdministrativeArea", "name": "Valle del Cauca, Colombia"}
        })
    });
    let business = json!({
        "@context": "https://schema.org",
        "@type": "FoodEstablishment",
        "@id": format!("{}/#negocio", config.base_url),
        "name": settings.get("business_name"),
        "description": content.get("hero_text"),
        "url": config.base_url,
        "telephone": format!("+{}", settings.get("whatsapp")),
        "sameAs": [format!("https://www.instagram.com/{}/", settings.get("instagram"))],
        "areaServed": areas,
        "address": {"@type": "PostalAddress", "addressLocality": "Cali", "addressRegion": "Valle del Cauca", "addressCountry": "CO"},
        "currenciesAccepted": "COP"
    });
    let faq = json!({
        "@context": "https://schema.org",
        "@type": "FAQPage",
        "mainEntity": faqs.iter().filter(|f| f.on_home).map(|f| json!({
            "@type": "Question", "name": f.question,
            "acceptedAnswer": {"@type": "Answer", "text": f.answer}
        })).collect::<Vec<_>>()
    });
    let page = Page {
        title: "Sangría artesanal en Cali, Jamundí y Yumbo | Tommy Sangría",
        description: "Reserva sangría artesanal, tablas de quesos y regalos personalizados con entrega en Cali, Jamundí y Yumbo. Elige fecha y franja. Más de 6 años celebrando contigo.",
        path: "/",
        flow: true,
        json_ld: vec![business, faq],
        ..Page::default()
    };
    layout(config, settings, page, html! {
        section.hero {
            div.hero-glass { (art::glass("portada", true)) }
            div.hero-pour { (flow("M84 0C84 30 84 60 84 100", "M80 0C80 30 80 60 80 100")) }
            div.wrap.hero-copy {
                h1 { (t("hero_title")) }
                p.lead { (t("hero_text")) }
                p.actions {
                    a.btn.btn-light href="/reservar" { "Reservar" }
                    a.link href="#sangrias" { "Ver sangrías" }
                }
            }
        }
        div.river.river-first {
            (flow("M84 0C84 60 96 30 96 100", "M80 0C80 60 98.300 30 98.300 100"))
        }
        section.block id="sangrias" {
            (flow(RIGHT, RIGHT_M))
            div.wrap {
                @for b in banners {
                    aside.promo aria-label=(b.title) {
                        div { h2 { (b.title) } p { (b.body) } }
                        a.btn href=(b.link_path) { (b.link_label) }
                    }
                }
                div.block-head { h2 { (t("sangria_title")) } p.lead { (t("sangria_text")) } }
                div.bottles {
                    @for p in catalog.in_category("sangria") {
                        article.bottle {
                            a.bottle-art href={ "/producto/" (p.slug) } tabindex="-1" aria-hidden="true" { (picture(p, "", "(min-width: 900px) 30vw, 28vw", false)) }
                            div.bottle-info {
                                h3 { a href={ "/producto/" (p.slug) } { (p.name) } }
                                p { (p.summary) }
                                (buy(p))
                            }
                        }
                    }
                }
            }
        }
        div.river { (flow("M96 0C96 60 4 40 4 100", "M98.300 0C98.300 60 1.700 40 1.700 100")) }
        section.block {
            (flow(LEFT, LEFT_M))
            div.wrap {
                h2 { (t("extras_title")) }
                div.extras {
                    @for (slug, class) in [("tablas", "extra extra-cheese"), ("regalos", "extra extra-gift")] {
                        @if let Some(c) = catalog.categories.iter().find(|c| c.slug == slug) {
                            section class=(class) aria-labelledby={ "cat-" (slug) } {
                                h3 id={ "cat-" (slug) } { (c.name) }
                                p { (c.intro) }
                                @for p in catalog.in_category(slug) {
                                    article.extra-item {
                                        div.extra-art { (picture(p, "", "280px", false)) }
                                        div {
                                            h4 { a href={ "/producto/" (p.slug) } { (p.name) } }
                                            p { (p.summary) }
                                            (buy(p))
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        div.river { (flow("M4 0C4 60 50 40 50 100", "M1.700 0C1.700 60 9 40 9 100")) }
        section.block.how {
            (flow("M50 0C50 25 50.800 25 50.800 50C50.800 75 50 75 50 100", "M9 0C9 30 9 70 9 100"))
            div.wrap {
                h2 { (t("how_title")) }
                ol.steps {
                    li { span.step-drop aria-hidden="true" { "1" } div { h3 { "Arma tu pedido" } p { "Agrega sangrías, tablas o regalos. En los regalos puedes escribir el mensaje de la tarjeta." } } }
                    li { span.step-drop aria-hidden="true" { "2" } div { h3 { "Elige día y franja" } p { "Verás los días disponibles para Cali, Jamundí o Yumbo. Tu cupo queda guardado al enviar la reserva." } } }
                    li { span.step-drop aria-hidden="true" { "3" } div { h3 { "Cierra por transferencia o WhatsApp" } p { "Recibes un código y el resumen listo para enviarnos. Te confirmamos por ahí." } } }
                }
            }
        }
        div.river { (flow("M50 0C50 60 96 40 96 100", "M9 0C9 60 98.300 40 98.300 100")) }
        section.block.faq id="preguntas" {
            (flow(RIGHT, RIGHT_M))
            div.wrap.faq-grid {
                h2 { "Preguntas frecuentes" }
                div {
                    @for f in faqs.iter().filter(|f| f.on_home) {
                        details { summary { (f.question) } p { (f.answer) } }
                    }
                }
            }
        }
        div.river.river-last { (flow("M96 0C96 60 72 40 72 100", "M98.300 0C98.300 60 50 40 50 100")) }
        section.final {
            div.final-pour { (flow("M72 0C72 30 72 60 72 100", "M50 0C50 30 50 60 50 100")) }
            div.final-glass { (art::glass("cierre", false)) }
            div.wrap.final-copy {
                h2 { (t("final_title")) }
                p.lead { (t("final_text")) }
                p.actions { a.btn.btn-light href="/reservar" { "Reservar" } }
            }
        }
        svg.flow-tip viewBox="0 0 40 52" aria-hidden="true" focusable="false" {
            path d="M6.200 0H33.800C33.800 13 40 21 40 32A20 20 0 0 1 0 32C0 21 6.200 13 6.200 0Z" {}
        }
    })
}
