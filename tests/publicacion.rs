//! Buscadores, caché, respaldo y resistencia a entradas hostiles, con la configuración de producción.

use std::{net::SocketAddr, path::PathBuf};

use axum::{
    Router,
    body::Body,
    extract::ConnectInfo,
    http::{Method, Request, StatusCode, header},
    response::Response,
};
use http_body_util::BodyExt;
use serde_json::Value;
use sqlx::SqlitePool;
use tommy_sangria::{app, backup, config::Config, db, security::random_token, state::AppState};
use tower::ServiceExt;

const BASE: &str = "https://tommy.example";

struct Site {
    app: Router,
    db: SqlitePool,
    dir: PathBuf,
}

impl Drop for Site {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

async fn text(r: Response) -> String {
    String::from_utf8_lossy(&r.into_body().collect().await.unwrap().to_bytes()).into_owned()
}

impl Site {
    async fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("tommy-pub-{}", random_token().unwrap()));
        let path = dir.join("tommy.db");
        let db = db::open(&path).await.unwrap();
        let config = Config {
            bind: "127.0.0.1:0".parse().unwrap(),
            base_url: BASE.into(),
            database_path: path,
            client_ip_header: Some("x-forwarded-for".parse().unwrap()),
            trusted_proxies: vec!["127.0.0.1/32".parse().unwrap()],
            indexable: true,
        };
        let app = app(AppState::new(config, db.clone()))
            .layer(axum::Extension(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 9)))));
        Self { app, db, dir }
    }

    async fn send(&self, r: Request<Body>) -> Response {
        self.app.clone().oneshot(r).await.unwrap()
    }

    async fn get(&self, path: &str) -> Response {
        self.send(Request::get(path).body(Body::empty()).unwrap()).await
    }

    async fn page(&self, path: &str) -> String {
        let r = self.get(path).await;
        assert_eq!(r.status(), StatusCode::OK, "{path}");
        text(r).await
    }

    async fn run(&self, sql: &'static str) {
        sqlx::raw_sql(sql).execute(&self.db).await.unwrap();
    }
}

/// Los bloques JSON-LD de una página, ya interpretados.
fn data(html: &str) -> Vec<Value> {
    html.split("<script type=\"application/ld+json\">")
        .skip(1)
        .map(|s| serde_json::from_str(s.split("</script>").next().unwrap()).expect("JSON-LD válido"))
        .collect()
}

fn of<'a>(blocks: &'a [Value], kind: &str) -> &'a Value {
    blocks.iter().find(|b| b["@type"] == kind).unwrap_or_else(|| panic!("falta {kind}"))
}

