//! Self-check of a baked clip (docs/ANIMATION_KIT.md "check"): numbers, a 0-100 score, a FAIL list, and FIX HINTS
//! that name the role, the frames, the beat and the knob to turn.
use super::beats::Baked;
use super::laws::{Bound, Laws};
use super::rig::{Rig, World};
use super::solve::{hull, outside};
use bevy::math::{Quat, Vec2, Vec3};
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub struct Report {
    pub score: f32,
    pub pass: bool,
    pub fails: Vec<String>,
    pub hints: Vec<String>,
    pub nums: Value,
    /// the lessons in force, what their locks held back, and the fails under the lesson that forbids them
    pub lessons: Value,
}

fn r1(v: f32) -> f64 {
    (v as f64 * 10.0).round() / 10.0
}

impl Report {
    pub fn json(&self, b: &Baked) -> Value {
        json!({"clip": b.name, "rig": b.rig, "frames": b.frames.len(), "fps": b.fps, "loop": b.looped, "score": r1(self.score), "pass": self.pass,
               "fails": self.fails, "hints": self.hints.iter().take(8).collect::<Vec<_>>(), "numbers": self.nums, "lessons": self.lessons,
               "events": b.events.iter().map(|(f, e)| json!([f, e])).collect::<Vec<_>>()})
    }
}

fn runs(fr: &[usize]) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = vec![];
    for &f in fr {
        match out.last_mut() {
            Some(l) if f <= l.1 + 1 => l.1 = l.1.max(f),
            _ => out.push((f, f)),
        }
    }
    out
}

fn span(a: usize, b: usize) -> String {
    if a == b { format!("frame {a}") } else { format!("frames {a}-{b}") }
}

fn ang(a: Quat, b: Quat) -> f32 {
    a.angle_between(b).to_degrees()
}

/// Role kinds of helper bones that a rig's drivers move
const DRIVEN: [&str; 6] = ["twist", "scapula", "deltoid", "pec", "glute", "patella"];

/// Role kinds the still check leaves alone
const DETAIL: [&str; 19] = ["finger", "digit", "toe", "toes", "eye", "ear", "lid", "brow", "mouth", "lip", "jaw", "neck", "clavicle", "scapula", "deltoid", "pec", "glute", "patella", "twist"];

fn bone_label(rig: &Rig, i: usize) -> String {
    match &rig.bones[i].role {
        Some(r) => r.clone(),
        None => rig.bones[i].name.clone(),
    }
}

/// Support points (world xz) of frame `g`'s plants; for loops `g` may run past either end (one cycle over)
fn support(rig: &Rig, b: &Baked, g: isize) -> Vec<Vec2> {
    let n = b.frames.len() as isize;
    let (f, shift) = if g < 0 {
        (g + n, -b.root_motion)
    } else if g >= n {
        (g - n, b.root_motion)
    } else {
        (g, Vec3::ZERO)
    };
    let Some(fr) = b.frames.get(f.clamp(0, n - 1) as usize) else { return vec![] };
    let yq = Quat::from_rotation_y(fr.pose.yaw);
    let mut pts = vec![];
    for (role, s) in &fr.plants {
        let s = *s + shift;
        if role == "pelvis" {
            for d in [Vec2::new(0.18, 0.15), Vec2::new(-0.18, 0.15), Vec2::new(0.18, -0.15), Vec2::new(-0.18, -0.15)] {
                pts.push(Vec2::new(s.x, s.z) + d);
            }
        } else if let Some(c) = rig.contact(role) {
            for p in rig.sole(c, s + Vec3::Y * rig.ankle_h(role), yq * rig.bones[c.bone].w_rest) {
                pts.push(Vec2::new(p.x, p.z));
            }
        }
    }
    pts
}

pub fn check(rig: &Rig, b: &Baked) -> Report {
    check_with(rig, b, &Laws::current())
}

