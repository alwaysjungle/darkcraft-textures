//! Reading the voxel world for smart placement: wall runs for trims (with corners, stopping at
//! doorways), wall-top outlines for parapets, rooms under a ceiling, openings in a wall,
//! outside corners for quoins, and ground heights for runs that follow the terrain.

use crate::blueprint::{ground_y, surface_m};
use crate::voxel::{World, VOXEL};
use bevy::math::{IVec3, Vec3};
use std::collections::{HashMap, HashSet, VecDeque};

fn hz(v: IVec3) -> IVec3 {
    IVec3::new(v.x, 0, v.z)
}

/// Smooth ground height (m) under (x, z), searching from `near_y` (m).
pub fn ground_at(w: &World, x: f32, z: f32, near_y: f32) -> f32 {
    let (vx, vz) = ((x / VOXEL).floor() as i32, (z / VOXEL).floor() as i32);
    surface_m(w, vx, vz, (near_y / VOXEL).floor() as i32)
}

/// Lowest ground (m) under a footprint of radius `r` around `p`: floor pieces settle to it so
/// they sit planted in a slope instead of floating over its low side.
pub fn settle(w: &World, p: Vec3, r: f32) -> Vec3 {
    let near = p.y + 1.0;
    let mut y = ground_at(w, p.x, p.z, near);
    for k in 0..8 {
        let a = k as f32 / 8.0 * std::f32::consts::TAU;
        let g = ground_at(w, p.x + a.cos() * r, p.z + a.sin() * r, near);
        if (g - y).abs() < 1.5 {
            y = y.min(g);
        }
    }
    Vec3::new(p.x, y, p.z)
}

/// Floor row (first air cell above solid) at or below the air cell `a`.
pub fn floor_row(w: &World, a: IVec3) -> i32 {
    ground_y(w, a.x, a.z, a.y)
}

/// Height (m) of the first solid voxel above `p` (m) within `max` m, if any.
pub fn ceiling_above(w: &World, p: Vec3, max: f32) -> Option<f32> {
    let (x, z) = ((p.x / VOXEL).floor() as i32, (p.z / VOXEL).floor() as i32);
    let y0 = (p.y / VOXEL).floor() as i32 + 1;
    let n = (max / VOXEL) as i32;
    (y0..y0 + n).find(|&y| w.solid(IVec3::new(x, y, z))).map(|y| y as f32 * VOXEL)
}

/// Where a trim sits on the wall.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TrimAt {
    /// on the floor in front of the wall (baseboards, plinths, wainscot, chair rails)
    Floor,
    /// under the ceiling in front of the wall (crown mouldings, cornices)
    Ceiling,
    /// at the aimed height, snapped to the voxel grid (string courses)
    Aim,
    /// at the top of the wall (exterior cornices, corbel tables)
    WallTop,
}

/// A traced trim run: corner points on the wall face at the trim's base height, ordered so the
/// out normal (into the room) of each segment is `dir x Y`.
pub struct Run {
    pub pts: Vec<Vec3>,
    pub closed: bool,
}

