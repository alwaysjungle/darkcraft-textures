//! Dressings (user 11-13: "this wall can be dressed with window/mega window, door/mega doors ... i want hundreds
//! of dressings for walls and stuff ... lay down basic structure first then apply dressings").
//! A dressing is attached to a host shell and placed in the host's own coordinates: `u` metres along it, `v`
//! metres up from its foot, on its `side` (1 = the right of the way it runs, the outside of a round tower).
//! A dressing owns its hole: a door or a window cuts the host and frames the cut in one call, so the two can
//! never drift apart. RPC mason.dress {name, on: <piece index>, u | at: [x, y, z], v, side, every | count, type}.
//! With no host (roofs, free spots) give pos, yaw, depth. mason.dressings {} lists every name.
//! Every dressing comes standard or megalithic: megalithic = six times the size (asked for, or taken from a
//! host 5 m thick or more).
//! Runs (courses, battlements, balustrades, arcades) follow the whole host, curves included.
//! Ruin states that change where a body can walk are dressings too: ruin.broken_top, ruin.breach, ruin.rubble.
use super::kit::{along, piece, yaw_of};
use super::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

pub(super) const USE: &str = "mason.dress {name, on: piece index, u: metres along | at: [x, y, z], v: metres up, side: 1 | -1, every: spacing | count: n, type: standard | megalithic}; no host: {name, pos, yaw, depth}";
const HEADS: [&str; 4] = ["round", "pointed", "flat", "segmental"];
const SINGLES: [&str; 46] = [
    "pilaster.plain", "pilaster.capped", "pilaster.stepped", "buttress.plain", "buttress.stepped2", "buttress.stepped3", "column.plain", "column.capped",
    "corbel.block", "corbel.stepped", "corbel.round", "bracket", "balcony.square", "balcony.long", "balcony.round", "bartizan", "oriel", "machicolation",
    "chimney", "spout", "boss", "shield", "plaque", "pedestal", "statue", "sconce", "bench", "ledge", "step", "awning", "shutters", "beam", "banner_pole",
    "lantern", "cross", "keystone", "quoin", "rungs", "vine", "dormer", "roof_chimney", "ruin.breach", "ruin.rubble", "window.slit", "window.cross", "window.oculus",
];
const RUNS: [&str; 19] = [
    "course.string", "course.cornice", "course.plinth", "course.dentil", "corbel_table", "battlement.square", "battlement.slit", "battlement.stepped", "parapet",
    "balustrade", "railing", "arcade.blind.round", "arcade.blind.pointed", "arcade.blind.flat", "arcade.blind.segmental", "machicolation.run", "ribs",
    "ruin.broken_top", "ruin.overgrown",
];

fn prof_of(s: &str) -> Option<f32> {
    HEADS.iter().position(|h| *h == s).map(|i| i as f32)
}

/// Every dressing's name.
pub(super) fn names() -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for head in HEADS.iter().chain(["lancet"].iter()) {
        for lights in 1..=3 {
            for sur in ["plain", "sill", "frame", "hood"] {
                v.push(format!("window.{head}.{lights}.{sur}"));
            }
        }
    }
    for w in ["window.rose.6", "window.rose.8", "window.rose.12", "window.quatrefoil", "window.trefoil", "window.grille"] {
        v.push(w.into());
    }
    for head in HEADS {
        for sur in ["plain", "frame", "orders", "columns", "pediment"] {
            for size in ["single", "double", "portal"] {
                v.push(format!("door.{head}.{sur}.{size}"));
            }
        }
        v.push(format!("niche.{head}.plain"));
        v.push(format!("niche.{head}.shelf"));
        v.push(format!("alcove.{head}"));
    }
    v.extend(SINGLES.iter().map(|s| s.to_string()));
    v.extend(RUNS.iter().map(|s| s.to_string()));
    v
}

/// The same numbers for the same seed.
fn rnd(seed: &mut u32) -> f32 {
    *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
    (*seed >> 8) as f32 / 16777216.0
}

/// One dressing being built, in its own frame: x along the host, y up, z out of the host's face; the host's
/// middle plane is z = 0 and its face z = th / 2.
struct D {
    o: Vec3,
    r: Quat,
    k: Kind,
    tint: Option<[f32; 3]>,
    th: f32,
    s: f32,
    out: Vec<Piece>,
}

impl D {
    fn kput(&mut self, k: Kind, shape: Shape, c: Vec3, size: Vec3) -> &mut Piece {
        let mut q = piece(shape, k, self.o + self.r * c, self.r, size.max(Vec3::splat(0.05)));
        if let (Some(t), true) = (self.tint, k == self.k) {
            q.tint = t;
        }
        self.out.push(q);
        self.out.last_mut().unwrap()
    }
    fn put(&mut self, shape: Shape, c: Vec3, size: Vec3) -> &mut Piece {
        self.kput(self.k, shape, c, size)
    }
    fn cut(&mut self, shape: Shape, c: Vec3, size: Vec3) -> &mut Piece {
        let q = self.put(shape, c, size);
        (q.cut, q.blend, q.round) = (true, 0.0, 0.0);
        q
    }
    /// A block on the face: its foot at (x, y), `w` wide, `h` high, standing `proj` out (0.1 m sunk in).
    fn on(&mut self, x: f32, y: f32, w: f32, h: f32, proj: f32) {
        let th = self.th;
        self.put(Shape::Block, Vec3::new(x, y + 0.5 * h, 0.5 * th + 0.5 * proj - 0.05), Vec3::new(w, h, proj + 0.1));
    }
    fn tim(&mut self, c: Vec3, size: Vec3) -> &mut Piece {
        self.kput(Kind::Timber, Shape::Block, c, size)
    }
    /// A doorway-shaped cut standing on (x, y0): `w` wide, `h` high, head `prof`, from z = zc - zl / 2 to zc + zl / 2.
    fn hole(&mut self, x: f32, y0: f32, w: f32, h: f32, prof: f32, zc: f32, zl: f32) {
        let q = self.cut(Shape::Opening, Vec3::new(x, y0 + 0.5 * h, zc), Vec3::new(w, h, zl));
        (q.a, q.b) = (prof, ((h - head_rise(w, prof as i32)) / h).clamp(0.05, 1.0));
    }
    /// The same right through the host, `past` metres beyond both faces.
    fn through(&mut self, x: f32, y0: f32, w: f32, h: f32, prof: f32, past: f32) {
        let zl = self.th + 2.0 * past;
        self.hole(x, y0, w, h, prof, 0.0, zl);
    }
    fn round_hole(&mut self, x: f32, y: f32, dia: f32) {
        let (r, zl) = (self.r, self.th + 0.6);
        self.cut(Shape::Drum, Vec3::new(x, y, 0.0), Vec3::new(dia, zl, dia)).rot = r * Quat::from_rotation_x(FRAC_PI_2);
    }
}

