//! `--thumbs <dir>`: renders a thumbnail of every architecture kit piece and exits.
//! - Studio: one flat ashlar plaza under the physical daylight sky. The sun follows the
//!   camera (behind its left shoulder, 50 deg up), so every thumbnail is lit the same way.
//! - Pieces are placed through the traces the user's clicks run (the `arch::demo::gallery`
//!   approach): wall, opening, trim, top, room and corner pieces get a small voxel backing
//!   (wall, wall with the opening, block, tower, room). The backing is traced in a world with
//!   a floor slab and drawn without it (the plaza is the floor; rooms are drawn cut away).
//! - Framing fits the piece's mesh bounds at a 3/4 angle (trims: the 2 m round the corner
//!   the camera looks at). The 384 px window is averaged down to `<dir>/<slug>.png`, 192 px.
//! - DRESS (`Mode::Structure`) entries dress a small sample building in their style; the
//!   thumbnail frames the building with every detail the dresser put on it.
//! - The window stays behind other windows and never takes focus (as `--shots`/`--export`).
//! - `WP_THUMBS=name,name` renders only those pieces; `WP_THUMB_EV` overrides the exposure.
//! - PATHS lie on a soil field drawn in the terrain material (the plaza drops under it) with
//!   the graded bed placing cuts; exterior trims and quoins dress the outside corner of a
//!   6 x 6 m block; Stone Steps and the Grand Stair climb 2.5 m onto a terrace.
//!
//! Also here: `slug` (thumbnail file names) and the Tools panel's thumbnail grid.

use crate::arch::trace::{self, TrimAt};
use crate::arch::{self, Def, Mode, Piece};
use crate::stamp::{Entry, Kind};
use crate::state::{Catalogue, Vw};
use crate::voxel::{Vox, World as VWorld, AIR, CS, VOXEL};
use bevy::app::AppExit;
use bevy::asset::RenderAssetUsages;
use bevy::camera::{Exposure, Hdr};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::atmosphere::ScatteringMedium;
use bevy::light::{light_consts::lux, Atmosphere, AtmosphereEnvironmentMapLight, CascadeShadowConfigBuilder, NotShadowCaster};
use bevy::pbr::{AtmosphereSettings, ScreenSpaceAmbientOcclusion};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::window::{PresentMode, PrimaryWindow, WindowLevel};
use bevy_egui::{egui, EguiContexts};
use std::collections::HashMap;
use std::f32::consts::PI;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// thumbnail size (px)
pub const OUT: u32 = 192;
/// capture window (logical px), averaged down to `OUT`
const WIN: u32 = 384;
/// vertical field of view (35 deg: little perspective distortion)
const FOV: f32 = 0.61;
/// share of the frame the piece's bounds may fill
const FILL: f32 = 0.82;
/// camera exposure (`WP_THUMB_EV` overrides)
const EV: f32 = 14.0;
/// voxel materials of the backing sets (as arch::demo)
const CASTLE: u8 = 11;
const LIME: u8 = 12;
/// frames a staged piece settles before its capture
const SETTLE: u32 = 5;
/// warm-up before the first capture: pipelines compile in the background
const WARM_S: f32 = 6.0;

pub fn args_thumbs_dir() -> Option<String> {
    let a: Vec<String> = std::env::args().collect();
    a.iter().position(|s| s == "--thumbs").and_then(|i| a.get(i + 1).cloned())
}

/// File name (no extension) of a piece's thumbnail: lower-case ASCII letters and digits,
/// every other run of characters one `_` ("Dress: Gothic Castle" -> "dress_gothic_castle").
pub fn slug(name: &str) -> String {
    let mut s = String::with_capacity(name.len());
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            s.push(ch.to_ascii_lowercase());
        } else if !s.is_empty() && !s.ends_with('_') {
            s.push('_');
        }
    }
    while s.ends_with('_') {
        s.pop();
    }
    s
}

/// The entries that get a thumbnail (DRESS styles: a dressed sample building).
pub fn pieces() -> Vec<&'static Def> {
    arch::DEFS.iter().collect()
}

// ---------------------------------------------------------------- studio staging

/// Camera direction for a piece: `front` (horizontal, from the piece toward the viewer)
/// turned by `az` about Y and raised by `el` (rad, negative looks up); `focus` clips the
/// framed bounds to a square of half size r (m) round a point.
#[derive(Clone, Copy)]
struct ThumbView {
    front: Vec3,
    az: f32,
    el: f32,
    focus: Option<(Vec3, f32)>,
}

impl ThumbView {
    fn new(front: Vec3, el: f32) -> Self {
        ThumbView { front, az: 0.6, el, focus: None }
    }
}

/// A piece staged in the studio: the backing voxels to draw, the piece, the view, and
/// whether the backing casts shadows (canopies, eaves and room ceilings would black out
/// what hangs under them).
pub struct Staged {
    pub render: VWorld,
    /// the world the click read: the render world with the studio floor, and without the
    /// cuts that open it to the camera (`arch_audit` measures pieces against it)
    pub trace: VWorld,
    pub piece: Piece,
    /// more pieces drawn with it (a DRESS style's whole set)
    pub extra: Vec<Piece>,
    view: ThumbView,
    shadows: bool,
    /// drawn on its own ground (the render world's terrain, in the terrain material) with the
    /// plaza dropped out of the way
    ground: bool,
}

/// Trims that dress a facade: staged round the outside corner of a block, not in a room.
const EXTERIOR_TRIMS: [&str; 5] = ["Eaves Cornice", "Corbel Table", "String Course", "Base Course", "Rusticated Base"];

/// A voxel box (inclusive corners) filled with a material (0 = cleared to air).
type Op = (IVec3, IVec3, u8);

fn v(x: i32, y: i32, z: i32) -> IVec3 {
    IVec3::new(x, y, z)
}

/// Voxel centre (m).
fn m(p: IVec3) -> Vec3 {
    (p.as_vec3() + Vec3::splat(0.5)) * VOXEL
}

fn fill(w: &mut VWorld, (a, b, mat): Op) {
    let vx = if mat == 0 { AIR } else { Vox { mat, den: 255 } };
    for x in a.x..=b.x {
        for y in a.y..=b.y {
            for z in a.z..=b.z {
                w.set(v(x, y, z), vx);
            }
        }
    }
}

/// (trace world: a floor slab with its top at y = 0 m, then `ops`; render world: `ops`, then
/// the `cut` boxes that open it to the camera).
fn worlds(ops: &[Op], cut: &[Op]) -> (VWorld, VWorld) {
    let mut t = VWorld::default();
    fill(&mut t, (v(-40, -2, -40), v(40, -1, 40), LIME));
    let mut r = VWorld::default();
    for o in ops {
        fill(&mut t, *o);
        fill(&mut r, *o);
    }
    for o in cut {
        fill(&mut r, *o);
    }
    (t, r)
}

/// The corner of a traced run nearest `far` with the run either side of it, as an open run
/// (a closed room loop would put the near walls' trim in front of the camera).
fn far_corner_run(mut pts: Vec<Vec3>, closed: bool, far: Vec3) -> Vec<Vec3> {
    pts.dedup_by(|a, b| a.distance(*b) < 1e-3);
    if closed && pts.len() > 1 && pts[0].distance(pts[pts.len() - 1]) < 1e-3 {
        pts.pop();
    }
    let n = pts.len();
    if n < 3 {
        return pts;
    }
    let d = |p: Vec3| Vec2::new(p.x - far.x, p.z - far.z).length();
    let i = (0..n).min_by(|&a, &b| d(pts[a]).total_cmp(&d(pts[b]))).unwrap_or(0);
    if closed {
        vec![pts[(i + n - 1) % n], pts[i], pts[(i + 1) % n]]
    } else {
        pts[i.saturating_sub(1)..(i + 2).min(n)].to_vec()
    }
}

