//! `POST /command`: queue one worker command.
//!
//! The body is exactly one stdio command line: a JSON
//! [`atmospheric::Command`] in serde's externally tagged form (`"Login"`,
//! `{"PostText":{"text":"…"}}`). The reply is `202 Accepted` with the event
//! cursor taken just before the command was queued; read `/events?after=`
//! that cursor to see what it caused.

use atmospheric::Command;
use axum::Json;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Serialize;

use super::reply;
use super::router::AppState;
use crate::bridge::SendError;

#[derive(Debug, Serialize)]
struct Accepted<'a> {
    accepted: bool,
    cursor: u64,
    instance: &'a str,
}

pub(super) async fn command(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    // Requiring application/json keeps browsers from sending a command as a
    // CORS "simple" request (text/plain or form bodies need no preflight).
    if !is_json(&headers) {
        return reply::error(StatusCode::UNSUPPORTED_MEDIA_TYPE, "unsupported_media_type");
    }
    let command = match serde_json::from_slice::<Command>(&body) {
        Ok(command) => command,
        Err(error) => {
            return reply::error_with(StatusCode::BAD_REQUEST, "bad_command", error.to_string());
        }
    };
    match state.bridge.send(command) {
        Ok(cursor) => (
            StatusCode::ACCEPTED,
            Json(Accepted {
                accepted: true,
                cursor,
                instance: state.bridge.instance(),
            }),
        )
            .into_response(),
        Err(SendError::Stopped) => reply::error(StatusCode::SERVICE_UNAVAILABLE, "worker_stopped"),
    }
}

fn is_json(headers: &HeaderMap) -> bool {
    headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(';').next())
        .is_some_and(|mime| mime.trim().eq_ignore_ascii_case("application/json"))
}
