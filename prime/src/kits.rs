//! Structure kits: procedurally generated blueprints in the dark-fantasy style
//! (our own designs). Each kit is built on a blueprint canvas in voxels (0.5 m), then
//! weathered: noise-driven ruin (more loss toward the top) and moss creeping up the base.

use crate::blueprint::Blueprint;
use crate::noise::{fbm3, rnd};
use crate::voxel::{Vox, AIR};
use bevy::math::IVec3;

pub const KITS: [&str; 16] = [
    "Ruined Watchtower",
    "Round Tower",
    "Curtain Wall",
    "Gatehouse",
    "Crypt Chamber",
    "Village Hut",
    "Stone Bridge",
    "Ruined Chapel",
    "Graveyard",
    "Castle Keep",
    "Ruined Cathedral",
    "Catacomb Junction",
    "Mine Entrance",
    "Cliff Stair",
    "Palisade",
    "Village (scatter)",
];

const RUBBLE: u8 = 10;
const CASTLE: u8 = 11;
const LIME: u8 = 12;
const TIMBER: u8 = 13;
const OAK: u8 = 14;
const BRICK: u8 = 15;
const PLASTER: u8 = 16;
const TILE: u8 = 17;
const SLATE: u8 = 18;
const MOSS: u8 = 19;

fn v(x: i32, y: i32, z: i32) -> IVec3 {
    IVec3::new(x, y, z)
}

/// Hollow box walls (inclusive bounds) of thickness `t`.
fn walls(b: &mut Blueprint, lo: IVec3, hi: IVec3, t: i32, mat: u8) {
    b.fill(lo, v(hi.x, hi.y, lo.z + t - 1), mat);
    b.fill(v(lo.x, lo.y, hi.z - t + 1), hi, mat);
    b.fill(lo, v(lo.x + t - 1, hi.y, hi.z), mat);
    b.fill(v(hi.x - t + 1, lo.y, lo.z), hi, mat);
}

/// Crenellated parapet along the top edge of a rectangle at height y (merlons 2 on / 2 off).
fn crenels(b: &mut Blueprint, lo: IVec3, hi: IVec3, y: i32, mat: u8) {
    for x in lo.x..=hi.x {
        for z in lo.z..=hi.z {
            let edge = x == lo.x || x == hi.x || z == lo.z || z == hi.z;
            if edge && ((x + z) / 2) % 2 == 0 {
                b.fill(v(x, y, z), v(x, y + 1, z), mat);
            }
        }
    }
}

/// Removes voxels by 3D noise, more toward the top (`bias`), never below `keep_y`.
pub(crate) fn ruin(b: &mut Blueprint, amount: f32, bias: f32, keep_y: i32, seed: u32) {
    let d = b.dims;
    let mut fallen: Vec<(i32, i32)> = Vec::new();
    for z in 0..d.z {
        for y in keep_y..d.y {
            for x in 0..d.x {
                let p = v(x, y, z);
                if !b.get(p).solid() {
                    continue;
                }
                let n = fbm3(x as f32 * 0.18, y as f32 * 0.14, z as f32 * 0.18, 3, seed) * 0.5 + 0.5;
                let h = y as f32 / d.y as f32;
                if n + h * bias > 1.0 + (1.0 - amount) * 0.6 || rnd(x, y, z, seed + 1) < amount * 0.03 * h {
                    b.set(p, AIR);
                    if rnd(x, y, z, seed + 2) < 0.3 {
                        fallen.push((x, z));
                    }
                }
            }
        }
    }
    // fallen stone piles up at the foot of the walls (scattered a little)
    for (i, (x, z)) in fallen.into_iter().enumerate() {
        let ox = (rnd(i as i32, 0, 0, seed + 3) * 5.0) as i32 - 2;
        let oz = (rnd(i as i32, 1, 0, seed + 3) * 5.0) as i32 - 2;
        let (px, pz) = ((x + ox).clamp(0, d.x - 1), (z + oz).clamp(0, d.z - 1));
        let mut y = 0;
        while y < d.y - 1 && b.get(v(px, y, pz)).solid() {
            y += 1;
        }
        if y < 4 {
            b.set(v(px, y, pz), Vox { mat: RUBBLE, den: 255 });
        }
    }
    drop_floating(b);
}

