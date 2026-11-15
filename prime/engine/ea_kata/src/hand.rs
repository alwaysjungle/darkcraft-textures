//! A hand that closes on things. It works on a whole `HandSpec`, never on single bones.
//!
//! Public items, in plain words:
//! - `Surface`: a simple solid in hand rest space that a hand can close on: `Cylinder { a, b, r }` (flat
//!   ends), `Capsule { a, b, r }` (round ends), `Box { c, half, rot }` (centre, half sizes, its turn) and
//!   `Ball { c, r }`. `distance(p)` is negative inside, `normal(p)` points out of it, `check()` says what
//!   is wrong with one. `Surface::handle(spec, r, len)`, `Surface::ball_in(spec, r)` and
//!   `Surface::block_in(spec, thick, deep, wide)` put a prop in a hand at the natural grip.
//! - `Intent { grip, form, tension, lag, order, close_frames, release }`: what the hand should do.
//!   `Intent::grip(surface)`, `Intent::form("fist")`, `Intent::release()` and `Intent::default()` (the
//!   relaxed hand) fill in the usual numbers: tension 0.5, lag 1 frame, pinky first, 10 frames.
//!   `Order::PinkyFirst | IndexFirst`: which finger starts.
//! - `HandSolver::new(spec)` starts in the relaxed cascade; `spec()` gives the hand back. `set(intent)`
//!   gives it a new intent and returns Err, in words, for an intent it cannot take (the same intent again
//!   changes nothing; the same grip with a surface that only moved, the same size and under 3 cm from
//!   where it was, keeps the clock running: a sliding prop may be set every frame, at about 5 ms a time).
//!   `step(dt)` moves time on by `dt` seconds (a frame is 1/60 s) and gives the `HandPose`. `pose()` is the
//!   pose now, `report()` the `HandReport`, `holds(mass, accel)` the force balance as a `Hold`,
//!   `carry(mass, accel)` sets the load that `report()` judges (1 kg at rest until told), `done()` is true
//!   when the hand has arrived. The field `friction` overrides the pads' friction (0.6 to 0.9).
//! - `HandReport { intent, state, contacts, arch, tendon, grip_force, holds, slip_margin }`: `state` is a
//!   `State` (`Closing`, `Holding`, `Opening`, `Free`; `name()` gives the kit's word); `contacts` are
//!   `Touch { digit, joint, depth, at, normal }` (the piece of the digit that follows that joint); `arch`
//!   is the palm's cupping in degrees (the most turned palm bone); `tendon[digit]` is 0..1: how much of
//!   that finger's curl its neighbours hold it to; `grip_force` is newtons.
//! - `bends(spec, pose)`: every joint's [bend, spread] in radians. `tendons(spec, wanted)`: the nearest
//!   pose the tendons allow (the end joint cannot bend without the middle joint; a curling ring or little
//!   finger takes its neighbours along).
//!
//! HOW IT WORKS
//! - A grip is solved when the intent is set: every palm bone cups toward the surface until it meets it;
//!   every finger starts open and curls in small steps (knuckle, middle joint, and the end joint following
//!   the middle joint) until a piece meets the surface; that joint stops and the joints beyond it go on;
//!   where an outer piece is in the way the next joint gives so the inner piece can still reach the
//!   surface. An end joint that met nothing goes back to where its middle joint lets it be. Then the
//!   thumb: lifted off the palm by five different amounts, it folds across from each until it meets the
//!   surface or a finger, and the fold that ends best on the surface opposite the fingers is kept.
//!   The grip found does not depend on where the hand was. Pads sink in by 2 mm times `tension`.
//! - The palm's arch on a handle comes from where the handle lies: `Surface::handle` lays it in the cup
//!   of a closed hand (deeper for a thin handle), and the palm bones find it there by touch. A surface
//!   laid flat on the open palm leaves the palm bones no room, and the arch stays small.
//! - Frames play that grip back: each finger moves from where it was to its place, eased in and out,
//!   starting `lag` frames after the finger before it; inside a finger each joint starts a little after
//!   the one before it. Every frame the fingers are held out of the surface and out of each other, and a
//!   finger that falls too far behind its neighbour is taken along by the tendons (it runs ahead of its
//!   own clock). A finger that is already inside the surface when the intent is set (a prop that appeared
//!   in a resting hand) is let out of it over 4 frames, eased, not in one jump; after that nothing is
//!   inside, however the surface is moved.
//! - Fingers that would pass through each other are kept apart by the spread of the two: a straight
//!   finger moves aside, a curled one rolls its folded part aside, by 8 degrees at most. In a tight fist
//!   about a tenth of a millimetre of overlap can be left where no turn helps. The thumb gives way to the
//!   fingers (off the palm first, then back).
//! - With no grip, `form` is one of `anat`'s named shapes, passed through the tendon rules; with neither,
//!   and on release, the hand goes to the relaxed cascade. It is never flat unless `open` is asked for.
//!
//! CONVENTIONS
//! - Everything is in hand rest space (see `spec.rs`), metres and radians. A joint's turn is bend first,
//!   then spread, as in `anat`. A piece ("segment") is the rod from a joint to the next joint or the tip,
//!   with the joint's `r` as its half thickness.
//! - Finger order when closing: the chosen order, the thumb last. When opening: the thumb first.
use crate::anat;
use crate::geom::*;
use crate::spec::*;

/// Frames in a second
const FPS: f64 = 60.0;
/// A pad sinks at most this far into the surface (at tension 1), metres
const PRESS: f64 = 0.002;
/// The whole grip force of a 0.19 m hand at tension 1, newtons
const GRIP_N: f64 = 400.0;
const REF_HAND: f64 = 0.19;
/// A piece closer to the surface than this counts as touching, metres
const TOUCH: f64 = 0.0005;
/// The size of one step of the closing march, radians
const STEP: f64 = 0.03;
/// How fast the knuckle, the middle joint and the end joint turn against each other
const RATE: [f64; 3] = [1.0, 1.15, 1.05];
/// The end joint bends this much per radian of the middle joint
const TIE: f64 = 0.70;
/// ...and may be this far ahead of that before the tendon stops it, radians
const TIE_SLACK: f64 = 0.10;
/// The open finger the closing starts from: the knuckle a little back
const OPEN_KNUCKLE: f64 = -0.05;
/// Fingers that would pass through each other are turned aside at the knuckle by at most this much
/// (radians, 8 degrees), a third of a degree at a time
const ROLL: f64 = 0.14;
const ROLL_STEP: f64 = 0.006;
/// Frames a digit takes to come out of a surface it was inside when the intent was set
const SINK_FRAMES: f64 = 4.0;
/// (puller, pulled, how far the puller's curl may lead, radians): 2 middle, 3 ring, 4 little finger.
/// The index finger is free.
const PULLS: [(usize, usize, f64); 4] = [(3, 2, 1.1), (3, 4, 0.6), (4, 3, 0.7), (2, 3, 1.2)];
const NAMES: [&str; 5] = ["thumb", "index", "middle", "ring", "pinky"];

/// A simple solid placed in hand rest space that a hand can close on
#[derive(Clone, Debug, PartialEq)]
pub enum Surface {
    /// A rod with flat ends from `a` to `b`, radius `r` (a handle, a rail)
    Cylinder { a: V3, b: V3, r: f64 },
    /// A rod with round ends from `a` to `b`, radius `r`
    Capsule { a: V3, b: V3, r: f64 },
    /// A box: its centre, its half sizes along its own axes, and the turn that stands it in the hand
    Box { c: V3, half: V3, rot: Q4 },
    /// A ball
    Ball { c: V3, r: f64 },
}

impl Surface {
    /// How far `p` is from the surface, metres: negative inside
    pub fn distance(&self, p: V3) -> f64 {
        match self {
            Surface::Ball { c, r } => dist(p, *c) - r,
            Surface::Capsule { a, b, r } => dist(p, nearest_on(*a, *b, p)) - r,
            Surface::Cylinder { a, b, r } => {
                let axis = sub(*b, *a);
                let h = len(axis);
                if h < 1e-12 {
                    return dist(p, *a) - r;
                }
                let n = scale(axis, 1.0 / h);
                let rel = sub(p, *a);
                let along = dot(rel, n);
                // past the round wall, and past a flat end
                let side = len(sub(rel, scale(n, along))) - r;
                let cap = (-along).max(along - h);
                if side <= 0.0 && cap <= 0.0 { side.max(cap) } else { (side.max(0.0).powi(2) + cap.max(0.0).powi(2)).sqrt() }
            }
            Surface::Box { c, half, rot } => {
                let q = qrot(qconj(qnorm(*rot)), sub(p, *c));
                let d = [q[0].abs() - half[0], q[1].abs() - half[1], q[2].abs() - half[2]];
                let out = len([d[0].max(0.0), d[1].max(0.0), d[2].max(0.0)]);
                if out > 0.0 { out } else { d[0].max(d[1]).max(d[2]) }
            }
        }
    }

