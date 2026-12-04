//! The `club.atmospheric.waymark` record (#203): a coarse, player-published
//! waypoint. The struct has no field for an exact position, so an exact
//! coordinate cannot reach a published record by construction.

use serde::{Deserialize, Serialize};

use super::coarse::Region;

/// The record collection. The namespace matches the project's other
/// `club.atmospheric` lexicons.
pub const WAYMARK_COLLECTION: &str = "club.atmospheric.waymark";

/// Longest accepted waymark name, in bytes.
pub const WAYMARK_MAX_NAME: usize = 48;
/// Longest accepted world scope id, in bytes.
pub const WAYMARK_MAX_WORLD: usize = 64;
/// Longest accepted creation timestamp, in bytes.
pub const WAYMARK_MAX_TIME: usize = 64;

/// The icons a waymark may show. An allowlist, so a record cannot carry
/// arbitrary text into a renderer.
pub const WAYMARK_ICONS: &[&str] = &[
    "compass", "flag", "house", "tree", "star", "anchor", "bed", "mine",
];

/// The record as published to the player's repo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WaymarkRecord {
    /// Display name, at most WAYMARK_MAX_NAME bytes, no control characters.
    pub name: String,
    /// One of WAYMARK_ICONS.
    pub icon: String,
    /// The world scope the region belongs to, at most WAYMARK_MAX_WORLD bytes.
    /// Coordinates mean nothing without it, so it is required.
    pub world: String,
    /// The coarse region the waypoint sits in.
    pub region: Region,
    /// RFC 3339 creation time, at most WAYMARK_MAX_TIME bytes.
    pub created_at: String,
}

impl WaymarkRecord {
    /// Checks every field against its cap and allowlist.
    pub fn validate(&self) -> Result<(), String> {
        let name = self.name.trim();
        if name.is_empty() {
            return Err("name is empty".into());
        }
        if self.name.len() > WAYMARK_MAX_NAME {
            return Err("name is too long".into());
        }
        if self.name.chars().any(char::is_control) {
            return Err("name contains control characters".into());
        }
        if !WAYMARK_ICONS.contains(&self.icon.as_str()) {
            return Err("icon is not on the allowlist".into());
        }
        if self.world.is_empty() || self.world.len() > WAYMARK_MAX_WORLD {
            return Err("world scope is missing or too long".into());
        }
        if self.world.chars().any(|c| !c.is_ascii_graphic()) {
            return Err("world scope must be plain ASCII without spaces".into());
        }
        if self.created_at.is_empty() || self.created_at.len() > WAYMARK_MAX_TIME {
            return Err("created_at is missing or too long".into());
        }
        self.region.validate()
    }

    /// The JSON body for a `putRecord` call, with its `$type`. Validates
    /// first, so an invalid waymark is never serialised.
    pub fn to_record(&self) -> Result<serde_json::Value, String> {
        self.validate()?;
        let mut value = serde_json::to_value(self).map_err(|err| err.to_string())?;
        if let Some(object) = value.as_object_mut() {
            object.insert("$type".into(), WAYMARK_COLLECTION.into());
        }
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid() -> WaymarkRecord {
        WaymarkRecord {
            name: "Old mine".into(),
            icon: "mine".into(),
            world: "overworld-a1b2".into(),
            region: Region { x: -3, z: 7 },
            created_at: "2026-12-01T10:00:00Z".into(),
        }
    }

    #[test]
    fn a_valid_waymark_serialises_with_its_type_and_coarse_region_only() {
        let value = valid().to_record().expect("valid");
        assert_eq!(value["$type"], WAYMARK_COLLECTION);
        assert_eq!(value["region"]["x"], -3);
        assert_eq!(value["region"]["z"], 7);
        assert!(value.get("x").is_none() && value.get("y").is_none() && value.get("z").is_none());
    }

    #[test]
    fn empty_or_oversized_names_are_rejected() {
        let mut blank = valid();
        blank.name = "   ".into();
        assert!(blank.validate().is_err());
        let mut long = valid();
        long.name = "x".repeat(WAYMARK_MAX_NAME + 1);
        assert!(long.validate().is_err());
        let mut control = valid();
        control.name = "bad\nname".into();
        assert!(control.validate().is_err());
    }

    #[test]
    fn icons_must_be_on_the_allowlist() {
        let mut odd = valid();
        odd.icon = "<script>".into();
        assert!(odd.validate().is_err());
    }

    #[test]
    fn the_world_scope_is_required_and_plain() {
        let mut empty = valid();
        empty.world = String::new();
        assert!(empty.validate().is_err());
        let mut spaced = valid();
        spaced.world = "over world".into();
        assert!(spaced.validate().is_err());
    }

    #[test]
    fn regions_outside_the_world_block_serialisation() {
        let mut far = valid();
        far.region = Region { x: i32::MAX, z: 0 };
        assert!(far.to_record().is_err());
    }
}
