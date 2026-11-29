//! Scheduler work items.
//!
//! A game callback never talks to the bridge. It describes what it wants here
//! and returns; the scheduler sends one command at a time and formats the
//! matching event later. This keeps the sequential WASM store free of network
//! waits, including when the bridge is slow or hung.

use serde_json::Value;

use crate::bridge::{command1, command2, event_kind, field, field_str, field_u64, unit_command};

use super::metadata;

/// One deferred unit of work for the scheduler.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    Status,
    Login,
    Logout,
    Refresh,
    Profile(String),
    Post(String),
    Chat(String),
    Notifications,
    Link {
        player_uuid: String,
        player_name: String,
    },
    /// A Colibri-only notice; no success event is expected.
    Notice(String),
    /// A chat record published by the worker's one account, without a waiting
    /// player. The `/atp chat` command uses `Chat` instead.
    PostChatAuto(String),
    ColibriStatus,
    ColibriStart,
    ColibriReconnect,
    ColibriStop,
    JoinGateCheck {
        request_id: u64,
        player_uuid: String,
        player_name: String,
    },
}

impl Request {
    /// The exact `atmospheric::Command` wire text.
    pub fn command(&self) -> String {
        match self {
            Self::Status => unit_command("ServerAccountStatus"),
            Self::Login => unit_command("Login"),
            Self::Logout => unit_command("Logout"),
            Self::Refresh => unit_command("RefreshNotifications"),
            Self::Profile(subject) => command1("FetchProfile", "subject", subject),
            Self::Post(text) => command1("PostText", "text", text),
            Self::Chat(text) => {
                serde_json::json!({ "PostChat": { "message": text, "automatic": false } })
                    .to_string()
            }
            Self::Notifications => unit_command("RefreshNotifications"),
            Self::Link {
                player_uuid,
                player_name,
            } => command2(
                "StartBrowserLink",
                ("player_uuid", player_uuid),
                ("player_name", player_name),
            ),
            Self::Notice(text) => command1("ColibriNotice", "text", text),
            Self::PostChatAuto(message) => {
                serde_json::json!({ "PostChat": { "message": message, "automatic": true } })
                    .to_string()
            }
            Self::ColibriStatus => unit_command("ColibriStatus"),
            Self::ColibriStart => unit_command("ColibriStart"),
            Self::ColibriReconnect => unit_command("ColibriReconnect"),
            Self::ColibriStop => unit_command("ColibriStop"),
            Self::JoinGateCheck {
                request_id,
                player_uuid,
                player_name,
            } => serde_json::json!({
                "JoinGateCheck": {
                    "request_id": request_id,
                    "player_uuid": player_uuid,
                    "player_name": player_name,
                }
            })
            .to_string(),
        }
    }

