//! The "what is coming up" selection for the almanac board (#202).
//!
//! Pure and deterministic: the caller supplies `now`, so no clock is read
//! here. The caller must supply `now` as an RFC 3339 UTC timestamp ending in
//! `Z`; offsets are rejected. Comparison is done on the fixed-width keys from
//! [`timestamp_key`], never on raw strings or parsed local times.

use super::event::{AlmanacEvent, timestamp_key};

/// The board never shows more than this many events at once.
pub const UPCOMING_MAX_LIMIT: usize = 10;

/// Returns up to `limit` events (capped at [`UPCOMING_MAX_LIMIT`]) that have
/// not yet ended at `now`, ordered by start time.
///
/// An event with no end time ends at its start, so it drops out once its
/// start is before `now`. Events whose timestamps fail [`timestamp_key`] are
/// skipped; run [`super::event::validate_events`] first to reject them
/// loudly. Ties on start time keep their input order.
pub fn upcoming<'a>(
    events: &'a [AlmanacEvent],
    now: &str,
    limit: usize,
) -> Result<Vec<&'a AlmanacEvent>, String> {
    let now_key = timestamp_key(now).map_err(|err| format!("now {err}"))?;
    let limit = limit.min(UPCOMING_MAX_LIMIT);

    let mut live: Vec<(String, &AlmanacEvent)> = events
        .iter()
        .filter_map(|event| {
            let start = timestamp_key(&event.starts_at).ok()?;
            let end = match &event.ends_at {
                Some(ends_at) => timestamp_key(ends_at).ok()?,
                None => start.clone(),
            };
            (end >= now_key).then_some((start, event))
        })
        .collect();
    live.sort_by(|a, b| a.0.cmp(&b.0));

    Ok(live
        .into_iter()
        .take(limit)
        .map(|(_, event)| event)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(title: &str, starts: &str, ends: Option<&str>) -> AlmanacEvent {
        AlmanacEvent {
            title: title.into(),
            starts_at: starts.into(),
            ends_at: ends.map(str::to_owned),
            location: String::new(),
            issuer: "did:plc:abc123".into(),
        }
    }

    const NOW: &str = "2026-12-05T12:00:00Z";

    #[test]
    fn drops_ended_events_sorts_and_caps() {
        let events = vec![
            at("late", "2026-12-07T10:00:00Z", None),
            at("over", "2026-12-01T10:00:00Z", Some("2026-12-02T10:00:00Z")),
            at(
                "ongoing",
                "2026-12-05T11:00:00Z",
                Some("2026-12-05T13:00:00Z"),
            ),
            at("soon", "2026-12-05T14:00:00Z", None),
            at(
                "ended-now",
                "2026-12-05T09:00:00Z",
                Some("2026-12-05T11:59:59Z"),
            ),
        ];
        let titles: Vec<&str> = upcoming(&events, NOW, 10)
            .unwrap()
            .iter()
            .map(|e| e.title.as_str())
            .collect();
        assert_eq!(titles, ["ongoing", "soon", "late"]);

        let capped: Vec<&AlmanacEvent> = upcoming(&events, NOW, 2).unwrap();
        assert_eq!(capped.len(), 2);
        assert_eq!(capped[0].title, "ongoing");
    }

    #[test]
    fn limit_is_capped_at_ten() {
        let events: Vec<AlmanacEvent> = (0..15)
            .map(|i| at("e", &format!("2026-12-06T{:02}:00:00Z", i), None))
            .collect();
        assert_eq!(
            upcoming(&events, NOW, 99).unwrap().len(),
            UPCOMING_MAX_LIMIT
        );
    }

    #[test]
    fn fractional_starts_sort_by_value() {
        let events = vec![
            at("whole", "2026-12-06T10:00:00Z", None),
            at("half", "2026-12-06T10:00:00.5Z", None),
        ];
        let titles: Vec<&str> = upcoming(&events, NOW, 10)
            .unwrap()
            .iter()
            .map(|e| e.title.as_str())
            .collect();
        assert_eq!(titles, ["whole", "half"]);
    }

    #[test]
    fn non_utc_now_is_rejected() {
        assert!(upcoming(&[], "2026-12-05T13:00:00+01:00", 5).is_err());
    }
}
