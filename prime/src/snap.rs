//! SketchUp-style inference for every aimed point (round 8). Each frame `frame` gathers the
//! inference points near the aim and picks one in screen space (`R_PX`), by SketchUp's
//! priority: endpoint, midpoint, axis (from a drag's start), From Point alignment, on edge,
//! centre, on face.
//! - Voxel geometry: the flat building face region under the aim (stamp::face_region): its
//!   corners, edge midpoints, boundary edges and centre.
//! - Pieces near the ray: anchors, run points, segment midpoints and edges, footprint corners;
//!   Round Facing / Round Coping centres (pts[0]).
//! - While dragging from a start point: lines along world X (red), Y (blue), Z (green) through
//!   it; arrow keys lock an axis (Right red, Left green, Up blue; again unlocks), Shift locks
//!   the current inference; a point hovered `TRACK_S` is remembered and moving along an axis
//!   from it aligns to it (From Point).
//! `flush` snaps a whole box (a paste, kit, moved area or structure) so its corners meet
//! building corners nearby, or its sides sit flush. X (tool.snap) turns all of it off.

use crate::arch::{Piece, PieceBounds};
use crate::voxel::{family, Family, World, VOXEL};
use bevy::prelude::*;
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

/// Inference pick radius on screen (px).
pub const R_PX: f32 = 14.0;
/// The camera's vertical field of view (main.rs keeps Bevy's default perspective).
const FOV_Y: f32 = std::f32::consts::FRAC_PI_4;
/// Hovering a point this long remembers it for From Point alignment (s).
const TRACK_S: f64 = 0.4;
const AX: [Vec3; 3] = [Vec3::X, Vec3::Y, Vec3::Z];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Endpoint,
    Midpoint,
    /// along world axis 0 = X (red), 1 = Y (blue), 2 = Z (green) from the start
    Axis(u8),
    /// along a world axis from a remembered point
    Align(u8),
    OnEdge,
    Centre,
    OnFace,
}

impl Kind {
    pub fn rank(self) -> u8 {
        match self {
            Kind::Endpoint => 0,
            Kind::Midpoint => 1,
            Kind::Axis(_) => 2,
            Kind::Align(_) => 3,
            Kind::OnEdge => 4,
            Kind::Centre => 5,
            Kind::OnFace => 6,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Kind::Endpoint => "Endpoint",
            Kind::Midpoint => "Midpoint",
            Kind::Axis(0) => "On Red Axis",
            Kind::Axis(1) => "On Blue Axis",
            Kind::Axis(_) => "On Green Axis",
            Kind::Align(_) => "From Point",
            Kind::OnEdge => "On Edge",
            Kind::Centre => "Centre",
            Kind::OnFace => "On Face",
        }
    }
    fn point(self) -> bool {
        matches!(self, Kind::Endpoint | Kind::Midpoint | Kind::Centre)
    }
}

fn axis_color(a: u8) -> Color {
    match a {
        0 => Color::srgb(0.95, 0.2, 0.2),
        1 => Color::srgb(0.3, 0.5, 1.0),
        _ => Color::srgb(0.2, 0.85, 0.3),
    }
}

/// One inference: where it is, what it is, and the line it lies on (an edge, or the axis /
/// alignment line from its origin) for drawing and Shift locks.
#[derive(Clone, Copy, Debug)]
pub struct Cand {
    pub p: Vec3,
    pub kind: Kind,
    pub line: Option<(Vec3, Vec3)>,
    /// a From Point origin to draw a dotted line from
    pub from: Option<Vec3>,
}

impl Cand {
    fn at(p: Vec3, kind: Kind) -> Self {
        Cand { p, kind, line: None, from: None }
    }
}

/// This frame's pick.
#[derive(Clone, Copy, Debug)]
pub struct Snapped {
    pub p: Vec3,
    pub kind: Kind,
    /// a real inference (not just the face under the aim)
    pub exact: bool,
    pub locked: bool,
    pub line: Option<(Vec3, Vec3)>,
    pub from: Option<Vec3>,
}

#[derive(Clone, Copy)]
enum Lock {
    Line(Vec3, Vec3),
    Plane(Vec3, Vec3),
}

#[derive(Default)]
struct St {
    start: Option<Vec3>,
    start_cell: Option<IVec3>,
    start_n: IVec3,
    arrow: Option<u8>,
    lock: Option<(Lock, Kind)>,
    hover: Option<(Vec3, f64)>,
    tracked: Option<Vec3>,
    last: Option<Snapped>,
    focal: f32,
}

