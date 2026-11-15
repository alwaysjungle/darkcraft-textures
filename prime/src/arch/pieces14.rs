//! Architecture piece generators, part 14: compound paths. One drag along the ground lays a
//! whole lane: paving, its edging, and the lights and furniture that line it.

use super::mesh::*;
use super::pieces::*;
use super::Piece;
use bevy::math::Vec3;

/// The path's centre line (the first `Piece::w` points when ground samples follow it).
pub(super) fn centre(p: &Piece) -> &[Vec3] {
    let n = p.w as usize;
    if n >= 2 && p.pts.len() == n * (1 + super::PATH_OFFSETS.len()) {
        &p.pts[..n]
    } else {
        &p.pts
    }
}

/// The ground height `d` metres to the side of centre point `i`, from the stored samples
/// (linear between the sampled offsets; the centre height without samples).
fn side_y(p: &Piece, i: usize, d: f32) -> Option<f32> {
    let n = p.w as usize;
    if n < 2 || p.pts.len() != n * (1 + super::PATH_OFFSETS.len()) {
        return None;
    }
    let mut cols: Vec<(f32, f32)> = vec![(0.0, p.pts[i].y)];
    for (k, off) in super::PATH_OFFSETS.iter().enumerate() {
        cols.push((*off, p.pts[n * (k + 1) + i].y));
    }
    cols.sort_by(|a, b| a.0.total_cmp(&b.0));
    let d = d.clamp(cols[0].0, cols[cols.len() - 1].0);
    for w in cols.windows(2) {
        if d >= w[0].0 && d <= w[1].0 {
            let t = (d - w[0].0) / (w[1].0 - w[0].0).max(1e-4);
            return Some(w[0].1 + (w[1].1 - w[0].1) * t);
        }
    }
    None
}

/// The path's centre line pushed sideways by `d` metres (mitred at the joints), standing on
/// the sampled ground where the piece carries samples.
pub(super) fn offset(p: &Piece, d: f32) -> Vec<Vec3> {
    let pts = centre(p);
    let n = pts.len();
    (0..n)
        .map(|i| {
            let dir = |a: Vec3, b: Vec3| {
                let v = Vec3::new(b.x - a.x, 0.0, b.z - a.z).normalize_or(Vec3::X);
                Vec3::new(-v.z, 0.0, v.x)
            };
            let o = if i == 0 {
                dir(pts[0], pts[1])
            } else if i == n - 1 {
                dir(pts[n - 2], pts[n - 1])
            } else {
                let (a, b) = (dir(pts[i - 1], pts[i]), dir(pts[i], pts[i + 1]));
                let m = (a + b).normalize_or(a);
                m / m.dot(a).max(0.5)
            };
            let mut q = pts[i] + o * d;
            if let Some(y) = side_y(p, i, d) {
                q.y = y;
            }
            q
        })
        .collect()
}

/// Points every `step` metres along the path (with their side normal), skipping the ends.
pub(super) fn every(pts: &[Vec3], step: f32) -> Vec<(Vec3, Vec3)> {
    let mut out = Vec::new();
    let mut acc = step * 0.5;
    for w in pts.windows(2) {
        let v = w[1] - w[0];
        let len = Vec3::new(v.x, 0.0, v.z).length();
        if len < 1e-3 {
            continue;
        }
        let side = Vec3::new(-v.z, 0.0, v.x) / len;
        while acc < len {
            out.push((w[0] + v * (acc / len), side));
            acc += step;
        }
        acc -= len;
    }
    out
}

/// A sub-piece of the path at `pts`: the path's own material, or, with `as_def`, that
/// piece's first material (lamp posts stay iron on a stone lane).
/// A point `d` metres beside path point `q` (side normal `n`), on the sampled ground.
pub(super) fn ground_beside(p: &Piece, q: Vec3, n: Vec3, d: f32) -> Vec3 {
    let c = centre(p);
    let i = (0..c.len()).min_by(|&a, &b| c[a].distance_squared(q).total_cmp(&c[b].distance_squared(q))).unwrap_or(0);
    let mut at = q + n * d;
    if let Some(y) = side_y(p, i, d) {
        // blend from the centre's height toward the sampled side height
        at.y = y + (q.y - c[i].y);
    }
    at
}

