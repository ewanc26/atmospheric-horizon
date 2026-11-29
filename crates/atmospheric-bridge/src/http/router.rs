//! The bridge router and its shared state.

use std::sync::Arc;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::middleware;
use axum::routing::{get, post};

use super::{command, events, guard, health, reply, state};
use crate::bridge::Bridge;

/// The largest accepted `POST /command` body: 16 MiB, room for
/// `PostPlayerData`'s base64 aspects. Larger bodies get `413`.
pub const BODY_LIMIT: usize = 16 * 1024 * 1024;

/// How the router guards its routes.
#[derive(Debug, Clone)]
pub struct Settings {
    /// The bearer token required on `/command`, `/events` and `/state`.
    /// Empty tokens are rejected as unauthorized; the binary refuses to start
    /// without one.
    pub token: String,
    /// Accepted `Host` header values (see [`crate::allowed_hosts`]).
    pub allowed_hosts: Vec<String>,
}

#[derive(Debug, Clone)]
pub(super) struct AppState {
    pub(super) bridge: Arc<Bridge>,
    pub(super) token: Arc<str>,
    pub(super) allowed_hosts: Arc<[String]>,
}

/// Build the router: `POST /command`, `GET /events` and `GET /state` behind
/// the bearer guard, public `GET /healthz`, and every route behind the `Host`
/// and `Origin` guards.
pub fn router(bridge: Arc<Bridge>, settings: Settings) -> Router {
    let state = AppState {
        bridge,
        token: Arc::from(settings.token.trim()),
        allowed_hosts: settings.allowed_hosts.into(),
    };
    let protected = Router::new()
        .route("/command", post(command::command))
        .route("/events", get(events::events))
        .route("/state", get(state::state))
        .route_layer(middleware::from_fn_with_state(state.clone(), guard::bearer));
    Router::new()
        .route("/healthz", get(health::health))
        .merge(protected)
        .fallback(reply::not_found)
        .layer(DefaultBodyLimit::max(BODY_LIMIT))
        .layer(middleware::from_fn_with_state(state.clone(), guard::host))
        .layer(middleware::from_fn(guard::origin))
        .with_state(state)
}
