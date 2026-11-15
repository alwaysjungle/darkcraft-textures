//! ea_ruin - hand-ruin tools for the Ever After level editor, operating on the shared
//! `ea_voxel` 0.5 m SDF field (so all damage, rubble and overgrowth blend automatically:
//! it is one field, and rubble is written as organic/terrain voxels).
//!
//! Tools (all deterministic from `RuinOp` = replayable, and all return an exact `Patch` for undo/redo):
//! * `Chip`     - knock small bites out of surfaces/edges.
//! * `Crack`    - jagged fissure across a surface along a direction.
//! * `Crumble`  - noisy bite + rubble spill at its foot.
//! * `Erode`    - rounds and pits convex edges/corners only (weathering), leaves flat faces.
//! * `Break`    - fracture plane through a piece; disconnected parts become `Fragment`s (chunks).
//! * `Collapse` - Break, then fragments drop and are re-stamped as rubble heaps + debris props.
//! * `Moss`     - overgrowth that creeps from damaged voxels over up-facing / sheltered surface.
//!
//! Editor integration: `RuinStack::apply(&mut world, op)` -> touched chunks to remesh;
//! `undo` / `redo` restore exact voxel bytes. See README.md.

use bevy_math::{IVec3, Quat, Vec2, Vec3};
use ea_voxel::{World, CH, VOX, BAND, Q};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};

/// Moss is an OVERLAY layer (like wet/soot), not a palette slot: `RuinStack::moss` holds a 0..1
/// density per surface voxel; meshers read it with `RuinStack::moss_at` and the shader height-blends
/// MT25 "Ruin moss" (assets/materials/MT25) over whatever stone is underneath.
pub const MOSS_MT: &str = "MT25";

pub mod physics;
pub mod foliage;
pub mod presets;
pub mod stains;
pub mod arch;
pub mod area;
pub mod styles;
pub mod water;
mod hand;
pub mod paint;
pub mod pieces;
pub mod fromsoft;
#[cfg(feature = "render")]
pub mod render;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecalKind { Hairline, Drip, BloodDrip,
    /// pass 10: [hinge, tip] board, normal = board face, width = board width
    Plank, /// leaf vine along a wall
    Vine, /// root creeping over ground
    Root, /// lead came polyline in the window plane (normal = window normal)
    Lead, /// glass pane polygon (fan), width = tint index 0..3
    Glass,
    /// pass 18: [centre, major-axis end] spatter blob (fresh) / dried stain (old); width = minor half size
    BloodSpat, BloodOld,
    /// pass 18: claw groove polyline on the surface
    Gouge,
    /// pass 18: web triangle [corner, a, b]; width = sag
    Cobweb,
    /// pass 18: dust drift [centre, axis end]; width = half size
    Dust }
