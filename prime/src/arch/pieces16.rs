//! Architecture piece generators, part 16: furnishing for great rooms and roads. Covered
//! wagons, pipe organs, scholars' desks, armour stands, banquet tables.

use super::mesh::*;
use super::pieces::*;
use super::Piece;
use bevy::math::{Quat, Vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const Y: Vec3 = Vec3::Y;

/// Covered wagon: a plank box on four spoked wheels, hooped burlap cover, a tongue; a wheel
/// off and the cover torn when ruined.
pub fn covered_wagon(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    let (hl, hw, r) = (1.6 * s, 0.75 * s, 0.55 * s);
    let broken = p.ruin > 0.5;
    let tilt = if broken { Quat::from_axis_angle(fz, 0.08) } else { Quat::IDENTITY };
    let at = |v: Vec3| q + tilt * v;
    m.layer = p.layer();
    // bed and side boards
    for k in 0..6 {
        let x = (k as f32 / 5.0 - 0.5) * 2.0 * (hw - 0.07);
        m.tone = 0.36 + 0.18 * rnd(p.seed, k);
        m.bx(at(fx * x + Y * (r + 0.1)), Vec3::new(0.075, 0.03, hl), tilt * rot, 0.006);
    }
    m.tone = 0.42;
    for sx in [-1.0f32, 1.0] {
        m.bx(at(fx * (sx * hw) + Y * (r + 0.35)), Vec3::new(0.025, 0.25, hl), tilt * rot, 0.006);
    }
    for sz in [-1.0f32, 1.0] {
        m.bx(at(fz * (sz * hl) + Y * (r + 0.35)), Vec3::new(hw, 0.25, 0.025), tilt * rot, 0.006);
    }
    // tongue
    m.beam(at(fz * hl + Y * (r - 0.05)), at(fz * (hl + 1.6 * s) + Y * 0.25), 0.08, 0.08, 0.01);
    m.tone = 0.5;
    // wheels and axles
    for (k, sz) in [-1.0f32, 1.0].iter().enumerate() {
        m.layer = IRON;
        m.tube(at(fz * (sz * (hl - 0.45)) + Y * r - fx * (hw + 0.15)), at(fz * (sz * (hl - 0.45)) + Y * r + fx * (hw + 0.15)), 0.035 * s, 6);
        // a bolster on the axle carries the bed
        m.layer = p.layer();
        m.bx(at(fz * (sz * (hl - 0.45)) + Y * (r + 0.052)), Vec3::new(hw, 0.018, 0.05), tilt * rot, 0.005);
        for (j, sx) in [-1.0f32, 1.0].iter().enumerate() {
            let off = broken && k == 0 && j == 0;
            let c = if off { q + fx * (sx * (hw + 0.7)) + fz * (sz * hl) + Y * 0.06 } else { at(fx * (sx * (hw + 0.12)) + fz * (sz * (hl - 0.45)) + Y * r) };
            let wr = if off { rot } else { tilt * rot * Quat::from_rotation_z(FRAC_PI_2) };
            m.layer = IRON;
            m.torus(c, wr, r, 0.03 * s, 0.0, TAU, 28, 5);
            m.layer = p.layer();
            m.torus(c, wr, r - 0.05 * s, 0.035 * s, 0.0, TAU, 28, 4);
            for sp in 0..10 {
                let a = sp as f32 / 10.0 * TAU;
                m.tube(c, c + wr * Vec3::new(a.cos(), 0.0, a.sin()) * (r - 0.06 * s), 0.018 * s, 4);
            }
            m.lathe(c - wr * (Y * 0.07), wr, &[[0.08 * s, 0.0], [0.08 * s, 0.14]], 8);
        }
    }
    // cover: hoops and a burlap skin over them
    let hoops = 4;
    m.layer = TIMBER;
    let arch = |t: f32, u: f32| -> Vec3 {
        let a = PI * u;
        at(fz * ((t - 0.5) * 2.0 * (hl - 0.05)) + fx * (-a.cos() * (hw - 0.02)) + Y * (r + 0.6 + a.sin() * 0.95 * s))
    };
    for h in 0..hoops {
        let t = h as f32 / (hoops - 1) as f32;
        let pts: Vec<Vec3> = (0..=12).map(|k| arch(t, k as f32 / 12.0)).collect();
        m.pipe(&pts, 0.02 * s, 4);
    }
    m.layer = BURLAP;
    m.tone = 0.55;
    let (nu, nv) = (12usize, 10usize);
    for j in 0..nv {
        for i in 0..nu {
            if broken && rnd(p.seed, (j * 31 + i) as u32) < 0.25 {
                continue;
            }
            let pt = |ii: usize, jj: usize| {
                let base = arch(jj as f32 / nv as f32, ii as f32 / nu as f32);
                // the cloth sags between hoops
                let between = ((jj as f32 / nv as f32) * (hoops - 1) as f32).fract();
                base - Y * (0.06 * (between * PI).sin())
            };
            let (a, b, c, d) = (pt(i, j), pt(i + 1, j), pt(i + 1, j + 1), pt(i, j + 1));
            let mid = (a + b + c + d) * 0.25;
            let rel = mid - at(Y * (r + 0.6));
            let out = rel - (tilt * fz) * rel.dot(tilt * fz);
            let n0 = (b - a).cross(d - a).normalize_or(Y);
            let n0 = if n0.dot(out) < 0.0 { -n0 } else { n0 };
            m.poly(&[a, b, c, d], n0);
            m.poly(&[a - n0 * 0.004, d - n0 * 0.004, c - n0 * 0.004, b - n0 * 0.004], -n0);
        }
    }
    m.tone = 0.5;
}

/// Pipe organ against a wall: a dark oak case in three towers, ranks of bronze pipes stepping
/// up to the middle, a keyboard desk and a bench.
pub fn pipe_organ(p: &Piece, m: &mut Mb) {
    let b = p.pts[0];
    let t = p.pts.get(1).copied().unwrap_or(b + Y * 6.0);
    let n = p.nrm;
    let u = Vec3::new(-n.z, 0.0, n.x);
    let rot = yaw_to(n);
    let s = p.scale;
    let h = (t.y - b.y).clamp(3.0, 9.0) * 0.92;
    let w = 2.4 * s;
    let base = Vec3::new(b.x, b.y, b.z);
    m.layer = p.layer();
    m.tone = 0.35;
    // the case: a lower body and three towers
    m.bx(base + n * 0.45 + Y * 0.6, Vec3::new(w, 0.6, 0.45), rot, 0.02);
    for (k, (x, tw, th)) in [(-0.68f32, 0.32f32, 0.82f32), (0.0, 0.42, 1.0), (0.68, 0.32, 0.82)].iter().enumerate() {
        let c = base + u * (x * w) + n * 0.35;
        let top = h * th;
        m.bx(c + Y * (1.2 + (top - 1.2) * 0.5), Vec3::new(tw * w, (top - 1.2) * 0.5, 0.35), rot, 0.02);
        m.bx(c + n * 0.03 + Y * (top + 0.08), Vec3::new(tw * w + 0.08, 0.08, 0.4), rot, 0.02);
        // pierced cresting
        let mut f = p.clone();
        f.pts = vec![c + n * 0.1 + Y * (top + 0.16)];
        f.scale = 0.45 * s;
        super::pieces2::finial(&f, m);
        // pipes in front of each tower, the tallest in the middle of the rank
        m.layer = BRONZE;
        let np = if k == 1 { 9 } else { 7 };
        for j in 0..np {
            let f = j as f32 / (np - 1) as f32;
            let ph = (top - 1.5) * (0.62 + 0.38 * (1.0 - (f - 0.5).abs() * 2.0));
            let x2 = (f - 0.5) * 2.0 * (tw * w - 0.08);
            let pb = c + u * x2 + n * 0.42 + Y * 1.25;
            let pr = 0.055 * s * (0.85 + 0.3 * (1.0 - (f - 0.5).abs() * 2.0));
            m.lathe(pb, Quat::IDENTITY, &[[0.0, 0.0], [pr * 0.4, 0.0], [pr, 0.18], [pr, ph], [pr * 1.05, ph + 0.02], [0.0, ph + 0.02]], 10);
            // the mouth
            m.ao = 0.2;
            m.bx(pb + n * (pr * 0.9) + Y * 0.32, Vec3::new(pr * 0.55, 0.05, 0.005), rot, 0.0);
            m.ao = 1.0;
        }
        m.layer = p.layer();
    }
    // keyboard desk and bench
    m.tone = 0.4;
    m.bx(base + n * 1.0 + Y * 0.78, Vec3::new(0.75 * s, 0.04, 0.22), rot, 0.008);
    m.layer = PLASTER;
    m.tone = 0.75;
    for k in 0..2 {
        m.bx(base + n * (0.98 + 0.07 * k as f32) + Y * (0.84 + 0.04 * k as f32), Vec3::new(0.62 * s, 0.012, 0.06), rot, 0.002);
    }
    m.layer = p.layer();
    m.tone = 0.38;
    m.bx(base + n * 1.75 + Y * 0.45, Vec3::new(0.7 * s, 0.03, 0.17), rot, 0.008);
    for sx in [-1.0f32, 1.0] {
        m.bx(base + n * 1.75 + u * (sx * 0.6 * s) + Y * 0.22, Vec3::new(0.03, 0.22, 0.15), rot, 0.005);
    }
    m.tone = 0.5;
}

/// Scholar's desk: a sloped writing desk with open books, a candle, an inkwell and scrolls,
/// and a stool.
pub fn scholars_desk(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    m.layer = p.layer();
    for sx in [-1.0f32, 1.0] {
        for sz in [-1.0f32, 1.0] {
            m.beam(q + fx * (sx * 0.6) + fz * (sz * 0.3), q + fx * (sx * 0.6) + fz * (sz * 0.3) + Y * 0.76, 0.06, 0.06, 0.008);
        }
    }
    let tilt = rot * Quat::from_rotation_x(0.18);
    m.bx(q + Y * 0.8, Vec3::new(0.68, 0.03, 0.36), tilt, 0.008);
    m.bx(q - fz * 0.38 + Y * 0.92, Vec3::new(0.68, 0.06, 0.06), rot, 0.008);
    // books: one open, two closed in a stack
    m.layer = PLASTER;
    m.tone = 0.72;
    for sx in [-1.0f32, 1.0] {
        let page = tilt * Quat::from_rotation_z(sx * -0.07);
        m.bx(q + Y * 0.84 + tilt * Vec3::new(sx * 0.13, 0.0, 0.0), Vec3::new(0.12, 0.01, 0.16), page, 0.003);
    }
    for k in 0..2 {
        m.layer = [super::pieces4::CLOTH_RED, OAK][k];
        m.tone = 0.35;
        m.bx(q + fx * 0.45 + Y * (0.86 + 0.06 * k as f32) - fz * 0.15, Vec3::new(0.11, 0.03, 0.15), rot * Quat::from_rotation_y(0.2 * k as f32), 0.006);
    }
    // scrolls
    m.layer = PLASTER;
    m.tone = 0.65;
    for k in 0..3 {
        let c = q - fx * (0.45 - 0.07 * k as f32) + Y * 0.86 - fz * 0.2;
        m.tube(c - fz * 0.14, c + fz * 0.14, 0.025, 8);
    }
    m.tone = 0.5;
    // inkwell and candle
    m.layer = IRON;
    m.lathe(q + fx * 0.3 - fz * 0.28 + Y * 0.95, Quat::IDENTITY, &[[0.0, 0.0], [0.03, 0.0], [0.035, 0.03], [0.015, 0.05], [0.0, 0.05]], 8);
    let mut c = p.clone();
    c.pts = vec![q - fx * 0.15 - fz * 0.3 + Y * 0.95];
    c.seed = p.seed ^ 7;
    super::pieces2::candles(&c, m);
    // stool
    m.layer = p.layer();
    m.lathe(q + fz * 0.65, Quat::IDENTITY, &[[0.2, 0.42], [0.2, 0.46], [0.0, 0.47]], 10);
    for k in 0..3 {
        let a = k as f32 / 3.0 * TAU;
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        m.tube(q + fz * 0.65 + d * 0.2, q + fz * 0.65 + d * 0.12 + Y * 0.42, 0.02, 4);
    }
}

/// Armour stand: a wooden T-stand hung with a suit of plate (cuirass, faulds, pauldrons,
/// gorget, helm by seed), a shield leaning against it; the helm fallen when ruined.
pub fn armour_stand(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    m.layer = OAK;
    m.tone = 0.4;
    m.bx(q + Y * 0.04, Vec3::new(0.3, 0.04, 0.06) * s, rot, 0.01);
    m.bx(q + Y * 0.04, Vec3::new(0.06, 0.04, 0.3) * s, rot, 0.01);
    m.tube(q + Y * 0.08, q + Y * (1.62 * s), 0.03 * s, 6);
    m.beam(q + Y * (1.38 * s) - fx * (0.3 * s), q + Y * (1.38 * s) + fx * (0.3 * s), 0.05, 0.05, 0.008);
    m.layer = IRON;
    m.tone = 0.42;
    // cuirass: breast and back as one flattened shell, a ridge down the front
    let cu = [[0.15, 0.0], [0.17, 0.06], [0.2, 0.22], [0.21, 0.32], [0.19, 0.4], [0.12, 0.46], [0.07, 0.48]];
    m.lathe_s(q + Y * (0.92 * s), rot, Vec3::new(1.2, 1.0, 0.8) * s, &cu, 16, (0, 0.0));
    m.beam(q + fz * (0.165 * s) + Y * (0.98 * s), q + fz * (0.17 * s) + Y * (1.3 * s), 0.012, 0.012, 0.004);
    // faulds: three overlapping lames below the waist, then two tassets
    for k in 0..3 {
        let y = (0.9 - 0.06 * k as f32) * s;
        let r = (0.18 + 0.012 * k as f32) * s;
        m.lathe_s(q + Y * y, rot, Vec3::new(1.2, 1.0, 0.82), &[[r, -0.05 * s], [r + 0.01 * s, 0.0], [r - 0.01 * s, 0.02 * s]], 16, (0, 0.0));
    }
    for sx in [-1.0f32, 1.0] {
        let c = q + fx * (sx * 0.12 * s) + fz * (0.13 * s) + Y * (0.66 * s);
        m.bx(c, Vec3::new(0.08, 0.1, 0.012) * s, rot * Quat::from_rotation_z(sx * 0.12), 0.004);
    }
    // gorget and pauldrons of stacked lames over the bar ends
    m.torus(q + Y * (1.42 * s), rot, 0.09 * s, 0.025 * s, 0.0, TAU, 14, 5);
    for sx in [-1.0f32, 1.0] {
        let sh = q + fx * (sx * 0.24 * s) + Y * (1.36 * s);
        let tilt = rot * Quat::from_rotation_z(-sx * 0.5);
        for k in 0..3 {
            let rr = (0.13 - 0.025 * k as f32) * s;
            m.lathe(sh + tilt * (Y * (0.035 * k as f32 * s)), tilt, &[[rr, -0.02], [rr + 0.012, 0.0], [rr * 0.6, 0.05 * s], [0.0, 0.06 * s]], 12);
        }
        // a vambrace hanging below
        m.tube(sh + fx * (sx * 0.06 * s) - Y * (0.12 * s), sh + fx * (sx * 0.08 * s) - Y * (0.45 * s), 0.045 * s, 8);
    }
    // helm: a flat-topped great helm or a rounded bascinet, by seed; on the floor when ruined
    let fallen = p.ruin > 0.5;
    let (hc, hr) = if fallen {
        (q + fx * (0.45 * s) + fz * (0.25 * s), rot * Quat::from_rotation_x(1.4))
    } else {
        (q + Y * (1.46 * s), rot)
    };
    let great = p.seed % 2 == 0;
    let prof: &[[f32; 2]] = if great {
        &[[0.0, 0.0], [0.12, 0.0], [0.13, 0.06], [0.13, 0.24], [0.11, 0.29], [0.0, 0.3]]
    } else {
        &[[0.0, 0.0], [0.12, 0.0], [0.125, 0.12], [0.11, 0.22], [0.07, 0.3], [0.0, 0.34]]
    };
    let prof: Vec<[f32; 2]> = prof.iter().map(|v| [v[0] * s, v[1] * s]).collect();
    m.lathe(if fallen { hc + Y * (0.12 * s) } else { hc }, hr, &prof, 16);
    if !fallen {
        m.ao = 0.15;
        m.bx(hc + fz * (0.128 * s) + Y * (0.19 * s), Vec3::new(0.09, 0.012, 0.006) * s, rot, 0.0);
        if great {
            for k in 0..4 {
                m.bx(hc + fz * (0.126 * s) + fx * ((0.03 + 0.02 * k as f32) * s) + Y * (0.1 * s), Vec3::new(0.004, 0.025, 0.004) * s, rot, 0.0);
            }
        }
        m.ao = 1.0;
    }
    m.tone = 0.5;
    // a shield leaning against the stand
    let mut sh = p.clone();
    sh.pts = vec![q - fx * (0.42 * s) + fz * (0.18 * s) + Y * (0.42 * s)];
    sh.nrm = (fz - fx * 0.4 + Y * 0.25).normalize();
    sh.scale = 0.62 * s;
    sh.mat = 0;
    sh.def = "Heraldic Shield";
    super::pieces3::shield(&sh, m);
}

/// Banquet table: a long trestle table laid with plates, goblets, candlesticks and a platter.
pub fn banquet_table(p: &Piece, m: &mut Mb) {
    let q = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let (fx, fz) = (rot * Vec3::X, rot * Vec3::Z);
    let s = p.scale;
    let hl = 2.2 * s;
    m.layer = p.layer();
    for k in 0..5 {
        let z = (k as f32 / 4.0 - 0.5) * 0.9;
        m.tone = 0.38 + 0.14 * rnd(p.seed, k);
        m.bx(q + Y * 0.78 + fz * z, Vec3::new(hl, 0.03, 0.09), rot, 0.006);
    }
    m.tone = 0.42;
    for sx in [-0.8f32, 0.0, 0.8] {
        for sz in [-1.0f32, 1.0] {
            let top = q + fx * (sx * hl) + Y * 0.74;
            m.beam(top + fz * (sz * 0.4) - Y * 0.74, top, 0.07, 0.07, 0.01);
        }
    }
    m.tone = 0.5;
    // the table setting
    let n = ((2.0 * hl) / 0.6).floor() as usize;
    for i in 0..n {
        let x = (i as f32 + 0.5) / n as f32 * 2.0 * hl - hl;
        for side in [-1.0f32, 1.0] {
            let c = q + fx * x + fz * (side * 0.3) + Y * 0.81;
            m.layer = IRON;
            m.lathe(c, Quat::IDENTITY, &[[0.0, 0.0], [0.1, 0.0], [0.12, 0.015], [0.0, 0.012]], 12);
            m.layer = BRONZE;
            let gc = c + fx * 0.14 - fz * (side * 0.08);
            m.lathe(gc, Quat::IDENTITY, &[[0.0, 0.0], [0.035, 0.0], [0.01, 0.02], [0.01, 0.09], [0.035, 0.11], [0.04, 0.17], [0.0, 0.16]], 8);
        }
    }
    for k in 0..3 {
        let x = (k as f32 - 1.0) * hl * 0.6;
        m.layer = BRONZE;
        m.lathe(q + fx * x + Y * 0.81, Quat::IDENTITY, &[[0.06, 0.0], [0.03, 0.03], [0.02, 0.25], [0.04, 0.27], [0.0, 0.28]], 8);
        let l = m.layer;
        m.layer = PLASTER;
        m.tone = 0.8;
        m.lathe(q + fx * x + Y * 1.09, Quat::IDENTITY, &[[0.02, 0.0], [0.02, 0.14], [0.0, 0.145]], 6);
        m.tone = 0.5;
        m.glow = 5.0;
        m.lathe(q + fx * x + Y * 1.235, Quat::IDENTITY, &[[0.0, 0.0], [0.012, 0.012], [0.014, 0.03], [0.0, 0.06]], 5);
        m.glow = 0.0;
        m.layer = l;
        m.lights.push(q + fx * x + Y * 1.35);
    }
    // a platter in the middle
    m.layer = IRON;
    m.lathe(q + Y * 0.81 + fx * (hl * 0.3), Quat::IDENTITY, &[[0.0, 0.0], [0.25, 0.0], [0.28, 0.03], [0.0, 0.02]], 16);
}
