//! Architecture piece generators, part 1: railings and fences, wall tops (parapets,
//! battlements, machicolations, coping, garden and dry-stone walls), trims (baseboards, crown
//! mouldings, cornices, string and base courses, chair rails, wainscot, dentils, corbel
//! tables, quoins) and ceilings (beams, rib vaults, coffers).

use super::mesh::*;
use super::Piece;
use bevy::math::{Quat, Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, PI};

pub const BASALT: u32 = 6;
pub const RUBBLE: u32 = 8;
pub const ASHLAR: u32 = 9;
pub const LIME: u32 = 10;
pub const TIMBER: u32 = 11;
pub const OAK: u32 = 12;
pub const PLASTER: u32 = 14;
pub const MOSSY: u32 = 17;
pub const IRON: u32 = 18;
pub const BRONZE: u32 = 19;
pub const MARBLE: u32 = 20;
/// coarse burlap: sacks, straw mattresses, ropes
pub const BURLAP: u32 = 25;

const Y: Vec3 = Vec3::Y;

/// One straight stretch of a path.
pub struct Seg {
    pub a: Vec3,
    pub b: Vec3,
    /// unit direction (may slope)
    pub d: Vec3,
    /// horizontal out normal (`d x Y`, flattened)
    pub o: Vec3,
    /// horizontal unit direction
    pub hd: Vec3,
    pub len: f32,
}

pub fn segs(pts: &[Vec3], closed: bool) -> Vec<Seg> {
    let n = pts.len();
    let m = if closed { n } else { n.saturating_sub(1) };
    (0..m)
        .filter_map(|i| {
            let (a, b) = (pts[i], pts[(i + 1) % n]);
            let v = b - a;
            let len = v.length();
            let hd = Vec3::new(v.x, 0.0, v.z).normalize_or_zero();
            if len < 1e-3 || hd == Vec3::ZERO {
                return None;
            }
            Some(Seg { a, b, d: v / len, o: Vec3::new(-hd.z, 0.0, hd.x), hd, len })
        })
        .collect()
}

pub fn outs(pts: &[Vec3], closed: bool) -> Vec<Vec3> {
    let n = pts.len();
    let m = if closed { n } else { n - 1 };
    (0..m)
        .map(|i| {
            let v = pts[(i + 1) % n] - pts[i];
            let h = Vec3::new(v.x, 0.0, v.z).normalize_or(Vec3::X);
            Vec3::new(-h.z, 0.0, h.x)
        })
        .collect()
}

/// Rotation about Y putting local +Z along the horizontal direction `hd`.
pub fn yaw_to(hd: Vec3) -> Quat {
    Quat::from_rotation_y(hd.x.atan2(hd.z))
}

// ---------------------------------------------------------------- railings & fences

const PICKET: [[f32; 2]; 7] = [[0.014, 0.0], [0.014, 1.38], [0.026, 1.4], [0.026, 1.43], [0.014, 1.45], [0.034, 1.52], [0.0, 1.62]];
const FLATBAR: [[f32; 2]; 4] = [[-0.012, -0.025], [0.012, -0.025], [0.012, 0.025], [-0.012, 0.025]];
const FENCE_PLINTH: [[f32; 2]; 6] = [[-0.16, -0.35], [0.16, -0.35], [0.16, 0.27], [0.13, 0.32], [-0.13, 0.32], [-0.16, 0.27]];
pub const BALL: [[f32; 2]; 11] = [[0.07, 0.0], [0.09, 0.03], [0.05, 0.07], [0.05, 0.09], [0.11, 0.13], [0.15, 0.2], [0.155, 0.25], [0.14, 0.31], [0.1, 0.36], [0.05, 0.385], [0.0, 0.39]];
const URN: [[f32; 2]; 9] = [[0.035, 0.0], [0.05, 0.02], [0.03, 0.05], [0.055, 0.1], [0.06, 0.14], [0.04, 0.18], [0.025, 0.2], [0.03, 0.22], [0.0, 0.3]];

/// Stone pier with a moulded cap and a ball (fence ends, gate piers).
pub fn pier(m: &mut Mb, q: Vec3, rot: Quat, h: f32, w: f32, layer: u32, ball: bool, broken: bool) {
    m.layer = layer;
    let hh = if broken { h * 0.65 } else { h };
    m.bx(q + Y * ((hh - 0.35) * 0.5), Vec3::new(w * 0.5, (hh + 0.35) * 0.5, w * 0.5), rot, 0.02);
    m.bx(q + Y * 0.12, Vec3::new(w * 0.5 + 0.04, 0.12, w * 0.5 + 0.04), rot, 0.02);
    if broken {
        return;
    }
    m.bx(q + Y * (h + 0.05), Vec3::new(w * 0.5 + 0.06, 0.05, w * 0.5 + 0.06), rot, 0.02);
    m.bx(q + Y * (h + 0.13), Vec3::new(w * 0.5 + 0.02, 0.03, w * 0.5 + 0.02), rot, 0.01);
    if ball {
        m.lathe(q + Y * (h + 0.16), Quat::IDENTITY, &BALL, 12);
    }
}

/// Iron spear fence on a stone plinth, stone piers at the ends (posts follow the ground).
pub fn iron_fence(p: &Piece, m: &mut Mb) {
    let metal = p.layer();
    let sg = segs(&p.pts, false);
    let mut id = 0u32;
    for (si, s) in sg.iter().enumerate() {
        m.layer = ASHLAR;
        m.tone = 0.42 + 0.12 * rnd(p.seed, si as u32);
        m.sweep(&[s.a, s.b], &[s.o], &FENCE_PLINTH, false, true, true);
        m.tone = 0.5;
        m.layer = metal;
        let n = (s.len / 0.125).floor().max(2.0) as usize;
        for k in 1..n {
            id += 1;
            if rnd(p.seed, id * 7) < p.ruin * 0.35 {
                continue;
            }
            let t = k as f32 / n as f32;
            let base = s.a.lerp(s.b, t) + Y * 0.3;
            let bend = if rnd(p.seed, id * 7 + 1) < p.ruin * 0.3 { srnd(p.seed, id * 7 + 2) * 0.5 } else { 0.0 };
            m.lathe(base, Quat::from_axis_angle(s.hd, bend), &PICKET, 6);
        }
        for (bi, y) in [0.72f32, 1.68].iter().enumerate() {
            if rnd(p.seed, 900 + si as u32 * 2 + bi as u32) < p.ruin * 0.3 {
                continue;
            }
            m.sweep(&[s.a + Y * *y, s.b + Y * *y], &[s.o], &FLATBAR, false, true, true);
        }
    }
    let n = p.pts.len();
    for (i, q) in p.pts.iter().enumerate() {
        let s = &sg[i.min(sg.len() - 1)];
        let rot = yaw_to(s.hd);
        if i == 0 || i == n - 1 {
            pier(m, *q, rot, 2.0, 0.5, ASHLAR, true, rnd(p.seed, 77 + i as u32) < p.ruin * 0.4);
        } else {
            m.layer = metal;
            m.bx(*q + Y * 1.0, Vec3::new(0.045, 1.0, 0.045), rot, 0.008);
            m.lathe(*q + Y * 2.0, Quat::IDENTITY, &URN, 8);
        }
    }
}