/// The check under a given set of laws: the lessons say what was held back and what is still broken
pub fn check_with(rig: &Rig, b: &Baked, laws: &Laws) -> Report {
    let bound = Bound::new(laws, rig);
    let n = b.frames.len();
    let nb = rig.bones.len();
    let ws: Vec<World> = b.frames.iter().map(|f| rig.fk(&f.pose)).collect();
    let mut fails: Vec<String> = vec![];
    let mut hints: Vec<String> = b.warnings.clone();
    let mut score = 100.0f32;
    let beat = |f: usize| b.beat_name(f).to_string();
    // 1 foot slide while planted
    let mut slide_max = 0.0f32;
    // the foot-lock lesson says how far a planted foot may creep before the clip fails
    let slide_fail = laws.foot.map(|x| x.slide_mm / 10.0).unwrap_or(1.0);
    for c in &rig.contacts {
        let mid = (c.lo + c.hi) * 0.5;
        let mut start: Option<(usize, Vec3)> = None;
        let mut worst = (0.0f32, 0usize, 0usize);
        for f in 0..n {
            if b.frames[f].plants.iter().any(|(r, _)| r == &c.role) {
                let p = ws[f].pos[c.bone] + rig.dir(&ws[f], c.bone, mid);
                match start {
                    None => start = Some((f, p)),
                    Some((f0, p0)) => {
                        let d = (p - p0).length() * 100.0;
                        if d > worst.0 {
                            worst = (d, f0, f);
                        }
                    }
                }
            } else {
                start = None;
            }
        }
        slide_max = slide_max.max(worst.0);
        if worst.0 > slide_fail.min(0.5) {
            hints.push(format!("{} slides {:.1} cm, {} (beat '{}'): the leg cannot hold the plant; bring the plant closer or lower pelvis.drop", c.role, worst.0, span(worst.1, worst.2), beat(worst.1)));
            if worst.0 > slide_fail {
                fails.push(format!("slide {} {:.1} cm", c.role, worst.0));
            }
        }
    }
    score -= (slide_max * 8.0).min(30.0);
    // 2 floor penetration: every sole corner and every joint (the sole as far as it is rigid: in front of a toe
    // joint the toes bend and lie flat, see Rig::sole_firm)
    let mut pen: BTreeMap<String, (f32, Vec<usize>)> = BTreeMap::new();
    for (f, w) in ws.iter().enumerate() {
        for c in &rig.contacts {
            let d = rig.sole_firm(c, w.pos[c.bone], w.rot[c.bone]).iter().map(|p| -p.y * 100.0).fold(f32::MIN, f32::max);
            if d > 0.5 {
                let e = pen.entry(c.role.clone()).or_insert((0.0, vec![]));
                e.0 = e.0.max(d);
                e.1.push(f);
            }
        }
        for (i, p) in w.pos.iter().enumerate() {
            if p.y < -0.02 {
                let e = pen.entry(bone_label(rig, i)).or_insert((0.0, vec![]));
                e.0 = e.0.max(-p.y * 100.0);
                e.1.push(f);
            }
        }
    }
    let mut pen_max = 0.0f32;
    for (role, (cm, fr)) in &pen {
        pen_max = pen_max.max(*cm);
        let r = runs(fr)[0];
        hints.push(format!("{role} goes {cm:.1} cm under the floor, {} (beat '{}'): raise its pos y, plant it, or lower the roll", span(r.0, r.1), beat(r.0)));
        if *cm > 1.0 {
            fails.push(format!("floor {role} {cm:.1} cm"));
        }
    }
    score -= (pen_max * 4.0).min(25.0);
    // 3 pops: a one-frame spike (a flip, a cut) is a pop; raw speed only fails when too fast to read
    let steps: Vec<Vec<f32>> = (0..nb)
        .map(|i| (0..n).map(|f| if f > 0 { ang(b.frames[f].pose.rot[i], b.frames[f - 1].pose.rot[i]) } else if b.looped && n > 1 { ang(b.frames[0].pose.rot[i], b.frames[n - 1].pose.rot[i]) } else { 0.0 }).collect())
        .collect();
    let mut pop = (0.0f32, 0usize, 0usize);
    let mut spikes: Vec<(f32, usize, usize)> = vec![];
    for (i, st) in steps.iter().enumerate() {
        // a helper bone that only follows another bone is judged with that bone, not on its own
        if bound.driven[i] || rig.bones[i].role.as_deref().is_some_and(|r| DRIVEN.contains(&r.split('.').next().unwrap_or(""))) {
            continue;
        }
        for f in 1..n {
            let s = st[f];
            if s > pop.0 {
                pop = (s, i, f);
            }
            let next = if f + 1 < n { st[f + 1] } else { st[f - 1] };
            if s > 12.0 && s > 2.5 * st[f - 1].max(next) {
                spikes.push((s, i, f));
            }
        }
    }
    spikes.sort_by(|x, y| y.0.total_cmp(&x.0));
    for &(s, i, f) in spikes.iter().take(2) {
        hints.push(format!("{} pops {s:.0} deg at frame {f} (beat '{}'), far more than the frames around it: a flip or a cut; ease into it (inout) or check its pole", bone_label(rig, i), beat(f)));
        if s > 20.0 {
            fails.push(format!("pop {} {s:.0} deg at frame {f}", bone_label(rig, i)));
        }
    }
    if pop.0 > 45.0 {
        hints.push(format!("{} turns {:.0} deg in one frame at frame {} (beat '{}'): too fast to read at this fps; give the beat more frames", bone_label(rig, pop.1), pop.0, pop.2, beat(pop.2)));
        if pop.0 > laws.flip.map(|x| x.speed).unwrap_or(60.0) {
            fails.push(format!("speed {} {:.0} deg/frame", bone_label(rig, pop.1), pop.0));
        }
    }
    score -= (spikes.len() as f32 * 4.0).min(20.0) + (pop.0 - 45.0).clamp(0.0, 15.0);
    // 4 joint limits
    let mut lim: BTreeMap<usize, (f32, Vec<usize>)> = BTreeMap::new();
    let mut lim_at: BTreeMap<usize, usize> = BTreeMap::new();
    for (f, fr) in b.frames.iter().enumerate() {
        for &(i, ex) in &fr.limit {
            if ex > 3.0 {
                let e = lim.entry(i).or_insert((0.0, vec![]));
                if ex > e.0 {
                    lim_at.insert(i, f);
                }
                e.0 = e.0.max(ex);
                e.1.push(f);
            }
        }
    }
    let mut lim_max = 0.0f32;
    let mut lim_pen = 0.0f32;
    for (i, (ex, fr)) in &lim {
        lim_max = lim_max.max(*ex);
        lim_pen += ex.min(15.0) * 0.3;
        let r = runs(fr)[0];
        // which way it is over: the joint's turn at its worst frame, split as the limits are
        let mut way = String::new();
        if bound.is_hinge(*i) {
            // a hinge is measured as a hinge: its bend, and what is off its axis
            way = " in its bend".to_string();
        } else if let (Some(&f), Some(l)) = (lim_at.get(i), rig.bones[*i].lim) {
            let (_, v) = rig.split(*i, b.frames[f].pose.rot[*i]);
            let over = |k: usize| (v[k] - v[k].clamp(l[k][0], l[k][1])).abs();
            let k = (0..3).fold(0, |a, k| if over(k) > over(a) { k } else { a });
            way = format!(" about {} (it is at {:.0} deg, allowed {:.0} to {:.0})", ["x, its bend", "y, its twist", "z, its sideways swing"][k], v[k].to_degrees(), l[k][0].to_degrees(), l[k][1].to_degrees());
        }
        hints.push(format!("{} is {ex:.0} deg past its limit{way}, {} (beat '{}'): the target asks too much of it; move the target or soften the beat", bone_label(rig, *i), span(r.0, r.1), beat(r.0)));
        if *ex > 20.0 {
            fails.push(format!("limit {} {ex:.0} deg", bone_label(rig, *i)));
        }
    }
    score -= lim_pen.min(15.0);
    // 5 balance: the centre of mass over the support (dynamic: the plants within 0.3 s)
    let kwin = (0.3 * b.fps).round() as isize;
    let mut bad = vec![];
    let mut bal_max = 0.0f32;
    for f in 0..n {
        let fr = &b.frames[f];
        if fr.off || fr.mode == 2 {
            continue;
        }
        let (a, z) = if fr.mode == 1 { (f as isize - kwin, f as isize + kwin) } else { (f as isize, f as isize) };
        let mut pts = vec![];
        for g in a..=z {
            if b.looped || (g >= 0 && g < n as isize) {
                pts.extend(support(rig, b, g));
            }
        }
        if pts.is_empty() {
            continue;
        }
        let com = rig.com(&ws[f]);
        let (d, _) = outside(&hull(pts), Vec2::new(com.x, com.z));
        if d > 0.015 {
            bad.push(f);
            bal_max = bal_max.max(d * 100.0);
        }
    }
    for r in runs(&bad).iter().take(2) {
        hints.push(format!("off balance {} (beat '{}'): the centre of mass is up to {bal_max:.0} cm outside the support; widen the stance, move pelvis.offset over the feet, or mark the beat off_balance", span(r.0, r.1), beat(r.0)));
    }
    if bad.len() > 2 {
        fails.push(format!("balance {} frames", bad.len()));
    }
    score -= (bad.len() as f32 * 1.5).min(20.0);
    // 6 loop seam
    let mut seam = 0.0f32;
    if b.looped && n > 3 {
        let (mut sb, mut near) = (0usize, 0.0f32);
        for i in 0..nb {
            let s = ang(b.frames[n - 1].pose.rot[i], b.frames[0].pose.rot[i]);
            if s > seam {
                seam = s;
                sb = i;
            }
            near = near.max(ang(b.frames[n - 1].pose.rot[i], b.frames[n - 2].pose.rot[i])).max(ang(b.frames[1].pose.rot[i], b.frames[0].pose.rot[i]));
        }
        let root_jump = ((b.frames[0].pose.root + b.root_motion) - b.frames[n - 1].pose.root).length();
        let root_step = (b.frames[n - 1].pose.root - b.frames[n - 2].pose.root).length();
        let thr = (2.0 * near).max(4.0);
        if seam > thr || root_jump > 2.0 * root_step + 0.01 {
            hints.push(format!("the loop pops at the seam ({seam:.1} deg on {}, root {:.1} cm): lead the last beat back into beat 0 (same pose, same plants) or check root_motion", bone_label(rig, sb), root_jump * 100.0));
            fails.push(format!("seam {seam:.1} deg"));
            score -= ((seam - thr).max(0.0) * 3.0).min(20.0);
        }
    }
    // 7 twitch: every bone moves at least 0.5 deg
    let mut still = vec![];
    // (with the life lesson in force every joint drifts, and "stiff" below looks for joints that hold still)
    if n > 2 && laws.life.is_none() {
        for i in 0..nb {
            // detail bones (fingers, toes, a face, the neck, the collar bones) may rest: the body must show life
            if rig.bones[i].role.as_deref().is_some_and(|r| r.starts_with("spine.") || DETAIL.contains(&r.split('.').next().unwrap_or(""))) {
                continue;
            }
            let (mut far, mut m) = (0usize, 0.0f32);
            for f in 0..n {
                let d = ang(b.frames[f].pose.rot[i], b.frames[0].pose.rot[i]);
                if d > m {
                    m = d;
                    far = f;
                }
            }
            for f in 0..n {
                m = m.max(ang(b.frames[f].pose.rot[i], b.frames[far].pose.rot[i]));
            }
            if m < 0.5 {
                still.push(bone_label(rig, i));
            }
        }
        if !still.is_empty() {
            // a breathe layer, a look_at and secondary reach the chest, the arms and the head; hips and legs that
            // never move need the weight to shift
            let lower = still.iter().any(|s| s == "pelvis" || s.starts_with("thigh") || s.starts_with("shin") || s.starts_with("foot"));
            let cure = if lower {
                "a breathe layer, a look_at and secondary move the chest, the arms and the head only; for the hips and legs shift the weight: pelvis {offset, drop, lean}"
            } else {
                "add a breathe layer, a look_at, secondary: auto, or a target on them"
            };
            hints.push(format!("{} never move (under 0.5 deg): {cure}", still.join(", ")));
            fails.push(format!("still {}", still.join(" ")));
            score -= (still.len() as f32 * 4.0).min(20.0);
        }
    }
    // 8 reach and sockets
    let (mut reach_max, mut sock_max) = (0.0f32, 0.0f32);
    for r in &b.reach {
        let cm = r.err * 100.0;
        if r.socket {
            sock_max = sock_max.max(cm);
            if cm > 2.0 {
                fails.push(format!("socket {} {cm:.1} cm", r.role));
                hints.push(format!("{} misses its socket by {cm:.1} cm at frame {} (beat '{}'): out of reach; move the body closer (pelvis.offset, chest.bend)", r.role, r.frame, beat(r.frame)));
            }
        } else {
            if cm > 4.0 && cm > reach_max {
                hints.push(format!("{} falls {cm:.0} cm short of its target at frame {} (beat '{}'): out of reach; bring it closer, use reach under 1, or bend the chest toward it", r.role, r.frame, beat(r.frame)));
            }
            reach_max = reach_max.max(cm);
        }
    }
    score -= ((reach_max - 4.0).max(0.0) * 0.5).min(10.0);
    // 9 lessons: what the locks held back, and what the finished frames still do that a lesson forbids
    let name = |id: u32| laws.info.get(&id).map(|x| x.0.clone()).unwrap_or_else(|| "the rig's limits".to_string());
    let mut held: BTreeMap<(u32, usize), (f32, Vec<usize>)> = BTreeMap::new();
    for (f, fr) in b.frames.iter().enumerate() {
        for h in &fr.held {
            let e = held.entry((h.lesson, h.bone)).or_insert((0.0, vec![]));
            e.0 = e.0.max(h.deg);
            e.1.push(f);
        }
    }
    let mut held_json = vec![];
    let mut held_hints = 0;
    for ((id, bone), (deg, fr)) in &held {
        let r = runs(fr)[0];
        held_json.push(json!({"lesson": id, "name": name(*id), "bone": bone_label(rig, *bone), "deg": r1(*deg), "frames": [r.0, r.1]}));
        // a bone past its rig limit has its hint already (4); a hinge put back or a flip taken out is said here
        if laws.floor.is_some_and(|x| x.id == *id) {
            // the floor lesson lifts a foot: its number is centimetres, and a small lift needs no hint
            continue;
        }
        if *deg > 3.0 && !lim.contains_key(bone) && held_hints < 3 {
            held_hints += 1;
            hints.push(format!("lesson {id} ({}) held {} back by up to {deg:.0} deg, {} (beat '{}'): {}", name(*id), bone_label(rig, *bone), span(r.0, r.1), beat(r.0), laws.info.get(id).map(|x| x.2.as_str()).unwrap_or("")));
        }
    }
    score -= (held_hints as f32 * 2.0).min(6.0);
    let mut broken_json = vec![];
    for br in bound.detect(rig, b, &ws) {
        broken_json.push(json!({"lesson": br.lesson, "name": name(br.lesson), "fail": br.fail}));
        fails.push(br.fail);
        hints.insert(0, br.hint);
        score -= 8.0;
    }
    // the fails the older checks found, under the lesson that forbids them
    for f in &fails {
        let id = match f.split(' ').next().unwrap_or("") {
            "slide" => laws.foot.map(|x| x.id),
            "floor" => laws.floor.map(|x| x.id),
            "pop" | "speed" => laws.flip.map(|x| x.id),
            "balance" => laws.support.map(|x| x.id),
            "limit" => laws.ranges.first().map(|x| x.id),
            _ => None,
        };
        if let Some(id) = id {
            broken_json.push(json!({"lesson": id, "name": name(id), "fail": f}));
        }
    }
    let lessons = json!({"in_force": laws.info.len(), "held": held_json, "broken": broken_json});
    let score = score.clamp(0.0, 100.0);
    let pass = fails.is_empty() && score >= 85.0;
    let nums = json!({"slide_cm": r1(slide_max), "floor_cm": r1(pen_max), "pop_deg": r1(pop.0), "pop_bone": bone_label(rig, pop.1), "pop_frame": pop.2, "spikes": spikes.len(),
                      "limit_max_deg": r1(lim_max), "limit_bones": lim.len(), "balance_frames": bad.len(), "balance_cm": r1(bal_max), "seam_deg": r1(seam),
                      "still": still, "reach_cm": r1(reach_max), "socket_cm": r1(sock_max)});
    Report { score, pass, fails, hints, nums, lessons }
}