static ST: Mutex<Option<St>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut St) -> R) -> R {
    let mut g = ST.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(St::default))
}

/// The window height (logical px) sets the screen scale (main.rs `read_wheel` each frame).
pub fn set_screen(h: f32) {
    with(|s| s.focal = (h * 0.5) / (FOV_Y * 0.5).tan());
}

fn focal() -> f32 {
    with(|s| if s.focal > 1.0 { s.focal } else { 450.0 / (FOV_Y * 0.5).tan() })
}

/// A drag starts at `p` (world), its first cell `cell` on a face of normal `n`: axis
/// inference runs from there until `end`.
pub fn begin(p: Vec3, cell: Option<IVec3>, n: IVec3) {
    with(|s| {
        s.start = Some(p);
        s.start_cell = cell;
        s.start_n = n;
    });
}

pub fn end() {
    with(|s| {
        s.start = None;
        s.start_cell = None;
        s.arrow = None;
        s.lock = None;
    });
}

pub fn start() -> Option<Vec3> {
    with(|s| s.start)
}

pub fn start_cell() -> Option<(IVec3, IVec3)> {
    with(|s| s.start_cell.map(|c| (c, s.start_n)))
}

/// The aimed point an inference gives (None: plain aim, snapping off or just the face).
pub fn aim_point() -> Option<Vec3> {
    with(|s| s.last.filter(|l| l.exact).map(|l| l.p))
}

/// The status / message label ("Endpoint", "On Red Axis", ...), empty with nothing to show.
pub fn label() -> String {
    with(|s| s.last.map(|l| if l.locked { format!("{} (locked)", l.kind.label()) } else { l.kind.label().to_string() }).unwrap_or_default())
}

/// " | Endpoint" for messages (empty without a real inference).
pub fn note() -> String {
    with(|s| s.last.filter(|l| l.exact).map(|l| format!(" | {}{}", l.kind.label(), if l.locked { " (locked)" } else { "" })).unwrap_or_default())
}

/// Snapping is off (X) or nothing is aimed: no pick, no locks.
pub fn off() {
    with(|s| {
        s.last = None;
        s.hover = None;
    });
}

/// Screen distance (px) of `p` from the ray (`o`, unit `dir`), and its depth along it.
pub fn px(o: Vec3, dir: Vec3, focal: f32, p: Vec3) -> Option<(f32, f32)> {
    let v = p - o;
    let t = v.dot(dir);
    (t > 0.05).then(|| ((v - dir * t).length() / t * focal, t))
}

/// The closest point on segment `a`..`b` to the ray.
fn seg_closest(o: Vec3, dir: Vec3, a: Vec3, b: Vec3) -> Vec3 {
    let u = b - a;
    let len2 = u.length_squared();
    if len2 < 1e-9 {
        return a;
    }
    let w0 = o - a;
    let (bb, d, e) = (dir.dot(u), dir.dot(w0), u.dot(w0));
    let denom = len2 - bb * bb;
    let s = if denom.abs() < 1e-9 { 0.0 } else { (e - bb * d) / denom };
    a + u * s.clamp(0.0, 1.0)
}

/// The closest point on the line through `s` along unit `a` to the ray (None if parallel).
fn line_closest(o: Vec3, dir: Vec3, s: Vec3, a: Vec3) -> Option<Vec3> {
    let w0 = o - s;
    let (b, d, e) = (dir.dot(a), dir.dot(w0), a.dot(w0));
    let denom = 1.0 - b * b;
    (denom > 1e-5).then(|| s + a * ((e - b * d) / denom))
}

/// The ray's point on the face of `hit` toward `n`.
pub fn face_hit(o: Vec3, dir: Vec3, hit: IVec3, n: IVec3) -> Vec3 {
    let k = if n.x != 0 { 0 } else if n.y != 0 { 1 } else { 2 };
    let plane = (hit[k] + (n[k] > 0) as i32) as f32 * VOXEL;
    if dir[k].abs() < 1e-6 {
        return (hit.as_vec3() + Vec3::splat(0.5) + n.as_vec3() * 0.5) * VOXEL;
    }
    o + dir * ((plane - o[k]) / dir[k])
}