const BAL_PLINTH: [[f32; 2]; 6] = [[-0.2, -0.3], [0.2, -0.3], [0.2, 0.12], [0.17, 0.18], [-0.17, 0.18], [-0.2, 0.12]];
const BAL_RAIL: [[f32; 2]; 9] = [[-0.16, 0.84], [0.16, 0.84], [0.16, 0.9], [0.13, 0.95], [0.07, 0.985], [0.0, 0.995], [-0.07, 0.985], [-0.13, 0.95], [-0.16, 0.9]];
const BAL_UNDER: [[f32; 2]; 4] = [[-0.13, 0.8], [0.13, 0.8], [0.13, 0.84], [-0.13, 0.84]];
pub const VASE: [[f32; 2]; 13] = [
    [0.042, 0.0],
    [0.05, 0.02],
    [0.036, 0.045],
    [0.046, 0.065],
    [0.075, 0.16],
    [0.068, 0.21],
    [0.044, 0.28],
    [0.031, 0.33],
    [0.029, 0.37],
    [0.043, 0.39],
    [0.034, 0.42],
    [0.046, 0.46],
    [0.046, 0.5],
];

/// Classical stone balustrade: plinth, turned vase balusters, moulded handrail, pedestals
/// every ~2.6 m (ball finials on the end ones). Straight between the two aimed points, so
/// it follows stairs.
pub fn balustrade(p: &Piece, m: &mut Mb) {
    let st = p.layer();
    let (a, b) = (p.pts[0], *p.pts.last().unwrap());
    let Some(s) = segs(&[a, b], false).pop() else { return };
    let rot = yaw_to(s.hd);
    m.layer = st;
    m.sweep(&[a, b], &[s.o], &BAL_PLINTH, false, true, true);
    let np = ((s.len / 2.6).ceil() as usize).max(1);
    let ped: Vec<f32> = (0..=np).map(|i| i as f32 / np as f32).collect();
    let hw = 0.24 / s.len;
    let mut id = 0u32;
    for i in 0..np {
        let (t0, t1) = (ped[i] + hw, ped[i + 1] - hw);
        if t1 <= t0 {
            continue;
        }
        let (pa, pb) = (a.lerp(b, t0), a.lerp(b, t1));
        let broken = rnd(p.seed, 500 + i as u32) < p.ruin * 0.4;
        if broken {
            // the rail lies in the grass beside its section
            let mid = (pa + pb) * 0.5 + s.o * (0.6 + rnd(p.seed, 501 + i as u32) * 0.5);
            let half = s.hd * (pa.distance(pb) * 0.32);
            let tilt = Vec3::Y * (0.12 + 0.1 * srnd(p.seed, 502 + i as u32));
            m.beam(mid - half - Y * 0.75, mid + half - Y * 0.75 + tilt, 0.3, 0.14, 0.03);
        } else {
            m.sweep(&[pa, pb], &[s.o], &BAL_UNDER, false, true, true);
            m.sweep(&[pa, pb], &[s.o], &BAL_RAIL, false, true, true);
        }
        let len = pa.distance(pb);
        let nb = ((len / 0.3).round() as usize).max(1);
        for k in 0..nb {
            id += 1;
            if rnd(p.seed, id * 11) < p.ruin * (if broken { 0.6 } else { 0.3 }) {
                continue;
            }
            let q = pa.lerp(pb, (k as f32 + 0.5) / nb as f32);
            m.tone = 0.45 + 0.1 * rnd(p.seed, id * 11 + 1);
            m.bx(q + Y * 0.21, Vec3::new(0.075, 0.03, 0.075), rot, 0.008);
            m.lathe(q + Y * 0.24, Quat::IDENTITY, &VASE, 10);
            m.bx(q + Y * 0.77, Vec3::new(0.07, 0.03, 0.07), rot, 0.008);
        }
        m.tone = 0.5;
    }
    for (i, t) in ped.iter().enumerate() {
        let q = a.lerp(b, *t);
        let end = i == 0 || i == np;
        m.bx(q - Y * 0.06, Vec3::new(0.25, 0.24, 0.25), rot, 0.02);
        m.bx(q + Y * 0.5, Vec3::new(0.2, 0.32, 0.2), rot, 0.015);
        if rnd(p.seed, 600 + i as u32) < p.ruin * 0.3 {
            continue;
        }
        m.bx(q + Y * 0.86, Vec3::new(0.24, 0.04, 0.24), rot, 0.015);
        m.bx(q + Y * 0.95, Vec3::new(0.27, 0.05, 0.27), rot, 0.02);
        if end && rnd(p.seed, 610 + i as u32) >= p.ruin * 0.5 {
            m.lathe(q + Y * 1.0, Quat::IDENTITY, &BALL, 12);
        }
    }
}

