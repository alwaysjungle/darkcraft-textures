//! Positions from poses and poses from positions, in f64, on a `BodySpec`. No physics.
//!
//! API CARD (links are named by index: get one with `spec.find("hand.L")`)
//! - `Frame { pos, rot }`: every link's joint position and world orientation. `fk(spec, pose) -> Frame`.
//!   `frame.point(spec, link, rest_point) -> V3`: where a rest-space point of that link is now.
//!   `com(spec, &frame) -> V3`: the whole body's centre of mass.
//! - `set_world(spec, &mut pose, &frame, link, q)`: give a link this world orientation (its children follow).
//!   `frame` must be the fk of `pose` (only the link's parent orientation is read from it).
//! - `limb(spec, &mut pose, end_link, target, pole) -> miss`: two-bone reach. Turns the end link's
//!   grandparent (upper link, free turn) and parent (lower link, a hinge) so the end link's JOINT lands on
//!   `target` (world). `pole` is a world POINT: the middle joint (elbow, knee) goes on its side. The hinge
//!   bends about its own axis only, never backward (angle >= 0) and never past `limit[0][1]`. Out of reach the
//!   limb points straight at the target; the result is the miss in metres (INFINITY when the end link has
//!   no hinge parent with a grandparent).
//!   `limb_to(spec, &mut pose, end_link, target, pole, Some(world_rot))`: the same, then sets the end link's
//!   world orientation (a foot flat on the floor, a hand's facing).
//! - `aim(spec, &mut pose, link, dir_rest, dir_world)`: turn a link (the shortest way) so a rest direction
//!   of it points the given world way.
//! - `support(spec, &frame, floor, tol) -> hull`: the convex hull, as [x, z] points counter-clockwise seen
//!   from above, of the floor contacts within `tol` of the floor. `margin(&hull, [x, z]) -> f64`: metres
//!   inside the hull (negative outside; NEG_INFINITY for an empty hull).
//! - `blend(a, b, t) -> Pose`: root moved in a straight line, each turn by slerp.
//! - `Retarget::new(from, to)`, `.apply(&pose) -> Pose`: carries a pose to a body with other proportions
//!   and another rest pose so the world DIRECTIONS of the bones match (twist about the bone carries over).
//!   Root height and travel (measured from each body's rest root) scale by the ratio of leg lengths.
//! - `vel(spec, a, b, dt) -> PoseVel { root, turn }`: root velocity and per-link turn rate (rotation vector
//!   per second in the parent's frame; link 0's in the world). `point_vel(spec, a, b, dt, link, rest_point)`.
//! - `pose_dist(spec, a, b) -> f64`: the largest joint turn between two poses, radians.
//! - `chain(spec, from_link, to_link) -> Vec<usize>`: the links on the path between two links, both ends
//!   included (empty when an index is out of range).
//!
//! Bad input never panics: a pose shorter than the body counts the missing turns as rest (functions that
//! change the pose fill them in), an out-of-range link index does nothing.
use crate::geom::*;
use crate::spec::{BodySpec, Joint, Pose};

/// Every link's joint position and world orientation
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    /// World position of each link's joint
    pub pos: Vec<V3>,
    /// World orientation of each link (identity at rest)
    pub rot: Vec<Q4>,
}

impl Frame {
    /// Where a point given in body rest space, carried by `link`, is now (the link's joint if out of range)
    pub fn point(&self, spec: &BodySpec, link: usize, rest_point: V3) -> V3 {
        match (spec.links.get(link), self.pos.get(link), self.rot.get(link)) {
            (Some(l), Some(&p), Some(&q)) => add(p, qrot(q, sub(rest_point, l.anchor))),
            _ => ZERO,
        }
    }
}

fn turn(pose: &Pose, i: usize) -> Q4 {
    pose.rot.get(i).copied().unwrap_or(IDENT)
}

fn fill(spec: &BodySpec, pose: &mut Pose) {
    if pose.rot.len() < spec.links.len() {
        pose.rot.resize(spec.links.len(), IDENT);
    }
}

/// Positions and world orientations of every link for a pose
pub fn fk(spec: &BodySpec, pose: &Pose) -> Frame {
    let n = spec.links.len();
    let mut pos = Vec::with_capacity(n);
    let mut rot: Vec<Q4> = Vec::with_capacity(n);
    for (i, l) in spec.links.iter().enumerate() {
        let r = turn(pose, i);
        match l.parent {
            Some(p) if p < i => {
                let pr = rot[p];
                pos.push(add(pos[p], qrot(pr, sub(l.anchor, spec.links[p].anchor))));
                rot.push(qnorm(qmul(pr, r)));
            }
            _ => {
                pos.push(if i == 0 { pose.root } else { l.anchor });
                rot.push(qnorm(r));
            }
        }
    }
    Frame { pos, rot }
}

