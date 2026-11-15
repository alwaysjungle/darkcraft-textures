//! Architecture piece generators, part 3: tower roofs (spires, cones), connectors (ladders,
//! lifts, levers, walkways, rope bridges), crypt and church furnishing (sarcophagi, coffins,
//! altars, lecterns, pews, candelabra, thrones, bookshelves), and facade ornament (bells,
//! chimneys, gargoyles, heraldic shields, arrow loops, great doors).

use super::mesh::*;
use super::pieces::*;
use super::Piece;
use bevy::math::{Quat, Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const Y: Vec3 = Vec3::Y;
pub const TILE: u32 = 15;
pub const SLATE: u32 = 16;
pub const BRICK: u32 = 13;

fn centroid(pts: &[Vec3]) -> Vec3 {
    pts.iter().copied().sum::<Vec3>() / pts.len().max(1) as f32
}

// ---------------------------------------------------------------- tower roofs

/// Spire or conical roof over a closed tower-top outline: an eave ring, faceted roof faces up
/// to an apex (round towers read as cones, square ones as pyramids), an iron finial.
/// `steep` = height / mean radius.
pub fn spire(p: &Piece, m: &mut Mb, steep: f32) {
    if p.pts.len() < 3 {
        return;
    }
    // set back inside a parapet walk by `w` metres
    let c0 = centroid(&p.pts);
    let inset: Vec<Vec3> = p
        .pts
        .iter()
        .map(|q| {
            let d = Vec3::new(q.x - c0.x, 0.0, q.z - c0.z);
            *q - d.normalize_or_zero() * p.w.min(d.length() * 0.6)
        })
        .collect();
    let p = &Piece { pts: inset, ..p.clone() };
    let c = centroid(&p.pts);
    let rad = p.pts.iter().map(|q| Vec2::new(q.x - c.x, q.z - c.z).length()).sum::<f32>() / p.pts.len() as f32;
    let h = rad * steep * p.scale;
    let apex = c + Y * (h + 0.1);
    // eave: the outline pushed out 0.35 m and dropped a little
    let eave: Vec<Vec3> = p
        .pts
        .iter()
        .map(|q| {
            let d = Vec3::new(q.x - c.x, 0.0, q.z - c.z);
            *q + d.normalize_or_zero() * 0.35 - Y * 0.12
        })
        .collect();
    m.layer = ASHLAR;
    let o = outs(&p.pts, true);
    m.sweep(&p.pts, &o, &[[-0.3, -0.25], [0.12, -0.25], [0.2, -0.17], [0.2, -0.05], [-0.3, 0.05]], true, true, false);
    m.layer = p.layer();
    let n = eave.len();
    // subdivide each face so long round outlines stay smooth
    for i in 0..n {
        let (a, b) = (eave[i], eave[(i + 1) % n]);
        let fn_ = (b - a).cross(apex - a).normalize_or(Y);
        let fnrm = if fn_.y < 0.0 { -fn_ } else { fn_ };
        m.poly(&[a, b, apex], fnrm);
    }
    // close the underside of the eave
    m.fan(c + Y * 0.0 - Y * 0.12, &eave, -Y, true);
    m.layer = IRON;
    m.lathe(apex - Y * 0.15, Quat::IDENTITY, &[[0.06, 0.0], [0.08, 0.1], [0.04, 0.2], [0.12, 0.35], [0.13, 0.42], [0.06, 0.5], [0.02, 0.55], [0.02, 1.1], [0.05, 1.15], [0.0, 1.45]], 8);
    for k in 0..4 {
        let a = k as f32 * FRAC_PI_2;
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        m.tube(apex + Y * 0.85, apex + Y * 0.85 + d * 0.2, 0.012, 4);
    }
}

// ---------------------------------------------------------------- connectors

/// Ladder fixed to a wall, floor to top: two rails on stand-off brackets, rungs every 0.3 m.
pub fn ladder(p: &Piece, m: &mut Mb, iron: bool) {
    let (b, t) = (p.pts[0], p.pts[1]);
    let n = p.nrm;
    let u = Vec3::new(-n.z, 0.0, n.x);
    let h = (t.y - b.y + 0.9).max(1.0);
    m.layer = p.layer();
    let off = n * 0.18;
    for s in [-1.0f32, 1.0] {
        let a = b + u * (s * 0.24) + off;
        if iron {
            m.tube(a, a + Y * h, 0.02, 6);
        } else {
            m.beam(a, a + Y * h, 0.06, 0.09, 0.012);
        }
        let mut y = 0.6;
        while y < h - 0.3 {
            m.beam(a + Y * y - off, a + Y * y, 0.04, 0.05, 0.005);
            y += 1.6;
        }
    }
    let mut y = 0.3;
    let mut k = 0u32;
    while y < h - 0.1 {
        k += 1;
        if rnd(p.seed, k) < p.ruin * 0.25 {
            y += 0.3;
            continue;
        }
        let (l, r) = (b + off - u * 0.24 + Y * y, b + off + u * 0.24 + Y * y);
        if iron {
            m.tube(l, r, 0.016, 6);
        } else {
            m.tone = 0.38 + 0.2 * rnd(p.seed, 100 + k);
            m.beam(l, r, 0.05, 0.035, 0.006);
        }
        y += 0.3;
    }
    m.tone = 0.5;
    // rest ledges on long climbs: a timber landing beside the ladder every 6 m
    for y in ladder_ledges(h) {
        ledge(p, m, b, n, u, y);
    }
}

/// Heights (above the ladder foot) of the rest ledges on a climb of `h` metres.
pub fn ladder_ledges(h: f32) -> Vec<f32> {
    if h <= 7.5 {
        return Vec::new();
    }
    let n = ((h - 1.5) / 6.0).floor() as i32;
    (1..=n).map(|k| k as f32 * 6.0).filter(|y| *y < h - 1.5).collect()
}

/// Centre (at the plank top) of a ladder's rest ledge at height `y`.
pub fn ledge_centre(b: Vec3, n: Vec3, u: Vec3, y: f32) -> Vec3 {
    b + u * 0.95 + n * 0.6 + Y * (y + 0.05)
}

/// A cantilevered timber landing: planks on two raking brackets, a railing round the open sides.
fn ledge(p: &Piece, m: &mut Mb, b: Vec3, n: Vec3, u: Vec3, y: f32) {
    let c = ledge_centre(b, n, u, y);
    let rot = yaw_to(n);
    let (hw, hd) = (0.55, 0.55);
    m.layer = OAK;
    for k in 0..5 {
        let x = (k as f32 / 4.0 - 0.5) * 2.0 * (hw - 0.1);
        m.tone = 0.35 + 0.2 * rnd(p.seed, 600 + k);
        m.bx(c + u * x - Y * 0.025, Vec3::new(0.1, 0.025, hd), rot, 0.006);
    }
    m.layer = TIMBER;
    m.tone = 0.4;
    for sx in [-1.0f32, 1.0] {
        let along = u * (sx * (hw - 0.08));
        m.beam(c + along - n * hd - Y * 0.08, c + along + n * hd - Y * 0.08, 0.1, 0.12, 0.012);
        m.beam(c + along - n * hd - Y * 0.9, c + along + n * (hd - 0.1) - Y * 0.12, 0.08, 0.08, 0.01);
    }
    // railing: outer edge and the far side (the near side stays open to the ladder)
    let corners = [c - n * 0.0 + n * hd - u * hw, c + n * hd + u * hw, c - n * (hd - 0.05) + u * hw];
    for q in corners {
        m.beam(q, q + Y * 1.0, 0.07, 0.07, 0.008);
    }
    m.beam(corners[0] + Y * 0.95, corners[1] + Y * 0.95, 0.06, 0.07, 0.008);
    m.beam(corners[1] + Y * 0.95, corners[2] + Y * 0.95, 0.06, 0.07, 0.008);
    m.beam(corners[0] + Y * 0.5, corners[1] + Y * 0.5, 0.05, 0.05, 0.006);
    m.beam(corners[1] + Y * 0.5, corners[2] + Y * 0.5, 0.05, 0.05, 0.006);
    m.tone = 0.5;
}

/// Lift platform: a round stone disc in an iron ring, hung on four chains, a lever post.
pub fn lift(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let s = p.scale;
    let r = 1.5 * s;
    m.layer = p.layer();
    // the deck stands 2 cm proud of the floor it is set in (flush, it z-fought with it)
    m.lathe(q, Quat::IDENTITY, &[[r - 0.05, -0.3], [r, -0.25], [r, 0.02], [0.0, 0.02]], 32);
    m.layer = IRON;
    m.torus(q + Y * 0.04, Quat::IDENTITY, r, 0.04, 0.0, TAU, 40, 6);
    let up = (p.h - 0.3).clamp(2.0, 9.0);
    for k in 0..4 {
        let a = k as f32 / 4.0 * TAU + PI * 0.25;
        let e = q + Vec3::new(a.cos(), 0.0, a.sin()) * (r - 0.08);
        m.bx(e + Y * 0.05, Vec3::new(0.06, 0.05, 0.06), Quat::from_rotation_y(a), 0.01);
        m.chain(e + Y * 0.1, e + Y * up, 0.0, 0.05, 0.01);
    }
    let lp = q + Vec3::new(0.0, 0.0, r * 0.55);
    m.lathe(lp, Quat::IDENTITY, &[[0.12, 0.0], [0.1, 0.1], [0.06, 0.15], [0.05, 0.9], [0.08, 0.95], [0.0, 1.0]], 8);
    m.tube(lp + Y * 0.9, lp + Y * 1.25 + Vec3::X * 0.25, 0.02, 6);
    m.lathe(lp + Y * 1.25 + Vec3::X * 0.25, Quat::IDENTITY, &[[0.0, -0.05], [0.05, 0.0], [0.0, 0.06]], 8);
}

/// Lever on a stone block (opens gates and shortcuts).
pub fn lever(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    m.layer = p.layer();
    m.bx(q + Y * 0.3, Vec3::new(0.25, 0.3, 0.22), rot, 0.03);
    m.layer = IRON;
    m.bx(q + Y * 0.62, Vec3::new(0.12, 0.03, 0.14), rot, 0.01);
    let pivot = q + Y * 0.65;
    let dir = rot * Quat::from_rotation_x(if p.ruin > 0.5 { 0.6 } else { -0.6 }) * Y;
    m.tube(pivot, pivot + dir * 0.75, 0.025, 6);
    m.lathe(pivot + dir * 0.75, Quat::IDENTITY, &[[0.0, -0.05], [0.05, 0.0], [0.04, 0.05], [0.0, 0.07]], 8);
}

/// Wooden walkway on posts: plank deck between the two aimed points (posts down to the
/// ground beside it, from the stored samples), handrail on both sides.
pub fn walkway(p: &Piece, m: &mut Mb) {
    let (a, b) = (p.pts[0], p.pts[1]);
    let Some(s) = segs(&[a, b], false).pop() else { return };
    m.layer = p.layer();
    let w = 0.75;
    let nplank = ((s.len / 0.24).floor() as usize).max(1);
    for k in 0..nplank {
        if rnd(p.seed, k as u32) < p.ruin * 0.3 {
            continue;
        }
        let c = a.lerp(b, (k as f32 + 0.5) / nplank as f32) + Y * 0.04;
        m.tone = 0.32 + 0.25 * rnd(p.seed, 50 + k as u32);
        // planks across the walkway (local x), each rolled a little about its length
        let tilt = Quat::from_rotation_x(srnd(p.seed, 90 + k as u32) * 0.03);
        m.bx(c, Vec3::new(w, 0.03, 0.11), yaw_to(s.hd) * tilt, 0.008);
    }
    m.tone = 0.42;
    for side in [-1.0f32, 1.0] {
        let off = s.o * (side * (w - 0.05));
        m.beam(a + off - Y * 0.07, b + off - Y * 0.07, 0.1, 0.14, 0.01);
        m.beam(a + off + Y * 1.0, b + off + Y * 1.0, 0.07, 0.08, 0.01);
    }
    // posts: at the deck ends and every ~2 m, down to the ground samples (pts[2..])
    let np = ((s.len / 2.0).ceil() as usize).max(1);
    for i in 0..=np {
        let t = i as f32 / np as f32;
        let top = a.lerp(b, t);
        let ground = p.pts.get(2 + i).map(|g| g.y).unwrap_or(top.y - 0.2).min(top.y - 0.1);
        for side in [-1.0f32, 1.0] {
            let c = top + s.o * (side * (w - 0.05));
            m.tone = 0.35 + 0.2 * rnd(p.seed, 200 + i as u32 * 2 + (side > 0.0) as u32);
            m.beam(Vec3::new(c.x, ground - 0.3, c.z), c + Y * 1.05, 0.12, 0.12, 0.015);
        }
        if top.y - ground > 1.2 {
            let l = top + s.o * (w - 0.05) - Y * 0.15;
            let r = top - s.o * (w - 0.05) - Y * 0.15;
            let mid = (ground + top.y) * 0.5;
            m.beam(Vec3::new(l.x, mid, l.z), r, 0.06, 0.08, 0.01);
        }
    }
    m.tone = 0.5;
}

/// Rope bridge: planks hung on a sagging pair of ropes between two posts at each end.
pub fn rope_bridge(p: &Piece, m: &mut Mb) {
    let (a, b) = (p.pts[0], p.pts[1]);
    let Some(s) = segs(&[a, b], false).pop() else { return };
    let sag = (s.len * 0.07).min(2.5);
    let deck = catenary(a + Y * 0.05, b + Y * 0.05, sag, 48);
    m.layer = TIMBER;
    let n = deck.len();
    for k in 0..n - 1 {
        if rnd(p.seed, k as u32) < 0.08 + p.ruin * 0.35 {
            continue;
        }
        let c = (deck[k] + deck[k + 1]) * 0.5;
        let d = (deck[k + 1] - deck[k]).normalize_or(s.d);
        m.tone = 0.3 + 0.25 * rnd(p.seed, 100 + k as u32);
        let r = super::mesh::frame_rot(d) * Quat::from_rotation_z(srnd(p.seed, 200 + k as u32) * 0.06);
        m.bx(c, Vec3::new(0.62, 0.025, (s.len / n as f32) * 0.38), r, 0.006);
    }
    m.tone = 0.5;
    for side in [-1.0f32, 1.0] {
        let off = s.o * (side * 0.66);
        for (end, k) in [(a, 0u32), (b, 1u32)] {
            m.layer = TIMBER;
            m.beam(end + off - Y * 0.4, end + off + Y * 1.25, 0.14, 0.14, 0.02);
            let _ = k;
        }
        m.layer = BURLAP;
        let low: Vec<Vec3> = deck.iter().map(|q| *q + off).collect();
        m.pipe(&low, 0.025, 5);
        let high = catenary(a + off + Y * 1.1, b + off + Y * 1.1, sag * 0.8, 24);
        m.pipe(&high, 0.022, 5);
        for k in (0..high.len()).step_by(3) {
            let t = k as f32 / (high.len() - 1) as f32;
            let low_i = ((t * (n - 1) as f32).round() as usize).min(n - 1);
            m.tube(high[k], low[low_i], 0.01, 4);
        }
    }
}

// ---------------------------------------------------------------- crypt & church

/// Sarcophagus with a carved effigy on the lid (the lid slides askew when ruined).
pub fn sarcophagus(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    m.layer = p.layer();
    m.bx(q + Y * (0.08 * s), Vec3::new(0.62, 0.08, 1.22) * s, rot, 0.02);
    m.bx(q + Y * (0.5 * s), Vec3::new(0.52, 0.36, 1.12) * s, rot, 0.02);
    for k in 0..3 {
        let z = (k as f32 - 1.0) * 0.7 * s;
        for sx in [-1.0f32, 1.0] {
            m.bx(q + fz * z + fx * (sx * 0.53 * s) + Y * (0.5 * s), Vec3::new(0.02, 0.24, 0.18) * s, rot, 0.01);
        }
    }
    let ajar = if p.ruin > 0.35 { p.ruin } else { 0.0 };
    let lr = rot * Quat::from_rotation_y(ajar * 0.5);
    let lo = q + Y * (0.92 * s) + fx * (ajar * 0.35 * s) + fz * (ajar * 0.25 * s);
    let (lx, lz) = (lr * Vec3::X, lr * Vec3::Z);
    m.bx(lo, Vec3::new(0.6, 0.06, 1.2) * s, lr, 0.03);
    // effigy: a recumbent robed figure, hands folded
    let body: [[f32; 2]; 7] = [[0.0, 0.0], [0.2, 0.05], [0.24, 0.4], [0.2, 0.9], [0.22, 1.25], [0.12, 1.4], [0.0, 1.45]];
    let lie = lr * Quat::from_rotation_x(FRAC_PI_2);
    m.lathe_s(lo + Y * (0.1 * s) - lz * (0.85 * s), lie, Vec3::new(1.0, 1.0, 0.45) * s, &body, 12, (0, 0.0));
    m.lathe_s(lo + Y * (0.17 * s) + lz * (0.72 * s), lr, Vec3::splat(s), &[[0.0, -0.1], [0.1, -0.06], [0.11, 0.02], [0.08, 0.1], [0.0, 0.12]], 10, (0, 0.0));
    m.bx(lo + Y * (0.2 * s) + lz * (0.25 * s), Vec3::new(0.09, 0.05, 0.09) * s, lr, 0.02);
    let _ = lx;
}

/// Plain hexagonal coffin, lid ajar when ruined.
pub fn coffin(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let s = p.scale;
    let shape: Vec<Vec2> = [(-0.22, -0.95), (0.22, -0.95), (0.32, 0.45), (0.25, 0.95), (-0.25, 0.95), (-0.32, 0.45)].iter().map(|(x, z)| Vec2::new(*x * s, *z * s)).collect();
    m.layer = p.layer();
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    m.prism(&shape, q, fx, fz, Y, 0.0, 0.38 * s);
    let ajar = if p.ruin > 0.3 { p.ruin } else { 0.0 };
    let lr = rot * Quat::from_rotation_y(ajar * 0.6) * Quat::from_rotation_z(ajar * 0.15);
    let lo = q + Y * (0.38 * s) + fx * (ajar * 0.3 * s);
    m.tone = 0.42;
    m.prism(&shape, lo, lr * Vec3::X, lr * Vec3::Z, lr * Y, 0.0, 0.06 * s);
    m.tone = 0.5;
}

/// Altar: moulded stone block with candles.
pub fn altar(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let fx = rot * Vec3::X;
    let s = p.scale;
    m.layer = p.layer();
    m.bx(q + Y * (0.08 * s), Vec3::new(1.05, 0.08, 0.55) * s, rot, 0.02);
    m.bx(q + Y * (0.5 * s), Vec3::new(0.95, 0.36, 0.45) * s, rot, 0.02);
    m.bx(q + Y * (0.92 * s), Vec3::new(1.05, 0.06, 0.55) * s, rot, 0.025);
    for sx in [-1.0f32, 1.0] {
        let mut c = p.clone();
        c.pts = vec![q + Y * (0.98 * s) + fx * (sx * 0.7 * s)];
        c.seed = p.seed + sx as u32 + 3;
        super::pieces2::candles(&c, m);
    }
}

/// Lectern with an open book.
pub fn lectern(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    m.layer = p.layer();
    m.lathe(q, Quat::IDENTITY, &[[0.22, 0.0], [0.2, 0.06], [0.1, 0.1], [0.07, 0.2], [0.06, 0.9], [0.1, 0.98], [0.12, 1.02]], 8);
    let top = q + Y * 1.1;
    let tilt = rot * Quat::from_rotation_x(-0.45);
    m.bx(top, Vec3::new(0.32, 0.02, 0.24), tilt, 0.01);
    m.layer = PLASTER;
    m.tone = 0.7;
    for sx in [-1.0f32, 1.0] {
        let page = tilt * Quat::from_rotation_z(sx * -0.08);
        m.bx(top + tilt * Vec3::new(sx * 0.13, 0.035, 0.0), Vec3::new(0.12, 0.012, 0.17), page, 0.004);
    }
    m.tone = 0.5;
}

/// Church pew: seat, backrest and carved end panels.
pub fn pew(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    let half = 1.5 * s;
    m.layer = p.layer();
    m.bx(q + Y * 0.45 - fz * 0.02, Vec3::new(half, 0.03, 0.22), rot, 0.01);
    m.bx(q + Y * 0.78 - fz * 0.24, Vec3::new(half, 0.24, 0.02), rot * Quat::from_rotation_x(0.12), 0.008);
    m.bx(q + Y * 0.2 - fz * 0.15, Vec3::new(half, 0.03, 0.02), rot, 0.005);
    for sx in [-1.0f32, 1.0] {
        let mut prof = vec![Vec2::new(-0.27, 0.0), Vec2::new(0.25, 0.0), Vec2::new(0.25, 0.5), Vec2::new(0.1, 0.55), Vec2::new(-0.2, 1.0)];
        for k in 1..6 {
            let a = k as f32 / 6.0 * PI;
            prof.push(Vec2::new(-0.27 + 0.07 * (1.0 - a.cos()) * 0.5, 1.0 + 0.06 * a.sin()));
        }
        prof.push(Vec2::new(-0.27, 1.0));
        m.prism(&prof, q + fx * (sx * half), fz, Y, fx, -0.03, 0.03);
    }
}

/// Floor candelabrum: tall iron stand, five arms of candles.
pub fn candelabrum(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let s = p.scale;
    m.layer = p.layer();
    for k in 0..3 {
        let a = k as f32 / 3.0 * TAU;
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        m.pipe(&[q + d * 0.25, q + d * 0.1 + Y * 0.12, q + Y * 0.2], 0.018, 5);
    }
    m.lathe(q + Y * 0.18, Quat::IDENTITY, &[[0.04, 0.0], [0.03, 0.4 * s], [0.05, 0.45 * s], [0.03, 0.5 * s], [0.025, 1.3 * s], [0.05, 1.35 * s]], 8);
    let hub = q + Y * (0.18 + 1.35 * s);
    for k in 0..5 {
        let x = (k as f32 - 2.0) * 0.17 * s;
        let tip = hub + rot * Vec3::new(x, 0.12 + 0.18 * (1.0 - (x / (0.4 * s)).abs()), 0.0);
        m.pipe(&[hub, hub + rot * Vec3::new(x * 0.8, 0.0, 0.0), tip - Y * 0.05], 0.012, 4);
        m.lathe(tip - Y * 0.05, Quat::IDENTITY, &[[0.015, 0.0], [0.04, 0.03], [0.035, 0.05], [0.0, 0.05]], 8);
        let mut c = p.clone();
        c.pts = vec![tip];
        let l = m.layer;
        m.layer = PLASTER;
        m.tone = 0.8;
        m.lathe(tip, Quat::IDENTITY, &[[0.018, 0.0], [0.018, 0.16], [0.0, 0.165]], 6);
        m.tone = 0.5;
        m.glow = 5.0;
        m.lathe(tip + Y * 0.17, Quat::IDENTITY, &[[0.0, 0.0], [0.012, 0.01], [0.014, 0.025], [0.0, 0.06]], 5);
        m.glow = 0.0;
        m.layer = l;
        let _ = c;
    }
    m.lights.push(hub + Y * 0.4);
}

/// Throne on a stepped dais: high pointed back, armrests.
pub fn throne(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    m.layer = p.layer();
    for (k, (w, d)) in [(1.8f32, 1.6f32), (1.5, 1.25), (1.2, 0.95)].iter().enumerate() {
        m.bx(q + Y * ((0.1 + 0.2 * k as f32) * s) - fz * (k as f32 * 0.12 * s), Vec3::new(*w, 0.1, *d) * s, rot, 0.02);
    }
    let base = q + Y * (0.6 * s) - fz * (0.3 * s);
    m.bx(base + Y * (0.25 * s), Vec3::new(0.55, 0.25, 0.45) * s, rot, 0.03);
    for sx in [-1.0f32, 1.0] {
        m.bx(base + fx * (sx * 0.55 * s) + Y * (0.45 * s), Vec3::new(0.08, 0.45, 0.45) * s, rot, 0.02);
        m.bx(base + fx * (sx * 0.55 * s) + Y * (0.92 * s) + fz * (0.05 * s), Vec3::new(0.1, 0.03, 0.5) * s, rot, 0.01);
    }
    let back: Vec<Vec2> = vec![Vec2::new(-0.6, 0.0), Vec2::new(0.6, 0.0), Vec2::new(0.6, 1.5), Vec2::new(0.3, 2.0), Vec2::new(0.0, 2.6), Vec2::new(-0.3, 2.0), Vec2::new(-0.6, 1.5)]
        .into_iter()
        .map(|v| v * s)
        .collect();
    m.prism(&back, base - fz * (0.45 * s), fx, Y, fz, -0.12 * s, 0.0);
    let mut fp = p.clone();
    fp.pts = vec![base - fz * (0.51 * s) + Y * (2.6 * s)];
    fp.scale = 0.6 * s;
    super::pieces2::finial(&fp, m);
}

/// Bookshelf against a wall, filled with books (some leaning, some fallen when ruined).
pub fn bookshelf(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let n = p.nrm;
    let u = Vec3::new(-n.z, 0.0, n.x);
    let rot = yaw_to(n);
    let (w, h, d) = (0.9 * p.scale, 2.2, 0.36);
    let base = Vec3::new(q.x, q.y, q.z) + n * (d * 0.5);
    m.layer = p.layer();
    for sx in [-1.0f32, 1.0] {
        m.bx(base + u * (sx * w) + Y * (h * 0.5), Vec3::new(0.025, h * 0.5, d * 0.5), rot, 0.006);
    }
    m.bx(base - n * (d * 0.5 - 0.01) + Y * (h * 0.5), Vec3::new(w, h * 0.5, 0.01), rot, 0.0);
    let shelves = 5;
    let mut k = 0u32;
    for sh in 0..=shelves {
        let y = 0.06 + sh as f32 * (h - 0.12) / shelves as f32;
        m.layer = p.layer();
        m.bx(base + Y * y, Vec3::new(w, 0.02, d * 0.5), rot, 0.004);
        if sh == shelves {
            break;
        }
        let mut x = -w + 0.03;
        while x < w - 0.05 {
            k += 1;
            let bw = 0.03 + 0.04 * rnd(p.seed, k);
            let bh = 0.2 + 0.14 * rnd(p.seed, k + 1000);
            let missing = rnd(p.seed, k + 2000) < 0.06 + p.ruin * 0.4;
            if !missing {
                let lean = if rnd(p.seed, k + 3000) < 0.1 { 0.25 } else { 0.0 };
                m.layer = [OAK, TIMBER, BRONZE, PLASTER, OAK][(rnd(p.seed, k + 4000) * 5.0) as usize % 5];
                m.tone = 0.25 + 0.5 * rnd(p.seed, k + 5000);
                let c = base + u * (x + bw * 0.5) + Y * (y + 0.02 + bh * 0.5) + n * (0.02 * rnd(p.seed, k + 6000));
                m.bx(c, Vec3::new(bw * 0.5, bh * 0.5, 0.11), rot * Quat::from_rotation_z(lean), 0.004);
            }
            x += bw + 0.004;
        }
    }
    m.tone = 0.5;
}

// ---------------------------------------------------------------- facade ornament

/// Bronze bell on a timber yoke, hanging from a beam or vault.
pub fn bell(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let s = p.scale;
    let drop = (p.h - 2.5).clamp(0.3, 1.5);
    let top = q - Y * drop;
    m.layer = TIMBER;
    m.bx(top + Y * 0.08, Vec3::new(0.6, 0.08, 0.1) * s, Quat::IDENTITY, 0.015);
    m.layer = IRON;
    m.chain(q, top + Y * 0.16, 0.0, 0.05, 0.01);
    m.layer = p.layer();
    let prof: Vec<[f32; 2]> = [[0.0, 0.0], [0.12, -0.02], [0.2, -0.08], [0.24, -0.25], [0.3, -0.5], [0.42, -0.68], [0.46, -0.75], [0.42, -0.76], [0.3, -0.62], [0.2, -0.3], [0.12, -0.1], [0.0, -0.08]].iter().map(|v| [v[0] * s, v[1] * s]).collect();
    m.lathe(top, Quat::IDENTITY, &prof, 24);
    m.layer = IRON;
    m.tube(top - Y * (0.08 * s), top - Y * (0.62 * s), 0.02 * s, 6);
    m.lathe(top - Y * (0.68 * s), Quat::IDENTITY, &[[0.0, -0.06], [0.06, 0.0], [0.0, 0.06]], 8);
}

/// Chimney stack with a corbelled cap and two pots.
pub fn chimney(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let fx = rot * Vec3::X;
    let s = p.scale;
    m.layer = p.layer();
    m.bx(q + Y * (0.7 * s), Vec3::new(0.45, 0.9, 0.3) * s, rot, 0.01);
    m.bx(q + Y * (1.62 * s), Vec3::new(0.52, 0.05, 0.37) * s, rot, 0.01);
    m.layer = TILE;
    for sx in [-1.0f32, 1.0] {
        m.lathe(q + Y * (1.67 * s) + fx * (sx * 0.2 * s), Quat::IDENTITY, &[[0.1, 0.0], [0.09, 0.25], [0.11, 0.28], [0.09, 0.3], [0.07, 0.29], [0.07, 0.05]], 10);
    }
}

/// Gargoyle on a wall: a hunched, ribbed beast crouched on a corbel, claws over its edge, a
/// horned skull with an open jaw that carries the water spout, bat wings folded at its sides.
pub fn gargoyle(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let n = p.nrm;
    let u = Vec3::new(-n.z, 0.0, n.x);
    let s = p.scale * 1.8;
    let rot = yaw_to(n);
    let at = |o: f32, y: f32, x: f32| q + n * (o * s) + Y * (y * s) + u * (x * s);
    m.layer = p.layer();
    // corbel
    m.bx(at(0.18, -0.1, 0.0), Vec3::new(0.2, 0.1, 0.2) * s, rot, 0.02);
    m.bx(at(0.1, -0.24, 0.0), Vec3::new(0.15, 0.05, 0.12) * s, rot, 0.015);
    // torso: ribbed, leaning out over the corbel
    let lean = rot * Quat::from_rotation_x(1.05);
    m.lathe_s(at(0.12, 0.05, 0.0), lean, Vec3::new(1.0, 1.0, 0.82) * s, &[[0.0, 0.0], [0.12, 0.04], [0.15, 0.16], [0.14, 0.3], [0.1, 0.42], [0.06, 0.48], [0.0, 0.5]], 16, (8, 0.09));
    // haunches and hind feet
    for sx in [-1.0f32, 1.0] {
        m.lathe_s(at(0.08, 0.06, sx * 0.11), rot * Quat::from_rotation_x(0.4), Vec3::new(0.9, 1.0, 0.8) * s, &[[0.0, 0.0], [0.08, 0.03], [0.09, 0.1], [0.06, 0.17], [0.0, 0.2]], 10, (0, 0.0));
        // forelegs down to the corbel's front edge, three claws over it
        let shoulder = at(0.4, 0.2, sx * 0.1);
        let elbow = at(0.42, 0.06, sx * 0.13);
        let paw = at(0.37, 0.0, sx * 0.1);
        m.pipe(&[shoulder, elbow, paw], 0.035 * s, 6);
        for c in -1..=1 {
            let base = paw + u * (c as f32 * 0.025 * s);
            m.frustum(base, rot * Quat::from_rotation_x(2.1), Vec2::splat(0.012 * s), Vec2::splat(0.002), 0.07 * s);
        }
        // folded wing: a bony arm and a membrane
        let w0 = at(0.22, 0.28, sx * 0.12);
        let w1 = at(0.12, 0.52, sx * 0.2);
        let w2 = at(-0.02, 0.36, sx * 0.22);
        let w3 = at(0.02, 0.08, sx * 0.17);
        m.pipe(&[w0, w1, w2], 0.018 * s, 5);
        m.pipe(&[w2, w3], 0.012 * s, 4);
        let mem = [w0, w1, w2, w3];
        let nn = (w1 - w0).cross(w3 - w0).normalize_or(u * sx);
        m.poly(&mem, nn);
        m.poly(&[w0 + nn * -0.004, w3 - nn * 0.004, w2 - nn * 0.004, w1 - nn * 0.004], -nn);
    }
    // skull: brow, long snout, open jaw
    let head = at(0.5, 0.3, 0.0);
    let fwd = rot * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2 - 0.15);
    m.lathe_s(head, fwd, Vec3::new(1.0, 1.0, 0.85) * s, &[[0.0, -0.05], [0.09, -0.02], [0.11, 0.06], [0.1, 0.12], [0.07, 0.2], [0.05, 0.28], [0.035, 0.32], [0.0, 0.33]], 12, (0, 0.0));
    let jaw = rot * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2 + 0.45);
    m.lathe_s(head - Y * (0.04 * s), jaw, Vec3::new(0.8, 1.0, 0.5) * s, &[[0.0, 0.0], [0.06, 0.03], [0.05, 0.16], [0.03, 0.25], [0.0, 0.27]], 10, (0, 0.0));
    for sx in [-1.0f32, 1.0] {
        let root = head + Y * (0.08 * s) + u * (sx * 0.05 * s);
        let horn: Vec<Vec3> = (0..=6)
            .map(|k| {
                let t = k as f32 / 6.0;
                root - n * (t * 0.2 * s) + Y * ((t * 0.18 - t * t * 0.06) * s) + u * (sx * t * 0.07 * s)
            })
            .collect();
        m.pipe(&horn, 0.016 * s, 5);
        m.ao = 0.1;
        m.bx(head + n * (0.08 * s) + Y * (0.05 * s) + u * (sx * 0.05 * s), Vec3::splat(0.014 * s), rot, 0.0);
        m.ao = 1.0;
    }
    // the spout through the jaws
    m.layer = IRON;
    m.tube(head + n * (0.1 * s) - Y * (0.03 * s), head + n * (0.42 * s) - Y * (0.06 * s), 0.02 * s, 6);
}

