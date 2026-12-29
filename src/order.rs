//! Reglas de reserva: validar, reservar cupo sin sobreventa y armar el mensaje de WhatsApp.

use std::collections::{BTreeMap, HashSet};

use sqlx::SqlitePool;
use time::{Date, Duration};

use crate::{
    db::{Catalog, Texts, Zone},
    error::AppError,
    format::{cop, iso, long_date, parse_iso},
    security::{is_token, random_token},
};

pub const MAX_QTY: i64 = 20;

/// Lo que escribió la persona, tal cual, para poder devolverle el formulario sin perder nada.
#[derive(Clone, Debug, Default)]
pub struct Draft {
    pub name: String,
    pub phone: String,
    pub zone: String,
    pub address: String,
    pub date: String,
    pub slot: String,
    pub notes: String,
    pub adult: bool,
    pub consent: bool,
    pub csrf: String,
    pub idem: String,
    pub quantities: BTreeMap<i64, String>,
    pub item_notes: BTreeMap<i64, String>,
}

impl Draft {
    pub fn from_pairs(pairs: Vec<(String, String)>) -> Self {
        let mut d = Self::default();
        for (k, v) in pairs {
            match k.as_str() {
                "nombre" => d.name = v,
                "celular" => d.phone = v,
                "zona" => d.zone = v,
                "direccion" => d.address = v,
                "fecha" => d.date = v,
                "franja" => d.slot = v,
                "notas" => d.notes = v,
                "mayor" => d.adult = v == "si",
                "datos" => d.consent = v == "si",
                "csrf" => d.csrf = v,
                "idem" => d.idem = v,
                _ => {
                    if let Some(id) = k.strip_prefix("q_").and_then(|s| s.parse().ok()) {
                        d.quantities.insert(id, v);
                    } else if let Some(id) = k.strip_prefix("n_").and_then(|s| s.parse().ok()) {
                        d.item_notes.insert(id, v);
                    }
                }
            }
        }
        d
    }
}

pub type Errors = Vec<(&'static str, String)>;

#[derive(Clone, Debug)]
pub struct Rules {
    pub first: Date,
    pub last: Date,
    closed_weekdays: HashSet<u8>,
    blocked: HashSet<String>,
}

impl Rules {
    pub fn new(settings: &Texts, blocked: HashSet<String>, today: Date) -> Self {
        let lead = settings.int("lead_days", 2).clamp(0, 60);
        let horizon = settings.int("horizon_days", 60).clamp(lead, 365);
        Self {
            first: today + Duration::days(lead),
            last: today + Duration::days(horizon),
            closed_weekdays: settings
                .get("closed_weekdays")
                .split(',')
                .filter_map(|d| d.trim().parse().ok())
                .collect(),
            blocked,
        }
    }

    pub fn check(&self, date: Date) -> Result<(), String> {
        if date < self.first {
            return Err(format!("La primera fecha disponible es el {}.", long_date(self.first)));
        }
        if date > self.last {
            return Err(format!("Por ahora recibimos reservas hasta el {}.", long_date(self.last)));
        }
        if self.closed_weekdays.contains(&date.weekday().number_from_monday())
            || self.blocked.contains(&iso(date))
        {
            return Err(format!("El {} no hacemos entregas. Elige otro día.", long_date(date)));
        }
        Ok(())
    }
}

pub async fn rules(db: &SqlitePool, settings: &Texts, today: Date) -> sqlx::Result<Rules> {
    let blocked = sqlx::query_scalar!("SELECT date FROM blocked_dates").fetch_all(db).await?;
    Ok(Rules::new(settings, blocked.into_iter().collect(), today))
}

#[derive(Clone, Debug)]
pub struct Slot {
    pub id: i64,
    pub label: String,
    pub open: bool,
}

pub async fn slots(db: &SqlitePool, date: Option<Date>) -> sqlx::Result<Vec<Slot>> {
    let date = date.map(iso).unwrap_or_default();
    let rows = sqlx::query!(
        r#"SELECT s.id, s.label, s.capacity,
                  (SELECT COUNT(*) FROM orders o
                    WHERE o.slot_id = s.id AND o.delivery_date = ? AND o.status <> 'cancelado')
                  AS "taken!: i64"
             FROM time_slots s WHERE s.active = 1 ORDER BY s.position, s.id"#,
        date
    )
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| Slot { id: r.id, label: r.label, open: r.taken < r.capacity })
        .collect())
}