/// The inference points of the flat building face region under the aim: its corners, edge
/// midpoints and centre, and its boundary edges (merged straight runs) for On Edge.
pub fn face_points(w: &World, hit: IVec3, n: IVec3) -> (Vec<Cand>, Vec<(Vec3, Vec3)>) {
    let v0 = w.get(hit);
    if !v0.solid() || family(v0.mat) != Family::Building {
        return (Vec::new(), Vec::new());
    }
    let cells = crate::stamp::face_region(w, hit, n, 6000);
    if cells.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let na = if n.x != 0 { 0 } else if n.y != 0 { 1 } else { 2 };
    let (ua, va) = match na {
        0 => (1, 2),
        1 => (0, 2),
        _ => (0, 1),
    };
    let plane = hit[na] + (n[na] > 0) as i32;
    let set: HashSet<(i32, i32)> = cells.iter().map(|c| (c[ua], c[va])).collect();
    // boundary unit edges: u-lines (u fixed, a run along v) and v-lines
    let (mut ul, mut vl): (HashMap<i32, Vec<i32>>, HashMap<i32, Vec<i32>>) = (HashMap::new(), HashMap::new());
    let (mut lo, mut hi) = ((i32::MAX, i32::MAX), (i32::MIN, i32::MIN));
    for &(u, v) in &set {
        lo = (lo.0.min(u), lo.1.min(v));
        hi = (hi.0.max(u + 1), hi.1.max(v + 1));
        if !set.contains(&(u - 1, v)) {
            ul.entry(u).or_default().push(v);
        }
        if !set.contains(&(u + 1, v)) {
            ul.entry(u + 1).or_default().push(v);
        }
        if !set.contains(&(u, v - 1)) {
            vl.entry(v).or_default().push(u);
        }
        if !set.contains(&(u, v + 1)) {
            vl.entry(v + 1).or_default().push(u);
        }
    }
    let pt = |u: f32, v: f32| {
        let mut p = Vec3::ZERO;
        p[ua] = u;
        p[va] = v;
        p[na] = plane as f32;
        p * VOXEL
    };
    let mut runs: Vec<(Vec3, Vec3)> = Vec::new();
    for (lines, along_u) in [(ul, false), (vl, true)] {
        for (fixed, mut starts) in lines {
            starts.sort_unstable();
            starts.dedup();
            let mut i = 0;
            while i < starts.len() {
                let s0 = starts[i];
                let mut s1 = s0 + 1;
                while i + 1 < starts.len() && starts[i + 1] == s1 {
                    i += 1;
                    s1 += 1;
                }
                i += 1;
                let (a, b) = if along_u { (pt(s0 as f32, fixed as f32), pt(s1 as f32, fixed as f32)) } else { (pt(fixed as f32, s0 as f32), pt(fixed as f32, s1 as f32)) };
                runs.push((a, b));
            }
        }
    }
    let mut out: Vec<Cand> = Vec::new();
    let mut seen: HashSet<IVec3> = HashSet::new();
    for &(a, b) in &runs {
        for q in [a, b] {
            if seen.insert((q * 1000.0).round().as_ivec3()) {
                out.push(Cand::at(q, Kind::Endpoint));
            }
        }
        out.push(Cand { p: (a + b) * 0.5, kind: Kind::Midpoint, line: Some((a, b)), from: None });
    }
    out.push(Cand::at(pt((lo.0 + hi.0) as f32 * 0.5, (lo.1 + hi.1) as f32 * 0.5), Kind::Centre));
    (out, runs)
}

/// The inference points of the pieces whose bounds the ray passes near (before `max_t`).
pub fn piece_points<'a>(pieces: impl Iterator<Item = (&'a Piece, &'a PieceBounds)>, o: Vec3, dir: Vec3, max_t: f32) -> (Vec<Cand>, Vec<(Vec3, Vec3)>) {
    let (mut out, mut edges) = (Vec::new(), Vec::new());
    for (p, b) in pieces {
        if p.pts.is_empty() || !near_box(o, dir, max_t, b.0 - Vec3::splat(0.8), b.1 + Vec3::splat(0.8)) {
            continue;
        }
        let round = matches!(p.def, "Round Facing" | "Round Coping");
        if round {
            out.push(Cand::at(p.pts[0], Kind::Centre));
        } else if p.pts.len() >= 2 {
            let n = p.pts.len().min(65);
            for (i, q) in p.pts.iter().take(n).enumerate() {
                out.push(Cand::at(*q, Kind::Endpoint));
                let nxt = if i + 1 < n { Some(p.pts[i + 1]) } else if p.closed { Some(p.pts[0]) } else { None };
                if let Some(r) = nxt {
                    out.push(Cand { p: (*q + r) * 0.5, kind: Kind::Midpoint, line: Some((*q, r)), from: None });
                    edges.push((*q, r));
                }
            }
        } else {
            out.push(Cand::at(p.pts[0], Kind::Endpoint));
        }
        for (x, z) in [(b.0.x, b.0.z), (b.1.x, b.0.z), (b.0.x, b.1.z), (b.1.x, b.1.z)] {
            out.push(Cand::at(Vec3::new(x, b.0.y, z), Kind::Endpoint));
        }
    }
    (out, edges)
}

