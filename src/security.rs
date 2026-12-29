//! Cabeceras, origen, CSRF, límites por IP y valores aleatorios.

use std::net::{IpAddr, Ipv6Addr, SocketAddr};

use axum::{
    extract::{ConnectInfo, Request, State},
    http::{HeaderMap, HeaderValue, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use governor::{DefaultKeyedRateLimiter, Quota, RateLimiter};
use subtle::ConstantTimeEq;

use crate::{config::Config, error::AppError, state::AppState};

pub const CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self'; \
font-src 'self'; connect-src 'self'; manifest-src 'self'; form-action 'self'; base-uri 'none'; \
frame-ancestors 'none'; require-trusted-types-for 'script'; trusted-types 'none'";

pub async fn headers(State(app): State<AppState>, req: Request, next: Next) -> Response {
    let path = req.uri().path();
    let panel = path == "/admin" || path.starts_with("/admin/");
    let private = panel || path.starts_with("/pedido/") || path.starts_with("/api/");
    let mut res = next.run(req).await;
    let h = res.headers_mut();
    let mut set = |k: &'static str, v: &'static str| {
        h.insert(k, HeaderValue::from_static(v));
    };
    set("content-security-policy", CSP);
    set("x-content-type-options", "nosniff");
    set("x-frame-options", "DENY");
    set("referrer-policy", "same-origin");
    set("cross-origin-opener-policy", "same-origin");
    set("cross-origin-resource-policy", "same-origin");
    set(
        "permissions-policy",
        "accelerometer=(), camera=(), geolocation=(), gyroscope=(), microphone=(), payment=(), usb=()",
    );
    if app.config.https() {
        set("strict-transport-security", "max-age=63072000; includeSubDomains");
    }
    if private || !app.config.indexable {
        set("x-robots-tag", "noindex, nofollow");
    }
    if panel || !h.contains_key(header::CACHE_CONTROL) {
        h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    }
    res
}

type KeyedLimiter = DefaultKeyedRateLimiter<IpAddr>;

pub struct Limiters {
    pub orders: KeyedLimiter,
    pub availability: KeyedLimiter,
    pub chat: KeyedLimiter,
    pub login: KeyedLimiter,
    /// Por nombre de usuario, exista o no: frena ataques repartidos entre muchas IP.
    pub account: DefaultKeyedRateLimiter<String>,
}

impl Default for Limiters {
    fn default() -> Self {
        let per_minute = |n: u32| {
            Quota::per_minute(std::num::NonZeroU32::new(n).unwrap_or(std::num::NonZeroU32::MIN))
        };
        Self {
            orders: RateLimiter::keyed(per_minute(8)),
            availability: RateLimiter::keyed(per_minute(60)),
            chat: RateLimiter::keyed(per_minute(20)),
            login: RateLimiter::keyed(per_minute(6)),
            account: RateLimiter::keyed(
                per_minute(1).allow_burst(std::num::NonZeroU32::new(10).unwrap_or(std::num::NonZeroU32::MIN)),
            ),
        }
    }
}

pub fn check_limit<K: std::hash::Hash + Eq + Clone>(
    limiter: &DefaultKeyedRateLimiter<K>,
    key: K,
) -> Result<(), AppError> {
    // La tabla de IPs no crece sin fin: se purga lo que ya no está limitado.
    if limiter.len() > 10_000 {
        limiter.retain_recent();
    }
    limiter.check_key(&key).map_err(|_| AppError::TooMany)
}

/// IP del cliente. En IPv6 se agrupa por /64, que es lo que recibe un solo hogar.
///
/// La cabecera se lee de derecha a izquierda: cada proxy agrega al final la IP que vio, así que lo que
/// invente el cliente queda a la izquierda de la primera dirección que no es de un proxy nuestro.
pub fn client_ip(config: &Config, headers: &HeaderMap, peer: Option<SocketAddr>) -> IpAddr {
    let ours = |ip: &IpAddr| config.trusted_proxies.iter().any(|n| n.contains(ip));
    let mut ip = peer.map_or(IpAddr::V6(Ipv6Addr::UNSPECIFIED), |p| p.ip().to_canonical());
    if let Some(name) = config.client_ip_header.as_ref().filter(|_| ours(&ip)) {
        if !headers.contains_key(name) {
            static WARN: std::sync::Once = std::sync::Once::new();
            WARN.call_once(|| tracing::warn!("el proxy no envía {name}: los límites no distinguen clientes"));
        }
        let chain: Vec<&str> =
            headers.get_all(name).iter().flat_map(|v| v.to_str().unwrap_or("?").split(',')).collect();
        for hop in chain.iter().rev() {
            let Ok(hop) = hop.trim().parse::<IpAddr>() else { break };
            ip = hop.to_canonical();
            if !ours(&ip) {
                break;
            }
        }
    }
    match ip {
        IpAddr::V6(v6) => IpAddr::V6(Ipv6Addr::from_bits(v6.to_bits() & !u128::from(u64::MAX))),
        v4 => v4,
    }
}

pub struct ClientIp(pub IpAddr);

impl axum::extract::FromRequestParts<AppState> for ClientIp {
    type Rejection = std::convert::Infallible;
    async fn from_request_parts(
        parts: &mut axum::http::request::Parts,
        app: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let peer = parts.extensions.get::<ConnectInfo<SocketAddr>>().map(|c| c.0);
        Ok(Self(client_ip(&app.config, &parts.headers, peer)))
    }
}

/// Toda petición que modifica datos debe venir de nuestro propio origen.
pub async fn same_origin(State(app): State<AppState>, req: Request, next: Next) -> Response {
    if req.method().is_safe() {
        return next.run(req).await;
    }
    if from_same_origin(req.headers(), &app.config.base_url) {
        next.run(req).await
    } else {
        AppError::Forbidden.into_response()
    }
}

fn from_same_origin(headers: &HeaderMap, base_url: &str) -> bool {
    let text = |k: &str| headers.get(k).and_then(|v| v.to_str().ok());
    text("sec-fetch-site").is_none_or(|s| s == "same-origin") && text("origin") == Some(base_url)
}

pub fn cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(k, _)| *k == name)
        .map(|(_, v)| v.to_owned())
}

