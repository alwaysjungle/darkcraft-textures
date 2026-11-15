//! Dress Structure: one click on any building and the engine finds its doors, windows, wall
//! tops, rooms and outside corners, and dresses them in a style (gothic castle, cathedral,
//! village house, crypt ruin) as one undoable step.

use super::trace::{self, TrimAt};
use super::{def, new_id, Mode, Obb, Piece};
use crate::voxel::{family, Family, World, VOXEL};
use bevy::math::{IVec3, Quat, Vec2, Vec3};
use std::collections::{HashMap, HashSet, VecDeque};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Style {
    Castle,
    Cathedral,
    Village,
    Crypt,
    Fortress,
    Manor,
    /// the cathedral style raised to a royal capital's grandeur (`royal::royal_from`)
    Royal,
}

pub const STYLES: [(&str, Style); 7] = [
    ("Dress: Gothic Castle", Style::Castle),
    ("Dress: Cathedral", Style::Cathedral),
    ("Dress: Village House", Style::Village),
    ("Dress: Crypt Ruin", Style::Crypt),
    ("Dress: Fortress", Style::Fortress),
    ("Dress: Ruined Manor", Style::Manor),
    ("Dress: Royal Capital", Style::Royal),
];

/// The dress style that suits a structure kit (None: leave it plain).
pub fn style_for_kit(name: &str) -> Option<Style> {
    Some(match name {
        "Castle Keep" | "Gatehouse" | "Curtain Wall" | "Ruined Watchtower" | "Round Tower" => Style::Castle,
        "Ruined Cathedral" | "Ruined Chapel" => Style::Cathedral,
        "Village Hut" => Style::Village,
        "Crypt Chamber" | "Catacomb Junction" => Style::Crypt,
        "Palisade" => Style::Fortress,
        _ => return None,
    })
}

pub fn style_of(name: &str) -> Option<Style> {
    STYLES.iter().find(|s| s.0 == name).map(|s| s.1)
}

fn building(w: &World, p: IVec3) -> bool {
    let v = w.get(p);
    v.solid() && family(v.mat) == Family::Building
}

/// The structure under the aim: building voxels connected to `hit`, with their bounds.
pub fn structure(w: &World, hit: IVec3, max: usize) -> Option<(IVec3, IVec3, usize)> {
    if !building(w, hit) {
        return None;
    }
    let mut seen: HashSet<IVec3> = HashSet::new();
    let mut q = VecDeque::new();
    seen.insert(hit);
    q.push_back(hit);
    let (mut lo, mut hi) = (hit, hit);
    while let Some(p) = q.pop_front() {
        lo = lo.min(p);
        hi = hi.max(p);
        for d in [IVec3::X, IVec3::NEG_X, IVec3::Y, IVec3::NEG_Y, IVec3::Z, IVec3::NEG_Z] {
            let n = p + d;
            if !seen.contains(&n) && building(w, n) {
                if seen.len() >= max {
                    return None;
                }
                seen.insert(n);
                q.push_back(n);
            }
        }
    }
    Some((lo, hi, seen.len()))
}

struct Opening {
    lo: Vec3,
    hi: Vec3,
    n: Vec3,
    u: Vec3,
    t: f32,
    /// walkable floor on both sides at the sill
    door: bool,
    /// floor inside at the sill (a door, or a loading door over a drop)
    sill: bool,
    wid: f32,
    hgt: f32,
    /// how many cells (0..=3) the outer face runs flat beside both jambs, the row over the
    /// head flat too: a surround is fitted only as far out as this (`fits_face`)
    face: i32,
}

/// Does a surround reaching `cells` past the jambs fit the opening's face?
fn fits_face(o: &Opening, cells: i32) -> bool {
    o.face >= cells
}

/// A seed for an ornament from the dressing's seed and where it goes: adding one leaves the
/// draws of everything after it (rooms, furniture) as they were.
fn mix(seed: u32, q: Vec3) -> u32 {
    let c = (q * 4.0).round().as_ivec3();
    (seed ^ 0x9e37_79b9).wrapping_mul(747796405) ^ (c.x as u32).wrapping_mul(2654435761) ^ (c.y as u32).wrapping_mul(40503) ^ (c.z as u32).wrapping_mul(2246822519)
}

/// Opening fittings with a head over the opening (an ornament set over them must clear it),
/// and those of them that are arched (they carry their own label mould).
const HEADED: &[&str] = &["Tracery Window", "Pointed Arch", "Round Arch", "Gothic Portal", "Window Frame", "Door Surround"];
const ARCHED: &[&str] = &["Tracery Window", "Pointed Arch", "Round Arch", "Gothic Portal"];

/// A fitting's mesh on its opening's face: (x0, x1) along the wall from the opening's corner,
/// (y0, y1) up from its sill.
fn face_extent(p: &Piece, o: &Opening) -> Option<(f32, f32, f32, f32)> {
    super::build(p).md.pos.iter().map(|q| Vec3::from(*q)).filter(|q| q.is_finite()).fold(None, |e, q| {
        let (x, y) = ((q - o.lo).dot(o.u), q.y - o.lo.y);
        Some(e.map_or((x, x, y, y), |(a, b, c, d): (f32, f32, f32, f32)| (a.min(x), b.max(x), c.min(y), d.max(y))))
    })
}

/// The face runs flat under a box on it (x along `u` and y up from `lo`): building just behind
/// the face plane and open air just in front, sampled every 0.25 m, `hole` (an opening's width
/// and height from `lo`) left out. The arch surrounds' `face` test, for anything else hung on
/// a face: pediments and hood moulds, an oculus, a sheet of ivy.
fn flat_face(w: &World, lo: Vec3, u: Vec3, n: Vec3, (x0, x1, y0, y1): (f32, f32, f32, f32), hole: (f32, f32)) -> bool {
    let vox = |q: Vec3| IVec3::new((q.x / VOXEL).floor() as i32, (q.y / VOXEL).floor() as i32, (q.z / VOXEL).floor() as i32);
    let steps = |a: f32, b: f32| {
        let k = ((b - a) / 0.25).ceil().max(1.0) as usize;
        (0..=k).map(move |i| a + (b - a) * i as f32 / k as f32)
    };
    steps(x0 + 0.02, x1 - 0.02).all(|x| {
        steps(y0 + 0.02, y1 - 0.02).all(|y| {
            if x > 0.0 && x < hole.0 && y > 0.0 && y < hole.1 {
                return true;
            }
            let q = lo + u * x + Vec3::Y * y;
            building(w, vox(q - n * (VOXEL * 0.5))) && !w.solid(vox(q + n * (VOXEL * 0.5)))
        })
    })
}

fn clear_up(w: &World, p: IVec3) -> i32 {
    (0..40).take_while(|&k| !w.solid(p + IVec3::Y * k)).count() as i32
}

/// Openings through the structure's walls: short bounded passages (wall thickness <= 4
/// voxels) under a lintel, grouped; each oriented to face the outside.
fn openings(w: &World, lo: IVec3, hi: IVec3) -> Vec<Opening> {
    let mut out = Vec::new();
    for (ax, perp) in [(IVec3::X, IVec3::Z), (IVec3::Z, IVec3::X)] {
        // ax = along the wall (bounded), perp = through the wall
        let bounded = |a: IVec3| -> Option<(i32, i32)> {
            let l = (1..=6).find(|&i| w.solid(a - ax * i))?;
            let r = (1..=6).find(|&i| w.solid(a + ax * i))?;
            Some((l, r))
        };
        let cand = |a: IVec3| -> bool {
            if w.solid(a) || bounded(a).is_none() || !(1..=10).any(|k| w.solid(a + IVec3::Y * k)) {
                return false;
            }
            // through: both ways the passage opens up within 4 clear cells - into open space, or
            // into a room clearly wider than the opening (corridors stay the same width). Only
            // along open cells: a round room's edge, narrowing into its wall, isn't a passage
            // just because the outside is within 4 cells through the wall
            let here = bounded(a).map(|(l, r)| l + r).unwrap_or(0);
            let opens = |s: i32| {
                (1..=4).map(|k| a + perp * (k * s)).take_while(|c| !w.solid(*c)).any(|c| bounded(c).is_none_or(|(l, r)| l + r >= here + 3))
            };
            opens(1) && opens(-1)
        };
        let mut cells: HashSet<IVec3> = HashSet::new();
        for z in lo.z - 1..=hi.z + 1 {
            for y in lo.y..=hi.y {
                for x in lo.x - 1..=hi.x + 1 {
                    let a = IVec3::new(x, y, z);
                    if cand(a) {
                        cells.insert(a);
                    }
                }
            }
        }
        let mut done: HashSet<IVec3> = HashSet::new();
        // in a fixed order: a HashSet's order changes from run to run, which reordered the
        // openings and with them every seed the dresser draws after (room types, furniture)
        let mut order: Vec<IVec3> = cells.iter().copied().collect();
        order.sort_unstable_by_key(|c| (c.y, c.z, c.x));
        for &c in &order {
            if done.contains(&c) {
                continue;
            }
            let mut comp = Vec::new();
            let mut q = VecDeque::new();
            q.push_back(c);
            done.insert(c);
            while let Some(p) = q.pop_front() {
                comp.push(p);
                for d in [ax, -ax, IVec3::Y, IVec3::NEG_Y, perp, -perp] {
                    let n = p + d;
                    if cells.contains(&n) && !done.contains(&n) {
                        done.insert(n);
                        q.push_back(n);
                    }
                }
            }
            if comp.len() < 3 {
                continue;
            }
            // a door that runs on into a narrow lobby behind the wall takes in the lobby's cells,
            // which stand under no lintel and leave the box half empty: keep only the layers
            // through the wall, each under a lintel across its width
            let (tl, th) = comp.iter().fold((i32::MAX, i32::MIN), |(a, b), c| (a.min(c.dot(perp)), b.max(c.dot(perp))));
            if th > tl {
                let lintelled = |t: i32| {
                    let cs: Vec<IVec3> = comp.iter().copied().filter(|c| c.dot(perp) == t).collect();
                    let (ua, ub) = cs.iter().fold((i32::MAX, i32::MIN), |(a, b), c| (a.min(c.dot(ax)), b.max(c.dot(ax))));
                    let yb = cs.iter().map(|c| c.y).max().unwrap_or(0);
                    !cs.is_empty() && (ua..=ub).all(|uu| w.solid(ax * uu + perp * t + IVec3::Y * (yb + 1)))
                };
                let keep: Vec<i32> = (tl..=th).filter(|&t| lintelled(t)).collect();
                if !keep.is_empty() && keep.len() < (th - tl + 1) as usize {
                    comp.retain(|c| keep.contains(&c.dot(perp)));
                }
            }
            let (mut a0, mut a1) = (IVec3::splat(i32::MAX), IVec3::splat(i32::MIN));
            for p in &comp {
                a0 = a0.min(*p);
                a1 = a1.max(*p);
            }
            let along = |v: IVec3| v.dot(ax);
            let thr = |v: IVec3| v.dot(perp);
            let (u0, u1) = (along(a0), along(a1));
            let (t0, t1) = (thr(a0), thr(a1));
            let (y0, y1) = (a0.y, a1.y);
            let wid_c = u1 - u0 + 1;
            if wid_c > 10 || y1 - y0 + 1 > 16 || t1 - t0 + 1 > 5 {
                continue;
            }
            // only clean rectangular openings (doors, windows), not ruin breaches
            let boxv = (wid_c * (y1 - y0 + 1) * (t1 - t0 + 1)) as f32;
            if (comp.len() as f32) < boxv * 0.8 {
                continue;
            }
            let lintel_ok = (u0..=u1).all(|uu| w.solid(ax * uu + perp * ((t0 + t1) / 2) + IVec3::Y * (y1 + 1)));
            if !lintel_ok {
                continue;
            }
            // which side is outside: more open sky beyond the passage
            let mid_u = (u0 + u1) / 2;
            let at = |u: i32, t: i32, y: i32| ax * u + perp * t + IVec3::Y * y;
            let sky_hi = clear_up(w, at(mid_u, t1 + 1, y0));
            let sky_lo = clear_up(w, at(mid_u, t0 - 1, y0));
            let (face_t, nv) = if sky_hi >= sky_lo { (t1 + 1, perp) } else { (t0, -perp) };
            let n = nv.as_vec3();
            let u = Vec3::new(-n.z, 0.0, n.x);
            // corners on the face plane
            let face = |uu: i32, yy: i32| -> Vec3 { (ax * uu).as_vec3() + (perp * face_t).as_vec3() + Vec3::Y * yy as f32 };
            let c0 = face(u0, y0);
            let c1 = face(u1 + 1, y0);
            let (cl, cr) = if (c1 - c0).dot(u) >= 0.0 { (c0, c1) } else { (c1, c0) };
            let lo_m = cl * VOXEL;
            let hi_m = (cr + Vec3::Y * (y1 + 1 - y0) as f32) * VOXEL;
            // a door has walkable floor on both sides at its sill; an opening with floor only on
            // the inside (high in a keep's wall, over the drop) is a window or a loading door
            let (wall_t, front_t) = if nv == perp { (t1, t1 + 1) } else { (t0, t0 - 1) };
            let inside = at(mid_u, if nv == perp { t0 - 1 } else { t1 + 1 }, y0);
            let sill = trace::floor_row(w, inside) >= y0 - 1;
            let door = sill && trace::floor_row(w, at(mid_u, front_t, y0)) >= y0 - 1;
            // a door stands in a wall: a gap beside a free-standing post (a prop under a
            // palisade's walkway), open along the wall past it and with no wall running off it
            // through the thickness, is no door
            let tm = (t0 + t1) / 2;
            let post = |ju: i32, away: i32| {
                [y0, (y0 + y1) / 2].iter().all(|&yy| w.solid(at(ju, tm, yy)) && !w.solid(at(ju + away, tm, yy)) && !w.solid(at(ju, t0 - 1, yy)) && !w.solid(at(ju, t1 + 1, yy)))
            };
            if door && (post(u0 - 1, -1) || post(u1 + 1, 1)) {
                continue;
            }
            // the outer face beside the jambs and over the head: flat where the wall stands just
            // behind the face plane and open air just in front of it, cell by cell (a round
            // tower's stepped face, a palisade's posts or a ruined jamb are not flat)
            let flat_at = |uu: i32, yy: i32| w.solid(at(uu, wall_t, yy)) && !w.solid(at(uu, front_t, yy));
            let side = |s: i32| (1..=3).take_while(|&k| (y0..=y1 + 1).all(|yy| flat_at(if s < 0 { u0 - k } else { u1 + k }, yy))).count() as i32;
            let head = (u0..=u1).all(|uu| flat_at(uu, y1 + 1));
            let face = if head { side(-1).min(side(1)) } else { 0 };
            if std::env::var("WP_DRESS_DEBUG").is_ok() {
                eprintln!("OPENING at {:?} n {n} wid {} hgt {} t {} sill {sill} door {door} face {face}", lo_m, wid_c as f32 * VOXEL, (y1 - y0 + 1) as f32 * VOXEL, (t1 - t0 + 1) as f32 * VOXEL);
            }
            out.push(Opening { lo: lo_m, hi: hi_m, n, u, t: (t1 - t0 + 1) as f32 * VOXEL, door, sill, wid: wid_c as f32 * VOXEL, hgt: (y1 - y0 + 1) as f32 * VOXEL, face });
        }
    }
    out
}

