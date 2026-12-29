//! Pruebas de extremo a extremo sobre la aplicación real y una base SQLite en archivo temporal.

use std::path::PathBuf;

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
    response::Response,
};
use http_body_util::BodyExt;
use sqlx::SqlitePool;
use time::Duration;
use tommy_sangria::{app, config::Config, db, format, security::random_token, state::AppState};
use tower::ServiceExt;

const CSRF: &str = "0123456789abcdef0123456789abcdef";

struct Site {
    app: Router,
    db: SqlitePool,
    path: PathBuf,
}

impl Drop for Site {
    fn drop(&mut self) {
        for suffix in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{suffix}", self.path.display()));
        }
    }
}

async fn site_at(base_url: &str) -> Site {
    let path = std::env::temp_dir().join(format!("tommy-{}.db", random_token().unwrap()));
    let db = db::open(&path).await.unwrap();
    let config = Config {
        bind: "127.0.0.1:0".parse().unwrap(),
        base_url: base_url.into(),
        database_path: path.clone(),
        client_ip_header: Some("x-test-ip".parse().unwrap()),
            trusted_proxies: vec!["127.0.0.1/32".parse().unwrap()],
        indexable: false,
    };
    Site { app: app(AppState::new(config, db.clone())).layer(axum::Extension(axum::extract::ConnectInfo(std::net::SocketAddr::from(([127, 0, 0, 1], 9))))), db, path }
}

async fn site() -> Site {
    site_at("http://localhost:8080").await
}

fn day(offset: i64) -> String {
    format::iso(format::today_bogota() + Duration::days(offset))
}

fn valid() -> Vec<(String, String)> {
    [
        ("csrf", CSRF.to_owned()),
        ("idem", random_token().unwrap()),
        ("q_1", "2".into()),
        ("q_9", "1".into()),
        ("n_9", "Feliz día, Ana".into()),
        ("zona", "2".into()),
        ("direccion", "Calle 10 # 5-20, Centro".into()),
        ("fecha", day(5)),
        ("franja", "1".into()),
        ("nombre", "Ana Pérez".into()),
        ("celular", "300 123 4567".into()),
        ("notas", "".into()),
        ("mayor", "si".into()),
        ("datos", "si".into()),
    ]
    .map(|(k, v)| (k.to_owned(), v))
    .to_vec()
}

fn with(mut f: Vec<(String, String)>, key: &str, value: &str) -> Vec<(String, String)> {
    f.retain(|(k, _)| k != key);
    f.push((key.into(), value.into()));
    f
}

fn request(form: &[(String, String)], origin: &str, ip: &str) -> Request<Body> {
    let enc = |s: &str| {
        percent_encoding::utf8_percent_encode(s, percent_encoding::NON_ALPHANUMERIC).to_string()
    };
    let body = form.iter().map(|(k, v)| format!("{}={}", enc(k), enc(v))).collect::<Vec<_>>().join("&");
    Request::post("/reservar")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header(header::ORIGIN, origin)
        .header(header::COOKIE, format!("csrf={CSRF}"))
        .header("x-test-ip", ip)
        .body(Body::from(body))
        .unwrap()
}

async fn send(s: &Site, form: &[(String, String)], ip: &str) -> Response {
    s.app.clone().oneshot(request(form, "http://localhost:8080", ip)).await.unwrap()
}

async fn get(s: &Site, path: &str) -> Response {
    s.app.clone().oneshot(Request::get(path).body(Body::empty()).unwrap()).await.unwrap()
}

async fn text(r: Response) -> String {
    String::from_utf8(r.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap()
}

fn location(r: &Response) -> String {
    r.headers()[header::LOCATION].to_str().unwrap().to_owned()
}

async fn orders(s: &Site) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM orders").fetch_one(&s.db).await.unwrap()
}

