//! Relay Wind (#184): pure weather data derived from community activity.
//!
//! This scope is the data foundation only: a fixed-size activity window, a
//! monotone mapping from activity to an intensity band, and a deterministic
//! smoothing pass that stops a single spike from raising the weather. The
//! firehose subscription, the sidecar reducer, in-world effects and any Pumpkin
//! plugin code are later slices, so nothing here touches the network, the disk
//! or the game.

pub mod activity;
pub mod intensity;
