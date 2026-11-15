//! One-click ruin presets. A preset is just a seeded recipe that expands to ordinary `RuinOp`s aimed
//! at surface points of a target box. Each op becomes its own undo step, so after the click the
//! artist can undo single ops, change one op's params and re-apply, or re-roll the seed.
use crate::{RuinKind, RuinOp};
use bevy_math::Vec3;
use ea_voxel::World;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset { Weathered, BattleDamaged, AbandonedCenturies, Burned, Bloodied, Flooded, Frozen, ScarletRot,
    /// pass 8: swamp wood (sig_swamp_wood__*, hamlet stilt pieces)
    SwampRotting, SwampSagging, SwampAlgae, SwampWaterlogged, SwampCollapsedStilts }
impl Preset {
    pub const ALL: [Preset; 8] = [Preset::Weathered, Preset::BattleDamaged, Preset::AbandonedCenturies, Preset::Burned, Preset::Bloodied, Preset::Flooded, Preset::Frozen, Preset::ScarletRot];
    /// Swamp-wood presets (kept out of `ALL` so the editor's existing `ALL[i % 8]` indexing is unchanged; see `EVERY`).
    pub const SWAMP: [Preset; 5] = [Preset::SwampRotting, Preset::SwampSagging, Preset::SwampAlgae, Preset::SwampWaterlogged, Preset::SwampCollapsedStilts];
    pub const EVERY: [Preset; 13] = [Preset::Weathered, Preset::BattleDamaged, Preset::AbandonedCenturies, Preset::Burned, Preset::Bloodied, Preset::Flooded, Preset::Frozen, Preset::ScarletRot,
        Preset::SwampRotting, Preset::SwampSagging, Preset::SwampAlgae, Preset::SwampWaterlogged, Preset::SwampCollapsedStilts];
    pub fn label(self) -> &'static str { match self { Preset::SwampRotting => "swamp: rotting", Preset::SwampSagging => "swamp: sagging", Preset::SwampAlgae => "swamp: algae", Preset::SwampWaterlogged => "swamp: waterlogged planks", Preset::SwampCollapsedStilts => "swamp: collapsed stilts", Preset::Weathered => "weathered", Preset::BattleDamaged => "battle-damaged", Preset::AbandonedCenturies => "abandoned centuries", Preset::Burned => "burned", Preset::Bloodied => "bloodied (hunt night)", Preset::Flooded => "flooded", Preset::Frozen => "frozen", Preset::ScarletRot => "scarlet rot" } }
}

struct R(u32);
impl R { fn f(&mut self) -> f32 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 17; self.0 ^= self.0 << 5; (self.0 & 0xffffff) as f32 / 16777215.0 } fn r(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.f() } fn s(&mut self) -> u32 { self.f(); self.0 } }

/// Random surface point on the target: `top` casts down from above, otherwise from a random side.
fn hit(w: &World, lo: Vec3, hi: Vec3, r: &mut R, top: bool) -> Option<(Vec3, Vec3)> {
    for _ in 0..12 {
        let p = Vec3::new(r.r(lo.x, hi.x), r.r(lo.y, hi.y), r.r(lo.z, hi.z));
        let (o, d) = if top { (Vec3::new(p.x, hi.y + 2.0, p.z), -Vec3::Y) } else {
            let a = r.r(0.0, std::f32::consts::TAU); let d = Vec3::new(a.cos(), 0.0, a.sin());
            (p + d * ((hi - lo).length() + 2.0), -d) };
        if let Some((h, n)) = w.raycast(o, d, 60.0) { if h.cmpge(lo - 0.6).all() && h.cmple(hi + 0.6).all() { return Some((h, n)); } }
    }
    None
}

