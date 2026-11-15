//! Parametric structures (the STRUCTURES row): whole buildings generated to the size you drag,
//! in the kit style (our own designs). Each one is a hollow, enterable voxel building with real
//! wall thickness, timber floors with ladder hatches (the ladders come with it), a doorway on
//! the front (+z, turned to face you) and windows, so the dressers and the wall-top, opening
//! and ruin tools work on it like on anything built by hand. Crowns (conical roofs, spires,
//! battlements) come as architecture pieces fitted to the generated top. The Crag is terrain:
//! it is unioned into the ground rather than pasted.
//! Sizes are voxels (0.5 m): w across the front, d deep, h tall.

use crate::arch::Piece;
use crate::blueprint::Blueprint;
use crate::kits::{moss, ruin};
use crate::noise::{fbm2, rnd};
use crate::stamp::Edit;
use crate::voxel::{family, Family, Vox, World, AIR, VOXEL};
use bevy::math::{IVec3, Vec3};
use bevy::prelude::Resource;
use std::f32::consts::{PI, TAU};

const RUBBLE: u8 = 10;
const CASTLE: u8 = 11;
const LIME: u8 = 12;
const TIMBER: u8 = 13;
const OAK: u8 = 14;
const BRICK: u8 = 15;
const PLASTER: u8 = 16;
const TILE: u8 = 17;
const SLATE: u8 = 18;
const GRASS: u8 = 1;
const EARTH: u8 = 2;
const ROCK: u8 = 3;
const BASALT: u8 = 7;
const MOSSY: u8 = 8;

pub const STRUCTURES: [(&str, &str); 12] = [
    ("Tower", "Tower"),
    ("Square Tower", "SqTower"),
    ("Keep", "Keep"),
    ("House", "House"),
    ("House Row", "Row"),
    ("Chapel", "Chapel"),
    ("Wall Run", "Wall"),
    ("Gate Tower", "Gate"),
    ("Terrace", "Terrace"),
    ("Round Foundation", "RoundF"),
    ("Crag", "Crag"),
    // clicked along a path, not dragged (curtain.rs; main.rs builds it)
    ("Curtain Wall", "Curtain"),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Size {
    pub w: i32,
    pub d: i32,
    pub h: i32,
}

/// A generated structure: the voxels, the architecture pieces that go with them (relative to
/// the blueprint box, metres), and whether those include the crown (so a dresser's own roofs
/// and wall tops are left out).
pub struct Gen {
    pub bp: Blueprint,
    pub arch: Vec<Piece>,
    pub tops: bool,
    /// solid voxels (a big structure previews as its box, not a ghost mesh)
    pub solids: usize,
}

/// The STRUCTURES tool's state: the size, style and seed of the entry in hand (each entry
/// remembers its own), and a footprint drag in progress.
#[derive(Resource)]
pub struct GenTool {
    pub name: String,
    pub size: Size,
    /// the height was set by hand ([ ]); otherwise it follows the footprint
    pub h_set: bool,
    pub var: u8,
    pub seed: u32,
    pub start: Option<IVec3>,
    pub built: Option<Gen>,
    pub ver: u32,
    pub dirty: bool,
    saved: Vec<(String, Size, bool, u8)>,
}

impl Default for GenTool {
    fn default() -> Self {
        Self { name: String::new(), size: default_size("Tower"), h_set: false, var: 0, seed: 0x5eed_1234, start: None, built: None, ver: 0, dirty: true, saved: Vec::new() }
    }
}

impl GenTool {
    /// Takes up `name` (its own last size and style), keeping the one in hand for later.
    pub fn select(&mut self, name: &str) {
        if !self.name.is_empty() {
            let cur = (self.name.clone(), self.size, self.h_set, self.var);
            match self.saved.iter_mut().find(|s| s.0 == self.name) {
                Some(s) => *s = cur,
                None => self.saved.push(cur),
            }
        }
        self.name = name.to_string();
        (self.size, self.h_set, self.var) = match self.saved.iter().find(|s| s.0 == name) {
            Some(s) => (s.1, s.2, s.3),
            None => (default_size(name), false, 0),
        };
        self.start = None;
        self.dirty = true;
    }

    /// The structure at the current settings (regenerated when they change).
    pub fn current(&mut self) -> Option<&Gen> {
        if self.dirty {
            self.dirty = false;
            self.size = clamp(&self.name, self.size);
            self.built = generate(&self.name, self.size, self.var, self.seed);
            self.ver = self.ver.wrapping_add(1);
        }
        self.built.as_ref()
    }
}

pub fn variants(name: &str) -> &'static [&'static str] {
    match name {
        "Tower" => &["battlements", "conical roof", "spire", "broken crown"],
        "Square Tower" => &["battlements", "pyramid roof", "spire", "broken crown"],
        "Keep" => &["turrets with cones", "battlements", "broken crown"],
        "House" => &["half-timbered, gable front", "stone, eaves front", "ruined"],
        "House Row" => &["mixed street", "gables to the street", "abandoned (half ruined)"],
        "Chapel" => &["west tower and spire", "plain", "ruined"],
        "Wall Run" => &["battlements", "gate passage", "breached"],
        "Gate Tower" => &["battlements", "roofed towers", "ruined"],
        "Terrace" => &["paved, parapet", "grass, open edge", "paved, buttressed"],
        "Crag" => &["flat top", "peak", "spires", "terraced: three shelves"],
        "Round Foundation" => &["plain drum", "bastion with battlements", "three round steps"],
        _ => &["standard"],
    }
}

/// (min, max) size per structure, voxels.
pub fn limits(name: &str) -> (Size, Size) {
    let s = |w, d, h| Size { w, d, h };
    match name {
        "Tower" | "Square Tower" => (s(8, 8, 12), s(40, 40, 140)),
        "Keep" => (s(20, 20, 20), s(72, 72, 120)),
        "House" => (s(10, 8, 6), s(36, 28, 30)),
        "House Row" => (s(20, 10, 6), s(200, 28, 30)),
        "Chapel" => (s(12, 20, 12), s(44, 110, 70)),
        "Wall Run" => (s(4, 4, 6), s(160, 160, 70)),
        "Gate Tower" => (s(14, 10, 16), s(48, 36, 90)),
        "Terrace" => (s(6, 6, 2), s(200, 200, 90)),
        "Crag" => (s(16, 16, 12), s(220, 220, 240)),
        "Round Foundation" => (s(6, 6, 1), s(120, 120, 60)),
        _ => (s(4, 4, 4), s(64, 64, 64)),
    }
}

pub fn default_size(name: &str) -> Size {
    let (w, d) = match name {
        "Tower" => (16, 16),
        "Square Tower" => (14, 14),
        "Keep" => (32, 28),
        "House" => (14, 12),
        "House Row" => (60, 14),
        "Chapel" => (20, 46),
        "Wall Run" => (40, 6),
        "Gate Tower" => (24, 16),
        "Terrace" => (40, 40),
        "Crag" => (80, 80),
        "Round Foundation" => (20, 20),
        _ => (16, 16),
    };
    Size { w, d, h: auto_h(name, w, d) }
}

/// The height a footprint gets until [ ] set one by hand (voxels).
pub fn auto_h(name: &str, w: i32, d: i32) -> i32 {
    let (a, b) = (w.max(d) as f32, w.min(d) as f32);
    let h = match name {
        "Tower" => (b * 2.6).max(30.0),
        "Square Tower" => (b * 2.4).max(28.0),
        "Keep" => (a * 1.3).max(36.0),
        "House" => {
            if w * d >= 300 {
                18.0
            } else {
                12.0
            }
        }
        "House Row" => 18.0,
        "Chapel" => (b * 1.1).max(20.0),
        "Wall Run" => 20.0,
        "Gate Tower" => (a * 1.2).max(28.0),
        "Terrace" => 12.0,
        "Crag" => (a * 1.1).max(40.0),
        "Round Foundation" => 3.0,
        _ => 20.0,
    };
    h.round() as i32
}

pub fn clamp(name: &str, s: Size) -> Size {
    let (lo, hi) = limits(name);
    Size { w: s.w.clamp(lo.w, hi.w), d: s.d.clamp(lo.d, hi.d), h: s.h.clamp(lo.h, hi.h) }
}

/// "Tower 8.0 m across, 20.0 m tall, conical roof".
pub fn describe(name: &str, s: Size, var: u8) -> String {
    let m = |n: i32| n as f32 * VOXEL;
    let vs = variants(name);
    let st = vs[var as usize % vs.len()];
    match name {
        "Tower" | "Round Foundation" => format!("{name} {:.1} m across, {:.1} m tall, {st}", m(s.w.min(s.d)), m(s.h)),
        "Wall Run" => format!("{name} {:.1} m long, {:.1} m thick, {:.1} m tall, {st}", m(s.w.max(s.d)), m(s.w.min(s.d).clamp(4, 12)), m(s.h)),
        "House" => format!("{name} {:.1} x {:.1} m, {} storeys, {st}", m(s.w), m(s.d), (s.h / 6).clamp(1, 5)),
        "House Row" => format!("{name} {:.1} m of street, {:.1} m deep, up to {} storeys, {st}", m(s.w.max(s.d)), m(s.w.min(s.d)), (s.h / 6).clamp(1, 5)),
        _ => format!("{name} {:.1} x {:.1} m, {:.1} m tall, {st}", m(s.w), m(s.d), m(s.h)),
    }
}

