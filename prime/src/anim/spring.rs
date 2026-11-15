//! Secondary motion (docs/ANIMATION_KIT.md "spring"): damped springs on bone tips at a fixed sub-step, for the rig's
//! `springs` chains and the automatic follow-through on the head, hands and free feet. The damping acts on the
//! velocity relative to the animated tip, so steady motion has no drag and only changes of speed swing the tip.
use super::rig::{Pose, Rig};
use super::solve::swing;
use bevy::math::{Quat, Vec3};

pub const SUBSTEPS: usize = 4;

/// One damped-spring sub-step (semi-implicit Euler): `x` chases `target` (moving at `target_v`) at
/// `omega` rad/s with damping ratio `zeta`, plus an outside acceleration `extra`. Shared by the
/// rig's jigs and the craft kit's hanging chains (src/arch/craft).
#[allow(clippy::too_many_arguments)]
#[inline]
pub fn damped(x: &mut Vec3, v: &mut Vec3, target: Vec3, target_v: Vec3, omega: f32, zeta: f32, extra: Vec3, h: f32) {
    let a = (target - *x) * (omega * omega) + (target_v - *v) * (2.0 * zeta * omega) + extra;
    *v += a * h;
    *x += *v * h;
}

pub struct Jig {
    pub bone: usize,
    x: Vec3,
    v: Vec3,
    prev: Vec3,
    pub omega: f32,
    pub zeta: f32,
    pub gravity: f32,
    pub max_deg: f32,
    pub weight: f32,
    live: bool,
}

/// The fingers trail the wrist (the whip lesson): what the hand's spring turned the hand by, a few frames ago,
/// each finger bone takes a share of, about its own closing axis
pub struct Trail {
    pub hand: usize,
    /// the hand's spring turn of the last frames, newest first (a rotation vector, degrees)
    hist: Vec<Vec3>,
    /// (bone, closing axis, frames behind the hand, share, most degrees)
    pub follow: Vec<(usize, Vec3, usize, f32, f32)>,
}

pub struct Springs {
    pub jigs: Vec<Jig>,
    pub trails: Vec<Trail>,
}

impl Springs {
    pub fn new(rig: &Rig, auto: bool, amount: f32, stiffness: f32, damping: f32) -> Springs {
        let mk = |bone: usize, k: f32, z: f32, g: f32, max: f32, wt: f32| Jig { bone, x: Vec3::ZERO, v: Vec3::ZERO, prev: Vec3::ZERO, omega: 6.0 + 30.0 * k.clamp(0.0, 1.0), zeta: z.clamp(0.05, 2.0), gravity: g, max_deg: max, weight: wt, live: false };
        let mut jigs = vec![];
        for s in rig.file.springs.values() {
            for name in &s.chain {
                if let Some(b) = rig.bones.iter().position(|x| &x.name == name) {
                    jigs.push(mk(b, s.stiffness, s.damping, s.gravity, 35.0, 1.0));
                }
            }
        }
        if auto && amount > 0.0 {
            for (role, wt) in [("head", 0.5), ("hand.L", 0.8), ("hand.R", 0.8)] {
                if let Some(b) = rig.role(role) {
                    if !jigs.iter().any(|j| j.bone == b) {
                        jigs.push(mk(b, stiffness, damping, 0.0, 12.0, (wt * amount).min(1.0)));
                    }
                }
            }
        }
        jigs.sort_by_key(|j| j.bone);
        Springs { jigs, trails: vec![] }
    }

    /// The finger bones in `follow` trail the spring of `hand`
    pub fn trail(&mut self, hand: usize, follow: Vec<(usize, Vec3, usize, f32, f32)>) {
        self.trails.push(Trail { hand, hist: vec![], follow });
    }

