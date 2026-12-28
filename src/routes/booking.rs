use axum::{
    Form, Json,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Redirect, Response},
};
use serde::Deserialize;

use crate::{
    db,
    error::AppError,
    format::{parse_iso, today_bogota},
    order::{self, Draft, Errors, PlaceError},
    security::{self, ClientIp, Csrf},
    state::AppState,
    views,
};

#[derive(Deserialize)]
pub struct Preselect {
    agregar: Option<i64>,
}

pub async fn form(
    State(app): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<Preselect>,
) -> Result<Response, AppError> {
    let mut draft = Draft { idem: security::random_token()?, ..Draft::default() };
    if let Some(id) = q.agregar {
        draft.quantities.insert(id, "1".into());
    }
    render(&app, &headers, draft, Vec::new()).await
}

async fn render(
    app: &AppState,
    headers: &HeaderMap,
    mut draft: Draft,
    errors: Errors,
) -> Result<Response, AppError> {
    let csrf = Csrf::issue(app, headers)?;
    draft.csrf = csrf.token;
    let settings = db::settings(&app.db).await?;
    let (catalog, zones, slots, rules) = tokio::try_join!(
        db::catalog(&app.db),
        db::zones(&app.db),
        order::slots(&app.db, parse_iso(&draft.date)),
        order::rules(&app.db, &settings, today_bogota())
    )?;
    let status = if errors.is_empty() { StatusCode::OK } else { StatusCode::UNPROCESSABLE_ENTITY };
    let page = views::booking::form(
        &app.config, &settings, &catalog, &zones, &slots, &rules, &draft, &errors,
    );
    let mut res = (status, page).into_response();
    if let Some(cookie) = csrf.set_cookie {
        res.headers_mut().insert(header::SET_COOKIE, cookie);
    }
    Ok(res)
}

pub async fn submit(
    State(app): State<AppState>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Form(pairs): Form<Vec<(String, String)>>,
) -> Result<Response, AppError> {
    security::check_limit(&app.limits.orders, ip)?;
    let draft = Draft::from_pairs(pairs);
    Csrf::verify(&app, &headers, &draft.csrf)?;
    let done = |token: String| Redirect::to(&format!("/pedido/{token}")).into_response();
    if let Some(token) = order::existing(&app.db, &draft.idem).await? {
        return Ok(done(token));
    }

    let settings = db::settings(&app.db).await?;
    let (catalog, zones, slots, rules) = tokio::try_join!(
        db::catalog(&app.db),
        db::zones(&app.db),
        order::slots(&app.db, parse_iso(&draft.date)),
        order::rules(&app.db, &settings, today_bogota())
    )?;
    let new = match order::validate(&draft, &catalog, &zones, &slots, &rules) {
        Ok(new) => new,
        Err(errors) => return render(&app, &headers, draft, errors).await,
    };
    match order::place(&app.db, &new).await {
        Ok(token) => Ok(done(token)),
        Err(PlaceError::Full) => {
            render(&app, &headers, draft, vec![("franja", order::FULL.into())]).await
        }
        Err(PlaceError::App(e)) => Err(e),
    }
}

pub async fn placed(
    State(app): State<AppState>,
    Path(token): Path<String>,
) -> Result<Response, AppError> {
    let settings = db::settings(&app.db).await?;
    let order = order::load(&app.db, &token).await?;
    Ok(views::booking::placed(&app.config, &settings, &order).into_response())
}

#[derive(Deserialize)]
pub struct Day {
    fecha: String,
}

pub async fn availability(
    State(app): State<AppState>,
    ClientIp(ip): ClientIp,
    Query(day): Query<Day>,
) -> Result<Response, AppError> {
    security::check_limit(&app.limits.availability, ip)?;
    let date = parse_iso(&day.fecha).ok_or(AppError::NotFound)?;
    let settings = db::settings(&app.db).await?;
    let rules = order::rules(&app.db, &settings, today_bogota()).await?;
    let problem = rules.check(date).err();
    let slots = order::slots(&app.db, Some(date)).await?;
    Ok(Json(serde_json::json!({
        "aviso": problem,
        "libres": slots.iter().filter(|s| s.open).map(|s| s.id).collect::<Vec<_>>(),
    }))
    .into_response())
}
