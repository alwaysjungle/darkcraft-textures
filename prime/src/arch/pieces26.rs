//! Architecture piece generators, part 26: gates, fences and vaults. Grand iron gates, wattle
//! fences, barrel vaults.

use super::mesh::*;
use super::pieces::*;
use super::Piece;
use bevy::math::{Quat, Vec3};
use std::f32::consts::{PI, TAU};

const Y: Vec3 = Vec3::Y;

/// Grand iron gate: two tall wrought-iron leaves of spear bars with scroll panels and a
/// rising crest of scrolls round a medallion; drag across the opening (pair it with Gate
/// Piers). Ruined, one leaf hangs askew.
pub fn grand_gate(p: &Piece, m: &mut Mb) {
    if p.pts.len() < 2 {
        return;
    }
    let (a, b) = (p.pts[0], p.pts[1]);
    let Some(g) = segs(&[a, b], false).pop() else { return };
    let s = p.scale;
    let h = 2.6 * s;
    let half = g.len * 0.5;
    let ring = Quat::from_rotation_arc(Y, g.o);
    let base = a.y.min(b.y);
    m.layer = p.layer();
    for (leaf, start, dir) in [(0, a, g.hd), (1, b, -g.hd)] {
        let askew = p.ruin > 0.5 && leaf == 1;
        let r = if askew { Quat::from_axis_angle(g.o, 0.12) } else { Quat::IDENTITY };
        let at = |x: f32, y: f32| Vec3::new(start.x, base, start.z) + r * (dir * x + Y * y);
        let w = half - 0.02;
        // frame: stiles and three rails
        // the stiles run down to the ground, where the leaves pivot
        for x in [0.03f32, w] {
            m.beam(at(x, 0.0), at(x, h), 0.05 * s, 0.05 * s, 0.0);
        }
        for y in [0.1f32, h * 0.55, h - 0.05] {
            m.beam(at(0.03, y), at(w, y), 0.04 * s, 0.05 * s, 0.0);
        }
        // spear bars rising through the top rail, taller toward the middle
        let nb = ((w / (0.12 * s)).floor() as usize).max(3);
        for k in 1..nb {
            let x = w * k as f32 / nb as f32;
            let rise = 0.25 * s + 0.35 * s * (x / w);
            m.tube(at(x, 0.1), at(x, h + rise), 0.012 * s, 4);
            m.lathe(at(x, h + rise), Quat::IDENTITY, &[[0.0, 0.0], [0.025 * s, 0.0], [0.035 * s, 0.04 * s], [0.0, 0.12 * s]], 5);
        }
        // scroll panel: rings and C-scrolls between the lower rails
        let nr = ((w / (0.32 * s)).floor() as usize).max(1);
        for k in 0..nr {
            let x = w * (k as f32 + 0.5) / nr as f32;
            m.torus(at(x, h * 0.33), ring, 0.12 * s, 0.011 * s, 0.0, TAU, 16, 3);
            m.torus(at(x, h * 0.33), ring, 0.05 * s, 0.009 * s, 0.0, TAU, 10, 3);
        }
        for k in 0..nr * 2 {
            let x = w * (k as f32 + 0.5) / (nr * 2) as f32;
            m.torus(at(x, h * 0.78), ring, 0.08 * s, 0.009 * s, 0.0, PI, 10, 3);
        }
    }
    // crest: an arch of scrolls over the middle with a medallion
    let mid = Vec3::new((a.x + b.x) * 0.5, base, (a.z + b.z) * 0.5);
    let arc: Vec<Vec3> = (0..=16).map(|i| {
        let t = i as f32 / 16.0;
        mid + g.hd * ((t - 0.5) * half * 1.4) + Y * (h + 0.4 * s + (t * PI).sin() * 0.7 * s)
    }).collect();
    m.pipe(&arc, 0.02 * s, 4);
    for side in [-1.0f32, 1.0] {
        m.torus(mid + g.hd * (side * half * 0.35) + Y * (h + 0.75 * s), ring, 0.18 * s, 0.012 * s, 0.0, TAU, 16, 3);
    }
    let mc = mid + Y * (h + 1.05 * s);
    m.torus(mc, ring, 0.22 * s, 0.022 * s, 0.0, TAU, 20, 4);
    m.layer = BRONZE;
    m.lathe(mc, ring, &[[0.18 * s, 0.0], [0.15 * s, 0.02 * s], [0.0, 0.035 * s]], 16);
    m.lathe(mc + Y * (0.22 * s), Quat::IDENTITY, &[[0.03 * s, 0.0], [0.05 * s, 0.05 * s], [0.02 * s, 0.1 * s], [0.0, 0.25 * s]], 8);
}