/// Wrought-iron railing: square posts with spear finials, top and bottom rails, round bars,
/// a band of rings under the top rail.
pub fn iron_railing(p: &Piece, m: &mut Mb) {
    let (a, b) = (p.pts[0], *p.pts.last().unwrap());
    let Some(s) = segs(&[a, b], false).pop() else { return };
    m.layer = p.layer();
    let rot = yaw_to(s.hd);
    let top: [[f32; 2]; 5] = [[-0.025, 1.0], [0.025, 1.0], [0.025, 1.035], [0.0, 1.05], [-0.025, 1.035]];
    let bot: [[f32; 2]; 4] = [[-0.02, 0.07], [0.02, 0.07], [0.02, 0.1], [-0.02, 0.1]];
    let mid: [[f32; 2]; 4] = [[-0.012, 0.77], [0.012, 0.77], [0.012, 0.79], [-0.012, 0.79]];
    m.sweep(&[a, b], &[s.o], &top, false, true, true);
    m.sweep(&[a, b], &[s.o], &bot, false, true, true);
    m.sweep(&[a, b], &[s.o], &mid, false, true, true);
    let np = ((s.len / 2.0).ceil() as usize).max(1);
    for i in 0..=np {
        let q = a.lerp(b, i as f32 / np as f32);
        m.bx(q + Y * 0.53, Vec3::new(0.024, 0.56, 0.024), rot, 0.004);
        m.lathe(q + Y * 1.08, Quat::IDENTITY, &[[0.03, 0.0], [0.035, 0.02], [0.012, 0.05], [0.028, 0.1], [0.0, 0.17]], 6);
    }
    let nb = ((s.len / 0.11).round() as usize).max(2);
    let ring_rot = Quat::from_rotation_arc(Vec3::Y, s.o);
    for k in 1..nb {
        let t = k as f32 / nb as f32;
        let q = a.lerp(b, t);
        if rnd(p.seed, k as u32 * 3) < p.ruin * 0.3 {
            continue;
        }
        let lean = if rnd(p.seed, k as u32 * 3 + 1) < p.ruin * 0.25 { s.o * srnd(p.seed, k as u32 * 3 + 2) * 0.25 } else { Vec3::ZERO };
        m.tube(q + Y * 0.1, q + Y * 1.0 + lean, 0.0105, 6);
        if k + 1 < nb {
            let qm = a.lerp(b, (k as f32 + 0.5) / nb as f32);
            m.torus(qm + Y * 0.885, ring_rot, 0.045, 0.0065, 0.0, std::f32::consts::TAU, 12, 4);
        }
    }
}

/// Split-rail wooden fence; leaning posts, broken rails when ruined (posts follow the ground).
pub fn wood_fence(p: &Piece, m: &mut Mb) {
    m.layer = p.layer();
    let sg = segs(&p.pts, false);
    for (i, q) in p.pts.iter().enumerate() {
        let s = &sg[i.min(sg.len() - 1)];
        let lean = Quat::from_axis_angle(s.hd, srnd(p.seed, i as u32) * (0.06 + p.ruin * 0.2)) * Quat::from_axis_angle(s.o, srnd(p.seed, 40 + i as u32) * 0.05);
        m.tone = 0.4 + 0.2 * rnd(p.seed, 80 + i as u32);
        m.bx(*q + lean * (Y * 0.47), Vec3::new(0.065, 0.78, 0.065), lean * yaw_to(s.hd), 0.02);
    }
    for (si, s) in sg.iter().enumerate() {
        for (k, h) in [0.42f32, 0.92].iter().enumerate() {
            let id = si as u32 * 2 + k as u32;
            m.tone = 0.35 + 0.25 * rnd(p.seed, 200 + id);
            let (mut a, mut b) = (s.a + Y * *h + s.o * 0.07, s.b + Y * *h + s.o * 0.07);
            if rnd(p.seed, 300 + id) < p.ruin * 0.45 {
                // one end dropped to the ground
                if rnd(p.seed, 301 + id) < 0.5 {
                    a.y -= *h - 0.05;
                } else {
                    b.y -= *h - 0.05;
                }
            }
            a += Y * srnd(p.seed, 302 + id) * 0.03;
            m.beam(a, b, 0.06, 0.1, 0.015);
        }
    }
}

/// Stone bollards linked by sagging iron chains (posts follow the ground).
pub fn chain_barrier(p: &Piece, m: &mut Mb) {
    let prof: [[f32; 2]; 8] = [[0.17, -0.25], [0.17, 0.0], [0.15, 0.05], [0.14, 0.68], [0.12, 0.76], [0.13, 0.8], [0.09, 0.88], [0.0, 0.92]];
    for (i, q) in p.pts.iter().enumerate() {
        m.layer = p.layer();
        m.tone = 0.42 + 0.15 * rnd(p.seed, i as u32);
        m.lathe(*q, Quat::IDENTITY, &prof, 10);
    }
    m.tone = 0.5;
    m.layer = IRON;
    for (i, w) in p.pts.windows(2).enumerate() {
        if rnd(p.seed, 100 + i as u32) < p.ruin * 0.3 {
            // snapped chain hanging from one post
            let a = w[0] + Y * 0.72;
            m.chain(a, a + (w[1] - w[0]).normalize_or(Vec3::X) * 0.15 - Y * 0.55, 0.05, 0.045, 0.008);
            continue;
        }
        m.chain(w[0] + Y * 0.72, w[1] + Y * 0.72, 0.22 + 0.06 * rnd(p.seed, 120 + i as u32), 0.045, 0.008);
    }
}

/// Rope railing on rough posts: cliff paths, bridges, docks.
pub fn rope_rail(p: &Piece, m: &mut Mb) {
    let (a, b) = (p.pts[0], *p.pts.last().unwrap());
    let Some(s) = segs(&[a, b], false).pop() else { return };
    let np = ((s.len / 2.2).ceil() as usize).max(1);
    let posts: Vec<Vec3> = (0..=np).map(|i| a.lerp(b, i as f32 / np as f32)).collect();
    m.layer = TIMBER;
    for (i, q) in posts.iter().enumerate() {
        m.tone = 0.35 + 0.25 * rnd(p.seed, i as u32);
        let tilt = Quat::from_axis_angle(s.hd, srnd(p.seed, 9 + i as u32) * 0.08);
        m.bx(*q + tilt * (Y * 0.45), Vec3::new(0.06, 0.75, 0.06), tilt * yaw_to(s.hd), 0.02);
    }
    m.layer = BURLAP;
    m.tone = 0.5;
    for w in posts.windows(2) {
        for h in [0.55f32, 1.05] {
            m.pipe(&catenary(w[0] + Y * h, w[1] + Y * h, 0.12, 10), 0.018, 5);
        }
    }
}