/// One dressing at one spot. `hh` = how much of the host stands above the dressing's foot.
fn single(d: &mut D, parts: &[&str], hh: f32, seed: &mut u32) {
    let (s, th) = (d.s, d.th);
    let part = |i: usize| parts.get(i).copied().unwrap_or("");
    let (p1, p2, p3) = (part(1), part(2), part(3));
    let v = Vec3::new;
    let h_all = hh.max(s);
    match parts[0] {
        "window" => match p1 {
            "slit" | "cross" => {
                d.through(0.0, 0.0, 0.2 * s, 1.4 * s, 2.0, 0.3);
                // the embrasure: wide on the inside so an archer can stand in it
                d.hole(0.0, -0.1 * s, 0.9 * s, 1.6 * s, 2.0, -0.2 * th - 0.3, 0.6 * th + 0.6);
                if p1 == "cross" {
                    d.through(0.0, 0.55 * s, 0.8 * s, 0.2 * s, 2.0, 0.3);
                }
            }
            "oculus" => d.round_hole(0.0, 0.5 * s, s),
            "rose" => {
                let n = p2.parse::<usize>().unwrap_or(8).clamp(3, 24);
                let yc = 1.7 * s;
                let r = d.r;
                d.put(Shape::Drum, v(0.0, yc, 0.5 * th + 0.02 * s), v(3.4 * s, 0.5 * s, 3.4 * s)).rot = r * Quat::from_rotation_x(FRAC_PI_2);
                d.round_hole(0.0, yc, 0.9 * s);
                for i in 0..n {
                    let a = TAU * i as f32 / n as f32;
                    d.round_hole(1.05 * s * a.cos(), yc + 1.05 * s * a.sin(), (5.3 * s / n as f32).min(0.75 * s));
                }
            }
            "quatrefoil" => {
                for (x, y) in [(0.28, 0.0), (-0.28, 0.0), (0.0, 0.28), (0.0, -0.28)] {
                    d.round_hole(x * s, (0.6 + y) * s, 0.6 * s);
                }
            }
            "trefoil" => {
                for a in [90.0f32, 210.0, 330.0] {
                    d.round_hole(0.3 * s * a.to_radians().cos(), (0.6 + 0.3 * a.to_radians().sin()) * s, 0.62 * s);
                }
            }
            "grille" => {
                for i in 0..3 {
                    for j in 0..3 {
                        d.through((i as f32 - 1.0) * 0.48 * s, j as f32 * 0.48 * s, 0.3 * s, 0.3 * s, 2.0, 0.3);
                    }
                }
            }
            head => {
                let (prof, lw, h) = if head == "lancet" { (1.0, 0.45 * s, 2.4 * s) } else { (prof_of(head).unwrap_or(0.0), 0.7 * s, 1.6 * s) };
                let n = p2.parse::<usize>().unwrap_or(1).clamp(1, 6);
                let mull = 0.22 * s;
                let w = n as f32 * lw + (n - 1) as f32 * mull;
                for i in 0..n {
                    d.through(-0.5 * w + 0.5 * lw + i as f32 * (lw + mull), 0.0, lw, h, prof, 0.3);
                }
                let ft = 0.14 * s;
                if p3 != "plain" && !p3.is_empty() {
                    d.on(0.0, -ft, w + 4.0 * ft, ft, 0.25 * s);
                }
                if p3 == "frame" {
                    for sx in [-1.0f32, 1.0] {
                        d.on(sx * 0.5 * (w + ft), 0.0, ft, h, 0.12 * s);
                    }
                    d.on(0.0, h, w + 2.0 * ft, ft, 0.12 * s);
                }
                if p3 == "hood" {
                    d.on(0.0, h + 0.5 * ft, w + 4.0 * ft, ft, 0.22 * s);
                    for sx in [-1.0f32, 1.0] {
                        d.on(sx * (0.5 * w + 1.5 * ft), h - 1.5 * ft, ft, 2.0 * ft, 0.18 * s);
                    }
                }
            }
        },
        "door" => {
            let prof = prof_of(p1).unwrap_or(0.0);
            let (w, h) = match p3 {
                "double" => (2.4 * s, 3.0 * s),
                "portal" => (4.0 * s, 6.0 * s),
                _ => (1.2 * s, 2.2 * s),
            };
            // the cut reaches a metre past both faces: a body walks in without meeting the cut's own end
            d.through(0.0, 0.0, w, h, prof, 1.0);
            let ft = (0.12 * w).clamp(0.14 * s, 0.6 * s);
            let frame = |d: &mut D| {
                for sx in [-1.0f32, 1.0] {
                    d.on(sx * 0.5 * (w + ft), 0.0, ft, h, 0.15 * s);
                }
                d.on(0.0, h, w + 3.0 * ft, ft, 0.2 * s);
            };
            match p2 {
                "frame" => frame(d),
                "orders" => {
                    // a stepped reveal: three recesses, each wider and shallower than the last
                    let st = (0.18 * s).min(th / 5.0);
                    for k in 1..=3 {
                        let depth = (4 - k) as f32 * st;
                        d.hole(0.0, 0.0, w + 2.0 * k as f32 * st, h + k as f32 * st, prof, 0.5 * th + 0.5 - 0.5 * depth, depth + 1.0);
                    }
                }
                "columns" => {
                    let cd = (0.3 * s).max(ft);
                    for sx in [-1.0f32, 1.0] {
                        let x = sx * (0.5 * w + 0.7 * cd);
                        d.put(Shape::Drum, v(x, 0.5 * h, 0.5 * th + 0.35 * cd), v(cd, h, cd));
                        d.put(Shape::Block, v(x, 0.1 * s, 0.5 * th + 0.35 * cd), v(1.4 * cd, 0.2 * s, 1.4 * cd));
                        d.put(Shape::Block, v(x, h - 0.1 * s, 0.5 * th + 0.35 * cd), v(1.4 * cd, 0.2 * s, 1.4 * cd));
                    }
                    d.on(0.0, h, w + 4.0 * cd, 0.35 * s, 1.1 * cd);
                }
                "pediment" => {
                    frame(d);
                    let pw = w + 4.0 * ft;
                    d.put(Shape::Wedge, v(0.0, h + ft + 0.15 * pw, 0.5 * th + 0.08 * s), v(pw, 0.3 * pw, 0.26 * s)).a = 0.0;
                }
                _ => {}
            }
        }
        "niche" | "alcove" => {
            let prof = prof_of(p1).unwrap_or(0.0);
            let (w, h, nd) = if parts[0] == "niche" { (0.8 * s, 1.6 * s, (0.45 * th).min(0.6 * s)) } else { (1.6 * s, 2.4 * s, (0.6 * th).min(1.5 * s)) };
            d.hole(0.0, 0.0, w, h, prof, 0.5 * th - 0.5 * nd + 0.3, nd + 0.6);
            if p2 == "shelf" {
                d.on(0.0, -0.14 * s, w + 0.3 * s, 0.14 * s, 0.25 * s);
            }
        }
        "pilaster" => {
            d.on(0.0, 0.0, 0.6 * s, h_all, 0.2 * s);
            match p1 {
                "capped" => {
                    d.on(0.0, h_all - 0.3 * s, 0.8 * s, 0.3 * s, 0.3 * s);
                    d.on(0.0, 0.0, 0.8 * s, 0.3 * s, 0.3 * s);
                }
                "stepped" => d.on(0.0, 0.0, 0.9 * s, 0.4 * h_all, 0.35 * s),
                _ => {}
            }
        }
        "buttress" => {
            let tiers = match p1 {
                "stepped2" => 2,
                "stepped3" => 3,
                _ => 1,
            };
            for i in 0..tiers {
                d.on(0.0, 0.0, s, 0.9 * h_all * (i + 1) as f32 / tiers as f32, 1.4 * s * (tiers - i) as f32 / tiers as f32);
            }
        }
        "column" => {
            d.put(Shape::Drum, v(0.0, 0.5 * h_all, 0.5 * th + 0.12 * s), v(0.45 * s, h_all, 0.45 * s));
            if p1 == "capped" {
                for y in [0.125 * s, h_all - 0.125 * s] {
                    d.put(Shape::Block, v(0.0, y, 0.5 * th + 0.12 * s), v(0.65 * s, 0.25 * s, 0.65 * s));
                }
            }
        }
        "corbel" => match p1 {
            "stepped" => {
                d.on(0.0, 0.15 * s, 0.3 * s, 0.15 * s, 0.45 * s);
                d.on(0.0, 0.0, 0.3 * s, 0.15 * s, 0.25 * s);
            }
            "round" => drop(d.put(Shape::Ball, v(0.0, 0.15 * s, 0.5 * th), v(0.36 * s, 0.3 * s, 0.8 * s)).a),
            _ => d.on(0.0, 0.0, 0.3 * s, 0.3 * s, 0.35 * s),
        },
        "bracket" => {
            d.on(0.0, 0.0, 0.18 * s, 0.5 * s, 0.18 * s);
            d.on(0.0, 0.36 * s, 0.18 * s, 0.14 * s, 0.6 * s);
        }
        "balcony" => {
            if p1 == "round" {
                d.put(Shape::Drum, v(0.0, -0.125 * s, 0.5 * th), v(2.4 * s, 0.25 * s, 2.4 * s));
                for i in 0..7 {
                    let a = PI * i as f32 / 6.0;
                    d.put(Shape::Drum, v(1.05 * s * a.cos(), 0.45 * s, 0.5 * th + 1.05 * s * a.sin()), v(0.16 * s, 0.9 * s, 0.16 * s));
                }
            } else {
                let (w, p) = (if p1 == "long" { 5.0 * s } else { 2.2 * s }, 1.2 * s);
                d.on(0.0, -0.25 * s, w, 0.25 * s, p);
                for sx in [-1.0f32, 1.0] {
                    d.on(sx * 0.35 * w, -0.6 * s, 0.3 * s, 0.35 * s, 0.7 * p);
                    d.put(Shape::Block, v(sx * (0.5 * w - 0.11 * s), 0.5 * s, 0.5 * th + 0.5 * p), v(0.22 * s, s, p));
                }
                d.put(Shape::Block, v(0.0, 0.5 * s, 0.5 * th + p - 0.11 * s), v(w, s, 0.22 * s));
            }
        }
        "bartizan" => {
            let z0 = 0.5 * th + 0.3 * s;
            for i in 0..3 {
                let f = 0.5 + 0.25 * i as f32;
                d.put(Shape::Drum, v(0.0, (i as f32 + 0.5) * 0.3 * s - 0.9 * s, z0), v(1.6 * s * f, 0.3 * s + 0.02, 1.6 * s * f));
            }
            d.put(Shape::Drum, v(0.0, 1.2 * s, z0), v(1.6 * s, 2.4 * s, 1.6 * s));
            d.put(Shape::Cone, v(0.0, 3.1 * s, z0), v(1.9 * s, 1.4 * s, 1.9 * s)).a = 0.02;
        }
        "oriel" => {
            d.on(0.0, 0.0, 2.0 * s, 2.4 * s, 0.9 * s);
            d.on(0.0, -0.4 * s, 1.4 * s, 0.4 * s, 0.6 * s);
            d.on(0.0, 2.4 * s, 2.3 * s, 0.2 * s, 1.1 * s);
            d.hole(0.0, 0.7 * s, 0.7 * s, 1.2 * s, 0.0, 0.5 * th + 0.9 * s, 0.6 * s);
        }
        "machicolation" => {
            d.on(0.0, 0.0, 1.6 * s, s, 0.7 * s);
            for sx in [-1.0f32, 1.0] {
                d.on(sx * 0.5 * s, -0.35 * s, 0.3 * s, 0.35 * s, 0.55 * s);
            }
        }
        "chimney" => {
            d.on(0.0, 0.0, 1.2 * s, h_all, 0.5 * s);
            d.put(Shape::Block, v(0.0, h_all + 0.9 * s, 0.5 * th + 0.1 * s), v(0.8 * s, 1.8 * s, 0.8 * s));
        }
        "spout" => {
            d.on(0.0, 0.0, 0.3 * s, 0.3 * s, 0.9 * s);
            d.put(Shape::Ball, v(0.0, 0.15 * s, 0.5 * th + 0.9 * s), Vec3::splat(0.36 * s));
        }
        "boss" => drop(d.put(Shape::Ball, v(0.0, 0.0, 0.5 * th), v(0.5 * s, 0.5 * s, 0.4 * s)).a),
        "shield" => {
            let r = d.r;
            d.put(Shape::Drum, v(0.0, 0.0, 0.5 * th + 0.05 * s), v(0.9 * s, 0.2 * s, 0.9 * s)).rot = r * Quat::from_rotation_x(FRAC_PI_2);
        }
        "plaque" => d.on(0.0, 0.0, 1.2 * s, 0.8 * s, 0.12 * s),
        "pedestal" | "statue" => {
            d.on(0.0, 0.0, 0.9 * s, 0.25 * s, 0.9 * s);
            d.on(0.0, 0.25 * s, 0.7 * s, 0.9 * s, 0.7 * s);
            if parts[0] == "statue" {
                // a standing figure, as a block-out to be replaced by a model
                let z = 0.5 * th + 0.4 * s;
                d.put(Shape::Drum, v(0.0, 1.15 * s + 0.75 * s, z), v(0.5 * s, 1.5 * s, 0.5 * s));
                d.put(Shape::Block, v(0.0, 2.5 * s, z), v(0.8 * s, 0.25 * s, 0.35 * s));
                d.put(Shape::Ball, v(0.0, 2.85 * s, z), v(0.34 * s, 0.4 * s, 0.34 * s));
            }
        }
        "sconce" => {
            d.on(0.0, 0.0, 0.14 * s, 0.14 * s, 0.4 * s);
            d.put(Shape::Drum, v(0.0, 0.2 * s, 0.5 * th + 0.38 * s), v(0.26 * s, 0.22 * s, 0.26 * s));
        }
        "bench" => d.on(0.0, 0.0, 2.0 * s, 0.45 * s, 0.5 * s),
        "ledge" => d.on(0.0, 0.0, 2.0 * s, 0.2 * s, 0.4 * s),
        "step" => d.on(0.0, 0.0, 1.8 * s, 0.18 * s, 0.5 * s),
        "awning" => {
            let r = d.r;
            d.tim(v(0.0, 0.0, 0.5 * th + 0.6 * s), v(2.4 * s, 0.14 * s, 1.4 * s)).rot = r * Quat::from_rotation_x(0.35);
            for sx in [-1.0f32, 1.0] {
                d.tim(v(sx * s, -0.35 * s, 0.5 * th + 0.3 * s), v(0.14 * s, 0.14 * s, 0.7 * s));
            }
        }
        "shutters" => {
            for sx in [-1.0f32, 1.0] {
                d.tim(v(sx * 0.75 * s, 0.8 * s, 0.5 * th + 0.06 * s), v(0.5 * s, 1.6 * s, 0.12 * s));
            }
        }
        "beam" => drop(d.tim(v(0.0, 0.0, 0.5 * th + 0.2 * s), v(0.2 * s, 0.2 * s, 0.6 * s)).a),
        "banner_pole" => drop(d.tim(v(0.0, 0.0, 0.5 * th + 0.8 * s), v(0.14 * s, 0.14 * s, 1.7 * s)).a),
        "lantern" => {
            d.on(0.0, 0.0, 0.14 * s, 0.14 * s, 0.7 * s);
            d.put(Shape::Block, v(0.0, -0.3 * s, 0.5 * th + 0.6 * s), v(0.3 * s, 0.4 * s, 0.3 * s));
        }
        "cross" => {
            d.on(0.0, 0.0, 0.25 * s, 1.4 * s, 0.15 * s);
            d.on(0.0, 0.8 * s, 0.9 * s, 0.25 * s, 0.15 * s);
        }
        "keystone" => d.on(0.0, 0.0, 0.4 * s, 0.5 * s, 0.2 * s),
        "quoin" => {
            for i in 0..((h_all / (0.5 * s)) as usize).min(200) {
                d.on(0.0, i as f32 * 0.5 * s, if i % 2 == 0 { 0.7 * s } else { 0.45 * s }, 0.5 * s - 0.04, 0.14 * s);
            }
        }
        // rungs stay human whatever the type: a person has to climb them
        "rungs" => {
            for i in 0..((h_all / 0.32) as usize).min(600) {
                d.on(0.0, 0.3 + i as f32 * 0.32, 0.45, 0.1, 0.16);
            }
        }
        "vine" => {
            for i in 0..((h_all / (0.5 * s)) as usize).min(120) {
                let q = d.kput(Kind::Earth, Shape::Ball, v((rnd(seed) - 0.5) * 0.9 * s, (i as f32 + rnd(seed)) * 0.5 * s, 0.5 * th), v((0.4 + 0.4 * rnd(seed)) * s, 0.7 * s, 0.3 * s));
                (q.tint, q.blend) = ([0.2, 0.33, 0.16], 0.12 * s);
            }
        }
        "dormer" => {
            d.put(Shape::Block, v(0.0, 0.6 * s, 0.0), v(1.2 * s, 1.2 * s, 1.6 * s));
            d.put(Shape::Wedge, v(0.0, 1.5 * s, 0.0), v(1.5 * s, 0.6 * s, 1.8 * s)).a = 0.0;
            d.hole(0.0, 0.3 * s, 0.6 * s, 0.75 * s, 0.0, 0.8 * s, 0.5 * s);
        }
        "roof_chimney" => {
            d.put(Shape::Block, v(0.0, s, 0.0), v(0.8 * s, 2.0 * s, 0.8 * s));
            d.put(Shape::Block, v(0.0, 2.0 * s + 0.1 * s, 0.0), v(s, 0.2 * s, s));
        }
        "ruin" => match p1 {
            "breach" => {
                // a hole knocked through, ragged at its edge
                d.cut(Shape::Ball, v(0.0, 1.2 * s, 0.0), v(2.6 * s, 2.8 * s, th + 1.5));
                for _ in 0..6 {
                    let (x, y) = ((rnd(seed) - 0.5) * 2.6 * s, rnd(seed) * 2.6 * s);
                    d.cut(Shape::Ball, v(x, y, 0.0), v((0.6 + rnd(seed)) * s, (0.6 + rnd(seed)) * s, th + 1.0));
                }
            }
            _ => {
                // rubble: fallen blocks lying against the foot, both sides
                for i in 0..10 {
                    let sz = (0.3 + 0.6 * rnd(seed)) * s;
                    let z = (0.5 * th + (0.2 + rnd(seed)) * s) * if i % 2 == 0 { 1.0 } else { -1.0 };
                    let r = d.r;
                    let q = d.kput(Kind::Rock, Shape::Block, v((rnd(seed) - 0.5) * 3.0 * s, 0.35 * sz, z), v(sz, 0.7 * sz, 1.3 * sz));
                    (q.rot, q.round, q.blend) = (r * Quat::from_euler(EulerRot::YXZ, rnd(seed) * TAU, (rnd(seed) - 0.5) * 0.6, (rnd(seed) - 0.5) * 0.6), 0.08 * s, 0.1 * s);
                }
            }
        },
        _ => {}
    }
}