/// The style is a ruin (the dresser weathers it harder).
pub fn is_ruin(name: &str, var: u8) -> bool {
    let vs = variants(name);
    let st = vs[var as usize % vs.len()];
    st.contains("ruin") || st.contains("broken") || st.contains("breach")
}

/// The dress style a structure takes when auto-dress is on.
pub fn style(name: &str) -> Option<crate::arch::dress::Style> {
    use crate::arch::dress::Style;
    Some(match name {
        "Tower" | "Square Tower" | "Keep" | "Wall Run" | "Gate Tower" => Style::Castle,
        "House" | "House Row" => Style::Village,
        "Chapel" => Style::Cathedral,
        _ => return None,
    })
}

/// The structure `name` at size `s` (None for the Crag, which is unioned into the ground by
/// `crag_into`, and for unknown names).
pub fn generate(name: &str, s: Size, var: u8, seed: u32) -> Option<Gen> {
    let s = clamp(name, s);
    let var = var % variants(name).len() as u8;
    let mut arch = Vec::new();
    let bp = match name {
        "Tower" => tower(s, var, seed, &mut arch),
        "Square Tower" => square_tower(s, var, seed, &mut arch),
        "Keep" => keep(s, var, seed, &mut arch),
        "House" => house(s, var, seed, &mut arch),
        "House Row" => house_row(s, var, seed, &mut arch),
        "Chapel" => chapel(s, var, seed, &mut arch),
        "Wall Run" => wall_run(s, var, seed, &mut arch),
        // clicked along a path in the tool (main.rs); as a generator, one straight stretch
        "Curtain Wall" => crate::curtain::straight(s),
        "Gate Tower" => gate_tower(s, var, seed, &mut arch),
        "Terrace" => terrace(s, var, seed),
        "Round Foundation" => round_foundation(s, var, seed, &mut arch),
        _ => return None,
    };
    let tops = arch.iter().any(|p| matches!(p.def, "Battlements" | "Conical Roof" | "Spire"));
    let solids = bp.v.iter().filter(|x| x.solid()).count();
    Some(Gen { bp, arch, tops, solids })
}

// ---------------------------------------------------------------- shared helpers

fn v(x: i32, y: i32, z: i32) -> IVec3 {
    IVec3::new(x, y, z)
}

fn sv(m: u8) -> Vox {
    Vox { mat: m, den: 255 }
}

/// Hollow box walls (inclusive bounds) of thickness `t`.
fn shell(b: &mut Blueprint, lo: IVec3, hi: IVec3, t: i32, mat: u8) {
    b.fill(lo, v(hi.x, hi.y, lo.z + t - 1), mat);
    b.fill(v(lo.x, lo.y, hi.z - t + 1), hi, mat);
    b.fill(lo, v(lo.x + t - 1, hi.y, hi.z), mat);
    b.fill(v(hi.x - t + 1, lo.y, lo.z), hi, mat);
}

fn piece(def: &'static str, pts: Vec<Vec3>, closed: bool, seed: u32) -> Piece {
    Piece { def, pts, closed, nrm: Vec3::Z, dir: Vec3::X, scale: 1.0, seed, ..Default::default() }
}

/// A closed outline round a circle (metres), wound so "out = dir x Y" points outward.
fn ring(c: Vec3, r: f32, n: usize) -> Vec<Vec3> {
    (0..n)
        .map(|i| {
            let a = -(i as f32) * TAU / n as f32;
            c + Vec3::new(a.cos() * r, 0.0, a.sin() * r)
        })
        .collect()
}

/// A closed rectangle outline (metres) at height y, wound like `ring`.
fn rect(x0: f32, z0: f32, x1: f32, z1: f32, y: f32) -> Vec<Vec3> {
    vec![Vec3::new(x0, y, z0), Vec3::new(x0, y, z1), Vec3::new(x1, y, z1), Vec3::new(x1, y, z0)]
}

/// A ladder standing on a wall face: foot `at` (metres, on the face), up to `top_y`; `nrm`
/// = the face's outward normal.
fn ladder(out: &mut Vec<Piece>, at: Vec3, top_y: f32, nrm: Vec3, iron: bool, seed: u32) {
    if top_y - at.y < 1.0 {
        return;
    }
    out.push(Piece {
        def: if iron { "Iron Ladder" } else { "Wooden Ladder" },
        pts: vec![at, Vec3::new(at.x, top_y, at.z)],
        nrm,
        dir: Vec3::new(-nrm.z, 0.0, nrm.x),
        scale: 1.0,
        seed,
        ..Default::default()
    });
}

/// Clears an opening `w` wide, `y0..=y1`, cut through the wall along (dx, dz) from `p`
/// (voxels; the opening's width runs across that direction).
fn cut_through(b: &mut Blueprint, from: (f32, f32), dir: (f32, f32), len: f32, half: f32, y0: i32, y1: i32) {
    let (px, pz) = (-dir.1, dir.0);
    let mut t = 0.0;
    while t <= len {
        let mut s = -half;
        while s <= half + 1e-3 {
            let x = (from.0 + dir.0 * t + px * s).round() as i32;
            let z = (from.1 + dir.1 * t + pz * s).round() as i32;
            if x >= 0 && z >= 0 && x < b.dims.x && z < b.dims.z {
                b.clear(v(x, y0.max(0), z), v(x, y1.min(b.dims.y - 1), z));
            }
            s += 0.5;
        }
        t += 0.4;
    }
}

/// Window and slit openings for one storey of a straight wall (voxels): along x at row z
/// (cut through `depth` cells toward +dz), every `every` cells with dice from `seed`.
#[allow(clippy::too_many_arguments)]
fn wall_windows(b: &mut Blueprint, x0: i32, x1: i32, z: i32, dz: i32, depth: i32, y0: i32, tall: i32, every: i32, k: i32, seed: u32, skip: Option<(i32, i32)>) {
    let mut x = x0 + every / 2;
    let mut i = 0;
    while x + 1 <= x1 - 1 {
        i += 1;
        let free = skip.is_none_or(|(a, bb)| x + 1 < a || x > bb);
        if free && rnd(x, k, i, seed) < 0.72 {
            let wide = if tall >= 4 { 1 } else { 0 };
            for d in 0..depth {
                let zz = z + d * dz;
                b.clear(v(x, y0, zz), v(x + wide, y0 + tall - 1, zz));
            }
        }
        x += every;
    }
}

/// The same for a wall that runs along z (at column x, cut toward +dx).
#[allow(clippy::too_many_arguments)]
fn wall_windows_z(b: &mut Blueprint, z0: i32, z1: i32, x: i32, dx: i32, depth: i32, y0: i32, tall: i32, every: i32, k: i32, seed: u32) {
    let mut z = z0 + every / 2;
    let mut i = 0;
    while z + 1 <= z1 - 1 {
        i += 1;
        if rnd(z, k, i + 50, seed) < 0.72 {
            let wide = if tall >= 4 { 1 } else { 0 };
            for d in 0..depth {
                let xx = x + d * dx;
                b.clear(v(xx, y0, z), v(xx, y0 + tall - 1, z + wide));
            }
        }
        z += every;
    }
}

/// Floor levels (voxel y of each timber floor) for a storey height `fh` under `top`.
fn floor_levels(top: i32, fh: i32) -> Vec<i32> {
    (1..).map(|k| k * fh).take_while(|y| *y <= top - 6).collect()
}

/// A ladder stack against the inner face of a wall at voxel column `x_face` (the first wall
/// cell; the ladder faces -x), centred on z = `zc` (a cell boundary): hatches 2x2 in every
/// slab above, ladders from each walking level to the next.
#[allow(clippy::too_many_arguments)]
fn ladder_stack(b: &mut Blueprint, out: &mut Vec<Piece>, x_face: i32, zc: i32, levels: &[i32], slabs: &[i32], iron: bool, seed: u32) {
    for &y in slabs {
        b.clear(v(x_face - 2, y, zc - 1), v(x_face - 1, y, zc));
    }
    let tops: Vec<f32> = levels.iter().map(|y| (*y + 1) as f32 * VOXEL).collect();
    for w in tops.windows(2) {
        ladder(out, Vec3::new(x_face as f32 * VOXEL, w[0], zc as f32 * VOXEL), w[1], -Vec3::X, iron, seed);
    }
}

/// How far a true round facing stands out from the voxel circle it covers (voxels): the
/// steps' corners stick out up to 0.71, so the skin clears every one.
const SKIN_V: f32 = 0.85;

/// A true round facing (`arch::round`) over voxel work: centre (cx, cz) metres, from y0 to
/// y1 with radii r0 -> r1, string courses at `bands` and openings (angle, half width m, y0,
/// y1) - all heights absolute in the blueprint. Wide openings are split so each stays well
/// under half a turn (the piece takes the shorter way round between an opening's corners).
#[allow(clippy::too_many_arguments)]
fn facing(out: &mut Vec<Piece>, cx: f32, cz: f32, y0: f32, y1: f32, r0: f32, r1: f32, bands: &[f32], opens: &[(f32, f32, f32, f32)], seed: u32) {
    if y1 - y0 < 0.2 {
        return;
    }
    let c = Vec3::new(cx, y0, cz);
    let mut pts = vec![c, c + Vec3::X * r0, Vec3::new(cx + r1, y1, cz)];
    pts.extend(bands.iter().filter(|b| **b > y0 + 0.1 && **b < y1 - 0.1).map(|b| Vec3::new(cx, *b, cz)));
    let r = r0.max(r1);
    for &(a, hw, oy0, oy1) in opens {
        if oy1 <= y0 || oy0 >= y1 {
            continue;
        }
        let d = (hw / r).min(PI * 0.95);
        let k = (d / 0.9).ceil().max(1.0) as i32;
        for j in 0..k {
            let (lo, hi) = (a - d + 2.0 * d * j as f32 / k as f32, a - d + 2.0 * d * (j + 1) as f32 / k as f32);
            pts.push(Vec3::new(cx + lo.cos() * r, oy0.max(y0), cz + lo.sin() * r));
            pts.push(Vec3::new(cx + hi.cos() * r, oy1.min(y1), cz + hi.sin() * r));
        }
    }
    out.push(Piece { def: "Round Facing", pts, scale: 1.0, seed, ..Default::default() });
}

