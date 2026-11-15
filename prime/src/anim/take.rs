//! Takes: what a playing figure really does, frame by frame (its clip with the joint-mods and KATA's solvers on
//! top), recorded into a clip the kit can check, draw and play like one made of beats.
//!
//! `anim.take {name, as, seconds, fps?, place?}` starts one on a playing figure; `{as}` says how far it is;
//! `{name, stop: true}` ends it early; `{}` lists the takes; `{as, drop: true}` forgets one; `{as, save: true}`
//! writes it to assets/anims/takes/<as>.take.json, where it is found again after a restart. A finished take is
//! named like a clip: `anim.check`, `anim.sheet`, `anim.film` and `anim.play` take its name as `clip`.
//!
//! A take starts at the origin, facing the way the rig faces at rest, wherever the figure stood and faced when
//! it was recorded (`place: true` keeps the place and the facing). The feet's plants are not recorded: a foot
//! counts as planted in a frame when its whole sole lies on the floor, so a planted foot that creeps shows as a
//! slide in the check.
use super::beats::{Baked, Frame};
use super::play::{AnimPlayer, AnimRig};
use super::rig::{Pose, Rig};
use bevy::prelude::*;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// A sole with all four corners this close to the floor stands on it (m). Tight: at 15 mm a foot that
/// stepped low and flat was read as planted through half its step, and its step as a slide
pub const FLAT: f32 = 0.007;
/// A sole whose lowest corner is this close to the floor touches it (m): the film's "feet on the floor"
pub const TOUCH: f32 = 0.006;
/// The longest take (s)
const LONGEST: f64 = 60.0;

/// A recording that is still running; it lives on the figure's player
pub struct Take {
    name: String,
    fps: f32,
    secs: f32,
    place: bool,
    t: f32,
    samples: Vec<(f32, Pose)>,
}

/// A finished take: the poses at an even rate
pub struct Done {
    pub name: String,
    pub rig: String,
    pub figure: String,
    pub fps: f32,
    pub looped: bool,
    pub root_motion: Vec3,
    pub poses: Vec<Pose>,
}

static TAKES: Mutex<BTreeMap<String, Arc<Done>>> = Mutex::new(BTreeMap::new());