/// Clears solids the ruin left hanging with no face-connected path down to the kit's bottom
/// layer (a lone beam, a roof scrap), so ruins never float.
fn drop_floating(b: &mut Blueprint) {
    let d = b.dims;
    let idx = |p: IVec3| (p.x + d.x * (p.y + d.y * p.z)) as usize;
    let mut seen = vec![false; (d.x * d.y * d.z).max(0) as usize];
    let mut stack: Vec<IVec3> = Vec::new();
    for z in 0..d.z {
        for x in 0..d.x {
            let p = v(x, 0, z);
            if b.get(p).solid() {
                seen[idx(p)] = true;
                stack.push(p);
            }
        }
    }
    while let Some(p) = stack.pop() {
        for n in [IVec3::X, IVec3::NEG_X, IVec3::Y, IVec3::NEG_Y, IVec3::Z, IVec3::NEG_Z] {
            let q = p + n;
            if q.x < 0 || q.y < 0 || q.z < 0 || q.x >= d.x || q.y >= d.y || q.z >= d.z {
                continue;
            }
            if !seen[idx(q)] && b.get(q).solid() {
                seen[idx(q)] = true;
                stack.push(q);
            }
        }
    }
    for z in 0..d.z {
        for y in 0..d.y {
            for x in 0..d.x {
                let p = v(x, y, z);
                if !seen[idx(p)] && b.get(p).solid() {
                    b.set(p, AIR);
                }
            }
        }
    }
}

/// Moss stone creeping up from the ground on stone voxels.
pub(crate) fn moss(b: &mut Blueprint, height: i32, seed: u32) {
    let d = b.dims;
    for z in 0..d.z {
        for y in 0..height.min(d.y) {
            for x in 0..d.x {
                let p = v(x, y, z);
                let vx = b.get(p);
                if !(vx.mat == CASTLE || vx.mat == RUBBLE || vx.mat == LIME) {
                    continue;
                }
                let n = fbm3(x as f32 * 0.3, y as f32 * 0.3, z as f32 * 0.3, 2, seed) * 0.5 + 0.5;
                if n > 0.48 + y as f32 / height as f32 * 0.35 {
                    b.set(p, Vox { mat: MOSS, den: 255 });
                }
            }
        }
    }
}

fn watchtower() -> Blueprint {
    let mut b = Blueprint::new("Ruined Watchtower", v(14, 34, 14), false);
    b.fill(v(0, 0, 0), v(13, 1, 13), RUBBLE);
    walls(&mut b, v(1, 2, 1), v(12, 31, 12), 2, CASTLE);
    for fy in [11, 21] {
        b.fill(v(3, fy, 3), v(10, fy, 10), OAK);
    }
    b.clear(v(5, 2, 1), v(7, 7, 2)); // doorway
    for (y0, side) in [(9, 0), (15, 1), (19, 2), (25, 3)] {
        match side {
            0 => b.clear(v(6, y0, 11), v(6, y0 + 2, 12)),
            1 => b.clear(v(1, y0, 6), v(2, y0 + 2, 6)),
            2 => b.clear(v(11, y0, 6), v(12, y0 + 2, 6)),
            _ => b.clear(v(6, y0, 1), v(6, y0 + 2, 2)),
        }
    }
    crenels(&mut b, v(1, 0, 1), v(12, 0, 12), 32, CASTLE);
    ruin(&mut b, 0.75, 1.0, 6, 11);
    moss(&mut b, 10, 12);
    b
}

/// Round tower: a 7.4 m (outer) cylinder with 1.2 m walls, two timber floors and a roof slab,
/// ladder hatches up the +x side, a doorway, arrow slits turning round the shaft. Dressed, it
/// gets battlements traced round its rim and a conical roof.
fn round_tower() -> Blueprint {
    let (r_out, r_in) = (7.4f32, 5.1f32);
    let (d, h) = (16i32, 30i32);
    let mut b = Blueprint::new("Round Tower", v(d, h + 4, d), false);
    let c = (d as f32 - 1.0) * 0.5;
    for x in 0..d {
        for z in 0..d {
            let r = ((x as f32 - c).powi(2) + (z as f32 - c).powi(2)).sqrt();
            if r <= r_out + 0.6 {
                b.fill(v(x, 0, z), v(x, 1, z), RUBBLE);
            }
            if r <= r_out {
                if r >= r_in {
                    b.fill(v(x, 2, z), v(x, h, z), CASTLE);
                } else {
                    for fy in [11, 21] {
                        b.fill(v(x, fy, z), v(x, fy, z), OAK);
                    }
                    b.fill(v(x, h, z), v(x, h, z), CASTLE);
                }
            }
        }
    }
    for fy in [11, 21, h] {
        b.clear(v(11, fy, 7), v(12, fy, 8)); // ladder hatch
    }
    b.clear(v(7, 2, 0), v(8, 7, 3)); // doorway
    for (y0, ang) in [(8, 0.6f32), (14, 2.2), (17, 3.9), (24, 5.3), (26, 1.4)] {
        let (sx, sz) = (ang.cos(), ang.sin());
        for t in 0..4 {
            let rr = r_in - 0.4 + t as f32 * 0.9;
            let (x, z) = ((c + sx * rr).round() as i32, (c + sz * rr).round() as i32);
            if (0..d).contains(&x) && (0..d).contains(&z) {
                b.clear(v(x, y0, z), v(x, y0 + 2, z));
            }
        }
    }
    ruin(&mut b, 0.12, 1.0, 6, 37);
    moss(&mut b, 8, 41);
    b
}

