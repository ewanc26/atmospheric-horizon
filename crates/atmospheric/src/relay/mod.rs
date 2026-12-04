//! Relay Wind (#184): the opt-in firehose counts consumer.
//!
//! `window` counts events per fixed minute, `event` classifies one relay
//! message, `reduce` maps completed windows onto the smoothed weather band and
//! `client` owns the WebSocket. Only `client` performs network I/O, and only
//! the worker spawns it. Nothing is kept beyond the counts of the open window.

pub mod client;
pub mod event;
pub mod reduce;
pub mod window;
