//! Loopback HTTP transport for the atmospheric worker (Pumpkin port stage 1A).
//!
//! The stdio sidecar (`atmospheric-worker`) carries newline-delimited JSON
//! [`atmospheric::Command`]s in and [`atmospheric::Event`]s out over a pipe.
//! This crate carries exactly the same JSON over a localhost-only HTTP
//! listener, so a host that cannot own a child's stdio — a sandboxed Pumpkin
//! WASM plugin with `wasi:http` — can drive the unchanged worker:
//!
//! - `POST /command` — one JSON `Command`, acknowledged with `202` and the
//!   event cursor at the moment it was queued;
//! - `GET /events?after=<cursor>&wait_ms=<ms>&limit=<n>` — a non-destructive
//!   cursor read (short bounded wait, at most 1 s) of the worker's event stream;
//! - `GET /state` — the latest join-gate and session events at the current
//!   cursor, for a consumer that started or reloaded after they were emitted;
//! - `GET /healthz` — liveness only.
//!
//! Every command, event and state request requires `ATMOSPHERIC_BRIDGE_TOKEN`
//! as a bearer token, and every route rejects foreign `Host` and any `Origin`
//! header. There is no unauthenticated mode.
//!
//! The worker's events are not correlated with commands (some, like
//! notification digests, are unsolicited), so a command is acknowledged
//! rather than answered; its effects appear on the event stream after the
//! returned cursor. The bridge performs no AT Protocol, network or disk I/O
//! beyond accepting loopback connections; everything else stays in
//! `atmospheric::worker`.

pub mod bridge;
pub mod http;
pub mod journal;
pub mod listen;

pub use bridge::Bridge;
pub use http::router::{BODY_LIMIT, Settings, router};
pub use journal::buffer::{Journal, Page, Snapshot};
pub use listen::address::{allowed_hosts, loopback};