/// Corner cut: top of the structure near one end, plane tilted so the corner above it is severed.
fn corner(w: &World, lo: Vec3, hi: Vec3, r: &mut R, collapse: bool) -> Option<RuinOp> {
    let sgn = if r.f() < 0.5 { -1.0 } else { 1.0 };
    for k in 0..8 {
        let x = if sgn > 0.0 { hi.x - 1.2 - k as f32 * 0.6 } else { lo.x + 1.2 + k as f32 * 0.6 };
        let z = (lo.z + hi.z) * 0.5;
        if let Some((h, _)) = w.raycast(Vec3::new(x, hi.y + 2.0, z), -Vec3::Y, 60.0) {
            if h.y < lo.y + 2.0 { continue; }
            let normal = Vec3::new(sgn, 1.0, r.r(-0.15, 0.15)).normalize().to_array();
            let at = (h - Vec3::Y * 1.1).to_array();
            let kind = if collapse { RuinKind::Collapse { normal } } else { RuinKind::Break { normal, simulate: true } };
            return Some(RuinOp { kind, at, radius: 1.8, strength: 0.5, seed: r.s() });
        }
    }
    None
}

/// Expand a preset over the box [lo, hi] (the structure to ruin). `amount` 0..1 scales op count/strength.
/// Default "preserve thickness" guard (m of solid kept behind any carve).
pub const PRESERVE_DEFAULT: f32 = 0.35;
/// Preset ops with the preserve-thickness guard (default). Use `expand_raw` for the unguarded set.
pub fn expand(w: &World, p: Preset, lo: Vec3, hi: Vec3, seed: u32, amount: f32) -> Vec<RuinOp> { guard(w, expand_raw(w, p, lo, hi, seed, amount), PRESERVE_DEFAULT) }
/// Like `expand`, but Waterlogged / Algae / CollapsedStilts take their waterline from `water`
/// (an ea_water sim, a flat level, or `water::NoWater` -> bounds-derived default).
pub fn expand_with_water(w: &World, p: Preset, lo: Vec3, hi: Vec3, seed: u32, amount: f32, water: &impl crate::water::WaterLevel) -> Vec<RuinOp> {
    let c = (lo + hi) * 0.5; let lvl = crate::water::resolve_level(w, water, Vec3::new(c.x, lo.y, c.z), (hi - lo).max_element() * 0.5, None);
    let mut ops = expand(w, p, lo, hi, seed, amount);
    if lvl.1 == crate::water::LevelSource::Water { for o in &mut ops { match &mut o.kind {
        RuinKind::Sunk { level, .. } => *level = lvl.0, RuinKind::Algae { level: Some(l) } => *l = lvl.0, _ => {} } } }
    ops
}
/// Default swamp waterline from the bounds alone (so area-brush cells share one level).
pub fn swamp_level(lo: Vec3, hi: Vec3) -> f32 { lo.y + (hi.y - lo.y) * 0.24 }
/// Thin vertical build posts (stilts) inside the box: (base point, thickness), lowest-first sampled on a 0.5 m grid.
pub fn stilts(w: &World, lo: Vec3, hi: Vec3) -> Vec<(Vec3, f32)> {
    // swamp posts are often thinner than a 0.5 m voxel, so test the interpolated field (not voxel signs):
    // inside-or-touching here, clear air 0.9 m out on all four sides, and build-flagged nearby
    let mut v: Vec<(Vec3, f32)> = vec![]; let y = lo.y + 0.75;
    let mut x = lo.x; while x <= hi.x { let mut z = lo.z; while z <= hi.z {
        let p = Vec3::new(x, y, z);
        if w.sample(p) < 0.12 && [Vec3::X, -Vec3::X, Vec3::Z, -Vec3::Z].iter().all(|d| w.sample(p + *d * 0.9) > 0.1)
            && (0..8).any(|k| w.get(crate::vox(p) + bevy_math::IVec3::new(k & 1, 0, (k >> 1) & 1) - bevy_math::IVec3::new(0, 0, 0)).2)
            && !v.iter().any(|(q, _)| q.distance(p) < 1.2) { v.push((p, thickness(w, p))); }
        z += 0.25; } x += 0.25; }
    v
}