fn near_box(o: Vec3, dir: Vec3, max_t: f32, lo: Vec3, hi: Vec3) -> bool {
    let inv = Vec3::ONE / dir;
    let (t1, t2) = ((lo - o) * inv, (hi - o) * inv);
    let (tn, tf) = (t1.min(t2).max_element(), t1.max(t2).min_element());
    tf >= tn.max(0.0) && tn < max_t
}

/// Picks the inference nearest in SketchUp's priority within `R_PX` of the ray, before depth
/// `max_t` (points hidden behind the aimed surface don't count); `face` is the plain aim.
pub fn pick(cands: &[Cand], edges: &[(Vec3, Vec3)], o: Vec3, dir: Vec3, focal: f32, max_t: f32, face: Option<Vec3>) -> Option<Cand> {
    let mut best: Option<(u8, f32, Cand)> = None;
    let take = |c: Cand, d: f32, best: &mut Option<(u8, f32, Cand)>| {
        if best.is_none_or(|b| (c.kind.rank(), d) < (b.0, b.1)) {
            *best = Some((c.kind.rank(), d, c));
        }
    };
    for c in cands {
        if let Some((d, t)) = px(o, dir, focal, c.p) {
            if d <= R_PX && t <= max_t + 0.3 {
                take(*c, d, &mut best);
            }
        }
    }
    for &(a, b) in edges {
        let q = seg_closest(o, dir, a, b);
        if let Some((d, t)) = px(o, dir, focal, q) {
            if d <= R_PX && t <= max_t + 0.3 {
                take(Cand { p: q, kind: Kind::OnEdge, line: Some((a, b)), from: None }, d, &mut best);
            }
        }
    }
    if let Some(f) = face {
        take(Cand::at(f, Kind::OnFace), R_PX, &mut best);
    }
    best.map(|b| b.2)
}

/// Axis lines from the start `s` (and From Point alignment from `t`) near the ray.
fn axis_cands(o: Vec3, dir: Vec3, focal: f32, s: Option<Vec3>, t: Option<Vec3>) -> Vec<Cand> {
    let mut out = Vec::new();
    if let Some(s) = s {
        for (i, a) in AX.iter().enumerate() {
            if let Some(q) = line_closest(o, dir, s, *a) {
                if px(o, dir, focal, q).is_some_and(|(d, _)| d <= R_PX) {
                    out.push(Cand { p: q, kind: Kind::Axis(i as u8), line: Some((s, q)), from: None });
                }
                // on the axis and level with the remembered point: both lines meet there
                if let Some(tp) = t {
                    let mut m = s;
                    m[i] = tp[i];
                    if (m - s).length() > 0.05 && px(o, dir, focal, m).is_some_and(|(d, _)| d <= R_PX) {
                        out.push(Cand { p: m, kind: Kind::Axis(i as u8), line: Some((s, m)), from: Some(tp) });
                    }
                }
            }
        }
    }
    if let Some(tp) = t {
        for (i, a) in AX.iter().enumerate() {
            if let Some(q) = line_closest(o, dir, tp, *a) {
                if (q - tp).length() > 0.05 && px(o, dir, focal, q).is_some_and(|(d, _)| d <= R_PX) {
                    out.push(Cand { p: q, kind: Kind::Align(i as u8), line: None, from: Some(tp) });
                }
            }
        }
    }
    out
}