/// A molded round coping at height y round (cx, cz), radius r (metres).
fn coping(out: &mut Vec<Piece>, cx: f32, cz: f32, y: f32, r: f32, seed: u32) {
    out.push(Piece { def: "Round Coping", pts: vec![Vec3::new(cx, y, cz), Vec3::new(cx + r, y, cz)], scale: 1.0, seed, ..Default::default() });
}

// ---------------------------------------------------------------- round tower

/// A round tower: a battered foot on a rubble plinth, an ashlar shaft with lime string
/// courses at each floor, timber floors every 4.5 m with a ladder stack at +x, a doorway at
/// +z, arrow slits and windows turning round the shaft; crowned by battlements, a steep
/// conical slate roof or a spire (pieces fitted to the rim), or broken off.
fn tower(s: Size, var: u8, seed: u32, out: &mut Vec<Piece>) -> Blueprint {
    let dm = s.w.min(s.d);
    let h = s.h;
    let n = dm + 2;
    let mut b = Blueprint::new("Tower", v(n, h + 1, n), false);
    let c = (n as f32 - 1.0) * 0.5;
    let r_out = dm as f32 * 0.5 - 0.3;
    let t = (dm as f32 / 7.0).clamp(1.7, 4.0);
    let r_in = r_out - t;
    let foot = (h as f32 * 0.16).max(3.0);
    let broken = var == 3;
    let floors = floor_levels(h, 9);
    for x in 0..n {
        for z in 0..n {
            let r = ((x as f32 - c).powi(2) + (z as f32 - c).powi(2)).sqrt();
            if r <= r_out + 1.0 {
                b.set(v(x, 0, z), sv(RUBBLE));
            }
            if r <= r_in + 0.6 {
                for &fy in &floors {
                    b.set(v(x, fy, z), sv(OAK));
                }
                if !broken {
                    b.set(v(x, h, z), sv(CASTLE));
                }
            }
            for y in 1..=h {
                let flare = ((foot - y as f32) / foot).max(0.0);
                if r <= r_out + flare && r > r_in {
                    let band = floors.contains(&y) && r > r_out - 0.9;
                    b.set(v(x, y, z), sv(if band { LIME } else { CASTLE }));
                }
            }
        }
    }
    // the doorway at +z
    let cx = n / 2;
    let wide = if dm >= 14 { 1 } else { 0 };
    b.clear(v(cx - 1, 1, cx - 1), v(cx + wide, 5, n - 1));
    let mut opens: Vec<(f32, f32, f32, f32)> = vec![(PI * 0.5, (wide + 2) as f32 * 0.25 + 0.05, VOXEL, 6.0 * VOXEL)];
    // openings per storey: slits low, windows higher up (never over the doorway)
    let mut levels = vec![0];
    levels.extend(floors.iter().copied());
    for (k, &y0) in levels.iter().enumerate() {
        let wy = y0 + 4;
        if wy + 4 >= h {
            continue;
        }
        let cnt = 2 + (rnd(k as i32, 1, 7, seed) * 2.0) as i32;
        for j in 0..cnt {
            let a = (j as f32 + rnd(k as i32, j, 9, seed) * 0.6) * TAU / cnt as f32 + k as f32 * 0.9;
            let ang = a.rem_euclid(TAU);
            if (ang - PI * 0.5).abs() < 0.6 || ang.abs() < 0.35 || (ang - TAU).abs() < 0.35 {
                continue; // the doorway (+z) and the ladder wall (+x)
            }
            let slit = k == 0 || rnd(k as i32, j, 11, seed) < 0.55;
            let (half, tall) = if slit { (0.0, 3) } else { (0.5, 4) };
            let (dx, dz) = (ang.cos(), ang.sin());
            cut_through(&mut b, (c + dx * (r_in - 0.5), c + dz * (r_in - 0.5)), (dx, dz), t + 2.0, half, wy, wy + tall - 1);
            opens.push((ang, (half + 0.6) * VOXEL, wy as f32 * VOXEL, (wy + tall) as f32 * VOXEL));
        }
    }
    // the ladder stack at +x (the first wall cell along the z = cx row)
    let mut x_face = cx;
    while x_face < n - 1 && !b.get(v(x_face, 2, cx)).solid() {
        x_face += 1;
    }
    let mut walk = vec![0];
    walk.extend(floors.iter().copied());
    let mut slabs = floors.clone();
    if !broken {
        walk.push(h);
        slabs.push(h);
    } else {
        walk.truncate((walk.len() / 2).max(1));
        slabs.truncate(walk.len().saturating_sub(1));
    }
    ladder_stack(&mut b, out, x_face, cx, &walk, &slabs, false, seed);
    // the crown
    let top = (h + 1) as f32 * VOXEL;
    let cm = Vec3::new(n as f32 * 0.5 * VOXEL, top, n as f32 * 0.5 * VOXEL);
    let ro = (r_out + SKIN_V) * VOXEL;
    let segs = ((ro * 3.0) as usize).clamp(12, 48);
    match var {
        0 => out.push(piece("Battlements", ring(cm, ro, segs), true, seed)),
        1 => out.push(Piece { scale: 1.5, ..piece("Conical Roof", ring(cm, ro, segs), true, seed) }),
        2 => out.push(piece("Spire", ring(cm, ro, segs), true, seed)),
        _ => ruin(&mut b, 0.55, 1.2, (h * 11 / 20).max(6), seed ^ 0x7a11),
    }
    // the true round facing: a battered foot, then the shaft with its string courses (a
    // broken crown keeps it to the sound lower half)
    let (mx, mz) = (cm.x, cm.z);
    let footm = foot.ceil() * VOXEL;
    let topm = if broken { (h * 11 / 20).max(6) as f32 * VOXEL } else { top };
    let bands: Vec<f32> = floors.iter().map(|f| (*f as f32 + 0.5) * VOXEL).collect();
    facing(out, mx, mz, 0.0, footm, ro + VOXEL, ro, &[], &opens, seed);
    facing(out, mx, mz, footm, topm, ro, ro, &bands, &opens, seed);
    moss(&mut b, 6, seed ^ 0x33);
    b
}

// ---------------------------------------------------------------- square tower

/// A square tower: plinth and battered foot, corner pilasters, lime string courses at the
/// floors, timber floors with a ladder stack, a doorway at +z, windows per face; crowned by
/// battlements, a pyramid roof, a spire, or broken off.
fn square_tower(s: Size, var: u8, seed: u32, out: &mut Vec<Piece>) -> Blueprint {
    let (w, d, h) = (s.w, s.d, s.h);
    let (nx, nz) = (w + 2, d + 2);
    let mut b = Blueprint::new("Square Tower", v(nx, h + 1, nz), false);
    let t = (w.min(d) / 6).clamp(2, 4);
    let broken = var == 3;
    b.fill(v(0, 0, 0), v(nx - 1, 0, nz - 1), RUBBLE);
    shell(&mut b, v(1, 1, 1), v(w, h, d), t, CASTLE);
    let foot = (h / 7).max(2);
    shell(&mut b, v(0, 1, 0), v(nx - 1, foot, nz - 1), 1, CASTLE);
    for (cx, cz) in [(0, 0), (nx - 3, 0), (0, nz - 3), (nx - 3, nz - 3)] {
        b.fill(v(cx, 1, cz), v(cx + 2, h, cz + 2), CASTLE);
    }
    let floors = floor_levels(h, 9);
    for &fy in &floors {
        b.fill(v(1 + t, fy, 1 + t), v(w - t, fy, d - t), OAK);
        shell(&mut b, v(0, fy, 0), v(nx - 1, fy, nz - 1), 1, LIME);
    }
    if !broken {
        b.fill(v(1, h, 1), v(w, h, d), CASTLE);
    }
    // the doorway at +z
    let cx = nx / 2;
    b.clear(v(cx - 1, 1, d - t + 1), v(cx + (w >= 14) as i32, 5, nz - 1));
    let mut levels = vec![0];
    levels.extend(floors.iter().copied());
    for (k, &y0) in levels.iter().enumerate() {
        let wy = y0 + 4;
        if wy + 4 >= h {
            continue;
        }
        let tall = if k == 0 { 3 } else { 4 };
        let k = k as i32;
        let door = if k == 0 { Some((cx - 2, cx + 2)) } else { None };
        wall_windows(&mut b, 3, w - 2, nz - 1, -1, t + 1, wy, tall, 6, k, seed, door);
        wall_windows(&mut b, 3, w - 2, 0, 1, t + 1, wy, tall, 6, k + 40, seed, None);
        wall_windows_z(&mut b, 3, d - 2, 0, 1, t + 1, wy, tall, 6, k, seed);
    }
    let mut walk = vec![0];
    walk.extend(floors.iter().copied());
    let mut slabs = floors.clone();
    if !broken {
        walk.push(h);
        slabs.push(h);
    } else {
        walk.truncate((walk.len() / 2).max(1));
        slabs.truncate(walk.len().saturating_sub(1));
    }
    ladder_stack(&mut b, out, w - t + 1, nz / 2, &walk, &slabs, false, seed);
    let top = (h + 1) as f32 * VOXEL;
    let o = rect(VOXEL * 0.5, VOXEL * 0.5, (w + 1) as f32 * VOXEL + VOXEL * 0.5, (d + 1) as f32 * VOXEL + VOXEL * 0.5, top);
    match var {
        0 => out.push(piece("Battlements", o, true, seed)),
        1 => out.push(Piece { scale: 1.3, ..piece("Conical Roof", o, true, seed) }),
        2 => out.push(piece("Spire", o, true, seed)),
        _ => ruin(&mut b, 0.55, 1.2, (h * 11 / 20).max(6), seed ^ 0x7a11),
    }
    moss(&mut b, 6, seed ^ 0x33);
    b
}