#[tokio::test]
async fn structured_data_and_llms_follow_the_panel() {
    let s = Site::new().await;
    s.run("UPDATE product_variants SET price_cop = 51234 WHERE id = 1;
           UPDATE products SET active = 0 WHERE id = 2;
           UPDATE zones SET name = 'Palmira', fee_cop = 12000 WHERE id = 3;
           UPDATE zones SET active = 0 WHERE id = 2;
           UPDATE faqs SET question = '¿Tienen </script><b>promos</b>?' WHERE id = 1;
           UPDATE faqs SET on_home = 0, answer = 'Respuesta solo del chat' WHERE id = 2;
           UPDATE faqs SET active = 0 WHERE id = 3;
           UPDATE settings SET value = '573000000001' WHERE key = 'whatsapp';").await;

    let home = s.page("/").await;
    let blocks = data(&home);
    let shop = of(&blocks, "FoodEstablishment");
    assert_eq!(shop["telephone"], "+573000000001");
    assert_eq!(shop["priceRange"], "$48.000 - $150.000 COP");
    let cities: Vec<&str> = shop["areaServed"].as_array().unwrap().iter().map(|c| c["name"].as_str().unwrap()).collect();
    assert_eq!(cities, ["Cali", "Palmira"]);
    let faq = of(&blocks, "FAQPage")["mainEntity"].as_array().unwrap();
    assert_eq!(faq[0]["name"], "¿Tienen </script><b>promos</b>?");
    assert_eq!(faq.len(), 4, "solo las que se ven en la portada");
    assert!(home.contains("<title>Sangría artesanal en Cali y Palmira | Tommy Sangría</title>"));

    let blocks = data(&s.page("/producto/sangria-tinta").await);
    assert_eq!(of(&blocks, "Product")["offers"][0]["price"], 51234);
    assert_eq!(of(&blocks, "BreadcrumbList")["itemListElement"][2]["item"], format!("{BASE}/producto/sangria-tinta"));

    let llms = s.page("/llms.txt").await;
    for yes in ["$51.234", "Palmira", "Domicilio: $12.000", "573000000001", "Respuesta solo del chat", "producto/sangria-tinta"] {
        assert!(llms.contains(yes), "llms.txt sin {yes}\n{llms}");
    }
    for no in ["Jamundí](", "sangria-blanca", "¿Cómo pago?"] {
        assert!(!llms.contains(no), "llms.txt con {no}");
    }

    let map = s.page("/sitemap.xml").await;
    assert!(map.contains("/entregas/palmira<") && map.contains("/producto/sangria-tinta</loc><lastmod>2"));
    assert!(!map.contains("jamundi") && !map.contains("sangria-blanca") && !map.contains("admin"));
    for loc in map.split("<loc>").skip(1) {
        let path = loc.split("</loc>").next().unwrap().strip_prefix(BASE).unwrap();
        let html = s.page(path).await;
        assert!(html.contains(&format!("<link rel=\"canonical\" href=\"{BASE}{path}\">")), "{path}");
        assert!(!html.contains("content=\"noindex"), "{path}");
        assert_eq!(html.matches("<h1").count(), 1, "{path}");
        data(&html);
    }
    assert_eq!(s.get("/entregas/jamundi").await.status(), StatusCode::NOT_FOUND);
    let robots = s.page("/robots.txt").await;
    assert!(robots.contains("Disallow: /admin\n") && robots.contains(&format!("Sitemap: {BASE}/sitemap.xml")));
}

#[tokio::test]
async fn unchanged_pages_and_photos_are_not_sent_twice() {
    let s = Site::new().await;
    let id = "0123456789abcdef0123456789abcdef";
    sqlx::query("INSERT INTO images (id, width, height, small, large) VALUES (?, 600, 600, x'01', x'0203')").bind(id).execute(&s.db).await.unwrap();
    s.run("UPDATE products SET image_id = '0123456789abcdef0123456789abcdef' WHERE id = 1").await;
    let photo = format!("/foto/{id}/l");
    for path in ["/", "/catalogo", "/producto/sangria-tinta", "/entregas/cali", "/llms.txt", "/sitemap.xml", "/robots.txt", &photo] {
        let first = s.get(path).await;
        let etag = first.headers()[header::ETAG].clone();
        let again = |tag: header::HeaderValue| s.send(Request::get(path).header(header::IF_NONE_MATCH, tag).body(Body::empty()).unwrap());
        let r = again(etag.clone()).await;
        assert_eq!((r.status(), &r.headers()[header::ETAG]), (StatusCode::NOT_MODIFIED, &etag), "{path}");
        assert!(text(r).await.is_empty());
        assert_eq!(again("\"otra\"".parse().unwrap()).await.status(), StatusCode::OK, "{path}");
    }
    // Tras un cambio en el panel, la versión guardada deja de valer.
    let old = s.get("/").await.headers()[header::ETAG].clone();
    s.run("UPDATE product_variants SET price_cop = 1000 WHERE id = 1").await;
    let r = s.send(Request::get("/").header(header::IF_NONE_MATCH, old).body(Body::empty()).unwrap()).await;
    assert_eq!(r.status(), StatusCode::OK);
    assert_eq!(s.get(&photo).await.headers()[header::CACHE_CONTROL], "public, max-age=31536000, immutable");
    let mode: String = sqlx::query_scalar("PRAGMA journal_mode").fetch_one(&s.db).await.unwrap();
    assert_eq!(mode, "wal");
}

#[tokio::test]
async fn production_headers_are_strict_everywhere() {
    let s = Site::new().await;
    for path in ["/", "/admin", "/admin/entrar", "/admin/no-existe", "/pedido/x", "/api/chat", "/nada", "/reservar", "/llms.txt"] {
        let r = s.get(path).await;
        let h = |k: &str| r.headers().get(k).map(|v| v.to_str().unwrap().to_owned()).unwrap_or_default();
        let csp = h("content-security-policy");
        assert!(csp.contains("default-src 'none'") && csp.contains("frame-ancestors 'none'") && !csp.contains("unsafe"), "{path}");
        assert_eq!(h("x-frame-options"), "DENY", "{path}");
        assert_eq!(h("x-content-type-options"), "nosniff", "{path}");
        assert!(h("strict-transport-security").starts_with("max-age=63072000"), "{path}");
        if path.starts_with("/admin") {
            assert_eq!((h("cache-control"), h("x-robots-tag")), ("no-store".into(), "noindex, nofollow".into()), "{path}");
        }
        if path == "/" {
            assert_eq!(h("x-robots-tag"), "", "la portada sí se indexa");
        }
    }
    let cookie = s.get("/admin/entrar").await.headers()[header::SET_COOKIE].to_str().unwrap().to_owned();
    assert!(cookie.starts_with("__Host-csrf=") && cookie.contains("; Secure") && cookie.contains("HttpOnly"), "{cookie}");
}

#[tokio::test]
async fn backups_work_while_the_site_is_in_use() {
    let s = Site::new().await;
    let (db, copies) = (s.db.clone(), s.dir.join("respaldos"));
    let writer = tokio::spawn(async move {
        for i in 0..400_i64 {
            sqlx::query("INSERT INTO audit_log (username, action) VALUES ('x', ?)").bind(i.to_string()).execute(&db).await.unwrap();
        }
    });
    let source = s.dir.join("tommy.db");
    let mut last = PathBuf::new();
    for _ in 0..5 {
        last = backup::run(&source, &copies, 3).await.unwrap();
        assert_eq!(s.get("/").await.status(), StatusCode::OK);
        tokio::time::sleep(std::time::Duration::from_millis(3)).await;
    }
    writer.await.unwrap();
    std::fs::write(copies.join("notas.db"), "ajeno").unwrap();
    last = backup::run(&source, &copies, 3).await.unwrap_or(last);
    let mut names: Vec<_> = std::fs::read_dir(&copies).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    assert_eq!(names.len(), 4, "tres copias y el archivo ajeno intacto: {names:?}");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&last).unwrap().permissions().mode() & 0o777, 0o600);
    }
    // La copia sirve como base completa.
    let restored = db::open(&last).await.unwrap();
    let (rows, products): (i64, i64) =
        sqlx::query_as("SELECT (SELECT count(*) FROM audit_log), (SELECT count(*) FROM products)").fetch_one(&restored).await.unwrap();
    assert_eq!((rows, products), (400, 7));
    restored.close().await;

    let missing = s.dir.join("no-existe.db");
    assert!(backup::run(&missing, &copies, 3).await.is_err() && !missing.exists());
    assert!(std::fs::read_dir(&copies).unwrap().all(|e| !e.unwrap().file_name().to_string_lossy().ends_with("parcial")));
}

