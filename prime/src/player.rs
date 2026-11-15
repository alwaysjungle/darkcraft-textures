//! Player body: AABB collision against solid voxels, fly / walk / noclip movement.

use crate::mason::Piece;
use crate::voxel::{World, VOXEL};
use bevy::math::{IVec3, Vec3};

// Mason pieces near the hero (laid out, clipped to his surroundings): the body collides with the fused solid
// they make as well as with voxels. move_player hands them over each frame (Mason::near). Tests keep their own.
#[cfg(not(test))]
static MASON: std::sync::RwLock<Vec<Piece>> = std::sync::RwLock::new(Vec::new());
#[cfg(test)]
thread_local! { static MASON: std::cell::RefCell<Vec<Piece>> = const { std::cell::RefCell::new(Vec::new()) }; }

/// Sets the Mason pieces the body collides with (none: voxels only, as before).
pub fn set_mason(ps: Vec<Piece>) {
    #[cfg(not(test))]
    if let Ok(mut m) = MASON.write() {
        *m = ps;
    }
    #[cfg(test)]
    MASON.with(|m| *m.borrow_mut() = ps);
}

fn with_mason<R>(f: impl FnOnce(&[Piece]) -> R) -> R {
    #[cfg(not(test))]
    return match MASON.read() {
        Ok(m) => f(m.as_slice()),
        Err(_) => f(&[]),
    };
    #[cfg(test)]
    return MASON.with(|m| f(m.borrow().as_slice()));
}

fn has_mason() -> bool {
    with_mason(|ps| !ps.is_empty())
}

/// The body as a standing capsule (the box's width and height) against the fused Mason solid.
fn hits_mason(c: Vec3) -> bool {
    with_mason(|ps| !ps.is_empty() && crate::mason::capsule_hits(ps, c - Vec3::Y * HALF.y, HALF.x, HALF.y * 2.0))
}

// A scripted walk (RPC player.walk): a world direction and the seconds it still lasts.
static DRIVE: std::sync::Mutex<(Vec3, f32)> = std::sync::Mutex::new((Vec3::ZERO, 0.0));

/// Walk (or fly) the hero along `dir` (world axes, length 0..1) for `secs` seconds, with no key held.
pub fn drive(dir: Vec3, secs: f32) {
    if let Ok(mut d) = DRIVE.lock() {
        *d = (dir, secs.max(0.0));
    }
}

/// Seconds of scripted walk left.
pub fn drive_left() -> f32 {
    DRIVE.lock().map(|d| d.1).unwrap_or(0.0)
}

/// One frame of the scripted walk, if one runs: the direction to move in.
pub fn driven(dt: f32) -> Option<Vec3> {
    let mut d = DRIVE.lock().ok()?;
    if d.1 <= 0.0 {
        return None;
    }
    d.1 -= dt;
    Some(d.0)
}

/// With Mason about, ledge tops and ground sit at any height: the least lift (to a few mm, at most `max`) that
/// frees the body at `np` and in place, if it lands on a ledge top or a walkable slope (50 degrees at most, as
/// the platformer controller), never on a steep face.
fn lift_free(w: &World, pos: Vec3, np: Vec3, max: f32) -> Option<f32> {
    let free = |h: f32| !collides(w, np + Vec3::Y * h) && !collides(w, pos + Vec3::Y * h);
    let n = (max / 0.1).ceil() as i32;
    for k in 1..=n {
        let top = (k as f32 * 0.1).min(max + 1e-3);
        if !free(top) {
            continue;
        }
        let (mut lo, mut hi) = ((top - 0.1).max(0.0), top);
        for _ in 0..5 {
            let m = 0.5 * (lo + hi);
            if free(m) {
                hi = m;
            } else {
                lo = m;
            }
        }
        let h = hi + 2e-3;
        let feet = np + Vec3::Y * (h - HALF.y);
        let ok = with_mason(|ps| crate::mason::ground(ps, feet, 0.3).is_none_or(|g| g.0.y >= 0.64));
        return ok.then_some(h);
    }
    None
}

/// With Mason about: the deepest free drop under the body, at most `max` (to a few mm).
fn drop_free(w: &World, pos: Vec3, max: f32) -> Option<f32> {
    let hit = |d: f32| collides(w, pos - Vec3::Y * (d + 0.01));
    let n = (max / 0.1).ceil() as i32;
    for k in 0..=n {
        let d = (k as f32 * 0.1).min(max);
        if !hit(d) {
            continue;
        }
        let (mut lo, mut hi) = ((d - 0.1).max(0.0), d);
        for _ in 0..5 {
            let m = 0.5 * (lo + hi);
            if hit(m) {
                hi = m;
            } else {
                lo = m;
            }
        }
        return Some(lo);
    }
    None
}