// ---------------------------------------------------------------- keep

/// A great keep: 2 m walls, floors every 5 m, tall hall windows above a slitted ground floor,
/// a great doorway at +z, round corner turrets rising 4 m above the roof walk (their own
/// ladders up from it); crowned by battlements with coned or battlemented turrets, or broken.
fn keep(s: Size, var: u8, seed: u32, out: &mut Vec<Piece>) -> Blueprint {
    let (w, d, h) = (s.w, s.d, s.h);
    let rt = (w.min(d) as f32 / 7.0).clamp(3.0, 6.0);
    let m = rt.ceil() as i32;
    let (nx, nz) = (w + 2 * m, d + 2 * m);
    let th = h + 8;
    let broken = var == 2;
    let mut b = Blueprint::new("Keep", v(nx, th + 1, nz), false);
    let t = (w.min(d) / 8).clamp(3, 5);
    let (x0, z0, x1, z1) = (m, m, m + w - 1, m + d - 1);
    b.fill(v(x0 - 1, 0, z0 - 1), v(x1 + 1, 0, z1 + 1), RUBBLE);
    shell(&mut b, v(x0, 1, z0), v(x1, h, z1), t, CASTLE);
    shell(&mut b, v(x0 - 1, 1, z0 - 1), v(x1 + 1, (h / 8).max(2), z1 + 1), 1, CASTLE);
    let floors = floor_levels(h, 10);
    for &fy in &floors {
        b.fill(v(x0 + t, fy, z0 + t), v(x1 - t, fy, z1 - t), OAK);
    }
    if !broken {
        b.fill(v(x0, h, z0), v(x1, h, z1), CASTLE);
    }
    // corner turrets: solid drums to the roof walk, hollow above it with a slab on top
    let corners = [(x0 as f32, z0 as f32), (x1 as f32, z0 as f32), (x0 as f32, z1 as f32), (x1 as f32, z1 as f32)];
    for &(cx, cz) in &corners {
        for x in 0..nx {
            for z in 0..nz {
                let r = ((x as f32 - cx).powi(2) + (z as f32 - cz).powi(2)).sqrt();
                if r > rt {
                    continue;
                }
                b.set(v(x, 0, z), sv(RUBBLE));
                let hollow_above = r < rt - 1.6;
                for y in 1..=th {
                    if y > h && hollow_above && y < th {
                        continue;
                    }
                    b.set(v(x, y, z), sv(CASTLE));
                }
            }
        }
        // a doorway from the roof walk into the turret
        let (dx, dz) = (((x0 + x1) as f32 * 0.5 - cx).signum(), ((z0 + z1) as f32 * 0.5 - cz).signum());
        let ang = dz.atan2(dx);
        cut_through(&mut b, (cx, cz), (ang.cos(), ang.sin()), rt + 1.0, 0.5, h + 1, h + 5);
        // its true round facing, open where the keep's body holds it (to the roof walk) and
        // at the doorway
        let rs = (rt + SKIN_V) * VOXEL;
        let opens = [(ang, rs * (PI * 0.25 + 0.06), 0.0, (h + 1) as f32 * VOXEL), (ang, 0.65, (h + 1) as f32 * VOXEL, (h + 6) as f32 * VOXEL)];
        let topm = if broken { (h * 11 / 20).max(8) as f32 * VOXEL } else { (th + 1) as f32 * VOXEL };
        facing(out, (cx + 0.5) * VOXEL, (cz + 0.5) * VOXEL, 0.0, topm, rs, rs, &[], &opens, seed);
    }
    // the great doorway at +z
    let cx = nx / 2;
    b.clear(v(cx - 2, 1, z1 - t), v(cx + 1, 7, nz - 1));
    let mut levels = vec![0];
    levels.extend(floors.iter().copied());
    for (k, &y0) in levels.iter().enumerate() {
        let wy = y0 + 4;
        if wy + 5 >= h {
            continue;
        }
        let tall = if k == 0 { 3 } else { 6 };
        let ki = k as i32;
        let door = if k == 0 { Some((cx - 3, cx + 2)) } else { None };
        wall_windows(&mut b, x0 + m + 2, x1 - m - 2, z1, -1, t + 2, wy, tall, 7, ki, seed, door);
        wall_windows(&mut b, x0 + m + 2, x1 - m - 2, z0 - 1, 1, t + 2, wy, tall, 7, ki + 40, seed, None);
        wall_windows_z(&mut b, z0 + m + 2, z1 - m - 2, x0 - 1, 1, t + 2, wy, tall, 7, ki, seed);
    }
    let mut walk = vec![0];
    walk.extend(floors.iter().copied());
    let mut slabs = floors.clone();
    if !broken {
        walk.push(h);
        slabs.push(h);
    } else {
        walk.truncate((walk.len() / 2).max(1));
        slabs.truncate(walk.len().saturating_sub(1));
    }
    ladder_stack(&mut b, out, x1 - t + 1, (z0 + z1 + 1) / 2, &walk, &slabs, true, seed);
    let top = (h + 1) as f32 * VOXEL;
    let ttop = (th + 1) as f32 * VOXEL;
    if broken {
        ruin(&mut b, 0.55, 1.2, (h * 11 / 20).max(8), seed ^ 0x7a11);
    } else {
        out.push(piece("Battlements", rect(x0 as f32 * VOXEL, z0 as f32 * VOXEL, (x1 + 1) as f32 * VOXEL, (z1 + 1) as f32 * VOXEL, top), true, seed));
        for &(cx, cz) in &corners {
            let c = Vec3::new((cx + 0.5) * VOXEL, ttop, (cz + 0.5) * VOXEL);
            let o = ring(c, (rt + SKIN_V) * VOXEL, 20);
            if var == 0 {
                out.push(Piece { scale: 1.6, ..piece("Conical Roof", o, true, seed) });
            } else {
                out.push(piece("Battlements", o, true, seed));
            }
        }
    }
    moss(&mut b, 8, seed ^ 0x33);
    b
}

// ---------------------------------------------------------------- house