/// Wattle fence: hazel rods woven between upright stakes along the ground, panels of it
/// sagging and broken when ruined.
pub fn wattle_fence(p: &Piece, m: &mut Mb) {
    if p.pts.len() < 2 {
        return;
    }
    let s = p.scale;
    let h = 1.1 * s;
    m.layer = p.layer();
    let mut id = 0u32;
    for g in segs(&p.pts, false) {
        let n = ((g.len / 0.35).floor() as usize).max(2);
        let sag = if p.ruin > 0.3 && rnd(p.seed, id) < p.ruin * 0.5 { 0.35 * s } else { 0.0 };
        // stakes
        for k in 0..=n {
            id += 1;
            let c = g.a.lerp(g.b, k as f32 / n as f32);
            let hh = h + 0.1 * s + 0.08 * srnd(p.seed, id);
            m.tube(c - Y * 0.1, c + Y * hh, 0.025 * s, 5);
        }
        // weavers: rods passing in front of and behind alternate stakes
        let rows = ((h / 0.07).floor() as usize).max(4);
        for r in 0..rows {
            let y = 0.15 + r as f32 * (h - 0.2) / rows as f32;
            if p.ruin > 0.5 && rnd(p.seed, 5000 + id * 31 + r as u32) < 0.15 {
                continue;
            }
            let pts: Vec<Vec3> = (0..=n).map(|k| {
                let t = k as f32 / n as f32;
                let weave = if (k + r) % 2 == 0 { 0.03 } else { -0.03 } * s;
                let dip = sag * (t * PI).sin() * (1.0 - y / h);
                g.a.lerp(g.b, t) + g.o * weave + Y * (y - dip)
            }).collect();
            m.tone = 0.36 + 0.14 * rnd(p.seed, 7000 + r as u32);
            m.pipe(&pts, 0.014 * s, 3);
        }
        m.tone = 0.5;
    }
}

/// Barrel vault: a round stone tunnel vault along the room's length with transverse arches
/// springing from wall pilasters every couple of metres; Romanesque halls, crypts, cellars.
pub fn barrel_vault(p: &Piece, m: &mut Mb) {
    if p.pts.len() < 2 {
        return;
    }
    let (lo, hi) = (p.pts[0], p.pts[1]);
    let (dx, dz) = (hi.x - lo.x, hi.z - lo.z);
    let (la, sa, ll, sl) = if dx >= dz { (Vec3::X, Vec3::Z, dx, dz) } else { (Vec3::Z, Vec3::X, dz, dx) };
    if sl < 1.5 || ll < 1.0 {
        return;
    }
    let ceil = lo.y;
    let r = sl * 0.5;
    let rise = r.min((p.h - 2.2).max(0.6));
    let spring = ceil - rise - 0.02;
    let o = Vec3::new(lo.x, 0.0, lo.z);
    let at = |x: f32, z: f32, y: f32| o + la * x + sa * z + Y * y;
    m.layer = p.layer();
    // the vault shell: smooth quads under an elliptical section, filled up to the ceiling
    let segs_n = 16;
    let nl = ((ll / 0.75).ceil() as usize).max(1);
    let sec = |k: usize| -> (f32, f32) {
        let a = PI * k as f32 / segs_n as f32;
        (r - a.cos() * r, spring + a.sin() * rise)
    };
    for k in 0..segs_n {
        let (z0, y0) = sec(k);
        let (z1, y1) = sec(k + 1);
        for i in 0..nl {
            let (x0, x1) = (ll * i as f32 / nl as f32, ll * (i + 1) as f32 / nl as f32);
            let n0 = -(sa * ((z0 - r) / r.max(0.01)) + Y * ((y0 - spring) / rise.max(0.01))).normalize_or(Y);
            let n1 = -(sa * ((z1 - r) / r.max(0.01)) + Y * ((y1 - spring) / rise.max(0.01))).normalize_or(Y);
            m.tone = 0.46 + 0.08 * rnd(p.seed, (k * 131 + i) as u32);
            let (va, vb, vc, vd) = (m.v(at(x0, z0, y0), n0), m.v(at(x1, z0, y0), n0), m.v(at(x1, z1, y1), n1), m.v(at(x0, z1, y1), n1));
            m.quad(va, vb, vc, vd);
        }
    }
    m.tone = 0.5;
    // transverse arches on pilasters
    let nt = ((ll / 2.2).round() as usize).max(1);
    let rib = if p.layer() == LIME { ASHLAR } else { LIME };
    for i in 0..=nt {
        let x = ll * i as f32 / nt as f32;
        let x = x.clamp(0.2, ll - 0.2);
        m.layer = rib;
        let arch: Vec<Vec3> = (0..=segs_n).map(|k| { let (z, y) = sec(k); at(x, z, y) - Y * 0.08 }).collect();
        for w in arch.windows(2) {
            m.beam(w[0], w[1], 0.32, 0.18, 0.01);
        }
        for side in [0.0f32, 1.0] {
            let z = side * sl + (if side < 0.5 { 0.12 } else { -0.12 });
            let floor = ceil - p.h;
            m.bx(at(x, z, (floor + spring) * 0.5), Vec3::new(0.18, (spring - floor) * 0.5, 0.12), yaw_to(sa), 0.01);
            m.bx(at(x, z, spring - 0.05), Vec3::new(0.22, 0.06, 0.16), yaw_to(sa), 0.008);
        }
    }
}
