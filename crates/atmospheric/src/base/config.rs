//! Mod configuration, stored under the mod's own settings folder.

use serde::{Deserialize, Serialize};

/// Where the mod may talk to. Nothing else: no telemetry, no other endpoints.
///
/// Credentials are app passwords, never account passwords. The config file
/// lives in the mod's own storage folder (see the Horizon mod storage API) —
/// not in a world save, and not next to one.
/// The default `chat_server_id`: blank means chat records use the worker's
/// persisted Ed25519 signing key id, matching atpcraft. An operator can still
/// set an explicit value to override it.
fn default_chat_server_id() -> String {
    String::new()
}

/// The fallback name for the server profile when `server_name` is blank,
/// matching atpcraft's `bluesky-client-name` fallback (M49).
fn default_client_name() -> String {
    "atmospheric-horizon".into()
}

/// The social network an image post is written to (#183).
///
/// Bluesky is the default, preserving the existing `app.bsky.feed.post`
/// behaviour. Spark and Grain use their own record collections on the same
/// configured PDS; no extra credentials or endpoints are involved.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImagePostTarget {
    /// `app.bsky.feed.post` with an `app.bsky.embed.images` embed.
    #[default]
    Bluesky,
    /// `so.sprk.feed.post` with `so.sprk.media.images`.
    Spark,
    /// `social.grain.photo` plus gallery and gallery-item records.
    Grain,
}

/// One trusted atpcraft server endorsement key (M13 presence reads): the
/// base64 (standard) X.509/SPKI public key, as published in the server's
/// `at.atpcraft.server.profile` record, plus the key id — derived from the
/// public key with the same algorithm as the mod's own key when blank
/// (matching atpcraft's `TrustedServerKeys` entries).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct TrustedServerKey {
    #[serde(default)]
    pub key_id: String,
    pub public_key: String,
}

/// One pinned warrant issuer (#192): a signed cosmetic credential from this
/// DID, in this collection, is accepted only when it verifies with this exact
/// Ed25519 public key (base64 of the X.509/SPKI encoding). Records from any
/// other DID, collection or key are ignored, so self-attested ranks are
/// worthless.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct WarrantIssuer {
    pub did: String,
    pub collection: String,
    pub public_key: String,
}

