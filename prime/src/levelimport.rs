//! Level import: builds a playable World Planner level from an architecture package's
//! `level.json` (Ever After construction issue: metres, +Y up, facing -Z, 0.5 m sockets, kits
//! made of boxes / extrusions / cylinders / cones / gables / stair guards, and one global
//! heightfield for the crag).
//!
//! The heightfield becomes the world's base terrain (`Gen::from_heights`, generated on demand
//! like the normal land); rooms and the headroom over floors and stairs are carved out of it;
//! every kit piece is voxelized at 0.5 m (voxel centre inside the part) into edited chunks;
//! markers, lights and the player start are written beside it. Open the result with
//! `worldplanner.exe --world <folder>`.
//!
//! - Offline: `WP_LEVEL_JSON=<level.json> WP_WORLD_OUT=<folder> cargo test --offline import_level -- --ignored --nocapture`
//! - Live, to watch it go up: `worldplanner.exe --world <folder with base.txt / base.bin>
//!   --build-level <level.json> --script <waits>` stamps the pieces zone by zone, bottom up,
//!   while the camera circles the zone being built (`live_build`).

use crate::player::Move;
use crate::state::{CamRig, Player, Tool, Vw};
use crate::voxel::{self, Vox, World, AIR, ISO, VOXEL};
use crate::worldgen::Gen;
use bevy::math::{IVec3, Quat, Vec2, Vec3};
use bevy::prelude::{Query, Res, ResMut, Resource, Time, Transform, Without};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// World size and height for the imported level (metres) and where the level's origin lands.
pub const SIZE: f32 = 1280.0;
pub const HEIGHT: f32 = 288.0;
pub const OFFSET: Vec3 = Vec3::new(620.0, 96.0, 830.0);

fn f(v: &Value) -> f32 {
    v.as_f64().unwrap_or(0.0) as f32
}

fn v3(v: &Value) -> Vec3 {
    Vec3::new(f(&v[0]), f(&v[1]), f(&v[2]))
}

fn vox(p: Vec3) -> IVec3 {
    (p / VOXEL).floor().as_ivec3()
}

/// The engine material standing in for each package material (MT ids), by name.
fn mat_for(mt: &str) -> &'static str {
    match mt {
        "MT01" => "Castle Stone",
        "MT02" | "MT16" | "MT24" => "Pale Limestone",
        "MT03" | "MT05" => "Rubble Stone",
        "MT04" | "MT14" | "MT15" => "Stained Plaster",
        "MT06" => "Moss Stone",
        "MT07" | "MT13" => "Old Brick",
        "MT08" => "Cliff Rock",
        "MT09" => "Mossy Earth",
        "MT10" => "Slate",
        "MT11" => "Aged Oak",
        "MT12" => "Black Timber",
        _ => "Castle Stone",
    }
}

fn mat_id(name: &str) -> u8 {
    voxel::MATS.iter().find(|(_, d)| d.name == name).map(|(i, _)| *i).unwrap_or(11)
}

