//! The `club.atmospheric.deed` record (#187): a coarse, owner-published land
//! claim. The struct has no field for an exact position, so an exact
//! coordinate cannot reach a published record by construction.
//!
//! Revocation is by deleting the record from the owner's repo. There is no
//! `revoked` field: an unsigned flag in a public record could be forged or
//! left stale, while a deleted record is absent from the repo.
//!
//! Claim conflict resolution, worker publishing and block events are not
//! part of this record; they are later #187 slices.

use serde::{Deserialize, Serialize};

use super::coarse::Region;

/// The record collection. The namespace matches the project's other
/// `club.atmospheric` lexicons.
pub const DEED_COLLECTION: &str = "club.atmospheric.deed";

/// Longest accepted deed name, in bytes.
pub const DEED_MAX_NAME: usize = 48;
/// Longest accepted creation timestamp, in bytes.
pub const DEED_MAX_TIME: usize = 64;

/// The record as published to the owner's repo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeedRecord {
    /// Display name, at most DEED_MAX_NAME bytes, no control characters.
    pub name: String,
    /// The coarse region the claim covers.
    pub region: Region,
    /// The owner's DID. Plain ASCII, no spaces, and non-empty.
    pub owner_did: String,
    /// RFC 3339 creation time, at most DEED_MAX_TIME bytes.
    pub created_at: String,
}

impl DeedRecord {
    /// Checks every field against its cap and rule.
    pub fn validate(&self) -> Result<(), String> {
        if self.name.trim().is_empty() {
            return Err("name is empty".into());
        }
        if self.name.len() > DEED_MAX_NAME {
            return Err("name is too long".into());
        }
        if self.name.chars().any(char::is_control) {
            return Err("name contains control characters".into());
        }
        if self.owner_did.is_empty() {
            return Err("owner DID is empty".into());
        }
        if self.owner_did.chars().any(|c| !c.is_ascii_graphic()) {
            return Err("owner DID must be plain ASCII without spaces".into());
        }
        if self.created_at.is_empty() || self.created_at.len() > DEED_MAX_TIME {
            return Err("created_at is missing or too long".into());
        }
        self.region.validate()
    }

    /// The JSON body for a `putRecord` call, with its `$type`. Validates
    /// first, so an invalid deed is never serialised.
    pub fn to_record(&self) -> Result<serde_json::Value, String> {
        self.validate()?;
        let mut value = serde_json::to_value(self).map_err(|err| err.to_string())?;
        if let Some(object) = value.as_object_mut() {
            object.insert("$type".into(), DEED_COLLECTION.into());
        }
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid() -> DeedRecord {
        DeedRecord {
            name: "North farm".into(),
            region: Region { x: -3, z: 7 },
            owner_did: "did:plc:abc123".into(),
            created_at: "2026-12-01T10:00:00Z".into(),
        }
    }

    #[test]
    fn a_valid_deed_serialises_with_its_type_and_coarse_region_only() {
        let value = valid().to_record().expect("valid");
        assert_eq!(value["$type"], DEED_COLLECTION);
        assert_eq!(value["region"]["x"], -3);
        assert_eq!(value["region"]["z"], 7);
        assert_eq!(value["ownerDid"], "did:plc:abc123");
        assert_eq!(value["createdAt"], "2026-12-01T10:00:00Z");
    }

    #[test]
    fn empty_or_oversized_names_are_rejected() {
        let mut blank = valid();
        blank.name = "   ".into();
        assert!(blank.validate().is_err());
        let mut long = valid();
        long.name = "x".repeat(DEED_MAX_NAME + 1);
        assert!(long.validate().is_err());
    }

    #[test]
    fn control_characters_in_the_name_are_rejected() {
        let mut control = valid();
        control.name = "bad\nname".into();
        assert!(control.validate().is_err());
        let mut tab = valid();
        tab.name = "bad\tname".into();
        assert!(tab.validate().is_err());
    }

    #[test]
    fn the_owner_did_must_be_present_and_plain() {
        let mut empty = valid();
        empty.owner_did = String::new();
        assert!(empty.validate().is_err());
        let mut spaced = valid();
        spaced.owner_did = "did:plc: abc".into();
        assert!(spaced.validate().is_err());
        let mut non_ascii = valid();
        non_ascii.owner_did = "did:plc:é".into();
        assert!(non_ascii.validate().is_err());
    }

    #[test]
    fn regions_outside_the_world_block_serialisation() {
        let mut far = valid();
        far.region = Region { x: i32::MAX, z: 0 };
        assert!(far.to_record().is_err());
    }

    #[test]
    fn no_exact_coordinate_field_exists() {
        let value = valid().to_record().expect("valid");
        let mut keys: Vec<&str> = value
            .as_object()
            .expect("object")
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(keys, ["$type", "createdAt", "name", "ownerDid", "region"]);
    }
}
