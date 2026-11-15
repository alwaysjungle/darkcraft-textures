//! Pass 12: thin arch pieces (posts, planks, boards — any box thinner than ~one voxel) kept as oriented boxes
//! instead of being stamped into the 0.5 m voxel field, where they vanish (their SDF never goes negative) or
//! alias. Swamp ruin ops move/rot these rigidly and exactly; they live in `Ctx::pieces` and are diffed in
//! `Patch::pieces`, so they share the ruin undo stack.
use super::*;
use bevy_math::Quat;

// pass 17: Piece / split_thin / diff moved to the shared `ea_voxel::thin` (editor blueprint stamp uses it too)
pub use ea_voxel::thin::{split_thin, Piece};
/// Load + place + stamp an arch piece; thin boxes come back as pieces. Bounds cover both.
pub fn stamp_split(w: &mut World, root: &str, id: &str, t: Vec3, deg: f32) -> Result<(Vec3, Vec3, Vec<Piece>), String> {
    let (ops, ps) = split_thin(arch::placed(&arch::blueprint(root, id)?, t, deg));
    let (mut lo, mut hi) = if ops.iter().any(|o| matches!(o.kind, ea_voxel::OpKind::Add)) { arch::stamp(w, &ops) } else { (Vec3::MAX, Vec3::MIN) };
    for p in &ps { for c in p.corners() { lo = lo.min(c); hi = hi.max(c); } }
    Ok((lo, hi, ps))
}

pub use ea_voxel::thin::{diff, PDiff};
fn hdist(a: Vec3, b: Vec3) -> f32 { Vec3::new(a.x - b.x, 0.0, a.z - b.z).length() }

/// Rotted stilts sag and tilt: posts whose foot is in the water/mud rot at the base, list by 5..18 deg about
/// their foot and sink into the mud; everything they carry (deck boards, beams) follows the interpolated
/// displacement of the post heads, so the platform sags and twists with them.
pub fn stilt_sag(ps: &[Piece], op: &RuinOp, level: f32, dir: Option<Vec3>) -> PDiff { stilt_sag_heads(ps, op, level, dir).0 }
/// Also returns the post heads (old position, displacement) for the voxel follow.
pub fn stilt_sag_heads(ps: &[Piece], op: &RuinOp, level: f32, dir: Option<Vec3>) -> (PDiff, Vec<(Vec3, Vec3)>) {
    let (c, r) = (Vec3::from(op.at), op.radius); let mut rng = Rng(op.seed ^ 0x57117); let mut new = ps.to_vec();
    let base_dir = dir.map(|d| Vec3::new(d.x, 0.0, d.z).normalize_or(Vec3::X)).unwrap_or_else(|| { let a = rng.r(0.0, 6.283); Vec3::new(a.cos(), 0.0, a.sin()) });
    let mut heads: Vec<(Vec3, Vec3)> = vec![]; // (old head, displacement)
    for (i, p) in ps.iter().enumerate() { if p.gone || !p.is_post() { continue; } let e = hdist(p.centre(), c) / r; if e > 1.0 || p.min_y() > level + 0.6 { continue; }
        let a = (op.strength * (1.0 - 0.6 * e) * rng.r(0.55, 1.0)).clamp(0.0, 1.0);
        let l = p.long(); let up = p.ax(l) * p.ax(l).y.signum(); let foot = p.centre() - up; let head = p.centre() + up;
        let d = (base_dir + Vec3::new(rng.r(-0.45, 0.45), 0.0, rng.r(-0.45, 0.45))).normalize_or(base_dir);
        let ang = (5.0 + 13.0 * a).to_radians(); let q = Quat::from_axis_angle(Vec3::Y.cross(d).normalize(), ang);
        let mut np = *p; np.rotate_about(foot, q); let sink = 0.15 + 0.5 * a; np.c[1] -= sink;
        np.decay = (p.decay + 0.35 + 0.45 * a).min(1.0); np.wet = true;
        heads.push((head, (foot + q * (head - foot) - Vec3::Y * sink) - head)); new[i] = np; }
    if heads.is_empty() { return (vec![], heads); }
    let disp = |q: Vec3| { let (mut s, mut wsum) = (Vec3::ZERO, 0.0); for (h, d) in &heads { let dd = hdist(*h, q); if dd > 3.6 { continue; } let w = 1.0 / (dd * dd + 0.4); s += *d * w; wsum += w; }
        if wsum > 0.0 { Some(s / wsum) } else { None } };
    for (i, p) in ps.iter().enumerate() { if p.gone || p.is_post() || hdist(p.centre(), c) > r * 1.4 + 2.0 || p.max_y() < level { continue; }
        let l = p.long(); let (e0, e1) = (p.centre() - p.ax(l), p.centre() + p.ax(l));
        let (Some(d0), Some(d1)) = (disp(e0), disp(e1)) else { continue };
        let (n0, n1) = (e0 + d0, e1 + d1); let mut np = *p; let (v0, v1) = ((e1 - e0).normalize(), (n1 - n0).normalize());
        let q = Quat::from_rotation_arc(v0, v1); np.rot = (q * p.q()).normalize().to_array(); np.c = ((n0 + n1) * 0.5).to_array();
        np.decay = (p.decay + 0.15).min(1.0); new[i] = np; }
    (diff(ps, &new), heads)
}

