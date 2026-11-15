//! Geometric audit of the architecture kit. Every piece is staged the way its thumbnail is
//! (`thumbs::stage`) and its full mesh (`arch::build`) is measured against the world the
//! click read (`Staged::trace`):
//!
//! - **buried**: area inside solid voxels: most of a triangle's samples, pushed 2 cm out
//!   along the face normal, are solid, and the face is not resting on the boundary it faces
//!   (flush on a wall within 1.5 cm; on a floor or under a ceiling within 5 cm)
//! - **facing**: area (not buried) whose normal meets solid within 10 cm; **contact** is the
//!   flush part of it (bases on the floor, back plates on the wall)
//! - **inverted**: area in closed parts whose signed volume is negative (normals inward)
//! - **floating**: area in parts that touch neither the staged world nor a supported part;
//!   **gap**: the nearest any vertex comes to solid
//! - **reach**: the farthest vertex from what the click placed (point, run or box)
//! - degenerate triangles and NaN values
//!
//! `audit_every_piece` is ignored; run it explicitly:
//! `cargo test --offline audit_every_piece -- --ignored --nocapture`. It writes `audit.csv`
//! and `audit.md` to `WP_AUDIT_DIR` (default `target/audit`) and prints the top 30 per
//! metric. `no_staged_piece_is_built_inside_its_wall` is the fast guard: one piece per mode
//! and every Trim piece.

use super::{pieces, stage};
use crate::arch::{self, Def, Mode, Piece};
use crate::voxel::{World as VWorld, VOXEL};
use bevy::prelude::*;
use std::collections::HashMap;

/// Barycentric samples per triangle; a triangle counts when `MOST` of them agree.
const SAMPLES: [[f32; 3]; 4] = [[1.0 / 3.0, 1.0 / 3.0, 1.0 / 3.0], [0.6, 0.2, 0.2], [0.2, 0.6, 0.2], [0.2, 0.2, 0.6]];
const MOST: usize = 3;
/// Buried area above this fraction fails the guard: a piece built inside its wall reads far
/// above it (the old trim runs 30-100%, the old shutters 76%), while the kit's deliberately
/// embedded pieces stay under it, except those in `EMBEDDED`.
pub const BURIED_MAX: f32 = 0.25;

/// Pieces that are meant to be mostly inside the staged solid (triaged by the full audit):
/// steps sunk to meet the slope, quoins keyed into the corner, a drain's pit, roots, a lift's
/// drum in its floor, a grave mound, roof bases on a solid tower top, arrow-loop surrounds
/// keyed 2 cm into the wall, a stump's roots, kerbs set into the ground.
pub const EMBEDDED: &[&str] = &["Stone Steps", "Grand Stair", "Quoins", "Drain Grate", "Giant Roots", "Lift Platform", "Grave Mound", "Conical Roof", "Spire", "Arrow Loop", "Tree Stump", "Kerb Stones"];

#[derive(Clone, Debug, Default)]
pub struct Audit {
    pub name: &'static str,
    pub row: &'static str,
    pub mode: String,
    pub tris: usize,
    /// mesh build time (ms, best of 3)
    pub build_ms: f32,
    pub area: f32,
    pub buried: f32,
    pub facing: f32,
    pub contact: f32,
    /// area lying on a voxel face and facing out of it (z-fights with the voxel surface)
    pub coplanar: f32,
    pub inverted: f32,
    pub floating: f32,
    pub gap: f32,
    pub reach: f32,
    pub size: Vec3,
    pub degenerate: usize,
    pub nan: usize,
    /// Trim pieces: buried with the run reversed (the old runs, out normal into the wall)
    pub old_trim: Option<f32>,
    /// for triage: the click points, the mesh box, the box round the buried triangles and
    /// the box round the floating parts
    pub pts: Vec<Vec3>,
    pub bounds: (Vec3, Vec3),
    pub bur_box: (Vec3, Vec3),
    pub flo_box: (Vec3, Vec3),
}

fn grow(b: &mut (Vec3, Vec3), lo: Vec3, hi: Vec3) {
    *b = (b.0.min(lo), b.1.max(hi));
}

const EMPTY: (Vec3, Vec3) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));

fn solid(w: &VWorld, p: Vec3) -> bool {
    p.is_finite() && w.solid((p / VOXEL).floor().as_ivec3())
}

