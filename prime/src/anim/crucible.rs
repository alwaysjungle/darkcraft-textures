//! The Crucible (docs/ANIMATION_KIT.md "Crucible"): the kit is made to follow a reference motion (a track of
//! joint places over time: tai chi, kung fu, ballet; captured or written) and everything that goes wrong on the
//! way is harvested. The reference is not kept as a clip: it is there to break the solver.
//!
//! One run:
//!   1. the track is turned into a beats clip, one beat a frame: where the hips are, how the trunk leans and
//!      turns, where hands and feet go, which feet are planted. Two short rounds tune that clip until the rig's
//!      trunk and arms point the way the reference's do (the rig has other proportions than the performer);
//!   2. the RAW pass bakes it with no lesson in force: what the solver would do if nothing held it back. The
//!      lessons are then run over those frames dry, to count what they would have held and what they forbid;
//!   3. the LOCKED pass bakes it with every lesson in force and checks it: what is still wrong is a failure no
//!      lesson covers yet;
//!   4. both passes are compared with the reference, segment by segment (the angle between where a thigh, a
//!      forearm, the trunk points in the reference and on the rig), so a lock that costs likeness shows.
//!
//! The result is the harvest (`assets/crucible/harvest/<track>.<rig>.json`): caught (lessons at work),
//! uncovered (failures with no lesson, each with a draft), gaps (things the rig or the solver cannot do).
use super::beats::{self, Baked, Clip};
use super::check;
use super::laws::{Bound, Laws};
use super::lessons;
use super::rig::{Rig, World};
use bevy::math::{Quat, Vec3};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;

const NEED: [&str; 17] = ["pelvis", "hip.L", "hip.R", "knee.L", "knee.R", "ankle.L", "ankle.R", "ball.L", "ball.R", "neck", "head", "shoulder.L", "shoulder.R", "elbow.L", "elbow.R", "wrist.L", "wrist.R"];

pub struct Track {
    pub name: String,
    pub discipline: String,
    pub about: String,
    pub kind: String,
    pub fps: f32,
    pub n: usize,
    pub j: BTreeMap<String, Vec<Vec3>>,
    /// per foot role: (from, to, part) spans, frames inclusive
    pub plants: BTreeMap<String, Vec<(usize, usize, String)>>,
    pub notes: Vec<(usize, String)>,
}

pub fn ref_dir() -> PathBuf {
    super::repo("assets/crucible/reference")
}

pub fn harvest_dir() -> PathBuf {
    super::repo("assets/crucible/harvest")
}

fn track_path(name: &str) -> PathBuf {
    if name.ends_with(".json") || name.contains('/') || name.contains('\\') { super::repo(name) } else { ref_dir().join(format!("{name}.track.json")) }
}

pub fn load_track(name: &str) -> Result<Track, String> {
    let path = track_path(name);
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e} (anim.crucible.list shows the tracks there are)", path.display()))?;
    let v: Value = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    if v.get("format").and_then(|x| x.as_str()) != Some("wp-track-1") {
        return Err(format!("{}: not a track (format \"wp-track-1\"; tools/crucible/README.md)", path.display()));
    }
    let n = v.get("frames").and_then(|x| x.as_u64()).unwrap_or(0) as usize;
    let fps = v.get("fps").and_then(|x| x.as_f64()).unwrap_or(30.0) as f32;
    if n < 2 {
        return Err(format!("{}: a track needs at least 2 frames", path.display()));
    }
    let mut j = BTreeMap::new();
    for (k, a) in v.get("joints").and_then(|x| x.as_object()).ok_or("joints: {name: [[x, y, z], ...]}")? {
        let pts: Vec<Vec3> = a.as_array().map(|a| a.iter().filter_map(|p| Some(Vec3::new(p.get(0)?.as_f64()? as f32, p.get(1)?.as_f64()? as f32, p.get(2)?.as_f64()? as f32))).collect()).unwrap_or_default();
        if pts.len() != n {
            return Err(format!("{}: joint {k} has {} places for {n} frames", path.display(), pts.len()));
        }
        j.insert(k.clone(), pts);
    }
    for k in NEED {
        if !j.contains_key(k) {
            return Err(format!("{}: the joint {k} is missing (a track needs: {})", path.display(), NEED.join(", ")));
        }
    }
    let mut plants = BTreeMap::new();
    if let Some(o) = v.get("plants").and_then(|x| x.as_object()) {
        for (role, spans) in o {
            let sp: Vec<(usize, usize, String)> = spans.as_array().map(|a| a.iter().filter_map(|s| Some((s.get("from")?.as_u64()? as usize, (s.get("to")?.as_u64()? as usize).min(n - 1), s.get("part").and_then(|x| x.as_str()).unwrap_or("flat").to_string()))).collect()).unwrap_or_default();
            plants.insert(role.clone(), sp);
        }
    }
    let notes = v.get("notes").and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|x| Some((x.get("frame")?.as_u64()? as usize, x.get("text")?.as_str()?.to_string()))).collect()).unwrap_or_default();
    let s = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
    Ok(Track { name: s("name"), discipline: s("discipline"), about: s("about"), kind: v.get("source").and_then(|x| x.get("kind")).and_then(|x| x.as_str()).unwrap_or("?").to_string(), fps, n, j, plants, notes })
}