/// The whole body's centre of mass, world
pub fn com(spec: &BodySpec, frame: &Frame) -> V3 {
    let (mut s, mut m) = (ZERO, 0.0);
    for (i, l) in spec.links.iter().enumerate() {
        s = add(s, scale(frame.point(spec, i, l.com), l.mass));
        m += l.mass;
    }
    if m > 0.0 { scale(s, 1.0 / m) } else { ZERO }
}

/// Set a link's world orientation to `q` (its children turn with it). `frame` is the fk of `pose`.
pub fn set_world(spec: &BodySpec, pose: &mut Pose, frame: &Frame, link: usize, q: Q4) {
    let Some(l) = spec.links.get(link) else { return };
    fill(spec, pose);
    let pw = match l.parent {
        Some(p) => frame.rot.get(p).copied().unwrap_or(IDENT),
        None => IDENT,
    };
    pose.rot[link] = qnorm(qmul(qconj(pw), q));
}

/// Turn `link` the shortest way so that its rest direction `dir_rest` points along `dir_world`
pub fn aim(spec: &BodySpec, pose: &mut Pose, link: usize, dir_rest: V3, dir_world: V3) {
    if link >= spec.links.len() || len(dir_rest) < 1e-12 || len(dir_world) < 1e-12 {
        return;
    }
    let f = fk(spec, pose);
    let now = qrot(f.rot[link], dir_rest);
    let q = qmul(qbetween(now, dir_world), f.rot[link]);
    set_world(spec, pose, &f, link, q);
}

/// The rotation whose columns are the three unit vectors x, y, z (a right-handed triad)
fn quat_from_basis(x: V3, y: V3, z: V3) -> Q4 {
    let (m00, m01, m02) = (x[0], y[0], z[0]);
    let (m10, m11, m12) = (x[1], y[1], z[1]);
    let (m20, m21, m22) = (x[2], y[2], z[2]);
    let tr = m00 + m11 + m22;
    let q = if tr > 0.0 {
        let s = (tr + 1.0).sqrt() * 2.0;
        [(m21 - m12) / s, (m02 - m20) / s, (m10 - m01) / s, 0.25 * s]
    } else if m00 > m11 && m00 > m22 {
        let s = (1.0 + m00 - m11 - m22).sqrt() * 2.0;
        [0.25 * s, (m01 + m10) / s, (m02 + m20) / s, (m21 - m12) / s]
    } else if m11 > m22 {
        let s = (1.0 + m11 - m00 - m22).sqrt() * 2.0;
        [(m01 + m10) / s, 0.25 * s, (m12 + m21) / s, (m02 - m20) / s]
    } else {
        let s = (1.0 + m22 - m00 - m11).sqrt() * 2.0;
        [(m02 + m20) / s, (m12 + m21) / s, 0.25 * s, (m10 - m01) / s]
    };
    qnorm(q)
}

/// Any unit vector square to `a`
fn any_perp(a: V3) -> V3 {
    let p = if a[0].abs() < 0.9 { X } else { Y };
    unit(cross(a, p))
}

