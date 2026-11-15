//! In-context audit of the dresser. Every kit with a style (`style_for_kit`) and the village
//! houses (`kits::village_house`) is pasted on flat ground the way the dress tests do, dressed
//! in each style that applies (its own, plus Royal on the churches and towers) at ruin 0.0 and
//! 0.8 with two seeds, and every piece is built (`arch::build`) and measured in the real world:
//!
//! - **clip**: area fraction inside building voxels (`thumbs::audit::measure`'s buried
//!   sampling, so bases resting on floors, backs flush on walls and trims on faces are contact,
//!   not clipping); the deliberately embedded pieces (`EMBEDDED`) are skipped
//! - **overlap**: two pieces' boxes (the mesh's box in the piece's own frame) interpenetrating
//!   by more than `OVERLAP_MIN` with more than 10 cm of shared height; flat pieces (rugs,
//!   runners) and expected pairs (seats at tables, things resting on top) are left out
//! - **doorway**: a piece's collision boxes (`arch::colliders`) inside a door's clearance: the
//!   passage (`openings`, doors only) plus `DOOR_APRON` in front of and behind it, to 2.2 m
//! - **unsupported**: a Hang piece with no solid within 0.3 m above its anchor, a Floor piece
//!   with no floor (voxel or piece top) under a third of its footprint, a Wall piece with no
//!   wall behind a third of its back
//!
//! `dress_audit` is ignored; run it explicitly:
//! `cargo test --offline dress_audit -- --ignored --nocapture`. It writes `dress_audit.csv`
//! and `dress_audit.md` to `WP_AUDIT_DIR` (default `target/audit`) sorted by severity, and
//! prints the top 30 and the worst offenders by piece. A dressed hamlet (`dress_area` over
//! several kits, Castle style, as the demo does) is audited too.
//! `dressed_kits_keep_doors_clear` is the fast guard: the overlap and doorway checks on the
//! worst kits of the first audit.

use super::*;
use crate::arch::{Mode, Obb};
use crate::voxel::{mats_of, Vox};
use bevy::math::Quat;
use std::fmt::Write as _;

/// Pieces the dresser sinks into the ground on purpose, besides `EMBEDDED`: a dead tree's
/// trunk stands 0.3 m down and its roots dive 0.35 m further (pieces6 `dead_tree`).
const SUNK: &[&str] = &["Dead Tree"];

/// Buried area fraction that counts as clipping.
const CLIP_MIN: f32 = 0.03;
/// Interpenetration (m) of two pieces' boxes that counts as an overlap (touching is fine).
const OVERLAP_MIN: f32 = 0.1;
/// Penetration (m) of a collision box into a door's clearance.
const DOOR_MIN: f32 = 0.05;
/// Clearance in front of and behind a door's passage (m).
const DOOR_APRON: f32 = 0.6;
/// Unsupported fraction of a footprint or back that counts.
const UNSUP_MIN: f32 = 0.34;
/// A Hang piece's anchor more than this below the nearest solid above it hangs from nothing.
const HANG_GAP: f32 = 0.3;

#[derive(Clone, Debug)]
struct Row {
    case: String,
    piece: &'static str,
    metric: &'static str,
    value: f32,
    sev: f32,
    pos: Vec3,
    with: String,
}

struct Site {
    w: World,
    /// the building voxels alone (clip is measured against these, not the ground)
    wb: World,
    hits: Vec<IVec3>,
}

fn blueprint(name: &str) -> crate::blueprint::Blueprint {
    match name.strip_prefix("Village House ") {
        Some(s) => crate::kits::village_house(s.parse().expect("seed")),
        None => crate::kits::kit(name).expect(name),
    }
}