/// Double iron gate between stone piers, spear tops, a scrolled overthrow arch.
pub fn iron_gate(p: &Piece, m: &mut Mb) {
    let (a, b) = (p.pts[0], *p.pts.last().unwrap());
    let Some(s) = segs(&[a, b], false).pop() else { return };
    let rot = yaw_to(s.hd);
    pier(m, a, rot, 2.6, 0.6, ASHLAR, true, false);
    pier(m, b, rot, 2.6, 0.6, ASHLAR, true, false);
    m.layer = p.layer();
    let (ga, gb) = (a + s.d * 0.32, b - s.d * 0.32);
    let w = ga.distance(gb);
    let mid = (ga + gb) * 0.5;
    let open = p.ruin * 0.9; // ruined gates hang open
    for (side, hinge) in [(1.0f32, ga), (-1.0f32, gb)] {
        let leaf = w * 0.5 - 0.01;
        let swing = Quat::from_rotation_y(side * open * 0.9);
        let dir = swing * (s.hd * side);
        let pt = |t: f32, y: f32| hinge + dir * t + Y * y;
        for y in [0.15f32, 1.1, 1.9] {
            m.beam(pt(0.0, y), pt(leaf, y), 0.03, 0.05, 0.005);
        }
        m.beam(pt(0.02, 0.1), pt(0.02, 2.1), 0.05, 0.05, 0.005);
        m.beam(pt(leaf - 0.02, 0.1), pt(leaf - 0.02, 2.1), 0.05, 0.05, 0.005);
        let nb = (leaf / 0.12).round().max(2.0) as usize;
        for k in 1..nb {
            let t = leaf * k as f32 / nb as f32;
            // bars rise toward the middle of the gate
            let top = 2.0 + 0.35 * (1.0 - (mid.distance(pt(t, 0.0) - Y * pt(t, 0.0).y + Y * mid.y) / (w * 0.5)).clamp(0.0, 1.0));
            m.lathe(pt(t, 0.12), Quat::IDENTITY, &[[0.012, 0.0], [0.012, top - 0.12], [0.024, top - 0.1], [0.012, top - 0.07], [0.03, top], [0.0, top + 0.1]], 6);
        }
        let ring_rot = Quat::from_rotation_arc(Vec3::Y, swing * s.o);
        m.torus(pt(leaf * 0.5, 1.5), ring_rot, 0.18, 0.012, 0.0, std::f32::consts::TAU, 16, 4);
    }
    // overthrow: an iron arch over the opening with scrolls
    let arch: Vec<Vec3> = (0..=16)
        .map(|k| {
            let t = k as f32 / 16.0;
            ga.lerp(gb, t) + Y * (2.75 + 0.45 * round(t))
        })
        .collect();
    m.pipe(&arch, 0.02, 6);
    let ring_rot = Quat::from_rotation_arc(Vec3::Y, s.o);
    for t in [0.25f32, 0.5, 0.75] {
        let c = ga.lerp(gb, t) + Y * (2.75 + 0.45 * round(t) - 0.2);
        m.torus(c, ring_rot, 0.085, 0.01, 0.0, std::f32::consts::TAU, 14, 4);
    }
}

// ---------------------------------------------------------------- wall tops