/// Local solid span through `p`: min over the X and Z axes of the solid run containing p (≈ wall thickness).
pub fn thickness(w: &World, p: Vec3) -> f32 {
    let run = |d: Vec3| { let mut t = 0.0; while t < 6.0 && w.sample(p + d * t) < 0.0 { t += 0.08; } t };
    (run(Vec3::X) + run(-Vec3::X)).min(run(Vec3::Z) + run(-Vec3::Z))
}
/// Preserve-thickness guard: shrink / weaken / drop carving ops (chip, crumble, erode, crack) so at least
/// `keep` m of solid stays behind them -> presets never hollow or punch through thin walls, tracery, mullions.
/// Break / Collapse are deliberate structural events and pass through unchanged.
pub fn guard(w: &World, ops: Vec<RuinOp>, keep: f32) -> Vec<RuinOp> {
    ops.into_iter().filter_map(|mut o| {
        let carve = matches!(o.kind, RuinKind::Chip | RuinKind::Crumble | RuinKind::Erode | RuinKind::Crack { .. });
        if !carve { return Some(o); }
        let t = thickness(w, Vec3::from(o.at)); if t <= 0.0 { return Some(o); }
        let allow = (t - keep).max(0.0);
        match &mut o.kind {
            RuinKind::Crack { depth, .. } => { *depth = depth.min(allow * 0.5); if *depth < 0.04 { return None; } }
            RuinKind::Erode => { if allow < 0.5 { o.strength *= (allow / 0.5).max(0.25); } o.radius = o.radius.min(allow.max(0.3) * 2.5); }
            _ => { if allow < 0.15 { return None; } o.radius = o.radius.min((allow * 0.9).max(0.3)); if allow < 0.6 { o.strength *= 0.6; } }
        }
        Some(o)
    }).collect()
}