/// Places one piece the way its mode's click would (demo parameters, the gallery's traces).
pub fn stage(d: &'static Def, i: u32) -> Result<Staged, String> {
    let mut p = Piece { id: 900_000 + i, def: d.name, scale: 1.0, h: 4.0, seed: (d.name.len() as u32).wrapping_mul(2654435761) | 1, ..Default::default() };
    let front = Vec3::NEG_Z;
    let mut view = ThumbView::new(front, 0.42);
    let mut shadows = true;
    let mut ground = false;
    let (trace, render) = match d.mode {
        Mode::Scatter => {
            // the set scattered on a patch of soil
            let mut t = VWorld::default();
            let soil = crate::voxel::mats_of(crate::voxel::Family::Terrain)[0];
            fill(&mut t, (v(-40, -2, -40), v(40, -1, 40), soil));
            let mut set = arch::scatter::scatter(&t, Vec3::ZERO, d.name, 4.0, 11);
            if set.is_empty() {
                return Err("the scatter placed nothing".into());
            }
            let first = set.remove(0);
            view.el = 0.62;
            return Ok(Staged { render: VWorld::default(), trace: t, piece: first, extra: set, view, shadows: true, ground: false });
        }
        Mode::Structure => {
            // a small walled building with a door, windows and a flat roof, dressed in the style
            let style = arch::dress::style_of(d.name).unwrap_or(arch::dress::Style::Castle);
            let ops = [
                (v(-8, 0, -6), v(7, 10, 5), CASTLE),
                (v(-7, 1, -5), v(6, 8, 4), 0),
                (v(-1, 1, -6), v(1, 5, -6), 0),
                (v(-6, 4, -6), v(-5, 6, -6), 0),
                (v(4, 4, -6), v(5, 6, -6), 0),
                (v(-8, 4, -2), v(-8, 6, -1), 0),
            ];
            // on terrain, not the studio's stone slab (the dresser would take the slab for part
            // of the building)
            let mut t = VWorld::default();
            let soil = crate::voxel::mats_of(crate::voxel::Family::Terrain)[0];
            fill(&mut t, (v(-40, -2, -40), v(40, -1, 40), soil));
            let mut r = VWorld::default();
            for o in &ops {
                fill(&mut t, *o);
                fill(&mut r, *o);
            }
            let mut set = arch::dress::dress(&t, v(0, 10, 0), style, 7, if style == arch::dress::Style::Crypt { 0.5 } else { 0.15 });
            if set.is_empty() {
                return Err("the dresser placed nothing".into());
            }
            let first = set.remove(0);
            view.el = 0.5;
            view.az = 0.55;
            return Ok(Staged { render: r, trace: t, piece: first, extra: set, view, shadows: true, ground: false });
        }
        Mode::Floor => {
            // on the open plaza (columns: 4 m, no ceiling to reach)
            p.pts = vec![Vec3::new(0.25, 0.0, 0.25)];
            p.yaw = PI;
            worlds(&[], &[])
        }
        Mode::Ground if d.row == "PATHS" => {
            // on a soil field drawn in the terrain material (paving on the paved plaza read as
            // one floor), in the graded bed placing cuts (`put_down`), seen low and close with the
            // path running out of the frame both ways
            let soil = crate::voxel::mats_of(crate::voxel::Family::Terrain)[0];
            let (mut t, mut r) = (VWorld::default(), VWorld::default());
            fill(&mut t, (v(-120, -3, -120), v(119, -1, 119), soil));
            fill(&mut r, (v(-120, -3, -120), v(119, -1, 119), soil));
            let (s, e) = (Vec3::new(-3.0, 0.0, 0.25), Vec3::new(3.0, 0.0, 0.25));
            let centre = arch::ground_pts(&t, s, e, d.spacing);
            for (q, _) in arch::path_bed(&mut t, &centre, d.name) {
                r.set(q, t.get(q));
            }
            // as `put_down`: the centre line read again on the bed, then the cross-slope samples
            let c2 = arch::ground_pts(&t, s + Vec3::Y * 0.5, e + Vec3::Y * 0.5, d.spacing);
            p.w = c2.len() as f32;
            p.pts = arch::path_samples(&t, &c2);
            view.el = 0.27;
            // a 3.2 m window of the 6 m run (the old staging framed all of a 4 m run)
            view.focus = Some((Vec3::new(0.0, 0.0, 0.25), 1.6));
            ground = true;
            (t, r)
        }
        Mode::Ground | Mode::Line | Mode::Level | Mode::Deck => {
            // a 4 m run across the view (a rope bridge spans it between two 2 m ledges: on the
            // plaza its sag sank into the floor; stairs climb 2.5 m onto a terrace: laid flat a
            // flight read as a ramp of slabs)
            let span = d.name == "Rope Bridge";
            let climb = matches!(d.name, "Stone Steps" | "Grand Stair");
            let ledges = [(v(-8, 0, -3), v(-5, 3, 3), CASTLE), (v(4, 0, -3), v(7, 3, 3), CASTLE)];
            let terrace = [(v(4, 0, -8), v(11, 4, 8), CASTLE)];
            let ops: &[Op] = if span { &ledges } else if climb { &terrace } else { &[] };
            let (t, r) = worlds(ops, &[]);
            let up = if span { Vec3::Y * 2.0 } else { Vec3::ZERO };
            let rise = if climb { Vec3::Y * 2.5 } else { Vec3::ZERO };
            let (s, e) = (Vec3::new(-2.0, 0.0, 0.25) + up, Vec3::new(2.0, 0.0, 0.25) + up + rise);
            p.pts = match d.mode {
                Mode::Ground => arch::ground_pts(&t, s, e, d.spacing),
                Mode::Deck => vec![s + Vec3::Y * 1.2, e + Vec3::Y * 1.2, s, (s + e) * 0.5, e],
                _ => vec![s, e],
            };
            view.el = 0.36;
            (t, r)
        }
        Mode::Wall if d.auto_h => {
            // a 6 x 4 m wall: the piece spans it floor to top
            let (t, r) = worlds(&[(v(-6, 0, 0), v(5, 7, 1), CASTLE)], &[]);
            let (f, top) = trace::wall_span(&t, v(0, 3, 0), v(0, 0, -1));
            p.pts = vec![Vec3::new(0.25, f, 0.0), Vec3::new(0.25, top, 0.0)];
            p.nrm = Vec3::NEG_Z;
            view.el = 0.3;
            (t, r)
        }
        Mode::Wall => {
            // an 8 x 7 m wall, the piece 3.25 m up its face (the gallery's rose window size)
            let (t, r) = worlds(&[(v(-8, 0, 0), v(7, 13, 1), CASTLE)], &[]);
            p.pts = vec![m(v(0, 6, 0)) - Vec3::Z * (VOXEL * 0.5)];
            p.nrm = Vec3::NEG_Z;
            if d.name == "Rose Window" {
                p.scale = 0.55;
                p.pts[0] += Vec3::Y * 0.6;
            }
            view.el = 0.3;
            (t, r)
        }
        Mode::Hang => {
            // a 4 x 4 m canopy 4 m up; the piece hangs from its middle
            let (t, r) = worlds(&[(v(-4, 8, -4), v(3, 8, 3), CASTLE)], &[]);
            let q = Vec3::new(0.25, 4.0, 0.25);
            let floor = trace::floor_row(&t, v(0, 7, 0)) as f32 * VOXEL;
            p.h = (q.y - floor).max(1.0);
            p.pts = vec![q];
            // flat ceiling ornament reads only from below
            view.el = if d.name == "Ceiling Rose" { -0.5 } else { 0.1 };
            shadows = false;
            (t, r)
        }
        Mode::Trim(at) if EXTERIOR_TRIMS.contains(&d.name) => {
            // facade details: the outside of a 6 x 6 m block, 5 m tall, clicked on its front
            // face; the run (all the way round) is cut to the two faces of the corner nearest
            // the camera
            let (t, r) = worlds(&[(v(0, 0, 0), v(11, 9, 11), CASTLE)], &[]);
            let run = trace::trim_run(&t, v(6, 2, 0), v(0, 0, -1), at, 2.5, 400).ok_or("no trim run")?;
            p.pts = far_corner_run(run.pts, run.closed, Vec3::ZERO);
            let y = p.pts.first().map_or(0.0, |q| q.y);
            view.focus = Some((Vec3::new(0.0, y, 0.0), 2.2));
            view.el = if at == TrimAt::WallTop { 0.12 } else { 0.3 };
            (t, r)
        }
        Mode::Trim(at) => {
            // a 4 x 4 m room with 4 m walls (and a ceiling for ceiling trims), clicked on the
            // inside of its back wall. (Round the outside of a solid block the traced run puts
            // the profile inside the wall.) The run is cut to the two walls of the far corner
            // and the near walls are drawn cut away.
            let mut ops = vec![(v(-1, 0, -1), v(8, 7, 8), CASTLE), (v(0, 0, 0), v(7, 7, 7), 0)];
            let cut = [(v(-1, 0, -1), v(8, 8, -1), 0), (v(-1, 0, -1), v(-1, 8, 8), 0)];
            view.el = 0.32;
            if at == TrimAt::Ceiling {
                ops.push((v(-1, 8, -1), v(8, 8, 8), CASTLE));
                view.el = -0.14;
                shadows = false;
            }
            let (t, r) = worlds(&ops, &cut);
            // rows of hung things (shields, sconces, banners) are framed at the height they hang
            let row = matches!(d.name, "Shield Frieze" | "Candle Sconces" | "Banner Row");
            let aim_h = if matches!(d.name, "Shield Frieze" | "Candle Sconces") { 1.6 } else { 2.25 };
            let run = trace::trim_run(&t, v(4, 2, 8), v(0, 0, -1), at, aim_h, 400).ok_or("no trim run")?;
            let far = Vec3::new(4.0, 0.0, 4.0);
            p.pts = far_corner_run(run.pts, run.closed, far);
            if row && p.pts.len() == 3 {
                // shorten both walls so one hung item sits on each, near the corner
                let c = p.pts[1];
                p.pts = vec![c + (p.pts[0] - c).normalize_or_zero() * 2.4, c, c + (p.pts[2] - c).normalize_or_zero() * 2.4];
            }
            view.focus = Some((if row { far + Vec3::Y * 1.4 } else { far }, if row { 2.4 } else { 1.8 }));
            (t, r)
        }
        Mode::Top => {
            // the gallery's 3 x 3 m tower, 5 m tall
            let (t, r) = worlds(&[(v(0, 0, 0), v(5, 9, 5), CASTLE)], &[]);
            let run = trace::top_outline(&t, v(2, 9, 2), m(v(2, 9, 0)), 2000).ok_or("no top outline")?;
            p.pts = run.pts;
            p.closed = run.closed;
            if d.name == "Spire" || d.name == "Conical Roof" {
                p.w = 0.0;
            }
            view.el = 0.5;
            (t, r)
        }
        Mode::Corner => {
            // a 3 x 3 m tower, 3.5 m tall (quoins: the 6 x 6 m, 5 m block, the building corner
            // they dress): the camera looks straight at the corner
            let hi = if d.name == "Quoins" { v(11, 9, 11) } else { v(5, 6, 5) };
            let (t, r) = worlds(&[(v(0, 0, 0), hi, CASTLE)], &[]);
            let (b, top, na, nb) = trace::outside_corner(&t, v(0, 3, 0), v(0, 0, -1)).ok_or("no outside corner")?;
            p.pts = vec![b, top];
            p.nrm = na;
            p.dir = nb;
            view = ThumbView { front: (na + nb).normalize_or(front), az: 0.0, el: 0.35, focus: None };
            (t, r)
        }
        Mode::Opening => {
            // an 8 x 5 m wall with the opening cut by kind (the gallery's doors and windows)
            let is_door = matches!(d.name, "Pointed Arch" | "Gothic Portal" | "Round Arch" | "Door Surround" | "Wooden Door" | "Great Double Door" | "Portcullis" | "Boarded Up" | "Fog Gate" | "Iron Cell Door" | "Barred Door" | "Curtains");
            let x0 = -2;
            let hole = if is_door {
                let wd = if d.name == "Great Double Door" || d.name == "Portcullis" { 5 } else { 4 };
                (v(x0, 0, 0), v(x0 + wd - 1, 5, 1), 0)
            } else if d.name == "Arrow Loop" {
                (v(x0 + 1, 2, 0), v(x0 + 1, 6, 1), 0)
            } else {
                (v(x0, 2, 0), v(x0 + 2, 6, 1), 0)
            };
            let (t, r) = worlds(&[(v(-8, 0, 0), v(7, 9, 1), CASTLE), hole], &[]);
            let aim = m(v(x0 + 1, 2, 0)) - Vec3::Z * (VOXEL * 0.5);
            let (lo, hi, u, th) = trace::opening(&t, v(x0 - 1, 2, 0), v(0, 0, -1), aim).ok_or("no opening")?;
            p.pts = vec![lo, hi];
            p.nrm = Vec3::NEG_Z;
            p.dir = u;
            p.w = th;
            view.el = 0.25;
            (t, r)
        }
        Mode::Room => {
            // a 6 x 5 m room, 4.5 m to the ceiling, drawn without its front and left walls
            let ops = [(v(-1, 0, -1), v(12, 8, 10), CASTLE), (v(0, 0, 0), v(11, 8, 9), 0), (v(-1, 9, -1), v(12, 9, 10), CASTLE)];
            let cut = [(v(-1, 0, -1), v(12, 8, -1), 0), (v(-1, 0, -1), v(-1, 8, 10), 0)];
            let (t, r) = worlds(&ops, &cut);
            let (lo, hi, floor) = trace::ceiling_room(&t, v(6, 9, 5), 3000).ok_or("no room under the ceiling")?;
            p.pts = vec![lo, hi];
            p.h = (lo.y - floor).max(1.5);
            view.el = -0.1;
            shadows = false;
            (t, r)
        }
        Mode::FloorRoom => {
            // a 5 x 4 m room with 1 m walls
            let ops = [(v(-1, 0, -1), v(10, 1, 8), CASTLE), (v(0, 0, 0), v(9, 1, 7), 0)];
            let (t, r) = worlds(&ops, &[]);
            let (lo, hi) = trace::floor_room(&t, v(5, -1, 4), 6000).ok_or("no room floor")?;
            p.pts = vec![lo, hi];
            view.el = 0.62;
            (t, r)
        }
    };
    Ok(Staged { render, trace, piece: p, extra: Vec::new(), view, shadows, ground })
}

