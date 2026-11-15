//! Full-body IK (docs/ANIMATION_KIT.md "solve"): analytic two-bone limbs bending toward a pole with the joint kept
//! a clean hinge, CCD for longer chains, look, joint limits (rig.rs), and balance: the pelvis drops until every
//! leg goal is in reach and shifts until the centre of mass is over the support polygon. Fixed iteration counts.
use super::rig::{Pose, Rig};
use bevy::math::{Mat3, Quat, Vec2, Vec3};

pub fn swing(from: Vec3, to: Vec3) -> Quat {
    match (from.try_normalize(), to.try_normalize()) {
        (Some(a), Some(b)) => Quat::from_rotation_arc(a, b),
        _ => Quat::IDENTITY,
    }
}

fn frame(a: Vec3, h: Vec3) -> Mat3 {
    let a = a.normalize();
    let h = (h - a * h.dot(a)).try_normalize().unwrap_or_else(|| a.any_orthonormal_vector());
    Mat3::from_cols(a, h, a.cross(h))
}

/// The rotation taking the frame (a0, h0) onto (a1, h1)
fn frame_map(a0: Vec3, h0: Vec3, a1: Vec3, h1: Vec3) -> Quat {
    Quat::from_mat3(&(frame(a1, h1) * frame(a0, h0).transpose())).normalize()
}

#[derive(Clone)]
pub struct Ik {
    pub end: usize,
    pub pos: Vec3,
    /// the end bone's world rotation
    pub rot: Option<Quat>,
    pub pole: Vec3,
    /// rest-world axis about which the middle joint bends positively (knee +X, elbow -X)
    pub hinge: Vec3,
    /// how much of `rot` applies (0 = the end follows its chain)
    pub rot_w: f32,
    /// soft-IK band as a fraction of the limb's length (0 = exact; legs stay exact so plants hold)
    pub soft: f32,
}

/// Two-bone IK: the remaining distance from the end joint to the target (0 when reached)
pub fn two_bone(rig: &Rig, pose: &mut Pose, g: &Ik) -> f32 {
    let Some(lo) = rig.bones[g.end].parent else { return 0.0 };
    let Some(up) = rig.bones[lo].parent else { return 0.0 };
    let w = rig.fk(pose);
    let (a, b, c) = (w.pos[up], w.pos[lo], w.pos[g.end]);
    let (la, lb) = ((b - a).length(), (c - b).length());
    if la < 1e-5 || lb < 1e-5 {
        return (c - g.pos).length();
    }
    let d = g.pos - a;
    // soft IK: the last few % of reach ease in, so a limb near full extension never snaps straight
    let mut dist = d.length();
    let k = (la + lb) * (1.0 - g.soft);
    if g.soft > 0.0 && dist > k {
        let s = (la + lb) * g.soft;
        dist = k + s * (1.0 - (-(dist - k) / s).exp());
    }
    let dist = dist.clamp((la - lb).abs() + 1e-4, (la + lb) * 0.9999);
    let dir = d.try_normalize().unwrap_or(Vec3::NEG_Y);
    let pv = (g.pole - a).normalize_or_zero();
    let raw = pv - dir * pv.dot(dir);
    // a pole nearly in line with the limb says little about the bend: lean (continuously) on the rest hinge's
    // bend direction instead, so the twist never flips
    let fb = dir.cross(rig.dir(&w, up, g.hinge)).normalize_or_zero();
    let rl = raw.length();
    let n = (raw.normalize_or_zero() * rl.min(0.35) + fb * (0.35 - rl).max(0.0)).try_normalize().unwrap_or_else(|| dir.any_orthonormal_vector());
    let ca = ((la * la + dist * dist - lb * lb) / (2.0 * la * dist)).clamp(-1.0, 1.0);
    let elbow = a + dir * (ca * la) + n * ((1.0 - ca * ca).max(0.0).sqrt() * la);
    let endp = a + dir * dist;
    let a1 = (elbow - a).normalize();
    let bu = &rig.bones[up];
    let a0 = (rig.bones[lo].p_rest - bu.p_rest).try_normalize().unwrap_or(Vec3::NEG_Y);
    // the hinge normal comes from the pole, so a nearly straight limb keeps a steady twist (no flips)
    let wq = match n.cross(dir).try_normalize() {
        Some(h1) => frame_map(a0, g.hinge, a1, h1) * bu.w_rest,
        None => swing(b - a, a1) * w.rot[up],
    };
    rig.set_world(pose, &w, up, wq);
    let w = rig.fk(pose);
    let r = swing(w.pos[g.end] - w.pos[lo], endp - w.pos[lo]) * w.rot[lo];
    rig.set_world(pose, &w, lo, r);
    let w = rig.fk(pose);
    if let Some(q) = g.rot {
        rig.set_world(pose, &w, g.end, w.rot[g.end].slerp(q, g.rot_w.clamp(0.0, 1.0)));
    }
    (w.pos[g.end] - g.pos).length()
}

/// CCD: up to `links` bones above `end` turn the end toward `t` (the pelvis never turns)
pub fn ccd(rig: &Rig, pose: &mut Pose, end: usize, t: Vec3, links: usize, iters: usize) {
    for _ in 0..iters {
        let mut j = rig.bones[end].parent;
        for _ in 0..links {
            let Some(b) = j else { break };
            if rig.bones[b].parent.is_none() {
                break;
            }
            let w = rig.fk(pose);
            let q = Quat::IDENTITY.slerp(swing(w.pos[end] - w.pos[b], t - w.pos[b]), 0.6);
            rig.set_world(pose, &w, b, q * w.rot[b]);
            j = rig.bones[b].parent;
        }
    }
}