/// Follow the wall face hit at voxel `hit` (face normal `n`, horizontal) at the height `at`
/// asks for, both ways, turning at inside corners and at long outside corners, stopping at
/// doorways, floor steps and after `max` voxels.
pub fn trim_run(w: &World, hit: IVec3, n: IVec3, at: TrimAt, aim_y: f32, max: usize) -> Option<Run> {
    if n.y != 0 {
        return None;
    }
    let air = hit + n;
    let (row, base_y) = match at {
        TrimAt::Floor => {
            let r = floor_row(w, air);
            (r, r as f32 * VOXEL)
        }
        TrimAt::Ceiling => {
            let mut y = air.y;
            let mut k = 0;
            while !w.solid(IVec3::new(air.x, y + 1, air.z)) && k < 40 {
                y += 1;
                k += 1;
            }
            if k >= 40 {
                return None;
            }
            (y, (y + 1) as f32 * VOXEL)
        }
        TrimAt::Aim => {
            let r = (aim_y / VOXEL).round() as i32;
            (r, r as f32 * VOXEL)
        }
        TrimAt::WallTop => {
            let mut y = hit.y;
            let mut k = 0;
            while w.solid(IVec3::new(hit.x, y + 1, hit.z)) && !w.solid(IVec3::new(air.x, y + 1, air.z)) && k < 80 {
                y += 1;
                k += 1;
            }
            (y, (y + 1) as f32 * VOXEL)
        }
    };
    // the row the wall is tested on (for Aim the voxel just under the line)
    let test_row = match at {
        TrimAt::Aim => row - 1,
        _ => row,
    };
    let c0 = IVec3::new(hit.x, test_row, hit.z);
    if !w.solid(c0) || w.solid(c0 + n) {
        return None;
    }
    // the wall must stand in front of real room space for floor / ceiling trims
    let ok_air = |a: IVec3| -> bool {
        if w.solid(a) {
            return false;
        }
        match at {
            TrimAt::Floor => w.solid(a - IVec3::Y),
            TrimAt::Ceiling => w.solid(a + IVec3::Y),
            _ => true,
        }
    };
    let tall = |p: IVec3| -> bool {
        match at {
            TrimAt::Floor => w.solid(p + IVec3::Y),
            TrimAt::Ceiling => w.solid(p - IVec3::Y),
            _ => true,
        }
    };
    let corner = |c: IVec3, n: IVec3, d: IVec3| -> Vec3 {
        let p = c.as_vec3() + Vec3::splat(0.5) + n.as_vec3() * 0.5 + d.as_vec3() * 0.5;
        Vec3::new(p.x * VOXEL, base_y, p.z * VOXEL)
    };
    let clear_up = |p: IVec3| -> i32 { (0..40).take_while(|&k| !w.solid(p + IVec3::Y * k)).count() as i32 };
    // does the wall run on for at least `k` voxels from c along d (face n)?
    let runs_on = |c: IVec3, n: IVec3, d: IVec3, k: i32| -> bool {
        (1..=k).all(|i| {
            let q = c + d * i;
            w.solid(q) && !w.solid(q + n)
        })
    };
    // a run that passes into a lower space (a door flush with the wall line) has left the
    // room: floor-level runs stop there
    let h0 = clear_up(c0 + n);
    let lower = |a: IVec3| -> bool { matches!(at, TrimAt::Floor | TrimAt::Aim) && clear_up(a) + 2 <= h0 };
    let walk = |d0: IVec3| -> (Vec<Vec3>, bool) {
        let (mut c, mut nn, mut d) = (c0, n, d0);
        let mut pts = Vec::new();
        for _ in 0..max {
            let c1 = c + d;
            let a1 = c1 + nn;
            if w.solid(a1) {
                if !tall(a1) {
                    pts.push(corner(c, nn, d));
                    return (pts, false);
                }
                // inside corner: the wall turns toward the room
                pts.push(corner(c, nn, d));
                c = a1;
                let t = nn;
                nn = -d;
                d = t;
            } else if !w.solid(c1) {
                // outside corner: a return (L rooms, building corners) turns the corner, but a
                // door or window - its head lower than the room's clear height - ends the run,
                // however thick the wall
                let doorway = clear_up(c1) + 2 <= clear_up(c + nn);
                if doorway || !runs_on(c, d, -nn, 2) {
                    pts.push(corner(c, nn, d));
                    return (pts, false);
                }
                pts.push(corner(c, nn, d));
                let t = d;
                d = -nn;
                nn = t;
            } else {
                if !ok_air(a1) || lower(a1) {
                    pts.push(corner(c, nn, d));
                    return (pts, false);
                }
                c = c1;
            }
            if c == c0 && nn == n && d == d0 {
                return (pts, true);
            }
        }
        pts.push(corner(c, nn, d));
        (pts, false)
    };
    let dp = hz(IVec3::new(-n.z, 0, n.x)); // n x Y
    // the walk goes along n x Y, which puts each segment's out normal (dir x Y) into the wall;
    // runs are returned reversed so it faces the room, the side every trim profile builds on
    let (fwd, closed) = walk(dp);
    if closed {
        if fwd.len() < 3 {
            return None;
        }
        let mut pts = fwd;
        pts.reverse();
        return Some(Run { pts, closed: true });
    }
    let (back, _) = walk(-dp);
    let mut pts: Vec<Vec3> = back.into_iter().rev().collect();
    pts.extend(fwd);
    pts.dedup_by(|a, b| a.distance(*b) < 1e-3);
    if pts.len() < 2 {
        return None;
    }
    pts.reverse();
    Some(Run { pts, closed: false })
}