/// Bounds of the piece's vertices; with `focus`, clipped to the square round it.
fn piece_bounds(md: &crate::mesher::MeshData, focus: Option<(Vec3, f32)>) -> Option<(Vec3, Vec3)> {
    if md.idx.is_empty() {
        return None;
    }
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for q in &md.pos {
        lo = lo.min(Vec3::from(*q));
        hi = hi.max(Vec3::from(*q));
    }
    if let Some((f, r)) = focus {
        let (l2, h2) = (lo.max(Vec3::new(f.x - r, lo.y, f.z - r)), hi.min(Vec3::new(f.x + r, hi.y, f.z + r)));
        if l2.x < h2.x && l2.z < h2.z {
            return Some((l2, h2));
        }
    }
    Some((lo, hi))
}

/// Camera eye and target that fit the box in the frame from the view's direction (centred
/// on its projection), and the sun's direction (from behind the camera's left shoulder).
fn frame(lo: Vec3, hi: Vec3, view: &ThumbView) -> (Vec3, Vec3, Vec3) {
    let h = (Quat::from_rotation_y(view.az) * view.front).normalize_or(Vec3::NEG_Z);
    let fwd = -(h * view.el.cos() + Vec3::Y * view.el.sin());
    let right = fwd.cross(Vec3::Y).normalize();
    let up = right.cross(fwd);
    let t = (FOV * 0.5).tan() * FILL;
    let corners: Vec<Vec3> = (0..8).map(|i| Vec3::new([lo.x, hi.x][i & 1], [lo.y, hi.y][(i >> 1) & 1], [lo.z, hi.z][(i >> 2) & 1])).collect();
    let mut c = (lo + hi) * 0.5;
    let mut d = 1.0;
    for _ in 0..4 {
        d = corners.iter().fold(0.8f32, |d, p| {
            let q = *p - c;
            let z = q.dot(fwd);
            d.max(q.dot(right).abs() / t - z).max(q.dot(up).abs() / t - z)
        });
        let (mut u0, mut u1, mut v0, mut v1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
        for p in &corners {
            let q = *p - c;
            let z = (d + q.dot(fwd)).max(0.05);
            let (u, w) = (q.dot(right) / z, q.dot(up) / z);
            (u0, u1, v0, v1) = (u0.min(u), u1.max(u), v0.min(w), v1.max(w));
        }
        c += right * ((u0 + u1) * 0.5 * d) + up * ((v0 + v1) * 0.5 * d);
    }
    let mut eye = c - fwd * d;
    eye.y = eye.y.max(0.25);
    let fh = Vec3::new(fwd.x, 0.0, fwd.z).normalize_or(Vec3::Z);
    let rh = fh.cross(Vec3::Y).normalize();
    (eye, c, (fh * 0.55 + rh * 0.45 - Vec3::Y * 0.85).normalize())
}

// ---------------------------------------------------------------- capture app

#[derive(Resource)]
struct Plan {
    dir: PathBuf,
    /// defs[0] is a warm-up copy of defs[1] (not saved)
    defs: Vec<&'static Def>,
    idx: usize,
    frame: u32,
    tries: u32,
    shot: bool,
    /// bytes the last capture wrote (Some(0): failed or an empty frame)
    got: Option<u64>,
    t0: Instant,
    staged_at: Instant,
    saved: usize,
    bytes: u64,
    skipped: Vec<String>,
    cam: Entity,
    sun: Entity,
}

/// The voxel backing of the staged piece.
#[derive(Component)]
struct Backing;

/// The terrain material (pieces staged on their own ground) and the plaza entity.
#[derive(Resource)]
struct Studio {
    terrain: Handle<crate::vmat::VoxelMaterial>,
    plaza: Entity,
}

pub fn run(dir: String) {
    let dir = PathBuf::from(dir);
    if let Err(e) = std::fs::create_dir_all(&dir) {
        eprintln!("THUMBS cannot create {}: {e}", dir.display());
        return;
    }
    let mut defs = pieces();
    if let Ok(keep) = std::env::var("WP_THUMBS") {
        defs.retain(|d| keep.split(',').any(|k| k.trim() == d.name || k.trim() == slug(d.name)));
    }
    let Some(first) = defs.first().copied() else {
        eprintln!("THUMBS nothing to render");
        return;
    };
    defs.insert(0, first);
    let window = Window {
        title: "World Planner (thumbnails)".into(),
        resolution: (WIN, WIN).into(),
        focused: false,
        window_level: WindowLevel::AlwaysOnBottom,
        resizable: false,
        present_mode: PresentMode::AutoNoVsync,
        ..default()
    };
    let now = Instant::now();
    let plan = Plan { dir, defs, idx: 0, frame: 0, tries: 0, shot: false, got: None, t0: now, staged_at: now, saved: 0, bytes: 0, skipped: Vec::new(), cam: Entity::PLACEHOLDER, sun: Entity::PLACEHOLDER };
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin { primary_window: Some(window), ..default() }))
        .add_plugins(crate::vmat::VoxelMatPlugin)
        .insert_resource(plan)
        .add_systems(Startup, setup)
        .add_systems(Update, step)
        .run();
}

