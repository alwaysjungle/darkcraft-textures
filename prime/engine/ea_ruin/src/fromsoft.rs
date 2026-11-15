//! Pass 18: FromSoft set-dressing ruin tools (all sub-voxel surface decals, so they work on voxels and thin pieces):
//! * `BloodSpatter { dir, old }` — Yharnam: fresh glossy red spray (elongated along the impact direction, satellite
//!   droplets, drips on walls, pool on the floor) or old dried brown-black stains (bigger, flatter, faded, no gloss).
//! * `ClawGouge { normal, dir }` — beast claws: 3–5 parallel raking grooves, tapered at both ends, splintered rim.
//! * `CobwebDust` — webs strung across upper inside corners (wall/ceiling, post/beam) and dust drifts on ledges and
//!   along floor/wall seams (catacombs, interiors).
use super::*;
use crate::pieces::Piece;

/// combined scene distance (voxels + thin pieces)
pub(crate) fn scene_d(w: &World, ps: &[Piece], p: Vec3) -> f32 { ps.iter().filter(|k| !k.gone).map(|k| k.sd(p)).fold(w.sample(p), f32::min) }
pub(crate) fn scene_n(w: &World, ps: &[Piece], p: Vec3) -> Vec3 { let e = 0.03; let f = |o: Vec3| scene_d(w, ps, p + o);
    Vec3::new(f(Vec3::X * e) - f(-Vec3::X * e), f(Vec3::Y * e) - f(-Vec3::Y * e), f(Vec3::Z * e) - f(-Vec3::Z * e)).normalize_or(Vec3::Y) }
/// sphere-trace from p along d; hit point (just outside) within maxd
pub(crate) fn trace(w: &World, ps: &[Piece], p: Vec3, d: Vec3, maxd: f32) -> Option<Vec3> {
    let mut t = 0.0; while t < maxd { let q = p + d * t; let s = scene_d(w, ps, q); if s < 0.02 { return Some(q - d * 0.02); } t += s.clamp(0.02, 0.25); } None }
fn on_piece(ps: &[Piece], p: Vec3) -> bool { ps.iter().any(|k| !k.gone && k.sd(p).abs() < 0.06) }

pub fn spatter(w: &World, ps: &[Piece], op: &RuinOp, dir: Vec3, old: bool, out: &mut Vec<Decal>) {
    let c = Vec3::from(op.at); let d0 = dir.normalize_or(Vec3::NEG_Z); let mut rng = Rng(op.seed ^ 0xb100d);
    let kind = if old { DecalKind::BloodOld } else { DecalKind::BloodSpat };
    let n = (if old { 26.0 } else { 70.0 } * op.strength.max(0.2)) as usize;
    for i in 0..n {
        // cone around dir (wide), gravity-biased
        let sp = if i < n / 6 { 0.25 } else { 0.85 }; let r = Vec3::new(rng.r(-1.0, 1.0), rng.r(-1.0, 0.4), rng.r(-1.0, 1.0)) * sp;
        let rd = (d0 + r + Vec3::NEG_Y * rng.r(0.0, 0.5)).normalize();
        let Some(h) = trace(w, ps, c, rd, op.radius) else { continue };
        let nn = scene_n(w, ps, h); let dist = (h - c).length();
        // elongation from grazing angle; size falls with distance (big near, droplets far)
        let graze = (1.0 - rd.dot(-nn).clamp(0.0, 1.0)).clamp(0.0, 0.85);
        let tang = (rd - nn * rd.dot(nn)).normalize_or(nn.any_orthonormal_vector());
        let base = if i < n / 6 { 0.35 } else { 0.12 } * (1.0 - dist / op.radius * 0.6) * rng.r(0.6, 1.3) * if old { 1.5 } else { 1.0 };
        let len = base * (1.0 + graze * 2.5);
        out.push(Decal { kind, pts: vec![h.to_array(), (h + tang * len).to_array()], normal: nn.to_array(), width: base });
        // drips run down steep faces from big fresh hits
        if !old && nn.y.abs() < 0.4 && base > 0.15 && rng.f() < 0.6 { let mut pts = vec![h.to_array()]; let mut p = h; let l = rng.r(0.3, 1.1);
            for _ in 0..8 { p += Vec3::NEG_Y * l / 8.0 + tang * rng.r(-0.01, 0.01); let q = p - nn * 0.1; let Some(s) = trace(w, ps, q + nn * 0.3, -nn, 0.6) else { break }; p = s; pts.push(p.to_array()); }
            if pts.len() > 2 { out.push(Decal { kind: DecalKind::BloodDrip, pts, normal: nn.to_array(), width: rng.r(0.02, 0.05) }); } }
    }
    // pool / old dried puddle under the source
    if let Some(f) = trace(w, ps, c, Vec3::NEG_Y, 6.0) { let s = if old { 1.1 } else { 0.7 } * op.strength.max(0.3);
        out.push(Decal { kind, pts: vec![f.to_array(), (f + Vec3::new(d0.x, 0.0, d0.z).normalize_or(Vec3::X) * s * 1.3).to_array()], normal: [0.0, 1.0, 0.0], width: s }); }
}

