//! The mountain kit's rock modules (docs/MOUNTAIN_KIT.md), after the user's MT reference
//! sheets: real rock built the way Crimson Desert builds it - big flat-faced chunks (beds of
//! jointed blocks, faceted boulders, slabs) - with the fine relief left to the limestone
//! texture's parallax. Each module is a blueprint of 0.5 m voxels, placed like a kit (R turns,
//! M mirrors); its rock grows out of the ground and merges with rock already there. Modules
//! face -z (their front) and stand on y = 0 (the ground), reaching `ROOT_M` below it.

use crate::blueprint::Blueprint;
use crate::noise::{fbm2, hash, rnd};
use crate::voxel::{Vox, ISO, VOXEL};
use crate::worldgen::{BASALT, GRASS, GRAVEL, MOSS, MUD, ROCK, SNOW};
use std::sync::atomic::{AtomicU32, AtomicU8, Ordering};
use bevy::math::{IVec3, Vec3};

/// How far (m) every module reaches below its base, so it sits into sloping ground.
pub const ROOT_M: f32 = 2.0;
/// The same in voxels (the placement sinks the anchor this far).
pub const ROOT: i32 = (ROOT_M / VOXEL) as i32;
/// Room (m) round the nominal footprint for talus and leaning blocks.
const PAD: f32 = 3.0;

/// Where on the mountain a piece stands: the same landform weathers differently in each.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Env {
    /// pale limestone in tall jointed blocks (the reference sheets)
    Limestone,
    /// swamp and flooded ground: worn rounder, dark below the waterline, mud and heavy moss
    Drowned,
    /// ice and snow: frost-wedged, narrow sharp blocks with wide joints, snow on every ledge
    Frost,
    /// the lava ground: black basalt in hexagonal columns, ash grit at the foot
    Basalt,
    /// the fallen kingdom's mark: quarried flat faces, square steps, no natural fractures
    Kingdom,
}

pub const ENVS: [(Env, &str); 5] = [(Env::Limestone, "limestone"), (Env::Drowned, "drowned (swamp, flooded)"), (Env::Frost, "frost (ice, snow)"), (Env::Basalt, "basalt (lava)"), (Env::Kingdom, "kingdom-cut (quarried)")];

/// The environment and the variation the next module is built in (B and T while placing);
/// `REV` counts their changes, so the placement rebuilds its preview.
pub static ENV: AtomicU8 = AtomicU8::new(0);
pub static VAR: AtomicU32 = AtomicU32::new(0);
pub static REV: AtomicU32 = AtomicU32::new(0);
/// Where a drag build of a part started (m), while the button is held.
pub static DRAG: std::sync::Mutex<Option<Vec3>> = std::sync::Mutex::new(None);

/// The tool shed's shelves, in picker order: what holds the mountain up (base), its faces,
/// corners, edges and ledges, its tops, the cuts and openings through it, water, snow and ice,
/// the fallen kingdom's marks, and whole set pieces.
pub const CATS: [&str; 10] = ["BASE", "FACES", "CORNERS", "EDGES", "TOPS", "CUTS", "WATER", "SNOW & ICE", "KINGDOM", "SETS"];

/// The shelf a part sits on (by its code).
pub fn cat(name: &str) -> &'static str {
    match name.get(..4).unwrap_or("") {
        "MT09" | "MT29" | "MT70" | "MT72" | "MT84" | "MT85" | "MT86" | "MT87" | "MT88" | "MT97" | "ML03" | "ML05" | "MS02" | "MS03" => "BASE",
        "ML01" => "FACES",
        "ML02" | "ML06" => "CUTS",
        "MS01" => "EDGES",
        "MS05" => "WATER",
        "MT01" | "MT28" | "MT78" | "MT96" => "FACES",
        "MT02" | "MT03" | "MT05" | "MT79" => "CORNERS",
        "MT04" | "MT10" | "MT31" | "MT75" | "MT89" => "EDGES",
        "MT06" | "MT12" | "MT63" | "MT82" | "MT83" | "MT81" => "TOPS",
        "MT07" | "MT73" | "MT74" | "MT77" | "MT80" | "MT98" => "CUTS",
        "MT17" | "MT64" | "MT90" | "MT91" | "MT92" | "MT93" | "MT99" => "WATER",
        "MT15" | "MT16" | "MT37" | "MT71" | "MT76" | "MT94" | "MT95" => "SNOW & ICE",
        c if c.starts_with("MK") => "KINGDOM",
        c if c.starts_with("MD") => "SETS",
        _ => "BASE",
    }
}

/// The size (m) a part is built at when it is clicked down (x, height, z).
pub fn size_of(name: &str) -> Option<(f32, f32, f32)> {
    MODULES.iter().find(|m| m.name == name).map(|m| m.size)
}

pub fn env() -> Env {
    ENVS[ENV.load(Ordering::Relaxed) as usize % ENVS.len()].0
}

pub fn env_name() -> &'static str {
    ENVS[ENV.load(Ordering::Relaxed) as usize % ENVS.len()].1
}

pub struct Module {
    pub name: &'static str,
    pub short: &'static str,
    /// width (x), height, depth (z) in metres
    pub size: (f32, f32, f32),
    /// how far (m) it reaches below its base (its root, or a shaft it digs)
    pub below: f32,
    build: fn(&mut Rng) -> Rock,
}

const fn m(name: &'static str, short: &'static str, size: (f32, f32, f32), build: fn(&mut Rng) -> Rock) -> Module {
    Module { name, short, size, below: ROOT_M, build }
}

/// A blueprint voxel that clears the world where it lands (a shaft, a cave dug into the ground).
pub const CARVE: u8 = 254;

/// How many voxels the module called `name` sinks below the ground it is put on.
pub fn root(name: &str) -> i32 {
    MODULES.iter().find(|m| m.name == name).map_or(ROOT, |m| (m.below / VOXEL).round() as i32)
}

pub const MODULES: [Module; 39] = [
    m("MT01 Limestone Cliff Panel", "Panel", (16.0, 20.0, 7.0), cliff_panel),
    m("MT02 Cliff Outer Corner", "Out Corner", (12.0, 20.0, 12.0), outer_corner),
    m("MT03 Cliff Inner Corner", "In Corner", (14.0, 22.0, 14.0), inner_corner),
    m("MT04 Overhang Brow Band", "Brow", (16.0, 10.0, 12.0), overhang_brow),
    m("MT05 Buttress Prow", "Prow", (14.0, 28.0, 14.0), buttress_prow),
    m("MT06 Arete Ridge Segment", "Arete", (30.0, 18.0, 10.0), arete),
    m("MT07 Couloir Gully", "Couloir", (14.0, 22.0, 10.0), couloir),
    m("MT09 Boulder Cluster", "Boulders", (8.0, 6.0, 8.0), boulders),
    m("MT10 Ledge Shelf", "Ledge", (10.0, 10.0, 8.0), ledge_shelf),
    m("MT12 Pinnacle Tower", "Pinnacle", (8.0, 24.0, 8.0), pinnacle),
    m("MT15 Snow Cornice Cap", "Cornice", (12.0, 9.0, 8.0), snow_cornice),
    m("MT16 Snow Ledge Patch", "Snow Ledge", (12.0, 8.0, 10.0), snow_ledge),
    m("MT17 Waterfall Lip", "Fall Lip", (16.0, 14.0, 14.0), waterfall_lip),
    m("MT28 Grass-Ledge Cliff", "Grass Ledges", (16.0, 20.0, 12.0), grass_ledge_cliff),
    m("MT29 Dry Karst Stream", "Karst Stream", (20.0, 2.5, 12.0), karst_stream),
    m("MT31 Rest Seat Shelf", "Rest Shelf", (14.0, 6.0, 10.0), rest_shelf),
    m("MT63 Pinnacle Ridge", "Pinn. Ridge", (30.0, 22.0, 12.0), pinnacle_ridge),
    m("MT64 Twin Waterfall Cliff", "Twin Falls", (18.0, 18.0, 10.0), twin_falls),
    m("MT70 Talus Apron", "Talus", (16.0, 8.0, 12.0), talus_apron),
    m("MT71 Snow-Rock Transition Band", "Snow Band", (14.0, 10.0, 12.0), snow_band),
    m("MT72 Glacial Valley Floor", "Valley Floor", (24.0, 3.0, 24.0), valley_floor),
    m("MT73 Cave Mouth Recess", "Cave Mouth", (14.0, 12.0, 12.0), cave_mouth),
    m("MT74 Natural Rock Arch", "Arch", (24.0, 13.0, 7.0), rock_arch),
    Module { name: "MT77 Collapsed Shaft", short: "Shaft", size: (16.0, 3.0, 16.0), below: 12.0, build: collapsed_shaft },
    m("MK01 Quarry Face", "Quarry", (16.0, 14.0, 12.0), quarry_face),
    m("MK02 Carved Cliff Stair", "Cut Stair", (10.0, 12.0, 16.0), carved_stair),
    m("MK03 Rock-Cut Dwelling Front", "Dwellings", (16.0, 12.0, 10.0), dwelling_front),
    m("MK04 Terrace Retaining Walls", "Terraces", (20.0, 6.0, 14.0), terrace_walls),
    m("MK05 Aqueduct Cut", "Aqueduct", (20.0, 10.0, 8.0), aqueduct_cut),
    m("MK09 Shrine Niche Face", "Shrine", (10.0, 11.0, 6.0), shrine_niche),
    m("ML01 Basalt Column Cliff", "Basalt Cliff", (16.0, 18.0, 8.0), basalt_cliff),
    m("ML02 Lava Tube Mouth", "Lava Tube", (14.0, 9.0, 14.0), lava_tube),
    m("ML03 Cooled Flow Lobe", "Flow Lobe", (20.0, 3.0, 16.0), flow_lobe),
    m("ML05 Obsidian Shard Field", "Obsidian", (12.0, 3.0, 12.0), shard_field),
    Module { name: "ML06 Fissure Vent", short: "Fissure", size: (16.0, 4.0, 10.0), below: 8.0, build: fissure_vent },
    m("MS01 Drowned Ledge", "Drowned Ledge", (16.0, 4.0, 10.0), drowned_ledge),
    m("MS02 Root-Bound Outcrop", "Root Outcrop", (10.0, 7.0, 10.0), root_outcrop),
    m("MS03 Sinking Slab Causeway", "Causeway", (24.0, 2.0, 5.0), causeway),
    Module { name: "MS05 Mossy Boulder Pool", short: "Moss Pool", size: (12.0, 3.0, 12.0), below: 3.0, build: moss_pool },
];

pub fn is_module(name: &str) -> bool {
    MODULES.iter().any(|m| m.name == name)
}

/// The module called `name`, baked to voxels.
pub fn module(name: &str) -> Option<Blueprint> {
    module_scaled(name, Vec3::ONE)
}

/// How many voxels the module called `name`, built `sy` times its height, sinks below the
/// ground it is put on.
pub fn root_scaled(name: &str, sy: f32) -> i32 {
    MODULES.iter().find(|m| m.name == name).map_or(ROOT, |m| (m.below * sy / VOXEL).round() as i32)
}

/// A chunk stretched by `s` (each axis): its faces stay flat.
fn scale_chunk(c: &mut Chunk, s: Vec3) {
    for (n, d) in &mut c.planes {
        let m = *n / s;
        let l = m.length();
        *n = m / l;
        *d /= l;
    }
    c.c *= s;
    c.rad *= s.max_element();
}

/// The module called `name` built `s` times its size (the drag build: one big piece, not a
/// row of copies), baked to voxels.
pub fn module_scaled(name: &str, s: Vec3) -> Option<Blueprint> {
    let m = MODULES.iter().find(|m| m.name == name)?;
    let env = env();
    let seed = name.bytes().fold(0x811c_9dc5u32, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193)) ^ VAR.load(Ordering::Relaxed).wrapping_mul(0x9e37_79b9);
    let mut r = Rng { seed, n: std::cell::Cell::new(0), env };
    let mut rock = (m.build)(&mut r);
    let env = r.env;
    rock.fin = match env {
        Env::Limestone => rock.fin,
        Env::Drowned => Finish { moss: (rock.fin.moss + 0.45).min(0.9), grass: 0.05, snow: 0.0 },
        Env::Frost => Finish { snow: (rock.fin.snow + 0.55).min(0.95), moss: 0.0, grass: 0.0 },
        Env::Basalt => Finish::default(),
        Env::Kingdom => Finish { moss: rock.fin.moss * 0.6, ..rock.fin },
    };
    if env == Env::Basalt {
        for c in &mut rock.chunks {
            c.mat = BASALT;
        }
    }
    if s != Vec3::ONE {
        for c in rock.chunks.iter_mut().chain(rock.cuts.iter_mut()).chain(rock.carve.iter_mut()).chain(rock.wet.iter_mut()) {
            scale_chunk(c, s);
        }
    }
    Some(bake(m.name, (m.size.0 * s.x, m.size.1 * s.y, m.size.2 * s.z), m.below * s.y, &rock, seed, env))
}