fn setup(
    mut commands: Commands,
    mut plan: ResMut<Plan>,
    mut vmats: ResMut<Assets<crate::vmat::VoxelMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut media: ResMut<Assets<ScatteringMedium>>,
) {
    // the building material, as the builder makes it
    let (albedo, normal) = crate::textures::build();
    let (albedo, normal) = (images.add(albedo), images.add(normal));
    let base = StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.9, reflectance: 0.35, ..default() };
    let terrain = vmats.add(crate::vmat::VoxelMaterial { base: base.clone(), extension: crate::vmat::VoxelExt { albedo: albedo.clone(), normal: normal.clone(), params: Vec4::new(0.0, 1.0, crate::medium::shader_medium(), 0.0), craft: crate::medium::craft_uniform(), ..Default::default() } });
    let mat = vmats.add(crate::vmat::VoxelMaterial { base, extension: crate::vmat::VoxelExt { albedo, normal, params: Vec4::new(1.0, 1.0, crate::medium::shader_medium(), 0.0), craft: crate::medium::craft_uniform(), ..Default::default() } });
    commands.insert_resource(arch::ArchAssets { mat: mat.clone(), ghost: Handle::default() });
    // the plaza: one flat ashlar slab, a shade darker than the pieces
    let mut mb = arch::mesh::Mb::default();
    mb.layer = arch::pieces::ASHLAR;
    mb.tone = 0.38;
    mb.bx(Vec3::new(0.0, -0.25, 0.0), Vec3::new(1500.0, 0.25, 1500.0), Quat::IDENTITY, 0.0);
    let plaza = commands.spawn((Mesh3d(meshes.add(crate::to_mesh(mb.md))), MeshMaterial3d(mat), Transform::IDENTITY)).id();
    commands.insert_resource(Studio { terrain, plaza });
    commands.spawn(Atmosphere::earth(media.add(ScatteringMedium::earth(256, 256))));
    let ev = std::env::var("WP_THUMB_EV").ok().and_then(|s| s.parse().ok()).unwrap_or(EV);
    plan.cam = commands
        .spawn((
            (Camera3d::default(), Projection::Perspective(PerspectiveProjection { fov: FOV, far: 6000.0, ..default() }), Hdr),
            (Tonemapping::AcesFitted, Exposure { ev100: ev }),
            AtmosphereSettings::default(),
            AtmosphereEnvironmentMapLight::default(),
            ScreenSpaceAmbientOcclusion::default(),
            Msaa::Off,
            Transform::from_xyz(-5.0, 3.0, -5.0).looking_at(Vec3::ZERO, Vec3::Y),
        ))
        .id();
    plan.sun = commands
        .spawn((
            DirectionalLight { illuminance: lux::RAW_SUNLIGHT, shadow_maps_enabled: true, ..default() },
            Transform::default().looking_to(Vec3::new(0.5, -0.8, 0.4), Vec3::Y),
            CascadeShadowConfigBuilder { num_cascades: 3, first_cascade_far_bound: 10.0, maximum_distance: 120.0, ..default() }.build(),
        ))
        .id();
}