/// Kits pasted on flat ground at voxel offsets; one building voxel of each (where a placed
/// kit dresses from).
fn site(kits: &[(&str, IVec3)]) -> Site {
    let ground = Vox { mat: mats_of(Family::Terrain)[0], den: 255 };
    let bps: Vec<_> = kits.iter().map(|(n, at)| (blueprint(n), *at)).collect();
    let lo = bps.iter().map(|(_, at)| *at).fold(IVec3::splat(i32::MAX), IVec3::min) - IVec3::splat(30);
    let hi = bps.iter().map(|(b, at)| *at + b.dims).fold(IVec3::splat(i32::MIN), IVec3::max) + IVec3::splat(30);
    let mut w = World::default();
    for x in lo.x..hi.x {
        for z in lo.z..hi.z {
            w.set(IVec3::new(x, 0, z), ground);
        }
    }
    let (mut cells, mut hits) = (Vec::new(), Vec::new());
    for (bp, at) in &bps {
        let ed = bp.paste(&mut w, *at + IVec3::Y, 0, false);
        let ps: Vec<IVec3> = ed.iter().map(|(p, _)| *p).collect();
        if let Some(h) = ps.iter().copied().find(|p| building(&w, *p)) {
            hits.push(h);
        }
        cells.extend(ps);
    }
    let mut wb = World::default();
    for p in cells {
        if building(&w, p) {
            wb.set(p, w.get(p));
        }
    }
    Site { w, wb, hits }
}

/// The door openings of the structure at `hit`.
fn doors(w: &World, hit: IVec3) -> Vec<Opening> {
    let Some((lo, hi, _)) = structure(w, hit, 200_000) else { return Vec::new() };
    openings(w, lo, hi).into_iter().filter(|o| o.door).collect()
}

/// A door's clearance as a box: the passage plus the apron each side, to 2.2 m.
fn door_box(o: &Opening) -> Obb {
    let m = (o.lo + o.hi) * 0.5 - o.n * (o.t * 0.5);
    Obb { c: Vec2::new(m.x, m.z), half: Vec2::new(o.wid * 0.5 - 0.05, o.t * 0.5 + DOOR_APRON), yaw: o.n.x.atan2(o.n.z), y0: o.lo.y + 0.05, y1: o.lo.y + o.hgt.min(2.2) }
}

struct Shape {
    lo: Vec3,
    hi: Vec3,
    o: Vec3,
    rot: Quat,
    l0: Vec3,
    l1: Vec3,
    /// the mesh's box in the piece's own frame
    obb: Obb,
    cols: Vec<Obb>,
}

fn shape(p: &Piece) -> Option<Shape> {
    let mb = crate::arch::build(p);
    let pos: Vec<Vec3> = mb.md.pos.iter().map(|q| Vec3::from(*q)).filter(|q| q.is_finite()).collect();
    if pos.is_empty() {
        return None;
    }
    let (lo, hi) = pos.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(a, b), q| (a.min(*q), b.max(*q)));
    let wall = p.def().mode == Mode::Wall && p.nrm.length_squared() > 0.25;
    let yaw = if wall { p.nrm.x.atan2(p.nrm.z) } else { p.yaw };
    let rot = Quat::from_rotation_y(yaw);
    let o = p.pts.first().copied().unwrap_or((lo + hi) * 0.5);
    let inv = rot.inverse();
    let (l0, l1) = pos.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(a, b), q| {
        let l = inv * (*q - o);
        (a.min(l), b.max(l))
    });
    let lc = (l0 + l1) * 0.5;
    let wc = o + rot * Vec3::new(lc.x, 0.0, lc.z);
    let obb = Obb { c: Vec2::new(wc.x, wc.z), half: Vec2::new((l1.x - l0.x) * 0.5, (l1.z - l0.z) * 0.5), yaw, y0: lo.y, y1: hi.y };
    let cols = crate::arch::colliders(p, lo, hi);
    // a tree stands on its trunk (its one collider), not under its whole crown
    let obb = match cols.as_slice() {
        [c] if c.half.x * c.half.y < 0.25 * obb.half.x * obb.half.y => *c,
        _ => obb,
    };
    Some(Shape { lo, hi, o, rot, l0, l1, obb, cols })
}

fn axes(o: &Obb) -> (Vec2, Vec2) {
    let r = Quat::from_rotation_y(o.yaw);
    let (x, z) = (r * Vec3::X, r * Vec3::Z);
    (Vec2::new(x.x, x.z), Vec2::new(z.x, z.z))
}