fn r2(v: f32) -> f64 {
    (v as f64 * 100.0).round() / 100.0
}

fn r1(v: f32) -> f64 {
    (v as f64 * 10.0).round() / 10.0
}

fn wrap(a: f32) -> f32 {
    (a + 180.0).rem_euclid(360.0) - 180.0
}

/// The facing of a line from the right joint to the left one, degrees about +Y (0 = facing +Z)
fn yaw_of(left: Vec3, right: Vec3) -> f32 {
    let d = left - right;
    (-d.z).atan2(d.x).to_degrees()
}

/// What the clip tells the rig on one frame
#[derive(Clone)]
struct Cmd {
    root: Vec3,
    yaw: f32,
    hips: Vec3,
    lean: f32,
    chest: Vec3,
    head: Vec3,
    /// hand L, R: where the wrist goes and the elbow's side
    hand: [(Vec3, Option<Vec3>); 2],
    /// foot L, R: the place under the ankle, planted, the knee's side, how far the foot points down
    foot: [(Vec3, bool, Option<Vec3>, f32); 2],
}

struct Fit<'a> {
    t: &'a Track,
    rig: &'a Rig,
    /// rig metres per track metre (by the legs), and the arms' ratio on top of it
    s: f32,
    arm: f32,
    bone: BTreeMap<&'static str, usize>,
    mid_rest: Vec3,
    trunk_rest: (f32, f32),
    head_rest: (f32, f32),
    foot_rest: f32,
}

const SIDES: [&str; 2] = ["L", "R"];

fn median(mut v: Vec<f32>) -> f32 {
    v.sort_by(|a, b| a.total_cmp(b));
    v.get(v.len() / 2).copied().unwrap_or(1.0)
}

/// Pitch (forward +) and lean (to the left +) of a direction, degrees
fn tilt(u: Vec3) -> (f32, f32) {
    (u.z.atan2(u.y).to_degrees(), u.x.atan2(u.y).to_degrees())
}

