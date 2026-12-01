//! The almanac event record (#202). Validation is strict and local: the
//! record never carries time zones other than UTC, and every timestamp is
//! reduced to a fixed-width key before any comparison.
//!
//! Fetching calendars from issuers, the issuer allowlist and RSVP are later
//! slices; this type only describes one event and checks it.

use serde::{Deserialize, Serialize};

/// Longest accepted event title, in bytes.
pub const ALMANAC_MAX_TITLE: usize = 96;
/// Longest accepted location, in bytes.
pub const ALMANAC_MAX_LOCATION: usize = 96;
/// Longest accepted RFC 3339 timestamp, in bytes.
pub const ALMANAC_MAX_TIME: usize = 64;
/// Most events a single list may hold.
pub const ALMANAC_MAX_EVENTS: usize = 512;

/// One calendar event. Times are RFC 3339 UTC strings with a `Z` suffix; a
/// non-UTC offset is rejected rather than converted, so no timezone parsing
/// is needed anywhere in this scope.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlmanacEvent {
    /// Display title, 1 to 96 bytes, no control characters.
    pub title: String,
    /// RFC 3339 UTC start time, at most 64 bytes.
    pub starts_at: String,
    /// Optional RFC 3339 UTC end time, at most 64 bytes. Must not be before
    /// `starts_at`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ends_at: Option<String>,
    /// Free-form location, at most 96 bytes, no control characters. May be empty.
    pub location: String,
    /// The DID that issued the event, plain printable ASCII, non-empty.
    pub issuer: String,
}

impl AlmanacEvent {
    /// Checks every field against its cap, character rule and ordering.
    pub fn validate(&self) -> Result<(), String> {
        if self.title.trim().is_empty() {
            return Err("title is empty".into());
        }
        if self.title.len() > ALMANAC_MAX_TITLE {
            return Err("title is too long".into());
        }
        if self.title.chars().any(char::is_control) {
            return Err("title contains control characters".into());
        }
        if self.location.len() > ALMANAC_MAX_LOCATION {
            return Err("location is too long".into());
        }
        if self.location.chars().any(char::is_control) {
            return Err("location contains control characters".into());
        }
        if self.issuer.is_empty() {
            return Err("issuer is empty".into());
        }
        if !self.issuer.bytes().all(|b| b.is_ascii_graphic()) {
            return Err("issuer must be plain printable ASCII".into());
        }

        let start = timestamp_key(&self.starts_at).map_err(|err| format!("starts_at {err}"))?;
        if let Some(ends_at) = &self.ends_at {
            let end = timestamp_key(ends_at).map_err(|err| format!("ends_at {err}"))?;
            if end < start {
                return Err("ends_at is before starts_at".into());
            }
        }
        Ok(())
    }
}

/// Checks a whole list: at most [`ALMANAC_MAX_EVENTS`] events, each valid.
pub fn validate_events(events: &[AlmanacEvent]) -> Result<(), String> {
    if events.len() > ALMANAC_MAX_EVENTS {
        return Err(format!("a list holds at most {ALMANAC_MAX_EVENTS} events"));
    }
    events.iter().try_for_each(AlmanacEvent::validate)
}

/// Reduces an RFC 3339 UTC timestamp (`YYYY-MM-DDTHH:MM:SS[.f{1,9}]Z`) to a
/// fixed-width key, `YYYY-MM-DDTHH:MM:SS.fffffffff`, so that plain string
/// comparison orders instants correctly. Fractional seconds are padded to nine
/// digits, which removes the `Z`-versus-`.` ordering trap of raw strings.
///
/// Errors describe why the value is not an accepted UTC timestamp. The text
/// after the field name is returned so callers can prefix it.
pub fn timestamp_key(value: &str) -> Result<String, String> {
    if value.len() > ALMANAC_MAX_TIME {
        return Err("is too long".into());
    }
    if !value.is_ascii() {
        return Err("must be an ASCII RFC 3339 UTC timestamp".into());
    }
    let Some(body) = value.strip_suffix('Z') else {
        return Err(
            "must be RFC 3339 in UTC with a Z suffix (other offsets are not accepted)".into(),
        );
    };
    let bytes = body.as_bytes();
    if bytes.len() < 19 {
        return Err("is not an RFC 3339 timestamp".into());
    }
    let shape_ok = bytes[..19].iter().enumerate().all(|(i, &b)| match i {
        4 | 7 => b == b'-',
        10 => b == b'T',
        13 | 16 => b == b':',
        _ => b.is_ascii_digit(),
    });
    if !shape_ok {
        return Err("is not an RFC 3339 timestamp".into());
    }
    let number = |range: std::ops::Range<usize>| -> u32 { body[range].parse().unwrap_or(u32::MAX) };
    let year = number(0..4);
    let month = number(5..7);
    let day = number(8..10);
    let hour = number(11..13);
    let minute = number(14..16);
    let second = number(17..19);
    if !(1..=12).contains(&month) {
        return Err("has an invalid month".into());
    }
    if day == 0 || day > days_in_month(year, month) {
        return Err("has an invalid day".into());
    }
    if hour > 23 || minute > 59 || second > 60 {
        return Err("has an invalid time of day".into());
    }
    let fraction = if bytes.len() == 19 {
        ""
    } else {
        let Some(rest) = body.get(19..).and_then(|r| r.strip_prefix('.')) else {
            return Err("is not an RFC 3339 timestamp".into());
        };
        if rest.is_empty() || rest.len() > 9 || !rest.bytes().all(|b| b.is_ascii_digit()) {
            return Err("has fractional seconds of 1 to 9 digits only".into());
        }
        rest
    };
    Ok(format!("{}.{:0<9}", &body[..19], fraction))
}