/// A town house: a stone ground floor (rubble or brick), plastered and timber-framed upper
/// storeys (jettied over the street on the half-timbered style), timber floors with a ladder,
/// a doorway and windows, a steep slate or tile roof - gable to the street (+z) or eaves to
/// it - with a brick chimney; or a roofless ruin.
fn house(s: Size, var: u8, seed: u32, out: &mut Vec<Piece>) -> Blueprint {
    let r = |k: i32| rnd(k, 17, 3, seed);
    let (w, d) = (s.w, s.d);
    let storeys = (s.h / 6).clamp(1, 5);
    let ruined = var == 2;
    let gable_front = var != 1;
    let timber = var != 1;
    let j = (timber && storeys >= 2) as i32;
    let top = 6 * storeys;
    let (nx, nz) = (w + 2, d + 2 + 2 * j);
    let (bx0, bx1) = (1, w);
    let (bz0, bz1) = (1 + j, d + j);
    let half = if gable_front { (nx - 1) / 2 } else { (nz - 1) / 2 };
    let rk = |k: i32| if gable_front { k * 2 } else { k * 3 / 2 };
    let ridge = top + 1 + rk(half);
    let mut b = Blueprint::new("House", v(nx, ridge + 4, nz), false);
    let base = if r(1) < 0.6 { RUBBLE } else { BRICK };
    let roofm = if r(2) < 0.65 { SLATE } else { TILE };
    b.fill(v(bx0, 0, bz0), v(bx1, 0, bz1), RUBBLE);
    let fy: Vec<i32> = (1..storeys).map(|k| 6 * k).collect();
    for k in 0..storeys {
        let (y0, y1) = (1 + 6 * k, 6 * (k + 1));
        let (lz, hz) = if k >= 1 { (bz0 - j, bz1 + j) } else { (bz0, bz1) };
        let m = if k == 0 || !timber { base } else { PLASTER };
        shell(&mut b, v(bx0, y0, lz), v(bx1, y1, hz), 1, m);
        if m == PLASTER {
            let step = 3 + (r(8) * 2.0) as i32;
            let mut x = bx0;
            while x <= bx1 {
                b.fill(v(x, y0, lz), v(x, y1, lz), TIMBER);
                b.fill(v(x, y0, hz), v(x, y1, hz), TIMBER);
                x += step;
            }
            for z in [lz, (lz + hz) / 2, hz] {
                b.fill(v(bx0, y0, z), v(bx0, y1, z), TIMBER);
                b.fill(v(bx1, y0, z), v(bx1, y1, z), TIMBER);
            }
            // the wall plate and a mid rail
            shell(&mut b, v(bx0, y1, lz), v(bx1, y1, hz), 1, TIMBER);
            shell(&mut b, v(bx0, y0 + 2, lz), v(bx1, y0 + 2, hz), 1, TIMBER);
        }
        if k >= 1 {
            b.fill(v(bx0, y0 - 1, lz), v(bx1, y0 - 1, hz), OAK);
        }
        // windows: 2 x 2 on every face (the door wall's ground floor keeps its door)
        let wy = y0 + 2;
        let door = if k == 0 { Some((nx / 2 - 2, nx / 2 + 1)) } else { None };
        wall_windows(&mut b, bx0 + 1, bx1 - 1, hz, -1, 1, wy, 2, 4, k, seed, door);
        wall_windows(&mut b, bx0 + 1, bx1 - 1, lz, 1, 1, wy, 2, 4, k + 40, seed, None);
        wall_windows_z(&mut b, lz + 1, hz - 2, bx0, 1, 1, wy, 2, 5, k, seed);
        wall_windows_z(&mut b, lz + 1, hz - 2, bx1, -1, 1, wy, 2, 5, k + 60, seed);
    }
    // the doorway (2 x 5) and its lintel
    let dx = nx / 2 - 1;
    b.clear(v(dx, 1, bz1), v(dx + 1, 5, bz1));
    b.fill(v(dx - 1, 6, bz1), v(dx + 2, 6, bz1), TIMBER);
    // the roof: a true slate (or tile) gable roof piece over the walls, a voxel of overhang
    // all round, its gables closed by panels (timber-framed plaster on the half-timbered
    // style); its ridge along z for a gable to the street, along x for the eaves to it
    let wall_m = (top + 1) as f32 * VOXEL;
    let slope = if gable_front { 1.6 } else { 1.2 };
    let (gx0, gz0, gx1, gz1) = (0.0, 0.0, nx as f32 * VOXEL, nz as f32 * VOXEL);
    let ov = VOXEL;
    let (e0, u, vn, l, wd) = if gable_front {
        // along +z from the -x eave; across +x
        (Vec3::new(gx0, 0.0, gz0), Vec3::Z, Vec3::X, gz1 - gz0, gx1 - gx0)
    } else {
        // along +x from the far (-z) eave... kept right-handed: along -x from the +x end, across +z
        (Vec3::new(gx1, 0.0, gz0), -Vec3::X, Vec3::Z, gx1 - gx0, gz1 - gz0)
    };
    let ye = wall_m - ov * slope;
    let rise = (wd * 0.5) * slope;
    let gable = if timber && storeys >= 2 { 5.0 } else if base == BRICK { 4.0 } else { 3.0 };
    out.push(Piece {
        def: "Gable Roof",
        pts: crate::arch::roofs::points(e0, u, vn, l, wd, ye, rise, ov, ov, wall_m),
        w: gable,
        mat: (roofm == TILE) as u8,
        ruin: if ruined { 0.7 } else { 0.0 },
        scale: 1.0,
        seed,
        ..Default::default()
    });
    let ridge = (((ye + rise) / VOXEL).ceil() as i32).max(top + 2);
    if r(10) < 0.75 {
        let cxm = if r(11) < 0.5 { bx0 + 1 } else { bx1 - 2 };
        b.fill(v(cxm, 1, bz0 + 1), v(cxm + 1, ridge + 2, bz0 + 2), BRICK);
    }
    // a ladder to the upper floors at the back wall (+x end), through hatches
    if storeys >= 2 {
        let zf = bz0 + 1;
        let xl = bx1 - 2;
        let mut walk = vec![0];
        walk.extend(fy.iter().map(|y| y - 1));
        for y in walk.iter().skip(1) {
            b.clear(v(xl, *y, zf), v(xl + 1, *y, zf + 1));
        }
        let tops: Vec<f32> = walk.iter().map(|y| (*y + 1) as f32 * VOXEL).collect();
        for wv in tops.windows(2) {
            ladder(out, Vec3::new((xl + 1) as f32 * VOXEL, wv[0], zf as f32 * VOXEL), wv[1], Vec3::Z, false, seed);
        }
    }
    if ruined {
        ruin(&mut b, 0.5, 1.1, 3, seed ^ 0x5151);
    }
    if r(12) < 0.6 {
        moss(&mut b, 3, seed ^ 0x77);
    }
    b
}

// ---------------------------------------------------------------- house row

/// A street of houses along the footprint's long side (blueprint x), fronts to +z: lots of
/// 5-9 m, each its own house (storeys from one up to the height asked, gable or eaves to the
/// street, its own materials and roof), here and there an alley between them; on the
/// abandoned street about half are ruins.
fn house_row(s: Size, var: u8, seed: u32, out: &mut Vec<Piece>) -> Blueprint {
    let len = s.w.max(s.d);
    let depth = s.w.min(s.d).clamp(10, 28);
    let max_st = (s.h / 6).clamp(1, 5);
    // lay out the lots: widths 10..18 voxels, alleys of 2 now and then
    let mut lots: Vec<(i32, i32)> = Vec::new();
    let mut x = 0;
    let mut k = 0;
    while x + 10 <= len {
        let wl = (10 + (rnd(k, 1, 77, seed) * 9.0) as i32).min(len - x);
        if wl < 10 {
            break;
        }
        lots.push((x, wl));
        x += wl;
        if rnd(k, 2, 77, seed) < 0.25 {
            x += 2;
        }
        k += 1;
    }
    let houses: Vec<(i32, Blueprint, Vec<Piece>)> = lots
        .iter()
        .enumerate()
        .map(|(i, &(x0, wl))| {
            let hs = seed.wrapping_mul(2654435761).wrapping_add(i as u32 * 7919 + 1);
            let r = |j: i32| rnd(i as i32, j, 91, seed);
            let st = 1 + (r(1) * max_st as f32) as i32;
            let st = st.clamp(1, max_st);
            let d = (depth - (r(2) * 4.0) as i32).max(8);
            let hv = match var {
                1 => 0,
                2 if r(3) < 0.5 => 2,
                _ => {
                    if r(4) < 0.55 {
                        0
                    } else {
                        1
                    }
                }
            };
            let mut arch = Vec::new();
            let bp = house(Size { w: wl - 2, d, h: st * 6 }, hv, hs, &mut arch);
            (x0, bp, arch)
        })
        .collect();
    let nx = len.max(1);
    let ny = houses.iter().map(|h| h.1.dims.y).max().unwrap_or(1);
    let nz = houses.iter().map(|h| h.1.dims.z).max().unwrap_or(1);
    let mut b = Blueprint::new("House Row", v(nx, ny, nz), false);
    for (x0, hb, arch) in &houses {
        // every house's front on the street line (+z)
        let dz = nz - hb.dims.z;
        for z in 0..hb.dims.z {
            for y in 0..hb.dims.y {
                for xx in 0..hb.dims.x {
                    let vx = hb.get(v(xx, y, z));
                    if vx.solid() {
                        b.set(v(x0 + xx, y, dz + z), vx);
                    }
                }
            }
        }
        let off = Vec3::new(*x0 as f32 * VOXEL, 0.0, dz as f32 * VOXEL);
        for p in arch {
            let mut q = p.clone();
            q.pts = q.pts.iter().map(|t| *t + off).collect();
            out.push(q);
        }
    }
    b
}

// ---------------------------------------------------------------- chapel

