//! The platformer camera: a third-person orbit behind and above the hero that lazily follows the
//! run direction, looks ahead, re-frames vertically on landings (no bob on jumps), pulls in so it
//! never sits inside voxels or architecture, and takes manual orbit (mouse, right stick, 45 degree
//! steps), zoom levels and recentre. Settings: the `camera` block of the controller data
//! ([`crate::platformer::CamCfg`]).
use crate::arch::{Obb, PieceCollider};
use crate::platformer::{wrap, yaw_of, PfCfg, PfInput, Platformer, St, TICK};
use crate::state::{CamRig, Vw};
use crate::voxel::VOXEL;
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};

#[derive(Resource, Default)]
pub struct PfCam {
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: usize,
    pub dist: f32,
    pub step_to: Option<f32>,
    pub quiet: f32,
    pub focus: Vec3,
    pub ground: f32,
    pub look: Vec3,
    pub init: bool,
}

/// Ray entry distance into an axis-aligned box (None when missed or beyond `max`).
fn ray_box(o: Vec3, d: Vec3, lo: Vec3, hi: Vec3, max: f32) -> Option<f32> {
    let inv = d.recip();
    let (t1, t2) = ((lo - o) * inv, (hi - o) * inv);
    let (tn, tf) = (t1.min(t2).max_element(), t1.max(t2).min_element());
    (tf >= tn.max(0.0) && tn <= max).then_some(tn.max(0.0))
}
/// Ray against an architecture box (oriented in the horizontal plane).
fn ray_obb(o: Vec3, d: Vec3, b: &Obb, max: f32) -> Option<f32> {
    let rot = Quat::from_rotation_y(-b.yaw);
    let lo = rot * (o - Vec3::new(b.c.x, 0.0, b.c.y));
    let ld = rot * d;
    ray_box(lo, ld, Vec3::new(-b.half.x, b.y0, -b.half.y), Vec3::new(b.half.x, b.y1, b.half.y), max)
}