pub fn claw(w: &World, ps: &[Piece], op: &RuinOp, normal: Vec3, dir: Vec3, out: &mut Vec<Decal>) {
    let n0 = normal.normalize_or(Vec3::Z); let c = Vec3::from(op.at); let mut rng = Rng(op.seed ^ 0xc1a3);
    let Some(h) = trace(w, ps, c + n0 * 1.0, -n0, 3.0) else { return };
    let n = scene_n(w, ps, h); let t = (dir - n * dir.dot(n)).normalize_or(n.any_orthonormal_vector()); let b = n.cross(t);
    let claws = 3 + (op.seed % 3) as usize; let len = op.radius.max(0.4); let gap = 0.09 * op.strength.max(0.5) + 0.04;
    let wood = on_piece(ps, h);
    for k in 0..claws { let off = (k as f32 - (claws as f32 - 1.0) * 0.5) * gap * rng.r(0.85, 1.15);
        let l = len * rng.r(0.75, 1.05); let s0 = rng.r(-0.1, 0.1) * len; let bend = rng.r(-0.08, 0.08);
        let mut pts = vec![]; let steps = 14;
        for i in 0..=steps { let u = i as f32 / steps as f32; let q = h + t * (s0 + u * l - l * 0.5) + b * (off + bend * (u - 0.5) * (u - 0.5) * 4.0 * len);
            if let Some(s) = trace(w, ps, q + n * 0.4, -n, 1.0) { pts.push(s.to_array()); } }
        if pts.len() > 4 { out.push(Decal { kind: DecalKind::Gouge, pts, normal: n.to_array(), width: if wood { 0.035 } else { 0.03 } * op.strength.max(0.6) }); } }
}

pub fn cobweb_dust(w: &World, ps: &[Piece], op: &RuinOp, out: &mut Vec<Decal>) {
    let c = Vec3::from(op.at); let r = op.radius; let mut rng = Rng(op.seed ^ 0xd057); let st = 0.25;
    let solid = |p: Vec3| scene_d(w, ps, p) < 0.0;
    let ax = [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z];
    let (a, bb) = ((c - Vec3::splat(r)) / st, (c + Vec3::splat(r)) / st); let mut webs = 0; let mut dust = 0;
    for z in a.z as i32..=bb.z as i32 { for y in a.y as i32..=bb.y as i32 { for x in a.x as i32..=bb.x as i32 {
        let p = Vec3::new(x as f32, y as f32, z as f32) * st; if (p - c).length() > r { continue; }
        let dd = scene_d(w, ps, p); if !(0.05..0.35).contains(&dd) { continue; }
        let up = trace(w, ps, p, Vec3::Y, 0.6); let dn = trace(w, ps, p, Vec3::NEG_Y, 0.4);
        let hz: Vec<(Vec3, Vec3)> = ax.iter().filter_map(|&d| trace(w, ps, p, d, 0.6).map(|h| (d, h))).collect();
        let hsh = hash((x as u32).wrapping_mul(73856093) ^ (y as u32).wrapping_mul(19349663) ^ (z as u32).wrapping_mul(83492791) ^ op.seed);
        // web: upper inside corner (ceiling/beam above + wall/post beside), or two walls meeting
        if let (Some(u), Some((d, hw))) = (up, hz.first()) { if hsh % 3 == 0 && webs < 60 {
            let s = rng.r(0.35, 0.8) * op.strength.max(0.5); let corner = Vec3::new(if d.x != 0.0 { hw.x } else { p.x }, u.y, if d.z != 0.0 { hw.z } else { p.z });
            // triangle: corner, down the wall, out along the ceiling (sag point via width)
            let along = -*d; let side = d.cross(Vec3::Y) * rng.r(-0.3, 0.3);
            out.push(Decal { kind: DecalKind::Cobweb, pts: vec![corner.to_array(), (corner - Vec3::Y * s + side).to_array(), (corner + along * s - side).to_array()], normal: (along - Vec3::Y).normalize().to_array(), width: rng.r(0.08, 0.2) });
            webs += 1; } }
        // dust: on up-facing surfaces, strongest where a wall rises beside (seams, ledges, beam tops)
        if let Some(f) = dn { let nf = scene_n(w, ps, f); if nf.y > 0.75 && (!hz.is_empty() || up.is_some()) && hsh % 2 == 0 && dust < 400 {
            let s = rng.r(0.18, 0.4) * op.strength.max(0.5); let t = hz.first().map(|(d, _)| d.cross(Vec3::Y)).unwrap_or(Vec3::X);
            let pull = hz.first().map(|(d, _)| *d * 0.08).unwrap_or(Vec3::ZERO);
            out.push(Decal { kind: DecalKind::Dust, pts: vec![(f + pull).to_array(), (f + pull + t * s * rng.r(1.0, 2.0)).to_array()], normal: nf.to_array(), width: s }); dust += 1; } }
    } } }
}