#[tokio::test]
async fn a_valid_booking_is_saved_with_server_prices() {
    let s = site().await;
    let r = send(&s, &with(valid(), "precio", "1"), "10.0.0.1").await;
    assert_eq!(r.status(), StatusCode::SEE_OTHER);
    let page = text(get(&s, &location(&r)).await).await;
    // 2 x 45.000 + 85.000
    assert!(page.contains("$175.000"), "{page}");
    assert!(page.contains("https://wa.me/573153010007?text="));
    assert!(page.contains("Jamund%C3%AD"));
    assert!(page.contains("Feliz día, Ana"));
}

#[tokio::test]
async fn sending_the_same_form_twice_creates_one_order() {
    let s = site().await;
    let form = valid();
    let (a, b) = tokio::join!(send(&s, &form, "10.0.0.1"), send(&s, &form, "10.0.0.1"));
    assert_eq!(location(&a), location(&b));
    assert_eq!(orders(&s).await, 1);
}

#[tokio::test]
async fn the_last_place_is_sold_once() {
    let s = site().await;
    sqlx::query("UPDATE time_slots SET capacity = 1").execute(&s.db).await.unwrap();
    let results = {
        let mut set = tokio::task::JoinSet::new();
        for i in 0..12 {
            let (app, form) = (s.app.clone(), valid());
            set.spawn(async move {
                let req = request(&form, "http://localhost:8080", &format!("10.0.1.{i}"));
                app.oneshot(req).await.unwrap().status()
            });
        }
        set.join_all().await
    };
    assert_eq!(results.iter().filter(|s| **s == StatusCode::SEE_OTHER).count(), 1, "{results:?}");
    assert_eq!(orders(&s).await, 1);
    let left = text(get(&s, &format!("/api/franjas?fecha={}", day(5))).await).await;
    assert!(left.contains("\"libres\":[2,3]"), "{left}");
}

#[tokio::test]
async fn invalid_bookings_are_rejected_and_keep_what_was_typed() {
    let s = site().await;
    sqlx::query("INSERT INTO blocked_dates(date) VALUES (?)").bind(day(6)).execute(&s.db).await.unwrap();
    let cases = [
        ("fecha", day(-1), "La primera fecha disponible"),
        ("fecha", day(400), "recibimos reservas hasta"),
        ("fecha", day(6), "no hacemos entregas"),
        ("fecha", "2027-02-30".into(), "Elige la fecha"),
        ("q_1", "21".into(), "de 1 a 20"),
        ("q_1", "-3".into(), "de 1 a 20"),
        ("q_1", "1.5".into(), "de 1 a 20"),
        ("q_999", "1".into(), "ya no está disponible"),
        ("zona", "77".into(), "Elige la ciudad"),
        ("franja", "77".into(), "Elige la franja"),
        ("celular", "123".into(), "celular válido"),
        ("mayor", "no".into(), "18 años"),
        ("datos", "".into(), "autorización"),
        ("direccion", "x".repeat(161), "dirección completa"),
    ];
    for (i, (field, value, message)) in cases.into_iter().enumerate() {
        let r = send(&s, &with(valid(), field, &value), &format!("10.0.2.{i}")).await;
        assert_eq!(r.status(), StatusCode::UNPROCESSABLE_ENTITY, "{field}={value}");
        let page = text(r).await;
        assert!(page.contains(message), "{field}={value}: falta «{message}»");
        assert!(page.contains("Ana Pérez"), "se perdió el nombre");
    }
    assert_eq!(orders(&s).await, 0);
}