/// Removes the last piece (with its lights) and its backing.
fn clear(world: &mut World) {
    let es: Vec<Entity> = world.query_filtered::<Entity, Or<(With<Piece>, With<Backing>)>>().iter(world).collect();
    for e in es {
        world.despawn(e);
    }
}

/// Builds the piece's backing and the piece, and points the camera and the sun at it.
fn setup_piece(world: &mut World, d: &'static Def, i: u32) -> Result<(), String> {
    let s = stage(d, i)?;
    let mb = arch::build(&s.piece);
    let (mut lo, mut hi) = piece_bounds(&mb.md, s.view.focus).ok_or("empty mesh")?;
    for e in &s.extra {
        if let Some((a, b)) = piece_bounds(&arch::build(e).md, None) {
            lo = lo.min(a);
            hi = hi.max(b);
        }
    }
    let mat = world.resource::<arch::ArchAssets>().mat.clone();
    let (tmat, plaza) = {
        let st = world.resource::<Studio>();
        (st.terrain.clone(), st.plaza)
    };
    // a piece on its own ground: the plaza drops under the soil (no z-fight at y = 0)
    if let Some(mut t) = world.get_mut::<Transform>(plaza) {
        t.translation.y = if s.ground { -1.6 } else { 0.0 };
    }
    let keys: Vec<IVec3> = s.render.chunks.keys().copied().collect();
    for k in keys {
        let pad = crate::mesher::snapshot(&s.render, k);
        let (tm, b, r) = crate::mesher::build_pad(&pad, k);
        let mut parts = vec![(b, mat.clone()), (r, mat.clone())];
        if s.ground {
            parts.push((tm, tmat.clone()));
        }
        for (md, m) in parts {
            if md.is_empty() {
                continue;
            }
            let mesh = world.resource_mut::<Assets<Mesh>>().add(crate::to_mesh(md));
            let mut e = world.spawn((Mesh3d(mesh), MeshMaterial3d(m), Transform::from_translation((k * CS).as_vec3() * VOXEL), Backing));
            if !s.shadows {
                e.insert(NotShadowCaster);
            }
        }
    }
    // pieces shade their indoor faces from the drawn world (cutaways let the light in)
    world.insert_resource(Vw(s.render));
    arch::spawn_now(world, s.piece);
    for e in s.extra {
        arch::spawn_now(world, e);
    }
    let (eye, target, sun) = frame(lo, hi, &s.view);
    let (cam, sun_e) = {
        let p = world.resource::<Plan>();
        (p.cam, p.sun)
    };
    if let Some(mut t) = world.get_mut::<Transform>(cam) {
        *t = Transform::from_translation(eye).looking_at(target, Vec3::Y);
    }
    if let Some(mut t) = world.get_mut::<Transform>(sun_e) {
        *t = Transform::default().looking_to(sun, Vec3::Y);
    }
    Ok(())
}

/// Shoots the current piece again (an empty frame or no capture), then gives up on it.
fn retry(p: &mut Plan) {
    if p.tries < 3 {
        p.tries += 1;
        p.shot = false;
        p.got = None;
        p.frame = 1;
    } else {
        let n = p.defs[p.idx].name;
        p.skipped.push(format!("{n}: capture failed"));
        (p.idx, p.frame, p.tries) = (p.idx + 1, 0, 0);
    }
}

fn step(world: &mut World) {
    // a minimized window renders 1x1 frames: restore it (it stays behind the other windows)
    if let Ok(mut win) = world.query_filtered::<&mut Window, With<PrimaryWindow>>().single_mut(world) {
        if win.physical_width() < 64 || win.physical_height() < 64 {
            win.set_minimized(false);
            return;
        }
    }
    let (idx, n, frame) = {
        let p = world.resource::<Plan>();
        (p.idx, p.defs.len(), p.frame)
    };
    if idx >= n {
        let mut p = world.resource_mut::<Plan>();
        p.frame += 1;
        if p.frame == 2 {
            let line = format!("THUMBS {} saved, {} skipped, {:.2} MB in {:.1} s -> {}", p.saved, p.skipped.len(), p.bytes as f64 / 1e6, p.t0.elapsed().as_secs_f32(), p.dir.display());
            println!("{line}");
            info!("{line}");
            for s in &p.skipped {
                println!("THUMBS skipped {s}");
            }
            if let Ok(out) = std::env::var("WP_THUMB_SHEET") {
                contact_sheets(&p.dir, &p.defs[1..], &out);
            }
        }
        if p.frame > 5 {
            world.write_message(AppExit::Success);
        }
        return;
    }
    if frame == 0 {
        clear(world);
        let d = world.resource::<Plan>().defs[idx];
        let r = setup_piece(world, d, idx as u32);
        let mut p = world.resource_mut::<Plan>();
        match r {
            Ok(()) => (p.frame, p.shot, p.got, p.staged_at) = (1, false, None, Instant::now()),
            Err(e) => {
                p.skipped.push(format!("{}: {e}", d.name));
                p.idx += 1;
            }
        }
        return;
    }
    let path = {
        let mut p = world.resource_mut::<Plan>();
        p.frame += 1;
        if idx == 0 {
            // warm-up: pipelines compile in the background; nothing is saved
            if p.frame > 30 && p.staged_at.elapsed().as_secs_f32() > WARM_S {
                (p.idx, p.frame) = (1, 0);
            }
            return;
        }
        if p.shot || p.frame < SETTLE {
            None
        } else {
            p.shot = true;
            Some(p.dir.join(format!("{}.png", slug(p.defs[idx].name))))
        }
    };
    if let Some(path) = path {
        world.spawn(Screenshot::primary_window()).observe(move |cap: On<ScreenshotCaptured>, mut plan: ResMut<Plan>| {
            plan.got = Some(save_thumb(&cap.event().image, &path));
        });
        return;
    }
    let mut p = world.resource_mut::<Plan>();
    match p.got {
        Some(b) if b > 0 => {
            (p.saved, p.bytes) = (p.saved + 1, p.bytes + b);
            (p.idx, p.frame, p.tries) = (p.idx + 1, 0, 0);
        }
        Some(_) => retry(&mut p),
        None if p.frame > SETTLE + 240 => retry(&mut p),
        None => {}
    }
}

