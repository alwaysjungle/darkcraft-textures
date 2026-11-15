//! Shell kinds (user 11-13: "i want to lay down basic structure first then apply dressings ... shells for any type
//! of architecture from soft uses"). A shell is bare structure: it changes where a body can stand, walk or is
//! stopped, and it fuses with whatever it touches (corners, T and X junctions, roof-to-wall joins are never kinds:
//! overlapping pieces join by themselves). Ornament comes later as dressings (dress.rs).
//! Every kind comes standard or megalithic ("type"): megalithic = the same piece with its sizes times six and
//! cyclopean joints. Stair rises stay human in both. RPC mason.make {kind, ..}; sizes are metres, `pos` is the
//! middle of the base (or `from` .. `to` for things that run between two points), `yaw` turns it (degrees).
//! Lifts, ladders and drawbridges are geometry only: the engine has no climbing or moving parts yet.
use super::kit::{along, piece, pts_of, yaw_of};
use super::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

pub(super) const LIST: [&str; 66] = [
    "floor", "plaza", "platform", "room", "hall", "keep", "rotunda", "apse", "nave", "cloister", "courtyard", "cells", "crypt", "undercroft", "well", "pit",
    "corridor", "gallery", "sewer", "canal", "gatehouse", "bastion", "turret", "tower", "bell_tower", "pillar", "pier", "flying_buttress", "lintel", "arch",
    "arcade", "viaduct", "aqueduct", "trilithon", "monolith", "obelisk", "stone_circle", "pyramid", "tomb", "altar", "basin", "headstone", "portico",
    "temple", "arena", "plank_bridge", "scaffold", "stilt_platform", "palisade", "shack", "torii", "root", "ledge", "natural_arch", "cave_pillar",
    "causeway", "quay", "drawbridge", "roof", "pagoda", "stair", "grand_stair", "switchback", "spiral", "ramp", "ladder",
];
pub(super) const MORE: [&str; 4] = ["l_stair", "wrap_stair", "lift", "sketch"];

pub(super) fn kinds() -> String {
    format!("shell kind: {} | {}", LIST.join(" | "), MORE.join(" | "))
}

struct B {
    o: Vec3,
    r: Quat,
    k: Kind,
    tint: Option<[f32; 3]>,
    out: Vec<Piece>,
}

impl B {
    fn put(&mut self, shape: Shape, c: Vec3, size: Vec3) -> &mut Piece {
        let mut q = piece(shape, self.k, self.o + self.r * c, self.r, size.max(Vec3::splat(0.05)));
        if let Some(t) = self.tint {
            q.tint = t;
        }
        self.out.push(q);
        self.out.last_mut().unwrap()
    }
    fn block(&mut self, c: Vec3, size: Vec3) -> &mut Piece {
        self.put(Shape::Block, c, size)
    }
    fn cut(&mut self, shape: Shape, c: Vec3, size: Vec3) -> &mut Piece {
        let q = self.put(shape, c, size);
        (q.cut, q.blend, q.round) = (true, 0.0, 0.0);
        q
    }
    /// A piece turned by `t` in the builder's own frame.
    fn turned(&mut self, shape: Shape, c: Vec3, size: Vec3, t: Quat) -> &mut Piece {
        let r = self.r;
        let q = self.put(shape, c, size);
        q.rot = r * t;
        q
    }
    fn wedge(&mut self, c: Vec3, size: Vec3, a: f32) -> &mut Piece {
        let q = self.put(Shape::Wedge, c, size);
        q.a = a;
        q
    }
    fn pyr(&mut self, c: Vec3, size: Vec3, a: f32, b: f32) -> &mut Piece {
        let q = self.put(Shape::Pyramid, c, size);
        (q.a, q.b) = (a, b);
        q
    }
    /// A wall or walkway swept along points given in the builder's own frame: `w` wide, `h` above the points.
    fn path(&mut self, pts: &[Vec3], w: f32, h: f32) -> Option<&mut Piece> {
        if pts.len() < 2 {
            return None;
        }
        let (o, r) = (self.o, self.r);
        let mut q = piece(Shape::Path, self.k, Vec3::ZERO, Quat::IDENTITY, Vec3::new(w.max(0.05), h.max(0.05), 1.0));
        q.pts = pts.iter().map(|p| o + r * *p).collect();
        if let Some(t) = self.tint {
            q.tint = t;
        }
        self.out.push(q);
        self.out.last_mut()
    }
    /// The four walls of a box `w` by `d`, `h` high, `t` thick, standing on y = `y0`.
    fn walls(&mut self, w: f32, h: f32, d: f32, t: f32, y0: f32) {
        for sx in [-1.0f32, 1.0] {
            self.block(Vec3::new(sx * 0.5 * (w - t), y0 + 0.5 * h, 0.0), Vec3::new(t, h, d));
            self.block(Vec3::new(0.0, y0 + 0.5 * h, sx * 0.5 * (d - t)), Vec3::new(w, h, t));
        }
    }
    /// A room: floor slab under y = 0, four walls, `storeys` - 1 floors between, a ceiling if asked.
    fn room(&mut self, w: f32, h: f32, d: f32, t: f32, storeys: usize, ceiling: bool, ft: f32) {
        self.block(Vec3::new(0.0, -0.5 * ft, 0.0), Vec3::new(w, ft, d));
        self.walls(w, h, d, t, 0.0);
        for i in 1..storeys.max(1) {
            self.block(Vec3::new(0.0, i as f32 * h / storeys as f32 - 0.5 * ft, 0.0), Vec3::new(w - t, ft, d - t));
        }
        if ceiling {
            self.block(Vec3::new(0.0, h - 0.5 * ft, 0.0), Vec3::new(w - t, ft, d - t));
        }
    }
    /// A row of arches along the builder's x (or along z when `turn`), centred on `c`: `n` bays over `len`.
    fn arcade(&mut self, c: Vec3, len: f32, h: f32, depth: f32, n: usize, prof: f32, turn: bool) {
        let n = n.clamp(1, 200);
        let bay = len / n as f32;
        for i in 0..n {
            let u = -0.5 * len + (i as f32 + 0.5) * bay;
            let (at, t) = if turn { (c + Vec3::Z * u, Quat::from_rotation_y(FRAC_PI_2)) } else { (c + Vec3::X * u, Quat::IDENTITY) };
            let q = self.turned(Shape::Arch, at, Vec3::new(bay + 0.02, h, depth), t);
            // the arch head stops short of the top, so there is wall (spandrel) over every crown
            let cover = (0.14 * h).max(0.5);
            (q.a, q.b) = (prof + 0.74, ((h - cover - super::head_rise(0.74 * bay, prof as i32)) / h).clamp(0.1, 0.8));
        }
    }
    /// A pillar on y = `y0` at (x, z): base, shaft, cap. `plan`: 0 round, 4 square, 8 octagonal, 1 clustered.
    fn pillar(&mut self, x: f32, z: f32, y0: f32, w: f32, h: f32, plan: u32) {
        let (bh, ch) = ((0.35 * w).min(0.2 * h), (0.3 * w).min(0.15 * h));
        self.block(Vec3::new(x, y0 + 0.5 * bh, z), Vec3::new(1.4 * w, bh, 1.4 * w));
        let (c, sz) = (Vec3::new(x, y0 + 0.5 * h, z), Vec3::new(w, h, w));
        match plan {
            4 => {
                self.block(c, sz);
            }
            8 => self.put(Shape::Prism, c, sz).a = 8.0,
            1 => {
                // a gothic bundle: a core and four shafts
                self.put(Shape::Drum, c, Vec3::new(0.7 * w, h, 0.7 * w));
                for k in 0..4 {
                    let a = k as f32 * FRAC_PI_2;
                    self.put(Shape::Drum, c + Vec3::new(a.cos(), 0.0, a.sin()) * 0.36 * w, Vec3::new(0.36 * w, h, 0.36 * w));
                }
            }
            _ => {
                self.put(Shape::Drum, c, sz);
            }
        }
        self.block(Vec3::new(x, y0 + h - 0.5 * ch, z), Vec3::new(1.35 * w, ch, 1.35 * w));
    }
    /// An open flight of thin steps from `a` up to `z` (builder frame), `w` wide.
    fn flight(&mut self, a: Vec3, z: Vec3, w: f32, rise: f32) {
        let flat = Vec3::new(z.x - a.x, 0.0, z.z - a.z);
        let (len, dy) = (flat.length().max(0.3), (z.y - a.y).max(0.1));
        let n = ((dy / rise).round().max(1.0) as usize).min(1200);
        let (run, r) = (len / n as f32, dy / n as f32);
        let dir = if flat.length() < 1e-4 { Vec3::X } else { flat.normalize() };
        let (t, th) = (yaw_of(dir), r + 0.16);
        for i in 0..n {
            let c = a + dir * ((i as f32 + 0.5) * run) + Vec3::Y * ((i + 1) as f32 * r - 0.5 * th);
            self.turned(Shape::Block, c, Vec3::new(run + 0.12, th, w), t);
        }
    }
    /// A solid flight (each step stands on the ground under it) from `a` up to `z`.
    fn solid_flight(&mut self, a: Vec3, z: Vec3, w: f32, rise: f32) {
        let flat = Vec3::new(z.x - a.x, 0.0, z.z - a.z);
        let (len, dy) = (flat.length().max(0.3), (z.y - a.y).max(0.1));
        let n = ((dy / rise).round().max(1.0) as usize).min(1200);
        let (run, r) = (len / n as f32, dy / n as f32);
        let dir = if flat.length() < 1e-4 { Vec3::X } else { flat.normalize() };
        let t = yaw_of(dir);
        for i in 0..n {
            let top = (i + 1) as f32 * r;
            self.turned(Shape::Block, a + dir * ((i as f32 + 0.5) * run) + Vec3::Y * 0.5 * top, Vec3::new(run + 0.02, top, w), t);
        }
    }
}