/// How far two boxes interpenetrate in plan (the least overlap over the separating axes;
/// negative when apart).
fn depth(a: &Obb, b: &Obb) -> f32 {
    let (ax, az) = axes(a);
    let (bx, bz) = axes(b);
    let d = b.c - a.c;
    [ax, az, bx, bz]
        .iter()
        .map(|&k| {
            let ra = a.half.x * ax.dot(k).abs() + a.half.y * az.dot(k).abs();
            let rb = b.half.x * bx.dot(k).abs() + b.half.y * bz.dot(k).abs();
            ra + rb - d.dot(k).abs()
        })
        .fold(f32::MAX, f32::min)
}

fn y_overlap(a: &Obb, b: &Obb) -> f32 {
    a.y1.min(b.y1) - a.y0.max(b.y0)
}

fn inside(o: &Obb, q: Vec3) -> bool {
    let (x, z) = axes(o);
    let d = Vec2::new(q.x, q.z) - o.c;
    d.dot(x).abs() <= o.half.x + 0.02 && d.dot(z).abs() <= o.half.y + 0.02
}

/// Pieces that take part in the overlap check: floor, wall and hung pieces with some height.
fn furniture(p: &Piece, s: &Shape) -> bool {
    matches!(p.def().mode, Mode::Floor | Mode::Wall | Mode::Hang) && s.hi.y - s.lo.y >= 0.15 && !["Ivy", "Cobweb", "Moss", "Vine", "Creeper", "Weeds"].iter().any(|n| p.def.contains(n))
}

/// Pairs that are meant to meet: seats drawn up to tables and desks.
fn expected(a: &str, b: &str) -> bool {
    let seat = |n: &str| ["Chair", "Stool", "Bench", "Throne"].iter().any(|s| n.contains(s));
    let table = |n: &str| ["Table", "Desk"].iter().any(|s| n.contains(s));
    (seat(a) && table(b)) || (seat(b) && table(a))
}

fn sol(w: &World, q: Vec3) -> bool {
    q.is_finite() && w.solid((q / VOXEL).floor().as_ivec3())
}

/// Unsupported fraction (Floor, Wall) or the gap above the anchor (Hang).
fn unsupported(w: &World, p: &Piece, s: &Shape, all: &[(usize, Shape)], me: usize) -> Option<f32> {
    let fr = [0.2f32, 0.5, 0.8];
    match p.def().mode {
        Mode::Hang => {
            let a = *p.pts.first()?;
            let gap = (0..30).map(|k| k as f32 * 0.1 - 0.1).find(|dy| sol(w, a + Vec3::Y * *dy)).unwrap_or(3.0);
            Some(gap.max(0.0))
        }
        Mode::Floor => {
            let mut miss = 0;
            for fx in fr {
                for fz in fr {
                    let l = Vec3::new(s.l0.x + (s.l1.x - s.l0.x) * fx, 0.0, s.l0.z + (s.l1.z - s.l0.z) * fz);
                    let q = Vec3::new(0.0, s.lo.y, 0.0) + {
                        let g = s.o + s.rot * l;
                        Vec3::new(g.x, 0.0, g.z)
                    };
                    let voxel = [-0.3f32, -0.2, -0.1, 0.0, 0.1].iter().any(|dy| sol(w, q + Vec3::Y * *dy));
                    let on_piece = all.iter().any(|(j, o)| *j != me && (o.hi.y - q.y).abs() < 0.15 && inside(&o.obb, q));
                    miss += (!voxel && !on_piece) as usize;
                }
            }
            Some(miss as f32 / 9.0)
        }
        Mode::Wall => {
            let n = p.nrm.normalize_or_zero();
            if n == Vec3::ZERO {
                return None;
            }
            // a corner piece (gargoyles) faces out on the diagonal: only its middle meets the wall
            let corner = n.x.abs() > 0.3 && n.z.abs() > 0.3;
            let cols: &[f32] = if corner { &[0.5] } else { &fr };
            let mut miss = 0;
            for &fx in cols {
                for fy in [0.25f32, 0.75] {
                    let g = s.o + s.rot * Vec3::new(s.l0.x + (s.l1.x - s.l0.x) * fx, 0.0, 0.0);
                    let q = Vec3::new(g.x, s.lo.y + (s.hi.y - s.lo.y) * fy, g.z);
                    miss += !(sol(w, q - n * 0.08) || sol(w, q - n * 0.25)) as usize;
                }
            }
            Some(miss as f32 / (cols.len() * 2) as f32)
        }
        _ => None,
    }
}