/// Two-bone reach: see the API card. Returns the miss in metres.
pub fn limb(spec: &BodySpec, pose: &mut Pose, end_link: usize, target: V3, pole: V3) -> f64 {
    let Some(e) = spec.links.get(end_link) else { return f64::INFINITY };
    let Some(m) = e.parent else { return f64::INFINITY };
    let Some(u) = spec.links[m].parent else { return f64::INFINITY };
    let Joint::Hinge { axis } = spec.links[m].joint else { return f64::INFINITY };
    if !target.iter().chain(pole.iter()).all(|v| v.is_finite()) {
        return f64::INFINITY;
    }
    fill(spec, pose);
    let h = unit(axis);
    let (lu, lm) = (&spec.links[u], &spec.links[m]);
    let b1 = sub(lm.anchor, lu.anchor);
    let b2 = sub(e.anchor, lm.anchor);
    // allowed bend: never backward, never past the limit
    let lo = lm.limit[0][0].max(0.0);
    let hi = lm.limit[0][1].max(lo);
    // |b1 + R(h, th) b2|^2 = k0 + 2 A cos(th - phi)
    let p = scale(h, dot(b2, h));
    let w = sub(b2, p);
    let (cw, sw) = (dot(b1, w), dot(b1, cross(h, w)));
    let amp = (cw * cw + sw * sw).sqrt();
    let phi = sw.atan2(cw);
    let k0 = dot(b1, b1) + dot(b2, b2) + 2.0 * dot(b1, p);
    let f0 = fk(spec, pose);
    let s = f0.pos[u];
    let d = sub(target, s);
    let dl = len(d);
    let th = if amp < 1e-12 {
        lo
    } else {
        // the cosine the target asks for (outside -1..1 when out of reach)
        let g = (dl * dl - k0) / (2.0 * amp);
        let ac = g.clamp(-1.0, 1.0).acos();
        let tau = std::f64::consts::TAU;
        let wrap = |t: f64| {
            let mut t = t;
            while t < lo - 1e-12 {
                t += tau;
            }
            while t >= lo - 1e-12 + tau {
                t -= tau;
            }
            t.max(lo)
        };
        let mut best = (f64::INFINITY, lo);
        for c in [lo, hi, wrap(phi + ac), wrap(phi - ac)] {
            if c > hi + 1e-12 {
                continue;
            }
            let c = c.min(hi);
            let err = ((c - phi).cos() - g).abs();
            if err < best.0 - 1e-12 || ((err - best.0).abs() <= 1e-12 && c < best.1) {
                best = (err, c);
            }
        }
        best.1
    };
    let rm = qaxis(h, th);
    // the limb in the upper link's own (rest) axes
    let v = add(b1, qrot(rm, b2));
    let a_l = if len(v) < 1e-12 { unit(b1) } else { unit(v) };
    let c_l = {
        let c = sub(h, scale(a_l, dot(h, a_l)));
        if len(c) < 1e-9 { any_perp(a_l) } else { unit(c) }
    };
    let side_l = cross(a_l, c_l);
    // the same triad in the world: along the target, the middle joint toward the pole
    let wu = f0.rot[u];
    let a_w = if dl < 1e-12 { qrot(wu, a_l) } else { scale(d, 1.0 / dl) };
    let pv = unit(sub(pole, s));
    let raw = sub(pv, scale(a_w, dot(pv, a_w)));
    let rl = len(raw);
    // a pole nearly in line with the limb says little: lean (continuously) on the present bend side
    let now = qrot(wu, side_l);
    let fb = unit(sub(now, scale(a_w, dot(now, a_w))));
    let mut side_w = unit(add(scale(unit(raw), rl.min(0.35)), scale(fb, (0.35 - rl).max(0.0))));
    if len(side_w) < 0.5 {
        side_w = any_perp(a_w);
    }
    // two right-handed triads (along, side, along x side); the upper link's turn takes one to the other
    let ql = quat_from_basis(a_l, side_l, cross(a_l, side_l));
    let qw = quat_from_basis(a_w, side_w, cross(a_w, side_w));
    let wu_new = qnorm(qmul(qw, qconj(ql)));
    set_world(spec, pose, &f0, u, wu_new);
    pose.rot[m] = rm;
    let f1 = fk(spec, pose);
    dist(f1.pos[end_link], target)
}

/// The side a two-bone limb bends to in this pose, in the world (unit): the way its middle joint points,
/// square to the line between its ends. It is what `limb` keeps when its pole says nothing, and it is there
/// for a straight limb too (the middle joint's hinge says which way it would bend). None for a link that is
/// not the end of such a limb.
pub fn bend_side(spec: &BodySpec, pose: &Pose, end_link: usize) -> Option<V3> {
    let e = spec.links.get(end_link)?;
    let m = e.parent?;
    let u = spec.links[m].parent?;
    let Joint::Hinge { axis } = spec.links[m].joint else { return None };
    let h = unit(axis);
    let b1 = sub(spec.links[m].anchor, spec.links[u].anchor);
    let b2 = sub(e.anchor, spec.links[m].anchor);
    let v = add(b1, qrot(pose.rot.get(m).copied().unwrap_or(IDENT), b2));
    let a_l = if len(v) < 1e-12 { unit(b1) } else { unit(v) };
    let c = sub(h, scale(a_l, dot(h, a_l)));
    let c_l = if len(c) < 1e-9 { any_perp(a_l) } else { unit(c) };
    let f = fk(spec, pose);
    Some(qrot(f.rot[u], cross(a_l, c_l)))
}

/// `limb`, then (when given) the end link's world orientation is set to `end_world_rot`
pub fn limb_to(spec: &BodySpec, pose: &mut Pose, end_link: usize, target: V3, pole: V3, end_world_rot: Option<Q4>) -> f64 {
    let miss = limb(spec, pose, end_link, target, pole);
    if let (Some(q), true) = (end_world_rot, miss.is_finite()) {
        let f = fk(spec, pose);
        set_world(spec, pose, &f, end_link, q);
    }
    miss
}