fn curtain_wall() -> Blueprint {
    let mut b = Blueprint::new("Curtain Wall", v(16, 17, 5), false);
    b.fill(v(0, 0, 0), v(15, 13, 3), CASTLE);
    b.fill(v(0, 0, 0), v(15, 1, 4), RUBBLE);
    for x in (0..16).step_by(4) {
        b.fill(v(x, 14, 0), v(x + 1, 15, 0), CASTLE); // merlons on the outer face
        b.clear(v(x + 2, 8, 0), v(x + 2, 10, 1)); // arrow slits
    }
    b.fill(v(0, 14, 3), v(15, 14, 3), CASTLE); // inner lip of the walkway
    ruin(&mut b, 0.55, 0.9, 4, 21);
    moss(&mut b, 7, 22);
    b
}

fn arch_clear(b: &mut Blueprint, cx: i32, half: i32, spring: i32, z0: i32, z1: i32) {
    // round arch opening: straight sides up to `spring`, semicircle above
    for x in cx - half..=cx + half {
        let dx = (x - cx) as f32 / half as f32;
        let top = spring + (half as f32 * (1.0 - dx * dx).max(0.0).sqrt()) as i32;
        b.clear(v(x, 0, z0), v(x, top, z1));
    }
}

fn gatehouse() -> Blueprint {
    let mut b = Blueprint::new("Gatehouse", v(26, 26, 10), false);
    for x0 in [0, 18] {
        b.fill(v(x0, 0, 0), v(x0 + 7, 1, 9), RUBBLE);
        walls(&mut b, v(x0, 2, 0), v(x0 + 7, 23, 9), 2, CASTLE);
        crenels(&mut b, v(x0, 0, 0), v(x0 + 7, 0, 9), 24, CASTLE);
        b.clear(v(x0 + 3, 12, 0), v(x0 + 3, 14, 1));
    }
    b.fill(v(8, 0, 1), v(17, 19, 8), CASTLE);
    arch_clear(&mut b, 12, 4, 8, 0, 9);
    crenels(&mut b, v(8, 0, 1), v(17, 0, 8), 20, CASTLE);
    b.fill(v(9, 13, 0), v(16, 13, 0), LIME); // string course over the arch
    ruin(&mut b, 0.5, 0.8, 6, 31);
    moss(&mut b, 8, 32);
    b
}

fn crypt_chamber() -> Blueprint {
    // carved: hollows the rock it is pasted into
    let mut b = Blueprint::new("Crypt Chamber", v(18, 13, 18), true);
    b.fill(v(0, 0, 0), v(17, 12, 17), CASTLE);
    // barrel vault interior along z
    for x in 1..17 {
        let dx = (x as f32 - 8.5) / 7.5;
        let top = 6 + (5.0 * (1.0 - dx * dx).max(0.0).sqrt()) as i32;
        b.clear(v(x, 1, 1), v(x, top, 16));
    }
    b.fill(v(1, 0, 1), v(16, 0, 16), BRICK);
    for (px, pz) in [(4, 5), (13, 5), (4, 12), (13, 12)] {
        b.fill(v(px, 1, pz), v(px + 1, 9, pz + 1), LIME);
    }
    for sz in [4, 11] {
        b.fill(v(7, 1, sz), v(10, 2, sz + 2), LIME); // sarcophagi
    }
    b.clear(v(7, 1, 0), v(10, 6, 0)); // entrance
    moss(&mut b, 4, 41);
    b
}

