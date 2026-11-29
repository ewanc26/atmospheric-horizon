//! Pumpkin event hooks.
//!
//! No hook waits on the worker. The pre-login gate refuses the first attempt
//! with a short "verifying" reason, queues a bounded check, and caches the
//! worker's verdict for the next attempt. Chat, join and leave hooks only
//! enqueue notices for the scheduler.

use pumpkin_plugin_api::events::{
    AsyncPlayerPreLoginEvent, EventHandler, EventPriority, PlayerChatEvent,
    PlayerCustomPayloadEvent, PlayerJoinEvent, PlayerLeaveEvent,
};
use pumpkin_plugin_api::text::TextComponent;
use pumpkin_plugin_api::uuid;
use pumpkin_plugin_api::wit::pumpkin::plugin::event::{
    AsyncPlayerPreLoginEventData, PlayerChatEventData, PlayerCustomPayloadEventData,
    PlayerJoinEventData, PlayerLeaveEventData,
};
use pumpkin_plugin_api::{Context, Server};

use crate::config::settings::ChatMirror;

use super::{companion, metadata, runtime, work::Request};

const GATE_OFFLINE: &str = "Atmospheric is verifying join permissions; please reconnect shortly.";
const GATE_DENIED: &str = "You are not permitted on this server.";

/// Register the gate and the notice/mirror hooks.
pub fn register(context: &Context) {
    // The pre-login event is cancellable and has the authenticated UUID. It
    // must not wait: refusing once and caching the verdict avoids stalling the
    // server while the worker reads AppView and the identity service.
    let _ = context.register_event_handler(JoinGate, EventPriority::Highest, true);
    let _ = context.register_event_handler(ChatMirrorHandler, EventPriority::Normal, false);
    let _ = context.register_event_handler(JoinNotice, EventPriority::Normal, false);
    let _ = context.register_event_handler(LeaveNotice, EventPriority::Normal, false);
    let _ = context.register_event_handler(CompanionPayload, EventPriority::Normal, false);
}

fn refuse(data: &mut AsyncPlayerPreLoginEventData, reason: &str) {
    data.cancelled = true;
    data.kick_message = TextComponent::text(reason);
}

struct JoinGate;

impl EventHandler<AsyncPlayerPreLoginEvent> for JoinGate {
    fn handle(
        &self,
        _server: Server,
        mut data: AsyncPlayerPreLoginEventData,
    ) -> AsyncPlayerPreLoginEventData {
        let rt = runtime::runtime();
        if data.cancelled || !rt.gate_required() || !rt.gate_enabled() {
            return data;
        }

        let uuid = data.player_uuid.clone();
        if let Some((allowed, message)) = rt.gate_verdict(&uuid) {
            if !allowed {
                let reason = if message.is_empty() {
                    GATE_DENIED
                } else {
                    &message
                };
                refuse(&mut data, reason);
            }
            return data;
        }

        // One request per player is enough; a second spammed attempt must not
        // create extra worker reads while the first is still in flight.
        if rt.has_pending_gate(&uuid) {
            refuse(&mut data, GATE_OFFLINE);
            return data;
        }

        let Ok(bridge) = rt.bridge() else {
            refuse(&mut data, GATE_OFFLINE);
            return data;
        };
        let request_id = bridge.next_request_id();
        rt.note_gate_request(request_id, &uuid);
        rt.queue(runtime::Work {
            request: Request::JoinGateCheck {
                request_id,
                player_uuid: uuid,
                player_name: data.player_name.clone(),
            },
            target: None,
        });
        refuse(&mut data, GATE_OFFLINE);
        data
    }
}

struct ChatMirrorHandler;

impl EventHandler<PlayerChatEvent> for ChatMirrorHandler {
    fn handle(&self, _server: Server, data: PlayerChatEventData) -> PlayerChatEventData {
        let rt = runtime::runtime();
        if data.cancelled || rt.chat_mirror() == ChatMirror::Off {
            return data;
        }
        // Commands should not become chat records, and a non-operator must
        // never publish through the worker's one logged-in account.
        if data.message.starts_with('/') || !data.player.has_permission(metadata::NODE_POST) {
            return data;
        }
        let request = match rt.chat_mirror() {
            ChatMirror::Off => return data,
            ChatMirror::Notice => {
                Request::Notice(format!("{}: {}", data.player.get_name(), data.message))
            }
            ChatMirror::Record => Request::PostChatAuto(data.message.clone()),
        };
        rt.queue(runtime::Work::fire_and_forget(request));
        data
    }
}

struct JoinNotice;

impl EventHandler<PlayerJoinEvent> for JoinNotice {
    fn handle(&self, _server: Server, data: PlayerJoinEventData) -> PlayerJoinEventData {
        if !data.cancelled {
            runtime::runtime().queue(runtime::Work::fire_and_forget(Request::Notice(format!(
                "{} joined the game",
                data.player.get_name()
            ))));
        }
        data
    }
}

struct LeaveNotice;

impl EventHandler<PlayerLeaveEvent> for LeaveNotice {
    fn handle(&self, _server: Server, data: PlayerLeaveEventData) -> PlayerLeaveEventData {
        if !data.cancelled {
            runtime::runtime().queue(runtime::Work::fire_and_forget(Request::Notice(format!(
                "{} left the game",
                data.player.get_name()
            ))));
        }
        data
    }
}

/// Inbound companion commands. This handler only reassembles bytes and
/// enqueues work; the scheduler performs every bridge call. The UUID comes
/// from the authenticated Pumpkin player, never from the client payload.
struct CompanionPayload;

impl EventHandler<PlayerCustomPayloadEvent> for CompanionPayload {
    fn handle(
        &self,
        _server: Server,
        data: PlayerCustomPayloadEventData,
    ) -> PlayerCustomPayloadEventData {
        if data.channel != companion::CHANNEL {
            return data;
        }
        let player_uuid = uuid::to_string(data.player.get_id());
        let player_name = data.player.get_name();
        if let Ok(Some(json)) = companion::collect(&player_uuid, &data.data)
            && let Ok(value) = serde_json::from_str::<serde_json::Value>(&json)
            && let Ok(request) = Request::from_companion_json(&value, &player_uuid, &player_name)
        {
            runtime::runtime().queue(runtime::Work {
                request,
                target: None,
            });
        }
        data
    }
}
