//! Ruin lane, pass 1: EverAfter's `ea_ruin` toolkit (vendored under engine/) run on World Planner voxels.
//!
//! Each op copies the World Planner voxels around the brush (chunk-aligned, plus the op's reach and the
//! ground below it) into a temporary `ea_voxel::World`, runs `ea_ruin::apply` there, and writes the
//! patch's changed cells back as World Planner voxels. The returned `Edit` is a normal undo step.
//!
//! Grids: EverAfter grid point `iv` sits at `iv * 0.5 m`; World Planner voxel `iv` is centred at
//! `(iv + 0.5) * 0.5 m`. Same index, same 32-voxel chunks, positions differ by `OFF` (a quarter metre).
//!
//! Density: World Planner ramps density linearly across +-half a voxel around the surface
//! (`den/255 = 0.5 + depth/VOXEL`, worldgen + caves::road + stamps), saturating beyond. EverAfter keeps a
//! signed distance (m, negative inside) quantised to +-127 over +-1 m. Copy-in inverts the ramp where it
//! is unsaturated and rebuilds the rest of the +-1 m band with a 3x3x3 chamfer distance from the
//! solid/air boundary; the sign always follows World Planner's `den >= ISO`. Write-back converts the new
//! distance with the same ramp (sign forced), keeping the exact old density when the cell's distance
//! byte did not change.
//!
//! Materials: 9-slot EverAfter palette per op (`wp_to_ea`); build flag = family Building. A cell whose new
//! slot equals the forward map of its old material (same family) keeps its exact old material; other new
//! cells take the most common World Planner material of that slot+family in the copied box, else a default.
//! Overlays (overlay lane): `apply_op_ov` seeds EverAfter's `Ctx` (damage mask, moss, soot, 5 stain layers) from
//! `overlay::Overlays` for the copied box and writes the patch's overlay diffs + decals back (WP metres) into the
//! store and `Applied::overlay`; debris comes back as rubble-stone props (`step_of`).

use crate::overlay::{self as ov, Overlays};
use crate::stamp::Edit;
use crate::voxel::{family, Family, Vox, World, AIR, ISO, VOXEL};
use bevy::prelude::*;
pub use ea_ruin::{RuinKind, RuinOp};
use ea_voxel::{BAND, CH, Q};
use std::collections::HashMap;

/// World Planner position (m) minus this = EverAfter position.
pub const OFF: f32 = VOXEL * 0.5;

/// RUIN hotbar row: (catalogue name, short label). 18 geometry kinds, then 7 surface overlays.
pub const RUIN_TOOLS: [(&str, &str); 25] = [
    ("Chip (knock stones off edges)", "Chip"),
    ("Crack (hairline split into the face)", "Crack"),
    ("Crumble (eat the masonry away)", "Crumble"),
    ("Erode (weather edges round)", "Erode"),
    ("Break (fracture, physics settle)", "Break"),
    ("Collapse (fracture, falls to rubble)", "Collapse"),
    ("Breach (stepped masonry notch)", "Breach"),
    ("Rubble Pile (soil apron)", "Rubble"),
    ("Sag (decks and roofs belly)", "Sag"),
    ("Sunk (shift down into the ground)", "Sunk"),
    ("Smooth Break (clean cut, pieces fall)", "S.Break"),
    ("Settle (drop unsupported pieces)", "Settle"),
    ("Column Topple", "Topple"),
    ("Arch Collapse", "Arch"),
    ("Stair Break", "Stair"),
    ("Floor Hole", "F.Hole"),
    ("Roof Cave-In", "Cave-In"),
    ("Wall Lean", "Lean"),
    ("Moss (creeps over up faces and damage)", "Moss"),
    ("Scorch (soot plume, climbs walls)", "Scorch"),
    ("Blood (spray along the view, pools low)", "Blood"),
    ("Flood (water damage, tide line at aim height)", "Flood"),
    ("Frost (rime on up and windward faces)", "Frost"),
    ("Scarlet Rot (blooms in cavities)", "Rot"),
    ("Algae (green slime, damp low growth)", "Algae"),
];

/// Brush settings for the RUIN tools (wheel = radius, Ctrl+wheel = strength).
#[derive(Resource)]
pub struct RuinTool {
    pub radius: f32,
    pub strength: f32,
    pub clicks: u32,
    pub last: String,
    /// Ruin Area tool state (look, intensity, seed, drag, queued run) - see `ruin_area`.
    pub area: crate::ruin_area::AreaState,
}

impl Default for RuinTool {
    fn default() -> Self {
        RuinTool { radius: 2.0, strength: 0.7, clicks: 0, last: String::new(), area: Default::default() }
    }
}

impl RuinTool {
    pub fn wheel(&mut self, steps: i32, ctrl: bool) {
        if self.area.on {
            self.area.wheel(steps, ctrl);
        } else if ctrl {
            self.strength = (self.strength + steps as f32 * 0.05).clamp(0.05, 1.0);
        } else {
            self.radius = (self.radius + steps as f32 * if self.radius < 3.0 { 0.25 } else { 0.5 }).clamp(0.5, 12.0);
        }
    }
}

/// What one op did (counts for the status line; overlays/debris are kept for the later render pass).
#[derive(Default)]
pub struct Applied {
    pub edit: Edit,
    pub cells: usize,
    pub fragments: usize,
    pub settled: usize,
    pub debris: Vec<ea_ruin::Debris>,
    pub overlays: usize,
    /// settled fragment centroids (WP metres, y only) - lets callers check pieces really fell
    pub settled_y: Vec<f32>,
    /// loose rubble cells skipped by the support rule (overhanging apron)
    pub dropped: usize,
    pub ms: f32,
    /// overlay cells + decals written to the store (`apply_op_ov` only)
    pub overlay: crate::overlay::ODiff,
}

// ---------------------------------------------------------------- materials

/// World Planner material -> EverAfter slot (0 castle ashlar, 1 limestone, 2 pilgrim paving, 3 mine brick,
/// 4 slag ground = ROCK, 5 garden soil = SOIL, 6 roof slate, 7 weathered oak, 8 stained oak).
pub fn wp_to_ea(m: u8) -> u8 {
    match m {
        1 | 2 | 5 | 6 | 8 => ea_voxel::SOIL, // grass, earth, grave mud, old snow, mossy earth
        3 | 4 | 7 => ea_voxel::ROCK,          // cliff rock, ash gravel, dark basalt
        10 => 2,                              // rubble stone -> pilgrim paving (rough stone)
        11 | 19 => 0,                         // castle stone, moss stone -> castle ashlar
        12 | 16 => 1,                         // pale limestone, stained plaster -> limestone
        13 => ea_voxel::STAINED_OAK,          // black timber
        14 => 7,                              // aged oak -> weathered oak
        15 => 3,                              // old brick -> mine brick
        17 | 18 => 6,                         // weathered tile, slate -> roof slate
        _ => ea_voxel::SOIL,
    }
}

/// Default World Planner material for a new cell of EverAfter slot `m` (build -> Building family,
/// otherwise Terrain: loose masonry rubble reads as ash gravel, brick/wood rubble as earth).
pub fn ea_to_wp(m: u8, build: bool) -> u8 {
    if build {
        match m { 0 => 11, 1 => 12, 2 => 10, 3 => 15, 6 => 18, 7 => 14, 8 => 13, _ => 10 }
    } else {
        match m { 0..=2 => 4, 3 => 2, 4 => 3, 5 => 2, 6 => 7, 7 => 2, _ => 5 }
    }
}

/// Most common World Planner material per (slot, build) among the copied solid voxels.
struct Dominant(HashMap<(u8, bool), u8>);

impl Dominant {
    fn get(&self, m: u8, b: bool) -> u8 {
        self.0.get(&(m, b)).copied().unwrap_or_else(|| ea_to_wp(m, b))
    }
}

// ---------------------------------------------------------------- density

/// World Planner density -> signed distance (m, negative inside) on its +-half-voxel ramp.
pub fn ramp_sdf(den: u8) -> f32 {
    (0.5 - den as f32 / 255.0) * VOXEL
}

/// Signed distance -> World Planner density, solid side forced to >= ISO and air side to < ISO.
pub fn sdf_den(d: f32, solid: bool) -> u8 {
    let v = ((0.5 - d / VOXEL) * 255.0).round().clamp(0.0, 255.0) as u8;
    if solid { v.max(ISO) } else { v.min(ISO - 1) }
}

