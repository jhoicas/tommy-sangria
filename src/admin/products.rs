use axum::{
    Extension,
    extract::{Multipart, Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use maud::{Html, html};

use super::{Fields, Flash, Problems, Screen, area, csrf, field, number, save_button, saved, screen, tick};
use crate::{
    art,
    auth::{self, Session},
    db::Category,
    error::AppError,
    format::{cop, parse_cop},
    photos, security,
    state::AppState,
};

/// Presentaciones nuevas que ofrece el formulario además de las existentes.
const BLANK: usize = 2;

const ARTS: [(&str, &str); 7] = [
    ("botella-tinta", "Botella tinta"),
    ("botella-blanca", "Botella blanca"),
    ("botella-rosada", "Botella rosada"),
    ("tabla", "Tabla pequeña"),
    ("tabla-grande", "Tabla grande"),
    ("caja", "Caja de regalo"),
    ("caja-grande", "Caja de regalo grande"),
];

#[derive(Default)]
struct Variant {
    id: Option<i64>,
    label: String,
    price: String,
    active: bool,
}

#[derive(Default)]
struct Model {
    id: Option<i64>,
    category_id: i64,
    name: String,
    summary: String,
    description: String,
    art: String,
    alcoholic: bool,
    personalizable: bool,
    active: bool,
    position: i64,
    image_id: Option<String>,
    variants: Vec<Variant>,
}

async fn categories(app: &AppState) -> Result<Vec<Category>, AppError> {
    Ok(sqlx::query_as!(Category, "SELECT id, slug, name, intro FROM categories ORDER BY position, id").fetch_all(&app.db).await?)
}

pub async fn list(State(app): State<AppState>, Extension(s): Extension<Session>, Query(q): Query<Flash>) -> Result<Html, AppError> {
    let rows = sqlx::query!(
        r#"SELECT p.id, p.name, p.art, p.image_id, p.active AS "active: bool", c.name AS category,
                  (SELECT MIN(price_cop) FROM product_variants v WHERE v.product_id = p.id AND v.active = 1) AS "price: i64"
             FROM products p JOIN categories c ON c.id = p.category_id
            ORDER BY c.position, p.position, p.id"#
    )
    .fetch_all(&app.db)
    .await?;
    Ok(screen(&s, Screen { title: "Productos", section: "/admin/productos", flash: q.ok, problems: &[] }, html! {
        p.actions { a.btn href="/admin/productos/nuevo" { "Crear producto" } }
        ul.rows {
            @for r in &rows {
                li.product-row {
                    a.row href={ "/admin/productos/" (r.id) } {
                        span.thumb { (picture(r.image_id.as_deref(), &r.art)) }
                        span.row-main { strong { (r.name) } small { (r.category) } }
                        span { @if let Some(p) = r.price { "Desde " (cop(p)) } @else { "Sin precio activo" } }
                        @if !r.active { span.tag.tag-cancelado { "Pausado" } }
                    }
                    form method="post" action={ "/admin/productos/" (r.id) "/estado" } {
                        (csrf(&s))
                        button.link type="submit" aria-label={ (if r.active { "Pausar " } else { "Activar " }) (r.name) } { (if r.active { "Pausar" } else { "Activar" }) }
                    }
                }
            }
        }
    }))
}

fn picture(image: Option<&str>, key: &str) -> Html {
    html! {
        @if let Some(id) = image { img src={ "/foto/" (id) "/s" } alt="" loading="lazy"; } @else { (art::product(key)) }
    }
}

fn form(s: &Session, m: &Model, cats: &[Category], flash: Option<u8>, problems: &[String]) -> Html {
    let title = if m.id.is_some() { m.name.as_str() } else { "Producto nuevo" };
    let action = m.id.map_or("/admin/productos/nuevo".to_owned(), |id| format!("/admin/productos/{id}"));
    screen(s, Screen { title, section: "/admin/productos", flash, problems }, html! {
        form.sheet method="post" action=(action) {
            (csrf(s))
            (field("Nombre", "nombre", &m.name, 80, true, ""))
            div.field {
                label for="categoria" { "Categoría" }
                select id="categoria" name="categoria" { @for c in cats { option value=(c.id) selected[c.id == m.category_id] { (c.name) } } }
            }
            (field("Resumen", "resumen", &m.summary, 120, true, "Una frase corta. Se ve en el catálogo."))
            (area("Descripción", "descripcion", &m.description, 1000, true, "Se ve en la página del producto y en buscadores."))
            fieldset {
                legend { "Tamaños y precios" }
                p.hint { "Escribe el precio en pesos, por ejemplo 45.000. Para borrar una presentación, deja su nombre vacío." }
                @for (i, v) in m.variants.iter().enumerate() {
                    div.variant {
                        input type="hidden" name={ "v" (i) "_id" } value=[v.id];
                        div.field { label for={ "v" (i) "_nombre" } { "Presentación " (i + 1) } input id={ "v" (i) "_nombre" } name={ "v" (i) "_nombre" } type="text" maxlength="60" value=(v.label); }
                        div.field.short { label for={ "v" (i) "_precio" } { "Precio" } input id={ "v" (i) "_precio" } name={ "v" (i) "_precio" } type="text" inputmode="numeric" maxlength="14" value=(v.price); }
                        (tick("A la venta", &format!("v{i}_activa"), v.active))
                    }
                }
            }
            fieldset {
                legend { "Opciones" }
                (tick("Mostrar en la página", "activo", m.active))
                (tick("Contiene alcohol", "alcohol", m.alcoholic))
                (tick("Permite escribir un mensaje para la tarjeta", "personalizable", m.personalizable))
            }
            (number("Orden dentro de la categoría", "orden", m.position, 0, 999))
            div.field {
                label for="dibujo" { "Dibujo mientras no haya foto" }
                select id="dibujo" name="dibujo" { @for (key, label) in ARTS { option value=(key) selected[key == m.art] { (label) } } }
            }
            (save_button())
        }
        @if let Some(id) = m.id {
            section.sheet {
                h2 { "Foto" }
                div.photo-now { (picture(m.image_id.as_deref(), &m.art)) }
                form method="post" action={ "/admin/productos/" (id) "/foto" } enctype="multipart/form-data" {
                    (csrf(s))
                    div.field {
                        label for="foto" { (if m.image_id.is_some() { "Cambiar foto" } else { "Subir foto" }) }
                        input id="foto" name="foto" type="file" accept="image/jpeg,image/png,image/webp" required;
                        p.hint { "JPG, PNG o WebP de hasta 10 MB. La reducimos y quitamos la ubicación automáticamente. Los cambios sin guardar de arriba se pierden al subirla." }
                    }
                    p.actions { button.btn type="submit" { "Subir foto" } }
                }
                @if m.image_id.is_some() {
                    form method="post" action={ "/admin/productos/" (id) "/foto/quitar" } data-confirm="¿Quitar la foto de este producto?" { (csrf(s)) button.link type="submit" { "Quitar foto" } }
                }
            }
        } @else { p.hint { "Podrás subir la foto después de guardar." } }
    })
}

fn pad(variants: &mut Vec<Variant>) {
    for _ in 0..BLANK {
        variants.push(Variant { active: true, ..Variant::default() });
    }
}

pub async fn new(State(app): State<AppState>, Extension(s): Extension<Session>) -> Result<Html, AppError> {
    let mut m = Model { active: true, art: "botella-tinta".into(), category_id: 1, ..Model::default() };
    pad(&mut m.variants);
    Ok(form(&s, &m, &categories(&app).await?, None, &[]))
}

async fn load(app: &AppState, id: i64) -> Result<Model, AppError> {
    let p = sqlx::query!(
        r#"SELECT category_id, name, summary, description, art, position, image_id, alcoholic AS "alcoholic: bool",
                  personalizable AS "personalizable: bool", active AS "active: bool" FROM products WHERE id = ?"#,
        id
    )
    .fetch_optional(&app.db)
    .await?
    .ok_or(AppError::NotFound)?;
    let rows = sqlx::query!(
        r#"SELECT id, label, price_cop, active AS "active: bool" FROM product_variants WHERE product_id = ? ORDER BY position, id"#,
        id
    )
    .fetch_all(&app.db)
    .await?;
    let mut variants: Vec<Variant> = rows
        .into_iter()
        .map(|v| Variant { id: Some(v.id), label: v.label, price: cop(v.price_cop).replace('$', ""), active: v.active })
        .collect();
    pad(&mut variants);
    Ok(Model {
        id: Some(id),
        category_id: p.category_id,
        name: p.name,
        summary: p.summary,
        description: p.description,
        art: p.art,
        alcoholic: p.alcoholic,
        personalizable: p.personalizable,
        active: p.active,
        position: p.position,
        image_id: p.image_id,
        variants,
    })
}

pub async fn edit(State(app): State<AppState>, Extension(s): Extension<Session>, Path(id): Path<i64>, Query(q): Query<Flash>) -> Result<Html, AppError> {
    Ok(form(&s, &load(&app, id).await?, &categories(&app).await?, q.ok, &[]))
}

fn parse(f: &Fields, cats: &[Category]) -> (Model, Vec<i64>, Problems) {
    let mut bad = Vec::new();
    let mut prices = Vec::new();
    let mut m = Model {
        name: f.line("nombre", "Nombre", 2, 80, &mut bad),
        summary: f.line("resumen", "Resumen", 2, 120, &mut bad),
        description: f.text("descripcion", "Descripción", 2, 1000, &mut bad),
        art: ARTS.iter().find(|(k, _)| *k == f.get("dibujo")).map_or("botella-tinta", |(k, _)| k).to_owned(),
        alcoholic: f.on("alcohol"),
        personalizable: f.on("personalizable"),
        active: f.on("activo"),
        position: f.int("orden", "Orden", 0, 999, &mut bad),
        ..Model::default()
    };
    match cats.iter().find(|c| c.id.to_string() == f.get("categoria")) {
        Some(c) => m.category_id = c.id,
        None => bad.push("Elige una categoría.".into()),
    }
    for i in 0..30 {
        let get = |k: &str| f.get(&format!("v{i}_{k}"));
        let (label, price) = (get("nombre"), get("precio"));
        if label.trim().is_empty() {
            if !price.trim().is_empty() && get("id").is_empty() {
                bad.push(format!("Ponle nombre a la presentación {}.", i + 1));
                prices.push(0);
                m.variants.push(Variant { price: price.to_owned(), active: true, ..Variant::default() });
            }
            continue;
        }
        let label = f.line(&format!("v{i}_nombre"), "Presentación", 1, 60, &mut bad);
        let value = parse_cop(price);
        if value.is_none_or(|v| v == 0) {
            bad.push(format!("Revisa el precio de «{label}». Escríbelo en pesos, por ejemplo 45.000."));
        }
        prices.push(value.unwrap_or(0));
        m.variants.push(Variant { id: get("id").parse().ok(), label, price: price.to_owned(), active: get("activa") == "1" });
    }
    if m.variants.is_empty() {
        bad.push("Agrega al menos una presentación con su precio.".into());
    }
    (m, prices, bad)
}

/// Dirección legible y estable: `sangria-de-mango`. No cambia al editar el nombre, para no romper enlaces.
fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.to_lowercase().chars() {
        let c = match c {
            'á' => 'a', 'é' => 'e', 'í' => 'i', 'ó' => 'o', 'ú' | 'ü' => 'u', 'ñ' => 'n', c => c,
        };
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let out = out.trim_end_matches('-');
    if out.is_empty() { "producto".into() } else { out.into() }
}

async fn store(app: &AppState, f: &Fields, id: Option<i64>) -> Result<Response, AppError> {
    let cats = categories(app).await?;
    let (mut m, prices, bad) = parse(f, &cats);
    if !bad.is_empty() {
        m.id = id;
        if let Some(id) = id {
            m.image_id = sqlx::query_scalar!("SELECT image_id FROM products WHERE id = ?", id).fetch_optional(&app.db).await?.flatten();
        }
        pad(&mut m.variants);
        return Ok((StatusCode::UNPROCESSABLE_ENTITY, form(&f.session, &m, &cats, None, &bad)).into_response());
    }
    let mut tx = app.db.begin_with("BEGIN IMMEDIATE").await?;
    let id = match id {
        Some(id) => {
            let n = sqlx::query!(
                "UPDATE products SET category_id = ?, name = ?, summary = ?, description = ?, art = ?, alcoholic = ?,
                        personalizable = ?, active = ?, position = ? WHERE id = ?",
                m.category_id, m.name, m.summary, m.description, m.art, m.alcoholic, m.personalizable, m.active, m.position, id
            )
            .execute(&mut *tx)
            .await?
            .rows_affected();
            if n == 0 {
                return Err(AppError::NotFound);
            }
            id
        }
        None => {
            let base = slug(&m.name);
            let mut free = base.clone();
            for n in 2.. {
                if sqlx::query_scalar!("SELECT id FROM products WHERE slug = ?", free).fetch_optional(&mut *tx).await?.is_none() {
                    break;
                }
                free = format!("{base}-{n}");
            }
            sqlx::query!(
                "INSERT INTO products (category_id, slug, name, summary, description, art, alcoholic, personalizable, active, position)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                m.category_id, free, m.name, m.summary, m.description, m.art, m.alcoholic, m.personalizable, m.active, m.position
            )
            .execute(&mut *tx)
            .await?
            .last_insert_rowid()
        }
    };
    let before = sqlx::query_scalar!("SELECT id FROM product_variants WHERE product_id = ?", id).fetch_all(&mut *tx).await?;
    for old in before.iter().filter(|o| !m.variants.iter().any(|v| v.id == Some(**o))) {
        sqlx::query!("DELETE FROM product_variants WHERE id = ?", old).execute(&mut *tx).await?;
    }
    for (pos, (v, price)) in m.variants.iter().zip(&prices).enumerate() {
        let pos = i64::try_from(pos).unwrap_or(0);
        match v.id.filter(|v| before.contains(v)) {
            Some(vid) => {
                sqlx::query!("UPDATE product_variants SET label = ?, price_cop = ?, active = ?, position = ? WHERE id = ?", v.label, price, v.active, pos, vid)
                    .execute(&mut *tx)
                    .await?;
            }
            None => {
                sqlx::query!("INSERT INTO product_variants (product_id, label, price_cop, active, position) VALUES (?, ?, ?, ?, ?)", id, v.label, price, v.active, pos)
                    .execute(&mut *tx)
                    .await?;
            }
        }
    }
    tx.commit().await?;
    auth::audit(&app.db, &f.session.username, &format!("Guardó el producto {}", m.name)).await?;
    Ok(saved(&format!("/admin/productos/{id}")))
}

pub async fn create(State(app): State<AppState>, f: Fields) -> Result<Response, AppError> {
    store(&app, &f, None).await
}

pub async fn update(State(app): State<AppState>, Path(id): Path<i64>, f: Fields) -> Result<Response, AppError> {
    store(&app, &f, Some(id)).await
}

pub async fn toggle(State(app): State<AppState>, Path(id): Path<i64>, f: Fields) -> Result<Response, AppError> {
    let r = sqlx::query!(r#"UPDATE products SET active = 1 - active WHERE id = ? RETURNING name, active AS "active: bool""#, id)
        .fetch_optional(&app.db)
        .await?
        .ok_or(AppError::NotFound)?;
    let verb = if r.active { "Activó" } else { "Pausó" };
    auth::audit(&app.db, &f.session.username, &format!("{verb} el producto {}", r.name)).await?;
    Ok(saved("/admin/productos"))
}

pub async fn upload(State(app): State<AppState>, Extension(s): Extension<Session>, Path(id): Path<i64>, mut form_data: Multipart) -> Result<Response, AppError> {
    let mut allowed = false;
    let mut bytes = None;
    let mut problem = "Elige una foto para subir.";
    while let Ok(Some(part)) = form_data.next_field().await {
        match part.name() {
            Some("csrf") => allowed = part.text().await.is_ok_and(|t| security::same_token(&t, &s.csrf)),
            // El token viaja antes que el archivo: sin él, no se lee la foto.
            Some("foto") if allowed => match part.bytes().await {
                Ok(b) if !b.is_empty() => bytes = Some(b.to_vec()),
                Ok(_) => {}
                Err(_) => problem = "La foto pesa más de 10 MB o la subida se interrumpió.",
            },
            _ => break,
        }
    }
    if !allowed {
        return Err(AppError::Forbidden);
    }
    let result = match bytes {
        Some(b) => photos::save(&app, id, b).await?,
        None => Err(problem),
    };
    match result {
        Ok(()) => {
            auth::audit(&app.db, &s.username, &format!("Cambió la foto del producto {id}")).await?;
            Ok(saved(&format!("/admin/productos/{id}")))
        }
        Err(m) => {
            let page = form(&s, &load(&app, id).await?, &categories(&app).await?, None, &[m.to_owned()]);
            Ok((StatusCode::UNPROCESSABLE_ENTITY, page).into_response())
        }
    }
}

pub async fn remove_photo(State(app): State<AppState>, Path(id): Path<i64>, f: Fields) -> Result<Response, AppError> {
    photos::remove(&app, id).await?;
    auth::audit(&app.db, &f.session.username, &format!("Quitó la foto del producto {id}")).await?;
    Ok(saved(&format!("/admin/productos/{id}")))
}

#[cfg(test)]
mod tests {
    #[test]
    fn slugs() {
        assert_eq!(super::slug("  Sangría de Maracuyá & Piña! "), "sangria-de-maracuya-pina");
        assert_eq!(super::slug("¡¡!!"), "producto");
    }
}