/// Every check on one dressed set.
fn audit(site: &Site, doors: &[Opening], pieces: &[Piece], case: &str, full: bool) -> Vec<Row> {
    let mut rows = Vec::new();
    let shapes: Vec<(usize, Shape)> = pieces.iter().enumerate().filter_map(|(i, p)| shape(p).map(|s| (i, s))).collect();
    let row = |p: &Piece, metric: &'static str, value: f32, sev: f32, pos: Vec3, with: String| Row { case: case.to_string(), piece: p.def, metric, value, sev, pos, with };
    let furn: Vec<&(usize, Shape)> = shapes.iter().filter(|(i, s)| furniture(&pieces[*i], s)).collect();
    // overlap: reported once, on the smaller piece of the pair
    for (ai, (i, a)) in furn.iter().enumerate() {
        for (j, b) in furn.iter().skip(ai + 1) {
            let (pa, pb) = (&pieces[*i], &pieces[*j]);
            if expected(pa.def, pb.def) || y_overlap(&a.obb, &b.obb) <= 0.1 {
                continue;
            }
            let d = depth(&a.obb, &b.obb);
            if d > OVERLAP_MIN {
                let area = |s: &Shape| s.obb.half.x * s.obb.half.y;
                let (sm, big, sp) = if area(a) <= area(b) { (pa, pb, a) } else { (pb, pa, b) };
                let at = Vec3::new(sp.obb.c.x, sp.lo.y, sp.obb.c.y);
                rows.push(row(sm, "overlap", d, (d / 0.6).min(1.0), at, big.def.to_string()));
            }
        }
    }
    for (i, s) in &shapes {
        let p = &pieces[*i];
        let mode = p.def().mode;
        // doorway: solid pieces (not the door's own fittings) in a door's clearance
        if mode != Mode::Opening && !s.cols.is_empty() {
            let worst = doors
                .iter()
                .flat_map(|o| {
                    let db = door_box(o);
                    s.cols.iter().filter(move |c| y_overlap(c, &db) > 0.1).map(move |c| depth(c, &db))
                })
                .fold(f32::MIN, f32::max);
            if worst > DOOR_MIN {
                rows.push(row(p, "doorway", worst, 0.6 + 0.4 * (worst / 0.6).min(1.0), s.o, String::new()));
            }
        }
        if !full {
            continue;
        }
        if !crate::thumbs::audit::EMBEDDED.contains(&p.def) && !SUNK.contains(&p.def) {
            let a = crate::thumbs::audit::measure(&site.wb, p, mode);
            // fittings keyed into the masonry (door and window surrounds, wall tops, trims, vaults,
            // floors) are held to the per-piece guard's limit, furniture to `CLIP_MIN`
            let fitting = !matches!(mode, Mode::Floor | Mode::Wall | Mode::Hang);
            if a.buried >= if fitting { crate::thumbs::audit::BURIED_MAX } else { CLIP_MIN } {
                let at = if a.bur_box.0.x <= a.bur_box.1.x { (a.bur_box.0 + a.bur_box.1) * 0.5 } else { s.o };
                rows.push(row(p, "clip", a.buried, a.buried.min(1.0), at, String::new()));
            }
        }
        if let Some(u) = unsupported(&site.w, p, s, &shapes, *i) {
            if mode == Mode::Hang {
                if u > HANG_GAP {
                    rows.push(row(p, "unsupported", u, (u / 1.5).min(1.0), s.o, "hang".into()));
                }
            } else if u >= UNSUP_MIN && (mode == Mode::Floor || u > 0.5) {
                rows.push(row(p, "unsupported", u, u, s.o, if mode == Mode::Wall { "wall".into() } else { "floor".into() }));
            }
        }
    }
    rows
}

