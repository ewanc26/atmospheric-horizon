//! `GET /events`: read the worker's event stream from a cursor.
//!
//! Query parameters, all optional:
//! - `after` — the last sequence number already seen (default 0: from the
//!   oldest buffered event);
//! - `wait_ms` — when nothing is newer than `after`, wait up to this long
//!   for an event (default 0: answer at once; capped at 1 000);
//! - `limit` — at most this many events (default 256, capped at 1024).
//!
//! Reads never consume events, so a retried request is harmless.

use std::time::Duration;

use axum::Json;
use axum::extract::{Query, State, rejection::QueryRejection};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};

use super::reply;
use super::router::AppState;
use crate::journal::buffer::Entry;

/// The longest accepted `wait_ms`: a host plugin must poll, not block the
/// bridge (and, through it, the server) on a slow worker.
pub(super) const MAX_WAIT_MS: u64 = 1_000;
/// The default and largest `limit`.
pub(super) const DEFAULT_LIMIT: usize = 256;
pub(super) const MAX_LIMIT: usize = 1024;

#[derive(Debug, Default, Deserialize)]
pub(super) struct EventsQuery {
    after: Option<u64>,
    wait_ms: Option<u64>,
    limit: Option<usize>,
}

#[derive(Debug, Serialize)]
struct EventsBody<'a> {
    events: Vec<Entry>,
    next: u64,
    missed: u64,
    reset: bool,
    stopped: bool,
    instance: &'a str,
}

pub(super) async fn events(
    State(state): State<AppState>,
    query: Result<Query<EventsQuery>, QueryRejection>,
) -> Response {
    let Query(query) = match query {
        Ok(query) => query,
        Err(rejection) => {
            return reply::error_with(StatusCode::BAD_REQUEST, "bad_query", rejection.body_text());
        }
    };
    let after = query.after.unwrap_or(0);
    let wait = Duration::from_millis(query.wait_ms.unwrap_or(0).min(MAX_WAIT_MS));
    let limit = query.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);

    let journal = state.bridge.journal();
    // A cursor ahead of the journal is stale (an earlier process): read()
    // restarts it from 0, so there is nothing to wait for.
    if after <= journal.latest() {
        journal.wait_beyond(after, wait).await;
    }
    let page = journal.read(after, limit);
    Json(EventsBody {
        events: page.events,
        next: page.next,
        missed: page.missed,
        reset: page.reset,
        stopped: journal.is_stopped(),
        instance: state.bridge.instance(),
    })
    .into_response()
}