/// Battlement / parapet along a wall-top outline (or a dragged run): breast wall, coped
/// sills, merlons with caps (arrow slits in every other one), all inset from the outer edge.
/// `over` pushes the whole parapet out on corbels (machicolations).
pub fn parapet(p: &Piece, m: &mut Mb, crenel: bool, over: f32) {
    let st = p.layer();
    let sg = segs(&p.pts, p.closed);
    let t = if over > 0.0 { 0.36 } else { 0.5 };
    let (hb, hm, wm) = (0.95, 0.95, 0.9);
    let oc = over - t * 0.5; // centre line offset (out = +)
    m.layer = st;
    let mut id = 0u32;
    for s in &sg {
        let rot = yaw_to(s.hd);
        let off = s.o * oc;
        if over > 0.0 {
            // stepped corbels under the overhang
            let nc = ((s.len / 0.9).round() as usize).max(1);
            for c in 0..nc {
                let q = s.a.lerp(s.b, (c as f32 + 0.5) / nc as f32);
                for (k, (o, hy)) in [(over, 0.0f32), (over * 0.7, -0.28), (over * 0.4, -0.56)].iter().enumerate() {
                    let ctr = q + s.o * ((*o - 0.12) * 0.5) + Y * (*hy - 0.13);
                    m.tone = 0.44 + 0.08 * k as f32;
                    m.bx(ctr, Vec3::new(0.16, 0.13, (*o + 0.12) * 0.5), yaw_to(s.o), 0.02);
                }
            }
            m.tone = 0.5;
        }
        // breast wall in chunks (breaches when ruined)
        let nch = ((s.len / 1.6).ceil() as usize).max(1);
        for c in 0..nch {
            id += 1;
            let (t0, t1) = (c as f32 / nch as f32, (c + 1) as f32 / nch as f32);
            let (a, b) = (s.a.lerp(s.b, t0), s.a.lerp(s.b, t1));
            let half = a.distance(b) * 0.5 + 0.003;
            let breach = rnd(p.seed, id * 13) < p.ruin * 0.22;
            let h = if breach { 0.12 + rnd(p.seed, id * 13 + 1) * 0.35 } else { hb };
            m.tone = 0.42 + 0.16 * rnd(p.seed, id * 13 + 2);
            let ctr = (a + b) * 0.5 + off;
            m.bx(ctr + Y * (h * 0.5 - 0.05), Vec3::new(t * 0.5, h * 0.5 + 0.05, half), rot, 0.015);
            if breach {
                for k in 0..4 {
                    let j = id * 13 + 10 + k;
                    let q = ctr + s.hd * srnd(p.seed, j) * half + s.o * srnd(p.seed, j + 50) * 0.7 + Y * 0.08;
                    let r = Quat::from_euler(bevy::math::EulerRot::YXZ, rnd(p.seed, j + 60) * PI, srnd(p.seed, j + 70) * 0.4, srnd(p.seed, j + 80) * 0.4);
                    m.bx(q, Vec3::new(0.16, 0.1, 0.12) * (0.7 + 0.6 * rnd(p.seed, j + 90)), r, 0.02);
                }
            } else if crenel {
                m.bx(ctr + Y * (hb + 0.05), Vec3::new(t * 0.5 + 0.04, 0.05, half), rot, 0.02);
            }
        }
        m.tone = 0.5;
        if !crenel {
            // plain parapet: one coping run on top
            m.sweep(&[s.a + off + Y * hb, s.b + off + Y * hb], &[s.o], &[[-t * 0.5 - 0.05, 0.0], [t * 0.5 + 0.05, 0.0], [t * 0.5 + 0.05, 0.06], [0.0, 0.14], [-t * 0.5 - 0.05, 0.06]], false, true, true);
            continue;
        }
        // merlons: one at each end (the corners), the rest spread evenly
        let usable = s.len - wm;
        let k = if usable < 0.5 { 0 } else { ((usable / (wm + 0.6)).round() as usize).max(1) };
        let count = if k == 0 { 1 } else { k + 1 };
        for i in 0..count {
            id += 1;
            let along = if k == 0 { s.len * 0.5 } else { wm * 0.5 + usable * i as f32 / k as f32 };
            let q = s.a + s.d * along + off;
            let base = q + Y * (hb + 0.1);
            let r = rnd(p.seed, id * 17);
            if r < p.ruin * 0.3 {
                // knocked down to a stub
                let sh = 0.1 + 0.25 * rnd(p.seed, id * 17 + 1);
                m.bx(base + Y * (sh * 0.5), Vec3::new(t * 0.5, sh * 0.5, wm * 0.5), rot, 0.03);
                continue;
            }
            let broken = r < p.ruin * 0.65;
            let mh = if broken { hm * (0.35 + 0.45 * rnd(p.seed, id * 17 + 2)) } else { hm };
            let slit = !broken && i % 2 == 1 && count > 2;
            if slit {
                let (sw, s0, s1) = (0.045, 0.18, 0.72);
                let side = (wm * 0.5 - sw) * 0.5;
                for sgn in [-1.0f32, 1.0] {
                    m.bx(base + s.hd * (sgn * (sw + side)) + Y * (mh * 0.5), Vec3::new(t * 0.5, mh * 0.5, side), rot, 0.015);
                }
                m.bx(base + Y * (s0 * 0.5), Vec3::new(t * 0.5, s0 * 0.5, sw + 0.01), rot, 0.0);
                m.bx(base + Y * ((s1 + mh) * 0.5), Vec3::new(t * 0.5, (mh - s1) * 0.5, sw + 0.01), rot, 0.0);
            } else if broken {
                // jagged top: two offset chunks
                m.bx(base + Y * (mh * 0.5), Vec3::new(t * 0.5, mh * 0.5, wm * 0.5), rot, 0.02);
                let ch = 0.12 + 0.15 * rnd(p.seed, id * 17 + 3);
                let sx = srnd(p.seed, id * 17 + 4) * wm * 0.22;
                let r2 = rot * Quat::from_rotation_z(srnd(p.seed, id * 17 + 5) * 0.15);
                m.bx(base + s.hd * sx + Y * (mh + ch * 0.5 - 0.02), Vec3::new(t * 0.46, ch * 0.5, wm * 0.22), r2, 0.02);
            } else {
                m.bx(base + Y * (mh * 0.5), Vec3::new(t * 0.5, mh * 0.5, wm * 0.5), rot, 0.015);
            }
            if !broken && rnd(p.seed, id * 17 + 6) >= p.ruin * 0.4 {
                m.bx(base + Y * (mh + 0.045), Vec3::new(t * 0.5 + 0.035, 0.045, wm * 0.5 + 0.035), rot, 0.02);
            }
        }
    }
}

/// Capstones along a wall top: chamfered blocks, slightly uneven with age.
pub fn coping(p: &Piece, m: &mut Mb) {
    m.layer = p.layer();
    let mut id = 0u32;
    for s in segs(&p.pts, p.closed) {
        let n = ((s.len / 0.7).round() as usize).max(1);
        let l = s.len / n as f32;
        for i in 0..n {
            id += 1;
            if rnd(p.seed, id * 5) < p.ruin * 0.3 {
                continue;
            }
            let q = s.a + s.d * (l * (i as f32 + 0.5)) - s.o * 0.25 + Y * (0.07 + srnd(p.seed, id * 5 + 1) * 0.012);
            let r = yaw_to(s.hd) * Quat::from_rotation_y(srnd(p.seed, id * 5 + 2) * 0.025) * Quat::from_rotation_z(srnd(p.seed, id * 5 + 3) * 0.02);
            m.tone = 0.42 + 0.16 * rnd(p.seed, id * 5 + 4);
            m.bx(q, Vec3::new(0.3, 0.07, l * 0.5 - 0.008), r, 0.025);
        }
    }
    m.tone = 0.5;
}

/// Low garden wall with ridged coping and end piers (follows the ground).
pub fn garden_wall(p: &Piece, m: &mut Mb) {
    m.layer = p.layer();
    let o = outs(&p.pts, false);
    m.sweep(&p.pts, &o, &[[-0.23, -0.35], [0.23, -0.35], [0.23, 0.78], [-0.23, 0.78]], false, true, true);
    m.tone = 0.55;
    m.sweep(&p.pts, &o, &[[-0.28, 0.78], [0.28, 0.78], [0.28, 0.84], [0.0, 0.95], [-0.28, 0.84]], false, true, true);
    let n = p.pts.len();
    for (i, q) in p.pts.iter().enumerate() {
        if i == 0 || i == n - 1 || i % 4 == 0 {
            let s = &segs(&p.pts, false)[i.min(n - 2)];
            pier(m, *q, yaw_to(s.hd), 1.05, 0.56, p.layer(), false, rnd(p.seed, i as u32) < p.ruin * 0.4);
        }
    }
    m.tone = 0.5;
}