pub fn expand_raw(w: &World, p: Preset, lo: Vec3, hi: Vec3, seed: u32, amount: f32) -> Vec<RuinOp> {
    let mut r = R(seed.wrapping_mul(747796405) | 1); let a = amount.clamp(0.05, 1.0);
    let size = (hi - lo).max_element(); let n = |k: f32| ((k * a * (size / 8.0).max(0.5)).round() as usize).max(1);
    let mut ops = vec![];
    let push = |ops: &mut Vec<RuinOp>, r: &mut R, kind: RuinKind, top: bool, rad: (f32, f32), st: f32| {
        if let Some((h, nrm)) = hit(w, lo, hi, r, top) {
            let kind = match kind { RuinKind::Break { simulate, .. } => RuinKind::Break { normal: (nrm * 0.6 + Vec3::Y + Vec3::new(r.r(-0.4, 0.4), 0.0, r.r(-0.4, 0.4))).normalize().to_array(), simulate },
                RuinKind::Collapse { .. } => RuinKind::Collapse { normal: (nrm + Vec3::Y * 0.8).normalize().to_array() },
                RuinKind::Crack { depth, .. } => RuinKind::Crack { dir: [r.r(-0.5, 0.5), 1.0, r.r(-0.5, 0.5)], depth }, k => k };
            ops.push(RuinOp { kind, at: (h - nrm * 0.1).to_array(), radius: r.r(rad.0, rad.1), strength: (st * (0.7 + 0.3 * a)).min(1.0), seed: r.s() });
        }
    };
    let c = (lo + hi) * 0.5; let wide = RuinOp { kind: RuinKind::Moss { steps: 0 }, at: c.to_array(), radius: size * 0.75, strength: 1.0, seed: 0 };
    match p {
        Preset::Weathered => {
            for _ in 0..n(5.0) { push(&mut ops, &mut r, RuinKind::Erode, true, (1.4, 2.4), 0.7); }
            for _ in 0..n(3.0) { push(&mut ops, &mut r, RuinKind::Erode, false, (1.2, 2.0), 0.6); }
            for _ in 0..n(3.0) { push(&mut ops, &mut r, RuinKind::Chip, false, (0.8, 1.3), 0.5); }
            ops.push(RuinOp { kind: RuinKind::Moss { steps: 12 }, strength: 0.6, seed: r.s(), ..wide });
        }
        Preset::BattleDamaged => {
            for _ in 0..n(4.0) { push(&mut ops, &mut r, RuinKind::Chip, false, (0.8, 1.4), 1.0); }
            for _ in 0..n(3.0) { push(&mut ops, &mut r, RuinKind::Crack { dir: [0.0; 3], depth: 0.45 }, false, (1.2, 1.8), 0.9); }
            for _ in 0..n(2.0) { push(&mut ops, &mut r, RuinKind::Crumble, true, (1.0, 1.6), 0.9); }
            if let Some(o) = corner(w, lo, hi, &mut r, false) { ops.insert(0, o); }
            for _ in 0..n(2.0) { push(&mut ops, &mut r, RuinKind::Scorch, false, (1.2, 2.0), 0.6); }
        }
        Preset::AbandonedCenturies => {
            for _ in 0..n(6.0) { push(&mut ops, &mut r, RuinKind::Erode, true, (1.6, 2.6), 1.0); }
            for _ in 0..n(3.0) { push(&mut ops, &mut r, RuinKind::Crumble, true, (1.2, 1.8), 0.9); }
            if let Some(o) = corner(w, lo, hi, &mut r, true) { ops.insert(0, o); }
            for _ in 0..n(3.0) { push(&mut ops, &mut r, RuinKind::Erode, false, (1.5, 2.4), 0.9); }
            ops.push(RuinOp { kind: RuinKind::Moss { steps: 30 }, strength: 1.0, seed: r.s(), ..wide.clone() });
            ops.push(RuinOp { kind: RuinKind::Moss { steps: 30 }, strength: 0.8, seed: r.s(), at: (c - Vec3::Y * size * 0.3).to_array(), ..wide });
        }
        Preset::Burned => {
            for _ in 0..n(3.0) { if let Some((h, _)) = hit(w, lo, hi, &mut r, false) {
                ops.push(RuinOp { kind: RuinKind::Scorch, at: Vec3::new(h.x, lo.y + r.r(0.3, 1.5), h.z).to_array(), radius: r.r(3.0, 4.5), strength: 1.0, seed: r.s() }); } }
            for _ in 0..n(2.0) { push(&mut ops, &mut r, RuinKind::Crack { dir: [0.0; 3], depth: 0.35 }, false, (1.2, 1.8), 0.8); }
            for _ in 0..n(2.0) { push(&mut ops, &mut r, RuinKind::Crumble, true, (1.0, 1.5), 0.8); }
            for _ in 0..n(3.0) { push(&mut ops, &mut r, RuinKind::Chip, false, (0.8, 1.2), 0.7); }
            ops.push(RuinOp { kind: RuinKind::Scorch, at: c.to_array(), radius: size * 0.8, strength: 0.6, seed: r.s() }); // light overall char
        }
        Preset::Bloodied => {
            // Yharnam after the hunt: chipped, cracked, sprays at body height, pools at the foot
            for _ in 0..n(3.0) { push(&mut ops, &mut r, RuinKind::Chip, false, (0.8, 1.3), 0.8); }
            for _ in 0..n(2.0) { push(&mut ops, &mut r, RuinKind::Crack { dir: [0.0; 3], depth: 0.35 }, false, (1.2, 1.8), 0.7); }
            for _ in 0..n(2.0) { push(&mut ops, &mut r, RuinKind::Erode, true, (1.2, 2.0), 0.6); }
            for _ in 0..n(5.0) { if let Some((h, nrm)) = hit(w, lo, hi, &mut r, false) {
                let at = Vec3::new(h.x, lo.y + r.r(0.6, 2.2), h.z) + nrm * 0.6;
                ops.push(RuinOp { kind: RuinKind::Blood { dir: (-nrm + Vec3::new(r.r(-0.4, 0.4), r.r(-0.5, 0.2), r.r(-0.4, 0.4))).normalize().to_array() }, at: at.to_array(), radius: r.r(1.4, 2.6), strength: r.r(0.7, 1.0), seed: r.s() }); } }
            for _ in 0..n(2.0) { if let Some((h, _)) = hit(w, lo, hi, &mut r, true) {
                ops.push(RuinOp { kind: RuinKind::Blood { dir: [0.0, -1.0, 0.0] }, at: Vec3::new(h.x, lo.y + 0.4, h.z + r.r(-1.0, 1.0)).to_array(), radius: r.r(1.6, 2.4), strength: 0.9, seed: r.s() }); } }
        }
        Preset::Flooded => {
            for _ in 0..n(5.0) { push(&mut ops, &mut r, RuinKind::Erode, false, (1.4, 2.4), 0.8); }
            for _ in 0..n(2.0) { push(&mut ops, &mut r, RuinKind::Crumble, true, (1.0, 1.5), 0.7); }
            // waterline from the bounds only (not the seed) so area-brush cells share one level -> continuous tide lines
            let level = lo.y + (hi.y - lo.y) * 0.3; let _ = r.r(0.0, 1.0);
            ops.push(RuinOp { kind: RuinKind::Flood { level }, at: c.to_array(), radius: size * 0.8, strength: 1.0, seed: r.s() });
            ops.push(RuinOp { kind: RuinKind::Moss { steps: 14 }, strength: 0.5, seed: r.s(), at: Vec3::new(c.x, lo.y, c.z).to_array(), ..wide });
        }
        Preset::Frozen => {
            for _ in 0..n(3.0) { push(&mut ops, &mut r, RuinKind::Crack { dir: [0.0; 3], depth: 0.3 }, false, (1.2, 2.0), 0.8); } // frost wedging
            for _ in 0..n(3.0) { push(&mut ops, &mut r, RuinKind::Erode, true, (1.4, 2.2), 0.7); }
            for _ in 0..n(2.0) { push(&mut ops, &mut r, RuinKind::Chip, false, (0.8, 1.2), 0.6); }
            ops.push(RuinOp { kind: RuinKind::Frost, at: (c + Vec3::Y * size * 0.2).to_array(), radius: size * 0.85, strength: 1.0, seed: r.s() });
        }
        Preset::ScarletRot => {
            for _ in 0..n(5.0) { push(&mut ops, &mut r, RuinKind::Erode, true, (1.4, 2.4), 0.9); }
            for _ in 0..n(3.0) { push(&mut ops, &mut r, RuinKind::Crumble, true, (1.0, 1.6), 0.8); }
            if let Some(o) = corner(w, lo, hi, &mut r, true) { ops.insert(0, o); }
            ops.push(RuinOp { kind: RuinKind::Rot { steps: 24 }, at: Vec3::new(c.x, lo.y + 0.5, c.z).to_array(), radius: size * 0.7, strength: 1.0, seed: r.s() });
        }
        // ---------- pass 8: swamp wood ----------
        Preset::SwampRotting => {
            // soft wood: rounded, pitted edges, punched-through plank holes, damp growth low down
            for _ in 0..n(6.0) { push(&mut ops, &mut r, RuinKind::Erode, true, (1.0, 1.8), 1.0); }
            for _ in 0..n(3.0) { push(&mut ops, &mut r, RuinKind::Erode, false, (0.9, 1.5), 0.9); }
            for _ in 0..n(3.0) { push(&mut ops, &mut r, RuinKind::Crumble, true, (0.6, 1.0), 0.8); }
            for _ in 0..n(2.0) { push(&mut ops, &mut r, RuinKind::Chip, false, (0.6, 1.0), 0.7); }
            ops.push(RuinOp { kind: RuinKind::Algae { level: None }, at: Vec3::new(c.x, lo.y + size * 0.15, c.z).to_array(), radius: size * 0.7, strength: 0.7, seed: r.s() });
            ops.push(RuinOp { kind: RuinKind::Moss { steps: 14 }, strength: 0.6, seed: r.s(), ..wide });
        }
        Preset::SwampSagging => {
            let dx = (hi.x - lo.x).max(hi.z - lo.z);
            ops.push(RuinOp { kind: RuinKind::Sag { drop: 0.9 + 0.9 * a }, at: Vec3::new(c.x + r.r(-0.15, 0.15) * dx, hi.y, c.z + r.r(-0.15, 0.15) * dx).to_array(), radius: dx * 0.6, strength: 1.0, seed: r.s() });
            for _ in 0..n(1.0) { ops.push(RuinOp { kind: RuinKind::Sag { drop: 0.5 + 0.4 * a }, at: Vec3::new(r.r(lo.x, hi.x), hi.y, r.r(lo.z, hi.z)).to_array(), radius: dx * 0.3, strength: 1.0, seed: r.s() }); }
            // pass 9: the whole shack lists a few degrees -> reads at wide-shot distance
            ops.push(RuinOp { kind: RuinKind::WallLean { dir: [r.r(-1.0, 1.0), 0.0, r.r(-1.0, 1.0)], angle: 5.0 + 4.0 * a }, at: Vec3::new(c.x, lo.y + size * 0.4, c.z).to_array(), radius: size * 0.75, strength: 1.0, seed: r.s() });
            for _ in 0..n(3.0) { push(&mut ops, &mut r, RuinKind::Erode, true, (1.0, 1.6), 0.8); }
            ops.push(RuinOp { kind: RuinKind::Settle, at: c.to_array(), radius: size * 0.55, strength: 1.0, seed: r.s() });
        }
        Preset::SwampAlgae => {
            for _ in 0..n(2.0) { push(&mut ops, &mut r, RuinKind::Erode, false, (1.0, 1.6), 0.6); }
            ops.push(RuinOp { kind: RuinKind::Algae { level: Some(swamp_level(lo, hi)) }, at: Vec3::new(c.x, lo.y + size * 0.2, c.z).to_array(), radius: size * 0.75, strength: 1.0, seed: r.s() });
            ops.push(RuinOp { kind: RuinKind::Moss { steps: 10 }, strength: 0.5, seed: r.s(), ..wide });
        }
        Preset::SwampWaterlogged => {
            for _ in 0..n(4.0) { push(&mut ops, &mut r, RuinKind::Erode, true, (1.0, 1.6), 0.8); }
            for _ in 0..n(2.0) { push(&mut ops, &mut r, RuinKind::Crumble, true, (0.6, 1.0), 0.6); }
            let lvl = swamp_level(lo, hi) + 0.2; let _ = r.r(0.0, 1.0);
            ops.push(RuinOp { kind: RuinKind::Sunk { level: lvl, depth: 0.7 * a, tilt: [r.r(-0.09, 0.09), r.r(-0.09, 0.09)] }, at: Vec3::new(c.x, lo.y + size * 0.2, c.z).to_array(), radius: size * 0.75, strength: 1.0, seed: r.s() });
        }
        Preset::SwampCollapsedStilts => {
            // sever 1-3 stilts on one side at their base, sag that side of the deck, drop what lost support
            let posts = stilts(w, lo, hi); let side = Vec3::new(r.r(-1.0, 1.0), 0.0, r.r(-1.0, 1.0)).normalize_or(Vec3::X);
            let mut ps: Vec<_> = posts.iter().map(|(p, _)| *p).collect(); ps.sort_by(|a, b| (*b - c).dot(side).total_cmp(&(*a - c).dot(side)));
            let k = ((1.0 + 2.0 * a).round() as usize).min(ps.len());
            for p in ps.iter().take(k) { ops.push(RuinOp { kind: RuinKind::Break { normal: (Vec3::Y + side * 0.35 + Vec3::new(r.r(-0.2, 0.2), 0.0, r.r(-0.2, 0.2))).normalize().to_array(), simulate: true },
                at: (*p + Vec3::Y * r.r(0.0, 0.5)).to_array(), radius: 0.75, strength: 1.0, seed: r.s() }); }
            let corner = if let Some(p) = ps.first() { Vec3::new(p.x, hi.y, p.z) } else { c + side * size * 0.35 };
            ops.push(RuinOp { kind: RuinKind::Sag { drop: 0.8 + 0.9 * a }, at: corner.to_array(), radius: size * 0.65, strength: 1.0, seed: r.s() });
            for _ in 0..n(2.0) { push(&mut ops, &mut r, RuinKind::Erode, true, (1.0, 1.5), 0.8); }
            ops.push(RuinOp { kind: RuinKind::Settle, at: c.to_array(), radius: size * 0.6, strength: 1.0, seed: r.s() });
            ops.push(RuinOp { kind: RuinKind::Algae { level: Some(swamp_level(lo, hi)) }, at: Vec3::new(c.x, lo.y + size * 0.15, c.z).to_array(), radius: size * 0.7, strength: 0.8, seed: r.s() });
        }
    }
    // finally drop anything the ops left hanging (no floating chunks)
    ops.push(RuinOp { kind: RuinKind::Settle, at: c.to_array(), radius: size * 0.65, strength: 1.0, seed: r.s() });
    ops
}