/// Averages the centre square of a captured frame down to `OUT` px and writes it as an RGB
/// PNG (best compression). Returns the bytes written (0: failed or an empty frame).
fn save_thumb(img: &Image, path: &Path) -> u64 {
    let Ok(dy) = img.clone().try_into_dynamic() else { return 0 };
    let src = dy.to_rgb8();
    let (w, h) = src.dimensions();
    if w < 64 || h < 64 {
        return 0;
    }
    let s = w.min(h);
    let (x0, y0) = ((w - s) / 2, (h - s) / 2);
    let span = |o: u32| {
        let a = o * s / OUT;
        (a, ((o + 1) * s / OUT).max(a + 1))
    };
    let mut out = vec![0u8; (OUT * OUT * 3) as usize];
    for oy in 0..OUT {
        let (ya, yb) = span(oy);
        for ox in 0..OUT {
            let (xa, xb) = span(ox);
            let mut acc = [0u32; 3];
            for y in ya..yb {
                for x in xa..xb {
                    let px = src.get_pixel(x0 + x, y0 + y).0;
                    for k in 0..3 {
                        acc[k] += px[k] as u32;
                    }
                }
            }
            let n = (yb - ya) * (xb - xa);
            let o = ((oy * OUT + ox) * 3) as usize;
            for k in 0..3 {
                out[o + k] = ((acc[k] + n / 2) / n) as u8;
            }
        }
    }
    use image::codecs::png::{CompressionType, FilterType, PngEncoder};
    use image::ImageEncoder;
    let Ok(f) = std::fs::File::create(path) else { return 0 };
    let enc = PngEncoder::new_with_quality(std::io::BufWriter::new(f), CompressionType::Best, FilterType::Adaptive);
    if enc.write_image(&out, OUT, OUT, image::ExtendedColorType::Rgb8).is_err() {
        return 0;
    }
    std::fs::metadata(path).map(|m| m.len()).unwrap_or(0)
}

/// `WP_THUMB_SHEET=<path>` (no extension): the run's thumbnails at half size on review
/// sheets `<path>_1.png`, `<path>_2.png`.. (10 x 8 each, in `defs` order; gaps = skipped).
fn contact_sheets(dir: &Path, defs: &[&'static Def], out: &str) {
    let (cell, cols, rows) = (OUT / 2, 10u32, 8u32);
    for (si, chunk) in defs.chunks((cols * rows) as usize).enumerate() {
        let mut sheet = image::RgbImage::from_pixel(cols * cell, rows * cell, image::Rgb([255, 0, 255]));
        for (i, d) in chunk.iter().enumerate() {
            let Ok(img) = image::open(dir.join(format!("{}.png", slug(d.name)))) else { continue };
            let small = image::imageops::resize(&img.to_rgb8(), cell, cell, image::imageops::FilterType::Triangle);
            image::imageops::replace(&mut sheet, &small, ((i as u32 % cols) * cell) as i64, ((i as u32 / cols) * cell) as i64);
        }
        let path = format!("{out}_{}.png", si + 1);
        match sheet.save(&path) {
            Ok(()) => println!("THUMBS sheet {path}: {}", chunk.iter().map(|d| d.short).collect::<Vec<_>>().join(" ")),
            Err(e) => println!("THUMBS sheet {path} failed: {e}"),
        }
    }
}

// ---------------------------------------------------------------- Tools panel grid

/// Thumbnail textures for the Tools panel, each loaded once when first shown (None: no PNG,
/// the tile shows the name instead).
#[derive(Default)]
pub struct ThumbCache {
    dir: Option<Option<PathBuf>>,
    tex: HashMap<&'static str, Option<egui::TextureId>>,
}

/// `assets/thumbs` under the working directory, the crate, or above the exe (target/debug).
fn thumbs_dir() -> Option<PathBuf> {
    let mut c = vec![PathBuf::from("assets/thumbs")];
    if let Ok(m) = std::env::var("CARGO_MANIFEST_DIR") {
        c.push(Path::new(&m).join("assets/thumbs"));
    }
    if let Ok(exe) = std::env::current_exe() {
        c.extend(exe.ancestors().skip(1).take(4).map(|a| a.join("assets/thumbs")));
    }
    c.into_iter().find(|p| p.is_dir())
}

impl ThumbCache {
    fn tex(&mut self, name: &'static str, ctxs: &mut EguiContexts, images: &mut Assets<Image>) -> Option<egui::TextureId> {
        if let Some(t) = self.tex.get(name) {
            return *t;
        }
        let dir = self.dir.get_or_insert_with(thumbs_dir).clone();
        let t = dir.and_then(|d| image::open(d.join(format!("{}.png", slug(name)))).ok()).map(|img| {
            let h = images.add(Image::from_dynamic(img, true, RenderAssetUsages::default()));
            ctxs.add_image(bevy_egui::EguiTextureHandle::Strong(h))
        });
        self.tex.insert(name, t);
        t
    }
}

const TILE: f32 = 66.0;
/// the Recent strip's tiles (thumbnail only: 8 fit the panel's width)
const RECENT_TILE: f32 = 38.0;

/// One browser tile: the thumbnail (or the name when there is none) over the short name.
// ---------------------------------------------------------------- browser tooltips

/// The piece sources, read at compile time for the generators' `///` one-liners (and the
/// `d!(...)` lines that say which generator builds which piece).
const PIECE_SRC: &[&str] = &[
    include_str!("arch/mod.rs"),
    include_str!("arch/pieces.rs"),
    include_str!("arch/pieces2.rs"),
    include_str!("arch/pieces3.rs"),
    include_str!("arch/pieces4.rs"),
    include_str!("arch/pieces5.rs"),
    include_str!("arch/pieces6.rs"),
    include_str!("arch/pieces7.rs"),
    include_str!("arch/pieces8.rs"),
    include_str!("arch/pieces9.rs"),
    include_str!("arch/pieces10.rs"),
    include_str!("arch/pieces11.rs"),
    include_str!("arch/pieces12.rs"),
    include_str!("arch/pieces13.rs"),
    include_str!("arch/pieces14.rs"),
    include_str!("arch/pieces15.rs"),
    include_str!("arch/pieces16.rs"),
    include_str!("arch/pieces17.rs"),
    include_str!("arch/pieces18.rs"),
    include_str!("arch/pieces19.rs"),
    include_str!("arch/pieces20.rs"),
    include_str!("arch/pieces21.rs"),
    include_str!("arch/pieces22.rs"),
    include_str!("arch/pieces23.rs"),
    include_str!("arch/pieces24.rs"),
    include_str!("arch/pieces25.rs"),
    include_str!("arch/pieces26.rs"),
    include_str!("arch/pieces27.rs"),
    include_str!("arch/pieces28.rs"),
    include_str!("arch/pieces29.rs"),
    include_str!("arch/pieces30.rs"),
    include_str!("arch/pieces31.rs"),
    include_str!("arch/pieces32.rs"),
    include_str!("arch/pieces33.rs"),
    include_str!("arch/pieces34.rs"),
];

/// The script's `tip on`: the current browser tile (and the Ruin Area look) shows its tooltip
/// without the pointer on it, for shots.
static FORCE_TIP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn force_tip(on: bool) {
    FORCE_TIP.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn tip_forced() -> bool {
    FORCE_TIP.load(std::sync::atomic::Ordering::Relaxed)
}

/// A one-line description of an architecture piece: the first sentence of the `///` comment
/// on the function its `d!(...)` line builds with (parsed once from the sources).
pub fn arch_desc(name: &str) -> Option<&'static str> {
    static MAP: std::sync::OnceLock<std::collections::HashMap<&'static str, String>> = std::sync::OnceLock::new();
    MAP.get_or_init(desc_table).get(name).map(String::as_str)
}

fn desc_table() -> std::collections::HashMap<&'static str, String> {
    let ident = |c: char| c.is_alphanumeric() || c == '_';
    // function name -> its doc comment
    let mut docs: std::collections::HashMap<&'static str, String> = std::collections::HashMap::new();
    for src in PIECE_SRC {
        let mut doc: Vec<&str> = Vec::new();
        for line in src.lines() {
            let l = line.trim_start();
            if let Some(d) = l.strip_prefix("///") {
                doc.push(d.trim());
                continue;
            }
            if l.starts_with("#[") {
                continue;
            }
            if let Some(i) = l.find("fn ").filter(|&i| !doc.is_empty() && (i == 0 || l.starts_with("pub"))) {
                let name = l[i + 3..].split(|c: char| !ident(c)).next().unwrap_or("");
                if !name.is_empty() {
                    docs.entry(name).or_insert_with(|| doc.join(" "));
                }
            }
            doc.clear();
        }
    }
    let mut out = std::collections::HashMap::new();
    for line in PIECE_SRC[0].lines() {
        let Some(rest) = line.trim_start().strip_prefix("d!(\"") else { continue };
        let Some(def) = rest.split('"').next().and_then(arch::def) else { continue };
        let doc = if let Some(style) = def.name.strip_prefix("Dress: ") {
            Some(format!("Dresses a whole building in the {style} style: trims, furniture, clutter and overgrowth, in one undo step"))
        } else if let Some(theme) = def.name.strip_prefix("Scatter: ") {
            Some(format!("Scatters a {} patch of props and debris round the click", theme.to_lowercase()))
        } else {
            // the build argument follows the auto-height flag: a function, or a closure whose
            // first documented call names it
            let at = [", false, ", ", true, "].iter().filter_map(|k| rest.find(k).map(|i| i + k.len())).min();
            at.and_then(|at| {
                let b = &rest[at..];
                let calls = b.match_indices('(').map(|(i, _)| &b[b[..i].rfind(|c: char| !ident(c)).map_or(0, |j| j + 1)..i]);
                calls.chain([b.trim_end_matches([')', ',', ' '])]).find_map(|id| docs.get(id).cloned())
            })
        };
        if let Some(d) = doc {
            out.insert(def.name, one_line(&d));
        }
    }
    out
}