/// The outer (convex) corners of a closed top outline (`dir x Y` points off the top): each
/// corner's point and outward bisector, one per corner. Stretches under 1.1 m (a voxel jog, a
/// chamfer) belong to the corner they sit in, which counts when its whole turn is convex and
/// 50 to 135 degrees; inner corners and the ends of thin walls are skipped. The point is the
/// corner itself (a chamfer's middle), so the gargoyle's mounting block sits on the arris with
/// its body out over the drop. A round top (gentle facets, no corners) takes up to eight of
/// its vertices, evenly round it.
fn outer_corners(pts: &[Vec3], round: bool) -> Vec<(Vec3, Vec3)> {
    let n = pts.len();
    if n < 3 {
        return Vec::new();
    }
    let dir = |i: usize| {
        let d = pts[(i + 1) % n] - pts[i % n];
        Vec3::new(d.x, 0.0, d.z)
    };
    let out_of = |d: Vec3| Vec3::new(-d.z, 0.0, d.x).normalize_or_zero();
    // the signed turn at vertex i (from stretch i - 1 into stretch i), convex positive
    let turn = |i: usize| {
        let (a, b) = (dir(i + n - 1), dir(i));
        (-(a.x * b.z - a.z * b.x)).atan2(a.x * b.x + a.z * b.z)
    };
    // a round top, or one that only bends gently (a voxel circle that isn't quite round, an
    // octagon): no corner turns 75 degrees
    if round || (n >= 6 && (0..n).all(|i| (-0.05..1.3).contains(&turn(i)))) {
        let k = (n / 2).clamp(1, 8);
        return (0..k)
            .map(|j| j * n / k)
            .filter(|&i| turn(i) > 0.0)
            .map(|i| (pts[i], (out_of(dir(i + n - 1)) + out_of(dir(i))).normalize_or_zero()))
            .filter(|(_, o)| *o != Vec3::ZERO)
            .collect();
    }
    let long: Vec<usize> = (0..n).filter(|&i| dir(i).length() >= 1.1).collect();
    let mut out = Vec::new();
    for (j, &a) in long.iter().enumerate() {
        let b = long[(j + 1) % long.len()];
        // the corner's vertices: the end of stretch a to the start of stretch b
        let m = (b + n - a - 1) % n + 1;
        let vs: Vec<usize> = (0..m).map(|k| (a + 1 + k) % n).collect();
        let total: f32 = vs.iter().map(|&v| turn(v)).sum();
        let bis = (out_of(dir(a)) + out_of(dir(b))).normalize_or_zero();
        if !(0.87..=2.36).contains(&total) || bis == Vec3::ZERO {
            continue;
        }
        let q = if m == 1 { pts[vs[0]] } else { vs.iter().fold(Vec3::ZERO, |s, &v| s + pts[v]) / m as f32 };
        out.push((q, bis));
    }
    out
}

/// Is a top outline round (a voxel circle, an octagon)? Judged on its convex hull about the
/// middle of its bounds, so a ladder hatch notching the top doesn't make a round tower square.
fn round_top(pts: &[Vec3]) -> bool {
    let flat: Vec<Vec2> = pts.iter().map(|q| Vec2::new(q.x, q.z)).collect();
    let (lo, hi) = flat.iter().fold((Vec2::MAX, Vec2::MIN), |(a, b), q| (a.min(*q), b.max(*q)));
    let c = (lo + hi) * 0.5;
    let hull = super::pieces17::hull2(&flat);
    let (rmin, rmax) = hull.iter().map(|q| (*q - c).length()).fold((f32::MAX, 0.0f32), |(a, b), r| (a.min(r), b.max(r)));
    hull.len() >= 8 && rmin > rmax * 0.75
}

/// Is the box under a ceiling (`rlo`..`rhi`, metres, `rlo.y` the ceiling's underside) a
/// boxed room: open under a solid ceiling over all of it and walled round its edges, the top
/// 1.5 m down (where a vault springs)? 97% of the cells and 85% of the wall (windows) must be.
fn boxed_room(w: &World, rlo: Vec3, rhi: Vec3, floor: f32) -> bool {
    let c = |v: f32| (v / VOXEL).round() as i32;
    let (x0, x1, z0, z1) = (c(rlo.x), c(rhi.x) - 1, c(rlo.z), c(rhi.z) - 1);
    let ya = c(rlo.y) - 1;
    let down = c(rlo.y - floor).clamp(1, 3);
    let (mut cov, mut cells) = (0, 0);
    for x in x0..=x1 {
        for z in z0..=z1 {
            cells += 1;
            cov += ((0..down).all(|k| !w.solid(IVec3::new(x, ya - k, z))) && w.solid(IVec3::new(x, ya + 1, z))) as i32;
        }
    }
    let ring: Vec<(i32, i32)> = (x0..=x1).flat_map(|x| [(x, z0 - 1), (x, z1 + 1)]).chain((z0..=z1).flat_map(|z| [(x0 - 1, z), (x1 + 1, z)])).collect();
    let walled = ring.iter().map(|&(x, z)| (0..down).filter(|&k| w.solid(IVec3::new(x, ya - k, z))).count() as i32).sum::<i32>();
    cells > 0 && cov * 100 >= cells * 97 && walled * 100 >= ring.len() as i32 * down * 85
}

fn piece(name: &str, seed: u32) -> Option<Piece> {
    let d = def(name)?;
    Some(Piece { id: new_id(), def: d.name, scale: 1.0, h: 4.0, seed, ..Default::default() })
}

/// A door's clearance: its passage and `DOOR_CLEAR` in front of and behind it, to head height.
const DOOR_CLEAR: f32 = 0.7;
fn door_clearance(o: &Opening) -> Obb {
    let m = (o.lo + o.hi) * 0.5 - o.n * (o.t * 0.5);
    Obb { c: Vec2::new(m.x, m.z), half: Vec2::new(o.wid * 0.5, o.t * 0.5 + DOOR_CLEAR), yaw: o.n.x.atan2(o.n.z), y0: o.lo.y + 0.05, y1: o.lo.y + o.hgt.min(2.3) }
}

/// The frame a piece is built in: a wall piece faces out along its normal, the rest turn by yaw.
fn frame_yaw(p: &Piece) -> f32 {
    if p.def().mode == Mode::Wall && p.nrm.length_squared() > 0.25 {
        p.nrm.x.atan2(p.nrm.z)
    } else {
        p.yaw
    }
}

/// A piece's box in its own frame from its built mesh (plan box and height range), and whether
/// it is solid (has colliders); a tree stands on its trunk (its collider), not its whole crown.
fn footprint(p: &Piece) -> Option<(Obb, bool)> {
    let mb = super::build(p);
    let pos: Vec<Vec3> = mb.md.pos.iter().map(|q| Vec3::from(*q)).filter(|q| q.is_finite()).collect();
    if pos.is_empty() {
        return None;
    }
    let (lo, hi) = pos.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(a, b), q| (a.min(*q), b.max(*q)));
    let yaw = frame_yaw(p);
    let rot = Quat::from_rotation_y(yaw);
    let o = p.pts.first().copied().unwrap_or((lo + hi) * 0.5);
    let inv = rot.inverse();
    let (l0, l1) = pos.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(a, b), q| {
        let l = inv * (*q - o);
        (a.min(l), b.max(l))
    });
    let lc = (l0 + l1) * 0.5;
    let wc = o + rot * Vec3::new(lc.x, 0.0, lc.z);
    let mut b = Obb { c: Vec2::new(wc.x, wc.z), half: Vec2::new((l1.x - l0.x) * 0.5, (l1.z - l0.z) * 0.5), yaw, y0: lo.y, y1: hi.y };
    let cols = super::colliders(p, lo, hi);
    if let [c] = cols.as_slice() {
        if c.half.x * c.half.y < 0.25 * b.half.x * b.half.y {
            b = *c;
        }
    }
    Some((b, !cols.is_empty()))
}

fn plan_axes(o: &Obb) -> (Vec2, Vec2) {
    let r = Quat::from_rotation_y(o.yaw);
    let (x, z) = (r * Vec3::X, r * Vec3::Z);
    (Vec2::new(x.x, x.z), Vec2::new(z.x, z.z))
}

/// How far two boxes interpenetrate in plan (least overlap over the separating axes; < 0 apart).
fn plan_depth(a: &Obb, b: &Obb) -> f32 {
    let (ax, az) = plan_axes(a);
    let (bx, bz) = plan_axes(b);
    let d = b.c - a.c;
    [ax, az, bx, bz]
        .iter()
        .map(|&k| a.half.x * ax.dot(k).abs() + a.half.y * az.dot(k).abs() + b.half.x * bx.dot(k).abs() + b.half.y * bz.dot(k).abs() - d.dot(k).abs())
        .fold(f32::MAX, f32::min)
}

fn rise_overlap(a: &Obb, b: &Obb) -> f32 {
    a.y1.min(b.y1) - a.y0.max(b.y0)
}

/// A point of a box: `i`, `j` in -1..1 across and along it, at height `y`.
fn box_at(o: &Obb, i: f32, j: f32, y: f32) -> Vec3 {
    let (x, z) = plan_axes(o);
    let p = o.c + x * (o.half.x * i) + z * (o.half.y * j);
    Vec3::new(p.x, y, p.y)
}

fn in_plan(o: &Obb, q: Vec3) -> bool {
    let (x, z) = plan_axes(o);
    let d = Vec2::new(q.x, q.z) - o.c;
    d.dot(x).abs() <= o.half.x + 0.02 && d.dot(z).abs() <= o.half.y + 0.02
}

/// Pairs meant to meet: seats drawn up to tables and desks (a chest at a bed's foot may touch
/// it, within the 5 cm every pair is allowed, but not stand in it).
fn meant_to_meet(a: &str, b: &str) -> bool {
    let seat = |n: &str| ["Chair", "Stool", "Bench"].iter().any(|s| n.contains(s));
    let table = |n: &str| ["Table", "Desk"].iter().any(|s| n.contains(s));
    (seat(a) && table(b)) || (seat(b) && table(a))
}

/// Floor, wall and hung pieces that `settle` fits; structure (buttresses, pilasters) and
/// creepers, which are meant to hug or key into the masonry, stay as placed; so does a pulpit,
/// built against its pier, and a pinnacle: it stands on a parapet's corner (a piece, which the
/// floor snap can't see and would drop it through) or, round a royal dome, where
/// `seat_crown_pinnacles` set it on the wall head.
fn settles(p: &Piece) -> Option<Mode> {
    const FIXED: &[&str] = &["Buttress", "Flying Buttress", "Pilaster", "Corbel", "Rose Window", "Oculus Window", "Rusticated Base", "Pulpit", "Pinnacle"];
    if FIXED.contains(&p.def) || ["Ivy", "Cobweb", "Moss", "Vine", "Creeper", "Roots"].iter().any(|n| p.def.contains(n)) {
        return None;
    }
    match p.def().mode {
        m @ (Mode::Floor | Mode::Wall | Mode::Hang) => Some(m),
        _ => None,
    }
}

fn solid_at(w: &World, q: Vec3) -> bool {
    w.solid(IVec3::new((q.x / VOXEL).floor() as i32, (q.y / VOXEL).floor() as i32, (q.z / VOXEL).floor() as i32))
}

/// The move that puts a piece on the surface it belongs on: a wall piece back onto (or out of)
/// its wall along its normal, a floor piece down onto (or up out of) the floor under it.
fn snap(w: &World, mode: Mode, p: &Piece, f: &Obb) -> Vec3 {
    let s = |q: Vec3| solid_at(w, q);
    let Some(&a) = p.pts.first() else { return Vec3::ZERO };
    match mode {
        Mode::Wall => {
            let n = p.nrm.normalize_or_zero();
            if n == Vec3::ZERO {
                return Vec3::ZERO;
            }
            let q = Vec3::new(a.x, (f.y0 + f.y1) * 0.5, a.z);
            if s(q + n * 0.02) {
                // built into the wall: out to its face
                (1..=50).map(|k| k as f32 * 0.02).find(|t| !s(q + n * (0.02 + t))).map_or(Vec3::ZERO, |t| n * t)
            } else if !s(q - n * 0.06) {
                // standing off the wall: back to its face
                (1..=60).map(|k| k as f32 * 0.02).find(|t| s(q - n * (t + 0.02))).map_or(Vec3::ZERO, |t| -n * t)
            } else {
                Vec3::ZERO
            }
        }
        Mode::Floor => {
            let q = Vec3::new(f.c.x, a.y, f.c.y);
            if s(q + Vec3::Y * 0.05) {
                (1..=12).map(|k| k as f32 * 0.05).find(|t| !s(q + Vec3::Y * (0.05 + t))).map_or(Vec3::ZERO, |t| Vec3::Y * t)
            } else if !(1..=4).any(|k| s(q - Vec3::Y * (k as f32 * 0.05))) {
                // down onto the top of the first solid voxel within 1.6 m
                (1..=32).map(|k| k as f32 * 0.05).find(|t| s(q - Vec3::Y * *t)).map_or(Vec3::ZERO, |t| {
                    let top = ((a.y - t) / VOXEL).floor() * VOXEL + VOXEL;
                    Vec3::Y * (top - a.y)
                })
            } else {
                Vec3::ZERO
            }
        }
        _ => Vec3::ZERO,
    }
}

