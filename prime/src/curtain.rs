//! Curtain walls along a path (round 11, CASTLE_GAPS #3): the STRUCTURES row's "Curtain Wall".
//! Click points (snap8 inference, axis locks and typed lengths apply), Shift+click marks a gate
//! there, then Enter / double-click / RMB finishes; clicking the first point again closes a
//! ring. B cycles the style (straight or curved through the points, round / square / no corner
//! towers), [ ] the height, typed L,W,H = segment length, thickness, height.
//! The wall is rasterised straight into voxels round its centre line (`plan`): each column takes
//! its own ground, so a foundation fills down to it and nothing floats on a slope; the top is
//! level along each `STEP_M` stretch and steps down slopes in courses. A battered outer base with
//! a plinth course, a wall walk with merlons on the outer face and a low inner parapet, inner
//! buttresses every `BUTTRESS_M`, arched gate passages, corner towers from the Tower / Square
//! Tower generators (main.rs pastes them). One undo step for all of it.

use crate::structures::Size;
use crate::voxel::VOXEL;
use bevy::prelude::*;
use std::collections::HashMap;

const RUBBLE: u8 = 10;
const CASTLE: u8 = 11;
const LIME: u8 = 12;
/// The top stays level along stretches this long (m) and steps between them.
pub const STEP_M: f32 = 4.0;
const BATTER_M: f32 = 0.75;
pub const GATE_W: f32 = 3.0;
const BUTTRESS_M: f32 = 8.0;

/// (name, curved, towers: 0 none, 1 round, 2 square)
pub const STYLES: [(&str, bool, u8); 5] = [
    ("straight, round towers", false, 1),
    ("straight, square towers", false, 2),
    ("straight, no towers", false, 0),
    ("curved", true, 0),
    ("curved, round towers", true, 1),
];

#[derive(Clone, Copy, Debug)]
pub struct Opts {
    pub style: u8,
    pub thick: f32,
    pub height: f32,
}

impl Default for Opts {
    fn default() -> Self {
        Opts { style: 0, thick: 2.5, height: 8.0 }
    }
}

impl Opts {
    pub fn curved(&self) -> bool {
        STYLES[self.style as usize % STYLES.len()].1
    }
    pub fn towers(&self) -> u8 {
        STYLES[self.style as usize % STYLES.len()].2
    }
    pub fn describe(&self) -> String {
        format!("Curtain Wall {:.1} m tall, {:.1} m thick, {}", self.height, self.thick, STYLES[self.style as usize % STYLES.len()].0)
    }
}

/// The clicked run in progress.
#[derive(Resource, Default)]
pub struct CurtainTool {
    pub pts: Vec<Vec3>,
    /// indices of points that are gates (Shift+click)
    pub gates: Vec<usize>,
    pub opts: Opts,
    pub last_click: (f64, Vec3),
}

fn cr(p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3, t: f32) -> Vec3 {
    let (t2, t3) = (t * t, t * t * t);
    0.5 * ((2.0 * p1) + (p2 - p0) * t + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2 + (3.0 * p1 - p0 - 3.0 * p2 + p3) * t3)
}

/// The wall's centre line: the points (closed: back to the first), or a Catmull-Rom spline
/// through them in ~0.5 m steps.
pub fn path(pts: &[Vec3], closed: bool, curved: bool) -> Vec<Vec3> {
    let n = pts.len();
    if n < 2 {
        return pts.to_vec();
    }
    if !curved {
        let mut v = pts.to_vec();
        if closed {
            v.push(pts[0]);
        }
        return v;
    }
    let get = |i: isize| -> Vec3 {
        if closed {
            pts[i.rem_euclid(n as isize) as usize]
        } else {
            pts[i.clamp(0, n as isize - 1) as usize]
        }
    };
    let segs = if closed { n } else { n - 1 };
    let mut out = Vec::new();
    for i in 0..segs as isize {
        let (p0, p1, p2, p3) = (get(i - 1), get(i), get(i + 1), get(i + 2));
        let steps = ((p2 - p1).length() / 0.5).ceil().max(1.0) as usize;
        for k in 0..steps {
            out.push(cr(p0, p1, p2, p3, k as f32 / steps as f32));
        }
    }
    out.push(if closed { pts[0] } else { pts[n - 1] });
    out
}