/// Sub-voxel surface detail: a polyline lying on the surface (offset along `normal` by the renderer).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Decal { pub kind: DecalKind, pub pts: Vec<[f32; 3]>, pub normal: [f32; 3], pub width: f32 }

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub enum RuinKind {
    Chip,
    Crack { dir: [f32; 3], depth: f32 },
    Crumble,
    Erode,
    /// `simulate`: drop split pieces with rapier and re-stamp them where they settle (default true)
    Break { normal: [f32; 3], #[serde(default = "yes")] simulate: bool },
    Collapse { normal: [f32; 3] },
    Moss { steps: u32 },
    /// Soot/scorch overlay (0..1 per surface voxel): dense at the seat of the fire, licks upward, light char elsewhere.
    Scorch,
    /// Blood spray from `at` along `dir`, pooling on floors, drip decals on walls.
    Blood { dir: [f32; 3] },
    /// Water damage below `level` (world y) within radius: stain + tide lines.
    Flood { level: f32 },
    /// Frost / rime on up-facing and windward faces.
    Frost,
    /// Scarlet rot: creeps from damage like moss and blooms in low cavities.
    Rot { steps: u32 },
    /// No cut: find build pieces in the brush that lost support (e.g. after crumbles) and drop them with physics.
    Settle,
    /// Masonry breach (ruin pass 7): a stepped, course-by-course notch broken down into a wall from its top,
    /// widening upward (1 m courses, 0.5 m block steps, knocked-out stones at the edges); rubble
    /// spills to both sides. `normal` = wall face normal (horizontal part is used).
    Breach { normal: [f32; 3] },
    /// Rubble pile (ruin pass 7) at `at`: soil apron feathered into the terrain + rounded stones + angular
    /// cut blocks, material taken from the nearest masonry. Radius = pile radius.
    Rubble,
    /// Pass 8 (swamp wood): build voxels sag downward, `drop` m at the brush centre fading to 0 at the
    /// radius (parabolic in xz) and scaled by height above the lowest build voxel -> decks/roofs belly
    /// while posts shorten instead of punching into the ground. Exact undo like every other op.
    Sag { drop: f32 },
    /// Pass 8: sink + waterlog. Shift build voxels down by `depth` (+ `tilt` m per m in x/z, so it lists),
    /// then soak everything below `level` (waterline, world y) and grow an algae band at it.
    /// Use `water::sunk` to build one from an ea_water sim level (or a fallback level).
    Sunk { level: f32, depth: f32, #[serde(default)] tilt: [f32; 2] },
    /// Pass 8: algae / green slime; band at `level` if given, otherwise damp low growth.
    Algae { #[serde(default)] level: Option<f32> },
    /// Pass 9 brushes (Enshrouded-style hand tools):
    /// clean, smooth-edged cut along a plane (no jagged fracture); loose pieces fall, edges get rounded.
    SmoothBreak { normal: [f32; 3] },
    /// cut the column / post at the brush (its base) and topple the upper part toward `dir` about its foot.
    ColumnTopple { dir: [f32; 3] },
    /// pass 10: keystone/crown at `at` knocked out, voussoirs fall, haunches sag
    ArchCollapse,
    /// pass 10: stair flight going down along `dir`: chipped nosings, missing section, sunk treads
    StairBreak { dir: [f32; 3] },
    /// pass 10: ragged hole through a deck/floor with dangling + fallen planks
    FloorHole,
    /// pass 10: vines down walls, roots over the ground, plus moss
    Overgrowth { steps: u32 },
    /// pass 10: leaded quarry glazing in the opening at `at` (wall normal), smashed
    BrokenWindow { normal: [f32; 3] },
    /// pass 11 "ruin paint": one stroke (points xyz + intensity 0..1) swept across a wall (face `normal`); each
    /// dab applies a weighted mix of tools by intensity (see `paint`). One undo step.
    /// pass 12 swamp: rotted stilts (thin post pieces) sag + tilt about their foot, sink into the mud; what
    /// they carry follows. `dir` = lean direction (None: seeded). Also waterlogs + algae-bands voxels.
    StiltSag { level: f32, #[serde(default)] dir: Option<[f32; 3]> },
    /// pass 12 swamp: boardwalk planks near the waterline sink (dipped/rolled), some float loose, rest sag.
    PlankSink { level: f32 },
    /// pass 12 swamp: algae band at the waterline and moss creeping `height` m up from it (voxels: stain/moss
    /// overlays; pieces: shaded by the renderer from this op).
    WaterlineCreep { level: f32, height: f32 },
    /// pass 12: rot wood (voxel Rot stain + piece decay; rotted-through pieces snap at strength > 0.8).
    WoodRot,
    /// pass 15 flood damage: `mark` = high-water line (world y). Pale silt line at the mark, dark wet stain and
    /// waterlogged wood below it, silt mounds at post bases, driftwood caught on posts (render-side, from the op).
    FloodDamage { mark: f32 },
    /// pass 16 fire damage: soot scorching on voxels, charred (alligator) wood pieces, burnt beams collapse to the
    /// ground, ash piles under them and at post feet.
    FireDamage,
    /// pass 18 Yharnam blood: spray from `at` along `dir` within `radius`; `old` = dried brown-black stains.
    BloodSpatter { dir: [f32; 3], #[serde(default)] old: bool },
    /// pass 18 beast claw gouges raked across the surface facing `normal` at `at`, along `dir`; radius = length.
    ClawGouge { normal: [f32; 3], dir: [f32; 3] },
    /// pass 18 cobwebs in upper inside corners + dust on ledges / floor seams within radius.
    CobwebDust,
    Paint { stroke: Vec<[f32; 4]>, normal: [f32; 3], #[serde(default)] mix: paint::PaintMix },
    /// punch a ragged hole through the roof/floor slab at the brush; the slab falls as rubble on the floor below, rim sags.
    RoofCaveIn,
    /// shear the wall so its top leans `angle` degrees toward `dir` (pivot at the base); optional cracks at the foot.
    WallLean { dir: [f32; 3], angle: f32 },
}

fn yes() -> bool { true }

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct RuinOp {
    pub kind: RuinKind,
    /// Brush centre (usually the editor raycast hit) and radius in metres.
    pub at: [f32; 3],
    pub radius: f32,
    /// 0..1
    pub strength: f32,
    pub seed: u32,
}

/// Exact voxel-byte diff (old, new) for undo/redo.
#[derive(Clone, Debug, Default)]
pub struct Patch { pub cells: Vec<(IVec3, [u8; 3], [u8; 3])>, pub damaged: Vec<IVec3>, pub debris: Vec<Debris>, pub moss: Vec<(IVec3, f32, f32)>, pub soot: Vec<(IVec3, f32, f32)>, pub stains: Vec<(stains::Layer, IVec3, f32, f32)>, pub decals: Vec<Decal>, /** pass 12 thin pieces (index, old, new) */ pub pieces: pieces::PDiff }

/// Rigid chunk split off by Break (for the editor to show as a prop or physics body).
#[derive(Clone, Debug)]
pub struct Fragment { pub voxels: Vec<(IVec3, f32, u8)>, pub centroid: Vec3, pub volume_m3: f32 }

/// Small scattered rigid debris (stone bits / tiles / splinters) for the prop layer.
#[derive(Clone, Debug, PartialEq)]
pub struct Debris { pub pos: Vec3, pub size: f32, pub mat: u8, pub yaw: f32 }

pub struct RuinResult { pub touched: Vec<IVec3>, pub fragments: Vec<Fragment>, pub debris: Vec<Debris>, pub decals: Vec<Decal>, pub settled: Vec<physics::Settled> }

// ---------- deterministic noise ----------
fn hash(mut x: u32) -> u32 { x ^= x >> 16; x = x.wrapping_mul(0x7feb352d); x ^= x >> 15; x = x.wrapping_mul(0x846ca68b); x ^ (x >> 16) }
fn h3(i: IVec3, s: u32) -> f32 { (hash(i.x as u32 ^ hash(i.y as u32 ^ hash(i.z as u32 ^ s))) & 0xffff) as f32 / 65535.0 }
fn vnoise(p: Vec3, s: u32) -> f32 {
    let i = p.floor().as_ivec3(); let f = p - p.floor(); let f = f * f * (Vec3::splat(3.0) - 2.0 * f);
    let mut v = 0.0;
    for k in 0..8 { let o = IVec3::new(k & 1, (k >> 1) & 1, (k >> 2) & 1);
        let w = (if o.x == 1 { f.x } else { 1.0 - f.x }) * (if o.y == 1 { f.y } else { 1.0 - f.y }) * (if o.z == 1 { f.z } else { 1.0 - f.z });
        v += w * h3(i + o, s); }
    v * 2.0 - 1.0
}
pub fn fbm(p: Vec3, s: u32) -> f32 { vnoise(p, s) * 0.55 + vnoise(p * 2.1, s + 1) * 0.3 + vnoise(p * 4.3, s + 2) * 0.15 }
struct Rng(u32);
impl Rng { fn f(&mut self) -> f32 { self.0 = hash(self.0.wrapping_add(0x9e3779b9)); (self.0 & 0xffffff) as f32 / 16777215.0 } fn r(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.f() } }

// ---------- raw voxel access (ea_voxel::World::set is private) ----------
fn raw(w: &World, iv: IVec3) -> Option<[u8; 3]> { w.raw_voxel(iv) }
fn put_raw(w: &mut World, iv: IVec3, v: [u8; 3]) { w.put_raw_voxel(iv, v) }
pub(crate) fn pos(iv: IVec3) -> Vec3 { iv.as_vec3() * VOX }
pub(crate) fn vox(p: Vec3) -> IVec3 { (p / VOX).round().as_ivec3() }

/// Records old values the first time a voxel is written, so the patch is exact.
pub(crate) struct Writer<'a> { pub(crate) w: &'a mut World, old: HashMap<IVec3, [u8; 3]>, order: Vec<IVec3>, damaged: HashSet<IVec3> }
impl<'a> Writer<'a> {
    fn new(w: &'a mut World) -> Self { Self { w, old: HashMap::new(), order: vec![], damaged: HashSet::new() } }
    pub(crate) fn get(&self, iv: IVec3) -> (f32, u8, bool) { self.w.get(iv) }
    pub(crate) fn set(&mut self, iv: IVec3, d: f32, m: u8, b: bool) {
        let Some(o) = raw(self.w, iv) else { return };
        if !self.old.contains_key(&iv) { self.old.insert(iv, o); self.order.push(iv); }
        put_raw(self.w, iv, [((d * Q).clamp(-127.0, 127.0) as i8) as u8, m, b as u8]);
    }
    /// SDF subtract of an arbitrary distance function inside a box; marks newly exposed voxels damaged.
    fn carve(&mut self, lo: Vec3, hi: Vec3, f: impl Fn(Vec3) -> f32) {
        let (a, b) = (vox(lo) - IVec3::splat(2), vox(hi) + IVec3::splat(2));
        for z in a.z..=b.z { for y in a.y..=b.y { for x in a.x..=b.x {
            let iv = IVec3::new(x, y, z); let d = f(pos(iv));
            if d > BAND { continue; }
            let (old, m, bl) = self.get(iv);
            let nd = old.max(-d);
            if nd > old + 1e-3 { self.set(iv, nd, m, bl); if old < 0.0 || nd < VOX * 1.5 { self.damaged.insert(iv); } }
        } } }
    }
    /// SDF smooth add of rubble (organic voxels so it melts into the terrain).
    fn heap(&mut self, lo: Vec3, hi: Vec3, mat: u8, k: f32, f: impl Fn(Vec3) -> f32) {
        let (a, b) = (vox(lo) - IVec3::splat(2), vox(hi) + IVec3::splat(2));
        for z in a.z..=b.z { for y in a.y..=b.y { for x in a.x..=b.x {
            let iv = IVec3::new(x, y, z); let d = f(pos(iv));
            if d > BAND + k { continue; }
            let (old, m, bl) = self.get(iv);
            let nd = ea_voxel::smin(old, d, k);
            if nd < old - 1e-3 { let take = d < old + 0.1 && d < VOX; self.set(iv, nd, if take { mat } else { m }, if take { false } else { bl }); if take { self.damaged.insert(iv); } }
        } } }
    }
    /// Smooth add with a per-voxel material and build flag (pass 7 rubble: soil apron / cut blocks).
    fn heap_m(&mut self, lo: Vec3, hi: Vec3, k: f32, build: bool, mat: impl Fn(Vec3, f32) -> u8, f: impl Fn(Vec3) -> f32) {
        let (a, b) = (vox(lo) - IVec3::splat(2), vox(hi) + IVec3::splat(2));
        for z in a.z..=b.z { for y in a.y..=b.y { for x in a.x..=b.x {
            let iv = IVec3::new(x, y, z); let p = pos(iv); let d = f(p);
            if d > BAND + k { continue; }
            let (old, m, bl) = self.get(iv);
            let nd = ea_voxel::smin(old, d, k);
            if nd < old - 1e-3 { let take = d < old + 0.1 && d < VOX; self.set(iv, nd, if take { mat(p, d) } else { m }, if take { build } else { bl }); if take { self.damaged.insert(iv); } }
        } } }
    }
    fn finish(self) -> (Patch, HashSet<IVec3>) {
        let cells = self.order.iter().map(|iv| (*iv, self.old[iv], raw(self.w, *iv).unwrap())).collect();
        (Patch { cells, damaged: self.damaged.iter().copied().collect(), ..Default::default() }, self.damaged)
    }
}

fn touched(w: &mut World, p: &Patch) -> Vec<IVec3> {
    let mut s = HashSet::new();
    for (iv, ..) in &p.cells { for dz in -1..=1 { for dy in -1..=1 { for dx in -1..=1 {
        let c = (*iv + IVec3::new(dx, dy, dz) * 2).div_euclid(IVec3::splat(CH)); if w.in_region(c) { s.insert(c); } } } } }
    // overlay-only edits (moss / soot / stains) still need the overlay meshes of their chunk rebuilt
    let ov = p.moss.iter().map(|x| x.0).chain(p.soot.iter().map(|x| x.0)).chain(p.stains.iter().map(|x| x.1));
    for iv in ov { let c = iv.div_euclid(IVec3::splat(CH)); if w.in_region(c) { s.insert(c); } }
    for c in &s { w.dirty.insert(*c); }
    let mut v: Vec<_> = s.into_iter().collect(); v.sort_by_key(|c| (c.x, c.y, c.z)); v
}

/// Lowest build voxel y (world m) in the xz disc of radius r around c (falls back to c.y - r).
fn build_floor(w: &World, c: Vec3, r: f32) -> f32 {
    let (a, b) = (vox(c - Vec3::new(r, r * 2.0 + 4.0, r)), vox(c + Vec3::splat(r)));
    for y in a.y..=b.y { for z in a.z..=b.z { for x in a.x..=b.x { let iv = IVec3::new(x, y, z);
        let (d, _, bl) = w.get(iv); if bl && d < 0.0 && Vec3::new(pos(iv).x - c.x, 0.0, pos(iv).z - c.z).length() <= r { return pos(iv).y; } } } }
    c.y - r
}
/// Vertical displacement of BUILD voxels: dest(iv) takes src(iv + k·Y), k = round(drop(p)/VOX), read from
/// a snapshot. Terrain is never moved: build sinks into it (cells where build lands take the build
/// value), cells build leaves become air. `reach` = max drop (m) so the scan covers the landing zone.
fn shift(wr: &mut Writer, c: Vec3, r: f32, reach: f32, drop: impl Fn(Vec3) -> f32) {
    shift_v(wr, c, r, reach, |p| Vec3::Y * drop(p))
}
/// General build-voxel displacement: dest(p) takes the snapshot field at p + off(p) (metres). Pass 9: the SDF
/// is sampled trilinearly, so sub-voxel offsets give a smooth shear/sag instead of 0.5 m stair steps;
/// material/build come from the nearest source voxel. Terrain never moves; vacated build cells become air.
fn shift_v(wr: &mut Writer, c: Vec3, r: f32, reach: f32, off: impl Fn(Vec3) -> Vec3) {
    let rv = (reach / VOX) as i32 + 2;
    let (a, b) = (vox(c - Vec3::new(r, r + reach, r)), vox(c + Vec3::new(r, r + reach, r)));
    let mut snap: HashMap<IVec3, (f32, u8, bool)> = HashMap::new();
    for z in a.z - rv..=b.z + rv { for y in a.y - rv..=b.y + rv { for x in a.x - rv..=b.x + rv { let iv = IVec3::new(x, y, z); snap.insert(iv, wr.get(iv)); } } }
    let g = |iv: IVec3| snap.get(&iv).copied().unwrap_or((VOX * 2.0, 0, false));
    let lin = |q: Vec3| { let f = q / VOX; let i = f.floor().as_ivec3(); let t = f - f.floor(); let mut acc = 0.0; let mut bw = 0.0;
        for k in 0..8 { let o = IVec3::new(k & 1, (k >> 1) & 1, (k >> 2) & 1);
            let wt = (if o.x == 1 { t.x } else { 1.0 - t.x }) * (if o.y == 1 { t.y } else { 1.0 - t.y }) * (if o.z == 1 { t.z } else { 1.0 - t.z });
            let v = g(i + o); acc += wt * v.0; if v.2 { bw += wt; } }
        (acc, bw) };
    for z in a.z..=b.z { for y in a.y..=b.y { for x in a.x..=b.x { let iv = IVec3::new(x, y, z); let p = pos(iv);
        if Vec3::new(p.x - c.x, 0.0, p.z - c.z).length() > r { continue; }
        let o = off(p); if o.length_squared() < 1e-6 { continue; }
        let (sd, bw) = lin(p + o); let (_, sm, _) = g(vox(p + o)); let sb = bw > 0.5; let (dd, dm, db) = g(iv);
        if sb { if sd < dd || db { wr.set(iv, if db { sd } else { sd.min(dd) }, if sd < dd || db { sm } else { dm }, true); } }
        else if db { let nd = if sd < 0.0 { VOX } else { sd.max(VOX * 0.5) }; wr.set(iv, nd, dm, false); }
    } } }
}

fn solid_near(w: &World, iv: IVec3) -> bool { w.get(iv).0 < 0.0 }
fn surface_voxels(w: &World, c: Vec3, r: f32) -> Vec<IVec3> {
    let (a, b) = (vox(c - Vec3::splat(r)), vox(c + Vec3::splat(r)));
    let mut v = vec![];
    for z in a.z..=b.z { for y in a.y..=b.y { for x in a.x..=b.x { let iv = IVec3::new(x, y, z);
        if pos(iv).distance(c) > r { continue; }
        let d = w.get(iv).0; if d < 0.0 && d > -VOX * 1.2 { v.push(iv); } } } }
    v
}

// ---------- tools ----------
fn chip(wr: &mut Writer, op: &RuinOp) {
    let c = Vec3::from(op.at); let mut rng = Rng(op.seed);
    let surf = surface_voxels(wr.w, c, op.radius);
    if surf.is_empty() { return; }
    let n = (3.0 + op.strength * op.radius * 10.0) as usize;
    for _ in 0..n {
        let s = surf[(rng.f() * surf.len() as f32) as usize % surf.len()];
        let p = pos(s); let r = rng.r(0.18, 0.35 + 0.25 * op.strength);
        let seed = op.seed ^ s.x as u32;
        wr.carve(p - Vec3::splat(r * 1.4), p + Vec3::splat(r * 1.4), |q| (q - p).length() - r * (1.0 + 0.35 * fbm(q * 3.0, seed)));
    }
}

fn crack(wr: &mut Writer, op: &RuinOp, dir: Vec3, depth: f32) {
    let c = Vec3::from(op.at); let mut rng = Rng(op.seed);
    let nrm = wr.w.normal(c);
    let mut d = (dir - nrm * dir.dot(nrm)).normalize_or(nrm.any_orthonormal_vector());
    let mut p = c - d * op.radius; let step = 0.35;
    let width = 0.08 + 0.12 * op.strength;
    let mut pts = vec![p];
    let segs = (2.0 * op.radius / step) as usize;
    let side = nrm.cross(d).normalize_or(Vec3::Y);
    for _ in 0..segs { d = (d + side * rng.r(-0.45, 0.45)).normalize(); let _ = &mut d; p += d * step; pts.push(p); }
    for (i, w2) in pts.windows(2).enumerate() {
        let (a, b) = (w2[0], w2[1]);
        let t = i as f32 / segs as f32; let taper = (1.0 - (2.0 * t - 1.0).abs()).sqrt().max(0.25); // thick middle
        let (wd, dp) = (width * taper, depth * taper);
        let lo = a.min(b) - Vec3::splat(dp + 0.3); let hi = a.max(b) + Vec3::splat(dp + 0.3);
        // a thin wedge: capsule along a-b, squashed along the side axis, reaching `dp` into the surface
        wr.carve(lo, hi, |q| {
            let ab = b - a; let h = ((q - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0); let e = q - (a + ab * h);
            let s = e.dot(side); let n = e.dot(nrm); let rest = e - side * s - nrm * n;
            let into = (-n).max(0.0); let w = wd * (1.0 - into / dp).max(0.15);
            ((s / w).powi(2) + (n.max(0.0) / 0.1).powi(2)).sqrt().max(rest.length()) * w - w + (into - dp).max(0.0)
        });
    }
}

fn spill_rubble(wr: &mut Writer, at: Vec3, volume: f32, mat: u8, seed: u32, debris: &mut Vec<Debris>) {
    // drop to the ground under `at`
    let ground = wr.w.raycast(at + Vec3::Y * 0.2, -Vec3::Y, 60.0).map(|h| h.0).unwrap_or(at);
    // heap of repose ~35deg: volume of cone = pi r^2 h / 3, h = r*0.7
    let r = (volume.max(0.05) * 3.0 / (std::f32::consts::PI * 0.7)).cbrt().clamp(0.5, 6.0);
    rubble_pile(wr, ground, r, 1.0, mat, seed, debris);
}

/// Ground material right under `p` (terrain voxels below the pile), for the apron.
fn ground_mat(w: &World, p: Vec3) -> u8 {
    for k in 0..6 { let iv = vox(p) - IVec3::Y * k; let (d, m, b) = w.get(iv); if d < 0.0 && !b { return m; } }
    ea_voxel::SOIL
}

/// Rubble pile that sits IN the terrain (pass 7):
/// 1. a low soil/gravel apron (ground material, wide smooth-min) so the heap's foot feathers into the ground,
/// 2. rounded stones (organic, pile material) — the old heap,
/// 3. angular cut blocks (rotated boxes, some as sharp build voxels) half-sunk on top, so silhouettes read as
///    broken masonry rather than blobs; the shader blends stone<->soil weights at the contact automatically.
fn rubble_pile(wr: &mut Writer, ground: Vec3, r: f32, height: f32, mat: u8, seed: u32, debris: &mut Vec<Debris>) {
    let mut rng = Rng(seed);
    let gm = ground_mat(wr.w, ground);
    // 1. apron: flattened noisy ellipsoid, wide blend into the existing ground
    let ar = r * 1.35; let ah = (r * 0.22 * height).max(0.25);
    let sd = seed ^ 0xa9;
    wr.heap_m(ground - Vec3::new(ar + 1.0, 1.0, ar + 1.0), ground + Vec3::new(ar + 1.0, ah + 1.0, ar + 1.0), 0.45, false, |_, _| gm, |q| {
        let e = (q - ground) / Vec3::new(ar, ah, ar); let hd = Vec3::new(q.x - ground.x, 0.0, q.z - ground.z).length() - ar;
        // pass 10: the scaled-ellipsoid term grows too slowly outside; bound it by the true horizontal distance or the
        // smooth-min lifts the ground across the whole bounds box (small piles read as flat slabs)
        ((e.length() - 1.0) * ah.min(ar)).max(hd) + 0.18 * fbm(q * 1.2, sd) });
    // 1b. core mound of pile material (angle-of-repose cone, rounded) so the heap has mass under the stones
    let (cr, chh) = (r * 0.8, (r * 0.5 * height).max(0.3)); let sc = seed ^ 0x5c;
    wr.heap(ground - Vec3::new(cr + 1.0, 1.0, cr + 1.0), ground + Vec3::new(cr + 1.0, chh + 1.0, cr + 1.0), mat, 0.35, |q| {
        let e = q - ground; let rad = Vec3::new(e.x, 0.0, e.z).length();
        // rounded cone: height falls linearly with radius, softened by the smooth-min against the apron
        ((e.y - chh * (1.0 - rad / cr).max(0.0)).max(-rad.max(0.0) - 1.0) * 0.7).max(rad - cr) + 0.12 * fbm(q * 2.0, sc) });
    // 2. rounded stones (as before)
    let n = (4.0 + r * 4.0) as usize;
    for _ in 0..n {
        let a = rng.r(0.0, std::f32::consts::TAU); let rr = r * rng.f().sqrt() * 0.8;
        let p = ground + Vec3::new(a.cos() * rr, 0.0, a.sin() * rr);
        let s = rng.r(0.25, 0.55) * (1.0 - rr / r * 0.5);
        let pc = p + Vec3::Y * (s * 0.4 + (r - rr) * 0.5 * height);
        let sd = seed ^ (n as u32);
        wr.heap(pc - Vec3::splat(s * 1.5), pc + Vec3::splat(s * 1.5), mat, 0.25, |q| (q - pc).length() - s * (1.0 + 0.3 * fbm(q * 2.5, sd)));
    }
    // 3. angular blocks: tilted boxes, partly sunk; the biggest ones stay sharp (build voxels)
    let nb = (2.0 + r * 2.5) as usize;
    for i in 0..nb {
        let a = rng.r(0.0, std::f32::consts::TAU); let rr = r * rng.f().sqrt() * 0.95;
        let he = Vec3::new(rng.r(0.3, 0.6), rng.r(0.22, 0.4), rng.r(0.25, 0.45)) * (1.0 - rr / r * 0.35);
        let base = ground + Vec3::new(a.cos() * rr, 0.0, a.sin() * rr);
        let top = wr.w.raycast(base + Vec3::Y * (r + 2.0), -Vec3::Y, r + 6.0).map(|h| h.0.y).unwrap_or(base.y);
        let pc = Vec3::new(base.x, top + he.y * rng.r(-0.1, 0.5), base.z);
        let (yaw, tx, tz) = (rng.r(0.0, 6.28), rng.r(-0.45, 0.45), rng.r(-0.45, 0.45));
        let rot = bevy_math::Quat::from_euler(bevy_math::EulerRot::YXZ, yaw, tx, tz).inverse();
        let sharp = i % 3 == 0 && he.x > 0.4;
        let sd = seed.wrapping_add(i as u32 * 13);
        let ext = Vec3::splat(he.max_element() * 1.8);
        wr.heap_m(pc - ext, pc + ext, if sharp { 0.0 } else { 0.08 }, sharp, |_, _| mat, |q| {
            let l = rot * (q - pc); let d = l.abs() - he;
            d.max(Vec3::ZERO).length() + d.max_element().min(0.0) - 0.04 + 0.05 * fbm(q * 4.0, sd) });
    }
    for _ in 0..(4.0 + r * 4.0) as usize {
        let a = rng.r(0.0, std::f32::consts::TAU); let rr = r * rng.r(0.6, 1.7);
        let p = ground + Vec3::new(a.cos() * rr, 0.0, a.sin() * rr);
        let g = wr.w.raycast(p + Vec3::Y * 2.0, -Vec3::Y, 10.0).map(|h| h.0).unwrap_or(p);
        debris.push(Debris { pos: g, size: rng.r(0.1, 0.35) * (1.3 - rr / r * 0.4).max(0.4), mat, yaw: rng.r(0.0, 360.0) });
    }
}

/// Stepped masonry breach (see `RuinKind::Breach`).
fn breach(wr: &mut Writer, op: &RuinOp, n: Vec3, debris: &mut Vec<Debris>) {
    let c = Vec3::from(op.at); let r = op.radius.max(0.6); let mut rng = Rng(op.seed ^ 0xb7ea);
    let mut nh = Vec3::new(n.x, 0.0, n.z);
    if nh.length() < 0.2 { let g = wr.w.normal(c); nh = Vec3::new(g.x, 0.0, g.z); }
    let nh = nh.normalize_or(Vec3::Z); let t = Vec3::Y.cross(nh).normalize_or(Vec3::X);
    // top of the masonry above the brush (first build hit from above)
    let Some((top, _)) = wr.w.raycast(Vec3::new(c.x, c.y + r + 6.0, c.z), -Vec3::Y, 2.0 * r + 12.0) else { return };
    let mat = { let (_, m, _) = wr.get(vox(top - Vec3::Y * 0.3)); m };
    let depth = (r * (0.9 + 0.7 * op.strength)).min(top.y - c.y + r).max(1.0);
    let ch = 2.0 * VOX; // 1 m courses
    let nk = (depth / ch).ceil().max(1.0) as usize;
    let bottom = (top.y - depth).max((wr.w.height)(c.x, c.z) + 0.6);
    if bottom > top.y - VOX { return; }
    // per-course extents left/right of the centre line, 0.5 m block steps, widening upward
    let mut ext: Vec<(f32, f32, f32)> = vec![]; // (y0, left, right)
    let (mut ml, mut mr) = (0.0f32, 0.0f32);
    for k in 0..nk + 3 {
        let f = (k as f32 + 1.0) / nk as f32;
        let base = r * (0.2 + 0.75 * f.min(1.3));
        let q = |x: f32| (x / VOX).round() * VOX;
        let l = q(base + rng.r(-0.45, 0.6)).max(VOX).max(ml); let rr = q(base + rng.r(-0.45, 0.6)).max(VOX).max(mr);
        ml = l; mr = rr; ext.push((bottom + k as f32 * ch + rng.r(-0.1, 0.1), l, rr));
    }
    let sd = op.seed;
    let lo = Vec3::new(c.x, bottom, c.z) - Vec3::new(r * 3.0 + 3.0, 1.0, r * 3.0 + 3.0); let hi = Vec3::new(c.x, top.y + 2.0, c.z) + Vec3::new(r * 3.0 + 3.0, 0.0, r * 3.0 + 3.0);
    let before = solid_count(wr.w, Vec3::new(c.x, (bottom + top.y) * 0.5, c.z), r * 3.0 + 2.0);
    let o = Vec3::new(c.x, 0.0, c.z);
    wr.carve(lo, hi, |q| {
        let u = (q - o).dot(t); let w = (q - o).dot(nh); let y = q.y;
        let mut d = f32::MAX;
        for (y0, l, rr) in &ext { // union of boxes open upward: u in [-l, rr], y > y0, |w| < 4
            let cu = (rr - l) * 0.5; let hu = (rr + l) * 0.5;
            let du = (u - cu).abs() - hu; let dy = y0 - y; let dw = w.abs() - 4.0;
            let e = Vec3::new(du, dy, dw); d = d.min(e.max(Vec3::ZERO).length() + e.max_element().min(0.0));
        }
        d + 0.07 * fbm(q * 3.1, sd)
    });
    // knocked-out stones along the stepped edges: single 0.5 m blocks pulled out of one face
    for (k, (y0, l, rr)) in ext.iter().enumerate().take(nk) {
        for side in [-1.0f32, 1.0] {
            if rng.f() > 0.55 { continue; }
            let edge = if side < 0.0 { -l } else { *rr };
            let u = edge + side * VOX * rng.r(0.6, 2.2); let face = if rng.f() < 0.5 { 1.0 } else { -1.0 };
            let y = y0 - VOX * rng.r(0.4, 1.6) * (k as f32 * 0.3 + 1.0).min(2.0);
            let thick = crate::presets::thickness(wr.w, o + t * u + Vec3::Y * y);
            let pc = o + t * u + Vec3::Y * y + nh * face * (thick * 0.5).max(0.3);
            let he = Vec3::new(VOX * rng.r(0.45, 0.6), VOX * rng.r(0.35, 0.5), (thick * 0.35).clamp(0.2, 0.6));
            wr.carve(pc - Vec3::splat(1.5), pc + Vec3::splat(1.5), |q| { let l = q - pc; let l = Vec3::new(l.dot(t), l.y, l.dot(nh)); let d = l.abs() - he; d.max(Vec3::ZERO).length() + d.max_element().min(0.0) });
        }
    }
    let removed = (before.saturating_sub(solid_count(wr.w, Vec3::new(c.x, (bottom + top.y) * 0.5, c.z), r * 3.0 + 2.0))) as f32 * VOX * VOX * VOX;
    let th = crate::presets::thickness(wr.w, Vec3::new(c.x, bottom - 0.6, c.z)).clamp(0.4, 4.0);
    for (i, (s, f)) in [(1.0f32, 0.6f32), (-1.0, 0.4)].into_iter().enumerate() {
        let at = Vec3::new(c.x, bottom, c.z) + nh * s * (th * 0.5 + 1.2 + 0.4 * r) + t * rng.r(-0.6, 0.6);
        spill_rubble(wr, at, removed * f * 0.5, mat, op.seed.wrapping_add(i as u32 * 101), debris);
    }
}

fn crumble(wr: &mut Writer, op: &RuinOp, debris: &mut Vec<Debris>) {
    let c = Vec3::from(op.at); let r = op.radius; let s = op.seed;
    let (_, mat, _) = { let sv = surface_voxels(wr.w, c, r); sv.first().map(|v| wr.get(*v)).unwrap_or((0.0, 0, false)) };
    let before = solid_count(wr.w, c, r * 1.3);
    let amp = 0.35 + 0.4 * op.strength;
    wr.carve(c - Vec3::splat(r * 1.6), c + Vec3::splat(r * 1.6), |q| (q - c).length() - r * (1.0 + amp * fbm(q * 1.6, s)));
    let removed = (before - solid_count(wr.w, c, r * 1.3)) as f32 * VOX * VOX * VOX;
    spill_rubble(wr, c, removed * 0.6, mat, s ^ 0xabc, debris);
}

fn solid_count(w: &World, c: Vec3, r: f32) -> usize {
    let (a, b) = (vox(c - Vec3::splat(r)), vox(c + Vec3::splat(r)));
    let mut n = 0; for z in a.z..=b.z { for y in a.y..=b.y { for x in a.x..=b.x { let iv = IVec3::new(x, y, z); if pos(iv).distance(c) <= r && solid_near(w, iv) { n += 1; } } } } n
}

fn erode(wr: &mut Writer, op: &RuinOp) {
    let c = Vec3::from(op.at); let r = op.radius;
    let (a, b) = (vox(c - Vec3::splat(r)), vox(c + Vec3::splat(r)));
    let mut upd = vec![];
    for z in a.z..=b.z { for y in a.y..=b.y { for x in a.x..=b.x {
        let iv = IVec3::new(x, y, z); let p = pos(iv); let fall = 1.0 - p.distance(c) / r; if fall <= 0.0 { continue; }
        let (d, m, bl) = wr.get(iv); if d > BAND * 0.9 || d < -BAND * 0.9 { continue; }
        // convexity: laplacian of the SDF is positive on outside corners/edges, ~0 on flat faces
        let lap: f32 = [IVec3::X, -IVec3::X, IVec3::Y, -IVec3::Y, IVec3::Z, -IVec3::Z].iter().map(|o| wr.get(iv + *o).0).sum::<f32>() - 6.0 * d;
        let convex = (lap / VOX).clamp(0.0, 1.0);
        if convex < 0.05 { continue; }
        let pit = 0.5 + 0.5 * fbm(p * 2.2, op.seed);
        upd.push((iv, d + convex * fall * op.strength * VOX * (0.6 + 0.9 * pit), m, bl));
    } } }
    for (iv, nd, m, bl) in upd { wr.set(iv, nd, m, bl); wr.damaged.insert(iv); }
}

/// Fracture: carve a jagged gap along a plane, then split off disconnected solid parts in the brush area.
fn break_piece(wr: &mut Writer, op: &RuinOp, n: Vec3) -> Vec<Fragment> { split(wr, op, n, true) }
fn split(wr: &mut Writer, op: &RuinOp, n: Vec3, cut: bool) -> Vec<Fragment> {
    let c = Vec3::from(op.at); let r = op.radius; let n = n.normalize_or(Vec3::X); let s = op.seed;
    let gap = VOX * (0.7 + 0.3 * op.strength); // must exceed half a voxel or the cut leaks
    if cut { wr.carve(c - Vec3::splat(r * 1.2), c + Vec3::splat(r * 1.2), |q| {
        let pl = (q - c).dot(n) + 0.5 * fbm(q * 0.9, s) + 0.15 * fbm(q * 3.0, s + 7);
        pl.abs() - gap
    }); }
    // flood fill solid voxels in an expanded box. Anything reaching the box floor/walls, or the terrain, is anchored.
    let ext = r * 2.0;
    let (a, b) = (vox(c - Vec3::splat(ext)), vox(c + Vec3::splat(ext)));
    let inside = |iv: IVec3| iv.cmpge(a).all() && iv.cmple(b).all();
    let mut comp: HashMap<IVec3, usize> = HashMap::new();
    let mut parts: Vec<(Vec<IVec3>, bool)> = vec![];
    for z in a.z..=b.z { for y in a.y..=b.y { for x in a.x..=b.x {
        let st = IVec3::new(x, y, z);
        if comp.contains_key(&st) || wr.get(st).0 >= 0.0 || !wr.get(st).2 { continue; }
        let id = parts.len(); let mut q = VecDeque::from([st]); comp.insert(st, id);
        let mut cells = vec![]; let mut anchored = false;
        while let Some(v) = q.pop_front() {
            cells.push(v);
            // build that sits flush on terrain (sdf ~0 seam between them) is supported too
            for k in 1..=2 { let (dd, _, bb) = wr.get(v - IVec3::Y * k); if !bb && dd < VOX * 0.5 { anchored = true; } }
            if v.x == a.x || v.x == b.x || v.z == a.z || v.z == b.z || v.y == a.y || v.y == b.y { anchored = true; }
            for o in [IVec3::X, -IVec3::X, IVec3::Y, -IVec3::Y, IVec3::Z, -IVec3::Z] {
                let u = v + o; if !inside(u) || comp.contains_key(&u) { continue; }
                let (d, _, bl) = wr.get(u);
                // resting on (or sunk into) terrain within half a voxel counts as supported
                if !bl && d < VOX * 0.5 { anchored = true; continue; }
                if d < 0.0 && bl { comp.insert(u, id); q.push_back(u); }
            }
        }
        parts.push((cells, anchored));
    } } }
    let mut frags = vec![];
    for (cells, anchored) in parts {
        if anchored || cells.is_empty() { continue; }
        let mut vox_out = vec![]; let mut cen = Vec3::ZERO;
        // include the shell (positive band) so the fragment can be meshed on its own
        let set: HashSet<IVec3> = cells.iter().copied().collect();
        let mut shell = HashSet::new();
        for v in &cells { for dz in -2..=2 { for dy in -2..=2 { for dx in -2..=2 { let u = *v + IVec3::new(dx, dy, dz); if !set.contains(&u) { shell.insert(u); } } } } }
        for v in &cells { let (d, m, _) = wr.get(*v); vox_out.push((*v, d, m)); cen += pos(*v); wr.set(*v, BAND, m, false); }
        for u in shell { let (d, m, _) = wr.get(u); if d >= 0.0 { vox_out.push((u, d, m)); } }
        let n = cells.len() as f32;
        frags.push(Fragment { voxels: vox_out, centroid: cen / n, volume_m3: n * VOX * VOX * VOX });
    }
    frags
}

/// Project a point onto the nearest surface (few Newton steps on the SDF).
pub fn to_surface(w: &World, mut p: Vec3) -> Vec3 { for _ in 0..4 { let d = w.sample(p); p -= w.normal(p) * d; } p }

/// Hairline cracks below voxel resolution: branching polylines on the surface (decals, 1-3 cm wide).
fn hairlines(w: &World, op: &RuinOp, dir: Vec3, out: &mut Vec<Decal>) {
    let c = Vec3::from(op.at); let mut rng = Rng(op.seed ^ 0x5eed);
    let n0 = w.normal(c);
    let count = (3.0 + 5.0 * op.strength) as usize;
    for b in 0..count {
        // start along the main fissure line, wander outward
        let t = rng.r(-1.0, 1.0);
        let mut d = (dir - n0 * dir.dot(n0)).normalize_or(n0.any_orthonormal_vector());
        let side = n0.cross(d).normalize_or(Vec3::Y);
        let mut p = to_surface(w, c + d * t * op.radius);
        d = (if b % 2 == 0 { side } else { -side } * 0.8 + d * rng.r(-0.6, 0.6)).normalize();
        if b < 2 { d = if b == 0 { (dir).normalize_or(d) } else { -(dir).normalize_or(d) }; p = to_surface(w, c + dir.normalize_or(d) * op.radius * if b == 0 { 1.0 } else { -1.0 }); }
        let len = rng.r(0.4, 1.4) * op.radius; let mut walked = 0.0;
        let mut pts = vec![p.to_array()];
        while walked < len {
            let st = rng.r(0.05, 0.12);
            d = (d + side * rng.r(-0.7, 0.7) + n0.cross(side) * rng.r(-0.3, 0.3)).normalize();
            p = to_surface(w, p + d * st); walked += st;
            pts.push(p.to_array());
        }
        if pts.iter().any(|q| w.sample(Vec3::from(*q)).abs() > 0.08) { continue; }
        out.push(Decal { kind: DecalKind::Hairline, pts, normal: n0.to_array(), width: rng.r(0.01, 0.03) * (0.6 + op.strength) });
    }
}

/// Erode pass 2: extra noise pitting on exposed faces + rain drip streaks from convex top edges downward.
fn weather(wr: &mut Writer, op: &RuinOp, out: &mut Vec<Decal>) {
    let c = Vec3::from(op.at); let r = op.radius;
    // pitting: voxel-scale noise bites on faces (not just edges)
    let (a, b) = (vox(c - Vec3::splat(r)), vox(c + Vec3::splat(r)));
    let mut upd = vec![];
    for z in a.z..=b.z { for y in a.y..=b.y { for x in a.x..=b.x {
        let iv = IVec3::new(x, y, z); let p = pos(iv); let fall = 1.0 - p.distance(c) / r; if fall <= 0.0 { continue; }
        let (d, m, bl) = wr.get(iv); if d.abs() > VOX * 1.2 { continue; }
        let n = (fbm(p * 1.7, op.seed ^ 77) * 0.6 + fbm(p * 5.1, op.seed ^ 78) * 0.4).max(0.0);
        if n > 0.15 { upd.push((iv, d + (n - 0.15) * VOX * 0.9 * fall * op.strength, m, bl)); }
    } } }
    for (iv, nd, m, bl) in upd { wr.set(iv, nd, m, bl); }
    // drips: start on up-facing edges, run down vertical faces
    let mut rng = Rng(op.seed ^ 0xd1);
    let (a, b) = (vox(c - Vec3::splat(r)), vox(c + Vec3::splat(r)));
    let mut surf = vec![];
    for z in a.z..=b.z { for y in a.y..=b.y { for x in a.x..=b.x { let iv = IVec3::new(x, y, z); if pos(iv).distance(c) <= r && wr.w.get(iv).0.abs() < VOX { surf.push(iv); } } } }
    let starts: Vec<Vec3> = surf.iter().map(|v| to_surface(wr.w, pos(*v))).filter(|p| { let n = wr.w.normal(*p); n.y.abs() < 0.5 && wr.w.sample(*p + Vec3::Y * 0.75) > 0.0 }).collect();
    let k = (6.0 + 14.0 * op.strength) as usize;
    for _ in 0..k.min(starts.len()) {
        let s0 = starts[(rng.f() * starts.len() as f32) as usize % starts.len()] ; let n = wr.w.normal(s0); let tan = Vec3::Y.cross(n).normalize_or(Vec3::X);
        let mut p = to_surface(wr.w, s0 + tan * rng.r(-0.25, 0.25));
        let mut pts = vec![p.to_array()];
        let len = rng.r(0.8, 3.0) * (0.5 + op.strength);
        let mut l = 0.0;
        while l < len {
            let q = to_surface(wr.w, p + Vec3::new(rng.r(-0.03, 0.03), -0.15, rng.r(-0.03, 0.03)));
            if (wr.w.normal(q).y > 0.6 && pts.len() > 2) || (q - p).length() < 0.02 { break; } // reached a ledge / stuck
            p = q; l += 0.15; pts.push(p.to_array());
        }
        if pts.len() > 2 && pts.iter().all(|q| wr.w.sample(Vec3::from(*q)).abs() < 0.08) { out.push(Decal { kind: DecalKind::Drip, pts, normal: n.to_array(), width: rng.r(0.08, 0.3) }); }
    }
}

/// Overgrowth density on the moss overlay. Up-facing / sheltered surfaces take full moss;
/// walls only take light moss and only next to damage.
fn hdist2(a: Vec3, b: Vec3) -> f32 { Vec3::new(a.x - b.x, 0.0, a.z - b.z).length() }
fn moss(w: &World, op: &RuinOp, seeds: &HashSet<IVec3>, cur: &HashMap<IVec3, f32>, steps: u32) -> Vec<(IVec3, f32, f32)> {
    let c = Vec3::from(op.at); let r = op.radius;
    let mut front: Vec<IVec3> = seeds.iter().copied().filter(|v| pos(*v).distance(c) <= r && w.get(*v).0 < 0.0 && w.get(*v).0 > -VOX * 1.5).collect();
    front.sort_by_key(|v| (v.x, v.y, v.z));
    if front.is_empty() { front = surface_voxels(w, c, r * 0.3); }
    let mut seen: HashSet<IVec3> = front.iter().copied().collect();
    let mut out: HashMap<IVec3, f32> = HashMap::new();
    let mut rng = Rng(op.seed);
    let near_dmg = |u: IVec3| (-1..=1).any(|dz| (-1..=1).any(|dy| (-1..=1).any(|dx| seeds.contains(&(u + IVec3::new(dx, dy, dz)) ))));
    let dens = |u: IVec3| { let n = w.normal(pos(u)); let up = n.y.max(0.0); let shelter = (fbm(pos(u) * 0.8, op.seed) * 0.5 + 0.5).clamp(0.0, 1.0);
        let wall = if near_dmg(u) { 0.3 } else { 0.08 }; ((up * up) * (0.7 + 0.3 * shelter) + wall * (1.0 - up)).clamp(0.0, 1.0) * op.strength };
    for _ in 0..steps {
        let mut next = vec![];
        for v in &front {
            let dv = dens(*v); out.insert(*v, dv.max(*cur.get(v).unwrap_or(&0.0)));
            for o in [IVec3::X, -IVec3::X, IVec3::Y, -IVec3::Y, IVec3::Z, -IVec3::Z, IVec3::new(1, -1, 0), IVec3::new(-1, -1, 0), IVec3::new(0, -1, 1), IVec3::new(0, -1, -1)] {
                let u = *v + o; if seen.contains(&u) || pos(u).distance(c) > r { continue; }
                let (du, ..) = w.get(u); if !(du < 0.0 && du > -VOX * 1.2) { continue; }
                if rng.f() < 0.2 + 0.8 * dens(u) { seen.insert(u); next.push(u); }
            }
        }
        if next.is_empty() { break; }
        front = next;
    }
    let mut v: Vec<_> = out.into_iter().filter(|(k, d)| *d > *cur.get(k).unwrap_or(&0.0)).map(|(k, d)| (k, *cur.get(&k).unwrap_or(&0.0), d)).collect();
    v.sort_by_key(|x| (x.0.x, x.0.y, x.0.z)); v
}

fn scorch(w: &World, op: &RuinOp, cur: &HashMap<IVec3, f32>) -> Vec<(IVec3, f32, f32)> {
    let c = Vec3::from(op.at); let r = op.radius;
    // fire plume: elongated upward (soot climbs walls), noisy edge
    let (a, b) = (vox(c - Vec3::new(r, r * 0.6, r)), vox(c + Vec3::new(r, r * 1.8, r)));
    let mut out = vec![];
    for z in a.z..=b.z { for y in a.y..=b.y { for x in a.x..=b.x {
        let iv = IVec3::new(x, y, z); let d = w.get(iv).0; if d.abs() > VOX * 1.2 { continue; }
        let q = pos(iv) - c; let e = Vec3::new(q.x, if q.y > 0.0 { q.y / 1.8 } else { q.y / 0.6 }, q.z).length() / r;
        let n = fbm(pos(iv) * 1.3, op.seed) * 0.35;
        let v = ((1.0 - e + n) * 1.6).clamp(0.0, 1.0) * op.strength;
        let o = *cur.get(&iv).unwrap_or(&0.0); let nv = o.max(v);
        if nv > o + 1e-3 { out.push((iv, o, nv)); }
    } } }
    out
}

/// Read-only context from the stack (earlier damage + current moss).
#[derive(Default, Clone)]
pub struct Ctx { pub damage: HashSet<IVec3>, pub moss: HashMap<IVec3, f32>, pub soot: HashMap<IVec3, f32>, pub stains: [HashMap<IVec3, f32>; stains::N_LAYERS], /** pass 12: thin oriented-box pieces */ pub pieces: Vec<pieces::Piece> }

/// Apply one ruin op to the world.
pub fn apply(w: &mut World, op: &RuinOp, ctx: &Ctx) -> (Patch, RuinResult) {
    if let RuinKind::Paint { stroke, normal, mix } = &op.kind { return paint::apply_paint(w, op, stroke, Vec3::from(*normal), mix, ctx); }
    let mut debris = vec![]; let mut frags = vec![]; let mut decals = vec![]; let mut settled = vec![];
    let mut moss_d = vec![]; let mut soot_d = vec![]; let mut stain_d: Vec<(stains::Layer, IVec3, f32, f32)> = vec![];
    let mut pieces_d: pieces::PDiff = vec![];
    let tag = |l: stains::Layer, d: stains::Diff| d.into_iter().map(move |(i, o, n)| (l, i, o, n));
    let mut wr = Writer::new(w);
    match &op.kind {
        RuinKind::Chip => chip(&mut wr, op),
        RuinKind::Crack { dir, depth } => { crack(&mut wr, op, Vec3::from(*dir), *depth); let n0 = decals.len(); hairlines(wr.w, op, Vec3::from(*dir), &mut decals);
            // pass 15: hairlines belong on the structure, not the ground under it (e.g. wood paint over a piece-only hut)
            let near_build = |w: &World, p: Vec3| { let c = vox(p); (-1..=1).any(|z| (-1..=1).any(|y| (-1..=1).any(|x| w.get(c + IVec3::new(x, y, z)).2))) };
            let keep: Vec<Decal> = decals.drain(n0..).filter(|d| d.pts.first().map_or(false, |p| near_build(wr.w, Vec3::from(*p)))).collect(); decals.extend(keep); }
        RuinKind::Crumble => crumble(&mut wr, op, &mut debris),
        RuinKind::Erode => { erode(&mut wr, op); weather(&mut wr, op, &mut decals); }
        RuinKind::Break { normal, simulate } => {
            frags = break_piece(&mut wr, op, Vec3::from(*normal));
            if *simulate && !frags.is_empty() {
                settled = physics::settle(wr.w, &frags, op.seed);
                for (f, s) in frags.iter().zip(&settled) { physics::stamp(&mut wr, f, s); }
                for (i, s) in settled.iter().enumerate() { let mat = frags[i].voxels.first().map(|v| v.2).unwrap_or(0); spill_rubble(&mut wr, s.centroid, frags[i].volume_m3 * 0.12, mat, op.seed.wrapping_add(i as u32 * 31), &mut debris); }
                frags.clear(); // they are back in the field, settled
            }
        }
        RuinKind::Collapse { normal } => {
            frags = break_piece(&mut wr, op, Vec3::from(*normal));
            settled = physics::settle(wr.w, &frags, op.seed);
            for (i, f) in frags.iter().enumerate() {
                let mat = f.voxels.first().map(|v| v.2).unwrap_or(0);
                let at = settled.get(i).map(|s| s.centroid).unwrap_or(f.centroid);
                spill_rubble(&mut wr, at, f.volume_m3 * 0.7, mat, op.seed.wrapping_add(i as u32 * 77), &mut debris);
            }
            frags.clear(); // collapsed: fragments became rubble where physics dropped them
        }
        RuinKind::Moss { steps } => { moss_d = moss(wr.w, op, &ctx.damage, &ctx.moss, *steps); }
        RuinKind::Settle => {
            let fr = split(&mut wr, op, Vec3::Y, false);
            settled = physics::settle(wr.w, &fr, op.seed);
            for (f, s) in fr.iter().zip(&settled) { physics::stamp(&mut wr, f, s); }
        }
        RuinKind::Breach { normal } => breach(&mut wr, op, Vec3::from(*normal), &mut debris),
        RuinKind::Rubble => {
            let c = Vec3::from(op.at);
            let ground = wr.w.raycast(c + Vec3::Y * 0.5, -Vec3::Y, 60.0).map(|h| h.0).unwrap_or(c);
            let near = surface_voxels(wr.w, c, op.radius * 2.5 + 1.0).into_iter().filter(|v| wr.get(*v).2).min_by(|a, b| pos(*a).distance(c).total_cmp(&pos(*b).distance(c)));
            let mat = near.map(|v| wr.get(v).1).unwrap_or(0);
            rubble_pile(&mut wr, ground, op.radius, 0.6 + 0.8 * op.strength, mat, op.seed, &mut debris);
        }
        RuinKind::Scorch => { soot_d = scorch(wr.w, op, &ctx.soot); }
        RuinKind::Blood { dir } => { use stains::Layer::*; stain_d = tag(Blood, stains::blood(wr.w, op, Vec3::from(*dir), &ctx.stains[Blood as usize], &mut decals)).collect(); }
        RuinKind::Flood { level } => { use stains::Layer::*; stain_d = tag(Water, stains::flood(wr.w, op, *level, &ctx.stains[Water as usize])).collect(); }
        RuinKind::Frost => { use stains::Layer::*; stain_d = tag(Frost, stains::frost(wr.w, op, &ctx.stains[Frost as usize])).collect(); }
        RuinKind::SmoothBreak { normal } => { let (c, r, n) = (Vec3::from(op.at), op.radius, Vec3::from(*normal).normalize_or(Vec3::X)); let sd = op.seed;
            wr.carve(c - Vec3::splat(r * 1.1), c + Vec3::splat(r * 1.1), |q| ((q - c).dot(n) - VOX * 0.4 + 0.05 * fbm(q * 0.7, sd)).abs().max((q - c).length() - r) - VOX * 0.7);
            let fr = split(&mut wr, op, n, false); settled = physics::settle(wr.w, &fr, op.seed);
            for (f, st) in fr.iter().zip(&settled) { physics::stamp(&mut wr, f, st); }
            erode(&mut wr, &RuinOp { radius: r * 0.9, strength: 0.45, ..op.clone() }); }
        RuinKind::ColumnTopple { dir } => { settled = hand::column_topple(&mut wr, op, Vec3::from(*dir), &mut debris); }
        RuinKind::ArchCollapse => hand::arch_collapse(&mut wr, op, &mut debris, &mut settled),
        RuinKind::StairBreak { dir } => hand::stair_break(&mut wr, op, Vec3::from(*dir), &mut debris),
        RuinKind::BloodSpatter { dir, old } => fromsoft::spatter(wr.w, &ctx.pieces, op, Vec3::from(*dir), *old, &mut decals),
        RuinKind::ClawGouge { normal, dir } => fromsoft::claw(wr.w, &ctx.pieces, op, Vec3::from(*normal), Vec3::from(*dir), &mut decals),
        RuinKind::CobwebDust => fromsoft::cobweb_dust(wr.w, &ctx.pieces, op, &mut decals),
        RuinKind::FloorHole => hand::floor_hole(&mut wr, op, &mut decals, &mut debris),
        RuinKind::Overgrowth { steps } => { moss_d = hand::overgrowth(wr.w, op, ctx, *steps, &mut decals); }
        RuinKind::BrokenWindow { normal } => hand::broken_window(wr.w, op, Vec3::from(*normal), &mut decals),
        RuinKind::RoofCaveIn => { let (c, r) = (Vec3::from(op.at), op.radius); let sd = op.seed; let mat = wr.get(vox(c)).1;
            let thick = 0.9 + 0.4 * op.strength;
            wr.carve(c - Vec3::new(r, thick, r), c + Vec3::new(r, thick, r), |q| { let h = Vec3::new(q.x - c.x, 0.0, q.z - c.z);
                let ragged = r * (0.62 + 0.25 * fbm(Vec3::new(h.x, 0.0, h.z) * 1.3 + Vec3::splat(sd as f32 * 0.01), sd));
                (h.length() - ragged).max((q.y - c.y).abs() - thick) });
            // rim sags toward the hole, then whatever lost support drops
            shift(&mut wr, c, r * 1.25, 0.8, |p| { let e = Vec3::new(p.x - c.x, 0.0, p.z - c.z).length() / (r * 1.25); if (p.y - c.y).abs() > thick + 0.6 { 0.0 } else { 0.55 * op.strength * (1.0 - e).max(0.0) } });
            let fr = split(&mut wr, &RuinOp { radius: r * 1.3, ..op.clone() }, Vec3::Y, false); settled = physics::settle(wr.w, &fr, op.seed);
            for (f, st) in fr.iter().zip(&settled) { physics::stamp(&mut wr, f, st); }
            if let Some((g, _)) = wr.w.raycast(c - Vec3::Y * (thick + 0.3), -Vec3::Y, 30.0) {
                rubble_pile(&mut wr, g, r * 0.75, 0.35 + 0.5 * op.strength, mat, op.seed ^ 0x5eed, &mut debris); } }
        RuinKind::WallLean { dir, angle } => { let (c, r) = (Vec3::from(op.at), op.radius); let d = Vec3::new(dir[0], 0.0, dir[2]).normalize_or(Vec3::X);
            let base = build_floor(wr.w, c, r); let t = angle.to_radians().tan() * op.strength; let reach = t * (r * 2.0 + (c.y - base).max(0.0));
            shift_v(&mut wr, c, r, reach, |p| -d * (t * (p.y - base).max(0.0)));
            crack(&mut wr, &RuinOp { at: Vec3::new(c.x, base + 0.6, c.z).to_array(), radius: r * 0.6, strength: 0.6, ..op.clone() }, Vec3::new(d.z, 0.3, -d.x), 0.3); }
        RuinKind::Sag { drop } => { let (c, r) = (Vec3::from(op.at), op.radius); let base = build_floor(wr.w, c, r);
            let ht = (c.y - base).clamp(0.5, 2.0); // full drop 2 m above the base: posts compress, deck + roof move
            shift(&mut wr, c, r, drop.abs() + 0.5, |p| { let e = Vec3::new(p.x - c.x, 0.0, p.z - c.z).length() / r; drop * (1.0 - e * e).max(0.0) * ((p.y - base) / ht).clamp(0.0, 1.0) * op.strength }); }
        RuinKind::Sunk { level, depth, tilt } => { use stains::Layer::*; let (c, r) = (Vec3::from(op.at), op.radius);
            if depth.abs() > 1e-3 || tilt[0] != 0.0 || tilt[1] != 0.0 { let mx = depth.abs() + (tilt[0].abs() + tilt[1].abs()) * r + 0.5;
                shift(&mut wr, c, r, mx, |p| (depth + tilt[0] * (p.x - c.x) + tilt[1] * (p.z - c.z)).max(0.0)); }
            let wl = stains::waterlog(wr.w, op, *level, &ctx.stains[Water as usize]);
            let al = stains::algae(wr.w, &RuinOp { strength: op.strength * 0.9, ..op.clone() }, Some(*level), &ctx.stains[Algae as usize]);
            stain_d = tag(Water, wl).chain(tag(Algae, al)).collect(); }
        RuinKind::Algae { level } => { use stains::Layer::*; stain_d = tag(Algae, stains::algae(wr.w, op, *level, &ctx.stains[Algae as usize])).collect(); }
        RuinKind::Paint { .. } => unreachable!(),
        RuinKind::StiltSag { level, dir } => { use stains::Layer::*; let (pd, heads) = pieces::stilt_sag_heads(&ctx.pieces, op, *level, dir.map(Vec3::from)); pieces_d = pd;
            // pass 13: thick voxel parts above the post heads follow rigidly
            if !heads.is_empty() { let ycut = (heads.iter().fold(f32::MAX, |m, h| m.min(h.0.y)) - 0.6).max(*level + 0.3);
                hand::rigid_follow(&mut wr, Vec3::from(op.at), op.radius * 1.4 + 2.0, ycut, &heads); }
            let wl = stains::waterlog(wr.w, op, *level, &ctx.stains[Water as usize]); let al = stains::algae(wr.w, op, Some(*level), &ctx.stains[Algae as usize]);
            stain_d = tag(Water, wl).chain(tag(Algae, al)).collect(); }
        RuinKind::PlankSink { level } => { use stains::Layer::*; pieces_d = pieces::plank_sink(&ctx.pieces, op, *level);
            stain_d = tag(Water, stains::waterlog(wr.w, op, *level, &ctx.stains[Water as usize])).collect(); }
        RuinKind::WaterlineCreep { level, height } => { use stains::Layer::*;
            let al = stains::algae(wr.w, &RuinOp { at: [op.at[0], *level, op.at[2]], ..op.clone() }, Some(*level), &ctx.stains[Algae as usize]);
            let (lv, h) = (*level, *height * op.strength.max(0.2)); let sd = op.seed;
            let mop = RuinOp { at: [op.at[0], lv + h * 0.5, op.at[2]], radius: op.radius.max(h), ..op.clone() };
            moss_d = surface_voxels(wr.w, Vec3::from(mop.at), mop.radius).into_iter().filter_map(|iv| { let p = pos(iv); let t = (p.y - lv) / h.max(0.1);
                if hdist2(p, Vec3::from(op.at)) > op.radius { return None; }
                let lim = (1.0 - t + 0.45 * (fbm(p * 0.9, sd) - 0.5)) * (0.55 + 0.45 * fbm(p * 2.3, sd ^ 7)); let o = *ctx.moss.get(&iv).unwrap_or(&0.0);
                if t < -0.15 || lim <= 0.05 { None } else { let nn = o.max((lim * 1.3).min(1.0) * op.strength.max(0.3)); if nn > o + 1e-3 { Some((iv, o, nn)) } else { None } } }).collect();
            stain_d = tag(Algae, al).collect(); }
        RuinKind::WoodRot => { use stains::Layer::*; pieces_d = pieces::wood_rot(&ctx.pieces, op);
            // wood rot reads as dark brown-black decay (soot multiply shell), not the scarlet-rot overlay
            let _ = Rot; let cur = &ctx.soot; let creep = moss(wr.w, op, &ctx.damage, cur, 2);
            soot_d = stains::rot(wr.w, op, creep, cur).into_iter().map(|(i, o, n)| (i, o, o.max(n * 0.85)))
                // pass 15: rot is a wood-structure stain; never on the (non-build) ground under the hut
                .filter(|x| x.2 > x.1 + 1e-3 && wr.w.get(x.0).2).collect(); }
        RuinKind::FireDamage => { let c = Vec3::from(op.at); let r = op.radius; let mut rng = Rng(op.seed ^ 0xf17e);
            soot_d = scorch(wr.w, op, &ctx.soot);
            let ground = |w: &World, p: Vec3| { let mut iv = vox(p); for _ in 0..40 { let (d, _, b) = w.get(iv); if d < 0.0 && !b { return pos(iv).y - d; } iv.y -= 1; } p.y - 20.0 };
            let mut np = ctx.pieces.clone(); let mut piles: Vec<(Vec3, f32)> = vec![];
            for k in np.iter_mut() { if k.gone { continue; } let d = k.sd(c); if d > r { continue; } let e = (d / r).max(0.0);
                let heat = op.strength * (1.0 - e * e) * (0.75 + 0.5 * fbm(k.centre() * 0.7, op.seed)); if heat <= 0.02 { continue; }
                k.burn = (k.burn + heat * 1.1).min(1.0); k.decay = (k.decay + heat * 0.35).min(1.0);
                let l = k.long(); let a = k.ax(l).normalize(); let vert = a.y.abs() > 0.7;
                if !vert && k.burn > 0.7 && rng.f() < 0.6 { // burnt beam / board gives way: shortened, lying on the ground at a slant
                    let g = ground(wr.w, k.centre()); if k.centre().y - g < 0.4 { continue; }
                    k.half[l] *= rng.r(0.55, 0.9); let yaw = rng.r(-0.6, 0.6); let tilt = rng.r(0.06, 0.25) * if rng.f() < 0.5 { 1.0 } else { -1.0 };
                    let q = Quat::from_rotation_y(yaw) * k.q() ; let q = Quat::from_axis_angle((q * Vec3::AXES[(l + 1) % 3]).normalize(), tilt) * q; k.rot = q.to_array();
                    let mut cc = k.centre(); cc.y = g; let lift = (0..8).map(|i| { let s = Vec3::new(if i & 1 == 0 { -1.0 } else { 1.0 }, if i & 2 == 0 { -1.0 } else { 1.0 }, if i & 4 == 0 { -1.0 } else { 1.0 }); (q * (s * Vec3::from(k.half))).y }).fold(0.0f32, f32::min);
                    cc.y -= lift - 0.02; cc.x += rng.r(-0.4, 0.4); cc.z += rng.r(-0.4, 0.4); k.c = cc.to_array(); piles.push((Vec3::new(cc.x, g, cc.z), k.half[l]));
                } else if vert && k.burn > 0.85 && rng.f() < 0.35 { // post burnt through: top part gone, stump remains
                    let bot = k.centre() - a * k.half[l] * a.y.signum(); k.half[l] *= rng.r(0.35, 0.6); k.c = (bot + a * k.half[l] * a.y.signum()).to_array(); piles.push((Vec3::new(bot.x, ground(wr.w, bot + Vec3::Y * 0.5), bot.z), 0.6)); }
                else if vert && k.burn > 0.5 { let b = k.centre() - Vec3::Y * k.half[l]; if rng.f() < 0.5 { piles.push((Vec3::new(b.x, ground(wr.w, b + Vec3::Y * 0.5), b.z), 0.4)); } } }
            pieces_d = pieces::diff(&ctx.pieces, &np);
            // ash piles: soft low mounds (MT08 grey slag/ash, slot 4), elongated along nothing - just clustered blobs
            for (pc, sz) in piles { let rad = (0.5 + sz * 0.5).min(1.4); let hmax = 0.12 + 0.12 * sz.min(1.0);
                let (a, b) = (vox(pc - Vec3::new(rad, 0.6, rad)), vox(pc + Vec3::new(rad, hmax + 0.6, rad)));
                for z in a.z..=b.z { for x in a.x..=b.x { let q = pos(IVec3::new(x, 0, z)); let r2 = Vec2::new(q.x - pc.x, q.z - pc.z).length() / rad; if r2 > 1.0 { continue; }
                    let top = pc.y + hmax * (1.0 - r2 * r2) * (0.6 + 0.8 * fbm(q * 2.3, op.seed ^ 0xa5));
                    for y in a.y..=b.y { let iv = IVec3::new(x, y, z); let (od, om, ob) = wr.get(iv); if ob { continue; } let dm = pos(iv).y - top;
                        if dm < od { wr.set(iv, dm.clamp(-BAND, BAND), if dm < VOX { 4 } else { om }, false); } } } } }
        }
        RuinKind::FloodDamage { mark } => { use stains::Layer::*; let m = *mark; let c = Vec3::from(op.at); let sd = op.seed;
            // pieces below the mark get waterlogged (wet material); slight extra decay
            let mut np = ctx.pieces.clone();
            for k in np.iter_mut() { if k.gone || hdist2(k.centre(), c) > op.radius { continue; } if k.min_y() < m { k.wet = true; k.decay = (k.decay + 0.15).min(1.0); } }
            pieces_d = pieces::diff(&ctx.pieces, &np);
            // silt mounds (MT09 soil, slot 5) around post bases, plus a thin general silt skin
            let posts: Vec<Vec3> = ctx.pieces.iter().filter(|k| !k.gone && k.is_post() && hdist2(k.centre(), c) <= op.radius).map(|k| { let b = k.centre(); Vec3::new(b.x, k.min_y(), b.z) }).collect();
            let (a, b) = (vox(c - Vec3::new(op.radius, 0.0, op.radius)), vox(c + Vec3::new(op.radius, 0.0, op.radius)));
            for z in a.z..=b.z { for x in a.x..=b.x { let q = pos(IVec3::new(x, 0, z)); if hdist2(q, c) > op.radius { continue; }
                // ground: highest non-build solid cell in the column below the mark
                let mut g = None; let mut y = vox(Vec3::Y * m).y; while y > vox(Vec3::Y * (m - 8.0)).y { let (d, _, bd) = wr.get(IVec3::new(x, y, z)); if d < 0.0 && !bd { g = Some((y, d)); break; } y -= 1; }
                let Some((gy, gd)) = g else { continue }; let gp = pos(IVec3::new(x, gy, z)) - Vec3::Y * gd;
                let mut hgt = 0.05 + 0.08 * fbm(q * 0.6, sd ^ 9);
                for pp in &posts { let r2 = Vec2::new(q.x - pp.x, q.z - pp.z).length_squared(); hgt += 0.62 * (-r2 / 0.8).exp() * (0.7 + 0.6 * fbm(q * 2.1, sd ^ 11)); }
                let top = gp.y + hgt * op.strength.max(0.3);
                for yy in gy - 1..=vox(Vec3::Y * (top + 1.0)).y { let iv = IVec3::new(x, yy, z); let (od, om, ob) = wr.get(iv); if ob { continue; }
                    let dm = pos(iv).y - top; if dm < od { wr.set(iv, dm.clamp(-BAND, BAND), if dm < VOX { 5 } else { om }, false); } } } }
            // stain: wet dark below the mark (< 0.9 so no salt), crisp pale tide line (>= 0.95 -> salt) at it
            let cur = &ctx.stains[Water as usize];
            stain_d = surface_voxels(wr.w, Vec3::new(c.x, m - 1.0, c.z), op.radius.max(m - c.y + 2.0)).into_iter().filter_map(|iv| { let p = pos(iv);
                if hdist2(p, c) > op.radius { return None; } let wob = 0.06 * (fbm(p * 1.7, sd) - 0.5); let h = p.y - (m + wob);
                let v = if h.abs() < 0.16 { 1.0 } else if h < 0.0 { 0.62 + 0.2 * fbm(p * 0.8, sd ^ 3) } else { return None };
                let o = *cur.get(&iv).unwrap_or(&0.0); (v > o + 1e-3).then_some((iv, o, v * op.strength.max(0.3))) }).map(|(i, o, n)| (Water, i, o, n)).collect();
        }
        RuinKind::Rot { steps } => { use stains::Layer::*; let cur = &ctx.stains[Rot as usize]; let creep = moss(wr.w, op, &ctx.damage, cur, *steps); stain_d = tag(Rot, stains::rot(wr.w, op, creep, cur)).collect(); }
    }
    let (mut patch, _) = wr.finish();
    patch.debris = debris.clone(); patch.moss = moss_d; patch.soot = soot_d; patch.stains = stain_d; patch.decals = decals.clone(); patch.pieces = pieces_d;
    let t = touched(w, &patch);
    (patch, RuinResult { touched: t, fragments: frags, debris, decals, settled })
}

/// Undo/redo stack + the persistent damage mask, moss overlay, decals and debris the editor renders.
#[derive(Default)]
pub struct RuinStack { pub ops: Vec<RuinOp>, undo: Vec<Patch>, redo: Vec<(RuinOp, Patch)>, pub ctx: Ctx, pub debris: Vec<Debris>, pub fragments: Vec<Fragment>, pub decals: Vec<Decal> }

/// Copy of a voxel world (ea_voxel::World has no Clone; all fields are pub). Used for side-effect-free previews.
pub fn fork_world(w: &World) -> World { World { chunks: w.chunks.clone(), dirty: Default::default(), min: w.min, max: w.max, height: w.height } }
impl RuinStack {
    /// Scratch copy of the current state (overlays, decals, debris, op list) with empty undo/redo:
    /// apply preview ops to it without touching the real stack's history.
    pub fn fork(&self) -> RuinStack { RuinStack { ops: self.ops.clone(), undo: vec![], redo: vec![], ctx: self.ctx.clone(), debris: self.debris.clone(), fragments: self.fragments.clone(), decals: self.decals.clone() } }
    /// Redo depth (lets the editor / tests check previews leave history alone).
    pub fn redo_len(&self) -> usize { self.redo.len() }
    pub fn undo_len(&self) -> usize { self.undo.len() }
}

impl RuinStack {
    pub fn damage(&self) -> &HashSet<IVec3> { &self.ctx.damage }
    pub fn moss(&self) -> &HashMap<IVec3, f32> { &self.ctx.moss }
    pub fn soot(&self) -> &HashMap<IVec3, f32> { &self.ctx.soot }
    /// Soot density at a world point (per-vertex overlay weight; darken + roughen albedo).
    pub fn soot_at(&self, p: Vec3) -> f32 { Self::overlay_at(&self.ctx.soot, p) }
    pub fn stain(&self, l: stains::Layer) -> &HashMap<IVec3, f32> { &self.ctx.stains[l as usize] }
    /// Stain density (blood / water / frost / rot) at a world point.
    pub fn stain_at(&self, l: stains::Layer, p: Vec3) -> f32 { Self::overlay_at(&self.ctx.stains[l as usize], p) }
    fn overlay_at(m: &HashMap<IVec3, f32>, p: Vec3) -> f32 {
        let g = p / VOX; let i = g.floor().as_ivec3(); let mut v: f32 = 0.0;
        for k in 0..8 { let o = IVec3::new(k & 1, (k >> 1) & 1, (k >> 2) & 1); v = v.max(*m.get(&(i + o)).unwrap_or(&0.0) * (1.0 - (g - (i + o).as_vec3()).length() * 0.5).max(0.0)); }
        v
    }
    /// Apply a preset (see `presets`): each op is a normal undo step, so the result stays hand-tweakable;
    /// `undo_n(len)` removes the whole preset.
    pub fn apply_all(&mut self, w: &mut World, ops: Vec<RuinOp>) -> Vec<IVec3> {
        let mut t: HashSet<IVec3> = HashSet::new(); for o in ops { t.extend(self.apply(w, o).touched); }
        let mut v: Vec<_> = t.into_iter().collect(); v.sort_by_key(|c| (c.x, c.y, c.z)); v
    }
    /// Moss density at a world point (for per-vertex overlay weights).
    pub fn moss_at(&self, p: Vec3) -> f32 {
        let g = p / VOX; let i = g.floor().as_ivec3(); let mut m: f32 = 0.0;
        for k in 0..8 { let o = IVec3::new(k & 1, (k >> 1) & 1, (k >> 2) & 1); m = m.max(*self.ctx.moss.get(&(i + o)).unwrap_or(&0.0) * (1.0 - (g - (i + o).as_vec3()).length() * 0.5).max(0.0)); }
        m
    }
    fn redo_side(&mut self, p: &Patch) {
        self.ctx.damage.extend(p.damaged.iter().copied()); self.debris.extend(p.debris.iter().cloned()); self.decals.extend(p.decals.iter().cloned());
        for (iv, _, n) in &p.moss { self.ctx.moss.insert(*iv, *n); }
        for (iv, _, n) in &p.soot { self.ctx.soot.insert(*iv, *n); }
        for (l, iv, _, n) in &p.stains { self.ctx.stains[*l as usize].insert(*iv, *n); }
        for (i, _, n) in &p.pieces { self.ctx.pieces[*i as usize] = *n; }
    }
    /// Scene setup (not an undo step): register thin pieces, e.g. from `pieces::stamp_split`.
    pub fn add_pieces(&mut self, v: Vec<pieces::Piece>) { self.ctx.pieces.extend(v); }
    pub fn pieces(&self) -> &[pieces::Piece] { &self.ctx.pieces }
    pub fn apply(&mut self, w: &mut World, op: RuinOp) -> RuinResult {
        let (p, res) = apply(w, &op, &self.ctx);
        self.redo_side(&p);
        self.fragments.extend(res.fragments.iter().cloned());
        self.ops.push(op); self.undo.push(p); self.redo.clear();
        res
    }
    pub fn undo(&mut self, w: &mut World) -> Vec<IVec3> {
        let Some(p) = self.undo.pop() else { return vec![] };
        for (iv, old, _) in p.cells.iter().rev() { put_raw(w, *iv, *old); }
        for d in &p.damaged { self.ctx.damage.remove(d); }
        for (iv, o, _) in p.moss.iter().rev() { if *o > 0.0 { self.ctx.moss.insert(*iv, *o); } else { self.ctx.moss.remove(iv); } }
        for (iv, o, _) in p.soot.iter().rev() { if *o > 0.0 { self.ctx.soot.insert(*iv, *o); } else { self.ctx.soot.remove(iv); } }
        for (l, iv, o, _) in p.stains.iter().rev() { let m = &mut self.ctx.stains[*l as usize]; if *o > 0.0 { m.insert(*iv, *o); } else { m.remove(iv); } }
        for (i, o, _) in p.pieces.iter().rev() { self.ctx.pieces[*i as usize] = *o; }
        self.debris.truncate(self.debris.len() - p.debris.len());
        self.decals.truncate(self.decals.len() - p.decals.len());
        let op = self.ops.pop().unwrap();
        let t = touched(w, &p); self.redo.push((op, p)); t
    }
    pub fn redo(&mut self, w: &mut World) -> Vec<IVec3> {
        let Some((op, p)) = self.redo.pop() else { return vec![] };
        for (iv, _, new) in &p.cells { put_raw(w, *iv, *new); }
        self.redo_side(&p);
        let t = touched(w, &p); self.ops.push(op); self.undo.push(p); t
    }
    pub fn can_undo(&self) -> bool { !self.undo.is_empty() }
}

/// Builds a standalone `World` holding one fragment (empty terrain) so `ea_voxel::mesh_chunk` can mesh it.
pub fn fragment_world(f: &Fragment) -> World {
    let lo = f.voxels.iter().fold(IVec3::MAX, |a, v| a.min(v.0)); let hi = f.voxels.iter().fold(IVec3::MIN, |a, v| a.max(v.0));
    let mut w = World::new(lo.div_euclid(IVec3::splat(CH)), hi.div_euclid(IVec3::splat(CH)) + IVec3::ONE, |_, _| -1.0e4);
    for c in w.chunks.values_mut() { c.sdf.fill(127); }
    for (iv, d, m) in &f.voxels { put_raw(&mut w, *iv, [((d * Q).clamp(-127.0, 127.0) as i8) as u8, *m, 1]); }
    w
}