#[derive(Clone, Debug)]
pub struct Item {
    pub product_name: String,
    pub variant_label: String,
    pub unit_price_cop: i64,
    pub quantity: i64,
    pub note: String,
}

#[derive(Clone, Debug)]
pub struct NewOrder {
    pub idem: String,
    pub name: String,
    pub phone: String,
    pub zone_name: String,
    pub fee_cop: Option<i64>,
    pub address: String,
    pub date: Date,
    pub slot_id: i64,
    pub slot_label: String,
    pub notes: String,
    pub items: Vec<Item>,
}

/// Una sola línea, sin caracteres de control ni marcas invisibles que alteren el sentido del texto.
pub fn clean(s: &str) -> String {
    let visible: String = s
        .chars()
        .map(|c| if c.is_control() || c == '\u{2028}' || c == '\u{2029}' { ' ' } else { c })
        .filter(|c| {
            !matches!(c, '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}')
        })
        .collect();
    visible.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn phone(s: &str) -> Option<String> {
    let s = s.trim();
    if !s.chars().all(|c| c.is_ascii_digit() || matches!(c, ' ' | '+' | '-' | '(' | ')' | '.')) {
        return None;
    }
    let digits: String = s.chars().filter(char::is_ascii_digit).collect();
    let local = |d: &str| d.len() == 10 && d.starts_with('3');
    if s.starts_with('+') && !digits.starts_with("57") {
        return (8..=15).contains(&digits.len()).then(|| format!("+{digits}"));
    }
    match digits.strip_prefix("57") {
        Some(rest) if local(rest) => Some(format!("+57{rest}")),
        _ if local(&digits) => Some(format!("+57{digits}")),
        _ => None,
    }
}

pub fn validate(
    d: &Draft,
    catalog: &Catalog,
    zones: &[Zone],
    slots: &[Slot],
    rules: &Rules,
) -> Result<NewOrder, Errors> {
    let mut errors: Errors = Vec::new();
    let mut text = |field, value: &str, min: usize, max: usize, message: &str| {
        let v = clean(value);
        if !(min..=max).contains(&v.chars().count()) {
            errors.push((field, message.to_owned()));
        }
        v
    };
    let name = text("nombre", &d.name, 2, 80, "Escribe tu nombre (entre 2 y 80 letras).");
    let address =
        text("direccion", &d.address, 5, 160, "Escribe la dirección completa, con barrio.");
    let notes = text("notas", &d.notes, 0, 300, "Las indicaciones admiten hasta 300 letras.");

    let mut items = Vec::new();
    for (id, raw) in &d.quantities {
        let raw = raw.trim();
        if raw.is_empty() || raw == "0" {
            continue;
        }
        let Some((product, variant)) = catalog.variant(*id) else {
            errors.push(("productos", "Un producto que elegiste ya no está disponible. Lo quitamos de tu pedido.".into()));
            continue;
        };
        let Some(quantity) = raw.parse::<i64>().ok().filter(|q| (1..=MAX_QTY).contains(q)) else {
            errors.push(("productos", format!("Puedes pedir de 1 a {MAX_QTY} unidades de {}.", product.name)));
            continue;
        };
        let note = d.item_notes.get(id).map(|n| clean(n)).unwrap_or_default();
        if note.chars().count() > 200 {
            errors.push(("productos", format!("El mensaje de {} admite hasta 200 letras.", product.name)));
        }
        items.push(Item {
            product_name: product.name.clone(),
            variant_label: variant.label.clone(),
            unit_price_cop: variant.price_cop,
            quantity,
            note: if product.personalizable { note } else { String::new() },
        });
    }
    if items.is_empty() && !errors.iter().any(|(f, _)| *f == "productos") {
        errors.push(("productos", "Agrega al menos un producto a tu pedido.".into()));
    }

    let phone = phone(&d.phone);
    if phone.is_none() {
        errors.push(("celular", "Escribe un celular válido, por ejemplo 300 123 4567.".into()));
    }
    let zone = zones.iter().find(|z| z.id.to_string() == d.zone);
    if zone.is_none() {
        errors.push(("zona", "Elige la ciudad de entrega.".into()));
    }
    let date = parse_iso(&d.date);
    match date {
        None => errors.push(("fecha", "Elige la fecha de entrega.".into())),
        Some(date) => {
            if let Err(m) = rules.check(date) {
                errors.push(("fecha", m));
            }
        }
    }
    let slot = slots.iter().find(|s| s.id.to_string() == d.slot);
    match slot {
        None => errors.push(("franja", "Elige la franja de entrega.".into())),
        Some(s) if !s.open => errors.push(("franja", FULL.into())),
        Some(_) => {}
    }
    if !d.adult {
        errors.push(("mayor", "Debes confirmar que tienes 18 años o más.".into()));
    }
    if !d.consent {
        errors.push(("datos", "Necesitamos tu autorización para usar estos datos en la entrega.".into()));
    }
    match (errors.is_empty(), phone, zone, date, slot) {
        (true, Some(phone), Some(zone), Some(date), Some(slot)) => Ok(NewOrder {
            idem: d.idem.clone(),
            name,
            phone,
            zone_name: zone.name.clone(),
            fee_cop: zone.fee_cop,
            address,
            date,
            slot_id: slot.id,
            slot_label: slot.label.clone(),
            notes,
            items,
        }),
        _ => Err(errors),
    }
}

pub const FULL: &str = "Esa franja se acaba de llenar. Elige otra franja u otro día.";

#[derive(Debug)]
pub enum PlaceError {
    Full,
    App(AppError),
}

impl<E: Into<AppError>> From<E> for PlaceError {
    fn from(e: E) -> Self {
        Self::App(e.into())
    }
}

/// Si este mismo formulario ya creó un pedido, devuelve su token.
pub async fn existing(db: &SqlitePool, idem: &str) -> Result<Option<String>, AppError> {
    if !is_token(idem) {
        return Err(AppError::Forbidden);
    }
    Ok(sqlx::query_scalar!("SELECT token FROM orders WHERE idem = ?", idem)
        .fetch_optional(db)
        .await?)
}

/// Guarda el pedido y devuelve su token. `BEGIN IMMEDIATE` toma el turno de escritura antes de
/// contar el cupo, así dos personas no pueden quedarse con el último.
pub async fn place(db: &SqlitePool, o: &NewOrder) -> Result<String, PlaceError> {
    let mut tx = db.begin_with("BEGIN IMMEDIATE").await?;

    if let Some(token) = sqlx::query_scalar!("SELECT token FROM orders WHERE idem = ?", o.idem)
        .fetch_optional(&mut *tx)
        .await?
    {
        return Ok(token);
    }

    let date = iso(o.date);
    let open = sqlx::query_scalar!(
        r#"SELECT (SELECT COUNT(*) FROM orders
                    WHERE slot_id = s.id AND delivery_date = ? AND status <> 'cancelado')
                  < s.capacity AS "open!: bool"
             FROM time_slots s WHERE s.id = ? AND s.active = 1"#,
        date,
        o.slot_id
    )
    .fetch_optional(&mut *tx)
    .await?;
    if open != Some(true) {
        return Err(PlaceError::Full);
    }

    let token = random_token()?;
    let code = new_code()?;
    let subtotal: i64 = o.items.iter().map(|i| i.unit_price_cop * i.quantity).sum();
    let order_id = sqlx::query!(
        "INSERT INTO orders (code, token, idem, customer_name, phone, zone_name, address,
                             delivery_date, slot_id, slot_label, notes, subtotal_cop, fee_cop)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        code, token, o.idem, o.name, o.phone, o.zone_name, o.address, date, o.slot_id,
        o.slot_label, o.notes, subtotal, o.fee_cop
    )
    .execute(&mut *tx)
    .await?
    .last_insert_rowid();

    for i in &o.items {
        sqlx::query!(
            "INSERT INTO order_items (order_id, product_name, variant_label, unit_price_cop, quantity, note)
             VALUES (?, ?, ?, ?, ?, ?)",
            order_id, i.product_name, i.variant_label, i.unit_price_cop, i.quantity, i.note
        )
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(token)
}

