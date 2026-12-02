//! `/api/system/https`: turn https on or off, upload your own certificate, and the QR code of the root download.

#[cfg(test)]
mod tests;

use anybot_store::{CertRole, CertRow, Target};
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::ApiError;
use crate::state::AppState;
use crate::tls::{
    TlsError, custom_expiry_ms, fingerprint, root_pem, site_expiry_ms, validate_custom,
};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/system/https", get(status).put(switch))
        .route("/system/https/custom", post(upload).delete(drop_custom))
        .route("/system/https/qr", get(qr))
}

fn map(e: TlsError) -> ApiError {
    match e {
        TlsError::Pem { .. } | TlsError::Config(_) => {
            let (code, detail) = e.parts();
            ApiError::bad(code).with(&[("detail", &detail)])
        }
        other => {
            eprintln!("https error: {other}");
            ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, other.to_string())
        }
    }
}

/// The part after `:` in the Host header, if any.
fn port_of(headers: &HeaderMap) -> Option<String> {
    let host = headers.get(header::HOST)?.to_str().ok()?;
    let port = host.rsplit_once(':')?.1;
    port.chars()
        .all(|c| c.is_ascii_digit())
        .then(|| port.to_owned())
}

/// `https://` addresses the user can open: LAN IPs and `<host>.local`.
fn addresses(state: &AppState, headers: &HeaderMap) -> Vec<String> {
    let suffix = port_of(headers).map_or_else(String::new, |p| format!(":{p}"));
    let mut ips = Vec::new();
    let mut hosts = Vec::new();
    for n in state.tls().names() {
        match n.parse::<std::net::IpAddr>() {
            Ok(ip) if ip.is_loopback() => {}
            Ok(std::net::IpAddr::V4(v4)) => ips.push(v4.to_string()),
            Ok(std::net::IpAddr::V6(v6)) => ips.push(format!("[{v6}]")),
            Err(_) if n.ends_with(".local") => hosts.push(n),
            Err(_) => {}
        }
    }
    ips.extend(hosts);
    ips.into_iter()
        .map(|n| format!("https://{n}{suffix}"))
        .collect()
}

async fn view(state: &AppState, headers: &HeaderMap) -> Result<Json<Value>, ApiError> {
    let db = state.db();
    let (on, _) = db
        .get_setting("server.https", anybot_store::ViewCtx::default())
        .await?;
    let custom = custom_expiry_ms(db).await.map_err(map)?;
    let expires = match custom {
        Some(ms) => Some(ms),
        None => site_expiry_ms(db).await.map_err(map)?,
    };
    let root = root_pem(db).await.map_err(map)?;
    let print = root.map(|p| fingerprint(&p)).transpose().map_err(map)?;
    Ok(Json(json!({
        "enabled": on == Value::Bool(true),
        "custom": custom.is_some(),
        "addresses": addresses(state, headers),
        "site_expires_ms": expires,
        "root_fingerprint_sha256": print,
    })))
}

async fn status(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    view(&state, &headers).await
}

async fn reconcile(state: &AppState) -> Result<(), ApiError> {
    state
        .tls()
        .refresh(state.db(), state.vault())
        .await
        .map_err(map)
}

#[derive(Deserialize)]
struct Switch {
    enabled: bool,
}

async fn switch(
    State(state): State<AppState>,
    Extension(device): Extension<anybot_store::Device>,
    headers: HeaderMap,
    Json(body): Json<Switch>,
) -> Result<Json<Value>, ApiError> {
    let actor = format!("device:{}", device.id);
    let set = |on: bool| {
        state
            .db()
            .set_setting("server.https", Target::System, Value::Bool(on), &actor)
    };
    set(body.enabled).await?;
    if let Err(e) = reconcile(&state).await {
        // Never leave the switch on when the certificates could not be made.
        set(false).await?;
        state.tls().switch_off();
        return Err(e);
    }
    view(&state, &headers).await
}

#[derive(Deserialize)]
struct Upload {
    cert_pem: String,
    key_pem: String,
}

async fn upload(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Upload>,
) -> Result<Json<Value>, ApiError> {
    let expires_ms = validate_custom(&body.cert_pem, &body.key_pem).map_err(map)?;
    let id = state
        .vault()
        .put(state.db(), "https-custom-key", &body.key_pem)
        .await?;
    let row = CertRow {
        cert_pem: body.cert_pem,
        key_secret_id: id,
        names_json: "[]".to_owned(),
        expires_ms,
    };
    state.db().put_cert(CertRole::Custom, row).await?;
    reconcile(&state).await?;
    view(&state, &headers).await
}

async fn drop_custom(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Value>, ApiError> {
    state.db().delete_cert(CertRole::Custom).await?;
    reconcile(&state).await?;
    view(&state, &headers).await
}

#[derive(Deserialize)]
struct QrQuery {
    kind: String,
}

/// An SVG QR code of the plain-http link to a root download on the address the browser used.
async fn qr(headers: HeaderMap, Query(q): Query<QrQuery>) -> Result<Response, ApiError> {
    let file = match q.kind.as_str() {
        "cer" => "anybot-root.cer",
        "mobileconfig" => "anybot-root.mobileconfig",
        _ => return Err(ApiError::bad("bad_cert_kind")),
    };
    let host = headers
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .ok_or_else(|| ApiError::bad("host_missing"))?;
    let code = qrcode::QrCode::new(format!("http://{host}/{file}").as_bytes())
        .map_err(|_| ApiError::internal())?;
    let svg = code
        .render::<qrcode::render::svg::Color<'_>>()
        .min_dimensions(200, 200)
        .quiet_zone(true)
        .build();
    Ok(([(header::CONTENT_TYPE, "image/svg+xml")], svg).into_response())
}
