use maud::{Html, html};

use super::{Page, layout};
use crate::{
    config::Config,
    db::{Catalog, Settings, Zone},
    format::{cop, iso, whatsapp_link},
    order::{Draft, Errors, MAX_QTY, Placed, Rules, Slot},
};

struct Fields<'a>(&'a Errors);

impl Fields<'_> {
    fn has(&self, field: &str) -> bool {
        self.0.iter().any(|(f, _)| *f == field)
    }
    fn invalid(&self, field: &str) -> Option<&'static str> {
        self.has(field).then_some("true")
    }
    fn note(&self, field: &str) -> Html {
        html! {
            p.error id={ "e-" (field) } hidden[!self.has(field)] {
                @for (_, m) in self.0.iter().filter(|(f, _)| *f == field) { span { (m) } " " }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn form(
    config: &Config,
    settings: &Settings,
    catalog: &Catalog,
    zones: &[Zone],
    slots: &[Slot],
    rules: &Rules,
    d: &Draft,
    errors: &Errors,
) -> Html {
    let e = Fields(errors);
    let page = Page {
        title: "Reservar | Tommy Sangría",
        description: "Elige productos, día y franja para reservar tu sangría, tabla o regalo.",
        path: "/reservar",
        noindex: true,
        ..Page::default()
    };
    layout(config, settings, page, html! {
        div.wrap.plain {
            h1 { "Reserva tu pedido" }
            @if !errors.is_empty() {
                div.summary-errors role="alert" tabindex="-1" id="errores" {
                    p { "Revisa estos datos para poder reservar:" }
                    ul { @for (f, m) in errors { li { a href={ "#f-" (f) } { (m) } } } }
                }
            }
            form.booking method="post" action="/reservar" id="reserva" data-errors[!errors.is_empty()] {
                input type="hidden" name="csrf" value=(d.csrf);
                input type="hidden" name="idem" value=(d.idem);
                div.booking-main {
                    fieldset id="f-productos" tabindex="-1" {
                        legend { "Tu pedido" }
                        (e.note("productos"))
                        p.empty hidden { "Todavía no has agregado productos. Escoge la cantidad que quieras de cada uno." }
                        @for c in &catalog.categories {
                            div.pick-group {
                                h3 { (c.name) }
                                @for p in catalog.in_category(&c.slug) {
                                    @for v in &p.variants {
                                        @let q = d.quantities.get(&v.id).map(String::as_str).unwrap_or("0");
                                        div.pick data-id=(v.id) data-price=(v.price_cop) data-name=(p.name) data-label=(v.label) {
                                            label for={ "q" (v.id) } { strong { (p.name) } span { (v.label) ", " (cop(v.price_cop)) } }
                                            div.stepper {
                                                button type="button" data-step="-1" hidden aria-label={ "Quitar una unidad de " (p.name) ", " (v.label) } { "−" }
                                                input id={ "q" (v.id) } name={ "q_" (v.id) } type="number" inputmode="numeric" min="0" max=(MAX_QTY) value=(q) autocomplete="off";
                                                button type="button" data-step="1" hidden aria-label={ "Sumar una unidad de " (p.name) ", " (v.label) } { "+" }
                                            }
                                            @if p.personalizable {
                                                div.pick-note {
                                                    label for={ "n" (v.id) } { "Mensaje para la tarjeta (opcional)" }
                                                    input id={ "n" (v.id) } name={ "n_" (v.id) } type="text" maxlength="200" value=[d.item_notes.get(&v.id)];
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        button.link.more type="button" hidden { "Agregar otros productos" }
                    }
                    fieldset {
                        legend { "Entrega" }
                        div.field {
                            span.label id="l-zona" { "Ciudad" }
                            div.choices role="radiogroup" aria-labelledby="l-zona" id="f-zona" tabindex="-1" {
                                @for z in zones {
                                    label.choice {
                                        input type="radio" name="zona" value=(z.id) required checked[d.zone == z.id.to_string()] data-fee=[z.fee_cop];
                                        span { (z.name) }
                                    }
                                }
                            }
                            (e.note("zona"))
                        }
                        div.field {
                            label for="f-direccion" { "Dirección y barrio" }
                            input id="f-direccion" name="direccion" type="text" required minlength="5" maxlength="160" autocomplete="street-address" value=(d.address) aria-invalid=[e.invalid("direccion")] aria-describedby="e-direccion";
                            (e.note("direccion"))
                        }
                        div.field {
                            label for="f-fecha" { "Fecha de entrega" }
                            input id="f-fecha" name="fecha" type="date" required min=(iso(rules.first)) max=(iso(rules.last)) value=(d.date) aria-invalid=[e.invalid("fecha")] aria-describedby="e-fecha";
                            (e.note("fecha"))
                        }
                        div.field {
                            span.label id="l-franja" { "Franja" }
                            div.choices.choices-slots role="radiogroup" aria-labelledby="l-franja" id="f-franja" tabindex="-1" {
                                @for s in slots {
                                    label.choice {
                                        input type="radio" name="franja" value=(s.id) required checked[s.open && d.slot == s.id.to_string()] disabled[!s.open];
                                        span { (s.label) small.full { "Sin cupo" } }
                                    }
                                }
                            }
                            (e.note("franja"))
                        }
                    }
                    fieldset {
                        legend { "Tus datos" }
                        div.two {
                            div.field {
                                label for="f-nombre" { "Nombre" }
                                input id="f-nombre" name="nombre" type="text" required minlength="2" maxlength="80" autocomplete="name" value=(d.name) aria-invalid=[e.invalid("nombre")] aria-describedby="e-nombre";
                                (e.note("nombre"))
                            }
                            div.field {
                                label for="f-celular" { "Celular" }
                                input id="f-celular" name="celular" type="tel" required maxlength="24" autocomplete="tel" value=(d.phone) aria-invalid=[e.invalid("celular")] aria-describedby="e-celular";
                                (e.note("celular"))
                            }
                        }
                        div.field {
                            label for="f-notas" { "Indicaciones para la entrega (opcional)" }
                            textarea id="f-notas" name="notas" rows="3" maxlength="300" { (d.notes) }
                            (e.note("notas"))
                        }
                        div.field {
                            label.check { input id="f-mayor" type="checkbox" name="mayor" value="si" required checked[d.adult]; span { "Tengo 18 años o más." } }
                            (e.note("mayor"))
                        }
                        div.field {
                            label.check { input id="f-datos" type="checkbox" name="datos" value="si" required checked[d.consent]; span { "Autorizo el uso de estos datos para gestionar mi pedido, según el " a href="/privacidad" target="_blank" { "tratamiento de datos" } "." } }
                            (e.note("datos"))
                        }
                    }
                }
                aside.booking-side aria-label="Resumen" {
                    h2 { "Resumen" }
                    ul.sum-lines {}
                    p.sum-total hidden { span { "Total sin domicilio" } strong {} }
                    p.hint { "El valor del domicilio se confirma según tu dirección. En el siguiente paso eliges cómo cerrar el pedido." }
                    button.btn.btn-wide type="submit" { "Reservar" }
                }
            }
        }
    })
}

pub fn placed(config: &Config, settings: &Settings, o: &Placed) -> Html {
    let page = Page {
        title: "Tu reserva | Tommy Sangría",
        description: "Resumen de tu reserva.",
        path: "/reservar",
        noindex: true,
        ..Page::default()
    };
    let transfer = settings.on("close_transfer");
    // Si por error se apagan las dos opciones, WhatsApp queda como salida.
    let whatsapp = settings.on("close_whatsapp") || !transfer;
    let key = settings.get("breb_key");
    let bank = settings.get("transfer_info");
    layout(config, settings, page, html! {
        div.wrap.plain.placed data-clear-cart {
            h1 { "Guardamos tu reserva" }
            p.lead { "Tu código es " strong.code { (o.code) } ". Falta un paso para confirmarla." }
            div.placed-grid {
                div {
                    @if whatsapp {
                        section.close-card {
                            h2 { "Confirma por WhatsApp" }
                            p { "Abrimos el chat con el resumen escrito. Solo tienes que tocar enviar." }
                            a.btn href=(whatsapp_link(settings.get("whatsapp"), &o.whatsapp_message())) rel="noopener noreferrer" target="_blank" { "Enviar por WhatsApp" }
                        }
                    }
                    @if transfer {
                        section.close-card {
                            h2 { "Paga por transferencia" }
                            @if key.is_empty() && bank.is_empty() {
                                p { "Te enviaremos los datos para transferir cuando confirmemos tu reserva y el valor del domicilio." }
                            } @else {
                                @if o.fee_cop.is_none() { p { "Espera a que te confirmemos el domicilio antes de transferir." } }
                                dl.pay {
                                    @if !key.is_empty() {
                                        dt { "Llave Bre-B" }
                                        dd { span.key { (key) } button.btn.btn-small type="button" hidden data-copy=(key) { "Copiar llave" } }
                                        @if !settings.get("breb_holder").is_empty() { dt { "A nombre de" } dd { (settings.get("breb_holder")) } }
                                    }
                                    @if !bank.is_empty() { dt { "Otros datos" } dd { (bank) } }
                                    dt { "Referencia" } dd { (o.code) }
                                }
                                p.hint { "Verifica el nombre del titular en tu banco antes de confirmar. Revisamos cada pago a mano." }
                            }
                        }
                    }
                }
                section.receipt aria-labelledby="t-resumen" {
                    h2 id="t-resumen" { "Resumen" }
                    ul.sum-lines {
                        @for i in &o.items {
                            li {
                                span { (i.quantity) " x " (i.product_name) small { (i.variant_label) } @if !i.note.is_empty() { small { "Mensaje: " (i.note) } } }
                                span { (cop(i.unit_price_cop * i.quantity)) }
                            }
                        }
                        @if let Some(fee) = o.fee_cop { li { span { "Domicilio" } span { (cop(fee)) } } }
                    }
                    p.sum-total { span { @if o.fee_cop.is_some() { "Total" } @else { "Total sin domicilio" } } strong { (cop(o.total())) } }
                    dl.pay {
                        dt { "Entrega" } dd { (o.date) ", " (o.slot_label) }
                        dt { "Dirección" } dd { (o.address) ", " (o.zone_name) }
                        dt { "A nombre de" } dd { (o.name) ", " (o.phone) }
                        @if !o.notes.is_empty() { dt { "Indicaciones" } dd { (o.notes) } }
                    }
                }
            }
            p.hint { "Guarda esta página: quien tenga el enlace puede ver tu reserva, así que no lo publiques." }
        }
    })
}