/// (kit, style) pairs: each kit's own style, Royal on the churches and towers too, and the
/// village houses.
fn cases() -> Vec<(String, Style)> {
    let mut v = Vec::new();
    for k in crate::kits::KITS.iter() {
        if let Some(s) = style_for_kit(k) {
            v.push((k.to_string(), s));
            if matches!(*k, "Ruined Cathedral" | "Ruined Chapel" | "Round Tower" | "Ruined Watchtower") {
                v.push((k.to_string(), Style::Royal));
            }
        }
    }
    for n in 2..=5 {
        v.push((format!("Village House {n}"), Style::Village));
    }
    v
}

const RUINS: [f32; 2] = [0.0, 0.8];
const SEEDS: [u32; 2] = [7, 31];

/// One kit dressed in one style at one ruin and seed, audited.
fn run(site: &Site, kit: &str, style: Style, ruin: f32, seed: u32, full: bool, raw: bool) -> (usize, Vec<Row>) {
    let hit = site.hits[0];
    let ps = if raw { dress_unsettled(&site.w, hit, style, seed, ruin) } else { dress(&site.w, hit, style, seed, ruin) };
    let ds = doors(&site.w, hit);
    let case = format!("{kit},{style:?},{ruin:.1},{seed}");
    (ps.len(), audit(site, &ds, &ps, &case, full))
}

/// The demo's way of dressing: `dress_area` over a hamlet of kits, Castle style.
fn hamlet(full: bool, raw: bool) -> (usize, Vec<Row>) {
    let kits = [
        ("Castle Keep", IVec3::new(0, 0, 0)),
        ("Gatehouse", IVec3::new(100, 0, 0)),
        ("Ruined Chapel", IVec3::new(0, 0, 100)),
        ("Village House 2", IVec3::new(100, 0, 100)),
        ("Round Tower", IVec3::new(200, 0, 0)),
        ("Village House 3", IVec3::new(200, 0, 100)),
    ];
    let site = site(&kits);
    let ps = area_with(&site.w, Vec3::new(55.0, 0.5, 55.0), 100.0, Style::Castle, 23, if raw { dress_unsettled } else { dress });
    let ds: Vec<Opening> = site.hits.iter().flat_map(|h| doors(&site.w, *h)).collect();
    (ps.len(), audit(&site, &ds, &ps, "Hamlet (dress_area),Castle,0.0,23", full))
}

fn fmt_rows(rows: &[Row], n: usize) -> String {
    let mut s = String::new();
    for r in rows.iter().take(n) {
        let _ = writeln!(s, "| {} | {} | {} | {:.3} | {:.2} | ({:.1}, {:.1}, {:.1}) | {} |", r.case.replace(',', " | "), r.piece, r.metric, r.value, r.sev, r.pos.x, r.pos.y, r.pos.z, r.with);
    }
    s
}

