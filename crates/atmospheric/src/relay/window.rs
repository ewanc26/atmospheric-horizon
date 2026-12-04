//! Fixed one-minute windows of relay activity (#184).
//!
//! The counter keeps two numbers for the open window, post-create events and
//! every other event, and nothing else: no DID, no text, no record content.
//! Time is passed in by the caller as microseconds since the Unix epoch, so the
//! boundaries are testable without a clock.

use crate::weather::activity::{WEATHER_MAX_COUNT, WindowActivity};

/// Length of one counting window, in microseconds.
pub const WINDOW_MICROS: u64 = 60_000_000;

/// Most empty windows reported for one catch-up step. Beyond this the band has
/// already decayed to calm, so later empty windows add nothing.
pub const MAX_IDLE_WINDOWS: u64 = 10;

/// The two buckets a relay event can fall into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    /// A `create` commit for `app.bsky.feed.post`.
    Post,
    /// Any other event: other commits, identity, account and unknown kinds.
    Other,
}

#[derive(Debug, Clone, Copy)]
struct Open {
    index: u64,
    activity: WindowActivity,
}

/// Counts events into fixed windows and reports each window once it closes.
#[derive(Debug, Default)]
pub struct WindowCounter {
    open: Option<Open>,
}

impl WindowCounter {
    /// Counts one event observed at `now_micros`. Returns the windows that
    /// closed before it, oldest first.
    pub fn record(&mut self, kind: EventKind, now_micros: u64) -> Vec<WindowActivity> {
        let closed = self.advance(now_micros);
        if let Some(open) = self.open.as_mut() {
            let count = match kind {
                EventKind::Post => &mut open.activity.posts,
                EventKind::Other => &mut open.activity.events,
            };
            *count = count.saturating_add(1).min(WEATHER_MAX_COUNT);
        }
        closed
    }

    /// Closes every window that ended before `now_micros` without counting
    /// anything, so a silent relay still decays to calm. Returns the closed
    /// windows, oldest first, with empty windows for any silent minutes.
    pub fn advance(&mut self, now_micros: u64) -> Vec<WindowActivity> {
        let index = now_micros / WINDOW_MICROS;
        let Some(open) = self.open else {
            self.open = Some(Open {
                index,
                activity: WindowActivity::default(),
            });
            return Vec::new();
        };
        if open.index >= index {
            // Same window, or a clock that stepped backwards: keep counting.
            return Vec::new();
        }
        let idle = (index - open.index - 1).min(MAX_IDLE_WINDOWS);
        let mut closed = Vec::with_capacity(1 + idle as usize);
        closed.push(open.activity);
        closed.extend((0..idle).map(|_| WindowActivity::default()));
        self.open = Some(Open {
            index,
            activity: WindowActivity::default(),
        });
        closed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINUTE: u64 = WINDOW_MICROS;

    #[test]
    fn events_inside_one_window_are_counted_together() {
        let mut counter = WindowCounter::default();
        assert!(counter.record(EventKind::Post, 0).is_empty());
        assert!(counter.record(EventKind::Other, 1).is_empty());
        assert!(counter.record(EventKind::Post, MINUTE - 1).is_empty());
        let closed = counter.record(EventKind::Post, MINUTE);
        assert_eq!(
            closed,
            vec![WindowActivity {
                posts: 2,
                events: 1
            }]
        );
    }

    #[test]
    fn the_boundary_belongs_to_the_next_window() {
        let mut counter = WindowCounter::default();
        assert!(counter.record(EventKind::Post, MINUTE - 1).is_empty());
        let closed = counter.record(EventKind::Other, MINUTE);
        assert_eq!(
            closed,
            vec![WindowActivity {
                posts: 1,
                events: 0
            }]
        );
        let later = counter.advance(2 * MINUTE);
        assert_eq!(
            later,
            vec![WindowActivity {
                posts: 0,
                events: 1
            }]
        );
    }

    #[test]
    fn a_window_with_no_events_yields_zero() {
        let mut counter = WindowCounter::default();
        assert!(counter.advance(5).is_empty());
        let closed = counter.advance(MINUTE);
        assert_eq!(closed, vec![WindowActivity::default()]);
    }

    #[test]
    fn silent_minutes_report_empty_windows() {
        let mut counter = WindowCounter::default();
        counter.record(EventKind::Post, 0);
        let closed = counter.record(EventKind::Post, 3 * MINUTE);
        assert_eq!(
            closed,
            vec![
                WindowActivity {
                    posts: 1,
                    events: 0
                },
                WindowActivity::default(),
                WindowActivity::default(),
            ]
        );
    }

    #[test]
    fn long_silences_report_at_most_the_idle_cap() {
        let mut counter = WindowCounter::default();
        counter.record(EventKind::Other, 0);
        let closed = counter.advance(1_000 * MINUTE);
        assert_eq!(closed.len(), 1 + MAX_IDLE_WINDOWS as usize);
        assert_eq!(closed[0].events, 1);
        assert!(closed[1..].iter().all(|w| *w == WindowActivity::default()));
    }

    #[test]
    fn a_clock_that_steps_backwards_keeps_the_open_window() {
        let mut counter = WindowCounter::default();
        counter.record(EventKind::Post, 5 * MINUTE);
        assert!(counter.record(EventKind::Post, 4 * MINUTE).is_empty());
        let closed = counter.advance(6 * MINUTE);
        assert_eq!(
            closed,
            vec![WindowActivity {
                posts: 2,
                events: 0
            }]
        );
    }

    #[test]
    fn counts_saturate_at_the_validation_cap() {
        let mut counter = WindowCounter::default();
        counter.record(EventKind::Post, 0);
        if let Some(open) = counter.open.as_mut() {
            open.activity.posts = WEATHER_MAX_COUNT;
        }
        counter.record(EventKind::Post, 1);
        let closed = counter.advance(MINUTE);
        assert_eq!(closed[0].posts, WEATHER_MAX_COUNT);
        assert!(closed[0].validate().is_ok());
    }
}
