//! One fixed time window of community activity (#184).
//!
//! Counts are supplied by a later reducer. This type only holds them and
//! rejects values that cannot come from a real window, so the intensity
//! mapping never has to reason about absurd inputs.

/// Largest accepted count for either field in one window.
pub const WEATHER_MAX_COUNT: u32 = 10_000_000;

/// Post and event counts observed in one window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WindowActivity {
    /// Posts seen in the window.
    pub posts: u32,
    /// Events seen in the window, such as follows of the server DID.
    pub events: u32,
}

impl WindowActivity {
    /// Rejects either count above [`WEATHER_MAX_COUNT`].
    pub fn validate(&self) -> Result<(), String> {
        if self.posts > WEATHER_MAX_COUNT {
            return Err(format!("posts exceeds {WEATHER_MAX_COUNT}"));
        }
        if self.events > WEATHER_MAX_COUNT {
            return Err(format!("events exceeds {WEATHER_MAX_COUNT}"));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_counts_up_to_the_cap() {
        let window = WindowActivity {
            posts: WEATHER_MAX_COUNT,
            events: WEATHER_MAX_COUNT,
        };
        assert_eq!(window.validate(), Ok(()));
    }

    #[test]
    fn rejects_counts_above_the_cap() {
        let posts = WindowActivity {
            posts: WEATHER_MAX_COUNT + 1,
            events: 0,
        };
        assert!(posts.validate().is_err());
        let events = WindowActivity {
            posts: 0,
            events: WEATHER_MAX_COUNT + 1,
        };
        assert!(events.validate().is_err());
        let both = WindowActivity {
            posts: u32::MAX,
            events: u32::MAX,
        };
        assert!(both.validate().is_err());
    }
}
