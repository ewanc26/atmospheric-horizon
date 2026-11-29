//! `GET /state`: a small snapshot for a consumer that started late.
//!
//! Worker events are a stream with no request/response correlation, and
//! `JoinGateState` is emitted only at startup (and after a config change). A
//! plugin that hot-reloads would otherwise miss the gate setting and would
//! have to replay the whole event ring to find it — replaying old kicks and
//! capability URLs along the way. This route answers with only the latest
//! state events, at the returned `cursor`, so the caller can seed from here
//! and continue at `/events?after=cursor`.

use axum::Json;
use axum::extract::State;
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use serde_json::value::RawValue;

use super::router::AppState;

#[derive(Debug, Serialize)]
struct StateBody<'a> {
    instance: &'a str,
    cursor: u64,
    join_gate: Option<&'a RawValue>,
    session: Option<&'a RawValue>,
}

pub(super) async fn state(State(state): State<AppState>) -> Response {
    let snapshot = state.bridge.journal().snapshot();
    Json(StateBody {
        instance: state.bridge.instance(),
        cursor: snapshot.cursor,
        join_gate: snapshot.join_gate.as_deref(),
        session: snapshot.session.as_deref(),
    })
    .into_response()
}