/// Seis símbolos sin letras confundibles (sin 0/O, 1/I/L): fácil de dictar por teléfono.
fn new_code() -> Result<String, AppError> {
    const ALPHABET: &[u8; 32] = b"23456789ABCDEFGHJKMNPQRSTUVWXYZ2";
    let mut bytes = [0u8; 6];
    getrandom::fill(&mut bytes).map_err(|e| AppError::Internal(e.to_string()))?;
    let s: String = bytes.iter().map(|b| char::from(ALPHABET.get(usize::from(b % 31)).copied().unwrap_or(b'2'))).collect();
    Ok(format!("TS-{s}"))
}

#[derive(Clone, Debug)]
pub struct Placed {
    pub code: String,
    pub name: String,
    pub phone: String,
    pub zone_name: String,
    pub address: String,
    pub date: String,
    pub slot_label: String,
    pub notes: String,
    pub subtotal_cop: i64,
    pub fee_cop: Option<i64>,
    pub items: Vec<Item>,
}

pub async fn load(db: &SqlitePool, token: &str) -> Result<Placed, AppError> {
    if !is_token(token) {
        return Err(AppError::NotFound);
    }
    let o = sqlx::query!(
        "SELECT id, code, customer_name, phone, zone_name, address, delivery_date, slot_label,
                notes, subtotal_cop, fee_cop
           FROM orders WHERE token = ?",
        token
    )
    .fetch_optional(db)
    .await?
    .ok_or(AppError::NotFound)?;
    let items = sqlx::query_as!(
        Item,
        "SELECT product_name, variant_label, unit_price_cop, quantity, note
           FROM order_items WHERE order_id = ? ORDER BY id",
        o.id
    )
    .fetch_all(db)
    .await?;
    Ok(Placed {
        code: o.code,
        name: o.customer_name,
        phone: o.phone,
        zone_name: o.zone_name,
        address: o.address,
        date: parse_iso(&o.delivery_date).map(long_date).unwrap_or(o.delivery_date),
        slot_label: o.slot_label,
        notes: o.notes,
        subtotal_cop: o.subtotal_cop,
        fee_cop: o.fee_cop,
        items,
    })
}

