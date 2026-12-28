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

use crate::{error::AppError, state::AppState};

pub const CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self'; \
font-src 'self'; connect-src 'self'; manifest-src 'self'; form-action 'self'; base-uri 'none'; \
frame-ancestors 'none'; require-trusted-types-for 'script'; trusted-types 'none'";

pub async fn headers(State(app): State<AppState>, req: Request, next: Next) -> Response {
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
    if !app.config.indexable {
        set("x-robots-tag", "noindex, nofollow");
    }
    if !h.contains_key(header::CACHE_CONTROL) {
        h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    }
    res
}

type KeyedLimiter = DefaultKeyedRateLimiter<IpAddr>;

pub struct Limiters {
    pub orders: KeyedLimiter,
    pub availability: KeyedLimiter,
}

impl Default for Limiters {
    fn default() -> Self {
        let per_minute = |n: u32| {
            Quota::per_minute(std::num::NonZeroU32::new(n).unwrap_or(std::num::NonZeroU32::MIN))
        };
        Self {
            orders: RateLimiter::keyed(per_minute(8)),
            availability: RateLimiter::keyed(per_minute(60)),
        }
    }
}

pub fn check_limit(limiter: &KeyedLimiter, ip: IpAddr) -> Result<(), AppError> {
    // La tabla de IPs no crece sin fin: se purga lo que ya no está limitado.
    if limiter.len() > 10_000 {
        limiter.retain_recent();
    }
    limiter.check_key(&ip).map_err(|_| AppError::TooMany)
}

/// IP del cliente. En IPv6 se agrupa por /64, que es lo que recibe un solo hogar.
pub fn client_ip(app: &AppState, headers: &HeaderMap, peer: Option<SocketAddr>) -> IpAddr {
    let from_proxy = app
        .config
        .client_ip_header
        .as_ref()
        .and_then(|name| headers.get(name))
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim().parse().ok());
    let ip = from_proxy
        .or(peer.map(|p| p.ip()))
        .unwrap_or(IpAddr::V6(Ipv6Addr::UNSPECIFIED));
    match ip.to_canonical() {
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
        Ok(Self(client_ip(app, &parts.headers, peer)))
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
        let name = Self::cookie_name(app);
        headers
            .get_all(header::COOKIE)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .flat_map(|v| v.split(';'))
            .filter_map(|pair| pair.trim().split_once('='))
            .find(|(k, v)| *k == name && is_token(v))
            .map(|(_, v)| v.to_owned())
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
        if bool::from(cookie.as_bytes().ct_eq(sent.as_bytes())) {
            Ok(())
        } else {
            Err(AppError::Forbidden)
        }
    }
}