/// The convex hull, [x, z] counter-clockwise seen from above (+Y), of the floor contacts whose lowest point is
/// within `tol` of the floor
pub fn support(spec: &BodySpec, frame: &Frame, floor: f64, tol: f64) -> Vec<[f64; 2]> {
    let mut pts = Vec::new();
    for (i, l) in spec.links.iter().enumerate() {
        for c in &l.contacts {
            let p = frame.point(spec, i, c.at);
            if p[1] - c.r - floor <= tol {
                pts.push([p[0], p[2]]);
            }
        }
    }
    hull(pts)
}

/// The turn a -> b -> c of [x, z] points: positive when it goes counter-clockwise seen from above (a positive
/// turn about +Y), i.e. the +Y part of (b - a) x (c - a)
fn turn2(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    (b[1] - a[1]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[1] - a[1])
}

fn hull(mut pts: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    pts.retain(|p| p[0].is_finite() && p[1].is_finite());
    pts.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    pts.dedup_by(|a, b| (a[0] - b[0]).abs() < 1e-12 && (a[1] - b[1]).abs() < 1e-12);
    if pts.len() < 3 {
        return pts;
    }
    let mut lower: Vec<[f64; 2]> = Vec::new();
    for &p in &pts {
        while lower.len() >= 2 && turn2(lower[lower.len() - 2], lower[lower.len() - 1], p) <= 1e-15 {
            lower.pop();
        }
        lower.push(p);
    }
    let mut upper: Vec<[f64; 2]> = Vec::new();
    for &p in pts.iter().rev() {
        while upper.len() >= 2 && turn2(upper[upper.len() - 2], upper[upper.len() - 1], p) <= 1e-15 {
            upper.pop();
        }
        upper.push(p);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

fn seg_dist(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
    let l2 = dx * dx + dz * dz;
    let t = if l2 < 1e-24 { 0.0 } else { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dz) / l2).clamp(0.0, 1.0) };
    let (x, z) = (a[0] + t * dx - p[0], a[1] + t * dz - p[1]);
    (x * x + z * z).sqrt()
}

/// How far `p` ([x, z]) is inside the hull, metres; negative outside (minus the distance to the hull)
pub fn margin(hull: &[[f64; 2]], p: [f64; 2]) -> f64 {
    match hull.len() {
        0 => f64::NEG_INFINITY,
        1 => -seg_dist(p, hull[0], hull[0]),
        n => {
            let mut dmin = f64::INFINITY;
            let mut inside = n >= 3;
            for i in 0..n {
                let (a, b) = (hull[i], hull[(i + 1) % n]);
                dmin = dmin.min(seg_dist(p, a, b));
                if turn2(a, b, p) < 0.0 {
                    inside = false;
                }
            }
            if inside { dmin } else { -dmin }
        }
    }
}

/// From pose `a` to pose `b`: root in a straight line, every turn by slerp, `t` in 0..1
pub fn blend(a: &Pose, b: &Pose, t: f64) -> Pose {
    let n = a.rot.len().max(b.rot.len());
    Pose {
        root: lerp(a.root, b.root, t),
        rot: (0..n).map(|i| qslerp(turn(a, i), turn(b, i), t)).collect(),
    }
}

/// Carries poses from one body to another (see the API card)
#[derive(Clone, Debug)]
pub struct Retarget {
    /// For each link of the target body: the matching link of the source body, if any
    map: Vec<Option<usize>>,
    /// For each link of the target body: the shortest turn from its rest bone direction to the source's
    fix: Vec<Q4>,
    parent: Vec<Option<usize>>,
    from_root: V3,
    to_root: V3,
    ratio: f64,
    from_parent: Vec<Option<usize>>,
}

impl Retarget {
    pub fn new(from: &BodySpec, to: &BodySpec) -> Retarget {
        let mut map = Vec::new();
        let mut fix = Vec::new();
        for l in &to.links {
            let j = from.find(&l.name);
            map.push(j);
            let c = match j {
                Some(j) => {
                    let (dt, df) = (sub(l.end, l.anchor), sub(from.links[j].end, from.links[j].anchor));
                    if len(dt) < 1e-9 || len(df) < 1e-9 { IDENT } else { qbetween(dt, df) }
                }
                None => IDENT,
            };
            fix.push(c);
        }
        let (lf, lt) = (from.leg(), to.leg());
        let ratio = if lf > 1e-6 && lt > 1e-6 {
            lt / lf
        } else if from.stature > 1e-6 && to.stature > 1e-6 {
            to.stature / from.stature
        } else {
            1.0
        };
        Retarget {
            map,
            fix,
            parent: to.links.iter().map(|l| l.parent).collect(),
            from_root: from.links.first().map(|l| l.anchor).unwrap_or(ZERO),
            to_root: to.links.first().map(|l| l.anchor).unwrap_or(ZERO),
            ratio,
            from_parent: from.links.iter().map(|l| l.parent).collect(),
        }
    }