#[test]
#[ignore]
fn dress_audit() {
    let t0 = std::time::Instant::now();
    let mut rows: Vec<Row> = Vec::new();
    let mut summary = String::new();
    let mut before = String::new();
    let mut kept_by: std::collections::BTreeMap<&str, i64> = Default::default();
    let mut raw_by: std::collections::BTreeMap<&str, i64> = Default::default();
    let mut rows0: Vec<Row> = Vec::new();
    let mut names: std::collections::BTreeMap<String, usize> = Default::default();
    let mut last_kit = String::new();
    let mut st: Option<Site> = None;
    for (kit, style) in cases() {
        if kit != last_kit {
            st = Some(site(&[(kit.as_str(), IVec3::ZERO)]));
            last_kit = kit.clone();
        }
        let s = st.as_ref().unwrap();
        for ruin in RUINS {
            for seed in SEEDS {
                let (n0, r0) = run(s, &kit, style, ruin, seed, true, true);
                let cnt0 = |m: &str| r0.iter().filter(|x| x.metric == m).count();
                let _ = writeln!(before, "{kit:18} {style:9?} ruin {ruin:.1} seed {seed:2}: {n0:4} pieces  clip {:3} overlap {:3} doorway {:3} unsupported {:3}", cnt0("clip"), cnt0("overlap"), cnt0("doorway"), cnt0("unsupported"));
                rows0.extend(r0);
                let (n, r) = run(s, &kit, style, ruin, seed, true, false);
                for p in dress(&s.w, s.hits[0], style, seed, ruin) {
                    *names.entry(format!("{:?} {}", p.def().mode, p.def)).or_default() += 1;
                    *kept_by.entry(p.def).or_default() += 1;
                }
                for p in dress_unsettled(&s.w, s.hits[0], style, seed, ruin) {
                    *raw_by.entry(p.def).or_default() += 1;
                }
                let cnt = |m: &str| r.iter().filter(|x| x.metric == m).count();
                let _ = writeln!(summary, "{kit:18} {style:9?} ruin {ruin:.1} seed {seed:2}: {n:4} pieces  clip {:3} overlap {:3} doorway {:3} unsupported {:3}", cnt("clip"), cnt("overlap"), cnt("doorway"), cnt("unsupported"));
                rows.extend(r);
            }
        }
    }
    let (n0, r0) = hamlet(true, true);
    let cnt0 = |m: &str| r0.iter().filter(|x| x.metric == m).count();
    let _ = writeln!(before, "Hamlet dress_area Castle seed 23: {n0:4} pieces  clip {:3} overlap {:3} doorway {:3} unsupported {:3}", cnt0("clip"), cnt0("overlap"), cnt0("doorway"), cnt0("unsupported"));
    rows0.extend(r0);
    let (n, r) = hamlet(true, false);
    let cnt = |m: &str| r.iter().filter(|x| x.metric == m).count();
    let _ = writeln!(summary, "Hamlet dress_area Castle seed 23: {n:4} pieces  clip {:3} overlap {:3} doorway {:3} unsupported {:3}", cnt("clip"), cnt("overlap"), cnt("doorway"), cnt("unsupported"));
    rows.extend(r);
    rows.sort_by(|a, b| b.sev.total_cmp(&a.sev).then(b.value.total_cmp(&a.value)));
    rows0.sort_by(|a, b| b.sev.total_cmp(&a.sev).then(b.value.total_cmp(&a.value)));
    let tot0 = |m: &str| rows0.iter().filter(|x| x.metric == m).count();
    eprintln!("BEFORE settle: {} offences (clip {} overlap {} doorway {} unsupported {})", rows0.len(), tot0("clip"), tot0("overlap"), tot0("doorway"), tot0("unsupported"));
    // worst offenders by (metric, piece)
    let mut by: std::collections::BTreeMap<(&str, &str), (usize, f32)> = Default::default();
    for r in &rows {
        let e = by.entry((r.metric, r.piece)).or_default();
        e.0 += 1;
        e.1 = e.1.max(r.value);
    }
    let mut agg: Vec<_> = by.into_iter().collect();
    agg.sort_by(|a, b| b.1 .0.cmp(&a.1 .0));
    let dir = std::env::var("WP_AUDIT_DIR").unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/target/audit").to_string());
    std::fs::create_dir_all(&dir).unwrap();
    let mut csv = String::from("kit,style,ruin,seed,piece,metric,value,severity,x,y,z,with\n");
    for r in &rows {
        let _ = writeln!(csv, "{},{},{},{:.4},{:.3},{:.2},{:.2},{:.2},{}", r.case, r.piece, r.metric, r.value, r.sev, r.pos.x, r.pos.y, r.pos.z, r.with);
    }
    std::fs::write(format!("{dir}/dress_audit.csv"), csv).unwrap();
    let mut md = format!("# Dress audit\n\n{} offences. Thresholds: clip >= {CLIP_MIN}, overlap > {OVERLAP_MIN} m, doorway > {DOOR_MIN} m (apron {DOOR_APRON} m), unsupported >= {UNSUP_MIN} (hang gap > {HANG_GAP} m).\n\n```\n{summary}```\n\n## By piece\n\n| metric | piece | count | max |\n|---|---|---|---|\n", rows.len());
    for ((m, p), (c, mx)) in &agg {
        let _ = writeln!(md, "| {m} | {p} | {c} | {mx:.3} |");
    }
    md += "\n## All, by severity\n\n| kit | style | ruin | seed | piece | metric | value | severity | position | with |\n|---|---|---|---|---|---|---|---|---|---|\n";
    md += &fmt_rows(&rows, rows.len());
    md += &format!("\n## Before settle (the raw dressing, same rules)\n\n```\n{before}```\n\n| kit | style | ruin | seed | piece | metric | value | severity | position | with |\n|---|---|---|---|---|---|---|---|---|---|\n");
    md += &fmt_rows(&rows0, 60);
    std::fs::write(format!("{dir}/dress_audit.md"), md).unwrap();
    let mut nm = String::new();
    for (k, c) in &names {
        let _ = writeln!(nm, "{k}: {c}");
    }
    std::fs::write(format!("{dir}/dress_names.txt"), nm).unwrap();
    let tot = |m: &str| rows.iter().filter(|x| x.metric == m).count();
    eprintln!("dress audit: {} offences (clip {} overlap {} doorway {} unsupported {}) in {:.1}s", rows.len(), tot("clip"), tot("overlap"), tot("doorway"), tot("unsupported"), t0.elapsed().as_secs_f32());
    let mut dropped = String::new();
    for (k, r) in &raw_by {
        let kept = kept_by.get(k).copied().unwrap_or(0);
        if kept < *r {
            let _ = write!(dropped, "{k} {r}->{kept}, ");
        }
    }
    eprintln!("settle left out (raw -> kept over all kit cases): {dropped}");
    std::fs::write(format!("{dir}/dress_dropped.txt"), &dropped).unwrap();
    eprintln!("by piece (metric, piece, count, max):");
    for ((m, p), (c, mx)) in agg.iter().take(30) {
        eprintln!("  {m:11} {p:22} {c:4} {mx:.3}");
    }
    eprintln!("top 30:\n{}", fmt_rows(&rows, 30));
    eprintln!("top 30 before settle:\n{}", fmt_rows(&rows0, 30));
}