/// Outline of a wall top (or tower top): every top cell (solid, open above) connected to the
/// aimed one at the same level. Returns the run of drop edges (no taller wall beside them)
/// that passes nearest the aim point, simplified to straight stretches, ordered so `dir x Y`
/// points away from the wall top. Heights are the top surface.
pub fn top_outline(w: &World, hit: IVec3, aim: Vec3, max_cells: usize) -> Option<Run> {
    let y = hit.y;
    let top = |x: i32, z: i32| w.solid(IVec3::new(x, y, z)) && !w.solid(IVec3::new(x, y + 1, z));
    if !top(hit.x, hit.z) {
        return None;
    }
    let mut region: HashSet<(i32, i32)> = HashSet::new();
    let mut q = VecDeque::new();
    region.insert((hit.x, hit.z));
    q.push_back((hit.x, hit.z));
    while let Some((x, z)) = q.pop_front() {
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let p = (x + dx, z + dz);
            if !region.contains(&p) && top(p.0, p.1) {
                if region.len() >= max_cells {
                    return None;
                }
                region.insert(p);
                q.push_back(p);
            }
        }
    }
    // boundary edges, directed with the region on the left (seen from above: x right, z down
    // means left-hand = ... we only need consistency: out = dir x Y must point away)
    // edge from corner a to corner b (integer corners in voxel units)
    let mut next: HashMap<(i32, i32), Vec<((i32, i32), bool)>> = HashMap::new();
    // sorted: a HashSet's order changes from run to run, and with it the loops' start points
    let mut cells: Vec<(i32, i32)> = region.iter().copied().collect();
    cells.sort_unstable();
    for &(x, z) in &cells {
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            if region.contains(&(x + dx, z + dz)) {
                continue;
            }
            let wall = w.solid(IVec3::new(x + dx, y + 1, z + dz));
            // corners of the cell side facing (dx, dz), ordered so out = dir x Y = (dx, dz)
            // dir x Y = (-d.z, 0, d.x)... for out (dx,dz) we need dir = (dz, -dx)... (see test)
            let (ax, az, bx, bz) = match (dx, dz) {
                (1, 0) => (x + 1, z + 1, x + 1, z),
                (-1, 0) => (x, z, x, z + 1),
                (0, 1) => (x, z + 1, x + 1, z + 1),
                _ => (x + 1, z, x, z),
            };
            next.entry((ax, az)).or_default().push(((bx, bz), !wall));
        }
    }
    // chain edges into loops
    let mut used: HashSet<((i32, i32), (i32, i32))> = HashSet::new();
    let mut loops: Vec<Vec<((i32, i32), bool)>> = Vec::new();
    let mut starts: Vec<(i32, i32)> = next.keys().copied().collect();
    starts.sort_unstable();
    for s in starts {
        let Some(list) = next.get(&s) else { continue };
        for &(b0, _) in list.clone().iter() {
            if used.contains(&(s, b0)) {
                continue;
            }
            let mut lp: Vec<((i32, i32), bool)> = Vec::new();
            let (mut a, mut b) = (s, b0);
            loop {
                used.insert((a, b));
                let drop = next[&a].iter().find(|e| e.0 == b).map(|e| e.1).unwrap_or(false);
                lp.push((a, drop));
                // continue from b: prefer the turn that keeps the region on the same side
                let Some(cands) = next.get(&b) else { break };
                let fresh: Vec<_> = cands.iter().filter(|e| !used.contains(&(b, e.0))).collect();
                if fresh.is_empty() {
                    break;
                }
                let d0 = (b.0 - a.0, b.1 - a.1);
                // at a pinch point take the sharpest right turn (keeps loops simple)
                let pick = fresh
                    .iter()
                    .max_by_key(|e| {
                        let d1 = (e.0 .0 - b.0, e.0 .1 - b.1);
                        let cross = d0.0 * d1.1 - d0.1 * d1.0;
                        let dot = d0.0 * d1.0 + d0.1 * d1.1;
                        cross * 4 + dot
                    })
                    .unwrap();
                a = b;
                b = pick.0;
                if a == s && b == b0 {
                    break;
                }
            }
            if lp.len() >= 4 {
                loops.push(lp);
            }
        }
    }
    let aim_v = (aim.x / VOXEL, aim.z / VOXEL);
    // nearest drop edge to the aim
    let mut best: Option<(usize, usize, f32)> = None;
    for (li, lp) in loops.iter().enumerate() {
        for (ei, e) in lp.iter().enumerate() {
            if !e.1 {
                continue;
            }
            let b = lp[(ei + 1) % lp.len()].0;
            let mx = (e.0 .0 + b.0) as f32 * 0.5 - aim_v.0;
            let mz = (e.0 .1 + b.1) as f32 * 0.5 - aim_v.1;
            let d = mx * mx + mz * mz;
            if best.is_none_or(|bb| d < bb.2) {
                best = Some((li, ei, d));
            }
        }
    }
    let (li, ei, _) = best?;
    let lp = &loops[li];
    let k = lp.len();
    let all_drop = lp.iter().all(|e| e.1);
    let mut corners: Vec<(i32, i32)> = Vec::new();
    let closed;
    if all_drop {
        closed = true;
        corners.extend(lp.iter().map(|e| e.0));
    } else {
        closed = false;
        // walk back to the start of this drop run, then forward to its end
        let mut s = ei;
        while lp[(s + k - 1) % k].1 {
            s = (s + k - 1) % k;
        }
        let mut i = s;
        while lp[i].1 {
            corners.push(lp[i].0);
            i = (i + 1) % k;
            if i == s {
                break;
            }
        }
        corners.push(lp[i].0);
    }
    let pts: Vec<Vec3> = corners.iter().map(|c| Vec3::new(c.0 as f32, 0.0, c.1 as f32)).collect();
    let simp = simplify(&pts, closed, 0.75);
    let h = (y + 1) as f32 * VOXEL;
    let pts: Vec<Vec3> = simp.into_iter().map(|p| Vec3::new(p.x * VOXEL, h, p.z * VOXEL)).collect();
    if pts.len() < 2 {
        return None;
    }
    Some(Run { pts, closed })
}