/// This frame's inference for the aim (`o`, `dir`) meeting voxel `hit` (face `n`) at depth
/// `hit_t`: picks, applies arrow / Shift locks, tracks a hovered point, keeps the result for
/// labels, `aim_point` and `draw`. `dragging`: a drag from `begin`'s start is in progress.
#[allow(clippy::too_many_arguments)]
pub fn frame<'a>(w: &World, pieces: impl Iterator<Item = (&'a Piece, &'a PieceBounds)>, o: Vec3, dir: Vec3, hit: IVec3, n: IVec3, keys: &ButtonInput<KeyCode>, now: f64, dragging: bool) -> Snapped {
    let focal = focal();
    let face = face_hit(o, dir, hit, n);
    let hit_t = (face - o).dot(dir).max(0.0);
    let (mut cands, mut edges) = face_points(w, hit, n);
    let (pc, pe) = piece_points(pieces, o, dir, hit_t + 1.0);
    cands.extend(pc);
    edges.extend(pe);
    with(|s| {
        if !dragging {
            s.start = None;
            s.start_cell = None;
            s.arrow = None;
            s.lock = None;
        }
        // arrow keys: Right = red (X), Left = green (Z), Up = blue (Y); the same key unlocks
        for (k, a) in [(KeyCode::ArrowRight, 0u8), (KeyCode::ArrowLeft, 2), (KeyCode::ArrowUp, 1)] {
            if keys.just_pressed(k) && s.start.is_some() {
                s.arrow = if s.arrow == Some(a) { None } else { Some(a) };
            }
        }
        let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
        if !shift {
            s.lock = None;
        }
        cands.extend(axis_cands(o, dir, focal, s.start, s.tracked.filter(|t| s.start.is_none_or(|st| (*t - st).length() > 0.05))));
        let raw = pick(&cands, &edges, o, dir, focal, hit_t, Some(face)).unwrap_or(Cand::at(face, Kind::OnFace));
        // Shift as it goes down locks what is inferred now: an axis, edge or alignment line,
        // the face's plane, or the line from the start through a point
        if shift && s.lock.is_none() && keys.just_pressed(KeyCode::ShiftLeft) | keys.just_pressed(KeyCode::ShiftRight) {
            s.lock = match raw.kind {
                Kind::Axis(_) | Kind::OnEdge => raw.line.map(|(a, b)| (Lock::Line(a, (b - a).normalize_or(Vec3::X)), raw.kind)),
                Kind::Align(i) => raw.from.map(|f| (Lock::Line(f, AX[i as usize]), raw.kind)),
                Kind::OnFace => Some((Lock::Plane(face, n.as_vec3()), raw.kind)),
                _ => s.start.filter(|st| (raw.p - *st).length() > 0.05).map(|st| (Lock::Line(st, (raw.p - st).normalize()), raw.kind)),
            };
        }
        let arrow = s.arrow.and_then(|a| s.start.map(|st| (Lock::Line(st, AX[a as usize]), Kind::Axis(a))));
        let out = match s.lock.or(arrow) {
            Some((Lock::Line(a, u), kind)) => {
                // a point hovered on the way projects onto the locked line
                let p = if raw.kind.point() { a + u * (raw.p - a).dot(u) } else { line_closest(o, dir, a, u).unwrap_or(raw.p) };
                Snapped { p, kind, exact: true, locked: true, line: Some((a, p)), from: None }
            }
            Some((Lock::Plane(q, nrm), kind)) => {
                let dn = dir.dot(nrm);
                let p = if dn.abs() > 1e-4 { o + dir * ((q - o).dot(nrm) / dn) } else { raw.p };
                Snapped { p, kind, exact: true, locked: true, line: None, from: None }
            }
            None => Snapped { p: raw.p, kind: raw.kind, exact: raw.kind != Kind::OnFace, locked: false, line: raw.line, from: raw.from },
        };
        // a point hovered TRACK_S is remembered for From Point
        match (out.kind.point() && !out.locked, s.hover) {
            (true, Some((h, t0))) if (h - out.p).length() < 1e-3 => {
                if now - t0 >= TRACK_S {
                    s.tracked = Some(h);
                }
            }
            (true, _) => s.hover = Some((out.p, now)),
            (false, _) => s.hover = None,
        }
        s.last = Some(out);
        out
    })
}

fn dotted(g: &mut Gizmos, a: Vec3, b: Vec3, c: Color) {
    let len = (b - a).length();
    let n = ((len / 0.3) as usize).clamp(1, 400);
    for i in (0..n).step_by(2) {
        g.line(a.lerp(b, i as f32 / n as f32), a.lerp(b, ((i + 1) as f32 / n as f32).min(1.0)), c);
    }
}