/// The sample rests on the boundary it faces, or sits within 5 cm of a floor top or a
/// ceiling underside (bases and plates are sunk a little): expected contact.
fn contact(w: &VWorld, p: Vec3, n: Vec3) -> bool {
    let band = if n.y.abs() > 0.7 { 0.05 } else { 0.015 };
    !solid(w, p - n * band) || !solid(w, p + Vec3::Y * 0.05) || !solid(w, p - Vec3::Y * 0.05)
}

/// (buried, faces solid within 10 cm, flush contact) for one sample.
fn classify(w: &VWorld, p: Vec3, n: Vec3) -> (bool, bool, bool) {
    if solid(w, p + n * 0.02) {
        let c = contact(w, p, n);
        (!c, c, c)
    } else {
        (false, solid(w, p + n * 0.05) || solid(w, p + n * 0.1), false)
    }
}

fn seg_dist(p: Vec3, a: Vec3, b: Vec3) -> f32 {
    let ab = b - a;
    let l = ab.length_squared();
    let t = if l > 1e-12 { ((p - a).dot(ab) / l).clamp(0.0, 1.0) } else { 0.0 };
    p.distance(a + ab * t)
}

/// Distance from `p` to what the click placed: the room or opening box, else the polyline
/// through the points.
fn anchor_dist(pc: &Piece, mode: Mode, p: Vec3) -> f32 {
    let pts = &pc.pts;
    match pts.len() {
        0 => 0.0,
        1 => p.distance(pts[0]),
        n => {
            if matches!(mode, Mode::Room | Mode::FloorRoom | Mode::Opening) {
                let (lo, hi) = (pts[0].min(pts[1]), pts[0].max(pts[1]));
                return p.distance(p.clamp(lo, hi));
            }
            let mut d = (0..n - 1).map(|i| seg_dist(p, pts[i], pts[i + 1])).fold(f32::MAX, f32::min);
            if pc.closed {
                d = d.min(seg_dist(p, pts[n - 1], pts[0]));
            }
            d
        }
    }
}

fn dirs() -> Vec<Vec3> {
    let mut v = Vec::new();
    for x in -1..=1 {
        for y in -1..=1 {
            for z in -1..=1 {
                if (x, y, z) != (0, 0, 0) {
                    v.push(Vec3::new(x as f32, y as f32, z as f32).normalize());
                }
            }
        }
    }
    v
}

/// How near (m) solid comes to `v`, searched out to `best`.
fn dist_to_solid(w: &VWorld, v: Vec3, dirs: &[Vec3], best: f32) -> f32 {
    if solid(w, v) {
        return 0.0;
    }
    for r in [0.01f32, 0.02, 0.04, 0.08, 0.15, 0.3, 0.6, 1.2, 2.5, 5.0] {
        if r >= best {
            return best;
        }
        if dirs.iter().any(|d| solid(w, v + *d * r)) {
            return r;
        }
    }
    best
}

fn find(par: &mut [u32], mut i: u32) -> u32 {
    while par[i as usize] != i {
        let g = par[par[i as usize] as usize];
        par[i as usize] = g;
        i = g;
    }
    i
}

fn join(par: &mut [u32], a: u32, b: u32) {
    let (ra, rb) = (find(par, a), find(par, b));
    if ra != rb {
        par[ra as usize] = rb;
    }
}