fn quant(d: f32, solid: bool) -> u8 {
    let q = (d * Q).round().clamp(-127.0, 127.0) as i32;
    let q = if solid { q.min(-1) } else { q.max(0) };
    (q as i8) as u8
}

/// New World Planner voxel for a patched cell (`cur` = current WP voxel, `old`/`new` = EA bytes).
fn back(cur: Vox, old: [u8; 3], new: [u8; 3], dom: &Dominant) -> Vox {
    let sd = new[0] as i8;
    let solid = sd < 0;
    let den = if new[0] == old[0] && cur.solid() == solid { cur.den } else { sdf_den(sd as f32 / Q, solid) };
    let (m, b) = (new[1], new[2] != 0);
    let f = family(cur.mat);
    let keep = f != Family::Air && wp_to_ea(cur.mat) == m && (f == Family::Building) == b;
    let mat = if keep { cur.mat } else { dom.get(m, b) };
    if !solid && den < 8 {
        return AIR;
    }
    Vox { mat, den }
}

// ---------------------------------------------------------------- copy-in

fn air_height(_x: f32, _z: f32) -> f32 {
    -1.0e4
}

/// Copied region: EA world over chunks [c0, c1) plus the per-cell EA bytes it was filled with.
struct Region {
    ea: ea_voxel::World,
    dom: Dominant,
}

/// Copies WP voxels of chunks [c0, c1) into a fresh EA world (SDF band rebuilt, materials mapped).
fn copy_in(w: &World, c0: IVec3, c1: IVec3) -> Region {
    let n = (c1 - c0) * CH;
    let (nx, ny, nz) = (n.x as usize, n.y as usize, n.z as usize);
    let nn = nx * ny * nz;
    let gi = |x: usize, y: usize, z: usize| x + nx * (y + ny * z);
    // 1. read
    let mut v = vec![AIR; nn];
    for cz in c0.z..c1.z {
        for cy in c0.y..c1.y {
            for cx in c0.x..c1.x {
                let c = IVec3::new(cx, cy, cz);
                let ch = w.chunks.get(&c);
                let b = (c - c0) * CH;
                for lz in 0..CH {
                    for ly in 0..CH {
                        for lx in 0..CH {
                            let vx = match ch {
                                Some(ch) => ch.v[crate::voxel::lidx(lx, ly, lz)],
                                None => w.get(c * CH + IVec3::new(lx, ly, lz)),
                            };
                            v[gi((b.x + lx) as usize, (b.y + ly) as usize, (b.z + lz) as usize)] = vx;
                        }
                    }
                }
            }
        }
    }
    // 2. distance band: exact on the terrain ramp, seeded across solid/air faces, chamfered outwards
    let solid: Vec<bool> = v.iter().map(|x| x.solid()).collect();
    let mut dist = vec![f32::INFINITY; nn];
    let mut fixed = vec![false; nn];
    let mut src: Vec<(u8, bool)> = vec![(ea_voxel::SOIL, false); nn];
    let mut counts: HashMap<(u8, bool), HashMap<u8, u32>> = HashMap::new();
    for i in 0..nn {
        let x = v[i];
        let f = family(x.mat);
        if f != Family::Air {
            src[i] = (wp_to_ea(x.mat), f == Family::Building);
            if solid[i] {
                *counts.entry(src[i]).or_default().entry(x.mat).or_default() += 1;
            }
        }
        if f == Family::Terrain && x.den > 0 && x.den < 255 {
            dist[i] = ramp_sdf(x.den).abs();
            fixed[i] = true;
        }
    }
    let h = VOXEL;
    for z in 0..nz {
        for y in 0..ny {
            for x in 0..nx {
                let i = gi(x, y, z);
                if fixed[i] {
                    continue;
                }
                let nb = [
                    (x > 0).then(|| i - 1),
                    (x + 1 < nx).then(|| i + 1),
                    (y > 0).then(|| i - nx),
                    (y + 1 < ny).then(|| i + nx),
                    (z > 0).then(|| i - nx * ny),
                    (z + 1 < nz).then(|| i + nx * ny),
                ];
                for j in nb.into_iter().flatten() {
                    if solid[j] != solid[i] {
                        let cand = if fixed[j] { (h - dist[j]).clamp(0.0, h) } else { h * 0.5 };
                        if cand < dist[i] {
                            dist[i] = cand;
                            if !solid[i] {
                                src[i] = src[j];
                            }
                        }
                    }
                }
            }
        }
    }
    let mut offs: Vec<(i32, i32, i32, f32)> = vec![];
    for dz in -1..=1i32 {
        for dy in -1..=1i32 {
            for dx in -1..=1i32 {
                let before = dz < 0 || (dz == 0 && dy < 0) || (dz == 0 && dy == 0 && dx < 0);
                if before {
                    offs.push((dx, dy, dz, h * ((dx * dx + dy * dy + dz * dz) as f32).sqrt()));
                }
            }
        }
    }
    for pass in 0..2 {
        let sgn = if pass == 0 { 1 } else { -1 };
        for zz in 0..nz {
            let z = if pass == 0 { zz } else { nz - 1 - zz };
            for yy in 0..ny {
                let y = if pass == 0 { yy } else { ny - 1 - yy };
                for xx in 0..nx {
                    let x = if pass == 0 { xx } else { nx - 1 - xx };
                    let i = gi(x, y, z);
                    if fixed[i] {
                        continue;
                    }
                    let (mut best, mut bs) = (dist[i], src[i]);
                    for &(dx, dy, dz, wgt) in &offs {
                        let (jx, jy, jz) = (x as i32 + dx * sgn, y as i32 + dy * sgn, z as i32 + dz * sgn);
                        if jx < 0 || jy < 0 || jz < 0 || jx >= nx as i32 || jy >= ny as i32 || jz >= nz as i32 {
                            continue;
                        }
                        let j = gi(jx as usize, jy as usize, jz as usize);
                        if solid[j] == solid[i] && dist[j] + wgt < best {
                            best = dist[j] + wgt;
                            if !solid[i] {
                                bs = src[j];
                            }
                        }
                    }
                    dist[i] = best;
                    src[i] = bs;
                }
            }
        }
    }
    // 3. EA chunks
    let mut ea = ea_voxel::World { chunks: HashMap::new(), dirty: Default::default(), min: c0, max: c1, height: air_height };
    let cn = (CH * CH * CH) as usize;
    for cz in c0.z..c1.z {
        for cy in c0.y..c1.y {
            for cx in c0.x..c1.x {
                let c = IVec3::new(cx, cy, cz);
                let mut ch = ea_voxel::Chunk { sdf: vec![0; cn], mat: vec![0; cn], build: vec![0; cn] };
                let b = (c - c0) * CH;
                for lz in 0..CH {
                    for ly in 0..CH {
                        for lx in 0..CH {
                            let i = gi((b.x + lx) as usize, (b.y + ly) as usize, (b.z + lz) as usize);
                            let d = dist[i].min(BAND);
                            let k = (lx + CH * (ly + CH * lz)) as usize;
                            ch.sdf[k] = quant(if solid[i] { -d } else { d }, solid[i]) as i8;
                            ch.mat[k] = src[i].0;
                            ch.build[k] = src[i].1 as u8;
                        }
                    }
                }
                ea.chunks.insert(c, ch);
            }
        }
    }
    let dom = Dominant(
        counts.into_iter().filter_map(|(k, m)| m.into_iter().max_by_key(|(id, n)| (*n, *id)).map(|(id, _)| (k, id))).collect(),
    );
    Region { ea, dom }
}

// ---------------------------------------------------------------- ops

/// Kinds whose fragments fall (rapier settle) and so need the ground and a margin in the copy.
fn physics_kind(k: &RuinKind) -> bool {
    matches!(
        k,
        RuinKind::Break { .. }
            | RuinKind::Collapse { .. }
            | RuinKind::Settle
            | RuinKind::SmoothBreak { .. }
            | RuinKind::ColumnTopple { .. }
            | RuinKind::ArchCollapse
            | RuinKind::FloorHole
            | RuinKind::RoofCaveIn
            | RuinKind::Rubble
            | RuinKind::Breach { .. }
            | RuinKind::Crumble
    )
}

