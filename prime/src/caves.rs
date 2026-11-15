//! Caves, tunnels and crypts: path carving between two points.
//! Natural tunnels get noisy rock walls; mine tunnels a flat floor and round arch;
//! crypt corridors / vaults are carved and lined with masonry (walls, vault, floor).

use crate::noise::fbm3;
use crate::stamp::Edit;
use crate::voxel::{family, Family, Vox, World, AIR, VOXEL};
use bevy::math::{IVec3, Vec3};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PathStyle {
    Natural,
    Mine,
    Crypt,
    /// graded road: cuts and fills terrain to a smooth grade, gravel surface
    Road,
}

/// Signed distance (metres, negative inside) of the passage cross-section at `p`
/// for the segment a->b with half-width `r`.
fn passage_sdf(p: Vec3, a: Vec3, b: Vec3, r: f32, style: PathStyle, seed: u32) -> f32 {
    let ab = b - a;
    let t = if ab.length_squared() > 1e-6 { ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0) } else { 0.0 };
    let c = a + ab * t;
    let o = p - c;
    match style {
        PathStyle::Natural => {
            let n = fbm3(p.x * 0.45, p.y * 0.45, p.z * 0.45, 3, seed);
            o.length() - r * (0.9 + 0.35 * n)
        }
        // roads are graded by `road()`, not carved as passages
        PathStyle::Road => o.length() - r,
        PathStyle::Mine | PathStyle::Crypt => {
            // vertical stays vertical; lateral is the horizontal distance off the path line
            let dir = ab.normalize_or(Vec3::Z);
            let side = Vec3::new(-dir.z, 0.0, dir.x).normalize_or(Vec3::X);
            let lat = o.dot(side).abs();
            let oy = o.y;
            let floor = -r * 0.75;
            let ends = if t <= 0.0 || t >= 1.0 { o.dot(dir).abs() } else { 0.0 };
            let arch = if oy > 0.0 { (lat * lat + oy * oy).sqrt() - r } else { lat - r };
            arch.max(floor - oy).max(ends - 0.01)
        }
    }
}

/// Grades a road from a to b (surface points, metres) with half-width `r`: terrain above the
/// grade is cut, dips are filled, the shoulders blend back into the hillside, and the
/// running surface becomes gravel with earth verges.
pub fn road(w: &mut World, a: Vec3, b: Vec3, r: f32) -> Edit {
    road_with(w, a, b, r, 4)
}

/// `road` with a chosen running-surface material (4 gravel for roads, 2 earth for lanes).
/// a == b grades a flat disc of radius r (a village square).
pub fn road_with(w: &mut World, a: Vec3, b: Vec3, r: f32, surface: u8) -> Edit {
    road_span(w, a, b, r, surface, [true, true])
}

/// `road_with` for one span of a polyline: `caps` = whether it also grades the round end
/// beyond `a` / `b`. Inner spans leave the ends to their neighbours, so a span's end cap
/// (graded to its own end height) can't bury the next span's running surface on a slope.
pub fn road_span(w: &mut World, a: Vec3, b: Vec3, r: f32, surface: u8, caps: [bool; 2]) -> Edit {
    let mut undo = Edit::new();
    let pad = r + 3.0;
    let lo = ((a.min(b) - Vec3::new(pad, 6.0, pad)) / VOXEL).floor().as_ivec3();
    let hi = ((a.max(b) + Vec3::new(pad, 6.0, pad)) / VOXEL).ceil().as_ivec3();
    w.ensure(lo, hi);
    let ab = Vec3::new(b.x - a.x, 0.0, b.z - a.z);
    let len2 = ab.length_squared().max(1e-6);
    let mut writes: Vec<(IVec3, Vox)> = Vec::new();
    for z in lo.z..=hi.z {
        for x in lo.x..=hi.x {
            let pm = Vec3::new((x as f32 + 0.5) * VOXEL, 0.0, (z as f32 + 0.5) * VOXEL);
            let t = (pm - Vec3::new(a.x, 0.0, a.z)).dot(ab) / len2;
            if (t < 0.0 && !caps[0]) || (t > 1.0 && !caps[1]) {
                continue;
            }
            let t = t.clamp(0.0, 1.0);
            let c = Vec3::new(a.x, 0.0, a.z) + ab * t;
            let lat = pm.distance(c);
            let wgt = 1.0 - ((lat - r) / 2.5).clamp(0.0, 1.0);
            if wgt <= 0.0 {
                continue;
            }
            let grade = a.y + (b.y - a.y) * t - 0.05;
            for y in lo.y.max(0)..=hi.y {
                let p = IVec3::new(x, y, z);
                let old = w.get(p);
                if family(old.mat) == Family::Building && old.solid() {
                    continue;
                }
                let yc = (y as f32 + 0.5) * VOXEL;
                let target = (0.5 + (grade - yc) / VOXEL).clamp(0.0, 1.0) * 255.0;
                let cur = if family(old.mat) == Family::Terrain { old.den as f32 } else { 0.0 };
                let den = (cur + (target - cur) * wgt).round().clamp(0.0, 255.0) as u8;
                let depth = grade - yc;
                let mat = if depth < 0.6 && lat < r * 0.85 {
                    surface // running surface
                } else if family(old.mat) == Family::Terrain && old.den > 0 {
                    old.mat
                } else {
                    2 // earth fill
                };
                let new = if den < 6 { AIR } else { Vox { mat, den } };
                if new != old {
                    writes.push((p, new));
                }
            }
        }
    }
    for (p, v) in writes {
        undo.push((p, w.set(p, v)));
    }
    undo
}