/// Point in polygon (even-odd), polygon in the part's XY plane.
fn in_poly(p: Vec2, poly: &[Vec2]) -> bool {
    let mut inside = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[j]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// One kit part: its local bounds and an inside test (local metres, +Y up, facing -Z).
struct Part {
    lo: Vec3,
    hi: Vec3,
    mt: String,
    shape: Shape,
}

enum Shape {
    Box,
    Cyl { c: Vec3, r: f32 },
    Cone { c: Vec3, r: f32, h: f32 },
    Extrude { poly: Vec<Vec2>, half_d: f32 },
    Gable { hw: f32, rise: f32, tv: f32 },
    Rake { run: f32, rise: f32, height: f32 },
}

const EPS: f32 = 0.01;

impl Part {
    fn from(v: &Value) -> Option<Part> {
        let mt = v["material"].as_str().unwrap_or("MT01").to_string();
        let part = |lo: Vec3, hi: Vec3, shape: Shape| Some(Part { lo, hi, mt: mt.clone(), shape });
        match v["shape"].as_str()? {
            "box" => {
                let (c, s) = (v3(&v["center"]), v3(&v["size"]) * 0.5);
                part(c - s, c + s, Shape::Box)
            }
            "cylinder" | "cone" => {
                let (c, r, h) = (v3(&v["center"]), f(&v["radius"]), f(&v["height"]));
                let e = Vec3::new(r, h * 0.5, r);
                let shape = if v["shape"] == "cone" { Shape::Cone { c, r, h } } else { Shape::Cyl { c, r } };
                part(c - e, c + e, shape)
            }
            "extrude" => {
                let poly: Vec<Vec2> = v["polygon"].as_array()?.iter().map(|q| Vec2::new(f(&q[0]), f(&q[1]))).collect();
                let half_d = f(&v["depth"]) * 0.5;
                let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
                for q in &poly {
                    lo = lo.min(*q);
                    hi = hi.max(*q);
                }
                part(Vec3::new(lo.x, lo.y, -half_d), Vec3::new(hi.x, hi.y, half_d), Shape::Extrude { poly, half_d })
            }
            "gable" => {
                let (w, l, rise, t) = (f(&v["width"]), f(&v["length"]), f(&v["rise"]), f(&v["thickness"]));
                let hw = w * 0.5;
                // the slab measured vertically, at least one voxel so the roof stays closed
                let tv = (t * (1.0 + (rise / hw).powi(2)).sqrt()).max(0.6);
                part(Vec3::new(-hw, -tv, -l * 0.5), Vec3::new(hw, rise, l * 0.5), Shape::Gable { hw, rise, tv })
            }
            "rake_guard" => {
                let (run, rise, height, t) = (f(&v["run"]), f(&v["rise"]), f(&v["height"]), f(&v["thickness"]));
                part(Vec3::new(-t * 0.5, 0.0, -run * 0.5), Vec3::new(t * 0.5, rise + height, run * 0.5), Shape::Rake { run, rise, height })
            }
            _ => None,
        }
    }

    fn inside(&self, q: Vec3) -> bool {
        if q.cmplt(self.lo - EPS).any() || q.cmpgt(self.hi + EPS).any() {
            return false;
        }
        match &self.shape {
            Shape::Box => true,
            Shape::Cyl { c, r } => (q.x - c.x).powi(2) + (q.z - c.z).powi(2) <= r * r + EPS,
            Shape::Cone { c, r, h } => {
                let k = ((q.y - (c.y - h * 0.5)) / h).clamp(0.0, 1.0);
                let rr = r * (1.0 - k);
                (q.x - c.x).powi(2) + (q.z - c.z).powi(2) <= rr * rr + EPS
            }
            Shape::Extrude { poly, half_d } => q.z.abs() <= half_d + EPS && in_poly(Vec2::new(q.x, q.y), poly),
            Shape::Gable { hw, rise, tv } => {
                let top = rise * (1.0 - q.x.abs() / hw);
                q.y <= top + EPS && q.y >= top - tv
            }
            // a solid stair-side wall: from the ground up to `height` above the flight's line
            // (the flight climbs toward -Z: 0 at z = +run/2, `rise` at z = -run/2)
            Shape::Rake { run, rise, height } => {
                let line = (run * 0.5 - q.z) / run * rise;
                q.y <= line + height + EPS
            }
        }
    }
}

/// The level's heightfield (CL46) as a sampler in level coordinates.
struct Field {
    xs: Vec<f32>,
    zs: Vec<f32>,
    h: Vec<Vec<f32>>,
}

impl Field {
    fn at(&self, x: f32, z: f32) -> f32 {
        let idx = |v: &[f32], t: f32| -> (usize, f32) {
            let t = t.clamp(v[0], v[v.len() - 1]);
            let i = v.partition_point(|a| *a <= t).clamp(1, v.len() - 1) - 1;
            (i, ((t - v[i]) / (v[i + 1] - v[i])).clamp(0.0, 1.0))
        };
        let ((i, u), (j, w)) = (idx(&self.xs, x), idx(&self.zs, z));
        let r = |jj: usize| self.h[jj][i] * (1.0 - u) + self.h[jj][i + 1] * u;
        r(j) * (1.0 - w) + r(j + 1) * w
    }
}

/// One placed piece, ready to stamp (level coordinates).
struct Pc {
    kit: String,
    zone: String,
    pos: Vec3,
    rot: Quat,
    sc: f32,
    over: BTreeMap<String, String>,
}

/// A parsed level: kits as parts, pieces in build order (zone by zone, bottom up), the rooms
/// carved from the rock, and what's written beside the world.
pub struct Plan {
    parts: BTreeMap<String, Vec<Part>>,
    walk: BTreeSet<String>,
    pieces: Vec<Pc>,
    rooms: Vec<(Vec3, Vec3)>,
    zones: BTreeMap<String, (Vec3, Vec3)>,
    pub heights: Vec<f32>,
    markers: String,
    lights: String,
    spawn: (Vec3, f32),
    pub skipped: BTreeMap<String, usize>,
}

pub fn plan(json: &str) -> Result<Plan, String> {
    let lv: Value = serde_json::from_str(&std::fs::read_to_string(json).map_err(|e| format!("{json}: {e}"))?).map_err(|e| e.to_string())?;
    let kits = lv["kit_catalog"].as_object().ok_or("no kit_catalog")?;

    // terrain: the CL46 heightfield resampled onto the 1 m grid is the base land
    let hf = kits.get("CL46").and_then(|k| k["parts"][0].as_object()).ok_or("no CL46 heightfield")?;
    let field = Field {
        xs: hf["x_values"].as_array().ok_or("x_values")?.iter().map(f).collect(),
        zs: hf["z_values"].as_array().ok_or("z_values")?.iter().map(f).collect(),
        h: hf["heights_y"].as_array().ok_or("heights_y")?.iter().map(|r| r.as_array().map(|r| r.iter().map(f).collect()).unwrap_or_default()).collect(),
    };
    let n = Gen::grid_n(SIZE);
    let mut heights = vec![0.0f32; n * n];
    for z in 0..n {
        for x in 0..n {
            heights[z * n + x] = field.at(x as f32 - OFFSET.x, z as f32 - OFFSET.z) + OFFSET.y;
        }
    }

    let mut parts = BTreeMap::new();
    for (id, k) in kits {
        parts.insert(id.clone(), k["parts"].as_array().into_iter().flatten().filter_map(Part::from).collect::<Vec<_>>());
    }
    // floors and flights get 3 m of headroom (passages through the crag)
    let walk = kits.iter().filter(|(_, k)| k["name"].as_str().is_some_and(|nm| nm.starts_with("Floor") || nm.starts_with("Straight_flight"))).map(|(id, _)| id.clone()).collect();

    let (mut pieces, mut skipped) = (Vec::new(), BTreeMap::new());
    for pc in lv["pieces"].as_array().ok_or("no pieces")? {
        let kit = pc["kit"].as_str().unwrap_or("").to_string();
        if kit == "CL46" {
            continue;
        }
        if parts.get(&kit).is_none_or(|p: &Vec<Part>| p.is_empty()) {
            *skipped.entry(kit).or_insert(0) += 1;
            continue;
        }
        let over = pc["material_overrides"].as_object().map(|o| o.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect()).unwrap_or_default();
        pieces.push(Pc { kit, zone: pc["zone"].as_str().unwrap_or("").to_string(), pos: v3(&pc["pos"]), rot: Quat::from_rotation_y(f(&pc["rot_y_deg"]).to_radians()), sc: f(&pc["scale"]).max(0.01), over });
    }
    // build order: zone by zone (their ids follow the route), bottom up, then front to back
    pieces.sort_by(|a, b| a.zone.cmp(&b.zone).then(a.pos.y.total_cmp(&b.pos.y)).then(b.pos.z.total_cmp(&a.pos.z)));

    let rooms = lv["rooms"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|r| {
            let (lo, hi, fy, cy) = (v3(&r["bounds_min"]), v3(&r["bounds_max"]), f(&r["floor_y"]), f(&r["ceiling_y"]));
            (Vec3::new(lo.x, fy, lo.z), Vec3::new(hi.x, cy.max(fy + 3.0), hi.z))
        })
        .collect();
    let zones = lv["zones"].as_array().into_iter().flatten().map(|z| (z["id"].as_str().unwrap_or("").to_string(), (v3(&z["bounds_min"]), v3(&z["bounds_max"])))).collect();

    // markers (the start becomes the spawn; boss-locked openings read as fog gates) and lights
    let (mut markers, mut spawn) = (String::new(), (OFFSET, 0.0f32));
    for mk in lv["markers"].as_array().into_iter().flatten() {
        let p = v3(&mk["pos"]) + OFFSET;
        let kind = match mk["kind"].as_str().unwrap_or("") {
            "checkpoint" => 0,
            "enemy" => 1,
            "elite" => 2,
            "boss" => 3,
            "item" => 4,
            "shortcut" => 5,
            "player_start" => {
                spawn = (p, f(&mk["rot_y_deg"]).to_radians());
                continue;
            }
            _ => 8,
        };
        markers += &format!("{kind} {} {} {}\n", p.x, p.y, p.z);
    }
    for op in lv["openings"].as_array().into_iter().flatten() {
        if op["lock"].as_str() == Some("boss_cleared") {
            let p = v3(&op["pos"]) + OFFSET;
            markers += &format!("6 {} {} {}\n", p.x, p.y, p.z);
        }
    }
    let mut lights = String::new();
    for l in lv["lights"].as_array().into_iter().flatten() {
        if l["kind"].as_str() == Some("dir") {
            continue;
        }
        let p = v3(&l["pos"]) + OFFSET;
        // flickering flames stand as braziers, steady lights hang as lanterns
        let kind = if f(&l["flicker"]) > 0.02 { 1 } else { 2 };
        lights += &format!("{kind} {} {} {} 0 1 0\n", p.x, p.y, p.z);
    }
    Ok(Plan { parts, walk, pieces, rooms, zones, heights, markers, lights, spawn, skipped })
}

impl Plan {
    pub fn len(&self) -> usize {
        self.pieces.len()
    }

    /// Clears the solid voxels of a level-space box; returns how many.
    fn carve(w: &mut World, lo: Vec3, hi: Vec3) -> usize {
        let (a, b) = (vox(lo + OFFSET), vox(hi + OFFSET - 0.001));
        let mut n = 0;
        for z in a.z..=b.z {
            for y in a.y.max(0)..=b.y {
                for x in a.x..=b.x {
                    let p = IVec3::new(x, y, z);
                    if w.get(p).den >= ISO {
                        w.set(p, AIR);
                        n += 1;
                    }
                }
            }
        }
        n
    }

    /// The rooms carved out of the rock (floor surface to ceiling).
    pub fn carve_rooms(&self, w: &mut World) -> usize {
        self.rooms.iter().map(|(lo, hi)| Self::carve(w, *lo, *hi)).sum()
    }

    /// The level-space bounds of piece `i`.
    fn bounds(&self, i: usize) -> (Vec3, Vec3) {
        let pc = &self.pieces[i];
        let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for p in &self.parts[&pc.kit] {
            for k in 0..8 {
                let c = Vec3::new(if k & 1 == 0 { p.lo.x } else { p.hi.x }, if k & 2 == 0 { p.lo.y } else { p.hi.y }, if k & 4 == 0 { p.lo.z } else { p.hi.z });
                let q = pc.pos + pc.rot * (c * pc.sc);
                lo = lo.min(q);
                hi = hi.max(q);
            }
        }
        (lo, hi)
    }

    /// 3 m of headroom cleared over piece `i` when it's a floor or a flight.
    pub fn headroom(&self, w: &mut World, i: usize) -> usize {
        if !self.walk.contains(&self.pieces[i].kit) {
            return 0;
        }
        let (lo, hi) = self.bounds(i);
        Self::carve(w, Vec3::new(lo.x, hi.y, lo.z), Vec3::new(hi.x, hi.y + 3.0, hi.z))
    }

    /// Voxelizes piece `i`; returns the voxels set.
    pub fn stamp(&self, w: &mut World, i: usize) -> usize {
        let pc = &self.pieces[i];
        let inv = pc.rot.inverse();
        let mut n = 0;
        for p in &self.parts[&pc.kit] {
            let mt = pc.over.get(&p.mt).map(String::as_str).unwrap_or(&p.mt);
            // "AIR" parts carve (doorways, windows, arches, hollow towers): later parts and
            // pieces may fill them again
            let v = if mt == "AIR" { AIR } else { Vox { mat: mat_id(mat_for(mt)), den: 255 } };
            let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
            for k in 0..8 {
                let c = Vec3::new(if k & 1 == 0 { p.lo.x } else { p.hi.x }, if k & 2 == 0 { p.lo.y } else { p.hi.y }, if k & 4 == 0 { p.lo.z } else { p.hi.z });
                let q = pc.pos + pc.rot * (c * pc.sc) + OFFSET;
                lo = lo.min(q);
                hi = hi.max(q);
            }
            let (a, b) = (vox(lo - EPS), vox(hi + EPS));
            for z in a.z..=b.z {
                for y in a.y.max(0)..=b.y {
                    for x in a.x..=b.x {
                        let i = IVec3::new(x, y, z);
                        let q = inv * ((i.as_vec3() + 0.5) * VOXEL - OFFSET - pc.pos) / pc.sc;
                        if p.inside(q) {
                            w.set(i, v);
                            n += 1;
                        }
                    }
                }
            }
        }
        n
    }

    /// Writes base.txt / base.bin / markers.txt / lights.txt, and world.wpv when given a world.
    pub fn write(&self, out: &str, json: &str, w: Option<&World>) -> Result<(), String> {
        let e = |e: std::io::Error| e.to_string();
        std::fs::create_dir_all(out).map_err(e)?;
        let bin: Vec<u8> = self.heights.iter().flat_map(|v| v.to_le_bytes()).collect();
        std::fs::write(format!("{out}/base.bin"), bin).map_err(e)?;
        let (s, o) = (self.spawn, OFFSET);
        let txt = format!("# imported from {json}\n# level origin at {} {} {} in this world\nsize {SIZE}\nheight {HEIGHT}\nspawn {} {} {} {}\n", o.x, o.y, o.z, s.0.x, s.0.y + 1.0, s.0.z, s.1);
        std::fs::write(format!("{out}/base.txt"), txt).map_err(e)?;
        std::fs::write(format!("{out}/markers.txt"), &self.markers).map_err(e)?;
        std::fs::write(format!("{out}/lights.txt"), &self.lights).map_err(e)?;
        if let Some(w) = w {
            w.save(std::path::Path::new(&format!("{out}/world.wpv"))).map_err(e)?;
        }
        Ok(())
    }
}

/// What one import produced.
#[derive(Default, Debug)]
pub struct Report {
    pub pieces: usize,
    pub voxels: usize,
    pub carved: usize,
    pub chunks: usize,
    pub markers: usize,
    pub lights: usize,
    pub skipped: BTreeMap<String, usize>,
    pub spawn: Vec3,
    pub spawn_floor: bool,
}

/// The whole import in one go: a level folder at `out`.
pub fn import(json: &str, out: &str) -> Result<Report, String> {
    let p = plan(json)?;
    let land = Arc::new(Gen::from_heights(SIZE, HEIGHT, 1337, p.heights.clone()));
    let mut w = World { base: Some(land), ..Default::default() };
    let mut rep = Report { skipped: p.skipped.clone(), pieces: p.len(), spawn: p.spawn.0, ..Default::default() };
    rep.carved = p.carve_rooms(&mut w) + (0..p.len()).map(|i| p.headroom(&mut w, i)).sum::<usize>();
    rep.voxels = (0..p.len()).map(|i| p.stamp(&mut w, i)).sum();
    rep.chunks = w.edited.len();
    rep.markers = p.markers.lines().count();
    rep.lights = p.lights.lines().count();
    rep.spawn_floor = (1..12).any(|d| w.get(vox(p.spawn.0) - IVec3::Y * d).den >= ISO);
    p.write(out, json, Some(&w))?;
    Ok(rep)
}

/// `--build-level <level.json>`: build the level live in the running world.
pub fn args_build_level() -> Option<String> {
    let a: Vec<String> = std::env::args().collect();
    a.iter().position(|s| s == "--build-level").and_then(|i| a.get(i + 1).cloned())
}

/// Watching a level go up: pieces stamped into the running world a few per frame, zone by
/// zone and bottom up, while the camera circles the zone being built.
#[derive(Resource)]
pub struct LiveBuild {
    plan: Plan,
    next: usize,
    started: bool,
    acc: f32,
    /// pieces per second (the whole level in about three minutes)
    rate: f32,
    angle: f32,
    target: Option<Vec3>,
}

impl LiveBuild {
    pub fn load(json: &str) -> Result<LiveBuild, String> {
        let plan = plan(json)?;
        let rate = (plan.len() as f32 / 180.0).max(10.0);
        Ok(LiveBuild { plan, next: 0, started: false, acc: 0.0, rate, angle: 0.0, target: None })
    }
}

pub fn live_build(
    mut lb: ResMut<LiveBuild>,
    mut vw: ResMut<Vw>,
    time: Res<Time>,
    mut tool: ResMut<Tool>,
    mut players: Query<(&mut Transform, &mut Player), Without<CamRig>>,
    mut rigs: Query<&mut CamRig>,
) {
    let lb = &mut *lb;
    let total = lb.plan.len();
    if total == 0 {
        return;
    }
    if !lb.started {
        lb.started = true;
        let carved = lb.plan.carve_rooms(&mut vw.0) + (0..total).map(|i| lb.plan.headroom(&mut vw.0, i)).sum::<usize>();
        tool.first_person = true;
        tool.msg = format!("Building the level live: {total} pieces, zone by zone ({carved} voxels of rock carved)");
    }
    let dt = time.delta_secs().min(0.1);
    if lb.next < total {
        lb.acc += dt * lb.rate;
        while lb.acc >= 1.0 && lb.next < total {
            lb.plan.stamp(&mut vw.0, lb.next);
            lb.next += 1;
            lb.acc -= 1.0;
        }
        if lb.next == total {
            tool.msg = format!("Level built: {total} pieces");
        }
    }
    // the camera circles the zone being built, at the height of the work
    let i = lb.next.min(total - 1);
    let (Ok((mut ptf, mut pl)), Ok(mut rig)) = (players.single_mut(), rigs.single_mut()) else { return };
    let Some((lo, hi)) = lb.plan.zones.get(&lb.plan.pieces[i].zone).copied() else { return };
    let c = Vec3::new((lo.x + hi.x) * 0.5, lb.plan.pieces[i].pos.y, (lo.z + hi.z) * 0.5) + OFFSET;
    let t = lb.target.map_or(c, |t| t + (c - t) * (1.0 - (-1.2 * dt).exp()));
    lb.target = Some(t);
    let r = ((hi.x - lo.x).max(hi.z - lo.z) * 0.6).clamp(35.0, 140.0);
    lb.angle += dt * 0.12;
    let eye = t + Vec3::new(lb.angle.sin() * r, r * 0.55, lb.angle.cos() * r);
    let fwd = (t - eye).normalize();
    pl.mode = Move::Noclip;
    pl.vel = Vec3::ZERO;
    ptf.translation = eye - Vec3::Y * 1.62;
    rig.yaw = (-fwd.x).atan2(-fwd.z);
    rig.pitch = fwd.y.asin();
}

#[test]
#[ignore]
fn import_level() {
    let json = std::env::var("WP_LEVEL_JSON").expect("WP_LEVEL_JSON = path to level.json");
    let out = std::env::var("WP_WORLD_OUT").expect("WP_WORLD_OUT = level folder to write");
    let t0 = std::time::Instant::now();
    // WP_BASE_ONLY=1: the terrain and files without the buildings (for a live build)
    if std::env::var("WP_BASE_ONLY").is_ok() {
        plan(&json).unwrap().write(&out, &json, None).unwrap();
        println!("base written to {out} in {:.1}s", t0.elapsed().as_secs_f32());
        return;
    }
    let rep = import(&json, &out).unwrap();
    println!("import: {rep:?} in {:.1}s", t0.elapsed().as_secs_f32());
    assert!(rep.pieces > 0 && rep.spawn_floor, "no pieces, or no floor under the start");
}
