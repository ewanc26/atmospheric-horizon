//! Coarse regions for deeds. Deeds reuse the waymark region type so both
//! record kinds share one 128-block tile grid and one world-bounds check.
//! A deed never stores an exact block position.

pub use crate::waymark::coarse::{REGION_BLOCKS, REGION_MAX_INDEX, Region};