    /// The way out of the surface at (or near) `p`: unit length. Up, where no way out can be told (the
    /// very middle of a ball).
    pub fn normal(&self, p: V3) -> V3 {
        let h = 1e-6;
        let mut g = ZERO;
        for i in 0..3 {
            let mut e = ZERO;
            e[i] = h;
            g[i] = self.distance(add(p, e)) - self.distance(sub(p, e));
        }
        let n = unit(g);
        if len(n) < 0.5 { Y } else { n }
    }

    /// Says what is wrong with a surface, or Ok
    pub fn check(&self) -> Result<(), String> {
        let fin = |v: &[f64]| v.iter().all(|x| x.is_finite());
        match self {
            Surface::Cylinder { a, b, r } | Surface::Capsule { a, b, r } => {
                if !fin(a) || !fin(b) || !r.is_finite() {
                    return Err("the grip surface has a number that is not a number: give its two ends and its radius in metres".into());
                }
                if *r <= 0.0 {
                    return Err(format!("the grip surface's radius is {r}: give a radius above 0, in metres (a sword handle is about 0.016)"));
                }
                if matches!(self, Surface::Cylinder { .. }) && dist(*a, *b) < 1e-9 {
                    return Err("the cylinder's two ends are the same point: give it a length, or use a ball".into());
                }
            }
            Surface::Ball { c, r } => {
                if !fin(c) || !r.is_finite() {
                    return Err("the ball has a number that is not a number: give its centre and its radius in metres".into());
                }
                if *r <= 0.0 {
                    return Err(format!("the ball's radius is {r}: give a radius above 0, in metres"));
                }
            }
            Surface::Box { c, half, rot } => {
                if !fin(c) || !fin(half) || !fin(rot) {
                    return Err("the box has a number that is not a number: give its centre, half sizes and turn".into());
                }
                if half.iter().any(|x| *x <= 0.0) {
                    return Err(format!("the box's half sizes are {half:?}: each must be above 0, in metres"));
                }
                if rot.iter().map(|x| x * x).sum::<f64>() < 1e-12 {
                    return Err("the box's turn is all zeros: use [0, 0, 0, 1] for a box that is not turned".into());
                }
            }
        }
        Ok(())
    }

    /// A handle (cylinder of radius `r`, length `len`) where a closed hand holds it, the natural grip: on
    /// the palm a little behind the knuckles (0.3 of the first finger bone), from under the index finger's
    /// knuckle to under the little finger's, so it runs slanted across the palm as a hammer's handle does.
    /// A closed hand's palm is cupped, so the handle lies in that cup: the palm bones are taken as turned
    /// by 0.7 of their range (as `anat`'s fist has them) times how far the fingers can close on a handle
    /// this thick (the first bone laid on it, then the second: plain geometry of the foremost finger).
    /// A thin handle therefore lies deeper in the cup than a thick one.
    pub fn handle(spec: &HandSpec, r: f64, len: f64) -> Surface {
        let lay = Lay::of(spec);
        let n = unit(spec.normal);
        let back = 0.3 * lay.l1;
        // how far the foremost finger closes on it: the knuckle turns until the first bone lies on the handle,
        // the middle joint until the second bone does (or as far as it goes)
        let (u0, v0) = (-back, lay.rp + r);
        let far = (u0 * u0 + v0 * v0).sqrt().max(1e-9);
        let knuckle = back.atan2(v0) + clampf((r + lay.r1) / far, -1.0, 1.0).acos();
        let touch = u0 * knuckle.cos() + v0 * knuckle.sin();
        let middle = (2.0 * ((lay.l1 - touch).max(0.0) / (r + lay.r1).max(1e-9)).atan()).min(1.745);
        let closed = clampf((knuckle + middle) / 3.316, 0.0, 1.0);
        // over each finger: how far across the palm, the point the handle's middle line passes through, the
        // two ends of the (cupped) palm bone and half its thickness
        let mut over: Vec<(f64, V3, V3, V3, f64)> = Vec::new();
        for dg in spec.digits.iter().filter(|d| d.name != "thumb" && !d.joints.is_empty()) {
            let has_palm = dg.palm_bone && dg.joints.len() > 1;
            let knuckle_at = dg.joints[if has_palm { 1 } else { 0 }].at;
            let (base, q, rp) = if has_palm {
                let j = &dg.joints[0];
                (j.at, qaxis(j.flex, 0.7 * j.flex_range[1].max(0.0) * closed), j.r)
            } else {
                (sub(knuckle_at, scale(lay.down, 2.0 * back)), IDENT, 1.25 * dg.joints[0].r)
            };
            let end = add(base, qrot(q, sub(knuckle_at, base)));
            let p = add(sub(end, scale(unit(sub(end, base)), back)), scale(qrot(q, n), rp + r));
            over.push((dot(p, spec.across), p, base, end, rp));
        }
        let ends = (over.iter().copied().reduce(|a, b| if b.0 > a.0 { b } else { a }), over.iter().copied().reduce(|a, b| if b.0 < a.0 { b } else { a }));
        let (Some(first), Some(last)) = ends else {
            // a hand without fingers: across the palm
            let c = add(lay.mid, scale(n, lay.rp + r));
            return Surface::Cylinder { a: sub(c, scale(spec.across, 0.5 * len)), b: add(c, scale(spec.across, 0.5 * len)), r };
        };
        let span = first.0 - last.0;
        let e = if span.abs() > 1e-9 { unit(sub(first.1, last.1)) } else { unit(spec.across) };
        let mean = over.iter().map(|o| o.0).sum::<f64>() / over.len() as f64;
        let c = if span.abs() > 1e-9 { lerp(last.1, first.1, (mean - last.0) / span) } else { first.1 };
        let (a, b) = (sub(c, scale(e, 0.5 * len)), add(c, scale(e, 0.5 * len)));
        // never inside the palm: lifted off the palm bone it would be deepest in
        let deepest = over.iter().map(|o| o.4 + r - seg_seg(a, b, o.2, o.3).0).fold(0.0, f64::max);
        Surface::Cylinder { a: add(a, scale(n, deepest)), b: add(b, scale(n, deepest)), r }
    }

    /// A ball of radius `r` resting on the palm just behind the knuckles, under the middle of the fingers
    pub fn ball_in(spec: &HandSpec, r: f64) -> Surface {
        let lay = Lay::of(spec);
        Surface::Ball { c: add(add(lay.mid, scale(spec.normal, lay.rp + r)), scale(lay.down, -0.3 * r)), r }
    }

    /// A block lying on the palm with its far edge in the crook of the fingers, so the fingers close over
    /// that edge: `thick` out of the palm, `deep` back toward the wrist, `wide` across the palm
    pub fn block_in(spec: &HandSpec, thick: f64, deep: f64, wide: f64) -> Surface {
        let lay = Lay::of(spec);
        let edge = (lay.l1 - 1.2 * lay.r1).max(0.5 * lay.l1);
        let c = add(add(lay.mid, scale(spec.normal, lay.rp + 0.5 * thick)), scale(lay.down, edge - 0.5 * deep));
        // the box's own x is out of the palm, its y runs down the fingers
        let q1 = qbetween(X, spec.normal);
        let y1 = qrot(q1, Y);
        let n = unit(spec.normal);
        let turn = dot(cross(y1, lay.down), n).atan2(dot(y1, lay.down));
        Surface::Box { c, half: [0.5 * thick, 0.5 * deep, 0.5 * wide], rot: qnorm(qmul(qaxis(n, turn), q1)) }
    }
}

/// True when `new` is `old` moved a little (the same kind and size, under 3 cm and a small turn away): a
/// prop that slid in the hand, not another prop
fn only_moved(new: &Surface, old: &Surface) -> bool {
    let close = |a: &V3, b: &V3| dist(*a, *b) < 0.03;
    match (new, old) {
        (Surface::Cylinder { a, b, r }, Surface::Cylinder { a: a0, b: b0, r: r0 }) | (Surface::Capsule { a, b, r }, Surface::Capsule { a: a0, b: b0, r: r0 }) => {
            close(a, a0) && close(b, b0) && (r - r0).abs() < 1e-9
        }
        (Surface::Ball { c, r }, Surface::Ball { c: c0, r: r0 }) => close(c, c0) && (r - r0).abs() < 1e-9,
        (Surface::Box { c, half, rot }, Surface::Box { c: c0, half: h0, rot: q0 }) => close(c, c0) && dist(*half, *h0) < 1e-9 && qangle(qnorm(*rot), qnorm(*q0)) < 0.3,
        _ => false,
    }
}

