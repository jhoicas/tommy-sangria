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
        DAYS[usize::from(date.weekday().number_days_from_monday())],
        date.day(),
        MONTHS[usize::from(u8::from(date.month())) - 1],
        date.year()
    )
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
}
