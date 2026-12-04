//! Waymarks (#203): portable, coarse waypoint records.
//!
//! An AT Protocol repo is publicly readable, so a waymark record never holds
//! an exact position. The record carries a 128-block region, which is the
//! same coarse granularity #187 uses for deeds. Exact coordinates, friends-only
//! visibility and in-world rendering are deferred; they need an encryption
//! and display design first. This scope is pure data and validation.

pub mod coarse;
pub mod record;