/// Where things lie in a hand: what the natural grips are placed by
struct Lay {
    /// Under the foremost knuckle, at the middle of the fingers across the palm (in the plane of the knuckles)
    mid: V3,
    /// Down the fingers (unit, square to the palm's normal)
    down: V3,
    /// Half the palm's thickness at the knuckles
    rp: f64,
    /// Half the thickness and the length of the first finger bone
    r1: f64,
    l1: f64,
}

impl Lay {
    fn of(spec: &HandSpec) -> Lay {
        let n = unit(spec.normal);
        let mut sum = ZERO;
        let mut knuckles: Vec<(V3, f64, f64, f64)> = Vec::new();
        for dg in spec.digits.iter().filter(|d| d.name != "thumb" && !d.joints.is_empty()) {
            let k = if dg.palm_bone && dg.joints.len() > 1 { 1 } else { 0 };
            let at = dg.joints[k].at;
            let next = dg.joints.get(k + 1).map(|j| j.at).unwrap_or(dg.tip);
            sum = add(sum, sub(dg.tip, at));
            let rp = if k == 1 { dg.joints[0].r } else { 1.25 * dg.joints[k].r };
            knuckles.push((at, rp, dg.joints[k].r, dist(at, next)));
        }
        let down = unit(sub(sum, scale(n, dot(sum, n))));
        let Some(first) = knuckles.iter().copied().reduce(|a, b| if dot(b.0, down) > dot(a.0, down) { b } else { a }) else {
            // a hand without fingers: lay things at the palm
            return Lay { mid: spec.palm, down, rp: 0.06 * spec.length, r1: 0.047 * spec.length, l1: 0.25 * spec.length };
        };
        let across = knuckles.iter().map(|k| dot(k.0, spec.across)).sum::<f64>() / knuckles.len() as f64;
        let mid = add(first.0, scale(spec.across, across - dot(first.0, spec.across)));
        Lay { mid, down, rp: first.1, r1: first.2, l1: first.3 }
    }
}

/// `v` held between `lo` and `hi`; never panics (a range the wrong way round leaves `v` alone)
fn clampf(v: f64, lo: f64, hi: f64) -> f64 {
    if lo <= hi { v.max(lo).min(hi) } else { v }
}

/// 0 to 1 with no speed at either end
fn ease(x: f64) -> f64 {
    let x = clampf(x, 0.0, 1.0);
    x * x * x * (x * (6.0 * x - 15.0) + 10.0)
}

/// The point of the piece a..b nearest to `p`
fn nearest_on(a: V3, b: V3, p: V3) -> V3 {
    let ab = sub(b, a);
    let l2 = dot(ab, ab);
    if l2 < 1e-18 {
        return a;
    }
    lerp(a, b, clampf(dot(sub(p, a), ab) / l2, 0.0, 1.0))
}

/// The least distance between the pieces p1..q1 and p2..q2, and the point of the first where it is
fn seg_seg(p1: V3, q1: V3, p2: V3, q2: V3) -> (f64, V3) {
    let (d1, d2, r) = (sub(q1, p1), sub(q2, p2), sub(p1, p2));
    let (a, e, f) = (dot(d1, d1), dot(d2, d2), dot(d2, r));
    let (s, t);
    if a < 1e-18 && e < 1e-18 {
        return (len(r), p1);
    }
    if a < 1e-18 {
        s = 0.0;
        t = clampf(f / e, 0.0, 1.0);
    } else {
        let c = dot(d1, r);
        if e < 1e-18 {
            t = 0.0;
            s = clampf(-c / a, 0.0, 1.0);
        } else {
            let b = dot(d1, d2);
            let den = a * e - b * b;
            let s0 = if den > 1e-18 { clampf((b * f - c * e) / den, 0.0, 1.0) } else { 0.0 };
            let t0 = (b * s0 + f) / e;
            if t0 < 0.0 {
                t = 0.0;
                s = clampf(-c / a, 0.0, 1.0);
            } else if t0 > 1.0 {
                t = 1.0;
                s = clampf((b - c) / a, 0.0, 1.0);
            } else {
                t = t0;
                s = s0;
            }
        }
    }
    let on1 = add(p1, scale(d1, s));
    (dist(on1, add(p2, scale(d2, t))), on1)
}

/// How far the nearest point of the piece a..b is from the surface (negative inside), and that point
fn reach(s: &Surface, a: V3, b: V3) -> (f64, V3) {
    match s {
        Surface::Ball { c, r } => {
            let p = nearest_on(a, b, *c);
            (dist(p, *c) - r, p)
        }
        Surface::Capsule { a: p, b: q, r } => {
            let (d, on) = seg_seg(a, b, *p, *q);
            (d - r, on)
        }
        _ => {
            // the distance to a solid without dents has one lowest place along a straight piece: close in on it
            let f = |t: f64| s.distance(lerp(a, b, t));
            let g = 0.618_033_988_749_895;
            let (mut lo, mut hi) = (0.0, 1.0);
            let (mut x1, mut x2) = (hi - g * (hi - lo), lo + g * (hi - lo));
            let (mut f1, mut f2) = (f(x1), f(x2));
            for _ in 0..16 {
                if f1 < f2 {
                    hi = x2;
                    x2 = x1;
                    f2 = f1;
                    x1 = hi - g * (hi - lo);
                    f1 = f(x1);
                } else {
                    lo = x1;
                    x1 = x2;
                    f1 = f2;
                    x2 = lo + g * (hi - lo);
                    f2 = f(x2);
                }
            }
            let mut best = if f1 < f2 { (f1, x1) } else { (f2, x2) };
            for end in [0.0, 1.0] {
                let v = f(end);
                if v < best.0 {
                    best = (v, end);
                }
            }
            (best.0, lerp(a, b, best.1))
        }
    }
}

/// Which finger starts closing (the others follow, `lag` frames apart; the thumb comes last)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    PinkyFirst,
    IndexFirst,
}

/// What the hand should do
#[derive(Clone, Debug, PartialEq)]
pub struct Intent {
    /// Close on this surface (hand rest space). With `release`: open, but stay out of it
    pub grip: Option<Surface>,
    /// Without a grip: one of `anat`'s shapes (relaxed, open, spread, fist, point, pinch, hook, knife, cup)
    pub form: Option<String>,
    /// 0..1, how hard: how far the pads sink in, the grip force, how far the palm cups
    pub tension: f64,
    /// Frames between one finger starting and the next
    pub lag: f64,
    pub order: Order,
    /// Frames the whole closing (or opening) takes. Lags that leave a finger less than half of it make
    /// the whole take longer instead: no finger moves faster than in half of `close_frames`
    pub close_frames: f64,
    /// Let go: open to the relaxed cascade
    pub release: bool,
}

impl Default for Intent {
    /// No grip and no shape: the relaxed hand
    fn default() -> Intent {
        Intent { grip: None, form: None, tension: 0.5, lag: 1.0, order: Order::PinkyFirst, close_frames: 10.0, release: false }
    }
}

impl Intent {
    /// Close on a surface, with the usual numbers
    pub fn grip(surface: Surface) -> Intent {
        Intent { grip: Some(surface), ..Intent::default() }
    }

    /// Take one of `anat`'s named shapes, with the usual numbers
    pub fn form(name: &str) -> Intent {
        Intent { form: Some(name.to_string()), ..Intent::default() }
    }

    /// Let go
    pub fn release() -> Intent {
        Intent { release: true, ..Intent::default() }
    }
}

/// Where the hand is with its intent
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// On its way to a grip or a shape
    Closing,
    /// Arrived at a grip or a shape
    Holding,
    /// On its way to the relaxed hand
    Opening,
    /// Relaxed and at rest
    Free,
}

impl State {
    /// The kit's word: "closing", "holding", "opening" or "free"
    pub fn name(self) -> &'static str {
        match self {
            State::Closing => "closing",
            State::Holding => "holding",
            State::Opening => "opening",
            State::Free => "free",
        }
    }
}

/// One place where the hand touches the surface
#[derive(Clone, Debug, PartialEq)]
pub struct Touch {
    /// Which digit of the `HandSpec`
    pub digit: usize,
    /// Which joint of that digit: the piece that touches is the one that follows it
    pub joint: usize,
    /// How far the pad is pressed in, metres (0 when it only touches)
    pub depth: f64,
    /// Where on the surface (hand rest space)
    pub at: V3,
    /// The way out of the surface there (unit)
    pub normal: V3,
}

/// What the hand is doing, for `hand-state`
#[derive(Clone, Debug, PartialEq)]
pub struct HandReport {
    /// "grip", "form", "release" or "relaxed"
    pub intent: &'static str,
    pub state: State,
    pub contacts: Vec<Touch>,
    /// How far the palm is cupped, degrees: the turn of its most turned palm bone
    pub arch: f64,
    /// Per digit of the `HandSpec`, 0..1: how much of the finger's curl its neighbours hold it to
    /// (0 = it could open by itself, 1 = it only curls because they do)
    pub tendon: Vec<f64>,
    /// Newtons the fingers squeeze with (0 when nothing is touched)
    pub grip_force: f64,
    /// Can the grip carry the load given to `carry` (1 kg at rest until told)?
    pub holds: bool,
    /// What it can hold divided by what it must
    pub slip_margin: f64,
}