    /// The event that completes this request, if one is expected. Fire-and-
    /// forget commands have no active request and cannot misroute an answer.
    pub fn expects(&self) -> Option<&'static str> {
        match self {
            Self::Status => Some("ServerAccount"),
            Self::Login => Some("Session"),
            Self::Logout | Self::Notice(_) | Self::PostChatAuto(_) => None,
            Self::Refresh | Self::Notifications => Some("Notifications"),
            Self::Profile(_) => Some("Profile"),
            Self::Post(_) | Self::Chat(_) => Some("Posted"),
            Self::Link { .. } => Some("BrowserLink"),
            Self::ColibriStatus
            | Self::ColibriStart
            | Self::ColibriReconnect
            | Self::ColibriStop => Some("Colibri"),
            Self::JoinGateCheck { .. } => Some("JoinGateDecision"),
        }
    }

    /// Whether this particular event answers this request. Correlation is by
    /// event kind plus the one field the worker echoes back, where it has one.
    pub fn matches(&self, event: &Value) -> bool {
        let Some(kind) = self.expects() else {
            return false;
        };
        if event_kind(event) != Some(kind) {
            return false;
        }
        match self {
            Self::Link { player_uuid, .. } => {
                field_str(event, kind, "player_uuid") == Some(player_uuid.as_str())
            }
            Self::JoinGateCheck { request_id, .. } => {
                field_u64(event, kind, "request_id") == Some(*request_id)
            }
            _ => true,
        }
    }

    /// The player-facing result. This is only sent to the player recorded with
    /// the request, or used as the kick text for a gate denial; it is never
    /// written to the server log.
    pub fn format(&self, event: &Value) -> String {
        match self {
            Self::Status => {
                let state = value_text(field(event, "ServerAccount", "state"))
                    .unwrap_or_else(|| "unknown".into());
                let handle = field_str(event, "ServerAccount", "handle").unwrap_or("unlinked");
                let did = field_str(event, "ServerAccount", "did").unwrap_or("none");
                format!("ATProto account: {state} · {handle} · {did}")
            }
            Self::Login => format!(
                "ATProto login: {}",
                value_text(field(event, "Session", "state")).unwrap_or_else(|| "sent".into())
            ),
            Self::Logout => "ATProto logout requested.".into(),
            Self::Refresh | Self::Notifications => notifications_text(event),
            Self::Profile(_) => profile_text(event),
            Self::Post(_) | Self::Chat(_) => format!(
                "Posted: {}",
                field_str(event, "Posted", "uri").unwrap_or("ok")
            ),
            Self::Link { .. } => format!(
                "Link your ATProto account: {}",
                field_str(event, "BrowserLink", "url").unwrap_or_default()
            ),
            Self::Notice(_) | Self::PostChatAuto(_) => String::new(),
            Self::ColibriStatus
            | Self::ColibriStart
            | Self::ColibriReconnect
            | Self::ColibriStop => {
                let active = crate::bridge::field_bool(event, "Colibri", "active").unwrap_or(false);
                let connected =
                    crate::bridge::field_bool(event, "Colibri", "connected").unwrap_or(false);
                let channel = field_str(event, "Colibri", "channel").unwrap_or("unknown");
                format!("Colibri: active={active}, connected={connected}, channel={channel}")
            }
            Self::JoinGateCheck { .. } => field_str(event, "JoinGateDecision", "message")
                .unwrap_or_default()
                .to_string(),
        }
    }

    /// True when the request writes through the worker's single account.
    pub fn is_write(&self) -> bool {
        matches!(
            self,
            Self::Post(_)
                | Self::Chat(_)
                | Self::Login
                | Self::Logout
                | Self::Notifications
                | Self::ColibriStart
                | Self::ColibriReconnect
                | Self::ColibriStop
        )
    }

    /// The permission node required to use this request, if any.
    pub fn permission(&self) -> Option<&'static str> {
        if matches!(self, Self::Notifications | Self::Refresh) {
            Some(metadata::NODE_NOTIFICATIONS)
        } else if self.is_write() {
            Some(metadata::NODE_POST)
        } else {
            None
        }
    }
}

fn value_text(value: Option<&Value>) -> Option<String> {
    match value? {
        Value::String(text) => Some(text.clone()),
        Value::Object(map) => map
            .keys()
            .next()
            .cloned()
            .or_else(|| Some(value?.to_string())),
        other => Some(other.to_string()),
    }
}

fn profile_text(event: &Value) -> String {
    let Some(profile) = field(event, "Profile", "profile") else {
        return "No profile was returned.".into();
    };
    let text_field = |name: &str| profile.get(name).and_then(Value::as_str).unwrap_or("");
    let display = text_field("display_name");
    let handle = text_field("handle");
    let did = text_field("did");
    let pronouns = text_field("pronouns");
    let description = text_field("description");
    let mut text = format!("{display} (@{handle}) {did}");
    if !pronouns.is_empty() {
        text.push_str(&format!(" · {pronouns}"));
    }
    if !description.is_empty() {
        let short: String = description.chars().take(120).collect();
        text.push_str(&format!(" · {}", short.replace('\n', " ")));
    }
    text
}

