//! Loopback bridge client and the hand-written JSON wire helpers.
//!
//! This scope owns the only socket use in the plugin. It validates that the
//! configured URL is plain HTTP to a literal loopback address and keeps the
//! bearer token out of URLs, logs and player-visible text.

pub mod bridge;
