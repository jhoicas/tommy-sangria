//! Panel de administración. Todo lo que cuelga de `router()` pasa por `guard`,
//! salvo la página de entrada, y todo formulario se lee con `Fields`, que exige el token CSRF.

use axum::{
    Form, Router,
    extract::{DefaultBodyLimit, FromRequest, Request, State},
    middleware::{Next, from_fn_with_state},
    response::{IntoResponse, Redirect, Response},
    routing::{get, post},
};
use maud::{DOCTYPE, Html, html};
use serde::Deserialize;

use crate::{
    art, assets,
    auth::{self, Session},
    error::AppError,
    order::clean,
    photos, security,
    state::AppState,
    views::head_common,
};

mod account;
mod content;
mod delivery;
mod knowledge;
mod orders;
mod products;
mod settings;

pub fn router(state: &AppState) -> Router<AppState> {
    let private = Router::new()
        .route("/admin", get(orders::list))
        .route("/admin/pedidos/{id}", get(orders::detail).post(orders::set_status))
        .route("/admin/productos", get(products::list))
        .route("/admin/productos/nuevo", get(products::new).post(products::create))
        .route("/admin/productos/{id}", get(products::edit).post(products::update))
        .route("/admin/productos/{id}/estado", post(products::toggle))
        .route(
            "/admin/productos/{id}/foto",
            post(products::upload).layer(DefaultBodyLimit::max(photos::MAX_BYTES + 64 * 1024)),
        )
        .route("/admin/productos/{id}/foto/quitar", post(products::remove_photo))
        .route("/admin/textos", get(content::texts).post(content::save_texts))
        .route("/admin/avisos", get(content::banners))
        .route("/admin/avisos/nuevo", get(content::new_banner).post(content::create_banner))
        .route("/admin/avisos/{id}", get(content::edit_banner).post(content::update_banner))
        .route("/admin/avisos/{id}/borrar", post(content::delete_banner))
        .route("/admin/preguntas", get(knowledge::list))
        .route("/admin/preguntas/nueva", get(knowledge::new).post(knowledge::create))
        .route("/admin/preguntas/{id}", get(knowledge::edit).post(knowledge::update))
        .route("/admin/preguntas/{id}/borrar", post(knowledge::delete))
        .route("/admin/entregas", get(delivery::page).post(delivery::save))
        .route("/admin/entregas/bloquear", post(delivery::block))
        .route("/admin/entregas/desbloquear", post(delivery::unblock))
        .route("/admin/ajustes", get(settings::page).post(settings::save))
        .route("/admin/cuenta", get(account::page).post(account::change))
        .route("/admin/salir", post(account::logout))
        .route_layer(from_fn_with_state(state.clone(), guard));
    Router::new()
        .route("/admin/entrar", get(account::login_page).post(account::login))
        .merge(private)
        .layer(DefaultBodyLimit::max(128 * 1024))
}

async fn guard(State(app): State<AppState>, mut req: Request, next: Next) -> Response {
    match auth::current(&app, req.headers()).await {
        Ok(Some(session)) => {
            req.extensions_mut().insert(session);
            next.run(req).await
        }
        Ok(None) => Redirect::to("/admin/entrar").into_response(),
        Err(e) => e.into_response(),
    }
}

/// Campos de un formulario del panel. Solo se obtienen si el token CSRF es el de la sesión.
pub struct Fields {
    pairs: Vec<(String, String)>,
    pub session: Session,
}

impl FromRequest<AppState> for Fields {
    type Rejection = AppError;
    async fn from_request(req: Request, state: &AppState) -> Result<Self, AppError> {
        let session = req.extensions().get::<Session>().cloned().ok_or(AppError::Forbidden)?;
        let Form(pairs) = Form::<Vec<(String, String)>>::from_request(req, state)
            .await
            .map_err(|_| AppError::Forbidden)?;
        let fields = Self { pairs, session };
        if security::same_token(fields.get("csrf"), &fields.session.csrf) {
            Ok(fields)
        } else {
            Err(AppError::Forbidden)
        }
    }
}

type Problems = Vec<String>;