/// Where a dressing sits by default: metres above the host's foot.
fn v_default(parts: &[&str], hh: f32, s: f32) -> f32 {
    let p1 = parts.get(1).copied().unwrap_or("");
    match parts[0] {
        "door" | "alcove" | "pilaster" | "buttress" | "column" | "pedestal" | "statue" | "bench" | "step" | "chimney" | "quoin" | "rungs" | "vine" | "ruin" | "dormer" | "roof_chimney" => 0.0,
        "window" | "niche" | "shutters" | "ledge" => s,
        "bartizan" => (hh - 1.5 * s).max(0.0),
        "machicolation" => (hh - s).max(0.0),
        "spout" => (hh - 0.4 * s).max(0.0),
        "balcony" | "oriel" | "banner_pole" => 3.0 * s,
        "corbel" | "bracket" if p1 != "x" => 2.0 * s,
        "sconce" => 1.8 * s,
        _ => 2.3 * s,
    }
}

/// The line a host runs along, at its foot, on its middle plane.
enum Line {
    /// points every `step` along a curve, each with the way it runs
    Curve(Vec<(Vec3, Vec3)>, f32),
    Straight { a: Vec3, t: Vec3, len: f32 },
    /// round a tower: the foot's centre and the radius of the wall's middle
    Round { c: Vec3, r: f32 },
}