/// A gothic chapel: the nave runs back from the front (+z), buttressed every 4 m with tall
/// lancets between, a steep slate roof, an east window; the west front is a square tower
/// with a spire (on long chapels) or a gable with a great door and a rose window; or a ruin.
fn chapel(s: Size, var: u8, seed: u32, out: &mut Vec<Piece>) -> Blueprint {
    let (w, len, h) = (s.w, s.d, s.h);
    let tower = var == 0 && len >= 28;
    let ruined = var == 2;
    let tw = if tower { (w * 3 / 5).clamp(10, 18) } else { 0 };
    let t = if w >= 18 { 3 } else { 2 };
    let half = (w + 1) / 2;
    let ridge = h + 1 + half * 3 / 2;
    let th = if tower { ridge + 8 } else { 0 };
    let (nx, nz) = (w + 4, len + 2);
    let mut b = Blueprint::new("Chapel", v(nx, th.max(ridge) + 2, nz), false);
    let (x0, x1, z0, z1) = (2, w + 1, 1, len);
    let zn = if tower { z1 - tw } else { z1 };
    b.fill(v(x0 - 1, 0, z0 - 1), v(x1 + 1, 0, z1 + 1), RUBBLE);
    b.fill(v(x0 + t, 0, z0 + t), v(x1 - t, 0, zn - 1), LIME);
    shell(&mut b, v(x0, 1, z0), v(x1, h, zn), t, CASTLE);
    // buttresses along both flanks, stepping back as they rise
    let mut z = z0 + 3;
    let mut bays = Vec::new();
    while z + 1 <= zn - 3 {
        for (bx, dir) in [(x0 - 2, 0), (x1 + 1, 1)] {
            let _ = dir;
            b.fill(v(bx, 1, z), v(bx + 1, h * 3 / 5, z + 1), CASTLE);
            let inner = if bx < x0 { bx + 1 } else { bx };
            b.fill(v(inner, h * 3 / 5 + 1, z), v(inner, h - 1, z + 1), CASTLE);
        }
        bays.push(z);
        z += 8;
    }
    // lancets between the buttresses, and the east window
    for wv in bays.windows(2) {
        let zc = (wv[0] + wv[1]) / 2 + 1;
        let (y0, y1) = (5, h - 3);
        if y1 - y0 >= 4 {
            b.clear(v(x0, y0, zc - 1), v(x0 + t - 1, y1, zc));
            b.clear(v(x1 - t + 1, y0, zc - 1), v(x1, y1, zc));
        }
    }
    let ecx = (x0 + x1) / 2;
    b.clear(v(ecx - 1, 6, z0), v(ecx + 1, h - 2, z0 + t - 1));
    // the roof: a true slate gable roof piece, ridge along z, ashlar gables (the west end
    // runs into the tower when there is one)
    {
        let wall_m = (h + 1) as f32 * VOXEL;
        let ov = VOXEL;
        let slope = 1.5;
        let (xa, xb) = ((x0 - 1) as f32 * VOXEL, (x1 + 2) as f32 * VOXEL);
        let (za, zb) = ((z0 - 1) as f32 * VOXEL, (zn + if tower { 1 } else { 2 }) as f32 * VOXEL);
        let wd = xb - xa;
        out.push(Piece {
            def: "Gable Roof",
            pts: crate::arch::roofs::points(Vec3::new(xa, 0.0, za), Vec3::Z, Vec3::X, zb - za, wd, wall_m - ov * slope, wd * 0.5 * slope, ov, ov, wall_m),
            w: 2.0,
            ruin: if ruined { 0.75 } else { 0.0 },
            scale: 1.0,
            seed,
            ..Default::default()
        });
    }
    let cx = nx / 2;
    if tower {
        let (tx0, tx1) = (cx - tw / 2, cx - tw / 2 + tw - 1);
        let (tz0, tz1) = (zn - t + 1, z1);
        shell(&mut b, v(tx0, 1, tz0), v(tx1, th, tz1), t, CASTLE);
        for (bx, bz) in [(tx0 - 1, tz1 - 1), (tx1, tz1 - 1)] {
            b.fill(v(bx, 1, bz), v(bx + 1, th * 2 / 3, bz + 2), CASTLE);
        }
        let floors = floor_levels(th, 10);
        for &fy in &floors {
            b.fill(v(tx0 + t, fy, tz0 + t), v(tx1 - t, fy, tz1 - t), OAK);
        }
        b.fill(v(tx0, th, tz0), v(tx1, th, tz1), CASTLE);
        // the west door through the tower into the nave
        b.clear(v(cx - 2, 1, tz0), v(cx + 1, 8, nz - 1));
        // belfry openings on all four faces
        let by = th - 7;
        b.clear(v(cx - 1, by, tz0), v(cx, by + 4, tz1));
        b.clear(v(tx0, by, (tz0 + tz1) / 2 - 1), v(tx1, by + 4, (tz0 + tz1) / 2));
        let mut walk = vec![0];
        walk.extend(floors.iter().copied());
        walk.push(th);
        let mut slabs = floors.clone();
        slabs.push(th);
        ladder_stack(&mut b, out, tx1 - t + 1, (tz0 + tz1 + 1) / 2, &walk, &slabs, false, seed);
        let o = rect(tx0 as f32 * VOXEL, tz0 as f32 * VOXEL, (tx1 + 1) as f32 * VOXEL, (tz1 + 1) as f32 * VOXEL, (th + 1) as f32 * VOXEL);
        if !ruined {
            out.push(Piece { scale: 1.2, ..piece("Spire", o, true, seed) });
        }
    } else {
        // the great door and a rose window in the west gable
        b.clear(v(cx - 2, 1, zn - t + 1), v(cx + 1, 8, nz - 1));
        let rr = ((w as f32) * 0.16).clamp(2.0, 4.0);
        let rc = h - 2 - rr.ceil() as i32;
        for x in x0..=x1 {
            for y in 9..h {
                let dd = (((x as f32 - (cx as f32 - 0.5)).powi(2) + ((y - rc) as f32).powi(2)) as f32).sqrt();
                if dd <= rr {
                    b.clear(v(x, y, zn - t + 1), v(x, y, zn));
                }
            }
        }
    }
    if ruined {
        ruin(&mut b, 0.5, 1.1, 4, seed ^ 0x1c);
    }
    moss(&mut b, 5, seed ^ 0x33);
    b
}

// ---------------------------------------------------------------- wall run

/// A curtain wall run along the longer side of the footprint: a solid ashlar mass with a
/// wall walk on top, a crenellated outer parapet and a low inner lip, buttresses on the outer
/// face (-z, or -x when it runs along z), a ladder up the inner face at the start; a gate
/// passage in the middle, or breaches.
fn wall_run(s: Size, var: u8, seed: u32, out: &mut Vec<Piece>) -> Blueprint {
    let along_x = s.w >= s.d;
    let (len, thick) = if along_x { (s.w, s.d) } else { (s.d, s.w) };
    let len = len.max(8);
    let t = thick.clamp(4, 12);
    let h = s.h;
    let nc = t + 2;
    let dims = if along_x { v(len, h + 4, nc) } else { v(nc, h + 4, len) };
    let mut b = Blueprint::new("Wall Run", dims, false);
    // a = along the run, c = across it (c 0 = outer face side)
    let at = |a: i32, y: i32, c: i32| if along_x { v(a, y, c) } else { v(c, y, len - 1 - a) };
    let fill = |b: &mut Blueprint, a0: i32, y0: i32, c0: i32, a1: i32, y1: i32, c1: i32, m: u8| {
        let (p, q) = (at(a0, y0, c0), at(a1, y1, c1));
        b.fill(p.min(q), p.max(q), m);
    };
    let clear = |b: &mut Blueprint, a0: i32, y0: i32, c0: i32, a1: i32, y1: i32, c1: i32| {
        let (p, q) = (at(a0, y0, c0), at(a1, y1, c1));
        b.clear(p.min(q), p.max(q));
    };
    fill(&mut b, 0, 0, 1, len - 1, 0, nc - 1, RUBBLE);
    fill(&mut b, 0, 1, 2, len - 1, h, nc - 1, CASTLE);
    fill(&mut b, 0, h - 1, 2, len - 1, h - 1, 2, LIME);
    let mut a = 4;
    while a + 1 < len - 3 {
        fill(&mut b, a, 1, 0, a + 1, h * 3 / 5, 1, CASTLE);
        fill(&mut b, a, h * 3 / 5 + 1, 1, a + 1, h * 4 / 5, 1, CASTLE);
        a += 10;
    }
    for a in 0..len {
        fill(&mut b, a, h + 1, 2, a, h + 1, 2, CASTLE);
        if a % 5 < 3 {
            fill(&mut b, a, h + 2, 2, a, h + 3, 2, CASTLE);
        }
        fill(&mut b, a, h + 1, nc - 1, a, h + 1, nc - 1, CASTLE);
    }
    match var {
        1 if len >= 16 => {
            let m = len / 2;
            clear(&mut b, m - 3, 1, 0, m + 2, 9.min(h - 3), nc - 1);
        }
        2 if len >= 16 => {
            let n = 1 + (len / 40);
            for i in 0..n {
                let m = (len * (i + 1) / (n + 1)) + ((rnd(i, 3, 1, seed) - 0.5) * 6.0) as i32;
                let wdt = 3 + (rnd(i, 4, 1, seed) * 4.0) as i32;
                let depth = h / 3 + (rnd(i, 5, 1, seed) * (h as f32 / 3.0)) as i32;
                for k in 0..=depth {
                    let wk = wdt + k / 2;
                    clear(&mut b, (m - wk / 2).max(0), h + 3 - k, 0, (m + wk / 2).min(len - 1), h + 3 - k, nc - 1);
                }
            }
            ruin(&mut b, 0.25, 0.9, h / 2, seed ^ 0xb7);
        }
        _ => {}
    }
    // the ladder up the inner face near the start, with a gap in the lip
    clear(&mut b, 1, h + 1, nc - 1, 2, h + 1, nc - 1);
    let face = nc as f32 * VOXEL;
    let (foot, nrm) = if along_x { (Vec3::new(2.0 * VOXEL, VOXEL, face), Vec3::Z) } else { (Vec3::new(face, VOXEL, (len - 2) as f32 * VOXEL), Vec3::X) };
    ladder(out, foot, (h + 1) as f32 * VOXEL, nrm, true, seed);
    moss(&mut b, 5, seed ^ 0x33);
    b
}

// ---------------------------------------------------------------- gate tower

