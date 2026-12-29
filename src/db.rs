//! Acceso a datos. Todas las consultas pasan por las macros de SQLx y se verifican al compilar.

use std::{collections::HashMap, path::Path};

use crate::format::slug;
use sqlx::{
    SqlitePool,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous},
};

pub async fn open(path: &Path) -> Result<SqlitePool, Box<dyn std::error::Error>> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let options = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Normal)
        .foreign_keys(true)
        .busy_timeout(std::time::Duration::from_secs(5));
    let pool = SqlitePoolOptions::new().max_connections(8).connect_with(options).await?;
    sqlx::migrate!().run(&pool).await?;
    Ok(pool)
}

/// Pares clave/valor editables, con acceso tolerante a claves ausentes.
#[derive(Clone, Debug, Default)]
pub struct Texts(HashMap<String, String>);

impl Texts {
    pub fn get(&self, key: &str) -> &str {
        self.0.get(key).map(String::as_str).unwrap_or_default()
    }
    pub fn on(&self, key: &str) -> bool {
        self.get(key) == "1"
    }
    pub fn int(&self, key: &str, default: i64) -> i64 {
        self.get(key).parse().unwrap_or(default)
    }
}

/// Ajustes del negocio y ciudades activas: lo que necesita toda página pública.
#[derive(Clone, Debug, Default)]
pub struct Settings {
    texts: Texts,
    pub zones: Vec<Zone>,
}

impl std::ops::Deref for Settings {
    type Target = Texts;
    fn deref(&self) -> &Texts {
        &self.texts
    }
}

impl Settings {
    /// «Cali, Jamundí y Yumbo», según las ciudades activas en el panel.
    pub fn places(&self) -> String {
        let names: Vec<&str> = self.zones.iter().map(|z| z.name.as_str()).collect();
        match names.as_slice() {
            [] => "Cali".into(),
            [one] => (*one).into(),
            [first @ .., last] => {
                let and = if last.to_lowercase().starts_with('i') { "e" } else { "y" };
                format!("{} {and} {last}", first.join(", "))
            }
        }
    }
}

pub async fn settings(db: &SqlitePool) -> sqlx::Result<Settings> {
    let rows = sqlx::query!("SELECT key, value FROM settings").fetch_all(db).await?;
    Ok(Settings {
        texts: Texts(rows.into_iter().map(|r| (r.key, r.value)).collect()),
        zones: zones(db).await?,
    })
}

pub async fn content(db: &SqlitePool) -> sqlx::Result<Texts> {
    let rows = sqlx::query!("SELECT key, value FROM content_blocks").fetch_all(db).await?;
    Ok(Texts(rows.into_iter().map(|r| (r.key, r.value)).collect()))
}

#[derive(Clone, Debug)]
pub struct Category {
    pub id: i64,
    pub slug: String,
    pub name: String,
    pub intro: String,
}

#[derive(Clone, Debug)]
pub struct Variant {
    pub id: i64,
    pub label: String,
    pub price_cop: i64,
}

#[derive(Clone, Debug)]
pub struct Photo {
    pub id: String,
    pub width: i64,
    pub height: i64,
    /// Si tiene la versión JPG para compartir.
    pub share: bool,
}

impl Photo {
    pub fn url(&self, size: &str) -> String {
        format!("/foto/{}/{size}", self.id)
    }
    /// Ancho de la versión pequeña, que cabe en 560 x 560.
    pub fn small_width(&self) -> i64 {
        self.width * 560 / self.width.max(self.height).max(560)
    }
}

#[derive(Clone, Debug)]
pub struct Product {
    pub category_id: i64,
    pub slug: String,
    pub name: String,
    pub summary: String,
    pub description: String,
    pub art: String,
    pub photo: Option<Photo>,
    pub alcoholic: bool,
    pub personalizable: bool,
    pub updated_at: String,
    pub variants: Vec<Variant>,
}