fn turn(a: f32) -> f32 {
    (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

/// Between two poses; the facing goes the short way round
fn between(a: &Pose, b: &Pose, u: f32) -> Pose {
    let mut p = a.lerp(b, u);
    p.yaw = a.yaw + turn(b.yaw - a.yaw) * u;
    p
}

fn safe(name: &str) -> Result<(), String> {
    if name.is_empty() || name.len() > 64 || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        return Err(format!("a take's name is 1 to 64 letters, digits, _ or -, got \"{name}\""));
    }
    Ok(())
}

fn dir() -> PathBuf {
    super::repo("assets/anims/takes")
}

fn file(name: &str) -> PathBuf {
    dir().join(format!("{name}.take.json"))
}

impl Take {
    /// One frame of the figure as it is drawn. True when the take has all it asked for
    pub fn push(&mut self, dt: f32, pose: &Pose) -> bool {
        if self.samples.is_empty() {
            self.samples.push((0.0, pose.clone()));
        } else if dt > 0.0 {
            self.t += dt;
            self.samples.push((self.t, pose.clone()));
        }
        self.t >= self.secs - 1e-4
    }

    fn state(&self, figure: &str) -> Value {
        json!({"name": self.name, "state": "recording", "figure": figure, "fps": self.fps, "seconds": self.secs, "so_far_s": (self.t as f64 * 100.0).round() / 100.0})
    }

    /// The take at an even rate, kept under its name
    pub fn keep(self, rig: &Rig, figure: &str) -> Arc<Done> {
        let secs = self.secs.min(self.t);
        let n = (secs * self.fps + 1e-3).floor() as usize + 1;
        let mut poses = Vec::with_capacity(n);
        let mut k = 0;
        for f in 0..n {
            let t = f as f32 / self.fps;
            while k + 2 < self.samples.len() && self.samples[k + 1].0 <= t {
                k += 1;
            }
            let (t0, a) = &self.samples[k];
            poses.push(match self.samples.get(k + 1) {
                Some((t1, b)) if *t1 > *t0 => between(a, b, ((t - t0) / (t1 - t0)).clamp(0.0, 1.0)),
                _ => a.clone(),
            });
        }
        if !self.place {
            let (h0, at) = (poses[0].yaw, Vec3::new(poses[0].root.x, 0.0, poses[0].root.z));
            let back = Quat::from_rotation_y(-h0);
            for p in &mut poses {
                p.root = back * (p.root - at);
                p.yaw -= h0;
            }
        }
        let d = Arc::new(Done { name: self.name.clone(), rig: rig.file.name.clone(), figure: figure.to_string(), fps: self.fps, looped: false, root_motion: Vec3::ZERO, poses });
        if let Ok(mut t) = TAKES.lock() {
            t.insert(self.name, d.clone());
        }
        d
    }
}

impl Done {
    pub fn json(&self) -> Value {
        let n = self.poses.len();
        let (a, b) = (&self.poses[0], &self.poses[n - 1]);
        let r2 = |v: f32| (v as f64 * 100.0).round() / 100.0;
        let path: f32 = self.poses.windows(2).map(|w| Vec2::new(w[1].root.x - w[0].root.x, w[1].root.z - w[0].root.z).length()).sum();
        let turned: f32 = self.poses.windows(2).map(|w| turn(w[1].yaw - w[0].yaw)).sum();
        json!({"name": self.name, "state": "done", "figure": self.figure, "rig": self.rig, "fps": self.fps, "frames": n, "seconds": r2((n - 1) as f32 / self.fps),
               "moved_m": r2(Vec2::new(b.root.x - a.root.x, b.root.z - a.root.z).length()), "path_m": r2(path), "turned_deg": r2(turned.to_degrees()), "loop": self.looped})
    }

    fn save(&self) -> Result<PathBuf, String> {
        let q = |v: f32| (v as f64 * 1e5).round() / 1e5;
        let frames: Vec<Value> = self
            .poses
            .iter()
            .map(|p| {
                let mut row = vec![q(p.root.x), q(p.root.y), q(p.root.z), q(p.yaw), q(p.hips.x), q(p.hips.y), q(p.hips.z)];
                for r in &p.rot {
                    row.extend([q(r.x), q(r.y), q(r.z), q(r.w)]);
                }
                json!(row)
            })
            .collect();
        let v = json!({"take": 1, "name": self.name, "rig": self.rig, "figure": self.figure, "fps": self.fps, "loop": self.looped, "root_motion": [self.root_motion.x, self.root_motion.y, self.root_motion.z],
                       "bones": self.poses[0].rot.len(), "about": "a take: each frame is root x y z, facing, hips x y z, then x y z w for every bone of the rig in its order", "frames": frames});
        std::fs::create_dir_all(dir()).map_err(|e| e.to_string())?;
        let path = file(&self.name);
        std::fs::write(&path, serde_json::to_string(&v).map_err(|e| e.to_string())? + "\n").map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(path)
    }

    fn load(name: &str) -> Result<Done, String> {
        let path = file(name);
        let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let v: Value = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        let bad = || format!("{}: not a take file", path.display());
        let bones = v.get("bones").and_then(|x| x.as_u64()).ok_or_else(bad)? as usize;
        let mut poses = vec![];
        for row in v.get("frames").and_then(|x| x.as_array()).ok_or_else(bad)? {
            let a: Vec<f32> = row.as_array().ok_or_else(bad)?.iter().filter_map(|x| x.as_f64().map(|x| x as f32)).collect();
            if a.len() != 7 + 4 * bones {
                return Err(bad());
            }
            poses.push(Pose { root: Vec3::new(a[0], a[1], a[2]), yaw: a[3], hips: Vec3::new(a[4], a[5], a[6]), rot: a[7..].chunks(4).map(|c| Quat::from_xyzw(c[0], c[1], c[2], c[3]).normalize()).collect() });
        }
        if poses.is_empty() {
            return Err(bad());
        }
        let s = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
        let rm = v.get("root_motion").and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|x| x.as_f64().map(|x| x as f32)).collect::<Vec<f32>>()).unwrap_or_default();
        Ok(Done { name: name.to_string(), rig: s("rig"), figure: s("figure"), fps: v.get("fps").and_then(|x| x.as_f64()).unwrap_or(30.0) as f32, looped: v.get("loop").and_then(|x| x.as_bool()).unwrap_or(false),
                  root_motion: if rm.len() == 3 { Vec3::new(rm[0], rm[1], rm[2]) } else { Vec3::ZERO }, poses })
    }
}

/// The take of that name: one made since the engine started, else one saved to a file
pub fn find(name: &str) -> Option<Arc<Done>> {
    if let Some(d) = TAKES.lock().ok()?.get(name) {
        return Some(d.clone());
    }
    if safe(name).is_err() || !file(name).is_file() {
        return None;
    }
    let d = Arc::new(Done::load(name).ok()?);
    TAKES.lock().ok()?.insert(name.to_string(), d.clone());
    Some(d)
}

