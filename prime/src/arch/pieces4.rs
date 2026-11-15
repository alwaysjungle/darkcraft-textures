//! Architecture piece generators, part 4: cloth. Banners, tapestries, standards, flags,
//! curtains, carpet runners, rugs and tattered drapes, built as double-sided draped sheets
//! (gold-embroidered emblems are cells of the same sheet, so they drape with it). Ruin
//! tears the hems.

use super::mesh::*;
use super::pieces::*;
use super::Piece;
use bevy::math::{Quat, Vec3};
use std::f32::consts::{PI, TAU};

const Y: Vec3 = Vec3::Y;
pub const CLOTH_RED: u32 = 21;
pub const CLOTH_BLUE: u32 = 22;

/// The other cloth colour (borders, linings).
fn other(l: u32) -> u32 {
    if l == CLOTH_RED { CLOTH_BLUE } else { CLOTH_RED }
}

/// Double-sided sheet over a (nu x nv) grid. `pt(i, j)` places grid points (None = torn
/// away), `cell(i, j)` picks each cell's layer. `front` orients the normals.
fn sheet(m: &mut Mb, nu: usize, nv: usize, pt: &dyn Fn(usize, usize) -> Option<Vec3>, cell: &dyn Fn(usize, usize) -> u32, front: Vec3, two_sided: bool) {
    let grid: Vec<Vec<Option<Vec3>>> = (0..=nv).map(|j| (0..=nu).map(|i| pt(i, j)).collect()).collect();
    let at = |i: isize, j: isize| -> Option<Vec3> {
        if i < 0 || j < 0 || i > nu as isize || j > nv as isize {
            None
        } else {
            grid[j as usize][i as usize]
        }
    };
    let nrm = |i: usize, j: usize| -> Vec3 {
        let (ii, jj) = (i as isize, j as isize);
        let c = at(ii, jj).unwrap_or(Vec3::ZERO);
        let du = match (at(ii + 1, jj), at(ii - 1, jj)) {
            (Some(a), Some(b)) => a - b,
            (Some(a), None) => a - c,
            (None, Some(b)) => c - b,
            _ => Vec3::X,
        };
        let dv = match (at(ii, jj + 1), at(ii, jj - 1)) {
            (Some(a), Some(b)) => a - b,
            (Some(a), None) => a - c,
            (None, Some(b)) => c - b,
            _ => Vec3::Y,
        };
        let n = du.cross(dv).normalize_or(front);
        if n.dot(front) < 0.0 { -n } else { n }
    };
    let saved = m.layer;
    for j in 0..nv {
        for i in 0..nu {
            let (Some(a), Some(b), Some(c), Some(d)) = (grid[j][i], grid[j][i + 1], grid[j + 1][i + 1], grid[j + 1][i]) else { continue };
            m.layer = cell(i, j);
            let ns = [nrm(i, j), nrm(i + 1, j), nrm(i + 1, j + 1), nrm(i, j + 1)];
            let ps = [a, b, c, d];
            for side in if two_sided { [1.0f32, -1.0].as_slice() } else { [1.0f32].as_slice() } {
                let k: Vec<u32> = (0..4).map(|q| m.v(ps[q] + ns[q] * (0.002 * side), ns[q] * *side)).collect();
                m.quad(k[0], k[1], k[2], k[3]);
            }
        }
    }
    m.layer = saved;
}

/// Torn hem: the lowest fraction of rows each column keeps (1 = whole).
fn hem(p: &Piece, i: usize) -> f32 {
    if p.ruin <= 0.0 {
        return 1.0;
    }
    1.0 - p.ruin * 0.45 * rnd(p.seed, 900 + i as u32).powf(0.7) - p.ruin * 0.1 * rnd(p.seed, 950 + i as u32 / 2)
}

/// Gold cross emblem cells on a banner grid.
fn cross_cell(i: usize, j: usize, nu: usize, nv: usize) -> bool {
    let (t, v) = ((i as f32 + 0.5) / nu as f32, (j as f32 + 0.5) / nv as f32);
    ((t - 0.5).abs() < 0.09 && (0.14..0.62).contains(&v)) || ((v - 0.3).abs() < 0.035 && (t - 0.5).abs() < 0.3)
}