/// Points on a flat arc round `c`: radius `rad`, from `a0` to `a1` degrees.
fn arc(c: Vec3, rad: f32, a0: f32, a1: f32) -> Vec<Vec3> {
    let n = (((a1 - a0).abs() / 12.0).ceil() as usize).clamp(2, 120);
    (0..=n).map(|i| (a0 + (a1 - a0) * i as f32 / n as f32).to_radians()).map(|a| c + Vec3::new(a.cos(), 0.0, a.sin()) * rad).collect()
}

/// {"arc": {"centre": [x, y, z], "radius": r, "from": deg, "to": deg}} in place of "pts" on any kind that runs
/// along points (wall, cliff, corridor, floor, causeway ..): the call with the arc's points filled in.
pub(super) fn with_arc(p: &Value) -> Value {
    let Some(a) = p.get("arc").filter(|_| p.get("pts").is_none()) else { return p.clone() };
    let c = f3(a.get("centre").or(a.get("center"))).map(Vec3::from_array).unwrap_or(Vec3::ZERO);
    let n = |k: &str, d: f32| a.get(k).and_then(|v| v.as_f64()).map(|v| v as f32).unwrap_or(d);
    let pts = arc(c, n("radius", 10.0).clamp(0.5, 600.0), n("from", 0.0), n("to", 180.0));
    let mut q = p.clone();
    q["pts"] = json!(pts.iter().map(|v| v.to_array()).collect::<Vec<_>>());
    q
}

/// Points `off` to the right of the smooth curve through `w` (builder frame), lifted by `up`.
fn offset(w: &[Vec3], off: f32, up: f32) -> Vec<Vec3> {
    let len: f32 = w.windows(2).map(|s| (s[1] - s[0]).length()).sum();
    along(w, (len / 80.0).max(1.0)).iter().map(|(c, t)| *c + Vec3::new(t.z, 0.0, -t.x) * off + Vec3::Y * up).collect()
}

/// The pieces of one shell kind, or None when `kind` is not one of this file's.
pub(super) fn make(p: &Value) -> Option<Result<Vec<Piece>, String>> {
    let kind = p.get("kind").and_then(|v| v.as_str())?;
    let ours = LIST.contains(&kind) || MORE.contains(&kind);
    // a round tower is the level kit's; a square or octagonal one is built here
    if !ours || (kind == "tower" && !matches!(p.get("plan").and_then(|v| v.as_str()), Some("square" | "octagonal"))) {
        return None;
    }
    Some(build(kind, p))
}

