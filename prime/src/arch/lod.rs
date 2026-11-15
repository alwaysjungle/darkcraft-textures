//! Two-level LOD for heavy architecture pieces. A piece whose full mesh has more than
//! `Lod::tris` triangles also builds at `Lod::detail` (`build_detail`: fewer sides on every
//! lathe, tube, pipe, torus and chain link, `Mb::seg`) and spawns both meshes as children of
//! its entity, which keeps the bounds, colliders, floors, lights and fog. The full mesh draws
//! up to the switch distance from the camera and the far mesh beyond, crossfaded over `FADE`
//! m either side by the screen-door dither of Bevy's `VisibilityRange` (`voxel.wesl` runs it
//! like StandardMaterial does). The switch distance grows with the far mesh's chord error, so
//! its facets stay under about `Lod::err` radians on screen.
//!
//! The GPU dither measures from the mesh origin, so both child meshes are recentred on the
//! bounds centre (the CPU cull measures from the same point: `use_aabb` off). Pieces without
//! a far mesh keep their world-space mesh on the piece entity, which is why their size-based
//! draw distance (`batch::draw_range`) is abrupt.
//!
//! - `WP_ARCHLOD=0` turns it off; `--thumbs` runs without it. `WP_ARCHLOD_TRIS`, `_DETAIL`,
//!   `_NEAR` and `_ERR` override the defaults (perf A/B captures).
//! - glTF export, thumbnails and blueprints build the full mesh (`arch::build`) only.
//! - Batching (`WP_BATCH=1`) leaves pieces with a far mesh out of the cell batches: a batch
//!   draws its full geometry at every distance, so those pieces keep their own LOD meshes.
use super::{build_detail, to_mesh, Piece};
use crate::mesher::MeshData;
use crate::vmat::VoxelMaterial;
use bevy::camera::visibility::VisibilityRange;
use bevy::prelude::*;

/// Default crossfade either side of the switch distance (m).
pub const FADE: f32 = 2.0;

#[derive(Resource, Clone, Copy, Debug)]
pub struct Lod {
    pub on: bool,
    /// pieces with more triangles than this get a far mesh
    pub tris: usize,
    /// segment detail of the far mesh (`Mb::detail`)
    pub detail: f32,
    /// nearest switch distance (m, camera to the bounds centre, before half the piece's size)
    pub near: f32,
    /// largest chord error (radians on screen) the far mesh may show: big round shapes switch later
    pub err: f32,
    /// crossfade (m) either side of the switch distance; 0 = abrupt (no dither pipeline)
    pub fade: f32,
}

impl Default for Lod {
    fn default() -> Self {
        Lod { on: true, tris: 800, detail: 0.35, near: 30.0, err: 0.002, fade: FADE }
    }
}

impl Lod {
    pub fn from_env() -> Self {
        let d = Lod::default();
        let num = |k: &str, v: f32| std::env::var(k).ok().and_then(|s| s.trim().parse::<f32>().ok()).unwrap_or(v);
        Lod {
            on: !std::env::args().any(|a| a == "--thumbs") && std::env::var("WP_ARCHLOD").map(|v| v.trim() != "0").unwrap_or(true),
            tris: num("WP_ARCHLOD_TRIS", d.tris as f32) as usize,
            detail: num("WP_ARCHLOD_DETAIL", d.detail).clamp(0.05, 1.0),
            near: num("WP_ARCHLOD_NEAR", d.near),
            err: num("WP_ARCHLOD_ERR", d.err).max(1e-4),
            fade: num("WP_ARCHLOD_FADE", d.fade).max(0.0),
        }
    }

    /// Camera distance (m, to the bounds centre) where the far mesh takes over: `near`, or
    /// further while its chord error `err_m` (m) would show, plus half the piece's largest
    /// extent; in 2 m steps (Bevy keeps a GPU slot for every distinct range).
    pub fn switch(&self, lo: Vec3, hi: Vec3, err_m: f32) -> f32 {
        let s = self.near.max(err_m / self.err) + 0.5 * (hi - lo).max_element();
        (s / 2.0).ceil() * 2.0
    }

    /// The far mesh of a heavy piece and its chord error (m). `None` with LOD off, for light
    /// pieces, for small ones whose draw distance ends before the far mesh would show, and
    /// when the far build saves under a quarter of the triangles.
    pub fn far_mesh(&self, p: &Piece, full: &MeshData, lo: Vec3, hi: Vec3) -> Option<(MeshData, f32)> {
        if !self.on || full.idx.len() / 3 <= self.tris {
            return None;
        }
        let m = build_detail(p, self.detail);
        let s = self.switch(lo, hi, m.lod_err);
        if super::batch::draw_range(lo, hi).is_some_and(|r| r.end_margin.start < s + 10.0) {
            return None;
        }
        (!m.md.idx.is_empty() && m.md.idx.len() * 4 < full.idx.len() * 3).then_some((m.md, m.lod_err))
    }
}