/// The dresser keeps its pieces apart and its doorways clear. The worst kits of the first
/// audit, dressed at ruin 0.0 and 0.8: the Round Tower in Royal (lantern pillars through the
/// altar, each other and the doorways), the Castle Keep (a kitchen's oven through its table,
/// banners through gargoyles) and the Ruined Cathedral (a dead tree through the pews). Settled,
/// none has an overlap or a blocked door and each keeps at least 97% of its pieces; the raw
/// dressing still has over a dozen of both for settle to clear (dozens before round two). Round two's faults stay fixed too: no opening
/// fitting or vault clipping (arches on the round tower's stepped face, a great door in the
/// keep's wall 14 m up, vaults in its irregular rooms), gargoyles under 10% buried (outer
/// corners only) and the royal top's pinnacles on the wall head.
#[test]
fn dressed_kits_keep_doors_clear() {
    const FITTED: &[&str] = &["Pointed Arch", "Round Arch", "Gothic Portal", "Tracery Window", "Door Surround", "Window Frame", "Shutters", "Great Double Door", "Wooden Door", "Rib Vault", "Pediment", "Hood Mould", "Fan Vault", "Pierced Parapet"];
    let mut raw = 0;
    for (kit, style) in [("Round Tower", Style::Royal), ("Castle Keep", Style::Castle), ("Ruined Cathedral", Style::Cathedral)] {
        let s = site(&[(kit, IVec3::ZERO)]);
        for ruin in RUINS {
            let (n0, r0) = run(&s, kit, style, ruin, 7, false, true);
            raw += r0.len();
            let (n, r) = run(&s, kit, style, ruin, 7, true, false);
            assert!(n * 100 >= n0 * 97, "{kit} {style:?} ruin {ruin}: settling left {n} of {n0} pieces");
            let bad: Vec<_> = r
                .iter()
                .filter(|x| match x.metric {
                    "clip" => FITTED.contains(&x.piece) || (x.piece == "Gargoyle" && x.value >= 0.1),
                    // pinnacles; the oculus and ivy go only where the face is flat behind them
                    "unsupported" => matches!(x.piece, "Pinnacle" | "Oculus Window" | "Wall Ivy"),
                    _ => true,
                })
                .map(|x| (x.piece, x.metric, x.value, x.with.clone()))
                .collect();
            assert!(bad.is_empty(), "{kit} {style:?} ruin {ruin}: {bad:?}");
        }
    }
    assert!(raw >= 15, "the raw dressing should still show the old faults ({raw})");
}