/// Douglas-Peucker on the XZ plane (closed loops split at their two farthest points).
pub fn simplify(pts: &[Vec3], closed: bool, tol: f32) -> Vec<Vec3> {
    fn dp(p: &[Vec3], tol: f32, out: &mut Vec<Vec3>) {
        let (a, b) = (p[0], p[p.len() - 1]);
        let ab = Vec3::new(b.x - a.x, 0.0, b.z - a.z);
        let l = ab.length().max(1e-6);
        let mut far = (0, 0.0f32);
        for (i, q) in p.iter().enumerate().take(p.len() - 1).skip(1) {
            let aq = Vec3::new(q.x - a.x, 0.0, q.z - a.z);
            let d = ab.cross(aq).length() / l;
            if d > far.1 {
                far = (i, d);
            }
        }
        if far.1 > tol && far.0 > 0 {
            dp(&p[..=far.0], tol, out);
            out.pop();
            dp(&p[far.0..], tol, out);
        } else {
            out.push(a);
            out.push(b);
        }
    }
    if pts.len() < 3 {
        return pts.to_vec();
    }
    let mut out = Vec::new();
    if closed {
        // split at the point farthest from pts[0]
        let far = (1..pts.len()).max_by(|&i, &j| pts[i].distance_squared(pts[0]).total_cmp(&pts[j].distance_squared(pts[0]))).unwrap_or(1);
        let mut a: Vec<Vec3> = pts[..=far].to_vec();
        let mut b: Vec<Vec3> = pts[far..].to_vec();
        b.push(pts[0]);
        let mut oa = Vec::new();
        dp(&a, tol, &mut oa);
        let mut ob = Vec::new();
        dp(&b, tol, &mut ob);
        oa.pop();
        ob.pop();
        out.extend(oa);
        out.extend(ob);
        a.clear();
        b.clear();
    } else {
        dp(pts, tol, &mut out);
    }
    out.dedup_by(|a, b| a.distance(*b) < 1e-4);
    out
}