    /// A spring on `bone` that follows at `omega` rad/s (or the one that is there, retuned): the whip lesson's
    /// wrist, palm bones and fingers
    pub fn add(&mut self, bone: usize, omega: f32, zeta: f32, max_deg: f32, weight: f32) {
        match self.jigs.iter_mut().find(|j| j.bone == bone) {
            Some(j) => {
                j.omega = omega;
                j.zeta = zeta;
                j.max_deg = max_deg;
                j.weight = j.weight.max(weight);
            }
            None => self.jigs.push(Jig { bone, x: Vec3::ZERO, v: Vec3::ZERO, prev: Vec3::ZERO, omega, zeta, gravity: 0.0, max_deg, weight, live: false }),
        }
        self.jigs.sort_by_key(|j| j.bone);
    }

    /// One frame: each tip chases its animated place; `gate(bone)` scales a spring this frame (0 = pinned)
    pub fn step(&mut self, rig: &Rig, pose: &mut Pose, dt: f32, gate: &dyn Fn(usize) -> f32) {
        let h = dt / SUBSTEPS as f32;
        let mut turned: Vec<(usize, Vec3)> = vec![];
        self.step_jigs(rig, pose, dt, h, gate, &mut turned);
        for tr in &mut self.trails {
            let now = turned.iter().find(|(b, _)| *b == tr.hand).map(|x| x.1).unwrap_or(Vec3::ZERO);
            tr.hist.insert(0, now);
            tr.hist.truncate(8);
            for (bone, axis, delay, share, most) in &tr.follow {
                if let Some(v) = tr.hist.get(*delay) {
                    let ang = (v.dot(*axis) * share).clamp(-*most, *most);
                    if ang.abs() > 1e-3 {
                        pose.rot[*bone] = (pose.rot[*bone] * Quat::from_axis_angle(*axis, ang.to_radians())).normalize();
                    }
                }
            }
        }
    }

    fn step_jigs(&mut self, rig: &Rig, pose: &mut Pose, dt: f32, h: f32, gate: &dyn Fn(usize) -> f32, turned: &mut Vec<(usize, Vec3)>) {
        for j in &mut self.jigs {
            let w = rig.fk(pose);
            let b = &rig.bones[j.bone];
            let p = w.pos[j.bone];
            // the tip a spring swings is the end of the bone's own skin (a palm, the top of a head). On a rig with
            // palm bones or face bones the way to the first child is a point close by and off to a side
            let lever = if !b.children.is_empty() && b.com.length() > 0.01 { b.com * 2.0 } else { b.axis * b.len.max(0.05) };
            let tip = p + rig.dir(&w, j.bone, lever);
            if !j.live {
                j.x = tip;
                j.prev = tip;
                j.v = Vec3::ZERO;
                j.live = true;
            }
            let tv = (tip - j.prev) / dt.max(1e-4);
            for s in 0..SUBSTEPS {
                let ts = j.prev.lerp(tip, (s + 1) as f32 / SUBSTEPS as f32);
                damped(&mut j.x, &mut j.v, ts, tv, j.omega, j.zeta, Vec3::NEG_Y * (0.98 * j.gravity), h);
            }
            j.prev = tip;
            let r = (tip - p).length();
            j.x = p + (j.x - p).try_normalize().unwrap_or((tip - p).normalize_or_zero()) * r;
            let wt = (j.weight * gate(j.bone)).clamp(0.0, 1.0);
            if wt <= 0.0 {
                continue;
            }
            let q = swing(tip - p, j.x - p);
            let ang = q.to_axis_angle().1.to_degrees().abs();
            // a soft stop: the swing nears its most without ever sitting on it (a hard stop pinned a hand at its
            // limit through a whole arm swing and flipped it over in one frame at the turn)
            let k = if ang > 1e-3 { j.max_deg * (1.0 - (-ang / j.max_deg).exp()) / ang } else { 1.0 };
            let before = pose.rot[j.bone];
            rig.set_world(pose, &w, j.bone, Quat::IDENTITY.slerp(q, k * wt) * w.rot[j.bone]);
            let d = pose.rot[j.bone] * before.inverse();
            let d = if d.w < 0.0 { -d } else { d };
            turned.push((j.bone, d.to_scaled_axis() * (180.0 / std::f32::consts::PI)));
        }
    }
}
