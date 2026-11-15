//! Pass 8: water-level source for the sunk / waterlogged tool.
//!
//! ea_ruin stays free of a hard dependency on `ea_water` (engine/water pulls bevy + rapier 0.37;
//! the ruin core is bevy-free on rapier 0.36). Instead the tool reads any `WaterLevel`:
//! * `ea_water::WaterSim` (feature `water`) - the live sim's settled surface (`surface_at`),
//! * an `f32` - a flat authored level,
//! * `NoWater` - nothing; `sunk` then falls back to the caller's level or the terrain height.
//!
//! The level is resolved ONCE when the op is built and baked into `RuinKind::Sunk { level }`, so the op
//! stays deterministic / replayable even if the water later moves. After applying, the editor should
//! call `WaterSim::terrain_changed(world, min, max)` over the touched chunks so water flows into the
//! space the sunk structure vacated.
use crate::{RuinKind, RuinOp};
use bevy_math::Vec3;
use ea_voxel::World;

pub trait WaterLevel { fn level_at(&self, p: Vec3) -> Option<f32>; }
pub struct NoWater;
impl WaterLevel for NoWater { fn level_at(&self, _: Vec3) -> Option<f32> { None } }
impl WaterLevel for f32 { fn level_at(&self, _: Vec3) -> Option<f32> { Some(*self) } }
impl<T: WaterLevel> WaterLevel for Option<T> { fn level_at(&self, p: Vec3) -> Option<f32> { self.as_ref().and_then(|w| w.level_at(p)) } }
#[cfg(feature = "water")]
impl WaterLevel for ea_water::WaterSim { fn level_at(&self, p: Vec3) -> Option<f32> { self.surface_at(p) } }

/// Where the level came from (reported by the editor UI).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LevelSource { Water, Fallback, Terrain }

/// Waterline around a footprint: max of the water surface sampled at the centre and 8 ring points
/// (a sim cell can be dry right under a post), else `fallback`, else terrain height + 0.3 m.
pub fn resolve_level(w: &World, water: &impl WaterLevel, at: Vec3, radius: f32, fallback: Option<f32>) -> (f32, LevelSource) {
    let probe = at + Vec3::Y * 2.0;
    let mut best: Option<f32> = water.level_at(probe);
    for k in 0..8 { let a = k as f32 * std::f32::consts::FRAC_PI_4; let q = probe + Vec3::new(a.cos(), 0.0, a.sin()) * radius * 0.6;
        if let Some(l) = water.level_at(q) { best = Some(best.map_or(l, |b: f32| b.max(l))); } }
    if let Some(l) = best { return (l, LevelSource::Water); }
    if let Some(l) = fallback { return (l, LevelSource::Fallback); }
    ((w.height)(at.x, at.z) + 0.3, LevelSource::Terrain)
}

/// Build a `Sunk` op: the structure under `at` sinks `depth` m (listing by `tilt`) and is soaked below the
/// waterline read from `water` (see `resolve_level`).
pub fn sunk(w: &World, water: &impl WaterLevel, at: Vec3, radius: f32, depth: f32, tilt: [f32; 2], fallback: Option<f32>, seed: u32) -> (RuinOp, LevelSource) {
    let (level, src) = resolve_level(w, water, at, radius, fallback);
    // sinking lowers the structure but not the water: the waterline climbs the walls by `depth`
    (RuinOp { kind: RuinKind::Sunk { level, depth, tilt }, at: at.to_array(), radius, strength: 1.0, seed }, src)
}
