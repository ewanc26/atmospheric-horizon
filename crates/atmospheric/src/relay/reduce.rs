//! Turns completed windows into the smoothed Relay Wind band (#184).
//!
//! The band of each window is the intensity of its counts, smoothed against
//! the raw band of the window before it, so a lone spike never reaches `Gale`.

use crate::weather::activity::WindowActivity;
use crate::weather::intensity::{Intensity, intensity, smooth};

/// Holds only the previous raw band, which smoothing needs for the next window.
#[derive(Debug, Default)]
pub struct Reducer {
    previous: Option<Intensity>,
}

impl Reducer {
    /// Feeds one completed window and returns its smoothed band.
    pub fn push(&mut self, window: &WindowActivity) -> Intensity {
        let raw = intensity(window);
        let smoothed = match self.previous {
            Some(before) => smooth(&[before, raw]).pop(),
            None => smooth(&[raw]).pop(),
        };
        self.previous = Some(raw);
        smoothed.unwrap_or(raw)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(posts: u32, events: u32) -> WindowActivity {
        WindowActivity { posts, events }
    }

    #[test]
    fn a_lone_spike_is_capped_at_breeze() {
        let mut reducer = Reducer::default();
        assert_eq!(reducer.push(&window(0, 0)), Intensity::Calm);
        assert_eq!(reducer.push(&window(500, 0)), Intensity::Breeze);
        assert_eq!(reducer.push(&window(0, 0)), Intensity::Calm);
    }

    #[test]
    fn sustained_activity_reaches_gale() {
        let mut reducer = Reducer::default();
        assert_eq!(reducer.push(&window(250, 0)), Intensity::Breeze);
        assert_eq!(reducer.push(&window(250, 0)), Intensity::Gale);
        assert_eq!(reducer.push(&window(250, 0)), Intensity::Gale);
    }

    #[test]
    fn streaming_matches_batch_smoothing() {
        let windows = [
            window(0, 0),
            window(30, 0),
            window(300, 0),
            window(300, 0),
            window(0, 5),
        ];
        let raw: Vec<Intensity> = windows.iter().map(intensity).collect();
        let batch = smooth(&raw);
        let mut reducer = Reducer::default();
        let streamed: Vec<Intensity> = windows.iter().map(|w| reducer.push(w)).collect();
        assert_eq!(streamed, batch);
    }
}
