//! Surface stain layers (pass 5): blood, water damage / flood lines, frost, rot.
//! Like moss/soot they are per-surface-voxel 0..1 overlay weights (`RuinStack::stain_at`), never
//! voxel edits, so they undo exactly and the renderer shades them as shells / shader masks.
use crate::{fbm, pos, to_surface, Decal, DecalKind, RuinOp};
use bevy_math::{IVec3, Vec3};
use ea_voxel::{World, VOX};
use std::collections::HashMap;

/// Stain layer index into `Ctx::stains`.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Layer { Blood = 0, Water = 1, Frost = 2, Rot = 3, /** pass 8: green slime / algae on swamp wood and at waterlines */ Algae = 4 }
impl Layer { pub const ALL: [Layer; 5] = [Layer::Blood, Layer::Water, Layer::Frost, Layer::Rot, Layer::Algae]; }
/// Number of stain layers (size of `Ctx::stains`).
pub const N_LAYERS: usize = 5;
pub type Diff = Vec<(IVec3, f32, f32)>;

fn vx(p: Vec3) -> IVec3 { (p / VOX).round().as_ivec3() }
fn rnd(s: &mut u32) -> f32 { *s ^= *s << 13; *s ^= *s >> 17; *s ^= *s << 5; (*s & 0xffffff) as f32 / 16777215.0 }

/// Surface voxels in a box around c (|d| < 1.2 voxel), with a value fn; keeps max(old, new).
fn paint(w: &World, lo: Vec3, hi: Vec3, cur: &HashMap<IVec3, f32>, mut f: impl FnMut(IVec3, Vec3) -> f32) -> Diff {
    let (a, b) = (vx(lo), vx(hi)); let mut out = vec![];
    for z in a.z..=b.z { for y in a.y..=b.y { for x in a.x..=b.x {
        let iv = IVec3::new(x, y, z); if w.get(iv).0.abs() > VOX * 1.2 { continue; }
        let v = f(iv, pos(iv)).clamp(0.0, 1.0); let o = *cur.get(&iv).unwrap_or(&0.0);
        if v > o + 1e-3 { out.push((iv, o, v)); }
    } } }
    out
}

/// Blood: spray from `at` along `dir` (splatter thins with distance, droplets at the fringe),
/// pools on floors, and runs down walls as drip decals.
pub fn blood(w: &World, op: &RuinOp, dir: Vec3, cur: &HashMap<IVec3, f32>, decals: &mut Vec<Decal>) -> Diff {
    let c = Vec3::from(op.at); let r = op.radius; let dir = dir.normalize_or(Vec3::NEG_Y);
    let out = paint(w, c - Vec3::splat(r), c + Vec3::splat(r), cur, |iv, p| {
        let q = p - c; let e = q.length() / r; if e > 1.0 { return 0.0; }
        let along = q.normalize_or_zero().dot(dir).max(0.0);
        let n = w.normal(p);
        let pool = (((n.y - 0.55) * 2.2).clamp(0.0, 1.0) * (1.0 - e * 1.3)).max(0.0) * 1.4; // only true floors collect (pass 8: no pool smear up wall bases)
        let spray = (1.0 - e * 0.7) * (0.5 + 0.9 * along);
        let drops = if fbm(p * 7.0, op.seed ^ 0xb1) > 0.45 - 0.3 * (1.0 - e) { 0.9 } else { 0.0 };
        let blob = fbm(p * 2.3, op.seed ^ 0xb2) * 0.6;
        let _ = iv;
        (spray.max(pool) + blob - 0.15).max(drops * (1.0 - e)) * op.strength
    });
    // drips down vertical faces from the wettest wall voxels
    // pass 8: drips start >= 0.9 m above the floor below and stop 0.35 m short of it (no smears at wall bases)
    let floor_gap = |p: Vec3, n: Vec3| w.raycast(p + n * 0.15, -Vec3::Y, 4.0).map_or(4.0, |(h, _)| p.y - h.y);
    let mut s = op.seed | 1; let walls: Vec<Vec3> = out.iter().filter(|x| x.2 > 0.45).map(|x| to_surface(w, pos(x.0))).filter(|p| { let n = w.normal(*p); n.y.abs() < 0.4 && floor_gap(*p, n) > 0.9 }).collect();
    for _ in 0..(2.0 + 5.0 * op.strength) as usize { if walls.is_empty() { break; }
        let mut p = walls[(rnd(&mut s) * walls.len() as f32) as usize % walls.len()]; let n = w.normal(p);
        let mut pts = vec![p.to_array()]; let len = 0.4 + rnd(&mut s) * 1.8;
        let mut l = 0.0; while l < len { let q = to_surface(w, p + Vec3::new((rnd(&mut s) - 0.5) * 0.04, -0.12, (rnd(&mut s) - 0.5) * 0.04)); if w.normal(q).y > 0.6 || (q - p).length() < 0.02 || floor_gap(q, n) < 0.35 { break; } p = q; l += 0.12; pts.push(p.to_array()); }
        if pts.len() > 2 { decals.push(Decal { kind: DecalKind::BloodDrip, pts, normal: n.to_array(), width: 0.03 + rnd(&mut s) * 0.07 }); }
    }
    out
}