/// Debug probe (ignored): dresses each `WP_PROBE` "Kit:Style" (default the royal towers) at
/// seed 31, ruin 0, and prints the top and opening pieces raw and settled, and each dome's
/// drum with what stands within a metre of it; `WP_DRESS_DEBUG=1` adds the dresser's own
/// opening, top and room decisions. `cargo test --offline dress_probe -- --ignored --nocapture`
#[test]
#[ignore]
fn dress_probe() {
    let list = std::env::var("WP_PROBE").unwrap_or_else(|_| "Ruined Watchtower:Royal,Round Tower:Royal".into());
    let f = |v: Vec3| format!("({:.2},{:.2},{:.2})", v.x, v.y, v.z);
    for k in list.split(',') {
        let Some((kit, st)) = k.split_once(':') else { continue };
        let Some(style) = STYLES.iter().map(|(_, s)| *s).find(|s| format!("{s:?}") == st) else { continue };
        let s = site(&[(kit, IVec3::ZERO)]);
        eprintln!("=== {kit} {style:?}");
        let raw = dress_unsettled(&s.w, s.hits[0], style, 31, 0.0);
        let set = dress(&s.w, s.hits[0], style, 31, 0.0);
        for name in ["Pinnacle", "Gargoyle", "Ribbed Dome", "Spire", "Conical Roof", "Plain Parapet", "Battlements", "Rib Vault", "Braced Beams", "Great Double Door", "Wooden Door", "Pointed Arch", "Round Arch", "Tracery Window", "Shutters"] {
            let a: Vec<String> = raw.iter().filter(|p| p.def == name).map(|p| f(p.pts[0])).collect();
            let b: Vec<String> = set.iter().filter(|p| p.def == name).map(|p| f(p.pts[0])).collect();
            if !a.is_empty() || !b.is_empty() {
                eprintln!("  {name}: raw {} kept {}
    raw  {}
    kept {}", a.len(), b.len(), a.join(" "), b.join(" "));
            }
        }
        for d in set.iter().filter(|p| p.def == "Ribbed Dome") {
            let pos: Vec<Vec3> = crate::arch::build(d).md.pos.iter().map(|q| Vec3::from(*q)).collect();
            let base = pos.iter().fold(f32::MAX, |a, q| a.min(q.y));
            let (lo, hi) = d.pts.iter().fold((Vec2::MAX, Vec2::MIN), |(a, b), q| (a.min(Vec2::new(q.x, q.z)), b.max(Vec2::new(q.x, q.z))));
            let cc = (lo + hi) * 0.5;
            let drum = pos.iter().filter(|q| q.y <= base + 1.0).map(|q| Vec2::new(q.x, q.z).distance(cc)).fold(0.0f32, f32::max);
            eprintln!("  dome at {:?} base {base:.2} drum r {drum:.2} (outline {} pts)", cc, d.pts.len());
            for p in set.iter().filter(|p| p.def != "Ribbed Dome") {
                let pp: Vec<Vec3> = crate::arch::build(p).md.pos.iter().map(|q| Vec3::from(*q)).filter(|q| q.y >= base - 1.5 && q.y <= base + 3.0).collect();
                if pp.is_empty() {
                    continue;
                }
                let gap = pp.iter().map(|q| Vec2::new(q.x, q.z).distance(cc) - drum).fold(f32::MAX, f32::min);
                if gap < 1.0 {
                    let a = p.pts[0];
                    eprintln!("    {:16} at {} gap to drum {gap:.2} floor under {}", p.def, f(a), sol(&s.w, a - Vec3::Y * 0.1));
                }
            }
        }
    }
}