impl<'a> Fit<'a> {
    fn new(t: &'a Track, rig: &'a Rig) -> Result<Fit<'a>, String> {
        let mut bone = BTreeMap::new();
        for (k, role) in [("pelvis", "pelvis"), ("head", "head"), ("hip.L", "thigh.L"), ("hip.R", "thigh.R"), ("knee.L", "shin.L"), ("knee.R", "shin.R"), ("ankle.L", "foot.L"), ("ankle.R", "foot.R"), ("ball.L", "toe.L"), ("ball.R", "toe.R"), ("shoulder.L", "upperarm.L"), ("shoulder.R", "upperarm.R"), ("elbow.L", "forearm.L"), ("elbow.R", "forearm.R"), ("wrist.L", "hand.L"), ("wrist.R", "hand.R")] {
            bone.insert(k, rig.role(role).ok_or_else(|| format!("the rig {} has no {role}: the Crucible needs a whole body", rig.file.name))?);
        }
        let neck = rig.file.chains.get("neck").and_then(|c| c.first()).and_then(|n| rig.bones.iter().position(|b| &b.name == n)).or(rig.role("neck")).or(rig.bones[bone["head"]].parent).ok_or("the rig has no neck")?;
        bone.insert("neck", neck);
        let leg_t = median((0..t.n).map(|f| SIDES.iter().map(|s| (t.j[&format!("hip.{s}")][f] - t.j[&format!("knee.{s}")][f]).length() + (t.j[&format!("knee.{s}")][f] - t.j[&format!("ankle.{s}")][f]).length()).sum::<f32>() * 0.5).collect());
        let arm_t = median((0..t.n).map(|f| SIDES.iter().map(|s| (t.j[&format!("shoulder.{s}")][f] - t.j[&format!("elbow.{s}")][f]).length() + (t.j[&format!("elbow.{s}")][f] - t.j[&format!("wrist.{s}")][f]).length()).sum::<f32>() * 0.5).collect());
        let s = rig.chain_len(bone["ankle.L"]) / leg_t.max(0.1);
        let arm = rig.chain_len(bone["wrist.L"]) / (arm_t * s).max(0.05);
        let p = |k: &str| rig.bones[bone[k]].p_rest;
        let mid_rest = (p("hip.L") + p("hip.R")) * 0.5;
        let trunk_rest = tilt((p("neck") - mid_rest).normalize_or_zero());
        let hb = &rig.bones[bone["head"]];
        let head_rest = tilt((hb.p_rest + hb.com - p("neck")).normalize_or_zero());
        let foot_rest = (p("ankle.L") - p("knee.L")).normalize_or_zero().angle_between((p("ball.L") - p("ankle.L")).normalize_or_zero()).to_degrees();
        Ok(Fit { t, rig, s, arm, bone, mid_rest, trunk_rest, head_rest, foot_rest })
    }

    fn at(&self, k: &str, f: usize) -> Vec3 {
        self.t.j[k][f]
    }

    fn planted(&self, side: &str, f: usize) -> Option<&str> {
        self.t.plants.get(&format!("foot.{side}")).and_then(|sp| sp.iter().find(|(a, b, _)| *a <= f && f <= *b)).map(|x| x.2.as_str())
    }

    /// The first clip: read straight off the track
    fn first(&self) -> Vec<Cmd> {
        let mut out: Vec<Cmd> = vec![];
        let ah = self.rig.ankle_h("foot.L");
        for f in 0..self.t.n {
            let mut yaw = yaw_of(self.at("hip.L", f), self.at("hip.R", f));
            if let Some(p) = out.last() {
                yaw = p.yaw + wrap(yaw - p.yaw);
            }
            let yq = Quat::from_rotation_y(yaw.to_radians()).inverse();
            let pel = self.at("pelvis", f);
            let hl = self.at("hip.L", f) - self.at("hip.R", f);
            let lean = -hl.y.atan2(Vec3::new(hl.x, 0.0, hl.z).length()).to_degrees();
            let u = tilt(yq * (self.at("neck", f) - pel).normalize_or_zero());
            let h = tilt(yq * (self.at("head", f) - self.at("neck", f)).normalize_or_zero());
            let twist = wrap(yaw_of(self.at("shoulder.L", f), self.at("shoulder.R", f)) - yaw);
            let chest = Vec3::new(u.0 - self.trunk_rest.0, twist, u.1 - self.trunk_rest.1);
            let head = Vec3::new((h.0 - u.0) - (self.head_rest.0 - self.trunk_rest.0), 0.0, (h.1 - u.1) - (self.head_rest.1 - self.trunk_rest.1));
            let side = |i: usize| SIDES[i];
            let pole = |a: Vec3, mid: Vec3, c: Vec3| {
                let d = mid - (a + c) * 0.5;
                if d.length() > 0.03 * (c - a).length().max(0.2) { Some(yq * d.normalize()) } else { None }
            };
            let hand = std::array::from_fn(|i| {
                let (sh, el, wr) = (self.at(&format!("shoulder.{}", side(i)), f), self.at(&format!("elbow.{}", side(i)), f), self.at(&format!("wrist.{}", side(i)), f));
                (sh * self.s + (wr - sh) * self.s * self.arm, pole(sh, el, wr))
            });
            let foot = std::array::from_fn(|i| {
                let (hp, kn, an, ba) = (self.at(&format!("hip.{}", side(i)), f), self.at(&format!("knee.{}", side(i)), f), self.at(&format!("ankle.{}", side(i)), f), self.at(&format!("ball.{}", side(i)), f));
                let flat = self.planted(side(i), f) == Some("flat");
                let mut p = an * self.s - Vec3::Y * ah;
                if flat {
                    p.y = 0.0;
                }
                let point = self.foot_rest - (an - kn).normalize_or_zero().angle_between((ba - an).normalize_or_zero()).to_degrees();
                (p, flat, pole(hp, kn, an), if flat { 0.0 } else { point.clamp(-30.0, 75.0) })
            });
            let root = Vec3::new(pel.x * self.s, 0.0, pel.z * self.s);
            out.push(Cmd { root, yaw, hips: Vec3::new(0.0, pel.y * self.s - self.mid_rest.y, 0.0), lean, chest, head, hand, foot });
        }
        // a planted foot stands on ONE place for the whole of its span
        for (i, s) in SIDES.iter().enumerate() {
            if let Some(spans) = self.t.plants.get(&format!("foot.{s}")) {
                for (a, b, part) in spans {
                    if part == "flat" && *a < out.len() {
                        let p = out[*a].foot[i].0;
                        for c in out.iter_mut().take(*b + 1).skip(*a) {
                            c.foot[i].0 = p;
                        }
                    }
                }
            }
        }
        out
    }

    fn clip(&self, cmds: &[Cmd]) -> Result<Clip, String> {
        let v3 = |p: Vec3| json!([r2(p.x * 100.0) / 100.0, r2(p.y * 100.0) / 100.0, r2(p.z * 100.0) / 100.0]);
        let fine = |p: Vec3| json!([(p.x as f64 * 1e4).round() / 1e4, (p.y as f64 * 1e4).round() / 1e4, (p.z as f64 * 1e4).round() / 1e4]);
        let _ = v3;
        let mut bs = vec![];
        for (f, c) in cmds.iter().enumerate() {
            let mut t = Map::new();
            t.insert("root".into(), json!({"pos": fine(c.root), "twist": r2(c.yaw)}));
            t.insert("pelvis".into(), json!({"offset": fine(c.hips), "lean": r2(c.lean)}));
            t.insert("chest".into(), json!({"bend": r2(c.chest.x), "twist": r2(c.chest.y), "lean": r2(c.chest.z)}));
            t.insert("head".into(), json!({"bend": r2(c.head.x), "lean": r2(c.head.z)}));
            for (i, s) in SIDES.iter().enumerate() {
                let mut h = json!({"pos": fine(c.hand[i].0), "space": "world"});
                if let Some(p) = c.hand[i].1 {
                    h["pole"] = fine(p);
                }
                t.insert(format!("hand.{s}"), h);
                let mut ft = json!({"pos": fine(c.foot[i].0), "space": "world", "plant": c.foot[i].1, "offset_deg": [r2(c.foot[i].3), 0, 0]});
                if let Some(p) = c.foot[i].2 {
                    ft["pole"] = fine(p);
                }
                t.insert(format!("foot.{s}"), ft);
            }
            bs.push(json!({"t": f, "name": format!("f{f}"), "ease": "linear", "targets": t}));
        }
        let v = json!({"about": format!("crucible: {}", self.t.name), "rig": self.rig.file.name, "fps": self.t.fps, "loop": false, "length": self.t.n, "units": "m", "balance": "dynamic",
                       "feel": {"preset": "stiff", "lift": 0, "roll": 0, "spring": 0}, "secondary": "off", "beats": bs});
        Clip::parse(&v, &format!("crucible_{}", self.t.name))
    }

    fn mid(&self, w: &World) -> Vec3 {
        (w.pos[self.bone["hip.L"]] + w.pos[self.bone["hip.R"]]) * 0.5
    }

    /// One round of tuning: the hips go where the reference's are, the trunk points as the reference's does, the
    /// hands are placed from the rig's own shoulders
    fn tune(&self, cmds: &mut [Cmd], b: &Baked) {
        for (f, c) in cmds.iter_mut().enumerate() {
            let Some(fr) = b.frames.get(f) else { break };
            let w = self.rig.fk(&fr.pose);
            let yq = Quat::from_rotation_y(c.yaw.to_radians()).inverse();
            let mid = self.mid(&w);
            c.hips += yq * (self.at("pelvis", f) * self.s - mid);
            let want = tilt(yq * (self.at("neck", f) - self.at("pelvis", f)).normalize_or_zero());
            let have = tilt(yq * (w.pos[self.bone["neck"]] - mid).normalize_or_zero());
            c.chest.x += 0.9 * wrap(want.0 - have.0);
            c.chest.z += 0.9 * wrap(want.1 - have.1);
            let tw_have = wrap(yaw_of(w.pos[self.bone["shoulder.L"]], w.pos[self.bone["shoulder.R"]]) - yaw_of(w.pos[self.bone["hip.L"]], w.pos[self.bone["hip.R"]]));
            let tw_want = wrap(yaw_of(self.at("shoulder.L", f), self.at("shoulder.R", f)) - yaw_of(self.at("hip.L", f), self.at("hip.R", f)));
            c.chest.y += 0.9 * wrap(tw_want - tw_have);
            for (i, s) in SIDES.iter().enumerate() {
                let (sh, wr) = (self.at(&format!("shoulder.{s}"), f), self.at(&format!("wrist.{s}"), f));
                c.hand[i].0 = w.pos[self.bone[if i == 0 { "shoulder.L" } else { "shoulder.R" }]] + (wr - sh) * self.s * self.arm;
            }
        }
    }

    /// How well the rig follows: per segment, the angle between where it points on the rig and in the reference
    fn follow(&self, b: &Baked) -> (Value, Vec<(String, Vec<f32>)>) {
        let segs: [(&str, &str, &str); 12] = [("trunk", "pelvis", "neck"), ("head", "neck", "head"), ("upperarm.L", "shoulder.L", "elbow.L"), ("upperarm.R", "shoulder.R", "elbow.R"), ("forearm.L", "elbow.L", "wrist.L"), ("forearm.R", "elbow.R", "wrist.R"),
            ("thigh.L", "hip.L", "knee.L"), ("thigh.R", "hip.R", "knee.R"), ("shin.L", "knee.L", "ankle.L"), ("shin.R", "knee.R", "ankle.R"), ("foot.L", "ankle.L", "ball.L"), ("foot.R", "ankle.R", "ball.R")];
        let n = b.frames.len().min(self.t.n);
        let ws: Vec<World> = b.frames.iter().take(n).map(|f| self.rig.fk(&f.pose)).collect();
        let place = |w: &World, k: &str| match k {
            "pelvis" => self.mid(w),
            "head" => {
                let i = self.bone["head"];
                w.pos[i] + self.rig.dir(w, i, self.rig.bones[i].com)
            }
            _ => w.pos[self.bone[k]],
        };
        let mut rows = vec![];
        let mut errs = vec![];
        let mut total = 0.0f32;
        for (name, a, c) in segs {
            let e: Vec<f32> = (0..n).map(|f| (self.at(c, f) - self.at(a, f)).normalize_or_zero().angle_between((place(&ws[f], c) - place(&ws[f], a)).normalize_or_zero()).to_degrees()).collect();
            let mean = e.iter().sum::<f32>() / n.max(1) as f32;
            let (at, max) = e.iter().enumerate().fold((0usize, 0.0f32), |m, (f, &x)| if x > m.1 { (f, x) } else { m });
            total += mean;
            rows.push(json!({"segment": name, "mean_deg": r1(mean), "max_deg": r1(max), "frame": at}));
            errs.push((name.to_string(), e));
        }
        let mean = total / segs.len() as f32;
        // the hands' and the hips' places, centimetres
        let hand_cm = (0..n).map(|f| SIDES.iter().enumerate().map(|(i, s)| {
            let (sh, wr) = (self.at(&format!("shoulder.{s}"), f), self.at(&format!("wrist.{s}"), f));
            let want = ws[f].pos[self.bone[if i == 0 { "shoulder.L" } else { "shoulder.R" }]] + (wr - sh) * self.s * self.arm;
            (ws[f].pos[self.bone[if i == 0 { "wrist.L" } else { "wrist.R" }]] - want).length() * 100.0
        }).fold(0.0f32, f32::max)).fold(0.0f32, f32::max);
        let hips_cm = (0..n).map(|f| (self.mid(&ws[f]) - self.at("pelvis", f) * self.s).length() * 100.0).fold(0.0f32, f32::max);
        (json!({"score": r1((100.0 - 3.0 * mean).clamp(0.0, 100.0)), "mean_deg": r1(mean), "segments": rows, "hand_miss_cm": r1(hand_cm), "hips_miss_cm": r1(hips_cm)}), errs)
    }
}