/// Measures a placed piece against the world its click read.
pub fn measure(w: &VWorld, p: &Piece, mode: Mode) -> Audit {
    let d = p.def();
    // mesh build time, best of 3: what placing it, or moving its preview, costs a frame
    let mut build_ms = f32::MAX;
    let mut mb = arch::build(p);
    for _ in 0..3 {
        let t0 = std::time::Instant::now();
        mb = arch::build(p);
        build_ms = build_ms.min(t0.elapsed().as_secs_f32() * 1000.0);
    }
    let md = &mb.md;
    let mut a = Audit { name: d.name, row: d.row, mode: format!("{mode:?}"), gap: 9.9, pts: p.pts.clone(), bur_box: EMPTY, flo_box: EMPTY, build_ms, ..Default::default() };
    a.nan = md.pos.iter().chain(md.nrm.iter()).filter(|q| q.iter().any(|c| !c.is_finite())).count();
    let pos: Vec<Vec3> = md.pos.iter().map(|q| Vec3::from(*q)).collect();
    let nv = pos.len();
    // parts: vertices welded by position (1 mm), joined by their triangles
    let mut par: Vec<u32> = (0..nv as u32).collect();
    let mut weld: HashMap<[i64; 3], u32> = HashMap::new();
    for (i, q) in pos.iter().enumerate() {
        if q.is_finite() {
            let k = [(q.x * 1000.0).round() as i64, (q.y * 1000.0).round() as i64, (q.z * 1000.0).round() as i64];
            let j = *weld.entry(k).or_insert(i as u32);
            join(&mut par, i as u32, j);
        }
    }
    let tris: Vec<[usize; 3]> = md.idx.chunks_exact(3).map(|t| [t[0] as usize, t[1] as usize, t[2] as usize]).collect();
    a.tris = tris.len();
    a.degenerate = md.idx.len() % 3;
    for t in &tris {
        if t.iter().all(|&i| i < nv) {
            join(&mut par, t[0] as u32, t[1] as u32);
            join(&mut par, t[1] as u32, t[2] as u32);
        }
    }
    let mut part_of = vec![0usize; nv];
    let mut ids: HashMap<u32, usize> = HashMap::new();
    for i in 0..nv {
        let r = find(&mut par, i as u32);
        let n = ids.len();
        part_of[i] = *ids.entry(r).or_insert(n);
    }
    let np = ids.len();
    let (mut plo, mut phi) = (vec![Vec3::splat(f32::MAX); np], vec![Vec3::splat(f32::MIN); np]);
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for (i, q) in pos.iter().enumerate() {
        if q.is_finite() {
            let k = part_of[i];
            plo[k] = plo[k].min(*q);
            phi[k] = phi[k].max(*q);
            lo = lo.min(*q);
            hi = hi.max(*q);
        }
    }
    a.size = (hi - lo).max(Vec3::ZERO);
    a.bounds = (lo, hi);
    let (mut parea, mut pvol) = (vec![0f32; np], vec![0f32; np]);
    let (mut buried, mut facing, mut contact, mut coplanar) = (0f32, 0f32, 0f32, 0f32);
    for t in &tris {
        if t.iter().any(|&i| i >= nv) {
            a.degenerate += 1;
            continue;
        }
        let (va, vb, vc) = (pos[t[0]], pos[t[1]], pos[t[2]]);
        let cr = (vb - va).cross(vc - va);
        let ar = cr.length() * 0.5;
        if !(ar > 1e-9) {
            a.degenerate += 1;
            continue;
        }
        let n = cr / (2.0 * ar);
        let k = part_of[t[0]];
        let c = (plo[k] + phi[k]) * 0.5;
        parea[k] += ar;
        pvol[k] += (va - c).dot((vb - c).cross(vc - c)) / 6.0;
        a.area += ar;
        let mut cnt = [0usize; 4];
        for s in SAMPLES {
            let q = va * s[0] + vb * s[1] + vc * s[2];
            let (b, f, ct) = classify(w, q, n);
            cnt[0] += b as usize;
            cnt[1] += f as usize;
            cnt[2] += ct as usize;
            // on a voxel face, facing out of it: z-fights with the voxel surface
            cnt[3] += (!solid(w, q + n * 0.004) && solid(w, q - n * 0.004)) as usize;
        }
        if cnt[3] >= MOST {
            coplanar += ar;
        }
        if cnt[0] >= MOST {
            buried += ar;
            grow(&mut a.bur_box, va.min(vb).min(vc), va.max(vb).max(vc));
        }
        if cnt[1] >= MOST {
            facing += ar;
        }
        if cnt[2] >= MOST {
            contact += ar;
        }
    }
    // support: parts with a vertex within 3 cm of solid, then parts overlapping a supported one
    let axes = [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y, Vec3::Z, Vec3::NEG_Z];
    let mut sup = vec![false; np];
    for (i, q) in pos.iter().enumerate() {
        let k = part_of[i];
        if !sup[k] && q.is_finite() && (solid(w, *q) || axes.iter().any(|x| solid(w, *q + *x * 0.03))) {
            sup[k] = true;
        }
    }
    let mut queue: Vec<usize> = (0..np).filter(|&k| sup[k]).collect();
    while let Some(s) = queue.pop() {
        let (l, h) = (plo[s] - Vec3::splat(0.02), phi[s] + Vec3::splat(0.02));
        for k in 0..np {
            if !sup[k] && plo[k].cmple(h).all() && phi[k].cmpge(l).all() {
                sup[k] = true;
                queue.push(k);
            }
        }
    }
    let dv = dirs();
    let mut inverted = 0f32;
    let mut floating = 0f32;
    for k in 0..np {
        let e = (phi[k] - plo[k]).max(Vec3::ZERO);
        if e.x * e.y * e.z > 1e-6 && pvol[k] < -0.45 * e.x * e.y * e.z {
            inverted += parea[k];
        }
        if !sup[k] {
            floating += parea[k];
            grow(&mut a.flo_box, plo[k], phi[k]);
        }
    }
    for q in pos.iter().filter(|q| q.is_finite()) {
        if a.gap <= 0.01 {
            break;
        }
        a.gap = dist_to_solid(w, *q, &dv, a.gap);
    }
    a.reach = pos.iter().filter(|q| q.is_finite()).map(|q| anchor_dist(p, mode, *q)).fold(0.0, f32::max);
    let tot = a.area.max(1e-9);
    (a.buried, a.facing, a.contact, a.inverted, a.floating) = (buried / tot, facing / tot, contact / tot, inverted / tot, floating / tot);
    a.coplanar = coplanar / tot;
    a
}