// `#[serde(default)]` keeps settings files written by older versions (which
// lack the newer fields) loadable.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// PDS URL, e.g. `https://bsky.social` or a self-hosted PDS.
    pub pds_url: String,
    /// Handle, email, or DID used as the login identifier.
    pub identifier: String,
    /// A Bluesky app password.
    pub app_password: String,
    /// Seconds between notification polls.
    pub poll_interval_secs: u64,
    /// Seconds between proactive server-account token refreshes (M50).
    /// The token is refreshed only when it is close to expiry, so a healthy
    /// session costs an in-memory check. Floored at one second.
    pub server_account_token_refresh_seconds: u64,
    /// Publish the `app.bsky.labeler.service` declaration as the server
    /// account when it logs in or resumes (M59), and arm the M61 game
    /// triggers. Off by default, matching atpcraft's
    /// `bluesky-labeler-enabled`; the labeler HTTP service itself is enabled
    /// separately by `ATMOSPHERIC_SERVER_LABELER_DID`, and the triggers also
    /// need `server_admin_token`.
    pub labeler_enabled: bool,
    /// Post the death message automatically when the player dies.
    pub post_death_messages: bool,
    /// Post the player's advancement/achievement announcement automatically.
    /// Off by default: posts are public once written to the repo.
    pub post_achievement_messages: bool,
    /// Automatically post each successful F2 screenshot as an image embed
    /// (#182). Off by default: screenshots are public once written to the
    /// repo. The manual post-screenshot keybind is unaffected by this flag.
    pub post_screenshots: bool,
    /// Which social network receives image posts (#183). Bluesky is the
    /// default; Spark and Grain write their own record collections to the same
    /// configured PDS with the same logged-in account.
    pub image_post_target: ImagePostTarget,
    /// Publish every chat message as an `at.atpcraft.player.chat` record.
    /// Off by default: chat is public once written to the repo.
    pub post_chat_messages: bool,
    /// Optional override for the `server` field in chat records. Empty uses
    /// the worker's Ed25519 signing key id, matching atpcraft's chat writer.
    pub chat_server_id: String,
    /// Persist the session's refresh token so restarts resume without the
    /// app password (`session.json` in the mod's storage folder).
    pub persist_session: bool,
    /// The OAuth `client_id` (M8). Empty means the default loopback form
    /// (`http://localhost?client_id=…`); set it to a hosted client-metadata
    /// URL (see `oauth-client-metadata.json` in the repo root) for
    /// authorization servers that do not implement the loopback exception.
    pub oauth_client_id: String,
    /// The OAuth scope requested at login (M53). Empty requests the mod's
    /// default (`atproto transition:generic`); a configured value replaces the
    /// base scope, and the grants the implemented features need are appended
    /// (M54), as are the Colibri grants when the bridge is enabled. atpcraft
    /// exposes the same knob as `bluesky-scope`.
    pub oauth_scope: String,
    /// Path of the player's skin PNG used by `/atmospheric skin` when the
    /// command gets no explicit path (M9). Empty means "not configured".
    pub skin_path: String,
    /// Optional path of the player's cape PNG (M9).
    pub cape_path: String,
    /// The skin model written into `at.atpcraft.player.skin` records (M9):
    /// "default" or "slim".
    pub skin_model: String,
    /// Human name for the server profile. Blank `server_name` falls back to
    /// this value, matching atpcraft's client-name fallback (M49).
    pub client_name: String,
    /// Server-profile identity fields (M10); blank means "omit from the
    /// record", except `server_name`, which falls back to `client_name`.
    pub server_name: String,
    pub server_description: String,
    pub server_address: String,
    pub server_website: String,
    pub server_contact: String,
    /// Optional override for the server profile's `capabilities` (M10/M49).
    /// Empty derives the implemented features; values are sorted and deduped
    /// on write.
    pub server_capabilities: Vec<String>,
    /// The `minecraftVersion` written into the server profile (M10).
    pub game_version: String,
    /// The AppView used for public list reads (M11): `app.bsky.graph.getList`
    /// against this base, unauthenticated. atpcraft uses the public AppView.
    pub appview_url: String,
    /// Base URL of the optional M35 identity service (M36). Empty disables
    /// `/atmospheric link`; no request is made unless that command is used.
    pub server_api_url: String,
    /// Shared secret the game server sends to `POST /v1/browser/pairings` when
    /// a player starts a browser link (M39). Empty disables the browser flow;
    /// it is a server-only secret and should never be published.
    pub server_link_token: String,
    /// The identity service's admin bearer token (M61). The worker uses it to
    /// sign player-activity labels through `POST /v1/labeler/labels`; empty
    /// disables the game triggers. It matches `ATMOSPHERIC_SERVER_TOKEN` and
    /// is a server-only secret.
    pub server_admin_token: String,
    /// Lifetime of a one-time browser link in seconds (M55). Default 600,
    /// matching atpcraft's ten-minute pairing token. The identity service
    /// accepts 60 through 3600 seconds.
    pub browser_link_ttl_seconds: u64,
    /// Enforce the join gate at the server login phase (M38). A joining
    /// player's UUID must resolve through `server_api_url` to a linked DID on
    /// `join_gate_list`. Off by default. When on, an empty list or an
    /// unavailable identity/AppView read refuses the join (fail-closed).
    pub join_gate_enabled: bool,
    /// The public Bluesky list used by the join gate (M38): an
    /// `at://…/app.bsky.graph.list/<rkey>` URI or a bsky.app list URL.
    pub join_gate_list: String,
    /// How often the online whitelist sweep re-reads `join_gate_list` and
    /// disconnects a linked player whose DID has left it (M42). Seconds; `0`
    /// disables the sweep. The worker clamps it to at least 60 seconds when it
    /// is on, matching atpcraft's list-cache floor.
    pub join_gate_sweep_seconds: u64,
    /// Seconds to cache list members from `app.bsky.graph.getList` (M52).
    /// Zero disables caching; atpcraft defaults to 300.
    pub list_cache_seconds: u64,
    /// Trusted atpcraft server endorsement keys (M13 presence reads): when
    /// reading a player's `at.atpcraft.player.snapshot` record, endorsements
    /// from these key ids are accepted alongside the mod's own signing key.
    pub trusted_server_keys: Vec<TrustedServerKey>,
    /// Capture a linked player's data automatically when they leave and restore
    /// the newest verified snapshot when they join (M68). Off by default:
    /// explicit `/atmospheric player-data` commands always work either way.
    /// Requires `server_api_url` for the UUID-to-DID link check, and peer
    /// servers' signing keys belong in `trusted_server_keys` to restore their
    /// snapshots.
    pub player_data_sync_enabled: bool,
    /// Arm the Colibri chat bridge automatically once the server account is
    /// available (M26). The command can start it explicitly too.
    pub colibri_bridge_enabled: bool,
    /// The channel the bridge joins: a Colibri channel AT-URI or app link.
    pub colibri_channel_uri: String,
    /// Base URL of the Colibri AppView (M26).
    pub colibri_appview_url: String,
    /// Service DID of the AppView; `#colibri_appview` is appended for the
    /// service-auth audience unless the value already carries a fragment.
    pub colibri_appview_did: String,
    /// Relay server join/leave/death/advancement broadcasts into the bridged
    /// channel as the server account (M28). Default on, matching atpcraft.
    pub colibri_server_events_enabled: bool,
    /// When a chat mod rewrites or hides the vanilla join/leave line, use the
    /// connection event as a fallback after a short wait (M29). Default on.
    pub colibri_server_events_fallback_enabled: bool,
    /// Publish discovered RPG items as `equipment.rpg.give` attestations from
    /// the server account and `equipment.rpg.item` records from the linked
    /// player's account (M63). Off by default, matching atpcraft's
    /// `rpg-items-enabled`.
    pub rpg_items_enabled: bool,
    /// How many new RPG discoveries to publish per scan (M63). The rest are
    /// skipped until a later scan; atpcraft defaults to 10.
    pub rpg_items_max_per_scan: usize,
    /// Pinned issuers of cosmetic warrant credentials (#192). A rank is shown
    /// only when signed by one of these DIDs with its pinned key, in its pinned
    /// collection. Empty by default: nothing is trusted until configured.
    #[serde(default)]
    pub warrant_issuers: Vec<WarrantIssuer>,
    /// Subscribe to the Jetstream relay and turn each minute's post and event
    /// counts into Relay Wind weather (#184). Off by default. When on, the
    /// worker opens one receive-only WebSocket to `relay_wind_url`; only
    /// per-window counts are kept, and no identity or content is stored.
    #[serde(default)]
    pub relay_wind_enabled: bool,
    /// The Jetstream subscribe endpoint for Relay Wind (#184). Only this URL is
    /// used, and nothing is sent over it.
    #[serde(default = "default_relay_wind_url")]
    pub relay_wind_url: String,
}

