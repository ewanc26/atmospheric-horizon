//! Intensity bands and their deterministic mapping (#184).
//!
//! The score of a window is `posts + events`, each event weighing the same as
//! a post. The bands are fixed integer thresholds:
//!
//! - `Calm` for a score below [`BREEZE_THRESHOLD`] (20),
//! - `Breeze` for a score from [`BREEZE_THRESHOLD`] up to below
//!   [`GALE_THRESHOLD`] (200),
//! - `Gale` for a score of [`GALE_THRESHOLD`] or more.
//!
//! [`intensity`] is monotone: raising either count never lowers the band.
//! [`smooth`] keeps a `Gale` only when the previous raw window was `Breeze` or
//! higher, so one spike cannot raise the weather on its own. Both functions are
//! pure and deterministic and do not validate their input; callers that need
//! the count bound run `WindowActivity::validate` first.

use super::activity::WindowActivity;
use serde::{Deserialize, Serialize};

/// Smallest score that reaches the `Breeze` band.
pub const BREEZE_THRESHOLD: u64 = 20;
/// Smallest score that reaches the `Gale` band.
pub const GALE_THRESHOLD: u64 = 200;

/// Weather band for one window, ordered from calmest to strongest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Intensity {
    Calm,
    Breeze,
    Gale,
}

/// Maps one window to its band using the fixed thresholds above. The sum is
/// computed in `u64`, so it cannot overflow for any `u32` counts.
pub fn intensity(window: &WindowActivity) -> Intensity {
    let score = u64::from(window.posts) + u64::from(window.events);
    if score >= GALE_THRESHOLD {
        Intensity::Gale
    } else if score >= BREEZE_THRESHOLD {
        Intensity::Breeze
    } else {
        Intensity::Calm
    }
}

/// Smooths a sequence of raw bands, one output per input and in the same order.
///
/// A raw `Gale` is kept only when the raw band of the window before it was
/// `Breeze` or higher. Otherwise it is capped at `Breeze`, so a lone spike
/// reads as a breeze at most. Every other band passes through unchanged, and
/// a sustained run of high bands still reaches `Gale` after its first window.
pub fn smooth(raw: &[Intensity]) -> Vec<Intensity> {
    raw.iter()
        .enumerate()
        .map(|(index, &band)| {
            if band != Intensity::Gale {
                return band;
            }
            let sustained = index
                .checked_sub(1)
                .and_then(|previous| raw.get(previous))
                .is_some_and(|&before| before >= Intensity::Breeze);
            if sustained {
                Intensity::Gale
            } else {
                Intensity::Breeze
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::activity::WEATHER_MAX_COUNT;
    use super::*;

    fn window(posts: u32, events: u32) -> WindowActivity {
        WindowActivity { posts, events }
    }

    #[test]
    fn zero_activity_is_calm() {
        assert_eq!(intensity(&window(0, 0)), Intensity::Calm);
        assert_eq!(intensity(&WindowActivity::default()), Intensity::Calm);
    }

    #[test]
    fn thresholds_are_exact() {
        assert_eq!(intensity(&window(19, 0)), Intensity::Calm);
        assert_eq!(intensity(&window(20, 0)), Intensity::Breeze);
        assert_eq!(intensity(&window(0, 199)), Intensity::Breeze);
        assert_eq!(intensity(&window(0, 200)), Intensity::Gale);
    }

    #[test]
    fn mapping_is_monotone_in_each_count() {
        for posts in (0..=300).step_by(7) {
            let mut previous = Intensity::Calm;
            for events in 0..=300 {
                let band = intensity(&window(posts, events));
                assert!(
                    band >= previous,
                    "events {events} lowered band at posts {posts}"
                );
                previous = band;
            }
        }
        for events in (0..=300).step_by(7) {
            let mut previous = Intensity::Calm;
            for posts in 0..=300 {
                let band = intensity(&window(posts, events));
                assert!(
                    band >= previous,
                    "posts {posts} lowered band at events {events}"
                );
                previous = band;
            }
        }
    }

    #[test]
    fn maximum_valid_counts_do_not_overflow() {
        let max = window(WEATHER_MAX_COUNT, WEATHER_MAX_COUNT);
        assert_eq!(intensity(&max), Intensity::Gale);
    }

    #[test]
    fn single_spike_does_not_produce_gale() {
        let spike = [Intensity::Calm, Intensity::Gale, Intensity::Calm];
        assert_eq!(
            smooth(&spike),
            vec![Intensity::Calm, Intensity::Breeze, Intensity::Calm]
        );
        let leading = [Intensity::Gale, Intensity::Calm];
        assert_eq!(smooth(&leading), vec![Intensity::Breeze, Intensity::Calm]);
        let between_breezes = [Intensity::Breeze, Intensity::Gale, Intensity::Breeze];
        assert_eq!(
            smooth(&between_breezes),
            vec![Intensity::Breeze, Intensity::Gale, Intensity::Breeze]
        );
    }

    #[test]
    fn spike_after_breeze_is_gale() {
        let raw = [Intensity::Breeze, Intensity::Gale];
        assert_eq!(smooth(&raw), vec![Intensity::Breeze, Intensity::Gale]);
    }

    #[test]
    fn sustained_high_activity_reaches_gale() {
        let raw = [Intensity::Gale; 5];
        assert_eq!(
            smooth(&raw),
            vec![
                Intensity::Breeze,
                Intensity::Gale,
                Intensity::Gale,
                Intensity::Gale,
                Intensity::Gale,
            ]
        );
    }

    #[test]
    fn smoothing_is_deterministic_and_length_preserving() {
        let raw = [
            Intensity::Calm,
            Intensity::Breeze,
            Intensity::Gale,
            Intensity::Gale,
            Intensity::Calm,
        ];
        let first = smooth(&raw);
        assert_eq!(first.len(), raw.len());
        assert_eq!(first, smooth(&raw));
    }
}