/// Runs of frames where `e` is over `lim`, at least `min` long: (from, to, the most)
fn over(e: &[f32], lim: f32, min: usize) -> Vec<(usize, usize, f32)> {
    let mut out = vec![];
    let mut f = 0;
    while f < e.len() {
        if e[f] <= lim {
            f += 1;
            continue;
        }
        let a = f;
        let mut m = 0.0f32;
        while f < e.len() && e[f] > lim {
            m = m.max(e[f]);
            f += 1;
        }
        if f - a >= min {
            out.push((a, f - 1, m));
        }
    }
    out
}

fn today() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let z = secs.div_euclid(86400) + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    format!("{:04}-{:02}-{:02}", yoe + era * 400 + if m <= 2 { 1 } else { 0 }, m, d)
}

/// The bones of a reference segment on the rig (for "which lesson held this segment back")
fn seg_roles(seg: &str) -> Vec<String> {
    match seg {
        "trunk" => vec!["spine".into(), "chest".into(), "pelvis".into()],
        "head" => vec!["neck".into(), "head".into()],
        s => vec![s.to_string()],
    }
}

/// A draft lesson for a failure that no lesson covers: the text of a lesson file where an existing kind of
/// lockout fits, or a note that the engine needs a new kind
fn draft(next: u32, fail: &str, hint: &str, track: &str, date: &str) -> Value {
    let word = fail.split(' ').next().unwrap_or("");
    let (name, says, rule): (&str, &str, Option<(&str, Value)>) = match word {
        "floor" => ("nothing-goes-under-the-floor", "No part of the body goes under the floor it stands on.", None),
        "seam" => ("a-loop-closes", "A loop ends where it began: the last frame leads into the first without a jump.", None),
        "socket" => ("a-held-thing-stays-held", "A hand that holds on to something stays on it.", None),
        "still" | "stiff" => ("a-living-body-is-never-still", "A living body is never still.", Some(("life", json!({})))),
        _ => ("unnamed", "(say in one sentence what must never happen)", None),
    };
    let found = json!({"in": format!("crucible {track}"), "on": date, "saw": hint});
    match rule {
        Some((rule, with)) => {
            let l = lessons::Lesson { id: next, name: name.into(), says: says.into(), class: "stiff".into(), rule: rule.into(), on: vec![], with: with.as_object().cloned().unwrap_or_default(), found, cure: "(say what to change in a clip that runs into this)".into() };
            json!({"fail": fail, "fits": rule, "text": lessons::text(&l)})
        }
        None => json!({"fail": fail, "fits": Value::Null, "name": name, "says": says, "found": found,
                       "note": "no kind of lockout in the engine fits this yet: it needs a new rule in src/anim/laws.rs (a lock, a detector, or both) before a lesson file can ban it"}),
    }
}