/// DRESS styles and SCATTER sets place other pieces; they are audited through those.
fn skip(d: &Def) -> bool {
    matches!(d.mode, Mode::Structure | Mode::Scatter) || d.row == "DRESS" || d.row == "SCATTER"
}

/// Stages and measures one def; a Trim piece is also measured with its run reversed (the old
/// runs, which built the profile inside the wall).
pub fn audit_def(d: &'static Def, i: u32) -> Result<Audit, String> {
    let s = stage(d, i)?;
    let mut a = measure(&s.trace, &s.piece, d.mode);
    if matches!(d.mode, Mode::Trim(_)) {
        let mut q = s.piece.clone();
        q.pts.reverse();
        a.old_trim = Some(measure(&s.trace, &q, d.mode).buried);
    }
    Ok(a)
}

type Metric = (&'static str, fn(&Audit) -> f32, f32);

/// (name, value, flag above)
fn metrics() -> [Metric; 7] {
    [
        ("coplanar", |a| a.coplanar, 0.02),
        ("buried", |a| a.buried, 0.05),
        ("facing", |a| a.facing, 0.25),
        ("inverted", |a| a.inverted, 0.02),
        ("floating", |a| a.floating, 0.01),
        ("gap", |a| a.gap, 0.05),
        ("reach", |a| a.reach, 8.0),
    ]
}

fn row_csv(a: &Audit) -> String {
    format!(
        "\"{}\",{},{},{},{:.3},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.3},{:.2},{:.2},{:.2},{:.2},{},{},{},{:.2}\n",
        a.name,
        a.row,
        a.mode,
        a.tris,
        a.area,
        a.buried,
        a.facing,
        a.contact,
        a.coplanar,
        a.inverted,
        a.floating,
        a.gap,
        a.reach,
        a.size.x,
        a.size.y,
        a.size.z,
        a.degenerate,
        a.nan,
        a.old_trim.map(|v| format!("{v:.4}")).unwrap_or_default(),
        a.build_ms
    )
}

#[test]
#[ignore]
fn audit_every_piece() {
    let dir = std::env::var("WP_AUDIT_DIR").unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/target/audit").to_string());
    std::fs::create_dir_all(&dir).unwrap();
    let mut rows = Vec::new();
    let mut fails = Vec::new();
    for (i, d) in pieces().into_iter().enumerate() {
        if skip(d) {
            continue;
        }
        match audit_def(d, i as u32) {
            Ok(a) => rows.push(a),
            Err(e) => fails.push(format!("{}: {e}", d.name)),
        }
    }
    rows.sort_by(|a, b| b.buried.total_cmp(&a.buried).then(b.facing.total_cmp(&a.facing)));
    let mut csv = String::from("name,row,mode,tris,area_m2,buried,facing,contact,coplanar,inverted,floating,gap_m,reach_m,size_x,size_y,size_z,degenerate,nan,old_trim_buried,build_ms\n");
    for a in &rows {
        csv += &row_csv(a);
    }
    std::fs::write(format!("{dir}/audit.csv"), csv).unwrap();
    let mut md = format!("# Architecture audit: {} pieces ({} failed to stage)\n\n", rows.len(), fails.len());
    for f in &fails {
        md += &format!("- stage failed: {f}\n");
    }
    for (name, f, flag) in metrics() {
        let mut v: Vec<&Audit> = rows.iter().collect();
        v.sort_by(|a, b| f(b).total_cmp(&f(a)));
        let over = v.iter().filter(|a| f(a) > flag).count();
        md += &format!("\n## {name}: {over} over {flag}\n\n| # | piece | row | mode | {name} | buried | facing | floating | gap | reach |\n|---|---|---|---|---|---|---|---|---|---|\n");
        println!("== {name}: {over} over {flag}");
        for (j, a) in v.iter().take(30).enumerate() {
            md += &format!("| {} | {} | {} | {} | {:.3} | {:.3} | {:.3} | {:.3} | {:.2} | {:.1} |\n", j + 1, a.name, a.row, a.mode, f(a), a.buried, a.facing, a.floating, a.gap, a.reach);
            println!("{:>2} {:<26} {:<13} {:<18} {:.3}", j + 1, a.name, a.row, a.mode, f(a));
        }
    }
    let odd: Vec<&Audit> = rows.iter().filter(|a| a.degenerate > 0 || a.nan > 0).collect();
    md += &format!("\n## degenerate or NaN: {}\n\n", odd.len());
    println!("== degenerate or NaN: {}", odd.len());
    for a in odd {
        md += &format!("- {}: {} degenerate, {} NaN\n", a.name, a.degenerate, a.nan);
        println!("{}: {} degenerate, {} NaN", a.name, a.degenerate, a.nan);
    }
    md += "\n## Trim pieces with the old (reversed) runs\n\n| piece | buried now | buried old |\n|---|---|---|\n";
    for a in rows.iter().filter(|a| a.old_trim.is_some()) {
        md += &format!("| {} | {:.3} | {:.3} |\n", a.name, a.buried, a.old_trim.unwrap_or(0.0));
        println!("trim {:<26} now {:.3} old {:.3}", a.name, a.buried, a.old_trim.unwrap_or(0.0));
    }
    std::fs::write(format!("{dir}/audit.md"), md).unwrap();
    // WP_AUDIT_WHY=all or a comma list of names: where the buried and floating geometry is
    let why = std::env::var("WP_AUDIT_WHY").unwrap_or_default();
    let f = |v: Vec3| format!("({:.2},{:.2},{:.2})", v.x, v.y, v.z);
    let bx = |b: (Vec3, Vec3)| if b.0.x <= b.1.x { format!("{}..{}", f(b.0), f(b.1)) } else { "-".into() };
    for a in rows.iter().filter(|a| why == "all" || why.split(',').any(|n| n == a.name)) {
        let pts: Vec<String> = a.pts.iter().take(4).map(|p| f(*p)).collect();
        println!("why {} [{}] pts {} | mesh {} | buried {:.2} {} | floating {:.2} {}", a.name, a.mode, pts.join(" "), bx(a.bounds), a.buried, bx(a.bur_box), a.floating, bx(a.flo_box));
    }
    println!("audited {} pieces, {} failed to stage: {fails:?}; tables in {dir}", rows.len(), fails.len());
}

#[test]
fn no_staged_piece_is_built_inside_its_wall() {
    let mut modes: Vec<String> = Vec::new();
    let (mut bad, mut old_caught, mut trims) = (Vec::new(), Vec::new(), 0);
    for (i, d) in pieces().into_iter().enumerate() {
        let trim = matches!(d.mode, Mode::Trim(_));
        let key = format!("{:?}{}", d.mode, d.auto_h);
        if skip(d) || EMBEDDED.contains(&d.name) || (!trim && modes.contains(&key)) {
            continue;
        }
        modes.push(key);
        let a = audit_def(d, i as u32).unwrap_or_else(|e| panic!("{}: {e}", d.name));
        if a.buried > BURIED_MAX {
            bad.push(format!("{} ({}): {:.0}% buried", d.name, a.mode, a.buried * 100.0));
        }
        if let Some(old) = a.old_trim {
            trims += 1;
            if old > BURIED_MAX {
                old_caught.push(d.name);
            }
        }
    }
    assert!(modes.len() > 20 && trims > 10, "{} pieces, {trims} trims", modes.len());
    assert!(bad.is_empty(), "pieces built inside solid: {bad:?}");
    // the check must catch the old runs (out normal into the wall) on the profile trims
    assert!(old_caught.len() * 10 >= trims * 8, "the old inside-the-wall runs read as buried on only {old_caught:?} of {trims} trims");
}

/// Moller-Trumbore: the segment o..o+d crosses the triangle abc.
fn seg_hits_tri(o: Vec3, d: Vec3, a: Vec3, b: Vec3, c: Vec3) -> bool {
    let (e1, e2) = (b - a, c - a);
    let p = d.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-9 {
        return false;
    }
    let s = o - a;
    let u = s.dot(p) / det;
    let q = s.cross(e1);
    let v = d.dot(q) / det;
    let t = e2.dot(q) / det;
    (0.0..=1.0).contains(&u) && v >= 0.0 && u + v <= 1.0 && t > 0.0 && t < 1.0
}

/// Walkable pieces keep their walking lane clear: walker segments run the length of every
/// middle 80% of every floor 0.35, 1.0 and 1.7 m above it (centre and +-40% of the half width)
/// and may not cross the piece's own triangles. Deck and Line pieces are also tried sloping up and down, and
/// decks over a hill and along the ground: a springing raised by the ground once stood stone
/// fins across Stone Bridges (the user's "blocker wall").
#[test]
fn walkways_stay_clear() {
    let (mut bad, mut checked) = (Vec::new(), 0);
    for (i, d) in pieces().into_iter().enumerate() {
        if skip(d) {
            continue;
        }
        // Floor-mode platforms carry their furniture on the floor (a lift's lever, a dais's
        // throne, a rotunda's altar): only runs are walked
        if d.mode == Mode::Floor {
            continue;
        }
        // a balcony's floor reaches under its own balustrade
        if d.name == "Balcony" {
            continue;
        }
        let Ok(s) = stage(d, i as u32) else { continue };
        if arch::floors_of(&s.piece).is_empty() {
            continue;
        }
        let mut cases = vec![("staged", s.piece.clone())];
        if matches!(d.mode, Mode::Deck | Mode::Line) && s.piece.pts.len() >= 2 {
            let a = s.piece.pts[0];
            let run = Vec3::new(0.0, 0.0, 14.0);
            for (tag, rise) in [("up", 4.5f32), ("down", -4.5)] {
                let mut p = s.piece.clone();
                p.pts = vec![a, a + run + Vec3::Y * rise];
                cases.push((tag, p));
            }
            if d.mode == Mode::Deck {
                // a 45 deg deck (ground to a high wall top)
                let mut p = s.piece.clone();
                p.pts = vec![a, a + run + Vec3::Y * 14.0];
                cases.push(("steep", p));
                // ground samples as the placement takes them: a hill crest under the middle,
                // or ground hugging the deck
                for tag in ["hill", "ground"] {
                    let mut p = s.piece.clone();
                    let b = a + run + Vec3::Y * 2.0;
                    p.pts = vec![a, b];
                    for k in 0..=7 {
                        let t = k as f32 / 7.0;
                        let q = a.lerp(b, t);
                        let dy = if tag == "hill" { 2.0 * (std::f32::consts::PI * t).sin() - 0.3 } else { -0.2 };
                        p.pts.push(Vec3::new(q.x, q.y + dy, q.z));
                    }
                    cases.push((tag, p));
                }
            }
        }
        for (tag, p) in cases {
            let mb = arch::build(&p);
            let pos: Vec<Vec3> = mb.md.pos.iter().map(|q| Vec3::from(*q)).collect();
            let tris: Vec<[usize; 3]> = mb.md.idx.chunks_exact(3).map(|t| [t[0] as usize, t[1] as usize, t[2] as usize]).collect();
            'floors: for f in arch::floors_of(&p) {
                checked += 1;
                let rot = Quat::from_rotation_y(f.yaw);
                let at = |x: f32, z: f32, h: f32| {
                    let t = (z / f.half.y.max(1e-3) + 1.0) * 0.5;
                    Vec3::new(f.c.x, f.ya + (f.yb - f.ya) * t + h, f.c.y) + rot * Vec3::new(x, 0.0, z)
                };
                // walk the floor's long way (a gallery runs along its wall, across its local z)
                let along_z = f.half.y >= f.half.x;
                for h in [0.35f32, 1.0, 1.7] {
                    for k in [-0.4f32, 0.0, 0.4] {
                        let x = k * if along_z { f.half.x } else { f.half.y };
                        let (o, e) = if along_z {
                            (at(x, -0.8 * f.half.y, h), at(x, 0.8 * f.half.y, h))
                        } else {
                            (at(-0.8 * f.half.x, x, h), at(0.8 * f.half.x, x, h))
                        };
                        let n = tris.iter().filter(|t| seg_hits_tri(o, e - o, pos[t[0]], pos[t[1]], pos[t[2]])).count();
                        if n > 0 {
                            bad.push(format!("{} [{tag}] h={h} x={x:.2}: {n} tris", d.name));
                            break 'floors;
                        }
                    }
                }
            }
        }
    }
    println!("walkways: {checked} floors checked, {} blocked", bad.len());
    assert!(bad.is_empty(), "walking lanes blocked:
{}", bad.join("
"));
}