/// Heater shield with a raised rim and a cross, mounted on a wall.
pub fn shield(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let n = p.nrm;
    let u = Vec3::new(-n.z, 0.0, n.x);
    let s = p.scale * 1.4;
    let mut outline = vec![Vec2::new(-0.4, 0.45), Vec2::new(0.4, 0.45), Vec2::new(0.4, 0.05)];
    for k in 1..8 {
        let t = k as f32 / 8.0;
        let x = 0.4 * (1.0 - t);
        outline.push(Vec2::new(x, 0.05 - 0.6 * (t * FRAC_PI_2).sin()));
    }
    outline.push(Vec2::new(0.0, -0.55));
    for k in 1..8 {
        let t = 1.0 - k as f32 / 8.0;
        outline.push(Vec2::new(-0.4 * (1.0 - t), 0.05 - 0.6 * (t * FRAC_PI_2).sin()));
    }
    outline.push(Vec2::new(-0.4, 0.05));
    let sc: Vec<Vec2> = outline.iter().map(|v| *v * s).collect();
    m.layer = p.layer();
    m.prism(&sc, q, u, Y, n, 0.0, 0.05);
    let inner: Vec<Vec2> = outline.iter().map(|v| *v * (s * 0.86) + Vec2::new(0.0, 0.02 * s)).collect();
    m.layer = if p.layer() == IRON || p.layer() == BRONZE { LIME } else { BRONZE };
    m.prism(&inner, q, u, Y, n, 0.0, 0.06);
    m.layer = p.layer();
    m.bx(q + n * 0.07 + Y * (-0.03 * s), Vec3::new(0.05 * s, 0.38 * s, 0.015), yaw_to(n), 0.005);
    m.bx(q + n * 0.07 + Y * (0.15 * s), Vec3::new(0.26 * s, 0.05 * s, 0.015), yaw_to(n), 0.005);
}