/// Does the piece (box `f`) fit: nothing solid inside it, something under, behind or over it,
/// no kept piece through it and, if it is solid, no door's clearance.
fn fits(w: &World, mode: Mode, p: &Piece, f: &Obb, solid: bool, kept: &[(&'static str, Obb)], doors: &[Obb]) -> bool {
    misfit(w, mode, p, f, solid, kept, doors).is_none()
}

/// Why a piece doesn't fit (None: it does): the kept piece it runs into, or the check it fails.
fn misfit(w: &World, mode: Mode, p: &Piece, f: &Obb, solid: bool, kept: &[(&'static str, Obb)], doors: &[Obb]) -> Option<&'static str> {
    let s = |q: Vec3| solid_at(w, q);
    let base = if mode == Mode::Floor { p.pts.first().map_or(f.y0, |a| a.y.clamp(f.y0, f.y1)) } else { f.y0 };
    let hgt = f.y1 - base;
    // out to the box's ends (a pew's end in the wall), short of a flush face
    let span = [-0.97f32, -0.5, 0.0, 0.5, 0.97];
    // a floor (voxels, or the top of a kept piece) under two thirds of the footprint
    let floored = || {
        let mut sup = 0;
        for i in [-0.6f32, 0.0, 0.6] {
            for j in [-0.6f32, 0.0, 0.6] {
                let q = box_at(f, i, j, base);
                let on_voxel = [-0.3f32, -0.2, -0.1, 0.0, 0.1].iter().any(|dy| s(q + Vec3::Y * *dy));
                sup += (on_voxel || kept.iter().any(|(_, g)| (g.y1 - base).abs() < 0.15 && in_plan(g, q))) as usize;
            }
        }
        sup >= 6
    };
    if hgt < 0.15 {
        // flat (rugs, runners, rubble): out of the walls, on a floor
        if span.iter().any(|&i| span.iter().any(|&j| s(box_at(f, i, j, f.y1 + 0.1)))) {
            return Some("masonry");
        }
        return (!floored()).then_some("no floor");
    }
    if let Some((n, _)) = kept.iter().find(|(n, g)| !meant_to_meet(p.def, n) && rise_overlap(f, g) > 0.1 && plan_depth(f, g) > 0.05) {
        return Some(n);
    }
    if solid && doors.iter().any(|d| rise_overlap(f, d) > 0.1 && plan_depth(f, d) > 0.0) {
        return Some("doorway");
    }
    match mode {
        Mode::Floor => {
            let ys = [base + 0.35f32.min(hgt * 0.5), base + 1.1f32.min(hgt * 0.85)];
            if span.iter().any(|&i| span.iter().any(|&j| ys.iter().any(|&y| s(box_at(f, i, j, y))))) {
                return Some("masonry");
            }
            (!floored()).then_some("no floor")
        }
        Mode::Wall => {
            let n = p.nrm.normalize_or_zero();
            let (_, zx) = plan_axes(f);
            let a = p.pts.first().copied().unwrap_or(Vec3::new(f.c.x, f.y0, f.c.y));
            // the wall face (the anchor) in the box's depth: only the part in front of it must
            // be clear of masonry
            let za = ((Vec2::new(a.x, a.z) - f.c).dot(zx) / f.half.y.max(1e-3)).clamp(-1.0, 1.0);
            if 1.0 - za > 0.1 {
                // just in front of the face (a stepped round wall pokes through a flat piece's
                // ends) and through the middle of what stands out
                for j in [za + (1.0 - za) * 0.15, (za + 1.0) * 0.5] {
                    if [-0.95f32, -0.5, 0.0, 0.5, 0.95].iter().any(|&i| [0.25f32, 0.5, 0.75].iter().any(|fy| s(box_at(f, i, j, f.y0 + hgt * fy)))) {
                        return Some("masonry");
                    }
                }
            }
            // hung from its anchor (a banner's rod, a torch's bracket): the wall must be behind
            // the anchor and behind the middle of the piece
            let behind = |y: f32| {
                let q = box_at(f, 0.0, za, y);
                s(q - n * 0.06) || s(q - n * 0.2)
            };
            (!(behind(a.y.clamp(f.y0 + 0.05, f.y1 - 0.05)) && behind(f.y0 + hgt * 0.5))).then_some("no wall")
        }
        Mode::Hang => {
            let Some(&a) = p.pts.first() else { return None };
            if !(0..6).any(|k| s(Vec3::new(a.x, a.y - 0.05 + 0.1 * k as f32, a.z))) {
                return Some("no ceiling");
            }
            [-0.8f32, 0.0, 0.8].iter().any(|&i| [-0.8f32, 0.0, 0.8].iter().any(|&j| [0.25f32, 0.5, 0.75].iter().any(|fy| s(box_at(f, i, j, f.y0 + hgt * fy))))).then_some("masonry")
        }
        _ => None,
    }
}

/// Fits the dressing to the building: every floor, wall and hung piece, the biggest first (a
/// room's main piece keeps its spot), must stand clear of the masonry, of the doorways (solid
/// pieces) and of the pieces already kept, on a floor, against a wall or under a ceiling. One
/// that doesn't is snapped to its surface and slid (floor pieces up to 2.4 m, wall pieces 1.5 m
/// along the wall), then tried at 80%, 65% and 50% size, and only left out when nothing fits.
/// The order is fixed: dressing stays deterministic. `WP_DRESS_RAW` skips it (comparisons).
fn settle(w: &World, pieces: Vec<Piece>, doors: &[Obb]) -> Vec<Piece> {
    let mut slot: Vec<Option<Piece>> = Vec::with_capacity(pieces.len());
    let mut queue: Vec<(usize, Mode, Obb, bool, f32)> = Vec::new();
    // structure left as placed (buttresses, a pulpit on its pier) still stands in the way
    let mut kept: Vec<(&'static str, Obb)> = Vec::new();
    for (i, p) in pieces.into_iter().enumerate() {
        if let Some(m) = settles(&p) {
            if let Some((f, solid)) = footprint(&p) {
                queue.push((i, m, f, solid, f.half.x * f.half.y));
            }
        } else if (matches!(p.def().mode, Mode::Floor | Mode::Wall | Mode::Hang) || ["Pediment", "Hood Mould"].contains(&p.def)) && !["Ivy", "Cobweb", "Moss", "Vine", "Creeper", "Roots"].iter().any(|n| p.def.contains(n)) {
            if let Some((f, _)) = footprint(&p) {
                if f.y1 - f.y0 >= 0.15 {
                    kept.push((p.def, f));
                }
            }
        }
        slot.push(Some(p));
    }
    queue.sort_by(|a, b| b.4.total_cmp(&a.4).then(a.0.cmp(&b.0)));
    let floor_off: Vec<(f32, f32)> = std::iter::once((0.0, 0.0))
        .chain([0.4f32, 0.8, 1.2, 1.6, 2.0, 2.4].iter().flat_map(|&d| [(d, 0.0), (-d, 0.0), (0.0, d), (0.0, -d), (d, d), (-d, d), (d, -d), (-d, -d)]))
        .collect();
    let wall_off: Vec<(f32, f32)> = std::iter::once((0.0, 0.0)).chain([0.3f32, 0.6, 0.9, 1.2, 1.5].iter().flat_map(|&d| [(d, 0.0), (-d, 0.0)])).chain([(0.0, -0.4), (0.0, -0.8)]).collect();
    let hang_off: Vec<(f32, f32)> = std::iter::once((0.0, 0.0)).chain([0.5f32, 1.0, 1.5].iter().flat_map(|&d| [(d, 0.0), (-d, 0.0), (0.0, d), (0.0, -d)])).collect();
    for (i, mode, f0, solid, _) in queue {
        let p = slot[i].take().expect("queued once");
        let rot = Quat::from_rotation_y(frame_yaw(&p));
        let offs = match mode {
            Mode::Floor => &floor_off,
            Mode::Wall => &wall_off,
            _ => &hang_off,
        };
        let mut found = None;
        'fit: for sc in [1.0f32, 0.8, 0.65, 0.5] {
            let mut q = p.clone();
            q.scale = p.scale * sc;
            let f = if sc == 1.0 {
                f0
            } else if let Some((f, _)) = footprint(&q) {
                f
            } else {
                break;
            };
            for &(a, b) in offs {
                let d = match mode {
                    Mode::Wall if b != 0.0 && q.pts.len() > 1 => continue,
                    Mode::Wall => rot * Vec3::X * a + Vec3::Y * b,
                    Mode::Hang => Vec3::new(a, 0.0, b),
                    _ => rot * Vec3::new(a, 0.0, b),
                };
                let mut c = q.clone();
                let mut fc = Obb { c: f.c + Vec2::new(d.x, d.z), y0: f.y0 + d.y, y1: f.y1 + d.y, ..f };
                for t in c.pts.iter_mut() {
                    *t += d;
                }
                let sn = snap(w, mode, &c, &fc);
                if sn != Vec3::ZERO {
                    for t in c.pts.iter_mut() {
                        *t += sn;
                    }
                    fc = Obb { c: fc.c + Vec2::new(sn.x, sn.z), y0: fc.y0 + sn.y, y1: fc.y1 + sn.y, ..fc };
                }
                if fits(w, mode, &c, &fc, solid, &kept, doors) {
                    found = Some((c, fc));
                    break 'fit;
                }
            }
        }
        if found.is_none() && std::env::var("WP_SETTLE_DEBUG").is_ok() {
            eprintln!("SETTLE drop {} : {}", p.def, misfit(w, mode, &p, &f0, solid, &kept, doors).unwrap_or("fits?"));
        }
        if let Some((c, fc)) = found {
            if fc.y1 - fc.y0 >= 0.15 {
                kept.push((c.def, fc));
            }
            slot[i] = Some(c);
        }
    }
    slot.into_iter().flatten().collect()
}

/// Furniture and wall dressing for one room by style: tapestries, banners and weapon racks
/// for castles, pews facing an altar for cathedrals, niches and coffin shelves for crypts,
/// racks, barrels and a brazier for fortresses, shelves and bookcases for houses and manors.
/// Wall pieces only go where solid wall stands behind the face (never over a door).
fn furnish(w: &World, style: Style, rlo: Vec3, rhi: Vec3, floor: f32, h: f32, seed: u32, open_sky: bool) -> Vec<Piece> {
    let mut out: Vec<Piece> = Vec::new();
    let (dx, dz) = (rhi.x - rlo.x, rhi.z - rlo.z);
    if dx < 2.5 || dz < 2.5 || h < 2.4 {
        return out;
    }
    let mut k = seed | 1;
    let mut nx = move || {
        k = k.wrapping_mul(747796405).wrapping_add(2891336453);
        k
    };
    let c = Vec3::new((rlo.x + rhi.x) * 0.5, floor, (rlo.z + rhi.z) * 0.5);
    let ldir = if dx >= dz { Vec3::X } else { Vec3::Z };
    let perp = Vec3::new(-ldir.z, 0.0, ldir.x);
    let (llen, slen) = (dx.max(dz), dx.min(dz));
    let vox = |p: Vec3| IVec3::new((p.x / VOXEL).floor() as i32, (p.y / VOXEL).floor() as i32, (p.z / VOXEL).floor() as i32);
    // is the footprint (half sizes along `ax` and across it) free of piers and walls?
    let clear = |q: Vec3, hx: f32, hz: f32, ax: Vec3| -> bool {
        let az = Vec3::new(-ax.z, 0.0, ax.x);
        (-2..=2).all(|i| (-2..=2).all(|j| {
            let pt = q + ax * (hx * i as f32 * 0.5) + az * (hz * j as f32 * 0.5);
            !w.solid(vox(pt + Vec3::Y * 0.35)) && !w.solid(vox(pt + Vec3::Y * 1.1))
        }))
    };
    // the nearest clear spot to `q` for that footprint, stepping across and along the room
    let find_clear = |q: Vec3, hx: f32, hz: f32, ax: Vec3| -> Option<Vec3> {
        let az = Vec3::new(-ax.z, 0.0, ax.x);
        for d in [0.0f32, 0.8, -0.8, 1.6, -1.6, 2.4, -2.4] {
            for e in [0.0f32, 0.8, -0.8] {
                let c2 = q + az * d + ax * e;
                if clear(c2, hx, hz, ax) {
                    return Some(c2);
                }
            }
        }
        None
    };
    // walls: (face centre at floor height, inward normal, wall length)
    let walls = [
        (Vec3::new(rlo.x, floor, c.z), Vec3::X, dz),
        (Vec3::new(rhi.x, floor, c.z), Vec3::NEG_X, dz),
        (Vec3::new(c.x, floor, rlo.z), Vec3::Z, dx),
        (Vec3::new(c.x, floor, rhi.z), Vec3::NEG_Z, dx),
    ];
    let solid_at = |f: Vec3, n: Vec3, along: f32, y: f32| {
        let u = Vec3::new(-n.z, 0.0, n.x);
        building(w, vox(f - n * 0.25 + u * along + Vec3::Y * y))
    };
    let usable: Vec<(Vec3, Vec3, f32)> = walls
        .iter()
        .copied()
        .filter(|(f, n, len)| {
            let y2 = (h - 0.6).min(3.0);
            [-0.35f32, 0.0, 0.35].iter().all(|t| solid_at(*f, *n, t * len, 1.2) && solid_at(*f, *n, t * len, y2))
        })
        .collect();
    let yaw_along = |u: Vec3| (-u.z).atan2(u.x); // rot * X == u
    let yaw_facing = |d: Vec3| d.x.atan2(d.z); // rot * Z == d
    let mut put = |out: &mut Vec<Piece>, name: &str, s: u32, f: &mut dyn FnMut(&mut Piece)| {
        if let Some(mut p) = piece(name, s) {
            f(&mut p);
            out.push(p);
        }
    };
    let top = |want: f32| (floor + h - 0.35).min(floor + want);
    match style {
        Style::Castle | Style::Fortress => {
            // room types by size and seed: castles hold great halls, throne rooms, libraries,
            // bedchambers, armouries and kitchens; fortresses armouries, barracks, storerooms,
            // prisons and kitchens
            let big = llen >= 9.0 && slen >= 4.5;
            let pick = (seed >> 3) % 4;
            #[derive(PartialEq, Clone, Copy)]
            enum Room {
                Hall,
                Throne,
                Library,
                Bedchamber,
                Armoury,
                Kitchen,
                Store,
                Prison,
                Barracks,
            }
            let room = match (style, big, pick) {
                (Style::Castle, true, 0 | 2) => Room::Hall,
                (Style::Castle, true, _) => Room::Throne,
                (Style::Castle, false, 0) => Room::Library,
                (Style::Castle, false, 1) => Room::Bedchamber,
                (Style::Castle, false, 2) => Room::Armoury,
                (Style::Castle, false, _) => Room::Kitchen,
                (_, true, 0 | 1) => Room::Barracks,
                (_, _, 0) => Room::Armoury,
                (_, _, 1) => Room::Store,
                (_, _, 2) => Room::Prison,
                _ => Room::Kitchen,
            };
            let mut walls_left = usable.clone();
            let mut take_wall = |pred: &dyn Fn(Vec3) -> bool| -> Option<(Vec3, Vec3, f32)> {
                let i = walls_left.iter().position(|(_, n, _)| pred(*n))?;
                Some(walls_left.remove(i))
            };
            let corner = |i: u32| -> Vec3 {
                let (x, z) = match i % 4 {
                    0 => (rlo.x + 0.6, rlo.z + 0.6),
                    1 => (rhi.x - 0.6, rlo.z + 0.6),
                    2 => (rhi.x - 0.6, rhi.z - 0.6),
                    _ => (rlo.x + 0.6, rhi.z - 0.6),
                };
                Vec3::new(x, floor, z)
            };
            match room {
                Room::Hall | Room::Throne => {
                    put(&mut out, "Carpet Runner", nx(), &mut |p| {
                        p.pts = vec![c - ldir * (llen * 0.5 - 0.7), c + ldir * (llen * 0.5 - 0.7)];
                        p.scale = (slen / 3.0).clamp(0.6, 1.3);
                        p.mat = (seed % 2) as u8;
                    });
                    // side walls: tapestry on one, banners on the other
                    let side_wall = |n: Vec3| n.dot(ldir).abs() < 0.1;
                    if let Some((f, n, _)) = take_wall(&side_wall) {
                        let t = top(4.3);
                        let s = ((t - floor - 0.4) / 3.45).clamp(0.45, 1.0);
                        put(&mut out, "Tapestry", nx(), &mut |p| {
                            p.pts = vec![f + Vec3::Y * (t - floor)];
                            p.nrm = n;
                            p.scale = s;
                            p.mat = (seed % 2) as u8;
                        });
                    }
                    if let Some((f, n, len)) = take_wall(&side_wall) {
                        let u = Vec3::new(-n.z, 0.0, n.x);
                        let t = top(3.9);
                        let s = ((t - floor - 0.6) / 3.25).clamp(0.4, 1.0);
                        for side in [-1.0f32, 1.0] {
                            put(&mut out, "Wall Banner", nx(), &mut |p| {
                                p.pts = vec![f + u * (side * (len * 0.25)) + Vec3::Y * (t - floor)];
                                p.nrm = n;
                                p.scale = s;
                            });
                        }
                    }
                    if room == Room::Hall {
                        // a long hall gets a laid banquet table, a short one a plain table; either
                        // moves clear of a row of piers, or the hall goes without
                        let mut grand = llen >= 6.5;
                        let mut s = if grand { ((llen - 2.4) / 4.4).clamp(0.8, 1.6) } else { (llen / 4.5).clamp(0.9, 1.8) };
                        let mut spot = find_clear(c, if grand { 2.2 * s + 0.2 } else { 1.0 * s + 0.2 }, 1.2, ldir);
                        if spot.is_none() && grand {
                            grand = false;
                            s = 1.0;
                            spot = find_clear(c, 1.2, 1.2, ldir);
                        }
                        let tc = spot.unwrap_or(c);
                        if spot.is_some() {
                            put(&mut out, if grand { "Banquet Table" } else { "Table" }, nx(), &mut |p| {
                                p.pts = vec![tc];
                                p.yaw = yaw_along(ldir);
                                p.scale = s;
                            });
                        }
                        let alongs: &[f32] = if spot.is_none() { &[] } else if grand { &[-1.5, -0.5, 0.5, 1.5] } else { &[-0.66, 0.0, 0.66] };
                        for side in [-1.0f32, 1.0] {
                            for &along in alongs {
                                let q = tc + perp * (side * 0.8) + ldir * (along * s);
                                if !clear(q, 0.25, 0.25, ldir) {
                                    continue;
                                }
                                put(&mut out, "Chair", nx(), &mut |p| {
                                    p.pts = vec![q];
                                    p.yaw = yaw_facing(-perp * side);
                                });
                            }
                        }
                        // a great fireplace on an end wall
                        if let Some((f, n, _)) = take_wall(&|n: Vec3| n.dot(ldir).abs() > 0.9) {
                            // a tall wide hall gets the hooded grand fireplace
                            let grand = h >= 4.0 && slen >= 5.0;
                            put(&mut out, if grand { "Grand Fireplace" } else { "Fireplace" }, nx(), &mut |p| {
                                p.pts = vec![f, f + Vec3::Y * h.min(6.0)];
                                p.nrm = n;
                                p.scale = if grand { 1.0 } else { 1.3 };
                            });
                        }
                        // a weapon trophy on the other end wall
                        if let Some((f, n, _)) = take_wall(&|n: Vec3| n.dot(ldir).abs() > 0.9) {
                            put(&mut out, "Weapon Trophy", nx(), &mut |p| {
                                p.pts = vec![f + Vec3::Y * top(2.4).min(floor + 2.4).max(floor + 1.8) - Vec3::Y * floor];
                                p.nrm = n;
                            });
                        }
                    } else {
                        // a big throne room raises the throne on a canopied dais, clear of piers
                        let want = c + ldir * (llen * 0.5 - 2.2);
                        let mut dais = llen >= 8.0 && slen >= 6.0;
                        let mut a = if dais { find_clear(want, 1.9, 2.5, ldir) } else { None };
                        if a.is_none() {
                            dais = false;
                            a = find_clear(c + ldir * (llen * 0.5 - 1.7), 1.0, 1.0, ldir);
                        }
                        let a = a.unwrap_or(c + ldir * (llen * 0.5 - 1.7));
                        put(&mut out, if dais { "Throne Dais" } else { "Throne" }, nx(), &mut |p| {
                            p.pts = vec![a];
                            p.yaw = yaw_facing(-ldir);
                        });
                        for side in [-1.0f32, 1.0] {
                            let q = a + perp * (side * if dais { 3.0 } else { 2.2 }) - ldir * 0.4;
                            put(&mut out, "Brazier", nx(), &mut |p| p.pts = vec![q]);
                        }
                        // banners hung from the ceiling down both sides of a tall throne room (a
                        // roofless ruin has nothing to hang them from)
                        if h >= 5.0 && !open_sky {
                            let n = ((llen - 3.0) / 3.0).floor().max(1.0) as i32;
                            for side in [-1.0f32, 1.0] {
                                for k in 0..n {
                                    let along = -llen * 0.5 + 1.5 + (k as f32 + 0.5) * (llen - 3.0) / n as f32;
                                    let q = c + ldir * along + perp * (side * (slen * 0.5 - 1.1)) + Vec3::Y * h;
                                    put(&mut out, "Hanging Banner", nx(), &mut |p| {
                                        p.pts = vec![q];
                                        p.h = h;
                                        p.yaw = yaw_along(ldir);
                                        p.mat = (seed % 2) as u8;
                                    });
                                }
                            }
                        }
                    }
                }
                Room::Library => {
                    let mut n_shelves = 0;
                    while n_shelves < 3 {
                        let Some((f, n, len)) = take_wall(&|_| true) else { break };
                        let u = Vec3::new(-n.z, 0.0, n.x);
                        let k = if len >= 4.4 { 2 } else { 1 };
                        for i in 0..k {
                            let off = if k == 1 { 0.0 } else { (i as f32 - 0.5) * 1.95 };
                            put(&mut out, "Bookshelf", nx(), &mut |p| {
                                p.pts = vec![f + u * off, f + u * off + Vec3::Y * h.min(2.6)];
                                p.nrm = n;
                            });
                        }
                        // a ladder leaning on the first wall of shelves
                        if n_shelves == 0 && h >= 3.0 {
                            put(&mut out, "Library Ladder", nx(), &mut |p| {
                                p.pts = vec![f, f + Vec3::Y * h.min(3.4)];
                                p.nrm = n;
                            });
                        }
                        n_shelves += 1;
                    }
                    put(&mut out, "Lectern", nx(), &mut |p| {
                        p.pts = vec![c + ldir * 0.6];
                        p.yaw = yaw_facing(-ldir);
                    });
                    put(&mut out, "Rug", nx(), &mut |p| {
                        p.pts = vec![c];
                        p.yaw = yaw_facing(ldir);
                        p.scale = (slen / 2.8).clamp(0.6, 1.2);
                    });
                    put(&mut out, "Book Piles", nx(), &mut |p| p.pts = vec![corner(seed + 5)]);
                    if llen >= 4.5 {
                        put(&mut out, "Scholar's Desk", nx(), &mut |p| {
                            p.pts = vec![c - ldir * 1.0];
                            p.yaw = yaw_facing(ldir);
                        });
                    } else {
                        put(&mut out, "Candles", nx(), &mut |p| p.pts = vec![c - ldir * 0.8 + perp * 0.6]);
                    }
                }
                Room::Bedchamber | Room::Barracks => {
                    let beds = if room == Room::Barracks { 4 } else { 1 };
                    let mut placed = 0;
                    while placed < beds {
                        let Some((f, n, len)) = take_wall(&|_| true) else { break };
                        let u = Vec3::new(-n.z, 0.0, n.x);
                        let per_wall = if room == Room::Barracks { ((len - 0.4) / 1.3).floor().max(1.0) as usize } else { 1 };
                        for i in 0..per_wall.min(beds - placed) {
                            let off = (i as f32 - (per_wall.min(beds - placed) as f32 - 1.0) * 0.5) * 1.3;
                            // a lord's bedchamber big enough for it gets a four-poster
                            let grand = room == Room::Bedchamber && slen >= 3.8 && llen >= 4.5;
                            let q = f + u * off + n * if grand { 1.25 } else { 1.1 };
                            put(&mut out, if grand { "Canopy Bed" } else { "Bed" }, nx(), &mut |p| {
                                p.pts = vec![q];
                                p.yaw = yaw_facing(n);
                                p.mat = (seed % 2) as u8;
                            });
                            put(&mut out, "Treasure Chest", nx(), &mut |p| {
                                p.pts = vec![q + n * if grand { 1.6 } else { 1.35 }];
                                p.yaw = yaw_facing(-n);
                                p.scale = 0.7;
                            });
                            placed += 1;
                        }
                    }
                    if let Some((f, n, _)) = take_wall(&|_| true) {
                        put(&mut out, "Wall Shelf", nx(), &mut |p| {
                            p.pts = vec![f + Vec3::Y * 1.6];
                            p.nrm = n;
                        });
                    }
                    if room == Room::Bedchamber {
                        put(&mut out, "Rug", nx(), &mut |p| {
                            p.pts = vec![c];
                            p.scale = (slen / 3.0).clamp(0.6, 1.0);
                        });
                    }
                }
                Room::Armoury => {
                    for _ in 0..2 {
                        let Some((f, n, _)) = take_wall(&|_| true) else { break };
                        let u = Vec3::new(-n.z, 0.0, n.x);
                        put(&mut out, "Weapon Rack", nx(), &mut |p| {
                            p.pts = vec![f + n * 0.4];
                            p.yaw = yaw_along(u);
                        });
                        for side in [-1.0f32, 1.0] {
                            put(&mut out, "Heraldic Shield", nx(), &mut |p| {
                                p.pts = vec![f + u * (side * 1.6) + Vec3::Y * 2.0];
                                p.nrm = n;
                                p.scale = 0.8;
                            });
                        }
                    }
                    // fortress armouries plan their wars over a map table
                    put(&mut out, if style == Style::Fortress { "Map Table" } else { "Table" }, nx(), &mut |p| {
                        p.pts = vec![c];
                        p.yaw = yaw_along(ldir);
                    });
                    if llen >= 5.0 {
                        for side in [-1.0f32, 1.0] {
                            put(&mut out, "Armour Stand", nx(), &mut |p| {
                                p.pts = vec![c + ldir * (side * llen * 0.3)];
                                p.yaw = yaw_facing(perp);
                            });
                        }
                    }
                    put(&mut out, "Barrel", nx(), &mut |p| p.pts = vec![corner(seed)]);
                    put(&mut out, "Grindstone", nx(), &mut |p| {
                        p.pts = vec![corner(seed + 4)];
                        p.yaw = yaw_along(ldir);
                    });
                }
                Room::Kitchen => {
                    // a cauldron or, in a big kitchen, a spit roast over the hearth
                    put(&mut out, if llen >= 6.0 && seed % 2 == 0 { "Spit Roast" } else { "Cauldron" }, nx(), &mut |p| {
                        p.pts = vec![c + ldir * (llen * 0.25)];
                        p.yaw = yaw_along(perp);
                    });
                    if let Some((f, n, len)) = take_wall(&|_| true) {
                        if len >= 2.6 {
                            put(&mut out, "Bread Oven", nx(), &mut |p| {
                                p.pts = vec![f + n * 1.15];
                                p.yaw = yaw_facing(n);
                            });
                        }
                    }
                    put(&mut out, "Table", nx(), &mut |p| {
                        p.pts = vec![c - ldir * (llen * 0.15)];
                        p.yaw = yaw_along(ldir);
                    });
                    if let Some((f, n, _)) = take_wall(&|_| true) {
                        put(&mut out, "Wall Shelf", nx(), &mut |p| {
                            p.pts = vec![f + Vec3::Y * 1.6];
                            p.nrm = n;
                        });
                    }
                    put(&mut out, "Woodpile", nx(), &mut |p| p.pts = vec![corner(seed + 1)]);
                    put(&mut out, "Barrel", nx(), &mut |p| p.pts = vec![corner(seed + 2)]);
                    put(&mut out, "Sack Pile", nx(), &mut |p| p.pts = vec![corner(seed + 3)]);
                }
                Room::Store => {
                    for i in 0..4u32 {
                        let q = corner(i);
                        let name = ["Barrel", "Crate", "Sack Pile", "Barrel"][i as usize];
                        put(&mut out, name, nx(), &mut |p| p.pts = vec![q]);
                        let q2 = q + (c - q).normalize_or_zero() * 0.8;
                        put(&mut out, if i % 2 == 0 { "Crate" } else { "Barrel" }, nx(), &mut |p| p.pts = vec![q2]);
                    }
                    put(&mut out, "Treasure Chest", nx(), &mut |p| {
                        p.pts = vec![c];
                        p.ruin = 0.6;
                    });
                }
                Room::Prison => {
                    for _ in 0..3 {
                        let Some((f, n, _)) = take_wall(&|_| true) else { break };
                        put(&mut out, "Wall Shackles", nx(), &mut |p| {
                            p.pts = vec![f + Vec3::Y * 1.7];
                            p.nrm = n;
                        });
                    }
                    if open_sky {
                        // nothing overhead to hang a cage from: a standing iron cage instead
                        put(&mut out, "Iron Cage", nx(), &mut |p| {
                            p.pts = vec![c];
                            p.yaw = yaw_facing(ldir);
                            p.ruin = 0.6;
                        });
                    } else {
                        put(&mut out, "Gibbet Cage", nx(), &mut |p| {
                            p.pts = vec![Vec3::new(c.x, floor + h, c.z)];
                            p.h = h;
                        });
                        put(&mut out, "Hanging Chains", nx(), &mut |p| {
                            p.pts = vec![Vec3::new(c.x + 1.0, floor + h, c.z + 0.6)];
                            p.h = h;
                        });
                    }
                }
            }
            let _ = walls_left;
        }
        Style::Cathedral | Style::Royal => {
            let a = c + ldir * (llen * 0.5 - 1.3);
            put(&mut out, "Altar", nx(), &mut |p| {
                p.pts = vec![a];
                p.yaw = yaw_along(perp);
            });
            // a pulpit to one side of a long nave, its stair toward the east end
            if llen >= 10.0 && slen >= 5.4 {
                let pq = c + ldir * (llen * 0.5 - 2.6) + perp * (slen * 0.5 - 1.0);
                put(&mut out, "Pulpit", nx(), &mut |p| {
                    p.pts = vec![pq];
                    p.yaw = yaw_facing(-ldir);
                });
            }
            for side in [-1.0f32, 1.0] {
                let q = a + perp * (side * 1.5);
                put(&mut out, "Candelabrum", nx(), &mut |p| {
                    p.pts = vec![q];
                    p.yaw = yaw_along(perp);
                });
            }
            // the end wall behind the altar
            if let Some((f, n, _)) = usable.iter().copied().find(|(_, n, _)| n.dot(ldir) < -0.9) {
                let t = top(4.4);
                let s = ((t - floor - 1.4) / 3.45).clamp(0.4, 1.0);
                put(&mut out, "Tapestry", nx(), &mut |p| {
                    p.pts = vec![f + Vec3::Y * (t - floor)];
                    p.nrm = n;
                    p.scale = s;
                });
            }
            // pews in rows facing the altar, an aisle down the middle when there's room
            let two = slen >= 5.4;
            let scale = if two { ((slen * 0.5 - 1.1) / 3.0).clamp(0.4, 1.0) } else { ((slen - 1.4) / 3.0).clamp(0.35, 1.0) };
            let cols: Vec<f32> = if two { vec![-(slen * 0.25 + 0.15), slen * 0.25 + 0.15] } else { vec![0.0] };
            let start = -(llen * 0.5 - 1.0);
            let end = llen * 0.5 - 3.6;
            let mut x = start;
            let mut row = 0u32;
            while x <= end {
                for (ci, off) in cols.iter().enumerate() {
                    let q = c + ldir * x + perp * *off;
                    // no pew through a pier of the arcade
                    let blocked = (-3..=3).any(|i| w.solid(vox(q + perp * (i as f32 * 0.5 * scale) + Vec3::Y * 0.6)));
                    if blocked {
                        continue;
                    }
                    let jitter = if open_sky { (((seed ^ (row * 7 + ci as u32 * 13)).wrapping_mul(2654435761) >> 8) as f32 / 16_777_216.0 - 0.5) * 0.5 } else { 0.0 };
                    put(&mut out, "Pew", nx() + row * 2 + ci as u32, &mut |p| {
                        p.pts = vec![q];
                        p.yaw = yaw_facing(ldir) + jitter;
                        p.scale = scale;
                    });
                }
                x += 1.15;
                row += 1;
            }
            if two && row > 0 {
                put(&mut out, "Carpet Runner", nx(), &mut |p| {
                    p.pts = vec![c + ldir * start, a - ldir * 0.8];
                    p.scale = 0.8;
                });
            }
            if slen >= 4.0 {
                let q = a - ldir * 0.6 + perp * (slen * 0.5 - 0.7);
                put(&mut out, "Votive Rack", nx(), &mut |p| {
                    p.pts = vec![q];
                    p.yaw = yaw_along(ldir) + std::f32::consts::FRAC_PI_2;
                });
            }
        }
        Style::Crypt => {
            let mut used = 0;
            for (f, n, len) in usable.iter() {
                if used < 2 && *len >= 3.4 {
                    put(&mut out, "Burial Niches", nx(), &mut |p| {
                        p.pts = vec![*f + Vec3::Y * 1.12];
                        p.nrm = *n;
                    });
                    used += 1;
                } else if *len >= 2.8 {
                    put(&mut out, "Coffin Shelves", nx(), &mut |p| {
                        p.pts = vec![*f + Vec3::Y * 1.2];
                        p.nrm = *n;
                    });
                    break;
                }
            }
            if llen >= 3.5 {
                // a knight's effigy on every other tomb
                put(&mut out, if seed % 2 == 0 { "Effigy Tomb" } else { "Sarcophagus" }, nx(), &mut |p| {
                    p.pts = vec![c];
                    p.yaw = yaw_facing(ldir);
                    p.ruin = 0.5;
                });
            }
        }
        Style::Village => {
            // the fireplace takes the west wall: a shelf on the east wall, a cupboard north
            if let Some((f, n, _)) = usable.iter().copied().find(|(_, n, _)| n.x < -0.9) {
                put(&mut out, "Wall Shelf", nx(), &mut |p| {
                    p.pts = vec![f + Vec3::Y * 1.6];
                    p.nrm = n;
                });
            }
            if let Some((f, n, _)) = usable.iter().copied().find(|(_, n, _)| n.z < -0.9) {
                put(&mut out, "Cupboard", nx(), &mut |p| {
                    p.pts = vec![f, f + Vec3::Y * h.min(2.6)];
                    p.nrm = n;
                });
            }
        }
        Style::Manor => {
            if let Some((f, n, _)) = usable.iter().copied().find(|(_, n, _)| n.z.abs() > 0.9) {
                put(&mut out, "Bookshelf", nx(), &mut |p| {
                    p.pts = vec![f, f + Vec3::Y * h.min(2.6)];
                    p.nrm = n;
                    p.ruin = 0.6;
                });
            }
            put(&mut out, "Rug", nx(), &mut |p| {
                p.pts = vec![c];
                p.yaw = yaw_facing(ldir);
                p.scale = (slen / 2.6).clamp(0.6, 1.2);
                p.ruin = 0.6;
            });
        }
    }
    // a roofless room has been open to the weather for an age: fallen masonry, rubble and,
    // now and then, a dead tree grown up through the floor
    if open_sky && !matches!(style, Style::Village | Style::Manor) {
        let r01 = |v: u32| (v.wrapping_mul(2654435761) >> 8) as f32 / 16_777_216.0;
        for (name, n) in [("Rubble", 2u32), ("Masonry Pile", 1)] {
            for _ in 0..n {
                // a spot clear of the furniture already placed and of any pier
                let mut spot = None;
                for _ in 0..8 {
                    let (a, b) = (r01(nx()), r01(nx()));
                    let q = Vec3::new(rlo.x + 0.8 + a * (dx - 1.6), floor, rlo.z + 0.8 + b * (dz - 1.6));
                    let clear = out.iter().all(|p| p.pts.first().map_or(true, |f| Vec2::new(f.x - q.x, f.z - q.z).length() > 2.2));
                    if clear && !w.solid(vox(q + Vec3::Y * 0.6)) {
                        spot = Some(q);
                        break;
                    }
                }
                let Some(q) = spot else { continue };
                put(&mut out, name, nx(), &mut |p| {
                    p.pts = vec![q];
                    p.scale = 0.8;
                });
            }
        }
        if r01(nx()) < 0.5 {
            let q = Vec3::new(if r01(nx()) < 0.5 { rlo.x + 1.0 } else { rhi.x - 1.0 }, floor, if r01(nx()) < 0.5 { rlo.z + 1.0 } else { rhi.z - 1.0 });
            put(&mut out, "Dead Tree", nx(), &mut |p| {
                p.pts = vec![q];
                p.scale = 0.9;
            });
        }
    }
    out
}

/// Every detail the style puts on the structure under `hit`.
/// Every structure within `radius` of `center` (metres), dressed once each.
pub fn dress_area(w: &World, center: Vec3, radius: f32, style: Style, seed: u32) -> Vec<Piece> {
    area_with(w, center, radius, style, seed, dress)
}

fn area_with(w: &World, center: Vec3, radius: f32, style: Style, seed: u32, f: fn(&World, IVec3, Style, u32, f32) -> Vec<Piece>) -> Vec<Piece> {
    let mut done: Vec<(IVec3, IVec3)> = Vec::new();
    let mut out = Vec::new();
    let r = (radius / VOXEL) as i32;
    let c = IVec3::new((center.x / VOXEL) as i32, (center.y / VOXEL) as i32, (center.z / VOXEL) as i32);
    for dz in (-r..=r).step_by(4) {
        for dx in (-r..=r).step_by(4) {
            // a deep column: buildings far out may stand well above or below the centre
            for dy in (-90..110).rev() {
                let p = c + IVec3::new(dx, dy, dz);
                if !building(w, p) {
                    continue;
                }
                if done.iter().any(|(lo, hi)| p.cmpge(*lo).all() && p.cmple(*hi).all()) {
                    break;
                }
                if let Some((lo, hi, n)) = structure(w, p, 200_000) {
                    done.push((lo, hi));
                    // buried linings (crypts, tunnels inside a cliff) are left to their own tools
                    let mid = (lo + hi) / 2;
                    let buried = (1..6).any(|k| {
                        let v = w.get(IVec3::new(mid.x, hi.y + k, mid.z));
                        v.solid() && family(v.mat) == Family::Terrain
                    });
                    if std::env::var("WP_DRESS_DEBUG").is_ok() {
                        eprintln!("DRESS structure lo {lo} hi {hi} n {n} buried {buried}");
                    }
                    if n >= 60 && !buried {
                        // houses (tiled or slate roofs) dress as houses whatever the area style
                        let roofed = (lo.z..=hi.z).step_by(2).any(|z| (lo.x..=hi.x).step_by(2).any(|x| (lo.y..=hi.y).any(|y| matches!(w.get(IVec3::new(x, y, z)).mat, 17 | 18))));
                        // long, tall roofed halls are churches; small roofed buildings are houses
                        let size = hi - lo + IVec3::ONE;
                        let long = size.x.max(size.z);
                        let churchlike = (roofed && long >= 24 && size.y >= 20) || (long >= 30 && size.y >= 24);
                        let st = match (churchlike, roofed, style) {
                            (true, _, Style::Castle | Style::Fortress | Style::Cathedral) => Style::Cathedral,
                            (false, true, Style::Castle | Style::Fortress | Style::Cathedral) => Style::Village,
                            _ => style,
                        };
                        if std::env::var("WP_DRESS_DEBUG").is_ok() {
                            eprintln!("DRESS   size {size} roofed {roofed} churchlike {churchlike} -> {st:?}");
                        }
                        out.extend(f(w, p, st, seed.wrapping_add(done.len() as u32 * 7919), 0.0));
                    }
                }
                break;
            }
        }
    }
    out
}

pub fn dress(w: &World, hit: IVec3, style: Style, seed: u32, ruin: f32) -> Vec<Piece> {
    let Some((lo, hi, _)) = structure(w, hit, 200_000) else { return Vec::new() };
    let raw = if style == Style::Royal { royal_raw(w, hit, seed, ruin) } else { dress_raw(w, hit, style, seed, ruin) };
    let doors: Vec<Obb> = openings(w, lo, hi).iter().filter(|o| o.door).map(door_clearance).collect();
    if std::env::var("WP_DRESS_RAW").is_ok() {
        return raw;
    }
    settle(w, raw, &doors)
}

/// The dressing as placed, before `settle` (Royal raised from the cathedral set).
#[cfg(test)]
fn dress_unsettled(w: &World, hit: IVec3, style: Style, seed: u32, ruin: f32) -> Vec<Piece> {
    if style == Style::Royal {
        return royal_raw(w, hit, seed, ruin);
    }
    dress_raw(w, hit, style, seed, ruin)
}

/// The royal-capital dressing as placed: the cathedral set raised (`royal_from`), the
/// pinnacles it brings down round each domed top seated on the wall head.
fn royal_raw(w: &World, hit: IVec3, seed: u32, ruin: f32) -> Vec<Piece> {
    seat_crown_pinnacles(w, super::royal::royal_from(w, dress_raw_in(w, hit, Style::Cathedral, seed, ruin, true)))
}

/// A domed royal top loses its parapet and the gilded dome fills it, so the pinnacles that
/// stood on the parapet's corners (1.05 m up, set in from the outline, which `royal_from`'s
/// own lowering doesn't match) come down onto the wall head. Each such pinnacle (its base at a
/// dome's foot, or 1.05 m above it) is slid along the line to the dome's centre to the first
/// spot where its
/// base stands on the wall head and it clears the dome's drum by 5 cm (an inner point that
/// starts nearer, outwards), at 80% or 65% size on a narrow wall head; one with no room
/// between the drum and the edge even then is left out.
fn seat_crown_pinnacles(w: &World, ps: Vec<Piece>) -> Vec<Piece> {
    let pos = |p: &Piece| -> Vec<Vec3> { super::build(p).md.pos.iter().map(|q| Vec3::from(*q)).filter(|q| q.is_finite()).collect() };
    let flat = |q: Vec3| Vec2::new(q.x, q.z);
    // each dome: its centre (its outline's box centre, as `dome` takes it), its foot and its
    // drum's radius (the widest ring of its mesh within 1.5 m of the foot)
    let crowns: Vec<(Vec2, f32, f32)> = ps
        .iter()
        .filter(|p| p.def == "Ribbed Dome" && p.pts.len() >= 3)
        .filter_map(|d| {
            let v = pos(d);
            let foot = v.iter().fold(f32::MAX, |a, q| a.min(q.y));
            let (lo, hi) = d.pts.iter().fold((Vec2::MAX, Vec2::MIN), |(a, b), q| (a.min(flat(*q)), b.max(flat(*q))));
            let c = (lo + hi) * 0.5;
            let drum = v.iter().filter(|q| q.y <= foot + 1.5).map(|q| flat(*q).distance(c)).fold(0.0f32, f32::max);
            (foot < f32::MAX).then_some((c, foot, drum))
        })
        .collect();
    if crowns.is_empty() {
        return ps;
    }
    ps.into_iter()
        .filter_map(|mut p| {
            if p.def != "Pinnacle" || p.pts.len() != 1 {
                return Some(p);
            }
            let a = p.pts[0];
            let Some(&(c, foot, drum)) = crowns.iter().find(|(c, foot, drum)| ((a.y - foot).abs() < 0.06 || (a.y - 1.05 - foot).abs() < 0.06) && flat(a).distance(*c) < drum + 2.0) else {
                return Some(p);
            };
            let a = Vec3::new(a.x, foot, a.z);
            p.pts[0] = a;
            let d = (flat(a) - c).normalize_or_zero();
            if d == Vec2::ZERO {
                return None;
            }
            let scale = p.scale;
            for sc in [1.0f32, 0.8, 0.65] {
                p.scale = scale * sc;
                let v = pos(&p);
                let reach = |top: f32| v.iter().filter(|q| q.y <= top).map(|q| flat(*q).distance(flat(a))).fold(0.0f32, f32::max);
                let (pr, base) = (reach(f32::MAX), reach(a.y + 0.4));
                let r_min = drum + pr + 0.05;
                let r0 = flat(a).distance(c).max(r_min);
                // the base's middle and a ring at 70% of its radius over solid wall head
                let on_head = |q: Vec2| {
                    (0..9).all(|k| {
                        let o = if k == 8 { Vec2::ZERO } else { Vec2::from_angle(k as f32 * std::f32::consts::FRAC_PI_4) * (base * 0.7) };
                        solid_at(w, Vec3::new(q.x + o.x, foot - 0.1, q.y + o.y))
                    })
                };
                let inwards = (0..=40).map(|k| r0 - k as f32 * 0.05).take_while(|&r| r >= r_min);
                let outwards = (1..=12).map(|k| r0 + k as f32 * 0.05);
                let spot = inwards.chain(outwards).map(|r| c + d * r).find(|&q| on_head(q));
                if std::env::var("WP_DRESS_DEBUG").is_ok() {
                    eprintln!("CROWN pinnacle {a} scale {sc} drum {drum:.2} reach {pr:.2} base {base:.2} from {:.2} -> {spot:?}", flat(a).distance(c));
                }
                if let Some(q) = spot {
                    p.pts[0] = Vec3::new(q.x, foot, q.y);
                    return Some(p);
                }
            }
            None
        })
        .collect()
}

/// The details as the style places them, before `settle` fits them to the building.
fn dress_raw(w: &World, hit: IVec3, style: Style, seed: u32, ruin: f32) -> Vec<Piece> {
    dress_raw_in(w, hit, style, seed, ruin, false)
}

/// `dress_raw`, `royal` for the cathedral set a royal capital is raised from: its windows take
/// pediments, its tall long halls fan vaults and its long wall tops pierced parapets.
fn dress_raw_in(w: &World, hit: IVec3, style: Style, seed: u32, ruin: f32, royal: bool) -> Vec<Piece> {
    let Some((lo, hi, _)) = structure(w, hit, 200_000) else { return Vec::new() };
    let mut out: Vec<Piece> = Vec::new();
    let mut k = seed;
    let mut next = || {
        k = k.wrapping_mul(747796405).wrapping_add(2891336453);
        k
    };
    let ruin = match style {
        Style::Crypt => ruin.max(0.45),
        Style::Manor => ruin.max(0.6),
        _ => ruin,
    };
    // the manor dresses like a village house; the fortress like a castle with harder edges
    let base_style = match style {
        Style::Manor => Style::Village,
        s => s,
    };
    let mut extra: Vec<Piece> = Vec::new();
    let mut add = |name: &str, f: &mut dyn FnMut(&mut Piece), s: u32| {
        if let Some(mut p) = piece(name, s) {
            p.ruin = ruin;
            f(&mut p);
            out.push(p);
        }
    };
    // ---- openings
    let mut rose_done = false;
    for o in openings(w, lo, hi) {
        let set = |p: &mut Piece| {
            p.pts = vec![o.lo, o.hi];
            p.nrm = o.n;
            p.dir = o.u;
            p.w = o.t;
        };
        let narrow = o.wid <= 0.6;
        // a loading door: door-tall, floor inside at the sill, a drop outside
        let loading = !o.door && o.sill && !narrow && o.hgt >= 1.8;
        let names: Vec<&str> = match (style, o.door || loading, narrow) {
            (_, false, true) => vec!["Arrow Loop"],
            (Style::Castle, true, _) => vec!["Pointed Arch", if o.wid >= 2.5 { "Great Double Door" } else { "Wooden Door" }],
            (Style::Castle, false, _) => vec!["Tracery Window", "Stained Glass"],
            (Style::Cathedral | Style::Royal, true, _) => vec![if o.wid >= 1.5 { "Gothic Portal" } else { "Pointed Arch" }, "Great Double Door"],
            (Style::Cathedral | Style::Royal, false, _) => vec!["Tracery Window", "Stained Glass"],
            (Style::Village, true, _) => vec!["Door Surround", "Wooden Door"],
            (Style::Village, false, _) => vec!["Window Frame", "Shutters", "Leaded Glass"],
            (Style::Crypt, true, _) => vec!["Round Arch", "Iron Bars"],
            (Style::Crypt, false, _) => vec!["Window Frame", "Iron Bars"],
            (Style::Fortress, true, _) => vec!["Round Arch", if o.wid >= 2.0 { "Portcullis" } else { "Wooden Door" }],
            (Style::Fortress, false, _) => vec!["Window Frame", "Iron Bars"],
            (Style::Manor, true, _) => vec!["Door Surround", "Wooden Door"],
            (Style::Manor, false, _) => vec!["Window Frame", "Boarded Up"],
        };
        // surrounds sit on the outer face: each is fitted only as far out as the face beside
        // the opening runs flat (`face`), the portal falling back to a plain arch; a loading
        // door takes a plain leaf and arch, not a great gate over the drop
        let names: Vec<&str> = names
            .into_iter()
            .filter_map(|nm| match nm {
                "Great Double Door" if loading => Some("Wooden Door"),
                "Gothic Portal" if loading || !fits_face(&o, 2) => fits_face(&o, 1).then_some("Pointed Arch"),
                "Pointed Arch" | "Round Arch" | "Tracery Window" | "Door Surround" | "Window Frame" => fits_face(&o, 1).then_some(nm),
                "Shutters" => fits_face(&o, ((o.wid * 0.5) / VOXEL).ceil() as i32).then_some(nm),
                _ => Some(nm),
            })
            .collect();
        // ornate heads, outside only and each where the face runs flat under the whole of it
        // (`flat_face`): a royal window a pediment capping its own fitting (wide and high
        // enough to clear it), one manor door in three a pediment in place of its surround,
        // and a castle, cathedral or manor window left square-headed or plain a hood mould
        // (lifted clear of a frame's lintel)
        let mut names = names;
        let window = !o.door && !loading && !narrow;
        let exterior = {
            let at = |d: f32| {
                let q = o.lo + o.u * (o.wid * 0.5) + Vec3::Y * (o.hgt + 0.25) + o.n * d;
                IVec3::new((q.x / VOXEL).floor() as i32, (q.y / VOXEL).floor() as i32, (q.z / VOXEL).floor() as i32)
            };
            (0..12).all(|k| !w.solid(at(0.25 + k as f32 * VOXEL))) || clear_up(w, at(1.2)) >= 24
        };
        let head_of = |nm: &str| -> (f32, f32, f32) {
            let e = piece(nm, 0).and_then(|mut t| {
                set(&mut t);
                face_extent(&t, &o)
            });
            e.map_or((0.0, o.wid, o.hgt), |(x0, x1, _, y1)| (x0.min(0.0), x1.max(o.wid), y1.max(o.hgt)))
        };
        let fits_head = |p: &Piece| face_extent(p, &o).is_some_and(|b| flat_face(w, o.lo, o.u, o.n, b, (o.wid, o.hgt)));
        let headed = names.iter().copied().find(|n| HEADED.contains(n));
        let mut ornament: Option<Piece> = None;
        let manor_door = style == Style::Manor && o.door && exterior && mix(seed, o.lo) % 3 == 0;
        if exterior && ((royal && window) || manor_door) {
            // as wide as the opening, set up so its shelf (0.04 m over the top it is given)
            // clears the fitting's crown and its consoles (0.6 k deep under the shelf at 0.15 k
            // outside each jamb, k = width / 1.2 in 0.7..1.8) the fitting's flanks
            let k = (o.wid / 1.2).clamp(0.7, 1.8);
            let top = match headed {
                Some(nm) if !manor_door => {
                    let fit: Vec<Vec2> = piece(nm, 0)
                        .map(|mut t| {
                            set(&mut t);
                            super::build(&t).md.pos.iter().map(|q| Vec3::from(*q)).filter(|q| q.is_finite()).map(|q| Vec2::new((q - o.lo).dot(o.u), q.y - o.lo.y)).collect()
                        })
                        .unwrap_or_default();
                    let crown = fit.iter().map(|q| q.y).fold(o.hgt, f32::max);
                    let flank = fit.iter().filter(|q| [-0.15 * k, o.wid + 0.15 * k].iter().any(|x| (q.x - x).abs() < 0.07 * k + 0.06)).map(|q| q.y).fold(0.0, f32::max);
                    (crown - 0.02).max(flank + 0.6 * k - 0.02).max(o.hgt)
                }
                _ => o.hgt,
            };
            if let Some(mut p) = piece("Pediment", mix(seed, o.lo + Vec3::Y)) {
                p.pts = vec![o.lo, o.lo + o.u * o.wid + Vec3::Y * top];
                p.nrm = o.n;
                p.dir = o.u;
                p.w = o.t;
                p.ruin = ruin;
                if std::env::var("WP_DRESS_DEBUG").is_ok() {
                    eprintln!("HEAD Pediment at {:?} n {} over {headed:?} extent {:?} flat {}", o.lo, o.n, face_extent(&p, &o), fits_head(&p));
                }
                if fits_head(&p) {
                    if manor_door {
                        names.retain(|n| *n != "Door Surround");
                    }
                    ornament = Some(p);
                }
            }
        } else if exterior && window && !royal && matches!(style, Style::Castle | Style::Cathedral | Style::Manor) && !names.iter().any(|n| ARCHED.contains(n)) {
            let lift = headed.map_or(0.0, |nm| (head_of(nm).2 - o.hgt - 0.12).max(0.0));
            if let Some(mut p) = piece("Hood Mould", mix(seed, o.lo + Vec3::Y * 2.0)) {
                set(&mut p);
                p.pts[1] += Vec3::Y * lift;
                p.ruin = ruin;
                if fits_head(&p) {
                    ornament = Some(p);
                }
            }
        }
        for name in names {
            let s = next();
            add(name, &mut |p| set(p), s);
        }
        if let Some(orn) = ornament {
            add(orn.def, &mut |p| *p = orn.clone(), orn.seed);
        }
        // torches either side of exterior doors
        if o.door && !matches!(style, Style::Village | Style::Manor) && o.hgt >= 1.5 {
            for side in [-1.0f32, 1.0] {
                let x = if side < 0.0 { -0.45 } else { o.wid + 0.45 };
                let q = o.lo + o.u * x + Vec3::Y * (o.hgt * 0.75).min(2.4);
                let s = next();
                add(if style == Style::Crypt { "Wall Lantern" } else { "Wall Torch" }, &mut |p| {
                    p.pts = vec![q];
                    p.nrm = o.n;
                    p.ruin = 0.0;
                }, s);
            }
        }
        if o.door && base_style == Style::Village && style != Style::Manor {
            let q = o.lo + o.u * (o.wid + 0.4) + Vec3::Y * (o.hgt * 0.85).min(2.2);
            let s = next();
            add("Wall Lantern", &mut |p| {
                p.pts = vec![q];
                p.nrm = o.n;
            }, s);
            // a woodpile or a bench by the door
            let s2 = next();
            let g = o.lo + o.u * (-1.3) + o.n * 0.7;
            let yaw = o.u.x.atan2(o.u.z);
            add(if s2 % 2 == 0 { "Woodpile" } else { "Stone Bench" }, &mut |p| {
                p.pts = vec![g];
                p.yaw = yaw;
                p.ruin = 0.0;
            }, s2);
        }
        // banners over big castle gates, torch stands at cathedral doors
        if o.door && matches!(style, Style::Castle | Style::Fortress) && o.wid >= 2.0 {
            for side in [-1.0f32, 1.0] {
                let x = if side < 0.0 { -0.9 } else { o.wid + 0.9 };
                let q = o.lo + o.u * x + Vec3::Y * (o.hgt + 1.6);
                let s = next();
                add("Wall Banner", &mut |p| {
                    p.pts = vec![q];
                    p.nrm = o.n;
                }, s);
            }
        }
        // village shops: a hanging sign beside some doors, a striped awning over others
        if o.door && style == Style::Village {
            let s6 = next();
            match s6 % 4 {
                0 => {
                    let q = o.lo + o.u * (o.wid + 0.45) + Vec3::Y * (o.hgt + 0.35);
                    add("Shop Sign", &mut |p| {
                        p.pts = vec![q];
                        p.nrm = o.n;
                    }, s6);
                }
                1 => {
                    let q = o.lo + o.u * (o.wid * 0.5) + Vec3::Y * (o.hgt + 0.5);
                    add("Market Awning", &mut |p| {
                        p.pts = vec![q];
                        p.nrm = o.n;
                        p.scale = (o.wid / 2.4).clamp(0.6, 1.2);
                    }, s6);
                }
                _ => {}
            }
        }
        // window boxes under most house windows
        if !o.door && !loading && matches!(style, Style::Village | Style::Manor) && o.wid >= 0.8 {
            let s = next();
            if s % 3 != 0 {
                let q = o.lo + o.u * (o.wid * 0.5) - Vec3::Y * 0.22;
                add("Window Box", &mut |p| {
                    p.pts = vec![q];
                    p.nrm = o.n;
                    p.scale = o.wid.clamp(0.6, 1.3);
                }, s);
            }
        }
        // a rose window in the solid wall over a church's main door
        if o.door && style == Style::Cathedral && !rose_done && o.wid >= 1.4 {
            let vox = |p: Vec3| IVec3::new((p.x / VOXEL).floor() as i32, (p.y / VOXEL).floor() as i32, (p.z / VOXEL).floor() as i32);
            // above the gothic portal's gable when the door has one (pieces17: the outer order
            // spans wid + 1.68 m, rises 0.78 of that, the gable apex 1.1 m higher)
            let head = if o.wid >= 1.5 { o.hgt + (o.wid + 1.68) * 0.78 + 1.1 } else { o.hgt + 0.6 };
            for r in [1.6f32, 1.2, 0.9] {
                let c = o.lo + o.u * (o.wid * 0.5) + Vec3::Y * (head + 0.5 + r);
                let behind = -o.n * (VOXEL * 0.5);
                // every voxel of the disc's wall solid (no window there), open air in front
                let solid = (0..16).all(|k| {
                    let a = k as f32 / 16.0 * std::f32::consts::TAU;
                    let q = c + (o.u * a.cos() + Vec3::Y * a.sin()) * (r + 0.2) + behind;
                    w.solid(vox(q)) && w.solid(vox(c + behind)) && !w.solid(vox(q - behind * 2.0))
                });
                if solid {
                    let s5 = next();
                    add("Rose Window", &mut |p| {
                        p.pts = vec![c];
                        p.nrm = o.n;
                        p.scale = r / 1.6;
                        p.ruin = 0.0;
                    }, s5);
                    rose_done = true;
                    break;
                }
            }
        }
        let out_q = o.lo + o.u * (o.wid * 0.5) + o.n * 1.2;
        let outdoors = clear_up(w, IVec3::new((out_q.x / VOXEL).floor() as i32, ((o.lo.y + 0.25) / VOXEL).floor() as i32, (out_q.z / VOXEL).floor() as i32)) >= 40;
        if o.door && style == Style::Cathedral && outdoors {
            for side in [-1.0f32, 1.0] {
                let x = if side < 0.0 { -1.0 } else { o.wid + 1.0 };
                let q = o.lo + o.u * x + o.n * 1.2;
                let s = next();
                add("Torch Stand", &mut |p| {
                    p.pts = vec![q];
                    p.ruin = 0.0;
                }, s);
            }
        }
    }
    // ---- wall tops (flat, not roofs): battlements / parapets
    if base_style != Style::Village {
        let mut tops: HashMap<i32, Vec<IVec3>> = HashMap::new();
        for z in lo.z..=hi.z {
            for x in lo.x..=hi.x {
                for y in (lo.y..=hi.y).rev() {
                    let p = IVec3::new(x, y, z);
                    if building(w, p) {
                        let m = w.get(p).mat;
                        if !w.solid(p + IVec3::Y) && m != 17 && m != 18 {
                            tops.entry(y).or_default().push(p);
                        }
                        break;
                    }
                }
            }
        }
        let mut used: HashSet<IVec3> = HashSet::new();
        // ground-level tops (a paved courtyard or plaza joined to the building) aren't wall tops
        let mut levels: Vec<_> = tops.into_iter().filter(|(y, v)| v.len() >= 12 && *y > lo.y + 4).collect();
        levels.sort_by_key(|(y, _)| -*y);
        for (_, cells) in levels.into_iter().take(4) {
            let seed_cell = cells[cells.len() / 2];
            if used.contains(&seed_cell) {
                continue;
            }
            let aim = (seed_cell.as_vec3() + Vec3::splat(0.5)) * VOXEL;
            if let Some(r) = trace::top_outline(w, seed_cell, aim, 20_000) {
                for c in &cells {
                    used.insert(*c);
                }
                // a royal capital's long runs take a pierced parapet; a tower top keeps the plain
                // one, which `royal_from` gives up to its dome
                let crown = {
                    let (bl, bh) = r.pts.iter().fold((Vec2::MAX, Vec2::MIN), |(a, b), q| (a.min(Vec2::new(q.x, q.z)), b.max(Vec2::new(q.x, q.z))));
                    r.closed && r.pts.len() >= 3 && (bh - bl).min_element() >= 2.0 && cells.len() <= 220
                };
                let name = match style {
                    Style::Crypt => "Ruined Battlements",
                    Style::Cathedral if royal && !crown => "Pierced Parapet",
                    Style::Cathedral => "Plain Parapet",
                    Style::Fortress => "Machicolations",
                    _ => "Battlements",
                };
                let pts = r.pts.clone();
                let s = next();
                add(name, &mut |p| {
                    p.pts = pts.clone();
                    p.closed = r.closed;
                }, s);
                // pinnacles on the parapet: one on each outer corner (every point of a stepped
                // outline put two through each other), set in onto the parapet's corner (its
                // 0.5 m wall stands inside the outline)
                if style == Style::Cathedral && r.closed {
                    for (q, out) in outer_corners(&r.pts, round_top(&r.pts)).into_iter().take(8) {
                        let s2 = next();
                        // a pierced parapet has its own on every post (the draw stays, so what
                        // comes after keeps its seeds)
                        if name != "Plain Parapet" {
                            continue;
                        }
                        let qq = q - out * 0.3 + Vec3::Y * 1.05;
                        add("Pinnacle", &mut |p| {
                            p.pts = vec![qq];
                        }, s2);
                    }
                }
                // tower tops (small closed outlines): a set-back spire, gargoyles at the corners
                // (a top too narrow for a roof - a ruin's stub of wall - takes none)
                let (bl, bh) = r.pts.iter().fold((Vec2::MAX, Vec2::MIN), |(a, b), q| (a.min(Vec2::new(q.x, q.z)), b.max(Vec2::new(q.x, q.z))));
                let roofable = r.pts.len() >= 3 && (bh - bl).min_element() >= 2.0;
                if r.closed && roofable && cells.len() <= 220 && matches!(style, Style::Castle | Style::Cathedral | Style::Fortress) {
                    let pts = r.pts.clone();
                    let s3 = next();
                    // a round top takes a cone (or a dome on a church), a square one a spire
                    let round = round_top(&pts);
                    let roof = match style {
                        Style::Fortress => "Conical Roof",
                        Style::Cathedral if round => "Ribbed Dome",
                        _ if round => "Conical Roof",
                        _ => "Spire",
                    };
                    add(roof, &mut |p| {
                        p.pts = pts.clone();
                        p.closed = true;
                        p.w = 1.0;
                        p.ruin = 0.0;
                    }, s3);
                    // gargoyles: one at each outer corner, out along its bisector (inner corners
                    // would bury them in the walls either side)
                    let corners = outer_corners(&r.pts, round);
                    if std::env::var("WP_DRESS_DEBUG").is_ok() {
                        eprintln!("TOP closed {} cells {} pts {} round {round} corners {:?}", r.closed, cells.len(), r.pts.len(), corners.iter().map(|(q, o)| (q.x, q.y, q.z, o.x, o.z)).collect::<Vec<_>>());
                    }
                    for (q, out) in corners.into_iter().take(8) {
                        let s4 = next();
                        let at = q - Vec3::Y * 0.9;
                        add("Gargoyle", &mut |p| {
                            p.pts = vec![at];
                            p.nrm = out;
                            p.ruin = 0.0;
                        }, s4);
                    }
                }
            }
        }
    }
    // ---- rooms under ceilings
    // the highest ground just outside the structure: a roofless floor up to a storey above it
    // is a room (a ruined nave on a slope stands on a deep foundation), higher is a tower top
    let open_floor_max = [(lo.x - 3, lo.z - 3), (hi.x + 3, lo.z - 3), (lo.x - 3, hi.z + 3), (hi.x + 3, hi.z + 3)]
        .iter()
        .map(|&(x, z)| trace::ground_at(w, (x as f32 + 0.5) * VOXEL, (z as f32 + 0.5) * VOXEL, (hi.y + 4) as f32 * VOXEL))
        .fold(f32::MIN, f32::max)
        + 3.5;
    let mut rooms: HashSet<(i32, i32, i32, i32)> = HashSet::new();
    let step = 4;
    for z in (lo.z + 1..hi.z).step_by(step) {
        for x in (lo.x + 1..hi.x).step_by(step) {
            for y in lo.y + 1..hi.y {
                let a = IVec3::new(x, y, z);
                if w.solid(a) || !w.solid(a - IVec3::Y) {
                    continue;
                }
                // a floor cell: find the ceiling above
                let Some(k) = (1..16).find(|&k| w.solid(a + IVec3::Y * k)) else {
                    // open to the sky (a roofless ruin): furnish the walled floor anyway - at
                    // ground level only (a tower top inside its battlements is not a room)
                    if (a.y <= lo.y + 6 || (a.y as f32 * VOXEL) <= open_floor_max) && matches!(style, Style::Cathedral | Style::Crypt | Style::Castle | Style::Fortress) {
                        let fr = trace::floor_room_clamped(w, a - IVec3::Y, 4000, (lo, hi));
                        if std::env::var("WP_DRESS_DEBUG").is_ok() && style == Style::Cathedral {
                            eprintln!("DRESS   open floor at {a}: {fr:?}");
                        }
                        if let Some((flo, fhi)) = fr {
                            let key = ((flo.x * 10.0) as i32, (flo.z * 10.0) as i32, (fhi.x * 10.0) as i32, (flo.y * 10.0) as i32 + 7);
                            if rooms.insert(key) {
                                let wall_h = ((hi.y + 1) as f32 * VOXEL - flo.y).clamp(2.5, 12.0);
                                extra.extend(furnish(w, style, flo, fhi, flo.y, wall_h, next(), true));
                            }
                        }
                    }
                    continue;
                };
                let ceil = a + IVec3::Y * k;
                if !building(w, ceil) || k < 4 {
                    continue;
                }
                let cr = trace::ceiling_room_in(w, ceil, 3000, Some((lo, hi)));
                if std::env::var("WP_DRESS_DEBUG").is_ok() && style == Style::Cathedral {
                    eprintln!("DRESS   ceiling at {ceil} (k {k}): {cr:?}");
                }
                if let Some((rlo, rhi, floor)) = cr {
                    let key = ((rlo.x * 10.0) as i32, (rlo.z * 10.0) as i32, (rhi.x * 10.0) as i32, (rlo.y * 10.0) as i32);
                    if !rooms.insert(key) {
                        continue;
                    }
                    let span = (rhi.x - rlo.x).min(rhi.z - rlo.z);
                    let h = rlo.y - floor;
                    // a vault fills the room's box: only where the box is all under the ceiling
                    // and walled round (a round tower's or an L-shaped room's box runs into its
                    // walls); elsewhere braced beams, which span what is there
                    let boxed = boxed_room(w, rlo, rhi, floor);
                    if std::env::var("WP_DRESS_DEBUG").is_ok() {
                        eprintln!("ROOM {rlo} {rhi} floor {floor} span {span} h {h} boxed {boxed}");
                    }
                    let ceiling_piece = match style {
                        Style::Cathedral | Style::Castle if span <= 10.0 && h >= 4.0 => if boxed { "Rib Vault" } else { "Braced Beams" },
                        Style::Crypt => "Hanging Chains",
                        // a great hall too wide to vault gets an open timber roof
                        Style::Castle | Style::Fortress | Style::Manor | Style::Cathedral if span >= 5.0 && h >= 5.0 => "Hammerbeam Roof",
                        Style::Village | Style::Manor => "Timber Beams",
                        _ => "Braced Beams",
                    };
                    // a royal hall or chapel tall enough, and long enough for two bays of fans,
                    // takes a fan vault (its pendants hang down the middle at the bay centres)
                    let (ll, sl) = ((rhi.x - rlo.x).max(rhi.z - rlo.z), (rhi.x - rlo.x).min(rhi.z - rlo.z));
                    let bays = ((ll / sl.max(0.5)).round() as usize).max(1);
                    let ceiling_piece = if royal && ceiling_piece == "Rib Vault" && h >= 5.0 && bays >= 2 { "Fan Vault" } else { ceiling_piece };
                    let s = next();
                    if ceiling_piece == "Hanging Chains" {
                        let c = (rlo + rhi) * 0.5;
                        add(ceiling_piece, &mut |p| {
                            p.pts = vec![c];
                            p.h = h;
                        }, s);
                    } else {
                        add(ceiling_piece, &mut |p| {
                            p.pts = vec![rlo, rhi];
                            p.h = h;
                        }, s);
                    }
                    // trims round the room: a skirting at the floor and a cornice under a flat
                    // ceiling, in the style's materials
                    let (skirt, cornice) = match style {
                        Style::Castle | Style::Royal => (Some("Stone Skirting"), if ceiling_piece == "Rib Vault" { None } else { Some("Dentil Cornice") }),
                        Style::Manor => (Some("Baseboard"), Some("Crown Moulding")),
                        Style::Village => (Some("Baseboard"), None),
                        _ => (None, None),
                    };
                    // neglect: webs in the corners of crypts, manors and anything badly ruined
                    let webs = if matches!(style, Style::Crypt | Style::Manor) || ruin > 0.5 { Some("Cobwebs") } else { None };
                    if skirt.is_some() || cornice.is_some() || webs.is_some() {
                        // a wall voxel facing into the room: march out from the room's middle
                        let mid = (rlo + rhi) * 0.5;
                        let start = IVec3::new((mid.x / VOXEL).floor() as i32, ((floor + 1.0) / VOXEL).floor() as i32, (mid.z / VOXEL).floor() as i32);
                        let mut wall_hit = None;
                        // no further than the room's own half size (a doorway must not lead the
                        // march out to another building)
                        let reach = (((rhi - rlo).abs().max_element() / VOXEL) as i32) / 2 + 3;
                        'dirs: for d in [IVec3::NEG_X, IVec3::X, IVec3::NEG_Z, IVec3::Z] {
                            for k in 1..reach {
                                let c = start + d * k;
                                if w.solid(c) {
                                    if building(w, c) {
                                        wall_hit = Some((c, -d));
                                        break 'dirs;
                                    }
                                    break;
                                }
                            }
                        }
                        if let Some((wh, wn)) = wall_hit {
                            for (k, (name, at)) in [(skirt, TrimAt::Floor), (cornice, TrimAt::Ceiling), (webs, TrimAt::Ceiling)].into_iter().enumerate() {
                                let Some(name) = name else { continue };
                                if let Some(r) = trace::trim_run(w, wh, wn, at, 0.0, 800) {
                                    // a derived seed: drawing from next() would shift every later
                                    // choice (room types) and re-roll the whole building
                                    let s3 = s.wrapping_mul(2654435761).wrapping_add(k as u32 + 1);
                                    add(name, &mut |p| {
                                        p.pts = r.pts.clone();
                                        p.closed = r.closed;
                                        p.ruin = 0.0;
                                    }, s3);
                                }
                            }
                        }
                    }
                    if h >= 3.5 && !matches!(style, Style::Village | Style::Manor) {
                        // under a fan vault, between two pendants rather than through one
                        let mut c = (rlo + rhi) * 0.5;
                        if ceiling_piece == "Fan Vault" && bays % 2 == 1 {
                            c += (if rhi.x - rlo.x >= rhi.z - rlo.z { Vec3::X } else { Vec3::Z }) * (ll / bays as f32 * 0.5);
                        }
                        let s2 = next();
                        let lamp = match style {
                            Style::Crypt => "Hanging Lantern",
                            Style::Fortress => "Hanging Brazier",
                            _ => "Chandelier",
                        };
                        add(lamp, &mut |p| {
                            p.pts = vec![c];
                            p.h = h;
                            p.ruin = 0.0;
                        }, s2);
                    }
                    if style == Style::Cathedral {
                        if let Some((flo, fhi)) = trace::floor_room(w, a - IVec3::Y, 3000) {
                            let s3 = next();
                            add("Checkered Floor", &mut |p| p.pts = vec![flo, fhi], s3);
                        }
                    }
                    if style == Style::Crypt {
                        let c = Vec3::new((rlo.x + rhi.x) * 0.5, floor, (rlo.z + rhi.z) * 0.5);
                        let s4 = next();
                        add("Candles", &mut |p| p.pts = vec![c], s4);
                    }
                    // lived-in rooms: a fireplace on the west wall, a table and chairs, a bed
                    extra.extend(furnish(w, style, rlo, rhi, floor, h, next(), false));
                    if style == Style::Manor {
                        let c = (rlo + rhi) * 0.5;
                        let s9 = next();
                        add("Tattered Drapes", &mut |p| {
                            p.pts = vec![c];
                            p.h = h;
                        }, s9);
                    }
                    if base_style == Style::Village && span >= 3.0 {
                        let cz = (rlo.z + rhi.z) * 0.5;
                        let cx = (rlo.x + rhi.x) * 0.5;
                        let wall = IVec3::new(((rlo.x - 0.25) / VOXEL).floor() as i32, ((floor + 1.0) / VOXEL) as i32, (cz / VOXEL) as i32);
                        if building(w, wall) {
                            let s5 = next();
                            add("Fireplace", &mut |p| {
                                p.pts = vec![Vec3::new(rlo.x, floor, cz), Vec3::new(rlo.x, rlo.y, cz)];
                                p.nrm = Vec3::X;
                                p.ruin = 0.0;
                            }, s5);
                        }
                        let s6 = next();
                        add("Table", &mut |p| {
                            p.pts = vec![Vec3::new(cx + 0.4, floor, cz)];
                            p.yaw = 1.5708;
                            p.scale = 0.8;
                        }, s6);
                        for (k, dz) in [-0.75f32, 0.75].iter().enumerate() {
                            let s7 = next();
                            let yaw = if k == 0 { 0.0 } else { 3.1416 };
                            add("Chair", &mut |p| {
                                p.pts = vec![Vec3::new(cx + 0.4, floor, cz + dz)];
                                p.yaw = yaw;
                            }, s7);
                        }
                        if rhi.x - rlo.x >= 4.5 || rhi.z - rlo.z >= 4.5 {
                            let s8 = next();
                            add("Bed", &mut |p| {
                                p.pts = vec![Vec3::new(rhi.x - 0.6, floor, rlo.z + 1.15)];
                                p.yaw = 0.0;
                                p.ruin = 0.0;
                            }, s8);
                        }
                    }
                }
            }
        }
    }
    // ---- outside corners: quoins (castle, cathedral), base course round the outside
    if matches!(style, Style::Castle | Style::Cathedral | Style::Fortress) {
        let mut corners = 0;
        for (cx, cz, uz) in [(lo.x, lo.z, -1), (hi.x, lo.z, -1), (hi.x, hi.z, 1), (lo.x, hi.z, 1)] {
            if corners >= 4 {
                break;
            }
            let p = IVec3::new(cx, lo.y + 3, cz);
            if !building(w, p) {
                continue;
            }
            if let Some((b, t, na, nb)) = trace::outside_corner(w, p, IVec3::new(0, 0, uz)) {
                let s = next();
                add("Quoins", &mut |q| {
                    q.pts = vec![b, t];
                    q.nrm = na;
                    q.dir = nb;
                    q.ruin = 0.0;
                }, s);
                corners += 1;
            }
        }
        // base course from the first exterior face found on the low-z side
        for x in lo.x..=hi.x {
            let p = IVec3::new(x, lo.y + 2, lo.z);
            if building(w, p) && !w.solid(p - IVec3::Z) {
                if let Some(r) = trace::trim_run(w, p, IVec3::NEG_Z, TrimAt::Floor, 0.0, 600) {
                    let s = next();
                    add("Base Course", &mut |q| {
                        q.pts = r.pts.clone();
                        q.closed = r.closed;
                        q.ruin = 0.0;
                    }, s);
                }
                break;
            }
        }
    }
    // churches: buttresses down both long outside walls, every 4 m between the windows (not
    // where the walls already have piers of their own)
    if style == Style::Cathedral {
        let size = hi - lo;
        let along_z = size.z >= size.x;
        let holes = openings(w, lo, hi);
        let span = if along_z { (lo.z + 3, hi.z - 3) } else { (lo.x + 3, hi.x - 3) };
        let mid_y = lo.y + 3;
        for side in [-1i32, 1] {
            let n = if along_z { IVec3::new(side, 0, 0) } else { IVec3::new(0, 0, side) };
            let nf = n.as_vec3();
            // depth of the first building voxel marching in from outside the box, per column
            let probe = |k: i32| -> Option<(i32, IVec3)> {
                let (start, step) = if along_z {
                    (IVec3::new(if side > 0 { hi.x + 1 } else { lo.x - 1 }, mid_y, k), IVec3::new(-side, 0, 0))
                } else {
                    (IVec3::new(k, mid_y, if side > 0 { hi.z + 1 } else { lo.z - 1 }), IVec3::new(0, 0, -side))
                };
                (0..10).map(|d| (d, start + step * d)).find(|(_, c)| building(w, *c))
            };
            let cols: Vec<(i32, Option<(i32, IVec3)>)> = (span.0 - 3..=span.1 + 3).map(|k| (k, probe(k))).collect();
            // the main wall plane: the commonest depth
            let mut hist = [0usize; 10];
            for (_, c) in &cols {
                if let Some((d, _)) = c {
                    hist[*d as usize] += 1;
                }
            }
            let Some(dwall) = (0..10).max_by_key(|&d| hist[d]).filter(|&d| hist[d] > 0) else { continue };
            let dwall = dwall as i32;
            let depth = |k: i32| cols.iter().find(|(kk, _)| *kk == k).and_then(|(_, c)| c.map(|(d, _)| d));
            let mut k = span.0;
            while k <= span.1 {
                let here = cols.iter().find(|(kk, _)| *kk == k).and_then(|(_, c)| *c);
                let kk = k;
                k += 8;
                let Some((d, hitv)) = here else { continue };
                // on the wall's plane, nothing standing out near it, and the face flat across the
                // buttress (a round tower's stepped face would bury its back)
                if d != dwall || (kk - 3..=kk + 3).any(|j| depth(j).is_some_and(|dj| dj < dwall)) || !(kk - 2..=kk + 2).filter(|j| (span.0..=span.1).contains(j)).all(|j| depth(j) == Some(dwall)) {
                    continue;
                }
                let (f, top) = trace::wall_span(w, hitv, n);
                // the face flat across the buttress up its whole height, not just the probe's
                // row (a wall that steps out higher up buries its back, one that steps in or
                // breaks off leaves it standing free): it stops under the first row that isn't
                let cell = |j: i32, y: i32, d: i32| {
                    if along_z {
                        IVec3::new((if side > 0 { hi.x + 1 } else { lo.x - 1 }) - side * d, y, j)
                    } else {
                        IVec3::new(j, y, (if side > 0 { hi.z + 1 } else { lo.z - 1 }) - side * d)
                    }
                };
                let flat_row = |y: i32| (kk - 2..=kk + 2).all(|j| building(w, cell(j, y, dwall)) && (1..=3).all(|d| !w.solid(cell(j, y, dwall - d))));
                let top = ((f / VOXEL).round() as i32..(top / VOXEL).round() as i32).find(|&y| !flat_row(y)).map_or(top, |y| y as f32 * VOXEL);
                if top - f < 5.0 {
                    continue;
                }
                let face = (hitv.as_vec3() + Vec3::splat(0.5)) * VOXEL + nf * (VOXEL * 0.5);
                let base = Vec3::new(face.x, f, face.z);
                let blocked = holes.iter().any(|o| {
                    o.n.dot(nf) > 0.9 && {
                        let x = (base - o.lo).dot(o.u);
                        x > -0.9 && x < o.wid + 0.9
                    }
                });
                if blocked {
                    continue;
                }
                // and nothing of it inside the masonry (a corbelled top it would run into)
                let buried = piece("Buttress", 0).is_some_and(|mut t| {
                    t.pts = vec![base, base + Vec3::Y * (top - f)];
                    t.nrm = nf;
                    t.ruin = (ruin * 0.6).min(0.5);
                    let pos: Vec<Vec3> = super::build(&t).md.pos.iter().map(|q| Vec3::from(*q)).filter(|q| q.is_finite() && (*q - base).dot(nf) > 0.03).collect();
                    pos.iter().filter(|q| building(w, IVec3::new((q.x / VOXEL).floor() as i32, (q.y / VOXEL).floor() as i32, (q.z / VOXEL).floor() as i32))).count() * 50 > pos.len()
                });
                if buried {
                    continue;
                }
                let s4 = next();
                add("Buttress", &mut |p| {
                    p.pts = vec![base, base + Vec3::Y * (top - f)];
                    p.nrm = nf;
                    p.ruin = (ruin * 0.6).min(0.5);
                }, s4);
            }
        }
    }
    // one oculus window: in the wall over a side door (not the portal under the rose window),
    // else as high on an end wall (a gable) as the face runs flat round the whole ring, with
    // 0.6 m of wall to spare beside it and nothing else on the face there (a buttress, the rose
    // window, the royal string courses 4.5 m and 9 m over the base course)
    if style == Style::Cathedral {
        let size = hi - lo;
        let along_z = size.z >= size.x;
        let long = if along_z { Vec3::Z } else { Vec3::X };
        let base_y = out.iter().find(|p| p.def == "Base Course").and_then(|p| p.pts.first()).map(|q| q.y);
        let roses: Vec<(Vec3, f32)> = out.iter().filter(|p| p.def == "Rose Window" && !p.pts.is_empty()).map(|p| (p.pts[0], 1.9 * p.scale)).collect();
        let piers: Vec<(Vec3, Vec3, f32)> = out.iter().filter(|p| p.def == "Buttress" && p.pts.len() > 1).map(|p| (p.pts[0], p.nrm, p.pts[1].y)).collect();
        let clear = |c: Vec3, n: Vec3, r: f32| {
            let u = Vec3::new(-n.z, 0.0, n.x);
            flat_face(w, c, u, n, (-r - 0.6, r + 0.6, -r - 0.1, r + 0.1), (0.0, 0.0))
                && roses.iter().all(|(q, rr)| q.distance(c) > r + rr + 0.3)
                && piers.iter().all(|(b, bn, top)| bn.dot(n) < 0.9 || (*b - c).dot(u).abs() > r + 0.8 || c.y - r > *top)
                && !(royal && base_y.is_some_and(|by| [4.5f32, 9.0].iter().any(|up| (c.y - by - up).abs() < r + 0.3)))
        };
        let mut found: Option<(Vec3, Vec3, f32)> = None;
        'doors: for o in openings(w, lo, hi).iter().filter(|o| o.door && o.n.dot(long).abs() < 0.5) {
            let head = if o.wid >= 1.5 { o.hgt + (o.wid + 1.68) * 0.78 + 1.1 } else { o.hgt + 0.6 };
            for s in [1.0f32, 0.8] {
                let c = o.lo + o.u * (o.wid * 0.5) + Vec3::Y * (head + 0.3 + 1.01 * s);
                if clear(c, o.n, 1.01 * s) {
                    found = Some((c, o.n, s));
                    break 'doors;
                }
            }
        }
        if found.is_none() {
            let mid = (lo + hi) / 2;
            let rose_end = roses.first().is_some_and(|(q, _)| (*q - (lo + hi).as_vec3() * (VOXEL * 0.5)).dot(long) > 0.0);
            'ends: for sign in if rose_end { [-1i32, 1] } else { [1, -1] } {
                let n = long * sign as f32;
                let step = -IVec3::new(n.x as i32, 0, n.z as i32);
                for y in (lo.y + 8..=hi.y - 2).rev() {
                    let start = if along_z { IVec3::new(mid.x, y, if sign > 0 { hi.z + 1 } else { lo.z - 1 }) } else { IVec3::new(if sign > 0 { hi.x + 1 } else { lo.x - 1 }, y, mid.z) };
                    let Some(c) = (0..12).map(|d| start + step * d).find(|c| building(w, *c)) else { continue };
                    if w.solid(c - step) {
                        continue;
                    }
                    let face = (c.as_vec3() + Vec3::splat(0.5)) * VOXEL + n * (VOXEL * 0.5);
                    for s in [1.0f32, 0.8] {
                        if clear(face, n, 1.01 * s) {
                            found = Some((face, n, s));
                            break 'ends;
                        }
                    }
                }
            }
        }
        if let Some((c, n, s)) = found {
            if let Some(mut p) = piece("Oculus Window", mix(seed, c)) {
                p.pts = vec![c];
                p.nrm = n;
                p.scale = s;
                p.ruin = ruin;
                out.push(p);
            }
        }
    }
    // ruins are overgrown: ivy climbing a few exterior walls, curtains from the tops
    if matches!(style, Style::Crypt | Style::Manor) || ruin > 0.5 {
        let mid_y = lo.y + ((hi.y - lo.y) / 3).max(4);
        let mut faces: Vec<(Vec3, Vec3, Option<f32>)> = Vec::new();
        for (axis, sign) in [(0usize, -1i32), (0, 1), (2, -1), (2, 1)] {
            let (a0, a1) = if axis == 0 { (lo.z, hi.z) } else { (lo.x, hi.x) };
            let mut t = a0 + 3;
            while t <= a1 - 3 {
                // march in from outside the box until the first building voxel
                let (start, step) = if axis == 0 {
                    (IVec3::new(if sign < 0 { lo.x - 1 } else { hi.x + 1 }, mid_y, t), IVec3::new(-sign, 0, 0))
                } else {
                    (IVec3::new(t, mid_y, if sign < 0 { lo.z - 1 } else { hi.z + 1 }), IVec3::new(0, 0, -sign))
                };
                let mut c = start;
                for _ in 0..12 {
                    if building(w, c) {
                        let nrm = -step.as_vec3();
                        let face = (c.as_vec3() + Vec3::splat(0.5) + nrm * 0.5) * VOXEL;
                        // the wall flat behind the ivy's whole sheet (2.6 m wide, up to 4.3 m
                        // tall from 45% of that below its anchor), else at 70% or half size; a face that
                        // steps (a round tower, a palisade's stakes) or breaks off takes none
                        let u = Vec3::new(-nrm.z, 0.0, nrm.x);
                        if !w.solid(c - step) {
                            faces.push((face, nrm, [1.0f32, 0.7, 0.5].into_iter().find(|&s| flat_face(w, face, u, nrm, (-1.3 * s, 1.3 * s, -1.95 * s, 2.4 * s), (0.0, 0.0)))));
                        }
                        break;
                    }
                    c += step;
                }
                t += 9;
            }
        }
        let want = (faces.len() / 3).clamp(1, 6);
        for i in 0..want.min(faces.len()) {
            let pick = (next() as usize) % faces.len();
            let (f, n, sc) = faces.swap_remove(pick);
            let s = next();
            if i % 3 != 2 && sc.is_none() {
                continue;
            }
            if let Some(mut p) = piece(if i % 3 == 2 { "Hanging Ivy" } else { "Wall Ivy" }, s) {
                p.pts = vec![if i % 3 == 2 { f + Vec3::Y * 2.0 } else { f }];
                p.nrm = n;
                if i % 3 != 2 {
                    p.scale = sc.unwrap_or(1.0);
                }
                out.push(p);
            }
        }
    }
    out.extend(extra);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voxel::{mats_of, Vox};

    /// A closed stone hall dressed as a cathedral gets pews facing an altar; as a crypt it gets
    /// niches or coffin shelves on its solid walls.
    #[test]
    fn rooms_are_furnished_by_style() {
        let stone = Vox { mat: crate::voxel::mats_of(Family::Building)[0], den: 255 };
        let mut w = World::default();
        // 12 x 7 m hall inside 1 m walls, 5 m to the ceiling
        for x in 0..28 {
            for z in 0..18 {
                w.set(IVec3::new(x, 0, z), stone);
                w.set(IVec3::new(x, 11, z), stone);
                for y in 1..11 {
                    if !(2..=25).contains(&x) || !(2..=15).contains(&z) {
                        w.set(IVec3::new(x, y, z), stone);
                    }
                }
            }
        }
        let (rlo, rhi, floor) = (Vec3::new(1.0, 5.5, 1.0), Vec3::new(13.0, 5.5, 8.0), 0.5);
        let cath = furnish(&w, Style::Cathedral, rlo, rhi, floor, 5.0, 7, false);
        let pews = cath.iter().filter(|p| p.def == "Pew").count();
        assert!(pews >= 6, "pews: {pews}");
        assert!(cath.iter().any(|p| p.def == "Altar"));
        assert!(cath.iter().all(|p| p.pts.iter().all(|q| q.x > 0.9 && q.x < 13.1 && q.z > 0.9 && q.z < 8.1)), "furniture left the room");
        let crypt = furnish(&w, Style::Crypt, rlo, rhi, floor, 5.0, 7, false);
        assert!(crypt.iter().any(|p| p.def == "Burial Niches" || p.def == "Coffin Shelves"), "{:?}", crypt.iter().map(|p| p.def).collect::<Vec<_>>());
        let castle = furnish(&w, Style::Castle, rlo, rhi, floor, 5.0, 7, true);
        assert!(castle.iter().any(|p| p.def == "Rubble" || p.def == "Masonry Pile"), "open-sky rooms get ruin dressing");
        // a 12 m hall is long enough for a laid banquet table
        assert!(castle.iter().any(|p| p.def == "Tapestry") && castle.iter().any(|p| p.def == "Banquet Table"));
    }

    /// A tall plain church gets buttresses down both long walls, none across its windows.
    #[test]
    fn royal_halls_get_the_ornate_finish() {
        let ground = Vox { mat: mats_of(Family::Terrain)[0], den: 255 };
        let stone = Vox { mat: mats_of(Family::Building)[0], den: 255 };
        let mut w = World::default();
        for x in -12..40 {
            for z in -12..60 {
                w.set(IVec3::new(x, 0, z), ground);
            }
        }
        // the buttress test's nave, its flat roof 7.5 m up (in the room scan's reach, 2.5 m
        // over the window heads for the pediments): 12 x 40 voxels, a door in one end and two
        // 1.5 x 3 m windows down each side
        for x in 0..12 {
            for z in 0..40 {
                for y in 1..=16 {
                    if x == 0 || x == 11 || z == 0 || z == 39 || y == 16 {
                        w.set(IVec3::new(x, y, z), stone);
                    }
                }
            }
        }
        for y in 1..6 {
            for x in 5..7 {
                w.set(IVec3::new(x, y, 0), Vox::default());
            }
        }
        for z0 in [10, 26] {
            for y in 6..12 {
                for z in z0..z0 + 3 {
                    w.set(IVec3::new(0, y, z), Vox::default());
                    w.set(IVec3::new(11, y, z), Vox::default());
                }
            }
        }
        let hit = IVec3::new(0, 4, 20);
        let count = |ps: &[Piece], n: &str| ps.iter().filter(|p| p.def == n).count();
        let royal = dress(&w, hit, Style::Royal, 3, 0.0);
        let names = |ps: &[Piece]| ps.iter().map(|p| p.def).collect::<Vec<_>>();
        assert!(count(&royal, "Pediment") >= 2, "royal windows get pediments: {:?}", names(&royal));
        assert!(count(&royal, "Tracery Window") >= 2, "and keep their own surrounds");
        assert!(count(&royal, "Pierced Parapet") >= 1 && count(&royal, "Plain Parapet") == 0, "the long royal wall top is pierced: {:?}", names(&royal));
        assert_eq!(count(&royal, "Oculus Window"), 1, "one oculus: {:?}", names(&royal));
        let again = dress(&w, hit, Style::Royal, 3, 0.0);
        assert!(royal.len() == again.len() && royal.iter().zip(&again).all(|(a, b)| a.def == b.def && a.pts == b.pts && a.seed == b.seed && a.scale == b.scale), "royal dressing is deterministic");
        let cath = dress(&w, hit, Style::Cathedral, 3, 0.0);
        assert_eq!(count(&cath, "Pediment") + count(&cath, "Fan Vault") + count(&cath, "Pierced Parapet") + count(&cath, "Hood Mould"), 0, "{:?}", names(&cath));
        assert_eq!(count(&cath, "Oculus Window"), 1, "{:?}", names(&cath));
        // where the cathedral rib-vaults a hall (boxed, h >= 5 m, two bays or more) the royal
        // capital fans it
        assert!(count(&royal, "Rib Vault") == 0 && count(&royal, "Fan Vault") == count(&cath, "Rib Vault"), "royal {:?}", names(&royal));
        // the oculus high on an end wall, the ring clear of the roof
        let oc = cath.iter().find(|p| p.def == "Oculus Window").unwrap();
        assert!(oc.pts[0].y >= 5.0 && oc.pts[0].y + 1.01 * oc.scale <= 8.5 && oc.nrm.z.abs() > 0.9, "oculus at {:?} facing {:?}", oc.pts[0], oc.nrm);
        let manor = dress(&w, hit, Style::Manor, 3, 0.0);
        assert!(count(&manor, "Hood Mould") >= 2, "manor windows get hood moulds: {:?}", names(&manor));
    }

    #[test]
    fn churches_get_buttresses_between_windows() {
        let ground = Vox { mat: mats_of(Family::Terrain)[0], den: 255 };
        let stone = Vox { mat: mats_of(Family::Building)[0], den: 255 };
        let mut w = World::default();
        for x in -12..40 {
            for z in -12..60 {
                w.set(IVec3::new(x, 0, z), ground);
            }
        }
        // a 12 x 40 voxel nave, walls 16 high (8 m), flat roof, a door, windows down both sides
        for x in 0..12 {
            for z in 0..40 {
                for y in 1..=17 {
                    let wall = x == 0 || x == 11 || z == 0 || z == 39 || y == 17;
                    if wall {
                        w.set(IVec3::new(x, y, z), stone);
                    }
                }
            }
        }
        for y in 1..6 {
            for x in 5..7 {
                w.set(IVec3::new(x, y, 0), Vox::default());
            }
        }
        let wins = [10, 26];
        for &z0 in &wins {
            for y in 6..12 {
                for z in z0..z0 + 3 {
                    w.set(IVec3::new(0, y, z), Vox::default());
                    w.set(IVec3::new(11, y, z), Vox::default());
                }
            }
        }
        let ps = dress(&w, IVec3::new(0, 4, 20), Style::Cathedral, 3, 0.0);
        let bs: Vec<&Piece> = ps.iter().filter(|p| p.def == "Buttress").collect();
        assert!(bs.len() >= 4, "buttresses: {}", bs.len());
        for b in &bs {
            let z = b.pts[0].z / VOXEL;
            for &z0 in &wins {
                assert!(z < z0 as f32 - 1.0 || z > (z0 + 3) as f32 + 1.0, "a buttress at z {z} stands across the window at {z0}");
            }
            assert!(b.nrm.x.abs() > 0.9, "on a long side wall: {:?}", b.nrm);
        }
    }

    /// A church with a tall front wall gets a gothic portal on its main door and a rose window
    /// in the solid wall above the portal's gable.
    #[test]
    fn churches_get_a_rose_window_over_the_portal() {
        let ground = Vox { mat: mats_of(Family::Terrain)[0], den: 255 };
        let stone = Vox { mat: mats_of(Family::Building)[0], den: 255 };
        let mut w = World::default();
        for x in -12..40 {
            for z in -12..60 {
                w.set(IVec3::new(x, 0, z), ground);
            }
        }
        // a 14 x 36 voxel nave, walls 28 high (14 m), a 4-voxel (2 m) door 6 voxels high
        for x in 0..14 {
            for z in 0..36 {
                for y in 1..=29 {
                    if x == 0 || x == 13 || z == 0 || z == 35 || y == 29 {
                        w.set(IVec3::new(x, y, z), stone);
                    }
                }
            }
        }
        for y in 1..7 {
            for x in 5..9 {
                w.set(IVec3::new(x, y, 0), Vox::default());
            }
        }
        let ps = dress(&w, IVec3::new(0, 4, 20), Style::Cathedral, 3, 0.0);
        let names: Vec<&str> = ps.iter().map(|p| p.def).collect();
        assert!(names.contains(&"Gothic Portal"), "portal: {names:?}");
        let rose = ps.iter().find(|p| p.def == "Rose Window").expect("a rose window over the door");
        assert!(rose.pts[0].y > 1.0 + 7.0 * 0.5, "above the door head: {:?}", rose.pts[0]);
        assert!(rose.nrm.z < -0.9, "on the front wall: {:?}", rose.nrm);
    }

    /// Village houses get shop fronts: across a few houses some doors get a hanging sign and
    /// some a striped awning, hung on the outside face over or beside the door.
    #[test]
    fn village_doors_get_signs_and_awnings() {
        let ground = Vox { mat: mats_of(Family::Terrain)[0], den: 255 };
        let (mut signs, mut awnings) = (0, 0);
        for seed in 1..12u32 {
            let mut w2 = World::default();
            for x in -8..50 {
                for z in -8..50 {
                    w2.set(IVec3::new(x, 0, z), ground);
                }
            }
            let bp = crate::kits::village_house(seed);
            bp.paste(&mut w2, IVec3::new(5, 1, 5), 0, false);
            let start = (5..30).flat_map(|x| (1..20).flat_map(move |y| (5..30).map(move |z| IVec3::new(x, y, z)))).find(|p| building(&w2, *p)).unwrap();
            for p in dress(&w2, start, Style::Village, seed * 7, 0.0) {
                let solid_at = |q: Vec3| w2.solid(IVec3::new((q.x / VOXEL).floor() as i32, (q.y / VOXEL).floor() as i32, (q.z / VOXEL).floor() as i32));
                match p.def {
                    "Shop Sign" => {
                        signs += 1;
                        assert!(!solid_at(p.pts[0] + p.nrm * 0.3), "sign bracket points into the wall");
                    }
                    "Market Awning" => {
                        awnings += 1;
                        assert!(!solid_at(p.pts[0] + p.nrm * 0.8 - Vec3::Y * 0.3), "awning sticks into the wall");
                    }
                    _ => {}
                }
            }
        }
        assert!(signs > 0 && awnings > 0, "signs {signs}, awnings {awnings}");
    }

    /// Neglected rooms get webs in their corners: a crypt kit dressed as a crypt, a castle keep
    /// dressed badly ruined; a keep in good repair gets skirting instead.
    #[test]
    fn neglected_rooms_get_cobwebs() {
        let ground = Vox { mat: mats_of(Family::Terrain)[0], den: 255 };
        for (name, style, ruin, want) in [("Crypt Chamber", Style::Crypt, 0.5, true), ("Castle Keep", Style::Castle, 0.8, true), ("Castle Keep", Style::Castle, 0.1, false)] {
            let mut w = World::default();
            for x in -10..70 {
                for z in -10..70 {
                    w.set(IVec3::new(x, 0, z), ground);
                }
            }
            let bp = crate::kits::kit(name).expect(name);
            let ed = bp.paste(&mut w, IVec3::new(0, 1, 0), 0, false);
            let hit = ed.iter().map(|(p, _)| *p).find(|p| building(&w, *p)).expect("a building voxel");
            let ps = dress(&w, hit, style, 5, ruin);
            let webs = ps.iter().filter(|p| p.def == "Cobwebs").count();
            assert_eq!(webs > 0, want, "{name} {style:?} ruin {ruin}: {webs} cobweb runs");
            if !want {
                assert!(ps.iter().any(|p| p.def == "Stone Skirting"), "{name}: a keep in repair gets skirting");
            }
        }
    }

    /// Dressing is deterministic: the same building and seed give the same pieces every time
    /// (hash-set iteration order used to reshuffle openings and room types between runs).
    #[test]
    fn dressing_is_deterministic() {
        let ground = Vox { mat: mats_of(Family::Terrain)[0], den: 255 };
        for name in ["Castle Keep", "Ruined Chapel"] {
            let mut w = World::default();
            for x in -10..70 {
                for z in -10..70 {
                    w.set(IVec3::new(x, 0, z), ground);
                }
            }
            let bp = crate::kits::kit(name).expect(name);
            let ed = bp.paste(&mut w, IVec3::new(0, 1, 0), 0, false);
            let hit = ed.iter().map(|(p, _)| *p).find(|p| building(&w, *p)).expect("a building voxel");
            let key = |ps: &[Piece]| -> Vec<(String, Vec<(i32, i32, i32)>)> {
                ps.iter().map(|p| (p.def.to_string(), p.pts.iter().map(|q| ((q.x * 100.0) as i32, (q.y * 100.0) as i32, (q.z * 100.0) as i32)).collect())).collect()
            };
            let style = style_for_kit(name).expect("style");
            let a = key(&dress(&w, hit, style, 9, 0.2));
            for _ in 0..3 {
                assert_eq!(a, key(&dress(&w, hit, style, 9, 0.2)), "{name}: dressing changed between identical calls");
            }
        }
    }

    /// Placing a kit and dressing it from the first building voxel of its edit gives a real
    /// set of details for every kit with a style.
    #[test]
    fn placed_kits_dress_themselves() {
        let ground = Vox { mat: mats_of(Family::Terrain)[0], den: 255 };
        for name in ["Castle Keep", "Ruined Chapel", "Village Hut", "Gatehouse", "Ruined Watchtower", "Round Tower"] {
            let mut w = World::default();
            for x in -10..70 {
                for z in -10..70 {
                    w.set(IVec3::new(x, 0, z), ground);
                }
            }
            let bp = crate::kits::kit(name).expect(name);
            let ed = bp.paste(&mut w, IVec3::new(0, 1, 0), 0, false);
            let hit = ed.iter().map(|(p, _)| *p).find(|p| building(&w, *p)).expect("a building voxel");
            let ps = dress(&w, hit, style_for_kit(name).expect("style"), 5, 0.1);
            eprintln!("{name}: {} details", ps.len());
            assert!(ps.len() >= 4, "{name}: only {} details", ps.len());
        }
    }

    #[test]
    fn village_house_openings_are_found() {
        let ground = Vox { mat: mats_of(Family::Terrain)[0], den: 255 };
        let mut doors = 0;
        let mut windows = 0;
        for seed in 1..6u32 {
            let mut w2 = World::default();
            for x in -8..50 {
                for z in -8..50 {
                    w2.set(IVec3::new(x, 0, z), ground);
                }
            }
            let bp = crate::kits::village_house(seed);
            bp.paste(&mut w2, IVec3::new(5, 1, 5), 0, false);
            let start = (5..30).flat_map(|x| (1..20).flat_map(move |y| (5..30).map(move |z| IVec3::new(x, y, z)))).find(|p| building(&w2, *p)).unwrap();
            let (lo, hi, _) = structure(&w2, start, 200_000).unwrap();
            let ops = openings(&w2, lo, hi);
            doors += ops.iter().filter(|o| o.door).count();
            windows += ops.iter().filter(|o| !o.door).count();
        }
        eprintln!("doors {doors} windows {windows}");
        assert!(doors >= 4, "doors found: {doors}");
        assert!(windows >= 5, "windows found: {windows}");
    }
}

#[cfg(test)]
#[path = "dress_audit.rs"]
mod audit;