fn run(p: &Value) -> Result<Value, String> {
    let name = p.get("track").and_then(|x| x.as_str()).ok_or("track: a track's name (anim.crucible.list) or the path of a .track.json")?;
    let t = load_track(name)?;
    let rig = super::api::load_rig(p.get("rig").and_then(|x| x.as_str()).unwrap_or("kata_m"))?;
    let fit = Fit::new(&t, &rig)?;
    let none = Laws::none();
    let now = Laws::current();
    // 1 the clip, tuned in two rounds against the solver with nothing held back
    let mut cmds = fit.first();
    for _ in 0..2 {
        let b = beats::bake_with(&rig, &fit.clip(&cmds)?, &none)?;
        fit.tune(&mut cmds, &b);
    }
    let clip = fit.clip(&cmds)?;
    // 2 raw: no lesson in force
    let raw = beats::bake_with(&rig, &clip, &none)?;
    let raw_rep = check::check_with(&rig, &raw, &none);
    let (raw_follow, _) = fit.follow(&raw);
    // ... and the lessons run over the raw frames dry: what they would have held, what they forbid
    let bound = Bound::new(&now, &rig);
    let label = |i: usize| rig.bones[i].role.clone().unwrap_or_else(|| rig.bones[i].name.clone());
    let lname = |id: u32| now.info.get(&id).map(|x| x.0.clone()).unwrap_or_else(|| "the rig's limits".into());
    let mut would: BTreeMap<(u32, usize), (f32, usize, usize)> = BTreeMap::new();
    for (f, fr) in raw.frames.iter().enumerate() {
        let mut pose = fr.pose.clone();
        let mut held = vec![];
        let reach: Vec<usize> = (0..rig.bones.len()).collect();
        bound.lock(&rig, &mut pose, &[], &reach, &mut held);
        for h in held {
            let e = would.entry((h.lesson, h.bone)).or_insert((0.0, f, f));
            e.0 = e.0.max(h.deg);
            e.2 = f;
        }
    }
    let ws: Vec<World> = raw.frames.iter().map(|f| rig.fk(&f.pose)).collect();
    let would_break: Vec<Value> = bound.detect(&rig, &raw, &ws).iter().map(|b| json!({"lesson": b.lesson, "name": lname(b.lesson), "fail": b.fail, "hint": b.hint})).collect();
    let would_hold: Vec<Value> = would.iter().map(|((id, bone), (deg, a, b))| json!({"lesson": id, "name": lname(*id), "bone": label(*bone), "deg": r1(*deg), "frames": [a, b]})).collect();
    // 3 locked: every lesson in force
    let locked = beats::bake_with(&rig, &clip, &now)?;
    let rep = check::check_with(&rig, &locked, &now);
    let (follow, errs) = fit.follow(&locked);
    // 4 the harvest
    let date = today();
    let mut caught: BTreeMap<u32, Vec<String>> = BTreeMap::new();
    for h in &would_hold {
        caught.entry(h["lesson"].as_u64().unwrap_or(0) as u32).or_default().push(format!("held {} back by up to {} deg in the raw pass", h["bone"].as_str().unwrap_or("?"), h["deg"]));
    }
    for b in &would_break {
        let id = b["lesson"].as_u64().unwrap_or(0) as u32;
        if !rep.fails.iter().any(|f| Some(f.as_str()) == b["fail"].as_str()) {
            caught.entry(id).or_default().push(format!("the raw pass broke it ({}); with the lesson in force it does not", b["fail"].as_str().unwrap_or("?")));
        }
    }
    let covered: Vec<String> = rep.lessons["broken"].as_array().map(|a| a.iter().filter_map(|x| x["fail"].as_str().map(|s| s.to_string())).collect()).unwrap_or_default();
    let next = lessons::library().lessons.iter().map(|l| l.id).max().unwrap_or(0) + 1;
    let mut uncovered = vec![];
    for (k, f) in rep.fails.iter().filter(|f| !covered.contains(f)).enumerate() {
        let hint = rep.hints.iter().find(|h| f.split(' ').nth(1).is_some_and(|w| h.contains(w))).cloned().unwrap_or_default();
        uncovered.push(draft(next + k as u32, f, &hint, &t.name, &date));
    }
    // gaps: where the rig did not follow, and why
    let mut gaps = vec![];
    for (seg, e) in &errs {
        for (a, b, m) in over(e, 12.0, 3) {
            let roles = seg_roles(seg);
            let held: Vec<String> = rep.lessons["held"].as_array().map(|hs| hs.iter().filter(|h| {
                let bone = h["bone"].as_str().unwrap_or("");
                let fr = (h["frames"][0].as_u64().unwrap_or(0) as usize, h["frames"][1].as_u64().unwrap_or(0) as usize);
                roles.iter().any(|r| bone.starts_with(r.as_str())) && fr.0 <= b && a <= fr.1
            }).map(|h| format!("lesson {} ({}) held {} back by {} deg", h["lesson"], h["name"].as_str().unwrap_or("?"), h["bone"].as_str().unwrap_or("?"), h["deg"])).collect()).unwrap_or_default();
            let why = if !held.is_empty() {
                format!("{}: either the reference goes past what the lesson allows (then the lesson's numbers want widening, with this run as the evidence), or the solver took a wrong way there", held.join("; "))
            } else if seg.starts_with("foot") {
                "the foot does not point or roll as the reference's does: the kit stands on a flat foot or hangs the foot loose; it cannot stand on the ball or the toes".to_string()
            } else {
                "no lesson held it: the solver or the rig cannot make this shape (proportions, reach, or a turn it has no way to make)".to_string()
            };
            gaps.push(json!({"segment": seg, "frames": [a, b], "max_deg": r1(m), "why": why}));
        }
    }
    for (role, spans) in &t.plants {
        for (a, b, part) in spans.iter().filter(|s| s.2 != "flat") {
            gaps.push(json!({"segment": role, "frames": [a, b], "why": format!("the reference stands on the {part} of the foot here; the kit can only plant a flat foot, so this stretch was followed with a loose foot and no plant")}));
        }
    }
    let out = json!({
        "track": t.name, "discipline": t.discipline, "about": t.about, "source": t.kind, "rig": rig.file.name, "date": date, "frames": t.n, "fps": t.fps,
        "scale": {"body": r2(fit.s), "arms": r2(fit.arm)},
        "raw": {"score": r1(raw_rep.score), "pass": raw_rep.pass, "fails": raw_rep.fails, "follow": raw_follow, "would_hold": would_hold, "would_break": would_break},
        "locked": {"score": r1(rep.score), "pass": rep.pass, "fails": rep.fails, "hints": rep.hints.iter().take(8).collect::<Vec<_>>(), "follow": follow, "lessons": rep.lessons},
        "caught": caught.iter().map(|(id, what)| json!({"lesson": id, "name": lname(*id), "what": what.iter().take(4).collect::<Vec<_>>(), "times": what.len()})).collect::<Vec<_>>(),
        "uncovered": uncovered,
        "gaps": gaps,
        "notes": t.notes.iter().map(|(f, s)| json!([f, s])).collect::<Vec<_>>(),
    });
    let dir = harvest_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let path = dir.join(format!("{}.{}.json", t.name, rig.file.name));
    std::fs::write(&path, serde_json::to_string_pretty(&out).unwrap_or_default() + "\n").map_err(|e| format!("{}: {e}", path.display()))?;
    let mut out = out;
    out["path"] = json!(path.to_string_lossy());
    if p.get("sheet").and_then(|x| x.as_bool()).unwrap_or(false) {
        let d = super::repo(&format!("scripts/out/anim/crucible_{}.{}", t.name, rig.file.name));
        out["sheet"] = super::sheet::sheet(&rig, &locked, &rep, &d, p.get("gif").and_then(|x| x.as_bool()).unwrap_or(false))?;
    }
    if p.get("save").and_then(|x| x.as_bool()).unwrap_or(false) {
        // the tuned clip, to look at in the window (anim.play): a study, not an asset to ship
        let cp = super::api::clip_path(&format!("crucible_{}", t.name));
        let mut v = serde_json::to_value(BeatsOut(&fit, &cmds)).unwrap_or(Value::Null);
        if let Value::Object(o) = &mut v {
            o.insert("about".into(), json!(format!("crucible study of {} (not an asset: made to be looked at)", t.name)));
        }
        std::fs::write(&cp, serde_json::to_string(&v).unwrap_or_default() + "\n").map_err(|e| format!("{}: {e}", cp.display()))?;
        out["clip"] = json!(format!("crucible_{}", t.name));
    }
    Ok(out)
}

