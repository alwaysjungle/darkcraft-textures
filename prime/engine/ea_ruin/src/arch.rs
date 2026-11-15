//! Ruin presets on arch pieces (pass 5). `assets/arch/blueprints/<id>.json` (ea_arch `Blueprint`)
//! is the voxel recipe of each FromSoft-style GLB piece; stamping it into the shared `World` turns the
//! piece into build voxels that every ruin tool / preset / area brush can damage. (The GLB itself is
//! an immutable mesh; the editor swaps it for the voxelised piece when the user ruins it.)
//! Parsed here with serde_json so ea_ruin needn't depend on ea_arch / bevy.
use bevy_math::Vec3;
use ea_voxel::{Op, World, VOX};

/// Load a blueprint's ops (piece-local: front +Z, origin = floor centre).
pub fn blueprint(asset_root: &str, id: &str) -> Result<Vec<Op>, String> {
    #[derive(serde::Deserialize)] struct Bp { ops: Vec<Op> }
    let p = format!("{asset_root}/arch/blueprints/{id}.json");
    let t = std::fs::read_to_string(&p).map_err(|e| format!("{p}: {e}"))?;
    serde_json::from_str::<Bp>(&t).map(|b| b.ops).map_err(|e| format!("{p}: {e}"))
}
/// Place ops at `t` rotated `deg` about Y (same convention as `Shape::placed`).
pub fn placed(ops: &[Op], t: Vec3, deg: f32) -> Vec<Op> { ops.iter().map(|o| Op { shape: o.shape.placed(t, deg), ..o.clone() }).collect() }
/// World-space bounds of a set of ops (Add ops only).
pub fn bounds(ops: &[Op]) -> (Vec3, Vec3) {
    ops.iter().filter(|o| matches!(o.kind, ea_voxel::OpKind::Add)).fold((Vec3::MAX, Vec3::MIN), |(a, b), o| { let (l, h) = o.shape.aabb(); (a.min(l), b.max(h)) })
}
/// Stamp a placed piece; returns its bounds (the preset / area-brush target box).
/// Stamp a placed piece; returns its *voxel-exact* build bounds (the preset / area-brush target box).
/// (`Shape::aabb` is very conservative for rotated boxes — the cathedral wall came out 22 x 15 x 14.5 m instead
/// of ~17 x 15 x 4 m — which made the area brush tile 9 cells over empty air and settle a 12 m sphere.)
pub fn stamp(w: &mut World, ops: &[Op]) -> (Vec3, Vec3) {
    for o in ops { w.apply(o); }
    let (lo, hi) = bounds(ops); let (a, b) = ((lo / VOX).floor().as_ivec3(), (hi / VOX).ceil().as_ivec3());
    let (mut l, mut h) = (Vec3::MAX, Vec3::MIN);
    for k in a.z..=b.z { for j in a.y..=b.y { for i in a.x..=b.x { let iv = bevy_math::IVec3::new(i, j, k); let (d, _, bl) = w.get(iv); if bl && d < 0.0 { let p = iv.as_vec3() * VOX; l = l.min(p); h = h.max(p); } } } }
    if l.x > h.x { (lo, hi) } else { (l - Vec3::splat(VOX * 0.5), h + Vec3::splat(VOX * 0.5)) }
}
/// Convenience: load + place + stamp one arch piece by id.
pub fn stamp_piece(w: &mut World, asset_root: &str, id: &str, t: Vec3, deg: f32) -> Result<(Vec3, Vec3), String> {
    let ops = placed(&blueprint(asset_root, id)?, t, deg); Ok(stamp(w, &ops))
}