/// Dry-stone field wall: rough stones in courses, upright stones along the top.
pub fn drystone_wall(p: &Piece, m: &mut Mb) {
    m.layer = p.layer();
    let mut id = 0u32;
    for s in segs(&p.pts, false) {
        let rot = yaw_to(s.hd);
        let courses = 4;
        for c in 0..courses {
            let y = 0.05 + c as f32 * 0.17;
            let mut x = if c % 2 == 0 { 0.0 } else { 0.14 };
            while x < s.len {
                id += 1;
                let l = 0.22 + 0.22 * rnd(p.seed, id);
                let w = 0.55 - c as f32 * 0.06;
                let q = s.a.lerp(s.b, ((x + l * 0.5) / s.len).min(1.0)) + Y * (y + 0.08) + s.o * srnd(p.seed, id + 9) * 0.02;
                let r = rot * Quat::from_euler(bevy::math::EulerRot::XYZ, srnd(p.seed, id + 1) * 0.08, srnd(p.seed, id + 2) * 0.1, srnd(p.seed, id + 3) * 0.08);
                m.tone = 0.35 + 0.3 * rnd(p.seed, id + 4);
                if rnd(p.seed, id + 5) >= p.ruin * 0.15 || c == 0 {
                    m.bx(q, Vec3::new(w * 0.5, 0.085 + 0.02 * rnd(p.seed, id + 6), l * 0.5), r, 0.03);
                }
                x += l + 0.015;
            }
        }
        // upright coping stones
        let mut x = 0.05;
        while x < s.len {
            id += 1;
            if rnd(p.seed, id + 7) < p.ruin * 0.35 {
                x += 0.16;
                continue;
            }
            let q = s.a.lerp(s.b, (x / s.len).min(1.0)) + Y * (0.05 + courses as f32 * 0.17 + 0.12);
            let r = rot * Quat::from_rotation_x(srnd(p.seed, id + 8) * 0.18);
            m.tone = 0.35 + 0.3 * rnd(p.seed, id + 10);
            m.bx(q, Vec3::new(0.2, 0.13, 0.06), r, 0.02);
            x += 0.13 + 0.05 * rnd(p.seed, id + 11);
        }
    }
    m.tone = 0.5;
}

// ---------------------------------------------------------------- trims

/// A moulding swept along a traced wall run (profile: o out of the wall, u up from the
/// trim line; counter-clockwise from the wall bottom).
pub fn trim(p: &Piece, m: &mut Mb, prof: &[[f32; 2]]) {
    if p.pts.len() < 2 {
        return;
    }
    m.layer = p.layer();
    let o = outs(&p.pts, p.closed);
    m.sweep(&p.pts, &o, prof, p.closed, false, true);
}

pub const BASEBOARD: [[f32; 2]; 9] = [[0.0, 0.0], [0.028, 0.0], [0.028, 0.15], [0.022, 0.162], [0.026, 0.172], [0.026, 0.182], [0.016, 0.195], [0.008, 0.2], [0.0, 0.202]];
pub const STONE_BASE: [[f32; 2]; 9] = [[0.0, 0.0], [0.09, 0.0], [0.09, 0.24], [0.075, 0.26], [0.075, 0.29], [0.05, 0.31], [0.045, 0.35], [0.02, 0.39], [0.0, 0.4]];
pub const CHAIR_RAIL: [[f32; 2]; 7] = [[0.0, 0.86], [0.012, 0.86], [0.03, 0.875], [0.035, 0.9], [0.03, 0.925], [0.012, 0.94], [0.0, 0.94]];
pub const STRING_COURSE: [[f32; 2]; 7] = [[0.0, -0.12], [0.13, -0.12], [0.16, -0.09], [0.16, 0.04], [0.12, 0.07], [0.06, 0.14], [0.0, 0.15]];
pub const BASE_COURSE: [[f32; 2]; 6] = [[0.0, -0.3], [0.16, -0.3], [0.16, 0.5], [0.12, 0.56], [0.06, 0.62], [0.0, 0.64]];
pub const CORNICE: [[f32; 2]; 14] = [
    [0.0, -0.6],
    [0.04, -0.6],
    [0.04, -0.52],
    [0.1, -0.5],
    [0.1, -0.4],
    [0.15, -0.39],
    [0.15, -0.28],
    [0.36, -0.26],
    [0.36, -0.12],
    [0.4, -0.1],
    [0.44, -0.05],
    [0.45, 0.0],
    [0.45, 0.02],
    [0.0, 0.1],
];

/// Cove crown moulding hung from the ceiling line (u <= 0).
pub fn crown_prof() -> Vec<[f32; 2]> {
    let mut v = vec![[0.0, -0.45], [0.025, -0.45], [0.025, -0.41], [0.04, -0.4], [0.045, -0.38], [0.04, -0.36], [0.05, -0.355]];
    let (cx, cy, r) = (0.27f32, -0.355f32, 0.22f32);
    for k in 1..8 {
        let a = PI - (k as f32 / 8.0) * FRAC_PI_2;
        v.push([cx + r * a.cos(), cy + r * a.sin()]);
    }
    v.extend([[0.27, -0.12], [0.3, -0.11], [0.3, -0.04], [0.32, -0.03], [0.32, 0.0], [0.0, 0.0]]);
    v
}

/// Crown moulding with a dentil course under the cove.
pub fn dentil_cornice(p: &Piece, m: &mut Mb) {
    trim(p, m, &crown_prof());
    m.layer = p.layer();
    for s in segs(&p.pts, p.closed) {
        let n = ((s.len - 0.2) / 0.12).floor() as i32;
        for i in 0..n.max(0) {
            let q = s.a + s.d * (0.16 + i as f32 * 0.12) + s.o * 0.075 + Y * -0.47;
            m.bx(q, Vec3::new(0.03, 0.045, 0.035), yaw_to(s.hd), 0.004);
        }
    }
}

/// Romanesque corbel table under a wall top: little corbels with round arches between, and
/// a cornice slab over them.
pub fn corbel_table(p: &Piece, m: &mut Mb) {
    m.layer = p.layer();
    let o = outs(&p.pts, p.closed);
    m.sweep(&p.pts, &o, &[[0.0, -0.16], [0.24, -0.16], [0.26, -0.12], [0.26, 0.0], [0.0, 0.06]], p.closed, false, true);
    for s in segs(&p.pts, p.closed) {
        let n = ((s.len / 0.6).round() as usize).max(1);
        let l = s.len / n as f32;
        for i in 0..=n {
            let q = s.a + s.d * (l * i as f32);
            if i > 0 && i < n || p.closed {
                m.bx(q + s.o * 0.08 - Y * 0.3, Vec3::new(0.07, 0.14, 0.08), yaw_to(s.hd), 0.02);
                m.bx(q + s.o * 0.05 - Y * 0.47, Vec3::new(0.06, 0.04, 0.05), yaw_to(s.hd), 0.015);
            }
            if i < n {
                let c = s.a + s.d * (l * (i as f32 + 0.5)) + s.o * 0.06 - Y * 0.42;
                // half ring in the wall plane, bulging up
                let pts: Vec<Vec3> = (0..=10)
                    .map(|k| {
                        let a = PI * k as f32 / 10.0;
                        c + s.d * (a.cos() * (l * 0.5 - 0.07)) + Y * (a.sin() * (l * 0.5 - 0.07) * 0.8)
                    })
                    .collect();
                m.pipe(&pts, 0.04, 5);
            }
        }
    }
}

