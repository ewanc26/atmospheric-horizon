//! The running worker behind the HTTP layer: its command sender and the
//! thread that pumps its events into the journal.

mod worker;

pub use worker::{Bridge, SendError};