#[tokio::test]
async fn a_product_paused_after_choosing_it_is_reported() {
    let s = site().await;
    sqlx::query("UPDATE products SET active = 0 WHERE id = 1").execute(&s.db).await.unwrap();
    let r = send(&s, &valid(), "10.0.0.1").await;
    assert_eq!(r.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert!(text(r).await.contains("ya no está disponible"));
    assert_eq!(get(&s, "/producto/sangria-tinta").await.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn html_in_the_form_is_escaped_and_cannot_forge_message_lines() {
    let s = site().await;
    let evil = "<script>alert(1)</script>\r\nTotal: $0";
    let r = send(&s, &with(valid(), "nombre", evil), "10.0.0.1").await;
    let page = text(get(&s, &location(&r)).await).await;
    assert!(!page.contains("<script>alert"));
    assert!(page.contains("&lt;script&gt;"));
    assert!(!page.contains("%0ATotal%3A%20%240"), "salto de línea inyectado en WhatsApp");

    // Tampoco se puede romper el JSON-LD desde contenido editable.
    sqlx::query("UPDATE faqs SET answer = '</script><img src=x>' WHERE id = 1").execute(&s.db).await.unwrap();
    let home = text(get(&s, "/").await).await;
    assert!(!home.contains("</script><img"));
}

#[tokio::test]
async fn cross_site_and_missing_csrf_are_forbidden() {
    let s = site().await;
    for origin in ["https://malo.example", "null"] {
        let r = s.app.clone().oneshot(request(&valid(), origin, "10.0.0.1")).await.unwrap();
        assert_eq!(r.status(), StatusCode::FORBIDDEN);
    }
    let r = send(&s, &with(valid(), "csrf", &random_token().unwrap()), "10.0.0.1").await;
    assert_eq!(r.status(), StatusCode::FORBIDDEN);
    let mut req = request(&valid(), "http://localhost:8080", "10.0.0.1");
    req.headers_mut().remove(header::COOKIE);
    assert_eq!(s.app.clone().oneshot(req).await.unwrap().status(), StatusCode::FORBIDDEN);
    assert_eq!(orders(&s).await, 0);
}

#[tokio::test]
async fn booking_is_rate_limited_per_ip() {
    let s = site().await;
    let bad = with(valid(), "nombre", "");
    for _ in 0..8 {
        assert_eq!(send(&s, &bad, "10.9.9.9").await.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }
    assert_eq!(send(&s, &bad, "10.9.9.9").await.status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(send(&s, &bad, "10.9.9.8").await.status(), StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn transfer_details_follow_the_settings() {
    let s = site().await;
    let url = location(&send(&s, &valid(), "10.0.0.1").await);
    assert!(text(get(&s, &url).await).await.contains("Te enviaremos los datos para transferir"));

    sqlx::query("UPDATE settings SET value = '@prueba1' WHERE key = 'breb_key'").execute(&s.db).await.unwrap();
    assert!(text(get(&s, &url).await).await.contains("@prueba1"));

    sqlx::query("UPDATE settings SET value = '0' WHERE key = 'close_transfer'").execute(&s.db).await.unwrap();
    let page = text(get(&s, &url).await).await;
    assert!(!page.contains("@prueba1") && page.contains("wa.me"));
}

#[tokio::test]
async fn every_response_carries_the_security_headers() {
    let s = site_at("https://tommy.example").await;
    for path in ["/", "/reservar", "/no-existe", "/robots.txt", "/pedido/../../etc/passwd", "/a/x/..%2f..%2fCargo.toml"] {
        let r = get(&s, path).await;
        let h = r.headers();
        let csp = h["content-security-policy"].to_str().unwrap();
        assert!(!csp.contains("unsafe"));
        assert!(csp.contains("frame-ancestors 'none'"));
        assert_eq!(h["x-content-type-options"], "nosniff");
        assert!(h["strict-transport-security"].to_str().unwrap().contains("max-age=63072000"));
        assert!(h.contains_key("referrer-policy") && h.contains_key("permissions-policy"));
        assert!(h.contains_key("x-robots-tag"));
    }
    assert_eq!(get(&s, "/a/x/..%2f..%2fCargo.toml").await.status(), StatusCode::NOT_FOUND);
    let form = get(&s, "/reservar").await;
    let cookie = form.headers()[header::SET_COOKIE].to_str().unwrap().to_owned();
    assert!(cookie.starts_with("__Host-csrf="));
    for flag in ["HttpOnly", "Secure", "SameSite=Strict", "Path=/"] {
        assert!(cookie.contains(flag), "{cookie}");
    }
    assert_eq!(form.headers()[header::CACHE_CONTROL], "no-store");
}