/// A unique village house per seed: size, one or two storeys (the upper one jettied out
/// over the street), wall material, timber framing, roof pitch and covering, windows,
/// chimney and how ruined it is all vary, so a village never repeats one model. The door
/// is always on the blueprint's +z side, near the middle.
pub fn village_house(seed: u32) -> Blueprint {
    let r = |k: i32| rnd(k, 17, 3, seed);
    let w = 10 + (r(0) * 7.0) as i32;
    let d = 8 + 2 * (r(1) * 3.0) as i32;
    let two = r(2) < 0.3;
    let j = two as i32;
    let h1 = 5 + (r(3) * 2.0) as i32;
    let top = if two { h1 + 4 + (r(4) * 2.0) as i32 } else { h1 };
    let steep = r(5) < 0.5;
    let dz = d + 2 + 2 * j;
    let zmax = dz - 1;
    let rk = |k: i32| if steep { k * 3 / 2 } else { k };
    let ridge = top + 1 + rk(zmax / 2);
    let mut b = Blueprint::new("Village Hut", v(w + 2, ridge + 6, dz), false);
    let wall = match (r(6) * 10.0) as i32 {
        0..=5 => PLASTER,
        6 | 7 => BRICK,
        _ => RUBBLE,
    };
    let roofm = if r(7) < 0.7 { TILE } else { SLATE };
    let (z0, z1) = (1 + j, d + j);
    b.fill(v(1, 0, z0), v(w, 0, z1), RUBBLE);
    // (wall z range, y range, material) per storey; the upper storey juts out by j
    let mut storeys = vec![(z0, z1, 1, h1, wall)];
    if two {
        b.fill(v(1, h1, 1), v(w, h1, d + 2 * j), OAK); // jettied floor
        storeys.push((1, d + 2 * j, h1 + 1, top, PLASTER));
    }
    let step = 3 + (r(8) * 2.0) as usize;
    let mut k = 0;
    for &(lz, hz, y0, y1, m) in &storeys {
        walls(&mut b, v(1, y0, lz), v(w, y1, hz), 1, m);
        if m == PLASTER {
            // timber frame: posts at the corners and every few voxels
            for x in (1..=w).step_by(step).chain([w]) {
                b.fill(v(x, y0, lz), v(x, y1, lz), TIMBER);
                b.fill(v(x, y0, hz), v(x, y1, hz), TIMBER);
            }
            for z in [lz, (lz + hz) / 2, hz] {
                b.fill(v(1, y0, z), v(1, y1, z), TIMBER);
                b.fill(v(w, y0, z), v(w, y1, z), TIMBER);
            }
        }
        for (lo, hi) in [(v(1, y1, lz), v(w, y1, lz)), (v(1, y1, hz), v(w, y1, hz)), (v(1, y1, lz), v(1, y1, hz)), (v(w, y1, lz), v(w, y1, hz))] {
            b.fill(lo, hi, TIMBER); // wall plate
        }
        // 2x2 windows with a timber sill where the dice say so (none on the door wall)
        let wy = y0 + 1 + (y1 - y0 - 3).max(0) / 2;
        for x in (3..w - 2).step_by(4) {
            for zz in [lz, hz] {
                k += 1;
                if (y0 == 1 && zz == z1) || r(20 + k) < 0.4 {
                    continue;
                }
                b.clear(v(x, wy, zz), v(x + 1, wy + 1, zz));
                b.fill(v(x, wy - 1, zz), v(x + 1, wy - 1, zz), TIMBER);
            }
        }
        for z in (lz + 2..hz - 1).step_by(4) {
            for xx in [1, w] {
                k += 1;
                if r(20 + k) < 0.5 {
                    continue;
                }
                b.clear(v(xx, wy, z), v(xx, wy + 1, z + 1));
            }
        }
    }
    let door_h = (h1 - 2).clamp(3, 4);
    let dx = w / 2 - (r(9) * 2.0) as i32;
    b.clear(v(dx, 1, z1), v(dx + 1, door_h, z1));
    b.fill(v(dx - 1, door_h + 1, z1), v(dx + 2, door_h + 1, z1), TIMBER); // lintel
    // gable roof over the whole (jettied) footprint, 1-voxel overhang, ridge along x; each
    // column fills down to the next row so a steep pitch stays one closed shell
    for z in 0..dz {
        let kz = z.min(zmax - z);
        let y_hi = top + 1 + rk(kz);
        let y_lo = if kz == 0 { y_hi } else { top + 2 + rk(kz - 1) };
        b.fill(v(0, y_lo, z), v(w + 1, y_hi, z), roofm);
        if z >= 1 && z < zmax && y_lo > top + 1 {
            let gm = if two { PLASTER } else { wall };
            b.fill(v(1, top + 1, z), v(1, y_lo - 1, z), gm); // gable ends
            b.fill(v(w, top + 1, z), v(w, y_lo - 1, z), gm);
        }
    }
    if r(10) < 0.4 {
        b.fill(v(w - 2, 1, z0 + 1), v(w - 1, ridge + 2, z0 + 2), BRICK); // chimney
    }
    ruin(&mut b, 0.12 + r(11) * 0.4, 0.8, 2, seed ^ 0x5151);
    if r(12) < 0.6 {
        moss(&mut b, 2 + (r(13) * 3.0) as i32, seed ^ 0x77);
    }
    b
}

fn stone_bridge() -> Blueprint {
    let (len, wid) = (28, 6);
    let mut b = Blueprint::new("Stone Bridge", v(len, 14, wid), false);
    for x in 0..len {
        let dx = (x as f32 - (len as f32 - 1.0) * 0.5) / (len as f32 * 0.5 - 2.0);
        let arch = if dx.abs() < 1.0 { (9.0 * (1.0 - dx * dx).sqrt()) as i32 } else { 0 };
        let bottom = if dx.abs() < 1.0 { arch } else { 0 };
        b.fill(v(x, bottom, 0), v(x, 10, wid - 1), RUBBLE);
        b.fill(v(x, 11, 0), v(x, 12, 0), CASTLE); // parapets
        b.fill(v(x, 11, wid - 1), v(x, 12, wid - 1), CASTLE);
    }
    b.fill(v(0, 10, 1), v(len - 1, 10, wid - 2), CASTLE); // deck paving
    ruin(&mut b, 0.4, 1.0, 11, 61);
    moss(&mut b, 6, 62);
    b
}