/// Builds the op for a RUIN hotbar tool at an aim point (WP metres) on a face with normal `n`.
pub fn op_for(tool: &str, at: Vec3, n: Vec3, cam_fwd: Vec3, cam_right: Vec3, radius: f32, strength: f32, seed: u32) -> Option<RuinOp> {
    let s = strength;
    let fh = Vec3::new(cam_fwd.x, 0.0, cam_fwd.z).normalize_or(Vec3::X);
    // EverAfter editor convention: fracture plane normal in the surface, across the view
    let fracture = cam_right.cross(n).normalize_or(Vec3::Y).cross(n).normalize_or(Vec3::X);
    let nh = Vec3::new(n.x, 0.0, n.z);
    let wall_n = if nh.length() > 0.2 { nh.normalize() } else { -fh };
    let i = RUIN_TOOLS.iter().position(|(name, _)| *name == tool)?;
    let kind = match i {
        0 => RuinKind::Chip,
        1 => RuinKind::Crack { dir: cam_right.cross(n).normalize_or(Vec3::Y).to_array(), depth: 0.4 + s * 0.8 },
        2 => RuinKind::Crumble,
        3 => RuinKind::Erode,
        4 => RuinKind::Break { normal: fracture.to_array(), simulate: true },
        // on a wall face: EverAfter preset style (face normal + 0.8 up) so the cut piece slides off outwards
        5 => RuinKind::Collapse { normal: if n.y.abs() < 0.5 { (wall_n + Vec3::Y * 0.8).normalize() } else { fracture }.to_array() },
        6 => RuinKind::Breach { normal: wall_n.to_array() },
        7 => RuinKind::Rubble,
        8 => RuinKind::Sag { drop: 0.4 + 1.2 * s },
        9 => RuinKind::Sunk { level: at.y + 0.4 + s * 0.8, depth: 0.25 + s * 0.5, tilt: [0.0, 0.0] },
        10 => RuinKind::SmoothBreak { normal: fracture.to_array() },
        11 => RuinKind::Settle,
        12 => RuinKind::ColumnTopple { dir: fh.to_array() },
        13 => RuinKind::ArchCollapse,
        14 => RuinKind::StairBreak { dir: fh.to_array() },
        15 => RuinKind::FloorHole,
        16 => RuinKind::RoofCaveIn,
        17 => RuinKind::WallLean { dir: (-wall_n).to_array(), angle: 6.0 + 12.0 * s },
        // overlays: creep steps cover the brush (2 voxels a metre) plus slack
        18 => RuinKind::Moss { steps: (radius / VOXEL * 2.5) as u32 + 6 },
        19 => RuinKind::Scorch,
        20 => RuinKind::Blood { dir: cam_fwd.normalize_or(Vec3::NEG_Y).to_array() },
        21 => RuinKind::Flood { level: at.y },
        22 => RuinKind::Frost,
        23 => RuinKind::Rot { steps: (radius / VOXEL * 2.5) as u32 + 6 },
        _ => RuinKind::Algae { level: None },
    };
    Some(RuinOp { kind, at: at.to_array(), radius: radius.clamp(0.5, 12.0), strength: s.clamp(0.0, 1.0), seed })
}

/// Lowest solid voxel top (m) found scanning down from `y0` in a few columns around `c` (WP metres).
fn ground_below(w: &World, c: Vec3, y0: f32, spread: f32) -> f32 {
    let mut g = f32::MAX;
    for (dx, dz) in [(0.0, 0.0), (spread, 0.0), (-spread, 0.0), (0.0, spread), (0.0, -spread)] {
        let (x, z) = (((c.x + dx) / VOXEL).floor() as i32, ((c.z + dz) / VOXEL).floor() as i32);
        let top = (y0 / VOXEL).floor() as i32;
        for y in (top - 128..=top).rev() {
            if y < 0 {
                break;
            }
            if w.get(IVec3::new(x, y, z)).solid() {
                g = g.min((y + 1) as f32 * VOXEL);
                break;
            }
        }
    }
    if g == f32::MAX { y0 - 8.0 } else { g }
}

/// Runs one ruin op on the World Planner world. `dry` = compute only (no write-back, empty edit).
/// Geometry only: overlays start empty and are dropped (shots demo, tests).
pub fn apply_op(w: &mut World, op: &RuinOp, dry: bool) -> Applied {
    apply_inner(w, None, op, dry)
}

/// `apply_op` with the overlay store: EverAfter's context (damage, moss, soot, stains) is seeded from it for
/// the copied box, and the patch's overlay changes and decals go back into it (and into `Applied::overlay`).
pub fn apply_op_ov(w: &mut World, ov: &mut Overlays, op: &RuinOp, dry: bool) -> Applied {
    apply_inner(w, Some(ov), op, dry)
}

/// Store cells of the voxel box [lo, hi) as an EverAfter context (same grid index).
fn seed_ctx(ov: &Overlays, lo: IVec3, hi: IVec3) -> ea_ruin::Ctx {
    let mut ctx = ea_ruin::Ctx::default();
    for (iv, c) in ov.cells_in(lo, hi) {
        let f = |v: u8| v as f32 / 255.0;
        if c[ov::DAMAGE] > 0 {
            ctx.damage.insert(iv);
        }
        if c[ov::MOSS] > 0 {
            ctx.moss.insert(iv, f(c[ov::MOSS]));
        }
        if c[ov::SOOT] > 0 {
            ctx.soot.insert(iv, f(c[ov::SOOT]));
        }
        for l in 0..ea_ruin::stains::N_LAYERS {
            if c[ov::BLOOD + l] > 0 {
                ctx.stains[l].insert(iv, f(c[ov::BLOOD + l]));
            }
        }
    }
    ctx
}

/// Patch overlays -> store cells (u8) and WP-space decals; a Flood also leaves its tide record.
fn write_overlays(ov: &mut Overlays, op: &RuinOp, patch: &ea_ruin::Patch) -> crate::overlay::ODiff {
    let mut cells: HashMap<IVec3, ov::Cell> = HashMap::new();
    let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    {
        let store: &Overlays = ov;
        let mut put = |iv: IVec3, ch: usize, v: u8| {
            let e = cells.entry(iv).or_insert_with(|| store.get(iv));
            e[ch] = e[ch].max(v);
        };
        for (iv, _, n) in &patch.moss {
            put(*iv, ov::MOSS, q(*n));
        }
        for (iv, _, n) in &patch.soot {
            put(*iv, ov::SOOT, q(*n));
        }
        for (l, iv, _, n) in &patch.stains {
            put(*iv, ov::BLOOD + *l as usize, q(*n));
        }
        for iv in &patch.damaged {
            put(*iv, ov::DAMAGE, 255);
        }
    }
    let mut decals: Vec<ov::Decal> = patch
        .decals
        .iter()
        .filter(|d| d.pts.len() >= 2)
        .map(|d| ov::Decal { kind: d.kind as u8, pts: d.pts.iter().map(|p| Vec3::from(*p) + Vec3::splat(OFF)).collect(), normal: Vec3::from(d.normal), width: d.width })
        .collect();
    if let RuinKind::Flood { level } = op.kind {
        if patch.stains.iter().any(|s| s.0 == ea_ruin::stains::Layer::Water) {
            decals.push(ov::Decal { kind: ov::TIDE, pts: vec![Vec3::new(op.at[0], level, op.at[2])], normal: Vec3::Y, width: op.radius });
        }
    }
    ov.write(cells, decals)
}