/// The first sentence of a doc comment, without a leading "Name:" label, capitalised and cut
/// to about 150 characters.
fn one_line(doc: &str) -> String {
    let doc = doc.replace('`', "");
    let s = doc.split(". ").next().unwrap_or(&doc).trim().trim_end_matches('.');
    let s = match s.split_once(": ") {
        Some((head, rest)) if head.split_whitespace().count() <= 4 && !head.contains('(') && !rest.is_empty() => rest,
        _ => s,
    };
    let mut out: String = s.chars().take(150).collect();
    if s.chars().count() > 150 {
        if let Some(i) = out.rfind(' ') {
            out.truncate(i);
        }
        out.push_str("...");
    }
    let mut c = out.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// A browser tile's tooltip: the piece's name, its row, what it is and how it places.
fn tip(ui: &mut egui::Ui, name: &str, row: &str) {
    ui.set_max_width(360.0);
    ui.label(egui::RichText::new(name).strong());
    ui.label(egui::RichText::new(format!("row {row}")).weak().size(11.0));
    if let Some(s) = arch_desc(name) {
        ui.label(s);
    }
    if let Some(d) = arch::def(name) {
        ui.label(egui::RichText::new(format!("How: {}", arch::mode_help(d.mode))).weak().size(12.0));
    }
    ui.label(egui::RichText::new("Click to pick it, then LMB in the world places it").weak().size(11.0));
}

fn tile(ui: &mut egui::Ui, tex: Option<egui::TextureId>, en: &Entry, sel: bool) -> egui::Response {
    tile_sized(ui, tex, en, sel, TILE, true)
}

/// A tile `size` px square, with the short name under it when `label`.
fn tile_sized(ui: &mut egui::Ui, tex: Option<egui::TextureId>, en: &Entry, sel: bool, size: f32, label: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(size, size + if label { 14.0 } else { 0.0 }), egui::Sense::click());
    let img = egui::Rect::from_min_size(rect.min, egui::vec2(size, size));
    let vis = ui.visuals().clone();
    let p = ui.painter().clone();
    p.rect_filled(img, 3.0, vis.extreme_bg_color);
    match tex {
        Some(t) => egui::Image::new(egui::load::SizedTexture::new(t, img.size())).paint_at(ui, img),
        None => {
            let g = p.layout(en.name.to_string(), egui::FontId::proportional(if label { 10.5 } else { 8.5 }), vis.text_color(), size - 4.0);
            p.galley(img.center() - g.size() * 0.5, g, vis.text_color());
        }
    }
    let stroke = if sel {
        egui::Stroke::new(2.0, vis.selection.stroke.color)
    } else if resp.hovered() {
        vis.widgets.hovered.fg_stroke
    } else {
        vis.widgets.noninteractive.bg_stroke
    };
    p.rect_stroke(img, 3.0, stroke, egui::StrokeKind::Inside);
    if label {
        let col = if sel { vis.strong_text_color() } else { vis.text_color() };
        p.text(egui::pos2(rect.center().x, img.max.y + 7.0), egui::Align2::CENTER_CENTER, en.short, egui::FontId::proportional(11.0), col);
    }
    resp.on_hover_text(en.name)
}

/// Thumbnail grid of the architecture row `row` (`cols`: the selected column of each row),
/// with the other architecture rows as tabs above it and the hovered (or selected) piece's
/// name and placement help under it, and a Recent strip of the last placed piece types
/// (`recent`, newest first) on top. Returns the (row, col) clicked.
#[allow(clippy::too_many_arguments)]
/// The mountain parts picker (the MOUNTAIN KIT row): shelf tabs, the picked part large,
/// the shelf's parts as a scrolling grid of swatches, and the environment it weathers in.
/// Returns the (row, entry) clicked.
pub fn rock_grid(ui: &mut egui::Ui, cache: &mut ThumbCache, ctxs: &mut EguiContexts, images: &mut Assets<Image>, cat: &Catalogue, row: usize, cur: &str) -> Option<(usize, usize)> {
    use std::sync::atomic::Ordering;
    let rw = &cat.0[row];
    let shelf = crate::rockkit::cat(cur);
    let mut out = None;
    ui.label(egui::RichText::new("MOUNTAIN PARTS").strong()).on_hover_text("pick a shelf, then a part; click to put it down, or drag a rectangle to build one big piece that size");
    ui.horizontal_wrapped(|ui| {
        for c in crate::rockkit::CATS {
            let n = rw.entries.iter().filter(|en| crate::rockkit::cat(en.name) == c).count();
            let first = rw.entries.iter().position(|en| crate::rockkit::cat(en.name) == c);
            let resp = ui.add_enabled(n > 0, egui::Button::selectable(c == shelf, egui::RichText::new(format!("{c} {n}")).size(11.0)));
            if resp.clicked() {
                out = first.map(|i| (row, i));
            }
        }
    });
    if let Some((i, en)) = rw.entries.iter().enumerate().find(|(_, en)| en.name == cur) {
        let tex = cache.tex(en.name, ctxs, images);
        ui.horizontal(|ui| {
            tile_sized(ui, tex, en, true, 120.0, false);
            ui.vertical(|ui| {
                ui.label(egui::RichText::new(en.name).strong());
                if let Some((w, h, d)) = crate::rockkit::size_of(en.name) {
                    ui.label(format!("{w:.0} x {h:.0} x {d:.0} m at click size"));
                }
                ui.label(format!("weathered: {}", crate::rockkit::env_name()));
                ui.small("drag on the ground: one piece that size");
            });
        });
        let _ = i;
    }
    egui::ScrollArea::vertical().id_salt("rock_parts").max_height(300.0).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            for (i, en) in rw.entries.iter().enumerate() {
                if crate::rockkit::cat(en.name) != shelf {
                    continue;
                }
                let tex = cache.tex(en.name, ctxs, images);
                if tile_sized(ui, tex, en, en.name == cur, 84.0, true).on_hover_text(en.name).clicked() {
                    out = Some((row, i));
                }
            }
        });
    });
    ui.label("ENVIRONMENT (B)");
    ui.horizontal_wrapped(|ui| {
        let now = crate::rockkit::ENV.load(Ordering::Relaxed) as usize % crate::rockkit::ENVS.len();
        for (k, (_, nm)) in crate::rockkit::ENVS.iter().enumerate() {
            let short = nm.split(' ').next().unwrap_or(nm);
            if ui.selectable_label(k == now, short).on_hover_text(*nm).clicked() && k != now {
                crate::rockkit::ENV.store(k as u8, Ordering::Relaxed);
                crate::rockkit::REV.fetch_add(1, Ordering::Relaxed);
            }
        }
        if ui.button("new variation (T)").clicked() {
            crate::rockkit::VAR.fetch_add(1, Ordering::Relaxed);
            crate::rockkit::REV.fetch_add(1, Ordering::Relaxed);
        }
    });
    out
}