fn ruined_chapel() -> Blueprint {
    let (w, l) = (14, 26);
    let mut b = Blueprint::new("Ruined Chapel", v(w, 24, l), false);
    b.fill(v(0, 0, 0), v(w - 1, 0, l - 1), LIME);
    walls(&mut b, v(0, 1, 0), v(w - 1, 15, l - 1), 2, LIME);
    // lancet windows along the nave
    for z in (5..l - 4).step_by(5) {
        for x in [0, w - 2] {
            b.clear(v(x, 5, z), v(x + 1, 11, z + 1));
            b.clear(v(x, 12, z), v(x + 1, 12, z)); // pointed head
        }
    }
    b.clear(v(5, 1, 0), v(8, 9, 1)); // west door
    // gable front with a round window
    for y in 16..23 {
        let half = (22 - y) * w / 14;
        b.fill(v(w / 2 - half, y, 0), v(w / 2 + half - 1, y, 1), LIME);
    }
    for y in 16..20 {
        for x in 5..9 {
            if ((x as f32 - 6.5).powi(2) + (y as f32 - 17.5).powi(2)) < 3.5 {
                b.set(v(x, y, 0), AIR);
                b.set(v(x, y, 1), AIR);
            }
        }
    }
    // surviving roof remnant on one side (slate)
    for z in l / 2..l - 2 {
        for k in 0..6 {
            b.set(v(2 + k, 16 + k, z), Vox { mat: SLATE, den: 255 });
        }
    }
    // broken piers and fallen rubble inside
    for z in [8, 14, 20] {
        b.fill(v(3, 1, z), v(4, 4 + (z % 5), z + 1), CASTLE);
        b.fill(v(w - 5, 1, z), v(w - 4, 2 + (z % 3), z + 1), CASTLE);
    }
    for i in 0..18 {
        let (x, z) = (3 + (rnd(i, 0, 0, 71) * (w - 6) as f32) as i32, 3 + (rnd(i, 1, 0, 71) * (l - 6) as f32) as i32);
        b.set(v(x, 1, z), Vox { mat: RUBBLE, den: 255 });
    }
    ruin(&mut b, 0.8, 1.15, 5, 72);
    moss(&mut b, 9, 73);
    b
}

fn graveyard() -> Blueprint {
    let (w, l) = (22, 18);
    let mut b = Blueprint::new("Graveyard", v(w, 6, l), false);
    walls(&mut b, v(0, 0, 0), v(w - 1, 1, l - 1), 1, RUBBLE);
    b.clear(v(9, 0, 0), v(12, 1, 0)); // gate gap
    for row in 0..3 {
        for col in 0..6 {
            let (x, z) = (3 + col * 3, 4 + row * 4);
            let hgt = 2 + (rnd(col, row, 0, 81) * 2.5) as i32;
            let broken = rnd(col, row, 1, 81) < 0.25;
            b.fill(v(x, 0, z), v(x, if broken { 1 } else { hgt }, z), CASTLE);
            if !broken && rnd(col, row, 2, 81) < 0.4 {
                b.fill(v(x, hgt, z), v(x, hgt, z), MOSS);
            }
        }
    }
    b.fill(v(14, 0, 13), v(17, 1, 15), LIME); // raised tomb
    b.fill(v(14, 2, 13), v(17, 2, 15), CASTLE);
    let _ = (OAK, BRICK, TIMBER, PLASTER, TILE);
    b
}


fn castle_keep() -> Blueprint {
    let s = 22;
    let mut b = Blueprint::new("Castle Keep", v(s + 4, 50, s + 4), false);
    b.fill(v(0, 0, 0), v(s + 3, 2, s + 3), RUBBLE); // battered plinth
    walls(&mut b, v(2, 3, 2), v(s + 1, 41, s + 1), 3, CASTLE);
    for fy in [14, 27] {
        b.fill(v(5, fy, 5), v(s - 2, fy, s - 2), OAK);
        b.fill(v(5, fy - 1, 9), v(s - 2, fy - 1, 9), TIMBER); // beams
        b.fill(v(5, fy - 1, 16), v(s - 2, fy - 1, 16), TIMBER);
    }
    arch_clear(&mut b, (s + 4) / 2, 2, 6, 2, 4); // great door
    for y0 in [10, 20, 33] {
        for x in [7, 12, 17] {
            b.clear(v(x, y0, 2), v(x, y0 + 3, 4));
            b.clear(v(x, y0, s - 1), v(x, y0 + 3, s + 1));
            b.clear(v(2, y0, x), v(4, y0 + 3, x));
            b.clear(v(s - 1, y0, x), v(s + 1, y0 + 3, x));
        }
    }
    // corner turrets rising above the parapet
    for (tx, tz) in [(0, 0), (s - 1, 0), (0, s - 1), (s - 1, s - 1)] {
        walls(&mut b, v(tx, 30, tz), v(tx + 4, 46, tz + 4), 1, CASTLE);
        crenels(&mut b, v(tx, 0, tz), v(tx + 4, 0, tz + 4), 47, CASTLE);
    }
    crenels(&mut b, v(2, 0, 2), v(s + 1, 0, s + 1), 42, CASTLE);
    b.fill(v(5, 4, 5), v(6, 13, 6), LIME); // stair core
    ruin(&mut b, 0.6, 1.0, 8, 91);
    moss(&mut b, 12, 92);
    b
}