fn apply_inner(w: &mut World, mut ov: Option<&mut Overlays>, op: &RuinOp, dry: bool) -> Applied {
    let t0 = std::time::Instant::now();
    let mut eo = op.clone();
    eo.at = (Vec3::from(op.at) - Vec3::splat(OFF)).to_array();
    match &mut eo.kind {
        RuinKind::Sunk { level, .. } | RuinKind::Flood { level } | RuinKind::Algae { level: Some(level) } => *level -= OFF,
        _ => {}
    }
    let c = Vec3::from(op.at);
    let r = op.radius.clamp(0.5, 12.0);
    let phys = physics_kind(&op.kind);
    let reach = 2.5 * r + if phys { 8.0 } else { 3.0 };
    let top = c.y + 2.0 * r + 8.0;
    let mut bot = c.y - 2.0 * r - 3.0;
    if phys {
        bot = bot.min(ground_below(w, c, c.y - r * 0.5, r + 3.0) - 8.0);
    }
    let lo = IVec3::new(((c.x - reach) / VOXEL).floor() as i32, (bot / VOXEL).floor() as i32, ((c.z - reach) / VOXEL).floor() as i32);
    let hi = IVec3::new(((c.x + reach) / VOXEL).floor() as i32, (top / VOXEL).floor() as i32, ((c.z + reach) / VOXEL).floor() as i32);
    let c0 = lo.div_euclid(IVec3::splat(CH));
    let c1 = hi.div_euclid(IVec3::splat(CH)) + IVec3::ONE;
    if !dry {
        // real terrain (not the coarse fallback) where the op writes most
        let core = (r * 1.5 + 2.0) / VOXEL;
        let cv = (c / VOXEL).floor().as_ivec3();
        w.ensure(cv - IVec3::splat(core as i32), cv + IVec3::splat(core as i32));
    }
    let mut reg = copy_in(w, c0, c1);
    let ctx = match ov.as_deref() {
        Some(o) => seed_ctx(o, c0 * CH, c1 * CH),
        None => ea_ruin::Ctx::default(),
    };
    let (patch, res) = ea_ruin::apply(&mut reg.ea, &eo, &ctx);
    let mut out = Applied {
        fragments: res.fragments.len(),
        settled: res.settled.len(),
        debris: res.debris.iter().map(|d| ea_ruin::Debris { pos: d.pos + Vec3::splat(OFF), ..d.clone() }).collect(),
        overlays: patch.moss.len() + patch.soot.len() + patch.stains.len() + patch.decals.len(),
        ..Default::default()
    };
    out.settled_y = res.settled.iter().map(|s| s.centroid.y + OFF).collect();
    write_back(w, &reg, &patch.cells, dry, &mut out);
    land_debris(w, &mut out);
    if let (Some(o), false) = (ov.as_deref_mut(), dry) {
        out.overlay = write_overlays(o, op, &patch);
    }
    out.ms = t0.elapsed().as_secs_f32() * 1000.0;
    out
}

/// Writes EverAfter cell changes (iv, old, new) back as World Planner voxels: rubble support rule, material
/// mapping (`back`). Shared by single ops (`apply_inner`) and Ruin Area runs (`apply_area`, net change per cell).
fn write_back(w: &mut World, reg: &Region, cells: &[(IVec3, [u8; 3], [u8; 3])], dry: bool, out: &mut Applied) {
    // Rubble support rule (bridge-side): EverAfter drops spilled rubble on the first surface below it, which
    // can be a wall top; its wide soil apron then hangs in the air. New loose (non-build) solid cells must
    // rest on a contiguous solid column down to what stood before the op, else they are skipped; rubble that
    // rests on masonry is written as masonry rubble (Building family, rubble stone) instead of terrain.
    let patched: HashMap<IVec3, [u8; 3]> = cells.iter().map(|(iv, o, _)| (*iv, *o)).collect();
    let was = |u: IVec3| patched.get(&u).copied().or_else(|| reg.ea.raw_voxel(u));
    let now_solid = |u: IVec3| reg.ea.raw_voxel(u).is_some_and(|r| (r[0] as i8) < 0);
    let support = |iv: IVec3| -> Option<bool> {
        for k in 1..=48 {
            let u = iv - IVec3::Y * k;
            if !now_solid(u) {
                return None;
            }
            if let Some(o) = was(u).filter(|o| (o[0] as i8) < 0) {
                return Some(o[2] != 0);
            }
        }
        Some(false)
    };
    for (iv, old, new) in cells {
        if old == new || iv.y < 0 {
            continue;
        }
        let mut new = *new;
        let mut on_masonry = false;
        if (new[0] as i8) < 0 && (old[0] as i8) >= 0 && new[2] == 0 {
            match support(*iv) {
                None => {
                    out.dropped += 1;
                    continue;
                }
                Some(true) => {
                    new[2] = 1;
                    on_masonry = true;
                }
                Some(false) => {}
            }
        }
        out.cells += 1;
        if dry {
            continue;
        }
        let cur = w.get(*iv);
        let mut nv = back(cur, *old, new, &reg.dom);
        if on_masonry && !matches!(new[1], 7 | 8) {
            nv.mat = 10; // rubble stone
        }
        if nv != cur {
            let prev = w.set(*iv, nv);
            out.edit.push((*iv, prev));
        }
    }
}

/// Phase timings of one Ruin Area run (ms) and its size.
#[derive(Default, Clone, Debug)]
pub struct AreaTimes {
    pub copy: f32,
    pub expand: f32,
    pub ops: f32,
    pub write: f32,
    pub total: f32,
    pub n_ops: usize,
    pub chunks: usize,
}

/// An EverAfter-space op back in World Planner metres (only `write_overlays` needs it: Flood tide record).
fn wp_op(eo: &RuinOp) -> RuinOp {
    let mut o = eo.clone();
    o.at = (Vec3::from(eo.at) + Vec3::splat(OFF)).to_array();
    match &mut o.kind {
        RuinKind::Sunk { level, .. } | RuinKind::Flood { level } | RuinKind::Algae { level: Some(level) } => *level += OFF,
        _ => {}
    }
    o
}

/// Ruin Area, step 1 (main thread): the area box [lo, hi] (WP metres) plus 6 m around it and the ground below is
/// copied ONCE into an EverAfter world, with the overlay context seeded from the store.
pub struct AreaJob {
    reg: Region,
    ctx: ea_ruin::Ctx,
    lo: Vec3,
    hi: Vec3,
    tm: AreaTimes,
    t0: std::time::Instant,
}

/// Ruin Area, step 2 result: the patched copy, first old byte per changed cell, every op's patch, counts.
pub struct AreaDone {
    reg: Region,
    first: HashMap<IVec3, [u8; 3]>,
    patches: Vec<(RuinOp, ea_ruin::Patch)>,
    out: Applied,
    tm: AreaTimes,
    t0: std::time::Instant,
}

fn since(t: std::time::Instant) -> f32 {
    t.elapsed().as_secs_f32() * 1000.0
}

pub fn area_begin(w: &mut World, ov: &Overlays, lo: Vec3, hi: Vec3, dry: bool) -> AreaJob {
    let t0 = std::time::Instant::now();
    let mut tm = AreaTimes::default();
    let (lo, hi) = (lo.min(hi), lo.max(hi));
    let c = (lo + hi) * 0.5;
    let ground = ground_below(w, c, lo.y + 1.0, ((hi.x - lo.x).max(hi.z - lo.z) * 0.5).max(1.0));
    let m = 6.0;
    let vlo = IVec3::new(((lo.x - m) / VOXEL).floor() as i32, ((lo.y.min(ground) - 8.0) / VOXEL).floor() as i32, ((lo.z - m) / VOXEL).floor() as i32);
    let vhi = IVec3::new(((hi.x + m) / VOXEL).floor() as i32, ((hi.y + 8.0) / VOXEL).floor() as i32, ((hi.z + m) / VOXEL).floor() as i32);
    let c0 = vlo.div_euclid(IVec3::splat(CH));
    let c1 = vhi.div_euclid(IVec3::splat(CH)) + IVec3::ONE;
    let n = c1 - c0;
    tm.chunks = (n.x * n.y * n.z) as usize;
    if !dry {
        w.ensure(vlo, vhi);
    }
    let reg = copy_in(w, c0, c1);
    let ctx = seed_ctx(ov, c0 * CH, c1 * CH);
    tm.copy = since(t0);
    AreaJob { reg, ctx, lo, hi, tm, t0 }
}