fn hlen(v: Vec3) -> f32 {
    Vec2::new(v.x, v.z).length()
}

/// Along-line positions (m) of the points of `line`.
fn stations(line: &[Vec3]) -> Vec<f32> {
    let mut s = vec![0.0; line.len()];
    for i in 1..line.len() {
        s[i] = s[i - 1] + hlen(line[i] - line[i - 1]);
    }
    s
}

/// The along-line position of the point of `line` nearest `q`.
fn station_of(line: &[Vec3], s_at: &[f32], q: Vec3) -> f32 {
    let mut best = (f32::MAX, 0.0);
    for i in 0..line.len().saturating_sub(1) {
        let (a, b) = (line[i].xz(), line[i + 1].xz());
        let u = b - a;
        let len = u.length();
        if len < 1e-5 {
            continue;
        }
        let t = ((q.xz() - a).dot(u / len)).clamp(0.0, len);
        let d = (a + u / len * t - q.xz()).length();
        if d < best.0 {
            best = (d, s_at[i] + t);
        }
    }
    best.1
}

/// The wall's voxels (cell, material) round the centre line through `pts`. `gates` are gate
/// points; the outer face (batter, merlons) faces away from the ring's middle when `closed`, else
/// away from `outer_hint` (the camera). `ground(x, z, near_y)`: the first free voxel row above
/// the ground of column (x, z) near `near_y`.
pub fn plan(pts: &[Vec3], closed: bool, gates: &[Vec3], o: &Opts, outer_hint: Vec3, ground: &dyn Fn(i32, i32, i32) -> i32) -> Vec<(IVec3, u8)> {
    let line = path(pts, closed, o.curved());
    if line.len() < 2 {
        return Vec::new();
    }
    let s_at = stations(&line);
    let total = *s_at.last().unwrap_or(&0.0);
    let hv = (o.height / VOXEL).round().max(4.0) as i32;
    let ht = (o.thick * 0.5).max(0.5);
    let vx = |m: f32| (m / VOXEL).floor() as i32;
    // the stepped top: each stretch level with its highest ground plus the height
    let steps = (total / STEP_M) as usize + 1;
    let mut top = vec![i32::MIN; steps];
    for i in 0..line.len() - 1 {
        // the ground under the centre line every half metre
        let (a, b) = (line[i], line[i + 1]);
        let n = (hlen(b - a) / 0.5).ceil().max(1.0) as usize;
        for j in 0..=n {
            let f = j as f32 / n as f32;
            let p = a.lerp(b, f);
            let g = ground(vx(p.x), vx(p.z), vx(p.y));
            let k = (((s_at[i] + (s_at[i + 1] - s_at[i]) * f) / STEP_M) as usize).min(steps - 1);
            top[k] = top[k].max(g + hv);
        }
    }
    for k in 1..steps {
        if top[k] == i32::MIN {
            top[k] = top[k - 1];
        }
    }
    for k in (0..steps.saturating_sub(1)).rev() {
        if top[k] == i32::MIN {
            top[k] = top[k + 1];
        }
    }
    // the outer side, as a sign on the left normal of the line's direction
    let left = |u: Vec2| Vec2::new(-u.y, u.x);
    let mid = line.len() / 2;
    let (ma, mb) = (line[mid.saturating_sub(1)].xz(), line[mid].xz());
    let ml = left((mb - ma).normalize_or(Vec2::X));
    let outer = if closed {
        let c = line.iter().map(|p| p.xz()).sum::<Vec2>() / line.len() as f32;
        if ((ma + mb) * 0.5 - c).dot(ml) >= 0.0 { 1.0 } else { -1.0 }
    } else if (outer_hint.xz() - (ma + mb) * 0.5).dot(ml) > 0.0 {
        -1.0
    } else {
        1.0
    };
    let gate_s: Vec<f32> = gates.iter().map(|g| station_of(&line, &s_at, *g)).collect();
    // each column near the line: (distance, signed offset outward, station)
    let reach = ht + BATTER_M + 1.2;
    let mut best: HashMap<(i32, i32), (f32, f32, f32)> = HashMap::new();
    for i in 0..line.len() - 1 {
        let (a, b) = (line[i].xz(), line[i + 1].xz());
        let u = b - a;
        let len = u.length();
        if len < 1e-5 {
            continue;
        }
        let un = u / len;
        let (lo, hi) = (a.min(b) - Vec2::splat(reach), a.max(b) + Vec2::splat(reach));
        for x in vx(lo.x)..=vx(hi.x) {
            for z in vx(lo.y)..=vx(hi.y) {
                let p = (Vec2::new(x as f32, z as f32) + 0.5) * VOXEL;
                let t = (p - a).dot(un).clamp(0.0, len);
                let q = a + un * t;
                let dist = (p - q).length();
                if dist > reach {
                    continue;
                }
                let d = (p - q).dot(left(un)) * outer;
                let e = best.entry((x, z)).or_insert((f32::MAX, 0.0, 0.0));
                if dist < e.0 {
                    *e = (dist, d, s_at[i] + t);
                }
            }
        }
    }
    let bh = o.height / 3.0;
    let gate_r = GATE_W * 0.5;
    let spring = ((o.height * 0.45).clamp(2.5, 4.0) - gate_r).max(0.5);
    let mut out = Vec::new();
    for ((x, z), (_, d, s)) in best {
        let k = ((s / STEP_M) as usize).min(steps - 1);
        let g = ground(x, z, top[k] - hv);
        let t_top = top[k].max(g + hv / 2);
        let gate = gate_s
            .iter()
            .map(|gs| {
                let dd = (s - gs).abs();
                if closed { dd.min(total - dd) } else { dd }
            })
            .fold(f32::MAX, f32::min);
        let in_gate = gate < gate_r;
        let jamb = !in_gate && gate < gate_r + 0.5;
        let merlon = s.rem_euclid(2.0) < 1.2;
        let bpos = (s.rem_euclid(BUTTRESS_M) - BUTTRESS_M * 0.5).abs() < 0.6 && s > 1.0 && s < total - 1.0;
        for y in (g - 3)..(t_top + 4) {
            let rel = (y - g) as f32 * VOXEL;
            let batter = if d > 0.0 { BATTER_M * (1.0 - rel / bh).clamp(0.0, 1.0) } else { 0.0 };
            let body = d >= -ht && d <= ht + batter && y < t_top;
            let up = y - t_top;
            let parapet = d > ht - 0.5 && d <= ht && up >= 0 && up < if merlon { 4 } else { 2 };
            let inner = d >= -ht && d < -ht + 0.5 && up == 0;
            let bfrac = rel / (0.6 * o.height);
            let buttress = bpos && d < -ht && d >= -ht - 1.0 * (1.0 - bfrac) && rel >= 0.0;
            if !(body || parapet || inner || buttress) {
                continue;
            }
            // the gate passage, through everything below its round arch
            if in_gate && y >= g {
                let arch = spring + (gate_r * gate_r - gate * gate).max(0.0).sqrt();
                if rel < arch {
                    continue;
                }
            }
            let m = if y < g || (d > ht && rel < bh) {
                RUBBLE
            } else if (rel - bh).abs() < VOXEL * 0.5 || inner || (parapet && up >= 2) || (jamb && rel < spring + gate_r + 0.5) {
                LIME
            } else {
                CASTLE
            };
            out.push((IVec3::new(x, y, z), m));
        }
    }
    out
}