/// A piece's LOD mesh child (`far`: the reduced mesh, else the full one).
#[derive(Component)]
pub struct PieceLod {
    pub far: bool,
}

type Kid = (Mesh3d, MeshMaterial3d<VoxelMaterial>, Transform, VisibilityRange, PieceLod);

/// The near (full) and far mesh children of a piece, recentred on its bounds centre.
pub fn children(world: &mut World, near: MeshData, far: MeshData, err_m: f32, lo: Vec3, hi: Vec3, mat: &Handle<VoxelMaterial>) -> Vec<Kid> {
    let l = world.get_resource::<Lod>().copied().unwrap_or_default();
    let s = l.switch(lo, hi, err_m);
    // the far mesh still hides at the piece's size-based draw distance (with culling on)
    let cull = world.get_resource::<super::batch::Batcher>().is_some_and(|b| b.cull) && std::env::var("WP_PIECECULL").map(|v| v != "0").unwrap_or(true);
    let end = if cull { super::batch::draw_range(lo, hi) } else { None }.map_or(1.0e7..1.0e7, |r| r.end_margin);
    let ranges = [
        VisibilityRange { start_margin: 0.0..0.0, end_margin: s - l.fade..s + l.fade, use_aabb: false },
        VisibilityRange { start_margin: s - l.fade..s + l.fade, end_margin: end, use_aabb: false },
    ];
    let c = (lo + hi) * 0.5;
    let mut meshes = world.resource_mut::<Assets<Mesh>>();
    [near, far]
        .into_iter()
        .zip(ranges)
        .enumerate()
        .map(|(k, (mut md, r))| {
            for q in &mut md.pos {
                *q = (Vec3::from(*q) - c).into();
            }
            (Mesh3d(meshes.add(to_mesh(md))), MeshMaterial3d(mat.clone()), Transform::from_translation(c), r, PieceLod { far: k == 1 })
        })
        .collect()
}

/// Largest shift of a bounds face between two meshes, as a fraction of the full mesh's
/// extent on that axis (a thin axis counts as at least a twentieth of the largest one).
#[cfg(test)]
pub(crate) fn bounds_drift(full: &MeshData, far: &MeshData) -> f32 {
    let (a0, a1) = super::bounds(full);
    let (b0, b1) = super::bounds(far);
    let e = (a1 - a0).max(Vec3::splat((a1 - a0).max_element() * 0.05)).max(Vec3::splat(1e-4));
    ((b0 - a0).abs().max((b1 - a1).abs()) / e).max_element()
}

#[cfg(test)]
mod tests {
    use super::super::{build, def, Mode};
    use super::*;

    fn piece(name: &str) -> Piece {
        let d = def(name).unwrap_or_else(|| panic!("no piece {name}"));
        let mut p = Piece { id: 1, def: d.name, seed: 7, scale: 1.0, h: 4.0, w: 1.0, yaw: 0.3, nrm: Vec3::Z, dir: Vec3::X, ..default() };
        p.pts = if matches!(d.mode, Mode::Top) {
            p.closed = true;
            vec![Vec3::ZERO, Vec3::new(5.0, 0.0, 0.0), Vec3::new(5.0, 0.0, 4.0), Vec3::new(0.0, 0.0, 4.0)]
        } else {
            vec![Vec3::ZERO]
        };
        p
    }

    /// Lathe-heavy pieces: the far mesh saves at least a quarter of the triangles (what
    /// `far_mesh` asks), keeps the bounds within 5 % and has a chord error (the full mesh none).
    #[test]
    fn far_meshes_are_light_and_keep_their_bounds() {
        let l = Lod::default();
        let mut bad = Vec::new();
        for name in ["Column", "Ribbed Dome", "Colossal Statue", "Chandelier"] {
            let p = piece(name);
            let full = build(&p);
            let far = build_detail(&p, l.detail);
            let (nf, nr) = (full.md.idx.len() / 3, far.md.idx.len() / 3);
            let drift = bounds_drift(&full.md, &far.md);
            eprintln!("lod: {name:<16} {nf:>6} -> {nr:>6} tris ({:.0} %), drift {:.1} %, chord err {:.3} m, switch {} m", 100.0 * nr as f32 / nf as f32, drift * 100.0, far.lod_err, l.switch(super::super::bounds(&full.md).0, super::super::bounds(&full.md).1, far.lod_err));
            if nr * 4 >= nf * 3 || drift >= 0.05 || full.lod_err != 0.0 || far.lod_err <= 0.0 {
                bad.push(name);
            }
        }
        assert!(bad.is_empty(), "{bad:?}");
    }

