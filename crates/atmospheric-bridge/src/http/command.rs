//! `POST /command`: queue one worker command.
//!
//! The body is exactly one stdio command line: a JSON
//! [`atmospheric::Command`] in serde's externally tagged form (`"Login"`,
//! `{"PostText":{"text":"…"}}`). Commands that replace settings, stop the
//! worker or read a caller-supplied path are refused with `403
//! command_denied`. Otherwise the reply is `202 Accepted` with the event
//! cursor taken just before the command was queued; read `/events?after=`
//! that cursor to see what it caused.

use atmospheric::Command;
use axum::Json;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Serialize;

use super::reply;
use super::router::AppState;
use crate::bridge::SendError;

#[derive(Debug, Serialize)]
struct Accepted<'a> {
    accepted: bool,
    cursor: u64,
    instance: &'a str,
}

pub(super) async fn command(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    // Requiring application/json keeps browsers from sending a command as a
    // CORS "simple" request (text/plain or form bodies need no preflight).
    if !is_json(&headers) {
        return reply::error(StatusCode::UNSUPPORTED_MEDIA_TYPE, "unsupported_media_type");
    }
    let command = match serde_json::from_slice::<Command>(&body) {
        Ok(command) => command,
        Err(error) => {
            return reply::error_with(StatusCode::BAD_REQUEST, "bad_command", error.to_string());
        }
    };
    if !is_allowed(&command) {
        return reply::error(StatusCode::FORBIDDEN, "command_denied");
    }
    match state.bridge.send(command) {
        Ok(cursor) => (
            StatusCode::ACCEPTED,
            Json(Accepted {
                accepted: true,
                cursor,
                instance: state.bridge.instance(),
            }),
        )
            .into_response(),
        Err(SendError::Stopped) => reply::error(StatusCode::SERVICE_UNAVAILABLE, "worker_stopped"),
    }
}

/// Commands a loopback client must never be able to drive. `SaveConfig` can
/// repoint the PDS and replace stored secrets, `Shutdown` belongs to the
/// supervisor's signal path, and the path commands read files from the worker
/// host rather than from the caller.
fn is_allowed(command: &Command) -> bool {
    !matches!(
        command,
        Command::SaveConfig { .. }
            | Command::Shutdown
            | Command::PostImage { .. }
            | Command::PostSkin { .. }
            | Command::SetProfileImage { .. }
    )
}

fn is_json(headers: &HeaderMap) -> bool {
    headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(';').next())
        .is_some_and(|mime| mime.trim().eq_ignore_ascii_case("application/json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn denies_commands_that_can_replace_secrets_or_read_paths() {
        assert!(is_allowed(&Command::Login));
        assert!(is_allowed(&Command::ServerAccountStatus));
        assert!(is_allowed(&Command::PostText {
            text: "hello".into()
        }));
        assert!(!is_allowed(&Command::Shutdown));
        assert!(!is_allowed(&Command::PostImage {
            path: "/etc/passwd".into(),
            alt_text: String::new(),
            text: None,
            automatic: false,
        }));
        assert!(!is_allowed(&Command::PostSkin {
            skin_path: Some("/tmp/skin.png".into()),
            cape_path: None,
            model: "default".into(),
        }));
        assert!(!is_allowed(&Command::SetProfileImage {
            field: "avatar".into(),
            path: "/tmp/avatar.png".into(),
        }));
    }

    /// The per-player companion commands carry no caller-supplied file path:
    /// image and skin bytes arrive inline, so the path denylist must not
    /// swallow them. They use the same externally tagged wire as every other
    /// command (a serde-free game client writes this shape by hand).
    #[test]
    fn per_player_commands_are_allowed_and_keep_the_external_tag() {
        let uuid = "00000000-0000-4000-8000-000000000001";
        let commands = [
            Command::PlayerSessionStart {
                request_id: 1,
                player_uuid: uuid.into(),
                player_name: "Alex".into(),
                handle: "alex.test".into(),
            },
            Command::PlayerSessionStatus {
                request_id: 2,
                player_uuid: uuid.into(),
                player_name: "Alex".into(),
            },
            Command::PlayerSessionLogout {
                request_id: 3,
                player_uuid: uuid.into(),
            },
            Command::PlayerPostText {
                request_id: 4,
                player_uuid: uuid.into(),
                player_name: "Alex".into(),
                text: "hello".into(),
            },
            Command::PlayerPostImage {
                request_id: 5,
                player_uuid: uuid.into(),
                player_name: "Alex".into(),
                png_base64: "AA==".into(),
                alt_text: "screenshot".into(),
                text: None,
                automatic: false,
            },
            Command::PlayerPostSnapshot {
                request_id: 6,
                player_uuid: uuid.into(),
                player_name: "Alex".into(),
            },
            Command::PlayerFetchPlayerData {
                request_id: 7,
                player_uuid: uuid.into(),
                player_name: "Alex".into(),
            },
            Command::PlayerPublishSkin {
                request_id: 8,
                player_uuid: uuid.into(),
                player_name: "Alex".into(),
                png_base64: "AA==".into(),
                cape_base64: None,
                model: "default".into(),
            },
        ];
        for command in &commands {
            assert!(is_allowed(command), "{command:?}");
            let line = serde_json::to_string(&command).unwrap();
            assert!(!line.contains('\n'));
            let back: Command = serde_json::from_str(&line).unwrap();
            assert_eq!(format!("{back:?}"), format!("{command:?}"));
        }
        assert_eq!(
            serde_json::to_string(&commands[1]).unwrap(),
            r#"{"PlayerSessionStatus":{"request_id":2,"player_uuid":"00000000-0000-4000-8000-000000000001","player_name":"Alex"}}"#
        );
    }
}
