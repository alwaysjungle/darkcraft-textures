//! Shared resources and components.

use crate::player::Move;
use crate::stamp::{Entry, Kind, Row, Shape};
use crate::voxel;
use bevy::prelude::*;
use std::collections::HashMap;

#[derive(Resource)]
pub struct Vw(pub voxel::World);

#[derive(Resource)]
pub struct Field(pub crate::worldgen::Heightfield);

#[derive(Resource)]
pub struct Wtr(pub crate::water::Water);

#[derive(Resource, Default)]
pub struct WaterEnts(pub HashMap<IVec3, Entity>);

#[derive(Resource)]
pub struct Catalogue(pub Vec<Row>);

#[derive(Resource, Default)]
pub struct ChunkEnts(pub HashMap<IVec3, [Option<Entity>; 4]>);

/// A click-and-drag placement in progress: stamps tile the dragged region from `a0`.
#[derive(Clone, Copy, PartialEq)]
pub struct Drag {
    pub a0: IVec3,
    pub a1: IVec3,
    pub remove: bool,
    /// extra stamp rows added upward with the wheel (walls)
    pub layers: i32,
    pub shape: Shape,
    pub size: i32,
    /// extra voxels of height pulled up with Shift (blocks, floors, rocks)
    pub lift: i32,
    /// what the preview ghost shows now (end, layers, rot, paint, lift)
    pub shown: Option<(IVec3, i32, u8, bool, i32, u64)>,
    /// too many voxels for a ghost mesh: preview as a box outline
    pub big: bool,
}

#[derive(Resource, Default)]
pub struct History {
    pub undo: Vec<Step>,
    pub redo: Vec<Step>,
    /// last number handed to a step
    pub next_id: u32,
}

/// One undoable step: voxel changes plus any props it spawned (kind, position, yaw), with
/// the number, label, note and status the Changes panel shows.
#[derive(Default)]
pub struct Step {
    pub edit: crate::stamp::Edit,
    pub props: Vec<(u8, bevy::math::Vec3, f32)>,
    /// ruin overlay changes (moss, soot, stains, damage per voxel: old/new; decals added)
    pub overlay: crate::overlay::ODiff,
    /// architecture details this step placed / removed
    pub arch: Vec<crate::arch::Piece>,
    pub arch_del: Vec<crate::arch::Piece>,
    /// panel number (0 until `panel::number_steps` assigns one)
    pub id: u32,
    pub label: String,
    /// note for an AI fix pass ("collapsed chapel, more rubble")
    pub note: String,
    pub done: bool,
    /// craft terrain data changes (paint, decay, settings, pieces: mesher/craft)
    pub craft: Option<crate::mesher::craft::Diff>,
}

impl Step {
    pub fn labeled(edit: crate::stamp::Edit, label: impl Into<String>) -> Step {
        Step { edit, label: label.into(), ..Default::default() }
    }

    /// Middle of what the step touched (metres), for "go".
    pub fn center(&self) -> Option<Vec3> {
        let n = self.edit.len() + self.props.len();
        if n == 0 {
            if let Some(p) = self.arch.first().or(self.arch_del.first()) {
                return Some(p.pts.iter().sum::<Vec3>() / p.pts.len().max(1) as f32);
            }
            return self.overlay.center();
        }
        let s = self.edit.iter().map(|(p, _)| (p.as_vec3() + 0.5) * crate::voxel::VOXEL).sum::<Vec3>() + self.props.iter().map(|p| p.1).sum::<Vec3>();
        Some(s / n as f32)
    }
}

impl From<crate::stamp::Edit> for Step {
    fn from(edit: crate::stamp::Edit) -> Self {
        Step { edit, ..Default::default() }
    }
}

/// Mouse-wheel notches this frame (accumulated across smooth/pixel scrolling).
#[derive(Resource, Default)]
pub struct Wheel {
    pub acc: f32,
    pub steps: i32,
}

#[derive(Resource)]
pub struct Tool {
    pub row: usize,
    pub col: Vec<usize>,
    pub rot: u8,
    pub mat_i: [usize; 5],
    pub path_start: Option<Vec3>,
    pub snap: bool,
    pub paint: bool,
    /// paint mode's texture: a layer of the texture library (textures.rs, the palette); the
    /// first P takes the voxel stamp's material, later ones keep the last pick
    pub tex: u8,
    pub tex_seeded: bool,
    /// the voxel drag just let go: typed sizes + Enter resize it (vcb.rs)
    pub last_drag: Option<crate::vcb::LastDrag>,
    pub shift: i32,
    pub first_person: bool,
    pub picker: bool,
    /// the HAND (V / Esc): LMB selects and moves pieces and boxes blocks, never builds
    pub hand: bool,
    /// the hand's G cut an area the Paste tool now holds: Esc / RMB put it back (the cut undone)
    pub area_move: bool,
    /// T on the hand's box: a scale in progress (factor, the typed digits)
    pub scaling: Option<(f32, String)>,
    /// P with the hand out: SketchUp's Push/Pull - a press on a block face drags its flat
    /// region out or in; P again, Esc or V leave it (P without the hand is still paint)
    pub push: bool,
    /// a push / pull in progress (see `PushPull`)
    pub pushing: Option<PushPull>,
    /// the hand's Ctrl+D on a box: the Paste tool holds a copy of it (nothing was cut)
    pub area_copy: bool,
    /// a box copy just put down: x5 / /5 + Enter make an array of it (see `AreaArr`)
    pub arr: Option<AreaArr>,
    pub show_ui: bool,
    /// SketchUp-style pointer mode (F3): no avatar, a free mouse pointer every tool aims with,
    /// middle-drag orbit, Shift+middle-drag pan, wheel zoom
    pub pointer: bool,
    /// the pointer's ray direction this frame (pointer mode only; tools fall back to the view)
    pub aim: Option<Vec3>,
    pub sky_mode: bool,
    pub map_mode: bool,
    pub map_center: Vec2,
    pub map_height: f32,
    pub next_repeat: f32,
    /// click-and-drag placement in progress
    pub drag: Option<Drag>,
    /// sculpt brush radius (m) and strength (0..1)
    pub brush_r: f32,
    pub brush_s: f32,
    /// brush stroke in progress: (Flatten plane y, Swap source material)
    pub stroke: Option<(f32, u8)>,
    pub msg: String,
}