/// Bounds of a flooded cell set, ignoring narrow leaks: cells next to the region's edge are
/// eroded away (window slits, door passages through a wall), then the box grows back by one.
fn room_bounds(seen: &HashSet<(i32, i32)>) -> Option<(i32, i32, i32, i32)> {
    let inner = |c: &(i32, i32)| [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().all(|(dx, dz)| seen.contains(&(c.0 + dx, c.1 + dz)));
    let mut b: Option<(i32, i32, i32, i32)> = None;
    for c in seen.iter().filter(|c| inner(c)) {
        b = Some(match b {
            None => (c.0, c.0, c.1, c.1),
            Some((x0, x1, z0, z1)) => (x0.min(c.0), x1.max(c.0), z0.min(c.1), z1.max(c.1)),
        });
    }
    b.map(|(x0, x1, z0, z1)| (x0 - 1, x1 + 1, z0 - 1, z1 + 1))
}

/// The room under an aimed ceiling: cells open below a solid ceiling at the aimed level,
/// flooded from the aim. Returns (min corner, max corner) at ceiling height, and the floor
/// height under the aim.
pub fn ceiling_room(w: &World, hit: IVec3, max_cells: usize) -> Option<(Vec3, Vec3, f32)> {
    ceiling_room_in(w, hit, max_cells, None)
}

/// `ceiling_room` that fails if the room spills outside `bounds` (voxel x/z box): a room
/// that leaks out under an overhang isn't enclosed.
pub fn ceiling_room_in(w: &World, hit: IVec3, max_cells: usize, bounds: Option<(IVec3, IVec3)>) -> Option<(Vec3, Vec3, f32)> {
    let ya = hit.y - 1;
    let open = |x: i32, z: i32| !w.solid(IVec3::new(x, ya, z)) && w.solid(IVec3::new(x, ya + 1, z));
    if !open(hit.x, hit.z) {
        return None;
    }
    let mut seen: HashSet<(i32, i32)> = HashSet::new();
    let mut q = VecDeque::new();
    seen.insert((hit.x, hit.z));
    q.push_back((hit.x, hit.z));
    let (mut x0, mut x1, mut z0, mut z1) = (hit.x, hit.x, hit.z, hit.z);
    while let Some((x, z)) = q.pop_front() {
        x0 = x0.min(x);
        x1 = x1.max(x);
        z0 = z0.min(z);
        z1 = z1.max(z);
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let p = (x + dx, z + dz);
            if !seen.contains(&p) && open(p.0, p.1) {
                if seen.len() >= max_cells {
                    return None;
                }
                if let Some((lo, hi)) = bounds {
                    if p.0 < lo.x || p.0 > hi.x || p.1 < lo.z || p.1 > hi.z {
                        return None;
                    }
                }
                seen.insert(p);
                q.push_back(p);
            }
        }
    }
    let _ = (x0, x1, z0, z1);
    let (x0, x1, z0, z1) = room_bounds(&seen)?;
    let h = (ya + 1) as f32 * VOXEL;
    let floor = floor_row(w, IVec3::new(hit.x, ya, hit.z)) as f32 * VOXEL;
    Some((Vec3::new(x0 as f32 * VOXEL, h, z0 as f32 * VOXEL), Vec3::new((x1 + 1) as f32 * VOXEL, h, (z1 + 1) as f32 * VOXEL), floor))
}