/// The tuned clip as beats JSON (for anim.play)
struct BeatsOut<'a, 'b>(&'a Fit<'b>, &'a [Cmd]);

impl serde::Serialize for BeatsOut<'_, '_> {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let fine = |p: Vec3| json!([(p.x as f64 * 1e4).round() / 1e4, (p.y as f64 * 1e4).round() / 1e4, (p.z as f64 * 1e4).round() / 1e4]);
        let mut bs = vec![];
        for (f, c) in self.1.iter().enumerate() {
            let mut t = Map::new();
            t.insert("root".into(), json!({"pos": fine(c.root), "twist": r2(c.yaw)}));
            t.insert("pelvis".into(), json!({"offset": fine(c.hips), "lean": r2(c.lean)}));
            t.insert("chest".into(), json!({"bend": r2(c.chest.x), "twist": r2(c.chest.y), "lean": r2(c.chest.z)}));
            t.insert("head".into(), json!({"bend": r2(c.head.x), "lean": r2(c.head.z)}));
            for (i, sd) in SIDES.iter().enumerate() {
                let mut h = json!({"pos": fine(c.hand[i].0), "space": "world"});
                if let Some(p) = c.hand[i].1 {
                    h["pole"] = fine(p);
                }
                t.insert(format!("hand.{sd}"), h);
                let mut ft = json!({"pos": fine(c.foot[i].0), "space": "world", "plant": c.foot[i].1, "offset_deg": [r2(c.foot[i].3), 0, 0]});
                if let Some(p) = c.foot[i].2 {
                    ft["pole"] = fine(p);
                }
                t.insert(format!("foot.{sd}"), ft);
            }
            bs.push(json!({"t": f, "name": format!("f{f}"), "ease": "linear", "targets": t}));
        }
        json!({"rig": self.0.rig.file.name, "fps": self.0.t.fps, "loop": false, "length": self.0.t.n, "units": "m", "balance": "dynamic",
               "feel": {"preset": "stiff", "lift": 0, "roll": 0, "spring": 0}, "secondary": "off", "beats": bs}).serialize(s)
    }
}

