//! Mason level kit (user 11-10: "a map building system that is intuitive, easy to use, blends seamlessly, and is
//! fun, and is robust in size ... everything i need to build every level type in a fromsoft style game ... fill in
//! gaps like pathing etc. caves etc"). The level types the plain shapes and the megalithic pieces did not cover,
//! each ONE call (RPC mason.make {kind, ..}) that lays ordinary pieces, so all of it fuses, collides, drags, saves
//! and undoes like any other piece:
//! - ground: `cliff` (a rock face along a line: strata ledges, ribs and an uneven crest, never the same twice),
//!   `boulders` (a seeded cluster seated on the ground), `cave` (a tunnel cut along a line, chambers, flared mouths)
//! - ways: `trail` and `road` (laid on the ground along a line), `steps` (a human flight between two heights)
//! - building: `wall` (a curtain wall with a wall walk, parapet and merlons along a line), `tower` (hollow, door,
//!   battlements, cap), `door`, `window` (a passage or a light cut through whatever stands there, framed)
//! A kind this file does not know is a megalithic one (mega.rs).
use super::*;

pub(super) const KINDS: &str = "kind: cave | cliff | boulders | trail | road | steps | wall | tower | door | window, or megalithic";

/// The same numbers for the same seed, on every machine.
struct Rng(u32);
impl Rng {
    fn f(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.0 >> 8) as f32 / 16777216.0
    }
    fn r(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
}

pub(super) fn pts_of(p: &Value, k: &str) -> Option<Vec<Vec3>> {
    let a = p.get(k)?.as_array()?;
    let v: Vec<Vec3> = a.iter().filter_map(|q| f3(Some(q)).map(Vec3::from_array)).collect();
    (v.len() == a.len() && v.len() >= 2).then_some(v)
}

/// Points every `step` metres along the smooth curve through `w`, each with the flat direction the curve runs.
pub(super) fn along(w: &[Vec3], step: f32) -> Vec<(Vec3, Vec3)> {
    let mut line = Vec::new();
    for i in 0..w.len() - 1 {
        let (p0, p1, p2, p3) = (w[i.saturating_sub(1)], w[i], w[i + 1], w[(i + 2).min(w.len() - 1)]);
        let n = ((p2 - p1).length() / 0.5).ceil().max(1.0) as usize;
        for k in 0..n {
            line.push(catmull(p0, p1, p2, p3, k as f32 / n as f32));
        }
    }
    line.push(w[w.len() - 1]);
    let (mut out, mut acc, mut next) = (Vec::new(), 0.0f32, 0.0f32);
    for i in 0..line.len() - 1 {
        let (a, b) = (line[i], line[i + 1]);
        let l = (b - a).length();
        if l < 1e-5 {
            continue;
        }
        let d = Vec3::new(b.x - a.x, 0.0, b.z - a.z).normalize_or_zero();
        while next <= acc + l {
            out.push((a.lerp(b, (next - acc) / l), if d == Vec3::ZERO { Vec3::X } else { d }));
            next += step;
        }
        acc += l;
    }
    out
}

/// The turn that lays a piece's own x along the flat direction `t`.
pub(super) fn yaw_of(t: Vec3) -> Quat {
    Quat::from_rotation_y(-t.z.atan2(t.x))
}

pub(super) fn piece(shape: Shape, kind: Kind, pos: Vec3, rot: Quat, size: Vec3) -> Piece {
    let (round, blend, tint) = kind.defaults();
    Piece { shape, kind, pos, rot, size, round, blend, tint, ..Default::default() }
}

fn toned(t: [f32; 3], k: f32) -> [f32; 3] {
    t.map(|c| (c * k).clamp(0.0, 1.0))
}

/// The kinds that are rock or earth, not masonry: they have one natural type, "type" does not change them.
const NATURAL: [&str; 3] = ["cave", "cliff", "boulders"];