/// A force balance over the contacts
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hold {
    pub holds: bool,
    /// `can / must` (999 when there is nothing to carry)
    pub margin: f64,
    /// The friction the contacts can give, newtons
    pub can: f64,
    /// The prop's weight plus what its acceleration asks, newtons
    pub must: f64,
}

/// One [bend, spread] per joint per digit, radians
type Angles = Vec<Vec<[f64; 2]>>;

/// A digit as the solver sees it
#[derive(Clone, Debug)]
struct Finger {
    /// Which digit of the spec
    d: usize,
    /// 0 thumb, 1 index, 2 middle, 3 ring, 4 little finger, 5 a name KATA does not know
    kind: usize,
    /// Its palm bone's joint, when it has one
    palm: Option<usize>,
    /// Knuckle, middle joint, end joint (as many as it has, three at most)
    chain: Vec<usize>,
}

/// The joint number of the kit in a joint's role ("digit.index.2.L" is 2), or its place in the digit
fn joint_no(dg: &Digit, k: usize) -> usize {
    let named = dg.joints[k].name.split('.').nth(2).and_then(|s| s.parse::<usize>().ok()).filter(|n| *n < 4);
    named.unwrap_or((k + if dg.palm_bone { 0 } else { 1 }).min(3))
}

/// A joint's turn for a bend and a spread: bend first, then spread (as `anat` does it)
fn turn(j: &HandJoint, a: [f64; 2]) -> Q4 {
    let b = if len(j.flex) > 0.5 { qaxis(j.flex, a[0]) } else { IDENT };
    if len(j.spread) > 0.5 { qmul(qaxis(j.spread, a[1]), b) } else { b }
}

/// A joint's [bend, spread] read back from its turn
fn split_turn(j: &HandJoint, q: Q4) -> [f64; 2] {
    if len(j.flex) < 0.5 {
        return [0.0, 0.0];
    }
    let fl = unit(j.flex);
    let bend = hinge_angle(fl, qnorm(q));
    if len(j.spread) < 0.5 {
        return [bend, 0.0];
    }
    let rest = qlog(qmul(qnorm(q), qconj(qaxis(fl, bend))));
    [bend, dot(rest, unit(j.spread))]
}

/// Where a digit's joints and then its tip are for these angles (hand rest space)
fn points(dg: &Digit, ang: &[[f64; 2]]) -> Vec<V3> {
    let mut out = Vec::with_capacity(dg.joints.len() + 1);
    let Some(first) = dg.joints.first() else { return vec![dg.tip] };
    let (mut q, mut at) = (IDENT, first.at);
    for (k, j) in dg.joints.iter().enumerate() {
        out.push(at);
        q = qnorm(qmul(q, turn(j, ang.get(k).copied().unwrap_or([0.0, 0.0]))));
        let next = dg.joints.get(k + 1).map(|x| x.at).unwrap_or(dg.tip);
        at = add(at, qrot(q, sub(next, j.at)));
    }
    out.push(at);
    out
}

/// Every joint's [bend, spread] in a pose, radians: `[digit][joint]`. Bend is positive toward the palm,
/// spread positive away from the middle finger (the thumb: off the palm), as in `anat`.
pub fn bends(spec: &HandSpec, pose: &HandPose) -> Vec<Vec<[f64; 2]>> {
    spec.digits
        .iter()
        .enumerate()
        .map(|(d, dg)| {
            dg.joints
                .iter()
                .enumerate()
                .map(|(k, j)| split_turn(j, pose.rot.get(d).and_then(|r| r.get(k)).copied().unwrap_or(IDENT)))
                .collect()
        })
        .collect()
}

/// What a digit must stay out of
struct Block<'a> {
    surface: Option<&'a Surface>,
    /// A pad may sink this far into the surface
    allow: f64,
    /// Other fingers' pieces (two ends and half thickness)
    caps: &'a [(V3, V3, f64)],
    /// Room given away for rounding, so a pose that just touches is left alone
    slack: f64,
}

impl Block<'_> {
    /// The room around a piece: 0 or more is free
    fn room(&self, a: V3, b: V3, r: f64) -> f64 {
        let mut m = f64::INFINITY;
        if let Some(s) = self.surface {
            m = reach(s, a, b).0 - r + self.allow;
        }
        for (p, q, rc) in self.caps {
            m = m.min(seg_seg(a, b, *p, *q).0 - r - rc);
        }
        m + self.slack
    }
}

/// The least room around the digit's pieces from joint `from` outward (`only`: that one piece alone)
fn room_from(dg: &Digit, ang: &[[f64; 2]], from: usize, only: bool, ob: &Block) -> f64 {
    let pts = points(dg, ang);
    let last = if only { (from + 1).min(dg.joints.len()) } else { dg.joints.len() };
    let mut m = f64::INFINITY;
    for k in from..last {
        m = m.min(ob.room(pts[k], pts[k + 1], dg.joints[k].r));
    }
    m
}

/// Turns one angle of joint `k` (`c`: 0 bend, 1 spread) toward `target` by at most `step` and stops where
/// a piece would go into something. Says how far it got.
fn advance(dg: &Digit, ang: &mut [[f64; 2]], k: usize, c: usize, target: f64, step: f64, only: bool, ob: &Block) -> f64 {
    let from = ang[k][c];
    let want = clampf(target - from, -step, step);
    if want.abs() < 1e-9 {
        return 0.0;
    }
    ang[k][c] = from + want;
    if room_from(dg, ang, k, only, ob) >= 0.0 {
        return want.abs();
    }
    let (mut ok, mut bad) = (0.0, 1.0);
    for _ in 0..10 {
        let mid = 0.5 * (ok + bad);
        ang[k][c] = from + want * mid;
        if room_from(dg, ang, k, only, ob) >= 0.0 {
            ok = mid;
        } else {
            bad = mid;
        }
    }
    ang[k][c] = from + want * ok;
    (want * ok).abs()
}

/// Moves one angle of joint `j` toward `target` (its open end) just far enough to free piece `piece`.
/// True when the piece is free; otherwise the angle is left at its open end.
fn back_off(dg: &Digit, ang: &mut [[f64; 2]], j: usize, c: usize, target: f64, piece: usize, ob: &Block) -> bool {
    let from = ang[j][c];
    if (target - from).abs() < 1e-9 {
        return false;
    }
    ang[j][c] = target;
    if room_from(dg, ang, piece, true, ob) < 0.0 {
        return false;
    }
    let (mut bad, mut ok) = (0.0, 1.0);
    for _ in 0..12 {
        let mid = 0.5 * (bad + ok);
        ang[j][c] = from + (target - from) * mid;
        if room_from(dg, ang, piece, true, ob) >= 0.0 {
            ok = mid;
        } else {
            bad = mid;
        }
    }
    ang[j][c] = from + (target - from) * ok;
    true
}

/// Opens a digit just far enough that none of its pieces is inside anything: each piece that is, by its
/// own joint first and then by the joints before it. The thumb is first lifted off the palm.
fn relieve(dg: &Digit, f: &Finger, ang: &mut [[f64; 2]], ob: &Block) {
    let base = if f.kind == 0 { f.chain.first().copied() } else { None };
    for k in 0..dg.joints.len() {
        if room_from(dg, ang, k, true, ob) >= 0.0 {
            continue;
        }
        // the ways this piece can give, as (joint, bend or spread, its open end): the thumb at its base
        // first (off the palm, then back), a finger by the piece's own joint and then the joints before it
        let mut ways: Vec<(usize, usize, f64)> = Vec::new();
        if let Some(b) = base.filter(|b| *b <= k) {
            if len(dg.joints[b].spread) > 0.5 {
                ways.push((b, 1, dg.joints[b].spread_range[1].max(ang[b][1])));
            }
            ways.push((b, 0, dg.joints[b].flex_range[0].min(ang[b][0])));
        }
        for j in (0..=k).rev() {
            if Some(j) != base {
                ways.push((j, 0, dg.joints[j].flex_range[0].min(ang[j][0])));
            }
        }
        for _ in 0..ways.len() {
            // the first way that frees the piece by itself is taken, by the least turn that does it
            let here = room_from(dg, ang, k, true, ob);
            let (mut freed, mut best): (bool, Option<(usize, f64)>) = (false, None);
            for (i, &(j, c, to)) in ways.iter().enumerate() {
                let was = ang[j][c];
                if (to - was).abs() < 1e-9 {
                    continue;
                }
                ang[j][c] = to;
                let room = room_from(dg, ang, k, true, ob);
                ang[j][c] = was;
                if room >= 0.0 {
                    freed = back_off(dg, ang, j, c, to, k, ob);
                    break;
                }
                if room > here + 1e-9 && best.is_none_or(|b| room > b.1) {
                    best = Some((i, room));
                }
            }
            if freed {
                break;
            }
            // no single way does: the one that helps most goes to its open end and the rest are tried again
            let Some((i, _)) = best else { break };
            let (j, c, to) = ways.remove(i);
            ang[j][c] = to;
        }
    }
}