pub struct Rng {
    seed: u32,
    n: std::cell::Cell<i32>,
    env: Env,
}

impl Rng {
    fn f(&self) -> f32 {
        self.n.set(self.n.get() + 1);
        rnd(self.n.get(), 17, 5, self.seed)
    }
    fn r(&self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
    fn chance(&self, p: f32) -> bool {
        self.f() < p
    }
}

/// A convex rock chunk: the inside of its planes (normal, offset) - flat faces, hard edges.
#[derive(Clone)]
struct Chunk {
    planes: Vec<(Vec3, f32)>,
    c: Vec3,
    rad: f32,
    mat: u8,
}

impl Chunk {
    fn sdf(&self, p: Vec3) -> f32 {
        self.planes.iter().fold(f32::MIN, |m, (n, d)| m.max(n.dot(p) - d))
    }

    /// The chunk with one more face (normal `n`) through the point `at`.
    fn cut(mut self, n: Vec3, at: Vec3) -> Chunk {
        let n = n.normalize();
        self.planes.push((n, n.dot(at)));
        self
    }
}

/// What a module is made of: its rock chunks, chunks cut away from it, places where its face
/// runs wet and dark, and what lies on its flat tops.
struct Rock {
    chunks: Vec<Chunk>,
    cuts: Vec<Chunk>,
    /// the world cleared inside these (below the ground too)
    carve: Vec<Chunk>,
    wet: Vec<Chunk>,
    fin: Finish,
}

/// Shares of the flat tops under snow, moss and grass.
#[derive(Clone, Copy, Default)]
struct Finish {
    snow: f32,
    moss: f32,
    grass: f32,
}

/// A plain box (centre, half sizes), square to the axes.
fn cube(c: Vec3, e: Vec3, mat: u8) -> Chunk {
    let mut planes = Vec::with_capacity(6);
    for (i, ax) in [Vec3::X, Vec3::Y, Vec3::Z].into_iter().enumerate() {
        planes.push((ax, ax.dot(c) + e[i]));
        planes.push((-ax, -ax.dot(c) + e[i]));
    }
    Chunk { planes, c, rad: e.length() + 0.5, mat }
}

/// How a block's edges are broken (m): faces tilted by up to `tilt`, edges cut off by
/// `edge` (with chance `edge_p`), corners by `corner` (chance `corner_p`); `front` keeps the
/// cuts to the edges round its front face (local -z), so a wall of them reads as one face
/// with thin joints instead of a stack of cushions.
#[derive(Clone, Copy)]
struct Cut {
    tilt: f32,
    edge: (f32, f32),
    edge_p: f32,
    corner: (f32, f32),
    corner_p: f32,
    front: bool,
}

/// Jointed bedrock: near-flush faces, thin V joints.
const JOINTED: Cut = Cut { tilt: 0.02, edge: (0.12, 0.38), edge_p: 0.75, corner: (0.2, 0.6), corner_p: 0.15, front: true };
/// A free block (a pinnacle's drums, a ridge's body): broken all round, still flat-faced.
const BLOCKY: Cut = Cut { tilt: 0.03, edge: (0.15, 0.55), edge_p: 0.6, corner: (0.3, 1.0), corner_p: 0.3, front: false };
/// Weathered slabs: heavy facets (a brow's underside).
const WORN: Cut = Cut { tilt: 0.05, edge: (0.3, 1.0), edge_p: 0.8, corner: (0.5, 1.4), corner_p: 0.45, front: false };
/// Spires and drips: big corner cuts toward a point.
const SHARP: Cut = Cut { tilt: 0.04, edge: (0.2, 0.8), edge_p: 0.7, corner: (0.6, 2.0), corner_p: 0.6, front: false };

/// A block: centre `c`, half sizes `e` along (`u`, up, `u` turned a quarter left), its edges
/// broken as `k` says.
fn block(r: &Rng, c: Vec3, e: Vec3, u: Vec3, k: Cut, mat: u8) -> Chunk {
    let ax = [u, Vec3::Y, Vec3::new(-u.z, 0.0, u.x)];
    let mut planes = Vec::with_capacity(32);
    let jit = |r: &Rng, t: f32| Vec3::new(r.r(-t, t), r.r(-t, t) * 0.6, r.r(-t, t));
    for i in 0..3 {
        for sg in [-1.0f32, 1.0] {
            let n = (ax[i] * sg + jit(r, k.tilt)).normalize();
            planes.push((n, n.dot(c + ax[i] * sg * e[i])));
        }
    }
    let lim = e.min_element() * 0.8;
    for i in 0..3 {
        for j in (i + 1)..3 {
            for si in [-1.0f32, 1.0] {
                for sj in [-1.0f32, 1.0] {
                    // a front-only block breaks just the edges of its front face (local -z)
                    if k.front && !(j == 2 && sj < 0.0) {
                        continue;
                    }
                    if !r.chance(k.edge_p) {
                        continue;
                    }
                    let n = (ax[i] * si + ax[j] * sj + jit(r, 0.2)).normalize();
                    let edge = c + ax[i] * si * e[i] + ax[j] * sj * e[j];
                    planes.push((n, n.dot(edge) - r.r(k.edge.0, k.edge.1).min(lim)));
                }
            }
        }
    }
    for q in 0..8 {
        let sg = [if q & 1 == 0 { -1.0 } else { 1.0 }, if q & 2 == 0 { -1.0 } else { 1.0 }, if q & 4 == 0 { -1.0 } else { 1.0 }];
        if (k.front && sg[2] > 0.0) || !r.chance(k.corner_p) {
            continue;
        }
        let n = (ax[0] * sg[0] + ax[1] * sg[1] + ax[2] * sg[2] + jit(r, 0.3)).normalize();
        let corner = c + ax[0] * sg[0] * e[0] + ax[1] * sg[1] * e[1] + ax[2] * sg[2] * e[2];
        planes.push((n, n.dot(corner) - r.r(k.corner.0, k.corner.1).min(lim * 1.5)));
    }
    Chunk { planes, c, rad: e.length() + 0.5, mat }
}

/// A faceted boulder: `facets` flat faces round an ellipsoid of radii `rad` (turned at random),
/// each pulled in a little, on a flat bed.
fn boulder(r: &Rng, c: Vec3, rad: Vec3, facets: usize, mat: u8) -> Chunk {
    let (s, co) = r.r(0.0, std::f32::consts::TAU).sin_cos();
    let mut planes = Vec::with_capacity(facets + 1);
    for i in 0..facets {
        let y = 1.0 - 2.0 * (i as f32 + 0.5) / facets as f32;
        let rr = (1.0 - y * y).max(0.0).sqrt();
        let ph = i as f32 * 2.399_963 + r.r(-0.3, 0.3);
        let nl = (Vec3::new(ph.cos() * rr, y, ph.sin() * rr) + Vec3::new(r.r(-0.15, 0.15), r.r(-0.15, 0.15), r.r(-0.15, 0.15))).normalize();
        let h = ((rad.x * nl.x).powi(2) + (rad.y * nl.y).powi(2) + (rad.z * nl.z).powi(2)).sqrt();
        let n = Vec3::new(nl.x * co - nl.z * s, nl.y, nl.x * s + nl.z * co);
        planes.push((n, n.dot(c) + h * r.r(0.74, 1.0)));
    }
    planes.push((Vec3::NEG_Y, -(c.y - rad.y * 0.75)));
    Chunk { planes, c, rad: rad.max_element() * 1.05 + 0.5, mat }
}

/// `n` boulders (radius `size`) lying in the box `a`..`b` on the ground (y = `a.y`).
fn talus(out: &mut Vec<Chunk>, r: &mut Rng, a: Vec3, b: Vec3, n: usize, size: (f32, f32), mat: u8) {
    for _ in 0..n {
        let s = r.r(size.0, size.1);
        let c = Vec3::new(r.r(a.x, b.x), a.y + s * 0.3, r.r(a.z, b.z));
        let rad = Vec3::new(s, s * r.r(0.55, 0.85), s * r.r(0.8, 1.2));
        out.push(boulder(r, c, rad, 11, mat));
    }
}

/// A cliff face: along `u` from `o` for `len`; the rock behind reaches `depth` back.
struct Face {
    o: Vec3,
    u: Vec3,
    len: f32,
    depth: f32,
}

/// How a face's rock is bedded and jointed (m): bed heights and pillar widths, how far single
/// blocks, whole pillars and whole beds stand out or sit back, the joint gap, the edge cuts,
/// the chance a block runs through two beds and the chance a fracture slices its front.
#[derive(Clone, Copy)]
struct Beds {
    bed: (f32, f32),
    width: (f32, f32),
    jut: f32,
    col: f32,
    step: f32,
    joint: f32,
    cut: Cut,
    span: f32,
    fracture: f32,
    mat: u8,
}

/// Rock long under water: flat faces with softened front edges.
const DROWNED: Cut = Cut { tilt: 0.03, edge: (0.3, 0.7), edge_p: 0.9, corner: (0.4, 1.0), corner_p: 0.4, front: true };
/// Frost-shattered: blocks prised loose and tilted, small sharp breaks.
const FROST: Cut = Cut { tilt: 0.09, edge: (0.1, 0.3), edge_p: 0.5, corner: (0.3, 0.9), corner_p: 0.3, front: true };
/// No breaks at all: quarried faces.
const SAWN: Cut = Cut { tilt: 0.0, edge: (0.05, 0.12), edge_p: 0.3, corner: (0.0, 0.0), corner_p: 0.0, front: true };

/// A face's bedding as the environment weathers it.
fn weather(env: Env, b: Beds) -> Beds {
    match env {
        Env::Limestone | Env::Basalt => b,
        Env::Drowned => Beds { cut: DROWNED, fracture: b.fracture * 0.5, ..b },
        Env::Frost => Beds { width: (b.width.0 * 0.7, b.width.1 * 0.8), joint: b.joint * 3.0, jut: b.jut * 2.0, fracture: (b.fracture * 1.6).min(0.95), cut: FROST, ..b },
        Env::Kingdom => Beds { cut: SAWN, fracture: 0.0, jut: 0.0, col: (b.col * 2.0).round() * 0.5, step: 0.0, span: 0.0, ..b },
    }
}

/// A cliff face: pillars of jointed blocks side by side (each pillar standing out or set back
/// as one), crossed by beds that run on across the pillars; from `y0` up to `top(u)`, the face
/// set back `set(u, y)` into the rock, every block reaching back to the face's depth. Some
/// blocks run through two beds, and natural fractures slice angled faces off some fronts.
fn wall(out: &mut Vec<Chunk>, r: &mut Rng, f: &Face, b: &Beds, y0: f32, top: &dyn Fn(f32) -> f32, set: &dyn Fn(f32, f32) -> f32) {
    let w = Vec3::new(-f.u.z, 0.0, f.u.x);
    if r.env == Env::Basalt {
        columns(out, r, f, y0, top, set);
        return;
    }
    let b = &weather(r.env, *b);
    let first = out.len();
    let tmax = (0..=24).map(|i| top(f.len * i as f32 / 24.0)).fold(y0, f32::max);
    let mut beds = vec![y0];
    while *beds.last().unwrap() < tmax {
        let y = *beds.last().unwrap();
        beds.push(y + r.r(b.bed.0, b.bed.1));
    }
    let recess: Vec<f32> = beds.iter().map(|_| r.r(-1.0, 1.0) * b.step).collect();
    let mut u = 0.0;
    while u < f.len - 0.3 {
        let wb = r.r(b.width.0, b.width.1).min(f.len - u);
        let (u0, u1) = (u, u + wb);
        u += wb;
        let col = r.r(-1.0, 1.0) * b.col;
        let uc = (u0 + u1) * 0.5;
        let tt = top(uc);
        let mut k = 0;
        while k + 1 < beds.len() && beds[k] < tt - 0.4 {
            let span = if r.chance(b.span) && k + 2 < beds.len() { 2 } else { 1 };
            let (ya, yb) = (beds[k], beds[k + span].min(tt));
            let kb = k;
            k += span;
            if yb - ya < 0.5 {
                continue;
            }
            let (yc, h) = ((ya + yb) * 0.5, yb - ya);
            let notch = if r.env == Env::Drowned && yc < 1.6 { r.r(0.5, 1.0) } else { 0.0 };
            let s0 = (set(uc, yc) + col + recess[kb] + notch + r.r(-1.0, 1.0) * b.jut).max(0.0);
            let e = Vec3::new((u1 - u0) * 0.5 - b.joint * 0.5, h * 0.5 - b.joint * 0.25, (f.depth - s0) * 0.5);
            if e.z < 0.3 || e.x < 0.25 {
                continue;
            }
            let c = f.o + f.u * uc + Vec3::Y * yc + w * (s0 + e.z);
            let (sa, ca) = r.r(-0.03, 0.03).sin_cos();
            let uj = Vec3::new(f.u.x * ca - f.u.z * sa, 0.0, f.u.x * sa + f.u.z * ca);
            let mut blk = block(r, c, e, uj, b.cut, b.mat);
            if r.chance(b.fracture) {
                // an angled fracture face across the block's front
                let n = -w + f.u * r.r(-0.8, 0.8) + Vec3::Y * r.r(-0.7, 0.5);
                let at = c - w * e.z + w * r.r(0.25, 1.1) + f.u * (r.r(-0.7, 0.7) * e.x) + Vec3::Y * (r.r(-0.7, 0.7) * e.y);
                blk = blk.cut(n, at);
            }
            out.push(blk);
        }
    }
    // big fracture planes: each slices one angled facet across several pillars' fronts
    let nbig = (f.len / 7.0).ceil() as usize;
    for _ in 0..nbig {
        let (ua, span) = (r.r(-2.0, f.len), r.r(4.0, 10.0));
        let n = (-w + f.u * r.r(-0.9, 0.9) + Vec3::Y * r.r(-0.5, 0.8)).normalize();
        let y = r.r(y0.max(0.0), tmax);
        let at = f.o + f.u * (ua + span * 0.5) + Vec3::Y * y + w * (set(ua + span * 0.5, y) + r.r(0.6, 2.0));
        for c in &mut out[first..] {
            let cu = (c.c - f.o).dot(f.u);
            if cu > ua && cu < ua + span {
                c.planes.push((n, n.dot(at)));
            }
        }
    }
}

/// A hexagonal prism standing from `y0` to `y1` round `c` (circumradius `rad`, turned `a`),
/// its top tilted a little: one basalt column.
fn hex(r: &Rng, c: Vec3, rad: f32, a: f32, y0: f32, y1: f32, mat: u8) -> Chunk {
    let mut planes = Vec::with_capacity(8);
    let ap = rad * 0.866;
    for i in 0..6 {
        let t = a + i as f32 * std::f32::consts::FRAC_PI_3;
        let n = Vec3::new(t.cos(), 0.0, t.sin());
        planes.push((n, n.dot(c) + ap));
    }
    let top = (Vec3::Y + Vec3::new(r.r(-0.25, 0.25), 0.0, r.r(-0.25, 0.25))).normalize();
    planes.push((top, top.dot(Vec3::new(c.x, y1, c.z))));
    planes.push((Vec3::NEG_Y, -y0));
    let mid = Vec3::new(c.x, (y0 + y1) * 0.5, c.z);
    Chunk { planes, c: mid, rad: ((y1 - y0) * 0.5).hypot(rad) + 0.5, mat }
}

/// Columnar basalt filling a face's volume: hexagonal columns (0.9-1.3 m across) packed on a
/// grid, each rising to the face's top give or take a step, the front ones set back as the
/// face is.
fn columns(out: &mut Vec<Chunk>, r: &mut Rng, f: &Face, y0: f32, top: &dyn Fn(f32) -> f32, set: &dyn Fn(f32, f32) -> f32) {
    let w = Vec3::new(-f.u.z, 0.0, f.u.x);
    let rad = r.r(0.45, 0.65);
    let (du, dw) = (rad * 1.5, rad * 1.732);
    let a = f.u.z.atan2(f.u.x);
    let mut i = 0;
    let mut u = 0.0;
    while u < f.len + rad {
        let mut wv = if i % 2 == 0 { 0.0 } else { dw * 0.5 };
        while wv < f.depth {
            let uc = u.clamp(0.0, f.len);
            let tt = top(uc) - if r.chance(0.35) { r.r(0.5, 2.5) } else { r.r(0.0, 0.4) };
            if wv + rad * 0.5 >= set(uc, tt * 0.5) && tt > y0 + 0.5 {
                let c = f.o + f.u * u + w * wv;
                out.push(hex(r, c, rad, a, y0, tt, BASALT));
            }
            wv += dw;
        }
        u += du;
        i += 1;
    }
}

/// One stone of a natural arch: the ring between radii `r0` and `r1` round `c` (in the x-y
/// plane) from angle `a0` to `a1`, between `z0` and `z1`, its outside and underside flat.
#[allow(clippy::too_many_arguments)]
fn arc_piece(c: Vec3, r0: f32, r1: f32, a0: f32, a1: f32, z0: f32, z1: f32, mat: u8) -> Chunk {
    let am = (a0 + a1) * 0.5;
    let dir = |a: f32| Vec3::new(a.cos(), a.sin(), 0.0);
    let mut planes = vec![(Vec3::new(a0.sin(), -a0.cos(), 0.0), Vec3::new(a0.sin(), -a0.cos(), 0.0).dot(c)), (Vec3::new(-a1.sin(), a1.cos(), 0.0), Vec3::new(-a1.sin(), a1.cos(), 0.0).dot(c))];
    for a in [a0, am, a1] {
        planes.push((dir(a), dir(a).dot(c) + r1));
    }
    planes.push((-dir(am), -dir(am).dot(c) - r0));
    planes.push((Vec3::Z, z1));
    planes.push((Vec3::NEG_Z, -z0));
    let mid = c + dir(am) * (r0 + r1) * 0.5 + Vec3::Z * (z0 + z1) * 0.5;
    Chunk { planes, c: mid, rad: (r1 - r0 + (a1 - a0) * r1 + (z1 - z0)) + 1.0, mat }
}

/// Limestone as in the reference sheets: tall jointed blocks in 2-5 m beds.
fn limestone() -> Beds {
    Beds { bed: (3.0, 6.0), width: (1.2, 4.5), jut: 0.15, col: 1.1, step: 0.3, joint: 0.1, cut: JOINTED, span: 0.3, fracture: 0.55, mat: ROCK }
}

fn cliff_panel(r: &mut Rng) -> Rock {
    let (w, h, d) = (16.0, 20.0, 7.0);
    let mut ch = Vec::new();
    // pillars of blocks jut or sit back together, and the skyline steps between them
    let cols: Vec<(f32, f32)> = (0..6).map(|_| (r.r(0.0, 1.6), h - r.r(0.0, 4.0))).collect();
    let col = move |u: f32| ((u / w * 6.0) as usize).min(5);
    let face = Face { o: Vec3::ZERO, u: Vec3::X, len: w, depth: d };
    wall(&mut ch, r, &face, &limestone(), -ROOT_M, &|u| cols[col(u)].1, &|u, y| cols[col(u)].0 + y * 0.03);
    talus(&mut ch, r, Vec3::new(1.0, 0.0, -2.2), Vec3::new(15.0, 0.0, -0.3), 8, (0.4, 1.1), ROCK);
    Rock { chunks: ch, cuts: vec![], carve: vec![], wet: vec![], fin: Finish { moss: 0.12, ..Default::default() } }
}

fn outer_corner(r: &mut Rng) -> Rock {
    let (s, h) = (12.0, 20.0);
    let mut ch = Vec::new();
    let tops: Vec<f32> = (0..4).map(|_| h - r.r(0.0, 2.5)).collect();
    let top = move |u: f32| tops[((u / s * 4.0) as usize).min(3)];
    let b = limestone();
    wall(&mut ch, r, &Face { o: Vec3::ZERO, u: Vec3::X, len: s, depth: s }, &b, -ROOT_M, &top, &|_, y| y * 0.02);
    wall(&mut ch, r, &Face { o: Vec3::new(s, 0.0, 0.0), u: Vec3::Z, len: s, depth: 5.0 }, &b, -ROOT_M, &|u| top(s - u), &|_, y| y * 0.02);
    talus(&mut ch, r, Vec3::new(2.0, 0.0, -2.2), Vec3::new(13.5, 0.0, -0.3), 6, (0.4, 1.0), ROCK);
    Rock { chunks: ch, cuts: vec![], carve: vec![], wet: vec![], fin: Finish { moss: 0.08, snow: 0.0, grass: 0.0 } }
}

fn inner_corner(r: &mut Rng) -> Rock {
    let (s, h, k) = (14.0, 22.0, 6.0);
    let mut ch = Vec::new();
    let b = limestone();
    let top = |_: f32| h;
    // one face along +x (rock behind it at z > 8), one along +z (rock behind it at x < 6)
    wall(&mut ch, r, &Face { o: Vec3::new(k, 0.0, s - k), u: Vec3::X, len: s - k, depth: k }, &b, -ROOT_M, &|u| top(u) - (u / (s - k)) * 3.0, &|_, y| y * 0.02);
    wall(&mut ch, r, &Face { o: Vec3::new(k, 0.0, 0.0), u: Vec3::Z, len: s - k, depth: k }, &b, -ROOT_M, &|u| top(u) - (1.0 - u / (s - k)) * 3.0, &|_, y| y * 0.02);
    ch.push(cube(Vec3::new(k * 0.5, (h - ROOT_M) * 0.5 - 0.5, s - k * 0.5), Vec3::new(k * 0.5, (h + ROOT_M) * 0.5 - 0.5, k * 0.5), ROCK));
    talus(&mut ch, r, Vec3::new(k, 0.0, 0.5), Vec3::new(k + 3.0, 0.0, s - k), 6, (0.4, 1.0), ROCK);
    Rock { chunks: ch, cuts: vec![], carve: vec![], wet: vec![], fin: Finish { moss: 0.1, ..Default::default() } }
}

fn overhang_brow(r: &mut Rng) -> Rock {
    let (w, d) = (16.0, 12.0);
    let mut ch = Vec::new();
    // the undercut wall: thin beds set 3.5-4 m back under the brow
    let low = Beds { bed: (1.4, 2.6), width: (1.8, 3.8), jut: 0.12, col: 0.4, step: 0.3, joint: 0.1, cut: JOINTED, span: 0.2, fracture: 0.3, mat: ROCK };
    wall(&mut ch, r, &Face { o: Vec3::ZERO, u: Vec3::X, len: w, depth: d }, &low, -ROOT_M, &|_| 6.5, &|_, y| 3.5 + y * 0.12);
    // the brow: one thick bed of big slabs out to the front, their undersides cut in facets
    let brow = Beds { bed: (3.3, 3.6), width: (2.6, 5.0), jut: 0.2, col: 0.4, step: 0.0, joint: 0.12, cut: BLOCKY, span: 0.0, fracture: 0.6, mat: ROCK };
    let lip: Vec<f32> = (0..5).map(|_| 10.0 - r.r(0.0, 0.9)).collect();
    wall(&mut ch, r, &Face { o: Vec3::ZERO, u: Vec3::X, len: w, depth: d }, &brow, 6.5, &move |u| lip[((u / w * 5.0) as usize).min(4)], &|_, _| 0.0);
    // drip points hanging from the lip
    for _ in 0..6 {
        let c = Vec3::new(r.r(1.0, w - 1.0), 6.1, r.r(0.6, 2.4));
        let e = Vec3::new(r.r(0.35, 0.6), r.r(0.5, 0.9), r.r(0.3, 0.5));
        ch.push(block(r, c, e, Vec3::X, SHARP, ROCK).cut(Vec3::new(0.0, -1.0, 0.0), c - Vec3::Y * e.y * 0.9));
    }
    talus(&mut ch, r, Vec3::new(1.0, 0.0, 0.5), Vec3::new(15.0, 0.0, 3.0), 7, (0.35, 0.9), ROCK);
    Rock { chunks: ch, cuts: vec![], carve: vec![], wet: vec![], fin: Finish { snow: 0.3, moss: 0.1, grass: 0.0 } }
}

fn boulders(r: &mut Rng) -> Rock {
    let mut ch = Vec::new();
    // a big boulder split in two, a medium one and a few small ones round them
    let big = boulder(r, Vec3::new(3.3, 1.9, 4.2), Vec3::new(2.5, 2.3, 2.7), 12, ROCK);
    let n = Vec3::new(1.0, 0.25, 0.45).normalize();
    let at = big.c + Vec3::new(0.4, 0.0, 0.0);
    ch.push(big.clone().cut(n, at - n * 0.22));
    ch.push(big.cut(-n, at + n * 0.22));
    ch.push(boulder(r, Vec3::new(6.4, 1.1, 2.4), Vec3::new(1.5, 1.3, 1.4), 11, ROCK));
    talus(&mut ch, r, Vec3::new(0.5, 0.0, 0.5), Vec3::new(7.5, 0.0, 7.5), 4, (0.35, 0.8), ROCK);
    Rock { chunks: ch, cuts: vec![], carve: vec![], wet: vec![], fin: Finish { moss: 0.3, ..Default::default() } }
}

fn pinnacle(r: &mut Rng) -> Rock {
    let (h, sz) = (24.0, 8.0);
    let mut ch = Vec::new();
    // four jointed faces round a tower that narrows as it rises (each face's pillars set back
    // further up), every pillar ending at its own height
    let b = Beds { bed: (2.5, 5.0), width: (1.2, 3.0), jut: 0.15, col: 0.8, step: 0.4, joint: 0.12, cut: JOINTED, span: 0.25, fracture: 0.6, mat: ROCK };
    let taper = move |y: f32| (y / h).clamp(0.0, 1.0).powf(1.4) * 2.4;
    let faces = [
        Face { o: Vec3::ZERO, u: Vec3::X, len: sz, depth: sz * 0.55 },
        Face { o: Vec3::new(sz, 0.0, 0.0), u: Vec3::Z, len: sz, depth: sz * 0.55 },
        Face { o: Vec3::new(sz, 0.0, sz), u: Vec3::NEG_X, len: sz, depth: sz * 0.55 },
        Face { o: Vec3::new(0.0, 0.0, sz), u: Vec3::NEG_Z, len: sz, depth: sz * 0.55 },
    ];
    for f in &faces {
        let tops: Vec<f32> = (0..4).map(|i| h - r.r(0.0, 6.0) - if i == 0 || i == 3 { 2.0 } else { 0.0 }).collect();
        wall(&mut ch, r, f, &b, -ROOT_M, &move |u| tops[((u / sz * 4.0) as usize).min(3)], &move |_, y| taper(y));
    }
    let c = Vec3::new(sz * 0.5 + r.r(-0.5, 0.5), h - 0.5, sz * 0.5 + r.r(-0.5, 0.5));
    ch.push(block(r, c, Vec3::new(1.4, 1.8, 1.3), Vec3::X, SHARP, ROCK));
    for _ in 0..10 {
        let a = r.r(0.0, std::f32::consts::TAU);
        let d = r.r(4.8, 6.2);
        let s = r.r(0.4, 1.1);
        ch.push(boulder(r, Vec3::new(sz * 0.5 + a.cos() * d, s * 0.3, sz * 0.5 + a.sin() * d), Vec3::new(s, s * 0.7, s), 11, ROCK));
    }
    Rock { chunks: ch, cuts: vec![], carve: vec![], wet: vec![], fin: Finish { snow: 0.2, moss: 0.05, grass: 0.0 } }
}

fn arete(r: &mut Rng) -> Rock {
    let (w, h, d) = (30.0, 18.0, 10.0);
    let mut ch = Vec::new();
    // the ridge's body: long blocks with steep sloping flanks
    let mut x = 0.0;
    while x < w {
        let bw = r.r(4.0, 7.0).min(w - x + 1.0);
        let bh = r.r(4.0, 6.0);
        let c = Vec3::new(x + bw * 0.5, (bh - ROOT_M) * 0.5, d * 0.5);
        let top = Vec3::new(c.x, bh, d * 0.5);
        let b = block(r, c, Vec3::new(bw * 0.5, (bh + ROOT_M) * 0.5, d * 0.5), Vec3::X, BLOCKY, ROCK);
        ch.push(b.cut(Vec3::new(r.r(-0.1, 0.1), 0.62, -0.78), top).cut(Vec3::new(r.r(-0.1, 0.1), 0.62, 0.78), top));
        x += bw;
    }
    // the blades: tall faceted fins along the crest, each ending in a point
    let mut x = r.r(0.5, 2.0);
    while x < w - 1.0 {
        let k = (x / w * std::f32::consts::PI).sin();
        let hs = (h * (0.45 + 0.55 * k) * r.r(0.7, 1.0)).max(6.0);
        let (bw, bd) = (r.r(1.4, 2.4), r.r(1.3, 2.2));
        let (sa, ca) = r.r(-0.25, 0.25).sin_cos();
        let u = Vec3::new(ca, 0.0, sa);
        let wv = Vec3::new(-u.z, 0.0, u.x);
        let base = Vec3::new(x, 0.0, d * 0.5 + r.r(-1.0, 1.0));
        let apex = base + Vec3::Y * hs + u * r.r(-0.6, 0.6);
        let blade = block(r, base + Vec3::Y * (hs * 0.5), Vec3::new(bw, hs * 0.5, bd), u, SHARP, ROCK);
        let lean = r.r(0.25, 0.45);
        ch.push(blade.cut(u + Vec3::Y * lean, apex).cut(-u + Vec3::Y * lean, apex).cut(wv + Vec3::Y * 0.22, apex).cut(-wv + Vec3::Y * 0.22, apex));
        x += r.r(2.6, 4.4);
    }
    talus(&mut ch, r, Vec3::new(1.0, 0.0, -2.0), Vec3::new(29.0, 0.0, 0.5), 10, (0.4, 1.1), ROCK);
    Rock { chunks: ch, cuts: vec![], carve: vec![], wet: vec![], fin: Finish { snow: 0.25, ..Default::default() } }
}

fn waterfall_lip(r: &mut Rng) -> Rock {
    let (w, h, d) = (16.0, 12.0, 14.0);
    let mut ch = Vec::new();
    // a massive block bedded in thick strata, each face its own wall
    let b = Beds { bed: (1.6, 3.2), width: (2.2, 5.5), jut: 0.1, col: 0.3, step: 0.5, joint: 0.1, cut: JOINTED, span: 0.15, fracture: 0.3, mat: ROCK };
    let tops: Vec<f32> = (0..8).map(|_| h - r.r(0.0, 0.8)).collect();
    let top = move |u: f32| tops[((u * 0.5) as usize).min(7)];
    let faces = [
        Face { o: Vec3::ZERO, u: Vec3::X, len: w, depth: 6.0 },
        Face { o: Vec3::new(w, 0.0, 0.0), u: Vec3::Z, len: d, depth: 6.0 },
        Face { o: Vec3::new(w, 0.0, d), u: Vec3::NEG_X, len: w, depth: 6.0 },
        Face { o: Vec3::new(0.0, 0.0, d), u: Vec3::NEG_Z, len: d, depth: 6.0 },
    ];
    for f in &faces {
        wall(&mut ch, r, f, &b, -ROOT_M, &top, &|_, _| 0.0);
    }
    ch.push(cube(Vec3::new(w * 0.5, (h - ROOT_M) * 0.5 - 0.6, d * 0.5), Vec3::new(w * 0.5 - 3.0, (h + ROOT_M) * 0.5 - 0.6, d * 0.5 - 3.0), ROCK));
    // the channel the water leaves by, over the front lip, and the wet streak below it
    let cuts = vec![cube(Vec3::new(w * 0.5, h - 0.3, 3.0), Vec3::new(1.1, 1.0, 3.8), ROCK)];
    let wet = vec![cube(Vec3::new(w * 0.5, h * 0.5, 0.0), Vec3::new(1.7, h * 0.5 + 1.0, 1.2), ROCK)];
    // dark boulders where the water lands
    talus(&mut ch, r, Vec3::new(w * 0.5 - 3.5, 0.0, -2.8), Vec3::new(w * 0.5 + 3.5, 0.0, -0.4), 14, (0.35, 1.0), BASALT);
    Rock { chunks: ch, cuts, carve: vec![], wet, fin: Finish { snow: 0.1, moss: 0.06, grass: 0.0 } }
}

fn buttress_prow(r: &mut Rng) -> Rock {
    let (w, h, d) = (14.0, 28.0, 14.0);
    let mut ch = Vec::new();
    // two faces meeting in a prow at the front, both highest at the prow, narrowing upward
    let (apex, la, rb) = (Vec3::new(w * 0.5, 0.0, 0.0), Vec3::new(0.0, 0.0, d), Vec3::new(w, 0.0, d));
    let len = (apex - la).length();
    let taper = move |y: f32| (y / h).clamp(0.0, 1.0).powf(1.5) * 3.0;
    let ta: Vec<f32> = (0..5).map(|i| h * (0.55 + 0.45 * (i as f32 + 0.5) / 5.0) - r.r(0.0, 3.0)).collect();
    let tb: Vec<f32> = (0..5).map(|i| h * (1.0 - 0.45 * (i as f32 + 0.5) / 5.0) - r.r(0.0, 3.0)).collect();
    let peak = ta[4].min(tb[0]);
    let b = limestone();
    wall(&mut ch, r, &Face { o: la, u: (apex - la).normalize(), len, depth: 7.0 }, &b, -ROOT_M, &move |u| ta[((u / len * 5.0) as usize).min(4)], &move |_, y| taper(y));
    wall(&mut ch, r, &Face { o: apex, u: (rb - apex).normalize(), len, depth: 7.0 }, &b, -ROOT_M, &move |u| tb[((u / len * 5.0) as usize).min(4)], &move |_, y| taper(y));
    ch.push(cube(Vec3::new(w * 0.5, (h * 0.55 - ROOT_M) * 0.5, d * 0.72), Vec3::new(w * 0.3, (h * 0.55 + ROOT_M) * 0.5, d * 0.26), ROCK));
    // the prow's crown, sunk into the top of the two faces
    ch.push(block(r, Vec3::new(w * 0.5, peak - 0.4, 3.8), Vec3::new(1.6, 2.0, 1.7), Vec3::X, SHARP, ROCK));
    talus(&mut ch, r, Vec3::new(3.0, 0.0, -2.6), Vec3::new(11.0, 0.0, 0.5), 8, (0.4, 1.1), ROCK);
    Rock { chunks: ch, cuts: vec![], carve: vec![], wet: vec![], fin: Finish { moss: 0.12, ..Default::default() } }
}

fn couloir(r: &mut Rng) -> Rock {
    let (w, h, d) = (14.0, 22.0, 10.0);
    let mut ch = Vec::new();
    let b = Beds { width: (1.0, 2.6), ..limestone() };
    // two fins either side of the chute, falling toward the front
    let top = move |z: f32| h * (0.55 + 0.45 * z / d);
    let fins = [
        (Face { o: Vec3::new(4.5, 0.0, 0.0), u: Vec3::Z, len: d, depth: 4.5 }, false),
        (Face { o: Vec3::new(9.5, 0.0, d), u: Vec3::NEG_Z, len: d, depth: 4.5 }, true),
        (Face { o: Vec3::new(0.0, 0.0, d), u: Vec3::NEG_Z, len: d, depth: 4.5 }, true),
        (Face { o: Vec3::new(w, 0.0, 0.0), u: Vec3::Z, len: d, depth: 4.5 }, false),
    ];
    for (f, back) in &fins {
        let back = *back;
        wall(&mut ch, r, f, &b, -ROOT_M, &move |u| top(if back { d - u } else { u }), &|_, y| y * 0.04);
    }
    // the chute's snow rising to the back, and a chockstone jammed between the fins
    let snow = cube(Vec3::new(w * 0.5, 2.5, d * 0.5), Vec3::new(2.7, 4.5 + ROOT_M, d * 0.5), SNOW);
    ch.push(snow.cut(Vec3::new(0.0, 1.0, -0.9), Vec3::new(w * 0.5, 0.8, 0.0)));
    ch.push(boulder(r, Vec3::new(w * 0.5, h * 0.45, d * 0.6), Vec3::new(2.0, 1.5, 1.6), 11, ROCK));
    talus(&mut ch, r, Vec3::new(4.0, 0.0, -2.4), Vec3::new(10.0, 0.0, 0.3), 7, (0.35, 0.9), ROCK);
    Rock { chunks: ch, cuts: vec![], carve: vec![], wet: vec![], fin: Finish { snow: 0.3, ..Default::default() } }
}

fn ledge_shelf(r: &mut Rng) -> Rock {
    let mut ch = Vec::new();
    // a jointed pillar, narrower at its foot
    let b = Beds { bed: (1.6, 2.6), width: (1.2, 2.4), ..limestone() };
    let (p0, p1, top) = (2.6, 7.4, 6.6);
    let faces = [
        Face { o: Vec3::new(p0, 0.0, p0), u: Vec3::X, len: p1 - p0, depth: 2.4 },
        Face { o: Vec3::new(p1, 0.0, p0), u: Vec3::Z, len: p1 - p0, depth: 2.4 },
        Face { o: Vec3::new(p1, 0.0, p1), u: Vec3::NEG_X, len: p1 - p0, depth: 2.4 },
        Face { o: Vec3::new(p0, 0.0, p1), u: Vec3::NEG_Z, len: p1 - p0, depth: 2.4 },
    ];
    for f in &faces {
        wall(&mut ch, r, f, &b, -ROOT_M, &|_| top, &|_, y| (1.0 - y / top).max(0.0) * 0.8);
    }
    // the shelf: three thick slabs reaching out over the front, their undersides broken
    let mut x = 0.0;
    while x < 10.0 {
        let bw = r.r(2.8, 4.2).min(10.0 - x);
        if bw > 0.8 {
            let c = Vec3::new(x + bw * 0.5, top + 1.3 + r.r(-0.15, 0.15), 4.0 + r.r(-0.3, 0.3));
            let e = Vec3::new(bw * 0.5 - 0.06, 1.3, 4.0 + r.r(-0.4, 0.2));
            let blk = block(r, c, e, Vec3::X, BLOCKY, ROCK);
            ch.push(blk.cut(Vec3::new(0.0, -1.0, -r.r(0.6, 1.2)), c - Vec3::Z * e.z * 0.5 - Vec3::Y * e.y * 0.6));
        }
        x += bw;
    }
    Rock { chunks: ch, cuts: vec![], carve: vec![], wet: vec![], fin: Finish { moss: 0.55, grass: 0.1, snow: 0.0 } }
}

fn grass_ledge_cliff(r: &mut Rng) -> Rock {
    let (w, h, d) = (16.0, 20.0, 12.0);
    let mut ch = Vec::new();
    // each bed set back from the one below: a stepped face with a bench on every bed
    let b = Beds { bed: (1.6, 3.0), ..limestone() };
    wall(&mut ch, r, &Face { o: Vec3::ZERO, u: Vec3::X, len: w, depth: d }, &b, -ROOT_M, &|_| h, &|_, y| y.max(0.0) * 0.42);
    talus(&mut ch, r, Vec3::new(1.0, 0.0, -2.0), Vec3::new(15.0, 0.0, -0.2), 6, (0.4, 0.9), ROCK);
    Rock { chunks: ch, cuts: vec![], carve: vec![], wet: vec![], fin: Finish { grass: 0.7, moss: 0.15, snow: 0.0 } }
}

fn talus_apron(r: &mut Rng) -> Rock {
    let (w, h, d) = (16.0, 8.0, 12.0);
    let mut ch = Vec::new();
    // a gravel wedge at the angle of repose (34 deg), feathering to flat at the front and
    // the sides, scattered with boulders, the biggest at the foot (they roll furthest)
    let k = h / d;
    let fill = cube(Vec3::new(w * 0.5, (h - ROOT_M) * 0.5, d * 0.5), Vec3::new(w * 0.5, (h + ROOT_M) * 0.5, d * 0.5), GRAVEL);
    ch.push(fill.cut(Vec3::new(0.0, 1.0, -k), Vec3::new(w * 0.5, 0.15, 0.0)).cut(Vec3::new(-1.0, 1.1, 0.0), Vec3::new(2.5, 0.0, 0.0)).cut(Vec3::new(1.0, 1.1, 0.0), Vec3::new(w - 2.5, 0.0, 0.0)));
    for _ in 0..42 {
        let z = r.r(0.3, d - 0.5);
        let x = r.r(1.5, w - 1.5);
        let side = (x - w * 0.5).abs() - (w * 0.5 - 2.5);
        let ground = (z * k).min(if side > 0.0 { (2.5 - side) * 1.1 } else { f32::MAX }).max(0.0);
        let s = (1.25 - 0.85 * z / d) * r.r(0.6, 1.15);
        let rad = Vec3::new(s, s * r.r(0.55, 0.8), s * r.r(0.8, 1.2));
        ch.push(boulder(r, Vec3::new(x, ground + s * 0.15, z), rad, 11, ROCK));
    }
    Rock { chunks: ch, cuts: vec![], carve: vec![], wet: vec![], fin: Finish { moss: 0.05, ..Default::default() } }
}

fn cave_mouth(r: &mut Rng) -> Rock {
    let (w, h, d) = (14.0, 12.0, 12.0);
    let mut ch = Vec::new();
    let b = limestone();
    let tops: Vec<f32> = (0..7).map(|_| h - r.r(0.0, 1.5)).collect();
    let top = move |u: f32| tops[((u * 0.5) as usize).min(6)];
    let faces = [
        Face { o: Vec3::ZERO, u: Vec3::X, len: w, depth: 5.0 },
        Face { o: Vec3::new(w, 0.0, 0.0), u: Vec3::Z, len: d, depth: 5.0 },
        Face { o: Vec3::new(0.0, 0.0, d), u: Vec3::NEG_Z, len: d, depth: 5.0 },
    ];
    for f in &faces {
        wall(&mut ch, r, f, &b, -ROOT_M, &top, &|_, _| 0.0);
    }
    ch.push(cube(Vec3::new(w * 0.5, (h - ROOT_M) * 0.5 - 0.7, d * 0.6), Vec3::new(w * 0.5 - 1.0, (h + ROOT_M) * 0.5 - 0.7, d * 0.4), ROCK));
    // the mouth and the passage behind it, faceted; rubble on the floor
    let back = Vec3::new(w * 0.5 + r.r(-0.8, 0.8), 2.9, 7.0);
    let cuts = vec![boulder(r, Vec3::new(w * 0.5, 3.4, 1.2), Vec3::new(4.3, 4.6, 5.0), 14, ROCK), boulder(r, back, Vec3::new(3.0, 3.4, 6.5), 13, ROCK)];
    talus(&mut ch, r, Vec3::new(w * 0.5 - 3.0, 0.0, 0.5), Vec3::new(w * 0.5 + 3.0, 0.0, 6.0), 6, (0.3, 0.8), ROCK);
    Rock { chunks: ch, cuts, carve: vec![], wet: vec![], fin: Finish { moss: 0.15, ..Default::default() } }
}

fn rock_arch(r: &mut Rng) -> Rock {
    let (w, h, d) = (24.0, 13.0, 7.0);
    let mut ch = Vec::new();
    // two jointed piers
    let b = Beds { bed: (1.8, 3.2), ..limestone() };
    for x0 in [0.0, w - 6.5] {
        let faces = [
            Face { o: Vec3::new(x0, 0.0, 0.0), u: Vec3::X, len: 6.5, depth: d * 0.5 },
            Face { o: Vec3::new(x0 + 6.5, 0.0, d), u: Vec3::NEG_X, len: 6.5, depth: d * 0.5 },
        ];
        for f in &faces {
            wall(&mut ch, r, f, &b, -ROOT_M, &|_| 6.0, &|_, y| y * 0.03);
        }
    }
    // the span: stones round a half circle, each its own thickness and depth
    let c = Vec3::new(w * 0.5, 3.0, 0.0);
    let n = 9;
    for i in 0..n {
        let (a0, a1) = (std::f32::consts::PI * i as f32 / n as f32, std::f32::consts::PI * (i + 1) as f32 / n as f32);
        let (r0, r1) = (6.0 + r.r(-0.3, 0.5), 9.2 + r.r(-0.5, 0.6));
        ch.push(arc_piece(c, r0, r1, a0 - 0.02, a1 + 0.02, r.r(0.0, 0.7), d - r.r(0.0, 0.7), ROCK));
    }
    talus(&mut ch, r, Vec3::new(8.0, 0.0, 0.5), Vec3::new(16.0, 0.0, d - 0.5), 5, (0.35, 0.9), ROCK);
    let _ = h;
    Rock { chunks: ch, cuts: vec![], carve: vec![], wet: vec![], fin: Finish { moss: 0.2, ..Default::default() } }
}

fn collapsed_shaft(r: &mut Rng) -> Rock {
    let (w, d) = (16.0, 16.0);
    let mut ch = Vec::new();
    // a low rock platform, its rim of slabs tipping into a round shaft that drops 12 m
    let c = Vec3::new(w * 0.5, 0.0, d * 0.5);
    ch.push(block(r, Vec3::new(c.x, 0.2, c.z), Vec3::new(7.4, 2.0, 7.4), Vec3::X, BLOCKY, ROCK));
    let n = 12;
    for i in 0..n {
        let a = std::f32::consts::TAU * (i as f32 + r.r(-0.2, 0.2)) / n as f32;
        let dir = Vec3::new(a.cos(), 0.0, a.sin());
        let at = c + dir * r.r(4.6, 5.6) + Vec3::Y * r.r(2.2, 2.6);
        let e = Vec3::new(1.3, 0.45, r.r(0.9, 1.3));
        let u = Vec3::new(-dir.z, 0.0, dir.x);
        let slab = block(r, at, e, u, BLOCKY, ROCK);
        ch.push(slab.cut(Vec3::Y + dir * r.r(0.25, 0.6), at + Vec3::Y * e.y * 0.5));
    }
    // the shaft, its wall a faceted ring, cut through the platform and the ground
    let mut planes = Vec::new();
    for i in 0..10 {
        let a = std::f32::consts::TAU * i as f32 / 10.0 + r.r(-0.1, 0.1);
        let nn = Vec3::new(a.cos(), 0.0, a.sin());
        planes.push((nn, nn.dot(c) + 3.4 + r.r(-0.3, 0.3)));
    }
    planes.push((Vec3::NEG_Y, 12.0));
    planes.push((Vec3::Y, 6.0));
    let shaft = Chunk { planes, c: c - Vec3::Y * 3.0, rad: 10.0, mat: ROCK };
    Rock { chunks: ch, cuts: vec![shaft.clone()], carve: vec![shaft], wet: vec![], fin: Finish { moss: 0.15, ..Default::default() } }
}

/// A block of jointed rock on all four sides (`w` x `d`, up to `top(u)` on each face), with a
/// plain core so it is solid through.
fn massif(ch: &mut Vec<Chunk>, r: &mut Rng, o: Vec3, w: f32, d: f32, b: &Beds, top: &dyn Fn(f32) -> f32) {
    let k = (w.min(d) * 0.45).min(6.0);
    let faces = [
        Face { o, u: Vec3::X, len: w, depth: k },
        Face { o: o + Vec3::X * w, u: Vec3::Z, len: d, depth: k },
        Face { o: o + Vec3::new(w, 0.0, d), u: Vec3::NEG_X, len: w, depth: k },
        Face { o: o + Vec3::Z * d, u: Vec3::NEG_Z, len: d, depth: k },
    ];
    for f in &faces {
        wall(ch, r, f, b, o.y - ROOT_M, top, &|_, _| 0.0);
    }
    let lo = top(w * 0.5).min(top(0.0)).min(top(w)) - 0.6;
    if w > 2.0 * k && d > 2.0 * k {
        ch.push(cube(o + Vec3::new(w * 0.5, (lo - ROOT_M) * 0.5, d * 0.5), Vec3::new(w * 0.5 - k * 0.5, (lo + ROOT_M) * 0.5, d * 0.5 - k * 0.5), ROCK));
    }
}

fn snow_cornice(r: &mut Rng) -> Rock {
    let (w, d) = (12.0, 8.0);
    let mut ch = Vec::new();
    let b = Beds { bed: (1.8, 3.0), ..limestone() };
    massif(&mut ch, r, Vec3::ZERO, w, d, &b, &|_| 6.0);
    // the cap: a wind-built drift on the top, curling out over the front in a lip
    let cap = boulder(r, Vec3::new(w * 0.5, 6.4, d * 0.5 - 0.6), Vec3::new(6.6, 1.9, 4.8), 13, SNOW);
    ch.push(cap.cut(Vec3::NEG_Y, Vec3::new(0.0, 5.6, 0.0)));
    ch.push(boulder(r, Vec3::new(w * 0.5, 6.4, -0.3), Vec3::new(5.6, 0.9, 1.5), 12, SNOW));
    Rock { chunks: ch, cuts: vec![], carve: vec![], wet: vec![], fin: Finish { snow: 0.6, ..Default::default() } }
}

fn snow_ledge(r: &mut Rng) -> Rock {
    let (w, d) = (12.0, 10.0);
    let mut ch = Vec::new();
    let b = Beds { bed: (1.4, 2.6), ..limestone() };
    massif(&mut ch, r, Vec3::ZERO, w, d, &b, &|_| 6.2);
    // a thick snow bed on the top, rock tips poking through it
    let snow = block(r, Vec3::new(w * 0.5, 6.6, d * 0.5), Vec3::new(w * 0.5 - 0.2, 0.75, d * 0.5 - 0.2), Vec3::X, WORN, SNOW);
    ch.push(snow);
    for _ in 0..5 {
        let c = Vec3::new(r.r(1.5, w - 1.5), 7.2, r.r(1.5, d - 1.5));
        let e = Vec3::new(r.r(0.3, 0.6), r.r(0.5, 0.9), r.r(0.3, 0.6));
        ch.push(block(r, c, e, Vec3::X, SHARP, ROCK));
    }
    Rock { chunks: ch, cuts: vec![], carve: vec![], wet: vec![], fin: Finish { snow: 0.8, ..Default::default() } }
}

fn karst_stream(r: &mut Rng) -> Rock {
    let (w, d) = (20.0, 12.0);
    let mut ch = Vec::new();
    // a pavement of low flat slabs, a dry channel winding through it, potholes, loose cobbles
    let mut x = 0.0;
    while x < w {
        let bw = r.r(2.5, 5.0).min(w - x);
        let mut z = 0.0;
        while z < d {
            let bd = r.r(2.0, 4.5).min(d - z);
            if bw > 0.6 && bd > 0.6 {
                let t = r.r(1.2, 2.2);
                ch.push(block(r, Vec3::new(x + bw * 0.5, (t - ROOT_M) * 0.5, z + bd * 0.5), Vec3::new(bw * 0.5 - 0.12, (t + ROOT_M) * 0.5, bd * 0.5 - 0.12), Vec3::X, JOINTED, ROCK));
            }
            z += bd;
        }
        x += bw;
    }
    let mut cuts = Vec::new();
    let ph = r.r(0.0, 6.0);
    let mut x = -1.0;
    while x < w + 1.0 {
        let z = d * 0.5 + (x * 0.35 + ph).sin() * 2.4;
        cuts.push(boulder(r, Vec3::new(x, 1.6, z), Vec3::new(1.6, 1.0, 1.3), 11, ROCK));
        x += 1.2;
    }
    for _ in 0..4 {
        let c = Vec3::new(r.r(2.0, w - 2.0), 1.9, r.r(2.0, d - 2.0));
        cuts.push(boulder(r, c, Vec3::new(0.7, 0.8, 0.7), 10, ROCK));
    }
    let mut x = 1.0;
    while x < w - 1.0 {
        let z = d * 0.5 + (x * 0.35 + ph).sin() * 2.4;
        if r.chance(0.6) {
            let sz = r.r(0.25, 0.55);
            let c = Vec3::new(x, 0.7 + sz * 0.2, z + r.r(-0.6, 0.6));
            ch.push(boulder(r, c, Vec3::new(sz, sz * 0.6, sz), 10, GRAVEL));
        }
        x += 1.1;
    }
    Rock { chunks: ch, cuts, carve: vec![], wet: vec![], fin: Finish { moss: 0.1, ..Default::default() } }
}

fn rest_shelf(r: &mut Rng) -> Rock {
    let (w, d) = (14.0, 10.0);
    let mut ch = Vec::new();
    let b = Beds { bed: (1.2, 2.2), ..limestone() };
    // a level shelf at seat height, a higher back of rock behind it, talus round the foot
    massif(&mut ch, r, Vec3::ZERO, w, d, &b, &|_| 2.4);
    massif(&mut ch, r, Vec3::new(0.0, 0.0, d - 3.5), w, 3.5, &b, &|u| 5.0 + (u * 0.7).sin() * 0.6);
    talus(&mut ch, r, Vec3::new(0.5, 0.0, -2.0), Vec3::new(w - 0.5, 0.0, -0.2), 7, (0.35, 0.8), ROCK);
    Rock { chunks: ch, cuts: vec![], carve: vec![], wet: vec![], fin: Finish { moss: 0.25, grass: 0.1, snow: 0.0 } }
}

fn pinnacle_ridge(r: &mut Rng) -> Rock {
    let (w, h, d) = (30.0, 22.0, 12.0);
    let mut ch = Vec::new();
    // a low jointed body along the ridge, then a crowd of tall spires on it, the tallest
    // near the middle, snow on the ledges of one flank
    let b = Beds { bed: (2.0, 3.5), ..limestone() };
    massif(&mut ch, r, Vec3::new(2.0, 0.0, 3.0), w - 4.0, d - 6.0, &b, &|u| 3.0 + (u * 0.4).sin() * 0.8);
    let mut x = r.r(1.5, 3.0);
    while x < w - 1.5 {
        let k = (x / w * std::f32::consts::PI).sin();
        let hs = (h * (0.5 + 0.5 * k) * r.r(0.75, 1.0)).max(9.0);
        let (bw, bd) = (r.r(1.4, 2.4), r.r(1.3, 2.2));
        let (sa, ca) = r.r(-0.35, 0.35).sin_cos();
        let u = Vec3::new(ca, 0.0, sa);
        let wv = Vec3::new(-u.z, 0.0, u.x);
        let base = Vec3::new(x, 0.0, d * 0.5 + r.r(-2.0, 2.0));
        let apex = base + Vec3::Y * hs + u * r.r(-0.8, 0.8);
        let lean = r.r(0.2, 0.4);
        let blade = block(r, base + Vec3::Y * (hs * 0.5), Vec3::new(bw, hs * 0.5, bd), u, SHARP, ROCK);
        ch.push(blade.cut(u + Vec3::Y * lean, apex).cut(-u + Vec3::Y * lean, apex).cut(wv + Vec3::Y * 0.2, apex).cut(-wv + Vec3::Y * 0.2, apex));
        x += r.r(2.0, 3.6);
    }
    talus(&mut ch, r, Vec3::new(1.0, 0.0, -1.5), Vec3::new(w - 1.0, 0.0, 1.5), 12, (0.4, 1.1), ROCK);
    Rock { chunks: ch, cuts: vec![], carve: vec![], wet: vec![], fin: Finish { snow: 0.45, ..Default::default() } }
}

fn twin_falls(r: &mut Rng) -> Rock {
    let (w, h, d) = (18.0, 18.0, 10.0);
    let mut ch = Vec::new();
    let b = Beds { bed: (2.0, 3.6), step: 0.5, ..limestone() };
    let tops: Vec<f32> = (0..6).map(|_| h - r.r(0.0, 1.2)).collect();
    massif(&mut ch, r, Vec3::ZERO, w, d, &b, &move |u| tops[((u / 3.0) as usize).min(5)]);
    // two channels over the lip, the face wet and dark under each, a pool ringed with stones
    let xs = [w * 0.3, w * 0.7];
    let cuts: Vec<Chunk> = xs.iter().map(|&x| cube(Vec3::new(x, h - 0.4, 2.5), Vec3::new(0.9, 1.1, 3.4), ROCK)).collect();
    let wet: Vec<Chunk> = xs.iter().map(|&x| cube(Vec3::new(x, h * 0.5, 0.0), Vec3::new(1.4, h * 0.5 + 1.0, 1.2), ROCK)).collect();
    let pool = Vec3::new(w * 0.5, 0.0, -3.5);
    for i in 0..16 {
        let a = std::f32::consts::TAU * i as f32 / 16.0;
        let p = pool + Vec3::new(a.cos() * 7.5, 0.25, a.sin() * 3.0);
        if p.z < -0.3 {
            ch.push(boulder(r, p, Vec3::new(0.7, 0.5, 0.6), 10, BASALT));
        }
    }
    let basin = boulder(r, pool + Vec3::Y * 0.2, Vec3::new(7.0, 1.4, 2.7), 12, ROCK);
    Rock { chunks: ch, cuts, carve: vec![basin], wet, fin: Finish { moss: 0.2, ..Default::default() } }
}

fn snow_band(r: &mut Rng) -> Rock {
    let (w, h, d) = (14.0, 10.0, 12.0);
    let mut ch = Vec::new();
    // a rock slope (each bed set back from the one below), snow lying thick on its upper half
    // and in patches lower down
    let b = Beds { bed: (1.4, 2.4), ..limestone() };
    wall(&mut ch, r, &Face { o: Vec3::ZERO, u: Vec3::X, len: w, depth: d }, &b, -ROOT_M, &|_| h, &|_, y| y.max(0.0) * 1.05);
    let k = d / h;
    let cover = cube(Vec3::new(w * 0.5, h * 0.75, d * 0.5), Vec3::new(w * 0.5, h * 0.3, d * 0.5), SNOW);
    let n = Vec3::new(0.0, k, -1.0).normalize();
    ch.push(cover.cut(-n, Vec3::new(0.0, h * 0.55, h * 0.55 * k + 0.6)).cut(n, Vec3::new(0.0, h * 0.55, h * 0.55 * k + 1.5)));
    for _ in 0..6 {
        let y = r.r(1.0, h * 0.5);
        let (c, rad) = (Vec3::new(r.r(1.0, w - 1.0), y, y * k + 0.4), Vec3::new(r.r(0.8, 1.6), 0.35, r.r(0.6, 1.2)));
        ch.push(boulder(r, c, rad, 10, SNOW));
    }
    Rock { chunks: ch, cuts: vec![], carve: vec![], wet: vec![], fin: Finish { snow: 0.7, ..Default::default() } }
}

fn valley_floor(r: &mut Rng) -> Rock {
    let (w, d) = (24.0, 24.0);
    let mut ch = Vec::new();
    // ice-polished slabs, gravel spreads between them, a few boulders the glacier left, and a
    // low rock rim on two sides; the open sides feather to the ground
    let mut x = 0.0;
    while x < w {
        let bw = r.r(3.0, 6.0).min(w - x);
        let mut z = 0.0;
        while z < d {
            let bd = r.r(3.0, 6.0).min(d - z);
            if bw > 0.8 && bd > 0.8 && r.chance(0.75) {
                let t = r.r(0.4, 1.0);
                ch.push(block(r, Vec3::new(x + bw * 0.5, (t - ROOT_M) * 0.5, z + bd * 0.5), Vec3::new(bw * 0.5 - 0.1, (t + ROOT_M) * 0.5, bd * 0.5 - 0.1), Vec3::X, DROWNED, ROCK));
            } else if bw > 0.8 && bd > 0.8 {
                ch.push(cube(Vec3::new(x + bw * 0.5, (0.3 - ROOT_M) * 0.5, z + bd * 0.5), Vec3::new(bw * 0.5, (0.3 + ROOT_M) * 0.5, bd * 0.5), GRAVEL));
            }
            z += bd;
        }
        x += bw;
    }
    let b = Beds { bed: (1.0, 1.8), ..limestone() };
    wall(&mut ch, r, &Face { o: Vec3::new(w, 0.0, d), u: Vec3::NEG_X, len: w, depth: 3.0 }, &b, -ROOT_M, &|u| 1.5 + (u * 0.5).sin().abs() * 1.5, &|_, _| 0.0);
    wall(&mut ch, r, &Face { o: Vec3::new(w, 0.0, 0.0), u: Vec3::Z, len: d, depth: 3.0 }, &b, -ROOT_M, &|u| 1.2 + (u * 0.6).cos().abs() * 1.2, &|_, _| 0.0);
    for _ in 0..4 {
        let sz = r.r(0.8, 1.8);
        let c = Vec3::new(r.r(3.0, w - 5.0), 0.6 + sz * 0.3, r.r(3.0, d - 5.0));
        ch.push(boulder(r, c, Vec3::new(sz, sz * 0.75, sz), 11, ROCK));
    }
    Rock { chunks: ch, cuts: vec![], carve: vec![], wet: vec![], fin: Finish { moss: 0.08, ..Default::default() } }
}

/// A doorway or niche cut into a face that looks toward -z: `w` wide, `h` high to the crown of
/// its round head, `depth` deep into the rock from z = `z0`, its sill at `y0`, centred on `x`.
fn arched_cut(x: f32, y0: f32, z0: f32, w: f32, h: f32, depth: f32) -> Vec<Chunk> {
    let r = w * 0.5;
    let spring = (h - r).max(0.0);
    let mut out = vec![cube(Vec3::new(x, y0 + spring * 0.5, z0 + depth * 0.5), Vec3::new(r, spring * 0.5 + 0.01, depth * 0.5), ROCK)];
    // the round head: a half disc of 8 flat sides, run back through the depth
    let c = Vec3::new(x, y0 + spring, 0.0);
    let mut planes = vec![(Vec3::NEG_Y, -c.y), (Vec3::Z, z0 + depth), (Vec3::NEG_Z, -z0)];
    for i in 0..8 {
        let a = std::f32::consts::PI * (i as f32 + 0.5) / 8.0;
        let n = Vec3::new(a.cos(), a.sin(), 0.0);
        planes.push((n, n.dot(c) + r));
    }
    out.push(Chunk { planes, c: Vec3::new(x, c.y + r * 0.5, z0 + depth * 0.5), rad: r + depth + 1.0, mat: ROCK });
    out
}

fn quarry_face(r: &mut Rng) -> Rock {
    let (w, h, d) = (16.0, 14.0, 12.0);
    let mut ch = Vec::new();
    // benches the kingdom's masons sawed back into the cliff, each 4-5 m high and set 2.5 m
    // further in; blocks they cut and left lying at the foot
    let b = Beds { bed: (4.2, 4.8), width: (2.0, 4.0), jut: 0.0, col: 0.0, step: 0.0, joint: 0.08, cut: SAWN, span: 0.0, fracture: 0.0, mat: ROCK };
    wall(&mut ch, r, &Face { o: Vec3::ZERO, u: Vec3::X, len: w, depth: d }, &b, -ROOT_M, &|_| h, &|_, y| (y.max(0.0) / 4.6).floor() * 2.5);
    for _ in 0..5 {
        let (l, t) = (r.r(1.6, 2.6), r.r(0.8, 1.1));
        let c = Vec3::new(r.r(1.5, w - 1.5), t * 0.5, r.r(-3.0, -1.0));
        let (sa, ca) = r.r(-0.4, 0.4).sin_cos();
        ch.push(block(r, c, Vec3::new(l * 0.5, t * 0.5, t * 0.5), Vec3::new(ca, 0.0, sa), SAWN, ROCK));
    }
    // a block half cut free on the first bench: its saw grooves still open
    let cuts = vec![cube(Vec3::new(w * 0.4, 6.0, 2.6), Vec3::new(0.06, 1.6, 0.7), ROCK), cube(Vec3::new(w * 0.4 + 2.2, 6.0, 2.6), Vec3::new(0.06, 1.6, 0.7), ROCK)];
    Rock { chunks: ch, cuts, carve: vec![], wet: vec![], fin: Finish { moss: 0.1, ..Default::default() } }
}

fn carved_stair(r: &mut Rng) -> Rock {
    let (w, h, d) = (10.0, 12.0, 16.0);
    let mut ch = Vec::new();
    let b = Beds { bed: (1.8, 3.2), ..limestone() };
    massif(&mut ch, r, Vec3::ZERO, w, d, &b, &|_| h);
    // one straight flight cut up through the rock from the front to the top at the back:
    // 0.5 m risers, 0.65 m treads, 2.4 m wide, walled on both sides by the living rock
    let (sx, rise, run) = (w * 0.5, 0.5, 0.65);
    let mut cuts = Vec::new();
    let n = (h / rise).ceil() as usize;
    for i in 0..n {
        let y = i as f32 * rise;
        let z = i as f32 * run - 1.0;
        cuts.push(cube(Vec3::new(sx, y + 4.0, z + run * 0.5 - 0.5), Vec3::new(1.2, 4.0, run * 0.5 + 0.5), ROCK));
    }
    let _ = d;
    Rock { chunks: ch, cuts, carve: vec![], wet: vec![], fin: Finish { moss: 0.15, ..Default::default() } }
}

fn dwelling_front(r: &mut Rng) -> Rock {
    let (w, h, d) = (16.0, 12.0, 10.0);
    let mut ch = Vec::new();
    let b = Beds { bed: (2.2, 3.6), ..limestone() };
    let tops: Vec<f32> = (0..5).map(|_| h - r.r(0.0, 1.5)).collect();
    wall(&mut ch, r, &Face { o: Vec3::ZERO, u: Vec3::X, len: w, depth: d }, &b, -ROOT_M, &move |u| tops[((u / w * 5.0) as usize).min(4)], &|_, _| 0.0);
    // two doors with rooms hewn behind them, three windows, a ledge cut level along the foot
    let mut cuts = Vec::new();
    for x in [w * 0.28, w * 0.72] {
        cuts.extend(arched_cut(x, 0.6, -0.5, 1.6, 2.8, 3.0));
        cuts.push(cube(Vec3::new(x, 0.6 + 1.6, 4.5), Vec3::new(2.0, 1.6, 2.0), ROCK));
    }
    for x in [w * 0.12, w * 0.5, w * 0.88] {
        cuts.extend(arched_cut(x, 4.8, -0.5, 0.9, 1.4, 1.4));
    }
    cuts.push(cube(Vec3::new(w * 0.5, 0.6 + 2.0, -0.2), Vec3::new(w * 0.5, 2.0, 0.6), ROCK));
    Rock { chunks: ch, cuts, carve: vec![], wet: vec![], fin: Finish { moss: 0.1, grass: 0.05, snow: 0.0 } }
}

fn terrace_walls(r: &mut Rng) -> Rock {
    let (w, d) = (20.0, 14.0);
    let mut ch = Vec::new();
    // three terraces stepping up the slope, each held by a dry-stone wall of small blocks,
    // earth behind it, grass on the flats
    let stone = Beds { bed: (0.5, 0.8), width: (0.6, 1.3), jut: 0.06, col: 0.0, step: 0.05, joint: 0.06, cut: BLOCKY, span: 0.0, fracture: 0.1, mat: ROCK };
    for k in 0..3 {
        let (z0, top) = (k as f32 * 4.6, 1.9 * (k + 1) as f32);
        wall(&mut ch, r, &Face { o: Vec3::new(0.0, 0.0, z0), u: Vec3::X, len: w, depth: 0.9 }, &stone, -ROOT_M, &|_| top, &|_, y| y * 0.08);
        ch.push(cube(Vec3::new(w * 0.5, (top - 0.1 - ROOT_M) * 0.5, z0 + 0.9 + (d - z0 - 0.9) * 0.5), Vec3::new(w * 0.5, (top - 0.1 + ROOT_M) * 0.5, (d - z0 - 0.9) * 0.5), crate::worldgen::EARTH));
    }
    Rock { chunks: ch, cuts: vec![], carve: vec![], wet: vec![], fin: Finish { grass: 0.85, moss: 0.05, snow: 0.0 } }
}

fn aqueduct_cut(r: &mut Rng) -> Rock {
    let (w, h, d) = (20.0, 10.0, 8.0);
    let mut ch = Vec::new();
    let b = Beds { bed: (2.0, 3.4), ..limestone() };
    wall(&mut ch, r, &Face { o: Vec3::ZERO, u: Vec3::X, len: w, depth: d }, &b, -ROOT_M, &|_| h, &|_, _| 0.0);
    // a ledge cut along the face at 5 m, and in it a channel 1 m wide and deep, falling
    // gently along the length, with square niches above it
    let mut cuts = vec![cube(Vec3::new(w * 0.5, 5.0 + 1.6, 0.6), Vec3::new(w * 0.5 + 0.5, 1.6, 1.4), ROCK)];
    for i in 0..10 {
        let x = (i as f32 + 0.5) * w / 10.0;
        cuts.push(cube(Vec3::new(x, 5.0 - 0.45 - i as f32 * 0.03, 1.2), Vec3::new(w / 20.0 + 0.02, 0.5, 0.5), ROCK));
    }
    for i in 0..4 {
        cuts.push(cube(Vec3::new(w * (0.15 + 0.23 * i as f32), 8.2, 2.3), Vec3::new(0.4, 0.5, 0.3), ROCK));
    }
    Rock { chunks: ch, cuts, carve: vec![], wet: vec![], fin: Finish { moss: 0.15, ..Default::default() } }
}

fn shrine_niche(r: &mut Rng) -> Rock {
    let (w, h, d) = (10.0, 11.0, 6.0);
    let mut ch = Vec::new();
    let b = Beds { bed: (2.0, 3.0), ..limestone() };
    wall(&mut ch, r, &Face { o: Vec3::ZERO, u: Vec3::X, len: w, depth: d }, &b, -ROOT_M, &|u| h - (u - w * 0.5).abs() * 0.25, &|_, _| 0.0);
    // a tall round-headed niche over a plinth, two small niches either side, a step cut before it
    let mut cuts = arched_cut(w * 0.5, 1.0, -0.5, 3.0, 5.2, 2.0);
    cuts.extend(arched_cut(w * 0.18, 2.6, -0.5, 0.9, 1.5, 0.8));
    cuts.extend(arched_cut(w * 0.82, 2.6, -0.5, 0.9, 1.5, 0.8));
    cuts.push(cube(Vec3::new(w * 0.5, 0.5 + 1.0, -0.4), Vec3::new(2.4, 1.0, 0.8), ROCK));
    ch.push(cube(Vec3::new(w * 0.5, 1.0 + 0.5, 1.1), Vec3::new(0.8, 0.5, 0.6), ROCK));
    Rock { chunks: ch, cuts, carve: vec![], wet: vec![], fin: Finish { moss: 0.2, ..Default::default() } }
}

fn basalt_cliff(r: &mut Rng) -> Rock {
    r.env = Env::Basalt;
    let (w, h, d) = (16.0, 18.0, 8.0);
    let mut ch = Vec::new();
    let tops: Vec<f32> = (0..6).map(|_| h - r.r(0.0, 3.5)).collect();
    wall(&mut ch, r, &Face { o: Vec3::ZERO, u: Vec3::X, len: w, depth: d }, &limestone(), -ROOT_M, &move |u| tops[((u / w * 6.0) as usize).min(5)], &|_, y| y * 0.03);
    talus(&mut ch, r, Vec3::new(1.0, 0.0, -2.5), Vec3::new(w - 1.0, 0.0, -0.2), 12, (0.3, 0.8), BASALT);
    Rock { chunks: ch, cuts: vec![], carve: vec![], wet: vec![], fin: Finish::default() }
}

fn lava_tube(r: &mut Rng) -> Rock {
    r.env = Env::Basalt;
    let (w, h, d) = (14.0, 9.0, 14.0);
    let mut ch = Vec::new();
    massif(&mut ch, r, Vec3::ZERO, w, d, &limestone(), &|_| h);
    // the tube: a round bore running back into the flow, its floor a flat cooled crust
    let cuts = vec![boulder(r, Vec3::new(w * 0.5, 3.6, 2.0), Vec3::new(4.0, 3.8, 4.5), 16, ROCK), boulder(r, Vec3::new(w * 0.5, 3.4, 8.0), Vec3::new(3.6, 3.4, 6.5), 16, ROCK)];
    talus(&mut ch, r, Vec3::new(w * 0.5 - 3.0, 0.0, 0.5), Vec3::new(w * 0.5 + 3.0, 0.0, 6.0), 5, (0.3, 0.7), BASALT);
    Rock { chunks: ch, cuts, carve: vec![], wet: vec![], fin: Finish::default() }
}

fn flow_lobe(r: &mut Rng) -> Rock {
    r.env = Env::Basalt;
    let mut ch = Vec::new();
    // overlapping tongues of cooled lava, each a flat crust ending in a rounded steep toe,
    // the later ones riding up on the earlier
    for k in 0..5 {
        let c = Vec3::new(r.r(4.0, 16.0), 0.0, r.r(4.0, 12.0));
        let len = r.r(6.0, 10.0);
        let t = r.r(1.0, 1.8) + k as f32 * 0.25;
        let a = r.r(-0.6, 0.6);
        let u = Vec3::new(a.cos(), 0.0, a.sin());
        let lobe = block(r, c + Vec3::Y * ((t - ROOT_M) * 0.5), Vec3::new(len * 0.5, (t + ROOT_M) * 0.5, r.r(2.0, 3.5)), u, WORN, BASALT);
        ch.push(lobe.cut(Vec3::Y + u * 0.08, c + Vec3::Y * t));
        // ropes: low ridges across the crust
        for i in 0..4 {
            let p = c + u * ((i as f32 - 1.5) * len * 0.2) + Vec3::Y * t;
            let wv = Vec3::new(-u.z, 0.0, u.x);
            ch.push(block(r, p, Vec3::new(0.25, 0.22, 2.0), wv, WORN, BASALT));
        }
    }
    Rock { chunks: ch, cuts: vec![], carve: vec![], wet: vec![], fin: Finish::default() }
}

fn shard_field(r: &mut Rng) -> Rock {
    r.env = Env::Basalt;
    let (w, d) = (12.0, 12.0);
    let mut ch = vec![cube(Vec3::new(w * 0.5, (0.3 - ROOT_M) * 0.5, d * 0.5), Vec3::new(w * 0.5 - 0.5, (0.3 + ROOT_M) * 0.5, d * 0.5 - 0.5), GRAVEL)];
    // glassy blades standing up out of the scree, leaning every way, cut to points
    for _ in 0..22 {
        let p = Vec3::new(r.r(1.0, w - 1.0), 0.0, r.r(1.0, d - 1.0));
        let hgt = r.r(1.5, 4.5);
        let a = r.r(0.0, std::f32::consts::TAU);
        let u = Vec3::new(a.cos(), 0.0, a.sin());
        let apex = p + Vec3::Y * hgt + u * r.r(-0.6, 0.6);
        let shard = block(r, p + Vec3::Y * (hgt * 0.5 - 0.3), Vec3::new(r.r(0.4, 0.9), hgt * 0.5 + 0.3, r.r(0.2, 0.45)), u, SHARP, BASALT);
        ch.push(shard.cut(u + Vec3::Y * 0.35, apex).cut(-u + Vec3::Y * 0.35, apex));
    }
    Rock { chunks: ch, cuts: vec![], carve: vec![], wet: vec![], fin: Finish::default() }
}

fn fissure_vent(r: &mut Rng) -> Rock {
    r.env = Env::Basalt;
    let (w, d) = (16.0, 10.0);
    let mut ch = Vec::new();
    // two low basalt ridges either side of a crack that drops away into the dark
    for z in [2.2, d - 2.2] {
        let mut x = 0.0;
        while x < w {
            let bw = r.r(1.5, 3.0);
            let hgt = r.r(1.6, 3.6);
            let c = Vec3::new(x + bw * 0.5, (hgt - ROOT_M) * 0.5, z + r.r(-0.4, 0.4));
            ch.push(block(r, c, Vec3::new(bw * 0.5, (hgt + ROOT_M) * 0.5, r.r(1.4, 2.0)), Vec3::X, BLOCKY, BASALT));
            x += bw;
        }
    }
    let mut planes = vec![(Vec3::Y, 6.0), (Vec3::NEG_Y, 8.0), (Vec3::X, w - 0.5), (Vec3::NEG_X, -0.5)];
    for (n, k) in [(Vec3::new(0.15, 0.0, 1.0), d * 0.5 + 0.9), (Vec3::new(-0.1, 0.0, -1.0), -(d * 0.5) + 0.9)] {
        let n = n.normalize();
        planes.push((n, k * n.z.abs()));
    }
    let crack = Chunk { planes, c: Vec3::new(w * 0.5, -1.0, d * 0.5), rad: w, mat: ROCK };
    Rock { chunks: ch, cuts: vec![crack.clone()], carve: vec![crack], wet: vec![], fin: Finish::default() }
}

fn drowned_ledge(r: &mut Rng) -> Rock {
    r.env = Env::Drowned;
    let (w, d) = (16.0, 10.0);
    let mut ch = Vec::new();
    // a low shelf of rock whose front stands in the water: the notch, the wet band, the moss
    let b = Beds { bed: (1.2, 2.0), ..limestone() };
    wall(&mut ch, r, &Face { o: Vec3::ZERO, u: Vec3::X, len: w, depth: d }, &b, -ROOT_M, &|u| 3.2 + (u * 0.6).sin() * 0.5, &|_, _| 0.0);
    talus(&mut ch, r, Vec3::new(1.0, 0.0, -2.2), Vec3::new(w - 1.0, 0.0, -0.3), 6, (0.4, 0.9), ROCK);
    Rock { chunks: ch, cuts: vec![], carve: vec![], wet: vec![], fin: Finish { moss: 0.5, ..Default::default() } }
}

fn root_outcrop(r: &mut Rng) -> Rock {
    r.env = Env::Drowned;
    let (w, h, d) = (10.0, 7.0, 10.0);
    let mut ch = Vec::new();
    let b = Beds { bed: (1.6, 2.6), ..limestone() };
    massif(&mut ch, r, Vec3::ZERO, w, d, &b, &|u| h - (u - w * 0.5).abs() * 0.3);
    // roots of a long-dead tree over the top and down the faces into the mud
    for _ in 0..9 {
        let a = r.r(0.0, std::f32::consts::TAU);
        let dir = Vec3::new(a.cos(), 0.0, a.sin());
        let mut p = Vec3::new(w * 0.5, h + 0.2, d * 0.5);
        for k in 0..5 {
            let step = dir * 1.3 + Vec3::Y * if k < 2 { -0.2 } else { -1.4 };
            let q = p + step;
            let mid = (p + q) * 0.5;
            let u = Vec3::new(step.x, 0.0, step.z).normalize_or_zero();
            let thick = 0.35 - k as f32 * 0.05;
            ch.push(block(r, mid, Vec3::new(step.length() * 0.5, thick, thick), if u == Vec3::ZERO { Vec3::X } else { u }, WORN, MUD));
            p = q;
        }
    }
    Rock { chunks: ch, cuts: vec![], carve: vec![], wet: vec![], fin: Finish { moss: 0.6, ..Default::default() } }
}

fn causeway(r: &mut Rng) -> Rock {
    r.env = Env::Drowned;
    let w = 24.0;
    let mut ch = Vec::new();
    // flat slabs laid end to end across the wet ground, each tipped and sunk a little
    let mut x = 0.0;
    while x < w {
        let l = r.r(1.8, 2.8);
        let c = Vec3::new(x + l * 0.5, r.r(0.25, 0.5), 2.5 + r.r(-0.3, 0.3));
        let slab = block(r, c, Vec3::new(l * 0.5 - 0.1, 0.35, r.r(1.1, 1.6)), Vec3::X, WORN, ROCK);
        ch.push(slab.cut(Vec3::Y + Vec3::new(r.r(-0.15, 0.15), 0.0, r.r(-0.15, 0.15)), c + Vec3::Y * 0.3));
        x += l + r.r(0.15, 0.5);
    }
    Rock { chunks: ch, cuts: vec![], carve: vec![], wet: vec![], fin: Finish { moss: 0.45, ..Default::default() } }
}

fn moss_pool(r: &mut Rng) -> Rock {
    r.env = Env::Drowned;
    let (w, d) = (12.0, 12.0);
    let mut ch = Vec::new();
    // a ring of moss-backed boulders round a hollow that holds water
    let c = Vec3::new(w * 0.5, 0.0, d * 0.5);
    for i in 0..11 {
        let a = std::f32::consts::TAU * (i as f32 + r.r(-0.25, 0.25)) / 11.0;
        let s = r.r(0.7, 1.5);
        let p = c + Vec3::new(a.cos(), 0.0, a.sin()) * r.r(4.2, 5.2) + Vec3::Y * s * 0.3;
        ch.push(boulder(r, p, Vec3::new(s, s * 0.75, s), 11, ROCK));
    }
    let hollow = boulder(r, c + Vec3::Y * 0.4, Vec3::new(4.2, 1.6, 4.2), 14, ROCK);
    Rock { chunks: ch, cuts: vec![], carve: vec![hollow], wet: vec![], fin: Finish { moss: 0.7, ..Default::default() } }
}

/// Turns a module's chunks into a blueprint of 0.5 m voxels (origin at x, z = -PAD m, y =
/// -ROOT_M), the surface where the nearest chunk's distance is 0; then lays its finish on the
/// flat tops.
fn bake(name: &str, size: (f32, f32, f32), below: f32, rock: &Rock, seed: u32, env: Env) -> Blueprint {
    let lo = Vec3::new(-PAD, -below, -PAD);
    let ext = Vec3::new(size.0 + 2.0 * PAD, size.1 + below + PAD, size.2 + 2.0 * PAD);
    let dims = (ext / VOXEL).ceil().as_ivec3();
    let n = (dims.x * dims.y * dims.z) as usize;
    let idx = |x: i32, y: i32, z: i32| ((z * dims.y + y) * dims.x + x) as usize;
    let at = |x: i32, y: i32, z: i32| lo + (Vec3::new(x as f32, y as f32, z as f32) + 0.5) * VOXEL;
    let range = |c: &Chunk| {
        let a = ((c.c - Vec3::splat(c.rad) - lo) / VOXEL).floor().as_ivec3().max(IVec3::ZERO);
        let b = ((c.c + Vec3::splat(c.rad) - lo) / VOXEL).ceil().as_ivec3().min(dims);
        (a, b)
    };
    let mut dist = vec![f32::MAX; n];
    let mut mat = vec![ROCK; n];
    let each = |c: &Chunk, f: &mut dyn FnMut(usize, f32)| {
        let (a, b) = range(c);
        for z in a.z..b.z {
            for y in a.y..b.y {
                for x in a.x..b.x {
                    f(idx(x, y, z), c.sdf(at(x, y, z)));
                }
            }
        }
    };
    for c in &rock.chunks {
        each(c, &mut |i, d| {
            if d < dist[i] {
                dist[i] = d;
                mat[i] = c.mat;
            }
        });
    }
    for c in &rock.cuts {
        each(c, &mut |i, d| dist[i] = dist[i].max(-d));
    }
    for c in &rock.wet {
        each(c, &mut |i, d| {
            if d < 0.0 && dist[i] < VOXEL * 2.0 {
                mat[i] = BASALT;
            }
        });
    }
    // drowned rock: dark and wet below the waterline (about 1.2 m), mud at its foot; basalt
    // keeps ash grit at its base
    if env == Env::Drowned || env == Env::Basalt {
        for z in 0..dims.z {
            for y in 0..dims.y {
                for x in 0..dims.x {
                    let i = idx(x, y, z);
                    let py = at(x, y, z).y;
                    if dist[i] > -VOXEL * 1.5 && dist[i] < VOXEL {
                        let line = 1.8 + fbm2(x as f32 * 0.21, z as f32 * 0.21, 2, seed) * 0.4;
                        if env == Env::Drowned && py < line + 0.5 {
                            mat[i] = if py < 0.3 { MUD } else if py < line { BASALT } else { MOSS };
                        } else if env == Env::Basalt && py < 0.5 {
                            mat[i] = GRAVEL;
                        }
                    }
                }
            }
        }
    }
    let mut bp = Blueprint::new(name, dims, false);
    let den = |d: f32| ((0.5 - d / VOXEL).clamp(0.0, 1.0) * 255.0).round() as u8;
    // the world is cleared inside the carve chunks, where the piece leaves no rock of its own
    let mut clear = vec![false; n];
    for c in &rock.carve {
        each(c, &mut |i, d| clear[i] |= d < 0.0);
    }
    for z in 0..dims.z {
        for y in 0..dims.y {
            for x in 0..dims.x {
                let i = idx(x, y, z);
                let dv = den(dist[i]);
                if dv > 0 {
                    bp.set(IVec3::new(x, y, z), Vox { mat: mat[i], den: dv });
                } else if clear[i] {
                    bp.set(IVec3::new(x, y, z), Vox { mat: CARVE, den: 0 });
                }
            }
        }
    }
    // the finish: snow, moss or grass on the flat tops (open sky above, level neighbours)
    let fin = rock.fin;
    if fin.snow + fin.moss + fin.grass > 0.0 {
        let solid = |x: i32, y: i32, z: i32| den(dist[idx(x, y, z)]) >= ISO;
        let top_of = |x: i32, z: i32| (0..dims.y).rev().find(|&y| solid(x, y, z));
        let tops: Vec<Option<i32>> = (0..dims.z).flat_map(|z| (0..dims.x).map(move |x| (x, z))).map(|(x, z)| top_of(x, z)).collect();
        let tz = |x: i32, z: i32| if x < 0 || z < 0 || x >= dims.x || z >= dims.z { None } else { tops[(z * dims.x + x) as usize] };
        for z in 0..dims.z {
            for x in 0..dims.x {
                let Some(y) = tz(x, z) else { continue };
                let level = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().all(|&(dx, dz)| tz(x + dx, z + dz).is_some_and(|t| (t - y).abs() <= 1));
                if !level || at(x, y, z).y < 0.5 {
                    continue;
                }
                let p = at(x, y, z);
                let cov = fbm2(p.x / 3.0, p.z / 3.0, 3, seed) * 0.5 + 0.5;
                let m = if cov < fin.snow {
                    SNOW
                } else if cov < fin.snow + fin.moss {
                    MOSS
                } else if cov < fin.snow + fin.moss + fin.grass {
                    GRASS
                } else {
                    continue;
                };
                for yy in (y - 1).max(0)..=y {
                    let v = bp.get(IVec3::new(x, yy, z));
                    if v.den > 0 {
                        bp.set(IVec3::new(x, yy, z), Vox { mat: m, den: v.den });
                    }
                }
            }
        }
    }
    let _ = hash;
    bp
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every module bakes to a solid piece of rock that stands on its base and has open air
    /// round it (nothing fills its whole box).
    #[test]
    fn modules_bake() {
        for m in &MODULES {
            let t0 = std::time::Instant::now();
            let bp = module(m.name).expect("module builds");
            let solid = bp.v.iter().filter(|v| v.solid()).count();
            let share = solid as f32 / bp.v.len() as f32;
            assert!(share > 0.005 && share < 0.8, "{}: {:.0}% solid", m.name, share * 100.0);
            let ground = (0..bp.dims.z).flat_map(|z| (0..bp.dims.x).map(move |x| (x, z))).filter(|&(x, z)| bp.get(IVec3::new(x, root(m.name), z)).solid()).count();
            assert!(ground > 20, "{} stands on its base", m.name);
            assert!(t0.elapsed().as_secs_f32() < 5.0, "{} bakes quickly", m.name);
        }
    }
}