/// A take as a baked clip on its rig: the plants are read off the poses, and the joints past their limits are
/// measured (the take itself is not changed)
pub fn baked(rig: &Rig, d: &Done) -> Result<Baked, String> {
    if rig.file.name != d.rig || d.poses.iter().any(|p| p.rot.len() != rig.bones.len()) {
        return Err(format!("the take {} was recorded on the rig {}: it plays on that rig only, not on {}", d.name, d.rig, rig.file.name));
    }
    // a body that is travelling keeps its balance by where it steps next, not by standing over its feet: the
    // check's balance rule (the centre of mass over the feet that stand) is for the frames it is not travelling
    let n = d.poses.len();
    let going = |f: usize| -> bool {
        let (a, b) = (&d.poses[f.saturating_sub(1)], &d.poses[(f + 1).min(n - 1)]);
        let span = ((f + 1).min(n - 1) - f.saturating_sub(1)).max(1) as f32 / d.fps;
        Vec2::new(b.root.x + b.hips.x - a.root.x - a.hips.x, b.root.z + b.hips.z - a.root.z - a.hips.z).length() / span > 0.25
    };
    let frames = d
        .poses
        .iter()
        .enumerate()
        .map(|(f, p)| {
            let w = rig.fk(p);
            let plants = rig
                .contacts
                .iter()
                .filter(|c| rig.sole_firm(c, w.pos[c.bone], w.rot[c.bone]).iter().all(|v| v.y.abs() < FLAT))
                .map(|c| (c.role.clone(), w.pos[c.bone] - Vec3::Y * rig.ankle_h(&c.role)))
                .collect();
            let limit = rig.clamp(&mut p.clone(), &[]);
            Frame { pose: p.clone(), plants, off: false, mode: if going(f) { 2 } else { 1 }, limit, beat: 0, balance_cm: 0.0, held: vec![] }
        })
        .collect();
    Ok(Baked { name: d.name.clone(), rig: d.rig.clone(), fps: d.fps, looped: d.looped, root_motion: d.root_motion, frames, events: vec![], beats: vec![(0.0, "take".to_string())], reach: vec![], set: vec![], warnings: vec![] })
}