/// Cross-shaped arrow loop surround for a narrow slit.
pub fn arrow_loop(p: &Piece, m: &mut Mb) {
    let (lo, hi) = (p.pts[0], p.pts[1]);
    let u = p.dir;
    let n = p.nrm;
    let wid = (hi - lo).dot(u).max(0.2);
    let hgt = (hi.y - lo.y).max(0.5);
    let at = |x: f32, y: f32| lo + u * x + Y * y;
    let rot = yaw_to(n);
    m.layer = p.layer();
    for x in [-0.1f32, wid + 0.1] {
        m.bx(at(x, hgt * 0.5) + n * 0.03, Vec3::new(0.1, hgt * 0.5 + 0.12, 0.05), rot, 0.015);
    }
    m.bx(at(wid * 0.5, hgt + 0.1) + n * 0.03, Vec3::new(wid * 0.5 + 0.2, 0.1, 0.05), rot, 0.015);
    m.bx(at(wid * 0.5, -0.08) + n * 0.05, Vec3::new(wid * 0.5 + 0.2, 0.08, 0.08), rot, 0.015);
    // the cross: a horizontal sighting slot made by stones above and below it
    let yc = hgt * 0.62;
    for x in [-0.32f32, wid + 0.32] {
        m.bx(at(x, yc + 0.12) + n * 0.03, Vec3::new(0.12, 0.08, 0.05), rot, 0.01);
        m.bx(at(x, yc - 0.12) + n * 0.03, Vec3::new(0.12, 0.08, 0.05), rot, 0.01);
    }
}

