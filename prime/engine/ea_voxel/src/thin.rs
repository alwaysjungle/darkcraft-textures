//! Thin wood (planks, posts, boards, beams): any build box thinner than the lattice resolves is kept as an
//! oriented box and drawn as its own crisp mesh instead of being voxelised (design decision, pass 17).
//! Shared by ea_ruin (swamp ruin ops move/rot/char these) and the editor's blueprint stamp.
use crate::{Op, OpKind, Shape, VOX};
use bevy_math::{Quat, Vec2, Vec3};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct Piece { pub c: [f32; 3], pub half: [f32; 3], pub rot: [f32; 4], pub mat: u8,
    /// 0 sound .. 1 rotted through (shading + wood material choice)
    #[serde(default)] pub decay: f32,
    /// soaked (below a waterline at some point) -> waterlogged plank material
    #[serde(default)] pub wet: bool,
    /// broken off and gone (kept for stable indices)
    #[serde(default)] pub gone: bool,
    /// 0 sound .. 1 fully charred
    #[serde(default)] pub burn: f32 }

/// Which wood material a piece draws with. Material ids: Oak "MT11", Wet "MT27" (wood_wet), Rot "MT28" (wood_rot).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Wood { Oak, Wet, Rot, Char }
impl Wood { pub fn id(self) -> &'static str { match self { Wood::Oak => "MT11", Wood::Wet => "MT27", Wood::Rot => "MT28", Wood::Char => "CHAR" } }
    pub const ALL: [Wood; 4] = [Wood::Oak, Wood::Wet, Wood::Rot, Wood::Char]; }

impl Piece {
    pub fn new(c: Vec3, half: Vec3, rot: Quat, mat: u8) -> Piece { Piece { c: c.to_array(), half: half.to_array(), rot: rot.normalize().to_array(), mat, decay: 0.0, wet: false, gone: false, burn: 0.0 } }
    pub fn q(&self) -> Quat { Quat::from_array(self.rot) }
    pub fn centre(&self) -> Vec3 { Vec3::from(self.c) }
    /// local axis k in world space, scaled by its half extent
    pub fn ax(&self, k: usize) -> Vec3 { self.q() * (Vec3::AXES[k] * self.half[k]) }
    pub fn long(&self) -> usize { (0..3).max_by(|a, b| self.half[*a].total_cmp(&self.half[*b])).unwrap() }
    pub fn thin(&self) -> usize { (0..3).min_by(|a, b| self.half[*a].total_cmp(&self.half[*b])).unwrap() }
    /// tall vertical post / stilt
    pub fn is_post(&self) -> bool { let l = self.long(); self.ax(l).normalize().y.abs() > 0.85 && self.half[l] > 2.5 * self.half[(l + 1) % 3].max(self.half[(l + 2) % 3]) }
    /// flat board (thin axis ~ vertical)
    pub fn is_board(&self) -> bool { let t = self.thin(); self.ax(t).normalize().y.abs() > 0.8 }
    pub fn corners(&self) -> [Vec3; 8] { let c = self.centre(); let (a, b, d) = (self.ax(0), self.ax(1), self.ax(2));
        std::array::from_fn(|i| c + a * if i & 1 == 0 { -1.0 } else { 1.0 } + b * if i & 2 == 0 { -1.0 } else { 1.0 } + d * if i & 4 == 0 { -1.0 } else { 1.0 }) }
    pub fn min_y(&self) -> f32 { self.corners().iter().fold(f32::MAX, |m, p| m.min(p.y)) }
    pub fn max_y(&self) -> f32 { self.corners().iter().fold(f32::MIN, |m, p| m.max(p.y)) }
    /// signed distance from p to the box
    pub fn sd(&self, p: Vec3) -> f32 { let q = self.q().inverse() * (p - self.centre()); let d = q.abs() - Vec3::from(self.half);
        d.max(Vec3::ZERO).length() + d.max_element().min(0.0) }
    pub fn rotate_about(&mut self, pivot: Vec3, q: Quat) { self.c = (pivot + q * (self.centre() - pivot)).to_array(); self.rot = (q * self.q()).normalize().to_array(); }
    /// material bucket: char > rot > wet > oak
    pub fn wood(&self) -> Wood { if self.burn > 0.45 { Wood::Char } else if self.decay > 0.55 { Wood::Rot } else if self.wet { Wood::Wet } else { Wood::Oak } }
}

/// true when an Add/build op is thin wood that should be a [`Piece`] (Box or Obb with some half < VOX*0.45)
pub fn is_thin(o: &Op) -> bool { as_piece(o).is_some() }
pub fn as_piece(o: &Op) -> Option<Piece> {
    if !o.build || !matches!(o.kind, OpKind::Add) { return None; }
    let thin = |h: &[f32; 3]| h.iter().cloned().fold(f32::MAX, f32::min) < VOX * 0.45;
    match &o.shape {
        Shape::Box { c, half, rot_y } if thin(half) => Some(Piece::new(Vec3::from(*c), Vec3::from(*half), Quat::from_rotation_y(rot_y.to_radians()), o.mat)),
        Shape::Obb { c, half, rot } if thin(half) => Some(Piece::new(Vec3::from(*c), Vec3::from(*half), Quat::from_array(*rot), o.mat)),
        _ => None }
}
/// Split ops into (voxel ops, thin pieces).
pub fn split_thin(ops: Vec<Op>) -> (Vec<Op>, Vec<Piece>) {
    let mut keep = vec![]; let mut out = vec![];
    for o in ops { match as_piece(&o) { Some(p) => out.push(p), None => keep.push(o) } }
    (keep, out)
}
pub type PDiff = Vec<(u32, Piece, Piece)>;
pub fn diff(old: &[Piece], new: &[Piece]) -> PDiff { old.iter().zip(new).enumerate().filter(|(_, (a, b))| a != b).map(|(i, (a, b))| (i as u32, *a, *b)).collect() }

/// Plain CPU box mesh of one piece, faces subdivided every ~`step` m (for per-vertex tint / shells), UVs run
/// along the board's long axis. Outward winding. Returns (pos, nrm, uv, idx) appended to the given buffers.
#[derive(Default, Clone, Debug)]
pub struct ThinMesh { pub pos: Vec<[f32; 3]>, pub nrm: Vec<[f32; 3]>, pub uv: Vec<[f32; 2]>, pub idx: Vec<u32> }
impl ThinMesh {
    pub fn push(&mut self, p: &Piece, step: f32) {
        let (q, h, ctr) = (p.q(), Vec3::from(p.half), p.centre());
        for f in 0..6 { let k = f / 2; let sg = if f % 2 == 0 { 1.0 } else { -1.0 }; let (u, v) = ((k + 1) % 3, (k + 2) % 3);
            let (nu, nv) = (((h[u] * 2.0 / step).ceil() as usize).clamp(1, 40), ((h[v] * 2.0 / step).ceil() as usize).clamp(1, 40));
            let nrm = q * (Vec3::AXES[k] * sg); let b = self.pos.len() as u32;
            for j in 0..=nv { for i in 0..=nu { let (s, t) = (i as f32 / nu as f32 * 2.0 - 1.0, j as f32 / nv as f32 * 2.0 - 1.0);
                let mut l = Vec3::ZERO; l[k] = h[k] * sg; l[u] = h[u] * s; l[v] = h[v] * t;
                let uv = Vec2::new(l[u] * 0.45, l[v] * 0.45); let uv = if h[u] >= h[v] { uv } else { Vec2::new(uv.y, uv.x) };
                self.pos.push((ctr + q * l).to_array()); self.nrm.push(nrm.to_array()); self.uv.push(uv.to_array()); } }
            for j in 0..nv { for i in 0..nu { let i0 = b + (j * (nu + 1) + i) as u32; let (i1, i2, i3) = (i0 + 1, i0 + (nu + 1) as u32, i0 + (nu + 2) as u32);
                let pp = |x: u32| Vec3::from(self.pos[x as usize]);
                let ok = (pp(i1) - pp(i0)).cross(pp(i3) - pp(i0)).dot(nrm) >= 0.0;
                if ok { self.idx.extend([i0, i1, i3, i0, i3, i2]); } else { self.idx.extend([i0, i3, i1, i0, i2, i3]); } } } }
    }
}
/// One mesh per wood material for a set of pieces (gone ones skipped) — what a stamp needs to draw crisp boards.
pub fn meshes_by_wood(ps: &[Piece], step: f32) -> Vec<(Wood, ThinMesh)> {
    Wood::ALL.iter().filter_map(|w| { let mut m = ThinMesh::default(); for p in ps.iter().filter(|p| !p.gone && p.wood() == *w) { m.push(p, step); } (!m.idx.is_empty()).then_some((*w, m)) }).collect()
}