fn notifications_text(event: &Value) -> String {
    let Some(items) = field(event, "Notifications", "items").and_then(Value::as_array) else {
        return "No notifications were returned.".into();
    };
    if items.is_empty() {
        return "No new notifications.".into();
    }
    let mut lines = Vec::new();
    for item in items.iter().take(8) {
        let reason = item
            .get("reason")
            .and_then(Value::as_str)
            .unwrap_or("notice");
        let author = item
            .get("author_handle")
            .and_then(Value::as_str)
            .unwrap_or("unknown");
        let snippet = item
            .get("text_snippet")
            .and_then(Value::as_str)
            .unwrap_or("")
            .replace('\n', " ");
        let short: String = snippet.chars().take(80).collect();
        lines.push(format!("{reason} from @{author}: {short}"));
    }
    lines.join(" | ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn request_wire_text_matches_the_worker_enums() {
        let cases = [
            (
                Request::Status.command(),
                serde_json::to_string(&atmospheric::Command::ServerAccountStatus).unwrap(),
            ),
            (
                Request::Post("hello".into()).command(),
                serde_json::to_string(&atmospheric::Command::PostText {
                    text: "hello".into(),
                })
                .unwrap(),
            ),
            (
                Request::Chat("hello".into()).command(),
                serde_json::to_string(&atmospheric::Command::PostChat {
                    message: "hello".into(),
                    automatic: false,
                })
                .unwrap(),
            ),
            (
                Request::Notice("hello".into()).command(),
                serde_json::to_string(&atmospheric::Command::ColibriNotice {
                    text: "hello".into(),
                })
                .unwrap(),
            ),
            (
                Request::PostChatAuto("hello".into()).command(),
                serde_json::to_string(&atmospheric::Command::PostChat {
                    message: "hello".into(),
                    automatic: true,
                })
                .unwrap(),
            ),
        ];
        for (wire, expected) in cases {
            let wire: Value = serde_json::from_str(&wire).unwrap();
            let expected: Value = serde_json::from_str(&expected).unwrap();
            assert_eq!(wire, expected, "{wire}");
        }
    }

    #[test]
    fn link_and_gate_results_are_correlated() {
        let link = Request::Link {
            player_uuid: "uuid-a".into(),
            player_name: "A".into(),
        };
        assert!(link.matches(&json!({"BrowserLink":{"player_uuid":"uuid-a","url":"secret"}})));
        assert!(!link.matches(&json!({"BrowserLink":{"player_uuid":"uuid-b","url":"secret"}})));
        let gate = Request::JoinGateCheck {
            request_id: 7,
            player_uuid: "uuid-a".into(),
            player_name: "A".into(),
        };
        assert!(gate.matches(&json!({"JoinGateDecision":{"request_id":7,"allowed":true}})));
        assert!(!gate.matches(&json!({"JoinGateDecision":{"request_id":8,"allowed":true}})));
    }

    #[test]
    fn notification_text_does_not_include_raw_json() {
        let event = json!({"Notifications":{"items":[{
            "reason":"mention","author_handle":"alice","text_snippet":"hello\nworld"
        }]}});
        assert!(
            Request::Notifications
                .format(&event)
                .contains("hello world")
        );
        assert!(!Request::Notifications.format(&event).contains('{'));
    }

    #[test]
    fn profile_text_reads_the_worker_profile_shape() {
        let event = json!({"Profile":{"subject":"bsky.app","profile":{
            "did":"did:plc:example","handle":"bsky.app","display_name":"Bluesky",
            "description":"official account\nline two","pronouns":null
        }}});
        let text = Request::Profile("bsky.app".into()).format(&event);
        assert!(
            text.contains("Bluesky (@bsky.app) did:plc:example"),
            "{text}"
        );
        assert!(text.contains("official account line two"), "{text}");
        assert!(!text.contains('\n'), "{text}");
    }
}