/// How far one Push/Pull reaches (voxels each way).
pub const PUSH_MAX: i32 = 64;

/// P with the hand out, pressed on a block face: SketchUp's Push/Pull in progress.
#[derive(Clone, Debug)]
pub struct PushPull {
    /// the face's flat region: connected solid voxels whose `n` side is open, in one plane
    /// (`stamp::face_region`, at most `stamp::FACE_CAP`)
    pub faces: Vec<IVec3>,
    /// the face's outward normal (one axis)
    pub n: IVec3,
    /// where the press met the face (metres): the drag is measured along `n` from here
    pub p0: Vec3,
    /// the faces' voxel bounds (the preview box)
    pub lo: IVec3,
    pub hi: IVec3,
    /// the dragged distance now, in voxels (+ out, - in)
    pub k: i32,
    /// a typed distance in metres (digits, `.`, a leading `-`), and the way it goes: the
    /// drag's way when the first key was typed (out with no drag yet)
    pub typed: String,
    pub tdir: i32,
    /// LMB still down since the press: letting go applies a dragged distance
    pub held: bool,
    /// cells in the ghost now, and the ghost's low corner (voxels)
    pub shown: usize,
    pub o: IVec3,
}

impl PushPull {
    /// The distance Enter applies (voxels): a typed one goes the way the drag went when typing
    /// began (out with no drag; `-` flips it), else the drag's own.
    pub fn dist(&self) -> i32 {
        let dir = if self.tdir < 0 { -1 } else { 1 };
        self.typed.parse::<f32>().ok().map(|m| ((m / crate::voxel::VOXEL).round() as i32 * dir).clamp(-PUSH_MAX, PUSH_MAX)).unwrap_or(self.k)
    }
}

/// A box copy just put down by the hand (Ctrl on the move's click, or Ctrl+D): x5 + Enter
/// makes 5 copies in all at the same offset, /5 five evenly from the original up to the copy.
#[derive(Clone, Debug)]
pub struct AreaArr {
    /// the original box's low corner and the copy's anchor (voxels)
    pub from: IVec3,
    pub to: IVec3,
    pub rot: u8,
    pub mirror: bool,
    pub typed: String,
}

pub fn kind_i(k: Kind) -> usize {
    match k {
        Kind::Build => 0,
        Kind::Roof => 1,
        Kind::Terrain | Kind::Brush => 2,
        Kind::Water => 3,
        Kind::Path => 4,
        Kind::Select | Kind::Paste | Kind::Kit | Kind::Gen | Kind::Prefab | Kind::Light | Kind::Marker | Kind::Prop | Kind::Fog | Kind::Ruin | Kind::Arch => 0,
    }
}

pub fn kind_mats(k: Kind) -> &'static [u8] {
    match k {
        Kind::Build => &[11, 10, 12, 19, 15, 16, 14, 13],
        Kind::Roof => &[17, 18, 14, 13],
        Kind::Terrain | Kind::Brush => &[1, 2, 3, 7, 4, 5, 8, 6],
        Kind::Water => &[9],
        Kind::Path => &[11, 10, 12, 19, 15, 16],
        Kind::Select | Kind::Paste | Kind::Kit | Kind::Gen | Kind::Prefab | Kind::Light | Kind::Marker | Kind::Prop | Kind::Fog | Kind::Ruin | Kind::Arch => &[11],
    }
}

impl Tool {
    pub fn entry<'a>(&self, cat: &'a Catalogue) -> &'a Entry {
        let row = &cat.0[self.row];
        &row.entries[self.col[self.row].min(row.entries.len() - 1)]
    }
    pub fn material(&self, e: &Entry) -> u8 {
        let m = kind_mats(e.kind);
        m[self.mat_i[kind_i(e.kind)] % m.len()]
    }
}

#[derive(Component)]
pub struct Player {
    pub vel: Vec3,
    pub mode: Move,
    pub body_yaw: f32,
}

#[derive(Component)]
pub struct CamRig {
    pub yaw: f32,
    pub pitch: f32,
    pub dist: f32,
}

/// Static 1.8 m human reference figure for judging the scale of spaces.
#[derive(Component)]
pub struct Pawn;

#[derive(Component)]
pub struct Ghost {
    pub key: (Shape, i32, u8),
}

/// Clipboard blueprint, selection box and paste state.
#[derive(Resource, Default)]
pub struct Clip {
    pub bp: Option<crate::blueprint::Blueprint>,
    /// architecture details that go with the clipboard blueprint (relative to its box)
    pub arch: Vec<crate::arch::Piece>,
    pub ver: u32,
    pub mirror: bool,
    pub sel_a: Option<IVec3>,
    pub sel: Option<(IVec3, IVec3)>,
    pub lib_i: usize,
    pub kit: String,
    /// the box the clipboard was copied from (low corner): a copy's offset for x5 / /5
    pub src: Option<IVec3>,
    /// mountain parts: the environment/variation revision the preview was built at
    pub rock_rev: u32,
}

/// Top-level UI nodes (hidden for clean screenshots / F1).
#[derive(Component)]
pub struct UiRoot;