/// Two types of masonry: {"type": "standard" | "megalithic"} on any built kind. Returns the call with the
/// type's sizes filled in where the caller gave none, and Some(true) megalithic / Some(false) standard / None
/// when no type was asked (each kind then keeps its old sizes). Megalithic = the same piece at giant scale
/// with cyclopean joints; standard = at human scale.
pub(super) fn typed(p: &Value) -> Result<(Value, Option<bool>), String> {
    let kind = p.get("kind").and_then(|v| v.as_str()).unwrap_or("");
    let mega = match p.get("type").and_then(|v| v.as_str()) {
        None => return Ok((p.clone(), None)),
        Some("standard") => false,
        Some("megalithic") => true,
        Some(t) => return Err(format!("type: standard | megalithic (got {t})")),
    };
    if NATURAL.contains(&kind) {
        return Ok((p.clone(), None));
    }
    let len = match (f3(p.get("from")), f3(p.get("to"))) {
        (Some(a), Some(b)) => (Vec3::from_array(b) - Vec3::from_array(a)).length(),
        _ => 0.0,
    };
    let bays = (len / 6.0).round().max(1.0);
    // (key, value) defaults per kind and type; a key the caller gave is never touched
    let fill: &[(&str, f32)] = match (kind, mega) {
        ("wall", true) => &[("height", 60.0), ("thickness", 14.0), ("found", 12.0), ("joint", 4.0)],
        ("tower", true) => &[("diameter", 40.0), ("height", 90.0)],
        ("steps", true) => &[("width", 30.0), ("rise", 1.5)],
        ("door", true) => &[("width", 8.0), ("height", 16.0), ("depth", 12.0)],
        ("window", true) => &[("width", 6.0), ("height", 12.0), ("depth", 12.0)],
        ("road", true) => &[("width", 24.0), ("found", 10.0)],
        ("trail", true) => &[("width", 10.0), ("found", 8.0)],
        ("colonnade", false) => &[("length", 12.0), ("height", 4.0)],
        ("bridge", false) => &[("width", 3.5), ("depth", 6.0), ("joint", 0.4), ("bays", bays)],
        ("gate", false) => &[("width", 4.0), ("height", 6.0), ("depth", 2.0), ("joint", 0.4)],
        ("stairs", false) => &[("width", 3.0), ("rise", 0.18), ("human", 0.0)],
        ("ziggurat" | "terraces", false) => &[("joint", 0.4)],
        ("dome", false) => &[("diameter", 8.0), ("joint", 0.4)],
        ("vault", false) => &[("width", 4.0), ("height", 6.0), ("joint", 0.4)],
        ("buttress", false) => &[("height", 6.0), ("reach", 3.0), ("joint", 0.4)],
        _ => &[],
    };
    let mut q = p.clone();
    if let Some(o) = q.as_object_mut() {
        for (k, v) in fill {
            o.entry(*k).or_insert(json!(v));
        }
        if !mega && !o.contains_key("size") {
            match kind {
                "ziggurat" | "terraces" => drop(o.insert("size".into(), json!([20.0, 10.0, 20.0]))),
                "plinth" => drop(o.insert("size".into(), json!([2.6, 1.6, 2.6]))),
                _ => {}
            }
        }
    }
    Ok((q, Some(mega)))
}

/// Megalithic type on a kit kind: cyclopean courses ("joint", 4 m unless given) on every masonry piece tall
/// enough to hold one and a half of them. Small parts (merlons, sills) stay smooth so the size reads.
pub(super) fn cyclopean(ps: &mut [Piece], p: &Value) {
    let j = p.get("joint").and_then(|v| v.as_f64()).map(|v| v as f32).unwrap_or(4.0).clamp(0.0, 60.0);
    for q in ps.iter_mut() {
        if q.kind == Kind::Masonry && q.joint == 0.0 && q.size.y >= 1.5 * j {
            q.joint = j;
        }
    }
}

/// The pieces of one level-kit kind, or None when `kind` is not one of this kit's (a megalithic kind). `laid` =
/// the level so far (laid out): boulders, trails and roads are seated on it.
pub(super) fn make(p: &Value, laid: &[Piece]) -> Option<Result<Vec<Piece>, String>> {
    let kind = p.get("kind").and_then(|v| v.as_str())?;
    if !["cave", "cliff", "boulders", "trail", "road", "steps", "wall", "tower", "door", "window"].contains(&kind) {
        return None;
    }
    Some(build(kind, p, laid))
}