fn cathedral() -> Blueprint {
    let (w, l) = (20, 42);
    let mut b = Blueprint::new("Ruined Cathedral", v(w + 6, 38, l), false);
    let o = 3;
    b.fill(v(o, 0, 0), v(o + w - 1, 0, l - 1), LIME);
    walls(&mut b, v(o, 1, 0), v(o + w - 1, 26, l - 1), 2, LIME);
    // buttresses: stepped piers along both flanks
    for z in (3..l - 2).step_by(6) {
        for (x0, x1) in [(0, o - 1), (o + w, o + w + 2)] {
            b.fill(v(x0, 0, z), v(x1, 16, z + 1), CASTLE);
            b.fill(v(x0.max(1), 17, z), v(x1.min(o + w + 1), 22, z + 1), CASTLE);
        }
    }
    // tall lancets between buttresses
    for z in (6..l - 4).step_by(6) {
        for x in [o, o + w - 2] {
            b.clear(v(x, 6, z), v(x + 1, 18, z + 1));
            b.clear(v(x, 19, z), v(x + 1, 19, z));
        }
    }
    // west front: great door, rose window, gable
    arch_clear(&mut b, o + w / 2, 3, 9, 0, 1);
    for y in 27..36 {
        let half = (35 - y) * w / 18;
        b.fill(v(o + w / 2 - half, y, 0), v(o + w / 2 + half - 1, y, 1), LIME);
    }
    for y in 18..26 {
        for x in o + 6..o + w - 6 {
            if ((x as f32 - (o + w / 2) as f32 + 0.5).powi(2) + (y as f32 - 21.5).powi(2)) < 10.0 {
                b.set(v(x, y, 0), AIR);
                b.set(v(x, y, 1), AIR);
            }
        }
    }
    // arcade piers inside, a broken slate roof remnant over the choir
    for z in (6..l - 6).step_by(6) {
        b.fill(v(o + 5, 1, z), v(o + 6, 20, z + 1), CASTLE);
        b.fill(v(o + w - 7, 1, z), v(o + w - 6, 20, z + 1), CASTLE);
    }
    for z in l - 14..l - 2 {
        for k in 0..9 {
            b.set(v(o + 2 + k, 27 + k, z), Vox { mat: SLATE, den: 255 });
            b.set(v(o + w - 3 - k, 27 + k, z), Vox { mat: SLATE, den: 255 });
        }
    }
    ruin(&mut b, 0.75, 1.1, 6, 93);
    moss(&mut b, 10, 94);
    b
}

fn catacomb_junction() -> Blueprint {
    // carved: only corridors / niches open; surrounding rock is kept as it is
    let n = 26;
    let mut b = Blueprint::new("Catacomb Junction", v(n, 11, n), true);
    for z in 0..n {
        for y in 0..11 {
            for x in 0..n {
                b.set(v(x, y, z), crate::blueprint::KEEP);
            }
        }
    }
    let c = n / 2;
    let corridor = |b: &mut Blueprint, along_x: bool| {
        for t in 0..n {
            for s in -3..=3i32 {
                let (x, z) = if along_x { (t, c + s) } else { (c + s, t) };
                let lat = s.abs();
                if lat == 3 {
                    b.fill(v(x, 0, z), v(x, 8, z), CASTLE); // masonry walls
                } else {
                    let top = 5 + (3.0 * (1.0 - (s as f32 / 3.0).powi(2)).max(0.0).sqrt()) as i32;
                    b.fill(v(x, 0, z), v(x, 0, z), BRICK);
                    b.clear(v(x, 1, z), v(x, top, z));
                    b.fill(v(x, top + 1, z), v(x, top + 1, z), CASTLE);
                }
            }
        }
    };
    corridor(&mut b, true);
    corridor(&mut b, false);
    // central crossing chamber with a pillar
    for z in c - 5..=c + 5 {
        for x in c - 5..=c + 5 {
            b.fill(v(x, 0, z), v(x, 0, z), BRICK);
            b.clear(v(x, 1, z), v(x, 8, z));
            b.fill(v(x, 9, z), v(x, 9, z), CASTLE);
        }
    }
    b.fill(v(c - 1, 1, c - 1), v(c, 8, c), LIME);
    // burial niches cut into the corridor walls
    for t in (2..n - 2).step_by(4) {
        if (t - c).abs() < 7 {
            continue;
        }
        for s in [-3, 3] {
            b.clear(v(t, 2, c + s), v(t + 1, 3, c + s));
            b.clear(v(c + s, 2, t), v(c + s, 3, t + 1));
        }
    }
    moss(&mut b, 3, 95);
    b
}