/// Water damage: everything below `level` (within radius, horizontally) is stained; crisp tide
/// lines (value 1.0) at the high-water mark and at two receding levels; capillary wicking above.
/// Renderer maps value -> wet darkening (R) and tide lines (>0.92) -> salt/mineral (B).
/// Tide-line heights of a Flood op (top = the waterline). Shared with the renderer's sub-voxel tide strips.
pub fn tide_lines(op: &RuinOp, level: f32) -> [f32; 3] { [level, level - 0.6 - 0.3 * (op.seed % 3) as f32 * 0.3, level - 1.4] }
/// Horizontal wobble of the tide lines at `p`.
pub fn tide_wob(p: Vec3, seed: u32) -> f32 { fbm(Vec3::new(p.x, 0.0, p.z) * 0.8, seed) * 0.12 }
pub fn flood(w: &World, op: &RuinOp, level: f32, cur: &HashMap<IVec3, f32>) -> Diff {
    let c = Vec3::from(op.at); let r = op.radius;
    let lines = tide_lines(op, level);
    paint(w, Vec3::new(c.x - r, level - 30.0, c.z - r), Vec3::new(c.x + r, level + 1.5, c.z + r), cur, |_, p| {
        if Vec3::new(p.x - c.x, 0.0, p.z - c.z).length() > r { return 0.0; }
        let wob = tide_wob(p, op.seed);
        for l in lines { if (p.y - (l + wob)).abs() < 0.13 { return 1.0; } }
        let wick = 0.35 + 0.25 * fbm(p * Vec3::new(1.5, 0.4, 1.5), op.seed ^ 3);
        if p.y < level + wob { 0.55 + 0.25 * (1.0 - ((level - p.y) / 6.0).clamp(0.0, 1.0)) + 0.1 * fbm(p * 2.0, op.seed ^ 5) }
        else { (1.0 - (p.y - level - wob) / wick).max(0.0) * 0.5 }
    }).into_iter().map(|(i, o, v)| (i, o, v * op.strength.max(0.999))).collect()
}

/// Frost: rime on up-facing and windward (-dir of op.at bias) surfaces, crystalline noise edge.
pub fn frost(w: &World, op: &RuinOp, cur: &HashMap<IVec3, f32>) -> Diff {
    let c = Vec3::from(op.at); let r = op.radius;
    let wind = Vec3::new((op.seed % 7) as f32 - 3.0, 0.0, 3.0).normalize();
    paint(w, c - Vec3::splat(r), c + Vec3::splat(r), cur, |_, p| {
        let e = p.distance(c) / r; if e > 1.0 { return 0.0; }
        let n = w.normal(p);
        let face = n.y.max(0.0) * 1.1 + n.dot(wind).max(0.0) * 0.6 + 0.15;
        let crys = fbm(p * 3.7, op.seed ^ 0xf1) * 0.5 + fbm(p * 9.0, op.seed ^ 0xf2) * 0.25;
        ((face + crys) * (1.0 - e * e) * 1.3 - 0.2) * op.strength
    })
}