/// A gatehouse: a vaulted passage through the middle (front to back), two round flanking
/// towers on the outer face (-z) rising above the gate block, a guard floor over the passage
/// with a ladder up from it to the roof walk; battlements, coned towers, or a ruin.
fn gate_tower(s: Size, var: u8, seed: u32, out: &mut Vec<Piece>) -> Blueprint {
    let (w, d, h) = (s.w, s.d, s.h);
    let rt = (w as f32 / 5.0).clamp(3.0, 7.0);
    let m = rt.ceil() as i32 + 1;
    let (nx, nz) = (w, d + m);
    let th = h + 6;
    let ruined = var == 2;
    let mut b = Blueprint::new("Gate Tower", v(nx, th + 1, nz), false);
    let (z0, z1) = (m, nz - 1);
    let t = 3;
    b.fill(v(0, 0, z0), v(nx - 1, 0, z1), RUBBLE);
    shell(&mut b, v(0, 1, z0), v(nx - 1, h, z1), t, CASTLE);
    let gw = (w / 5).clamp(4, 8);
    let gh = (h / 2).clamp(7, 12);
    let cx = nx / 2;
    let up = gh + 2;
    b.fill(v(t, up, z0 + t), v(nx - 1 - t, up, z1 - t), OAK);
    if !ruined {
        b.fill(v(0, h, z0), v(nx - 1, h, z1), CASTLE);
    }
    // the passage walls inside the block
    b.fill(v(cx - gw / 2 - 2, 1, z0), v(cx - gw / 2 - 1, up - 1, z1), CASTLE);
    b.fill(v(cx + gw / 2, 1, z0), v(cx + gw / 2 + 1, up - 1, z1), CASTLE);
    // the flanking towers, centred on the outer face either side of the passage
    let fit = |x: f32| x.clamp(rt, nx as f32 - 1.0 - rt);
    let towers = [(fit((cx - gw / 2 - 1) as f32 - rt + 0.5), z0 as f32), (fit((cx + gw / 2) as f32 + rt - 0.5), z0 as f32)];
    for &(tx, tz) in &towers {
        for x in 0..nx {
            for z in 0..nz {
                let r = ((x as f32 - tx).powi(2) + (z as f32 - tz).powi(2)).sqrt();
                if r > rt {
                    continue;
                }
                b.set(v(x, 0, z), sv(RUBBLE));
                for y in 1..=th {
                    b.set(v(x, y, z), sv(CASTLE));
                }
            }
        }
        let rs = (rt + SKIN_V) * VOXEL;
        // the half inside the gate block has no facing up to its roof walk
        let mut opens: Vec<(f32, f32, f32, f32)> = vec![(PI * 0.5, rs * (PI * 0.5 + 0.05), 0.0, (h + 1) as f32 * VOXEL)];
        for (k, y) in [(0, 5), (1, h / 2 + 2), (2, h - 2)] {
            let a = -PI * 0.5 + (rnd(k, 1, 2, seed) - 0.5) * 1.6;
            cut_through(&mut b, (tx + a.cos() * (rt - 1.5), tz + a.sin() * (rt - 1.5)), (a.cos(), a.sin()), 2.5, 0.0, y, y + 2);
            opens.push((a, 0.35, y as f32 * VOXEL, (y + 3) as f32 * VOXEL));
        }
        if !ruined {
            opens.push((PI * 0.5, 0.65, (h + 1) as f32 * VOXEL, (h + 5) as f32 * VOXEL));
        }
        let topm = if ruined { (gh + 3) as f32 * VOXEL } else { (th + 1) as f32 * VOXEL };
        facing(out, (tx + 0.5) * VOXEL, (tz + 0.5) * VOXEL, 0.0, topm, rs, rs, &[], &opens, seed);
    }
    b.clear(v(cx - gw / 2, 1, 0), v(cx + gw / 2 - 1, gh, nz - 1));
    // a portcullis slot across the passage behind the outer arch
    b.clear(v(cx - gw / 2 - 1, gh - 1, z0 + 1), v(cx + gw / 2, up - 1, z0 + 1));
    // windows over the arch, both faces
    for &(z, dz) in &[(z0, 1), (z1, -1)] {
        for (i, x) in [cx - gw / 2 - 1, cx + gw / 2 - 1].into_iter().enumerate() {
            if rnd(i as i32, z, 5, seed) < 0.8 {
                for k in 0..t {
                    b.clear(v(x, up + 2, z + k * dz), v(x + 1, up + 5, z + k * dz));
                }
            }
        }
    }
    // a ladder up the passage wall into the guard floor, and one from it to the roof
    let zc = (z0 + z1 + 1) / 2;
    b.clear(v(cx + gw / 2 - 2, up, zc - 1), v(cx + gw / 2 - 1, up, zc));
    ladder(out, Vec3::new((cx + gw / 2) as f32 * VOXEL, VOXEL, zc as f32 * VOXEL), (up + 1) as f32 * VOXEL, -Vec3::X, true, seed);
    if !ruined {
        let xf = nx - t;
        b.clear(v(xf - 2, h, zc - 1), v(xf - 1, h, zc));
        ladder(out, Vec3::new(xf as f32 * VOXEL, (up + 1) as f32 * VOXEL, zc as f32 * VOXEL), (h + 1) as f32 * VOXEL, -Vec3::X, true, seed);
        // the tower tops are reached from the roof walk through a doorway each
        for &(tx, tz) in &towers {
            let a = PI * 0.5;
            cut_through(&mut b, (tx, tz), (a.cos(), a.sin()), rt + 1.0, 0.5, h + 1, h + 4);
            b.fill(v((tx - rt) as i32, th, (tz - rt) as i32).max(IVec3::ZERO), v((tx + rt) as i32, th, (tz).min(nz as f32 - 1.0) as i32), CASTLE);
        }
        let top = (h + 1) as f32 * VOXEL;
        out.push(piece("Battlements", rect(0.0, z0 as f32 * VOXEL, nx as f32 * VOXEL, (z1 + 1) as f32 * VOXEL, top), true, seed));
        for &(tx, tz) in &towers {
            let c = Vec3::new((tx + 0.5) * VOXEL, (th + 1) as f32 * VOXEL, (tz + 0.5) * VOXEL);
            let o = ring(c, (rt + SKIN_V) * VOXEL, 20);
            if var == 1 {
                out.push(Piece { scale: 1.5, ..piece("Conical Roof", o, true, seed) });
            } else {
                out.push(piece("Battlements", o, true, seed));
            }
        }
    } else {
        ruin(&mut b, 0.5, 1.2, gh + 3, seed ^ 0x7a11);
    }
    moss(&mut b, 6, seed ^ 0x33);
    b
}

// ---------------------------------------------------------------- terrace

/// A terrace: a level platform `h` up, its retaining walls battered back 1 in 6 over an earth
/// core, a lime string course under the top; paved with a parapet (gaps mid-side where stairs
/// land), grassed with an open edge, or paved with buttresses standing out of the batter.
fn terrace(s: Size, var: u8, seed: u32) -> Blueprint {
    let (w, d, h) = (s.w, s.d, s.h);
    let par = if var == 0 { 2 } else { 0 };
    let mut b = Blueprint::new("Terrace", v(w, h + par + 1, d), false);
    let skin = 3;
    let buttress = |x: i32, z: i32| var == 2 && ((x.min(w - 1 - x) < 4 && z % 12 < 3) || (z.min(d - 1 - z) < 4 && x % 12 < 3));
    for y in 0..=h {
        let i = y / 6;
        for x in 0..w {
            for z in 0..d {
                let e = x.min(w - 1 - x).min(z).min(d - 1 - z);
                let inside = e >= i || (buttress(x, z) && y < h);
                if !inside {
                    continue;
                }
                let edge = e < i + skin;
                let m = if y == h {
                    if var == 1 && !edge {
                        GRASS
                    } else {
                        RUBBLE
                    }
                } else if edge {
                    if y == h - 1 {
                        LIME
                    } else {
                        CASTLE
                    }
                } else {
                    EARTH
                };
                b.set(v(x, y, z), sv(m));
            }
        }
    }
    if var == 0 {
        let i = h / 6;
        let (cxm, czm) = (w / 2, d / 2);
        for x in i..w - i {
            for z in i..d - i {
                let e = (x - i).min(w - 1 - i - x).min(z - i).min(d - 1 - i - z);
                if e != 0 {
                    continue;
                }
                let gap = ((x - cxm).abs() <= 2 && (z == i || z == d - 1 - i)) || ((z - czm).abs() <= 2 && (x == i || x == w - 1 - i));
                if !gap {
                    b.fill(v(x, h + 1, z), v(x, h + 2, z), CASTLE);
                }
            }
        }
    }
    let _ = seed;
    moss(&mut b, 4, seed ^ 0x33);
    b
}

// ---------------------------------------------------------------- round foundation

/// A true round foundation: a drum of ashlar on a rubble footing, paved on top, in a smooth
/// round facing with a molded coping at its rim (the voxels carry collision, building on top
/// and the tools' aim); as a bastion with battlements round the rim, or as three round steps
/// rising to a dais.
fn round_foundation(s: Size, var: u8, seed: u32, out: &mut Vec<Piece>) -> Blueprint {
    let dm = s.w.min(s.d);
    let h = s.h.max(1);
    let n = dm + 2;
    let tiers = if var == 2 { 3 } else { 1 };
    let mut b = Blueprint::new("Round Foundation", v(n, h + 1, n), false);
    let c = (n as f32 - 1.0) * 0.5;
    let r_out = dm as f32 * 0.5 - 0.3;
    let (mx, mz) = (n as f32 * 0.5 * VOXEL, n as f32 * 0.5 * VOXEL);
    let step_in = (dm as f32 / 10.0).clamp(1.5, 4.0);
    for k in 0..tiers {
        let rk = r_out - k as f32 * step_in;
        if rk < 2.0 {
            break;
        }
        let (y0, y1) = if tiers == 1 { (0, h - 1) } else { (k * h / 3, ((k + 1) * h / 3).max(k * h / 3 + 1) - 1) };
        for x in 0..n {
            for z in 0..n {
                let r = ((x as f32 - c).powi(2) + (z as f32 - c).powi(2)).sqrt();
                if r <= rk {
                    b.fill(v(x, y0, z), v(x, y1, z), CASTLE);
                    b.set(v(x, y1, z), sv(RUBBLE));
                }
            }
        }
        let rs = (rk + SKIN_V) * VOXEL;
        let ytop = (y1 + 1) as f32 * VOXEL;
        facing(out, mx, mz, y0 as f32 * VOXEL, ytop, rs, rs, &[], &[], seed);
        coping(out, mx, mz, ytop, rs, seed);
        if var == 1 {
            out.push(piece("Battlements", ring(Vec3::new(mx, ytop, mz), rs, ((rs * 3.0) as usize).clamp(16, 64)), true, seed));
        }
    }
    b
}