struct Host {
    line: Line,
    th: f32,
    h: f32,
    kind: Kind,
    tint: Option<[f32; 3]>,
}

impl Host {
    fn of(p: &Value, host: Option<&Piece>) -> Result<Host, String> {
        let num = |k: &str| p.get(k).and_then(|v| v.as_f64()).map(|v| v as f32);
        let Some(q) = host else {
            let pos = f3(p.get("pos")).map(Vec3::from_array).ok_or("no host: give on: <piece index>, or pos: [x, y, z] (with yaw, depth)")?;
            let t = Quat::from_rotation_y(num("yaw").unwrap_or(0.0).to_radians()) * Vec3::X;
            return Ok(Host { line: Line::Straight { a: pos, t, len: num("length").unwrap_or(0.0).max(0.0) }, th: num("depth").unwrap_or(1.0).clamp(0.05, 100.0), h: num("height").unwrap_or(4.0), kind: Kind::Masonry, tint: None });
        };
        let (kind, tint) = (q.kind, Some(q.tint));
        match q.shape {
            Shape::Path => {
                let w: Vec<Vec3> = q.pts.iter().map(|x| q.pos + q.rot * *x).collect();
                if w.len() < 2 {
                    return Err("the host path has no points".into());
                }
                let len: f32 = w.windows(2).map(|s| (s[1] - s[0]).length()).sum();
                let step = (len / 4000.0).max(0.25);
                Ok(Host { line: Line::Curve(along(&w, step), step), th: q.size.x, h: q.size.y, kind, tint })
            }
            Shape::Drum | Shape::Cone | Shape::Prism | Shape::Lathe => {
                let rad = 0.5 * q.size.x;
                let th = num("depth").unwrap_or(0.16 * q.size.x).clamp(0.3, rad);
                Ok(Host { line: Line::Round { c: q.pos - Vec3::Y * 0.5 * q.size.y, r: rad - 0.5 * th }, th, h: q.size.y, kind, tint })
            }
            Shape::Ball => Err("a ball takes no dressing: place it free with pos, yaw, depth".into()),
            _ => {
                // a block-like piece: it runs along its longer flat side
                let (ax, len, th) = if q.size.x >= q.size.z { (q.rot * Vec3::X, q.size.x, q.size.z) } else { (q.rot * Vec3::Z, q.size.z, q.size.x) };
                let t = Vec3::new(ax.x, 0.0, ax.z).normalize_or_zero();
                if t == Vec3::ZERO {
                    return Err("the host stands on end: place the dressing free with pos, yaw, depth".into());
                }
                Ok(Host { line: Line::Straight { a: q.pos - Vec3::Y * 0.5 * q.size.y - t * 0.5 * len, t, len }, th, h: q.size.y, kind, tint })
            }
        }
    }
    fn len(&self) -> f32 {
        match &self.line {
            Line::Curve(s, step) => (s.len().max(1) - 1) as f32 * step,
            Line::Straight { len, .. } => *len,
            Line::Round { r, .. } => TAU * r,
        }
    }
    /// The foot point and the way the host runs, `u` metres along it.
    fn at(&self, u: f32) -> (Vec3, Vec3) {
        match &self.line {
            Line::Curve(s, step) => s[((u / step).round().max(0.0) as usize).min(s.len() - 1)],
            Line::Straight { a, t, .. } => (*a + *t * u, *t),
            Line::Round { c, r } => {
                let a = u / r.max(0.05);
                (*c + Vec3::new(a.cos(), 0.0, a.sin()) * *r, Vec3::new(-a.sin(), 0.0, a.cos()))
            }
        }
    }
    /// How far along the host the point nearest `x` is.
    fn nearest(&self, x: Vec3) -> f32 {
        match &self.line {
            Line::Curve(s, step) => s.iter().enumerate().min_by(|a, b| (a.1 .0 - x).length_squared().total_cmp(&(b.1 .0 - x).length_squared())).map_or(0.0, |(i, _)| i as f32 * step),
            Line::Straight { a, t, len } => (x - *a).dot(*t).clamp(0.0, *len),
            Line::Round { c, r } => (x.z - c.z).atan2(x.x - c.x).rem_euclid(TAU) * r,
        }
    }
}

