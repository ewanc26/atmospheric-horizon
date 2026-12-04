//! Deeds (#187): repo-hosted, portable land claims.
//!
//! This scope is the pure-data foundation only. It defines the
//! `club.atmospheric.deed` record and its validation. Claim conflict
//! resolution, worker publishing, block events and all network code are
//! later slices and are not implemented here.

pub mod coarse;
pub mod record;