/// Banner hung flat on a wall from an iron rod on brackets; pointed hem, gold cross.
pub fn banner(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let n = p.nrm;
    let u = Vec3::new(-n.z, 0.0, n.x);
    let s = p.scale;
    let (w, len) = (0.95 * s, 3.2 * s);
    m.layer = IRON;
    let rod = q + n * 0.14;
    m.tube(rod - u * (w * 0.5 + 0.1), rod + u * (w * 0.5 + 0.1), 0.018, 6);
    for sx in [-1.0f32, 1.0] {
        m.tube(q + u * (sx * w * 0.45) + n * 0.005, rod + u * (sx * w * 0.45), 0.012, 5);
        m.lathe(rod + u * (sx * (w * 0.5 + 0.1)), Quat::from_rotation_arc(Y, u * sx), &[[0.02, 0.0], [0.035, 0.03], [0.0, 0.06]], 6);
    }
    let (nu, nv) = (12usize, 36usize);
    let layer = p.layer();
    let pt = |i: usize, j: usize| -> Option<Vec3> {
        let t = i as f32 / nu as f32;
        let v = j as f32 / nv as f32;
        // torn hem: rows past it fold onto it (a smooth ragged edge, not stair steps)
        let v = v.min(hem(p, i));
        let taper = if v > 0.8 { 1.0 - (v - 0.8) / 0.2 } else { 1.0 };
        let x = (t - 0.5) * w * taper.max(0.02);
        let z = 0.12 + 0.03 * (v * 7.0 + t * 3.0 + p.seed as f32).sin() * v.min(0.6) + 0.015 * (t * 9.0).sin();
        Some(q + u * x + n * z - Y * (0.05 + v * len))
    };
    let cell = |i: usize, j: usize| if cross_cell(i, j, nu, nv) { PLASTER } else { layer };
    sheet(m, nu, nv, &pt, &cell, n, true);
}

/// Wide tapestry on a wooden rod: bordered field with a gold lozenge and cross.
pub fn tapestry(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let n = p.nrm;
    let u = Vec3::new(-n.z, 0.0, n.x);
    let s = p.scale;
    let (w, len) = (2.6 * s, 3.4 * s);
    m.layer = TIMBER;
    m.tube(q + n * 0.08 - u * (w * 0.5 + 0.15), q + n * 0.08 + u * (w * 0.5 + 0.15), 0.03, 8);
    let (nu, nv) = (26usize, 34usize);
    let layer = p.layer();
    let pt = |i: usize, j: usize| -> Option<Vec3> {
        let t = i as f32 / nu as f32;
        let v = j as f32 / nv as f32;
        // torn hem: rows past it fold onto it (a smooth ragged edge, not stair steps)
        let v = v.min(hem(p, i));
        let z = 0.1 + 0.025 * (t * TAU * 3.0).sin() * (0.3 + v * 0.7);
        Some(q + u * ((t - 0.5) * w) + n * z - Y * (0.04 + v * len))
    };
    let cell = |i: usize, j: usize| {
        let (t, v) = ((i as f32 + 0.5) / nu as f32, (j as f32 + 0.5) / nv as f32);
        let border = !(0.06..0.94).contains(&t) || !(0.05..0.95).contains(&v);
        let inner = (!(0.09..0.91).contains(&t) || !(0.08..0.92).contains(&v)) && !border;
        let loz = (t - 0.5).abs() * 1.6 + (v - 0.45).abs() < 0.3 && (t - 0.5).abs() * 1.6 + (v - 0.45).abs() > 0.25;
        let cross = ((t - 0.5).abs() < 0.03 && (v - 0.45).abs() < 0.17) || ((v - 0.42).abs() < 0.025 && (t - 0.5).abs() < 0.1);
        if border {
            other(layer)
        } else if inner || loz || cross {
            BRONZE
        } else {
            layer
        }
    };
    sheet(m, nu, nv, &pt, &cell, n, true);
}