struct Cfg {
    k: Kind,
    tint: Option<[f32; 3]>,
    side: f32,
    s: f32,
    /// openings already through the host, for a run to leave room for: (u, half width, foot v, top v)
    gaps: Vec<(f32, f32, f32, f32)>,
}

/// One dressing built at `u` along the host, `v` up.
fn place(h: &Host, c: &Cfg, out: &mut Vec<Piece>, u: f32, v: f32, f: impl FnOnce(&mut D)) {
    // a piece of a run is left out where a door or window already goes through the wall (its height is taken
    // as 2.5 of its own scale: enough to tell a niche at the foot from a window high above it)
    if c.gaps.iter().any(|g| (u - g.0).abs() < g.1 && v < g.3 && v + 2.5 * c.s > g.2) {
        return;
    }
    let (foot, t) = h.at(u);
    let mut d = D { o: foot + Vec3::Y * v, r: yaw_of(-t * c.side), k: c.k, tint: c.tint, th: h.th, s: c.s, out: Vec::new() };
    f(&mut d);
    out.extend(d.out);
}

/// A strip that follows the host from `u0` to `u1`: its foot `v` up, its middle `off` out from the host's
/// middle plane, `w` wide and `hgt` high. A curved host gets a curved strip, a tower a ring.
fn rail(h: &Host, c: &Cfg, k: Kind, out: &mut Vec<Piece>, v: f32, off: f32, w: f32, hgt: f32, u0: f32, u1: f32) {
    // a run that stands less than two skin cells proud of the face comes out as spikes: keep it 0.25 m proud
    let (w, hgt) = (w.max(0.5), hgt.max(0.28));
    let mut q = match &h.line {
        Line::Curve(s, step) => {
            let every = ((1.0 / step).round() as usize).max(1);
            let (i0, i1) = (((u0 / step).round() as usize).min(s.len() - 1), ((u1 / step).round() as usize).min(s.len() - 1));
            let mut pts: Vec<Vec3> = (i0..=i1).filter(|i| (i - i0) % every == 0 || *i == i1).map(|i| s[i].0 + Vec3::new(s[i].1.z, 0.0, -s[i].1.x) * c.side * off + Vec3::Y * v).collect();
            pts.dedup_by(|a, b| (*a - *b).length() < 0.05);
            if pts.len() < 2 {
                return;
            }
            let mut q = piece(Shape::Path, k, Vec3::ZERO, Quat::IDENTITY, Vec3::new(w.max(0.05), hgt.max(0.05), 1.0));
            q.pts = pts;
            q
        }
        Line::Straight { a, t, .. } => {
            if u1 - u0 < 0.1 {
                return;
            }
            let mid = *a + *t * 0.5 * (u0 + u1) + Vec3::new(t.z, 0.0, -t.x) * c.side * off + Vec3::Y * (v + 0.5 * hgt);
            piece(Shape::Block, k, mid, yaw_of(*t), Vec3::new(u1 - u0, hgt.max(0.05), w.max(0.05)))
        }
        Line::Round { c: centre, r } => {
            let d = 2.0 * (r + c.side * off) + w;
            piece(Shape::Drum, k, *centre + Vec3::Y * (v + 0.5 * hgt), Quat::IDENTITY, Vec3::new(d.max(0.1), hgt.max(0.05), d.max(0.1)))
        }
    };
    if let (Some(t), true) = (c.tint, k == c.k) {
        q.tint = t;
    }
    out.push(q);
}