/// One straight stretch as a blueprint (the STRUCTURES generator's view of a Curtain Wall): along
/// x, `s.w` long, `s.d` thick, `s.h` tall, with 3 footing rows under its ground.
pub fn straight(s: Size) -> crate::blueprint::Blueprint {
    let len = s.w.max(8) as f32 * VOXEL;
    let o = Opts { style: 2, thick: (s.d as f32 * VOXEL).clamp(1.0, 8.0), height: (s.h as f32 * VOXEL).max(3.0) };
    let z0 = o.thick * 0.5 + 2.0;
    let cells = plan(&[Vec3::new(0.0, 0.0, z0), Vec3::new(len, 0.0, z0)], false, &[], &o, Vec3::new(len * 0.5, 2.0, -50.0), &|_, _, _| 3);
    let lo = cells.iter().fold(IVec3::MAX, |a, c| a.min(c.0));
    let hi = cells.iter().fold(IVec3::MIN, |a, c| a.max(c.0));
    let mut b = crate::blueprint::Blueprint::new("Curtain Wall", (hi - lo + IVec3::ONE).max(IVec3::ONE), false);
    for (c, m) in cells {
        b.set(c - lo, crate::voxel::Vox { mat: m, den: 255 });
    }
    b
}

/// Corner towers: (where, generator, size) at the clicked points (a straight open wall: its ends
/// and corners), sized from the wall.
pub fn towers(pts: &[Vec3], o: &Opts) -> Vec<(Vec3, &'static str, Size)> {
    let name = match o.towers() {
        1 => "Tower",
        2 => "Square Tower",
        _ => return Vec::new(),
    };
    let w = ((o.thick + 3.5) / VOXEL).round().max(8.0) as i32;
    let h = ((o.height + 4.0) / VOXEL).round() as i32;
    pts.iter().map(|p| (*p, name, Size { w, d: w, h })).collect()
}