/// Great double door: two leaves of panels, iron bands and studs, big ring pulls.
pub fn great_door(p: &Piece, m: &mut Mb) {
    let (lo, hi) = (p.pts[0], p.pts[1]);
    let u = p.dir;
    let n = p.nrm;
    let wid = (hi - lo).dot(u).max(0.6);
    let hgt = (hi.y - lo.y).max(1.0);
    let t = p.w.max(0.25);
    let z = -(t * 0.5).min(0.35);
    let open = if p.ruin > 0.4 { p.ruin * 0.9 } else { 0.0 };
    for (side, hinge_x) in [(1.0f32, 0.0f32), (-1.0, wid)] {
        let swing = Quat::from_rotation_y(-side * open);
        let along = swing * (u * side);
        let nn = swing * n;
        let hinge = lo + u * hinge_x + n * z;
        let at = |x: f32, y: f32, zz: f32| hinge + along * x + Y * y + nn * zz;
        let rot = yaw_to(nn);
        let leaf = wid * 0.5 - 0.005;
        m.layer = p.layer();
        m.tone = 0.38;
        m.bx(at(leaf * 0.5, hgt * 0.5, 0.0), Vec3::new(leaf * 0.5, hgt * 0.5, 0.05), rot, 0.008);
        m.tone = 0.48;
        let (cols, rows) = (2usize, 4usize);
        for c in 0..cols {
            for r in 0..rows {
                let pw = leaf / cols as f32;
                let ph = (hgt - 0.3) / rows as f32;
                let cc = at(pw * (c as f32 + 0.5), 0.15 + ph * (r as f32 + 0.5), 0.06);
                m.bx(cc, Vec3::new(pw * 0.5 - 0.06, ph * 0.5 - 0.06, 0.02), rot, 0.02);
            }
        }
        m.tone = 0.5;
        m.layer = IRON;
        for y in [0.4f32, hgt * 0.5, hgt - 0.45] {
            m.bx(at(leaf * 0.5, y, 0.09), Vec3::new(leaf * 0.5, 0.055, 0.01), rot, 0.003);
            // scrolled strap terminals near the meeting stiles
            let ring = Quat::from_rotation_arc(Y, nn);
            for e in [-1.0f32, 1.0] {
                m.torus(at(leaf - 0.12, y + e * 0.09, 0.095), ring * Quat::from_rotation_y(if e > 0.0 { 0.0 } else { PI }), 0.08, 0.014, 0.0, PI * 1.3, 12, 3);
            }
            let mut x = 0.08;
            while x < leaf - 0.05 {
                m.lathe(at(x, y, 0.097), Quat::from_rotation_arc(Y, nn), &[[0.018, 0.0], [0.014, 0.012], [0.0, 0.018]], 6);
                x += 0.16;
            }
        }
        m.torus(at(leaf - 0.22, hgt * 0.45, 0.13), Quat::from_rotation_arc(Y, along), 0.1, 0.014, 0.0, TAU, 14, 5);
        m.lathe(at(leaf - 0.22, hgt * 0.45 + 0.1, 0.1), Quat::from_rotation_arc(Y, nn), &[[0.06, 0.0], [0.05, 0.02], [0.0, 0.04]], 10);
    }
}