/// Carves the passage a->b (metres). Crypt style lines it with `lining` masonry.
pub fn carve(w: &mut World, a: Vec3, b: Vec3, r: f32, style: PathStyle, lining: u8, seed: u32) -> Edit {
    let mut undo = Edit::new();
    let thick = if style == PathStyle::Crypt { 0.55 } else { 0.0 };
    let pad = r * 1.4 + thick + 1.0;
    let lo = ((a.min(b) - Vec3::splat(pad)) / VOXEL).floor().as_ivec3();
    let hi = ((a.max(b) + Vec3::splat(pad)) / VOXEL).ceil().as_ivec3();
    // read the generated terrain, not the coarse fallback of unloaded chunks
    w.ensure(lo, hi);
    let mut writes: Vec<(IVec3, Vox)> = Vec::new();
    for z in lo.z..=hi.z {
        for y in lo.y.max(0)..=hi.y {
            for x in lo.x..=hi.x {
                let p = IVec3::new(x, y, z);
                let pm = (p.as_vec3() + 0.5) * VOXEL;
                let sdf = passage_sdf(pm, a, b, r, style, seed);
                let old = w.get(p);
                if sdf < 0.0 {
                    // inside the passage: open it (smoothly for natural rock)
                    let new = if style == PathStyle::Natural && family(old.mat) == Family::Terrain {
                        let keep = (0.5 + sdf / VOXEL).clamp(0.0, 1.0);
                        let den = (old.den as f32).min(keep * 255.0) as u8;
                        if den < 8 { AIR } else { Vox { mat: old.mat, den } }
                    } else {
                        AIR
                    };
                    if new != old {
                        writes.push((p, new));
                    }
                } else if thick > 0.0 && sdf < thick && old.den == 255 {
                    // crypt lining: masonry replaces the rock around the carved space
                    // (never builds walls in open air, so it opens as a doorway)
                    let new = Vox { mat: lining, den: 255 };
                    if new != old {
                        writes.push((p, new));
                    }
                }
            }
        }
    }
    for (p, v) in writes {
        undo.push((p, w.set(p, v)));
    }
    // a carve can leave single voxels or thin flaps of rock hanging in the air: drop them
    drop_floaters(w, lo, hi, 600, &mut undo);
    undo
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voxel::{AIR, CS};
    use std::sync::Arc;

    /// Floating rock bits inside a carve box go; ground reaching the box faces stays.
    #[test]
    fn floaters_are_dropped() {
        let mut w = World::default();
        let rock = Vox { mat: crate::voxel::mats_of(Family::Terrain)[0], den: 255 };
        let stone = Vox { mat: crate::voxel::mats_of(Family::Building)[0], den: 255 };
        for x in 0..20 {
            for z in 0..20 {
                for y in 0..4 {
                    w.set(IVec3::new(x, y, z), rock);
                }
            }
        }
        // a 2-voxel shard in the air, and one stuck to a lining block
        w.set(IVec3::new(8, 9, 8), rock);
        w.set(IVec3::new(8, 10, 8), rock);
        w.set(IVec3::new(14, 9, 14), stone);
        w.set(IVec3::new(15, 9, 14), rock);
        let mut undo = Edit::new();
        let n = drop_floaters(&mut w, IVec3::new(0, 0, 0), IVec3::new(19, 15, 19), 600, &mut undo);
        assert_eq!(n, 3);
        assert!(!w.get(IVec3::new(8, 9, 8)).solid() && !w.get(IVec3::new(15, 9, 14)).solid());
        assert!(w.get(IVec3::new(5, 2, 5)).solid() && w.get(IVec3::new(14, 9, 14)).solid());
        let _ = AIR;
    }

    /// Carving into unloaded ground must read the generated terrain, not the coarse fallback
    /// (that left generated rock inside the crypt mouth and lining hanging in thin air).
    #[test]
    fn carve_reads_generated_terrain() {
        let g = Arc::new(crate::worldgen::Gen::new(256.0, 64.0, 3));
        let mut w = World { base: Some(g.clone()), ..Default::default() };
        let (x, z) = (128.0, 128.0);
        let a = Vec3::new(x, g.height(x, z) - 0.5, z);
        let b = a + Vec3::new(12.0, -1.5, 3.0);
        carve(&mut w, a, b, 2.0, PathStyle::Crypt, 11, 7);
        let lo = ((a.min(b) - Vec3::splat(3.0)) / VOXEL).floor().as_ivec3();
        let hi = ((a.max(b) + Vec3::splat(3.0)) / VOXEL).ceil().as_ivec3();
        let mut left = 0;
        for zz in lo.z..=hi.z {
            for yy in lo.y.max(0)..=hi.y {
                for xx in lo.x..=hi.x {
                    let p = IVec3::new(xx, yy, zz);
                    if passage_sdf((p.as_vec3() + 0.5) * VOXEL, a, b, 2.0, PathStyle::Crypt, 7) < 0.0 && w.get(p).den > 0 {
                        left += 1;
                    }
                }
            }
        }
        assert_eq!(left, 0, "generated voxels left inside the carved passage");
    }

    /// Chunks known to be empty read as air (not the coarse field), and solidity edits are
    /// reported once per chunk for the neighbour sky refresh.
    #[test]
    fn empty_chunks_and_sky_edits() {
        let g = Arc::new(crate::worldgen::Gen::new(256.0, 64.0, 3));
        let mut w = World { base: Some(g), ..Default::default() };
        let p = IVec3::new(256, -3, 256);
        assert!(w.get(p).solid(), "below the world floor the fallback is rock");
        w.empty.insert(p.div_euclid(IVec3::splat(CS)));
        assert!(w.get(p) == AIR);
        let mut v = World::default();
        let q = IVec3::new(40, 5, 40);
        v.set(q, Vox { mat: 11, den: 255 });
        v.set(q + IVec3::X, Vox { mat: 11, den: 255 });
        v.set(q + IVec3::X, Vox { mat: 12, den: 255 });
        assert_eq!(v.take_sky_edits(), vec![q.div_euclid(IVec3::splat(CS))]);
        assert!(v.take_sky_edits().is_empty());
        v.set(q, AIR);
        assert_eq!(v.take_sky_edits().len(), 1);
    }
}