/// Rot (Caelid scarlet rot / Haligtree): spreads like moss from damage and low ground, but also
/// pools in cavities; returns the moss-style creep from `crate::moss` plus a cavity bloom.
pub fn rot(w: &World, op: &RuinOp, creep: Diff, cur: &HashMap<IVec3, f32>) -> Diff {
    let c = Vec3::from(op.at); let r = op.radius;
    let mut m: HashMap<IVec3, (f32, f32)> = creep.into_iter().map(|(i, o, v)| (i, (o, v))).collect();
    for (iv, o, v) in paint(w, c - Vec3::splat(r), c + Vec3::splat(r), cur, |_, p| {
        let e = p.distance(c) / r; if e > 1.0 { return 0.0; }
        let low = (1.0 - (p.y - c.y + r * 0.5) / (r * 1.2)).clamp(0.0, 1.0);
        let bloom = fbm(p * 1.4, op.seed ^ 0x5c) * 0.9 + fbm(p * 4.0, op.seed ^ 0x5d) * 0.3;
        (low * 0.8 + bloom - 0.25) * (1.0 - e) * 1.5 * op.strength
    }) { let e = m.entry(iv).or_insert((o, 0.0)); e.1 = e.1.max(v); }
    let mut v: Diff = m.into_iter().map(|(i, (o, n))| (i, o, n)).filter(|x| x.2 > x.1 + 1e-3).collect();
    v.sort_by_key(|x| (x.0.x, x.0.y, x.0.z)); v
}

/// Algae / green slime (pass 8, swamp wood): a dense band just above `level` (the waterline: splash
/// zone), thinning upward, plus patchy growth on damp up-facing and sheltered low surfaces.
/// `level = None` -> no band, just damp-low growth from the brush centre down.
pub fn algae(w: &World, op: &RuinOp, level: Option<f32>, cur: &HashMap<IVec3, f32>) -> Diff {
    let c = Vec3::from(op.at); let r = op.radius;
    paint(w, c - Vec3::splat(r), c + Vec3::splat(r), cur, |_, p| {
        let q = p - c; let e = Vec3::new(q.x, 0.0, q.z).length() / r; if e > 1.0 || q.y.abs() > r { return 0.0; }
        let n = w.normal(p); let patch = fbm(p * 1.1, op.seed ^ 0xa1) * 0.7 + fbm(p * 3.7, op.seed ^ 0xa2) * 0.35;
        let band = level.map_or(0.0, |l| { let h = p.y - l; if h < -0.25 { 0.35 } else { (1.0 - h / 1.4).clamp(0.0, 1.0) * 1.2 } });
        let damp = (1.0 - (p.y - (c.y - r * 0.5)) / (r * 0.9)).clamp(0.0, 1.0) * (0.4 + 0.6 * n.y.max(0.0));
        (band.max(damp * 0.8) + patch - 0.2) * (1.0 - e * e) * op.strength
    })
}

/// Waterlogging (pass 8): soak below `level` (kept < 0.9 so it reads as dark wet wood, not as a tide-line
/// salt band), with capillary wicking up to ~0.7 m above it.
pub fn waterlog(w: &World, op: &RuinOp, level: f32, cur: &HashMap<IVec3, f32>) -> Diff {
    let c = Vec3::from(op.at); let r = op.radius;
    paint(w, Vec3::new(c.x - r, level - r * 1.5, c.z - r), Vec3::new(c.x + r, level + 1.0, c.z + r), cur, |_, p| {
        let e = Vec3::new(p.x - c.x, 0.0, p.z - c.z).length() / r; if e > 1.0 { return 0.0; }
        let h = p.y - level - 0.25 * fbm(p * 0.8, op.seed ^ 0xc3);
        let v = if h < 0.0 { 0.88 } else { 0.88 * (1.0 - h / 1.1).max(0.0) };
        v.min(0.88) * (1.0 - e.powi(4)) * op.strength
    })
}
