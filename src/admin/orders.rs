use axum::{
    Extension,
    extract::{Path, Query, State},
    response::Response,
};
use maud::{Html, html};
use serde::Deserialize;

use super::{Fields, Flash, Screen, csrf, saved, screen};
use crate::{
    auth::{self, Session},
    error::AppError,
    format::{cop, local_time, long_date, parse_iso, whatsapp_link},
    order,
    state::AppState,
};

const STATUSES: [(&str, &str); 5] = [
    ("nuevo", "Nuevo"),
    ("confirmado", "Confirmado"),
    ("pagado", "Pagado"),
    ("entregado", "Entregado"),
    ("cancelado", "Cancelado"),
];

fn status_label(s: &str) -> &str {
    STATUSES.iter().find(|(k, _)| *k == s).map_or(s, |(_, l)| l)
}

#[derive(Deserialize)]
pub struct Filter {
    ver: Option<String>,
}

pub async fn list(State(app): State<AppState>, Extension(s): Extension<Session>, Query(q): Query<Filter>) -> Result<Html, AppError> {
    let all = q.ver.as_deref() == Some("todos");
    let rows = sqlx::query!(
        "SELECT id, code, status, customer_name, zone_name, delivery_date, slot_label, subtotal_cop, fee_cop
           FROM orders
          WHERE ? OR status NOT IN ('entregado', 'cancelado')
          ORDER BY CASE WHEN ? THEN -id ELSE 0 END, delivery_date, slot_id, id
          LIMIT 300",
        all, all
    )
    .fetch_all(&app.db)
    .await?;
    Ok(screen(&s, Screen { title: "Pedidos", section: "/admin", flash: None, problems: &[] }, html! {
        p.tabs {
            a href="/admin" aria-current=[(!all).then_some("true")] { "Por entregar" }
            a href="/admin?ver=todos" aria-current=[all.then_some("true")] { "Todos" }
        }
        @if rows.is_empty() { p.empty { "No hay pedidos por entregar. Cuando alguien reserve, aparecerá aquí." } }
        ul.rows {
            @for r in &rows {
                li {
                    a.row href={ "/admin/pedidos/" (r.id) } {
                        span.row-main { strong { (r.customer_name) } small { (r.code) ", " (r.zone_name) } }
                        span { (parse_iso(&r.delivery_date).map(long_date).unwrap_or_default()) small { (r.slot_label) } }
                        span { strong { (cop(r.subtotal_cop + r.fee_cop.unwrap_or(0))) } }
                        span class={ "tag tag-" (r.status) } { (status_label(&r.status)) }
                    }
                }
            }
        }
    }))
}

pub async fn detail(State(app): State<AppState>, Extension(s): Extension<Session>, Path(id): Path<i64>, Query(q): Query<Flash>) -> Result<Html, AppError> {
    let row = sqlx::query!("SELECT token, status, created_at FROM orders WHERE id = ?", id)
        .fetch_optional(&app.db)
        .await?
        .ok_or(AppError::NotFound)?;
    let o = order::load(&app.db, &row.token).await?;
    let first = o.name.split(' ').next().unwrap_or_default();
    let message = format!("Hola, {first}. Te escribimos de Tommy Sangría por tu reserva {}.", o.code);
    let title = format!("Pedido {}", o.code);
    Ok(screen(&s, Screen { title: &title, section: "/admin", flash: q.ok, problems: &[] }, html! {
        div.split {
            section.sheet {
                h2 { "Qué lleva" }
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
            }
            section.sheet {
                h2 { "Entrega" }
                dl.pay {
                    dt { "Fecha" } dd { (o.date) ", " (o.slot_label) }
                    dt { "Dirección" } dd { (o.address) ", " (o.zone_name) }
                    dt { "Cliente" } dd { (o.name) ", " (o.phone) }
                    @if !o.notes.is_empty() { dt { "Indicaciones" } dd { (o.notes) } }
                    dt { "Recibido" } dd { (local_time(&row.created_at)) }
                }
                p.actions { a.btn href=(whatsapp_link(&o.phone, &message)) target="_blank" rel="noopener noreferrer" { "Escribir al cliente" } }
            }
        }
        form.sheet method="post" action={ "/admin/pedidos/" (id) } {
            (csrf(&s))
            h2 { "Estado" }
            div.choices.choices-slots {
                @for (key, label) in STATUSES {
                    label.choice { input type="radio" name="estado" value=(key) checked[row.status == key]; span { (label) } }
                }
            }
            p.hint { "Al cancelar, el cupo de esa franja queda libre otra vez." }
            (super::save_button())
        }
    }))
}

pub async fn set_status(State(app): State<AppState>, Path(id): Path<i64>, f: Fields) -> Result<Response, AppError> {
    let status = STATUSES.iter().find(|(k, _)| *k == f.get("estado")).ok_or(AppError::NotFound)?;
    let code = sqlx::query_scalar!("UPDATE orders SET status = ? WHERE id = ? RETURNING code", status.0, id)
        .fetch_optional(&app.db)
        .await?
        .ok_or(AppError::NotFound)?;
    auth::audit(&app.db, &f.session.username, &format!("Pedido {code}: {}", status.1.to_lowercase())).await?;
    Ok(saved(&format!("/admin/pedidos/{id}")))
}