/// `anim.take` (see the top of this file)
pub fn call(world: &mut World, p: &Value) -> Result<Value, String> {
    let s = |k: &str| p.get(k).and_then(|v| v.as_str());
    let flag = |k: &str| p.get(k).and_then(|v| v.as_bool()).unwrap_or(false);
    if let Some(n) = s("as") {
        safe(n)?;
    }
    let mut q = world.query::<(Entity, &Name, &AnimRig, &AnimPlayer)>();
    let Some(who) = s("name") else {
        let running: Vec<Value> = q.iter(world).filter_map(|(_, n, _, pl)| pl.take.as_ref().map(|t| t.state(n.as_str()))).collect();
        let Some(name) = s("as") else {
            // every take there is: the ones made since the engine started and the ones saved to files
            let mut names: Vec<String> = TAKES.lock().map(|t| t.keys().cloned().collect()).unwrap_or_default();
            if let Ok(rd) = std::fs::read_dir(dir()) {
                for e in rd.flatten() {
                    if let Some(n) = e.file_name().to_str().and_then(|f| f.strip_suffix(".take.json")) {
                        if !names.iter().any(|x| x == n) {
                            names.push(n.to_string());
                        }
                    }
                }
            }
            names.sort();
            let takes: Vec<Value> = names.iter().filter_map(|n| find(n)).map(|d| d.json()).collect();
            return Ok(json!({"takes": takes, "recording": running}));
        };
        if flag("drop") {
            let had = TAKES.lock().map(|mut t| t.remove(name).is_some()).unwrap_or(false);
            let on_disk = file(name).is_file();
            if on_disk {
                std::fs::remove_file(file(name)).map_err(|e| e.to_string())?;
            }
            return Ok(json!({"dropped": had || on_disk, "name": name}));
        }
        if let Some(r) = running.into_iter().find(|r| r["name"] == json!(name)) {
            return Ok(json!({"take": r}));
        }
        let d = find(name).ok_or_else(|| format!("there is no take named {name}: (takes) lists them, and (take \"a figure\" :as \"{name}\" :seconds 2) records one"))?;
        let mut out = d.json();
        if flag("save") {
            out["path"] = json!(d.save()?.to_string_lossy());
        }
        return Ok(json!({"take": out}));
    };
    let (e, rig) = q.iter(world).find(|(_, n, _, _)| n.as_str() == who).map(|(e, _, r, _)| (e, r.rig.clone())).ok_or_else(|| format!("no figure named {who} is playing: start one with (figure \"{who}\")"))?;
    let mut pl = world.get_mut::<AnimPlayer>(e).ok_or("the figure has no player")?;
    if flag("stop") {
        let t = pl.take.take().ok_or_else(|| format!("{who} is not being recorded"))?;
        if t.samples.len() < 2 {
            return Err(format!("the take {} has not got two frames yet: nothing to keep", t.name));
        }
        return Ok(json!({"take": t.keep(&rig, who).json()}));
    }
    let name = s("as").ok_or("as: the name the take is kept under, like a clip's name: (take \"hero\" :as \"tired_walk\" :seconds 2)")?;
    if super::api::clip_path(name).is_file() {
        return Err(format!("there is a clip file named {name} already (assets/anims/{name}.beats.json): give the take another name"));
    }
    let secs = p.get("seconds").and_then(|v| v.as_f64()).filter(|x| x.is_finite() && *x > 0.0 && *x <= LONGEST).ok_or(format!("seconds: how long to record, above 0 and at most {LONGEST}"))?;
    let fps = match p.get("fps").filter(|v| !v.is_null()) {
        Some(v) => v.as_f64().filter(|x| *x >= 1.0 && *x <= 120.0).ok_or("fps: frames a second, 1 to 120 (30 when not given)")?,
        None => 30.0,
    };
    let t = Take { name: name.to_string(), fps: fps as f32, secs: secs as f32, place: flag("place"), t: 0.0, samples: vec![] };
    let out = t.state(who);
    pl.take = Some(Box::new(t));
    Ok(json!({"take": out}))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A take of a figure that glides and turns, recorded from frames of uneven length: it comes out at an even
    /// rate, starts at the origin facing ahead, reads both standing soles as planted, and comes back from its file
    #[test]
    fn a_take_is_even_starts_at_the_origin_and_comes_back_from_its_file() {
        let rig = super::super::api::load_rig("kata_m").unwrap();
        let at = |time: f32| {
            let mut p = Pose::rest(rig.bones.len());
            p.root = Vec3::new(3.0 + 0.5 * time, 0.0, 2.0 + time);
            p.yaw = 1.0 + 0.5 * time;
            p
        };
        let name = "zz_unit_take";
        let mut t = Take { name: name.into(), fps: 30.0, secs: 1.0, place: false, t: 0.0, samples: vec![] };
        assert!(!t.push(0.0, &at(0.0)));
        let (mut time, mut k) = (0.0f32, 0);
        loop {
            let dt = if k % 2 == 0 { 0.02 } else { 1.0 / 75.0 };
            k += 1;
            time += dt;
            if t.push(dt, &at(time)) {
                break;
            }
        }
        let d = t.keep(&rig, "unit");
        assert_eq!(d.poses.len(), 31, "one second at 30 a second is 31 frames");
        assert!(d.poses[0].root.length() < 1e-5 && d.poses[0].yaw.abs() < 1e-5, "the take starts at the origin facing ahead: {:?} {}", d.poses[0].root, d.poses[0].yaw);
        let want = Quat::from_rotation_y(-1.0) * Vec3::new(0.25, 0.0, 0.5);
        assert!((d.poses[15].root - want).length() < 1e-3 && (d.poses[15].yaw - 0.25).abs() < 1e-3, "half way: {:?} against {want:?}, facing {}", d.poses[15].root, d.poses[15].yaw);
        let b = baked(&rig, &d).unwrap();
        let feet = rig.contacts.iter().filter(|c| c.role.starts_with("foot")).count();
        assert_eq!(b.frames[0].plants.len(), feet, "a figure standing at rest has every sole planted");
        println!("KATA| take: {} frames, {} plants at rest, check score {:.1}", b.frames.len(), b.frames[0].plants.len(), super::super::check::check(&rig, &b).score);
        let path = d.save().unwrap();
        TAKES.lock().unwrap().remove(name);
        let back = find(name).expect("the saved take is found again");
        let worst = d.poses.iter().zip(&back.poses).map(|(a, b)| (a.root - b.root).length().max(a.rot.iter().zip(&b.rot).map(|(x, y)| x.angle_between(*y)).fold(0.0, f32::max))).fold(0.0, f32::max);
        std::fs::remove_file(&path).unwrap();
        TAKES.lock().unwrap().remove(name);
        assert!(back.poses.len() == 31 && worst < 1e-3, "the take from its file differs by {worst}");
    }
}