pub(super) fn sub(p: &Piece, as_def: Option<&str>, pts: Vec<Vec3>, seed: u32) -> Piece {
    let mut q = p.clone();
    q.pts = pts;
    q.seed = p.seed ^ seed;
    if let Some(d) = as_def.and_then(super::def) {
        q.def = d.name;
        q.mat = 0;
    }
    q
}

/// Lamp-lit lane: flagstones between kerbs, lamp posts every ~10 m on alternate sides.
pub fn lamp_lane(p: &Piece, m: &mut Mb) {
    if centre(p).len() < 2 {
        return;
    }
    super::pieces2::flagstones(&sub(p, None, offset(p, 0.0), 1), m);
    for side in [-1.0f32, 1.0] {
        super::pieces2::curb(&sub(p, None, offset(p, side * 0.95), 2 + side as u32), m);
    }
    for (k, (q, n)) in every(&offset(p, 0.0), 10.0).into_iter().enumerate() {
        let side = if k % 2 == 0 { 1.0 } else { -1.0 };
        let at = ground_beside(p, q, n, side * 1.45);
        let lp = sub(p, Some("Lamp Post"), vec![at], 10 + k as u32);
        super::pieces2::lamp_post(&lp, m);
    }
}

/// Graveyard path: mossy flagstones, a low iron railing either side, grave lanterns.
pub fn graveyard_path(p: &Piece, m: &mut Mb) {
    if centre(p).len() < 2 {
        return;
    }
    let mut flags = sub(p, None, offset(p, 0.0), 1);
    flags.ruin = flags.ruin.max(0.25);
    super::pieces2::flagstones(&flags, m);
    for side in [-1.0f32, 1.0] {
        let rail = offset(p, side * 1.15);
        for (i, w) in rail.windows(2).enumerate() {
            let r = sub(p, Some("Iron Railing"), vec![w[0], w[1]], 20 + i as u32 * 2 + (side > 0.0) as u32);
            // a low railing: the iron railing generator, squashed to knee height
            let before = m.md.pos.len();
            iron_railing(&r, m);
            let base = (w[0].y + w[1].y) * 0.5;
            for v in &mut m.md.pos[before..] {
                v[1] = base + (v[1] - base) * 0.62;
            }
        }
    }
    for (k, (q, n)) in every(&offset(p, 0.0), 8.0).into_iter().enumerate() {
        let side = if k % 2 == 0 { 1.0 } else { -1.0 };
        let at = ground_beside(p, q, n, side * 1.75);
        let gl = sub(p, Some("Grave Lantern"), vec![at], 40 + k as u32);
        super::pieces9::grave_lantern(&gl, m);
    }
}

/// Processional way: a wide paved approach between stone balustrades, torch stands at
/// intervals, for castle and cathedral approaches.
pub fn processional_way(p: &Piece, m: &mut Mb) {
    if centre(p).len() < 2 {
        return;
    }
    for side in [-0.78f32, 0.78] {
        super::pieces2::flagstones(&sub(p, None, offset(p, side), 3 + (side > 0.0) as u32), m);
    }
    for side in [-1.0f32, 1.0] {
        let rail = offset(p, side * 2.0);
        for (i, w) in rail.windows(2).enumerate() {
            let b = sub(p, Some("Stone Balustrade"), vec![w[0] + Vec3::Y * 0.3, w[1] + Vec3::Y * 0.3], 60 + i as u32 * 2 + (side > 0.0) as u32);
            balustrade(&b, m);
        }
    }
    for (k, (q, n)) in every(&offset(p, 0.0), 9.0).into_iter().enumerate() {
        for side in [-1.0f32, 1.0] {
            let at = ground_beside(p, q, n, side * 1.55);
            let ts = sub(p, Some("Torch Stand"), vec![at], 80 + k as u32 * 2 + (side > 0.0) as u32);
            super::pieces5::torch_stand(&ts, m);
        }
    }
}
