//! Coarse regions: the only position a waymark record may store.

use serde::{Deserialize, Serialize};

/// Side length of a region in blocks. Chosen to match #187's deed tiles.
pub const REGION_BLOCKS: i32 = 128;

/// Largest region index accepted on read or write. A region index spans
/// `REGION_BLOCKS` blocks, so this bounds the world to the ±30,000,000 block
/// limit Minecraft uses.
pub const REGION_MAX_INDEX: i32 = 30_000_000 / REGION_BLOCKS;

/// A region index on the world grid, never an exact block position.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Region {
    /// East-west region index.
    pub x: i32,
    /// North-south region index.
    pub z: i32,
}

impl Region {
    /// The region containing a block column. Uses Euclidean division so
    /// negative coordinates land in the region below zero, not toward it.
    pub fn containing(block_x: i32, block_z: i32) -> Self {
        Self {
            x: block_x.div_euclid(REGION_BLOCKS),
            z: block_z.div_euclid(REGION_BLOCKS),
        }
    }

    /// Rejects indices outside the world's range.
    pub fn validate(&self) -> Result<(), String> {
        let bound = REGION_MAX_INDEX;
        if !(-bound..=bound).contains(&self.x) || !(-bound..=bound).contains(&self.z) {
            return Err("region is outside the world".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn negative_coordinates_fall_in_the_region_below_zero() {
        assert_eq!(Region::containing(0, 0), Region { x: 0, z: 0 });
        assert_eq!(Region::containing(127, 127), Region { x: 0, z: 0 });
        assert_eq!(Region::containing(128, 128), Region { x: 1, z: 1 });
        assert_eq!(Region::containing(-1, -1), Region { x: -1, z: -1 });
        assert_eq!(Region::containing(-128, -129), Region { x: -1, z: -2 });
    }

    #[test]
    fn regions_outside_the_world_are_rejected() {
        assert!(Region { x: 0, z: 0 }.validate().is_ok());
        assert!(
            Region {
                x: REGION_MAX_INDEX,
                z: -REGION_MAX_INDEX
            }
            .validate()
            .is_ok()
        );
        assert!(
            Region {
                x: REGION_MAX_INDEX + 1,
                z: 0
            }
            .validate()
            .is_err()
        );
        assert!(Region { x: 0, z: i32::MIN }.validate().is_err());
    }
}