fn mine_entrance() -> Blueprint {
    let (w, h, d) = (10, 10, 22);
    let mut b = Blueprint::new("Mine Entrance", v(w, h, d), true);
    for z in 0..d {
        for y in 0..h {
            for x in 0..w {
                b.set(v(x, y, z), crate::blueprint::KEEP);
            }
        }
    }
    // tunnel with timber sets every 2 m
    for z in 0..d {
        b.fill(v(2, 0, z), v(7, 0, z), OAK); // plank floor
        b.clear(v(2, 1, z), v(7, 7, z));
        if z % 4 == 1 {
            b.fill(v(2, 1, z), v(2, 7, z), TIMBER);
            b.fill(v(7, 1, z), v(7, 7, z), TIMBER);
            b.fill(v(2, 8, z), v(7, 8, z), TIMBER);
        }
    }
    // portal frame and a short spoil heap of rubble in front
    b.fill(v(1, 1, 0), v(1, 9, 0), TIMBER);
    b.fill(v(8, 1, 0), v(8, 9, 0), TIMBER);
    b.fill(v(1, 9, 0), v(8, 9, 0), TIMBER);
    b
}

fn cliff_stair() -> Blueprint {
    let (w, rise, run) = (6, 14, 28);
    let mut b = Blueprint::new("Cliff Stair", v(w + 2, rise + 6, run + 4), true);
    let d = b.dims;
    for z in 0..d.z {
        for y in 0..d.y {
            for x in 0..d.x {
                b.set(v(x, y, z), crate::blueprint::KEEP);
            }
        }
    }
    // straight flight cut into rock: two steps per rise voxel, landing at the top
    for z in 0..run + 4 {
        let step = (z / 2).min(rise);
        b.fill(v(1, 0, z), v(w, step, z), CASTLE);
        b.clear(v(1, step + 1, z), v(w, step + 5, z));
        b.fill(v(0, step, z), v(0, step + 1, z), RUBBLE); // low parapet
    }
    b
}

fn palisade() -> Blueprint {
    let (l, h) = (18, 9);
    let mut b = Blueprint::new("Palisade", v(l, h + 1, 5), false);
    for x in 0..l {
        let top = h - (x % 2) - if rnd(x, 0, 0, 97) < 0.15 { 3 } else { 0 };
        b.fill(v(x, 0, 0), v(x, top, 0), TIMBER);
        b.set(v(x, top + 1, 0), if x % 2 == 0 { Vox { mat: TIMBER, den: 255 } } else { AIR });
    }
    b.fill(v(0, 5, 1), v(l - 1, 5, 3), OAK); // fighting walkway
    for x in (1..l).step_by(4) {
        b.fill(v(x, 0, 3), v(x, 4, 3), TIMBER); // props under the walkway
    }
    b
}

pub fn kit(name: &str) -> Option<Blueprint> {
    Some(match name {
        "Ruined Watchtower" => watchtower(),
        "Round Tower" => round_tower(),
        "Curtain Wall" => curtain_wall(),
        "Gatehouse" => gatehouse(),
        "Crypt Chamber" => crypt_chamber(),
        "Village Hut" => village_house(1),
        "Stone Bridge" => stone_bridge(),
        "Ruined Chapel" => ruined_chapel(),
        "Graveyard" => graveyard(),
        "Castle Keep" => castle_keep(),
        "Ruined Cathedral" => cathedral(),
        "Catacomb Junction" => catacomb_junction(),
        "Mine Entrance" => mine_entrance(),
        "Cliff Stair" => cliff_stair(),
        "Palisade" => palisade(),
        _ => return crate::rockkit::module(name),
    })
}