fn days_in_month(year: u32, month: u32) -> u32 {
    match month {
        2 if year.is_multiple_of(400) || (year.is_multiple_of(4) && !year.is_multiple_of(100)) => {
            29
        }
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event() -> AlmanacEvent {
        AlmanacEvent {
            title: "Town meetup".into(),
            starts_at: "2026-12-05T18:00:00Z".into(),
            ends_at: Some("2026-12-05T19:30:00.5Z".into()),
            location: "Spawn plaza".into(),
            issuer: "did:plc:abc123".into(),
        }
    }

    #[test]
    fn valid_event_passes() {
        assert!(event().validate().is_ok());
        let open_ended = AlmanacEvent {
            ends_at: None,
            location: String::new(),
            ..event()
        };
        assert!(open_ended.validate().is_ok());
    }

    #[test]
    fn empty_title_is_rejected() {
        let blank = AlmanacEvent {
            title: "   ".into(),
            ..event()
        };
        assert_eq!(blank.validate().unwrap_err(), "title is empty");
    }

    #[test]
    fn control_characters_are_rejected() {
        let titled = AlmanacEvent {
            title: "Meet\nup".into(),
            ..event()
        };
        assert!(titled.validate().unwrap_err().contains("control"));
        let located = AlmanacEvent {
            location: "plaza\u{7}".into(),
            ..event()
        };
        assert!(located.validate().unwrap_err().contains("control"));
    }

    #[test]
    fn non_utc_timestamps_are_rejected() {
        let offset = AlmanacEvent {
            starts_at: "2026-12-05T18:00:00+01:00".into(),
            ..event()
        };
        assert!(offset.validate().unwrap_err().contains("Z suffix"));
        let no_zone = AlmanacEvent {
            ends_at: Some("2026-12-05T19:00:00".into()),
            ..event()
        };
        assert!(no_zone.validate().unwrap_err().contains("ends_at"));
        let impossible = AlmanacEvent {
            starts_at: "2026-02-30T18:00:00Z".into(),
            ..event()
        };
        assert!(impossible.validate().unwrap_err().contains("day"));
    }

    #[test]
    fn end_before_start_is_rejected() {
        let reversed = AlmanacEvent {
            starts_at: "2026-12-05T18:00:00.100Z".into(),
            ends_at: Some("2026-12-05T18:00:00Z".into()),
            ..event()
        };
        assert_eq!(
            reversed.validate().unwrap_err(),
            "ends_at is before starts_at"
        );
    }

    #[test]
    fn fractional_seconds_order_by_value() {
        let key = |s: &str| timestamp_key(s).unwrap();
        assert!(key("2026-12-05T18:00:00.5Z") > key("2026-12-05T18:00:00Z"));
        assert!(key("2026-12-05T18:00:00.5Z") < key("2026-12-05T18:00:00.51Z"));
        assert_eq!(key("2026-12-05T18:00:00Z"), key("2026-12-05T18:00:00.000Z"));
    }

    #[test]
    fn more_than_512_events_are_rejected() {
        let full = vec![event(); ALMANAC_MAX_EVENTS];
        assert!(validate_events(&full).is_ok());
        let over = vec![event(); ALMANAC_MAX_EVENTS + 1];
        assert!(validate_events(&over).is_err());
    }
}
