//! Asistente: elige una respuesta escrita en el panel. No redacta ni inventa.
//! Si las palabras de la pregunta no están bien cubiertas, propone seguir por WhatsApp.

use std::collections::HashSet;

use axum::{Json, extract::State, response::{IntoResponse, Response}};
use serde::Deserialize;

use crate::{
    db::{self, Catalog, Faq},
    error::AppError,
    format::{cop, whatsapp_link},
    order::clean,
    security::{self, ClientIp},
    state::AppState,
};

pub const MAX_QUESTION: usize = 300;
/// Parte mínima de la pregunta (ponderada por rareza) que debe estar cubierta para responder.
const CONFIDENCE: f64 = 0.58;

const STOP: &str = "a al algo ante aqui buenas buenos cada como con cual cuales cuando cuanta cuantas cuanto cuantos \
de del desde dia dias donde el ella ellos en entre era es esa ese eso esta estan estas este esto estoy favor gracias ha hacer \
hacen haces hasta hay hola la las le les lo los mas me mi mis muy necesito nos o para pero por porque puede pueden puedo \
que quiero quisiera saber se ser si sin sobre solo son soy su sus tal tambien te tengo tiene tienen tienes todo tu un una \
unas uno unos ustedes usted va y ya yo noches tardes";

const HUMAN: &str = "humano asesor asesora persona alguien agente llamar llamada telefono reclamo queja";

fn fold(c: char) -> char {
    match c {
        'á' | 'à' | 'ä' => 'a',
        'é' | 'è' | 'ë' => 'e',
        'í' | 'ì' | 'ï' => 'i',
        'ó' | 'ò' | 'ö' => 'o',
        'ú' | 'ù' | 'ü' => 'u',
        'ñ' => 'n',
        c => c,
    }
}

/// Raíz aproximada: «entregan», «entregamos» y «entrega» quedan en «entreg».
fn stem(w: &str) -> String {
    const ENDINGS: [&str; 24] = [
        "aciones", "acion", "iendo", "ando", "amos", "emos", "imos", "ados", "adas", "ado", "ada", "ar", "er",
        "ir", "an", "en", "as", "es", "os", "a", "e", "o", "s", "n",
    ];
    ENDINGS
        .iter()
        .find_map(|e| w.strip_suffix(e).filter(|r| r.len() >= 3))
        .unwrap_or(w)
        .to_owned()
}

fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .chars()
        .map(fold)
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .filter(|w| !STOP.split_whitespace().any(|s| s == *w))
        .map(str::to_owned)
        .collect()
}

fn stems(text: &str) -> Vec<String> {
    words(text).iter().map(|w| stem(w)).collect()
}

/// Tolera un solo error de tecleo en palabras largas.
fn close(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.len().min(b.len()) < 5 || a.len().abs_diff(b.len()) > 1 {
        return false;
    }
    // Se quita el comienzo igual; de lo que queda, un solo cambio debe explicar la diferencia.
    let same = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    match (a.get(same..), b.get(same..)) {
        (Some([x, y, ra @ ..]), Some([p, q, rb @ ..])) if x == q && y == p && ra == rb => true,
        (Some([_, ra @ ..]), Some([_, rb @ ..])) if ra == rb => true,
        (Some(ra), Some([_, rb @ ..])) if ra == rb => true,
        (Some([_, ra @ ..]), Some(rb)) => ra == rb,
        _ => false,
    }
}

/// En caso de empate gana lo más general que se escribió a propósito: pregunta, categoría, producto.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum Kind {
    Product,
    Category,
    Faq,
}

struct Entry {
    kind: Kind,
    main: HashSet<String>,
    extra: HashSet<String>,
    answer: String,
}

pub struct Knowledge(Vec<Entry>);

impl Knowledge {
    pub fn new(faqs: &[Faq], catalog: &Catalog) -> Self {
        let set = |s: &str| stems(s).into_iter().collect::<HashSet<_>>();
        let mut all: Vec<Entry> = faqs
            .iter()
            .map(|f| Entry {
                kind: Kind::Faq,
                main: set(&format!("{} {}", f.question, f.keywords)),
                extra: set(&f.answer),
                answer: f.answer.clone(),
            })
            .collect();
        const PRICE: &str = "precio cuesta costo vale valor venden";
        for c in &catalog.categories {
            let items: Vec<String> = catalog
                .in_category(&c.slug)
                .map(|p| format!("{} desde {}", p.name, cop(p.from_price())))
                .collect();
            if !items.is_empty() {
                all.push(Entry {
                    kind: Kind::Category,
                    main: set(&format!("{} {PRICE} opciones sabores tipos catalogo", c.name)),
                    extra: set(&c.intro),
                    answer: format!("{}: {}. Puedes agregarlos a tu pedido desde el catálogo.", c.name, items.join("; ")),
                });
            }
        }
        for p in &catalog.products {
            let prices: Vec<String> =
                p.variants.iter().map(|v| format!("{}, {}", v.label, cop(v.price_cop))).collect();
            let labels: Vec<&str> = p.variants.iter().map(|v| v.label.as_str()).collect();
            all.push(Entry {
                kind: Kind::Product,
                main: set(&format!("{} {PRICE} {}", p.name, labels.join(" "))),
                extra: set(&format!("{} {}", p.summary, p.description)),
                answer: format!("{}. {} {}.", p.name, p.summary, prices.join("; ")),
            });
        }
        Self(all)
    }

