//! The loopback HTTP surface: routing, the host/origin/bearer guards, and one
//! atom per route.

mod command;
mod events;
mod guard;
mod health;
mod reply;
pub mod router;
mod state;