/// Evenly spaced spots from `u0` to `u1`, about `e` apart.
fn spaced(u0: f32, u1: f32, e: f32) -> Vec<f32> {
    let n = (((u1 - u0) / e.max(0.05)).floor() as usize).clamp(1, 600);
    let e = (u1 - u0) / n as f32;
    (0..n).map(|i| u0 + (i as f32 + 0.5) * e).collect()
}

/// The pieces of one dressing call, and whether it is megalithic.
pub(super) fn make(p: &Value, host: Option<&Piece>) -> Result<(Vec<Piece>, bool), String> {
    make_with(p, host, &[])
}

/// `cuts`: the level's cut pieces. A run leaves room for those that go through this host (a blind arcade does
/// not chip a niche into a door's frame).
pub(super) fn make_with(p: &Value, host: Option<&Piece>, cuts: &[Piece]) -> Result<(Vec<Piece>, bool), String> {
    let name = p.get("name").and_then(|v| v.as_str()).ok_or(USE)?;
    if !names().iter().any(|n| n == name) {
        return Err(format!("no dressing '{name}': mason.dressings {{}} lists them"));
    }
    let num = |k: &str| p.get(k).and_then(|v| v.as_f64()).map(|v| v as f32);
    let h = Host::of(p, host)?;
    let mega = match p.get("type").and_then(|v| v.as_str()) {
        Some("megalithic") => true,
        Some("standard") => false,
        Some(t) => return Err(format!("type: standard | megalithic (got {t})")),
        None => h.th >= 5.0 || host.is_some_and(|q| q.joint > 0.0),
    };
    let s = num("scale").unwrap_or(if mega { 6.0 } else { 1.0 }).clamp(0.2, 40.0);
    let parts: Vec<&str> = name.split('.').collect();
    let len = h.len();
    let at = f3(p.get("at")).map(Vec3::from_array);
    let u = num("u").or(at.map(|x| h.nearest(x))).unwrap_or(0.5 * len).clamp(0.0, len.max(0.0));
    // which face: asked for, or the one the picked point lies on
    let side = match (num("side"), at) {
        (Some(x), _) => if x < 0.0 { -1.0 } else { 1.0 },
        (None, Some(x)) => {
            let (foot, t) = h.at(u);
            if (x - foot).dot(Vec3::new(t.z, 0.0, -t.x)) < 0.0 { -1.0 } else { 1.0 }
        }
        _ => 1.0,
    };
    let mut gaps = Vec::new();
    if RUNS.contains(&name) {
        for q in cuts.iter().filter(|q| q.cut && matches!(q.shape, Shape::Opening | Shape::Block | Shape::Arch) && q.size.z >= 0.9 * h.th) {
            let gu = h.nearest(q.pos);
            let foot = h.at(gu).0;
            if Vec3::new(q.pos.x - foot.x, 0.0, q.pos.z - foot.z).length() < 0.5 * h.th + 1.0 {
                gaps.push((gu, 0.5 * q.size.x + 0.6 * s, q.pos.y - 0.5 * q.size.y - foot.y, q.pos.y + 0.5 * q.size.y - foot.y));
            }
        }
    }
    let c = Cfg { k: h.kind, tint: f3(p.get("tint")).or(h.tint), side, s, gaps };
    let (u0, u1) = (num("from_u").unwrap_or(0.0).clamp(0.0, len), num("to_u").unwrap_or(len).clamp(0.0, len));
    let hh = h.h;
    let th = h.th;
    let mut seed = num("seed").unwrap_or(1.0) as u32 ^ 0x9e37;
    let mut out: Vec<Piece> = Vec::new();
    if RUNS.contains(&name) {
        let vv = num("v");
        match name {
            "course.string" => rail(&h, &c, c.k, &mut out, vv.unwrap_or(0.5 * hh), 0.5 * th, 0.24 * s, 0.2 * s, u0, u1),
            "course.cornice" => {
                rail(&h, &c, c.k, &mut out, hh - 0.5 * s, 0.5 * th, 0.3 * s, 0.25 * s, u0, u1);
                rail(&h, &c, c.k, &mut out, hh - 0.25 * s, 0.5 * th, 0.6 * s, 0.25 * s, u0, u1);
            }
            "course.plinth" => {
                rail(&h, &c, c.k, &mut out, 0.0, 0.5 * th, 0.4 * s, 0.8 * s, u0, u1);
                rail(&h, &c, c.k, &mut out, 0.8 * s, 0.5 * th, 0.2 * s, 0.15 * s, u0, u1);
            }
            "course.dentil" => {
                let v0 = vv.unwrap_or(hh - 0.6 * s);
                rail(&h, &c, c.k, &mut out, v0, 0.5 * th, 0.24 * s, 0.15 * s, u0, u1);
                for u in spaced(u0, u1, 0.5 * s) {
                    place(&h, &c, &mut out, u, v0, |d| d.on(0.0, -0.2 * s, 0.25 * s, 0.2 * s, 0.2 * s));
                }
            }
            "corbel_table" => {
                for u in spaced(u0, u1, 0.9 * s) {
                    place(&h, &c, &mut out, u, hh - 0.6 * s, |d| single(d, &["corbel", "stepped"], 0.0, &mut seed));
                }
                rail(&h, &c, c.k, &mut out, hh - 0.3 * s, 0.5 * th, 0.7 * s, 0.3 * s, u0, u1);
            }
            "battlement.square" | "battlement.slit" | "battlement.stepped" | "parapet" => {
                let off = (0.5 * th - 0.22 * s).max(0.0);
                rail(&h, &c, c.k, &mut out, hh, off, 0.44 * s, s, u0, u1);
                if name != "parapet" {
                    let slit = name == "battlement.slit";
                    for u in spaced(u0, u1, if slit { 2.4 * s } else { 1.9 * s }) {
                        place(&h, &c, &mut out, u, hh + s, |d| {
                            let z = off;
                            d.put(Shape::Block, Vec3::new(0.0, 0.35 * s, z), Vec3::new(if slit { 1.4 * s } else { 0.95 * s }, 0.7 * s, 0.44 * s));
                            if slit {
                                d.cut(Shape::Block, Vec3::new(0.0, 0.35 * s, z), Vec3::new(0.2 * s, 0.5 * s, 0.44 * s + 0.6));
                            }
                            if name == "battlement.stepped" {
                                d.put(Shape::Block, Vec3::new(0.0, 0.85 * s, z), Vec3::new(0.5 * s, 0.3 * s, 0.44 * s));
                            }
                        });
                    }
                }
            }
            "balustrade" => {
                let (v0, off) = (vv.unwrap_or(hh), (0.5 * th - 0.2 * s).max(0.0));
                rail(&h, &c, c.k, &mut out, v0, off, 0.3 * s, 0.15 * s, u0, u1);
                for u in spaced(u0, u1, 0.4 * s) {
                    place(&h, &c, &mut out, u, v0, |d| drop(d.put(Shape::Drum, Vec3::new(0.0, 0.5 * s, off), Vec3::new(0.16 * s, 0.7 * s, 0.16 * s)).a));
                }
                rail(&h, &c, c.k, &mut out, v0 + 0.85 * s, off, 0.3 * s, 0.15 * s, u0, u1);
            }
            "railing" => {
                let (v0, off) = (vv.unwrap_or(hh), (0.5 * th - 0.15 * s).max(0.0));
                for u in spaced(u0, u1, 1.5 * s) {
                    place(&h, &c, &mut out, u, v0, |d| drop(d.tim(Vec3::new(0.0, 0.5 * s, off), Vec3::new(0.14 * s, s, 0.14 * s)).a));
                }
                rail(&h, &c, Kind::Timber, &mut out, v0 + 0.9 * s, off, 0.12 * s, 0.12 * s, u0, u1);
            }
            "machicolation.run" => {
                for u in spaced(u0, u1, s) {
                    place(&h, &c, &mut out, u, hh - s, |d| d.on(0.0, 0.0, 0.3 * s, 0.5 * s, 0.6 * s));
                }
                rail(&h, &c, c.k, &mut out, hh - 0.5 * s, 0.5 * th + 0.35 * s, 0.7 * s, 0.6 * s, u0, u1);
            }
            "ribs" => {
                for u in spaced(u0, u1, num("every").unwrap_or(3.0 * s)) {
                    place(&h, &c, &mut out, u, 0.0, |d| d.on(0.0, 0.0, 0.25 * s, hh, 0.2 * s));
                }
            }
            "ruin.broken_top" => {
                // the top bitten away: a row of ragged cuts along it
                for u in spaced(u0, u1, 1.2 * s) {
                    let (x, y, w, t) = ((rnd(&mut seed) - 0.5) * s, (rnd(&mut seed) - 0.3) * 0.8 * s, (1.4 + rnd(&mut seed)) * s, (1.0 + 1.6 * rnd(&mut seed)) * s);
                    place(&h, &c, &mut out, u, hh, |d| drop(d.cut(Shape::Ball, Vec3::new(x, y, 0.0), Vec3::new(w, t, th + 1.0)).a));
                }
            }
            "ruin.overgrown" => {
                for u in spaced(u0, u1, 2.0 * s) {
                    place(&h, &c, &mut out, u, 0.0, |d| single(d, &["vine"], hh, &mut seed));
                }
            }
            // a blind arcade: shallow arched recesses in a row, a string course over them
            _ => {
                let (prof, v0) = (prof_of(parts[2]).unwrap_or(0.0), vv.unwrap_or(0.3 * s));
                let nd = (0.25 * s).min(0.4 * th);
                for u in spaced(u0, u1, 1.6 * s) {
                    place(&h, &c, &mut out, u, v0, |d| d.hole(0.0, 0.0, 1.1 * s, 2.2 * s, prof, 0.5 * th - 0.5 * nd + 0.3, nd + 0.6));
                }
                rail(&h, &c, c.k, &mut out, v0 + 2.5 * s, 0.5 * th, 0.24 * s, 0.2 * s, u0, u1);
            }
        }
    } else {
        let us = match (num("every"), num("count")) {
            (Some(e), _) => spaced(u0, u1, e),
            (None, Some(n)) => spaced(u0, u1, (u1 - u0) / n.max(1.0)),
            _ => vec![u],
        };
        for u in us {
            // a picked point sets the height too, for things that hang on the face
            let dflt = v_default(&parts, hh, s);
            let v = num("v").unwrap_or(match at {
                Some(x) if dflt > 0.0 => (x.y - h.at(u).0.y).max(0.0),
                _ => dflt,
            });
            place(&h, &c, &mut out, u, v, |d| single(d, &parts, hh - v, &mut seed));
        }
    }
    if out.is_empty() {
        return Err(format!("{name}: nothing to lay here (is the host long enough?)"));
    }
    if out.len() > 3500 {
        return Err(format!("{name}: {} pieces; dress a shorter stretch (from_u, to_u)", out.len()));
    }
    Ok((out, mega))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wall() -> Piece {
        Piece { shape: Shape::Path, pts: vec![Vec3::new(0.0, 0.0, 0.0), Vec3::new(30.0, 0.0, 0.0)], size: Vec3::new(2.2, 8.0, 1.0), ..Default::default() }
    }

    /// Every dressing in the catalogue lays real pieces on a wall, on a round tower and on a block, in both types.
    #[test]
    fn every_dressing_builds_on_every_kind_of_host() {
        let tower = Piece { shape: Shape::Drum, pos: Vec3::new(0.0, 7.0, 0.0), size: Vec3::new(7.0, 14.0, 7.0), ..Default::default() };
        let block = Piece { pos: Vec3::new(0.0, 3.0, 0.0), size: Vec3::new(12.0, 6.0, 1.0), ..Default::default() };
        let all = names();
        let mut laid = 0;
        for n in &all {
            for host in [wall(), tower.clone(), block.clone()] {
                for ty in ["standard", "megalithic"] {
                    let (ps, mega) = make(&json!({"name": n, "type": ty}), Some(&host)).unwrap_or_else(|e| panic!("{n} on {:?}: {e}", host.shape));
                    assert!(mega == (ty == "megalithic") && !ps.is_empty(), "{n}");
                    for q in &ps {
                        assert!(q.pos.is_finite() && q.size.is_finite() && q.rot.is_finite() && q.pts.iter().all(|x| x.is_finite()), "{n}: {q:?}");
                    }
                    laid += ps.len();
                }
            }
        }
        eprintln!("DRESSINGS {} names, each standard and megalithic = {}; {laid} pieces laid in the test", all.len(), all.len() * 2);
        assert!(all.len() >= 200, "hundreds of dressings: {}", all.len());
        let mut sorted = all.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), all.len(), "no name twice");
        assert!(make(&json!({"name": "window.banana"}), Some(&wall())).is_err());
        assert!(make(&json!({"name": "dormer", "pos": [0, 5, 0]}), None).is_ok(), "a roof dressing needs no host");
    }

    /// A door dressing owns its hole: the wall stops a body, the dressed wall lets it through; a window does
    /// not let it through; a picked point lands the dressing where it was picked.
    #[test]
    fn a_door_opens_the_wall_and_a_window_does_not() {
        let w = wall();
        let walk = |ps: &[Piece]| (-12..=12).map(|i| Vec3::new(15.0, 0.05, i as f32 * 0.25)).find(|c| capsule_hits(ps, *c, 0.3, 1.8));
        assert!(walk(&prepare(&[w.clone()])).is_some(), "the bare wall stops him");
        for name in ["door.round.frame.single", "door.pointed.orders.double", "door.flat.columns.single", "door.segmental.pediment.portal"] {
            let mut ps = vec![w.clone()];
            ps.extend(make(&json!({"name": name, "u": 15.0}), Some(&w)).unwrap().0);
            assert_eq!(walk(&prepare(&ps)), None, "{name}: he walks through");
        }
        let mut ps = vec![w.clone()];
        ps.extend(make(&json!({"name": "window.pointed.2.hood", "u": 15.0}), Some(&w)).unwrap().0);
        assert!(walk(&prepare(&ps)).is_some(), "a window is not a door");
        // a blind arcade laid after a door leaves the door's span alone; battlements over the door do not
        let door = make(&json!({"name": "door.round.frame.double", "u": 15.0}), Some(&w)).unwrap().0;
        let niches = |cuts: &[Piece]| make_with(&json!({"name": "arcade.blind.round"}), Some(&w), cuts).unwrap().0.into_iter().filter(|q| q.cut).collect::<Vec<_>>();
        let (bare, kept) = (niches(&[]), niches(&door));
        assert!(bare.iter().any(|q| (q.pos.x - 15.0).abs() < 1.0), "with no door there is a niche at 15 m");
        assert!(kept.len() < bare.len() && kept.len() + 6 > bare.len() && !kept.iter().any(|q| (q.pos.x - 15.0).abs() < 1.5), "{} of {} niches kept", kept.len(), bare.len());
        let tops = |cuts: &[Piece]| make_with(&json!({"name": "battlement.square"}), Some(&w), cuts).unwrap().0.len();
        assert_eq!(tops(&[]), tops(&door), "the battlements run on over the door");
        // picked on the far face, 22 m along and 3 m up: that is where it goes, on that face
        let (ps, _) = make(&json!({"name": "sconce", "at": [22.0, 3.0, -1.1]}), Some(&w)).unwrap();
        let mid = ps.iter().map(|q| q.pos).sum::<Vec3>() / ps.len() as f32;
        assert!((mid.x - 22.0).abs() < 0.3 && (mid.y - 3.1).abs() < 0.4 && mid.z < -1.0, "the sconce sits where it was picked: {mid}");
        // megalithic by the host: a wall 14 m thick gets a giant door without being told
        let big = Piece { shape: Shape::Path, pts: vec![Vec3::ZERO, Vec3::new(120.0, 0.0, 0.0)], size: Vec3::new(14.0, 60.0, 1.0), ..Default::default() };
        let (ps, mega) = make(&json!({"name": "door.round.plain.single"}), Some(&big)).unwrap();
        assert!(mega && ps[0].size.y > 12.0, "a door 13 m high in a megalithic wall: {}", ps[0].size.y);
    }
}