    pub fn answer(&self, question: &str) -> Option<&str> {
        let asked: HashSet<String> = stems(question).into_iter().collect();
        let human: Vec<String> = stems(HUMAN);
        if asked.is_empty() || (asked.len() <= 3 && asked.iter().any(|w| human.contains(w))) {
            return None;
        }
        let n = self.0.len() as f64;
        // Una palabra rara pesa más; una que nadie escribió en el panel pesa el máximo y baja la confianza.
        let weight: Vec<(&String, f64)> = asked
            .iter()
            .map(|w| {
                let df = self.0.iter().filter(|e| e.main.iter().chain(&e.extra).any(|m| close(w, m))).count();
                (w, (1.0 + n / (1.0 + df as f64)).ln())
            })
            .collect();
        let total: f64 = weight.iter().map(|(_, v)| v).sum();
        let mut best: Option<(f64, (Kind, f64), &Entry)> = None;
        for e in &self.0 {
            let score: f64 = weight
                .iter()
                .map(|(w, value)| {
                    let factor = if e.main.contains(*w) {
                        1.0
                    } else if e.main.iter().any(|m| close(w, m)) {
                        0.9
                    } else if e.extra.contains(*w) {
                        0.55
                    } else {
                        0.0
                    };
                    factor * value
                })
                .sum::<f64>()
                / total;
            // A igual tipo gana la entrada más específica (con menos palabras).
            let brevity = (e.kind, -(e.main.len() as f64));
            if best.as_ref().is_none_or(|(s, b, _)| score > *s + 1e-9 || ((score - s).abs() <= 1e-9 && brevity > *b)) {
                best = Some((score, brevity, e));
            }
        }
        best.filter(|(s, _, _)| *s >= CONFIDENCE).map(|(_, _, e)| e.answer.as_str())
    }
}

pub struct Reply {
    pub answer: Option<String>,
    pub whatsapp: String,
}

pub async fn reply(app: &AppState, question: &str) -> Result<Reply, AppError> {
    let question: String = clean(question).chars().take(MAX_QUESTION).collect();
    let (settings, catalog, faqs) =
        tokio::try_join!(db::settings(&app.db), db::catalog(&app.db), db::faqs(&app.db))?;
    let answer = Knowledge::new(&faqs, &catalog).answer(&question).map(str::to_owned);
    let message = if question.is_empty() {
        "Hola, Tommy Sangría. Necesito ayuda.".to_owned()
    } else {
        format!("Hola, Tommy Sangría. Tengo esta pregunta: {question}")
    };
    Ok(Reply { answer, whatsapp: whatsapp_link(settings.get("whatsapp"), &message) })
}

#[derive(Deserialize)]
pub struct Ask {
    pregunta: String,
}

pub async fn ask(
    State(app): State<AppState>,
    ClientIp(ip): ClientIp,
    Json(q): Json<Ask>,
) -> Result<Response, AppError> {
    security::check_limit(&app.limits.chat, ip)?;
    if db::settings(&app.db).await?.get("chat_enabled") != "1" {
        return Err(AppError::NotFound);
    }
    let r = reply(&app, &q.pregunta).await?;
    Ok(Json(serde_json::json!({ "respuesta": r.answer, "whatsapp": r.whatsapp })).into_response())
}

/// Sugerencias para abrir la conversación.
pub async fn starters(State(app): State<AppState>, ClientIp(ip): ClientIp) -> Result<Response, AppError> {
    security::check_limit(&app.limits.chat, ip)?;
    let (faqs, content) = tokio::try_join!(db::faqs(&app.db), db::content(&app.db))?;
    let list: Vec<&str> = faqs.iter().take(3).map(|f| f.question.as_str()).collect();
    Ok(Json(serde_json::json!({ "saludo": content.get("chat_greeting"), "sugerencias": list })).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stems_join_word_forms() {
        for w in ["entregan", "entregamos", "entregas", "entregar"] {
            assert_eq!(stem(w), "entreg", "{w}");
        }
        assert_eq!(stem("pago"), stem("pagar"));
        assert!(close("domicili", "domicli") && close("reserv", "resrev"));
        assert!(!close("tinta", "blanc") && !close("pag", "pas"));
    }
}