/// Standard: a pole with a crossbar and a long banner (war camps, roadsides, arenas).
pub fn pole_banner(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    let h = 4.2 * s;
    m.layer = TIMBER;
    m.lathe(q - Y * 0.3, Quat::IDENTITY, &[[0.06, 0.0], [0.05, h + 0.3], [0.0, h + 0.36]], 8);
    m.beam(q + Y * (h - 0.15) - fx * 0.6, q + Y * (h - 0.15) + fx * 0.6, 0.06, 0.06, 0.01);
    m.layer = IRON;
    m.lathe(q + Y * (h + 0.3), Quat::IDENTITY, &[[0.03, 0.0], [0.05, 0.05], [0.015, 0.12], [0.045, 0.22], [0.0, 0.42]], 6);
    let (nu, nv) = (10usize, 30usize);
    let layer = p.layer();
    let (w, len) = (1.1 * s, 2.6 * s);
    let top = q + Y * (h - 0.18);
    let pt = |i: usize, j: usize| -> Option<Vec3> {
        let t = i as f32 / nu as f32;
        let v = j as f32 / nv as f32;
        // torn hem: rows past it fold onto it (a smooth ragged edge, not stair steps)
        let v = v.min(hem(p, i));
        // swallowtail hem: a V notch cut up into the middle
        let v = v.min(0.8 + 0.2 * ((t - 0.5).abs() * 2.0).powf(0.8));
        let wave = 0.06 * (v * 5.0 + t * 2.0 + p.seed as f32 * 0.7).sin() * v;
        Some(top + fx * ((t - 0.5) * w) + fz * (0.07 + wave) - Y * (v * len))
    };
    let cell = |i: usize, j: usize| if cross_cell(i, j, nu, nv) { PLASTER } else { layer };
    sheet(m, nu, nv, &pt, &cell, fz, true);
}

/// Flagpole with a waving flag.
pub fn flagpole(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let fx = rot * Vec3::X;
    let s = p.scale;
    let h = 7.0 * s;
    m.layer = IRON;
    m.lathe(q - Y * 0.2, Quat::IDENTITY, &[[0.12, 0.0], [0.1, 0.3], [0.06, 0.4], [0.045, h], [0.07, h + 0.05], [0.0, h + 0.15]], 8);
    let (nu, nv) = (24usize, 12usize);
    let layer = p.layer();
    let (fl, fh) = (2.2 * s, 1.3 * s);
    let top = q + Y * (h - 0.1);
    let pt = |i: usize, j: usize| -> Option<Vec3> {
        let t = i as f32 / nu as f32;
        let v = j as f32 / nv as f32;
        if t > hem(p, j) + 1e-3 {
            return None;
        }
        let wave = 0.18 * t * (t * 7.0 - v * 1.5 + p.seed as f32).sin();
        let droop = 0.25 * t * t;
        Some(top + fx * (0.06 + t * fl) + rot * Vec3::Z * wave - Y * (v * fh + droop))
    };
    let cell = |i: usize, j: usize| {
        let (t, v) = ((i as f32 + 0.5) / nu as f32, (j as f32 + 0.5) / nv as f32);
        if (v - 0.5).abs() < 0.1 || (t - 0.32).abs() < 0.05 { BRONZE } else { layer }
    };
    sheet(m, nu, nv, &pt, &cell, rot * Vec3::Z, true);
}

/// Curtains drawn aside in an opening, gathered and tied back, on an iron rod.
pub fn curtains(p: &Piece, m: &mut Mb) {
    let (lo, hi) = (p.pts[0], p.pts[1]);
    let u = p.dir;
    let n = p.nrm;
    let wid = (hi - lo).dot(u).max(0.5);
    let hgt = (hi.y - lo.y).max(0.8);
    let top = lo + Y * (hgt + 0.25) + n * 0.12;
    m.layer = IRON;
    m.tube(top - u * 0.25, top + u * (wid + 0.25), 0.015, 6);
    let layer = p.layer();
    for (side, x0) in [(1.0f32, -0.15f32), (-1.0, wid + 0.15)] {
        let (nu, nv) = (16usize, 28usize);
        let gw = wid * 0.3;
        let pt = |i: usize, j: usize| -> Option<Vec3> {
            let t = i as f32 / nu as f32;
            let v = j as f32 / nv as f32;
            // tie-back pinches the curtain toward the jamb at 60% height
            let pinch = 1.0 - 0.65 * (-((v - 0.62) * 6.0).powi(2)).exp();
            let x = x0 + side * t * gw * pinch;
            let pleat = 0.05 * (t * PI * 7.0).sin() * (0.5 + 0.5 * pinch);
            Some(top + u * x + n * pleat - Y * (0.03 + v * (hgt + 0.3)))
        };
        sheet(m, nu, nv, &pt, &|_, _| layer, n, true);
        m.layer = BRONZE;
        m.torus(top - Y * ((hgt + 0.3) * 0.62) + u * (x0 + side * gw * 0.18), Quat::IDENTITY, gw * 0.22, 0.012, 0.0, TAU, 12, 4);
    }
}

