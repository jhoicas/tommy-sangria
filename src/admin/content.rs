use axum::{
    Extension,
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use maud::{Html, html};

use super::{Fields, Flash, Problems, Screen, area, csrf, field, save_button, saved, screen, tick};
use crate::{
    auth::{self, Session},
    db::{self, Category},
    error::AppError,
    format::parse_iso,
    state::AppState,
};

/// (clave, nombre visible, máximo, es párrafo)
type Block = (&'static str, &'static str, usize, bool);
const GROUPS: [(&str, &[Block]); 5] = [
    ("Portada", &[("hero_title", "Título", 80, false), ("hero_text", "Texto", 300, true)]),
    ("Sangrías", &[("sangria_title", "Título de la sección", 80, false), ("sangria_text", "Texto de la sección", 200, true)]),
    ("Otras secciones", &[("extras_title", "Título de tablas y regalos", 80, false), ("how_title", "Título de cómo reservar", 80, false)]),
    ("Cierre", &[("final_title", "Título", 80, false), ("final_text", "Texto", 300, true)]),
    ("Tratamiento de datos", &[("privacy_text", "Texto de la página de privacidad", 8000, true)]),
];

async fn cats(app: &AppState) -> Result<Vec<Category>, AppError> {
    Ok(sqlx::query_as!(Category, "SELECT id, slug, name, intro FROM categories ORDER BY position, id").fetch_all(&app.db).await?)
}

fn texts_view(s: &Session, value: impl Fn(&str) -> String, cats: &[Category], flash: Option<u8>, problems: &[String]) -> Html {
    screen(s, Screen { title: "Textos de la página", section: "/admin/textos", flash, problems }, html! {
        form.sheet method="post" action="/admin/textos" {
            (csrf(s))
            @for (title, blocks) in GROUPS {
                fieldset {
                    legend { (title) }
                    @for (key, label, max, long) in blocks {
                        @if *long { (area(label, key, &value(key), *max, true, if *key == "privacy_text" { "Cada renglón es un párrafo. Empieza un renglón con ## para que sea un título." } else { "" })) } @else { (field(label, key, &value(key), *max, true, "")) }
                    }
                }
            }
            fieldset {
                legend { "Categorías" }
                @for c in cats {
                    (field(&format!("Nombre de «{}»", c.slug), &format!("cat{}_nombre", c.id), &c.name, 60, true, ""))
                    (field("Frase", &format!("cat{}_frase", c.id), &c.intro, 160, true, ""))
                }
            }
            (save_button())
        }
    })
}

pub async fn texts(State(app): State<AppState>, Extension(s): Extension<Session>, Query(q): Query<Flash>) -> Result<Html, AppError> {
    let content = db::content(&app.db).await?;
    Ok(texts_view(&s, |k| content.get(k).to_owned(), &cats(&app).await?, q.ok, &[]))
}

pub async fn save_texts(State(app): State<AppState>, f: Fields) -> Result<Response, AppError> {
    let mut bad = Vec::new();
    let mut values = Vec::new();
    for (key, label, max, long) in GROUPS.iter().flat_map(|(_, b)| b.iter()) {
        let v = if *long { f.text(key, label, 1, *max, &mut bad) } else { f.line(key, label, 1, *max, &mut bad) };
        values.push((*key, v));
    }
    let mut list = cats(&app).await?;
    for c in &mut list {
        c.name = f.line(&format!("cat{}_nombre", c.id), "Nombre de la categoría", 1, 60, &mut bad);
        c.intro = f.line(&format!("cat{}_frase", c.id), "Frase de la categoría", 1, 160, &mut bad);
    }
    if !bad.is_empty() {
        return Ok((StatusCode::UNPROCESSABLE_ENTITY, texts_view(&f.session, |k| f.get(k).to_owned(), &list, None, &bad)).into_response());
    }
    let mut tx = app.db.begin_with("BEGIN IMMEDIATE").await?;
    for (k, v) in &values {
        sqlx::query!("UPDATE content_blocks SET value = ? WHERE key = ?", v, k).execute(&mut *tx).await?;
    }
    for c in &list {
        sqlx::query!("UPDATE categories SET name = ?, intro = ? WHERE id = ?", c.name, c.intro, c.id).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    auth::audit(&app.db, &f.session.username, "Cambió los textos de la página").await?;
    Ok(saved("/admin/textos"))
}

#[derive(Default)]
struct Banner {
    id: Option<i64>,
    title: String,
    body: String,
    link_label: String,
    link_path: String,
    starts_on: String,
    ends_on: String,
    active: bool,
}

pub async fn banners(State(app): State<AppState>, Extension(s): Extension<Session>, Query(q): Query<Flash>) -> Result<Html, AppError> {
    let rows = sqlx::query!(r#"SELECT id, title, starts_on, ends_on, active AS "active: bool" FROM banners ORDER BY id DESC"#)
        .fetch_all(&app.db)
        .await?;
    Ok(screen(&s, Screen { title: "Avisos", section: "/admin/avisos", flash: q.ok, problems: &[] }, html! {
        p { "Un aviso aparece destacado en la portada, antes de las sangrías. Sirve para promociones o fechas especiales." }
        p.actions { a.btn href="/admin/avisos/nuevo" { "Crear aviso" } }
        ul.rows {
            @for r in &rows {
                li { a.row href={ "/admin/avisos/" (r.id) } {
                    span.row-main { strong { (r.title) } small {
                        @if r.starts_on.is_empty() && r.ends_on.is_empty() { "Sin fechas" } @else { (r.starts_on) " a " (if r.ends_on.is_empty() { "sin límite" } else { &r.ends_on }) }
                    } }
                    @if !r.active { span.tag.tag-cancelado { "Pausado" } }
                } }
            }
        }
    }))
}

fn banner_form(s: &Session, b: &Banner, flash: Option<u8>, problems: &[String]) -> Html {
    let action = b.id.map_or("/admin/avisos/nuevo".to_owned(), |id| format!("/admin/avisos/{id}"));
    screen(s, Screen { title: if b.id.is_some() { "Editar aviso" } else { "Aviso nuevo" }, section: "/admin/avisos", flash, problems }, html! {
        form.sheet method="post" action=(action) {
            (csrf(s))
            (field("Título", "titulo", &b.title, 80, true, ""))
            (area("Texto", "texto", &b.body, 240, true, ""))
            (field("Texto del botón", "boton", &b.link_label, 30, true, "Por ejemplo: Reservar"))
            (field("A dónde lleva", "destino", &b.link_path, 120, true, "Una dirección de esta página, por ejemplo /reservar o /producto/sangria-tinta"))
            div.two {
                div.field { label for="desde" { "Desde (opcional)" } input id="desde" name="desde" type="date" value=(b.starts_on); }
                div.field { label for="hasta" { "Hasta (opcional)" } input id="hasta" name="hasta" type="date" value=(b.ends_on); }
            }
            (tick("Mostrar en la página", "activo", b.active))
            (save_button())
        }
        @if let Some(id) = b.id {
            form method="post" action={ "/admin/avisos/" (id) "/borrar" } data-confirm="¿Borrar este aviso?" { (csrf(s)) button.link type="submit" { "Borrar aviso" } }
        }
    })
}

pub async fn new_banner(Extension(s): Extension<Session>) -> Html {
    let b = Banner { active: true, link_label: "Reservar".into(), link_path: "/reservar".into(), ..Banner::default() };
    banner_form(&s, &b, None, &[])
}

pub async fn edit_banner(State(app): State<AppState>, Extension(s): Extension<Session>, Path(id): Path<i64>, Query(q): Query<Flash>) -> Result<Html, AppError> {
    let r = sqlx::query!(
        r#"SELECT title, body, link_label, link_path, starts_on, ends_on, active AS "active: bool" FROM banners WHERE id = ?"#,
        id
    )
    .fetch_optional(&app.db)
    .await?
    .ok_or(AppError::NotFound)?;
    let b = Banner {
        id: Some(id), title: r.title, body: r.body, link_label: r.link_label, link_path: r.link_path,
        starts_on: r.starts_on, ends_on: r.ends_on, active: r.active,
    };
    Ok(banner_form(&s, &b, q.ok, &[]))
}

/// Solo rutas de este sitio: ni `https://otro`, ni `//otro`, ni `javascript:`.
fn internal_path(p: &str) -> bool {
    p.starts_with('/')
        && !p.starts_with("//")
        && p.bytes().all(|b| b.is_ascii_alphanumeric() || b"/-_#?=&".contains(&b))
}

fn parse_banner(f: &Fields, id: Option<i64>) -> (Banner, Problems) {
    let mut bad = Vec::new();
    let b = Banner {
        id,
        title: f.line("titulo", "Título", 2, 80, &mut bad),
        body: f.text("texto", "Texto", 2, 240, &mut bad),
        link_label: f.line("boton", "Texto del botón", 2, 30, &mut bad),
        link_path: f.line("destino", "A dónde lleva", 1, 120, &mut bad),
        starts_on: f.get("desde").trim().to_owned(),
        ends_on: f.get("hasta").trim().to_owned(),
        active: f.on("activo"),
    };
    if !internal_path(&b.link_path) {
        bad.push("«A dónde lleva» debe ser una dirección de esta página que empiece con /, por ejemplo /reservar.".into());
    }
    if [&b.starts_on, &b.ends_on].iter().any(|d| !d.is_empty() && parse_iso(d).is_none()) {
        bad.push("Revisa las fechas del aviso.".into());
    } else if !b.starts_on.is_empty() && !b.ends_on.is_empty() && b.ends_on < b.starts_on {
        bad.push("La fecha final es anterior a la inicial.".into());
    }
    (b, bad)
}

pub async fn create_banner(State(app): State<AppState>, f: Fields) -> Result<Response, AppError> {
    let (b, bad) = parse_banner(&f, None);
    if !bad.is_empty() {
        return Ok((StatusCode::UNPROCESSABLE_ENTITY, banner_form(&f.session, &b, None, &bad)).into_response());
    }
    sqlx::query!(
        "INSERT INTO banners (title, body, link_label, link_path, starts_on, ends_on, active) VALUES (?, ?, ?, ?, ?, ?, ?)",
        b.title, b.body, b.link_label, b.link_path, b.starts_on, b.ends_on, b.active
    )
    .execute(&app.db)
    .await?;
    auth::audit(&app.db, &f.session.username, &format!("Creó el aviso {}", b.title)).await?;
    Ok(saved("/admin/avisos"))
}

pub async fn update_banner(State(app): State<AppState>, Path(id): Path<i64>, f: Fields) -> Result<Response, AppError> {
    let (b, bad) = parse_banner(&f, Some(id));
    if !bad.is_empty() {
        return Ok((StatusCode::UNPROCESSABLE_ENTITY, banner_form(&f.session, &b, None, &bad)).into_response());
    }
    let n = sqlx::query!(
        "UPDATE banners SET title = ?, body = ?, link_label = ?, link_path = ?, starts_on = ?, ends_on = ?, active = ? WHERE id = ?",
        b.title, b.body, b.link_label, b.link_path, b.starts_on, b.ends_on, b.active, id
    )
    .execute(&app.db)
    .await?
    .rows_affected();
    if n == 0 {
        return Err(AppError::NotFound);
    }
    auth::audit(&app.db, &f.session.username, &format!("Cambió el aviso {}", b.title)).await?;
    Ok(saved(&format!("/admin/avisos/{id}")))
}

pub async fn delete_banner(State(app): State<AppState>, Path(id): Path<i64>, f: Fields) -> Result<Response, AppError> {
    sqlx::query!("DELETE FROM banners WHERE id = ?", id).execute(&app.db).await?;
    auth::audit(&app.db, &f.session.username, "Borró un aviso").await?;
    Ok(saved("/admin/avisos"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_internal_links() {
        assert!(super::internal_path("/producto/sangria-tinta") && super::internal_path("/catalogo#tablas"));
        for bad in ["https://malo.example", "//malo.example", "javascript:alert(1)", "/\\malo.example", ""] {
            assert!(!super::internal_path(bad), "{bad}");
        }
    }
}