#[tokio::test]
async fn hostile_input_never_causes_a_server_error() {
    let s = Site::new().await;
    let nasty = [
        "%00", "%FF%FE", "..%2f..%2fetc%2fpasswd", "'%20OR%201=1--", "%F0%9F%8D%B7", "-1", "9223372036854775808",
        "0000-00-00", "9999-12-31", "-9999-01-01", "%2B999999-12-31", "NaN", "%3Cscript%3E", "", "%E2%80%AE",
        "0123456789abcdef0123456789abcdef",
    ];
    let mut n = 0_u32;
    let mut ip = || {
        n += 1;
        format!("190.{}.{}.{}", n / 65536 % 256, n / 256 % 256, n % 256)
    };
    for v in nasty {
        for path in [
            format!("/producto/{v}"), format!("/entregas/{v}"), format!("/foto/{v}/s"), format!("/foto/0123456789abcdef0123456789abcdef/{v}"),
            format!("/pedido/{v}"), format!("/a/{v}/{v}"), format!("/api/franjas?fecha={v}"), format!("/reservar?agregar={v}"),
            format!("/ayuda?q={v}"), format!("/admin/{v}"), format!("/{v}"),
        ] {
            for method in [Method::GET, Method::HEAD, Method::POST, Method::DELETE] {
                let r = s.send(Request::builder().method(method.clone()).uri(&path).header("x-forwarded-for", ip()).header(header::ORIGIN, BASE)
                    .header(header::COOKIE, format!("__Host-sesion={v}; __Host-csrf={v}; =;;")).header(header::IF_NONE_MATCH, "\"\", W/, ,")
                    .body(Body::from(vec![0xFF, 0, 0x25])).unwrap()).await;
                assert!(r.status().as_u16() < 500, "{method} {path} -> {}", r.status());
            }
        }
        let token = "0123456789abcdef0123456789abcdef";
        for idem in [v, token] {
            let form = format!("csrf={token}&idem={idem}&q_{v}={v}&q_1={v}&q_9=1&n_9={v}&nombre={v}&celular={v}&zona={v}&direccion={v}&fecha={v}&franja={v}&notas={v}&mayor=si&datos=si");
            let r = s.send(Request::post("/reservar").header(header::CONTENT_TYPE, "application/x-www-form-urlencoded").header(header::ORIGIN, BASE)
                .header("x-forwarded-for", ip()).header(header::COOKIE, format!("__Host-csrf={token}")).body(Body::from(form)).unwrap()).await;
            assert!(r.status().is_client_error(), "{v} -> {}", r.status());
        }
        for (kind, body) in [("application/json", format!("{{\"pregunta\":\"{v}\"}}")), ("application/json", "[".repeat(5000)), ("text/plain", v.to_owned())] {
            let r = s.send(Request::post("/api/chat").header(header::CONTENT_TYPE, kind).header(header::ORIGIN, BASE).header("x-forwarded-for", ip()).body(Body::from(body)).unwrap()).await;
            assert!(r.status().as_u16() < 500);
        }
    }
}
