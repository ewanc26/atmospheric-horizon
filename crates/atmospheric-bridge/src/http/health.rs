//! `GET /healthz`: liveness only, never gated by the bearer token, and
//! carrying no account or event data.

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Serialize;

use super::router::AppState;

#[derive(Debug, Serialize)]
struct Health {
    ok: bool,
    worker: &'static str,
    version: &'static str,
}

pub(super) async fn health(State(state): State<AppState>) -> Response {
    let running = state.bridge.is_running();
    let status = if running {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    (
        status,
        Json(Health {
            ok: running,
            worker: if running { "running" } else { "stopped" },
            version: env!("CARGO_PKG_VERSION"),
        }),
    )
        .into_response()
}