    /// The ratio root height and travel are scaled by (target leg / source leg)
    pub fn ratio(&self) -> f64 {
        self.ratio
    }

    /// A pose of the source body as a pose of the target body
    pub fn apply(&self, pose: &Pose) -> Pose {
        // world orientations of the source body (parents come first)
        let mut fw: Vec<Q4> = Vec::with_capacity(self.from_parent.len());
        for (j, p) in self.from_parent.iter().enumerate() {
            let pw = match *p {
                Some(p) if p < j => fw[p],
                _ => IDENT,
            };
            fw.push(qnorm(qmul(pw, turn(pose, j))));
        }
        let n = self.map.len();
        let mut tw: Vec<Q4> = Vec::with_capacity(n);
        let mut rot = Vec::with_capacity(n);
        for i in 0..n {
            let pw = match self.parent[i] {
                Some(p) if p < i => tw[p],
                _ => IDENT,
            };
            let w = match self.map[i] {
                Some(j) => qnorm(qmul(fw[j], self.fix[i])),
                None => pw,
            };
            rot.push(qnorm(qmul(qconj(pw), w)));
            tw.push(w);
        }
        let off = scale(sub(pose.root, self.from_root), self.ratio);
        Pose { root: add(self.to_root, off), rot }
    }
}

/// Root velocity and per-link turn rate between two poses
#[derive(Clone, Debug, PartialEq)]
pub struct PoseVel {
    /// Metres per second, world
    pub root: V3,
    /// Each link's turn rate relative to its parent (rotation vector per second, parent's frame; link 0: world)
    pub turn: Vec<V3>,
}

/// From pose `a` to pose `b` in `dt` seconds (`dt` <= 0 gives zero velocities)
pub fn vel(spec: &BodySpec, a: &Pose, b: &Pose, dt: f64) -> PoseVel {
    let k = if dt > 0.0 && dt.is_finite() { 1.0 / dt } else { 0.0 };
    PoseVel {
        root: scale(sub(b.root, a.root), k),
        turn: (0..spec.links.len()).map(|i| scale(qlog(qmul(turn(b, i), qconj(turn(a, i)))), k)).collect(),
    }
}

/// World velocity of a rest-space point of `link` going from pose `a` to pose `b` in `dt` seconds
pub fn point_vel(spec: &BodySpec, a: &Pose, b: &Pose, dt: f64, link: usize, rest_point: V3) -> V3 {
    let k = if dt > 0.0 && dt.is_finite() { 1.0 / dt } else { 0.0 };
    let (fa, fb) = (fk(spec, a), fk(spec, b));
    scale(sub(fb.point(spec, link, rest_point), fa.point(spec, link, rest_point)), k)
}

/// The largest joint turn between two poses, radians (the root's position does not count)
pub fn pose_dist(spec: &BodySpec, a: &Pose, b: &Pose) -> f64 {
    (0..spec.links.len()).map(|i| qangle(turn(a, i), turn(b, i))).fold(0.0, f64::max)
}

fn up_path(spec: &BodySpec, mut i: usize) -> Vec<usize> {
    let mut v = vec![i];
    while let Some(p) = spec.links[i].parent {
        if p >= i || v.len() > spec.links.len() {
            break;
        }
        v.push(p);
        i = p;
    }
    v
}

/// The links on the path from `from_link` to `to_link`, both included, in order
pub fn chain(spec: &BodySpec, from_link: usize, to_link: usize) -> Vec<usize> {
    let n = spec.links.len();
    if from_link >= n || to_link >= n {
        return Vec::new();
    }
    let a = up_path(spec, from_link);
    let b = up_path(spec, to_link);
    let Some((ia, ib)) = a.iter().enumerate().find_map(|(ia, x)| b.iter().position(|y| y == x).map(|ib| (ia, ib)))
    else {
        return Vec::new();
    };
    let mut out: Vec<usize> = a[..=ia].to_vec();
    out.extend(b[..ib].iter().rev());
    out
}