/// The floor of the room the aim is in: open cells over a solid floor at the aimed level,
/// flooded from the aim. Returns (min corner, max corner) at floor height.
pub fn floor_room(w: &World, hit: IVec3, max_cells: usize) -> Option<(Vec3, Vec3)> {
    let ya = hit.y + 1;
    let open = |x: i32, z: i32| !w.solid(IVec3::new(x, ya, z)) && w.solid(IVec3::new(x, ya - 1, z));
    if !open(hit.x, hit.z) {
        return None;
    }
    let mut seen: HashSet<(i32, i32)> = HashSet::new();
    let mut q = VecDeque::new();
    seen.insert((hit.x, hit.z));
    q.push_back((hit.x, hit.z));
    let (mut x0, mut x1, mut z0, mut z1) = (hit.x, hit.x, hit.z, hit.z);
    while let Some((x, z)) = q.pop_front() {
        x0 = x0.min(x);
        x1 = x1.max(x);
        z0 = z0.min(z);
        z1 = z1.max(z);
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let p = (x + dx, z + dz);
            if !seen.contains(&p) && open(p.0, p.1) {
                if seen.len() >= max_cells {
                    return None;
                }
                seen.insert(p);
                q.push_back(p);
            }
        }
    }
    let _ = (x0, x1, z0, z1);
    let (x0, x1, z0, z1) = room_bounds(&seen)?;
    let h = ya as f32 * VOXEL;
    Some((Vec3::new(x0 as f32 * VOXEL, h, z0 as f32 * VOXEL), Vec3::new((x1 + 1) as f32 * VOXEL, h, (z1 + 1) as f32 * VOXEL)))
}

/// The floor of an open (roofless) room: floor cells flooded from `hit` (the floor voxel)
/// but kept inside the x/z box `clamp`, so doorways don't leak the flood outside. Returns
/// eroded bounds at floor height.
pub fn floor_room_clamped(w: &World, hit: IVec3, max_cells: usize, clamp: (IVec3, IVec3)) -> Option<(Vec3, Vec3)> {
    let ya = hit.y + 1;
    let (lo, hi) = clamp;
    let open = |x: i32, z: i32| x >= lo.x && x <= hi.x && z >= lo.z && z <= hi.z && !w.solid(IVec3::new(x, ya, z)) && w.solid(IVec3::new(x, ya - 1, z));
    if !open(hit.x, hit.z) {
        return None;
    }
    let mut seen: HashSet<(i32, i32)> = HashSet::new();
    let mut q = VecDeque::new();
    seen.insert((hit.x, hit.z));
    q.push_back((hit.x, hit.z));
    while let Some((x, z)) = q.pop_front() {
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let p = (x + dx, z + dz);
            if !seen.contains(&p) && open(p.0, p.1) {
                if seen.len() >= max_cells {
                    return None;
                }
                seen.insert(p);
                q.push_back(p);
            }
        }
    }
    let (x0, x1, z0, z1) = room_bounds(&seen)?;
    let h = ya as f32 * VOXEL;
    Some((Vec3::new(x0 as f32 * VOXEL, h, z0 as f32 * VOXEL), Vec3::new((x1 + 1) as f32 * VOXEL, h, (z1 + 1) as f32 * VOXEL)))
}