/// Removes small terrain fragments left floating in [lo, hi]: solid terrain components that
/// don't reach the box's faces and have at most `max` voxels (bits stuck to a lining go too).
/// Removed voxels are recorded in `undo`.
pub fn drop_floaters(w: &mut World, lo: IVec3, hi: IVec3, max: usize, undo: &mut Edit) -> usize {
    use std::collections::{HashSet, VecDeque};
    let terrain = |w: &World, p: IVec3| {
        let v = w.get(p);
        v.solid() && family(v.mat) == Family::Terrain
    };
    let mut seen: HashSet<IVec3> = HashSet::new();
    let mut removed = 0;
    for z in lo.z..=hi.z {
        for y in lo.y..=hi.y {
            for x in lo.x..=hi.x {
                let p0 = IVec3::new(x, y, z);
                if seen.contains(&p0) || !terrain(w, p0) {
                    continue;
                }
                let mut comp = vec![p0];
                let mut q = VecDeque::from([p0]);
                seen.insert(p0);
                let mut anchored = false;
                while let Some(p) = q.pop_front() {
                    if p.x <= lo.x || p.y <= lo.y || p.z <= lo.z || p.x >= hi.x || p.y >= hi.y || p.z >= hi.z {
                        anchored = true;
                    }
                    for d in [IVec3::X, IVec3::NEG_X, IVec3::Y, IVec3::NEG_Y, IVec3::Z, IVec3::NEG_Z] {
                        let n = p + d;
                        let inside = n.cmpge(lo).all() && n.cmple(hi).all();
                        if inside && !seen.contains(&n) && terrain(w, n) {
                            seen.insert(n);
                            q.push_back(n);
                            comp.push(n);
                        }
                    }
                    if comp.len() > max {
                        anchored = true;
                    }
                }
                if !anchored {
                    for p in comp {
                        undo.push((p, w.set(p, AIR)));
                        removed += 1;
                    }
                }
            }
        }
    }
    removed
}