/// Carpet runner along the floor between two points, bordered.
pub fn carpet(p: &Piece, m: &mut Mb) {
    let (a, b) = (p.pts[0], *p.pts.last().unwrap());
    let Some(s) = segs(&[a, b], false).pop() else { return };
    let w = 1.5 * p.scale;
    let nv = ((s.len / 0.25).ceil() as usize).max(2);
    let nu = 8usize;
    let layer = p.layer();
    let pt = |i: usize, j: usize| -> Option<Vec3> {
        let t = i as f32 / nu as f32;
        let v = j as f32 / nv as f32;
        let wr = 0.008 * (v * s.len * 2.3 + t * 2.0 + p.seed as f32).sin() * (1.0 - (t - 0.5).abs() * 2.0);
        Some(a.lerp(b, v) + s.o * ((t - 0.5) * w) + Y * (0.012 + wr))
    };
    let cell = |i: usize, j: usize| {
        let v = (j as f32 + 0.5) / nv as f32;
        if i == 0 || i == nu - 1 || v * s.len < 0.25 || (1.0 - v) * s.len < 0.25 { other(layer) } else if i == 1 || i == nu - 2 { BRONZE } else { layer }
    };
    sheet(m, nu, nv, &pt, &cell, Y, false);
    m.layer = layer;
    for side in [-1.0f32, 1.0] {
        let e = s.o * (side * w * 0.5);
        m.poly(&[a + e, b + e, b + e + Y * 0.012, a + e + Y * 0.012], s.o * side);
    }
}

/// Rectangular rug with a border and a central medallion.
pub fn rug(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let (w, l) = (2.0 * p.scale, 3.0 * p.scale);
    let (nu, nv) = (16usize, 24usize);
    let layer = p.layer();
    let pt = |i: usize, j: usize| -> Option<Vec3> {
        let t = i as f32 / nu as f32;
        let v = j as f32 / nv as f32;
        Some(q + fx * ((t - 0.5) * w) + fz * ((v - 0.5) * l) + Y * 0.012)
    };
    let cell = |i: usize, j: usize| {
        let (t, v) = ((i as f32 + 0.5) / nu as f32, (j as f32 + 0.5) / nv as f32);
        let edge = !(0.08..0.92).contains(&t) || !(0.06..0.94).contains(&v);
        let medal = ((t - 0.5) * w).powi(2) / 0.25 + ((v - 0.5) * l).powi(2) / 0.6 < 1.0;
        if edge { other(layer) } else if medal { BRONZE } else { layer }
    };
    sheet(m, nu, nv, &pt, &cell, Y, false);
}

/// Tattered strips of cloth hanging from a ceiling or beam.
pub fn drapes(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let fx = rot * Vec3::X;
    let k = 3 + p.seed % 3;
    let layer = p.layer();
    for strip in 0..k {
        let w = 0.3 + 0.35 * rnd(p.seed, strip);
        let len = (0.9 + 1.8 * rnd(p.seed, 10 + strip)).min((p.h - 1.4).max(0.6));
        let c = q + fx * ((strip as f32 - (k - 1) as f32 * 0.5) * 0.55 + srnd(p.seed, 20 + strip) * 0.1);
        let (nu, nv) = (4usize, 14usize);
        let sway = srnd(p.seed, 30 + strip) * 0.15;
        let pt = |i: usize, j: usize| -> Option<Vec3> {
            let t = i as f32 / nu as f32;
            let v = j as f32 / nv as f32;
            if v > 1.0 - 0.4 * rnd(p.seed, 100 + strip * 10 + i as u32) {
                return None;
            }
            Some(c + fx * ((t - 0.5) * w * (1.0 - v * 0.3)) + rot * Vec3::Z * (sway * v * v + 0.03 * (v * 9.0 + t * 4.0).sin()) - Y * (v * len))
        };
        let lay = if strip % 2 == 0 { layer } else { other(layer) };
        sheet(m, nu, nv, &pt, &|_, _| lay, rot * Vec3::Z, true);
    }
}
