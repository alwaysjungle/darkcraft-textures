//! Pass 11 "ruin paint": one brush an artist sweeps across a wall. A stroke is a polyline of points with a
//! per-point intensity (pen pressure / dwell). It is resampled into dabs; every dab gets light weathering, and
//! then ONE primary tool picked by a weighted mix whose weights are curves of the dab intensity:
//!   low  -> erode/drip weathering, moss in crevices, the odd vine (growth)
//!   mid  -> chips and hairline/structural cracks running along the stroke
//!   high -> crumble, and at intensity peaks a stepped breach with rubble at the foot.
//! The whole stroke is ONE undo step (sub-patches concatenated in order; undo replays them in reverse).
use super::*;

/// Relative weights of the three families (1.0 = default artist mix). Serde-default so old files load.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct PaintMix { pub weathering: f32, pub damage: f32, pub growth: f32, #[serde(default)] pub surface: Surface }
impl Default for PaintMix { fn default() -> Self { PaintMix { weathering: 1.0, damage: 1.0, growth: 1.0, surface: Surface::Auto } } }
/// Pass 12: what the brush is sweeping. Auto = wood if most dabs land on thin wood pieces or oak voxels.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Default)]
pub enum Surface { #[default] Auto, Stone, Wood }
/// Voxel palette slot of wood (ea_voxel PALETTE "MT11" Weathered oak).
pub const WOOD_SLOTS: [u8; 1] = [7];
/// Is this stroke on wood? (pieces within r of the dab, or oak voxels nearest the dab)
pub fn on_wood(w: &World, ctx: &Ctx, stroke: &[[f32; 4]], r: f32, mix: &PaintMix) -> bool {
    match mix.surface { Surface::Wood => return true, Surface::Stone => return false, Surface::Auto => {} }
    let mut n = 0; let mut wood = 0;
    for s in stroke { let p = Vec3::new(s[0], s[1], s[2]); n += 1;
        if ctx.pieces.iter().any(|q| !q.gone && q.sd(p) < r * 0.8) { wood += 1; continue; }
        let (a, b) = (vox(p - Vec3::splat(r)), vox(p + Vec3::splat(r))); let mut best = (f32::MAX, 0u8);
        for z in a.z..=b.z { for y in a.y..=b.y { for x in a.x..=b.x { let iv = IVec3::new(x, y, z); let (d, m, bl) = w.get(iv);
            if bl && d < 0.0 { let dd = pos(iv).distance(p); if dd < best.0 { best = (dd, m); } } } } }
        if best.0 < f32::MAX && WOOD_SLOTS.contains(&best.1) { wood += 1; } }
    n > 0 && wood * 2 > n
}

/// Tool weights at intensity `i` (0..1). Order: erode, moss, overgrowth, chip, crack, crumble, breach.
pub fn weights(i: f32, m: &PaintMix) -> [f32; 7] {
    let i = i.clamp(0.0, 1.0);
    [m.weathering * (0.35 + 0.9 * (1.0 - i)), m.growth * 0.9 * (1.0 - i).powi(2), m.growth * 0.25 * (1.0 - i).powi(3),
     m.damage * (0.15 + 3.0 * i * (1.0 - i)), m.damage * 1.2 * i.powf(1.5), m.damage * 1.4 * i.powi(2), m.damage * 6.0 * (i - 0.8).max(0.0)]
}

/// Dabs along the stroke: (centre, intensity, tangent). Spacing ~0.7 r.
pub fn dabs(stroke: &[[f32; 4]], r: f32) -> Vec<(Vec3, f32, Vec3)> {
    let mut out = vec![]; if stroke.is_empty() { return out; }
    if stroke.len() == 1 { let s = stroke[0]; return vec![(Vec3::new(s[0], s[1], s[2]), s[3], Vec3::X)]; }
    let step = (r * 0.7).max(0.2); let mut carry = 0.0;
    for seg in stroke.windows(2) { let (a, b) = (Vec3::new(seg[0][0], seg[0][1], seg[0][2]), Vec3::new(seg[1][0], seg[1][1], seg[1][2]));
        let l = a.distance(b); let tan = (b - a).normalize_or(Vec3::X); let mut t = carry;
        while t <= l { let f = if l > 0.0 { t / l } else { 0.0 }; out.push((a.lerp(b, f), seg[0][3] + (seg[1][3] - seg[0][3]) * f, tan)); t += step; }
        carry = t - l; }
    out
}

fn ctx_add(ctx: &mut Ctx, p: &Patch) {
    ctx.damage.extend(p.damaged.iter().copied());
    for (iv, _, n) in &p.moss { ctx.moss.insert(*iv, *n); }
    for (iv, _, n) in &p.soot { ctx.soot.insert(*iv, *n); }
    for (l, iv, _, n) in &p.stains { ctx.stains[*l as usize].insert(*iv, *n); }
    for (i, _, n) in &p.pieces { ctx.pieces[*i as usize] = *n; }
}

/// Expand a stroke into the sub-ops it applies (deterministic for a seed); exposed for previews/tests.
/// On wood (`wood = true`) the same intensity mix swaps material-appropriate tools: the weathering base coat
/// is damp grime/algae instead of erosion, crumble becomes rot (voxel rot stain + piece decay), and peaks rot
/// through (WoodRot at full strength snaps pieces) instead of a masonry breach.
pub fn plan(op: &RuinOp, stroke: &[[f32; 4]], normal: Vec3, mix: &PaintMix, wood: bool) -> Vec<RuinOp> {
    let n = Vec3::new(normal.x, 0.0, normal.z).normalize_or(Vec3::Z); let r = op.radius; let mut rng = Rng(op.seed ^ 0x9a17);
    let ds = dabs(stroke, r); let mut out = vec![]; let mut breached: Vec<Vec3> = vec![];
    for (k, (c, i0, tan)) in ds.iter().enumerate() { let i = (i0 * op.strength).clamp(0.0, 1.0); let sd = op.seed.wrapping_add(k as u32 * 7919);
        let dr = r * (0.55 + 0.45 * i);
        let mk = |kind: RuinKind, rad: f32, st: f32| RuinOp { kind, at: c.to_array(), radius: rad, strength: st.clamp(0.05, 1.0), seed: sd };
        // always: a light weathering pass under the dab (the "base coat" of the sweep)
        if i > 0.05 && rng.f() < 0.6 * mix.weathering { out.push(if wood { mk(RuinKind::Algae { level: None }, dr, 0.3 + 0.3 * i) } else { mk(RuinKind::Erode, dr * 0.9, 0.25 + 0.4 * i) }); }
        // primary tool: weighted pick
        let w = weights(i, mix); let tot: f32 = w.iter().sum(); if tot <= 0.0 { continue; }
        let mut x = rng.f() * tot; let mut pick = 0; for (j, wj) in w.iter().enumerate() { if x < *wj { pick = j; break; } x -= wj; pick = j; }
        let is_peak = ds.get(k.wrapping_sub(1)).map_or(true, |p| p.1 <= *i0) && ds.get(k + 1).map_or(true, |p| p.1 <= *i0);
        if i >= 0.9 && is_peak && mix.damage > 0.0 { pick = 6; }
        // peaks only: a breach needs the local intensity maximum and spacing from the previous one
        if pick == 6 { let peak = ds.get(k.wrapping_sub(1)).map_or(true, |p| p.1 <= *i0) && ds.get(k + 1).map_or(true, |p| p.1 <= *i0);
            if !peak || breached.iter().any(|b| b.distance(*c) < r * 3.0) { pick = 5; } else { breached.push(*c); } }
        let crack_dir = (*tan + Vec3::Y * rng.r(-0.4, 0.4)).normalize_or(Vec3::Y);
        if wood && i > 0.05 { out.push(mk(RuinKind::WoodRot, dr, 0.15 + 0.35 * i)); }
        if wood { out.push(match pick {
            0 => mk(RuinKind::Algae { level: None }, dr, 0.4 + 0.4 * i),
            1 => mk(RuinKind::Moss { steps: 2 + (2.0 * (1.0 - i)) as u32 }, dr * 1.2, 0.5 + 0.4 * (1.0 - i)),
            2 => mk(RuinKind::Overgrowth { steps: 2 }, dr * 1.4, 0.4 + 0.4 * (1.0 - i)),
            3 => mk(RuinKind::Crack { dir: (*tan + Vec3::Y * 0.2).normalize().to_array(), depth: 0.08 + 0.1 * i }, dr, 0.35 + 0.4 * i),
            4 => mk(RuinKind::Crack { dir: (*tan).to_array(), depth: 0.1 + 0.2 * i }, dr * 1.2, 0.4 + 0.5 * i),
            5 => mk(RuinKind::WoodRot, dr * 1.1, 0.5 + 0.4 * i),
            _ => mk(RuinKind::WoodRot, r * (1.0 + 0.4 * i), 1.0),
        }); continue; }
        out.push(match pick {
            0 => mk(RuinKind::Erode, dr, 0.4 + 0.5 * i),
            1 => mk(RuinKind::Moss { steps: 2 + (2.0 * (1.0 - i)) as u32 }, dr * 1.2, 0.5 + 0.4 * (1.0 - i)),
            2 => mk(RuinKind::Overgrowth { steps: 2 }, dr * 1.4, 0.4 + 0.4 * (1.0 - i)),
            3 => mk(RuinKind::Chip, dr * 0.8, 0.4 + 0.6 * i),
            4 => mk(RuinKind::Crack { dir: crack_dir.to_array(), depth: 0.15 + 0.35 * i }, dr * 1.2, 0.5 + 0.5 * i),
            5 => mk(RuinKind::Crumble, dr * 0.9, 0.5 + 0.5 * i),
            _ => mk(RuinKind::Breach { normal: n.to_array() }, r * (1.0 + 0.6 * i), 0.7 + 0.3 * i),
        });
    }
    out
}

/// Apply a whole stroke as one patch.
pub(crate) fn apply_paint(w: &mut World, op: &RuinOp, stroke: &[[f32; 4]], normal: Vec3, mix: &PaintMix, ctx: &Ctx) -> (Patch, RuinResult) {
    let mut lc = ctx.clone(); let mut patch = Patch::default();
    let mut res = RuinResult { touched: vec![], fragments: vec![], debris: vec![], decals: vec![], settled: vec![] }; let mut t: HashSet<IVec3> = HashSet::new();
    let wood = on_wood(w, ctx, stroke, op.radius, mix);
    for sub in plan(op, stroke, normal, mix, wood) { let (p, r) = apply(w, &sub, &lc); ctx_add(&mut lc, &p);
        patch.cells.extend(p.cells); patch.damaged.extend(p.damaged); patch.debris.extend(p.debris); patch.moss.extend(p.moss);
        patch.soot.extend(p.soot); patch.stains.extend(p.stains); patch.decals.extend(p.decals); patch.pieces.extend(p.pieces);
        t.extend(r.touched); res.fragments.extend(r.fragments); res.debris.extend(r.debris); res.decals.extend(r.decals); res.settled.extend(r.settled); }
    let mut tv: Vec<_> = t.into_iter().collect(); tv.sort_by_key(|c| (c.x, c.y, c.z)); res.touched = tv;
    (patch, res)
}