impl AreaJob {
    /// Step 2 (any thread): `expand` turns the copy and the box (EverAfter metres) into ops; every op runs on the
    /// same copy with a shared context (each op sees the damage / moss / soot / stains of the ones before it, as
    /// `RuinStack::redo_side` does).
    pub fn run(self, expand: impl FnOnce(&ea_voxel::World, Vec3, Vec3) -> Vec<RuinOp>) -> AreaDone {
        let AreaJob { mut reg, mut ctx, lo, hi, mut tm, t0 } = self;
        let t1 = std::time::Instant::now();
        let ops = expand(&reg.ea, lo - Vec3::splat(OFF), hi - Vec3::splat(OFF));
        tm.n_ops = ops.len();
        tm.expand = since(t1);
        let t2 = std::time::Instant::now();
        let mut out = Applied::default();
        let mut first: HashMap<IVec3, [u8; 3]> = HashMap::new();
        let mut patches = Vec::with_capacity(ops.len());
        for eo in ops {
            let (patch, res) = ea_ruin::apply(&mut reg.ea, &eo, &ctx);
            for (iv, o, _) in &patch.cells {
                first.entry(*iv).or_insert(*o);
            }
            out.fragments += res.fragments.len();
            out.settled += res.settled.len();
            out.settled_y.extend(res.settled.iter().map(|s| s.centroid.y + OFF));
            out.debris.extend(res.debris.iter().map(|d| ea_ruin::Debris { pos: d.pos + Vec3::splat(OFF), ..d.clone() }));
            out.overlays += patch.moss.len() + patch.soot.len() + patch.stains.len() + patch.decals.len();
            ctx.damage.extend(patch.damaged.iter().copied());
            for (iv, _, v) in &patch.moss {
                ctx.moss.insert(*iv, *v);
            }
            for (iv, _, v) in &patch.soot {
                ctx.soot.insert(*iv, *v);
            }
            for (l, iv, _, v) in &patch.stains {
                ctx.stains[*l as usize].insert(*iv, *v);
            }
            patches.push((wp_op(&eo), patch));
        }
        tm.ops = since(t2);
        AreaDone { reg, first, patches, out, tm, t0 }
    }
}

/// Step 3 (main thread): overlay diffs in op order (concatenated; undo replays them in reverse) and the net voxel
/// change per cell (first old -> final) written back once. One `Applied` = one `Step`.
pub fn area_finish(w: &mut World, ov: &mut Overlays, done: AreaDone, dry: bool) -> (Applied, AreaTimes) {
    let AreaDone { reg, first, mut patches, mut out, mut tm, t0 } = done;
    let t3 = std::time::Instant::now();
    // drawn decals (hairline / drip / blood drip / gouge) whose surface a later op of the run removed would hang in
    // the air: keep only those whose points all still lie within 0.4 m of the final surface
    for (_, patch) in patches.iter_mut() {
        patch.decals.retain(|d| !matches!(d.kind as u8, 0 | 1 | 2 | 10) || d.pts.iter().all(|p| reg.ea.sample(Vec3::from(*p)).abs() < 0.4));
    }
    if !dry {
        for (op, patch) in &patches {
            let d = write_overlays(ov, op, patch);
            out.overlay.cells.extend(d.cells);
            out.overlay.decals.extend(d.decals);
        }
    }
    let mut cells: Vec<(IVec3, [u8; 3], [u8; 3])> =
        first.into_iter().filter_map(|(iv, o)| reg.ea.raw_voxel(iv).filter(|v| *v != o).map(|v| (iv, o, v))).collect();
    cells.sort_by_key(|c| (c.0.y, c.0.z, c.0.x));
    write_back(w, &reg, &cells, dry, &mut out);
    land_debris(w, &mut out);
    tm.write = since(t3);
    tm.total = since(t0);
    out.ms = tm.total;
    (out, tm)
}

/// Ruin Area in one call (demo, tests): begin -> run -> finish on this thread.
pub fn apply_area(
    w: &mut World,
    ov: &mut Overlays,
    lo: Vec3,
    hi: Vec3,
    expand: impl FnOnce(&ea_voxel::World, Vec3, Vec3) -> Vec<RuinOp>,
    dry: bool,
) -> (Applied, AreaTimes) {
    let done = area_begin(w, ov, lo, hi, dry).run(expand);
    area_finish(w, ov, done, dry)
}

/// Clean brush (RMB with an overlay tool): the tool's channel fades to 0 under the brush; Blood also loses its
/// drip ribbons there (Flood keeps its tide record, it only draws where WATER is left). None = not an overlay tool
/// or nothing to clean.
pub fn clean(ov: &mut Overlays, short: &str, at: Vec3, r: f32) -> Option<crate::overlay::ODiff> {
    let blood = [ea_ruin::DecalKind::BloodDrip as u8];
    let (chans, kinds): (&[usize], &[u8]) = match short {
        "Moss" => (&[ov::MOSS], &[]),
        "Scorch" => (&[ov::SOOT], &[]),
        "Blood" => (&[ov::BLOOD], &blood),
        "Flood" => (&[ov::WATER], &[]),
        "Frost" => (&[ov::FROST], &[]),
        "Rot" => (&[ov::ROT], &[]),
        "Algae" => (&[ov::ALGAE], &[]),
        _ => return None,
    };
    let d = ov.clean(chans, kinds, at, r);
    (!d.is_empty()).then_some(d)
}

/// Debris stones are placed where they broke off, and later ops of a run (or settling) can remove what held them:
/// land each on the first solid voxel below it (up to 40 m; a stone buried in solid climbs at most 4 m), seated
/// 5 cm into the surface. Runs after the write-back, so it sees the final voxels.
fn land_debris(w: &World, a: &mut Applied) {
    for d in &mut a.debris {
        let v = (d.pos / VOXEL).floor().as_ivec3();
        let mut y = v.y;
        if w.solid(v) {
            while y < v.y + 8 && w.solid(IVec3::new(v.x, y + 1, v.z)) {
                y += 1;
            }
        } else {
            while y > v.y - 80 && y > 0 && !w.solid(IVec3::new(v.x, y - 1, v.z)) {
                y -= 1;
            }
            y -= 1;
        }
        d.pos.y = (y + 1) as f32 * VOXEL - 0.05;
    }
}

/// Undo step of an applied op: voxels, overlay diff, and its debris as rubble-stone props (EverAfter size kept
/// in the yaw, see `props::rubble_yaw`). The caller spawns `step.props`.
pub fn step_of(a: Applied, label: &str) -> crate::state::Step {
    let props = a.debris.iter().map(|d| (crate::props::RUBBLE, d.pos, crate::props::rubble_yaw(d.yaw.to_radians(), d.size))).collect();
    crate::state::Step { edit: a.edit, props, overlay: a.overlay, label: label.into(), ..Default::default() }
}

/// One-line result for the status bar.
pub fn summary(tool: &str, a: &Applied) -> String {
    let mut s = format!("{tool}: {} voxels in {:.0} ms", a.edit.len(), a.ms);
    if a.settled > 0 {
        s += &format!(", {} pieces settled", a.settled);
    }
    if a.fragments > 0 {
        s += &format!(", {} loose fragments", a.fragments);
    }
    if !a.debris.is_empty() {
        s += &format!(", {} debris stones", a.debris.len());
    }
    if !a.overlay.is_empty() {
        s += &format!(", {} overlay cells, {} decals", a.overlay.cells.len(), a.overlay.decals.len());
    } else if a.overlays > 0 {
        s += &format!(", {} overlay cells (dropped)", a.overlays);
    }
    s
}

// ---------------------------------------------------------------- demo (shots)

/// Building-voxel bounds (voxel coords) of a pasted kit's edit.
pub fn kit_bounds(w: &World, ed: &Edit) -> Option<(IVec3, IVec3)> {
    let mut b: Option<(IVec3, IVec3)> = None;
    for (p, _) in ed {
        let v = w.get(*p);
        if v.solid() && family(v.mat) == Family::Building {
            b = Some(match b { Some((lo, hi)) => (lo.min(*p), hi.max(*p)), None => (*p, *p) });
        }
    }
    b
}

/// Ground spots just outside each face of a kit's bounds (WP metres): (ground point, outward normal),
/// lowest first. Only columns whose first solid voxel from above the kit is terrain count.
fn outside_spots(w: &World, lo: Vec3, hi: Vec3, out: f32) -> Vec<(Vec3, Vec3)> {
    let c = (lo + hi) * 0.5;
    let mut v = vec![];
    for (n, p) in [
        (Vec3::X, Vec3::new(hi.x + out, 0.0, c.z)),
        (-Vec3::X, Vec3::new(lo.x - out, 0.0, c.z)),
        (Vec3::Z, Vec3::new(c.x, 0.0, hi.z + out)),
        (-Vec3::Z, Vec3::new(c.x, 0.0, lo.z - out)),
    ] {
        let (x, z) = ((p.x / VOXEL).floor() as i32, (p.z / VOXEL).floor() as i32);
        for y in ((lo.y / VOXEL) as i32 - 16..=(hi.y / VOXEL) as i32 + 4).rev() {
            let vx = w.get(IVec3::new(x, y, z));
            if vx.solid() {
                if family(vx.mat) == Family::Terrain {
                    v.push((Vec3::new(p.x, (y + 1) as f32 * VOXEL, p.z), n));
                }
                break;
            }
        }
    }
    v.sort_by(|a, b| a.0.y.total_cmp(&b.0.y));
    v
}