/// The ghost: the whole wall as lines (both faces at the ground and at the top, posts at the
/// points), the run to the aim included.
pub fn preview(g: &mut Gizmos, pts: &[Vec3], aim: Option<Vec3>, closing: bool, o: &Opts) {
    let mut p: Vec<Vec3> = pts.to_vec();
    if let Some(a) = aim.filter(|_| !closing) {
        p.push(a);
    }
    let line = path(&p, closing, o.curved());
    let ht = o.thick * 0.5;
    let (c0, c1) = (Color::srgb(0.95, 0.8, 0.3), Color::srgba(0.95, 0.8, 0.3, 0.55));
    for w in line.windows(2) {
        let u = Vec2::new(w[1].x - w[0].x, w[1].z - w[0].z).normalize_or(Vec2::X);
        let n = Vec3::new(-u.y, 0.0, u.x) * ht;
        for off in [n, -n] {
            g.line(w[0] + off, w[1] + off, c1);
            g.line(w[0] + off + Vec3::Y * o.height, w[1] + off + Vec3::Y * o.height, c0);
        }
    }
    for q in &p {
        g.line(*q, *q + Vec3::Y * o.height, c0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cells(v: &[(IVec3, u8)]) -> std::collections::HashSet<IVec3> {
        v.iter().map(|c| c.0).collect()
    }

    #[test]
    fn a_straight_wall_has_its_walk_merlons_buttresses_and_a_gate() {
        let o = Opts { style: 2, thick: 2.5, height: 8.0 };
        let (a, b) = (Vec3::new(0.0, 0.0, 0.25), Vec3::new(20.0, 0.0, 0.25));
        let flat = |_: i32, _: i32, _: i32| 0;
        let w = plan(&[a, b], false, &[], &o, Vec3::new(10.0, 2.0, -30.0), &flat);
        let c = cells(&w);
        // the centre column stands from below the ground to the walk (16 rows), nothing over it
        assert!((-3..16).all(|y| c.contains(&IVec3::new(10, y, 0))) && !c.contains(&IVec3::new(10, 16, 0)));
        // the outer face is away from the camera (+z): merlons there rise 2 m over the walk,
        // crenels between them 1 m
        let outer_top = |x: i32| (16..22).filter(|y| c.contains(&IVec3::new(x, *y, 2))).count();
        let tops: Vec<usize> = (0..40).map(outer_top).collect();
        assert!(tops.contains(&4) && tops.contains(&2), "merlons and crenels: {tops:?}");
        // a battered base: the outer side reaches farther out at the ground than at the walk
        assert!(c.contains(&IVec3::new(10, 0, 3)) && !c.contains(&IVec3::new(10, 12, 3)));
        // buttresses on the inner side (-z) at 4 m, 12 m
        assert!(c.contains(&IVec3::new(8, 1, -3)) && !c.contains(&IVec3::new(16, 1, -3)));
        // a gate in the middle: a passage under a round arch, wall above it
        let gw = plan(&[a, b], false, &[Vec3::new(10.0, 0.0, 0.25)], &o, Vec3::new(10.0, 2.0, -30.0), &flat);
        let gc = cells(&gw);
        assert!(!gc.contains(&IVec3::new(20, 1, 0)) && !gc.contains(&IVec3::new(20, 5, 0)), "passage");
        assert!(gc.contains(&IVec3::new(20, 12, 0)) && gc.contains(&IVec3::new(20, -1, 0)), "wall over it, footing under it");
    }

    #[test]
    fn up_a_slope_every_column_reaches_its_ground_and_the_top_steps() {
        let o = Opts { style: 2, thick: 2.0, height: 6.0 };
        // the ground rises 1 voxel every 2 voxels along x
        let slope = |x: i32, _: i32, _: i32| x / 2;
        let w = plan(&[Vec3::new(0.0, 0.0, 0.0), Vec3::new(30.0, 15.0, 0.0)], false, &[], &o, Vec3::new(15.0, 5.0, -30.0), &slope);
        let c = cells(&w);
        let cols: std::collections::HashSet<(i32, i32)> = w.iter().map(|q| (q.0.x, q.0.z)).collect();
        for (x, z) in &cols {
            assert!(c.contains(&IVec3::new(*x, x / 2, *z)), "column {x},{z} floats");
        }
        let walk = |x: i32| (0..80).rev().find(|y| c.contains(&IVec3::new(x, *y, 0))).unwrap();
        let (w0, w1) = (walk(4), walk(56));
        assert!(w1 > w0 + 10, "the top steps up the slope: {w0} -> {w1}");
    }

    #[test]
    fn a_curved_closed_ring_is_round_with_its_batter_outside() {
        let o = Opts { style: 3, thick: 2.0, height: 6.0 };
        let r = 10.0;
        let pts: Vec<Vec3> = (0..4).map(|k| {
            let a = k as f32 * std::f32::consts::FRAC_PI_2;
            Vec3::new(a.cos() * r, 0.0, a.sin() * r)
        }).collect();
        let line = path(&pts, true, true);
        assert!((line[0] - *line.last().unwrap()).length() < 1e-4, "closed");
        let rad: Vec<f32> = line.iter().map(|p| p.xz().length()).collect();
        let (lo, hi) = rad.iter().fold((f32::MAX, 0.0f32), |(l, h), r| (l.min(*r), h.max(*r)));
        assert!(lo > 8.5 && hi < 10.5, "a smooth ring, not a square: {lo}..{hi}");
        let w = plan(&pts, true, &[], &o, Vec3::ZERO, &|_, _, _| 0);
        // the batter is on the outside: at the ground the wall reaches farther out than higher
        // up, while its inner face stays put
        let reach = |row: i32| {
            let rs: Vec<f32> = w.iter().filter(|q| q.0.y == row).map(|q| (Vec2::new(q.0.x as f32, q.0.z as f32) + 0.5) * VOXEL).filter(|p| p.normalize().dot(Vec2::new(0.6, 0.8)) > 0.995).map(|p| p.length()).collect();
            (rs.iter().cloned().fold(f32::MAX, f32::min), rs.iter().cloned().fold(0.0, f32::max))
        };
        let ((in0, out0), (in8, out8)) = (reach(0), reach(8));
        assert!(out0 - out8 > 0.4 && (in0 - in8).abs() < 0.3, "batter outside: ground {in0}..{out0}, up {in8}..{out8}");
        assert_eq!(towers(&pts, &Opts { style: 4, ..o }).len(), 4);
    }
}
