use axum::{
    Extension,
    extract::{Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use maud::{Html, html};

use super::{Fields, Flash, Screen, area, csrf, field, save_button, saved, screen, tick};
use crate::{
    auth::{self, Session},
    db,
    error::AppError,
    order,
    state::AppState,
};

const FLAGS: [&str; 3] = ["close_whatsapp", "close_transfer", "chat_enabled"];

fn view(s: &Session, value: impl Fn(&str) -> String, flash: Option<u8>, problems: &[String]) -> Html {
    let on = |k: &str| value(k) == "1";
    screen(s, Screen { title: "Pagos y WhatsApp", section: "/admin/ajustes", flash, problems }, html! {
        form.sheet method="post" action="/admin/ajustes" {
            (csrf(s))
            fieldset {
                legend { "Contacto" }
                (field("Número de WhatsApp", "whatsapp", &value("whatsapp"), 24, true, "Con indicativo, por ejemplo +57 315 301 0007. Aquí llegan los pedidos y el chat."))
                (field("Usuario de Instagram", "instagram", &value("instagram"), 30, false, "Sin la arroba."))
            }
            fieldset {
                legend { "Cómo se cierra un pedido" }
                (tick("Enviar el resumen por WhatsApp", "close_whatsapp", on("close_whatsapp")))
                (tick("Mostrar los datos para transferir", "close_transfer", on("close_transfer")))
            }
            fieldset {
                legend { "Transferencia" }
                p.hint { "Estos datos los ve cada cliente después de reservar. Usa una llave alfanumérica para no publicar tu cédula ni tu celular." }
                (field("Llave Bre-B", "breb_key", &value("breb_key"), 92, false, "Por ejemplo @tommysangria. Si la dejas vacía, el cliente verá que le enviarás los datos."))
                (field("Titular de la cuenta", "breb_holder", &value("breb_holder"), 80, false, "Para que el cliente confirme a quién le transfiere."))
                (area("Otros datos de transferencia", "transfer_info", &value("transfer_info"), 300, false, "Por ejemplo banco, tipo y número de cuenta."))
            }
            fieldset {
                legend { "Chat y aviso superior" }
                (tick("Mostrar el chat en la página", "chat_enabled", on("chat_enabled")))
                (field("Saludo del chat", "chat_greeting", &value("chat_greeting"), 160, true, ""))
                (field("Aviso en la franja naranja", "demo_notice", &value("demo_notice"), 120, false, "Déjalo vacío para quitar la franja."))
            }
            (save_button())
        }
    })
}

pub async fn page(State(app): State<AppState>, Extension(s): Extension<Session>, Query(q): Query<Flash>) -> Result<Html, AppError> {
    let (settings, content) = tokio::try_join!(db::settings(&app.db), db::content(&app.db))?;
    let value = |k: &str| match k {
        "whatsapp" => format!("+{}", settings.get(k)),
        "chat_greeting" => content.get(k).to_owned(),
        _ => settings.get(k).to_owned(),
    };
    Ok(view(&s, value, q.ok, &[]))
}

pub async fn save(State(app): State<AppState>, f: Fields) -> Result<Response, AppError> {
    let mut bad = Vec::new();
    let instagram = f.line("instagram", "Usuario de Instagram", 0, 30, &mut bad).trim_start_matches('@').to_owned();
    let key = f.line("breb_key", "Llave Bre-B", 0, 92, &mut bad);
    let greeting = f.line("chat_greeting", "Saludo del chat", 1, 160, &mut bad);
    let mut values = vec![
        ("breb_holder", f.line("breb_holder", "Titular", 0, 80, &mut bad)),
        ("transfer_info", f.text("transfer_info", "Otros datos", 0, 300, &mut bad)),
        ("demo_notice", f.line("demo_notice", "Aviso", 0, 120, &mut bad)),
    ];
    match order::phone(f.get("whatsapp")) {
        Some(p) => values.push(("whatsapp", p.trim_start_matches('+').to_owned())),
        None => bad.push("Revisa el número de WhatsApp. Escríbelo con indicativo, por ejemplo +57 315 301 0007.".into()),
    }
    if !instagram.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_') {
        bad.push("El usuario de Instagram solo lleva letras, números, punto y guion bajo.".into());
    }
    if key.contains(char::is_whitespace) {
        bad.push("La llave Bre-B no lleva espacios.".into());
    }
    if !f.on("close_whatsapp") && !f.on("close_transfer") {
        bad.push("Deja activa al menos una forma de cerrar el pedido.".into());
    }
    if !bad.is_empty() {
        return Ok((StatusCode::UNPROCESSABLE_ENTITY, view(&f.session, |k| f.get(k).to_owned(), None, &bad)).into_response());
    }
    values.push(("instagram", instagram));
    values.push(("breb_key", key));
    values.extend(FLAGS.map(|k| (k, if f.on(k) { "1" } else { "0" }.to_owned())));

    let mut tx = app.db.begin_with("BEGIN IMMEDIATE").await?;
    let mut changed = Vec::new();
    for (k, v) in &values {
        let r = sqlx::query!("UPDATE settings SET value = ? WHERE key = ? AND value <> ?", v, k, v).execute(&mut *tx).await?;
        if r.rows_affected() > 0 {
            changed.push(match *k {
                "whatsapp" => "número de WhatsApp",
                "breb_key" | "breb_holder" | "transfer_info" => "datos de transferencia",
                "instagram" => "Instagram",
                "demo_notice" => "aviso superior",
                _ => "opciones de cierre o chat",
            });
        }
    }
    sqlx::query!("UPDATE content_blocks SET value = ? WHERE key = 'chat_greeting'", greeting).execute(&mut *tx).await?;
    tx.commit().await?;
    changed.dedup();
    // Queda registro de quién tocó los datos de pago: es lo primero que cambiaría un intruso.
    if !changed.is_empty() {
        auth::audit(&app.db, &f.session.username, &format!("Cambió ajustes: {}", changed.join(", "))).await?;
    }
    Ok(saved("/admin/ajustes"))
}
