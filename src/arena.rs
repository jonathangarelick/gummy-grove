//! What stands in the streets, different in every mission: cars, stalls, crates, barricades and statues of the King.
use crate::mesh::Kit;
use crate::tex::Atlas;
use crate::world::World;

/// `w` already holds the town and everything else that never changes; add solids, lamps and statues to it, and shapes to `k` and `dk`.
pub fn build(_w: &mut World, _at: &Atlas, _seed: u32, _layout: &[(&str, u32)], _k: &mut Kit, _dk: &mut Kit) {}
