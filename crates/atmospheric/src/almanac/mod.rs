//! Almanac (#202): pure event data for an in-world noticeboard.
//!
//! This scope is the data foundation only: an event record, its validation,
//! and a pure "what is upcoming" selection. Fetching community calendars,
//! the issuer allowlist, RSVP, lexicon NSID registration and the Pumpkin
//! board all come in later slices, so nothing here touches the network, the
//! disk or the game.

pub mod event;
pub mod upcoming;