// ---------------------------------------------------------------- crag

/// A crag: a massif of cliff rock unioned into the ground round `center` (voxels; y = the
/// ground there): steep rounded-rectangle faces with vertical gullies, strata ledges in
/// bands of rock and basalt and a little lean-in toward the top; a flat grassy top to build
/// on, a peak, or a cluster of spires. Smooth (terrain densities); never eats buildings.
pub fn crag_into(w: &mut World, center: IVec3, s: Size, var: u8, seed: u32) -> Edit {
    let s = clamp("Crag", s);
    let (hx, hz) = (s.w as f32 * 0.5, s.d as f32 * 0.5);
    let lo = IVec3::new(center.x - s.w / 2, 0, center.z - s.d / 2);
    // the ground under the footprint: the crag roots below its lowest point
    let mut gs = Vec::new();
    for z in (0..s.d).step_by(4) {
        for x in (0..s.w).step_by(4) {
            gs.push(crate::blueprint::ground_y(w, lo.x + x, lo.z + z, center.y));
        }
    }
    gs.sort_unstable();
    let g_min = gs.first().copied().unwrap_or(center.y);
    let g_ref = gs.get(gs.len() / 2).copied().unwrap_or(center.y);
    let y0 = g_min - 6;
    let y1 = g_ref + s.h + 2;
    w.ensure(IVec3::new(lo.x, y0, lo.z), IVec3::new(lo.x + s.w, y1, lo.z + s.d));
    let band = 6.0 + rnd(1, 2, 3, seed) * 4.0;
    let spires: Vec<(f32, f32, f32, f32)> = (0..5)
        .map(|k| {
            let a = rnd(k, 1, 9, seed) * TAU;
            let rr = rnd(k, 2, 9, seed).sqrt() * 0.55;
            (a.cos() * rr, a.sin() * rr, 0.18 + rnd(k, 3, 9, seed) * 0.16, 0.6 + rnd(k, 4, 9, seed) * 0.4)
        })
        .collect();
    let rmin = hx.min(hz);
    let mut ed = Edit::new();
    for z in 0..s.d {
        for x in 0..s.w {
            let u = (x as f32 + 0.5 - hx) / hx;
            let q = (z as f32 + 0.5 - hz) / hz;
            let rho = (u.abs().powf(2.6) + q.abs().powf(2.6)).powf(1.0 / 2.6);
            if rho > 1.35 {
                continue;
            }
            let th = q.atan2(u);
            let (ca, sa) = (th.cos() * 2.2, th.sin() * 2.2);
            // the top over this column (voxels above g_ref)
            let hf = s.h as f32;
            let top = match var {
                1 => hf * (1.0 - 0.72 * rho.powf(1.5)) + fbm2(u * 3.0, q * 3.0, 3, seed ^ 0x99) * hf * 0.08,
                2 => {
                    let mut t = hf * (0.45 - 0.25 * rho * rho);
                    for &(sx, sz, sr, sh) in &spires {
                        let dd = ((u - sx).powi(2) + (q - sz).powi(2)).sqrt() / sr;
                        t = t.max(hf * sh * (1.0 - dd.powf(1.4)));
                    }
                    t
                }
                3 => hf + fbm2(u * 4.0, q * 4.0, 2, seed ^ 0x99) * 1.0,
                _ => hf * (1.0 - 0.05 * rho.powi(6)) + fbm2(u * 4.0, q * 4.0, 2, seed ^ 0x99) * 1.5,
            };
            // the terraced crag steps in at a third and two thirds of its height: shelves to
            // build on, each a ring of flat ground round the tier above
            let tier = |y: i32| -> f32 {
                if var != 3 {
                    return 1.0;
                }
                let tr = (y - g_ref) as f32 / hf;
                if tr < 0.0 {
                    1.0
                } else {
                    1.0 - 0.21 * (tr * 3.0).floor().min(2.0)
                }
            };
            let gx = lo.x + x;
            let gz = lo.z + z;
            for y in y0..=y1 {
                let tr = (y - g_ref) as f32 / hf;
                // the face: gullies (low vertical frequency), strata ledges, lean-in
                let gully = fbm2(ca + y as f32 * 0.012, sa - y as f32 * 0.009, 3, seed) * 0.14;
                let bi = (y as f32 / band).floor() as i32;
                let ledge = (rnd(bi, 7, 7, seed) - 0.5) * 0.08;
                let lean = 0.1 * tr.clamp(0.0, 1.0).powf(1.3);
                let rlim = (1.0 + gully + ledge - lean) * tier(y);
                let ds = (rlim - rho) * rmin;
                let dt = g_ref as f32 + top - y as f32;
                let dd = ds.min(dt);
                if dd < -1.5 {
                    continue;
                }
                let den = (128.0 + dd * 110.0).clamp(0.0, 255.0) as u8;
                let p = IVec3::new(gx, y, gz);
                let old = w.get(p);
                if family(old.mat) == Family::Building || den <= old.den {
                    continue;
                }
                // a shelf: inside here, outside the tier above
                let shelf = var == 3 && ds > 0.0 && ((1.0 + gully + ledge - lean) * tier(y + 1) - rho) * rmin < 0.0;
                let flat_top = (dt < 1.2 && ds > 1.5 && var != 2) || shelf;
                let mat = if flat_top {
                    if fbm2(u * 9.0, q * 9.0, 2, seed ^ 5) > 0.1 {
                        MOSSY
                    } else {
                        GRASS
                    }
                } else if bi % 3 == 0 && rnd(bi, 1, 5, seed) < 0.6 {
                    BASALT
                } else {
                    ROCK
                };
                let new = Vox { mat: if old.den > 0 && family(old.mat) == Family::Terrain && den < 160 { old.mat } else { mat }, den };
                if new != old {
                    ed.push((p, w.set(p, new)));
                }
            }
        }
    }
    let _ = AIR;
    ed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_structure_generates_within_its_limits() {
        for (name, _) in STRUCTURES {
            if name == "Crag" {
                continue;
            }
            let (lo, hi) = limits(name);
            for s in [lo, default_size(name), Size { w: hi.w.min(80), d: hi.d.min(80), h: hi.h.min(80) }] {
                for var in 0..variants(name).len() as u8 {
                    let g = generate(name, s, var, 7).expect(name);
                    let solid = g.bp.v.iter().filter(|x| x.solid()).count();
                    assert!(solid > 100 || s.w * s.d * s.h < 600, "{name} {s:?} var {var}: only {solid} voxels");
                    for p in &g.arch {
                        assert!(crate::arch::def(p.def).is_some(), "{name}: unknown piece {}", p.def);
                        assert!(p.scale > 0.0);
                        for q in &p.pts {
                            let d = g.bp.dims.as_vec3() * VOXEL;
                            assert!(q.x >= -0.6 && q.z >= -0.6 && q.x <= d.x + 0.6 && q.z <= d.z + 0.6 && q.y <= d.y + 0.6, "{name} var {var}: {} point {q} outside {d}", p.def);
                        }
                    }
                }
            }
        }
    }

    /// The doorway at +z really opens into the building: walking in from the front at
    /// ground level meets air for a few metres.
    #[test]
    fn doorways_open_into_the_ground_floor() {
        for name in ["Tower", "Square Tower", "Keep", "House", "Chapel"] {
            let g = generate(name, default_size(name), 0, 3).unwrap();
            let d = g.bp.dims;
            let cx = d.x / 2 - 1;
            let mut open = 0;
            for z in (0..d.z).rev() {
                if g.bp.get(IVec3::new(cx, 2, z)).solid() || g.bp.get(IVec3::new(cx, 3, z)).solid() {
                    break;
                }
                open += 1;
            }
            assert!(open >= 6, "{name}: only {open} open cells in from the front at x {cx}");
        }
    }

    #[test]
    fn towers_carry_their_ladders_and_crowns() {
        let g = generate("Tower", Size { w: 16, d: 16, h: 40 }, 1, 9).unwrap();
        assert!(g.tops);
        assert_eq!(g.arch.iter().filter(|p| p.def == "Conical Roof").count(), 1);
        let ladders = g.arch.iter().filter(|p| p.def.ends_with("Ladder")).count();
        assert!(ladders >= 4, "{ladders} ladders");
        let broken = generate("Tower", Size { w: 16, d: 16, h: 40 }, 3, 9).unwrap();
        assert!(!broken.tops);
    }
}