impl Placed {
    pub fn total(&self) -> i64 {
        self.subtotal_cop + self.fee_cop.unwrap_or(0)
    }

    pub fn whatsapp_message(&self) -> String {
        let mut m = format!("Hola, Tommy Sangría. Quiero confirmar mi reserva {}.\n\n", self.code);
        for i in &self.items {
            m += &format!(
                "• {} x {} ({}): {}\n",
                i.quantity, i.product_name, i.variant_label, cop(i.unit_price_cop * i.quantity)
            );
            if !i.note.is_empty() {
                m += &format!("   Mensaje: {}\n", i.note);
            }
        }
        m += &match self.fee_cop {
            Some(fee) => format!("\nDomicilio: {}\nTotal: {}\n", cop(fee), cop(self.total())),
            None => format!("\nTotal sin domicilio: {}\n", cop(self.subtotal_cop)),
        };
        m += &format!(
            "\nEntrega: {}, {}\nZona: {}\nDirección: {}\nA nombre de: {}",
            self.date, self.slot_label, self.zone_name, self.address, self.name
        );
        if !self.notes.is_empty() {
            m += &format!("\nIndicaciones: {}", self.notes);
        }
        m
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phones() {
        for ok in ["3001234567", "300 123 4567", "+57 300-123-4567", "573001234567"] {
            assert_eq!(phone(ok).as_deref(), Some("+573001234567"), "{ok}");
        }
        assert_eq!(phone("+1 305 555 0100").as_deref(), Some("+13055550100"));
        for bad in ["", "123", "6021234567", "300123456a", "<b>3001234567", "+57 200 123 4567"] {
            assert_eq!(phone(bad), None, "{bad}");
        }
    }

    #[test]
    fn clean_removes_line_breaks_and_invisible_marks() {
        assert_eq!(clean("  Ana\r\nTotal:\t$0 \u{202E}x\u{200B} "), "Ana Total: $0 x");
    }

    #[test]
    fn codes_use_clear_symbols() {
        for _ in 0..200 {
            let c = new_code().unwrap();
            assert_eq!(c.len(), 9);
            assert!(!c[3..].contains(['0', 'O', '1', 'I', 'L']), "{c}");
        }
    }
}