/// The default Relay Wind endpoint, used when the setting is absent (#184).
fn default_relay_wind_url() -> String {
    crate::relay::client::DEFAULT_URL.into()
}

impl Default for Config {
    fn default() -> Self {
        Self {
            pds_url: "https://bsky.social".into(),
            identifier: String::new(),
            app_password: String::new(),
            poll_interval_secs: 60,
            server_account_token_refresh_seconds: 60,
            labeler_enabled: false,
            post_death_messages: false,
            post_achievement_messages: false,
            post_screenshots: false,
            image_post_target: ImagePostTarget::Bluesky,
            post_chat_messages: false,
            chat_server_id: default_chat_server_id(),
            persist_session: true,
            oauth_client_id: String::new(),
            oauth_scope: String::new(),
            skin_path: String::new(),
            cape_path: String::new(),
            skin_model: "default".into(),
            client_name: default_client_name(),
            server_name: String::new(),
            server_description: String::new(),
            server_address: String::new(),
            server_website: String::new(),
            server_contact: String::new(),
            server_capabilities: Vec::new(),
            game_version: "26.3".into(),
            appview_url: crate::lists::DEFAULT_APPVIEW.into(),
            server_api_url: String::new(),
            server_link_token: String::new(),
            server_admin_token: String::new(),
            browser_link_ttl_seconds: 600,
            join_gate_enabled: false,
            join_gate_list: String::new(),
            join_gate_sweep_seconds: 60,
            list_cache_seconds: 300,
            trusted_server_keys: Vec::new(),
            player_data_sync_enabled: false,
            colibri_bridge_enabled: false,
            colibri_channel_uri: String::new(),
            colibri_appview_url: "https://api.colibri.social".into(),
            colibri_appview_did: "did:web:api.colibri.social".into(),
            colibri_server_events_enabled: true,
            colibri_server_events_fallback_enabled: true,
            rpg_items_enabled: false,
            rpg_items_max_per_scan: 10,
            warrant_issuers: Vec::new(),
            relay_wind_enabled: false,
            relay_wind_url: default_relay_wind_url(),
        }
    }
}