/// SketchUp's markers: green dot (endpoint), cyan dot (midpoint), red square (on edge), circle
/// (centre), blue diamond (on face); dotted axis lines from the start and alignment lines
/// from a remembered point.
pub fn draw(g: &mut Gizmos, s: &Snapped, o: Vec3, dir: Vec3) {
    let t = (s.p - o).dot(dir).max(0.2);
    let k = t / focal();
    let face_cam = Quat::from_rotation_arc(Vec3::Z, -dir);
    let iso = |q: Quat| bevy::math::Isometry3d::new(s.p, q);
    match s.kind {
        Kind::Endpoint => {
            g.sphere(iso(Quat::IDENTITY), 5.0 * k, Color::srgb(0.2, 0.95, 0.3));
        }
        Kind::Midpoint => {
            g.sphere(iso(Quat::IDENTITY), 5.0 * k, Color::srgb(0.2, 0.9, 1.0));
        }
        Kind::OnEdge => {
            g.rect(iso(face_cam), Vec2::splat(9.0 * k), Color::srgb(1.0, 0.25, 0.2));
        }
        Kind::Centre => {
            g.circle(iso(face_cam), 7.0 * k, Color::srgb(0.35, 0.45, 1.0));
        }
        Kind::OnFace => {
            g.rect(iso(face_cam * Quat::from_rotation_z(std::f32::consts::FRAC_PI_4)), Vec2::splat(8.0 * k), Color::srgb(0.3, 0.45, 1.0));
        }
        Kind::Axis(a) | Kind::Align(a) => {
            g.sphere(iso(Quat::IDENTITY), 4.0 * k, axis_color(a));
        }
    }
    if let (Kind::Axis(a), Some((from, to))) = (s.kind, s.line) {
        dotted(g, from, to, axis_color(a));
    }
    if let Some(f) = s.from {
        let c = match s.kind {
            Kind::Axis(a) | Kind::Align(a) => axis_color(a),
            _ => Color::srgb(0.9, 0.3, 0.9),
        };
        dotted(g, f, s.p, c);
        g.sphere(bevy::math::Isometry3d::from_translation(f), 4.0 * (f - o).dot(dir).max(0.2) / focal(), Color::srgb(0.9, 0.3, 0.9));
    }
}

/// The voxel cell at inference point `p` on a face of normal `n`: in front of the face
/// (`outside`) or the face's own block, and in the plane on the side of `toward`.
pub fn cell_at(p: Vec3, n: IVec3, outside: bool, toward: Vec3) -> IVec3 {
    let q = p / VOXEL;
    let mut c = IVec3::ZERO;
    for k in 0..3 {
        let side = if n[k] != 0 {
            if outside { n[k].signum() as f32 } else { -n[k].signum() as f32 }
        } else if toward[k] < p[k] - 1e-3 {
            -1.0
        } else {
            1.0
        };
        c[k] = (q[k] + 0.5 * side).floor() as i32;
    }
    c
}

/// The far cell of a drag that ends at inference point `p`, started at `s` in cell `sc`: the
/// cell just inside `p` on the start's side, so the box ends flush at the point; axes where
/// the point is level with the start keep the start cell's.
pub fn cell_toward(p: Vec3, s: Vec3, sc: IVec3) -> IVec3 {
    let q = p / VOXEL;
    let mut c = sc;
    for k in 0..3 {
        if (p[k] - s[k]).abs() > 1e-3 {
            c[k] = (q[k] + if s[k] < p[k] { -0.5 } else { 0.5 }).floor() as i32;
        }
    }
    c
}

fn bsolid(w: &World, p: IVec3) -> bool {
    let v = w.get(p);
    v.solid() && family(v.mat) == Family::Building
}

