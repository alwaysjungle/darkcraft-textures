//! Rigs by ROLES (docs/ANIMATION_KIT.md "Rig"): `.rig.json` load on the source glTF's rest skeleton, forward
//! kinematics, joint limits, centre of mass, and `rig.map` (name patterns for Mixamo, UE, Rigify, CMU and our
//! mannequin, plus geometry fallbacks: side by x sign, chains by parenting, feet lowest, head highest).
//!
//! Pose rotations are deltas in each bone's REST-WORLD axes (x = the rig's left, y = up, z = forward at rest), so
//! "bend 20 about x" means the same on every rig whatever its bind orientations.
use super::glb::{self, Glb};
use bevy::math::{Mat4, Quat, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

fn one() -> f32 {
    1.0
}
fn is_one(v: &f32) -> bool {
    (*v - 1.0).abs() < 1e-6
}
fn s_m() -> String {
    "m".into()
}
fn s_up() -> String {
    "+Y".into()
}
fn s_fwd() -> String {
    "+Z".into()
}
fn s_bind() -> String {
    "bind".into()
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Limits {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<[f32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<[f32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub z: Option<[f32; 2]>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct BoneDef {
    pub name: String,
    pub parent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    #[serde(default)]
    pub mass: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limits: Option<Limits>,
    /// the rest offset from the parent times this (proportions: a second rig on the same skeleton)
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub length: f32,
    /// the visual scale of the bone's own skin (a big head); its children keep their size
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub size: f32,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct ContactDef {
    pub bone: String,
    /// sole box corners relative to the joint, rest-world axes; y is the sole (the floor under the joint)
    pub sole: [[f32; 3]; 2],
}

#[derive(Serialize, Deserialize, Clone)]
pub struct SocketDef {
    pub bone: String,
    pub offset: [f32; 3],
    #[serde(default)]
    pub rot: [f32; 3],
}

#[derive(Serialize, Deserialize, Clone)]
pub struct SpringDef {
    pub chain: Vec<String>,
    pub stiffness: f32,
    pub damping: f32,
    #[serde(default)]
    pub gravity: f32,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct RigFile {
    pub name: String,
    pub source: String,
    #[serde(default = "s_m")]
    pub units: String,
    #[serde(default = "s_up")]
    pub up: String,
    #[serde(default = "s_fwd")]
    pub forward: String,
    pub bones: Vec<BoneDef>,
    #[serde(default)]
    pub chains: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    pub contacts: BTreeMap<String, ContactDef>,
    #[serde(default)]
    pub sockets: BTreeMap<String, SocketDef>,
    #[serde(default)]
    pub springs: BTreeMap<String, SpringDef>,
    /// helper bones and what moves them (twist rings, a kneecap, a shoulder cap): see `Rig::drive`
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub drivers: Vec<DriverDef>,
    /// how a chain ("spine", "neck") shares out a turn along its bones, per axis "x", "y", "z"; each list sums to 1
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub shares: BTreeMap<String, BTreeMap<String, Vec<f32>>>,
    #[serde(default = "s_bind")]
    pub rest: String,
}

/// `bone` follows `from`: `part` "twist" (the turn of `from` about the limb `bone` sits on, its parent's axis),
/// "swing" (the turn of `from` without its twist about its own axis) or "all"; `share` is how much of it
#[derive(Serialize, Deserialize, Clone)]
pub struct DriverDef {
    pub bone: String,
    pub from: String,
    pub part: String,
    #[serde(default = "one")]
    pub share: f32,
    /// part "map": the source's angle about `axis` (degrees, as the limits read it) is mapped from `in` to `out`
    /// (held at both ends) and turns the bone that many degrees about the rest-world axis `about`: a muscle that
    /// comes forward as its joint bends
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub axis: Option<String>,
    #[serde(default, rename = "in", skip_serializing_if = "Option::is_none")]
    pub input: Option<[f32; 2]>,
    #[serde(default, rename = "out", skip_serializing_if = "Option::is_none")]
    pub output: Option<[f32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
}

pub struct Driver {
    pub bone: usize,
    pub from: usize,
    /// 0 twist, 1 swing, 2 all, 3 map
    pub part: u8,
    pub share: f32,
    pub axis: usize,
    pub input: [f32; 2],
    pub output: [f32; 2],
    pub about: usize,
}

#[derive(Clone)]
pub struct Pose {
    /// the rig root in the world (root motion)
    pub root: Vec3,
    /// facing, radians about +Y
    pub yaw: f32,
    /// pelvis offset in the root frame
    pub hips: Vec3,
    /// per bone, a delta in the bone's rest-world axes
    pub rot: Vec<Quat>,
}

impl Pose {
    pub fn rest(n: usize) -> Pose {
        Pose { root: Vec3::ZERO, yaw: 0.0, hips: Vec3::ZERO, rot: vec![Quat::IDENTITY; n] }
    }
    pub fn lerp(&self, o: &Pose, t: f32) -> Pose {
        Pose { root: self.root.lerp(o.root, t), yaw: self.yaw + (o.yaw - self.yaw) * t, hips: self.hips.lerp(o.hips, t), rot: self.rot.iter().zip(&o.rot).map(|(a, b)| a.slerp(*b, t)).collect() }
    }
}

pub struct World {
    pub pos: Vec<Vec3>,
    pub rot: Vec<Quat>,
}

pub struct Bone {
    pub name: String,
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    pub role: Option<String>,
    pub mass: f32,
    /// radians per rest-world axis (EulerRot::XYZ of the pose delta)
    pub lim: Option<[[f32; 2]; 3]>,
    pub rest_t: Vec3,
    pub rest_r: Quat,
    pub size: f32,
    /// rest world rotation and position (root at the origin)
    pub w_rest: Quat,
    pub p_rest: Vec3,
    /// the centre of the bone's own skin, rest-world offset from the joint
    pub com: Vec3,
    /// rest-world direction and length to the first child (or across the skin for a leaf)
    pub axis: Vec3,
    pub len: f32,
    pub node: usize,
    /// the glTF bind pose (unscaled): world position and inverse world matrix
    pub bind_pos: Vec3,
    pub bind_inv: Mat4,
    /// length factor of the segment to the first child (the skin stretches along `axis`)
    pub seg: f32,
}

pub struct Contact {
    pub role: String,
    pub bone: usize,
    pub lo: Vec3,
    pub hi: Vec3,
}

pub struct Rig {
    pub file: RigFile,
    pub bones: Vec<Bone>,
    pub roles: BTreeMap<String, usize>,
    pub glb: Glb,
    /// per skin joint, the rig bone that moves it (itself or its nearest rig ancestor)
    pub joint_bone: Vec<Option<usize>>,
    pub contacts: Vec<Contact>,
    pub sockets: BTreeMap<String, (usize, Vec3)>,
    /// the rest hip height above the floor (the "leg" unit of clips with "units": "leg")
    pub leg: f32,
    pub height: f32,
    pub drivers: Vec<Driver>,
}

impl Rig {
    pub fn load(path: &Path) -> Result<Rig, String> {
        let txt = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let file: RigFile = serde_json::from_str(&txt).map_err(|e| format!("{}: {e}", path.display()))?;
        Rig::build(file)
    }

    pub fn build(file: RigFile) -> Result<Rig, String> {
        let g = glb::load(&super::repo(&file.source))?;
        let n = file.bones.len();
        if n == 0 {
            return Err("a rig needs bones".into());
        }
        // the kit works in a +Z-forward space; a model built facing another way is turned into it at load
        let turn = facing_turn(&file.forward)?;
        let by: BTreeMap<String, usize> = file.bones.iter().enumerate().map(|(i, b)| (b.name.clone(), i)).collect();
        let depth = |i0: usize| {
            let mut i = i0;
            let mut d = 0usize;
            while let Some(&p) = file.bones[i].parent.as_ref().and_then(|p| by.get(p)) {
                i = p;
                d += 1;
                if d > 512 {
                    break;
                }
            }
            d
        };
        let mut order: Vec<usize> = (0..n).collect();
        order.sort_by_key(|&i| (depth(i), i));
        let newi: BTreeMap<String, usize> = order.iter().enumerate().map(|(k, &i)| (file.bones[i].name.clone(), k)).collect();
        let mut bones = Vec::with_capacity(n);
        for &i in &order {
            let d = &file.bones[i];
            let node = g.nodes.iter().position(|x| x.name == d.name).ok_or_else(|| format!("bone {} is not in {}", d.name, file.source))?;
            let parent = match &d.parent {
                Some(p) => Some(*newi.get(p).ok_or_else(|| format!("bone {}: parent {p} is not a rig bone", d.name))?),
                None => None,
            };
            let bw = g.world(node);
            let (rest_t, rest_r) = if parent.is_none() {
                let (_, r, t) = bw.to_scale_rotation_translation();
                (turn * t, turn * r)
            } else {
                (g.nodes[node].t * d.length, g.nodes[node].r)
            };
            let lim = d.limits.as_ref().map(|l| {
                let a = |v: Option<[f32; 2]>| v.map(|[lo, hi]| [lo.to_radians(), hi.to_radians()]).unwrap_or([-std::f32::consts::PI, std::f32::consts::PI]);
                [a(l.x), a(l.y), a(l.z)]
            });
            bones.push(Bone { name: d.name.clone(), parent, children: vec![], role: d.role.clone(), mass: d.mass.max(0.0), lim, rest_t, rest_r, size: d.size, w_rest: Quat::IDENTITY, p_rest: Vec3::ZERO, com: Vec3::ZERO, axis: Vec3::Y, len: 0.1, node, bind_pos: bw.w_axis.truncate(), bind_inv: bw.inverse(), seg: 1.0 });
        }
        for k in 0..n {
            if let Some(p) = bones[k].parent {
                bones[p].children.push(k);
            }
        }
        let joint_bone: Vec<Option<usize>> = g
            .joints
            .iter()
            .map(|&node| {
                let mut nd = Some(node);
                while let Some(x) = nd {
                    if let Some(b) = bones.iter().position(|b| b.node == x) {
                        return Some(b);
                    }
                    nd = g.nodes[x].parent;
                }
                None
            })
            .collect();
        let mut rig = Rig { file, bones, roles: BTreeMap::new(), glb: g, joint_bone, contacts: vec![], sockets: BTreeMap::new(), leg: 0.9, height: 1.8, drivers: vec![] };
        for (k, b) in rig.bones.iter().enumerate() {
            if let Some(r) = &b.role {
                rig.roles.insert(r.clone(), k);
            }
        }
        for (role, c) in &rig.file.contacts {
            let bone = rig.bones.iter().position(|b| b.name == c.bone).ok_or_else(|| format!("contact {role}: bone {} is not a rig bone", c.bone))?;
            let (a, b) = (turn * Vec3::from_array(c.sole[0]), turn * Vec3::from_array(c.sole[1]));
            rig.contacts.push(Contact { role: role.clone(), bone, lo: a.min(b), hi: a.max(b) });
        }
        for (name, s) in &rig.file.sockets {
            let bone = rig.bones.iter().position(|b| b.name == s.bone).ok_or_else(|| format!("socket {name}: bone {} is not a rig bone", s.bone))?;
            rig.sockets.insert(name.clone(), (bone, turn * Vec3::from_array(s.offset)));
        }
        for d in &rig.file.drivers {
            let find = |n: &str| rig.bones.iter().position(|b| b.name == n).ok_or_else(|| format!("driver {} <- {}: {n} is not a rig bone", d.bone, d.from));
            let part = match d.part.as_str() {
                "twist" => 0,
                "swing" => 1,
                "all" => 2,
                "map" => 3,
                p => return Err(format!("driver {}: part {p}: use twist, swing, all or map", d.bone)),
            };
            let ax = |s: &Option<String>| match s.as_deref() {
                Some("y") => 1,
                Some("z") => 2,
                _ => 0,
            };
            if part == 3 && (d.input.is_none() || d.output.is_none()) {
                return Err(format!("driver {}: part map needs axis, in [a, b], out [c, d] and about", d.bone));
            }
            rig.drivers.push(Driver { bone: find(&d.bone)?, from: find(&d.from)?, part, share: d.share, axis: ax(&d.axis), input: d.input.unwrap_or([0.0, 1.0]), output: d.output.unwrap_or([0.0, 0.0]), about: ax(&d.about) });
        }
        rig.rest_fk();
        // proportions moved the feet: put the lowest contact back where the glTF had it (feet on the floor)
        if rig.file.bones.iter().any(|b| !is_one(&b.length)) {
            let ids: Vec<usize> = if rig.contacts.is_empty() { (0..n).collect() } else { rig.contacts.iter().map(|c| c.bone).collect() };
            let was = ids.iter().map(|&i| rig.bones[i].bind_pos.y).fold(f32::MAX, f32::min);
            let now = ids.iter().map(|&i| rig.bones[i].p_rest.y).fold(f32::MAX, f32::min);
            for b in rig.bones.iter_mut().filter(|b| b.parent.is_none()) {
                b.rest_t.y -= now - was;
            }
            rig.rest_fk();
        }
        // skin centres per bone (mass and springs), axes, segment stretch
        let mut sum = vec![Vec3::ZERO; n];
        let mut cnt = vec![0usize; n];
        for (v, p) in rig.glb.mesh.pos.iter().enumerate() {
            let (wj, _) = rig.glb.mesh.weights[v].iter().enumerate().fold((0, -1.0f32), |a, (c, &w)| if w > a.1 { (c, w) } else { a });
            if let Some(Some(b)) = rig.glb.mesh.joints[v].get(wj).and_then(|&j| rig.joint_bone.get(j)) {
                sum[*b] += *p;
                cnt[*b] += 1;
            }
        }
        for k in 0..n {
            let com = if cnt[k] > 0 { turn * (sum[k] / cnt[k] as f32 - rig.bones[k].bind_pos) } else { Vec3::ZERO };
            let first = rig.bones[k].children.first().copied();
            let (axis, len, seg) = match first {
                Some(c) => {
                    let d = rig.bones[c].p_rest - rig.bones[k].p_rest;
                    (d.try_normalize().unwrap_or(Vec3::Y), d.length(), rig.file.bones.iter().find(|b| b.name == rig.bones[c].name).map(|b| b.length).unwrap_or(1.0))
                }
                None => (com.try_normalize().unwrap_or(Vec3::Y), (com.length() * 2.0).max(0.05), 1.0),
            };
            let b = &mut rig.bones[k];
            b.com = if cnt[k] > 0 { com } else { axis * len * 0.5 };
            b.axis = axis;
            b.len = len;
            b.seg = seg;
        }
        let tot: f32 = rig.bones.iter().map(|b| b.mass).sum();
        for b in rig.bones.iter_mut() {
            b.mass = if tot > 0.0 { b.mass / tot } else { 1.0 / n as f32 };
        }
        let legs: Vec<f32> = rig.file.chains.iter().filter(|(k, _)| k.starts_with("leg")).filter_map(|(_, c)| c.first()).filter_map(|nm| rig.bones.iter().find(|b| &b.name == nm)).map(|b| b.p_rest.y).collect();
        rig.height = rig.bones.iter().map(|b| b.p_rest.y + (b.com.y * 2.0).max(0.0) * b.size).fold(0.1f32, f32::max);
        rig.leg = if legs.is_empty() { rig.height * 0.5 } else { legs.iter().sum::<f32>() / legs.len() as f32 };
        Ok(rig)
    }

    fn rest_fk(&mut self) {
        let w = self.fk(&Pose::rest(self.bones.len()));
        for (i, b) in self.bones.iter_mut().enumerate() {
            b.p_rest = w.pos[i];
            b.w_rest = w.rot[i];
        }
    }

    pub fn fk(&self, p: &Pose) -> World {
        let n = self.bones.len();
        let mut pos = vec![Vec3::ZERO; n];
        let mut rot = vec![Quat::IDENTITY; n];
        let yq = Quat::from_rotation_y(p.yaw);
        for (i, b) in self.bones.iter().enumerate() {
            let local = b.rest_r * (b.w_rest.inverse() * p.rot[i] * b.w_rest);
            match b.parent {
                None => {
                    pos[i] = p.root + yq * (b.rest_t + p.hips);
                    rot[i] = yq * local;
                }
                Some(q) => {
                    pos[i] = pos[q] + rot[q] * b.rest_t;
                    rot[i] = rot[q] * local;
                }
            }
        }
        World { pos, rot }
    }

    /// Set bone `i`'s world rotation, given the current world `w` of its parents
    pub fn set_world(&self, p: &mut Pose, w: &World, i: usize, q: Quat) {
        let b = &self.bones[i];
        let parent = match b.parent {
            Some(k) => w.rot[k],
            None => Quat::from_rotation_y(p.yaw),
        };
        let local = parent.inverse() * q;
        p.rot[i] = (b.w_rest * (b.rest_r.inverse() * local) * b.w_rest.inverse()).normalize();
    }

    /// A vector in bone `i`'s rest-world axes, posed
    pub fn dir(&self, w: &World, i: usize, v: Vec3) -> Vec3 {
        w.rot[i] * (self.bones[i].w_rest.inverse() * v)
    }

    pub fn com(&self, w: &World) -> Vec3 {
        let mut s = Vec3::ZERO;
        let mut m = 0.0;
        for (i, b) in self.bones.iter().enumerate() {
            s += (w.pos[i] + self.dir(w, i, b.com)) * b.mass;
            m += b.mass;
        }
        if m > 0.0 { s / m } else { Vec3::ZERO }
    }

    pub fn role(&self, r: &str) -> Option<usize> {
        self.roles.get(r).copied()
    }

    pub fn contact(&self, role: &str) -> Option<&Contact> {
        self.contacts.iter().find(|c| c.role == role)
    }

    /// The joint's height above its sole (0 for roles that are not contacts)
    pub fn ankle_h(&self, role: &str) -> f32 {
        self.contact(role).map(|c| -c.lo.y.min(c.hi.y)).unwrap_or(0.0).max(0.0)
    }

    /// Rest length of the two bones above `end` (a limb's reach)
    pub fn chain_len(&self, end: usize) -> f32 {
        let Some(lo) = self.bones[end].parent else { return 0.0 };
        let Some(up) = self.bones[lo].parent else { return 0.0 };
        (self.bones[lo].p_rest - self.bones[up].p_rest).length() + (self.bones[end].p_rest - self.bones[lo].p_rest).length()
    }

    /// The sole's 4 corners in the world for a contact whose joint is at `ankle` with world rotation `q`
    pub fn sole(&self, c: &Contact, ankle: Vec3, q: Quat) -> [Vec3; 4] {
        let r = q * self.bones[c.bone].w_rest.inverse();
        [Vec3::new(c.lo.x, c.lo.y, c.lo.z), Vec3::new(c.hi.x, c.lo.y, c.lo.z), Vec3::new(c.hi.x, c.lo.y, c.hi.z), Vec3::new(c.lo.x, c.lo.y, c.hi.z)].map(|v| ankle + r * v)
    }

    /// The sole's corners as `sole` gives them, but only of the part that is rigid with the foot's bone: a sole
    /// box that reaches past the foot's toe joint is cut off at that joint, because in front of it the toes bend
    /// and lie flat when the heel rises (a foot that rolls over its toe joint does not go under the floor)
    pub fn sole_firm(&self, c: &Contact, ankle: Vec3, q: Quat) -> [Vec3; 4] {
        let mut k = Contact { role: c.role.clone(), bone: c.bone, lo: c.lo, hi: c.hi };
        let side = c.role.rsplit('.').next().unwrap_or("");
        if let Some(t) = c.role.starts_with("foot").then(|| self.role(&format!("toe.{side}"))).flatten() {
            let z = self.bones[t].p_rest.z - self.bones[c.bone].p_rest.z;
            if z > c.lo.z && z < c.hi.z {
                if z > 0.0 {
                    k.hi.z = z;
                } else {
                    k.lo.z = z;
                }
            }
        }
        self.sole(&k, ankle, q)
    }

    /// How far in front of a contact's sole box its toes reach at rest (0 for a foot without toe bones)
    pub fn toe_reach(&self, c: &Contact) -> f32 {
        let foot = &self.bones[c.bone];
        let mut far = 0.0f32;
        let mut todo: Vec<usize> = foot.children.clone();
        while let Some(k) = todo.pop() {
            let b = &self.bones[k];
            far = far.max(b.p_rest.z + b.axis.z * b.len - foot.p_rest.z - c.hi.z);
            todo.extend(b.children.iter().copied());
        }
        far.max(0.0)
    }

    /// How the chain `name` of `n` bones shares out a turn, per axis: None when the rig file does not say
    pub fn shares(&self, name: &str, n: usize) -> Option<[&Vec<f32>; 3]> {
        let s = self.file.shares.get(name)?;
        let (x, y, z) = (s.get("x")?, s.get("y")?, s.get("z")?);
        (x.len() == n && y.len() == n && z.len() == n).then_some([x, y, z])
    }

    /// The helper bones follow their sources: a forearm ring turns with the hand part of the way, the cap over a
    /// shoulder goes half way with the arm, a kneecap stays over the bend. What a clip wrote on a helper itself
    /// (offset_deg) stays on top. A twist fades out where it cannot be told from a swing (a turn near 180 degrees)
    pub fn drive(&self, p: &mut Pose) {
        self.drive_some(p, None);
    }

    /// The helpers of the bones in `from` follow again, from nothing (a live joint-mod turned those bones after
    /// the clip's own helpers were set)
    pub fn drive_from(&self, p: &mut Pose, from: &[usize]) {
        for d in &self.drivers {
            if from.contains(&d.from) {
                p.rot[d.bone] = Quat::IDENTITY;
            }
        }
        self.drive_some(p, Some(from));
    }

    fn drive_some(&self, p: &mut Pose, only: Option<&[usize]>) {
        for d in &self.drivers {
            if only.is_some_and(|o| !o.contains(&d.from)) {
                continue;
            }
            let q = p.rot[d.from];
            let q = if q.w < 0.0 { -q } else { q };
            let v = Vec3::new(q.x, q.y, q.z);
            let out = match d.part {
                0 => {
                    let a = self.bones[d.bone].parent.map(|k| self.bones[k].axis).unwrap_or(Vec3::Y);
                    let s = v.dot(a);
                    let k = ((s * s + q.w * q.w - 0.05) / 0.25).clamp(0.0, 1.0);
                    Quat::from_axis_angle(a, 2.0 * s.atan2(q.w) * d.share * k * k * (3.0 - 2.0 * k))
                }
                1 => {
                    let a = self.bones[d.from].axis;
                    let s = v.dot(a);
                    let tw = if s * s + q.w * q.w < 1e-12 { Quat::IDENTITY } else { Quat::from_xyzw(a.x * s, a.y * s, a.z * s, q.w).normalize() };
                    Quat::IDENTITY.slerp(q * tw.inverse(), d.share)
                }
                2 => Quat::IDENTITY.slerp(q, d.share),
                _ => {
                    let (_, v) = self.split(d.from, p.rot[d.from]);
                    let span = d.input[1] - d.input[0];
                    let t = if span.abs() < 1e-6 { 0.0 } else { ((v[d.axis].to_degrees() - d.input[0]) / span).clamp(0.0, 1.0) };
                    Quat::from_axis_angle([Vec3::X, Vec3::Y, Vec3::Z][d.about], (d.output[0] + (d.output[1] - d.output[0]) * t).to_radians() * d.share)
                }
            };
            p.rot[d.bone] = (out * p.rot[d.bone]).normalize();
        }
    }

    /// The pose delta of bone `i` as per-axis angles (radians): the bone's own axis (its dominant rest direction)
    /// is a twist, the other two are swing components, so big rotations never flip the way Euler angles do
    pub fn split(&self, i: usize, q: Quat) -> (usize, [f32; 3]) {
        let a = self.bones[i].axis;
        let ax = if a.x.abs() >= a.y.abs() && a.x.abs() >= a.z.abs() {
            0
        } else if a.y.abs() >= a.z.abs() {
            1
        } else {
            2
        };
        let q = if q.w < 0.0 { -q } else { q };
        let e = [Vec3::X, Vec3::Y, Vec3::Z][ax];
        let s = Vec3::new(q.x, q.y, q.z).dot(e);
        let twist = if s * s + q.w * q.w < 1e-12 { Quat::IDENTITY } else { Quat::from_xyzw(e.x * s, e.y * s, e.z * s, q.w).normalize() };
        let mut swing = q * twist.inverse();
        if swing.w < 0.0 {
            swing = -swing;
        }
        let r = swing.to_scaled_axis();
        let mut v = [r.x, r.y, r.z];
        v[ax] = 2.0 * s.atan2(q.w);
        (ax, v)
    }

    pub fn join(ax: usize, v: [f32; 3]) -> Quat {
        let e = [Vec3::X, Vec3::Y, Vec3::Z][ax];
        let mut r = Vec3::from_array(v);
        r[ax] = 0.0;
        Quat::from_scaled_axis(r) * Quat::from_axis_angle(e, v[ax])
    }

    /// Clamp every bone to its limits except `keep` (IK-pinned chains are measured, not moved); the hits in degrees
    pub fn clamp(&self, p: &mut Pose, keep: &[usize]) -> Vec<(usize, f32)> {
        let mut hits = vec![];
        for (i, b) in self.bones.iter().enumerate() {
            let Some(l) = b.lim else { continue };
            let (ax, v) = self.split(i, p.rot[i]);
            let c = [v[0].clamp(l[0][0], l[0][1]), v[1].clamp(l[1][0], l[1][1]), v[2].clamp(l[2][0], l[2][1])];
            let ex = (0..3).map(|k| (v[k] - c[k]).abs()).fold(0.0f32, f32::max).to_degrees();
            if ex > 1e-3 {
                if !keep.contains(&i) {
                    p.rot[i] = Rig::join(ax, c);
                }
                if ex > 0.5 {
                    hits.push((i, ex));
                }
            }
        }
        hits
    }
}

// ---------------------------------------------------------------- rig.map

fn kind_of(raw: &str) -> Option<&'static str> {
    let low = raw.to_lowercase();
    let low = low.rsplit(':').next().unwrap_or(&low).to_string();
    let s: String = low.replace("left", "").replace("right", "").chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    let has = |k: &str| s.contains(k);
    if has("end") && (s.ends_with("end") || has("top")) || has("nub") {
        return None;
    }
    if ["thumb", "index", "middle", "ring", "pinky", "finger"].iter().any(|k| has(k)) {
        return Some("finger");
    }
    let checks: [(&[&str], &str); 22] = [
        (&["forearm", "lowerarm", "radius", "elbow"], "forearm"),
        (&["upperarm", "uparm", "humerus"], "upperarm"),
        (&["clavicle", "collar", "shoulder"], "clavicle"),
        (&["hand", "wrist"], "hand"),
        (&["thigh", "upleg", "upperleg", "femur"], "thigh"),
        (&["shin", "calf", "lowerleg", "tibia", "knee"], "shin"),
        (&["toe", "ball"], "toe"),
        (&["foot", "ankle"], "foot"),
        (&["neck"], "neck"),
        (&["head"], "head"),
        (&["jaw"], "jaw"),
        (&["eye"], "eye"),
        (&["chest", "thorax", "upperback"], "chest"),
        (&["spine", "abdomen", "lowerback", "torso"], "spine"),
        (&["hipjoint"], "hipjoint"),
        (&["hips", "pelvis", "hip"], "pelvis"),
        (&["tail"], "tail"),
        (&["wing"], "wing"),
        (&["ear"], "ear"),
        (&["arm"], "upperarm"),
        (&["leg"], "shin"),
        (&["root"], "root"),
    ];
    checks.iter().find(|(ks, _)| ks.iter().any(|k| has(k))).map(|(_, k)| *k)
}

fn side_of(raw: &str) -> Option<char> {
    let low = raw.to_lowercase();
    let s = low.rsplit(':').next().unwrap_or(&low);
    if s.contains("left") {
        return Some('L');
    }
    if s.contains("right") {
        return Some('R');
    }
    let t: Vec<&str> = s.split(|c: char| c == '_' || c == '.' || c == '-' || c == ' ').filter(|x| !x.is_empty()).collect();
    if t.len() > 1 {
        for e in [t[0], t[t.len() - 1]] {
            if e == "l" {
                return Some('L');
            }
            if e == "r" {
                return Some('R');
            }
        }
    }
    // CMU / compact: lfemur, rhand, lhumerus
    let rest = s.get(1..).unwrap_or("");
    if s.len() > 3 && kind_of(rest).is_some() && kind_of(rest) == kind_of(s) {
        if s.starts_with('l') {
            return Some('L');
        }
        if s.starts_with('r') {
            return Some('R');
        }
    }
    None
}

const SIDED: [&str; 12] = ["clavicle", "upperarm", "forearm", "hand", "thigh", "shin", "foot", "toe", "finger", "eye", "ear", "wing"];

fn mass_of(kind: &str) -> f32 {
    match kind {
        "pelvis" => 0.142,
        "spine" => 0.07,
        "chest" => 0.2,
        "neck" => 0.02,
        "head" => 0.07,
        "clavicle" => 0.01,
        "upperarm" => 0.028,
        "forearm" => 0.016,
        "hand" => 0.006,
        "thigh" => 0.1,
        "shin" => 0.0465,
        "foot" => 0.0145,
        "toe" => 0.003,
        "finger" | "eye" => 0.0005,
        "root" | "hipjoint" => 0.0,
        _ => 0.01,
    }
}

/// Sensible human limits (degrees, rest-world axes: x pitch, y twist, z roll) for the LEFT side; R mirrors y and z
fn limits_of(kind: &str, right: bool) -> Option<Limits> {
    let (x, y, z): ([f32; 2], [f32; 2], [f32; 2]) = match kind {
        "pelvis" => ([-35.0, 35.0], [-50.0, 50.0], [-25.0, 25.0]),
        "spine" => ([-30.0, 45.0], [-35.0, 35.0], [-30.0, 30.0]),
        "chest" => ([-30.0, 45.0], [-40.0, 40.0], [-30.0, 30.0]),
        "neck" => ([-45.0, 55.0], [-70.0, 70.0], [-40.0, 40.0]),
        "head" => ([-50.0, 60.0], [-80.0, 80.0], [-40.0, 40.0]),
        "clavicle" => ([-20.0, 20.0], [-30.0, 30.0], [-15.0, 35.0]),
        "upperarm" => ([-180.0, 80.0], [-100.0, 100.0], [-60.0, 180.0]),
        "forearm" => ([-155.0, 8.0], [-100.0, 100.0], [-20.0, 20.0]),
        "hand" => ([-80.0, 80.0], [-35.0, 35.0], [-50.0, 50.0]),
        "thigh" => ([-125.0, 40.0], [-50.0, 50.0], [-35.0, 65.0]),
        "shin" => ([-3.0, 155.0], [-25.0, 25.0], [-12.0, 12.0]),
        "foot" => ([-45.0, 55.0], [-35.0, 35.0], [-30.0, 30.0]),
        "toe" => ([-60.0, 40.0], [-10.0, 10.0], [-10.0, 10.0]),
        "jaw" => ([-5.0, 30.0], [-5.0, 5.0], [-5.0, 5.0]),
        "root" | "hipjoint" | "eye" => return None,
        _ => ([-60.0, 60.0], [-60.0, 60.0], [-60.0, 60.0]),
    };
    let m = |a: [f32; 2]| if right { [-a[1], -a[0]] } else { a };
    Some(Limits { x: Some(x), y: Some(m(y)), z: Some(m(z)) })
}

fn r3(v: f32) -> f32 {
    (v * 1000.0).round() / 1000.0
}

fn assign(role: &mut BTreeMap<usize, String>, j: usize, base: &str) {
    if role.contains_key(&j) {
        return;
    }
    let mut r = base.to_string();
    let mut k = 2;
    while role.values().any(|x| *x == r) {
        r = format!("{base}.{k}");
        k += 1;
    }
    role.insert(j, r);
}

/// `rig.map`: a rig file for a glTF skeleton (roles, chains, contacts from the skin, sockets, limits, masses)
pub fn map(src: &str, name: &str) -> Result<RigFile, String> {
    let g = glb::load(&super::repo(src))?;
    let joints = g.joints.clone();
    let js: std::collections::BTreeSet<usize> = joints.iter().copied().collect();
    let jparent = |i0: usize| -> Option<usize> {
        let mut i = i0;
        while let Some(p) = g.nodes[i].parent {
            if js.contains(&p) {
                return Some(p);
            }
            i = p;
        }
        None
    };
    let wpos: BTreeMap<usize, Vec3> = joints.iter().map(|&j| (j, g.world(j).w_axis.truncate())).collect();
    let height = wpos.values().map(|p| p.y).fold(0.1f32, f32::max);
    let depth = |j: usize| {
        let mut d = 0;
        let mut i = j;
        while let Some(p) = jparent(i) {
            d += 1;
            i = p;
        }
        d
    };
    let mut order = joints.clone();
    order.sort_by_key(|&j| (depth(j), j));
    let side_x = |x: f32| if x > 0.01 { Some('L') } else if x < -0.01 { Some('R') } else { None };
    let mut role: BTreeMap<usize, String> = BTreeMap::new();
    let mut spines = vec![];
    let mut fingers: BTreeMap<char, usize> = BTreeMap::new();
    for &j in &order {
        let nm = &g.nodes[j].name;
        let Some(k) = kind_of(nm) else { continue };
        if k == "spine" {
            spines.push(j);
            continue;
        }
        if SIDED.contains(&k) {
            let Some(s) = side_of(nm).or_else(|| side_x(wpos[&j].x)) else { continue };
            if k == "finger" {
                let c = fingers.entry(s).or_insert(0);
                *c += 1;
                assign(&mut role, j, &format!("finger.{c}.{s}"));
            } else {
                assign(&mut role, j, &format!("{k}.{s}"));
            }
        } else if k == "pelvis" && side_of(nm).is_some() {
            continue; // Rigify DEF-pelvis.L
        } else {
            assign(&mut role, j, k);
        }
    }
    if !role.values().any(|r| r == "chest") && spines.len() >= 2 {
        let c = spines.pop().unwrap();
        assign(&mut role, c, "chest");
    }
    for &j in &spines {
        assign(&mut role, j, "spine");
    }
    // geometry fallbacks for whatever the names did not say
    let children = |j: usize| joints.iter().filter(|&&c| jparent(c) == Some(j)).count();
    let leaves: Vec<usize> = joints.iter().copied().filter(|&j| children(j) == 0).collect();
    let has = |role: &BTreeMap<usize, String>, r: &str| role.values().any(|x| x == r);
    if !has(&role, "pelvis") {
        if let Some(&r0) = order.first() {
            assign(&mut role, r0, "pelvis");
        }
    }
    if !has(&role, "head") {
        if let Some(&h) = leaves.iter().max_by(|a, b| wpos[*a].y.total_cmp(&wpos[*b].y)) {
            assign(&mut role, h, "head");
        }
    }
    for (s, sx) in [('L', 1.0f32), ('R', -1.0)] {
        if !has(&role, &format!("foot.{s}")) {
            if let Some(&f) = leaves.iter().filter(|&&j| wpos[&j].x * sx > 0.01 && wpos[&j].y < 0.3 * height).min_by(|a, b| wpos[*a].y.total_cmp(&wpos[*b].y)) {
                assign(&mut role, f, &format!("foot.{s}"));
                if let Some(p) = jparent(f) {
                    assign(&mut role, p, &format!("shin.{s}"));
                    if let Some(q) = jparent(p) {
                        assign(&mut role, q, &format!("thigh.{s}"));
                    }
                }
            }
        }
        if !has(&role, &format!("hand.{s}")) {
            if let Some(&h) = leaves.iter().filter(|&&j| wpos[&j].x * sx > 0.1 * height && wpos[&j].y > 0.3 * height && !role.contains_key(&j)).max_by(|a, b| (wpos[*a].x * sx).total_cmp(&(wpos[*b].x * sx))) {
                assign(&mut role, h, &format!("hand.{s}"));
                if let Some(p) = jparent(h) {
                    assign(&mut role, p, &format!("forearm.{s}"));
                    if let Some(q) = jparent(p) {
                        assign(&mut role, q, &format!("upperarm.{s}"));
                    }
                }
            }
        }
    }
    let mut bones = vec![];
    for &j in &order {
        let r = role.get(&j).cloned();
        let kind = r.as_deref().map(|r| r.split('.').next().unwrap_or("")).unwrap_or("");
        let right = r.as_deref().is_some_and(|r| r.ends_with(".R"));
        bones.push(BoneDef { name: g.nodes[j].name.clone(), parent: jparent(j).map(|p| g.nodes[p].name.clone()), role: r.clone(), mass: mass_of(kind), limits: if r.is_some() { limits_of(kind, right) } else { None }, length: 1.0, size: 1.0 });
    }
    let tot: f32 = bones.iter().map(|b| b.mass).sum::<f32>().max(1e-6);
    for b in &mut bones {
        b.mass = (b.mass / tot * 10000.0).round() / 10000.0;
    }
    let find = |r: &str| role.iter().find(|(_, x)| x.as_str() == r).map(|(&j, _)| j);
    let mut chains = BTreeMap::new();
    for s in ["L", "R"] {
        let arm: Vec<String> = ["clavicle", "upperarm", "forearm", "hand"].iter().filter_map(|k| find(&format!("{k}.{s}"))).map(|j| g.nodes[j].name.clone()).collect();
        if arm.len() >= 3 {
            chains.insert(format!("arm.{s}"), arm);
        }
        let leg: Vec<String> = ["thigh", "shin", "foot", "toe"].iter().filter_map(|k| find(&format!("{k}.{s}"))).map(|j| g.nodes[j].name.clone()).collect();
        if leg.len() >= 3 {
            chains.insert(format!("leg.{s}"), leg);
        }
    }
    let of = |pre: &str| -> Vec<String> { order.iter().filter(|j| role.get(j).is_some_and(|r| r.starts_with(pre))).map(|&j| g.nodes[j].name.clone()).collect() };
    let mut spine = of("spine");
    spine.extend(of("chest"));
    if !spine.is_empty() {
        chains.insert("spine".into(), spine);
    }
    let mut neck = of("neck");
    neck.extend(of("head"));
    if !neck.is_empty() {
        chains.insert("neck".into(), neck);
    }
    let tail = of("tail");
    if !tail.is_empty() {
        chains.insert("tail".into(), tail);
    }
    // contacts and sockets from the skin: the vertices each joint carries most
    let m = &g.mesh;
    let owner = |v: usize| -> usize {
        let (wj, _) = m.weights[v].iter().enumerate().fold((0, -1.0f32), |a, (c, &w)| if w > a.1 { (c, w) } else { a });
        g.joints.get(m.joints[v][wj]).copied().unwrap_or(usize::MAX)
    };
    let mut contacts = BTreeMap::new();
    let mut sockets = BTreeMap::new();
    for s in ["L", "R"] {
        if let Some(f) = find(&format!("foot.{s}")) {
            let fp = wpos[&f];
            let toe = find(&format!("toe.{s}"));
            let vs: Vec<Vec3> = (0..m.pos.len()).filter(|&v| owner(v) == f || Some(owner(v)) == toe).map(|v| m.pos[v] - fp).collect();
            let sole = if vs.is_empty() {
                [[-0.05, -fp.y, -0.06], [0.05, -fp.y, 0.14]]
            } else {
                let lo = vs.iter().fold(Vec3::splat(f32::MAX), |a, v| a.min(*v));
                let hi = vs.iter().fold(Vec3::splat(f32::MIN), |a, v| a.max(*v));
                [[r3(lo.x), r3(lo.y), r3(lo.z)], [r3(hi.x), r3(lo.y), r3(hi.z)]]
            };
            contacts.insert(format!("foot.{s}"), ContactDef { bone: g.nodes[f].name.clone(), sole });
        }
        if let Some(h) = find(&format!("hand.{s}")) {
            let hp = wpos[&h];
            let vs: Vec<Vec3> = (0..m.pos.len()).filter(|&v| owner(v) == h).map(|v| m.pos[v] - hp).collect();
            let c = if vs.is_empty() { Vec3::new(0.0, -0.08, 0.0) } else { vs.iter().fold(Vec3::ZERO, |a, v| a + *v) / vs.len() as f32 };
            sockets.insert(format!("grip.{s}"), SocketDef { bone: g.nodes[h].name.clone(), offset: [r3(c.x), r3(c.y), r3(c.z)], rot: [0.0; 3] });
        }
    }
    Ok(RigFile { name: name.into(), source: src.into(), units: "m".into(), up: "+Y".into(), forward: "+Z".into(), bones, chains, contacts, sockets, springs: BTreeMap::new(), drivers: vec![], shares: BTreeMap::new(), rest: "bind".into() })
}

/// The turn about +Y that takes the rig file's declared `forward` onto the kit's +Z
fn facing_turn(forward: &str) -> Result<Quat, String> {
    use std::f32::consts::{FRAC_PI_2, PI};
    match forward.trim() {
        "" | "+Z" | "Z" => Ok(Quat::IDENTITY),
        "-Z" => Ok(Quat::from_rotation_y(PI)),
        "+X" | "X" => Ok(Quat::from_rotation_y(-FRAC_PI_2)),
        "-X" => Ok(Quat::from_rotation_y(FRAC_PI_2)),
        f => Err(format!("forward {f}: use +Z, -Z, +X or -X (the up axis must be +Y)")),
    }
}