pub fn same_token(a: &str, b: &str) -> bool {
    a.as_bytes().ct_eq(b.as_bytes()).into()
}

pub fn random_token() -> Result<String, AppError> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|e| AppError::Internal(e.to_string()))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

pub fn is_token(s: &str) -> bool {
    s.len() == 32 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Doble envío: la cookie `__Host-` no puede ser fijada por un subdominio ni leída por JS.
pub struct Csrf {
    pub token: String,
    pub set_cookie: Option<HeaderValue>,
}

impl Csrf {
    fn cookie_name(app: &AppState) -> &'static str {
        if app.config.https() { "__Host-csrf" } else { "csrf" }
    }

    fn read(app: &AppState, headers: &HeaderMap) -> Option<String> {
        cookie(headers, Self::cookie_name(app)).filter(|v| is_token(v))
    }

    pub fn issue(app: &AppState, headers: &HeaderMap) -> Result<Self, AppError> {
        if let Some(token) = Self::read(app, headers) {
            return Ok(Self { token, set_cookie: None });
        }
        let token = random_token()?;
        let secure = if app.config.https() { "; Secure" } else { "" };
        let cookie = format!(
            "{}={token}; Path=/; HttpOnly; SameSite=Strict; Max-Age=86400{secure}",
            Self::cookie_name(app)
        );
        let value =
            HeaderValue::from_str(&cookie).map_err(|e| AppError::Internal(e.to_string()))?;
        Ok(Self { token, set_cookie: Some(value) })
    }

    pub fn verify(app: &AppState, headers: &HeaderMap, sent: &str) -> Result<(), AppError> {
        let cookie = Self::read(app, headers).ok_or(AppError::Forbidden)?;
        if same_token(&cookie, sent) {
            Ok(())
        } else {
            Err(AppError::Forbidden)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(peer: &str, forwarded: &[&str]) -> String {
        let config = Config {
            bind: "127.0.0.1:0".parse().unwrap(),
            base_url: "https://ejemplo.co".into(),
            database_path: "x".into(),
            client_ip_header: Some("x-forwarded-for".parse().unwrap()),
            trusted_proxies: ["127.0.0.1/32", "::1/128", "10.0.0.0/8"].map(|n| n.parse().unwrap()).into(),
            indexable: true,
        };
        let mut h = HeaderMap::new();
        for f in forwarded {
            h.append("x-forwarded-for", f.parse().unwrap());
        }
        client_ip(&config, &h, Some(peer.parse().unwrap())).to_string()
    }

    #[test]
    fn the_real_client_is_found_and_cannot_be_forged() {
        // Detrás del proxy, cada cliente cuenta por separado.
        assert_eq!(ip("127.0.0.1:5000", &["190.1.1.1"]), "190.1.1.1");
        assert_eq!(ip("127.0.0.1:5000", &["190.1.1.2"]), "190.1.1.2");
        // Lo que inventa el cliente queda a la izquierda, en la misma cabecera o en otra repetida.
        assert_eq!(ip("127.0.0.1:5000", &["8.8.8.8, 190.1.1.1"]), "190.1.1.1");
        assert_eq!(ip("127.0.0.1:5000", &["8.8.8.8", "190.1.1.1"]), "190.1.1.1");
        assert_eq!(ip("127.0.0.1:5000", &["127.0.0.1, 190.1.1.1"]), "190.1.1.1");
        // Dos proxies propios en cadena.
        assert_eq!(ip("127.0.0.1:5000", &["8.8.8.8, 190.1.1.1, 10.0.0.7"]), "190.1.1.1");
        // Quien se conecta directo no puede elegir su IP.
        assert_eq!(ip("200.2.2.2:5000", &["190.1.1.1"]), "200.2.2.2");
        // Basura: se queda con lo último confiable.
        assert_eq!(ip("127.0.0.1:5000", &["190.1.1.1, basura"]), "127.0.0.1");
        assert_eq!(ip("127.0.0.1:5000", &[]), "127.0.0.1");
        // IPv6: el mismo hogar es un solo cliente; IPv4 dentro de IPv6 se reconoce.
        assert_eq!(ip("[::1]:5000", &["2800:e2:1:2:a::1"]), ip("[::1]:5000", &["2800:e2:1:2:ffff::9"]));
        assert_eq!(ip("[::ffff:127.0.0.1]:5000", &["::ffff:190.1.1.1"]), "190.1.1.1");
    }
}