#[allow(clippy::too_many_arguments)]
pub fn follow(
    time: Res<Time<Virtual>>,
    cfg: Res<PfCfg>,
    mut cam: ResMut<PfCam>,
    motion: Res<AccumulatedMouseMotion>,
    cur: Single<&CursorOptions, With<PrimaryWindow>>,
    inp: Res<PfInput>,
    cap: Option<Res<crate::shots::Capture>>,
    vw: Res<Vw>,
    cols: Query<&PieceCollider>,
    pq: Query<(&Transform, &Platformer), Without<CamRig>>,
    mut cq: Query<(&mut Transform, &mut CamRig)>,
) {
    let (Ok((ptf, pf)), Ok((mut tf, mut rig))) = (pq.single(), cq.single_mut()) else { return };
    if !crate::platformer::driving() {
        return;
    }
    let c = &cfg.camera;
    let feet = ptf.translation;
    if !cam.init {
        cam.init = true;
        cam.yaw = pf.facing;
        cam.pitch = c.pitch_deg.to_radians();
        cam.zoom = c.zoom.min(c.zooms.len().saturating_sub(1));
        cam.dist = c.zooms.get(cam.zoom).copied().unwrap_or(7.5);
        cam.ground = feet.y;
        cam.focus = feet + Vec3::Y * c.focus_height;
    }
    // the camera moves on the same clock as the controller (frozen while a capture settles)
    let busy = cap.is_some_and(|c| c.busy());
    let dt = if busy {
        0.0
    } else if inp.lockstep {
        inp.ticked as f32 * TICK
    } else if crate::shots::clock_on() { if time.delta_secs() > 0.0 { TICK } else { 0.0 } } else { time.delta_secs().min(0.05) };
    let pad = inp.cur;
    // ---- manual orbit, steps, zoom, recentre ----
    let grabbed = cur.grab_mode != CursorGrabMode::None || crate::script::grabbed();
    let mouse = if grabbed { motion.delta * c.mouse_sens } else { Vec2::ZERO };
    let manual = mouse + pad.cam * c.stick_rate * dt;
    if manual.length_squared() > 1e-8 {
        cam.yaw = wrap(cam.yaw - manual.x);
        cam.pitch = (cam.pitch - manual.y).clamp(c.pitch_min_deg.to_radians(), c.pitch_max_deg.to_radians());
        cam.quiet = 0.0;
        cam.step_to = None;
    } else {
        cam.quiet += dt;
    }
    if pad.cam_step != 0 {
        let s = c.step_deg.to_radians();
        let base = cam.step_to.unwrap_or(cam.yaw);
        cam.step_to = Some(wrap((base / s).round() * s + s * pad.cam_step as f32));
        cam.quiet = 0.0;
    }
    if pad.recentre {
        cam.step_to = Some(pf.facing);
        cam.pitch = c.pitch_deg.to_radians();
    }
    if pad.zoom && !c.zooms.is_empty() {
        cam.zoom = (cam.zoom + 1) % c.zooms.len();
    }
    if let Some(t) = cam.step_to {
        let d = wrap(t - cam.yaw);
        cam.yaw = wrap(cam.yaw + d * (1.0 - (-c.step_rate * dt).exp()));
        if d.abs() < 0.01 {
            cam.step_to = None;
        }
    } else if cam.quiet > c.follow_delay_s {
        // lazy auto-follow toward the run direction (never swings round when running at the lens)
        let hv = Vec3::new(pf.vel.x, 0.0, pf.vel.z);
        let speed = hv.length();
        if speed > 1.0 && !matches!(pf.st, St::LedgeHang | St::LedgeClimb | St::Backflip) {
            let d = wrap(yaw_of(hv) - cam.yaw);
            let toward = 1.0 - ((d.abs() - 1.9) / 1.0).clamp(0.0, 1.0);
            let w = (speed / cfg.run_speed).min(1.0) * toward;
            cam.yaw = wrap(cam.yaw + d * (1.0 - (-c.follow_rate * w * dt).exp()));
        }
    }
    // ---- framing: look-ahead and vertical damping ----
    let hv = Vec3::new(pf.vel.x, 0.0, pf.vel.z);
    let ahead = (hv * c.look_ahead_s).clamp_length_max(c.look_ahead_max);
    let k = 1.0 - (-c.look_ahead_rate * dt).exp();
    cam.look = cam.look + (ahead - cam.look) * k;
    if pf.grounded || matches!(pf.st, St::LedgeHang | St::LedgeClimb | St::Dead) || feet.y < cam.ground {
        cam.ground = feet.y;
    } else if feet.y > cam.ground + c.rise_band {
        cam.ground = feet.y - c.rise_band;
    }
    let fall = feet.y < cam.focus.y - c.focus_height - 0.5;
    let vk = 1.0 - (-c.vert_rate * if fall { 3.0 } else { 1.0 } * dt).exp();
    let want = Vec3::new(feet.x + cam.look.x, cam.ground + c.focus_height, feet.z + cam.look.z);
    let hk = 1.0 - (-14.0 * dt).exp();
    cam.focus = Vec3::new(cam.focus.x + (want.x - cam.focus.x) * hk, cam.focus.y + (want.y - cam.focus.y) * vk, cam.focus.z + (want.z - cam.focus.z) * hk);
    if (cam.focus - want).length() > 12.0 {
        cam.focus = want;
    }
    // ---- collision pull-in ----
    let rot = Quat::from_euler(EulerRot::YXZ, cam.yaw, cam.pitch, 0.0);
    let back = -(rot * Vec3::NEG_Z);
    let max = c.zooms.get(cam.zoom).copied().unwrap_or(7.5);
    let mut free = max;
    if let Some((cell, _)) = vw.0.raycast(cam.focus, back, max + c.collide_margin) {
        let lo = cell.as_vec3() * VOXEL;
        if let Some(t) = ray_box(cam.focus, back, lo, lo + Vec3::splat(VOXEL), max + 1.0) {
            free = free.min(t - c.collide_margin);
        }
    }
    for o in cols.iter().flat_map(|c| c.0.iter()) {
        if (o.c - cam.focus.xz()).length() < max + 8.0 {
            if let Some(t) = ray_obb(cam.focus, back, o, max) {
                free = free.min(t - c.collide_margin);
            }
        }
    }
    let free = free.max(c.min_dist);
    cam.dist = if free < cam.dist { free } else { cam.dist + (free - cam.dist) * (1.0 - (-c.out_rate * dt).exp()) };
    tf.translation = cam.focus + back * cam.dist;
    tf.rotation = rot;
    rig.yaw = cam.yaw;
    rig.pitch = cam.pitch;
    rig.dist = cam.dist;
}