    /// Switch distance: `near` plus half the size, later for a coarse far mesh, in 2 m steps.
    #[test]
    fn switch_distance_grows_with_size_and_error() {
        let l = Lod::default();
        let s = |e: f32, err: f32| l.switch(Vec3::ZERO, Vec3::splat(e), err);
        assert_eq!(s(1.0, 0.0), 32.0);
        assert_eq!(s(12.0, 0.0), 36.0);
        assert!(s(1.0, 0.2) >= 100.0);
        assert_eq!(s(3.3, 0.01) % 2.0, 0.0);
    }
}

// ---- N-level LOD (craft pieces, arch/craft; craft round C1). The two-level path above keeps the
// existing arch pieces exactly as they were (G4); craft pieces build 4 levels plus an impostor.

/// Pixels per radian of the reference view (1080 rows over a 60 degree vertical field of view).
pub const PX_PER_RAD: f32 = 935.3;
/// Largest on-screen facet error (px) a level may show where it draws.
pub const MAX_PX: f32 = 0.5;

/// Distance (m, camera to the bounds centre) from which a level with facet error `err_m` (m,
/// against LOD0) stays under `MAX_PX` on screen, plus the bounding radius (a surface point can be
/// that much nearer); stepped (Bevy keeps a GPU slot per distinct range).
pub fn switch_px(err_m: f32, radius: f32) -> f32 {
    let s = err_m.max(0.0) * PX_PER_RAD / MAX_PX + radius;
    let q = if s < 8.0 { 0.25 } else if s < 64.0 { 1.0 } else { 4.0 };
    (s / q).ceil() * q
}

/// Distance (m) at which something `size` m across spans `px` pixels.
pub fn size_px(size: f32, px: f32) -> f32 {
    size * PX_PER_RAD / px.max(0.1)
}

/// Crossfade (m) either side of a switch at `s` m.
pub fn fade_at(s: f32) -> f32 {
    (0.12 * s).clamp(0.05, FADE)
}

/// The visibility ranges of N levels: level k draws from `switch[k - 1]` (level 0 from 0) to
/// `switch[k]` (the last to `end`), crossfaded `fade_at` either side; the switches are pushed
/// apart so the fades never overlap.
pub fn ranges_n(switch: &[f32], end: f32) -> Vec<VisibilityRange> {
    let mut s: Vec<f32> = Vec::with_capacity(switch.len());
    let mut last = 0.0f32;
    for &x in switch {
        let v = x.max((last + 0.05) / 0.88);
        s.push(v);
        last = v + fade_at(v);
    }
    let fr = |x: f32| x - fade_at(x)..x + fade_at(x);
    (0..=s.len())
        .map(|k| {
            let start = if k == 0 { 0.0..0.0 } else { fr(s[k - 1]) };
            let end_m = if k < s.len() {
                fr(s[k])
            } else {
                let e = end.max(start.end + 1.0);
                e..e + 1.0
            };
            VisibilityRange { start_margin: start, end_margin: end_m, use_aabb: false }
        })
        .collect()
}

#[cfg(test)]
mod n_level_tests {
    use super::*;

    /// Consecutive levels meet in one crossfade, the fades never overlap, the switch follows
    /// the half-pixel facet rule.
    #[test]
    fn n_level_ranges_meet_and_increase() {
        let r = ranges_n(&[1.0, 1.0, 6.0], 500.0);
        assert_eq!(r.len(), 4);
        for k in 1..r.len() {
            assert_eq!(r[k].start_margin, r[k - 1].end_margin);
            assert!(r[k].start_margin.start >= r[k - 1].start_margin.end);
        }
        let s = switch_px(0.001, 0.0);
        assert!((1.8..=2.0).contains(&s), "{s}");
    }
}

/// A range drawn from the camera out to `end` m, fading over its last quarter (instanced micro
/// detail such as craft fibre tufts).
pub fn near_range(end: f32) -> VisibilityRange {
    VisibilityRange { start_margin: 0.0..0.0, end_margin: (0.75 * end)..end, use_aabb: false }
}