/// Oak wainscot to 1.1 m: base rail, stiles, raised panels in two rows, moulded cap rail.
pub fn wainscot(p: &Piece, m: &mut Mb) {
    m.layer = p.layer();
    trim(p, m, &BASEBOARD);
    trim(p, m, &[[0.0, 1.02], [0.035, 1.02], [0.045, 1.04], [0.045, 1.08], [0.03, 1.1], [0.0, 1.1]]);
    m.layer = p.layer();
    for s in segs(&p.pts, p.closed) {
        let rot = yaw_to(s.hd);
        let n = ((s.len / 0.6).round() as usize).max(1);
        let l = s.len / n as f32;
        // continuous back board the panels sit on
        m.bx((s.a + s.b) * 0.5 + s.o * 0.008 + Y * 0.61, Vec3::new(0.008, 0.41, s.len * 0.5), rot, 0.0);
        for i in 0..=n {
            let q = s.a + s.d * (l * i as f32);
            m.bx(q + s.o * 0.02 + Y * 0.61, Vec3::new(0.012, 0.41, 0.035), rot, 0.004);
        }
        m.bx((s.a + s.b) * 0.5 + s.o * 0.02 + Y * 0.6, Vec3::new(0.012, 0.03, s.len * 0.5), rot, 0.004);
        for i in 0..n {
            let q = s.a + s.d * (l * (i as f32 + 0.5));
            for (y, h) in [(0.39f32, 0.17f32), (0.82, 0.17)] {
                m.tone = 0.45 + 0.1 * rnd(p.seed, i as u32 * 2 + (y > 0.5) as u32);
                m.bx(q + s.o * 0.02 + Y * y, Vec3::new(0.014, h, l * 0.5 - 0.07), rot, 0.012);
            }
        }
    }
    m.tone = 0.5;
}

/// Quoins: alternating long and short dressed stones up an outside corner.
pub fn quoins(p: &Piece, m: &mut Mb) {
    let (b, t) = (p.pts[0], p.pts[1]);
    let (na, nb) = (p.nrm, p.dir);
    m.layer = p.layer();
    let ch = 0.36;
    let n = (((t.y - b.y) / ch).floor() as i32).max(1);
    for k in 0..n {
        let y = b.y + k as f32 * ch + ch * 0.5;
        let (la, lb) = if k % 2 == 0 { (0.62, 0.36) } else { (0.36, 0.62) };
        let c = Vec3::new(b.x, y, b.z);
        m.tone = 0.45 + 0.12 * rnd(p.seed, k as u32);
        // stone on face A runs back along -nb, stands proud of A by 3 cm
        let ca = c - nb * (la * 0.5) + na * 0.03 - na * 0.06;
        m.bx(ca, Vec3::new(la * 0.5, ch * 0.5 - 0.012, 0.09), yaw_to(na), 0.02);
        let cb = c - na * (lb * 0.5) + nb * 0.03 - nb * 0.06;
        m.bx(cb, Vec3::new(lb * 0.5, ch * 0.5 - 0.012, 0.09), yaw_to(nb), 0.02);
    }
    m.tone = 0.5;
}

// ---------------------------------------------------------------- ceilings

/// The room rectangle as (origin corner, long axis, short axis, long length, short length).
pub(super) fn room_axes(p: &Piece) -> (Vec3, Vec3, Vec3, f32, f32) {
    let (lo, hi) = (p.pts[0], p.pts[1]);
    let (dx, dz) = (hi.x - lo.x, hi.z - lo.z);
    if dx >= dz {
        (lo, Vec3::X, Vec3::Z, dx, dz)
    } else {
        (lo, Vec3::Z, Vec3::X, dz, dx)
    }
}

/// Timber ceiling: beams across the short span every ~1.35 m on wall plates, knee braces at
/// the ends; broken beams hang down when ruined.
pub fn beams(p: &Piece, m: &mut Mb, braces: bool) {
    let (o, la, sa, ll, sl) = room_axes(p);
    m.layer = p.layer();
    for side in [0.0f32, 1.0] {
        let q = o + sa * (0.1 + side * (sl - 0.2)) - Y * 0.11;
        m.tone = 0.4;
        m.beam(q, q + la * ll, 0.2, 0.22, 0.02);
    }
    let n = ((ll / 1.35).floor() as usize).max(1);
    for i in 0..n {
        let along = (i as f32 + 0.5) * ll / n as f32;
        let a = o + la * along - Y * 0.37;
        let b = a + sa * sl;
        m.tone = 0.35 + 0.25 * rnd(p.seed, i as u32);
        let r = rnd(p.seed, 100 + i as u32);
        if r < p.ruin * 0.2 {
            continue;
        }
        if r < p.ruin * 0.45 {
            // snapped: one half still on its wall, the other hanging down to the floor side
            let mid = a.lerp(b, 0.45 + 0.1 * rnd(p.seed, 101 + i as u32));
            m.beam(a, mid, 0.24, 0.3, 0.025);
            let drop = (p.h - 0.6).clamp(0.5, 2.5);
            m.beam(b, b.lerp(mid, 0.9) - Y * drop, 0.24, 0.3, 0.025);
            continue;
        }
        let sag = Y * (srnd(p.seed, 102 + i as u32) * 0.02);
        m.beam(a + sag, b - sag, 0.24, 0.3, 0.025);
        if braces {
            for (end, dir) in [(a, sa), (b, -sa)] {
                let top = end + dir * 0.55 - Y * 0.12;
                let foot = end + dir * 0.06 - Y * 0.75;
                m.beam(foot, top, 0.14, 0.14, 0.015);
            }
        }
    }
    m.tone = 0.5;
}

