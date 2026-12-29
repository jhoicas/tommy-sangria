pub mod booking;
pub mod catalog;
pub mod home;

use maud::{DOCTYPE, Html, html};
use serde_json::Value;

use crate::{
    art, assets,
    chat::Reply,
    config::Config,
    db::{Product, Texts},
    format::{cop, whatsapp_link},
};

pub struct Page<'a> {
    pub title: &'a str,
    pub description: &'a str,
    pub path: &'a str,
    pub noindex: bool,
    pub flow: bool,
    pub json_ld: Vec<Value>,
}

impl Default for Page<'_> {
    fn default() -> Self {
        Self { title: "", description: "", path: "/", noindex: false, flow: false, json_ld: Vec::new() }
    }
}

pub fn layout(config: &Config, settings: &Texts, page: Page, body: Html) -> Html {
    let url = format!("{}{}", config.base_url, page.path);
    let whatsapp = whatsapp_link(settings.get("whatsapp"), "Hola, Tommy Sangría. Tengo una pregunta.");
    let instagram = settings.get("instagram");
    html! {
        (DOCTYPE)
        html lang="es-CO" {
            head {
                (head_common(page.title))
                meta name="description" content=(page.description);
                @if page.noindex { meta name="robots" content="noindex"; }
                @else { link rel="canonical" href=(url); }
                meta property="og:type" content="website";
                meta property="og:site_name" content=(settings.get("business_name"));
                meta property="og:locale" content="es_CO";
                meta property="og:title" content=(page.title);
                meta property="og:description" content=(page.description);
                meta property="og:url" content=(url);
                meta property="og:image" content={ (config.base_url) (assets::url("og.png")) };
                meta property="og:image:width" content="1200";
                meta property="og:image:height" content="630";
                meta name="twitter:card" content="summary_large_image";
                script src=(assets::url("shop.js")) defer {}
                @if page.flow { script src=(assets::url("flow.js")) defer {} }
                // Bloque de datos, no código: la CSP no lo ejecuta. Maud escapa <, > y & dentro del JSON.
                @for block in &page.json_ld { script type="application/ld+json" { (block) } }
            }
            body {
                a.skip href="#contenido" { "Saltar al contenido" }
                @if !settings.get("demo_notice").is_empty() {
                    p.notice { (settings.get("demo_notice")) }
                }
                (header(settings.on("chat_enabled")))
                main id="contenido" tabindex="-1" { (body) }
                footer.foot {
                    div.wrap.foot-grid {
                        div {
                            p.foot-name { (settings.get("business_name")) }
                            p { "Entregas en Cali, Jamundí y Yumbo." }
                        }
                        ul.foot-links {
                            li { a href=(whatsapp) rel="noopener noreferrer" target="_blank" { "Escribir por WhatsApp" } }
                            @if !instagram.is_empty() {
                                li { a href={ "https://www.instagram.com/" (instagram) "/" } rel="noopener noreferrer" target="_blank" { "Instagram: @" (instagram) } }
                            }
                            li { a href="/privacidad" { "Tratamiento de datos" } }
                        }
                        p.legal { "El exceso de alcohol es perjudicial para la salud. Prohíbase el expendio de bebidas embriagantes a menores de edad." }
                    }
                }
                @if settings.on("chat_enabled") {
                    script src=(assets::url("chat.js")) defer {}
                }
                div.toast role="status" aria-live="polite" {}
            }
        }
    }
}

pub fn head_common(title: &str) -> Html {
    html! {
        meta charset="utf-8";
        meta name="viewport" content="width=device-width, initial-scale=1";
        meta name="theme-color" content="#3a0616";
        title { (title) }
        link rel="preload" href=(assets::url("caprasimo.woff2")) as="font" type="font/woff2" crossorigin;
        link rel="preload" href=(assets::url("figtree.woff2")) as="font" type="font/woff2" crossorigin;
        link rel="stylesheet" href=(assets::url("site.css"));
        link rel="icon" href=(assets::url("icon.svg")) type="image/svg+xml";
    }
}

fn header(chat: bool) -> Html {
    html! {
        header.top {
            div.wrap.top-row {
                a.brand href="/" aria-label="Tommy Sangría, inicio" { (art::mark()) span { "Tommy Sangría" } }
                nav.nav aria-label="Principal" {
                    a href="/catalogo#sangria" { "Sangrías" }
                    a href="/catalogo#tablas" { "Tablas" }
                    a href="/catalogo#regalos" { "Regalos" }
                    @if chat { a.chat-open href="/ayuda" { "¿Dudas?" } }
                }
                a.cart href="/reservar" {
                    svg.cart-glass viewBox="0 0 24 30" aria-hidden="true" focusable="false" {
                        path.cart-liquid d="M4.500 11H19.500C19 16.500 16 18.500 12 18.500S5 16.500 4.500 11Z" {}
                        path d="M4 3C4 14 7 19 12 19S20 14 20 3ZM12 19V27M7 27H17" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" {}
                    }
                    span { "Mi pedido" }
                    span.cart-count hidden {}
                }
            }
        }
    }
}