/// An opening (door, window, arch) in the wall next to the aimed face: the air cells inside
/// the wall's voxel layer, flooded from the air cell nearest the aim. Returns the opening's
/// lower and upper corners on the aimed face plane, the face normal, the along-wall axis
/// (lo -> hi) and the wall thickness (m).
pub fn opening(w: &World, hit: IVec3, n: IVec3, aim: Vec3) -> Option<(Vec3, Vec3, Vec3, f32)> {
    if n.y != 0 {
        return None;
    }
    let u = IVec3::new(-n.z, 0, n.x);
    let lim = 12;
    let at = |i: i32, j: i32| hit + u * i + IVec3::Y * j;
    // inside the opening: air in the wall layer with wall above (lintel) somewhere close
    let open = |i: i32, j: i32| !w.solid(at(i, j));
    // seed: nearest air cell in the layer around the aim
    let au = (aim / VOXEL - hit.as_vec3() - Vec3::splat(0.5)).dot(u.as_vec3());
    let av = aim.y / VOXEL - hit.y as f32 - 0.5;
    let mut seed = None;
    let mut bd = f32::MAX;
    for i in -6..=6 {
        for j in -6..=6 {
            if open(i, j) {
                let d = (i as f32 - au).powi(2) + (j as f32 - av).powi(2);
                if d < bd {
                    bd = d;
                    seed = Some((i, j));
                }
            }
        }
    }
    let s = seed?;
    let mut seen: HashSet<(i32, i32)> = HashSet::new();
    let mut q = VecDeque::new();
    seen.insert(s);
    q.push_back(s);
    let (mut i0, mut i1, mut j0, mut j1) = (s.0, s.0, s.1, s.1);
    while let Some((i, j)) = q.pop_front() {
        i0 = i0.min(i);
        i1 = i1.max(i);
        j0 = j0.min(j);
        j1 = j1.max(j);
        if i.abs() >= lim || j.abs() >= lim {
            return None; // leaks past the wall: not an opening
        }
        for (di, dj) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let p = (i + di, j + dj);
            if !seen.contains(&p) && open(p.0, p.1) {
                seen.insert(p);
                q.push_back(p);
            }
        }
    }
    // wall thickness beside the opening
    let side = at(i0 - 1, j0);
    let mut t = 0;
    while w.solid(side - n * t) && t < 8 {
        t += 1;
    }
    let face = hit.as_vec3() + Vec3::splat(0.5) + n.as_vec3() * 0.5;
    let uu = u.as_vec3();
    let base = face - uu * 0.5 - Vec3::Y * 0.5; // corner of cell (0, 0) on the face
    let lo = (base + uu * i0 as f32 + Vec3::Y * j0 as f32) * VOXEL;
    let hi = (base + uu * (i1 + 1) as f32 + Vec3::Y * (j1 + 1) as f32) * VOXEL;
    Some((lo, hi, uu, t.max(1) as f32 * VOXEL))
}

/// The outside vertical corner nearest the aimed face: (bottom, top) of the corner line, the
/// aimed face normal and the other face's normal.
pub fn outside_corner(w: &World, hit: IVec3, n: IVec3) -> Option<(Vec3, Vec3, Vec3, Vec3)> {
    if n.y != 0 {
        return None;
    }
    let u = IVec3::new(-n.z, 0, n.x);
    let mut best = None;
    for k in 0..6 {
        for s in [1, -1] {
            let c = hit + u * (k * s);
            let su = u * s;
            if best.is_none() && w.solid(c) && !w.solid(c + n) && !w.solid(c + su) && !w.solid(c + su + n) {
                best = Some((c, su));
            }
        }
    }
    let (c, su) = best?;
    let edge = |y: i32| {
        let p = IVec3::new(c.x, y, c.z);
        w.solid(p) && !w.solid(p + su) && !w.solid(p + n)
    };
    let (mut y0, mut y1) = (c.y, c.y);
    while edge(y0 - 1) && c.y - y0 < 120 {
        y0 -= 1;
    }
    while edge(y1 + 1) && y1 - c.y < 120 {
        y1 += 1;
    }
    let line = c.as_vec3() + Vec3::splat(0.5) + n.as_vec3() * 0.5 + su.as_vec3() * 0.5;
    let b = Vec3::new(line.x * VOXEL, y0 as f32 * VOXEL, line.z * VOXEL);
    let t = Vec3::new(line.x * VOXEL, (y1 + 1) as f32 * VOXEL, line.z * VOXEL);
    Some((b, t, n.as_vec3(), su.as_vec3()))
}