/// The closing march of a finger: knuckle, middle joint and end joint turn in small steps; a joint stops
/// when its own piece meets something, and the joints beyond it go on. When a piece further out is in the
/// way, the next joint gives, so the inner piece can still come to the surface.
fn curl(dg: &Digit, f: &Finger, ang: &mut [[f64; 2]], ob: &Block) {
    let n = f.chain.len().min(3);
    let mut held = [false; 3];
    for _ in 0..600 {
        let mut moved = false;
        for i in 0..n {
            let k = f.chain[i];
            let mut inc = STEP * RATE[i];
            if i == 2 {
                // the end joint follows the middle joint for as long as the middle joint is free to turn
                let m = f.chain[1];
                if !held[1] && ang[m][0] < dg.joints[m].flex_range[1] - 1e-6 {
                    inc = inc.min(TIE * ang[m][0] - ang[k][0]);
                }
            }
            inc = inc.min(dg.joints[k].flex_range[1] - ang[k][0]);
            if inc < 1e-6 {
                continue;
            }
            let before = ang[k][0];
            ang[k][0] = before + inc;
            let pts = points(dg, ang);
            let own = ob.room(pts[k], pts[k + 1], dg.joints[k].r);
            let mut rest = f64::INFINITY;
            for s in k + 1..dg.joints.len() {
                rest = rest.min(ob.room(pts[s], pts[s + 1], dg.joints[s].r));
            }
            if own >= 0.0 && rest >= 0.0 {
                held[i] = false;
                moved = true;
                continue;
            }
            if own >= 0.0 && i + 1 < n {
                // a piece further out is in the way: the next joint gives (one, two, three or four times
                // as far as this one turns) so that this joint's own piece can still come to the surface
                let k2 = f.chain[i + 1];
                let b2 = ang[k2][0];
                let mut freed = false;
                for times in [1.0, 2.0, 3.0, 4.0] {
                    let give = (inc * times).min(b2 - dg.joints[k2].flex_range[0]);
                    if give < 1e-6 {
                        break;
                    }
                    ang[k2][0] = b2 - give;
                    if room_from(dg, ang, k, false, ob) >= 0.0 {
                        freed = true;
                        break;
                    }
                    if give < inc * times - 1e-9 {
                        break;
                    }
                }
                if freed {
                    held[i] = false;
                    moved = true;
                    continue;
                }
                ang[k2][0] = b2;
            }
            ang[k][0] = before;
            let got = advance(dg, ang, k, 0, before + inc, inc, false, ob);
            held[i] = true;
            if got > 1e-5 {
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
    // an end joint that went on alone and met nothing comes back to where its middle joint lets it be:
    // it bends without the middle joint only where the surface holds the middle joint back
    if n == 3 {
        let (m, e) = (f.chain[1], f.chain[2]);
        let tied = (TIE * ang[m][0].max(0.0) + TIE_SLACK).max(dg.joints[e].flex_range[0]);
        if ang[e][0] > tied {
            let pts = points(dg, ang);
            if ob.room(pts[e], pts[e + 1], dg.joints[e].r) - ob.allow - ob.slack > TOUCH {
                ang[e][0] = tied;
            }
        }
    }
}

/// The thumb's closing: it folds across until a piece meets something, then comes back toward the palm
/// until it meets something, then folds on as far as it still can
fn fold_thumb(dg: &Digit, f: &Finger, ang: &mut [[f64; 2]], ob: &Block) {
    let n = f.chain.len().min(3);
    // how far each joint folds when nothing stops it (about the thumb of a fist)
    let most = [0.55, 0.85, 1.15];
    let rate = [0.6, 1.0, 1.0];
    for round in 0..2 {
        for _ in 0..400 {
            let mut moved = 0.0;
            for i in 0..n {
                let k = f.chain[i];
                let to = dg.joints[k].flex_range[1].min(most[i]).max(ang[k][0]);
                moved += advance(dg, ang, k, 0, to, STEP * rate[i], false, ob);
            }
            if moved < 1e-5 {
                break;
            }
        }
        if round == 0 {
            if let Some(&k) = f.chain.first() {
                let j = &dg.joints[k];
                if len(j.spread) > 0.5 {
                    let to = j.spread_range[0].max(-0.12).min(ang[k][1]);
                    for _ in 0..60 {
                        if advance(dg, ang, k, 1, to, STEP, false, ob) < 1e-6 {
                            break;
                        }
                    }
                }
            }
        }
    }
}

/// What kind of intent the hand has
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Grip,
    Form,
    Release,
    Relaxed,
}

/// A hand that closes on things: see the top of this file
#[derive(Clone, Debug)]
pub struct HandSolver {
    spec: HandSpec,
    fingers: Vec<Finger>,
    intent: Intent,
    kind: Kind,
    /// Where each joint was when the intent was set, where it is going, and where it is now
    from: Angles,
    goal: Angles,
    now: Angles,
    /// Frames since the intent was set
    t: f64,
    /// Per digit: the frame it starts at
    start: Vec<f64>,
    /// Frames one finger takes, frames between the joints of a finger, and the frame all are done
    dur: f64,
    follow: f64,
    t_end: f64,
    /// Per digit: how far inside the surface it was when the intent was set (metres past what its pads
    /// may sink in), and where it would have been clear of it. It is let out to there over `SINK_FRAMES`
    /// frames instead of jumping out in one.
    sunk: Vec<f64>,
    clear: Angles,
    /// The load `report()` judges: kilograms and metres per second squared
    load: (f64, f64),
    /// The pads' friction, 0.6 to 0.9. `None`: 0.6 plus 0.3 times the tension (a harder press grips better)
    pub friction: Option<f64>,
}

impl HandSolver {
    /// A solver for this hand, resting in the relaxed cascade
    pub fn new(spec: HandSpec) -> HandSolver {
        let fingers = spec
            .digits
            .iter()
            .enumerate()
            .map(|(d, dg)| {
                let kind = NAMES.iter().position(|n| *n == dg.name).unwrap_or(5);
                let palm = (kind != 0 && dg.palm_bone && dg.joints.len() > 1).then_some(0);
                let first = if palm.is_some() { 1 } else { 0 };
                Finger { d, kind, palm, chain: (first..dg.joints.len()).take(3).collect() }
            })
            .collect();
        let n = spec.digits.len();
        let mut s = HandSolver {
            spec,
            fingers,
            intent: Intent::default(),
            kind: Kind::Relaxed,
            from: Vec::new(),
            goal: Vec::new(),
            now: Vec::new(),
            t: 0.0,
            start: vec![0.0; n],
            dur: 1.0,
            follow: 0.0,
            t_end: 0.0,
            sunk: vec![0.0; n],
            clear: Vec::new(),
            load: (1.0, 0.0),
            friction: None,
        };
        let relaxed = s.shape(&anat::SYNERGIES[0]);
        s.from = relaxed.clone();
        s.clear = relaxed.clone();
        s.goal = relaxed.clone();
        s.now = relaxed;
        s
    }

    /// The hand this solver works on
    pub fn spec(&self) -> &HandSpec {
        &self.spec
    }

    /// The first finger of this kind that has joints to curl
    fn by_kind(&self, kind: usize) -> Option<&Finger> {
        self.fingers.iter().find(|f| f.kind == kind && !f.chain.is_empty())
    }

    /// One of `anat`'s shapes as angles, each held inside its joint's range
    fn shape(&self, syn: &anat::Synergy) -> Angles {
        self.fingers
            .iter()
            .map(|f| {
                let dg = &self.spec.digits[f.d];
                (0..dg.joints.len())
                    .map(|k| {
                        if f.kind > 4 {
                            return [0.0, 0.0];
                        }
                        let j = &dg.joints[k];
                        let [b, s] = syn.angles[f.kind][joint_no(dg, k)];
                        [clampf(b, j.flex_range[0], j.flex_range[1]), if len(j.spread) > 0.5 { clampf(s, j.spread_range[0], j.spread_range[1]) } else { 0.0 }]
                    })
                    .collect()
            })
            .collect()
    }

    /// The pose for these angles
    fn pose_of(&self, a: &Angles) -> HandPose {
        HandPose { rot: self.spec.digits.iter().enumerate().map(|(d, dg)| dg.joints.iter().enumerate().map(|(k, j)| turn(j, a[d][k])).collect()).collect() }
    }

    /// How far a finger is curled: its knuckle's bend plus its middle joint's, radians
    fn curl_of(&self, f: &Finger, a: &Angles) -> f64 {
        f.chain.iter().take(2).map(|&k| a[f.d][k][0]).sum()
    }

    /// The tendon rules on a set of angles: a curling finger takes its neighbour along (see `PULLS`), and
    /// an end joint cannot bend without its middle joint
    fn tie(&self, a: &mut Angles) {
        for _ in 0..3 {
            for &(puller, pulled, lead) in &PULLS {
                let (Some(fi), Some(fj)) = (self.by_kind(puller), self.by_kind(pulled)) else { continue };
                let ci = self.curl_of(fi, a);
                let extra = ci - lead - self.curl_of(fj, a);
                if extra <= 1e-9 {
                    continue;
                }
                // the pulled finger curls the way the puller does: the same split between knuckle and middle joint
                let share = if ci > 1e-9 { clampf(a[fi.d][fi.chain[0]][0] / ci, 0.0, 1.0) } else { 0.5 };
                let parts = [share, 1.0 - share];
                let dj = &self.spec.digits[fj.d];
                let mut left = extra;
                for pass in 0..2 {
                    for (i, &k) in fj.chain.iter().take(2).enumerate() {
                        let want = if pass == 0 { extra * parts[i] } else { left };
                        let add = want.min(dj.joints[k].flex_range[1] - a[fj.d][k][0]).min(left).max(0.0);
                        a[fj.d][k][0] += add;
                        left -= add;
                        if i == 1 {
                            if let Some(&k3) = fj.chain.get(2) {
                                a[fj.d][k3][0] = (a[fj.d][k3][0] + TIE * add).min(dj.joints[k3].flex_range[1]);
                            }
                        }
                    }
                }
            }
        }
        for f in self.fingers.iter().filter(|f| f.kind != 0 && f.chain.len() >= 3) {
            let (m, e) = (f.chain[1], f.chain[2]);
            let most = TIE * a[f.d][m][0].max(0.0) + TIE_SLACK;
            if a[f.d][e][0] > most {
                a[f.d][e][0] = most;
            }
        }
    }

    /// The finger pieces of a pose (not the palm bones, not the thumb): two ends and half thickness
    fn finger_caps(&self, a: &Angles) -> Vec<(V3, V3, f64)> {
        let mut out = Vec::new();
        for f in self.fingers.iter().filter(|f| f.kind != 0) {
            let dg = &self.spec.digits[f.d];
            let pts = points(dg, &a[f.d]);
            for &k in &f.chain {
                out.push((pts[k], pts[k + 1], dg.joints[k].r));
            }
        }
        out
    }

    /// The least room between two fingers' pieces
    fn finger_room(&self, fa: &Finger, fb: &Finger, a: &Angles) -> f64 {
        let (da, db) = (&self.spec.digits[fa.d], &self.spec.digits[fb.d]);
        let (pa, pb) = (points(da, &a[fa.d]), points(db, &a[fb.d]));
        let mut m = f64::INFINITY;
        for &i in &fa.chain {
            for &j in &fb.chain {
                m = m.min(seg_seg(pa[i], pa[i + 1], pb[j], pb[j + 1]).0 - da.joints[i].r - db.joints[j].r);
            }
        }
        m
    }

    /// Keeps neighbouring fingers from passing through each other: the outer one of a pair is spread away
    /// from the middle finger just far enough. True when something had to move.
    fn separate(&self, a: &mut Angles) -> bool {
        let mut fs: Vec<&Finger> = self.fingers.iter().filter(|f| (1..=4).contains(&f.kind) && !f.chain.is_empty()).collect();
        fs.sort_by_key(|f| f.kind);
        let mut pairs: Vec<(&Finger, &Finger)> = fs.windows(2).map(|w| if w[1].kind <= 2 { (w[1], w[0]) } else { (w[0], w[1]) }).collect();
        pairs.sort_by_key(|(_, outer)| outer.kind.abs_diff(2));
        // where each finger's spread was: it is turned no further than `ROLL` from there
        let was: Vec<f64> = self.fingers.iter().map(|f| f.chain.first().map(|&k| a[f.d][k][1]).unwrap_or(0.0)).collect();
        let mut changed = false;
        for _ in 0..40 {
            let (mut any, before_round) = (false, a.clone());
            for &(inner, outer) in &pairs {
                let room = self.finger_room(inner, outer, a);
                if room >= 0.0 {
                    continue;
                }
                any = true;
                // each of the two gives a little, whichever way helps: a straight finger moves aside, a
                // curled one rolls its folded part aside, and those are opposite turns
                for f in [outer, inner] {
                    let k = f.chain[0];
                    let j = &self.spec.digits[f.d].joints[k];
                    if len(j.spread) < 0.5 {
                        continue;
                    }
                    let (lo, hi) = (j.spread_range[0].max(was[f.d] - ROLL).min(was[f.d]), j.spread_range[1].min(was[f.d] + ROLL).max(was[f.d]));
                    let here = a[f.d][k][1];
                    let before = self.finger_room(inner, outer, a);
                    let mut best = (here, 0.0);
                    for to in [clampf(here + ROLL_STEP, lo, hi), clampf(here - ROLL_STEP, lo, hi)] {
                        a[f.d][k][1] = to;
                        let gain = self.finger_room(inner, outer, a) - before;
                        if gain > best.1 + 1e-12 {
                            best = (to, gain);
                        }
                    }
                    a[f.d][k][1] = best.0;
                    if best.1 > 0.0 {
                        changed = true;
                    }
                    if self.finger_room(inner, outer, a) >= 0.0 {
                        break;
                    }
                }
            }
            // done when nothing crosses, or when no turn helps any more
            if !any || *a == before_round {
                break;
            }
        }
        changed
    }

    /// The grip on a surface: see HOW IT WORKS at the top of this file
    fn solve_grip(&self, surface: &Surface, tension: f64) -> Angles {
        let ob = Block { surface: Some(surface), allow: PRESS * tension, caps: &[], slack: 0.0 };
        let mut goal: Angles = self.spec.digits.iter().map(|dg| vec![[0.0, 0.0]; dg.joints.len()]).collect();
        for _ in 0..2 {
            for f in self.fingers.iter().filter(|f| f.kind != 0) {
                let dg = &self.spec.digits[f.d];
                let a = &mut goal[f.d];
                for x in a.iter_mut() {
                    x[0] = 0.0;
                }
                // the finger starts open
                if let Some(&k1) = f.chain.first() {
                    a[k1][0] = clampf(OPEN_KNUCKLE, dg.joints[k1].flex_range[0], dg.joints[k1].flex_range[1]);
                }
                // the palm bone cups toward the surface until its own piece meets it (or the open finger
                // does: the palm never pushes a straight finger into the surface)
                if let Some(p) = f.palm {
                    let most = dg.joints[p].flex_range[1] * (0.7 + 0.3 * tension);
                    for _ in 0..80 {
                        if advance(dg, a, p, 0, most, STEP, false, &ob) < 1e-6 {
                            break;
                        }
                    }
                }
                // clear of the surface, the finger curls shut
                relieve(dg, f, a, &ob);
                curl(dg, f, a, &ob);
            }
            if !self.separate(&mut goal) {
                break;
            }
        }
        // the thumb: open, clear of the surface and of the fingers, then across until it meets one of them
        if let Some(f) = self.fingers.iter().find(|f| f.kind == 0 && !f.chain.is_empty()) {
            let caps = self.finger_caps(&goal);
            let ob = Block { surface: Some(surface), allow: PRESS * tension, caps: &caps, slack: 0.0 };
            let dg = &self.spec.digits[f.d];
            // the way the fingers' pads face the surface: the thumb should come at it from the other side
            let mut facing = ZERO;
            for fin in self.fingers.iter().filter(|x| x.kind != 0) {
                let d2 = &self.spec.digits[fin.d];
                let pts = points(d2, &goal[fin.d]);
                for &k in &fin.chain {
                    let (d, p) = reach(surface, pts[k], pts[k + 1]);
                    if d - d2.joints[k].r <= TOUCH {
                        facing = add(facing, surface.normal(p));
                    }
                }
            }
            let facing = unit(facing);
            // tried lifted off the palm by all, three quarters, half, a quarter and none of its range: the
            // thumb folds across from each, and the one that ends best on the surface, opposite the
            // fingers, is kept (next best: resting on a finger)
            let open = self.shape(&anat::SYNERGIES[1]);
            let base = f.chain[0];
            let mut best: Option<(f64, Vec<[f64; 2]>)> = None;
            for part in [1.0, 0.75, 0.5, 0.25, 0.0] {
                let mut a = open[f.d].clone();
                a[base][1] = part * dg.joints[base].spread_range[1].max(0.0);
                relieve(dg, f, &mut a, &ob);
                fold_thumb(dg, f, &mut a, &ob);
                let pts = points(dg, &a);
                let (mut on_surface, mut opposed, mut on_finger, mut worst) = (false, 0.0f64, false, f64::INFINITY);
                for &k in &f.chain {
                    let r = dg.joints[k].r;
                    let (d, p) = reach(surface, pts[k], pts[k + 1]);
                    if d - r <= TOUCH {
                        on_surface = true;
                        opposed = opposed.max(-dot(surface.normal(p), facing));
                    }
                    on_finger |= caps.iter().any(|(p0, p1, rc)| seg_seg(pts[k], pts[k + 1], *p0, *p1).0 - r - rc <= TOUCH);
                    worst = worst.min(ob.room(pts[k], pts[k + 1], r));
                }
                let bent_back: f64 = f.chain.iter().skip(1).map(|&k| (-a[k][0]).max(0.0)).sum();
                let score = if worst < -1e-6 {
                    -100.0 + worst
                } else {
                    (if on_surface { 1.0 + opposed } else { 0.0 }) + (if on_finger { 0.8 } else { 0.0 }) - 3.0 * bent_back
                };
                if best.as_ref().is_none_or(|b| score > b.0 + 1e-9) {
                    best = Some((score, a));
                }
            }
            if let Some((_, a)) = best {
                goal[f.d] = a;
            }
        }
        goal
    }

    /// A named shape, through the tendon rules, with the palm cupped further the tighter it is held
    fn solve_form(&self, name: &str, tension: f64) -> Angles {
        let mut a = self.shape(anat::synergy(name).unwrap_or(&anat::SYNERGIES[0]));
        self.tie(&mut a);
        for f in self.fingers.iter().filter(|f| f.kind != 0 && !f.chain.is_empty()) {
            let Some(p) = f.palm else { continue };
            let dg = &self.spec.digits[f.d];
            let full: f64 = f.chain.iter().take(2).map(|&k| dg.joints[k].flex_range[1]).sum();
            let closed = if full > 1e-9 { clampf(self.curl_of(f, &a) / full, 0.0, 1.0) } else { 0.0 };
            // only a finger more than half closed cups its palm bone further (a fist, not a resting hand)
            let tight = clampf(2.0 * (closed - 0.5), 0.0, 1.0);
            let room = (dg.joints[p].flex_range[1] - a[f.d][p][0]).max(0.0);
            a[f.d][p][0] += 0.5 * tension * tight * room;
        }
        a
    }

    /// Gives the hand a new intent. The same intent again changes nothing; the same grip with a surface
    /// that only moved keeps the clock running, so a surface may be moved every frame. Refuses numbers that
    /// are not numbers, a surface that is not one, and a shape `anat` does not know.
    pub fn set(&mut self, intent: Intent) -> Result<(), String> {
        let mut it = intent;
        if !it.tension.is_finite() || !it.lag.is_finite() || !it.close_frames.is_finite() {
            return Err("tension, lag and close_frames must be numbers: tension 0 to 1, lag and close_frames in frames (1/60 s)".into());
        }
        it.tension = clampf(it.tension, 0.0, 1.0);
        it.lag = clampf(it.lag, 0.0, 120.0);
        it.close_frames = clampf(it.close_frames, 1.0, 3600.0);
        if let Some(s) = &it.grip {
            s.check()?;
        }
        if let Some(name) = &it.form {
            if anat::synergy(name).is_none() {
                let known: Vec<&str> = anat::SYNERGIES.iter().map(|s| s.name).collect();
                return Err(format!("no hand shape is called \"{name}\": use one of {}", known.join(", ")));
            }
        }
        if it == self.intent {
            return Ok(());
        }
        let kind = if it.release {
            Kind::Release
        } else if it.grip.is_some() {
            Kind::Grip
        } else if it.form.is_some() {
            Kind::Form
        } else {
            Kind::Relaxed
        };
        self.goal = match (kind, &it.grip, &it.form) {
            (Kind::Grip, Some(s), _) => self.solve_grip(s, it.tension),
            (Kind::Form, _, Some(name)) => self.solve_form(name, it.tension),
            _ => self.shape(&anat::SYNERGIES[0]),
        };
        let same_but_grip = Intent { grip: None, ..it.clone() } == Intent { grip: None, ..self.intent.clone() };
        let moved_only = kind == Kind::Grip
            && self.kind == Kind::Grip
            && same_but_grip
            && match (&it.grip, &self.intent.grip) {
                (Some(new), Some(old)) => only_moved(new, old),
                _ => false,
            };
        if !moved_only {
            self.from = self.now.clone();
            self.t = 0.0;
            self.schedule(&it, kind);
            // a digit that is inside the new surface already: where it would be clear of it. It is let out
            // to there over a few frames (see `update`)
            self.clear = self.now.clone();
            for f in &self.fingers {
                self.sunk[f.d] = 0.0;
                if let Some(s) = &it.grip {
                    let ob = Block { surface: Some(s), allow: PRESS * it.tension, caps: &[], slack: 0.0 };
                    let dg = &self.spec.digits[f.d];
                    let room = room_from(dg, &self.now[f.d], 0, false, &ob);
                    if room < 0.0 {
                        self.sunk[f.d] = -room;
                        relieve(dg, f, &mut self.clear[f.d], &ob);
                    }
                }
            }
        }
        self.kind = kind;
        self.intent = it;
        Ok(())
    }

    /// When each finger starts and how long it takes
    fn schedule(&mut self, it: &Intent, kind: Kind) {
        let opening = matches!(kind, Kind::Release | Kind::Relaxed);
        let mut order: Vec<&Finger> = self.fingers.iter().filter(|f| f.kind != 0).collect();
        order.sort_by_key(|f| if it.order == Order::PinkyFirst { 9 - f.kind.min(4) + 5 * (f.kind / 5) } else { f.kind });
        let mut digits: Vec<usize> = order.iter().map(|f| f.d).collect();
        if let Some(thumb) = self.fingers.iter().find(|f| f.kind == 0) {
            if opening {
                digits.insert(0, thumb.d);
            } else {
                digits.push(thumb.d);
            }
        }
        let stagger = it.lag * digits.len().saturating_sub(1) as f64;
        self.dur = (it.close_frames - stagger).max(0.5 * it.close_frames).max(1.0);
        self.follow = (0.25 * it.lag).min(0.15 * self.dur);
        for (i, d) in digits.iter().enumerate() {
            self.start[*d] = it.lag * i as f64;
        }
        self.t_end = stagger + self.dur;
    }

    /// A finger that has fallen too far behind its neighbour is taken along toward where it is headed
    /// (or, when it is the leader that is on its way open, the leader is)
    /// `along[digit][joint]` is how far each joint is on its way (0..1). The finger runs ahead of its own
    /// clock by as much as the tendons ask, so it never jumps: it only starts earlier.
    fn drag(&self, from: &Angles, along: &mut [Vec<f64>]) {
        // a finger's curl when its joints are this far along
        let curl_at = |f: &Finger, u: &[f64]| -> f64 { f.chain.iter().take(2).map(|&k| from[f.d][k][0] + (self.goal[f.d][k][0] - from[f.d][k][0]) * u[k]).sum() };
        for &(puller, pulled, lead) in &PULLS {
            let (Some(fi), Some(fj)) = (self.by_kind(puller), self.by_kind(pulled)) else { continue };
            let (ci, cj) = (curl_at(fi, &along[fi.d]), curl_at(fj, &along[fj.d]));
            if ci - lead - cj <= 1e-9 {
                continue;
            }
            let (ci0, ci1) = (self.curl_of(fi, from), self.curl_of(fi, &self.goal));
            let (cj0, cj1) = (self.curl_of(fj, from), self.curl_of(fj, &self.goal));
            if cj1 - cj0 > 1e-6 {
                // the pulled finger is on its way shut: it is taken along (as far as its own place lets it)
                let need = clampf((ci - lead - cj0) / (cj1 - cj0), 0.0, 1.0);
                for u in along[fj.d].iter_mut() {
                    *u = u.max(need);
                }
            } else if ci0 - ci1 > 1e-6 {
                // or the leader is on its way open: then it is the one that is taken along
                let need = clampf((ci0 - (cj + lead)) / (ci0 - ci1), 0.0, 1.0);
                for u in along[fi.d].iter_mut() {
                    *u = u.max(need);
                }
            }
        }
    }

    /// Where every joint is at the present time
    fn update(&mut self) {
        let mut now = self.goal.clone();
        if !self.done() {
            // how far along each joint is by the clock: inside a finger the middle joint starts a little
            // after the knuckle, the end joint after that
            let mut along: Vec<Vec<f64>> = Vec::with_capacity(self.fingers.len());
            for f in &self.fingers {
                let begin = self.start[f.d];
                along.push(
                    (0..now[f.d].len())
                        .map(|k| {
                            let late = self.follow * f.chain.iter().position(|&x| x == k).unwrap_or(0) as f64;
                            ease((self.t - begin - late) / (self.dur - late).max(1e-6))
                        })
                        .collect(),
                );
            }
            // a digit that was inside the surface when the intent came is let out of it: over the first
            // frames the place it starts from slides, eased, from where it was to where it is clear
            let out = ease(self.t / SINK_FRAMES);
            let mut from = self.from.clone();
            for f in self.fingers.iter().filter(|f| self.sunk[f.d] > 0.0) {
                for k in 0..from[f.d].len() {
                    for c in 0..2 {
                        from[f.d][k][c] += (self.clear[f.d][k][c] - from[f.d][k][c]) * out;
                    }
                }
            }
            self.drag(&from, &mut along);
            for (d, row) in along.iter().enumerate() {
                for (k, u) in row.iter().enumerate() {
                    for c in 0..2 {
                        now[d][k][c] = from[d][k][c] + (self.goal[d][k][c] - from[d][k][c]) * u;
                    }
                }
            }
        }
        // never through the surface (but a digit still on its way out of it is left to come out), never
        // through each other
        let surface = self.intent.grip.as_ref();
        let allow = PRESS * self.intent.tension + 1e-5;
        let coming_out = |d: usize| !self.done() && self.t < SINK_FRAMES && self.sunk[d] > 0.0;
        if surface.is_some() {
            let ob = Block { surface, allow, caps: &[], slack: 1e-6 };
            for f in self.fingers.iter().filter(|f| f.kind != 0 && !coming_out(f.d)) {
                relieve(&self.spec.digits[f.d], f, &mut now[f.d], &ob);
            }
        }
        self.separate(&mut now);
        if let Some(f) = self.fingers.iter().find(|f| f.kind == 0 && !f.chain.is_empty()) {
            let caps = self.finger_caps(&now);
            let ob = Block { surface: if coming_out(f.d) { None } else { surface }, allow, caps: &caps, slack: 1e-6 };
            relieve(&self.spec.digits[f.d], f, &mut now[f.d], &ob);
        }
        self.now = now;
    }

    /// Moves time on by `dt` seconds (a frame is 1/60 s) and gives the hand's pose. A `dt` that is not a
    /// positive number moves no time.
    pub fn step(&mut self, dt: f64) -> HandPose {
        if dt.is_finite() && dt > 0.0 {
            self.t = (self.t + dt * FPS).min(self.t_end + 1.0);
        }
        self.update();
        self.pose()
    }

    /// The hand's pose now
    pub fn pose(&self) -> HandPose {
        self.pose_of(&self.now)
    }

    /// True when the hand has arrived where its intent takes it
    pub fn done(&self) -> bool {
        self.t >= self.t_end - 1e-9
    }

    /// Sets the load that `report()` judges: a prop of `mass` kilograms moved at `accel` metres per second
    /// squared (on top of its weight). Numbers that are not numbers are left out.
    pub fn carry(&mut self, mass: f64, accel: f64) {
        if mass.is_finite() && mass >= 0.0 {
            self.load.0 = mass;
        }
        if accel.is_finite() {
            self.load.1 = accel.abs();
        }
    }

    /// Where the hand touches the surface it was given
    fn touches(&self) -> Vec<Touch> {
        let mut out = Vec::new();
        let Some(s) = self.intent.grip.as_ref() else { return out };
        for f in &self.fingers {
            let dg = &self.spec.digits[f.d];
            let pts = points(dg, &self.now[f.d]);
            for k in 0..dg.joints.len() {
                let (d, p) = reach(s, pts[k], pts[k + 1]);
                let gap = d - dg.joints[k].r;
                if gap <= TOUCH {
                    let n = s.normal(p);
                    out.push(Touch { digit: f.d, joint: k, depth: (-gap).max(0.0), at: sub(p, scale(n, d)), normal: n });
                }
            }
        }
        out
    }

    /// True for a touch by a finger's own piece (not the thumb, not a palm bone)
    fn by_finger(&self, t: &Touch) -> bool {
        self.fingers.get(t.digit).is_some_and(|f| f.kind != 0 && f.chain.contains(&t.joint))
    }

    /// Newtons the fingers squeeze with: tension times 400 N for a 0.19 m hand, by the hand's area
    fn force(&self, touches: &[Touch]) -> f64 {
        if self.kind == Kind::Grip && touches.iter().any(|t| self.by_finger(t)) {
            self.intent.tension * GRIP_N * (self.spec.length / REF_HAND).powi(2)
        } else {
            0.0
        }
    }

    /// Can this grip carry a prop of `mass` kilograms moved at `accel` metres per second squared? A force
    /// balance over the contacts: the fingers' pieces press with the grip force, shared evenly; the part of
    /// that push that does not cancel among the fingers themselves needs the thumb or the palm on the other
    /// side to press back, and counts only as far as one of them faces it. Friction (0.6 to 0.9) times all
    /// that pressing is what the grip can hold; the prop asks `mass * (9.81 + accel)`.
    pub fn holds(&self, mass: f64, accel: f64) -> Hold {
        let must = if mass.is_finite() && mass > 0.0 { mass * (9.81 + if accel.is_finite() { accel.abs() } else { 0.0 }) } else { 0.0 };
        let touches = self.touches();
        let force = self.force(&touches);
        let (mut sum, mut count) = (ZERO, 0.0);
        let mut others: Vec<V3> = Vec::new();
        for t in &touches {
            if self.by_finger(t) {
                sum = add(sum, t.normal);
                count += 1.0;
            } else {
                others.push(t.normal);
            }
        }
        let mut pressing = 0.0;
        if count > 0.0 {
            let mean = scale(sum, 1.0 / count);
            let one_way = len(mean).min(1.0);
            let dir = unit(mean);
            let support = others.iter().map(|o| -dot(*o, dir)).fold(0.0, f64::max).min(1.0);
            pressing = force * (1.0 - one_way + 2.0 * one_way * support);
        }
        let mu = clampf(self.friction.unwrap_or(0.6 + 0.3 * self.intent.tension), 0.6, 0.9);
        let can = mu * pressing;
        let margin = if must > 1e-9 { (can / must).min(999.0) } else if can > 0.0 { 999.0 } else { 0.0 };
        Hold { holds: can > 0.0 && can >= must, margin, can, must }
    }

    /// What the hand is doing: state, contacts, arch, tendon pull, grip force, and whether it holds the load
    pub fn report(&self) -> HandReport {
        let touches = self.touches();
        let hold = self.holds(self.load.0, self.load.1);
        let state = match (self.kind, self.done()) {
            (Kind::Grip | Kind::Form, false) => State::Closing,
            (Kind::Grip | Kind::Form, true) => State::Holding,
            (_, false) => State::Opening,
            (_, true) => State::Free,
        };
        let intent = match self.kind {
            Kind::Grip => "grip",
            Kind::Form => "form",
            Kind::Release => "release",
            Kind::Relaxed => "relaxed",
        };
        let arch = self.fingers.iter().filter_map(|f| f.palm.map(|p| self.now[f.d][p][0])).fold(0.0, f64::max).to_degrees();
        let mut tendon = vec![0.0; self.spec.digits.len()];
        for &(puller, pulled, lead) in &PULLS {
            let (Some(fi), Some(fj)) = (self.by_kind(puller), self.by_kind(pulled)) else { continue };
            let need = self.curl_of(fi, &self.now) - lead;
            if need <= 0.0 {
                continue;
            }
            let pull = clampf(need / self.curl_of(fj, &self.now).max(need), 0.0, 1.0);
            if pull > tendon[fj.d] {
                tendon[fj.d] = pull;
            }
        }
        let grip_force = self.force(&touches);
        HandReport { intent, state, contacts: touches, arch, tendon, grip_force, holds: hold.holds, slip_margin: hold.margin }
    }
}

/// The nearest pose the tendons allow to a wanted pose: every angle held inside its joint's range; a
/// curling ring or little finger takes its neighbours along (the middle finger takes the ring finger; the
/// index finger is free); an end joint cannot bend without its middle joint.
pub fn tendons(spec: &HandSpec, wanted: &HandPose) -> HandPose {
    let solver = HandSolver::new(spec.clone());
    let mut a = bends(spec, wanted);
    for (d, dg) in spec.digits.iter().enumerate() {
        for (k, j) in dg.joints.iter().enumerate() {
            let s = if len(j.spread) > 0.5 { clampf(a[d][k][1], j.spread_range[0], j.spread_range[1]) } else { 0.0 };
            a[d][k] = [clampf(a[d][k][0], j.flex_range[0], j.flex_range[1]), s];
        }
    }
    solver.tie(&mut a);
    solver.pose_of(&a)
}