/// Scripted ruin ops on the demo hamlet kits (first instance of each name). Returns log lines.
pub fn demo(w: &mut World, kits: &[(&str, IVec3, IVec3)]) -> Vec<String> {
    let mut log = vec![];
    let find = |n: &str| kits.iter().find(|k| k.0 == n).map(|k| (k.1.as_vec3() * VOXEL, (k.2 + IVec3::ONE).as_vec3() * VOXEL));
    let run = |w: &mut World, label: &str, op: RuinOp, log: &mut Vec<String>| {
        let a = apply_op(w, &op, false);
        log.push(format!("ruin demo {label}: {} at {:?} r {:.1}", summary(label, &a), op.at, op.radius));
        a
    };
    let horiz = |lo: Vec3, hi: Vec3| {
        let e = hi - lo;
        if e.x < e.z { (Vec3::X, Vec3::Z, e.x, e.z) } else { (Vec3::Z, Vec3::X, e.z, e.x) }
    };
    if let Some((lo, hi)) = find("Curtain Wall") {
        let (thin, _, _, _) = horiz(lo, hi);
        let c = (lo + hi) * 0.5;
        let at = Vec3::new(c.x, hi.y - 1.6, c.z);
        run(w, "Breach", RuinOp { kind: RuinKind::Breach { normal: thin.to_array() }, at: at.to_array(), radius: 2.4, strength: 0.9, seed: 7101 }, &mut log);
    }
    if let Some((lo, hi)) = find("Ruined Watchtower") {
        // crumble the top of the face the wall_close camera sees (+x / -z), 0.25 m outside it, so the
        // spilled rubble drops down the face to the ground at the tower foot
        let half = ((hi.x - lo.x).max(hi.z - lo.z) * 0.5).clamp(1.5, 6.0);
        let mut spots = outside_spots(w, lo, hi, 0.25);
        spots.sort_by_key(|s| (s.1.dot(Vec3::new(6.5, 0.0, -7.5)) <= 0.0) as u8);
        if let Some(&(g, _)) = spots.first() {
            let at = Vec3::new(g.x, hi.y - 1.2, g.z);
            run(w, "Crumble", RuinOp { kind: RuinKind::Crumble, at: at.to_array(), radius: (half * 0.8).clamp(2.0, 4.0), strength: 0.95, seed: 7202 }, &mut log);
        }
    }
    if let Some((lo, hi)) = find("Gatehouse") {
        // rubble pile on open ground 2.5 m outside the gatehouse (lowest terrain spot)
        if let Some(&(g, _)) = outside_spots(w, lo, hi, 2.5).first() {
            run(w, "Rubble", RuinOp { kind: RuinKind::Rubble, at: (g + Vec3::Y * 0.3).to_array(), radius: 2.0, strength: 0.85, seed: 7303 }, &mut log);
        }
    }
    if let Some((lo, hi)) = find("Ruined Cathedral") {
        // Collapse drops only pieces fully inside its 2r box. Candidates: top of each face at 30 / 70 %,
        // cut plane = face normal + 0.8 up (EverAfter preset) so the piece slides off outwards. Dry-run each,
        // keep the one whose pieces fall furthest (count of pieces ending > 2.5 m below the brush).
        let r = 2.6;
        let mut best: Option<(RuinOp, (usize, usize))> = None;
        let mut k = 0;
        for n in [Vec3::X, -Vec3::X, Vec3::Z, -Vec3::Z] {
            for f in [0.3f32, 0.7] {
                let face = Vec3::new(if n.x > 0.0 { hi.x } else if n.x < 0.0 { lo.x } else { 0.0 }, 0.0, if n.z > 0.0 { hi.z } else if n.z < 0.0 { lo.z } else { 0.0 });
                let along = lo + (hi - lo) * f;
                let p = Vec3::new(if n.x != 0.0 { face.x } else { along.x }, 0.0, if n.z != 0.0 { face.z } else { along.z }) - n * 0.6;
                let (x, z) = ((p.x / VOXEL).floor() as i32, (p.z / VOXEL).floor() as i32);
                let top = ((lo.y / VOXEL) as i32..=(hi.y / VOXEL) as i32).rev().find(|y| {
                    let v = w.get(IVec3::new(x, *y, z));
                    v.solid() && family(v.mat) == Family::Building
                });
                let Some(ty) = top else { continue };
                let at = Vec3::new(p.x, (ty + 1) as f32 * VOXEL - r * 0.7, p.z);
                let op = RuinOp { kind: RuinKind::Collapse { normal: (n + Vec3::Y * 0.8).normalize().to_array() }, at: at.to_array(), radius: r, strength: 0.9, seed: 7404 + k };
                k += 1;
                let a = apply_op(w, &op, true);
                let score = (a.settled_y.iter().filter(|y| **y < at.y - 2.5).count(), a.settled);
                if score > best.as_ref().map(|b| b.1).unwrap_or((0, 0)) {
                    best = Some((op, score));
                }
            }
        }
        match best {
            Some((op, _)) => {
                run(w, "Collapse", op, &mut log);
            }
            None => {
                let c = (lo + hi) * 0.5;
                let at = Vec3::new(hi.x - 1.5, hi.y - 2.0, c.z);
                log.push("ruin demo: no free-standing cathedral part for Collapse, crumbling a top corner".into());
                run(w, "Crumble", RuinOp { kind: RuinKind::Crumble, at: at.to_array(), radius: 3.5, strength: 0.9, seed: 7505 }, &mut log);
            }
        }
    }
    log
}

#[allow(clippy::too_many_arguments)]
fn demo_run(w: &mut World, ov: &mut Overlays, label: &str, kind: RuinKind, at: Vec3, radius: f32, strength: f32, seed: u32, log: &mut Vec<String>) {
    let op = RuinOp { kind, at: at.to_array(), radius, strength, seed };
    let a = apply_op_ov(w, ov, &op, false);
    log.push(format!("overlay demo {label}: {} at [{:.1}, {:.1}, {:.1}] r {radius:.1}", summary(label, &a), at.x, at.y, at.z));
    let st = step_of(a, label);
    ov.pending.extend(st.props.iter().copied());
}