/// Tramo del hilo de sangría. Sin JS se ve completo; `flow.js` lo dibuja según el scroll.
/// Las coordenadas van de 0 a 100 y siempre bajan, con tangente vertical en los extremos.
pub fn flow(wide: &str, narrow: &str) -> Html {
    let one = |class: &str, d: &str| {
        html! {
            svg class={ "flow " (class) } viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true" focusable="false" {
                path.flow-body d=(d) vector-effect="non-scaling-stroke" {}
                path.flow-shine d=(d) vector-effect="non-scaling-stroke" {}
            }
        }
    };
    html! { (one("flow-wide", wide)) (one("flow-narrow", narrow)) }
}

/// Foto del producto o, si aún no hay, su dibujo. El nombre va al lado, por eso `alt` puede ir vacío.
pub fn picture(p: &Product, alt: &str, sizes: &str, eager: bool) -> Html {
    html! {
        @if let Some(f) = &p.photo {
            img.photo src=(f.url("s")) srcset={ (f.url("s")) " " (f.small_width()) "w, " (f.url("l")) " " (f.width) "w" }
                sizes=(sizes) width=(f.width) height=(f.height) alt=(alt) loading=(if eager { "eager" } else { "lazy" }) decoding="async";
        } @else { (art::product(&p.art)) }
    }
}

/// Presentaciones con precio y acción. Sin JS, «Agregar» abre la reserva con el producto puesto.
pub fn buy(p: &Product) -> Html {
    html! {
        ul.buy {
            @for v in &p.variants {
                li {
                    span.buy-label { (v.label) }
                    span.buy-price { (cop(v.price_cop)) }
                    a.btn.btn-small href={ "/reservar?agregar=" (v.id) } rel="nofollow"
                        data-add=(v.id) data-name={ (p.name) ", " (v.label) }
                        aria-label={ "Agregar " (p.name) ", " (v.label) } { "Agregar" }
                }
            }
        }
    }
}

pub fn error_page(title: &str, text: &str) -> Html {
    html! {
        (DOCTYPE)
        html lang="es-CO" {
            head { (head_common(title)) meta name="robots" content="noindex"; }
            body {
                (header(false))
                main.wrap.plain id="contenido" {
                    h1 { (title) }
                    p.lead { (text) }
                    p.actions { a.btn href="/catalogo" { "Ver productos" } a.link href="/reservar" { "Ir a mi pedido" } }
                }
            }
        }
    }
}

pub fn help(config: &Config, settings: &Texts, greeting: &str, asked: &str, reply: Option<&Reply>) -> Html {
    let page = Page {
        title: "Ayuda | Tommy Sangría",
        description: "Resuelve dudas sobre entregas, pagos y reservas de Tommy Sangría.",
        path: "/ayuda",
        noindex: true,
        ..Page::default()
    };
    layout(config, settings, page, html! {
        div.wrap.plain.prose {
            h1 { "¿En qué te ayudamos?" }
            p.lead { (greeting) }
            form.help-form method="get" action="/ayuda" {
                div.field { label for="q" { "Tu pregunta" } input id="q" name="q" type="text" maxlength="300" required value=(asked); }
                button.btn type="submit" { "Preguntar" }
            }
            @if let Some(r) = reply {
                div.help-answer role="status" {
                    @if let Some(a) = &r.answer { p { (a) } p { a href=(r.whatsapp) rel="noopener noreferrer" { "Seguir por WhatsApp" } } }
                    @else { p { "No tengo esa respuesta. Escríbenos y te atendemos." } p.actions { a.btn href=(r.whatsapp) rel="noopener noreferrer" { "Preguntar por WhatsApp" } } }
                }
            }
        }
    })
}

pub fn privacy(config: &Config, settings: &Texts) -> Html {
    let page = Page {
        title: "Tratamiento de datos | Tommy Sangría",
        description: "Qué datos pedimos al reservar, para qué los usamos y cómo pedir que los borremos.",
        path: "/privacidad",
        ..Page::default()
    };
    layout(config, settings, page, html! {
        article.wrap.plain.prose {
            h1 { "Tratamiento de datos" }
            p.draft { "Texto provisional. Debe revisarlo y aprobarlo el negocio antes de publicar." }
            h2 { "Qué pedimos y para qué" }
            p { "Al reservar pedimos tu nombre, celular, dirección e indicaciones de entrega. Los usamos solo para preparar, confirmar y entregar tu pedido." }
            h2 { "Con quién los compartimos" }
            p { "Con quien hace la entrega. Si abres WhatsApp desde tu pedido, el resumen viaja por ese servicio y aplican sus condiciones." }
            h2 { "Tus derechos" }
            p { "Según la Ley 1581 de 2012 puedes conocer, corregir o pedir que borremos tus datos. Escríbenos por WhatsApp al número que aparece al final de esta página." }
            h2 { "Qué guarda este sitio en tu dispositivo" }
            p { "Los productos que agregas a tu pedido y una cookie de seguridad para el formulario. Las preguntas del chat no se guardan. No usamos cookies de publicidad ni rastreadores." }
        }
    })
}
