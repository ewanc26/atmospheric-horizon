//! Classification of one Jetstream message (#184).
//!
//! Only the event kind, the commit operation and the collection are read. Every
//! other field, including the record body, is skipped by serde and dropped with
//! the message, so nothing from the content reaches the counters.

use super::window::EventKind;
use serde::Deserialize;

/// The collection whose `create` commits count as posts.
pub const POST_COLLECTION: &str = "app.bsky.feed.post";

#[derive(Deserialize)]
struct Message {
    kind: String,
    #[serde(default)]
    commit: Option<Commit>,
}

#[derive(Deserialize)]
struct Commit {
    #[serde(default)]
    operation: Option<String>,
    #[serde(default)]
    collection: Option<String>,
}

/// Classifies one relay message. Malformed JSON, a non-object payload or a
/// missing `kind` is an error; an unknown `kind` is a valid `Other` event.
pub fn classify(text: &str) -> Result<EventKind, String> {
    let message: Message =
        serde_json::from_str(text).map_err(|error| format!("malformed relay message: {error}"))?;
    let is_post = message.kind == "commit"
        && message.commit.as_ref().is_some_and(|commit| {
            commit.operation.as_deref() == Some("create")
                && commit.collection.as_deref() == Some(POST_COLLECTION)
        });
    Ok(if is_post {
        EventKind::Post
    } else {
        EventKind::Other
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_post_create_commit_is_a_post() {
        let text = r#"{"did":"did:plc:x","time_us":1,"kind":"commit","commit":{"rev":"r","operation":"create","collection":"app.bsky.feed.post","rkey":"3k","record":{"text":"hello"},"cid":"b"}}"#;
        assert_eq!(classify(text), Ok(EventKind::Post));
    }

    #[test]
    fn other_operations_and_collections_are_other() {
        let delete = r#"{"kind":"commit","commit":{"operation":"delete","collection":"app.bsky.feed.post"}}"#;
        let like = r#"{"kind":"commit","commit":{"operation":"create","collection":"app.bsky.feed.like"}}"#;
        let missing = r#"{"kind":"commit","commit":{}}"#;
        assert_eq!(classify(delete), Ok(EventKind::Other));
        assert_eq!(classify(like), Ok(EventKind::Other));
        assert_eq!(classify(missing), Ok(EventKind::Other));
    }

    #[test]
    fn unknown_and_non_commit_kinds_are_other() {
        assert_eq!(classify(r#"{"kind":"identity"}"#), Ok(EventKind::Other));
        assert_eq!(classify(r#"{"kind":"account"}"#), Ok(EventKind::Other));
        assert_eq!(classify(r#"{"kind":"brand-new"}"#), Ok(EventKind::Other));
        let spoof = r#"{"kind":"identity","commit":{"operation":"create","collection":"app.bsky.feed.post"}}"#;
        assert_eq!(classify(spoof), Ok(EventKind::Other));
    }

    #[test]
    fn malformed_input_is_rejected_without_panicking() {
        for text in [
            "",
            "{",
            "not json",
            "[]",
            "null",
            r#"{"time_us":1}"#,
            r#"{"kind":7}"#,
            "\u{0}\u{1}{\"kind\"",
        ] {
            assert!(classify(text).is_err(), "accepted {text:?}");
        }
    }
}