fn build(kind: &str, p: &Value) -> Result<Vec<Piece>, String> {
    let mega = p.get("type").and_then(|v| v.as_str()) == Some("megalithic");
    let s = if mega { 6.0f32 } else { 1.0 };
    let raw = |k: &str| p.get(k).and_then(|v| v.as_f64()).map(|v| v as f32);
    // a length: the caller's metres, or the standard size times the type's scale
    let len = |k: &str, d: f32| raw(k).unwrap_or(d * s).clamp(0.05, 600.0);
    let num = |k: &str, d: f32| raw(k).unwrap_or(d);
    let cnt = |k: &str, d: usize| raw(k).map(|v| v.max(1.0) as usize).unwrap_or(d);
    let flag = |k: &str, d: bool| p.get(k).and_then(|v| v.as_bool()).unwrap_or(d);
    let text = |k: &str, d: &'static str| p.get(k).and_then(|v| v.as_str()).map(|t| t.to_string()).unwrap_or(d.to_string());
    let vec = |k: &str| f3(p.get(k)).map(Vec3::from_array);
    // "size": [across, along] (or [x, y, z]: across, up, along)
    let plan2 = |dx: f32, dz: f32| match p.get("size").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_f64()).map(|x| x as f32).collect::<Vec<_>>()) {
        Some(a) if a.len() == 2 => (a[0], a[1]),
        Some(a) if a.len() == 3 => (a[0], a[2]),
        _ => (dx * s, dz * s),
    };
    let rise = num("rise", 0.18).clamp(0.08, 3.0);
    let mat = match p.get("mat").and_then(|v| v.as_str()) {
        Some("rock") => Some(Kind::Rock),
        Some("earth") => Some(Kind::Earth),
        Some("timber") => Some(Kind::Timber),
        Some("masonry") => Some(Kind::Masonry),
        _ => None,
    };
    let natural = matches!(kind, "monolith" | "stone_circle" | "ledge" | "natural_arch" | "cave_pillar" | "trilithon");
    let timber = matches!(kind, "plank_bridge" | "scaffold" | "stilt_platform" | "palisade" | "shack" | "torii" | "ladder" | "root" | "drawbridge");
    let k = mat.unwrap_or(if natural { Kind::Rock } else if timber { Kind::Timber } else { Kind::Masonry });
    let mut b = B { o: vec("pos").unwrap_or(Vec3::ZERO), r: Quat::from_rotation_y(num("yaw", 0.0).to_radians()), k, tint: f3(p.get("tint")), out: Vec::new() };
    // kinds that run between two points stand at `from` and look along the way to `to`
    let span = |b: &mut B| -> Result<(f32, f32), String> {
        let a = vec("from").ok_or(format!("{kind}: from: [x, y, z] and to: [x, y, z]"))?;
        let z = vec("to").ok_or(format!("{kind}: to: [x, y, z]"))?;
        let flat = Vec3::new(z.x - a.x, 0.0, z.z - a.z);
        b.o = a;
        b.r = yaw_of(if flat.length() < 1e-4 { Vec3::X } else { flat.normalize() });
        Ok((flat.length().clamp(0.3, 600.0), z.y - a.y))
    };
    let pts = pts_of(p, "pts");
    let need_pts = || pts.clone().ok_or(format!("{kind}: pts: [[x, y, z], ..] (2 or more), or arc: {{centre, radius, from, to}}"));
    let ft = len("floor", 0.4);
    let wall = len("wall", 0.6);
    let prof = match text("arch", "round").as_str() {
        "pointed" => 1.0,
        "flat" => 2.0,
        "segmental" => 3.0,
        _ => 0.0,
    };
    let v = Vec3::new;
    match kind {
        // ---------------- floors and ground
        "floor" | "plaza" => {
            let t = len("thickness", 0.4);
            if let Some(o) = p.get("outline").and_then(|x| x.as_array()) {
                // any outline: [[x, z], ..] (or [x, y, z]) round the floor, in the piece's own frame
                let c: Vec<Vec3> = o.iter().filter_map(|q| q.as_array()).filter_map(|a| {
                    let n: Vec<f32> = a.iter().filter_map(|x| x.as_f64()).map(|x| x as f32).collect();
                    match n.len() {
                        2 => Some(v(n[0], 0.0, n[1])),
                        3 => Some(v(n[0], 0.0, n[2])),
                        _ => None,
                    }
                }).collect();
                if c.len() < 3 || c.len() != o.len() {
                    return Err("floor: outline: [[x, z], ..] three or more corners".into());
                }
                let (lo, hi) = c.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(l, h), q| (l.min(*q), h.max(*q)));
                let mid = (lo + hi) * 0.5;
                let q = b.put(Shape::Slab, v(mid.x, -0.5 * t, mid.z), v(hi.x - lo.x, t, hi.z - lo.z));
                q.pts = c.iter().map(|q| *q - mid).collect();
            } else if let Some(w) = &pts {
                let low: Vec<Vec3> = w.iter().map(|q| *q - Vec3::Y * t).collect();
                (b.o, b.r) = (Vec3::ZERO, Quat::IDENTITY);
                b.path(&low, len("width", 3.0), t);
            } else {
                let (w, d) = if kind == "plaza" { plan2(24.0, 24.0) } else { plan2(6.0, 6.0) };
                b.block(v(0.0, -0.5 * t, 0.0), v(w, t, d));
            }
            // a hole for a ladder, a lift or a drop: [x, z, w, d]
            if let Some(h) = p.get("hole").and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|x| x.as_f64()).map(|x| x as f32).collect::<Vec<_>>()).filter(|a| a.len() == 4) {
                b.cut(Shape::Block, v(h[0], -0.5 * t, h[1]), v(h[2], t + 1.0, h[3]));
            }
        }
        "platform" => {
            let (w, d) = plan2(6.0, 6.0);
            let (h, n) = (len("height", 0.9), cnt("tiers", 3).min(40));
            for i in 0..n {
                let f = 1.0 - 0.12 * i as f32;
                b.block(v(0.0, (i as f32 + 0.5) * h / n as f32, 0.0), v(w * f, h / n as f32 + 0.02, d * f));
            }
        }
        // ---------------- rooms and enclosures
        "room" => {
            let (w, d) = plan2(8.0, 6.0);
            b.room(w, len("height", 4.0), d, wall, cnt("storeys", 1), flag("ceiling", false), ft);
        }
        "hall" => {
            let (w, d) = plan2(10.0, 22.0);
            let h = len("height", 7.0);
            b.room(w, h, d, wall, 1, false, ft);
            let rise = 0.5 * w * num("pitch", 42.0).clamp(5.0, 75.0).to_radians().tan();
            b.wedge(v(0.0, h + 0.5 * rise, 0.0), v(w + 0.6 * s, rise, d + 0.6 * s), 0.0);
        }
        "keep" => {
            let (w, d) = plan2(14.0, 14.0);
            b.room(w, len("height", 18.0), d, len("wall", 2.0), cnt("storeys", 3), true, ft);
        }
        "cells" => {
            let (n, cw, d, h) = (cnt("count", 4).min(60), len("cell", 2.6), len("depth", 3.2), len("height", 3.0));
            let w = n as f32 * cw + wall;
            b.room(w, h, d, wall, 1, true, ft);
            for i in 1..n {
                b.block(v(-0.5 * w + 0.5 * wall + i as f32 * cw, 0.5 * h, 0.0), v(wall, h, d));
            }
        }
        "crypt" | "undercroft" => {
            let (w, d) = plan2(12.0, 12.0);
            let (h, bay) = (len("height", 4.0), len("bay", 4.0));
            b.room(w, h, d, wall, 1, true, ft);
            let (nx, nz) = (((w / bay).round() as i32 - 1).clamp(0, 30), ((d / bay).round() as i32 - 1).clamp(0, 30));
            for i in 0..nx {
                for j in 0..nz {
                    b.pillar(-0.5 * w + (i + 1) as f32 * w / (nx + 1) as f32, -0.5 * d + (j + 1) as f32 * d / (nz + 1) as f32, 0.0, len("pillar", 0.7), h - ft, 4);
                }
            }
        }
        "rotunda" => {
            let (dia, h) = (len("diameter", 10.0), len("height", 6.0));
            b.put(Shape::Drum, v(0.0, 0.5 * h - 0.5 * ft, 0.0), v(dia, h + ft, dia));
            let top = if flag("ceiling", false) { h - ft } else { h + 1.0 };
            b.cut(Shape::Drum, v(0.0, 0.5 * top, 0.0), v(dia - 2.0 * wall, top, dia - 2.0 * wall));
        }
        "apse" => {
            let (rad, h) = (len("radius", 4.0), len("height", 6.0));
            b.path(&arc(Vec3::ZERO, rad - 0.5 * wall, -90.0, 90.0), wall, h);
            b.put(Shape::Drum, v(0.0, -0.5 * ft, 0.0), v(2.0 * rad, ft, 2.0 * rad));
        }
        "nave" => {
            let (w, aisle, l) = (len("width", 9.0), len("aisle", 4.0), len("length", 30.0));
            let (h, ah, pier) = (len("height", 13.0), len("aisle_height", 6.0), len("pier", 0.9));
            let total = w + 2.0 * aisle;
            b.block(v(0.0, -0.5 * ft, 0.0), v(total, ft, l));
            let n = ((l / len("bay", 5.0)).round() as usize).max(1);
            for sx in [-1.0f32, 1.0] {
                // outer aisle wall, the arcade, the clerestory wall over it, the aisle's lean-to roof
                b.block(v(sx * 0.5 * (total - wall), 0.5 * ah, 0.0), v(wall, ah, l));
                b.arcade(v(sx * 0.5 * w, 0.5 * ah, 0.0), l, ah, pier, n, prof, true);
                b.block(v(sx * 0.5 * w, 0.5 * (ah + h), 0.0), v(pier, h - ah, l));
                let ar = (aisle + 0.5 * wall) * 0.42;
                b.wedge(v(sx * (0.5 * w + 0.5 * aisle), ah + 0.5 * ar, 0.0), v(aisle + wall, ar, l), -sx);
                // both end walls of the aisle
                for sz in [-1.0f32, 1.0] {
                    b.block(v(sx * 0.5 * (w + aisle), 0.5 * ah, sz * 0.5 * (l - wall)), v(aisle, ah, wall));
                }
            }
            for sz in [-1.0f32, 1.0] {
                b.block(v(0.0, 0.5 * h, sz * 0.5 * (l - wall)), v(w + pier, h, wall));
            }
            let rise = 0.5 * w * num("pitch", 50.0).clamp(5.0, 75.0).to_radians().tan();
            b.wedge(v(0.0, h + 0.5 * rise, 0.0), v(w + pier + 0.6 * s, rise, l + 0.4 * s), 0.0);
            // a transept crossing the nave at this distance from its west end
            if let Some(tz) = raw("transept") {
                let (tl, z) = (total + 2.0 * len("transept_arm", 6.0), -0.5 * l + tz);
                b.block(v(0.0, 0.5 * h, z), v(tl, h, w));
                let q = b.cut(Shape::Block, v(0.0, 0.5 * (h - wall), z), v(tl - 2.0 * wall, h - wall, w - 2.0 * wall));
                q.round = 0.0;
                b.cut(Shape::Block, v(0.0, 0.5 * (h - wall), 0.0), v(w - pier, h - wall, l - 2.0 * wall));
                b.turned(Shape::Wedge, v(0.0, h + 0.5 * rise, z), v(w + 0.6 * s, rise, tl + 0.4 * s), Quat::from_rotation_y(FRAC_PI_2)).a = 0.0;
            }
        }
        "cloister" => {
            let (sz, walk, h) = (len("size", 22.0), len("walk", 3.0), len("height", 4.2));
            b.block(v(0.0, -0.5 * ft, 0.0), v(sz, ft, sz));
            b.walls(sz, h, sz, wall, 0.0);
            let inner = sz - 2.0 * walk;
            let n = ((inner / len("bay", 3.0)).round() as usize).max(1);
            for sgn in [-1.0f32, 1.0] {
                b.arcade(v(0.0, 0.5 * h, sgn * 0.5 * inner), inner, h, wall, n, prof, false);
                b.arcade(v(sgn * 0.5 * inner, 0.5 * h, 0.0), inner, h, wall, n, prof, true);
                // the walk's roof
                b.block(v(0.0, h + 0.5 * ft, sgn * 0.5 * (sz - walk)), v(sz, ft, walk + wall));
                b.block(v(sgn * 0.5 * (sz - walk), h + 0.5 * ft, 0.0), v(walk + wall, ft, sz));
            }
        }
        "courtyard" => {
            let (w, d) = plan2(20.0, 20.0);
            b.block(v(0.0, -0.5 * ft, 0.0), v(w, ft, d));
            b.walls(w, len("height", 5.0), d, len("wall", 1.2), 0.0);
        }
        "well" | "pit" => {
            let (w, depth, rim) = (len("width", 3.0), len("depth", 12.0), len("rim", 1.0));
            let (c, sz) = (v(0.0, 0.5 * (rim - depth), 0.0), v(w + 2.0 * wall, depth + rim, w + 2.0 * wall));
            let (ci, si) = (v(0.0, 0.5 * (rim - depth) + 0.5 * ft + 0.5, 0.0), v(w, depth + rim - ft + 1.0, w));
            if kind == "well" {
                b.put(Shape::Drum, c, sz);
                b.cut(Shape::Drum, ci, si);
            } else {
                b.block(c, sz);
                b.cut(Shape::Block, ci, si);
            }
        }
        "corridor" | "gallery" | "sewer" | "canal" => {
            let w0 = need_pts()?;
            let (w, h) = (len("width", if kind == "canal" { 5.0 } else { 3.0 }), len("height", if kind == "canal" { 2.5 } else { 3.5 }));
            (b.o, b.r) = (Vec3::ZERO, Quat::IDENTITY);
            // a canal is sunk: its bed lies `height` under the points; the others stand on them
            let base = if kind == "canal" { -h } else { 0.0 };
            b.path(&offset(&w0, 0.0, base - ft), w + 2.0 * wall, ft);
            b.path(&offset(&w0, 0.5 * (w + wall), base), wall, h);
            if kind == "gallery" {
                // open on its left: pillars every bay
                let bay = len("bay", 3.0);
                let lenw: f32 = w0.windows(2).map(|q| (q[1] - q[0]).length()).sum();
                let n = ((lenw / bay).round() as usize).clamp(1, 300);
                for (c, t) in along(&w0, lenw / n as f32) {
                    let at = c - Vec3::new(t.z, 0.0, -t.x) * 0.5 * (w + wall);
                    b.pillar(at.x, at.z, at.y, wall, h, 4);
                }
            } else {
                b.path(&offset(&w0, -0.5 * (w + wall), base), wall, h);
            }
            if kind != "canal" && flag("ceiling", true) {
                b.path(&offset(&w0, 0.0, h), w + 2.0 * wall, ft);
            }
            if kind == "sewer" {
                // the channel down its middle
                if let Some(q) = b.path(&offset(&w0, 0.0, -0.5 * s), 0.4 * w, 0.5 * s + 0.2) {
                    (q.cut, q.blend, q.round) = (true, 0.0, 0.0);
                }
            }
        }
        "gatehouse" => {
            let (pw, h, d) = (len("width", 3.6), len("height", 9.0), len("depth", 6.0));
            let w = 2.4 * pw;
            let q = b.put(Shape::Arch, v(0.0, 0.5 * h, 0.0), v(w, h, d));
            (q.a, q.b) = (prof + pw / w, 0.42);
            if flag("towers", true) {
                let td = 0.75 * d;
                for sx in [-1.0f32, 1.0] {
                    b.put(Shape::Drum, v(sx * (0.5 * w + 0.3 * td), 0.6 * h, 0.0), v(td, 1.2 * h, td));
                }
            }
        }
        // ---------------- towers
        "bastion" => {
            let (dia, h) = (len("diameter", 14.0), len("height", 8.0));
            b.put(Shape::Drum, v(0.0, 0.5 * h, 0.0), v(dia, h, dia));
        }
        "turret" => {
            let (dia, h) = (len("diameter", 3.0), len("height", 6.0));
            // corbelled out in three rings, so it can hang off a wall's corner
            for i in 0..3 {
                let f = 0.5 + 0.25 * i as f32;
                b.put(Shape::Drum, v(0.0, (i as f32 + 0.5) * 0.35 * s, 0.0), v(dia * f, 0.35 * s + 0.02, dia * f));
            }
            b.put(Shape::Drum, v(0.0, 1.05 * s + 0.5 * h, 0.0), v(dia, h, dia));
        }
        "tower" => {
            let (w, h) = (len("width", 7.0), len("height", 16.0));
            let t = len("wall", 1.1);
            let oct = text("plan", "square") == "octagonal";
            let shape = if oct { Shape::Prism } else { Shape::Block };
            b.put(shape, v(0.0, 0.5 * h - 0.75, 0.0), v(w, h + 1.5, w)).a = 8.0;
            if flag("hollow", true) && w - 2.0 * t > 1.2 {
                b.cut(shape, v(0.0, 0.5 * (h - 0.8), 0.0), v(w - 2.0 * t, h - 0.8, w - 2.0 * t)).a = 8.0;
            }
        }
        "bell_tower" => {
            let (w, h, bh) = (len("width", 5.0), len("height", 16.0), len("belfry", 4.0));
            b.block(v(0.0, 0.5 * h, 0.0), v(w, h, w));
            let t = (0.16 * w).max(0.4);
            for sgn in [-1.0f32, 1.0] {
                b.arcade(v(0.0, h + 0.5 * bh, sgn * 0.5 * (w - t)), w, bh, t, 1, prof, false);
                b.arcade(v(sgn * 0.5 * (w - t), h + 0.5 * bh, 0.0), w, bh, t, 1, prof, true);
            }
            b.pyr(v(0.0, h + bh + 0.45 * w, 0.0), v(w + 0.4 * s, 0.9 * w, w + 0.4 * s), 0.0, 1.0);
        }
        // ---------------- supports
        "pillar" => {
            let (w, h) = (len("width", 0.8), len("height", 5.0));
            let plan = match text("plan", "round").as_str() {
                "square" => 4,
                "octagonal" => 8,
                "clustered" => 1,
                _ => 0,
            };
            // a row of them: count, spacing
            let (n, gap) = (cnt("count", 1).min(200), len("spacing", 4.0));
            for i in 0..n {
                b.pillar((i as f32 - 0.5 * (n - 1) as f32) * gap, 0.0, 0.0, w, h, plan);
            }
        }
        "pier" => {
            let (w, h, l) = (len("width", 2.5), len("height", 8.0), len("length", 6.0));
            b.block(v(0.0, 0.5 * h, 0.0), v(w, h, l));
            // cutwaters: a pointed nose up and down stream
            for sz in [-1.0f32, 1.0] {
                b.turned(Shape::Wedge, v(0.0, 0.5 * h, sz * (0.5 * l + 0.3 * w)), v(w, 0.6 * w, h), Quat::from_rotation_x(sz * FRAC_PI_2)).a = 0.0;
            }
        }
        "flying_buttress" => {
            // pos = the foot of the wall's face, +z runs away from the wall
            let (h, reach, t) = (len("height", 10.0), len("reach", 5.0), len("thickness", 1.0));
            b.block(v(0.0, 0.5 * h, reach), v(t, h, 1.6 * t));
            b.pyr(v(0.0, h + t, reach), v(t, 2.0 * t, 1.6 * t), 0.0, 1.0);
            let (y0, y1) = (0.92 * h, 0.68 * h);
            let l = (reach * reach + (y0 - y1) * (y0 - y1)).sqrt();
            b.turned(Shape::Block, v(0.0, 0.5 * (y0 + y1), 0.5 * reach), v(0.7 * t, 0.7 * t, l + 0.5 * t), Quat::from_rotation_x(((y0 - y1) / reach).atan()));
        }
        "lintel" | "trilithon" => {
            let (w, h, t) = (len("width", if kind == "lintel" { 2.4 } else { 3.6 }), len("height", if kind == "lintel" { 3.0 } else { 4.5 }), len("thickness", if kind == "lintel" { 0.5 } else { 1.1 }));
            for sx in [-1.0f32, 1.0] {
                b.block(v(sx * 0.5 * w, 0.5 * h, 0.0), v(t, h, t));
            }
            b.block(v(0.0, h + 0.5 * t, 0.0), v(w + 2.0 * t, t, 1.15 * t));
        }
        "arch" => {
            let (w, h, d) = (len("width", 4.0), len("height", 5.0), len("depth", 1.0));
            let q = b.put(Shape::Arch, v(0.0, 0.5 * h, 0.0), v(w, h, d));
            (q.a, q.b) = (prof + 0.72, 0.5);
        }
        "arcade" | "viaduct" | "aqueduct" => {
            let (l, dy) = span(&mut b)?;
            let _ = dy;
            let (h, d) = (len("height", if kind == "arcade" { 5.0 } else { 9.0 }), len("depth", if kind == "arcade" { 1.2 } else { 3.5 }));
            let tiers = cnt("tiers", if kind == "aqueduct" { 2 } else { 1 }).min(6);
            let n = ((l / len("bay", if kind == "arcade" { 3.5 } else { 6.0 })).round() as usize).max(1);
            // `from` .. `to` is the top; the arches hang below it
            let top = if kind == "arcade" { h * tiers as f32 } else { 0.0 };
            for i in 0..tiers {
                b.arcade(v(0.5 * l, top - (i as f32 + 0.5) * h, 0.0), l, h, d, n * (i + 1), prof, false);
            }
            if kind != "arcade" {
                let dt = 0.6 * s;
                b.block(v(0.5 * l, 0.5 * dt - dt, 0.0), v(l, dt, d + 0.4 * s));
                if kind == "aqueduct" {
                    // the water channel on top
                    for sz in [-1.0f32, 1.0] {
                        b.block(v(0.5 * l, 0.4 * s, sz * 0.5 * (d - 0.4 * s)), v(l, 0.8 * s, 0.4 * s));
                    }
                }
            }
        }
        // ---------------- megalithic and sacred set pieces
        "monolith" => {
            let (w, h) = (len("width", 1.5), len("height", 5.0));
            b.block(v(0.0, 0.5 * h - 0.5, 0.0), v(w, h + 1.0, 0.6 * w));
        }
        "stone_circle" => {
            let (rad, n) = (len("radius", 9.0), cnt("count", 12).min(120));
            let (w, h) = (len("width", 1.3), len("height", 4.0));
            for i in 0..n {
                let a = TAU * i as f32 / n as f32;
                b.turned(Shape::Block, v(a.cos() * rad, 0.5 * h - 0.4, a.sin() * rad), v(0.6 * w, h + 0.8, w), Quat::from_rotation_y(-a));
                if flag("lintels", false) {
                    let m = a + PI / n as f32;
                    b.turned(Shape::Block, v(m.cos() * rad, h + 0.25 * w, m.sin() * rad), v(0.7 * w, 0.5 * w, TAU * rad / n as f32 + 0.3 * w), Quat::from_rotation_y(-m));
                }
            }
        }
        "obelisk" => {
            let (w, h) = (len("width", 1.2), len("height", 9.0));
            b.block(v(0.0, 0.3 * w, 0.0), v(1.6 * w, 0.6 * w, 1.6 * w));
            // a tapering shaft (a frustum) under a small pyramid
            let full = 4.0 * h;
            b.pyr(v(0.0, 0.6 * w + 0.5 * full, 0.0), v(w, full, w), 0.0, 0.85 * h / full);
            let tw = w * (1.0 - 0.85 * h / full);
            b.pyr(v(0.0, 0.6 * w + 0.85 * h + 0.5 * 0.15 * h, 0.0), v(tw, 0.15 * h, tw), 0.0, 1.0);
        }
        "pyramid" => {
            let (w, d) = plan2(40.0, 40.0);
            b.pyr(v(0.0, 0.5 * len("height", 26.0), 0.0), v(w, len("height", 26.0), d), 0.0, num("keep", 1.0).clamp(0.1, 1.0));
        }
        "tomb" => {
            let (w, l) = (len("width", 1.1), len("length", 2.3));
            b.block(v(0.0, 0.1 * s, 0.0), v(1.25 * w, 0.2 * s, 1.1 * l));
            b.block(v(0.0, 0.5 * s, 0.0), v(w, 0.6 * s, l));
            b.wedge(v(0.0, 0.8 * s + 0.15 * s, 0.0), v(1.1 * w, 0.3 * s, 1.05 * l), 0.0);
        }
        "altar" => {
            let (w, d) = plan2(2.2, 1.0);
            b.block(v(0.0, 0.08 * s, 0.0), v(w + 0.8 * s, 0.16 * s, d + 0.8 * s));
            b.block(v(0.0, 0.16 * s + 0.4 * s, 0.0), v(0.86 * w, 0.8 * s, 0.86 * d));
            b.block(v(0.0, 0.96 * s + 0.07 * s, 0.0), v(w, 0.14 * s, d));
        }
        "basin" => {
            let dia = len("diameter", 4.0);
            b.put(Shape::Drum, v(0.0, 0.35 * s, 0.0), v(dia, 0.7 * s, dia));
            b.cut(Shape::Drum, v(0.0, 0.2 * s + 0.5, 0.0), v(dia - 0.6 * s, 1.0, dia - 0.6 * s));
            b.put(Shape::Drum, v(0.0, 0.7 * s, 0.0), v(0.5 * s, 1.4 * s, 0.5 * s));
        }
        "headstone" => {
            let (w, h) = (len("width", 0.7), len("height", 1.1));
            b.block(v(0.0, 0.5 * h - 0.2, 0.0), v(w, h + 0.4, 0.2 * s));
            b.turned(Shape::Drum, v(0.0, h, 0.0), v(w, 0.2 * s, w), Quat::from_rotation_x(FRAC_PI_2));
        }
        "portico" | "temple" => {
            let (w, d) = if kind == "portico" { plan2(12.0, 4.0) } else { plan2(14.0, 26.0) };
            let (h, cw) = (len("height", 6.0), len("column", 0.8));
            // three steps all round
            for i in 0..3 {
                let g = (2 - i) as f32 * 0.4 * s;
                b.block(v(0.0, (i as f32 + 0.5) * 0.2 * s, 0.0), v(w + 2.0 * g, 0.2 * s + 0.02, d + 2.0 * g));
            }
            let y0 = 0.6 * s;
            let nx = cnt("columns", 6).clamp(2, 60);
            let nz = if kind == "portico" { 1 } else { ((d / (w / (nx - 1) as f32)).round() as usize + 1).clamp(2, 120) };
            let (ix, iz) = (0.5 * w - 0.7 * cw, 0.5 * d - 0.7 * cw);
            for i in 0..nx {
                let x = -ix + 2.0 * ix * i as f32 / (nx - 1) as f32;
                for sz in if kind == "portico" { vec![1.0f32] } else { vec![-1.0f32, 1.0] } {
                    b.pillar(x, sz * iz, y0, cw, h, 0);
                }
            }
            for j in 1..nz.saturating_sub(1) {
                let z = -iz + 2.0 * iz * j as f32 / (nz - 1) as f32;
                for sx in [-1.0f32, 1.0] {
                    b.pillar(sx * ix, z, y0, cw, h, 0);
                }
            }
            if kind == "temple" {
                // the cella: the closed room inside the ring of columns
                let (rw, rd) = (w - 5.0 * cw, d - 6.0 * cw);
                b.walls(rw, h, rd, wall, y0);
            }
            let eh = 0.7 * s;
            b.block(v(0.0, y0 + h + 0.5 * eh, 0.0), v(w, eh, d));
            let rise = 0.5 * w * num("pitch", 22.0).clamp(5.0, 60.0).to_radians().tan();
            b.wedge(v(0.0, y0 + h + eh + 0.5 * rise, 0.0), v(w + 0.4 * s, rise, d + 0.4 * s), 0.0);
        }
        "arena" => {
            let (dia, floor_d, h) = (len("diameter", 50.0), len("inner", 26.0), len("height", 9.0));
            let n = cnt("tiers", 8).clamp(1, 60);
            // rings of seats stepping down to the floor, the middle left open
            for i in 0..n {
                let f = i as f32 / n as f32;
                let d = dia - (dia - floor_d) * f;
                let top = h * (1.0 - f);
                b.put(Shape::Drum, v(0.0, 0.5 * top, 0.0), v(d, top, d));
            }
            b.cut(Shape::Drum, v(0.0, 0.5 * h + 0.5, 0.0), v(floor_d, h + 1.0, floor_d));
            b.put(Shape::Drum, v(0.0, -0.5 * 0.4 * s, 0.0), v(floor_d + 0.4, 0.4 * s, floor_d + 0.4));
        }
        // ---------------- timber
        "plank_bridge" => {
            let (l, dy) = span(&mut b)?;
            let (w, t) = (len("width", 1.6), 0.16 * s);
            b.path(&[v(0.0, -t, 0.0), v(l, dy - t, 0.0)], w, t);
            for sz in [-1.0f32, 1.0] {
                for (x, y) in [(0.0, 0.0), (l, dy)] {
                    b.block(v(x, y + 0.45 * s, sz * 0.5 * w), v(0.18 * s, 1.3 * s, 0.18 * s));
                }
                b.path(&[v(0.0, 0.9 * s, sz * 0.5 * w), v(l, dy + 0.9 * s, sz * 0.5 * w)], 0.12 * s, 0.12 * s);
            }
        }
        "scaffold" | "stilt_platform" => {
            let (w, d) = plan2(3.0, 2.0);
            let (h, post) = (len("height", 4.0), 0.2 * s);
            let (nx, nz) = (((w / (2.5 * s)).ceil() as i32).clamp(1, 40), ((d / (2.5 * s)).ceil() as i32).clamp(1, 40));
            for i in 0..=nx {
                for j in 0..=nz {
                    let (x, z) = (-0.5 * w + 0.5 * post + (w - post) * i as f32 / nx as f32, -0.5 * d + 0.5 * post + (d - post) * j as f32 / nz as f32);
                    b.block(v(x, 0.5 * h - 0.4, z), v(post, h + 0.8, post));
                }
            }
            b.block(v(0.0, h - 0.08 * s, 0.0), v(w + 0.3 * s, 0.16 * s, d + 0.3 * s));
            if kind == "scaffold" {
                // one cross brace a side
                let l = (w * w + 0.36 * h * h).sqrt();
                for sz in [-1.0f32, 1.0] {
                    b.turned(Shape::Block, v(0.0, 0.5 * h, sz * 0.5 * (d - post)), v(l, 0.14 * s, 0.14 * s), Quat::from_rotation_z((0.6 * h / w).atan()));
                }
            }
        }
        "palisade" => {
            let w0 = need_pts()?;
            let (h, dia) = (len("height", 3.2), len("stake", 0.32));
            (b.o, b.r) = (Vec3::ZERO, Quat::IDENTITY);
            for (i, (c, _)) in along(&w0, dia * 1.02).iter().enumerate().take(900) {
                let hh = h * (1.0 + 0.07 * ((i * 37 % 11) as f32 / 11.0 - 0.5));
                b.put(Shape::Drum, *c + Vec3::Y * (0.5 * hh - 0.5), v(dia, hh + 1.0, dia));
                b.put(Shape::Cone, *c + Vec3::Y * (hh + 0.4 * dia), v(dia, 0.8 * dia, dia)).a = 0.05;
            }
        }
        "shack" => {
            let (w, d) = plan2(3.2, 2.8);
            let h = len("height", 2.4);
            b.room(w, h, d, 0.14 * s, 1, false, 0.14 * s);
            let rise = (w + 0.6 * s) * 0.3;
            b.wedge(v(0.0, h + 0.5 * rise, 0.0), v(w + 0.6 * s, rise, d + 0.5 * s), 1.0);
        }
        "torii" => {
            let (w, h, dia) = (len("width", 4.0), len("height", 5.0), len("post", 0.4));
            for sx in [-1.0f32, 1.0] {
                b.put(Shape::Drum, v(sx * 0.5 * w, 0.5 * h - 0.4, 0.0), v(dia, h + 0.8, dia));
            }
            b.block(v(0.0, 0.78 * h, 0.0), v(w + 0.6 * dia, 0.7 * dia, 0.6 * dia));
            b.block(v(0.0, h + 0.3 * dia, 0.0), v(1.45 * w, 0.8 * dia, 0.9 * dia));
        }
        // ---------------- natural
        "root" => {
            let w0 = need_pts()?;
            let dia = len("diameter", 1.4);
            (b.o, b.r) = (Vec3::ZERO, Quat::IDENTITY);
            let low: Vec<Vec3> = w0.iter().map(|q| *q - Vec3::Y * dia).collect();
            if let Some(q) = b.path(&low, dia, dia) {
                (q.round, q.blend) = (0.46 * dia, 0.4 * dia);
            }
        }
        "ledge" => {
            let (w, d) = plan2(4.0, 2.2);
            let t = len("thickness", 0.9);
            b.block(v(0.0, -0.5 * t, 0.0), v(w, t, d));
        }
        "natural_arch" => {
            let (w, h, d) = (len("width", 9.0), len("height", 7.0), len("depth", 3.0));
            let q = b.put(Shape::Arch, v(0.0, 0.5 * h - 0.5, 0.0), v(w, h + 1.0, d));
            (q.a, q.b, q.round) = (0.6, 0.45, 0.5 * s);
        }
        "cave_pillar" => {
            let (dia, h) = (len("diameter", 2.2), len("height", 7.0));
            b.put(Shape::Cone, v(0.0, 0.25 * h, 0.0), v(dia, 0.5 * h + 0.3, dia)).a = 0.45;
            b.turned(Shape::Cone, v(0.0, 0.75 * h, 0.0), v(dia, 0.5 * h + 0.3, dia), Quat::from_rotation_x(PI)).a = 0.45;
        }
        // ---------------- crossings
        "causeway" => {
            let w0 = need_pts()?;
            let (w, h) = (len("width", 4.0), len("height", 2.0));
            (b.o, b.r) = (Vec3::ZERO, Quat::IDENTITY);
            let low: Vec<Vec3> = w0.iter().map(|q| *q - Vec3::Y * h).collect();
            if let Some(q) = b.path(&low, w, h) {
                q.found = len("found", 12.0);
            }
        }
        "quay" => {
            let (l, d) = plan2(20.0, 6.0);
            let h = len("height", 3.0);
            b.block(v(0.0, -0.5 * h, 0.0), v(l, h, d));
            for i in 0..=((l / (4.0 * s)) as i32).clamp(1, 80) {
                let x = -0.5 * l + 0.6 * s + i as f32 * 4.0 * s;
                if x < 0.5 * l {
                    b.put(Shape::Drum, v(x, 0.3 * s, 0.5 * d - 0.5 * s), v(0.4 * s, 0.6 * s, 0.4 * s));
                }
            }
        }
        "drawbridge" => {
            let (l, dy) = span(&mut b)?;
            let _ = dy;
            let w = len("width", 4.0);
            b.block(v(0.5 * l, -0.14 * s, 0.0), v(l, 0.28 * s, w));
            for sz in [-1.0f32, 1.0] {
                b.block(v(0.0, 1.5 * s, sz * (0.5 * w + 0.25 * s)), v(0.4 * s, 3.6 * s, 0.4 * s));
            }
            b.block(v(0.0, 3.3 * s + 0.2 * s, 0.0), v(0.4 * s, 0.4 * s, w + 0.9 * s));
        }
        // ---------------- roofs
        "roof" => {
            let (w, d) = plan2(8.0, 10.0);
            let over = len("overhang", 0.4);
            let style = text("style", "gable");
            let tan = |dflt: f32| num("pitch", dflt).clamp(3.0, 82.0).to_radians().tan();
            let (ww, dd) = (w + 2.0 * over, d + 2.0 * over);
            match style.as_str() {
                "gable" => {
                    let t = tan(42.0);
                    b.wedge(v(0.0, 0.5 * 0.5 * ww * t - over * t, 0.0), v(ww, 0.5 * ww * t, dd), 0.0);
                }
                "shed" => {
                    let t = tan(20.0);
                    b.wedge(v(0.0, 0.5 * ww * t - over * t, 0.0), v(ww, ww * t, dd), 1.0);
                }
                "hip" | "pyramid" | "spire" => {
                    let t = if style == "spire" { tan(76.0) } else { tan(35.0) };
                    let ridge = if style == "hip" { ((dd - ww) / dd).clamp(0.0, 0.95) } else { 0.0 };
                    let across = if style == "hip" { ww.min(dd) } else { ww };
                    let h = raw("height").unwrap_or(0.5 * across * t);
                    if dd >= ww || style != "hip" {
                        b.pyr(v(0.0, 0.5 * h - over * t.min(1.0), 0.0), v(ww, h, dd), ridge, 1.0);
                    } else {
                        b.turned(Shape::Pyramid, v(0.0, 0.5 * h - over * t.min(1.0), 0.0), v(dd, h, ww), Quat::from_rotation_y(FRAC_PI_2));
                        let q = b.out.last_mut().unwrap();
                        (q.a, q.b) = (((ww - dd) / ww).clamp(0.0, 0.95), 1.0);
                    }
                }
                "mansard" => {
                    // a steep lower slope cut off, a low hip over it
                    let lh = len("height", 2.4);
                    let full = 0.5 * ww.min(dd) * tan(68.0);
                    b.pyr(v(0.0, 0.5 * full, 0.0), v(ww, full, dd), ((dd - ww) / dd).clamp(0.0, 0.95), (lh / full).clamp(0.05, 1.0));
                    let k = 1.0 - (lh / full).clamp(0.05, 1.0);
                    let (tw, td) = (ww * k, dd - ww * (1.0 - k));
                    b.pyr(v(0.0, lh + 0.5 * 0.5 * tw * 0.35, 0.0), v(tw + 0.2, 0.5 * tw * 0.35, td.max(tw) + 0.2), ((td - tw) / td.max(tw)).clamp(0.0, 0.95), 1.0);
                }
                "flat" => {
                    let t = len("thickness", 0.4);
                    b.block(v(0.0, 0.5 * t, 0.0), v(ww, t, dd));
                }
                "cone" => {
                    let h = raw("height").unwrap_or(0.5 * ww * tan(55.0));
                    b.put(Shape::Cone, v(0.0, 0.5 * h, 0.0), v(ww, h, ww)).a = 0.02;
                }
                "vault" => {
                    let h = len("height", 0.0).max(0.62 * w);
                    let q = b.put(Shape::Arch, v(0.0, 0.5 * h, 0.0), v(w, h, d));
                    (q.a, q.b) = (prof + ((w - 2.0 * wall) / w).clamp(0.3, 0.92), 0.3);
                }
                "groin" => {
                    // two barrels crossing: a block with both tunnels cut through it
                    let h = len("height", 0.0).max(0.62 * w.max(d));
                    b.block(v(0.0, 0.5 * h, 0.0), v(w, h, d));
                    let (ox, oz) = (w - 2.0 * wall, d - 2.0 * wall);
                    let oh = h - wall;
                    let q = b.cut(Shape::Opening, v(0.0, 0.5 * oh - 0.01, 0.0), v(ox, oh, d + 1.0));
                    (q.a, q.b) = (prof, ((oh - head_rise(ox, prof as i32)) / oh).clamp(0.05, 1.0));
                    let q = b.turned(Shape::Opening, v(0.0, 0.5 * oh - 0.01, 0.0), v(oz, oh, w + 1.0), Quat::from_rotation_y(FRAC_PI_2));
                    (q.cut, q.blend, q.round) = (true, 0.0, 0.0);
                    (q.a, q.b) = (prof, ((oh - head_rise(oz, prof as i32)) / oh).clamp(0.05, 1.0));
                }
                "dome" | "half_dome" | "onion" => {
                    // a dome on a low drum; the inside is hollowed so it reads as a ceiling from below
                    let h = raw("height").unwrap_or(0.5 * w);
                    b.put(Shape::Ball, v(0.0, 0.0, 0.0), v(w, 2.0 * h, w));
                    b.cut(Shape::Ball, v(0.0, 0.0, 0.0), v(w - 2.0 * wall, 2.0 * (h - wall), w - 2.0 * wall));
                    b.cut(Shape::Block, v(0.0, -0.5 * h - 0.5, 0.0), v(w + 1.0, h + 1.0, w + 1.0));
                    if style == "half_dome" {
                        b.cut(Shape::Block, v(-0.25 * w - 0.5, 0.5 * h, 0.0), v(0.5 * w + 1.0, h + 1.0, w + 1.0));
                    }
                }
                o => return Err(format!("roof style '{o}': gable | shed | hip | pyramid | spire | mansard | flat | cone | vault | groin | dome | half_dome")),
            }
        }
        "pagoda" => {
            let (w, n, sh) = (len("width", 7.0), cnt("tiers", 3).min(12), len("storey", 3.2));
            let mut y = 0.0;
            for i in 0..n {
                let wi = w * (1.0 - 0.16 * i as f32).max(0.3);
                b.k = Kind::Timber;
                b.block(v(0.0, y + 0.5 * sh, 0.0), v(wi, sh, wi));
                y += sh;
                // deep eaves: a low hip roof half as wide again as the storey
                let rh = 0.22 * wi;
                b.pyr(v(0.0, y + 0.5 * rh * 2.4, 0.0), v(1.55 * wi, rh * 2.4, 1.55 * wi), 0.0, if i + 1 == n { 1.0 } else { 0.42 });
                y += if i + 1 == n { rh * 2.4 } else { rh };
            }
            b.put(Shape::Drum, v(0.0, y + 0.4 * s, 0.0), v(0.16 * s, 1.2 * s, 0.16 * s));
        }
        // ---------------- vertical paths
        "stair" => {
            let (l, dy) = span(&mut b)?;
            b.flight(Vec3::ZERO, v(l, dy.max(0.2), 0.0), len("width", 1.6), rise);
        }
        "grand_stair" => {
            let (l, dy) = span(&mut b)?;
            let (w, dy) = (len("width", 8.0), dy.max(0.2));
            b.solid_flight(Vec3::ZERO, v(l, dy, 0.0), w, rise);
            // cheek walls: a sloped side wall each side
            let ch = dy + 1.0 * s;
            for sz in [-1.0f32, 1.0] {
                b.wedge(v(0.5 * l, 0.5 * ch, sz * (0.5 * w + 0.3 * s)), v(l, ch, 0.6 * s), 1.0);
            }
        }
        "l_stair" => {
            let (h, w, run) = (len("height", 4.0).max(0.4), len("width", 1.5), len("run", 4.0));
            b.flight(Vec3::ZERO, v(run, 0.5 * h, 0.0), w, rise);
            b.block(v(run + 0.5 * w, 0.5 * h - 0.12, 0.0), v(w, 0.24, w));
            b.flight(v(run + 0.5 * w, 0.5 * h, 0.5 * w), v(run + 0.5 * w, h, 0.5 * w + run), w, rise);
        }
        "switchback" => {
            let (h, w, run) = (len("height", 9.0).max(0.4), len("width", 1.4), len("run", 4.0));
            let n = ((h / num("storey", 3.0).clamp(0.6, 30.0)).round().max(1.0) as usize).min(120);
            let fh = h / n as f32;
            for i in 0..n {
                let (x0, x1) = if i % 2 == 0 { (0.0, run) } else { (run, 0.0) };
                let z = (i % 2) as f32 * w;
                b.flight(v(x0, i as f32 * fh, z), v(x1, (i + 1) as f32 * fh, z), w, rise);
                // the landing where it turns
                let lx = if i % 2 == 0 { run + 0.5 * w } else { -0.5 * w };
                b.block(v(lx, (i + 1) as f32 * fh - 0.12, 0.5 * w), v(w, 0.24, 2.0 * w));
            }
        }
        "spiral" | "wrap_stair" => {
            let (h, w) = (len("height", 8.0).max(0.4), len("width", if kind == "spiral" { 1.4 } else { 1.2 }));
            // spiral: round a newel post. wrap_stair: round the outside of a tower of this radius
            let inner = if kind == "spiral" { 0.15 * s } else { len("radius", 3.5) };
            let n = ((h / rise).round().max(1.0) as usize).min(1500);
            let r = h / n as f32;
            let per_turn = (2.8 / r).ceil().max(8.0);
            let da = TAU / per_turn * if flag("clockwise", false) { -1.0 } else { 1.0 };
            let tread = (inner + 0.5 * w) * da.abs() * 1.35;
            if kind == "spiral" {
                b.put(Shape::Drum, v(0.0, 0.5 * h, 0.0), v(2.0 * inner + 0.1, h, 2.0 * inner + 0.1));
            }
            for i in 0..n {
                let t = Quat::from_rotation_y(-(i as f32) * da);
                let c = t * v(inner + 0.5 * w, (i + 1) as f32 * r - 0.5 * (r + 0.16), 0.0);
                b.turned(Shape::Block, c, v(w, r + 0.16, tread), t);
            }
        }
        "ramp" => {
            let (l, dy) = span(&mut b)?;
            let t = len("thickness", 0.4);
            b.path(&[v(0.0, -t, 0.0), v(l, dy - t, 0.0)], len("width", 2.0), t);
        }
        "ladder" => {
            let (h, w) = (len("height", 5.0), 0.5);
            for sx in [-1.0f32, 1.0] {
                b.block(v(sx * 0.5 * w, 0.5 * h, 0.0), v(0.13, h, 0.13));
            }
            for i in 0..((h / 0.32) as usize).min(900) {
                b.block(v(0.0, 0.3 + i as f32 * 0.32, 0.0), v(w, 0.12, 0.12));
            }
        }
        "lift" => {
            let (w, h, post) = (len("width", 2.6), len("height", 12.0), 0.3 * s);
            for sx in [-1.0f32, 1.0] {
                for sz in [-1.0f32, 1.0] {
                    b.block(v(sx * 0.5 * (w + post), 0.5 * h, sz * 0.5 * (w + post)), v(post, h, post));
                }
                b.block(v(sx * 0.5 * (w + post), h + 0.5 * post, 0.0), v(post, post, w + 2.0 * post));
                b.block(v(0.0, h + 0.5 * post, sx * 0.5 * (w + post)), v(w + 2.0 * post, post, post));
            }
            // the platform, at rest at the bottom
            b.block(v(0.0, 0.12 * s, 0.0), v(w, 0.24 * s, w));
        }
        // ---------------- a crude drawing turned into a shell (user 11-13: "i draw a crude mountain or ledge and
        // boom the engine adds a seamless shell"). outline: [[x, y], ..] = the silhouette seen from the side
        // (x across, y up; any units, "scale" = metres a unit). mode "extrude": the silhouette pushed `depth`
        // deep (a ledge, a cliff face, a bridge's side). mode "revolve": turned round its middle (a peak, a mound)
        "sketch" => {
            let unit = num("scale", 1.0).clamp(0.001, 1000.0) * s;
            let o: Vec<Vec2> = match p.get("outline").and_then(|x| x.as_array()) {
                Some(a) => a.iter().filter_map(|q| q.as_array()).filter(|q| q.len() >= 2).filter_map(|q| Some(Vec2::new(q[0].as_f64()? as f32, q[1].as_f64()? as f32) * unit)).collect(),
                None => [[-10.0, 0.0], [-6.0, 5.0], [-3.0, 6.0], [0.0, 12.0], [4.0, 7.0], [7.0, 6.0], [10.0, 0.0]].iter().map(|q: &[f32; 2]| Vec2::new(q[0], q[1]) * unit).collect(),
            };
            if o.len() < 3 {
                return Err("sketch: outline: [[x, y], ..] three or more points of the silhouette".into());
            }
            if p.get("mat").is_none() {
                b.k = Kind::Rock;
            }
            let (lo, hi) = o.iter().fold((Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)), |(l, h), q| (l.min(*q), h.max(*q)));
            let mid = (lo + hi) * 0.5;
            let (bw, bh) = ((hi.x - lo.x).max(0.1), (hi.y - lo.y).max(0.1));
            // the drawing's lowest point sits on `pos`; "base": the drawing's own height that sits there instead
            // (a ledge drawn above the ground line stays that high)
            let y0 = p.get("base").and_then(|x| x.as_f64()).map_or(lo.y, |x| x as f32 * unit);
            let up = mid.y - y0;
            if text("mode", "extrude") == "revolve" {
                // half the silhouette's width at each height becomes the radius there
                let n = 28;
                // the outline closes behind the axis (radius -1), so the axis itself is inside the solid, not on its edge
                let mut prof = vec![v(-1.0, 0.0, -0.5 * bh)];
                let mut rmax = 0.1f32;
                for i in 0..=n {
                    let y = lo.y + bh * (i as f32).clamp(0.02, n as f32 - 0.02) / n as f32;
                    let (mut x0, mut x1) = (f32::MAX, f32::MIN);
                    for j in 0..o.len() {
                        let (a, c) = (o[j], o[(j + 1) % o.len()]);
                        if (a.y - y) * (c.y - y) <= 0.0 && (a.y - c.y).abs() > 1e-6 {
                            let x = a.x + (c.x - a.x) * (y - a.y) / (c.y - a.y);
                            (x0, x1) = (x0.min(x), x1.max(x));
                        }
                    }
                    if x1 > x0 {
                        let r = (0.5 * (x1 - x0)).max(0.02);
                        rmax = rmax.max(r);
                        prof.push(v(r, 0.0, y - mid.y));
                    }
                }
                prof.push(v(-1.0, 0.0, 0.5 * bh));
                let q = b.put(Shape::Lathe, v(0.0, up, 0.0), v(2.0 * rmax, bh, 2.0 * rmax));
                q.pts = prof;
            } else {
                let depth = len("depth", 4.0);
                let mut o = o;
                // "swell": a body, not a cut-out: thin at the outline, thicker toward its middle (full depth at
                // its deepest point), so a drawn ridge is a ridge from every side
                let mut swell = None;
                if p.get("swell").and_then(|x| x.as_bool()) == Some(true) {
                    // a shape that stands on the ground (its two ends at the bottom, apart) keeps its full
                    // thickness there: its foot is pushed far down for the measure, and the slab cuts it off flat
                    let low = |q: &Vec2| q.y <= lo.y + 0.03 * bh;
                    let n = o.len();
                    if low(&o[0]) && low(&o[n - 1]) && (o[0].x - o[n - 1].x).abs() > 0.3 * bw {
                        let (head, tail) = (o.iter().take_while(|q| low(*q)).count(), o.iter().rev().take_while(|q| low(*q)).count());
                        for q in o.iter_mut().take(head) {
                            q.y -= bw + bh;
                        }
                        for q in o.iter_mut().rev().take(tail.min(n - head)) {
                            q.y -= bw + bh;
                        }
                    }
                    // how far inside its deepest point is
                    let poly: Vec<Vec3> = o.iter().map(|q| v(q.x, 0.0, q.y)).collect();
                    let mut deep = 0.05f32;
                    for i in 0..28 {
                        for j in 0..28 {
                            let at = lo + Vec2::new(bw * (i as f32 + 0.5) / 28.0, bh * (j as f32 + 0.5) / 28.0);
                            deep = deep.max(-super::sd_poly(&poly, at));
                        }
                    }
                    let rim = (0.3f32).min(0.5 * depth);
                    swell = Some((((0.5 * depth - rim) / deep).clamp(0.02, 8.0), rim));
                }
                // a slab stood on edge: its own z is up, its thickness runs into the picture
                let q = b.turned(Shape::Slab, v(0.0, up, 0.0), v(bw, depth, bh), Quat::from_rotation_x(-FRAC_PI_2));
                q.pts = o.iter().map(|q| v(q.x - mid.x, 0.0, q.y - mid.y)).collect();
                if let Some((k, rim)) = swell {
                    (q.a, q.b) = (1.0 + k, rim);
                }
            }
        }
        _ => return Err(kinds()),
    }
    if b.out.len() > 3500 {
        return Err(format!("{kind}: {} pieces; make it smaller or in parts", b.out.len()));
    }
    Ok(b.out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kit(s: &str) -> Vec<Piece> {
        make(&serde_json::from_str(s).unwrap()).unwrap().unwrap()
    }

    /// Every shell kind builds, standard and megalithic, with sane finite pieces; megalithic is bigger.
    #[test]
    fn every_shell_kind_builds_in_both_types() {
        let extra = |k: &str| match k {
            "arcade" | "viaduct" | "aqueduct" | "plank_bridge" | "drawbridge" | "ramp" => r#", "from": [0, 10, 0], "to": [40, 10, 0]"#,
            "stair" | "grand_stair" => r#", "from": [0, 0, 0], "to": [12, 6, 0]"#,
            "corridor" | "gallery" | "sewer" | "canal" | "palisade" | "root" | "causeway" => r#", "pts": [[0, 0, 0], [20, 0, 4], [40, 0, 0]]"#,
            "tower" => r#", "plan": "octagonal""#,
            _ => "",
        };
        let size = |ps: &[Piece]| ps.iter().map(|q| q.size.max_element()).fold(0.0f32, f32::max);
        let mut n = 0;
        for k in LIST.iter().chain(MORE.iter()) {
            let std = kit(&format!(r#"{{"kind": "{k}"{}}}"#, extra(k)));
            let meg = kit(&format!(r#"{{"kind": "{k}", "type": "megalithic"{}}}"#, extra(k)));
            for q in std.iter().chain(meg.iter()) {
                assert!(q.pos.is_finite() && q.size.is_finite() && q.rot.is_finite() && q.size.min_element() > 0.0, "{k}: {q:?}");
            }
            assert!(!std.is_empty() && !meg.is_empty(), "{k}");
            let runs = matches!(*k, "corridor" | "gallery" | "sewer" | "canal" | "palisade" | "root" | "causeway" | "arcade" | "viaduct" | "aqueduct" | "plank_bridge" | "drawbridge" | "ramp" | "stair" | "grand_stair" | "ladder");
            assert!(runs || size(&meg) > 2.0 * size(&std), "{k}: megalithic {} m against standard {} m", size(&meg), size(&std));
            n += 1;
        }
        eprintln!("SHELLS {n} kinds, each standard and megalithic");
        for style in ["gable", "shed", "hip", "pyramid", "spire", "mansard", "flat", "cone", "vault", "groin", "dome", "half_dome"] {
            assert!(!kit(&format!(r#"{{"kind": "roof", "style": "{style}"}}"#)).is_empty(), "{style}");
        }
        assert!(make(&serde_json::from_str(r#"{"kind": "wall"}"#).unwrap()).is_none(), "a wall is the level kit's");
        assert!(make(&serde_json::from_str(r#"{"kind": "tower"}"#).unwrap()).is_none(), "a round tower is the level kit's");
    }

    /// The new basic shapes: inside is negative, outside positive, and the answer never over-estimates.
    #[test]
    fn wedge_pyramid_prism_slab_opening_are_solid_where_they_should_be() {
        let mk = |shape: Shape, a: f32, b: f32| Piece { shape, pos: Vec3::ZERO, size: Vec3::new(4.0, 2.0, 6.0), a, b, round: 0.0, ..Default::default() };
        let w = mk(Shape::Wedge, 0.0, 0.5);
        assert!(w.dist(Vec3::new(0.0, 0.0, 0.0)) < 0.0 && w.dist(Vec3::new(0.0, 0.9, 2.9)) < 0.0, "under the ridge");
        assert!(w.dist(Vec3::new(1.9, 0.9, 0.0)) > 0.0 && w.dist(Vec3::new(0.0, 0.0, 3.2)) > 0.0, "outside the slope and the end");
        let lean = mk(Shape::Wedge, 1.0, 0.5);
        assert!(lean.dist(Vec3::new(1.9, 0.8, 0.0)) < 0.0 && lean.dist(Vec3::new(-1.9, 0.8, 0.0)) > 0.0, "a lean-to is high on one side");
        let py = mk(Shape::Pyramid, 0.0, 1.0);
        assert!(py.dist(Vec3::new(0.0, 0.9, 0.0)) < 0.0 && py.dist(Vec3::new(0.0, 0.9, 2.0)) > 0.0 && py.dist(Vec3::new(1.5, -0.9, 2.5)) < 0.0);
        let hip = mk(Shape::Pyramid, 0.5, 1.0);
        assert!(hip.dist(Vec3::new(0.0, 0.9, 1.3)) < 0.0, "a hip roof has a ridge");
        let frustum = mk(Shape::Pyramid, 0.0, 0.5);
        assert!(frustum.dist(Vec3::new(0.0, 0.5, 0.0)) > 0.0 && frustum.dist(Vec3::new(0.0, -0.5, 0.0)) < 0.0, "the top is cut off");
        let mut oct = mk(Shape::Prism, 8.0, 0.5);
        oct.size = Vec3::new(4.0, 6.0, 4.0);
        assert!(oct.dist(Vec3::new(1.9, 0.0, 0.0)) < 0.0 && oct.dist(Vec3::new(1.9, 0.0, 1.9)) > 0.0, "flat across, corners cut");
        let mut slab = mk(Shape::Slab, 0.0, 0.0);
        slab.size = Vec3::new(8.0, 0.4, 8.0);
        slab.pts = vec![Vec3::new(-4.0, 0.0, -4.0), Vec3::new(4.0, 0.0, -4.0), Vec3::new(4.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 4.0), Vec3::new(-4.0, 0.0, 4.0)];
        assert!(slab.dist(Vec3::new(-2.0, 0.0, 2.0)) < 0.0 && slab.dist(Vec3::new(2.0, 0.0, 2.0)) > 0.0, "an L-shaped floor");
        let mut door = mk(Shape::Opening, 1.0, 0.5);
        door.size = Vec3::new(2.0, 4.0, 3.0);
        assert!(door.dist(Vec3::new(0.0, 1.2, 0.0)) < 0.0 && door.dist(Vec3::new(0.9, 1.2, 0.0)) > 0.0 && door.dist(Vec3::new(0.9, -1.0, 0.0)) < 0.0, "a pointed head");
        // never over-estimates: the distance changes by no more than the step between two points
        for q in [&w, &lean, &py, &hip, &frustum, &oct, &slab, &door] {
            for i in 0..400 {
                let f = |k: u32| ((i * 7919 + k * 104729) % 1000) as f32 / 1000.0 * 12.0 - 6.0;
                let (a, b) = (Vec3::new(f(1), f(2) * 0.5, f(3)), Vec3::new(f(4), f(5) * 0.5, f(6)));
                assert!((q.dist(a) - q.dist(b)).abs() <= (a - b).length() + 1e-3, "{:?} between {a} and {b}", q.shape);
            }
        }
    }
}