/// Boardwalk planks sink into the water: boards near the waterline drop and settle at/under it with one end
/// dipped, rolled and skewed; some are broken loose and float off; the rest sag between their bearers.
pub fn plank_sink(ps: &[Piece], op: &RuinOp, level: f32) -> PDiff {
    let (c, r) = (Vec3::from(op.at), op.radius); let mut rng = Rng(op.seed ^ 0x5151); let mut new = ps.to_vec();
    for (i, p) in ps.iter().enumerate() { if p.gone || !p.is_board() || p.is_post() { continue; } let e = hdist(p.centre(), c) / r;
        if e > 1.0 || p.min_y() > level + 3.0 || p.max_y() < level - 0.5 { continue; }
        let l = p.long(); let long = p.ax(l).normalize(); let side = Vec3::Y.cross(long).normalize_or(Vec3::Z);
        let mut np = *p; let x = rng.f(); let pr = op.strength * (1.0 - e * e) * 0.85;
        if x < pr { let float = rng.f() < 0.25;
            if float { let q = Quat::from_rotation_y(rng.r(0.35, 0.8) * if rng.f() < 0.5 { -1.0 } else { 1.0 }) * Quat::from_axis_angle(long, rng.r(-0.08, 0.08));
                np.rot = (q * p.q()).normalize().to_array(); let drift = side * rng.r(-1.0, 1.0) + long * rng.r(-0.4, 0.4);
                np.c = (Vec3::new(p.c[0], level + p.half[p.thin()] * 0.4, p.c[2]) + drift).to_array(); }
            else { let pitch = rng.r(0.10, 0.38) * if rng.f() < 0.5 { -1.0 } else { 1.0 }; let roll = rng.r(-0.35, 0.35); let yaw = rng.r(-0.2, 0.2);
                let q = Quat::from_rotation_y(yaw) * Quat::from_axis_angle(side, pitch) * Quat::from_axis_angle(long, roll);
                np.rot = (q * p.q()).normalize().to_array(); np.c[1] = level - rng.r(0.0, 0.35); }
            np.wet = true; np.decay = (p.decay + 0.4).min(1.0); }
        else { let sag = rng.r(0.04, 0.22) * op.strength * (1.0 - e); np.c[1] -= sag; np.rot = (Quat::from_axis_angle(long, rng.r(-0.06, 0.06)) * p.q()).normalize().to_array();
            np.decay = (p.decay + 0.15).min(1.0); if np.min_y() < level { np.wet = true; } }
        new[i] = np; }
    diff(ps, &new)
}

/// Rot wood pieces under a brush; at high strength rotted-through pieces snap: the far part is lost and the
/// stub hangs from its sound end.
pub fn wood_rot(ps: &[Piece], op: &RuinOp) -> PDiff {
    let (c, r) = (Vec3::from(op.at), op.radius); let mut rng = Rng(op.seed ^ 0x2071); let mut new = ps.to_vec();
    for (i, p) in ps.iter().enumerate() { if p.gone { continue; } let d = p.sd(c); if d > r { continue; } let e = (d / r).max(0.0);
        let mut np = *p; np.decay = (p.decay + op.strength * (1.0 - e) * 0.7).min(1.0);
        if np.decay > 0.9 && op.strength > 0.8 && rng.f() < 0.6 { let l = p.long(); let a = p.ax(l).normalize();
            let keep = rng.r(0.35, 0.65); let end = if (p.centre() + p.ax(l)).distance(c) > (p.centre() - p.ax(l)).distance(c) { 1.0 } else { -1.0 };
            let root = p.centre() + a * p.half[l] * end; np.half[l] = p.half[l] * keep; np.c = (root - a * np.half[l] * end).to_array();
            np.rotate_about(root, Quat::from_axis_angle(Vec3::Y.cross(a).normalize_or(Vec3::X), rng.r(0.15, 0.5) * end)); }
        new[i] = np; }
    diff(ps, &new)
}