/// Turn the head (and a share of the chest, and of each joint of the neck: each takes its share of what is still
/// left to turn) so its forward (+Z at rest) looks at `t`
pub fn look(rig: &Rig, pose: &mut Pose, head: usize, chest: Option<usize>, neck: &[usize], t: Vec3, weight: f32) {
    let mut via: Vec<(Option<usize>, f32)> = vec![(chest, 0.3)];
    via.extend(neck.iter().enumerate().map(|(i, &b)| (Some(b), 0.3 + 0.15 * i as f32)));
    via.push((Some(head), 1.0));
    for (b, share) in via {
        let Some(b) = b else { continue };
        let w = rig.fk(pose);
        let fwd = rig.dir(&w, head, Vec3::Z);
        let q = Quat::IDENTITY.slerp(swing(fwd, t - w.pos[head]), (weight * share).clamp(0.0, 1.0));
        rig.set_world(pose, &w, b, q * w.rot[b]);
    }
}

/// Convex hull (counter-clockwise), monotone chain
pub fn hull(mut p: Vec<Vec2>) -> Vec<Vec2> {
    p.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    p.dedup_by(|a, b| (*a - *b).length_squared() < 1e-10);
    if p.len() < 3 {
        return p;
    }
    let mut h: Vec<Vec2> = Vec::new();
    for pass in 0..2 {
        let start = h.len();
        let it: Vec<Vec2> = if pass == 0 { p.clone() } else { p.iter().rev().copied().collect() };
        for q in it {
            while h.len() >= start + 2 && (h[h.len() - 1] - h[h.len() - 2]).perp_dot(q - h[h.len() - 2]) <= 0.0 {
                h.pop();
            }
            h.push(q);
        }
        h.pop();
    }
    h
}

/// How far `c` is outside the convex polygon `h` (0 inside) and the nearest point of it
pub fn outside(h: &[Vec2], c: Vec2) -> (f32, Vec2) {
    match h.len() {
        0 => (0.0, c),
        1 => ((c - h[0]).length(), h[0]),
        _ => {
            let inside = h.len() >= 3 && (0..h.len()).all(|i| (h[(i + 1) % h.len()] - h[i]).perp_dot(c - h[i]) >= 0.0);
            if inside {
                return (0.0, c);
            }
            let mut best = (f32::MAX, c);
            for i in 0..h.len() {
                let (a, b) = (h[i], h[(i + 1) % h.len()]);
                let ab = b - a;
                let t = ((c - a).dot(ab) / ab.length_squared().max(1e-9)).clamp(0.0, 1.0);
                let q = a + ab * t;
                let d = (c - q).length();
                if d < best.0 {
                    best = (d, q);
                }
            }
            best
        }
    }
}

#[derive(Default)]
pub struct Goals {
    pub ik: Vec<Ik>,
    /// world xz points of the planted contacts
    pub support: Vec<Vec2>,
    pub balance: bool,
    /// lower the hips until every goal is in reach (legs)
    pub drop: bool,
    /// metres the hips sit under the legs' stretch limit when they would stand on it (a living knee is never
    /// locked: it gives a little, and the give changes over time)
    pub slack: f32,
}

pub struct Info {
    /// centre of mass outside the support polygon, cm (0 inside or with no support)
    pub out_cm: f32,
    pub dropped: f32,
}

/// The IK goals with reach and balance
pub fn solve(rig: &Rig, pose: &mut Pose, g: &Goals) -> Info {
    let yq = Quat::from_rotation_y(pose.yaw);
    let mut info = Info { out_cm: 0.0, dropped: 0.0 };
    if g.drop {
        let w = rig.fk(pose);
        let mut dy = 0.0f32;
        let mut near = f32::MIN;
        for k in &g.ik {
            let Some(lo) = rig.bones[k.end].parent else { continue };
            let Some(up) = rig.bones[lo].parent else { continue };
            // a straight leg, never a stretched one: 98.5% of its length
            let l = ((w.pos[lo] - w.pos[up]).length() + (w.pos[k.end] - w.pos[lo]).length()) * 0.985;
            let d = k.pos - w.pos[up];
            let h2 = d.x * d.x + d.z * d.z;
            if d.length() > l && h2 < l * l {
                dy = dy.max(-d.y - (l * l - h2).sqrt());
            }
            if h2 < l * l {
                near = near.max(-d.y - (l * l - h2).sqrt());
            }
        }
        if g.slack > 0.0 && near > -0.006 {
            // within 6 mm of the limit the give comes in smoothly
            let x = ((near + 0.006) / 0.006).clamp(0.0, 1.0);
            dy += g.slack * x * x * (3.0 - 2.0 * x);
        }
        pose.hips.y -= dy;
        info.dropped = dy;
    }
    let mut moved = 0.0f32;
    for _ in 0..4 {
        for k in &g.ik {
            two_bone(rig, pose, k);
        }
        if !g.balance || g.support.is_empty() {
            break;
        }
        let c = rig.com(&rig.fk(pose));
        let (d, q) = outside(&hull(g.support.clone()), Vec2::new(c.x, c.z));
        if d < 0.003 || moved > 0.2 {
            break;
        }
        let m = (q - Vec2::new(c.x, c.z)) * 1.15;
        pose.hips += yq.inverse() * Vec3::new(m.x, 0.0, m.y);
        moved += m.length();
    }
    for k in &g.ik {
        two_bone(rig, pose, k);
    }
    if !g.support.is_empty() {
        let c = rig.com(&rig.fk(pose));
        info.out_cm = outside(&hull(g.support.clone()), Vec2::new(c.x, c.z)).0 * 100.0;
    }
    info
}