/// Half extents of the player box (0.6 x 1.8 x 0.6 m); `pos` is the box centre.
pub const HALF: Vec3 = Vec3::new(0.3, 0.9, 0.3);
pub const STEP_UP: f32 = 0.55;
pub const GRAVITY: f32 = -22.0;
pub const JUMP_V: f32 = 7.5;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Move {
    Fly,
    Walk,
    Noclip,
}

pub fn collides(w: &World, c: Vec3) -> bool {
    let mn = ((c - HALF) / VOXEL).floor().as_ivec3();
    let mx = ((c + HALF) / VOXEL - Vec3::splat(1e-4)).floor().as_ivec3();
    for z in mn.z..=mx.z {
        for y in mn.y..=mx.y {
            for x in mn.x..=mx.x {
                if w.solid(IVec3::new(x, y, z)) {
                    return true;
                }
            }
        }
    }
    hits_mason(c)
}

/// Moves `pos` by `delta` axis by axis, sliding along walls. `step` allows climbing
/// ledges up to STEP_UP. Returns (grounded, hit_ceiling).
pub fn move_and_collide(w: &World, pos: &mut Vec3, delta: Vec3, step: bool) -> (bool, bool) {
    let mut grounded = false;
    let mut ceiling = false;
    let steps = (delta.abs().max_element() / 0.2).ceil().max(1.0) as i32;
    let d = delta / steps as f32;
    for _ in 0..steps {
        for ax in [0usize, 2] {
            if d[ax] == 0.0 {
                continue;
            }
            let mut np = *pos;
            np[ax] += d[ax];
            if !collides(w, np) {
                *pos = np;
            } else if step {
                // a slope or low ledge of the fused Mason solid: rise onto it by exactly what it needs
                if has_mason() {
                    if let Some(h) = lift_free(w, *pos, np, STEP_UP) {
                        *pos = np + Vec3::Y * h;
                        continue;
                    }
                }
                let mut up = np;
                up.y += STEP_UP;
                if !collides(w, up) && !collides(w, Vec3::new(pos.x, pos.y + STEP_UP, pos.z)) {
                    *pos = up;
                }
            }
        }
        if d.y != 0.0 {
            let mut np = *pos;
            np.y += d.y;
            if !collides(w, np) {
                *pos = np;
            } else if d.y < 0.0 {
                grounded = true;
            } else {
                ceiling = true;
            }
        }
    }
    if step && delta.y <= 0.0 && has_mason() {
        // walking down a slope of the fused solid: stay on it
        if let Some(dd) = drop_free(w, *pos, 0.12).filter(|dd| *dd > 0.004) {
            pos.y -= dd - 1e-3;
            grounded = true;
        }
    }
    if !grounded && step {
        grounded = collides(w, *pos - Vec3::Y * 0.05);
    }
    (grounded, ceiling)
}

#[cfg(test)]
mod mason_tests {
    use super::*;
    use crate::mason::prepare;

    /// The hero on Mason (the fused solid, with no voxels at all): he lands and stands on a slab's top,
    /// is stopped by a wall's face, and falls when the pieces are taken away.
    #[test]
    fn hero_stands_on_and_is_stopped_by_mason() {
        let w = World::default();
        let floor = Piece { pos: Vec3::new(0.0, 0.0, 0.0), size: Vec3::new(20.0, 1.0, 20.0), ..Default::default() };
        let wall = Piece { pos: Vec3::new(3.6, 2.0, 0.0), size: Vec3::new(1.2, 3.0, 6.0), ..Default::default() };
        set_mason(prepare(&[floor, wall]));
        let mut pos = Vec3::new(0.0, 0.5 + HALF.y + 1.0, 0.0);
        let mut g = false;
        for _ in 0..90 {
            g = move_and_collide(&w, &mut pos, Vec3::new(0.0, -0.05, 0.0), true).0;
        }
        eprintln!("MASON floor: feet {:.3} (the top is 0.5), grounded {g}", pos.y - HALF.y);
        assert!(g && (pos.y - HALF.y - 0.5).abs() < 0.03, "he lands on the slab: {pos}");
        for _ in 0..400 {
            move_and_collide(&w, &mut pos, Vec3::new(0.02, -0.02, 0.0), true);
        }
        eprintln!("MASON face: the body's edge stops at x {:.3} (the face is at 3.0)", pos.x + HALF.x);
        assert!((pos.x + HALF.x - 3.0).abs() < 0.06 && (pos.y - HALF.y - 0.5).abs() < 0.03, "the wall's face stops him: {pos}");
        set_mason(Vec::new());
        let y = pos.y;
        for _ in 0..20 {
            move_and_collide(&w, &mut pos, Vec3::new(0.0, -0.05, 0.0), true);
        }
        assert!(pos.y < y - 0.9, "with no Mason he falls: {pos}");
    }
}

/// If spawned inside geometry, push up until free.
pub fn unstick(w: &World, pos: &mut Vec3) {
    for _ in 0..400 {
        if !collides(w, *pos) {
            return;
        }
        pos.y += VOXEL;
    }
}