/// Scatters a small village around `center` (voxel coords): unique houses on a jittered
/// ring with their doors turned to the square (sometimes a chapel or graveyard), no two
/// footprints overlapping, each grounded with cut and fill; then an earthen square and a
/// dirt lane from every door to it; then a well, banners and barrels / crates / sacks
/// beside the doors. Returns (one undo record, props: (kind, position, yaw)).
pub fn village_scatter(w: &mut crate::voxel::World, center: IVec3) -> (crate::stamp::Edit, Vec<(u8, bevy::math::Vec3, f32)>) {
    use crate::blueprint::surface_m;
    use crate::voxel::{World, VOXEL};
    use bevy::math::{IVec2, Vec3};
    use std::f32::consts::{FRAC_PI_2, PI, TAU};
    let seed = (center.x.wrapping_mul(73) ^ center.z.wrapping_mul(31)) as u32;
    let ground = |w: &World, p: Vec3, near: i32| Vec3::new(p.x, surface_m(w, (p.x / VOXEL).floor() as i32, (p.z / VOXEL).floor() as i32, near), p.z);
    let mut ed = crate::stamp::Edit::new();
    let mut props: Vec<(u8, Vec3, f32)> = Vec::new();
    let mut rects: Vec<(IVec2, IVec2)> = Vec::new();
    // houses: (centre, door direction, half depth along it, door yaw, index, base y)
    let mut doors: Vec<(Vec3, Vec3, f32, f32, i32, i32)> = Vec::new();
    let n = 5 + (rnd(center.x, center.z, 0, seed) * 3.0) as i32;
    for i in 0..n {
        let a = i as f32 / n as f32 * TAU + (rnd(i, 0, 0, seed) - 0.5) * 0.6;
        let roll = rnd(i, 2, 0, seed);
        let name = if i == 0 && roll < 0.5 {
            "Ruined Chapel"
        } else if i == 1 && roll < 0.45 {
            "Graveyard"
        } else {
            "Village Hut"
        };
        // doors to the square: the house door is on its blueprint +z side, the chapel's
        // and graveyard's on -z
        let step = ((a + PI) / FRAC_PI_2).round() as i32;
        let rot = (step + if name == "Village Hut" { -1 } else { 1 }).rem_euclid(4) as u8;
        let bp = if name == "Village Hut" { village_house(seed.wrapping_add(i as u32 * 7919)) } else if let Some(k) = kit(name) { k } else { continue };
        let rd = bp.rotated_dims(rot);
        // push outward along the spoke until the footprint (plus a lane) is clear
        let mut r = 32.0 + rnd(i, 1, 0, seed) * 20.0;
        let mut site = None;
        for _ in 0..6 {
            let pos = center + IVec3::new((a.cos() * r) as i32, 0, (a.sin() * r) as i32);
            let lo = IVec2::new(pos.x - rd.x / 2 - 3, pos.z - rd.z / 2 - 3);
            let hi = lo + IVec2::new(rd.x + 6, rd.z + 6);
            if rects.iter().all(|(l, h)| hi.x <= l.x || lo.x >= h.x || hi.y <= l.y || lo.y >= h.y) {
                rects.push((lo, hi));
                site = Some(pos);
                break;
            }
            r += 8.0;
        }
        let Some(pos) = site else { continue };
        ed.extend(bp.paste_grounded(w, pos, rot, false));
        if name == "Village Hut" {
            let fa = step as f32 * FRAC_PI_2;
            let out = Vec3::new(fa.cos(), 0.0, fa.sin());
            let half = (rd.x as f32 * out.x.abs() + rd.z as f32 * out.z.abs()) * 0.5 * VOXEL;
            doors.push(((pos.as_vec3() + 0.5) * VOXEL, out, half, fa, i, pos.y));
        }
    }
    // an earthen square, and a dirt lane from every door to its edge
    let square = ground(w, (center.as_vec3() + 0.5) * VOXEL, center.y);
    ed.extend(crate::caves::road_with(w, square, square, 5.0, 2));
    for &(c, out, half, _, _, by) in &doors {
        let a = ground(w, c + out * (half + 0.6), by);
        let to = (square - a).with_y(0.0).normalize_or_zero();
        let end = square - to * 4.0;
        ed.extend(crate::caves::road_with(w, a, Vec3::new(end.x, square.y, end.z), 0.9, 2));
    }
    // dressing beside the doors, on the final ground
    for &(c, out, half, fa, i, by) in &doors {
        let perp = Vec3::new(-out.z, 0.0, out.x);
        for (j, (kind, s)) in [(0u8, -2.6f32), (1, 2.6), (4, 3.4)].iter().enumerate() {
            if rnd(i, 3 + j as i32, 0, seed) < 0.6 {
                props.push((*kind, ground(w, c + out * (half + 1.2) + perp * *s, by), fa + rnd(i, 7 + j as i32, 0, seed)));
            }
        }
    }
    let c = (center.as_vec3() + 0.5) * VOXEL;
    props.push((7, ground(w, c, center.y), 0.0));
    for k in 0..2 {
        let a = rnd(k, 9, 0, seed) * TAU;
        props.push((3, ground(w, c + Vec3::new(a.cos(), 0.0, a.sin()) * 7.0, center.y), a));
    }
    (ed, props)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every solid voxel of every ruined kit (and a spread of village houses) has a
    /// face-connected path down to the bottom layer.
    #[test]
    fn ruined_kits_have_no_floating_voxels() {
        let mut bps: Vec<Blueprint> = KITS.iter().filter_map(|n| kit(n)).filter(|b| !b.carve).collect();
        bps.extend((0..24).map(village_house));
        for b in &bps {
            let mut c = b.clone();
            drop_floating(&mut c);
            let lost = b.v.iter().zip(&c.v).filter(|(a, z)| a.solid() && !z.solid()).count();
            assert_eq!(lost, 0, "{} had {lost} floating voxels", b.name);
        }
    }
}