impl Fields {
    pub fn get(&self, key: &str) -> &str {
        self.pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str()).unwrap_or_default()
    }
    pub fn on(&self, key: &str) -> bool {
        self.get(key) == "1"
    }
    fn sized(&self, v: String, label: &str, min: usize, max: usize, bad: &mut Problems) -> String {
        let n = v.chars().count();
        if n < min {
            bad.push(format!("Falta completar «{label}»."));
        } else if n > max {
            bad.push(format!("«{label}» admite hasta {max} letras y tiene {n}."));
        }
        v
    }
    /// Texto de una sola línea.
    pub fn line(&self, key: &str, label: &str, min: usize, max: usize, bad: &mut Problems) -> String {
        self.sized(clean(self.get(key)), label, min, max, bad)
    }
    /// Texto que puede tener párrafos.
    pub fn text(&self, key: &str, label: &str, min: usize, max: usize, bad: &mut Problems) -> String {
        let v = self.get(key).lines().map(clean).collect::<Vec<_>>().join("\n");
        self.sized(v.trim().to_owned(), label, min, max, bad)
    }
    pub fn int(&self, key: &str, label: &str, min: i64, max: i64, bad: &mut Problems) -> i64 {
        match self.get(key).trim().parse() {
            Ok(n) if (min..=max).contains(&n) => n,
            _ => {
                bad.push(format!("«{label}» debe ser un número de {min} a {max}."));
                min
            }
        }
    }
}

#[derive(Deserialize)]
pub struct Flash {
    ok: Option<u8>,
}

fn saved(path: &str) -> Response {
    Redirect::to(&format!("{path}?ok=1")).into_response()
}

const NAV: [(&str, &str); 8] = [
    ("/admin", "Pedidos"),
    ("/admin/productos", "Productos"),
    ("/admin/textos", "Textos"),
    ("/admin/avisos", "Avisos"),
    ("/admin/preguntas", "Preguntas y chat"),
    ("/admin/entregas", "Entregas"),
    ("/admin/ajustes", "Pagos y WhatsApp"),
    ("/admin/cuenta", "Mi cuenta"),
];

struct Screen<'a> {
    title: &'a str,
    /// Sección del menú a la que pertenece.
    section: &'a str,
    flash: Option<u8>,
    problems: &'a [String],
}

fn screen(session: &Session, s: Screen, body: Html) -> Html {
    shell(s.title, html! {
        header.bar {
            a.brand href="/admin" { (art::mark()) span { "Panel" } }
            a href="/" target="_blank" { "Ver la página" }
            form method="post" action="/admin/salir" { (csrf(session)) button.link type="submit" { "Salir" } }
        }
        div.frame {
            nav.side aria-label="Panel" {
                @for (path, label) in NAV {
                    a href=(path) aria-current=[(path == s.section).then_some("page")] { (label) }
                }
            }
            main id="contenido" tabindex="-1" {
                h1 { (s.title) }
                @if s.flash.is_some() && s.problems.is_empty() { p.good role="status" { "Cambios guardados. Ya se ven en la página." } }
                @if !s.problems.is_empty() {
                    div.summary-errors role="alert" { p { "No guardamos nada todavía. Corrige esto:" } ul { @for p in s.problems { li { (p) } } } }
                }
                (body)
            }
        }
    })
}

fn shell(title: &str, body: Html) -> Html {
    html! {
        (DOCTYPE)
        html lang="es-CO" {
            head {
                (head_common(&format!("{title} | Panel Tommy Sangría")))
                link rel="stylesheet" href=(assets::url("admin.css"));
                meta name="robots" content="noindex, nofollow";
                script src=(assets::url("admin.js")) defer {}
            }
            body.panel { a.skip href="#contenido" { "Saltar al contenido" } (body) }
        }
    }
}

fn csrf(s: &Session) -> Html {
    html! { input type="hidden" name="csrf" value=(s.csrf); }
}

fn field(label: &str, name: &str, value: &str, max: usize, required: bool, hint: &str) -> Html {
    html! {
        div.field {
            label for=(name) { (label) }
            input id=(name) name=(name) type="text" value=(value) maxlength=(max) required[required] aria-describedby=[(!hint.is_empty()).then(|| format!("h-{name}"))];
            @if !hint.is_empty() { p.hint id={ "h-" (name) } { (hint) } }
        }
    }
}

fn area(label: &str, name: &str, value: &str, max: usize, required: bool, hint: &str) -> Html {
    html! {
        div.field {
            label for=(name) { (label) }
            textarea id=(name) name=(name) rows=(if max > 2000 { 16 } else { 4 }) maxlength=(max) required[required] aria-describedby=[(!hint.is_empty()).then(|| format!("h-{name}"))] { (value) }
            @if !hint.is_empty() { p.hint id={ "h-" (name) } { (hint) } }
        }
    }
}

fn number(label: &str, name: &str, value: i64, min: i64, max: i64) -> Html {
    html! {
        div.field.short {
            label for=(name) { (label) }
            input id=(name) name=(name) type="number" value=(value) min=(min) max=(max) required;
        }
    }
}

fn tick(label: &str, name: &str, on: bool) -> Html {
    html! { label.check { input type="checkbox" name=(name) value="1" checked[on]; span { (label) } } }
}

fn save_button() -> Html {
    html! { p.actions { button.btn type="submit" { "Guardar" } } }
}
