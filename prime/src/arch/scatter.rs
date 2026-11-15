//! Scatter: one click fills a patch of ground with a themed set of dressing (a graveyard's
//! stones and lanterns, ruin debris, a storeroom's barrels, a war camp, a forest floor,
//! votive candles). Pieces keep their distance from each other, settle on the ground, stay
//! out of walls and off steep spots; big ones get foundations on slopes.

use super::trace;
use super::{def, ground_piece, new_id, Piece};
use crate::voxel::{World, VOXEL};
use bevy::math::{IVec3, Vec2, Vec3};

/// (piece, weight, spacing m) for each set.
type Pick = (&'static str, f32, f32);

const GRAVEYARD: &[Pick] = &[("Gravestone", 6.0, 1.5), ("Wayside Cross", 1.2, 2.5), ("Ringed Cross", 0.8, 2.5), ("Grave Mound", 1.5, 2.2), ("Grave Lantern", 0.8, 3.0), ("Dead Tree", 0.5, 5.0), ("Bramble", 1.0, 2.0), ("Fern", 1.0, 1.6)];
const RUIN: &[Pick] = &[("Rubble", 4.0, 2.0), ("Masonry Pile", 2.0, 3.0), ("Broken Column", 1.2, 3.5), ("Collapsed Wall", 0.6, 5.5), ("Bramble", 1.0, 2.0), ("Fern", 1.0, 1.6)];
const STOREROOM: &[Pick] = &[("Barrel", 4.0, 0.9), ("Crate", 4.0, 1.0), ("Sack Pile", 2.0, 1.1), ("Woodpile", 0.6, 1.6), ("Treasure Chest", 0.3, 1.4)];
const CAMP: &[Pick] = &[("Campfire", 1.0, 5.0), ("Standard", 1.0, 3.5), ("Weapon Rack", 1.0, 3.0), ("Barrel", 2.0, 1.0), ("Crate", 2.0, 1.1), ("Torch Stand", 1.2, 3.0), ("Sack Pile", 1.0, 1.2)];
const FOREST: &[Pick] = &[("Fallen Log", 1.5, 4.0), ("Tree Stump", 2.0, 2.5), ("Fern", 5.0, 1.2), ("Bramble", 3.0, 1.8), ("Dead Tree", 1.0, 5.0)];
const CANDLES: &[Pick] = &[("Candles", 6.0, 0.7), ("Candelabrum", 1.0, 2.0), ("Votive Rack", 0.5, 2.5)];

const YARD: &[Pick] = &[("Hay Bales", 1.5, 3.5), ("Barrel", 2.0, 1.0), ("Crate", 1.5, 1.1), ("Hand Cart", 0.6, 3.5), ("Horse Trough", 0.5, 3.0), ("Hitching Post", 0.5, 2.5), ("Woodpile", 1.0, 2.0), ("Sack Pile", 1.0, 1.2), ("Covered Wagon", 0.3, 5.5)];
const LIBRARY: &[Pick] = &[("Book Piles", 4.0, 1.4), ("Candles", 2.0, 0.8), ("Scholar's Desk", 0.6, 3.0), ("Chair", 1.0, 1.0), ("Orrery", 0.3, 3.0), ("Lectern", 0.5, 2.0)];
const EXECUTION: &[Pick] = &[("Gallows", 0.4, 6.5), ("Execution Block", 1.0, 2.5), ("Breaking Wheel", 0.8, 3.5), ("Stocks", 1.0, 2.5), ("Torch Stand", 1.0, 3.0), ("Grave Mound", 1.0, 2.2), ("Dead Tree", 0.5, 5.0)];
const SIEGE: &[Pick] = &[("Cannon", 1.0, 4.0), ("Weapon Rack", 1.0, 3.0), ("Crate", 2.0, 1.1), ("Barrel", 1.5, 1.0), ("Standard", 1.0, 3.5), ("Campfire", 0.6, 5.0), ("Armour Stand", 0.8, 2.0), ("Torch Stand", 1.0, 3.0)];

const LEDGE_CAMP: &[Pick] = &[("Tent", 1.2, 4.0), ("Bell Tent", 0.3, 6.5), ("Campfire", 0.8, 4.5), ("Hide Rack", 0.6, 3.0), ("Weapon Rack", 0.6, 2.8), ("Crate", 1.5, 1.1), ("Barrel", 1.2, 1.0), ("Sack Pile", 1.0, 1.2), ("Standard", 0.6, 3.5), ("Woodpile", 0.5, 2.0)];

const BATTLEFIELD: &[Pick] = &[("Sword Graves", 1.0, 4.0), ("Standard", 0.8, 3.5), ("Hand Cart", 0.4, 3.5), ("Rubble", 1.0, 2.0), ("Dead Tree", 0.4, 5.0), ("Crate", 0.5, 1.1), ("Barrel", 0.5, 1.0), ("Bramble", 0.8, 1.8)];
const CATHEDRAL_RUIN: &[Pick] = &[("Toppled Statue", 0.6, 4.0), ("Broken Column", 1.2, 3.5), ("Candles", 1.5, 0.8), ("Rubble", 1.5, 2.0), ("Pew", 1.0, 2.2), ("Hooded Statue", 0.4, 3.5), ("Masonry Pile", 1.0, 3.0)];

const CAVE_FLOOR: &[Pick] = &[("Stalagmites", 2.0, 2.6), ("Glowing Crystals", 0.8, 3.0), ("Giant Mushrooms", 0.7, 3.5), ("Rubble", 1.2, 2.0), ("Masonry Pile", 0.3, 3.0)];

pub const SETS: [(&str, &[Pick], usize); 14] = [
    ("Scatter: Graveyard", GRAVEYARD, 14),
    ("Scatter: Ruin Debris", RUIN, 10),
    ("Scatter: Storeroom", STOREROOM, 14),
    ("Scatter: War Camp", CAMP, 11),
    ("Scatter: Forest Floor", FOREST, 14),
    ("Scatter: Candles", CANDLES, 12),
    ("Scatter: Village Yard", YARD, 12),
    ("Scatter: Library", LIBRARY, 10),
    ("Scatter: Execution Ground", EXECUTION, 8),
    ("Scatter: Siege Line", SIEGE, 11),
    ("Scatter: Ledge Camp", LEDGE_CAMP, 12),
    ("Scatter: Battlefield", BATTLEFIELD, 10),
    ("Scatter: Cathedral Ruin", CATHEDRAL_RUIN, 10),
    ("Scatter: Cave Floor", CAVE_FLOOR, 9),
];

fn rnd(seed: u32, i: u32) -> f32 {
    super::mesh::rnd(seed, i)
}

/// Fills a disc of `radius` m round `center` with the named set. Spots are tried in a
/// jittered spiral; each needs flat-ish ground with headroom and a set spacing from the
/// pieces already placed.
pub fn scatter(w: &World, center: Vec3, name: &str, radius: f32, seed: u32) -> Vec<Piece> {
    let Some(&(_, picks, count)) = SETS.iter().find(|s| s.0 == name) else { return Vec::new() };
    let total: f32 = picks.iter().map(|p| p.1).sum();
    let want = ((count as f32) * (radius / 6.0).powi(2)).round().clamp(3.0, 60.0) as usize;
    let mut out: Vec<Piece> = Vec::new();
    let mut taken: Vec<(Vec2, f32)> = Vec::new();
    let solid = |p: Vec3| w.solid(IVec3::new((p.x / VOXEL).floor() as i32, (p.y / VOXEL).floor() as i32, (p.z / VOXEL).floor() as i32));
    for k in 0..(want as u32 * 12) {
        if out.len() >= want {
            break;
        }
        // choose a piece by weight
        let mut r = rnd(seed, k * 7) * total;
        let pick = picks.iter().find(|p| {
            r -= p.1;
            r <= 0.0
        });
        let Some(&(piece_name, _, spacing)) = pick.or(picks.last()) else { break };
        let Some(d) = def(piece_name) else { continue };
        // a spot in the disc (sqrt for even density)
        let a = rnd(seed, k * 7 + 1) * std::f32::consts::TAU;
        let rr = rnd(seed, k * 7 + 2).sqrt() * radius;
        let xz = Vec2::new(center.x + a.cos() * rr, center.z + a.sin() * rr);
        if taken.iter().any(|(q, s)| q.distance(xz) < (s + spacing) * 0.5) {
            continue;
        }
        let g = trace::ground_at(w, xz.x, xz.y, center.y + 2.0);
        if (g - center.y).abs() > 3.0 {
            continue;
        }
        // flat enough and open overhead
        let slope = [Vec2::X, Vec2::Y, -Vec2::X, -Vec2::Y].iter().map(|o| (trace::ground_at(w, xz.x + o.x * 0.6, xz.y + o.y * 0.6, g + 1.0) - g).abs()).fold(0.0f32, f32::max);
        if slope > 0.45 {
            continue;
        }
        let at = Vec3::new(xz.x, g, xz.y);
        // clear of walls: the spot and a ring round it (the piece's own footprint)
        let clear = (spacing * 0.35).max(0.35);
        let blocked = [0.4f32, 1.1, 1.8].iter().any(|h| {
            let c = at + Vec3::Y * *h;
            // several distances, closer than a voxel apart, so a thin wall can't slip between them
            solid(c) || [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z].iter().any(|o| [0.2f32, 0.4, clear].iter().any(|d| solid(c + *o * *d)))
        });
        if blocked {
            continue;
        }
        let mut p = Piece {
            id: new_id(),
            def: d.name,
            pts: vec![at],
            scale: 0.85 + 0.3 * rnd(seed, k * 7 + 3),
            yaw: rnd(seed, k * 7 + 4) * std::f32::consts::TAU,
            seed: (seed ^ k.wrapping_mul(2654435761)) | 1,
            ruin: 0.2 + 0.4 * rnd(seed, k * 7 + 5),
            h: 4.0,
            ..Default::default()
        };
        // graveyards keep their stones roughly facing one way, in loose rows
        if name == "Scatter: Graveyard" && matches!(piece_name, "Gravestone" | "Wayside Cross" | "Ringed Cross" | "Grave Mound") {
            p.yaw = (seed % 4) as f32 * std::f32::consts::FRAC_PI_2 + (rnd(seed, k * 7 + 6) - 0.5) * 0.35;
        }
        if let Some(c) = trace::ceiling_above(w, at + Vec3::Y * 0.3, 8.0) {
            p.h = c - at.y;
        }
        ground_piece(w, &mut p);
        taken.push((xz, spacing));
        out.push(p);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voxel::{mats_of, Family, Vox};

    #[test]
    fn scatter_fills_open_ground_and_avoids_walls() {
        let mut w = World::default();
        let soil = Vox { mat: mats_of(Family::Terrain)[0], den: 255 };
        let stone = Vox { mat: mats_of(Family::Building)[0], den: 255 };
        for x in -30..30 {
            for z in -30..30 {
                w.set(IVec3::new(x, 0, z), soil);
            }
        }
        // a wall through the middle of the patch
        for z in -30..30 {
            for y in 1..8 {
                w.set(IVec3::new(0, y, z), stone);
            }
        }
        for (name, _, _) in SETS {
            let ps = scatter(&w, Vec3::new(0.0, 0.5, 0.0), name, 6.0, 9);
            assert!(ps.len() >= 3, "{name}: only {}", ps.len());
            // the wall is voxel column x = 0: metres 0.0..0.5
            for p in &ps {
                let q = p.pts[0];
                assert!(q.x < -0.3 || q.x > 0.8, "{name}: {} stands in or against the wall at {q:?}", p.def);
            }
            for (i, a) in ps.iter().enumerate() {
                for b in &ps[i + 1..] {
                    assert!(a.pts[0].distance(b.pts[0]) > 0.3, "{name}: pieces on top of each other");
                }
            }
        }
    }
}