/// `crucible.list`, `crucible.run {track, rig, sheet, save}`, `crucible.harvest`
pub fn call(m: &str, p: &Value) -> Result<Value, String> {
    match m {
        "crucible.list" => {
            let mut out = vec![];
            let mut names: Vec<PathBuf> = std::fs::read_dir(ref_dir()).map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.to_string_lossy().ends_with(".track.json")).collect()).unwrap_or_default();
            names.sort();
            for path in names {
                let stem = path.file_name().and_then(|x| x.to_str()).unwrap_or("").trim_end_matches(".track.json").to_string();
                match load_track(&stem) {
                    Ok(t) => out.push(json!({"track": stem, "discipline": t.discipline, "about": t.about, "source": t.kind, "frames": t.n, "fps": t.fps, "seconds": r1(t.n as f32 / t.fps)})),
                    Err(e) => out.push(json!({"track": stem, "error": e})),
                }
            }
            Ok(json!({"dir": ref_dir().to_string_lossy(), "count": out.len(), "tracks": out}))
        }
        "crucible.run" => run(p),
        "crucible.harvest" => {
            // every run's harvest in one view: which lessons are at work, what is uncovered, what the rig cannot do
            let mut runs = vec![];
            let mut caught: BTreeMap<u64, (String, u64)> = BTreeMap::new();
            let mut uncovered: BTreeMap<String, Vec<String>> = BTreeMap::new();
            let mut gaps = 0usize;
            let mut files: Vec<PathBuf> = std::fs::read_dir(harvest_dir()).map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect()).unwrap_or_default();
            files.sort();
            for path in files {
                let Ok(v) = std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| serde_json::from_str::<Value>(&t).map_err(|e| e.to_string())) else { continue };
                let tag = format!("{} on {}", v["track"].as_str().unwrap_or("?"), v["rig"].as_str().unwrap_or("?"));
                for c in v["caught"].as_array().into_iter().flatten() {
                    let e = caught.entry(c["lesson"].as_u64().unwrap_or(0)).or_insert((c["name"].as_str().unwrap_or("?").to_string(), 0));
                    e.1 += c["times"].as_u64().unwrap_or(1);
                }
                for u in v["uncovered"].as_array().into_iter().flatten() {
                    uncovered.entry(u["fail"].as_str().unwrap_or("?").split(' ').next().unwrap_or("?").to_string()).or_default().push(tag.clone());
                }
                gaps += v["gaps"].as_array().map(|a| a.len()).unwrap_or(0);
                runs.push(json!({"track": v["track"], "rig": v["rig"], "date": v["date"], "raw_score": v["raw"]["score"], "score": v["locked"]["score"], "pass": v["locked"]["pass"], "follow": v["locked"]["follow"]["score"],
                                 "caught": v["caught"].as_array().map(|a| a.len()).unwrap_or(0), "uncovered": v["uncovered"].as_array().map(|a| a.len()).unwrap_or(0), "gaps": v["gaps"].as_array().map(|a| a.len()).unwrap_or(0)}));
            }
            Ok(json!({"dir": harvest_dir().to_string_lossy(), "runs": runs,
                      "caught": caught.iter().map(|(id, (name, n))| json!({"lesson": id, "name": name, "times": n})).collect::<Vec<_>>(),
                      "uncovered": uncovered.iter().map(|(k, v)| json!({"fail": k, "in": v})).collect::<Vec<_>>(), "gaps": gaps}))
        }
        _ => Err(format!("no method {m}: crucible.list, crucible.run, crucible.harvest")),
    }
}