fn build(kind: &str, p: &Value, laid: &[Piece]) -> Result<Vec<Piece>, String> {
    let num = |k: &str, d: f32| p.get(k).and_then(|v| v.as_f64()).map(|v| v as f32).unwrap_or(d);
    let vec = |k: &str| f3(p.get(k)).map(Vec3::from_array);
    let flag = |k: &str, d: bool| p.get(k).and_then(|v| v.as_bool()).unwrap_or(d);
    let mat = match p.get("mat").and_then(|v| v.as_str()) {
        Some("rock") => Some(Kind::Rock),
        Some("earth") => Some(Kind::Earth),
        Some("timber") => Some(Kind::Timber),
        Some("masonry") => Some(Kind::Masonry),
        _ => None,
    };
    let tint = f3(p.get("tint"));
    let seed = num("seed", 1.0) as u32;
    // the ground under (x, z), looked for from 30 m above `y` to 60 m below it; `y` itself where nothing lies there
    let seat = |x: f32, z: f32, y: f32| top(laid, x, z, y + 30.0, 90.0).unwrap_or(y);
    let o = vec("pos").unwrap_or(Vec3::ZERO);
    let r = Quat::from_rotation_y(num("yaw", 0.0).to_radians());
    let mut out: Vec<Piece> = Vec::new();
    match kind {
        "door" | "window" => {
            // a passage (or a light) cut through whatever stands at `pos`: pos = the middle of the threshold (door)
            // or of the sill (window), `depth` = the wall's thickness there. Any size: a 16 m portal is the same call
            let door = kind == "door";
            let w = num("width", if door { 1.2 } else { 1.0 }).clamp(0.3, 200.0);
            let h = num("height", if door { 2.2 } else { 1.5 }).clamp(0.3, 400.0);
            let dp = num("depth", 2.0).clamp(0.2, 100.0);
            let arch = flag("arch", false) && h > 0.6 * w;
            let hr = if arch { h - 0.5 * w } else { h };
            let k = mat.unwrap_or(Kind::Masonry);
            let mk = |shape: Shape, c: Vec3, size: Vec3, cut: bool| {
                let mut q = piece(shape, k, o + r * c, r, size);
                if let Some(t) = tint {
                    q.tint = t;
                }
                if cut {
                    (q.cut, q.blend, q.round) = (true, 0.0, 0.0);
                }
                q
            };
            // the cut reaches a metre past both faces: a body walks in without meeting the cut's own end
            out.push(mk(Shape::Block, Vec3::new(0.0, 0.5 * hr, 0.0), Vec3::new(w, hr, dp + 2.0), true));
            if arch {
                let mut q = mk(Shape::Drum, Vec3::new(0.0, hr, 0.0), Vec3::new(w, dp + 2.0, w), true);
                q.rot = r * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
                out.push(q);
            }
            if flag("frame", true) {
                let ft = (0.12 * w).clamp(0.12, 1.5);
                for s in [-1.0f32, 1.0] {
                    let zf = s * (0.5 * dp + 0.25 * ft);
                    for sx in [-1.0f32, 1.0] {
                        out.push(mk(Shape::Block, Vec3::new(sx * 0.5 * (w + ft), 0.5 * hr, zf), Vec3::new(ft, hr, ft), false));
                    }
                    if !arch {
                        out.push(mk(Shape::Block, Vec3::new(0.0, hr + 0.5 * ft, zf), Vec3::new(w + 3.0 * ft, ft, 1.2 * ft), false));
                    }
                    if !door {
                        out.push(mk(Shape::Block, Vec3::new(0.0, -0.5 * ft, zf), Vec3::new(w + 3.0 * ft, ft, 1.6 * ft), false));
                    }
                }
            }
        }
        "cave" => {
            let pts = pts_of(p, "pts").ok_or("cave: pts: [[x, y, z], ..] along the tunnel's floor (2 or more)")?;
            let (w, h) = (num("width", 3.0).clamp(0.8, 80.0), num("height", 3.2).clamp(1.0, 80.0));
            let mut t = piece(Shape::Path, Kind::Rock, Vec3::ZERO, Quat::IDENTITY, Vec3::new(w, h, 1.0));
            (t.cut, t.round, t.blend) = (true, 0.42 * w.min(h), num("blend", 0.25).clamp(0.0, 2.0));
            t.pts = pts.clone();
            out.push(t);
            if flag("mouths", true) {
                // both ends open a little wider, as a cave mouth does
                for c in [pts[0], pts[pts.len() - 1]] {
                    let mut m = piece(Shape::Ball, Kind::Rock, c + Vec3::Y * 0.55 * h, Quat::IDENTITY, Vec3::new(1.5 * w, 1.25 * h, 1.5 * w));
                    (m.cut, m.blend) = (true, 0.4);
                    out.push(m);
                }
            }
            // chambers: rooms: [[x, y, z, radius], ..] = the middle of each chamber's floor: a flat floor under a dome
            for a in p.get("rooms").and_then(|v| v.as_array()).into_iter().flatten() {
                let a: Vec<f32> = a.as_array().map(|a| a.iter().filter_map(|v| v.as_f64()).map(|v| v as f32).collect()).unwrap_or_default();
                if a.len() < 4 {
                    return Err("cave: rooms: [[x, y, z, radius], ..]".into());
                }
                let (c, rad) = (Vec3::new(a[0], a[1], a[2]), a[3].clamp(1.0, 200.0));
                let mut f = piece(Shape::Drum, Kind::Rock, c + Vec3::Y * 0.3 * rad, Quat::IDENTITY, Vec3::new(2.0 * rad, 0.6 * rad, 2.0 * rad));
                (f.cut, f.round, f.blend) = (true, 0.25, 0.3);
                out.push(f);
                // the dome stands ON the floor (its lowest point is the floor's middle): it never digs a bowl into it
                let mut d = piece(Shape::Ball, Kind::Rock, c + Vec3::Y * 0.65 * rad, Quat::IDENTITY, Vec3::new(2.0 * rad, 1.3 * rad, 2.0 * rad));
                (d.cut, d.blend) = (true, 0.3);
                out.push(d);
            }
        }
        "cliff" => {
            let pts = pts_of(p, "pts").ok_or("cliff: pts: [[x, y, z], ..] along the cliff's foot (2 or more)")?;
            let h = num("height", 30.0).clamp(2.0, 500.0);
            let th = num("thickness", (0.3 * h).clamp(4.0, 40.0)).clamp(1.0, 200.0);
            let base = tint.unwrap_or(Kind::Rock.defaults().2);
            let sides: Vec<f32> = match num("side", 0.0) {
                s if s > 0.5 => vec![1.0],
                s if s < -0.5 => vec![-1.0],
                _ => vec![-1.0, 1.0],
            };
            let mut ridge = piece(Shape::Path, Kind::Rock, Vec3::ZERO, Quat::IDENTITY, Vec3::new(th, h, 1.0));
            (ridge.round, ridge.blend, ridge.found, ridge.tint) = ((0.2 * th).min(1.5), 0.9, num("found", 6.0).clamp(0.0, 60.0), base);
            ridge.pts = pts.clone();
            out.push(ridge);
            let mut g = Rng(seed.wrapping_mul(2654435761).wrapping_add(17));
            // one dip for the whole face: its strata all lean the same way, as bedded rock does
            let dip = g.r(-0.14, 0.14);
            let step = (0.3 * h).clamp(2.5, 30.0);
            for (c, t) in along(&pts, step) {
                let (n, yaw) = (Vec3::new(t.z, 0.0, -t.x), yaw_of(t));
                for s in sides.iter().copied() {
                    // strata: slabs at rising heights, each sticking out of the face as a ledge
                    let k = 2 + (g.f() * 2.0) as usize;
                    for j in 0..k {
                        let y = h * ((j as f32 + g.r(0.15, 0.85)) / k as f32);
                        let (len, sh, stick, deep) = (step * g.r(1.1, 2.0), h * g.r(0.10, 0.24), th * g.r(0.12, 0.38), th * g.r(0.5, 0.9));
                        let rot = yaw * Quat::from_rotation_y(g.r(-0.22, 0.22)) * Quat::from_rotation_z(dip + g.r(-0.05, 0.05)) * Quat::from_rotation_x(s * g.r(-0.08, 0.04));
                        let mut q = piece(Shape::Block, Kind::Rock, c + Vec3::Y * y + n * (s * (0.5 * th + stick - 0.5 * deep)), rot, Vec3::new(len, sh, deep));
                        (q.round, q.blend, q.tint) = (g.r(0.3, 1.0).min(0.4 * sh), g.r(0.5, 1.0), toned(base, g.r(0.9, 1.08)));
                        out.push(q);
                    }
                    // a rib: a tall narrow buttress of rock, leaning back into the face
                    if g.f() < 0.55 {
                        let (rw, rh, stick) = (step * g.r(0.35, 0.7), h * g.r(0.55, 1.02), th * g.r(0.15, 0.4));
                        let rot = yaw * Quat::from_rotation_y(g.r(-0.3, 0.3)) * Quat::from_rotation_x(s * g.r(0.02, 0.10));
                        let mut q = piece(Shape::Block, Kind::Rock, c + Vec3::Y * 0.5 * rh + n * (s * (0.2 * th + stick)), rot, Vec3::new(rw, rh, 0.6 * th));
                        (q.round, q.blend, q.tint) = (0.8f32.min(0.3 * rw), 1.0, toned(base, g.r(0.88, 1.04)));
                        out.push(q);
                    }
                }
                // the crest is uneven
                let rot = yaw * Quat::from_rotation_y(g.r(-0.4, 0.4));
                let mut q = piece(Shape::Ball, Kind::Rock, c + Vec3::Y * h * (1.0 + g.r(-0.03, 0.05)), rot, Vec3::new(step * g.r(1.0, 1.8), h * g.r(0.08, 0.2), th * g.r(0.8, 1.2)));
                (q.blend, q.tint) = (1.0, toned(base, g.r(0.92, 1.06)));
                out.push(q);
            }
        }
        "boulders" => {
            let n = (num("count", 7.0).max(1.0) as usize).min(200);
            let size = num("size", 2.0).clamp(0.2, 80.0);
            let spread = num("spread", 2.5 * size).clamp(0.0, 400.0);
            let base = tint.unwrap_or(Kind::Rock.defaults().2);
            let mut g = Rng(seed.wrapping_mul(2246822519).wrapping_add(3));
            for i in 0..n {
                let (rad, ang) = (if i == 0 { 0.0 } else { spread * g.f().sqrt() }, g.r(0.0, std::f32::consts::TAU));
                let (x, z) = (o.x + rad * ang.cos(), o.z + rad * ang.sin());
                // one big stone leads the group, the rest fall away in size
                let s = size * if i == 0 { 1.5 } else { g.r(0.45, 1.2) };
                let dims = Vec3::new(s * g.r(0.8, 1.4), s * g.r(0.55, 0.9), s * g.r(0.8, 1.3));
                let rot = Quat::from_rotation_y(g.r(0.0, std::f32::consts::TAU)) * Quat::from_rotation_x(g.r(-0.3, 0.3)) * Quat::from_rotation_z(g.r(-0.3, 0.3));
                let ball = g.f() < 0.6;
                // sunk a quarter into the ground: a stone lies in it, not on it
                let mut q = piece(if ball { Shape::Ball } else { Shape::Block }, Kind::Rock, Vec3::new(x, seat(x, z, o.y) + 0.27 * dims.y, z), rot, dims);
                (q.round, q.blend, q.tint) = (if ball { 0.0 } else { 0.3 * dims.min_element() }, 0.35, toned(base, g.r(0.88, 1.1)));
                out.push(q);
            }
        }
        "trail" | "road" => {
            let mut pts = pts_of(p, "pts").ok_or("trail / road: pts: [[x, y, z], ..] along it (2 or more)")?;
            let road = kind == "road";
            let w = num("width", if road { 4.0 } else { 1.8 }).clamp(0.4, 200.0);
            if flag("snap", true) {
                for q in pts.iter_mut() {
                    q.y = seat(q.x, q.z, q.y);
                }
            }
            // its top lies a hand above the ground and its edges melt in: walked onto without a step
            let k = mat.unwrap_or(if road { Kind::Masonry } else { Kind::Earth });
            let mut q = piece(Shape::Path, k, Vec3::ZERO, Quat::IDENTITY, Vec3::new(w, if road { 0.35 } else { 0.3 }, 1.0));
            q.pts = pts.iter().map(|c| *c - Vec3::Y * 0.18).collect();
            (q.round, q.found) = (if road { 0.04 } else { 0.12 }, num("found", if road { 4.0 } else { 3.0 }).clamp(0.0, 60.0));
            if !road {
                (q.blend, q.tint) = (0.5, [0.55, 0.47, 0.34]);
            }
            if let Some(t) = tint {
                q.tint = t;
            }
            out.push(q);
        }
        "steps" => {
            let (mut a, mut b) = (vec("from").ok_or("steps: from: [x, y, z] and to: [x, y, z], the foot and the head of the flight")?, vec("to").ok_or("steps: to: [x, y, z]")?);
            if b.y < a.y {
                std::mem::swap(&mut a, &mut b);
            }
            let (w, flat) = (num("width", 2.0).clamp(0.5, 200.0), Vec3::new(b.x - a.x, 0.0, b.z - a.z));
            let (len, dy) = (flat.length(), b.y - a.y);
            let n = ((dy / num("rise", 0.18).clamp(0.08, 2.0)).round().max(1.0) as usize).min(600);
            let (rise, run) = (dy / n as f32, len / n as f32);
            if run < 0.18 {
                return Err(format!("steps: too steep ({:.2} m of run a step; give it {:.1} m of length or more)", run, 0.25 * n as f32));
            }
            let (k, yaw) = (mat.unwrap_or(Kind::Masonry), yaw_of(flat / len));
            let th = (2.0 * rise).max(0.4);
            for i in 0..n {
                let c = Vec3::new((i as f32 + 0.5) * run, (i as f32 + 1.0) * rise - 0.5 * th, 0.0);
                let mut q = piece(Shape::Block, k, a + yaw * c, yaw, Vec3::new(run + 0.03, th, w));
                if let Some(t) = tint {
                    q.tint = t;
                }
                out.push(q);
            }
            // the mass under the treads: one sloped block, so the flight is solid from below as well
            let rot = yaw * Quat::from_rotation_z((dy / len).atan());
            let mut q = piece(Shape::Block, k, (a + b) * 0.5 - rot * Vec3::Y * 0.47, rot, Vec3::new((len * len + dy * dy).sqrt(), 0.9, 0.98 * w));
            if let Some(t) = tint {
                q.tint = t;
            }
            out.push(q);
        }
        "wall" => {
            let pts = pts_of(p, "pts").ok_or("wall: pts: [[x, y, z], ..] along its foot (2 or more)")?;
            let (h, th) = (num("height", 8.0).clamp(0.5, 500.0), num("thickness", 2.2).clamp(0.3, 100.0));
            let side = if num("side", 1.0) < 0.0 { -1.0f32 } else { 1.0 };
            let k = mat.unwrap_or(Kind::Masonry);
            let mut q = piece(Shape::Path, k, Vec3::ZERO, Quat::IDENTITY, Vec3::new(th, h, 1.0));
            (q.found, q.joint) = (num("found", 6.0).clamp(0.0, 60.0), num("joint", 0.0).clamp(0.0, 60.0));
            q.pts = pts.clone();
            if let Some(t) = tint {
                q.tint = t;
            }
            let wt = q.tint;
            out.push(q);
            if flag("parapet", true) && th >= 1.2 {
                // the wall walk's parapet on the outer side (side: 1 = right of the way the points run), chest high
                let off = side * (0.5 * th - 0.22);
                let mut par = piece(Shape::Path, k, Vec3::ZERO, Quat::IDENTITY, Vec3::new(0.44, 1.0, 1.0));
                par.pts = along(&pts, 2.0).iter().map(|(c, t)| *c + Vec3::Y * h + Vec3::new(t.z, 0.0, -t.x) * off).collect();
                par.tint = wt;
                if par.pts.len() >= 2 {
                    out.push(par);
                    // merlons: every other 0.95 m along it
                    for (i, (c, t)) in along(&pts, 0.95).iter().enumerate() {
                        if i % 2 == 0 && out.len() < 3000 {
                            let mut m = piece(Shape::Block, k, *c + Vec3::Y * (h + 1.35) + Vec3::new(t.z, 0.0, -t.x) * off, yaw_of(*t), Vec3::new(0.95, 0.7, 0.44));
                            m.tint = wt;
                            out.push(m);
                        }
                    }
                }
            }
        }
        "tower" => {
            let (d, h) = (num("diameter", 7.0).clamp(1.5, 300.0), num("height", 14.0).clamp(2.0, 500.0));
            let k = mat.unwrap_or(Kind::Masonry);
            let wt = tint.unwrap_or(k.defaults().2);
            let wall = num("wall", (0.16 * d).clamp(0.6, 6.0));
            let mk = |shape: Shape, c: Vec3, size: Vec3| {
                let mut q = piece(shape, k, o + r * c, r, size);
                q.tint = wt;
                q
            };
            // the shaft stands 1.5 m into the ground; a corbel course widens its top into the walk
            out.push(mk(Shape::Drum, Vec3::new(0.0, 0.5 * h - 0.75, 0.0), Vec3::new(d, h + 1.5, d)));
            out.push(mk(Shape::Drum, Vec3::new(0.0, h - 0.3, 0.0), Vec3::new(d + 0.5, 0.6, d + 0.5)));
            let hollow = flag("hollow", true) && d - 2.0 * wall >= 1.6;
            if hollow {
                let mut q = mk(Shape::Drum, Vec3::new(0.0, 0.5 * (h - 0.8), 0.0), Vec3::new(d - 2.0 * wall, h - 0.8, d - 2.0 * wall));
                (q.cut, q.blend, q.round) = (true, 0.0, 0.05);
                out.push(q);
            }
            // battlements: a parapet round the walk (one path through a ring of points) and merlons on it
            let ring = 0.5 * (d + 0.5) - 0.22;
            let at = |ang: f32, y: f32| Vec3::new(ring * ang.sin(), y, ring * ang.cos());
            let mut par = piece(Shape::Path, k, o, r, Vec3::new(0.44, 1.0, 1.0));
            par.pts = (0..=16).map(|i| at(i as f32 / 16.0 * std::f32::consts::TAU, h)).collect();
            par.tint = wt;
            out.push(par);
            let n = ((std::f32::consts::TAU * ring / 1.9).round().max(4.0) as usize).min(400);
            for i in 0..n {
                let ang = i as f32 / n as f32 * std::f32::consts::TAU;
                let mut q = mk(Shape::Block, at(ang, h + 1.35), Vec3::new(0.95, 0.7, 0.44));
                q.rot = r * Quat::from_rotation_y(ang);
                out.push(q);
            }
            if flag("roof", true) && d >= 5.0 {
                // a cap: a short turret inside the walk under a cone
                let (td, rh) = (d - 2.6, 0.62 * d);
                out.push(mk(Shape::Drum, Vec3::new(0.0, h + 1.3, 0.0), Vec3::new(td, 2.6, td)));
                let mut c = piece(Shape::Cone, Kind::Timber, o + Vec3::Y * (h + 2.6 + 0.5 * rh), r, Vec3::new(td + 1.0, rh, td + 1.0));
                (c.a, c.tint) = (0.03, [0.42, 0.24, 0.2]);
                out.push(c);
            }
            if hollow && flag("door", true) {
                // a door through the shaft's wall on its own +z side
                let dv = serde_json::json!({"kind": "door", "pos": (o + r * Vec3::new(0.0, 0.0, 0.5 * (d - wall))).to_array(), "yaw": num("yaw", 0.0), "depth": wall, "arch": true, "width": 1.3, "height": 2.4, "tint": wt});
                out.extend(build("door", &dv, laid)?);
            }
        }
        _ => return Err(KINDS.into()),
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kit(s: &str, laid: &[Piece]) -> Vec<Piece> {
        make(&serde_json::from_str(s).unwrap(), laid).unwrap().unwrap()
    }
    /// Two types of masonry: every built kind comes standard or megalithic; rock kinds have one type.
    #[test]
    fn every_built_kind_has_a_standard_and_a_megalithic_type() {
        let tall = |ps: &[Piece]| ps.iter().map(|q| q.size.y).fold(0.0f32, f32::max);
        let both = |s: &str| {
            let v: Value = serde_json::from_str(s).unwrap();
            let mut out = Vec::new();
            for t in ["standard", "megalithic"] {
                let mut q = v.clone();
                q["type"] = json!(t);
                let (q, m) = typed(&q).unwrap();
                assert_eq!(m, Some(t == "megalithic"), "{s}");
                let mut ps = match make(&q, &[]) {
                    Some(r) => r.unwrap(),
                    None => mega::make(&q).unwrap(),
                };
                if t == "megalithic" {
                    cyclopean(&mut ps, &q);
                }
                out.push(ps);
            }
            (out.remove(0), out.remove(0))
        };
        for s in [
            r#"{"kind": "wall", "pts": [[0, 0, 0], [40, 0, 0]]}"#,
            r#"{"kind": "tower"}"#,
            r#"{"kind": "gate"}"#,
            r#"{"kind": "colonnade"}"#,
            r#"{"kind": "dome"}"#,
            r#"{"kind": "vault"}"#,
            r#"{"kind": "buttress"}"#,
            r#"{"kind": "plinth"}"#,
            r#"{"kind": "ziggurat"}"#,
            r#"{"kind": "bridge", "from": [0, 20, 0], "to": [60, 20, 0]}"#,
        ] {
            let (std, meg) = both(s);
            eprintln!("TYPES {s}: standard {} pieces, tallest {:.1} m; megalithic {} pieces, tallest {:.1} m", std.len(), tall(&std), meg.len(), tall(&meg));
            assert!(!std.is_empty() && !meg.is_empty(), "{s}");
            assert!(tall(&meg) >= 3.0 * tall(&std), "megalithic is the same piece at giant scale: {s}");
        }
        let (std, meg) = both(r#"{"kind": "wall", "pts": [[0, 0, 0], [40, 0, 0]]}"#);
        assert!(std[0].joint == 0.0 && meg[0].joint == 4.0, "a megalithic wall is cyclopean, a standard one smooth");
        let (std, meg) = both(r#"{"kind": "tower"}"#);
        assert!(std.iter().all(|q| q.joint == 0.0) && meg[0].joint == 4.0, "so is a megalithic tower");
        // rock has one type
        let cliff: Value = serde_json::from_str(r#"{"kind": "cliff", "type": "megalithic", "pts": [[0, 0, 0], [30, 0, 0]]}"#).unwrap();
        assert_eq!(typed(&cliff).unwrap().1, None);
        assert!(typed(&serde_json::from_str(r#"{"kind": "wall", "type": "huge"}"#).unwrap()).is_err());
    }

    /// A body with its feet at each point: the first one it cannot stand at.
    fn blocked(laid: &[Piece], way: &[Vec3]) -> Option<Vec3> {
        way.iter().copied().find(|c| capsule_hits(laid, *c, 0.3, 1.8))
    }

    /// A cave is a real passage through rock: a body walks its whole length and its chamber, the rock above stays.
    #[test]
    fn a_cave_is_walked_end_to_end() {
        let mut ps = vec![Piece { shape: Shape::Block, kind: Kind::Rock, pos: Vec3::new(0.0, 8.0, 0.0), size: Vec3::new(40.0, 20.0, 30.0), round: 1.0, blend: 0.5, ..Default::default() }];
        ps.extend(kit(r#"{"kind": "cave", "pts": [[-24, 2, 0], [-8, 2, 3], [8, 2.6, -2], [24, 2, 0]], "rooms": [[0, 2.3, 0, 5]]}"#, &[]));
        let laid = prepare(&ps);
        let way: Vec<Vec3> = along(&[Vec3::new(-24.0, 2.0, 0.0), Vec3::new(-8.0, 2.0, 3.0), Vec3::new(8.0, 2.6, -2.0), Vec3::new(24.0, 2.0, 0.0)], 0.25).iter().map(|(c, _)| *c + Vec3::Y * 0.35).collect();
        assert_eq!(blocked(&laid, &way), None, "the tunnel is open along its whole floor line");
        assert!(field(&laid, Vec3::new(0.0, 4.0, 3.0)).0 > 1.0, "the chamber is a room");
        assert!(field(&laid, Vec3::new(0.0, 15.0, 0.0)).0 < -1.0 && field(&laid, Vec3::new(-8.0, 2.0, 12.0)).0 < -1.0, "the rock round the cave stands");
        assert!(top(&laid, 0.0, 0.0, 4.0, 6.0).is_some_and(|y| (y - 2.3).abs() < 0.4), "the chamber has a floor to stand on");
    }

    /// A cliff is never the same twice, always the same for one seed, and stands as high as asked on its line.
    #[test]
    fn a_cliff_is_seeded_and_stands() {
        let s = |seed: u32| format!(r#"{{"kind": "cliff", "pts": [[0, 0, 0], [40, 0, 10], [90, 0, 0]], "height": 30, "seed": {seed}}}"#);
        let (a, a2, b) = (kit(&s(4), &[]), kit(&s(4), &[]), kit(&s(5), &[]));
        assert!(a == a2 && a != b, "one seed, one cliff; another seed, another cliff");
        assert!(a.len() > 40 && a.len() < 400, "{} pieces", a.len());
        let laid = prepare(&a);
        let crest: Vec<f32> = [(2.0, 0.5), (40.0, 10.0), (88.0, 0.4)].iter().map(|(x, z)| top(&laid, *x, *z, 70.0, 70.0).unwrap_or(-9.0)).collect();
        assert!(crest.iter().all(|y| *y > 27.0 && *y < 42.0), "it follows its line and height: {crest:?}");
        assert!(top(&laid, 45.0, 60.0, 70.0, 69.0).is_none(), "and nothing stands 50 m off its line");
        assert!(field(&laid, Vec3::new(40.0, 14.0, 10.0)).0 < -1.0, "solid rock inside");
        let laid = prepare(&kit(r#"{"kind": "cliff", "pts": [[0, 0, 0], [90, 0, 0]], "height": 30, "seed": 4}"#, &[]));
        // the face is not a plane: sampled along it at one height, how far it stands out varies by metres
        let face: Vec<f32> = (0..30)
            .filter_map(|i| {
                let x = 8.0 + i as f32 * 2.5;
                (0..200).map(|k| 30.0 - k as f32 * 0.15).find(|z| field(&laid, Vec3::new(x, 12.0, *z)).0 < 0.0)
            })
            .collect();
        let (mn, mx) = face.iter().fold((f32::MAX, f32::MIN), |m, v| (m.0.min(*v), m.1.max(*v)));
        eprintln!("mason kit cliff: {} pieces, the face at 12 m up stands between z {mn:.1} and {mx:.1}", a.len());
        assert!(face.len() > 20 && mx - mn > 1.5, "ledges and ribs break a straight face: {mn} .. {mx}");
    }

    /// Steps are climbed tread by tread; a wall has a door a body walks through and a walk on top; a tower is
    /// hollow with a door; boulders and a trail sit on the ground they are given.
    #[test]
    fn steps_wall_tower_boulders_trail() {
        let ground = Piece { shape: Shape::Block, kind: Kind::Earth, pos: Vec3::new(0.0, -2.0, 0.0), size: Vec3::new(200.0, 4.0, 200.0), round: 0.0, blend: 0.0, ..Default::default() };
        let gl = prepare(std::slice::from_ref(&ground));
        // steps: 4 m up over 9 m
        let st = kit(r#"{"kind": "steps", "from": [10, 0, 20], "to": [19, 4, 20], "width": 2}"#, &gl);
        let n = st.len() - 1;
        let laid = prepare(&[vec![ground.clone()], st].concat());
        // the surface under a walker rises one riser at a time from the foot to the head, and a body lifted over
        // the nosings is free all the way
        let ys: Vec<f32> = (0..=94).map(|i| top(&laid, 9.5 + i as f32 * 0.1, 20.0, 8.0, 10.0).unwrap_or(-9.0)).collect();
        assert!(ys[0].abs() < 0.02 && (ys[94] - 4.0).abs() < 0.02, "from the ground to the head (x 18.9; the flight ends at 19): {} .. {}", ys[0], ys[94]);
        assert!(ys.windows(2).all(|w| w[1] - w[0] > -0.01 && w[1] - w[0] < 0.2), "one riser at a time, never down");
        let way: Vec<Vec3> = (0..=94).map(|i| Vec3::new(9.5 + i as f32 * 0.1, ys[i] + 0.35, 20.0)).collect();
        assert_eq!(blocked(&laid, &way), None, "a body climbs the {n} steps");
        assert!((4.0 / n as f32 - 0.18).abs() < 0.02, "a human rise: {n} steps");
        // a wall along x with a door through it and a tower at its end
        let mut ps = vec![ground.clone()];
        ps.extend(kit(r#"{"kind": "wall", "pts": [[-30, 0, 0], [0, 0, 0], [30, 0, 0]], "height": 8, "thickness": 2.2, "found": 0}"#, &gl));
        let wall_n = ps.len();
        ps.extend(kit(r#"{"kind": "door", "pos": [10, 0, 0], "depth": 2.2, "arch": true}"#, &gl));
        ps.extend(kit(r#"{"kind": "tower", "pos": [36, 0, 0], "yaw": 180, "diameter": 8, "height": 14}"#, &gl));
        let laid = prepare(&ps);
        let through: Vec<Vec3> = (0..=120).map(|i| Vec3::new(10.0, 0.01, -3.0 + i as f32 * 0.05)).collect();
        assert_eq!(blocked(&laid, &through), None, "the door is walked through the wall");
        assert!(capsule_hits(&laid, Vec3::new(-10.0, 0.01, -1.3), 0.3, 1.8), "beside the door the wall stops a body");
        assert!(top(&laid, -10.0, -0.2, 12.0, 6.0).is_some_and(|y| (y - 8.0).abs() < 0.05), "the wall walk is at the wall's height");
        assert!(top(&laid, -10.0, -0.88, 12.0, 6.0).is_some_and(|y| y > 8.9), "the parapet stands on the outer side (right of the way the points run)");
        assert!(wall_n > 20, "merlons along the parapet: {wall_n} pieces");
        assert!(field(&laid, Vec3::new(36.0, 3.0, 0.0)).0 > 1.0, "the tower is hollow");
        let into: Vec<Vec3> = (0..=100).map(|i| Vec3::new(36.0, 0.01, -6.0 + i as f32 * 0.05)).collect();
        assert_eq!(blocked(&laid, &into), None, "the tower's door is walked in from outside (yaw 180: it faces -z)");
        assert!(top(&laid, 36.0, 3.5, 20.0, 8.0).is_some_and(|y| (y - 14.0).abs() < 0.3), "the tower's walk is at its height");
        // boulders and a trail take the ground's height (here a 3 m step up at x > 50)
        let bank = Piece { shape: Shape::Block, kind: Kind::Earth, pos: Vec3::new(75.0, 1.5, 0.0), size: Vec3::new(50.0, 3.0, 200.0), round: 0.0, blend: 0.0, ..Default::default() };
        let gl2 = prepare(&[ground.clone(), bank]);
        let bs = kit(r#"{"kind": "boulders", "pos": [70, 0, 30], "count": 9, "size": 2, "seed": 3}"#, &gl2);
        assert!(bs.len() == 9 && bs.iter().all(|q| q.pos.y > 2.6 && q.pos.y < 4.6), "the stones lie in the bank's top (y 3), not at y 0");
        let tr = kit(r#"{"kind": "trail", "pts": [[30, 0, -40], [60, 0, -40], [80, 0, -44]]}"#, &gl2);
        assert!((tr[0].pts[0].y + 0.18).abs() < 0.02 && (tr[0].pts[2].y - 3.0 + 0.18).abs() < 0.02, "the trail's points are set on the ground: {:?}", tr[0].pts);
        assert!(make(&serde_json::from_str(r#"{"kind": "bridge"}"#).unwrap(), &[]).is_none(), "a megalithic kind is left to mega.rs");
    }
}
