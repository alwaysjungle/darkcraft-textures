//! "Ruin area" brush (pass 5): apply a preset across a selected region. The region is split into
//! ~`cell` m columns; each column holding build voxels gets the preset over its own structure bounds
//! with a per-cell seed and an `amount` that falls off toward the region edge (soft selection), so a
//! whole courtyard / cathedral front ruins in one click and still blends at the selection border.
//! Every resulting op is a normal undo step (`RuinStack::apply_all`); one Settle runs at the end.
use crate::{presets::{self, Preset}, RuinKind, RuinOp};
use bevy_math::{IVec3, Vec3};
use ea_voxel::{World, VOX};

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct AreaBrush { pub lo: Vec3, pub hi: Vec3, pub preset: Preset, pub seed: u32, pub amount: f32,
    /// 0 = hard edge, 1 = amount fades to 0 at the region border.
    pub falloff: f32, pub cell: f32,
    /// Preserve-thickness guard (m kept behind carves); None = unguarded.
    pub preserve: Option<f32> }
impl AreaBrush { pub fn new(lo: Vec3, hi: Vec3, preset: Preset, seed: u32) -> Self { AreaBrush { lo, hi, preset, seed, amount: 1.0, falloff: 0.5, cell: 8.0, preserve: Some(presets::PRESERVE_DEFAULT) } } }

/// Expand the brush into ops.
pub fn expand(w: &World, b: &AreaBrush) -> Vec<RuinOp> {
    let (lo, hi) = (b.lo.min(b.hi), b.lo.max(b.hi)); let ext = hi - lo;
    let nx = (ext.x / b.cell).ceil().max(1.0) as i32; let nz = (ext.z / b.cell).ceil().max(1.0) as i32;
    let (cx, cz) = (ext.x / nx as f32, ext.z / nz as f32);
    let mut ops = vec![]; let ctr = (lo + hi) * 0.5;
    for iz in 0..nz { for ix in 0..nx {
        let clo = Vec3::new(lo.x + ix as f32 * cx, lo.y, lo.z + iz as f32 * cz); let chi = Vec3::new(clo.x + cx, hi.y, clo.z + cz);
        // structure bounds inside the cell (build voxels only)
        let (a, z) = ((clo / VOX).floor().as_ivec3(), (chi / VOX).ceil().as_ivec3());
        let (mut slo, mut shi, mut n) = (Vec3::MAX, Vec3::MIN, 0);
        for k in a.z..z.z { for j in a.y..z.y { for i in a.x..z.x { let iv = IVec3::new(i, j, k); let (d, _, bl) = w.get(iv); if bl && d < 0.0 { let p = iv.as_vec3() * VOX; slo = slo.min(p); shi = shi.max(p); n += 1; } } } }
        if n < 20 { continue; }
        let m = (clo + chi) * 0.5 - ctr; let e = Vec3::new(m.x / (ext.x * 0.5).max(1e-3), 0.0, m.z / (ext.z * 0.5).max(1e-3)).abs().max_element();
        let amt = b.amount * (1.0 - b.falloff * e.clamp(0.0, 1.0) * 0.85);
        let seed = b.seed ^ ((ix as u32).wrapping_mul(73856093)) ^ ((iz as u32).wrapping_mul(19349663));
        let raw = presets::expand_raw(w, b.preset, slo, shi + Vec3::splat(VOX), seed, amt);
        let cellops = match b.preserve { Some(k) => presets::guard(w, raw, k), None => raw };
        ops.extend(cellops.into_iter().filter(|o| !matches!(o.kind, RuinKind::Settle)));
    } }
    // settle only what the brush can have cut loose: horizontal half-extent + 1 m (was 0.6 x the 3D diagonal,
    // a sphere ~2.5x the volume -> Settle's connectivity flood-fill dominated the brush cost)
    ops.push(RuinOp { kind: RuinKind::Settle, at: ctr.to_array(), radius: ext.x.max(ext.z) * 0.5 + 1.0, strength: 1.0, seed: b.seed });
    ops
}