/// Vertical extent (floor m, top m) of a wall face around an aimed point: down to the floor in
/// front of it, up to where the wall or the room ends.
pub fn wall_span(w: &World, hit: IVec3, n: IVec3) -> (f32, f32) {
    let air = hit + n;
    let f = floor_row(w, air);
    let mut y = hit.y;
    let mut k = 0;
    while w.solid(IVec3::new(hit.x, y + 1, hit.z)) && !w.solid(IVec3::new(air.x, y + 1, air.z)) && k < 80 {
        y += 1;
        k += 1;
    }
    (f as f32 * VOXEL, (y + 1) as f32 * VOXEL)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voxel::Vox;

    /// A 8 x 8 m room inside 1 m walls, 4 m to the ceiling, a 2.5 m door through the east wall.
    fn room() -> World {
        let mut w = World::default();
        let s = Vox { mat: 11, den: 255 };
        for x in 0..20 {
            for z in 0..20 {
                w.set(IVec3::new(x, 0, z), s);
                w.set(IVec3::new(x, 9, z), s);
                for y in 1..9 {
                    if !(2..=17).contains(&x) || !(2..=17).contains(&z) {
                        w.set(IVec3::new(x, y, z), s);
                    }
                }
            }
        }
        for x in 18..20 {
            for z in 8..11 {
                for y in 1..6 {
                    w.set(IVec3::new(x, y, z), Vox::default());
                }
            }
        }
        w
    }

    #[test]
    fn trims_run_round_the_room_and_stop_at_doors() {
        let w = room();
        let r = trim_run(&w, IVec3::new(10, 3, 1), IVec3::new(0, 0, 1), TrimAt::Floor, 0.0, 400).expect("baseboard run");
        assert!(!r.closed, "the door must break the baseboard");
        for p in &r.pts {
            assert!(p.x >= 0.99 && p.x <= 9.01 && p.z >= 0.99 && p.z <= 9.01, "{p:?} left the room");
        }
        assert!(r.pts.len() >= 5, "should turn the room's corners: {:?}", r.pts);
        let c = trim_run(&w, IVec3::new(10, 8, 1), IVec3::new(0, 0, 1), TrimAt::Ceiling, 0.0, 400).expect("crown run");
        assert!(c.closed, "the crown moulding runs over the door and closes");
        assert_eq!(c.pts.len(), 4);
    }

    /// A trim's out normals face into the room, so profiles and hung rows sit in front of
    /// the wall rather than inside it.
    #[test]
    fn trim_normals_face_into_the_room() {
        let w = room();
        for (hit, at, aim) in [(IVec3::new(10, 3, 1), TrimAt::Floor, 0.0), (IVec3::new(10, 8, 1), TrimAt::Ceiling, 0.0), (IVec3::new(10, 4, 1), TrimAt::Aim, 1.6)] {
            let r = trim_run(&w, hit, IVec3::new(0, 0, 1), at, aim, 400).expect("run");
            let centre = r.pts.iter().fold(Vec3::ZERO, |a, q| a + *q) / r.pts.len() as f32;
            for sg in crate::arch::pieces::segs(&r.pts, r.closed) {
                let mid = (sg.a + sg.b) * 0.5;
                let inward = Vec3::new(centre.x - mid.x, 0.0, centre.z - mid.z);
                assert!(sg.o.dot(inward) > 0.0, "{at:?}: out normal {:?} at {mid:?} faces the wall (centre {centre:?})", sg.o);
            }
        }
    }
}