/// Snapping together: a box (voxel min corner `lo`, size `dims`) placed near buildings moves
/// so a corner of its footprint meets a building corner within `r` voxels (inside corners,
/// where it fits flush on two sides, first), else its sides sit flush with building faces.
/// Returns (offset in voxels, the box point that moves, where it goes, what it met).
pub fn flush(w: &World, lo: IVec3, dims: IVec3, r: i32) -> Option<(IVec3, Vec3, Vec3, &'static str)> {
    let hi = lo + dims;
    let rows: Vec<i32> = (lo.y..(lo.y + dims.y.min(3))).collect();
    // the four cells round the vertical edge at vertex (x, z), solid somewhere in the rows:
    // [(-,-), (+,-), (-,+), (+,+)]
    let mask = |x: i32, z: i32| -> [bool; 4] {
        let cells = [IVec3::new(x - 1, 0, z - 1), IVec3::new(x, 0, z - 1), IVec3::new(x - 1, 0, z), IVec3::new(x, 0, z)];
        let mut m = [false; 4];
        for (i, c) in cells.iter().enumerate() {
            m[i] = rows.iter().any(|&y| bsolid(w, IVec3::new(c.x, y, c.z)));
        }
        m
    };
    // the box's footprint corners, each with the quadrant the box fills from it
    let corners = [(lo.x, lo.z, 3usize), (hi.x, lo.z, 2), (lo.x, hi.z, 1), (hi.x, hi.z, 0)];
    let mut best: Option<(i32, i32, IVec3, Vec3, Vec3, &'static str)> = None;
    for &(kx, kz, quad) in &corners {
        for dz in -r..=r {
            for dx in -r..=r {
                let (vx, vz) = (kx + dx, kz + dz);
                let m = mask(vx, vz);
                let n = m.iter().filter(|b| **b).count();
                if m[quad] || !(n == 1 || n == 3) {
                    continue;
                }
                let score = (if n == 3 { 0 } else { 1 }, dx * dx + dz * dz);
                if best.is_none_or(|b| score < (b.0, b.1)) {
                    let y = lo.y as f32 * VOXEL;
                    let own = Vec3::new(kx as f32, 0.0, kz as f32) * VOXEL + Vec3::Y * y;
                    let to = Vec3::new(vx as f32, 0.0, vz as f32) * VOXEL + Vec3::Y * y;
                    best = Some((score.0, score.1, IVec3::new(dx, 0, dz), own, to, if n == 3 { "inside corner" } else { "corner" }));
                }
            }
        }
    }
    if let Some(b) = best {
        return (b.2 != IVec3::ZERO).then_some((b.2, b.3, b.4, b.5));
    }
    // no corner: each side flush with the nearest building face behind it (solid outside,
    // open where the box goes), along x and along z separately
    let side = |axis: usize| -> Option<(i32, Vec3, Vec3)> {
        let mut best: Option<(i32, Vec3, Vec3)> = None;
        let (a0, a1, b0, b1) = if axis == 0 { (lo.x, hi.x, lo.z, hi.z) } else { (lo.z, hi.z, lo.x, hi.x) };
        let mid_b = (b0 + b1) / 2;
        for (edge, out_neg) in [(a0, true), (a1, false)] {
            for d in -r..=r {
                let v = edge + d;
                let hits = (b0..b1).step_by(((b1 - b0) / 8).max(1) as usize).filter(|&bb| {
                    let (o_cell, i_cell) = if axis == 0 { (IVec3::new(if out_neg { v - 1 } else { v }, 0, bb), IVec3::new(if out_neg { v } else { v - 1 }, 0, bb)) } else { (IVec3::new(bb, 0, if out_neg { v - 1 } else { v }), IVec3::new(bb, 0, if out_neg { v } else { v - 1 })) };
                    rows.iter().any(|&y| bsolid(w, o_cell + IVec3::Y * y)) && !rows.iter().any(|&y| bsolid(w, i_cell + IVec3::Y * y))
                });
                if hits.count() > 0 && best.is_none_or(|b| d.abs() < b.0.abs()) {
                    let y = lo.y as f32 * VOXEL;
                    let pt = |a: i32| (if axis == 0 { Vec3::new(a as f32, 0.0, mid_b as f32) } else { Vec3::new(mid_b as f32, 0.0, a as f32) }) * VOXEL + Vec3::Y * y;
                    best = Some((d, pt(edge), pt(v)));
                }
            }
        }
        best
    };
    let (sx, sz) = (side(0), side(2));
    let off = IVec3::new(sx.map_or(0, |s| s.0), 0, sz.map_or(0, |s| s.0));
    let (own, to) = match (sx, sz) {
        (Some(a), _) if a.0 != 0 => (a.1, a.2),
        (_, Some(b)) => (b.1, b.2),
        (Some(a), None) => (a.1, a.2),
        _ => return None,
    };
    (off != IVec3::ZERO).then_some((off, own, to, "flush"))
}

/// The pair a snap-together joins: the moving point, where it goes, a line between.
pub fn draw_pair(g: &mut Gizmos, own: Vec3, to: Vec3) {
    let c = Color::srgb(0.2, 0.95, 0.3);
    g.sphere(bevy::math::Isometry3d::from_translation(to + Vec3::Y * 0.05), 0.12, c);
    g.line(own + Vec3::Y * 0.05, to + Vec3::Y * 0.05, Color::srgb(0.95, 0.85, 0.2));
    g.line(to, to + Vec3::Y * 1.2, c);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voxel::Vox;

    /// A wall 4 m long (x 0..8 voxels), 2 m tall, one voxel thick at z = 0.
    fn wall() -> World {
        let mut w = World::default();
        for x in 0..8 {
            for y in 0..4 {
                w.set(IVec3::new(x, y, 0), Vox { mat: 11, den: 255 });
            }
        }
        w
    }

    #[test]
    fn face_points_are_the_corners_midpoints_and_centre_of_the_flat_face() {
        let w = wall();
        let (c, edges) = face_points(&w, IVec3::new(3, 1, 0), IVec3::Z);
        let has = |p: Vec3, k: Kind| c.iter().any(|x| x.kind == k && (x.p - p).length() < 1e-4);
        for p in [Vec3::new(0.0, 0.0, 0.5), Vec3::new(4.0, 0.0, 0.5), Vec3::new(0.0, 2.0, 0.5), Vec3::new(4.0, 2.0, 0.5)] {
            assert!(has(p, Kind::Endpoint), "corner {p}");
        }
        for p in [Vec3::new(2.0, 0.0, 0.5), Vec3::new(2.0, 2.0, 0.5), Vec3::new(0.0, 1.0, 0.5), Vec3::new(4.0, 1.0, 0.5)] {
            assert!(has(p, Kind::Midpoint), "midpoint {p}");
        }
        assert!(has(Vec3::new(2.0, 1.0, 0.5), Kind::Centre));
        assert_eq!(edges.len(), 4, "four straight edges round a rectangle");
        assert_eq!(c.iter().filter(|x| x.kind == Kind::Endpoint).count(), 4);
    }

    #[test]
    fn picking_takes_sketchup_priority_in_screen_space() {
        let w = wall();
        let (c, e) = face_points(&w, IVec3::new(3, 1, 0), IVec3::Z);
        let f = 1086.0;
        let eye = Vec3::new(2.0, 1.0, 5.0);
        let at = |p: Vec3| pick(&c, &e, eye, (p - eye).normalize(), f, 10.0, Some(p)).unwrap();
        // a few cm from a corner: the corner beats the edges and the face
        let k = at(Vec3::new(3.98, 1.98, 0.5));
        assert_eq!((k.kind, (k.p - Vec3::new(4.0, 2.0, 0.5)).length() < 1e-4), (Kind::Endpoint, true));
        assert_eq!(at(Vec3::new(2.02, 1.99, 0.5)).kind, Kind::Midpoint);
        let e1 = at(Vec3::new(1.0, 1.99, 0.5));
        assert_eq!(e1.kind, Kind::OnEdge);
        assert!((e1.p.y - 2.0).abs() < 1e-3, "on the top edge");
        assert_eq!(at(Vec3::new(2.01, 1.0, 0.5)).kind, Kind::Centre);
        assert_eq!(at(Vec3::new(1.2, 0.7, 0.5)).kind, Kind::OnFace);
        // the start's axis: aimed a little off the red axis, the point lands on it
        let s = Vec3::new(0.0, 0.0, 3.0);
        let aim = Vec3::new(2.5, 0.0, 3.03);
        let ax = axis_cands(eye, (aim - eye).normalize(), f, Some(s), None);
        let red = ax.iter().find(|x| x.kind == Kind::Axis(0)).expect("on red axis");
        assert!((red.p.z - 3.0).abs() < 1e-3 && (red.p.y).abs() < 1e-3 && (red.p.x - 2.5).abs() < 0.1, "{:?}", red.p);
        // a point level with a remembered one along the axis: From Point
        let ax = axis_cands(eye, (Vec3::new(4.0, 0.0, 3.0) - eye).normalize(), f, Some(s), Some(Vec3::new(4.0, 2.0, 0.5)));
        assert!(ax.iter().any(|x| x.kind == Kind::Axis(0) && x.from.is_some() && (x.p - Vec3::new(4.0, 0.0, 3.0)).length() < 1e-4));
    }

    #[test]
    fn cells_follow_the_point_and_boxes_snap_together_with_building_corners() {
        // the cell in front of a face at a corner, on the aim's side; a drag end flush at a point
        assert_eq!(cell_at(Vec3::new(4.0, 2.0, 0.5), IVec3::Z, true, Vec3::new(3.0, 1.0, 0.5)), IVec3::new(7, 3, 1));
        assert_eq!(cell_toward(Vec3::new(4.0, 0.0, 3.0), Vec3::new(0.0, 0.0, 3.0), IVec3::new(0, 0, 6)), IVec3::new(7, 0, 6));
        // a 4 x 2 x 4 box set down two voxels off the wall's end: its corner goes to the wall's
        let w = wall();
        let (off, own, to, what) = flush(&w, IVec3::new(10, 0, 1), IVec3::new(4, 2, 4), 4).expect("snaps");
        assert_eq!((off, what), (IVec3::new(-2, 0, 0), "corner"));
        assert_eq!((own, to), (Vec3::new(5.0, 0.0, 0.5), Vec3::new(4.0, 0.0, 0.5)));
        // already touching: nothing to do
        assert!(flush(&w, IVec3::new(8, 0, 1), IVec3::new(4, 2, 4), 4).is_none());
    }
}