impl Config {
    /// Serialise for the settings file.
    pub fn to_json(&self) -> crate::error::Result<String> {
        Ok(serde_json::to_string_pretty(self)?)
    }

    /// Deserialise from the settings file.
    pub fn from_json(raw: &str) -> crate::error::Result<Self> {
        Ok(serde_json::from_str(raw)?)
    }

    /// Whether there is enough configured for a login attempt.
    pub fn is_usable(&self) -> bool {
        !self.identifier.is_empty() && !self.app_password.is_empty()
    }

    /// The OAuth client_id to use: the configured hosted metadata URL when
    /// set, otherwise the loopback default for the given scope.
    pub fn oauth_client_id(&self, scope: &str) -> String {
        if self.oauth_client_id.is_empty() {
            crate::oauth::client_id(scope)
        } else {
            self.oauth_client_id.clone()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_round_trips_through_json() {
        let config = Config {
            pds_url: "https://pds.example".into(),
            identifier: "ewan.example".into(),
            app_password: "abcd-1234-efgh-5678".into(),
            poll_interval_secs: 30,
            server_account_token_refresh_seconds: 30,
            labeler_enabled: true,
            post_death_messages: true,
            post_achievement_messages: true,
            post_screenshots: true,
            image_post_target: ImagePostTarget::Grain,
            post_chat_messages: true,
            chat_server_id: "my-server".into(),
            persist_session: true,
            oauth_client_id: String::new(),
            oauth_scope: "atproto repo:app.bsky.feed.post?action=create".into(),
            skin_path: String::new(),
            cape_path: String::new(),
            skin_model: "default".into(),
            client_name: "atmospheric-horizon".into(),
            server_name: String::new(),
            server_description: String::new(),
            server_address: String::new(),
            server_website: String::new(),
            server_contact: String::new(),
            server_capabilities: vec!["player-data-sync".into(), "skin-sync".into()],
            game_version: "26.3".into(),
            appview_url: crate::lists::DEFAULT_APPVIEW.into(),
            server_api_url: "https://identity.example".into(),
            server_link_token: "server-link-secret".into(),
            server_admin_token: "server-admin-secret".into(),
            browser_link_ttl_seconds: 900,
            join_gate_enabled: true,
            join_gate_list: "at://did:plc:owner/app.bsky.graph.list/3gate".into(),
            join_gate_sweep_seconds: 120,
            list_cache_seconds: 120,
            trusted_server_keys: vec![TrustedServerKey {
                key_id: String::new(),
                public_key: "MCowBQYDK2VwAyEA...".into(),
            }],
            player_data_sync_enabled: true,
            colibri_bridge_enabled: true,
            colibri_channel_uri: "https://colibri.social/app/c/did:plc:abc/text/3jtest".into(),
            colibri_appview_url: "https://appview.example".into(),
            colibri_appview_did: "did:web:appview.example".into(),
            colibri_server_events_enabled: false,
            colibri_server_events_fallback_enabled: false,
            rpg_items_enabled: true,
            rpg_items_max_per_scan: 3,
            warrant_issuers: Vec::new(),
            relay_wind_enabled: true,
            relay_wind_url: "wss://relay.example/subscribe".into(),
        };
        let raw = config.to_json().unwrap();
        let back = Config::from_json(&raw).unwrap();
        assert_eq!(config.pds_url, back.pds_url);
        assert_eq!(config.poll_interval_secs, back.poll_interval_secs);
        assert_eq!(back.server_account_token_refresh_seconds, 30);
        assert!(back.labeler_enabled);
        assert_eq!(
            back.oauth_scope,
            "atproto repo:app.bsky.feed.post?action=create"
        );
        assert!(back.post_death_messages);
        assert!(back.post_achievement_messages);
        assert!(back.post_screenshots);
        assert_eq!(back.image_post_target, ImagePostTarget::Grain);
        assert!(back.post_chat_messages);
        assert!(back.player_data_sync_enabled);
        assert_eq!(back.chat_server_id, "my-server");
        assert_eq!(back.client_name, "atmospheric-horizon");
        assert!(back.persist_session);
        assert_eq!(back.trusted_server_keys, config.trusted_server_keys);
        assert!(back.rpg_items_enabled);
        assert_eq!(back.rpg_items_max_per_scan, 3);
        assert!(back.colibri_bridge_enabled);
        assert_eq!(back.colibri_channel_uri, config.colibri_channel_uri);
        assert_eq!(back.colibri_appview_url, "https://appview.example");
        assert_eq!(back.server_api_url, "https://identity.example");
        assert_eq!(back.server_link_token, "server-link-secret");
        assert_eq!(back.server_admin_token, "server-admin-secret");
        assert_eq!(back.browser_link_ttl_seconds, 900);
        assert!(back.join_gate_enabled);
        assert_eq!(
            back.join_gate_list,
            "at://did:plc:owner/app.bsky.graph.list/3gate"
        );
        assert_eq!(back.join_gate_sweep_seconds, 120);
        assert_eq!(back.list_cache_seconds, 120);
        assert!(!back.colibri_server_events_enabled);
        assert!(!back.colibri_server_events_fallback_enabled);
    }

    #[test]
    fn config_from_an_older_settings_file_gets_the_new_defaults() {
        // A settings file written before the atpcraft-port fields existed.
        let raw = r#"{
            "pds_url": "https://pds.example",
            "identifier": "ewan.example",
            "app_password": "abcd-1234-efgh-5678",
            "poll_interval_secs": 30,
            "post_death_messages": false
        }"#;
        let config = Config::from_json(raw).unwrap();
        assert!(
            !config.post_chat_messages,
            "chat publishing defaults to off"
        );
        assert!(
            !config.post_screenshots,
            "automatic screenshot posting defaults to off"
        );
        assert!(
            config.chat_server_id.is_empty(),
            "chat records default to the signing key id"
        );
        assert_eq!(config.image_post_target, ImagePostTarget::Bluesky);
        assert_eq!(config.client_name, "atmospheric-horizon");
        assert!(config.server_capabilities.is_empty());
        assert!(config.trusted_server_keys.is_empty());
        assert!(!config.colibri_bridge_enabled);
        assert!(config.colibri_channel_uri.is_empty());
        assert!(!config.join_gate_enabled);
        assert!(config.join_gate_list.is_empty());
        assert_eq!(config.join_gate_sweep_seconds, 60);
        assert_eq!(config.list_cache_seconds, 300);
        assert_eq!(config.server_account_token_refresh_seconds, 60);
        assert!(!config.labeler_enabled);
        assert!(config.oauth_scope.is_empty());
        assert_eq!(config.colibri_appview_url, "https://api.colibri.social");
        assert!(config.server_api_url.is_empty());
        assert!(config.server_admin_token.is_empty());
        assert_eq!(config.browser_link_ttl_seconds, 600);
        assert!(config.colibri_server_events_fallback_enabled);
    }

    #[test]
    fn empty_config_is_not_usable() {
        assert!(!Config::default().is_usable());
    }
}