/// Coffered ceiling: a grid of moulded beams with a rosette in every coffer.
pub fn coffers(p: &Piece, m: &mut Mb) {
    let (o, la, sa, ll, sl) = room_axes(p);
    m.layer = p.layer();
    let (nl, ns) = (((ll / 1.2).round() as usize).max(1), ((sl / 1.2).round() as usize).max(1));
    for i in 0..=nl {
        // 1 cm below the ceiling slab: flush, the beam tops z-fought with it
        let a = o + la * (ll * i as f32 / nl as f32) - Y * 0.12;
        m.beam(a, a + sa * sl, 0.18, 0.22, 0.02);
    }
    for j in 0..=ns {
        let a = o + sa * (sl * j as f32 / ns as f32) - Y * 0.12;
        m.beam(a, a + la * ll, 0.18, 0.22, 0.02);
    }
    let ros: [[f32; 2]; 6] = [[0.16, 0.0], [0.16, -0.03], [0.12, -0.06], [0.07, -0.08], [0.03, -0.11], [0.0, -0.12]];
    for i in 0..nl {
        for j in 0..ns {
            let c = o + la * (ll * (i as f32 + 0.5) / nl as f32) + sa * (sl * (j as f32 + 0.5) / ns as f32);
            m.lathe(c - Y * 0.01, Quat::IDENTITY, &ros, 10);
        }
    }
}

/// Gothic rib vault: groin-vault webs over bays along the room (equal-rise pointed arches),
/// diagonal, transverse and wall ribs, bosses at the crowns, springer blocks at the walls.
pub fn rib_vault(p: &Piece, m: &mut Mb) {
    let (o, la, sa, ll, sl) = room_axes(p);
    let web = p.layer();
    let rib_l = if web == LIME { ASHLAR } else { LIME };
    let ceil = o.y;
    let rise = (sl * 0.55).min((p.h - 2.4).max(0.6));
    let ys = ceil - rise - 0.03;
    let nb = ((ll / sl).round() as usize).max(1);
    let bl = ll / nb as f32;
    let surf = |u: f32, v: f32| -> f32 {
        // u along the bay (0..1), v across the room (0..1)
        ys + rise * pointed(u).max(pointed(v))
    };
    let at = |bay: usize, u: f32, v: f32| o + la * (bl * (bay as f32 + u)) + sa * (sl * v) + Y * (surf(u, v) - o.y);
    let g = 20usize;
    for bay in 0..nb {
        m.layer = web;
        m.tone = 0.5;
        for i in 0..g {
            for j in 0..g {
                let (u0, u1, v0, v1) = (i as f32 / g as f32, (i + 1) as f32 / g as f32, j as f32 / g as f32, (j + 1) as f32 / g as f32);
                let c = [at(bay, u0, v0), at(bay, u1, v0), at(bay, u1, v1), at(bay, u0, v1)];
                // split along the diagonal that follows the groin
                let main = (i < g / 2) == (j < g / 2);
                let tris: [[usize; 3]; 2] = if main { [[0, 1, 2], [0, 2, 3]] } else { [[0, 1, 3], [1, 2, 3]] };
                for t in tris {
                    let (a, b, cc) = (c[t[0]], c[t[1]], c[t[2]]);
                    let mut n = (b - a).cross(cc - a).normalize_or(Vec3::NEG_Y);
                    if n.y > 0.0 {
                        n = -n; // webs face down into the room
                    }
                    m.poly(&[a, b, cc], n);
                }
            }
        }
        m.layer = rib_l;
        let rib: [[f32; 2]; 6] = [[-0.08, 0.0], [0.08, 0.0], [0.08, 0.12], [0.035, 0.2], [-0.035, 0.2], [-0.08, 0.12]];
        let mut rib_run = |m: &mut Mb, pts: Vec<Vec3>| {
            let frames: Vec<(Vec3, Vec3)> = (0..pts.len())
                .map(|k| {
                    let t = if k + 1 < pts.len() { pts[k + 1] - pts[k] } else { pts[k] - pts[k - 1] }.normalize_or(Vec3::X);
                    let h = Vec3::new(t.x, 0.0, t.z).normalize_or(Vec3::X);
                    let side = Vec3::new(-h.z, 0.0, h.x);
                    let mut down = t.cross(side).normalize_or(Vec3::NEG_Y);
                    if down.y > 0.0 {
                        down = -down;
                    }
                    (side, down)
                })
                .collect();
            m.sweep_f(&pts, &frames, &rib, false, true, true, false);
        };
        let k = 24;
        // diagonals
        rib_run(m, (0..=k).map(|s| { let t = s as f32 / k as f32; at(bay, t, t) }).collect());
        rib_run(m, (0..=k).map(|s| { let t = s as f32 / k as f32; at(bay, t, 1.0 - t) }).collect());
        // transverse arch at the bay start (and the end of the last bay)
        for u in if bay + 1 == nb { vec![0.0f32, 1.0] } else { vec![0.0f32] } {
            rib_run(m, (0..=k).map(|s| at(bay, u, s as f32 / k as f32)).collect());
        }
        // wall ribs along both side walls
        for v in [0.0f32, 1.0] {
            rib_run(m, (0..=k).map(|s| at(bay, s as f32 / k as f32, v)).collect());
        }
        // boss at the crown
        let crown = at(bay, 0.5, 0.5);
        m.lathe(crown, Quat::from_rotation_x(PI), &[[0.2, -0.02], [0.2, 0.06], [0.15, 0.12], [0.07, 0.17], [0.0, 0.19]], 12);
        // springers where the ribs meet the walls
        for (u, v) in [(0.0f32, 0.0f32), (0.0, 1.0), (1.0, 0.0), (1.0, 1.0)] {
            if u > 0.5 && bay + 1 != nb {
                continue;
            }
            let q = o + la * (bl * (bay as f32 + u)) + sa * (sl * v);
            let inw = la * (if u < 0.5 { 0.16 } else { -0.16 }) + sa * (if v < 0.5 { 0.16 } else { -0.16 });
            let c = Vec3::new(q.x, ys - 0.06, q.z) + inw;
            m.bx(c, Vec3::new(0.2, 0.07, 0.2), Quat::IDENTITY, 0.02);
            m.frustum(c - Y * 0.07, Quat::from_rotation_x(PI), Vec2::splat(0.16), Vec2::splat(0.05), 0.5);
        }
    }
}