/// Scripted overlay ops for the shots (after `demo`, through the store): moss up the watchtower base (on an
/// eroded foot, so it creeps from the damage) and the castle keep, rime on the keep top, scarlet rot at the
/// cathedral foot, scorch on the gatehouse, a hairline crack in the curtain wall, flood tide lines on the
/// lowest village houses along the walk view, blood in the crypt corridor. Debris -> `ov.pending`.
pub fn demo_overlays(w: &mut World, ov: &mut Overlays, kits: &[(&str, IVec3, IVec3)], village: &Edit, walk: (Vec3, Vec3), crypt: (Vec3, Vec3)) -> Vec<String> {
    let mut log = vec![];
    let find = |n: &str| kits.iter().find(|k| k.0 == n).map(|k| (k.1.as_vec3() * VOXEL, (k.2 + IVec3::ONE).as_vec3() * VOXEL));
    if let Some((lo, hi)) = find("Ruined Watchtower") {
        let mut spots = outside_spots(w, lo, hi, 0.25);
        spots.sort_by_key(|s| (s.1.dot(Vec3::new(6.5, 0.0, -7.5)) <= 0.0) as u8);
        for (i, &(g, n)) in spots.iter().take(2).enumerate() {
            demo_run(w, ov, "Erode", RuinKind::Erode, g + Vec3::Y * 1.0 - n * 0.3, 1.8, 0.5, 8101 + i as u32, &mut log);
            demo_run(w, ov, "Moss", RuinKind::Moss { steps: 34 }, g + Vec3::Y * 0.6, 3.4, 1.0, 8111 + i as u32, &mut log);
        }
    }
    let lake = w.base.as_ref().map(|g| g.lake_level).unwrap_or(f32::MIN);
    if let Some((lo, hi)) = find("Castle Keep") {
        // the keep stands in the lake: algae band at the waterline, flood tide lines above it, moss on dry feet
        for (i, &(g, _)) in outside_spots(w, lo, hi, 0.3).iter().take(2).enumerate() {
            if g.y < lake + 0.3 {
                let wl = Vec3::new(g.x, lake, g.z);
                demo_run(w, ov, "Algae", RuinKind::Algae { level: Some(lake + 0.2) }, wl, 4.5, 1.0, 8121 + i as u32, &mut log);
                demo_run(w, ov, "Flood", RuinKind::Flood { level: lake + 1.0 }, wl + Vec3::Y, 5.0, 1.0, 8123 + i as u32, &mut log);
            } else {
                demo_run(w, ov, "Moss", RuinKind::Moss { steps: 34 }, g + Vec3::Y * 0.6, 3.8, 1.0, 8121 + i as u32, &mut log);
            }
        }
        let c = (lo + hi) * 0.5;
        demo_run(w, ov, "Frost", RuinKind::Frost, Vec3::new(c.x, hi.y - 0.8, c.z), ((hi.x - lo.x).max(hi.z - lo.z) * 0.6).clamp(3.0, 8.0), 1.0, 8131, &mut log);
    }
    if let Some((lo, hi)) = find("Ruined Cathedral") {
        if let Some(&(g, _)) = outside_spots(w, lo, hi, 0.3).first() {
            demo_run(w, ov, "Rot", RuinKind::Rot { steps: 30 }, g + Vec3::Y * 0.5, 3.2, 1.0, 8141, &mut log);
        }
    }
    if let Some((lo, hi)) = find("Gatehouse") {
        // fire seats at the foot of the two faces turned most to the hamlet (the hamlet view), soot licks up
        let hub = kits.iter().map(|k| (k.1 + k.2).as_vec3() * 0.5 * VOXEL).sum::<Vec3>() / kits.len().max(1) as f32;
        let to_hub = hub - (lo + hi) * 0.5;
        let mut spots = outside_spots(w, lo, hi, 0.4);
        spots.sort_by(|a, b| b.1.dot(to_hub).total_cmp(&a.1.dot(to_hub)));
        for (i, &(g, n)) in spots.iter().take(2).enumerate() {
            demo_run(w, ov, "Scorch", RuinKind::Scorch, g + Vec3::Y * 0.7 - n * 0.2, 2.6, 1.0, 8151 + i as u32, &mut log);
        }
    }
    if let Some((lo, hi)) = find("Curtain Wall") {
        if let Some(&(g, n)) = outside_spots(w, lo, hi, 0.25).first() {
            demo_run(w, ov, "Crack", RuinKind::Crack { dir: [0.15, 1.0, 0.0], depth: 0.9 }, g + Vec3::Y * 2.4 - n * 0.3, 1.8, 0.9, 8161, &mut log);
        }
    }
    // village: building voxels of the scatter in 8 m buckets = houses; the six nearest the walk view's sight
    // line, lowest ground (nearest the water) first, get a flood 1.1 m up their walls
    let mut b: HashMap<(i32, i32), (usize, Vec3)> = HashMap::new();
    for (p, _) in village {
        let v = w.get(*p);
        if v.solid() && family(v.mat) == Family::Building {
            let e = b.entry((p.x.div_euclid(16), p.z.div_euclid(16))).or_insert((0, Vec3::ZERO));
            e.0 += 1;
            e.1 += (p.as_vec3() + 0.5) * VOXEL;
        }
    }
    let ground = |w: &World, p: Vec3| w.base.as_ref().map(|g| g.height(p.x, p.z)).unwrap_or(p.y);
    let (e0, e1) = walk;
    let line_d = |p: Vec3| {
        let (a, d) = (Vec2::new(e0.x, e0.z), Vec2::new(e1.x - e0.x, e1.z - e0.z));
        let q = Vec2::new(p.x, p.z) - a;
        let t = (q.dot(d) / d.length_squared().max(1e-4)).clamp(0.0, 1.4);
        (q - d * t).length()
    };
    let mut houses: Vec<Vec3> = b.values().filter(|e| e.0 > 120).map(|e| e.1 / e.0 as f32).collect();
    houses.sort_by(|a, b| line_d(*a).total_cmp(&line_d(*b)));
    houses.truncate(6);
    houses.sort_by(|a, b| ground(w, *a).total_cmp(&ground(w, *b)));
    for (i, c) in houses.iter().take(3).enumerate() {
        let lvl = ground(w, *c) + 1.1;
        demo_run(w, ov, "Flood", RuinKind::Flood { level: lvl }, Vec3::new(c.x, lvl, c.z), 6.0, 1.0, 8171 + i as u32, &mut log);
    }
    // crypt: two sprays across the corridor floor onto the walls (drips run down them)
    let (a, bb) = crypt;
    let f = (bb - a).normalize_or(Vec3::Z);
    let side = Vec3::new(-f.z, 0.0, f.x).normalize_or(Vec3::X);
    for (i, (t, s)) in [(0.1f32, 1.0f32), (0.24, -1.0)].into_iter().enumerate() {
        let c = a + (bb - a) * t;
        let fy = (0..16).map(|k| c.y - k as f32 * VOXEL).find(|y| w.get((Vec3::new(c.x, *y, c.z) / VOXEL).floor().as_ivec3()).solid()).unwrap_or(c.y - 1.5);
        let at = Vec3::new(c.x, (fy / VOXEL).floor() * VOXEL + VOXEL + 0.45, c.z) + side * s * 0.5;
        let dir = (f * 0.6 + side * s - Vec3::Y * 0.25).normalize();
        demo_run(w, ov, "Blood", RuinKind::Blood { dir: dir.to_array() }, at, 2.2, 1.0, 8181 + i as u32, &mut log);
    }
    log.push(format!("overlay demo: store {} cells, {} decals, {} debris stones", ov.cell_count(), ov.decal_count(), ov.pending.len()));
    log
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlay_ops_fill_store_and_undo() {
        let mut w = test_world();
        let mut ov = Overlays::default();
        let before = snapshot(&w);
        let run = |w: &mut World, ov: &mut Overlays, kind: RuinKind, at: Vec3, r: f32| apply_op_ov(w, ov, &RuinOp { kind, at: at.to_array(), radius: r, strength: 1.0, seed: 5 }, false);
        let m = run(&mut w, &mut ov, RuinKind::Moss { steps: 20 }, Vec3::new(12.4, 4.6, 12.0), 2.5);
        assert!(m.edit.is_empty() && m.overlay.cells.len() > 20, "moss cells {}", m.overlay.cells.len());
        let s = run(&mut w, &mut ov, RuinKind::Scorch, Vec3::new(12.4, 5.0, 12.0), 2.0);
        assert!(s.overlay.cells.iter().any(|c| c.2[ov::SOOT] > 100), "soot");
        let f = run(&mut w, &mut ov, RuinKind::Flood { level: 6.0 }, Vec3::new(10.0, 6.0, 12.0), 3.0);
        assert!(f.overlay.decals.iter().any(|d| d.1.kind == ov::TIDE && (d.1.pts[0].y - 6.0).abs() < 1e-4), "tide record");
        assert!(f.overlay.cells.iter().any(|c| c.2[ov::WATER] == 255), "tide line cells");
        let b = run(&mut w, &mut ov, RuinKind::Blood { dir: [1.0, -0.3, 0.0] }, Vec3::new(10.5, 5.0, 12.0), 2.0);
        assert!(b.overlay.cells.iter().any(|c| c.2[ov::BLOOD] > 100), "blood");
        // the second moss op is seeded with the first: it never lowers a cell
        let m2 = run(&mut w, &mut ov, RuinKind::Moss { steps: 20 }, Vec3::new(12.4, 4.6, 12.0), 2.5);
        assert!(m2.overlay.cells.iter().all(|c| c.2[ov::MOSS] >= c.1[ov::MOSS]));
        assert!(snapshot(&w) == before, "overlay ops never touch voxels");
        for d in [&m2.overlay, &b.overlay, &f.overlay, &s.overlay, &m.overlay] {
            ov.apply(d, false);
        }
        assert_eq!(ov.cell_count(), 0);
        assert_eq!(ov.decal_count(), 0);
        // a geometry op through the store leaves damage / hairline decals and its debris as props
        let c = run(&mut w, &mut ov, RuinKind::Crack { dir: [0.0, 1.0, 0.0], depth: 0.8 }, Vec3::new(12.1, 6.5, 12.0), 1.5);
        assert!(!c.edit.is_empty() && !c.overlay.is_empty(), "crack edit {} overlay {}", c.edit.len(), c.overlay.len());
        let st = step_of(c, "Crack");
        assert!(st.props.iter().all(|p| p.0 == crate::props::RUBBLE));
    }

    #[test]
    fn overlay_tools_build_ops() {
        for (name, _) in &RUIN_TOOLS[18..] {
            let op = op_for(name, Vec3::new(1.0, 2.0, 3.0), Vec3::Y, Vec3::NEG_Z, Vec3::X, 2.0, 0.7, 1).expect(name);
            if let RuinKind::Flood { level } = op.kind {
                assert_eq!(level, 2.0);
            }
        }
        assert!(matches!(op_for(RUIN_TOOLS[17].0, Vec3::ZERO, Vec3::X, Vec3::NEG_Z, Vec3::X, 2.0, 0.7, 1).unwrap().kind, RuinKind::WallLean { .. }));
    }

    /// Flat terrain (ramped surface at y = 4.1 m) plus a castle-stone wall 1 m thick, 8 m long, 6 m tall.
    fn test_world() -> World {
        let mut w = World::default();
        for z in 0..48 {
            for x in 0..48 {
                for y in 0..40 {
                    let yc = (y as f32 + 0.5) * VOXEL;
                    let dm = 4.1 - yc;
                    let den = (0.5 + dm / VOXEL).clamp(0.0, 1.0);
                    let v = if den <= 0.0 { AIR } else { Vox { mat: if dm > 1.0 { 3 } else { 1 }, den: (den * 255.0) as u8 } };
                    w.set_raw(IVec3::new(x, y, z), v);
                }
            }
        }
        for z in 16..32 {
            for x in 22..24 {
                for y in 8..20 {
                    w.set_raw(IVec3::new(x, y, z), Vox { mat: if y > 17 { 19 } else { 11 }, den: 255 });
                }
            }
        }
        w
    }

    fn snapshot(w: &World) -> Vec<Vox> {
        let mut v = vec![];
        for z in -8..56 {
            for y in -4..56 {
                for x in -8..56 {
                    v.push(w.get(IVec3::new(x, y, z)));
                }
            }
        }
        v
    }

    fn undo(w: &mut World, ed: &Edit) {
        for (p, v) in ed.iter().rev() {
            w.set(*p, *v);
        }
    }

    #[test]
    fn round_trip_is_exact() {
        let w = test_world();
        let reg = copy_in(&w, IVec3::new(-1, -1, -1), IVec3::new(3, 3, 3));
        let mut checked = 0;
        for z in -32..96 {
            for y in -32..96 {
                for x in -32..96 {
                    let iv = IVec3::new(x, y, z);
                    let cur = w.get(iv);
                    let raw = reg.ea.raw_voxel(iv).unwrap();
                    // sign agrees with WP solidity
                    assert_eq!((raw[0] as i8) < 0, cur.solid(), "sign at {iv}");
                    // untouched cell (old == new) maps back to the exact WP voxel
                    let b = back(cur, raw, raw, &reg.dom);
                    if cur.den >= 8 || cur == AIR {
                        assert_eq!(b, cur, "round trip at {iv}");
                    }
                    if cur.solid() {
                        assert_eq!(raw[1], wp_to_ea(cur.mat));
                        assert_eq!(raw[2] != 0, family(cur.mat) == Family::Building);
                    }
                    checked += 1;
                }
            }
        }
        assert!(checked > 0);
        // the band is a usable distance: wall core is deeper than its skin
        let core = reg.ea.get(IVec3::new(22, 12, 24)).0;
        assert!(core < 0.0);
        let far_air = reg.ea.get(IVec3::new(10, 30, 10)).0;
        assert!(far_air >= BAND * 0.99, "far air {far_air}");
        // a no-op patch writes nothing
        let mut w2 = test_world();
        let before = snapshot(&w2);
        let op = RuinOp { kind: RuinKind::Chip, at: [5.0, 18.0, 5.0], radius: 1.0, strength: 0.5, seed: 1 };
        let a = apply_op(&mut w2, &op, false); // brush in the air: nothing to chip
        assert!(a.edit.is_empty(), "air chip changed {}", a.edit.len());
        assert_eq!(snapshot(&w2), before);
    }

    #[test]
    fn density_mapping() {
        for den in 0..=255u8 {
            let d = ramp_sdf(den);
            let solid = den >= ISO;
            let back = sdf_den(d, solid);
            assert!((back as i32 - den as i32).abs() <= 1, "den {den} -> {d} -> {back}");
            assert_eq!(back >= ISO, solid);
        }
        assert_eq!(sdf_den(-0.001, true), ISO);
        assert_eq!(sdf_den(0.0, false), ISO - 1);
    }

    fn run_and_undo(kind: RuinKind, at: [f32; 3], radius: f32) -> usize {
        let mut w = test_world();
        let before = snapshot(&w);
        let op = RuinOp { kind, at, radius, strength: 0.9, seed: 42 };
        let a = apply_op(&mut w, &op, false);
        let n = a.edit.len();
        assert!(n > 0, "{:?} changed nothing", op.kind);
        assert_ne!(snapshot(&w), before);
        undo(&mut w, &a.edit);
        assert_eq!(snapshot(&w), before, "undo not exact");
        n
    }

    #[test]
    fn chip_wall_and_undo() {
        // aim at the wall's top edge (wall x 11..12 m, z 8..16 m, top 10 m)
        let n = run_and_undo(RuinKind::Chip, [12.0, 9.8, 12.0], 1.5);
        assert!(n > 3);
    }

    #[test]
    fn breach_wall_and_undo() {
        let mut w = test_world();
        let op = RuinOp { kind: RuinKind::Breach { normal: [1.0, 0.0, 0.0] }, at: [11.5, 8.5, 12.0], radius: 2.0, strength: 0.9, seed: 3 };
        let solid_before = (16..32).flat_map(|z| (8..20).map(move |y| (y, z))).filter(|(y, z)| w.get(IVec3::new(22, *y, *z)).solid()).count();
        let a = apply_op(&mut w, &op, false);
        let solid_after = (16..32).flat_map(|z| (8..20).map(move |y| (y, z))).filter(|(y, z)| w.get(IVec3::new(22, *y, *z)).solid()).count();
        assert!(solid_after + 8 < solid_before, "breach removed {} -> {}", solid_before, solid_after);
        let before = snapshot(&test_world());
        undo(&mut w, &a.edit);
        assert_eq!(snapshot(&w), before);
        // and through the generic helper
        run_and_undo(RuinKind::Breach { normal: [1.0, 0.0, 0.0] }, [11.5, 8.5, 12.0], 2.0);
    }

    #[test]
    fn collapse_settles_with_rapier_and_undo() {
        // free-standing pillar 1x1 m, 6 m tall: a collapse near its top drops the cap
        let mut w = test_world();
        for y in 8..20 {
            for z in 6..8 {
                for x in 6..8 {
                    w.set_raw(IVec3::new(x, y, z), Vox { mat: 12, den: 255 });
                }
            }
        }
        let before = snapshot(&w);
        let op = RuinOp { kind: RuinKind::Collapse { normal: [0.3, 1.0, 0.1] }, at: [3.5, 8.0, 3.5], radius: 1.5, strength: 0.9, seed: 9 };
        let a = apply_op(&mut w, &op, false);
        assert!(a.settled > 0, "nothing fell");
        assert!(!a.edit.is_empty());
        undo(&mut w, &a.edit);
        assert_eq!(snapshot(&w), before);
    }
}

#[cfg(test)]
mod land_tests {
    use super::*;

    /// A stone left in the air drops onto the first solid voxel below; one stuck inside the slab rises onto it.
    #[test]
    fn debris_lands_on_first_solid_below() {
        let mut w = World { chunks: Default::default(), dirty: Default::default(), edited: Default::default(), base: None, ..Default::default() };
        for x in 0..8 {
            for z in 0..8 {
                w.set_raw(IVec3::new(x, 3, z), Vox { mat: 11, den: 255 });
            }
        }
        let mut a = Applied::default();
        for y in [9.0, 1.8] {
            a.debris.push(ea_ruin::Debris { pos: Vec3::new(2.1, y, 2.2), size: 0.2, mat: 0, yaw: 0.0 });
        }
        land_debris(&w, &mut a);
        for d in &a.debris {
            assert!((d.pos.y - 1.95).abs() < 1e-4, "landed at {}", d.pos.y);
        }
    }
}
