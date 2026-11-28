//! JSON error bodies shared by every route.

use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Serialize;

#[derive(Debug, Serialize)]
struct ErrorBody<'a> {
    error: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    message: Option<String>,
}

/// `{"error": code}` with `status`.
pub(super) fn error(status: StatusCode, code: &str) -> Response {
    (
        status,
        Json(ErrorBody {
            error: code,
            message: None,
        }),
    )
        .into_response()
}

/// `{"error": code, "message": message}` with `status`. The message goes to
/// the (already authorized) caller only; it is never logged, because serde
/// parse errors can quote fragments of the request body.
pub(super) fn error_with(status: StatusCode, code: &str, message: String) -> Response {
    (
        status,
        Json(ErrorBody {
            error: code,
            message: Some(message),
        }),
    )
        .into_response()
}

/// The JSON 404 for unknown paths.
pub(super) async fn not_found() -> Response {
    error(StatusCode::NOT_FOUND, "not_found")
}