pub fn arch_grid(ui: &mut egui::Ui, cache: &mut ThumbCache, ctxs: &mut EguiContexts, images: &mut Assets<Image>, cat: &Catalogue, row: usize, cols: &[usize], recent: &[&'static str]) -> Option<(usize, usize)> {
    let mut pick = None;
    let cur = cols.get(row).copied().unwrap_or(0);
    if !recent.is_empty() {
        ui.label(egui::RichText::new("Recent (click to pick)").weak().size(11.0));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(3.0, 3.0);
            for name in recent {
                let found = cat.0.iter().enumerate().find_map(|(r, rw)| rw.entries.iter().position(|e| e.kind == Kind::Arch && e.name == *name).map(|c| (r, c)));
                let Some((r, c)) = found else { continue };
                let en = &cat.0[r].entries[c];
                let tex = cache.tex(en.name, ctxs, images);
                if tile_sized(ui, tex, en, r == row && c == cur, RECENT_TILE, false).on_hover_ui(|ui| tip(ui, en.name, cat.0[r].label)).clicked() {
                    pick = Some((r, c));
                }
            }
        });
    }
    ui.horizontal_wrapped(|ui| {
        for (r, rw) in cat.0.iter().enumerate() {
            if !rw.entries.first().is_some_and(|e| e.kind == Kind::Arch) {
                continue;
            }
            if ui.selectable_label(r == row, egui::RichText::new(rw.label).size(11.0)).clicked() && r != row {
                pick = Some((r, cols.get(r).copied().unwrap_or(0).min(rw.entries.len() - 1)));
            }
        }
    });
    let Some(rw) = cat.0.get(row) else { return pick };
    let mut hover = None;
    // rows hold up to ~35 pieces: show five rows of tiles and a scrollbar that's always there
    if rw.entries.len() > 20 {
        ui.label(egui::RichText::new(format!("{} pieces - scroll for more", rw.entries.len())).weak().size(12.0));
    }
    egui::ScrollArea::vertical()
        .id_salt("arch_thumbs")
        .max_height(400.0)
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
        .show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
            for (c, en) in rw.entries.iter().enumerate() {
                let tex = cache.tex(en.name, ctxs, images);
                let resp = tile(ui, tex, en, c == cur).on_hover_ui(|ui| tip(ui, en.name, rw.label));
                if c == cur && tip_forced() {
                    resp.show_tooltip_ui(|ui| tip(ui, en.name, rw.label));
                }
                if resp.hovered() {
                    hover = Some(c);
                }
                if resp.clicked() {
                    pick = Some((row, c));
                }
            }
        });
    });
    if let Some(en) = rw.entries.get(hover.unwrap_or(cur)) {
        ui.label(egui::RichText::new(en.name).strong());
        if let Some(s) = arch_desc(en.name) {
            ui.label(egui::RichText::new(s).size(12.0));
        }
        if let Some(d) = arch::def(en.name) {
            ui.label(egui::RichText::new(arch::mode_help(d.mode)).weak().size(12.0));
        }
    }
    pick
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nearly_every_piece_has_a_one_line_description() {
        let missing: Vec<&str> = arch::DEFS.iter().filter(|d| arch_desc(d.name).is_none()).map(|d| d.name).collect();
        assert!(missing.len() * 20 <= arch::DEFS.len(), "{} of {} pieces have no description: {missing:?}", missing.len(), arch::DEFS.len());
        for d in arch::DEFS {
            if let Some(s) = arch_desc(d.name) {
                assert!(s.len() > 8 && s.chars().count() <= 153 && !s.contains("//"), "{}: {s}", d.name);
            }
        }
        assert!(arch_desc("Ballista").is_some_and(|s| s.starts_with("A great crossbow")), "{:?}", arch_desc("Ballista"));
    }

    #[test]
    fn slugs_are_unique_and_file_safe() {
        assert_eq!(slug("Dress: Gothic Castle"), "dress_gothic_castle");
        let mut seen: HashMap<String, &str> = HashMap::new();
        for d in pieces() {
            let s = slug(d.name);
            assert!(!s.is_empty() && s.len() <= 64, "{}: slug {s:?}", d.name);
            assert!(s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'), "{}: slug {s:?}", d.name);
            assert!(!s.starts_with('_') && !s.ends_with('_') && !s.contains("__"), "{}: slug {s:?}", d.name);
            let reserved = matches!(s.as_str(), "con" | "prn" | "aux" | "nul") || (s.len() == 4 && (s.starts_with("com") || s.starts_with("lpt")) && s.as_bytes()[3].is_ascii_digit());
            assert!(!reserved, "{}: slug {s:?} is a reserved Windows name", d.name);
            if let Some(o) = seen.insert(s.clone(), d.name) {
                panic!("{} and {o} share the slug {s}", d.name);
            }
        }
        assert!(seen.len() > 100);
    }

    #[test]
    fn every_piece_stages_in_the_studio() {
        let mut bad = Vec::new();
        for (i, d) in pieces().into_iter().enumerate() {
            match stage(d, i as u32) {
                Ok(s) => {
                    if piece_bounds(&arch::build(&s.piece).md, s.view.focus).is_none() {
                        bad.push(format!("{}: empty mesh", d.name));
                    }
                }
                Err(e) => bad.push(format!("{}: {e}", d.name)),
            }
        }
        assert!(bad.is_empty(), "{} pieces fail in the studio: {bad:?}", bad.len());
    }

    #[test]
    fn framing_fits_the_box_in_the_frame() {
        let (lo, hi) = (Vec3::new(-1.0, 0.0, -0.4), Vec3::new(3.0, 2.5, 0.6));
        for view in [ThumbView::new(Vec3::NEG_Z, 0.42), ThumbView::new(Vec3::X, -0.15)] {
            let (eye, c, sun) = frame(lo, hi, &view);
            let fwd = (c - eye).normalize();
            let right = fwd.cross(Vec3::Y).normalize();
            let up = right.cross(fwd);
            let t = (FOV * 0.5).tan();
            for i in 0..8 {
                let p = Vec3::new([lo.x, hi.x][i & 1], [lo.y, hi.y][(i >> 1) & 1], [lo.z, hi.z][(i >> 2) & 1]) - eye;
                let z = p.dot(fwd);
                assert!(z > 0.0 && (p.dot(right) / z).abs() <= t && (p.dot(up) / z).abs() <= t, "corner {i} out of frame");
            }
            assert!(sun.y < -0.6);
        }
    }
}

#[cfg(test)]
#[path = "arch_audit.rs"]
pub(crate) mod audit;