impl Product {
    pub fn from_price(&self) -> i64 {
        self.variants.iter().map(|v| v.price_cop).min().unwrap_or(0)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Catalog {
    pub categories: Vec<Category>,
    pub products: Vec<Product>,
}

impl Catalog {
    pub fn in_category<'a>(&'a self, slug: &str) -> impl Iterator<Item = &'a Product> + use<'a> {
        let id = self.categories.iter().find(|c| c.slug == slug).map(|c| c.id);
        self.products.iter().filter(move |p| Some(p.category_id) == id)
    }
    pub fn variant(&self, id: i64) -> Option<(&Product, &Variant)> {
        self.products.iter().find_map(|p| p.variants.iter().find(|v| v.id == id).map(|v| (p, v)))
    }
}

/// Solo lo que está a la venta: productos activos con al menos una presentación activa.
pub async fn catalog(db: &SqlitePool) -> sqlx::Result<Catalog> {
    let categories = sqlx::query_as!(
        Category,
        "SELECT id, slug, name, intro FROM categories ORDER BY position, id"
    )
    .fetch_all(db)
    .await?;
    let rows = sqlx::query!(
        r#"SELECT p.id, p.category_id, p.slug, p.name, p.summary, p.description, p.art, p.updated_at,
                  p.alcoholic AS "alcoholic: bool", p.personalizable AS "personalizable: bool",
                  i.id AS "photo_id?", i.width AS "photo_w?", i.height AS "photo_h?", i.share IS NOT NULL AS "share!: bool",
                  v.id AS variant_id, v.label, v.price_cop
             FROM products p
             JOIN product_variants v ON v.product_id = p.id AND v.active = 1
             JOIN categories c ON c.id = p.category_id
             LEFT JOIN images i ON i.id = p.image_id
            WHERE p.active = 1
            ORDER BY c.position, p.position, p.id, v.position, v.id"#
    )
    .fetch_all(db)
    .await?;

    let mut products: Vec<Product> = Vec::new();
    let mut last = None;
    for r in rows {
        if last != Some(r.id) {
            last = Some(r.id);
            products.push(Product {
                category_id: r.category_id,
                slug: r.slug,
                name: r.name,
                summary: r.summary,
                description: r.description,
                art: r.art,
                photo: match (r.photo_id, r.photo_w, r.photo_h) {
                    (Some(id), Some(width), Some(height)) => Some(Photo { id, width, height, share: r.share }),
                    _ => None,
                },
                alcoholic: r.alcoholic,
                personalizable: r.personalizable,
                updated_at: r.updated_at,
                variants: Vec::new(),
            });
        }
        if let Some(p) = products.last_mut() {
            p.variants.push(Variant { id: r.variant_id, label: r.label, price_cop: r.price_cop });
        }
    }
    Ok(Catalog { categories, products })
}

#[derive(Clone, Debug)]
pub struct Zone {
    pub id: i64,
    pub name: String,
    pub fee_cop: Option<i64>,
    pub intro: String,
}

impl Zone {
    pub fn path(&self) -> String {
        format!("/entregas/{}", slug(&self.name))
    }
}

async fn zones(db: &SqlitePool) -> sqlx::Result<Vec<Zone>> {
    sqlx::query_as!(
        Zone,
        "SELECT id, name, fee_cop, intro FROM zones WHERE active = 1 ORDER BY position, id"
    )
    .fetch_all(db)
    .await
}

#[derive(Clone, Debug)]
pub struct Faq {
    pub question: String,
    pub answer: String,
    pub keywords: String,
    pub on_home: bool,
}

pub async fn faqs(db: &SqlitePool) -> sqlx::Result<Vec<Faq>> {
    sqlx::query_as!(
        Faq,
        r#"SELECT question, answer, keywords, on_home AS "on_home: bool"
             FROM faqs WHERE active = 1 ORDER BY position, id"#
    )
    .fetch_all(db)
    .await
}

#[derive(Clone, Debug)]
pub struct Banner {
    pub title: String,
    pub body: String,
    pub link_label: String,
    pub link_path: String,
}

/// Avisos vigentes en la fecha dada. Las fechas vacías significan «sin límite».
pub async fn banners(db: &SqlitePool, today: &str) -> sqlx::Result<Vec<Banner>> {
    sqlx::query_as!(
        Banner,
        "SELECT title, body, link_label, link_path FROM banners
          WHERE active = 1 AND (starts_on = '' OR starts_on <= ?) AND (ends_on = '' OR ends_on >= ?)
          ORDER BY id DESC",
        today,
        today
    )
    .fetch_all(db)
    .await
}
