//! Pesos, fechas en español y enlaces de WhatsApp.

use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use time::{Date, OffsetDateTime, UtcOffset, macros::format_description};

const URL_SAFE: &AsciiSet = &NON_ALPHANUMERIC.remove(b'-').remove(b'_').remove(b'.').remove(b'~');

pub fn cop(value: i64) -> String {
    let digits = value.abs().to_string();
    let mut out = String::from(if value < 0 { "-$" } else { "$" });
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(c);
    }
    out
}

/// Colombia no usa horario de verano: UTC-5 todo el año.
pub fn today_bogota() -> Date {
    let offset = UtcOffset::from_hms(-5, 0, 0).unwrap_or(UtcOffset::UTC);
    OffsetDateTime::now_utc().to_offset(offset).date()
}

pub fn iso(date: Date) -> String {
    format!("{:04}-{:02}-{:02}", date.year(), u8::from(date.month()), date.day())
}

pub fn parse_iso(s: &str) -> Option<Date> {
    Date::parse(s, format_description!("[year]-[month]-[day]")).ok()
}

pub fn long_date(date: Date) -> String {
    const DAYS: [&str; 7] = ["lunes", "martes", "miércoles", "jueves", "viernes", "sábado", "domingo"];
    const MONTHS: [&str; 12] = [
        "enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre",
        "octubre", "noviembre", "diciembre",
    ];
    format!(
        "{} {} de {} de {}",
        DAYS.get(usize::from(date.weekday().number_days_from_monday())).copied().unwrap_or_default(),
        date.day(),
        MONTHS.get(usize::from(u8::from(date.month())) - 1).copied().unwrap_or_default(),
        date.year()
    )
}

/// Fecha y hora de Colombia a partir de lo que guarda la base (`2027-01-02T15:04:05Z`).
pub fn local_time(utc: &str) -> String {
    let format = format_description!("[year]-[month]-[day]T[hour]:[minute]:[second]Z");
    let Ok(t) = time::PrimitiveDateTime::parse(utc, format) else { return utc.to_owned() };
    let t = t - time::Duration::hours(5);
    let (h, half) = (t.hour(), if t.hour() < 12 { "a. m." } else { "p. m." });
    let h = if h % 12 == 0 { 12 } else { h % 12 };
    format!("{:02}/{:02}/{} {h}:{:02} {half}", t.day(), u8::from(t.month()), t.year(), t.minute())
}

/// Acepta `45000`, `45.000` y `$ 45.000`. Rechaza decimales, negativos y vacío.
pub fn parse_cop(s: &str) -> Option<i64> {
    let s: String = s.chars().filter(|c| !c.is_whitespace() && *c != '$').collect();
    let plain = !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let mut groups = s.split('.');
    let dotted = groups.next().is_some_and(|g| (1..=3).contains(&g.len()))
        && s.contains('.')
        && groups.all(|g| g.len() == 3)
        && s.bytes().all(|b| b.is_ascii_digit() || b == b'.');
    (plain || dotted).then(|| s.replace('.', "").parse().ok()).flatten().filter(|v| *v <= 100_000_000)
}

/// Texto legible para direcciones: `sangria-de-mango`.
pub fn slug(name: &str) -> String {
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
    if out.is_empty() { "sin-nombre".into() } else { out.into() }
}

pub fn whatsapp_link(number: &str, message: &str) -> String {
    let digits: String = number.chars().filter(char::is_ascii_digit).collect();
    format!("https://wa.me/{digits}?text={}", utf8_percent_encode(message, URL_SAFE))
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date;

    #[test]
    fn formats_pesos() {
        assert_eq!(cop(0), "$0");
        assert_eq!(cop(950), "$950");
        assert_eq!(cop(45000), "$45.000");
        assert_eq!(cop(1250000), "$1.250.000");
    }

    #[test]
    fn parses_prices_as_people_write_them() {
        for ok in ["45000", "45.000", "$ 45.000", " 45000 "] {
            assert_eq!(parse_cop(ok), Some(45000), "{ok}");
        }
        assert_eq!(parse_cop("1.250.000"), Some(1_250_000));
        for bad in ["", "-1", "45,000", "45.00", "45.5", "abc", "1e5", "999999999999"] {
            assert_eq!(parse_cop(bad), None, "{bad}");
        }
    }

    #[test]
    fn shows_colombian_time() {
        assert_eq!(local_time("2027-01-02T03:04:05Z"), "01/01/2027 10:04 p. m.");
        assert_eq!(local_time("2027-01-02T17:00:00Z"), "02/01/2027 12:00 p. m.");
    }

    #[test]
    fn formats_dates() {
        assert_eq!(long_date(date!(2027 - 01 - 02)), "sábado 2 de enero de 2027");
        assert_eq!(parse_iso("2027-01-02"), Some(date!(2027 - 01 - 02)));
        assert_eq!(parse_iso("2027-02-30"), None);
        assert_eq!(parse_iso("02/01/2027"), None);
    }

    #[test]
    fn whatsapp_message_is_fully_encoded() {
        let url = whatsapp_link("+57 315 301 0007", "Hola & adiós\n#1");
        assert_eq!(url, "https://wa.me/573153010007?text=Hola%20%26%20adi%C3%B3s%0A%231");
    }

    #[test]
    fn slugs() {
        assert_eq!(slug("  Sangría de Maracuyá & Piña! "), "sangria-de-maracuya-pina");
        assert_eq!(slug("Jamundí"), "jamundi");
        assert_eq!(slug("¡¡!!"), "sin-nombre");
    }
}
