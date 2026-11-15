//! Architecture kit: the detail layer that turns voxel blockouts into FromSoft-grade
//! architecture. Pieces are generated meshes (railings, battlements, mouldings, vaults,
//! columns, arches, statues, lights...) rendered with the voxel building material, so they
//! share the real textures, parallax and lighting of the walls they dress.
//!
//! Placement is smart: trims follow a wall all round a room (stopping at doorways), parapets
//! follow a wall-top or tower-top outline, ceilings fill the room under them, arches and
//! frames fit the opening beside the cursor, quoins climb the nearest outside corner, fences
//! and walls follow the ground, balustrades run straight between two points (stairs).

pub mod batch;
pub mod lod;
pub mod craft;
pub mod sky_refresh;
pub mod demo;
pub mod dress;
pub mod mesh;
pub mod pieces;
pub mod round;
pub mod roofs;
pub mod pieces2;
pub mod pieces3;
pub mod pieces4;
pub mod pieces5;
pub mod pieces6;
pub mod pieces7;
pub mod pieces8;
pub mod pieces9;
pub mod scatter;
pub mod pieces10;
pub mod pieces11;
pub mod pieces12;
pub mod pieces13;
pub mod pieces14;
pub mod pieces15;
pub mod pieces16;
pub mod pieces17;
pub mod pieces18;
pub mod pieces19;
pub mod pieces20;
pub mod pieces21;
pub mod pieces22;
pub mod pieces23;
pub mod pieces24;
pub mod pieces25;
pub mod pieces26;
pub mod pieces27;
pub mod pieces28;
pub mod pieces29;
pub mod pieces30;
pub mod pieces31;
pub mod pieces32;
pub mod pieces33;
pub mod pieces34;
pub mod royal;
pub mod trace;

use crate::state::{History, Step};
use crate::vmat::VoxelMaterial;
use crate::voxel::{World as VWorld, VOXEL};
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use mesh::Mb;
use pieces::*;
use pieces2::*;
use pieces3::*;
use pieces4::*;
use pieces5::*;
use pieces6::*;
use pieces7::*;
use pieces8::*;
use pieces9::*;
use pieces10::*;
use pieces11::*;
use pieces12::*;
use pieces13::*;
use pieces14::*;
use pieces15::*;
use pieces16::*;
use pieces17::*;
use pieces18::*;
use pieces19::*;
use pieces20::*;
use pieces21::*;
use pieces22::*;
use pieces23::*;
use pieces24::*;
use pieces25::*;
use pieces26::*;
use pieces27::*;
use pieces28::*;
use pieces29::*;
use pieces30::*;
use pieces31::*;
use pieces32::*;
use pieces33::*;
use pieces34::*;
use std::sync::atomic::{AtomicU32, Ordering};
use trace::TrimAt;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    /// one click on a floor (columns reach the ceiling when `auto_h`)
    Floor,
    /// one click on a wall face (`auto_h`: spans the wall floor to top)
    Wall,
    /// one click on a ceiling: hangs down
    Hang,
    /// drag a run; posts every `spacing` metres follow the ground
    Ground,
    /// drag a straight run between the two aimed points (follows stairs)
    Line,
    /// drag a level run at the start height
    Level,
    /// drag a deck between two points; posts reach down to the ground
    Deck,
    /// one click on a wall: follows the wall face round the room
    Trim(TrimAt),
    /// one click on a wall top: follows the wall-top outline
    Top,
    /// one click on a ceiling: fills the room under it
    Room,
    /// one click on a floor: covers the room's floor
    FloorRoom,
    /// one click beside an opening: fits it
    Opening,
    /// one click near an outside corner: climbs it
    Corner,
    /// one click on a building: dresses all of it in a style (many pieces, one undo)
    Structure,
    /// one click on the ground: fills the patch round it with a themed set (one undo)
    Scatter,
}

pub struct Def {
    pub name: &'static str,
    pub short: &'static str,
    pub row: &'static str,
    pub mode: Mode,
    pub mats: &'static [u32],
    pub spacing: f32,
    pub auto_h: bool,
    pub build: fn(&Piece, &mut Mb),
}

/// One placed piece: everything needed to rebuild its mesh (saved with the level).
#[derive(Component, Clone, Debug, Default)]
pub struct Piece {
    pub id: u32,
    pub def: &'static str,
    pub pts: Vec<Vec3>,
    pub closed: bool,
    pub nrm: Vec3,
    pub dir: Vec3,
    pub h: f32,
    pub w: f32,
    pub yaw: f32,
    pub mat: u8,
    pub ruin: f32,
    pub scale: f32,
    pub seed: u32,
    /// foundation depth (m) under a floor piece standing on a slope (0 = none): a stone
    /// plinth from the base down into the ground (see `ground_piece`)
    pub found: f32,
    /// paint mode's texture override (a texture library layer, textures.rs): `layer` shows it
    /// instead of the def's own materials; saved with the level (None = the def's own)
    pub paint: Option<u8>,
}

impl Piece {
    pub fn def(&self) -> &'static Def {
        def(self.def).unwrap_or(&DEFS[0])
    }
    pub fn layer(&self) -> u32 {
        if let Some(l) = self.paint {
            return l as u32;
        }
        let m = self.def().mats;
        m[self.mat as usize % m.len()]
    }
}

/// A collision box of a piece: oriented in the horizontal plane (local z along `yaw`), with a
/// height range.
#[derive(Clone, Copy, Debug)]
pub struct Obb {
    pub c: Vec2,
    /// half size: x across, y along
    pub half: Vec2,
    pub yaw: f32,
    pub y0: f32,
    pub y1: f32,
}

/// The boxes that stop the player walking through a piece.
#[derive(Component, Default)]
pub struct PieceCollider(pub Vec<Obb>);

enum Solid {
    No,
    /// the piece's bounds
    Compact,
    /// a run: per segment (thickness, height); `inset` = centred inside the outline edge
    Run(f32, f32, bool),
    /// just a trunk-sized post at the anchor
    Post(f32),
}

fn solidity(name: &str) -> Solid {
    match name {
        "Iron Spear Fence" => Solid::Run(0.35, 2.0, false),
        "Stone Balustrade" => Solid::Run(0.42, 1.0, false),
        "Iron Railing" => Solid::Run(0.12, 1.05, false),
        "Wooden Fence" => Solid::Run(0.25, 1.2, false),
        "Chain Barrier" => Solid::Run(0.3, 0.9, false),
        "Rope Railing" => Solid::Run(0.15, 1.1, false),
        "Garden Wall" => Solid::Run(0.5, 1.0, false),
        "Wrought Iron Fence" => Solid::Run(0.5, 1.9, false),
        "Hedge" => Solid::Run(1.0, 1.5, false),
        "Wattle Fence" => Solid::Run(0.3, 1.1, false),
        "Choir Stalls" => Solid::Run(1.0, 1.0, false),
        "Furniture Barricade" => Solid::Run(1.4, 1.5, false),
        "Dry-Stone Wall" => Solid::Run(0.6, 0.9, false),
        "Spiked Barricade" => Solid::Run(0.7, 1.4, false),
        "Battlements" | "Ruined Battlements" | "Plain Parapet" | "Ruined Parapet" | "Battlement Run" | "Parapet Run" | "Pierced Parapet" => Solid::Run(0.5, 1.95, true),
        "Dead Tree" => Solid::Post(0.32),
        "Column" | "Gothic Pillar" | "Square Pier" | "Broken Column" | "Hooded Statue" | "Urn" | "Obelisk" | "Wayside Cross" | "Ringed Cross" | "Gravestone"
        | "Wayside Shrine" | "Stone Bench" | "Fountain" | "Lamp Post" | "Brazier" | "Torch Stand" | "Sarcophagus" | "Coffin" | "Altar" | "Lectern" | "Pew"
        | "Candelabrum" | "Throne" | "Mortsafe" | "Market Stall" | "Covered Well" | "Woodpile" | "Barrel" | "Crate" | "Sack Pile" | "Table" | "Chair"
        | "Weapon Rack" | "Signpost" | "Hand Cart" | "Bed" | "Cauldron" | "Masonry Pile" | "Collapsed Wall" | "Lever" | "Pinnacle" | "Campfire"
        | "Twisted Column" | "Kneeling Angel" | "Grave Lantern" | "Votive Rack" | "Stocks" | "Treasure Chest" | "Knight Statue" | "Mausoleum"
        | "Ballista" | "Statue Column" | "Iron Maiden" | "Torture Rack" | "Signal Beacon" | "Fallen Log" | "Tree Stump" | "Colossal Statue"
        | "Covered Wagon" | "Armour Stand" | "Banquet Table" | "Scholar's Desk" | "Pipe Organ" | "Effigy Tomb" | "Pulpit" | "Blacksmith Forge"
        | "Orrery" | "Baldachin" | "Baptismal Font" | "Market Cross" | "Cannon" | "Hay Bales" | "Sundial" | "Horse Trough" | "Milestone"
        | "Execution Block" | "Wine Casks" | "Alchemy Table" | "Reliquary" | "Wardrobe" | "Lantern Pillar" | "Iron Cage" | "Pyre" | "Rowing Boat" | "Dovecote" | "Tent" | "Bell Tent" | "Map Table" | "Globe"
        | "Canopy Bed" | "Bread Oven" | "Grindstone" | "Beehives" => Solid::Compact,
        _ => Solid::No,
    }
}

fn colliders(p: &Piece, lo: Vec3, hi: Vec3) -> Vec<Obb> {
    // pieces whose solid parts aren't their whole bounds
    if p.def == "Triumphal Arch" {
        let q = p.pts[0];
        let rot = Quat::from_rotation_y(p.yaw);
        let s = p.scale;
        return [-1.0f32, 1.0]
            .iter()
            .map(|side| {
                let c = q + rot * Vec3::X * (side * 3.1 * s);
                Obb { c: Vec2::new(c.x, c.z), half: Vec2::new(1.0 * s, 1.7 * s), yaw: p.yaw, y0: q.y - 0.1, y1: q.y + 10.7 * s }
            })
            .collect();
    }
    if p.def == "Temple Rotunda" {
        // the columns and the altar (the steps are floors)
        let (q, s) = (p.pts[0], p.scale);
        let altar = Obb { c: Vec2::new(q.x, q.z), half: Vec2::splat(0.45 * s), yaw: 0.0, y0: q.y + 0.5 * s, y1: q.y + 1.6 * s };
        return pieces34::rotunda_columns(p).into_iter().map(|(c, h)| Obb { c: Vec2::new(c.x, c.z), half: Vec2::splat(0.3 * s), yaw: 0.0, y0: c.y - 0.1, y1: c.y + h }).chain([altar]).collect();
    }
    if p.def == "Standing Stones" {
        // the stones still standing (the fallen ones lie low enough to step over)
        return pieces34::stone_ring(p).iter().filter(|k| !k.fallen).map(|k| Obb { c: Vec2::new(k.base.x, k.base.z), half: Vec2::new(k.w, k.d), yaw: pieces34::ring_stone_yaw(k), y0: k.base.y - 0.7, y1: k.base.y + k.h }).collect();
    }
    if p.def == "Gate Piers" {
        let q = p.pts[0];
        let rot = Quat::from_rotation_y(p.yaw);
        let s = p.scale;
        return [-1.0f32, 1.0]
            .iter()
            .map(|side| {
                let c = q + rot * Vec3::X * (side * (1.8 * s + 0.5 * s));
                Obb { c: Vec2::new(c.x, c.z), half: Vec2::splat(0.62 * s), yaw: p.yaw, y0: q.y - 0.1, y1: q.y + 3.9 * s }
            })
            .collect();
    }
    if (p.def == "Stone Bridge" || p.def == "Aqueduct") && p.pts.len() >= 2 {
        let (a, b) = (p.pts[0], p.pts[1]);
        let Some(s) = segs(&[a, b], false).pop() else { return Vec::new() };
        let hw = 1.6 * p.scale;
        return [-1.0f32, 1.0]
            .iter()
            .map(|side| {
                let mid = (a + b) * 0.5 + s.o * (side * (hw - 0.2));
                Obb { c: Vec2::new(mid.x, mid.z), half: Vec2::new(0.24, s.len * 0.5), yaw: s.hd.x.atan2(s.hd.z), y0: a.y.min(b.y) - 0.1, y1: a.y.max(b.y) + 1.07 }
            })
            .collect();
    }
    if p.def == "Grand Stair" && p.pts.len() >= 2 {
        let (a, b) = (p.pts[0], *p.pts.last().unwrap());
        let Some(s) = segs(&[a, b], false).pop() else { return Vec::new() };
        let off = 1.6 * p.scale + 0.18;
        return [-1.0f32, 1.0]
            .iter()
            .map(|side| {
                let mid = (a + b) * 0.5 + s.o * (side * off);
                Obb { c: Vec2::new(mid.x, mid.z), half: Vec2::new(0.24, s.len * 0.5), yaw: s.hd.x.atan2(s.hd.z), y0: a.y.min(b.y), y1: a.y.max(b.y) + 1.5 }
            })
            .collect();
    }
    if p.def == "Cloister Arcade" && p.pts.len() >= 2 {
        let (a, b) = (p.pts[0], *p.pts.last().unwrap());
        let Some(s) = segs(&[a, b], false).pop() else { return Vec::new() };
        let n = ((s.len / (2.4 * p.scale)).round() as usize).max(1);
        return (0..=n)
            .map(|i| {
                let q = a.lerp(b, i as f32 / n as f32);
                Obb { c: Vec2::new(q.x, q.z), half: Vec2::splat(0.28 * p.scale), yaw: 0.0, y0: q.y, y1: q.y + 2.8 * p.scale }
            })
            .collect();
    }
    if p.def == "Gallows" {
        let q = p.pts[0];
        let rot = Quat::from_rotation_y(p.yaw);
        let s = p.scale;
        let up = q + rot * Vec3::new(-0.9 * s, 0.0, 0.0);
        return vec![Obb { c: Vec2::new(up.x, up.z), half: Vec2::splat(0.12), yaw: 0.0, y0: q.y + 1.4 * s, y1: q.y + 4.0 * s }];
    }
    if p.def == "Ruined Wall" {
        let q = p.pts[0];
        return vec![Obb { c: Vec2::new(q.x, q.z), half: Vec2::new(2.1 * p.scale, 0.3 * p.scale), yaw: p.yaw, y0: q.y - 0.2, y1: q.y + 4.2 * p.scale }];
    }
    match solidity(p.def) {
        Solid::No => Vec::new(),
        Solid::Compact => {
            let c = (lo + hi) * 0.5;
            let h = ((hi - lo) * 0.5 - Vec3::splat(0.04)).max(Vec3::splat(0.05));
            vec![Obb { c: Vec2::new(c.x, c.z), half: Vec2::new(h.x, h.z), yaw: 0.0, y0: lo.y, y1: hi.y }]
        }
        Solid::Post(r) => {
            let q = p.pts[0];
            vec![Obb { c: Vec2::new(q.x, q.z), half: Vec2::splat(r), yaw: 0.0, y0: q.y - 0.5, y1: q.y + 4.0 }]
        }
        Solid::Run(th, h, inset) => segs(&p.pts, p.closed)
            .iter()
            .map(|s| {
                let mid = (s.a + s.b) * 0.5 - if inset { s.o * (th * 0.5) } else { Vec3::ZERO };
                Obb { c: Vec2::new(mid.x, mid.z), half: Vec2::new(th * 0.5, s.len * 0.5), yaw: s.hd.x.atan2(s.hd.z), y0: s.a.y.min(s.b.y) - 0.3, y1: s.a.y.max(s.b.y) + h }
            })
            .collect(),
    }
}

/// Pushes a player box (centre, half size) out of every collider it overlaps, sideways only.
pub fn push_out<'a>(obbs: impl Iterator<Item = &'a Obb>, center: &mut Vec3, half: Vec3) {
    let r = half.x;
    for o in obbs {
        if center.y + half.y < o.y0 || center.y - half.y > o.y1 {
            continue;
        }
        let d = Vec2::new(center.x, center.z) - o.c;
        if d.length_squared() > (o.half.length() + r + 0.5).powi(2) {
            continue;
        }
        let (s, c) = o.yaw.sin_cos();
        let (ax, az) = (Vec2::new(c, -s), Vec2::new(s, c));
        let (lx, lz) = (d.dot(ax), d.dot(az));
        let (px, pz) = (lx - lx.clamp(-o.half.x, o.half.x), lz - lz.clamp(-o.half.y, o.half.y));
        let dist2 = px * px + pz * pz;
        if dist2 >= r * r {
            continue;
        }
        let push = if dist2 > 1e-8 {
            let dd = dist2.sqrt();
            Vec2::new(px, pz) / dd * (r - dd)
        } else {
            let (ex, ez) = (o.half.x - lx.abs(), o.half.y - lz.abs());
            if ex < ez { Vec2::new((ex + r) * lx.signum(), 0.0) } else { Vec2::new(0.0, (ez + r) * lz.signum()) }
        };
        let w = ax * push.x + az * push.y;
        center.x += w.x;
        center.z += w.y;
    }
}

/// A walkable surface of a piece (decks, bridges, balconies, lifts, steps, galleries): a
/// footprint (local z along `yaw`) whose height runs from `ya` at -z to `yb` at +z.
#[derive(Clone, Copy, Debug)]
pub struct Floor {
    pub c: Vec2,
    pub half: Vec2,
    pub yaw: f32,
    pub ya: f32,
    pub yb: f32,
}

/// The surfaces the player can stand on.
#[derive(Component, Default)]
pub struct PieceFloor(pub Vec<Floor>);

fn floor_seg(a: Vec3, b: Vec3, half_w: f32, off: Vec3) -> Option<Floor> {
    let d = Vec3::new(b.x - a.x, 0.0, b.z - a.z);
    let len = d.length();
    if len < 1e-3 {
        return None;
    }
    let m = (a + b) * 0.5 + off;
    Some(Floor { c: Vec2::new(m.x, m.z), half: Vec2::new(half_w, len * 0.5), yaw: d.x.atan2(d.z), ya: a.y, yb: b.y })
}

pub fn floors_of(p: &Piece) -> Vec<Floor> {
    let s = p.scale;
    let up = Vec3::Y;
    if p.pts.is_empty() {
        return Vec::new();
    }
    match p.def {
        "Gable Roof" => roofs::gable_floors(p),
        "Wooden Walkway" if p.pts.len() >= 2 => floor_seg(p.pts[0] + up * 0.07, p.pts[1] + up * 0.07, 0.75, Vec3::ZERO).into_iter().collect(),
        "Rope Bridge" if p.pts.len() >= 2 => {
            let (a, b) = (p.pts[0], *p.pts.last().unwrap());
            let len = Vec3::new(b.x - a.x, 0.0, b.z - a.z).length();
            let pts = mesh::catenary(a + up * 0.08, b + up * 0.08, (len * 0.07).min(2.5), 8);
            pts.windows(2).filter_map(|w| floor_seg(w[0], w[1], 0.62, Vec3::ZERO)).collect()
        }
        "Stone Steps" if p.pts.len() >= 2 => {
            let (a, b) = (p.pts[0], *p.pts.last().unwrap());
            let (lo, hi) = if a.y <= b.y { (a, b) } else { (b, a) };
            floor_seg(lo, hi, 0.85 * s, Vec3::ZERO).into_iter().collect()
        }
        "Balcony" => {
            let q = p.pts[0];
            let fy = (q.y / 0.5).floor() * 0.5;
            let c = Vec3::new(q.x, fy, q.z) + p.nrm * (0.625 * s);
            vec![Floor { c: Vec2::new(c.x, c.z), half: Vec2::new(1.4 * s, 0.625 * s), yaw: p.nrm.x.atan2(p.nrm.z), ya: fy, yb: fy }]
        }
        "Cliff Platform" => {
            let q = p.pts[0];
            let fy = (q.y / 0.5).floor() * 0.5 - 0.005;
            let c = Vec3::new(q.x, fy, q.z) + p.nrm * (1.0 * s);
            vec![Floor { c: Vec2::new(c.x, c.z), half: Vec2::new(1.8 * s, 1.0 * s), yaw: p.nrm.x.atan2(p.nrm.z), ya: fy, yb: fy }]
        }
        "Watch Platform" => {
            let q = p.pts[0];
            let y = q.y + 4.0 * s;
            vec![Floor { c: Vec2::new(q.x, q.z), half: Vec2::splat(1.5 * s), yaw: p.yaw, ya: y, yb: y }]
        }
        "Minstrels' Gallery" => {
            let q = p.pts[0];
            let fy = (q.y / 0.5).floor() * 0.5;
            let c = Vec3::new(q.x, fy, q.z) + p.nrm * (0.8 * s);
            vec![Floor { c: Vec2::new(c.x, c.z), half: Vec2::new(3.0 * s, 0.8 * s), yaw: p.nrm.x.atan2(p.nrm.z), ya: fy, yb: fy }]
        }
        "Temple Rotunda" => {
            // the three round steps as level octagons (two squares a step)
            let (q, s) = (p.pts[0], p.scale);
            (0..3)
                .flat_map(|k| {
                    let r = (4.0 - 0.35 * k as f32) * s * 0.85;
                    let y = q.y + 0.18 * s * (k + 1) as f32;
                    [0.0f32, std::f32::consts::FRAC_PI_4].map(|yw| Floor { c: Vec2::new(q.x, q.z), half: Vec2::splat(r), yaw: p.yaw + yw, ya: y, yb: y })
                })
                .collect()
        }
        "Throne Dais" => {
            // the dais top and its three steps, each a level floor
            let q = p.pts[0];
            let rot = Quat::from_rotation_y(p.yaw);
            (0..3)
                .map(|k| {
                    let inset = 0.4 * k as f32;
                    let c = q - rot * Vec3::Z * (inset * 0.5);
                    let y = q.y + 0.18 * (k + 1) as f32;
                    Floor { c: Vec2::new(c.x, c.z), half: Vec2::new(2.4 * s - inset * 0.5, 1.8 * s - inset * 0.5), yaw: p.yaw, ya: y, yb: y }
                })
                .collect()
        }
        "Juliet Balcony" => {
            let q = p.pts[0];
            let fy = q.y + 0.14;
            let c = q + p.nrm * (0.275 * s);
            vec![Floor { c: Vec2::new(c.x, c.z), half: Vec2::new(0.9 * s, 0.275 * s), yaw: p.nrm.x.atan2(p.nrm.z), ya: fy, yb: fy }]
        }
        "Stone Bridge" | "Aqueduct" if p.pts.len() >= 2 => floor_seg(p.pts[0], p.pts[1], 1.4 * s, Vec3::ZERO).into_iter().collect(),
        "Drawbridge" if p.pts.len() >= 2 => floor_seg(p.pts[0] + up * 0.12, *p.pts.last().unwrap() + up * 0.12, 1.5 * s, Vec3::ZERO).into_iter().collect(),
        "Grand Stair" if p.pts.len() >= 2 => {
            let (a, b) = (p.pts[0], *p.pts.last().unwrap());
            let (lo, hi) = if a.y <= b.y { (a, b) } else { (b, a) };
            floor_seg(lo, hi, 1.6 * s, Vec3::ZERO).into_iter().collect()
        }
        "Gallows" => {
            let q = p.pts[0];
            let rot = Quat::from_rotation_y(p.yaw);
            let ph = q.y + 1.4 * s + 0.06;
            let fz = rot * Vec3::Z;
            let deck = Floor { c: Vec2::new(q.x, q.z), half: Vec2::new(1.55 * s, 1.1 * s), yaw: p.yaw, ya: ph, yb: ph };
            let top = q - fz * (1.2 * s) + up * (1.4 * s);
            let bottom = q - fz * (2.6 * s);
            let mut v = vec![deck];
            v.extend(floor_seg(Vec3::new(bottom.x, q.y, bottom.z), Vec3::new(top.x, ph, top.z), 0.5 * s, Vec3::ZERO));
            v
        }
        "Wooden Ladder" | "Iron Ladder" if p.pts.len() >= 2 => {
            let (b, top) = (p.pts[0], p.pts[1]);
            let n = p.nrm;
            let u = Vec3::new(-n.z, 0.0, n.x);
            let h = (top.y - b.y + 0.9).max(1.0);
            pieces3::ladder_ledges(h)
                .into_iter()
                .map(|y| {
                    let c = pieces3::ledge_centre(b, n, u, y);
                    Floor { c: Vec2::new(c.x, c.z), half: Vec2::new(0.55, 0.55), yaw: n.x.atan2(n.z), ya: c.y, yb: c.y }
                })
                .collect()
        }
        "Lift Platform" => {
            let q = p.pts[0];
            vec![Floor { c: Vec2::new(q.x, q.z), half: Vec2::splat(1.2 * s), yaw: 0.0, ya: q.y, yb: q.y }]
        }
        "Wooden Hoarding" => segs(&p.pts, p.closed).iter().filter_map(|g| floor_seg(g.a - up * 0.165, g.b - up * 0.165, 0.5, g.o * 0.5)).collect(),
        "Scaffolding" if p.pts.len() >= 2 => {
            let (a, b) = (p.pts[0], *p.pts.last().unwrap());
            let Some(g) = segs(&[a, b], false).pop() else { return Vec::new() };
            [1.9f32, 3.8].iter().filter(|d| **d < 4.4 * s - 0.3).filter_map(|d| floor_seg(a + up * (d + 0.025), b + up * (d + 0.025), 0.6, g.o * 0.7)).collect()
        }
        _ => Vec::new(),
    }
}

/// Height of the highest piece floor under the player that their feet can stand on (from
/// half a metre below, for a fall within one frame, to a 0.45 m step up).
pub fn floor_under<'a>(floors: impl Iterator<Item = &'a Floor>, center: Vec3, half: Vec3) -> Option<f32> {
    let feet = center.y - half.y;
    let mut best: Option<f32> = None;
    for f in floors {
        let d = Vec2::new(center.x, center.z) - f.c;
        let (s, c) = f.yaw.sin_cos();
        let (lx, lz) = (d.dot(Vec2::new(c, -s)), d.dot(Vec2::new(s, c)));
        if lx.abs() > f.half.x + half.x * 0.3 || lz.abs() > f.half.y + half.x * 0.3 {
            continue;
        }
        let t = ((lz / f.half.y.max(1e-3)) * 0.5 + 0.5).clamp(0.0, 1.0);
        let top = f.ya + (f.yb - f.ya) * t;
        if top >= feet - 0.5 && top <= feet + 0.45 && best.is_none_or(|b| top > b) {
            best = Some(top);
        }
    }
    best
}

/// World-space bounds of a spawned piece (for picking).
#[derive(Component)]
pub struct PieceBounds(pub Vec3, pub Vec3);

/// The preview mesh entity.
#[derive(Component)]
pub struct ArchGhost;

#[derive(Resource)]
pub struct ArchAssets {
    pub mat: Handle<VoxelMaterial>,
    pub ghost: Handle<Mesh>,
}

/// What the prompt, the crosshair and the help box say for the arch tool this frame
/// (written by `aim`; stale when `at` is old, i.e. nothing is in reach).
#[derive(Clone, Debug, Default)]
pub struct Hint {
    /// what LMB does now ("Place Column"); empty when it can't
    pub lmb: String,
    /// what RMB does now ("Remove Wall Torch")
    pub rmb: String,
    /// the placed piece under the crosshair: what E selects and RMB removes (outlined)
    pub hover: Option<&'static str>,
    /// a held piece snapped to another piece's anchor, run end or corner this frame (which)
    pub snap: Option<&'static str>,
    /// why LMB can't place here (shown under the crosshair, in red)
    pub why: String,
    /// the settings readout under the prompt
    pub info: String,
    /// when `aim` wrote it (seconds)
    pub at: f64,
}

/// Tool settings and drag state.
#[derive(Resource)]
pub struct ArchTool {
    pub mat: u8,
    pub ruin: f32,
    pub scale: f32,
    pub yaw: f32,
    pub seed: u32,
    pub drag: Option<Vec3>,
    pub preview: Option<Piece>,
    key: u64,
    pub last_aim: f64,
    /// a placed piece picked with E for editing (with its bounds)
    pub selected: Option<(Piece, Vec3, Vec3)>,
    /// last footing computed while aiming: (piece key before grounding, base y, foundation)
    ground_cache: Option<(u64, f32, f32)>,
    /// placing a kit dresses it at once (details, rooms, furniture) in the same undo step
    pub auto_dress: bool,
    /// a piece held by G (move) or Ctrl+D (duplicate) until LMB puts it down
    pub moving: Option<Grab>,
    /// Q: a SketchUp-style rotate of the selected piece in progress
    pub rotating: Option<Rotate>,
    /// the last placed piece types, newest first: the browser's Recent strip (not saved)
    pub recent: Vec<&'static str>,
    /// this frame's prompt, failure reason and hover (see `Hint`)
    pub hint: Hint,
    /// drag to move: LMB went down on this outlined piece (id) with this aim, not dragged yet
    pub press: Option<(u32, Vec3)>,
    /// the held piece came from a drag: releasing LMB puts it down
    pub drag_held: bool,
    /// this frame's preview is a placement that fails (drawn red, `BadGhost`)
    pub bad: bool,
    bad_key: u64,
    /// Shift+click (the hand): more selected pieces besides `selected` (with their bounds); a
    /// drag, G, R / Shift+R, Ctrl+D and Del act on them all. Empty whenever `selected` is None.
    pub multi: Vec<(Piece, Vec3, Vec3)>,
    /// a copy just put down (Ctrl on release, Ctrl+D): x5 / /5 + Enter make an array
    pub arr: Option<PieceArr>,
    /// the hand has a box of blocks drawn (main.rs, each frame): G / Del / Ctrl+D are the box's
    pub boxing: bool,
    /// details inside the hand's box, shown as selected (main.rs, each frame)
    pub boxed: usize,
}

/// How many piece types the Recent strip keeps.
pub const RECENT_MAX: usize = 8;

impl Default for ArchTool {
    fn default() -> Self {
        Self { mat: 0, ruin: 0.0, scale: 1.0, yaw: 0.0, seed: 1, drag: None, preview: None, key: 0, last_aim: -1.0, selected: None, ground_cache: None, auto_dress: true, moving: None, rotating: None, recent: Vec::new(), hint: Hint::default(), press: None, drag_held: false, bad: false, bad_key: 0, multi: Vec::new(), arr: None, boxing: false, boxed: 0 }
    }
}

/// A piece picked up with G (move) or Ctrl+D (duplicate): it follows the aim until LMB puts it
/// down (one undo step); RMB, Esc or Y put a moved piece back.
#[derive(Clone, Debug)]
pub struct Grab {
    /// the selection it came from (piece, bounds); a moved original is despawned while held
    pub sel: (Piece, Vec3, Vec3),
    /// the held piece: material, ruin, size, turn and seed travel with it
    pub piece: Piece,
    /// the points a run is rebuilt from (turned in place by R)
    pub base: Vec<Vec3>,
    /// floor point under the aim when the grab began (runs move by the aim's delta)
    pub start: Option<Vec3>,
    pub dup: bool,
    /// the rest of a several-piece selection (with bounds): it travels by the held piece's
    /// offset and goes down with it (one undo step)
    pub others: Vec<(Piece, Vec3, Vec3)>,
}

/// A copy just put down by a move (Ctrl on release, or Ctrl+D): "x5" + Enter makes 5 copies in
/// all at the same offset, "/5" five evenly from the original up to the copy (as the Rotate
/// tool's copies go round a centre). Any click or edit key ends it.
#[derive(Clone, Debug)]
pub struct PieceArr {
    /// the copies put down (the held one first)
    pub first: Vec<Piece>,
    /// their offset from the originals (metres)
    pub dv: Vec3,
    pub typed: String,
}

/// The Measurements box after a copy: x / * (copies in all), / (evenly between), the digits.
pub const ARR_KEYS: [(KeyCode, char); 24] = [
    (KeyCode::KeyX, 'x'), (KeyCode::NumpadMultiply, 'x'), (KeyCode::Slash, '/'), (KeyCode::NumpadDivide, '/'),
    (KeyCode::Digit0, '0'), (KeyCode::Digit1, '1'), (KeyCode::Digit2, '2'), (KeyCode::Digit3, '3'), (KeyCode::Digit4, '4'),
    (KeyCode::Digit5, '5'), (KeyCode::Digit6, '6'), (KeyCode::Digit7, '7'), (KeyCode::Digit8, '8'), (KeyCode::Digit9, '9'),
    (KeyCode::Numpad0, '0'), (KeyCode::Numpad1, '1'), (KeyCode::Numpad2, '2'), (KeyCode::Numpad3, '3'), (KeyCode::Numpad4, '4'),
    (KeyCode::Numpad5, '5'), (KeyCode::Numpad6, '6'), (KeyCode::Numpad7, '7'), (KeyCode::Numpad8, '8'), (KeyCode::Numpad9, '9'),
];

/// At most this many copies in one array; at most this many held pieces drawn in the ghost.
pub const ARRAY_MAX: usize = 50;
const GHOST_MAX: usize = 24;

/// Q on a selected piece: a SketchUp-style rotate about a vertical axis. LMB sets the
/// protractor's centre (Q again: the piece's own), LMB again its reference arm, then the piece
/// sweeps round the centre with the aim (15 degree snaps, Shift free) until LMB puts it down;
/// or type an angle and Enter. Ctrl toggles a rotated copy, and right after a copy "x4" + Enter
/// makes four copies round the same centre ("/4" divides the angle instead). RMB / Esc / Y
/// cancel.
#[derive(Clone, Debug)]
pub struct Rotate {
    /// the selection it came from (piece, bounds)
    pub sel: (Piece, Vec3, Vec3),
    pub pivot: Option<Vec3>,
    /// the reference arm (unit, horizontal)
    pub arm: Option<Vec3>,
    /// the sweep (radians, counter-clockwise seen from above), unwrapped past half a turn
    pub angle: f32,
    pub copy: bool,
    /// the original is despawned while it sweeps (not for a copy)
    pub hidden: bool,
    /// the Measurements box: a typed angle, or "x4" / "/4" after a copy
    pub typed: String,
    /// a copy was put down: (the piece copied, its angle) for "x4" / "/4"
    pub after: Option<(Piece, f32)>,
    /// done this frame: the tool closes next frame, so main.rs never sees the Enter
    pub closing: bool,
}

impl ArchTool {
    /// The original of a move or rotate in progress (despawned while held): F5 still saves it.
    pub fn held(&self) -> Vec<&Piece> {
        let mut v: Vec<&Piece> = self.moving.as_ref().filter(|g| !g.dup).map(|g| std::iter::once(&g.sel.0).chain(g.others.iter().map(|o| &o.0)).collect()).unwrap_or_default();
        v.extend(self.rotating.as_ref().filter(|r| r.hidden).map(|r| &r.sel.0));
        v
    }

    /// Puts a placed piece type at the front of the Recent strip.
    pub fn note_recent(&mut self, name: &'static str) {
        self.recent.retain(|n| *n != name);
        self.recent.insert(0, name);
        self.recent.truncate(RECENT_MAX);
    }
}

static NEXT_ID: AtomicU32 = AtomicU32::new(1);
pub fn new_id() -> u32 {
    NEXT_ID.fetch_add(1, Ordering::Relaxed)
}

// ---------------------------------------------------------------- catalogue

const STONE: &[u32] = &[ASHLAR, LIME, MARBLE, MOSSY, BASALT];
const PALE: &[u32] = &[LIME, MARBLE, ASHLAR, MOSSY, BASALT];
const OLD: &[u32] = &[MOSSY, ASHLAR, LIME, BASALT, MARBLE];
const WOOD: &[u32] = &[OAK, TIMBER];
const DARK: &[u32] = &[TIMBER, OAK];
const METAL: &[u32] = &[IRON, BRONZE];
const PLAST: &[u32] = &[PLASTER, LIME, MARBLE, ASHLAR];
const CEIL: &[u32] = &[OAK, TIMBER, PLASTER, LIME];
const GATE: &[u32] = &[IRON, OAK, TIMBER];
const WAX: &[u32] = &[PLASTER];
const ROOFS: &[u32] = &[SLATE, TILE];
const DOMES: &[u32] = &[SLATE, BRONZE, LIME, ASHLAR];
const BELLS: &[u32] = &[BRONZE, IRON];
const STACK: &[u32] = &[BRICK, ASHLAR, LIME];
const HERALD: &[u32] = &[BRONZE, IRON, LIME, MARBLE];
const CLOTH: &[u32] = &[CLOTH_RED, CLOTH_BLUE];
const GLASSES: &[u32] = &[GLASS];
const PANES: &[u32] = &[SLATE];
const FRAMES: &[u32] = &[BRONZE, OAK, TIMBER];
const LEAVES: &[u32] = &[IVY];
const ROOTS: &[u32] = &[TIMBER];

macro_rules! d {
    ($n:expr, $s:expr, $r:expr, $m:expr, $mats:expr, $sp:expr, $ah:expr, $b:expr) => {
        Def { name: $n, short: $s, row: $r, mode: $m, mats: $mats, spacing: $sp, auto_h: $ah, build: $b }
    };
}

fn min_ruin(p: &Piece, r: f32) -> Piece {
    let mut q = p.clone();
    q.ruin = q.ruin.max(r);
    q
}

pub static DEFS: &[Def] = &[
    // one-click dressing of whole structures
    d!("Dress: Gothic Castle", "Castle", "DRESS", Mode::Structure, STONE, 0.0, false, |_, _| {}),
    d!("Dress: Cathedral", "Cathedr", "DRESS", Mode::Structure, PALE, 0.0, false, |_, _| {}),
    d!("Dress: Village House", "Village", "DRESS", Mode::Structure, WOOD, 0.0, false, |_, _| {}),
    d!("Dress: Crypt Ruin", "Crypt", "DRESS", Mode::Structure, OLD, 0.0, false, |_, _| {}),
    d!("Dress: Fortress", "Fortres", "DRESS", Mode::Structure, STONE, 0.0, false, |_, _| {}),
    d!("Dress: Ruined Manor", "Manor", "DRESS", Mode::Structure, WOOD, 0.0, false, |_, _| {}),
    d!("Dress: Royal Capital", "Royal", "DRESS", Mode::Structure, PALE, 0.0, false, |_, _| {}),
    d!("Dress: Whole Area", "Area", "DRESS", Mode::Structure, STONE, 0.0, false, |_, _| {}),
    // one-click scatter sets
    d!("Scatter: Graveyard", "SGrave", "SCATTER", Mode::Scatter, OLD, 0.0, false, |_, _| {}),
    d!("Scatter: Ruin Debris", "SRuin", "SCATTER", Mode::Scatter, STONE, 0.0, false, |_, _| {}),
    d!("Scatter: Storeroom", "SStore", "SCATTER", Mode::Scatter, WOOD, 0.0, false, |_, _| {}),
    d!("Scatter: War Camp", "SCamp", "SCATTER", Mode::Scatter, DARK, 0.0, false, |_, _| {}),
    d!("Scatter: Forest Floor", "SForest", "SCATTER", Mode::Scatter, LEAVES, 0.0, false, |_, _| {}),
    d!("Scatter: Candles", "SCandle", "SCATTER", Mode::Scatter, WAX, 0.0, false, |_, _| {}),
    d!("Scatter: Village Yard", "SYard", "SCATTER", Mode::Scatter, WOOD, 0.0, false, |_, _| {}),
    d!("Scatter: Library", "SLibr", "SCATTER", Mode::Scatter, WOOD, 0.0, false, |_, _| {}),
    d!("Scatter: Execution Ground", "SExec", "SCATTER", Mode::Scatter, DARK, 0.0, false, |_, _| {}),
    d!("Scatter: Siege Line", "SSiege", "SCATTER", Mode::Scatter, DARK, 0.0, false, |_, _| {}),
    d!("Scatter: Ledge Camp", "SLedge", "SCATTER", Mode::Scatter, WOOD, 0.0, false, |_, _| {}),
    d!("Scatter: Battlefield", "SBattle", "SCATTER", Mode::Scatter, METAL, 0.0, false, |_, _| {}),
    d!("Scatter: Cathedral Ruin", "SCathR", "SCATTER", Mode::Scatter, PALE, 0.0, false, |_, _| {}),
    d!("Scatter: Cave Floor", "SCave", "SCATTER", Mode::Scatter, OLD, 0.0, false, |_, _| {}),
    // railings & fences
    d!("Iron Spear Fence", "Spear", "RAILINGS", Mode::Ground, METAL, 2.4, false, iron_fence),
    d!("Stone Balustrade", "Balust", "RAILINGS", Mode::Line, PALE, 0.0, false, balustrade),
    d!("Iron Railing", "Rail", "RAILINGS", Mode::Line, METAL, 0.0, false, iron_railing),
    d!("Iron Gate", "Gate", "RAILINGS", Mode::Line, METAL, 0.0, false, iron_gate),
    d!("Wooden Fence", "Fence", "RAILINGS", Mode::Ground, DARK, 2.2, false, wood_fence),
    d!("Chain Barrier", "Chain", "RAILINGS", Mode::Ground, STONE, 2.5, false, chain_barrier),
    d!("Wrought Iron Fence", "Wrought", "RAILINGS", Mode::Ground, METAL, 2.6, false, wrought_fence),
    d!("Gate Piers", "GatePier", "RAILINGS", Mode::Floor, STONE, 0.0, false, gate_piers),
    d!("Lychgate", "Lychgt", "RAILINGS", Mode::Floor, WOOD, 0.0, false, lychgate),
    d!("Grand Iron Gate", "GrGate", "RAILINGS", Mode::Line, METAL, 0.0, false, grand_gate),
    d!("Wattle Fence", "Wattle", "RAILINGS", Mode::Ground, WOOD, 2.0, false, wattle_fence),
    d!("Rope Railing", "Rope", "RAILINGS", Mode::Line, WOOD, 0.0, false, rope_rail),
    // wall tops
    d!("Battlements", "Crenel", "WALL TOPS", Mode::Top, STONE, 0.0, false, |p, m| parapet(p, m, true, 0.0)),
    d!("Ruined Battlements", "RuinCr", "WALL TOPS", Mode::Top, STONE, 0.0, false, |p, m| parapet(&min_ruin(p, 0.65), m, true, 0.0)),
    d!("Machicolations", "Machi", "WALL TOPS", Mode::Top, STONE, 0.0, false, |p, m| parapet(p, m, true, 0.6)),
    d!("Plain Parapet", "Parapet", "WALL TOPS", Mode::Top, STONE, 0.0, false, |p, m| parapet(p, m, false, 0.0)),
    d!("Ruined Parapet", "RuinPa", "WALL TOPS", Mode::Top, STONE, 0.0, false, |p, m| parapet(&min_ruin(p, 0.6), m, false, 0.0)),
    d!("Coping Stones", "Coping", "WALL TOPS", Mode::Top, STONE, 0.0, false, coping),
    d!("Battlement Run", "CrRun", "WALL TOPS", Mode::Level, STONE, 0.0, false, |p, m| parapet(p, m, true, 0.0)),
    d!("Parapet Run", "PaRun", "WALL TOPS", Mode::Level, STONE, 0.0, false, |p, m| parapet(p, m, false, 0.0)),
    d!("Garden Wall", "GWall", "WALL TOPS", Mode::Ground, STONE, 1.0, false, garden_wall),
    d!("Dry-Stone Wall", "DryWall", "WALL TOPS", Mode::Ground, OLD, 1.2, false, drystone_wall),
    d!("Ballista", "Ballist", "WALL TOPS", Mode::Floor, STONE, 0.0, false, ballista),
    d!("Parapet Statues", "ParStat", "WALL TOPS", Mode::Line, PALE, 0.0, false, parapet_statues),
    d!("Crow-Stepped Gable", "CrowGab", "WALL TOPS", Mode::Line, STONE, 0.0, false, crow_gable),
    // trims
    d!("Baseboard", "Base", "TRIMS", Mode::Trim(TrimAt::Floor), WOOD, 0.0, false, |p, m| trim(p, m, &BASEBOARD)),
    d!("Stone Skirting", "Skirt", "TRIMS", Mode::Trim(TrimAt::Floor), STONE, 0.0, false, |p, m| trim(p, m, &STONE_BASE)),
    d!("Chair Rail", "Chair", "TRIMS", Mode::Trim(TrimAt::Floor), WOOD, 0.0, false, |p, m| trim(p, m, &CHAIR_RAIL)),
    d!("Wainscot Panels", "Wainsc", "TRIMS", Mode::Trim(TrimAt::Floor), WOOD, 0.0, false, wainscot),
    d!("Crown Moulding", "Crown", "TRIMS", Mode::Trim(TrimAt::Ceiling), PLAST, 0.0, false, |p, m| trim(p, m, &crown_prof())),
    d!("Dentil Cornice", "Dentil", "TRIMS", Mode::Trim(TrimAt::Ceiling), PLAST, 0.0, false, dentil_cornice),
    d!("String Course", "String", "TRIMS", Mode::Trim(TrimAt::Aim), PALE, 0.0, false, |p, m| trim(p, m, &STRING_COURSE)),
    d!("Base Course", "Plinth", "TRIMS", Mode::Trim(TrimAt::Floor), PALE, 0.0, false, |p, m| trim(p, m, &BASE_COURSE)),
    d!("Rusticated Base", "Rustic", "TRIMS", Mode::Trim(TrimAt::Floor), STONE, 0.0, false, rusticated_base),
    d!("Putlog Holes", "Putlog", "TRIMS", Mode::Trim(TrimAt::Aim), STONE, 0.0, false, putlog_holes),
    d!("Eaves Cornice", "Cornice", "TRIMS", Mode::Trim(TrimAt::WallTop), PALE, 0.0, false, |p, m| trim(p, m, &CORNICE)),
    d!("Corbel Table", "CorbTb", "TRIMS", Mode::Trim(TrimAt::WallTop), PALE, 0.0, false, corbel_table),
    d!("Quoins", "Quoins", "TRIMS", Mode::Corner, PALE, 0.0, false, quoins),
    d!("Blind Arcade", "Arcade", "TRIMS", Mode::Trim(TrimAt::Floor), PALE, 0.0, false, blind_arcade),
    d!("Quatrefoil Frieze", "Frieze", "TRIMS", Mode::Trim(TrimAt::Aim), PALE, 0.0, false, quatrefoil_frieze),
    d!("Timber Framing", "Timber", "TRIMS", Mode::Trim(TrimAt::Floor), DARK, 0.0, false, timber_framing),
    // floors
    d!("Checkered Floor", "Checker", "FLOORS", Mode::FloorRoom, &[MARBLE, BASALT, LIME], 0.0, false, |p, m| floor_tiles(p, m, true)),
    d!("Flagstone Floor", "FlagFl", "FLOORS", Mode::FloorRoom, STONE, 0.0, false, |p, m| floor_tiles(p, m, false)),
    d!("Timber Floorboards", "Boards", "FLOORS", Mode::FloorRoom, WOOD, 0.0, false, floorboards),
    d!("Herringbone Brick", "Herring", "FLOORS", Mode::FloorRoom, STACK, 0.0, false, herringbone),
    d!("Ledger Stone Floor", "Ledger", "FLOORS", Mode::FloorRoom, STONE, 0.0, false, ledger_floor),
    d!("Floor Medallion", "Medall", "FLOORS", Mode::Floor, &[MARBLE, BASALT, LIME], 0.0, false, floor_medallion),
    // ceilings
    d!("Timber Beams", "Beams", "CEILINGS", Mode::Room, DARK, 0.0, false, |p, m| beams(p, m, false)),
    d!("Braced Beams", "Braced", "CEILINGS", Mode::Room, DARK, 0.0, false, |p, m| beams(p, m, true)),
    d!("Rib Vault", "Vault", "CEILINGS", Mode::Room, PLAST, 0.0, false, rib_vault),
    d!("Hammerbeam Roof", "Hammer", "CEILINGS", Mode::Room, WOOD, 0.0, false, hammerbeam),
    d!("Barrel Vault", "BVault", "CEILINGS", Mode::Room, STONE, 0.0, false, barrel_vault),
    d!("Ceiling Rose", "CeilRose", "CEILINGS", Mode::Hang, PLAST, 0.0, false, ceiling_rose),
    d!("Coffered Ceiling", "Coffer", "CEILINGS", Mode::Room, CEIL, 0.0, false, coffers),
    d!("Chandelier", "Chandl", "CEILINGS", Mode::Hang, METAL, 0.0, false, chandelier),
    d!("Hanging Lantern", "HLamp", "CEILINGS", Mode::Hang, METAL, 0.0, false, hanging_lantern),
    d!("Gibbet Cage", "Cage", "CEILINGS", Mode::Hang, METAL, 0.0, false, cage),
    d!("Hanging Chains", "Chains", "CEILINGS", Mode::Hang, METAL, 0.0, false, chains),
    // columns & supports
    d!("Column", "Column", "COLUMNS", Mode::Floor, PALE, 0.0, true, column),
    d!("Gothic Pillar", "Pillar", "COLUMNS", Mode::Floor, PALE, 0.0, true, cluster_pillar),
    d!("Square Pier", "Pier", "COLUMNS", Mode::Floor, STONE, 0.0, true, square_pier),
    d!("Broken Column", "BrkCol", "COLUMNS", Mode::Floor, PALE, 0.0, false, broken_column),
    d!("Twisted Column", "Twisted", "COLUMNS", Mode::Floor, PALE, 0.0, true, twisted_column),
    d!("Pilaster", "Pilast", "COLUMNS", Mode::Wall, PALE, 0.0, true, pilaster),
    d!("Buttress", "Buttr", "COLUMNS", Mode::Wall, STONE, 0.0, true, buttress),
    d!("Corbel", "Corbel", "COLUMNS", Mode::Wall, STONE, 0.0, false, corbel),
    d!("Flying Buttress", "Flyer", "COLUMNS", Mode::Wall, STONE, 0.0, true, flying_buttress),
    d!("Balcony", "Balcony", "COLUMNS", Mode::Wall, PALE, 0.0, false, balcony),
    d!("Juliet Balcony", "Juliet", "COLUMNS", Mode::Wall, METAL, 0.0, false, juliet_balcony),
    d!("Minstrels' Gallery", "Gallery", "COLUMNS", Mode::Wall, WOOD, 0.0, false, minstrels_gallery),
    d!("Pointed Archway", "PArchwy", "COLUMNS", Mode::Line, STONE, 0.0, false, |p, m| archway(p, m, true)),
    d!("Cloister Arcade", "Cloistr", "COLUMNS", Mode::Line, PALE, 0.0, false, cloister),
    d!("Colonnade", "Colonnd", "COLUMNS", Mode::Line, PALE, 0.0, false, colonnade),
    d!("Round Archway", "RArchwy", "COLUMNS", Mode::Line, STONE, 0.0, false, |p, m| archway(p, m, false)),
    // openings
    d!("Pointed Arch", "Pointed", "OPENINGS", Mode::Opening, STONE, 0.0, false, |p, m| arch_surround(p, m, true, false)),
    d!("Round Arch", "RoundA", "OPENINGS", Mode::Opening, STONE, 0.0, false, |p, m| arch_surround(p, m, false, false)),
    d!("Tracery Window", "Tracery", "OPENINGS", Mode::Opening, PALE, 0.0, false, |p, m| arch_surround(p, m, true, true)),
    d!("Door Surround", "DoorSur", "OPENINGS", Mode::Opening, PALE, 0.0, false, door_surround),
    d!("Gothic Portal", "Portal", "OPENINGS", Mode::Opening, PALE, 0.0, false, gothic_portal),
    d!("Culvert", "Culvert", "OPENINGS", Mode::Wall, STONE, 0.0, false, culvert),
    d!("Window Frame", "Window", "OPENINGS", Mode::Opening, PALE, 0.0, false, window_frame),
    d!("Wooden Door", "Door", "OPENINGS", Mode::Opening, DARK, 0.0, false, door),
    d!("Iron Bars", "Bars", "OPENINGS", Mode::Opening, METAL, 0.0, false, bars),
    d!("Portcullis", "Portc", "OPENINGS", Mode::Opening, GATE, 0.0, false, portcullis),
    d!("Shutters", "Shutter", "OPENINGS", Mode::Opening, WOOD, 0.0, false, shutters),
    d!("Great Double Door", "GrDoor", "OPENINGS", Mode::Opening, DARK, 0.0, false, great_door),
    d!("Arrow Loop", "Loop", "OPENINGS", Mode::Opening, STONE, 0.0, false, arrow_loop),
    d!("Stained Glass", "Glass", "OPENINGS", Mode::Opening, GLASSES, 0.0, false, stained_glass),
    d!("Boarded Up", "Boards", "OPENINGS", Mode::Opening, DARK, 0.0, false, boarded),
    d!("Leaded Glass", "Panes", "OPENINGS", Mode::Opening, PANES, 0.0, false, leaded_glass),
    d!("Oriel Window", "Oriel", "OPENINGS", Mode::Wall, PALE, 0.0, false, oriel),
    d!("Fog Gate", "FogGate", "OPENINGS", Mode::Opening, STONE, 0.0, false, fog_gate),
    d!("Iron Cell Door", "CellDr", "OPENINGS", Mode::Opening, METAL, 0.0, false, iron_door),
    d!("Barred Door", "BarDoor", "OPENINGS", Mode::Opening, DARK, 0.0, false, barred_door),
    // tower roofs
    d!("Spire", "Spire", "TOWER ROOFS", Mode::Top, ROOFS, 0.0, false, |p, m| spire(p, m, 2.6)),
    d!("Conical Roof", "Cone", "TOWER ROOFS", Mode::Top, ROOFS, 0.0, false, |p, m| spire(p, m, 1.25)),
    d!("Round Facing", "RFacing", "TOWER ROOFS", Mode::Top, STONE, 0.0, false, round::round_facing),
    d!("Round Coping", "RCoping", "TOWER ROOFS", Mode::Top, STONE, 0.0, false, round::round_coping),
    d!("Gable Roof", "Gable", "TOWER ROOFS", Mode::Top, ROOFS, 0.0, false, roofs::gable_roof),
    d!("Ribbed Dome", "Dome", "TOWER ROOFS", Mode::Top, DOMES, 0.0, false, dome),
    d!("Roof Cresting", "Crest", "TOWER ROOFS", Mode::Line, METAL, 0.0, false, roof_cresting),
    d!("Bargeboards", "Barge", "TOWER ROOFS", Mode::Line, WOOD, 0.0, false, bargeboards),
    d!("Dormer", "Dormer", "TOWER ROOFS", Mode::Floor, ROOFS, 0.0, false, dormer),
    d!("Smoke Louvre", "Louvre", "TOWER ROOFS", Mode::Floor, ROOFS, 0.0, false, smoke_louvre),
    d!("Bell-Cote", "BellCot", "TOWER ROOFS", Mode::Floor, STONE, 0.0, false, bell_cote),
    d!("Chimney", "Chimney", "TOWER ROOFS", Mode::Floor, STACK, 0.0, false, chimney),
    d!("Bartizan", "Bartizn", "TOWER ROOFS", Mode::Corner, STONE, 0.0, false, bartizan),
    d!("Wooden Hoarding", "Hoard", "TOWER ROOFS", Mode::Top, DARK, 0.0, false, hoarding),
    d!("Weathervane", "Vane", "TOWER ROOFS", Mode::Floor, METAL, 0.0, false, weathervane),
    d!("Belfry", "Belfry", "TOWER ROOFS", Mode::Floor, STONE, 0.0, false, belfry),
    // connectors
    d!("Wooden Ladder", "Ladder", "CONNECTORS", Mode::Wall, DARK, 0.0, true, |p, m| ladder(p, m, false)),
    d!("Iron Ladder", "ILadder", "CONNECTORS", Mode::Wall, METAL, 0.0, true, |p, m| ladder(p, m, true)),
    d!("Lift Platform", "Lift", "CONNECTORS", Mode::Floor, STONE, 0.0, false, lift),
    d!("Lever", "Lever", "CONNECTORS", Mode::Floor, STONE, 0.0, false, lever),
    d!("Wooden Walkway", "Walk", "CONNECTORS", Mode::Deck, DARK, 0.0, false, walkway),
    d!("Rope Bridge", "RopeBr", "CONNECTORS", Mode::Line, WOOD, 0.0, false, rope_bridge),
    d!("Stone Bridge", "SBridge", "CONNECTORS", Mode::Deck, STONE, 0.0, false, stone_bridge),
    d!("Aqueduct", "Aqueduct", "CONNECTORS", Mode::Deck, STONE, 0.0, false, aqueduct),
    d!("Hoist Crane", "Crane", "CONNECTORS", Mode::Floor, WOOD, 0.0, false, hoist_crane),
    d!("Cliff Platform", "CliffPl", "CONNECTORS", Mode::Wall, WOOD, 0.0, false, cliff_platform),
    d!("Watch Platform", "Watch", "CONNECTORS", Mode::Floor, WOOD, 0.0, false, watch_platform),
    d!("Grand Stair", "GStair", "CONNECTORS", Mode::Line, PALE, 0.0, false, grand_stair),
    d!("Drawbridge", "Drawbr", "CONNECTORS", Mode::Line, DARK, 0.0, false, drawbridge),
    // crypt & church
    d!("Sarcophagus", "Sarcoph", "CRYPT+CHURCH", Mode::Floor, PALE, 0.0, false, sarcophagus),
    d!("Coffin", "Coffin", "CRYPT+CHURCH", Mode::Floor, DARK, 0.0, false, coffin),
    d!("Altar", "Altar", "CRYPT+CHURCH", Mode::Floor, PALE, 0.0, false, altar),
    d!("Lectern", "Lectern", "CRYPT+CHURCH", Mode::Floor, WOOD, 0.0, false, lectern),
    d!("Pipe Organ", "Organ", "CRYPT+CHURCH", Mode::Wall, WOOD, 0.0, true, pipe_organ),
    d!("Pulpit", "Pulpit", "CRYPT+CHURCH", Mode::Floor, WOOD, 0.0, false, pulpit),
    d!("Effigy Tomb", "Effigy", "CRYPT+CHURCH", Mode::Floor, PALE, 0.0, false, effigy_tomb),
    d!("Baldachin", "Baldach", "CRYPT+CHURCH", Mode::Floor, PALE, 0.0, false, baldachin),
    d!("Choir Stalls", "Stalls", "CRYPT+CHURCH", Mode::Line, WOOD, 0.0, false, choir_stalls),
    d!("Rood Screen", "Rood", "CRYPT+CHURCH", Mode::Line, WOOD, 0.0, false, rood_screen),
    d!("Baptismal Font", "Font", "CRYPT+CHURCH", Mode::Floor, PALE, 0.0, false, font),
    d!("Reliquary", "Relic", "CRYPT+CHURCH", Mode::Floor, PALE, 0.0, false, reliquary),
    d!("Prie-Dieu", "PrieDieu", "CRYPT+CHURCH", Mode::Floor, WOOD, 0.0, false, prie_dieu),
    d!("Pew", "Pew", "CRYPT+CHURCH", Mode::Floor, WOOD, 0.0, false, pew),
    d!("Candelabrum", "Candlbr", "CRYPT+CHURCH", Mode::Floor, METAL, 0.0, false, candelabrum),
    d!("Throne", "Throne", "CRYPT+CHURCH", Mode::Floor, STONE, 0.0, false, throne),
    d!("Bookshelf", "Books", "CRYPT+CHURCH", Mode::Wall, WOOD, 0.0, true, bookshelf),
    d!("Bell", "Bell", "CRYPT+CHURCH", Mode::Hang, BELLS, 0.0, false, bell),
    d!("Mortsafe", "Mortsf", "CRYPT+CHURCH", Mode::Floor, METAL, 0.0, false, mortsafe),
    d!("Canopy Tomb", "Tomb", "CRYPT+CHURCH", Mode::Floor, PALE, 0.0, false, canopy_tomb),
    d!("Burial Niches", "Loculi", "CRYPT+CHURCH", Mode::Wall, OLD, 0.0, false, burial_niches),
    d!("Votive Rack", "Votive", "CRYPT+CHURCH", Mode::Floor, METAL, 0.0, false, votive_rack),
    d!("Coffin Shelves", "CofShlf", "CRYPT+CHURCH", Mode::Wall, OLD, 0.0, false, coffin_shelves),
    d!("Mausoleum", "Mausol", "CRYPT+CHURCH", Mode::Floor, PALE, 0.0, false, mausoleum),
    d!("Grave Mound", "Mound", "CRYPT+CHURCH", Mode::Floor, DARK, 0.0, false, grave_mound),
    // dungeon
    d!("Gallows", "Gallows", "DUNGEON", Mode::Floor, DARK, 0.0, false, gallows),
    d!("Iron Maiden", "Maiden", "DUNGEON", Mode::Floor, METAL, 0.0, false, iron_maiden),
    d!("Torture Rack", "Rack", "DUNGEON", Mode::Floor, DARK, 0.0, false, torture_rack),
    d!("Execution Block", "ExecBlk", "DUNGEON", Mode::Floor, WOOD, 0.0, false, execution_block),
    d!("Breaking Wheel", "Wheel", "DUNGEON", Mode::Floor, WOOD, 0.0, false, breaking_wheel),
    d!("Oubliette Grate", "Oubliet", "DUNGEON", Mode::Floor, STONE, 0.0, false, oubliette_grate),
    d!("Butcher's Hooks", "Hooks", "DUNGEON", Mode::Floor, WOOD, 0.0, false, meat_hooks),
    d!("Iron Cage", "Cage", "DUNGEON", Mode::Floor, METAL, 0.0, false, iron_cage),
    // village
    d!("Market Stall", "Stall", "VILLAGE", Mode::Floor, CLOTH, 0.0, false, market_stall),
    d!("Scaffolding", "Scaffld", "VILLAGE", Mode::Line, DARK, 0.0, false, scaffold),
    d!("Woodpile", "Wood", "VILLAGE", Mode::Floor, DARK, 0.0, false, woodpile),
    d!("Covered Well", "Well", "VILLAGE", Mode::Floor, STONE, 0.0, false, well),
    d!("Blacksmith Forge", "Forge", "VILLAGE", Mode::Floor, STACK, 0.0, false, forge),
    d!("Window Box", "WinBox", "VILLAGE", Mode::Wall, WOOD, 0.0, false, window_box),
    d!("Market Cross", "MktCross", "VILLAGE", Mode::Floor, STONE, 0.0, false, market_cross),
    d!("Hay Bales", "Hay", "VILLAGE", Mode::Floor, WOOD, 0.0, false, hay_bales),
    d!("Water Wheel", "WaterWh", "VILLAGE", Mode::Wall, WOOD, 0.0, false, water_wheel),
    d!("Horse Trough", "Trough", "VILLAGE", Mode::Floor, STONE, 0.0, false, horse_trough),
    d!("Hitching Post", "Hitch", "VILLAGE", Mode::Floor, STONE, 0.0, false, hitching_post),
    d!("Shop Sign", "ShopSgn", "VILLAGE", Mode::Wall, METAL, 0.0, false, shop_sign),
    d!("Market Awning", "Awning", "VILLAGE", Mode::Wall, CLOTH, 0.0, false, market_awning),
    d!("Lean-to Shed", "LeanTo", "VILLAGE", Mode::Wall, WOOD, 0.0, true, lean_to),
    d!("Washing Line", "Washing", "VILLAGE", Mode::Line, WOOD, 0.0, false, washing_line),
    d!("Rowing Boat", "Boat", "VILLAGE", Mode::Floor, WOOD, 0.0, false, rowing_boat),
    d!("Dovecote", "Dovecot", "VILLAGE", Mode::Floor, STONE, 0.0, false, dovecote),
    d!("Scarecrow", "Scarecr", "VILLAGE", Mode::Floor, WOOD, 0.0, false, scarecrow),
    d!("Beehives", "Bees", "VILLAGE", Mode::Floor, WOOD, 0.0, false, beehives),
    d!("Stocks", "Stocks", "VILLAGE", Mode::Floor, DARK, 0.0, false, stocks),
    // ornament
    d!("Pinnacle", "Pinnac", "ORNAMENT", Mode::Floor, PALE, 0.0, false, pinnacle),
    d!("Finial", "Finial", "ORNAMENT", Mode::Floor, PALE, 0.0, false, finial),
    d!("Hooded Statue", "Statue", "ORNAMENT", Mode::Floor, PALE, 0.0, false, statue),
    d!("Urn", "Urn", "ORNAMENT", Mode::Floor, PALE, 0.0, false, urn),
    d!("Obelisk", "Obelisk", "ORNAMENT", Mode::Floor, STONE, 0.0, false, obelisk),
    d!("Wayside Cross", "Cross", "ORNAMENT", Mode::Floor, OLD, 0.0, false, |p, m| stone_cross(p, m, false)),
    d!("Ringed Cross", "Ringed", "ORNAMENT", Mode::Floor, OLD, 0.0, false, |p, m| stone_cross(p, m, true)),
    d!("Gravestone", "Grave", "ORNAMENT", Mode::Floor, OLD, 0.0, false, gravestone),
    d!("Wayside Shrine", "Shrine", "ORNAMENT", Mode::Floor, STONE, 0.0, false, shrine),
    d!("Stone Bench", "Bench", "ORNAMENT", Mode::Floor, STONE, 0.0, false, bench),
    d!("Fountain", "Fount", "ORNAMENT", Mode::Floor, PALE, 0.0, false, fountain),
    d!("Gargoyle", "Gargoyl", "ORNAMENT", Mode::Wall, STONE, 0.0, false, gargoyle),
    d!("Heraldic Shield", "Shield", "ORNAMENT", Mode::Wall, HERALD, 0.0, false, shield),
    d!("Rose Window", "Rose", "ORNAMENT", Mode::Wall, PALE, 0.0, false, rose_window),
    d!("Statue Niche", "Niche", "ORNAMENT", Mode::Wall, PALE, 0.0, false, niche),
    d!("Kneeling Angel", "Angel", "ORNAMENT", Mode::Floor, PALE, 0.0, false, kneeling_angel),
    d!("Knight Statue", "Knight", "ORNAMENT", Mode::Floor, PALE, 0.0, false, knight_statue),
    d!("Statue Column", "StatCol", "ORNAMENT", Mode::Floor, PALE, 0.0, false, statue_column),
    d!("Colossal Statue", "Colossus", "ORNAMENT", Mode::Floor, PALE, 0.0, false, colossal_statue),
    d!("Rosette Medallion", "Rosette", "ORNAMENT", Mode::Wall, PALE, 0.0, false, rosette),
    d!("Tower Clock", "Clock", "ORNAMENT", Mode::Wall, PALE, 0.0, false, tower_clock),
    d!("Armorial Panel", "Arms", "ORNAMENT", Mode::Wall, PALE, 0.0, false, armorial_panel),
    d!("Weapon Trophy", "Trophy", "ORNAMENT", Mode::Wall, METAL, 0.0, false, weapon_trophy),
    d!("Sundial", "Sundial", "ORNAMENT", Mode::Floor, PALE, 0.0, false, sundial),
    d!("Shield Frieze", "Shields", "ORNAMENT", Mode::Trim(TrimAt::Aim), HERALD, 0.0, false, shield_frieze),
    d!("Canopied Niche", "Canopy", "ORNAMENT", Mode::Wall, PALE, 0.0, false, canopied_niche),
    d!("Wall Fountain", "WFount", "ORNAMENT", Mode::Wall, PALE, 0.0, false, wall_fountain),
    d!("Portrait", "Portrait", "ORNAMENT", Mode::Wall, FRAMES, 0.0, false, portrait),
    d!("Epitaph Plaque", "Epitaph", "ORNAMENT", Mode::Wall, PALE, 0.0, false, epitaph),
    d!("Wall Shackles", "Shackle", "ORNAMENT", Mode::Wall, METAL, 0.0, false, shackles),
    // cloth
    d!("Wall Banner", "Banner", "CLOTH", Mode::Wall, CLOTH, 0.0, false, banner),
    d!("Banner Row", "BanRow", "CLOTH", Mode::Trim(TrimAt::Aim), CLOTH, 0.0, false, banner_row),
    d!("Hanging Banner", "HBanner", "CLOTH", Mode::Hang, CLOTH, 0.0, false, hanging_banner),
    d!("Tapestry", "Tapestr", "CLOTH", Mode::Wall, CLOTH, 0.0, false, tapestry),
    d!("Standard", "Standrd", "CLOTH", Mode::Floor, CLOTH, 0.0, false, pole_banner),
    d!("Flagpole", "Flag", "CLOTH", Mode::Floor, CLOTH, 0.0, false, flagpole),
    d!("Curtains", "Curtain", "CLOTH", Mode::Opening, CLOTH, 0.0, false, curtains),
    d!("Carpet Runner", "Carpet", "CLOTH", Mode::Line, CLOTH, 0.0, false, carpet),
    d!("Rug", "Rug", "CLOTH", Mode::Floor, CLOTH, 0.0, false, rug),
    d!("Tattered Drapes", "Drapes", "CLOTH", Mode::Hang, CLOTH, 0.0, false, drapes),
    // fire & light
    d!("Lamp Post", "Lamp", "FIRE+LIGHT", Mode::Floor, METAL, 0.0, false, lamp_post),
    d!("Lantern Pillar", "LantPil", "FIRE+LIGHT", Mode::Floor, PALE, 0.0, false, lantern_pillar),
    d!("Brazier", "Brazier", "FIRE+LIGHT", Mode::Floor, METAL, 0.0, false, brazier),
    d!("Wall Torch", "Torch", "FIRE+LIGHT", Mode::Wall, METAL, 0.0, false, sconce),
    d!("Candle Sconces", "Sconces", "FIRE+LIGHT", Mode::Trim(TrimAt::Aim), METAL, 0.0, false, sconce_row),
    d!("Candle Niche", "CNiche", "FIRE+LIGHT", Mode::Wall, STONE, 0.0, false, candle_niche),
    d!("Pyre", "Pyre", "FIRE+LIGHT", Mode::Floor, WOOD, 0.0, false, pyre),
    d!("Candles", "Candle", "FIRE+LIGHT", Mode::Floor, WAX, 0.0, false, candles),
    d!("Torch Stand", "TStand", "FIRE+LIGHT", Mode::Floor, METAL, 0.0, false, torch_stand),
    d!("Hanging Brazier", "HBraz", "FIRE+LIGHT", Mode::Hang, METAL, 0.0, false, hanging_brazier),
    d!("Wall Lantern", "WLamp", "FIRE+LIGHT", Mode::Wall, METAL, 0.0, false, wall_lantern),
    d!("Campfire", "Campfir", "FIRE+LIGHT", Mode::Floor, STONE, 0.0, false, campfire),
    d!("Grave Lantern", "GLamp", "FIRE+LIGHT", Mode::Floor, OLD, 0.0, false, grave_lantern),
    d!("Signal Beacon", "Beacon", "FIRE+LIGHT", Mode::Floor, STONE, 0.0, false, beacon),
    // lived-in interiors
    d!("Fireplace", "Firepl", "INTERIOR", Mode::Wall, STONE, 0.0, true, fireplace),
    d!("Banquet Table", "Banquet", "INTERIOR", Mode::Floor, WOOD, 0.0, false, banquet_table),
    d!("Grand Fireplace", "GrandFp", "INTERIOR", Mode::Wall, STONE, 0.0, true, grand_fireplace),
    d!("Throne Dais", "Dais", "INTERIOR", Mode::Floor, STONE, 0.0, false, throne_dais),
    d!("Scholar's Desk", "Desk", "INTERIOR", Mode::Floor, WOOD, 0.0, false, scholars_desk),
    d!("Book Piles", "BookPile", "INTERIOR", Mode::Floor, WOOD, 0.0, false, book_piles),
    d!("Orrery", "Orrery", "INTERIOR", Mode::Floor, BELLS, 0.0, false, orrery),
    d!("Wine Casks", "Casks", "INTERIOR", Mode::Floor, WOOD, 0.0, false, wine_casks),
    d!("Alchemy Table", "Alchemy", "INTERIOR", Mode::Floor, WOOD, 0.0, false, alchemy_table),
    d!("Map Table", "MapTbl", "INTERIOR", Mode::Floor, WOOD, 0.0, false, map_table),
    d!("Globe", "Globe", "INTERIOR", Mode::Floor, WOOD, 0.0, false, globe),
    d!("Canopy Bed", "CanBed", "INTERIOR", Mode::Floor, WOOD, 0.0, false, canopy_bed),
    d!("Bread Oven", "Oven", "INTERIOR", Mode::Floor, STACK, 0.0, false, bread_oven),
    d!("Spit Roast", "Spit", "INTERIOR", Mode::Floor, METAL, 0.0, false, spit_roast),
    d!("Spinning Wheel", "Spinner", "INTERIOR", Mode::Floor, WOOD, 0.0, false, spinning_wheel),
    d!("Library Ladder", "LibLadr", "INTERIOR", Mode::Wall, WOOD, 0.0, true, library_ladder),
    d!("Wardrobe", "Wardrb", "INTERIOR", Mode::Wall, WOOD, 0.0, true, wardrobe),
    d!("Bed", "Bed", "INTERIOR", Mode::Floor, WOOD, 0.0, false, bed),
    d!("Cupboard", "Cupbrd", "INTERIOR", Mode::Wall, WOOD, 0.0, true, cupboard),
    d!("Wall Shelf", "Shelf", "INTERIOR", Mode::Wall, WOOD, 0.0, false, wall_shelf),
    d!("Cauldron", "Caldrn", "INTERIOR", Mode::Floor, METAL, 0.0, false, cauldron),
    // overgrowth
    d!("Wall Ivy", "Ivy", "OVERGROWTH", Mode::Wall, LEAVES, 0.0, false, wall_ivy),
    d!("Hanging Ivy", "HIvy", "OVERGROWTH", Mode::Wall, LEAVES, 0.0, false, hanging_ivy),
    d!("Hanging Roots", "Roots", "OVERGROWTH", Mode::Hang, ROOTS, 0.0, false, hanging_roots),
    d!("Giant Roots", "GRoots", "OVERGROWTH", Mode::Ground, ROOTS, 2.0, false, giant_roots),
    d!("Fern", "Fern", "OVERGROWTH", Mode::Floor, LEAVES, 0.0, false, fern),
    d!("Bramble", "Bramble", "OVERGROWTH", Mode::Floor, LEAVES, 0.0, false, bramble),
    d!("Fallen Log", "Log", "OVERGROWTH", Mode::Floor, DARK, 0.0, false, fallen_log),
    d!("Tree Stump", "Stump", "OVERGROWTH", Mode::Floor, DARK, 0.0, false, stump),
    d!("Cobwebs", "Webs", "OVERGROWTH", Mode::Trim(TrimAt::Ceiling), PLAST, 0.0, false, cobwebs),
    d!("Stalactites", "Stalact", "CAVES", Mode::Hang, OLD, 0.0, false, stalactites),
    d!("Stalagmites", "Stalagm", "CAVES", Mode::Floor, OLD, 0.0, false, stalagmites),
    d!("Glowing Crystals", "Crystal", "CAVES", Mode::Floor, OLD, 0.0, false, glow_crystals),
    d!("Giant Mushrooms", "Shrooms", "CAVES", Mode::Floor, WOOD, 0.0, false, giant_mushrooms),
    // textured dressing props
    d!("Barrel", "Barrel", "PROPS+", Mode::Floor, WOOD, 0.0, false, barrel),
    d!("Crate", "Crate", "PROPS+", Mode::Floor, WOOD, 0.0, false, crate_box),
    d!("Sack Pile", "Sacks", "PROPS+", Mode::Floor, WAX, 0.0, false, sacks),
    d!("Table", "Table", "PROPS+", Mode::Floor, WOOD, 0.0, false, table),
    d!("Chair", "Chair", "PROPS+", Mode::Floor, WOOD, 0.0, false, chair),
    d!("Weapon Rack", "Weapons", "PROPS+", Mode::Floor, DARK, 0.0, false, weapon_rack),
    d!("Signpost", "Sign", "PROPS+", Mode::Floor, DARK, 0.0, false, signpost),
    d!("Hand Cart", "Cart", "PROPS+", Mode::Floor, WOOD, 0.0, false, hand_cart),
    d!("Covered Wagon", "Wagon", "PROPS+", Mode::Floor, WOOD, 0.0, false, covered_wagon),
    d!("Armour Stand", "Armour", "PROPS+", Mode::Floor, WOOD, 0.0, false, armour_stand),
    d!("Grindstone", "Grind", "PROPS+", Mode::Floor, WOOD, 0.0, false, grindstone),
    d!("Furniture Barricade", "Barric", "PROPS+", Mode::Line, WOOD, 0.0, false, furniture_barricade),
    d!("Cannon", "Cannon", "PROPS+", Mode::Floor, BELLS, 0.0, false, cannon),
    d!("Tent", "Tent", "PROPS+", Mode::Floor, WOOD, 0.0, false, tent),
    d!("Bell Tent", "BellTnt", "PROPS+", Mode::Floor, CLOTH, 0.0, false, bell_tent),
    d!("Hide Rack", "Hides", "PROPS+", Mode::Floor, WOOD, 0.0, false, hide_rack),
    d!("Treasure Chest", "Chest", "PROPS+", Mode::Floor, WOOD, 0.0, false, treasure_chest),
    // compound paths: one drag lays paving, edging and the lights along it
    d!("Lamp-lit Lane", "LampLn", "PATHS", Mode::Ground, STONE, 1.0, false, lamp_lane),
    d!("Graveyard Path", "GravePt", "PATHS", Mode::Ground, OLD, 1.0, false, graveyard_path),
    d!("Processional Way", "Process", "PATHS", Mode::Ground, PALE, 1.0, false, processional_way),
    d!("Cobbled Street", "Cobbles", "PATHS", Mode::Ground, STONE, 1.0, false, cobbled_street),
    d!("Dirt Track", "Track", "PATHS", Mode::Ground, OLD, 1.0, false, dirt_track),
    d!("Pilgrim Path", "Pilgrim", "PATHS", Mode::Ground, OLD, 1.0, false, pilgrim_path),
    d!("Ruined Road", "RuinRd", "PATHS", Mode::Ground, STONE, 1.0, false, ruined_road),
    // ground & ruin dressing
    d!("Flagstone Path", "Flags", "GROUNDS", Mode::Ground, STONE, 0.62, false, flagstones),
    d!("Kerb Stones", "Kerb", "GROUNDS", Mode::Ground, STONE, 0.6, false, curb),
    d!("Stone Steps", "Steps", "GROUNDS", Mode::Line, STONE, 0.0, false, steps),
    d!("Bollards", "Bollard", "GROUNDS", Mode::Ground, STONE, 1.6, false, bollards),
    d!("Masonry Pile", "Masonry", "GROUNDS", Mode::Floor, STONE, 0.0, false, masonry_pile),
    d!("Broken Arch", "BrkArch", "GROUNDS", Mode::Floor, STONE, 0.0, false, broken_arch),
    d!("Triumphal Arch", "Triumph", "GROUNDS", Mode::Floor, PALE, 0.0, false, triumphal_arch),
    d!("Rubble", "Rubble", "GROUNDS", Mode::Floor, STONE, 0.0, false, rubble),
    d!("Collapsed Wall", "Collaps", "GROUNDS", Mode::Floor, STONE, 0.0, false, collapsed_wall),
    d!("Dead Tree", "DeadTr", "GROUNDS", Mode::Floor, DARK, 0.0, false, dead_tree),
    d!("Fallen Colossus", "Fallen", "GROUNDS", Mode::Floor, PALE, 0.0, false, fallen_colossus),
    d!("Colossal Sword", "GiantSw", "GROUNDS", Mode::Floor, METAL, 0.0, false, colossal_sword),
    d!("Bridge Ruin", "BrRuin", "GROUNDS", Mode::Deck, STONE, 0.0, false, bridge_ruin),
    d!("Great Chain", "GChain", "GROUNDS", Mode::Line, METAL, 0.0, false, great_chain),
    d!("Toppled Statue", "Toppled", "GROUNDS", Mode::Floor, PALE, 0.0, false, toppled_statue),
    d!("Sword Graves", "SwGrave", "GROUNDS", Mode::Floor, METAL, 0.0, false, sword_graves),
    d!("Hedge", "Hedge", "GROUNDS", Mode::Ground, LEAVES, 1.5, false, hedge),
    d!("Milestone", "Milestn", "GROUNDS", Mode::Floor, OLD, 0.0, false, milestone),
    d!("Stepping Stones", "Steps2", "GROUNDS", Mode::Ground, OLD, 0.75, false, stepping_stones),
    d!("Drain Grate", "Drain", "GROUNDS", Mode::Floor, STONE, 0.0, false, drain_grate),
    d!("Ruined Wall", "RuinWal", "GROUNDS", Mode::Floor, STONE, 0.0, false, ruined_wall),
    d!("Spiked Barricade", "Spikes", "GROUNDS", Mode::Line, DARK, 0.0, false, barricade),
    d!("Pediment", "Pedim", "OPENINGS", Mode::Opening, PALE, 0.0, false, pediment),
    d!("Hood Mould", "HoodMld", "OPENINGS", Mode::Opening, PALE, 0.0, false, hood_mould),
    d!("Oculus Window", "Oculus", "OPENINGS", Mode::Wall, PALE, 0.0, false, oculus_window),
    d!("Pierced Parapet", "Pierced", "WALL TOPS", Mode::Top, STONE, 0.0, false, pierced_parapet),
    d!("Fan Vault", "FanVlt", "CEILINGS", Mode::Room, PLAST, 0.0, false, fan_vault),
    d!("Temple Rotunda", "Rotunda", "GROUNDS", Mode::Floor, PALE, 0.0, false, temple_rotunda),
    d!("Standing Stones", "Stones", "GROUNDS", Mode::Floor, OLD, 0.0, false, standing_stones),
];

pub fn def(name: &str) -> Option<&'static Def> {
    DEFS.iter().find(|d| d.name == name)
}

/// Browser rows in catalogue order: (label, [(name, short)]).
pub fn rows() -> Vec<(&'static str, Vec<(&'static str, &'static str)>)> {
    let mut out: Vec<(&'static str, Vec<(&'static str, &'static str)>)> = Vec::new();
    for d in DEFS {
        match out.iter_mut().find(|r| r.0 == d.row) {
            Some(r) => r.1.push((d.name, d.short)),
            None => out.push((d.row, vec![(d.name, d.short)])),
        }
    }
    out
}

pub fn layer_name(l: u32) -> &'static str {
    match l {
        BASALT => "basalt",
        RUBBLE => "rubble",
        ASHLAR => "ashlar",
        LIME => "limestone",
        TIMBER => "black timber",
        OAK => "oak",
        PLASTER => "plaster",
        MOSSY => "moss stone",
        IRON => "wrought iron",
        BRONZE => "bronze",
        MARBLE => "marble",
        CLOTH_RED => "crimson wool",
        CLOTH_BLUE => "slate blue wool",
        GLASS => "stained glass",
        IVY => "ivy",
        BURLAP => "burlap",
        SLATE => "slate",
        TILE => "clay tile",
        BRICK => "brick",
        _ => "stone",
    }
}

pub fn mode_help(m: Mode) -> &'static str {
    match m {
        Mode::Floor => "click a floor to place",
        Mode::Wall => "click a wall face",
        Mode::Hang => "click a ceiling to hang it",
        Mode::Ground => "drag along the ground (follows the terrain)",
        Mode::Line => "drag from point to point (follows stairs)",
        Mode::Level => "drag a level run",
        Mode::Deck => "drag a deck from point to point (posts reach the ground)",
        Mode::Trim(_) => "click a wall: runs all round the room, stops at doorways",
        Mode::Top => "click the top of a wall or tower: follows its outline",
        Mode::Room => "click a ceiling: fills the room",
        Mode::FloorRoom => "click a floor: covers the whole room floor",
        Mode::Opening => "click beside a door or window: fits it",
        Mode::Corner => "click near an outside corner",
        Mode::Structure => "click a building: doors, windows, tops, rooms and corners all dressed",
        Mode::Scatter => "click the ground: fills the patch round it (size widens the patch)",
    }
}

// ---------------------------------------------------------------- meshes & spawning

pub fn build(p: &Piece) -> Mb {
    build_detail(p, 1.0)
}

/// `build` at a segment `detail` below 1 (a far LOD mesh, `lod.rs`): the same shapes with
/// fewer sides on every lathe, tube, pipe, torus and chain link (`Mb::seg`).
pub fn build_detail(p: &Piece, detail: f32) -> Mb {
    let mut m = Mb { detail, ..Mb::default() };
    (p.def().build)(p, &mut m);
    footing(p, &mut m);
    weather(p, &mut m);
    m
}

/// Floor pieces with a solid base that should stand on a foundation on slopes.
pub fn needs_footing(name: &str) -> bool {
    matches!(
        name,
        "Mausoleum" | "Canopy Tomb" | "Fountain" | "Throne" | "Altar" | "Sarcophagus" | "Obelisk" | "Wayside Cross" | "Ringed Cross" | "Hooded Statue" | "Knight Statue"
            | "Kneeling Angel" | "Urn" | "Column" | "Gothic Pillar" | "Square Pier" | "Broken Column" | "Twisted Column" | "Pinnacle" | "Wayside Shrine"
            | "Grave Lantern" | "Covered Well" | "Ballista" | "Broken Arch" | "Ruined Wall" | "Statue Column" | "Signal Beacon" | "Colossal Statue"
            | "Effigy Tomb" | "Blacksmith Forge" | "Gate Piers" | "Baldachin" | "Market Cross" | "Baptismal Font" | "Triumphal Arch" | "Temple Rotunda" | "Lantern Pillar"
    )
}

/// The piece's base footprint in its own frame (x across, y along local z): the box round
/// every vertex within 0.3 m of the base.
fn base_footprint(p: &Piece, m: &Mb) -> Option<(Vec2, Vec2)> {
    let base = *p.pts.first()?;
    let inv = Quat::from_rotation_y(p.yaw).inverse();
    let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
    for q in &m.md.pos {
        let v = Vec3::from(*q);
        if v.y < base.y + 0.3 {
            let l = inv * (v - base);
            lo = lo.min(Vec2::new(l.x, l.z));
            hi = hi.max(Vec2::new(l.x, l.z));
        }
    }
    (lo.x <= hi.x).then_some((lo, hi))
}

/// The foundation plinth under a piece on a slope (`Piece::found` metres deep).
fn footing(p: &Piece, m: &mut Mb) {
    if p.found <= 0.01 {
        return;
    }
    let Some((lo, hi)) = base_footprint(p, m) else { return };
    let base = p.pts[0];
    let rot = Quat::from_rotation_y(p.yaw);
    let c = (lo + hi) * 0.5;
    let half = ((hi - lo) * 0.5).max(Vec2::splat(0.12));
    // a foundation is rougher, older stone than the monument it carries
    let layer = if p.layer() == BASALT { BASALT } else { MOSSY };
    let (ol, ot) = (m.layer, m.tone);
    m.layer = layer;
    m.tone = 0.36;
    let centre = base + rot * Vec3::new(c.x, 0.0, c.y) - Vec3::Y * (p.found * 0.5 + 0.02);
    m.bx(centre, Vec3::new(half.x + 0.05, p.found * 0.5, half.y + 0.05), rot, 0.03);
    m.layer = ol;
    m.tone = ot;
}

/// On a slope, raises a big floor piece to the uphill ground (a podium at most about 1.6 m
/// tall on the low side) and gives it a foundation plinth reaching into the ground, so it
/// never floats over the downhill side. Pieces standing on built floors are left alone.
pub fn ground_piece(w: &VWorld, p: &mut Piece) {
    p.found = 0.0;
    if !needs_footing(p.def) || p.pts.is_empty() {
        return;
    }
    let base = p.pts[0];
    let under = IVec3::new((base.x / VOXEL).floor() as i32, ((base.y - 0.3) / VOXEL).floor() as i32, (base.z / VOXEL).floor() as i32);
    let v = w.get(under);
    if !(v.solid() && crate::voxel::family(v.mat) == crate::voxel::Family::Terrain) {
        return;
    }
    let m = build(p);
    let Some((lo, hi)) = base_footprint(p, &m) else { return };
    let rot = Quat::from_rotation_y(p.yaw);
    let mut gmin = f32::MAX;
    let mut gmax = f32::MIN;
    for (fx, fz) in [(0.0f32, 0.0f32), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0), (0.5, 0.0), (1.0, 0.5), (0.5, 1.0), (0.0, 0.5), (0.5, 0.5)] {
        let l = Vec3::new(lo.x + (hi.x - lo.x) * fx, 0.0, lo.y + (hi.y - lo.y) * fz);
        let q = base + rot * l;
        let g = trace::ground_at(w, q.x, q.z, base.y + 2.5);
        // ignore wild samples (a cliff edge, an overhang above)
        if (g - base.y).abs() < 4.0 {
            gmin = gmin.min(g);
            gmax = gmax.max(g);
        }
    }
    if gmin > gmax || gmax - gmin < 0.12 {
        return;
    }
    let top = gmax.min(gmin + 1.6) - 0.05;
    p.pts[0].y = top;
    p.found = (top - gmin) + 0.5;
}

/// Moss on the upward faces of stone and wood, more with ruin (vertex colour alpha =
/// 1 - moss; metal, glass, cloth and flames stay clean).
fn weather(p: &Piece, m: &mut Mb) {
    let age = 0.12 + 0.88 * p.ruin;
    for i in 0..m.md.pos.len() {
        let layer = m.md.uv0[i][0] as u32;
        if matches!(layer, IRON | BRONZE | PLASTER | 21 | 22 | 23 | 24 | 25) || m.md.col[i][2] > 0.0 {
            continue;
        }
        let q = Vec3::from(m.md.pos[i]);
        let n = Vec3::from(m.md.nrm[i]);
        let up = ((n.y - 0.3) / 0.55).clamp(0.0, 1.0);
        let blot = 0.5 + 0.5 * ((q.x * 1.7 + (q.z * 2.3).sin() * 1.3).sin() * (q.z * 1.9 + (q.x * 1.1).sin()).sin());
        let moss = (age * up * (0.35 + 0.9 * blot)).clamp(0.0, 0.85);
        m.md.col[i][3] = 1.0 - moss;
    }
}

fn to_mesh(md: crate::mesher::MeshData) -> Mesh {
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, md.pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, md.nrm)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, md.col)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, md.uv0)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, md.uv1)
        .with_inserted_indices(Indices::U32(md.idx))
}

fn bounds(md: &crate::mesher::MeshData) -> (Vec3, Vec3) {
    md.pos.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), p| (lo.min(Vec3::from(*p)), hi.max(Vec3::from(*p))))
}

/// Firelight for pieces that carry flames (no shadows: dozens can burn at once).
fn fire_light(at: Vec3) -> impl Bundle {
    (
        PointLight { color: Color::srgb(1.0, 0.6, 0.3), intensity: 60_000.0, range: 9.0, shadow_maps_enabled: false, ..default() },
        Transform::from_translation(at),
    )
}

pub fn spawn_now(world: &mut World, p: Piece) {
    let mut m = build(&p);
    if m.md.idx.is_empty() {
        return;
    }
    let (lo, hi) = bounds(&m.md);
    // heavy pieces also get a cheap far mesh (lod.rs; none with LOD off or for light pieces)
    let mut far = world.get_resource::<lod::Lod>().and_then(|l| l.far_mesh(&p, &m.md, lo, hi));
    // large-scale sky visibility darkens indirect light (AO) indoors
    if let Some(vw) = world.get_resource::<crate::state::Vw>() {
        crate::mesher::sky::shade_arch(&vw.0, &mut m.md, lo, hi);
        if let Some((f, _)) = far.as_mut() {
            crate::mesher::sky::shade_arch(&vw.0, f, lo, hi);
        }
    }
    let lights = m.lights.clone();
    let tinted = m.tinted.clone();
    let fogs = m.fog.clone();
    let fog_assets = world.get_resource::<crate::fog::FogAssets>().map(|fa| fa.tex.clone());
    // the cell batch renders the piece once it settles (batch.rs); it keeps a copy of its geometry
    // (not of a piece with a far mesh: a batch draws at every distance, so it keeps its LOD)
    let geo = (far.is_none() && world.get_resource::<batch::Batcher>().is_some_and(|b| b.on)).then(|| batch::PieceGeo(batch::copy(&m.md)));
    let mat = world.resource::<ArchAssets>().mat.clone();
    let cols = PieceCollider(colliders(&p, lo, hi));
    let floors = PieceFloor(floors_of(&p));
    let (mut e, lods) = match far {
        // the near and far meshes are children; the piece keeps bounds, colliders, lights, fog
        Some((f, err)) => {
            let kids = lod::children(world, m.md, f, err, lo, hi, &mat);
            (world.spawn((Transform::default(), Visibility::default(), PieceBounds(lo, hi), cols, floors, p)), kids)
        }
        None => {
            let mesh = world.resource_mut::<Assets<Mesh>>().add(to_mesh(m.md));
            (world.spawn((Mesh3d(mesh), MeshMaterial3d(mat), Transform::default(), Visibility::default(), PieceBounds(lo, hi), cols, floors, p)), Vec::new())
        }
    };
    if let Some(g) = geo {
        e.insert(g);
    }
    e.with_children(|c| {
        for k in lods {
            c.spawn(k);
        }
        if let Some(tex) = &fog_assets {
            for (fc, size, yaw) in &fogs {
                c.spawn(crate::fog::volume(tex, crate::fog::gate_preset(), *fc, *size, *yaw));
            }
        }
        for (at, col, lm) in tinted {
            c.spawn((PointLight { color: Color::srgb(col[0], col[1], col[2]), intensity: lm, range: 8.0, shadow_maps_enabled: false, ..default() }, Transform::from_translation(at)));
        }
        for l in lights {
            c.spawn(fire_light(l));
        }
    });
}

pub fn spawn_cmd(commands: &mut Commands, p: Piece) {
    commands.queue(move |world: &mut World| spawn_now(world, p));
}

pub fn despawn_cmd(commands: &mut Commands, id: u32) {
    commands.queue(move |world: &mut World| {
        let mut q = world.query::<(Entity, &Piece)>();
        let ents: Vec<Entity> = q.iter(world).filter(|(_, p)| p.id == id).map(|(e, _)| e).collect();
        for e in ents {
            world.entity_mut(e).despawn();
        }
        // the E selection goes with its piece (Apply would rebuild a copy of an undone piece)
        if let Some(mut t) = world.get_resource_mut::<ArchTool>() {
            if t.selected.as_ref().is_some_and(|(p, _, _)| p.id == id) {
                t.selected = None;
            }
            t.multi.retain(|(p, _, _)| p.id != id);
        }
    });
}

/// Rebuilds the selected piece with the tool's material, ruin and size (one undo step).
pub fn apply_selected(t: &mut ArchTool, hist: &mut History, commands: &mut Commands) -> Option<String> {
    let (old, lo, hi) = t.selected.clone()?;
    let mut new = old.clone();
    new.id = new_id();
    new.mat = t.mat % new.def().mats.len() as u8;
    // a new material from the panel takes the place of a paint mode texture
    if new.mat != old.mat {
        new.paint = None;
    }
    new.ruin = t.ruin;
    new.scale = t.scale;
    new.seed = t.seed;
    if matches!(new.def().mode, Mode::Floor | Mode::Hang) {
        new.yaw = t.yaw;
    }
    despawn_cmd(commands, old.id);
    spawn_cmd(commands, new.clone());
    let msg = format!("{} rebuilt - Y undoes", new.def);
    hist.undo.push(Step { arch: vec![new.clone()], arch_del: vec![old], label: format!("Edit {}", new.def), ..Default::default() });
    hist.redo.clear();
    t.selected = Some((new, lo, hi));
    Some(msg)
}

/// The placed piece the ray (from `o` along `d`) really meets before `max_t`, with its bounds
/// (paint mode's aim, texpaint.rs).
pub fn piece_at(ctx: &mut ArchCtx, o: Vec3, d: Vec3, max_t: f32) -> Option<(Piece, Vec3, Vec3)> {
    pick(ctx.pieces.iter(), &mut ctx.pick, o, d, max_t).map(|(p, b, _)| (p.clone(), b.0, b.1))
}

/// Paint mode: rebuilds `olds` with texture override `l` (None: the def's own materials) as
/// new pieces, one undo step; the selection follows them. How many changed.
pub fn repaint(t: &mut ArchTool, hist: &mut History, commands: &mut Commands, olds: Vec<(Piece, Vec3, Vec3)>, l: Option<u8>, label: String) -> usize {
    let (mut news, mut dels) = (Vec::new(), Vec::new());
    let mut seen = std::collections::HashSet::new();
    for (old, lo, hi) in olds {
        if old.paint == l || !seen.insert(old.id) {
            continue;
        }
        let mut new = old.clone();
        new.id = new_id();
        new.paint = l;
        despawn_cmd(commands, old.id);
        spawn_cmd(commands, new.clone());
        if t.selected.as_ref().is_some_and(|s| s.0.id == old.id) {
            t.selected = Some((new.clone(), lo, hi));
        }
        for m in t.multi.iter_mut().filter(|m| m.0.id == old.id) {
            *m = (new.clone(), lo, hi);
        }
        news.push(new);
        dels.push(old);
    }
    let n = news.len();
    if n > 0 {
        hist.undo.push(Step { arch: news, arch_del: dels, label, ..Default::default() });
        hist.redo.clear();
    }
    n
}

/// G (dup = false) picks the selected piece up, Ctrl+D (dup = true) a copy of it (same
/// parameters, a new id when put down): it follows the aim until LMB puts it down.
/// Drag to move is on: LMB pressed on the outlined piece and dragged picks it up (`aim`). The
/// main tree wires this to pointer mode; here `WP_DRAG_MOVE` or the script's `dragmove on`.
static DRAG_MOVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_drag_moves(on: bool) {
    DRAG_MOVE.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn drag_moves() -> bool {
    static ENV: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    DRAG_MOVE.load(std::sync::atomic::Ordering::Relaxed) || *ENV.get_or_init(|| std::env::var_os("WP_DRAG_MOVE").is_some())
}

/// How far the aim turns (cos of ~0.6 deg) before a press on a piece becomes a drag.
const DRAG_COS: f32 = 0.999_945;

/// Pointer mode: the cos of the angle a few pixels of pointer travel turn the aim (main.rs's
/// `pointer_nav` writes it each frame; 0 = off, `DRAG_COS` then).
static DRAG_PX_COS: AtomicU32 = AtomicU32::new(0);

pub fn set_drag_cos(c: f32) {
    DRAG_PX_COS.store(c.to_bits(), Ordering::Relaxed);
}

fn drag_cos() -> f32 {
    let c = f32::from_bits(DRAG_PX_COS.load(Ordering::Relaxed));
    if c > 0.99 && c < 1.0 { c } else { DRAG_COS }
}

/// A piece's size range (`scale`, as Alt+wheel): a scaled area clamps its details to it.
pub const SCALE_MIN: f32 = 0.5;
pub const SCALE_MAX: f32 = 2.5;

/// How far (m, across) a held piece reaches for a piece to snap to.
pub const SNAP_R: f32 = 0.4;

pub fn start_move(t: &mut ArchTool, commands: &mut Commands, dup: bool) -> Option<String> {
    if t.moving.is_some() || t.rotating.is_some() {
        return None;
    }
    let sel = t.selected.take()?;
    let others = std::mem::take(&mut t.multi);
    t.arr = None;
    if !dup {
        // the originals hide while held; `cancel_move` brings them back
        despawn_cmd(commands, sel.0.id);
        for o in &others {
            despawn_cmd(commands, o.0.id);
        }
    }
    let name = if others.is_empty() { sel.0.def.to_string() } else { format!("{} pieces", others.len() + 1) };
    t.moving = Some(Grab { piece: sel.0.clone(), base: defining(&sel.0), start: None, dup, sel, others });
    t.drag = None;
    t.key = 0;
    Some(format!("{} {name}: aim, LMB puts it down (Ctrl: a copy), RMB / Esc cancels, R / Shift+R turn", if dup { "copy of" } else { "moving" }))
}

/// Puts a held piece back (RMB, Esc, Y, the panel, or another tool picked): no history.
pub fn cancel_move(t: &mut ArchTool, commands: &mut Commands) -> Option<String> {
    let g = t.moving.take()?;
    t.key = 0;
    if !g.dup {
        spawn_cmd(commands, g.sel.0.clone());
        for o in &g.others {
            spawn_cmd(commands, o.0.clone());
        }
    }
    let msg = format!("{} {} cancelled", g.sel.0.def, if g.dup { "copy" } else { "move" });
    t.selected = Some(g.sel);
    t.multi = g.others;
    Some(msg)
}

/// Delete (or the panel's Remove) removes the selected piece: one undo step, as RMB on it.
pub fn remove_selected(t: &mut ArchTool, hist: &mut History, commands: &mut Commands) -> Option<String> {
    if t.rotating.is_some() {
        return None;
    }
    let (p, _, _) = t.selected.take()?;
    // the whole selection goes (Shift+click pieces too), one undo step
    let mut gone = vec![p];
    gone.extend(std::mem::take(&mut t.multi).into_iter().map(|m| m.0));
    t.arr = None;
    for q in &gone {
        despawn_cmd(commands, q.id);
    }
    let (msg, label) = if gone.len() > 1 { (format!("removed {} pieces - Y brings them back", gone.len()), format!("Remove {} pieces", gone.len())) } else { (format!("removed {} - Y brings it back", gone[0].def), "Remove detail".to_string()) };
    hist.undo.push(Step { arch_del: gone, label, ..Default::default() });
    hist.redo.clear();
    Some(msg)
}

/// Delete while holding: a moved piece is removed (one undo step), a copy is dropped.
fn drop_held(t: &mut ArchTool, hist: &mut History) -> Option<String> {
    let g = t.moving.take()?;
    t.key = 0;
    if g.dup {
        t.selected = Some(g.sel);
        t.multi = g.others;
        return Some("copy dropped".into());
    }
    let msg = format!("removed {} - Y brings it back", g.sel.0.def);
    let mut gone = vec![g.sel.0];
    gone.extend(g.others.into_iter().map(|o| o.0));
    hist.undo.push(Step { arch_del: gone, label: "Remove detail".into(), ..Default::default() });
    hist.redo.clear();
    Some(msg)
}

/// Q (or the panel's Rotate) on the selected piece starts a rotate (see `Rotate`).
pub fn start_rotate(t: &mut ArchTool) -> Option<String> {
    if t.moving.is_some() || t.rotating.is_some() {
        return None;
    }
    let d = t.selected.as_ref()?.0.def();
    if !matches!(d.mode, Mode::Floor | Mode::Hang | Mode::Line | Mode::Level | Mode::Ground | Mode::Deck) {
        return Some(format!("{} is fitted to its wall, room, opening or outline: it can't rotate (G moves it)", d.name));
    }
    // the selection travels with the rotate (despawning a sweeping original would drop it);
    // Q turns one piece round a centre, so the rest of a several-piece selection drops out
    t.multi.clear();
    t.arr = None;
    let sel = t.selected.take()?;
    t.rotating = Some(Rotate { sel, pivot: None, arm: None, angle: 0.0, copy: false, hidden: false, typed: String::new(), after: None, closing: false });
    t.key = 0;
    Some(format!("rotate {}: LMB sets the centre (Q: its own centre)", d.name))
}

/// Ends a rotate without putting anything down (RMB, Esc, Y, the panel, another tool): a
/// sweeping original comes back where it was; copies already put down stay.
pub fn cancel_rotate(t: &mut ArchTool, commands: &mut Commands) -> Option<String> {
    let r = t.rotating.take()?;
    t.key = 0;
    t.preview = None;
    if r.hidden {
        spawn_cmd(commands, r.sel.0.clone());
    }
    if r.after.is_some() {
        // the copy put down is selected already
        return Some("rotate done".into());
    }
    let msg = format!("{} rotate cancelled", r.sel.0.def);
    t.selected = Some(r.sel);
    Some(msg)
}

/// The point Q puts the protractor on: a Floor or Hang piece's anchor, the middle of a run.
fn own_centre(p: &Piece) -> Vec3 {
    let base = defining(p);
    match p.def().mode {
        Mode::Floor | Mode::Hang => p.pts[0],
        _ => base.iter().copied().sum::<Vec3>() / base.len().max(1) as f32,
    }
}

/// The piece turned `a` radians about a vertical axis through `pivot`: Floor and Hang pieces
/// orbit with their anchor and turn with it (a floor piece is seated on the floor at its new
/// spot and a column re-reaches the ceiling), runs turn their defining points and are rebuilt
/// on the ground. None for pieces fitted to a wall, opening, room or outline.
fn rotate_about(w: &VWorld, p: &Piece, pivot: Vec3, a: f32) -> Option<Piece> {
    use std::f32::consts::{PI, TAU};
    let d = p.def();
    let r = Quat::from_rotation_y(a);
    let orbit = |q: Vec3| {
        let v = r * (q - pivot);
        Vec3::new(pivot.x + v.x, q.y, pivot.z + v.z)
    };
    let mut new = p.clone();
    match d.mode {
        Mode::Floor | Mode::Hang => {
            new.yaw = (new.yaw + a + PI).rem_euclid(TAU) - PI;
            for q in new.pts.iter_mut() {
                *q = orbit(*q);
            }
            if d.mode == Mode::Floor {
                let q0 = new.pts[0];
                let y = trace::ground_at(w, q0.x, q0.z, q0.y + 1.0);
                let mut q = Vec3::new(q0.x, if (y - q0.y).abs() < 8.0 { y } else { q0.y }, q0.z);
                let under = IVec3::new((q.x / VOXEL).floor() as i32, ((q.y - 0.25) / VOXEL).floor() as i32, (q.z / VOXEL).floor() as i32);
                if crate::voxel::family(w.get(under).mat) == crate::voxel::Family::Terrain {
                    q = trace::settle(w, q, 0.6 * new.scale);
                }
                if d.auto_h {
                    new.h = trace::ceiling_above(w, q + Vec3::Y * 0.3, 12.0).map(|c| c - q.y).unwrap_or(4.0 * new.scale).max(1.6);
                } else if let Some(c) = trace::ceiling_above(w, q + Vec3::Y * 0.3, 12.0) {
                    new.h = c - q.y;
                }
                let dy = q.y - q0.y;
                for q2 in new.pts.iter_mut() {
                    q2.y += dy;
                }
                ground_piece(w, &mut new);
            }
        }
        Mode::Line | Mode::Level | Mode::Ground | Mode::Deck => {
            let base: Vec<Vec3> = defining(p).into_iter().map(orbit).collect();
            reshape(w, &mut new, &base);
        }
        _ => return None,
    }
    new.nrm = r * new.nrm;
    new.dir = r * new.dir;
    Some(new)
}

/// The rotate tool's protractor: a ring with 15 degree ticks round `c` (longer every 90), the
/// reference arm (blue) and the swept angle (gold).
fn protractor(g: &mut Gizmos, c: Vec3, rad: f32, arm: Option<Vec3>, a: f32) {
    use std::f32::consts::TAU;
    let blue = Color::srgb(0.35, 0.6, 1.0);
    let gold = Color::srgb(1.0, 0.85, 0.25);
    let c = c + Vec3::Y * 0.04;
    let ry = Quat::from_rotation_y;
    let base = arm.unwrap_or(Vec3::X);
    for i in 0..64 {
        let (a0, a1) = (i as f32 / 64.0 * TAU, (i + 1) as f32 / 64.0 * TAU);
        g.line(c + ry(a0) * base * rad, c + ry(a1) * base * rad, blue);
    }
    for i in 0..24 {
        let d = ry(i as f32 * TAU / 24.0) * base;
        g.line(c + d * (rad * if i % 6 == 0 { 0.75 } else { 0.9 }), c + d * rad, blue);
    }
    g.line(c - Vec3::X * (rad * 0.08), c + Vec3::X * (rad * 0.08), gold);
    g.line(c - Vec3::Z * (rad * 0.08), c + Vec3::Z * (rad * 0.08), gold);
    g.line(c, c + Vec3::Y * (rad * 0.3), blue);
    if let Some(arm) = arm {
        g.line(c, c + arm * (rad * 1.3), blue);
        g.line(c, c + ry(a) * arm * (rad * 1.3), gold);
        let n = ((a.abs() / (TAU / 96.0)).ceil() as usize).max(1);
        for i in 0..n {
            let (t0, t1) = (a * i as f32 / n as f32, a * (i + 1) as f32 / n as f32);
            g.line(c + ry(t0) * arm * (rad * 0.5), c + ry(t1) * arm * (rad * 0.5), gold);
        }
    }
}

/// One frame of a rotate (see `Rotate`): the protractor, the preview and the keys. Returns
/// the status line.
#[allow(clippy::too_many_arguments)]
fn rotate_step(
    t: &mut ArchTool,
    assets: Option<&ArchAssets>,
    w: &mut VWorld,
    hist: &mut History,
    commands: &mut Commands,
    gizmos: &mut Gizmos,
    meshes: &mut Assets<Mesh>,
    cam: Vec3,
    fwd: Vec3,
    aimp: Vec3,
    keys: &ButtonInput<KeyCode>,
    mouse: &ButtonInput<MouseButton>,
) -> Option<String> {
    use std::f32::consts::TAU;
    if t.rotating.as_ref().is_some_and(|r| r.closing) {
        t.rotating = None;
        t.preview = None;
        t.key = 0;
        return None;
    }
    if mouse.just_pressed(MouseButton::Right) || keys.just_pressed(KeyCode::Escape) {
        return cancel_rotate(t, commands);
    }
    let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    let r = t.rotating.as_mut()?;
    let name = r.sel.0.def;
    // ---- the Measurements box: an angle, or x4 / /4 after a copy
    for (k, c) in [
        (KeyCode::Digit0, '0'), (KeyCode::Digit1, '1'), (KeyCode::Digit2, '2'), (KeyCode::Digit3, '3'), (KeyCode::Digit4, '4'),
        (KeyCode::Digit5, '5'), (KeyCode::Digit6, '6'), (KeyCode::Digit7, '7'), (KeyCode::Digit8, '8'), (KeyCode::Digit9, '9'),
        (KeyCode::Numpad0, '0'), (KeyCode::Numpad1, '1'), (KeyCode::Numpad2, '2'), (KeyCode::Numpad3, '3'), (KeyCode::Numpad4, '4'),
        (KeyCode::Numpad5, '5'), (KeyCode::Numpad6, '6'), (KeyCode::Numpad7, '7'), (KeyCode::Numpad8, '8'), (KeyCode::Numpad9, '9'),
        (KeyCode::Period, '.'), (KeyCode::NumpadDecimal, '.'), (KeyCode::Minus, '-'), (KeyCode::NumpadSubtract, '-'),
        (KeyCode::KeyX, 'x'), (KeyCode::NumpadMultiply, 'x'), (KeyCode::Slash, '/'), (KeyCode::NumpadDivide, '/'),
    ] {
        if keys.just_pressed(k) && r.typed.len() < 12 {
            r.typed.push(c);
        }
    }
    if keys.just_pressed(KeyCode::Backspace) {
        r.typed.pop();
    }
    let enter = keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::NumpadEnter);
    let click = mouse.just_pressed(MouseButton::Left);
    // ---- a copy is down: x4 / /4 + Enter copy it round the same centre
    if let Some((src, a)) = r.after.clone() {
        if click || keys.just_pressed(KeyCode::KeyQ) {
            t.rotating = None;
            return Some("rotate done".into());
        }
        if enter {
            let txt = std::mem::take(&mut r.typed);
            let (div, num) = match txt.strip_prefix('/') {
                Some(s) => (true, s),
                None => (false, txt.trim_matches('x')),
            };
            let Ok(n) = num.parse::<usize>() else {
                return Some(format!("{name} copy placed | type x4 or /4, then Enter (not \"{txt}\")"));
            };
            if src.def().row == "PATHS" {
                return Some("paths can't be copied round a centre".into());
            }
            let n = n.clamp(1, 72);
            let angles: Vec<f32> = if div { (1..n).map(|k| a * k as f32 / n as f32).collect() } else { (2..=n).map(|k| a * k as f32).collect() };
            let pivot = r.pivot.unwrap_or_default();
            let mut made = Vec::new();
            for ak in angles {
                if let Some(mut p) = rotate_about(w, &src, pivot, ak) {
                    p.id = new_id();
                    spawn_cmd(commands, p.clone());
                    made.push(p);
                }
            }
            let count = made.len();
            if count > 0 {
                hist.undo.push(Step { arch: made, label: format!("Rotate copies of {name}"), ..Default::default() });
                hist.redo.clear();
            }
            r.closing = true;
            return Some(format!("{count} more {name} copies round the centre - Y undoes"));
        }
        return Some(format!("{name} copy placed | type x4 + Enter for 4 copies round the centre, /4 divides the angle [{}] | LMB / Esc done", r.typed));
    }
    // ---- Ctrl toggles a rotated copy (the original stays put)
    if keys.just_pressed(KeyCode::ControlLeft) || keys.just_pressed(KeyCode::ControlRight) {
        r.copy = !r.copy;
        if r.copy && r.hidden {
            spawn_cmd(commands, r.sel.0.clone());
            r.hidden = false;
        } else if !r.copy && !r.hidden && r.arm.is_some() {
            despawn_cmd(commands, r.sel.0.id);
            r.hidden = true;
        }
    }
    let copy_s = if r.copy { "ON" } else { "off" };
    // ---- 1: the centre (snaps to the piece's own centre within 0.75 m, else to 0.25 m)
    let own = own_centre(&r.sel.0);
    let Some(pivot) = r.pivot else {
        let snap = |v: f32| (v / 0.25).round() * 0.25;
        let c = if keys.just_pressed(KeyCode::KeyQ) || Vec2::new(aimp.x - own.x, aimp.z - own.z).length() < 0.75 { own } else { Vec3::new(snap(aimp.x), aimp.y, snap(aimp.z)) };
        protractor(gizmos, c, (cam.distance(c) * 0.12).clamp(0.4, 6.0), None, 0.0);
        gizmos.line(own, own + Vec3::Y * 0.8, Color::srgb(1.0, 0.85, 0.25));
        if click || keys.just_pressed(KeyCode::KeyQ) {
            r.pivot = Some(c);
            return Some(format!("rotate {name}: LMB sets the reference arm, or type an angle + Enter | Ctrl copy {copy_s}"));
        }
        return Some(format!("rotate {name}: LMB sets the centre (Q: its own centre) | Ctrl copy {copy_s} | RMB / Esc cancel"));
    };
    // the aim on the protractor's plane (horizontal through the centre)
    let tt = if fwd.y.abs() > 1e-3 { (pivot.y - cam.y) / fwd.y } else { -1.0 };
    let on = if tt > 0.0 && tt < 300.0 { cam + fwd * tt } else { Vec3::new(aimp.x, pivot.y, aimp.z) };
    let v = Vec3::new(on.x - pivot.x, 0.0, on.z - pivot.z);
    let rad = (cam.distance(pivot) * 0.12).clamp(0.4, 6.0);
    let typed_a = r.typed.parse::<f32>().ok();
    // ---- 2: the reference arm (snaps to the 15 degree directions, Shift free)
    let arm = match r.arm {
        Some(a) => a,
        None => {
            let mut dir = if v.length() > 0.05 { v.normalize() } else { Vec3::X };
            if !shift {
                let a0 = (-dir.z).atan2(dir.x);
                let s = (a0 / 15f32.to_radians()).round() * 15f32.to_radians();
                if (a0 - s).abs() < 4f32.to_radians() {
                    dir = Vec3::new(s.cos(), 0.0, -s.sin());
                }
            }
            if !(click || (enter && typed_a.is_some())) {
                protractor(gizmos, pivot, rad, Some(dir), 0.0);
                return Some(format!("rotate {name}: LMB sets the reference arm, or type an angle + Enter [{}] | Ctrl copy {copy_s}", r.typed));
            }
            r.arm = Some(dir);
            if !r.copy {
                // the original sweeps as the preview; RMB / Esc bring it back
                despawn_cmd(commands, r.sel.0.id);
                r.hidden = true;
            }
            if !(enter && typed_a.is_some()) {
                // the click that set the arm doesn't also put the piece down
                protractor(gizmos, pivot, rad, Some(dir), 0.0);
                return Some(format!("ROTATE {name}  0.0 deg | sweep round, LMB put down | type an angle + Enter | Shift free | Ctrl copy {copy_s} | RMB / Esc cancel"));
            }
            dir
        }
    };
    // ---- 3: the sweep (15 degree snaps, Shift free to a quarter degree), or the typed angle
    if v.length() > 0.05 {
        let vn = v.normalize();
        let raw = arm.cross(vn).y.atan2(arm.dot(vn));
        // unwrapped next to the last angle, so a sweep can pass half a turn
        let mut aa = raw + ((r.angle - raw) / TAU).round() * TAU;
        let step = if shift { 0.25f32.to_radians() } else { 15f32.to_radians() };
        let s = (aa / step).round() * step;
        if shift || (aa - s).abs() < 3.5f32.to_radians() {
            aa = s;
        }
        r.angle = aa;
    }
    let a = typed_a.map(|d| d.to_radians()).unwrap_or(r.angle);
    protractor(gizmos, pivot, rad, Some(arm), a);
    let pv = rotate_about(w, &r.sel.0, pivot, a);
    if let Some(p) = &pv {
        let k = key_of(p);
        if k != t.key {
            t.key = k;
            if let Some(ast) = assets {
                let m = build(p);
                if !m.md.idx.is_empty() {
                    let _ = meshes.insert(&ast.ghost, to_mesh(m.md));
                }
            }
        }
        t.preview = Some(p.clone());
    }
    let deg = a.to_degrees();
    if let (true, Some(mut p)) = (click || enter, pv) {
        let old = r.sel.0.clone();
        let (lo, hi) = (r.sel.1, r.sel.2);
        let dv = p.pts.first().copied().unwrap_or_default() - old.pts.first().copied().unwrap_or_default();
        t.key = 0;
        t.preview = None;
        t.yaw = p.yaw;
        if r.copy {
            put_down(w, hist, commands, &mut p, None, format!("Rotate copy of {name}"));
            r.after = Some((old, a));
            r.typed.clear();
            t.selected = Some((p, lo + dv, hi + dv));
            return Some(format!("{name} copy rotated {deg:.1} deg | type x4 + Enter for 4 copies round the centre, /4 divides the angle | LMB / Esc done"));
        }
        put_down(w, hist, commands, &mut p, Some(old), format!("Rotate {name}"));
        r.hidden = false;
        r.closing = true;
        t.selected = Some((p, lo + dv, hi + dv));
        return Some(format!("{name} rotated {deg:.1} deg - Y undoes"));
    }
    let typed = if r.typed.is_empty() { String::new() } else { format!(" [typed {}]", r.typed) };
    Some(format!("ROTATE {name}  {deg:.1} deg{typed} | LMB put down | type an angle + Enter | Shift free | Ctrl copy {copy_s} | RMB / Esc cancel"))
}

/// R / Shift+R on the selected piece: turns it `deg` degrees, one undo step.
fn turn_selected(t: &mut ArchTool, w: &mut VWorld, hist: &mut History, commands: &mut Commands, deg: f32) -> String {
    let Some((old, lo, hi)) = t.selected.clone() else { return String::new() };
    let d = old.def();
    let mut new = old.clone();
    let mut base = defining(&old);
    if !turn_pts(d.mode, &mut new.yaw, &mut base, deg.to_radians()) {
        let m = format!("{} is fitted to its wall, room, opening or outline: it can't turn (G moves it)", d.name);
        crate::ui::toast(m.clone());
        return m;
    }
    if matches!(d.mode, Mode::Floor | Mode::Hang) {
        if new.found > 0.0 {
            // a footing on a slope is re-seated for the turned footprint
            new.pts[0].y = trace::settle(w, new.pts[0], 0.6 * new.scale).y;
            ground_piece(w, &mut new);
        }
    } else {
        reshape(w, &mut new, &base);
    }
    despawn_cmd(commands, old.id);
    put_down(w, hist, commands, &mut new, Some(old), format!("Turn {}", d.name));
    t.yaw = new.yaw;
    t.selected = Some((new, lo, hi));
    format!("{} turned {deg:.0} deg - Y undoes", d.name)
}

/// R / Shift+R with several pieces selected: they all turn `deg` about their common centre
/// (each as Q would turn it, seated where it lands) in one undo step; pieces fitted to a wall,
/// room, opening or outline stay where they are.
fn turn_all(t: &mut ArchTool, w: &mut VWorld, hist: &mut History, commands: &mut Commands, deg: f32) -> String {
    let mut all: Vec<(Piece, Vec3, Vec3)> = t.selected.take().into_iter().collect();
    all.append(&mut t.multi);
    let c = all.iter().map(|(p, ..)| own_centre(p)).sum::<Vec3>() / all.len().max(1) as f32;
    let (mut new, mut old, mut sel, mut kept) = (Vec::new(), Vec::new(), Vec::new(), 0);
    for (p, lo, hi) in all {
        match rotate_about(w, &p, c, deg.to_radians()) {
            Some(mut q) => {
                q.id = new_id();
                despawn_cmd(commands, p.id);
                spawn_cmd(commands, q.clone());
                new.push(q.clone());
                old.push(p);
                sel.push((q, lo, hi));
            }
            None => {
                kept += 1;
                sel.push((p, lo, hi));
            }
        }
    }
    let n = new.len();
    if n > 0 {
        hist.undo.push(Step { arch: new, arch_del: old, label: format!("Turn {n} pieces"), ..Default::default() });
        hist.redo.clear();
    }
    let mut it = sel.into_iter();
    t.selected = it.next();
    t.multi = it.collect();
    t.arr = None;
    let note = if kept > 0 { format!(" ({kept} fitted to a wall, room or opening stayed)") } else { String::new() };
    format!("{n} pieces turned {deg:.0} deg about their centre - Y undoes{note}")
}

/// `q` moved by `dv` and seated where it lands (a floor piece on the floor there, a run rebuilt
/// on the ground; wall and room pieces move as they are): how the rest of a selection follows
/// the dragged piece, and how array copies stand.
fn shifted(w: &VWorld, q: &Piece, dv: Vec3) -> Piece {
    let mut m = q.clone();
    for v in &mut m.pts {
        *v += dv;
    }
    let pivot = m.pts.first().copied().unwrap_or_default();
    rotate_about(w, &m, pivot, 0.0).unwrap_or(m)
}

/// Appends a mesh's triangles to another (the held selection's one ghost).
fn append_md(a: &mut crate::mesher::MeshData, b: crate::mesher::MeshData) {
    let o = a.pos.len() as u32;
    a.pos.extend(b.pos);
    a.nrm.extend(b.nrm);
    a.col.extend(b.col);
    a.uv0.extend(b.uv0);
    a.uv1.extend(b.uv1);
    a.idx.extend(b.idx.into_iter().map(|i| i + o));
}

/// An array's copies as multiples of the copy's offset, counted from the copy: x`n` adds
/// copies at 1..n-1 more offsets (n copies in all, as SketchUp), /`n` puts n - 1 between the
/// original and the copy.
pub fn array_steps(n: usize, div: bool) -> Vec<f32> {
    let n = n.clamp(1, ARRAY_MAX);
    if div {
        (1..n).map(|k| k as f32 / n as f32 - 1.0).collect()
    } else {
        (1..n).map(|k| k as f32).collect()
    }
}

/// The Measurements box after a copy: "x5" / "*5" / "5x" (copies in all) or "/5" (between).
pub fn array_typed(s: &str) -> Option<(usize, bool)> {
    let (div, num) = match s.strip_prefix('/') {
        Some(r) => (true, r),
        None => (false, s.trim_matches('x')),
    };
    num.parse::<usize>().ok().filter(|n| *n >= 1).map(|n| (n, div))
}

/// Right after a copy (see `PieceArr`): x5 / /5 + Enter put the copies down (one undo step);
/// a click or an edit key ends it and does its own job.
#[allow(clippy::too_many_arguments)]
fn array_step(t: &mut ArchTool, w: &VWorld, hist: &mut History, commands: &mut Commands, gizmos: &mut Gizmos, keys: &ButtonInput<KeyCode>, mouse: &ButtonInput<MouseButton>, ctrl: bool) -> Option<String> {
    t.arr.as_ref()?;
    let ends = mouse.just_pressed(MouseButton::Left)
        || mouse.just_pressed(MouseButton::Right)
        || [KeyCode::Escape, KeyCode::KeyG, KeyCode::KeyQ, KeyCode::KeyR, KeyCode::KeyE, KeyCode::Delete].iter().any(|k| keys.just_pressed(*k))
        || (ctrl && keys.just_pressed(KeyCode::KeyD));
    if ends {
        t.arr = None;
        return None;
    }
    let a = t.arr.as_mut()?;
    for (k, c) in ARR_KEYS {
        if keys.just_pressed(k) {
            if c == 'x' || c == '/' {
                a.typed = c.to_string();
            } else if !a.typed.is_empty() && a.typed.len() < 4 {
                a.typed.push(c);
            }
        }
    }
    if keys.just_pressed(KeyCode::Backspace) {
        a.typed.pop();
    }
    if a.typed.is_empty() {
        return None;
    }
    if !(keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::NumpadEnter)) {
        // typing: the selection stays outlined (the hand's own drawing is skipped this frame)
        for (_, lo, hi) in t.selected.iter().chain(t.multi.iter()) {
            gizmos.cube(Transform::from_translation((*lo + *hi) * 0.5).with_scale(*hi - *lo + Vec3::splat(0.1)), Color::srgb(1.0, 0.9, 0.2));
        }
        return Some(format!("copy array [{}]: Enter makes it (x5: 5 copies in all at the offset, /5: 5 evenly up to the copy)", t.arr.as_ref()?.typed));
    }
    let a = t.arr.take()?;
    let Some((n, div)) = array_typed(&a.typed) else {
        return Some(format!("type x5 or /5, then Enter (not \"{}\")", a.typed));
    };
    let mut made = Vec::new();
    for s in array_steps(n, div) {
        for p in a.first.iter().filter(|p| p.def().row != "PATHS") {
            let mut q = shifted(w, p, a.dv * s);
            q.id = new_id();
            spawn_cmd(commands, q.clone());
            made.push(q);
        }
    }
    let count = made.len();
    if count > 0 {
        hist.undo.push(Step { arch: made, label: format!("Array {} of {}", a.typed, a.first.len()), ..Default::default() });
        hist.redo.clear();
    }
    Some(format!("{count} more copies {} - Y undoes", if div { "evenly up to the copy" } else { "at the same offset" }))
}

/// Turns a piece `a` radians: Floor and Hang pieces about their anchor (yaw), runs (Line, Level,
/// Ground, Deck) by turning their defining points about the centroid. Pieces fitted to a wall,
/// opening, room or outline can't turn (false).
fn turn_pts(m: Mode, yaw: &mut f32, pts: &mut [Vec3], a: f32) -> bool {
    use std::f32::consts::{PI, TAU};
    match m {
        Mode::Floor | Mode::Hang => *yaw = (*yaw + a + PI).rem_euclid(TAU) - PI,
        Mode::Line | Mode::Level | Mode::Ground | Mode::Deck if !pts.is_empty() => {
            let c = pts.iter().copied().sum::<Vec3>() / pts.len() as f32;
            let r = Quat::from_rotation_y(a);
            for q in pts.iter_mut() {
                *q = c + r * (*q - c);
            }
        }
        _ => return false,
    }
    true
}

/// The points a run is rebuilt from: Ground runs and PATHS from their ends, decks from their
/// deck line; every other piece keeps all its points.
fn defining(p: &Piece) -> Vec<Vec3> {
    let d = p.def();
    let n = p.pts.len();
    if n >= 2 && d.row == "PATHS" {
        vec![p.pts[0], p.pts[(p.w as usize).clamp(2, n) - 1]]
    } else if n >= 2 && d.mode == Mode::Ground {
        vec![p.pts[0], p.pts[n - 1]]
    } else if n >= 2 && d.mode == Mode::Deck {
        vec![p.pts[0], p.pts[1]]
    } else {
        p.pts.clone()
    }
}

/// Rebuilds a run's points from its defining points the way placing builds them: Ground posts
/// and PATHS samples follow the terrain, deck posts reach down to the ground.
fn reshape(w: &VWorld, p: &mut Piece, base: &[Vec3]) {
    let d = p.def();
    let (Some(&a), Some(&b)) = (base.first(), base.last()) else { return };
    if base.len() >= 2 && d.row == "PATHS" {
        let c = ground_pts(w, a, b, d.spacing);
        p.w = c.len() as f32;
        p.pts = path_samples(w, &c);
    } else if base.len() >= 2 && d.mode == Mode::Ground {
        p.pts = ground_pts(w, a, b, d.spacing);
    } else if base.len() >= 2 && d.mode == Mode::Deck {
        p.pts = vec![a, b];
        let np = (((b - a).length() / 2.0).ceil() as usize).max(1);
        for i in 0..=np {
            let q = a.lerp(b, i as f32 / np as f32);
            p.pts.push(Vec3::new(q.x, trace::ground_at(w, q.x, q.z, q.y - 0.3), q.z));
        }
    } else {
        p.pts = base.to_vec();
    }
}

/// Spawns `p` with a fresh id and records one undo step that also takes `old` away (a move,
/// turn or duplicate swaps the old piece for the new one). Compound paths first grade a gravel
/// bed into the terrain (same undo step: the bed clears the grass and the paving reads), then
/// re-sample their ground onto it.
fn put_down(w: &mut VWorld, hist: &mut History, commands: &mut Commands, p: &mut Piece, old: Option<Piece>, label: String) {
    p.id = new_id();
    let d = p.def();
    let mut bed = crate::stamp::Edit::new();
    if d.row == "PATHS" {
        let n = (p.w as usize).clamp(2, p.pts.len());
        let centre: Vec<Vec3> = p.pts[..n].to_vec();
        bed = path_bed(w, &centre, d.name);
        if let (Some(a), Some(b)) = (centre.first(), centre.last()) {
            let c2 = ground_pts(w, *a + Vec3::Y * 0.5, *b + Vec3::Y * 0.5, d.spacing);
            p.w = c2.len() as f32;
            p.pts = path_samples(w, &c2);
        }
    }
    spawn_cmd(commands, p.clone());
    hist.undo.push(Step { arch: vec![p.clone()], arch_del: old.into_iter().collect(), ..Step::labeled(bed, label) });
    hist.redo.clear();
}

/// Pieces whose bounds' centre lies in [lo, hi] (metres) decay by `add` ruin: they are
/// rebuilt in place. Returns (old, new) for the caller's undo step.
pub fn decay_box<'a>(pieces: impl Iterator<Item = (&'a Piece, &'a PieceBounds)>, lo: Vec3, hi: Vec3, add: f32, commands: &mut Commands) -> (Vec<Piece>, Vec<Piece>) {
    let (mut old, mut new) = (Vec::new(), Vec::new());
    for (p, b) in pieces {
        let c = (b.0 + b.1) * 0.5;
        if c.cmpge(lo).all() && c.cmple(hi).all() && p.ruin < 0.999 {
            let mut q = p.clone();
            q.id = new_id();
            q.ruin = (p.ruin + add).min(1.0);
            despawn_cmd(commands, p.id);
            spawn_cmd(commands, q.clone());
            old.push(p.clone());
            new.push(q);
        }
    }
    (old, new)
}

/// Undo (or redo) the architecture part of a history step.
pub fn swap(commands: &mut Commands, added: &[Piece], removed: &[Piece], redo: bool) {
    let (gone, back) = if redo { (removed, added) } else { (added, removed) };
    for p in gone {
        unspawn_cmd(commands, p.clone());
    }
    for p in back {
        respawn_cmd(commands, p.clone());
    }
}

/// The same piece by its parameters (type, points to the cm, turn, size, material, seed).
fn same_piece(a: &Piece, b: &Piece) -> bool {
    a.def == b.def
        && a.pts.len() == b.pts.len()
        && a.pts.iter().zip(&b.pts).all(|(x, y)| x.distance(*y) < 0.01)
        && (a.yaw - b.yaw).abs() < 1e-3
        && (a.scale - b.scale).abs() < 1e-3
        && a.mat == b.mat
        && a.seed == b.seed
        && a.paint == b.paint
}

/// Undo / redo takes away a piece a step recorded: the live one with its id, or (an id that
/// changed under the history, e.g. a level reload gives new ids) one built the same way, so a
/// chain of undos never leaves a piece behind.
fn unspawn_cmd(commands: &mut Commands, p: Piece) {
    commands.queue(move |world: &mut World| {
        let mut q = world.query::<(Entity, &Piece)>();
        let mut ents: Vec<Entity> = q.iter(world).filter(|(_, x)| x.id == p.id).map(|(e, _)| e).collect();
        if ents.is_empty() {
            ents.extend(q.iter(world).find(|(_, x)| same_piece(x, &p)).map(|(e, _)| e));
        }
        for e in ents {
            world.entity_mut(e).despawn();
        }
        if let Some(mut t) = world.get_resource_mut::<ArchTool>() {
            if t.selected.as_ref().is_some_and(|(s, _, _)| s.id == p.id) {
                t.selected = None;
            }
            t.multi.retain(|(s, _, _)| s.id != p.id);
        }
    });
}

/// Undo / redo brings a recorded piece back, unless one with its id is there already (no
/// doubles).
fn respawn_cmd(commands: &mut Commands, p: Piece) {
    commands.queue(move |world: &mut World| {
        let mut q = world.query::<&Piece>();
        if q.iter(world).any(|x| x.id == p.id) {
            return;
        }
        spawn_now(world, p);
    });
}

/// The ends of a run (a deck's first two points, a path's centre line), for snapping.
fn run_ends(q: &Piece) -> Option<(Vec3, Vec3)> {
    let n = q.pts.len();
    if n < 2 {
        return None;
    }
    Some(match q.def().mode {
        Mode::Deck => (q.pts[0], q.pts[1]),
        _ if q.def().row == "PATHS" => (q.pts[0], q.pts[(q.w as usize).clamp(1, n) - 1]),
        _ => (q.pts[0], q.pts[n - 1]),
    })
}

/// Where a held piece `p` snaps: its anchor (a run: either end) to the nearest anchor, run end
/// or footprint corner of another piece within SNAP_R across and 1 m up or down (anchors and
/// ends win over corners by 0.1 m). Returns (the point that moves, where it goes, what it met).
fn snap_target<'a>(pieces: impl Iterator<Item = (&'a Piece, &'a PieceBounds)>, p: &Piece, single: bool) -> Option<(Vec3, Vec3, &'static str)> {
    let mine: Vec<Vec3> = match run_ends(p).filter(|_| !single) {
        Some((a, b)) => vec![a, b],
        None => vec![p.pts[0]],
    };
    let mut best: Option<(f32, Vec3, Vec3, &'static str)> = None;
    for (q, b) in pieces {
        if q.pts.is_empty() || mine.iter().all(|m| m.x < b.0.x - SNAP_R || m.x > b.1.x + SNAP_R || m.z < b.0.z - SNAP_R || m.z > b.1.z + SNAP_R) {
            continue;
        }
        let mut cand: Vec<(Vec3, &'static str, f32)> = Vec::with_capacity(6);
        match q.def().mode {
            Mode::Floor | Mode::Hang => cand.push((q.pts[0], "anchor", 0.1)),
            Mode::Line | Mode::Level | Mode::Ground | Mode::Deck => {
                if let Some((a, z)) = run_ends(q) {
                    cand.extend([(a, "end", 0.1), (z, "end", 0.1)]);
                }
            }
            _ => {}
        }
        for (x, z) in [(b.0.x, b.0.z), (b.1.x, b.0.z), (b.0.x, b.1.z), (b.1.x, b.1.z)] {
            cand.push((Vec3::new(x, b.0.y, z), "corner", 0.0));
        }
        for m in &mine {
            for (c, what, bonus) in &cand {
                let dh = Vec2::new(c.x - m.x, c.z - m.z).length();
                if dh < SNAP_R && (c.y - m.y).abs() < 1.0 && best.is_none_or(|bb| dh - bonus < bb.0) {
                    best = Some((dh - bonus, *m, *c, *what));
                }
            }
        }
    }
    best.map(|(_, m, c, w)| (m, c, w))
}

/// Pieces scaled with a box of blocks: points map from the old box (low corner `from`) to the
/// new one (`to`; `k` = new size / old size per axis), heights and footings by `k.y`, an
/// opening's wall depth by `f`, and the size (`scale`) times `f`, clamped to SCALE_MIN..MAX.
/// Returns the pieces (new ids) and how many sizes were clamped.
pub fn scaled_pieces(pieces: &[Piece], from: Vec3, to: Vec3, k: Vec3, f: f32) -> (Vec<Piece>, usize) {
    let mut clamped = 0;
    let out = pieces
        .iter()
        .map(|p| {
            let mut q = p.clone();
            q.id = new_id();
            q.pts = p.pts.iter().map(|v| to + (*v - from) * k).collect();
            let want = p.scale * f;
            q.scale = want.clamp(SCALE_MIN, SCALE_MAX);
            if (q.scale - want).abs() > 1e-3 {
                clamped += 1;
            }
            q.h = p.h * k.y;
            q.found = p.found * k.y;
            if p.def().mode == Mode::Opening {
                q.w = p.w * f;
            }
            q
        })
        .collect();
    (out, clamped)
}

/// The red preview of a placement that fails: its own mesh, drawn see-through red.
#[derive(Resource)]
pub struct BadGhost(pub Handle<Mesh>);

#[derive(Component)]
pub struct BadGhostTag;

/// Placeholder mesh for the preview entity (replaced while aiming).
pub fn ghost_mesh() -> Mesh {
    to_mesh(crate::mesher::MeshData { pos: vec![[0.0; 3]; 3], nrm: vec![[0.0, 1.0, 0.0]; 3], col: vec![[1.0; 4]; 3], uv0: vec![[9.0, 0.0]; 3], uv1: vec![[0.0; 2]; 3], idx: vec![0, 1, 2] })
}

/// Shows the preview only while the architecture tool is aiming this frame.
pub fn ghost_vis(time: Res<Time>, tool: Res<ArchTool>, mut q: Query<(&mut Visibility, Has<BadGhostTag>), Or<(With<ArchGhost>, With<BadGhostTag>)>>) {
    let on = tool.preview.is_some() && time.elapsed_secs_f64() - tool.last_aim < 0.05;
    for (mut v, bad) in &mut q {
        let want = if on && bad == tool.bad { Visibility::Visible } else { Visibility::Hidden };
        if *v != want {
            *v = want;
        }
    }
}

// ---------------------------------------------------------------- placement

#[derive(bevy::ecs::system::SystemParam)]
pub struct ArchCtx<'w, 's> {
    pub pieces: Query<'w, 's, (&'static Piece, &'static PieceBounds)>,
    pub tool: ResMut<'w, ArchTool>,
    pub assets: Option<Res<'w, ArchAssets>>,
    pub wheel: Res<'w, crate::state::Wheel>,
    /// triangles of the pieces the crosshair has met (precise picking, `pick`)
    pub pick: Local<'s, PickCache>,
    /// the red preview of a placement that fails
    pub bad: Option<Res<'w, BadGhost>>,
}

fn key_of(p: &Piece) -> u64 {
    let mut h: u64 = 1469598103934665603;
    let mut mix = |v: u64| {
        h ^= v;
        h = h.wrapping_mul(1099511628211);
    };
    for b in p.def.bytes() {
        mix(b as u64);
    }
    for q in &p.pts {
        for c in [q.x, q.y, q.z] {
            mix((c * 100.0).round() as i64 as u64);
        }
    }
    for c in [p.nrm.x, p.nrm.z, p.dir.x, p.dir.z, p.h, p.w, p.yaw, p.ruin, p.scale, p.found] {
        mix((c * 100.0).round() as i64 as u64);
    }
    mix(p.mat as u64);
    mix(p.seed as u64);
    mix(p.closed as u64);
    h
}

/// Grades a gravel bed along a compound path's centre line (per 1 m segment, so it follows
/// the terrain's profile). Returns the voxel undo record.
pub fn path_bed(w: &mut VWorld, centre: &[Vec3], name: &str) -> crate::stamp::Edit {
    let r = match name {
        "Processional Way" => 2.3,
        "Graveyard Path" => 1.25,
        _ => 1.1,
    };
    let mut ed = crate::stamp::Edit::new();
    // each 1 m span grades only its own stretch (the end caps only at the path's two ends):
    // overlapping caps buried the gravel under earth fill on slopes (smoke.wps, LANE_REPORT)
    let last = centre.len().saturating_sub(2);
    for (i, seg) in centre.windows(2).enumerate() {
        ed.extend(crate::caves::road_span(w, seg[0], seg[1], r, 4, [i == 0, i == last]));
    }
    ed
}

/// Cross-path offsets (m) whose ground heights a compound path stores beside its centre line.
pub const PATH_OFFSETS: [f32; 4] = [-2.0, -1.0, 1.0, 2.0];

/// A compound path's points: the centre line, then for each of `PATH_OFFSETS` the offset
/// line with its real ground height (so kerbs, rails and lamps sit on a cross-slope).
/// `Piece::w` records the centre-line length.
pub fn path_samples(w: &VWorld, centre: &[Vec3]) -> Vec<Vec3> {
    let n = centre.len();
    let mut out = centre.to_vec();
    if n < 2 {
        return out;
    }
    for d in PATH_OFFSETS {
        for i in 0..n {
            let (a, b) = (centre[i.saturating_sub(1)], centre[(i + 1).min(n - 1)]);
            let v = Vec3::new(b.x - a.x, 0.0, b.z - a.z).normalize_or(Vec3::X);
            let side = Vec3::new(-v.z, 0.0, v.x);
            let q = centre[i] + side * d;
            let g = trace::ground_at(w, q.x, q.z, centre[i].y + 2.0);
            let y = if (g - centre[i].y).abs() < 3.0 { g } else { centre[i].y };
            out.push(Vec3::new(q.x, y, q.z));
        }
    }
    out
}

pub(crate) fn ground_pts(w: &VWorld, a: Vec3, b: Vec3, spacing: f32) -> Vec<Vec3> {
    let hz = Vec3::new(b.x - a.x, 0.0, b.z - a.z);
    let n = ((hz.length() / spacing.max(0.3)).ceil() as usize).max(1);
    let near = a.y.max(b.y) + 1.5;
    (0..=n)
        .map(|i| {
            let p = a.lerp(b, i as f32 / n as f32);
            Vec3::new(p.x, trace::ground_at(w, p.x, p.z, near), p.z)
        })
        .collect()
}

/// Aim, preview, place (LMB) and remove (RMB) architecture pieces. Returns a status line.
#[allow(clippy::too_many_arguments)]
pub fn aim(
    ctx: &mut ArchCtx,
    w: &mut VWorld,
    commands: &mut Commands,
    gizmos: &mut Gizmos,
    meshes: &mut Assets<Mesh>,
    hist: &mut History,
    name: &str,
    cam: Vec3,
    fwd: Vec3,
    hit: IVec3,
    n: IVec3,
    // the voxel tools' 90 deg stamp rotation: arch pieces turn with R / the wheel instead
    _rot: u8,
    keys: &ButtonInput<KeyCode>,
    mouse: &ButtonInput<MouseButton>,
    now: f64,
    // the HAND (V): pieces are selected and moved, never placed
    hand: bool,
) -> Option<String> {
    // a held piece (G move, Ctrl+D duplicate) aims as its own def, whatever tool is picked
    let d = match &ctx.tool.moving {
        Some(g) => g.piece.def(),
        None if hand => &DEFS[0],
        None => def(name)?,
    };
    let t = &mut ctx.tool;
    t.last_aim = now;
    t.hint = Hint { at: now, ..Default::default() };
    t.bad = false;
    if t.moving.is_none() {
        t.drag_held = false;
    }
    if !mouse.pressed(MouseButton::Left) && !mouse.just_released(MouseButton::Left) {
        t.press = None;
    }
    let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    let ctrl = keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight);
    // the selection box follows its piece's real bounds (a moved or turned piece spawns later)
    if let Some((sp, lo, hi)) = t.selected.as_mut() {
        if let Some((_, b)) = ctx.pieces.iter().find(|(q, _)| q.id == sp.id) {
            (*lo, *hi) = (b.0, b.1);
        }
    }
    if t.selected.is_none() {
        t.multi.clear();
    }
    for (sp, lo, hi) in t.multi.iter_mut() {
        if let Some((_, b)) = ctx.pieces.iter().find(|(q, _)| q.id == sp.id) {
            (*lo, *hi) = (b.0, b.1);
        }
    }
    // ---- Q: SketchUp-style rotate of the selected piece (it owns the keys until it ends)
    if t.rotating.is_some() {
        let lmb = t.rotating.as_ref().map(|r| if r.after.is_some() { "Done (or type x4 + Enter)".to_string() } else if r.pivot.is_none() { "Set the centre".into() } else if r.arm.is_none() { "Set the reference arm".into() } else { format!("Put {} down", r.sel.0.def) });
        t.hint.lmb = lmb.unwrap_or_default();
        t.hint.rmb = "Cancel rotate".into();
        let nf = n.as_vec3();
        let face_c = (hit.as_vec3() + Vec3::splat(0.5) + nf * 0.5) * VOXEL;
        let denom = fwd.dot(nf);
        let aimp = if denom.abs() > 1e-4 { cam + fwd * ((face_c - cam).dot(nf) / denom) } else { face_c };
        return rotate_step(t, ctx.assets.as_deref(), w, hist, commands, gizmos, meshes, cam, fwd, aimp, keys, mouse);
    }
    // ---- right after a copy: x5 / /5 + Enter (see `PieceArr`); any click or edit key ends it
    if t.moving.is_none() {
        if let Some(m) = array_step(t, w, hist, commands, gizmos, keys, mouse, ctrl) {
            return Some(m);
        }
    }
    if keys.just_pressed(KeyCode::KeyQ) && !ctrl && t.selected.is_some() && t.moving.is_none() {
        return start_rotate(t);
    }
    // ---- edit keys: G move, R / Shift+R turn, Ctrl+D duplicate, Delete remove (selected piece);
    // RMB / Esc cancel and Delete removes (held piece)
    let grabbing = t.moving.is_some();
    if grabbing {
        if mouse.just_pressed(MouseButton::Right) || keys.just_pressed(KeyCode::Escape) {
            return cancel_move(t, commands);
        }
        if keys.just_pressed(KeyCode::Delete) {
            return drop_held(t, hist);
        }
    } else if t.selected.is_some() {
        if keys.just_pressed(KeyCode::KeyG) && !ctrl {
            return start_move(t, commands, false);
        }
        if keys.just_pressed(KeyCode::KeyD) && ctrl {
            return start_move(t, commands, true);
        }
        if keys.just_pressed(KeyCode::Delete) {
            return remove_selected(t, hist, commands);
        }
        if keys.just_pressed(KeyCode::KeyR) && !ctrl {
            // several selected: all turn about their common centre
            let deg = if shift { 90.0 } else { 15.0 };
            return Some(if t.multi.is_empty() { turn_selected(t, w, hist, commands, deg) } else { turn_all(t, w, hist, commands, deg) });
        }
    } else if !t.boxing && (keys.just_pressed(KeyCode::KeyG) || keys.just_pressed(KeyCode::Delete) || (keys.just_pressed(KeyCode::KeyD) && ctrl) || (keys.just_pressed(KeyCode::KeyQ) && !ctrl)) {
        // the edit keys with nothing selected say why nothing happens (Q + wheel is the
        // voxel stamps' push: the arch tool's Q is rotate)
        let what = if keys.just_pressed(KeyCode::KeyQ) {
            "Q rotates"
        } else if keys.just_pressed(KeyCode::KeyG) {
            "G moves"
        } else if keys.just_pressed(KeyCode::Delete) {
            "Del removes"
        } else {
            "Ctrl+D duplicates"
        };
        let m = format!("nothing selected - {what} a selected piece: aim at one (orange outline) and press E first");
        crate::ui::toast(format!("Nothing selected - press E on a piece, then {}", what.split(' ').next().unwrap_or("")));
        return Some(m);
    }
    // ---- settings keys (a held piece: R / Shift+R / the wheel turn it, committed with the grab)
    let steps = ctx.wheel.steps;
    let mut turn_note = String::new();
    if let Some(g) = t.moving.as_mut() {
        let deg: f32 = if keys.just_pressed(KeyCode::KeyR) && !ctrl {
            if shift { 90.0 } else { 15.0 }
        } else if !ctrl && !keys.pressed(KeyCode::AltLeft) {
            steps as f32 * 15.0
        } else {
            0.0
        };
        if deg != 0.0 && !turn_pts(d.mode, &mut g.piece.yaw, &mut g.base, deg.to_radians()) {
            turn_note = " | it can't turn (fitted to a wall, room or outline)".into();
        }
    } else if steps != 0 {
        if keys.pressed(KeyCode::AltLeft) {
            t.scale = (t.scale * 1.08f32.powi(steps)).clamp(0.5, 2.5);
        } else if keys.pressed(KeyCode::ControlLeft) {
            t.mat = (t.mat as i32 + steps).rem_euclid(d.mats.len() as i32) as u8;
        } else if !keys.pressed(KeyCode::ShiftLeft) {
            t.yaw += steps as f32 * 15f32.to_radians();
        }
    }
    if t.moving.is_none() && keys.just_pressed(KeyCode::KeyR) && !ctrl {
        // R turns the next piece as it turns a selected or held one: 15 deg, Shift+R 90
        let deg: f32 = if shift { 90.0 } else { 15.0 };
        t.yaw = (t.yaw + deg.to_radians() + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    }
    if keys.just_pressed(KeyCode::Comma) {
        t.ruin = (t.ruin - 0.1).max(0.0);
    }
    if keys.just_pressed(KeyCode::Period) {
        t.ruin = (t.ruin + 0.1).min(1.0);
    }
    if keys.just_pressed(KeyCode::KeyT) {
        t.seed = t.seed.wrapping_mul(747796405).wrapping_add(2891336453) | 1;
    }
    let mat = t.mat % d.mats.len() as u8;
    // ---- aim point on the hit face
    let nf = n.as_vec3();
    let face_c = (hit.as_vec3() + Vec3::splat(0.5) + nf * 0.5) * VOXEL;
    // the placed piece under the crosshair: the surface the ray really meets (what E selects,
    // RMB removes, a drag moves and the orange outline shows), not a box round the camera
    let hit_t = (face_c - cam).length() + 1.0;
    let under = if t.moving.is_some() { None } else { pick(ctx.pieces.iter(), &mut ctx.pick, cam, fwd, hit_t).map(|(pc, b, _)| (pc.clone(), b.0, b.1)) };
    // ---- drag to move (pointer mode): LMB pressed on the outlined piece and dragged past ~0.6
    // deg picks it up, letting go puts it down (one undo step); a plain click still places the
    // current piece, on release. Runs (Ground / Line / Level / Deck) keep LMB drag for drawing.
    let mut clicked: Option<u32> = None;
    if (hand || (drag_moves() && !matches!(d.mode, Mode::Ground | Mode::Line | Mode::Level | Mode::Deck))) && t.moving.is_none() {
        if t.press.is_none() && mouse.just_pressed(MouseButton::Left) {
            t.press = under.as_ref().map(|u| (u.0.id, fwd));
        }
        if let Some((id, f0)) = t.press {
            if !mouse.pressed(MouseButton::Left) {
                t.press = None;
                clicked = Some(id);
            } else if fwd.dot(f0) < drag_cos() {
                t.press = None;
                if let Some(sel) = ctx.pieces.iter().find(|(q, _)| q.id == id).map(|(q, b)| (q.clone(), b.0, b.1)) {
                    (t.mat, t.ruin, t.scale, t.yaw, t.seed) = (sel.0.mat, sel.0.ruin, sel.0.scale, sel.0.yaw, sel.0.seed);
                    // a piece of a several-piece selection leads it (the rest travel along); a
                    // piece outside the selection moves alone
                    if let Some(i) = t.multi.iter().position(|s| s.0.id == id) {
                        t.multi.remove(i);
                        if let Some(prev) = t.selected.take() {
                            t.multi.push(prev);
                        }
                    } else if t.selected.as_ref().is_none_or(|s| s.0.id != id) {
                        t.multi.clear();
                    }
                    t.selected = Some(sel);
                    if let Some(m) = start_move(t, commands, false) {
                        t.drag_held = true;
                        return Some(format!("{m} (let go of LMB to put it down)"));
                    }
                }
            }
        }
    }
    if hand && t.moving.is_none() {
        // the HAND: no placing and no preview. A click selects the outlined piece (E too), a
        // click on nothing clears the selection; G / Q / R / Ctrl+D / Del act on it as ever
        t.preview = None;
        let pick_id = clicked.or_else(|| keys.just_pressed(KeyCode::KeyE).then(|| under.as_ref().map(|u| u.0.id)).flatten());
        if let Some(sel) = pick_id.and_then(|id| ctx.pieces.iter().find(|(q, _)| q.id == id)).map(|(q, b)| (q.clone(), b.0, b.1)) {
            (t.mat, t.ruin, t.scale, t.yaw, t.seed) = (sel.0.mat, sel.0.ruin, sel.0.scale, sel.0.yaw, sel.0.seed);
            let name = sel.0.def;
            if shift && clicked.is_some() {
                // Shift+click: into the selection or out of it (the newest leads: the panel
                // shows its settings)
                let id = sel.0.id;
                let lead = t.selected.as_ref().is_some_and(|s| s.0.id == id);
                let was = lead || t.multi.iter().any(|s| s.0.id == id);
                if lead {
                    t.selected = t.multi.pop();
                } else if was {
                    t.multi.retain(|s| s.0.id != id);
                } else if let Some(prev) = t.selected.replace(sel) {
                    t.multi.push(prev);
                }
                t.arr = None;
                let n = t.selected.is_some() as usize + t.multi.len();
                return Some(if was { format!("{name} taken out: {n} selected") } else { format!("{name} added: {n} pieces selected - drag one to move them all, R / Shift+R turn, Ctrl+D duplicate, Del remove") });
            }
            t.multi.clear();
            t.selected = Some(sel);
            return Some(format!("selected {name}: drag it to move, G move, Q / R turn, Ctrl+D duplicate, Del remove (Shift+click adds more)"));
        }
        if mouse.just_pressed(MouseButton::Left) && under.is_none() && !shift {
            t.selected = None;
            t.multi.clear();
        }
        for (_, lo, hi) in t.selected.iter().chain(t.multi.iter()) {
            gizmos.cube(Transform::from_translation((*lo + *hi) * 0.5).with_scale(*hi - *lo + Vec3::splat(0.1)), Color::srgb(1.0, 0.9, 0.2));
        }
        if let Some((pc, lo, hi)) = &under {
            if t.selected.as_ref().is_none_or(|s| s.0.id != pc.id) && t.multi.iter().all(|s| s.0.id != pc.id) {
                gizmos.cube(Transform::from_translation((*lo + *hi) * 0.5).with_scale(*hi - *lo + Vec3::splat(0.06)), Color::srgb(1.0, 0.55, 0.15));
            }
        }
        let n = t.selected.is_some() as usize + t.multi.len();
        t.hint.hover = under.as_ref().map(|u| u.0.def);
        t.hint.lmb = under.as_ref().map_or("Drag on blocks: box-select".to_string(), |u| if shift { format!("Add / remove {}", u.0.def) } else { format!("Select {} (drag: move it)", u.0.def) });
        t.hint.info = if n > 1 { format!("{n} pieces selected") } else { crate::ui::HAND_LINE.into() };
        return Some(match &under {
            Some(u) => format!("HAND: {} - click selects it, Shift+click adds it, drag moves it | V build", u.0.def),
            None if n > 1 => format!("HAND: {n} pieces selected - drag one to move them all, R / Shift+R turn them, Ctrl+D duplicate, Del remove"),
            None => crate::ui::HAND_LINE.to_string(),
        });
    }
    let denom = fwd.dot(nf);
    let aimp = if denom.abs() > 1e-4 { cam + fwd * ((face_c - cam).dot(nf) / denom) } else { face_c };
    let snap = |v: f32| (v / 0.25).round() * 0.25;
    let floor_at = |p: Vec3| -> Vec3 {
        if n.y > 0 {
            Vec3::new(p.x, crate::blueprint::surface_m(w, hit.x, hit.z, hit.y + 1), p.z)
        } else {
            let a = hit + n;
            Vec3::new(p.x, trace::floor_row(w, a) as f32 * VOXEL, p.z)
        }
    };
    if d.mode == Mode::Scatter {
        t.preview = None;
        if n.y <= 0 {
            return Some(format!("{}: aim at the ground or a floor", d.name));
        }
        let radius = 6.0 * t.scale;
        let c = Vec3::new(aimp.x, (hit.y + 1) as f32 * VOXEL, aimp.z);
        let ring: Vec<Vec3> = (0..=32)
            .map(|i| {
                let a = i as f32 / 32.0 * std::f32::consts::TAU;
                c + Vec3::new(a.cos() * radius, 0.15, a.sin() * radius)
            })
            .collect();
        for w2 in ring.windows(2) {
            gizmos.line(w2[0], w2[1], Color::srgb(0.6, 0.9, 0.4));
        }
        if mouse.just_pressed(MouseButton::Left) {
            let pieces = scatter::scatter(w, c, d.name, radius, t.seed);
            let count = pieces.len();
            for p in &pieces {
                spawn_cmd(commands, p.clone());
            }
            if count > 0 {
                hist.undo.push(Step { arch: pieces, label: d.name.to_string(), ..Default::default() });
                hist.redo.clear();
                t.note_recent(d.name);
            }
            t.seed = t.seed.wrapping_mul(747796405).wrapping_add(2891336453) | 1;
            return Some(format!("{}: {count} pieces placed - Y undoes them all, T rolls a new arrangement", d.name));
        }
        return Some(format!("{}: click to fill a {:.0} m patch | Alt+wheel patch size", d.name, radius));
    }
    if d.mode == Mode::Structure && d.name == "Dress: Whole Area" {
        // every structure within 35 m: roofed houses as houses, the rest as castle
        let c = (hit.as_vec3() + Vec3::splat(0.5)) * VOXEL;
        gizmos.cube(Transform::from_translation(c + Vec3::Y * 4.0).with_scale(Vec3::new(70.0, 8.0, 70.0)), Color::srgb(1.0, 0.75, 0.3));
        t.preview = None;
        if mouse.just_pressed(MouseButton::Left) {
            let pieces = dress::dress_area(w, c, 35.0, dress::Style::Castle, t.seed);
            let count = pieces.len();
            for p in &pieces {
                spawn_cmd(commands, p.clone());
            }
            hist.undo.push(Step { arch: pieces, label: d.name.to_string(), ..Default::default() });
            hist.redo.clear();
            t.seed = t.seed.wrapping_mul(747796405).wrapping_add(2891336453) | 1;
            t.note_recent(d.name);
            return Some(format!("{}: {count} details on every building within 35 m - Y undoes them all", d.name));
        }
        return Some(format!("{}: click to dress every building within 35 m (houses as houses, stone as castle)", d.name));
    }
    if d.mode == Mode::Structure {
        let Some(style) = dress::style_of(d.name) else { return None };
        let Some((lo, hi, n)) = dress::structure(w, hit, 200_000) else {
            t.preview = None;
            return Some(format!("{}: aim at a building (voxels you built or a kit)", d.name));
        };
        let c = (lo.as_vec3() + hi.as_vec3() + Vec3::ONE) * 0.5 * VOXEL;
        let sz = (hi - lo + IVec3::ONE).as_vec3() * VOXEL;
        gizmos.cube(Transform::from_translation(c).with_scale(sz + Vec3::splat(0.3)), Color::srgb(1.0, 0.75, 0.3));
        t.preview = None;
        if mouse.just_pressed(MouseButton::Left) {
            let pieces = dress::dress(w, hit, style, t.seed, t.ruin);
            let count = pieces.len();
            for p in &pieces {
                spawn_cmd(commands, p.clone());
            }
            hist.undo.push(Step { arch: pieces, label: d.name.to_string(), ..Default::default() });
            hist.redo.clear();
            t.seed = t.seed.wrapping_mul(747796405).wrapping_add(2891336453) | 1;
            t.note_recent(d.name);
            return Some(format!("{}: {count} details placed - Y undoes them all", d.name));
        }
        return Some(format!("{}: {} voxels in this structure - click to dress it | , . ruin {:.0}%", d.name, n, t.ruin * 100.0));
    }
    let mut p = match &t.moving {
        // a held piece keeps its material, ruin, size, turn and seed (and a run its shape)
        Some(g) => Piece { id: 0, found: 0.0, ..g.piece.clone() },
        None => Piece { id: 0, def: d.name, mat, ruin: t.ruin, scale: t.scale, seed: t.seed, yaw: t.yaw, h: 4.0, ..default() },
    };
    let mut why = mode_help(d.mode).to_string();
    let mut drag_release = false;
    let single = matches!(d.mode, Mode::Floor | Mode::Wall | Mode::Hang | Mode::Corner);
    let ok = match d.mode {
        // a held run moves by the aim's delta (0.5 m snap, Shift free) and is rebuilt as placing
        // builds it: Ground posts and PATHS follow the terrain, deck posts reach down
        _ if grabbing && !single => {
            let here = floor_at(aimp);
            let g = t.moving.as_mut().expect("held");
            let s0 = *g.start.get_or_insert(here);
            let mut dv = here - s0;
            if !shift {
                dv.x = (dv.x / 0.5).round() * 0.5;
                dv.z = (dv.z / 0.5).round() * 0.5;
            }
            let base: Vec<Vec3> = g.base.iter().map(|q| *q + dv).collect();
            reshape(w, &mut p, &base);
            true
        }
        Mode::Floor => {
            // a click on an inference point (a floor's corner, midpoint or centre) puts it there
            let q0 = match crate::snap::aim_point().filter(|_| t.moving.is_none()) {
                Some(q) => floor_at(q),
                None => floor_at(Vec3::new(snap(aimp.x), aimp.y, snap(aimp.z))),
            };
            // on terrain, settle into the slope (built floors are flat already)
            let q = if n.y > 0 && crate::voxel::family(w.get(hit).mat) == crate::voxel::Family::Terrain { trace::settle(w, q0, 0.6 * p.scale) } else { q0 };
            if d.auto_h {
                p.h = trace::ceiling_above(w, q + Vec3::Y * 0.3, 12.0).map(|c| c - q.y).unwrap_or(4.0 * p.scale).max(1.6);
            } else if let Some(c) = trace::ceiling_above(w, q + Vec3::Y * 0.3, 12.0) {
                p.h = c - q.y;
            }
            p.pts = vec![q];
            true
        }
        Mode::Wall | Mode::Opening | Mode::Corner | Mode::Trim(_) if n.y != 0 => {
            why = "aim at a wall face".into();
            false
        }
        Mode::Wall => {
            let u = Vec3::new(-nf.z, 0.0, nf.x);
            let along = snap(aimp.dot(u)) - aimp.dot(u);
            let q = Vec3::new(face_c.x, snap(aimp.y), face_c.z) + u * (along + (aimp - face_c).dot(u));
            p.nrm = nf;
            if d.auto_h {
                let (f, top) = trace::wall_span(w, hit, n);
                p.pts = vec![Vec3::new(q.x, f, q.z), Vec3::new(q.x, top, q.z)];
            } else {
                p.pts = vec![q];
            }
            true
        }
        Mode::Hang => {
            if n.y >= 0 {
                why = "aim at a ceiling".into();
                false
            } else {
                let q = Vec3::new(snap(aimp.x), face_c.y, snap(aimp.z));
                let floor = trace::floor_row(w, hit + n) as f32 * VOXEL;
                p.h = (q.y - floor).max(1.0);
                p.pts = vec![q];
                true
            }
        }
        Mode::Ground | Mode::Line | Mode::Level | Mode::Deck => {
            // an inference point (snap.rs: a corner, a midpoint, an axis from the start) as it is
            let inferred = crate::snap::aim_point().filter(|_| t.moving.is_none());
            let here = inferred.unwrap_or_else(|| floor_at(Vec3::new(snap(aimp.x), aimp.y, snap(aimp.z))));
            if mouse.just_pressed(MouseButton::Left) {
                t.drag = Some(here);
                crate::snap::begin(here, None, IVec3::ZERO);
            }
            match t.drag {
                Some(a) => {
                    let mut b = if d.mode == Mode::Level { Vec3::new(here.x, a.y, here.z) } else { here };
                    // the VCB: a typed length (m) fixes the run along the way it points now (a
                    // stair keeps its slope; level, ground and deck runs measure flat); Enter
                    // places it
                    let enter_len = crate::vcb::take_enter(crate::vcb::Owner::Arch).and_then(|t| t[0]);
                    if let Some(len) = enter_len.or(crate::vcb::typed(crate::vcb::Owner::Arch).and_then(|t| t[0])) {
                        let fallback = Vec3::new(fwd.x, 0.0, fwd.z).normalize_or(Vec3::X);
                        if d.mode == Mode::Line {
                            b = a + (b - a).normalize_or(fallback) * len;
                        } else {
                            let q = a + Vec3::new(b.x - a.x, 0.0, b.z - a.z).normalize_or(fallback) * len;
                            b = Vec3::new(q.x, b.y, q.z);
                        }
                    }
                    p.pts = if d.mode == Mode::Ground { ground_pts(w, a, b, d.spacing) } else { vec![a, b] };
                    if d.row == "PATHS" && p.pts.len() >= 2 {
                        p.w = p.pts.len() as f32;
                        p.pts = path_samples(w, &p.pts);
                    }
                    if d.mode == Mode::Deck {
                        let np = (((b - a).length() / 2.0).ceil() as usize).max(1);
                        for i in 0..=np {
                            let q = a.lerp(b, i as f32 / np as f32);
                            p.pts.push(Vec3::new(q.x, trace::ground_at(w, q.x, q.z, q.y - 0.3), q.z));
                        }
                    }
                    if !mouse.pressed(MouseButton::Left) || enter_len.is_some() {
                        drag_release = true;
                        t.drag = None;
                    }
                    a.distance(b) > 0.4
                }
                None => {
                    // show a short stub so the piece is visible before dragging
                    let a = here;
                    let b = here + Vec3::new(fwd.x, 0.0, fwd.z).normalize_or(Vec3::X) * 2.0;
                    p.pts = if d.mode == Mode::Ground { ground_pts(w, a, b, d.spacing) } else { vec![a, Vec3::new(b.x, a.y, b.z)] };
                    true
                }
            }
        }
        Mode::Trim(at) => match trace::trim_run(w, hit, n, at, aimp.y, 400) {
            Some(r) => {
                p.pts = r.pts;
                p.closed = r.closed;
                true
            }
            None => {
                why = "no wall run here (needs a floor / ceiling in front)".into();
                false
            }
        },
        Mode::Top => {
            if n.y <= 0 {
                why = "aim at the top of a wall".into();
                false
            } else if let Some(r) = trace::top_outline(w, hit, aimp, 20_000) {
                p.pts = r.pts;
                p.closed = r.closed;
                // a round top (a round tower's or foundation's rim) runs as a true circle,
                // flush with a round facing
                if p.closed {
                    if let Some((c, rad)) = round::fit_circle(&p.pts, 0.45) {
                        p.pts = round::ring(c, rad + round::SKIN, ((rad * 3.0) as usize).clamp(16, 64));
                    }
                }
                if d.name == "Gable Roof" {
                    // a true sloped roof on the rectangle the wall tops make: ridge along the
                    // longer side, 50 deg, 0.35 m overhangs, ashlar gables
                    match roofs::fit_rect(&p.pts) {
                        Some((c0, u, v, l, wd)) => {
                            let (ov, slope) = (0.35, 1.19);
                            let wall = c0.y;
                            p.pts = roofs::points(c0 - u * ov - v * ov, u, v, l + 2.0 * ov, wd + 2.0 * ov, wall - ov * slope, (wd * 0.5 + ov) * slope, ov, ov, wall);
                            p.closed = false;
                            p.w = 2.0;
                        }
                        None => {
                            why = "no rectangle of wall tops here".into();
                            p.pts.clear();
                        }
                    }
                }
                if d.name == "Round Facing" && !p.pts.is_empty() {
                    // the facing hangs from the rim down to the lowest ground round it (past a
                    // footing that stands out from the wall)
                    let c = p.pts.iter().fold(Vec3::ZERO, |a, q| a + *q) / p.pts.len() as f32;
                    let top = p.pts[0].y;
                    let low = p.pts.iter().step_by((p.pts.len() / 16).max(1)).map(|q| {
                        let o = *q + Vec3::new(q.x - c.x, 0.0, q.z - c.z).normalize_or(Vec3::X) * 1.0;
                        trace::ground_at(w, o.x, o.z, top - 0.3)
                    }).fold(top, f32::min);
                    p.h = (top - low + 0.1).max(0.5);
                }
                !p.pts.is_empty()
            } else {
                why = "no wall top outline here".into();
                false
            }
        }
        Mode::Room => {
            if n.y >= 0 {
                why = "aim at a ceiling".into();
                false
            } else if let Some((lo, hi, floor)) = trace::ceiling_room(w, hit, 6000) {
                p.pts = vec![lo, hi];
                p.h = (lo.y - floor).max(1.5);
                true
            } else {
                why = "room too big or open".into();
                false
            }
        }
        Mode::FloorRoom => {
            if n.y <= 0 {
                why = "aim at a floor".into();
                false
            } else if let Some((lo, hi)) = trace::floor_room(w, hit, 6000) {
                p.pts = vec![lo, hi];
                true
            } else {
                why = "floor too big or open (use it indoors)".into();
                false
            }
        }
        Mode::Opening => match trace::opening(w, hit, n, aimp) {
            Some((lo, hi, u, th)) => {
                p.pts = vec![lo, hi];
                p.nrm = nf;
                p.dir = u;
                p.w = th;
                true
            }
            None => {
                why = "no opening beside the cursor".into();
                false
            }
        },
        Mode::Structure | Mode::Scatter => false,
        Mode::Corner => match trace::outside_corner(w, hit, n) {
            Some((b, top, na, nb)) => {
                p.pts = vec![b, top];
                p.nrm = na;
                p.dir = nb;
                true
            }
            None => {
                why = "no outside corner near the cursor".into();
                false
            }
        },
    };
    // ---- foundations for big floor pieces on slopes (one extra build per new aimed spot)
    if ok && d.mode == Mode::Floor && needs_footing(d.name) {
        let k0 = key_of(&p);
        match t.ground_cache {
            Some((k, y, f)) if k == k0 => {
                p.pts[0].y = y;
                p.found = f;
            }
            _ => {
                ground_piece(w, &mut p);
                t.ground_cache = Some((k0, p.pts[0].y, p.found));
            }
        }
    }
    // ---- snap and connect (a piece dragged by the hand, Shift: free; G / Ctrl+D moves stay
    // exact): its anchor, or a run's nearer end, jumps
    // to another piece's anchor, run end or footprint corner within SNAP_R, so fence, railing and
    // wall runs dragged near another run's end join it end to end; a marker shows where
    if ok && t.moving.is_some() && t.drag_held && !shift && !p.pts.is_empty() && matches!(d.mode, Mode::Floor | Mode::Hang | Mode::Line | Mode::Level | Mode::Ground | Mode::Deck) {
        if let Some((from, to, what)) = snap_target(ctx.pieces.iter(), &p, single) {
            let dv = Vec3::new(to.x - from.x, 0.0, to.z - from.z);
            for q in &mut p.pts {
                *q += dv;
            }
            let col = if what == "corner" { Color::srgb(0.2, 0.85, 1.0) } else { Color::srgb(0.25, 1.0, 0.35) };
            gizmos.cube(Transform::from_translation(to + Vec3::Y * 0.06).with_scale(Vec3::splat(0.24)), col);
            gizmos.line(to, to + Vec3::Y * 1.4, col);
            gizmos.line(from + Vec3::Y * 0.06, to + Vec3::Y * 0.06, col);
            t.hint.snap = Some(what);
        }
    }
    // ---- preview
    if ok {
        let k = key_of(&p);
        if k != t.key {
            t.key = k;
            if let Some(a) = &ctx.assets {
                let mut md = build(&p).md;
                // the rest of a several-piece selection rides along in the same ghost
                if let Some(g) = t.moving.as_ref().filter(|g| !g.others.is_empty()) {
                    let dv = p.pts.first().copied().unwrap_or_default() - g.sel.0.pts.first().copied().unwrap_or_default();
                    for (q, ..) in g.others.iter().take(GHOST_MAX) {
                        let mut r = q.clone();
                        for v in &mut r.pts {
                            *v += dv;
                        }
                        append_md(&mut md, build(&r).md);
                    }
                }
                if !md.idx.is_empty() {
                    let _ = meshes.insert(&a.ghost, to_mesh(md));
                }
            }
        }
        let (lo, hi) = p.pts.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), q| (lo.min(*q), hi.max(*q)));
        let c = (lo + hi) * 0.5;
        let sz = (hi - lo).max(Vec3::splat(0.1));
        gizmos.cube(Transform::from_translation(c).with_scale(sz + Vec3::splat(0.05)), Color::srgb(0.3, 0.8, 1.0));
        if let Some(g) = t.moving.as_ref().filter(|g| !g.others.is_empty()) {
            let dv = p.pts.first().copied().unwrap_or_default() - g.sel.0.pts.first().copied().unwrap_or_default();
            for (_, lo, hi) in &g.others {
                gizmos.cube(Transform::from_translation((*lo + *hi) * 0.5 + dv).with_scale(*hi - *lo + Vec3::splat(0.05)), Color::srgb(0.3, 0.8, 1.0));
            }
        }
        t.preview = Some(p.clone());
    } else {
        t.preview = None;
        // a placement that fails shows where it would go, in red: a single-point piece at the aim
        if matches!(d.mode, Mode::Floor | Mode::Hang) || (d.mode == Mode::Wall && !d.auto_h) {
            if let Some(bg) = &ctx.bad {
                let mut q = p.clone();
                q.pts = vec![aimp];
                if d.mode == Mode::Wall {
                    q.nrm = -Vec3::new(fwd.x, 0.0, fwd.z).normalize_or(Vec3::Z);
                }
                let k = key_of(&q) ^ 0x0bad_0bad;
                if k != t.bad_key {
                    t.bad_key = k;
                    let m = build(&q);
                    if !m.md.idx.is_empty() {
                        let n = m.md.pos.len();
                        let md = crate::mesher::MeshData { pos: m.md.pos, nrm: m.md.nrm, col: vec![[1.0; 4]; n], uv0: vec![[9.0, 0.0]; n], uv1: vec![[0.0; 2]; n], idx: m.md.idx };
                        let _ = meshes.insert(&bg.0, to_mesh(md));
                    }
                }
                t.preview = Some(q);
                t.bad = true;
            }
        }
    }
    // ---- place (or put a held piece down)
    let dragged = matches!(d.mode, Mode::Ground | Mode::Line | Mode::Level | Mode::Deck) && !grabbing;
    let click = if grabbing && t.drag_held {
        mouse.just_released(MouseButton::Left)
    } else if dragged {
        drag_release
    } else {
        (mouse.just_pressed(MouseButton::Left) && t.press.is_none()) || clicked.is_some()
    };
    if t.drag_held && mouse.just_released(MouseButton::Left) && !ok {
        // let go where it can't stand: it stays held and a click puts it down
        t.drag_held = false;
    }
    if ok && click {
        t.key = 0;
        if let Some(mut g) = t.moving.take() {
            // one undo step swaps the originals (none for a copy) for the put-down pieces; Ctrl
            // held as it goes down makes it a copy (SketchUp's Move + Ctrl): the originals stay
            let ctrl_copy = !g.dup && ctrl;
            if ctrl_copy {
                respawn_cmd(commands, g.sel.0.clone());
                for o in &g.others {
                    respawn_cmd(commands, o.0.clone());
                }
                g.dup = true;
            }
            let verb = if ctrl_copy { "copied" } else if g.dup { "duplicated" } else { "moved" };
            let old = (!g.dup).then(|| g.sel.0.clone());
            let dv = p.pts.first().copied().unwrap_or_default() - g.sel.0.pts.first().copied().unwrap_or_default();
            put_down(w, hist, commands, &mut p, old, format!("{} {}", if ctrl_copy { "Copy" } else if g.dup { "Duplicate" } else { "Move" }, d.name));
            // the rest of the selection follows by the same offset, seated where it lands
            let mut rest = Vec::new();
            for (q, lo, hi) in &g.others {
                let mut m = shifted(w, q, dv);
                m.id = new_id();
                spawn_cmd(commands, m.clone());
                rest.push((m, *lo + dv, *hi + dv));
            }
            if !rest.is_empty() {
                if let Some(st) = hist.undo.last_mut() {
                    st.arch.extend(rest.iter().map(|r| r.0.clone()));
                    if !g.dup {
                        st.arch_del.extend(g.others.iter().map(|o| o.0.clone()));
                    }
                    st.label = format!("{} {} pieces", if g.dup { "Copy" } else { "Move" }, rest.len() + 1);
                }
            }
            // the selection follows (its boxes are refreshed from the spawned pieces' bounds);
            // a copy waits for x5 / /5 + Enter
            t.yaw = p.yaw;
            t.arr = (g.dup && dv.length() > 1e-3).then(|| PieceArr { first: std::iter::once(p.clone()).chain(rest.iter().map(|r| r.0.clone())).collect(), dv, typed: String::new() });
            let what = if rest.is_empty() { d.name.to_string() } else { format!("{} pieces", rest.len() + 1) };
            let more = if t.arr.is_some() { " | x5 + Enter: 5 copies in all, /5: 5 evenly up to it" } else { "" };
            t.selected = Some((p, g.sel.1 + dv, g.sel.2 + dv));
            t.multi = rest;
            return Some(format!("{what} {verb} - Y undoes{more}"));
        }
        let label = d.name.to_string();
        put_down(w, hist, commands, &mut p, None, label.clone());
        t.note_recent(d.name);
        t.seed = t.seed.wrapping_mul(747796405).wrapping_add(2891336453) | 1;
        return Some(format!("{label} placed - Y undoes"));
    }
    if let Some(dup) = t.moving.as_ref().map(|g| g.dup) {
        t.hint.lmb = if ok { format!("{} {} down", if t.drag_held { "Release to put" } else { "Put" }, if dup { "the copy" } else if ctrl { "a copy (Ctrl)" } else { d.name }) } else { String::new() };
        t.hint.rmb = "Put it back".into();
        t.hint.why = if ok { String::new() } else { why.clone() };
        let snap_note = t.hint.snap.map(|s| format!(" | snap: {s}")).unwrap_or_default();
        t.hint.info = format!("{} {}{turn_note}{snap_note}", if dup { "copy of" } else { "moving" }, d.name);
    }
    if let Some(g) = &t.moving {
        let verb = if g.dup { "copy of" } else { "moving" };
        let free = if single { "" } else { ", Shift free (0.5 m snap)" };
        let why = if ok { String::new() } else { format!(" | {why}") };
        let snap_note = t.hint.snap.map(|s| format!(" | snapped to {s} (Shift: free)")).unwrap_or_default();
        return Some(format!("{verb} {}: LMB put down, RMB / Esc cancel | R 15 deg, Shift+R 90 deg, wheel turn{free}{why}{turn_note}{snap_note}", d.name));
    }
    // ---- E picks the piece under the cursor for editing in the panel
    if let Some((sp, lo, hi)) = &t.selected {
        gizmos.cube(Transform::from_translation((*lo + *hi) * 0.5).with_scale(*hi - *lo + Vec3::splat(0.1)), Color::srgb(1.0, 0.9, 0.2));
        let _ = sp;
    }
    for (_, lo, hi) in &t.multi {
        gizmos.cube(Transform::from_translation((*lo + *hi) * 0.5).with_scale(*hi - *lo + Vec3::splat(0.1)), Color::srgb(1.0, 0.9, 0.2));
    }
    if keys.just_pressed(KeyCode::KeyE) {
        if let Some((pc, lo, hi)) = under.clone() {
            t.mat = pc.mat;
            t.ruin = pc.ruin;
            t.scale = pc.scale;
            t.yaw = pc.yaw;
            t.seed = pc.seed;
            let name = pc.def;
            t.multi.clear();
            t.selected = Some((pc, lo, hi));
            return Some(format!("selected {name}: G move, R / Shift+R turn, Ctrl+D duplicate, Del remove; or change material / ruin / size in the Tools panel, then Apply (E again picks another)"));
        }
        t.selected = None;
    }
    // ---- remove the piece under the cursor
    if mouse.just_pressed(MouseButton::Right) {
        if let Some((pc, ..)) = under.clone() {
            despawn_cmd(commands, pc.id);
            let msg = format!("removed {} - Y brings it back", pc.def);
            hist.undo.push(Step { arch_del: vec![pc], label: "Remove detail".into(), ..Default::default() });
            hist.redo.clear();
            return Some(msg);
        }
    }
    let l = layer_name(d.mats[mat as usize]);
    // the piece under the crosshair, outlined in orange
    let under = under.map(|(pc, lo, hi)| (pc.def, pc.id, lo, hi));
    if let Some((_, id, lo, hi)) = under {
        if t.selected.as_ref().is_none_or(|s| s.0.id != id) {
            gizmos.cube(Transform::from_translation((lo + hi) * 0.5).with_scale(hi - lo + Vec3::splat(0.06)), Color::srgb(1.0, 0.55, 0.15));
        }
    }
    let hover = under.map(|(n, ..)| format!("[{n}: E edit, RMB remove] ")).unwrap_or_default();
    t.hint.hover = under.map(|u| u.0);
    t.hint.lmb = if ok { format!("Place {}", d.name) } else { String::new() };
    t.hint.rmb = under.map(|u| format!("Remove {}", u.0)).unwrap_or_default();
    t.hint.why = if ok { String::new() } else { why.clone() };
    // how this piece places (the settings are on the status line)
    t.hint.info = format!("{}: {}", d.name, mode_help(d.mode));
    let hover = match &t.selected {
        Some((sp, _, _)) => format!("{hover}[selected {}: G move, R / Shift+R turn, Ctrl+D duplicate, Del remove] ", sp.def),
        None => hover,
    };
    Some(format!(
        "{hover}{}: {} | {} | ruin {:.0}% | size {:.0}% | wheel turn, Ctrl+wheel material, Alt+wheel size, , . ruin, T vary, RMB remove",
        d.name,
        why,
        l,
        t.ruin * 100.0,
        t.scale * 100.0
    ))
}

/// Where a ray (origin `o`, `inv` = 1 / its direction) enters and leaves the box [lo, hi], if
/// it meets the box ahead of the origin (entry < 0: the origin is inside).
fn slab(o: Vec3, inv: Vec3, lo: Vec3, hi: Vec3) -> Option<(f32, f32)> {
    let t0 = (lo - o) * inv;
    let t1 = (hi - o) * inv;
    let tmin = t0.min(t1).max_element();
    let tmax = t0.max(t1).min_element();
    (tmax >= tmin.max(0.0)).then_some((tmin, tmax))
}

/// A placed piece's triangles for picking (world space, as `build` makes them), in runs of 64
/// with their own boxes so a ray skips most of a big piece.
pub struct PickMesh {
    pos: Vec<Vec3>,
    idx: Vec<u32>,
    runs: Vec<(Vec3, Vec3, usize, usize)>,
}

impl PickMesh {
    pub fn of(p: &Piece) -> Self {
        let md = build(p).md;
        Self::new(md.pos.iter().map(|v| Vec3::from(*v)).collect(), md.idx)
    }

    fn new(pos: Vec<Vec3>, idx: Vec<u32>) -> Self {
        let n = idx.len() / 3;
        let runs = (0..n.div_ceil(64))
            .map(|r| {
                let (s, e) = (r * 64, ((r + 1) * 64).min(n));
                let (lo, hi) = idx[s * 3..e * 3].iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), &i| (lo.min(pos[i as usize]), hi.max(pos[i as usize])));
                (lo - Vec3::splat(1e-3), hi + Vec3::splat(1e-3), s, e)
            })
            .collect();
        Self { pos, idx, runs }
    }

    /// The ray's nearest hit on a front face before `max_t`. Back faces are culled on screen,
    /// so they don't pick either (the camera inside a vault sees and picks its inner face).
    pub fn hit(&self, o: Vec3, d: Vec3, max_t: f32) -> Option<f32> {
        let inv = Vec3::ONE / d;
        let (mut lim, mut best) = (max_t, None);
        for &(lo, hi, s, e) in &self.runs {
            if !slab(o, inv, lo, hi).is_some_and(|(t0, _)| t0 < lim) {
                continue;
            }
            for t in self.idx[s * 3..e * 3].chunks_exact(3) {
                let a = self.pos[t[0] as usize];
                let (e1, e2) = (self.pos[t[1] as usize] - a, self.pos[t[2] as usize] - a);
                let pv = d.cross(e2);
                // Moller-Trumbore; det > 0: counter-clockwise towards the camera, a front face
                let det = e1.dot(pv);
                if det <= 1e-12 {
                    continue;
                }
                let tv = o - a;
                let u = tv.dot(pv) / det;
                if !(0.0..=1.0).contains(&u) {
                    continue;
                }
                let qv = tv.cross(e1);
                let v = d.dot(qv) / det;
                if v < 0.0 || u + v > 1.0 {
                    continue;
                }
                let tt = e2.dot(qv) / det;
                if tt > 1e-4 && tt < lim {
                    (lim, best) = (tt, Some(tt));
                }
            }
        }
        best
    }
}

/// Pick meshes by piece id, rebuilt when the piece changes (`key_of`); past 384 the least
/// recently used are dropped down to 256.
#[derive(Default)]
pub struct PickCache {
    map: std::collections::HashMap<u32, (u64, u64, PickMesh)>,
    tick: u64,
}

impl PickCache {
    fn get(&mut self, p: &Piece) -> &PickMesh {
        self.tick += 1;
        let (k, tick) = (key_of(p), self.tick);
        if !self.map.get(&p.id).is_some_and(|e| e.0 == k) {
            self.map.insert(p.id, (k, tick, PickMesh::of(p)));
            if self.map.len() > 384 {
                let mut ticks: Vec<u64> = self.map.values().map(|e| e.1).collect();
                ticks.sort_unstable();
                let cut = ticks[ticks.len() - 256];
                self.map.retain(|_, e| e.1 >= cut);
            }
        }
        let e = self.map.get_mut(&p.id).expect("cached above");
        e.1 = tick;
        &e.2
    }
}

/// The placed piece the ray (from `o` along `d`) really meets before `max_t`, and where. The
/// pieces' boxes are only the broad phase: the candidates' triangles decide, nearest box
/// first, so a vault, carpet or trim run whose box holds the camera is picked only where the
/// crosshair is on its surface.
fn pick<'a>(pieces: impl Iterator<Item = (&'a Piece, &'a PieceBounds)>, cache: &mut PickCache, o: Vec3, d: Vec3, max_t: f32) -> Option<(&'a Piece, &'a PieceBounds, f32)> {
    let (inv, pad) = (Vec3::ONE / d, Vec3::splat(0.01));
    let mut cands: Vec<(f32, &'a Piece, &'a PieceBounds)> = pieces.filter_map(|(p, b)| slab(o, inv, b.0 - pad, b.1 + pad).filter(|s| s.0 < max_t).map(|s| (s.0.max(0.0), p, b))).collect();
    cands.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut best: Option<(&'a Piece, &'a PieceBounds, f32)> = None;
    for (t0, p, b) in cands {
        let lim = best.map_or(max_t, |x| x.2);
        if t0 >= lim {
            break;
        }
        if let Some(t) = cache.get(p).hit(o, d, lim) {
            best = Some((p, b, t));
        }
    }
    best
}

// ---------------------------------------------------------------- blueprints

/// Pieces whose bounds' centre lies in the box [lo, hi] (metres), made relative to `lo`
/// (copying a selection into the clipboard takes its dressing along).
pub fn grab<'a>(pieces: impl Iterator<Item = (&'a Piece, &'a PieceBounds)>, lo: Vec3, hi: Vec3) -> Vec<Piece> {
    pieces
        .filter(|(_, b)| {
            let c = (b.0 + b.1) * 0.5;
            c.cmpge(lo).all() && c.cmple(hi).all()
        })
        .map(|(p, _)| {
            let mut q = p.clone();
            for v in &mut q.pts {
                *v -= lo;
            }
            q
        })
        .collect()
}

/// Places clipboard pieces (relative to a blueprint of `dims` voxels) at `anchor` with the
/// blueprint's rotation (90 degree steps) and mirror, matching `Blueprint::paste`.
pub fn placed(rel: &[Piece], dims: IVec3, anchor: IVec3, rot: u8, mirror: bool) -> Vec<Piece> {
    let d = dims.as_vec3() * VOXEL;
    let point = |s: Vec3| -> Vec3 {
        let s = if mirror { Vec3::new(d.x - s.x, s.y, s.z) } else { s };
        match rot % 4 {
            0 => s,
            1 => Vec3::new(d.z - s.z, s.y, s.x),
            2 => Vec3::new(d.x - s.x, s.y, d.z - s.z),
            _ => Vec3::new(s.z, s.y, d.x - s.x),
        }
    };
    let vector = |s: Vec3| -> Vec3 {
        let s = if mirror { Vec3::new(-s.x, s.y, s.z) } else { s };
        match rot % 4 {
            0 => s,
            1 => Vec3::new(-s.z, s.y, s.x),
            2 => Vec3::new(-s.x, s.y, -s.z),
            _ => Vec3::new(s.z, s.y, -s.x),
        }
    };
    let base = anchor.as_vec3() * VOXEL;
    rel.iter()
        .map(|p| {
            let mut q = p.clone();
            q.id = new_id();
            q.pts = p.pts.iter().map(|v| base + point(*v)).collect();
            // traced runs keep "out = dir x Y" by running the other way when mirrored
            // (pieces whose points mean centre, rims and corners keep their order)
            if mirror && matches!(p.def().mode, Mode::Trim(_) | Mode::Top | Mode::Ground | Mode::Line | Mode::Level) && !matches!(p.def, "Round Facing" | "Round Coping" | "Gable Roof") {
                // a compound path's centre line and side samples each reverse on their own
                // (mirror + reverse keeps every sample on its side)
                let n = p.w as usize;
                if n >= 2 && q.pts.len() == n * (1 + PATH_OFFSETS.len()) {
                    for block in q.pts.chunks_mut(n) {
                        block.reverse();
                    }
                } else {
                    q.pts.reverse();
                }
            }
            if matches!(p.def().mode, Mode::Room | Mode::FloorRoom) && q.pts.len() == 2 {
                let (a, b) = (q.pts[0], q.pts[1]);
                q.pts = vec![a.min(b), a.max(b)];
            }
            if matches!(p.def().mode, Mode::Opening) && q.pts.len() == 2 {
                // keep lo at the low end along the (transformed) wall axis
                q.dir = vector(p.dir);
                q.nrm = vector(p.nrm);
                if mirror {
                    q.dir = -q.dir;
                }
                let (a, b) = (q.pts[0], q.pts[1]);
                let (ya, yb) = (a.y.min(b.y), a.y.max(b.y));
                let (u0, u1) = if (b - a).dot(q.dir) >= 0.0 { (a, b) } else { (b, a) };
                q.pts = vec![Vec3::new(u0.x, ya, u0.z), Vec3::new(u1.x, yb, u1.z)];
            } else {
                q.nrm = vector(p.nrm);
                q.dir = vector(p.dir);
            }
            let f = vector(Vec3::new(p.yaw.sin(), 0.0, p.yaw.cos()));
            q.yaw = f.x.atan2(f.z);
            q
        })
        .collect()
}

// ---------------------------------------------------------------- save / load

pub fn save_text<'a>(pieces: impl Iterator<Item = &'a Piece>) -> String {
    let mut s = String::new();
    for p in pieces {
        let pts: Vec<String> = p.pts.iter().map(|q| format!("{:.3},{:.3},{:.3}", q.x, q.y, q.z)).collect();
        s.push_str(&format!(
            "{}|{}|{}|{:.2}|{:.3}|{}|{:.3}|{:.3}|{:.4}|{:.3},{:.3},{:.3}|{:.3},{:.3},{:.3}|{}|{:.3}{}\n",
            p.def,
            p.seed,
            p.mat,
            p.ruin,
            p.scale,
            p.closed as u8,
            p.h,
            p.w,
            p.yaw,
            p.nrm.x,
            p.nrm.y,
            p.nrm.z,
            p.dir.x,
            p.dir.y,
            p.dir.z,
            pts.join(";"),
            p.found,
            // optional last field: the paint override (old builds read the line without it)
            p.paint.map(|l| format!("|{l}")).unwrap_or_default()
        ));
    }
    s
}

pub fn parse_line(l: &str) -> Option<Piece> {
    let f: Vec<&str> = l.trim().split('|').collect();
    if f.len() < 12 {
        return None;
    }
    let d = def(f[0])?;
    let v3 = |s: &str| -> Option<Vec3> {
        let c: Vec<f32> = s.split(',').filter_map(|x| x.parse().ok()).collect();
        (c.len() == 3).then(|| Vec3::new(c[0], c[1], c[2]))
    };
    let pts: Vec<Vec3> = f[11].split(';').filter_map(v3).collect();
    if pts.is_empty() {
        return None;
    }
    Some(Piece {
        id: new_id(),
        def: d.name,
        seed: f[1].parse().ok()?,
        mat: f[2].parse().ok()?,
        ruin: f[3].parse().ok()?,
        scale: f[4].parse().ok()?,
        closed: f[5] == "1",
        h: f[6].parse().ok()?,
        w: f[7].parse().ok()?,
        yaw: f[8].parse().ok()?,
        nrm: v3(f[9])?,
        dir: v3(f[10])?,
        pts,
        // optional (older saves have no foundation field)
        found: f.get(12).and_then(|x| x.parse().ok()).unwrap_or(0.0),
        // optional (older saves have no paint field)
        paint: f.get(13).and_then(|x| x.parse::<u8>().ok()).filter(|l| (*l as usize) < crate::textures::LAYERS),
    })
}

/// Spawns every piece in a saved text; returns how many.
pub fn load_text(commands: &mut Commands, text: &str) -> usize {
    let mut n = 0;
    for p in text.lines().filter_map(parse_line) {
        spawn_cmd(commands, p);
        n += 1;
    }
    n
}

/// The textured piece for an old primitive prop kind (props::PROP_KINDS order), if any.
pub fn prop_piece(kind: u8, pos: Vec3, yaw: f32) -> Option<Piece> {
    let name = match kind {
        0 => "Barrel",
        1 => "Crate",
        2 => "Hand Cart",
        3 => "Standard",
        4 => "Sack Pile",
        5 => "Table",
        6 => "Stone Bench",
        7 => "Covered Well",
        8 => "Weapon Rack",
        9 => "Signpost",
        _ => return None,
    };
    let d = def(name)?;
    let seed = ((pos.x * 7.3 + pos.z * 13.1) as i32 as u32).wrapping_mul(2654435761) | 1;
    Some(Piece { id: new_id(), def: d.name, pts: vec![pos], yaw, scale: 1.0, h: 4.0, seed, ..default() })
}

/// Pieces placed by the shots demo.
#[derive(Resource, Default)]
pub struct DemoArch(pub Vec<Piece>);

pub fn place_demo(demo: Option<Res<DemoArch>>, mut commands: Commands) {
    if let Some(d) = demo {
        for p in &d.0 {
            spawn_cmd(&mut commands, p.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paint_override_saves_and_loads_and_old_saves_still_load() {
        let d = &DEFS[0];
        let mut p = Piece { id: 1, def: d.name, pts: vec![Vec3::new(1.0, 2.0, 3.0)], scale: 1.0, h: 4.0, seed: 7, ..Default::default() };
        let own = p.layer();
        let plain = save_text(std::iter::once(&p));
        let back = parse_line(plain.lines().next().unwrap()).unwrap();
        assert_eq!((back.paint, back.layer()), (None, own));
        p.paint = Some(18);
        assert_eq!(p.layer(), 18);
        let txt = save_text(std::iter::once(&p));
        // the paint field goes on the end, so older builds still read the line
        assert!(txt.starts_with(plain.trim_end()) && txt.trim_end().ends_with("|18"), "{txt}");
        let back = parse_line(txt.lines().next().unwrap()).unwrap();
        assert_eq!((back.paint, back.layer(), back.def, back.seed), (Some(18), 18, d.name, 7));
        assert_eq!(save_text(std::iter::once(&back)), txt, "a round trip keeps the line");
        // an old save (no foundation, no paint field) still loads, unpainted
        let old = plain.trim_end().split('|').take(12).collect::<Vec<_>>().join("|");
        let back = parse_line(&old).unwrap();
        assert_eq!((back.paint, back.found, back.layer()), (None, 0.0, own));
        // a paint field past the library is dropped, the piece kept
        assert_eq!(parse_line(&format!("{}|99", plain.trim_end())).unwrap().paint, None);
    }

    #[test]
    fn arrays_count_like_sketchup_and_wall_pieces_shift_rigidly() {
        // x5: 4 more after the copy (5 copies in all); /5: 4 between the original and the copy
        assert_eq!(array_steps(5, false), vec![1.0, 2.0, 3.0, 4.0]);
        let d = array_steps(5, true);
        assert_eq!(d.len(), 4);
        assert!((d[0] + 0.8).abs() < 1e-6 && (d[3] + 0.2).abs() < 1e-6);
        assert!(array_steps(1, false).is_empty() && array_steps(500, false).len() == ARRAY_MAX - 1);
        assert_eq!(array_typed("x5"), Some((5, false)));
        assert_eq!(array_typed("5x"), Some((5, false)));
        assert_eq!(array_typed("/4"), Some((4, true)));
        assert_eq!(array_typed("x"), None);
        assert_eq!(array_typed("/0"), None);
        // a piece fitted to a wall moves with its group as it is
        let w = VWorld::default();
        let torch = Piece { def: "Wall Torch", pts: vec![Vec3::new(1.0, 2.0, 3.0)], ..default() };
        let s = shifted(&w, &torch, Vec3::new(2.0, 0.0, -1.0));
        assert_eq!(s.pts[0], Vec3::new(3.0, 2.0, 2.0));
    }

    #[test]
    fn edits_turn_and_rebuild_runs() {
        // a Line run turns about its centroid, a Floor piece about its anchor, wall pieces refuse
        let mut pts = vec![Vec3::new(0.0, 1.0, 0.0), Vec3::new(4.0, 1.0, 0.0)];
        let mut yaw = 0.0;
        assert!(turn_pts(Mode::Line, &mut yaw, &mut pts, std::f32::consts::FRAC_PI_2));
        assert!(((pts[0] + pts[1]) * 0.5 - Vec3::new(2.0, 1.0, 0.0)).length() < 1e-4);
        assert!((pts[0].x - 2.0).abs() < 1e-4 && (pts[0].z.abs() - 2.0).abs() < 1e-4 && pts[0].y == 1.0);
        assert_eq!(yaw, 0.0);
        assert!(turn_pts(Mode::Floor, &mut yaw, &mut pts, 15f32.to_radians()));
        assert!((yaw - 15f32.to_radians()).abs() < 1e-5);
        assert!(!turn_pts(Mode::Wall, &mut yaw, &mut pts, 0.3));
        // a Ground run is rebuilt from its ends, a deck from its deck line
        let fence = Piece { def: "Iron Spear Fence", pts: vec![Vec3::ZERO, Vec3::X, Vec3::X * 2.0], ..default() };
        assert_eq!(defining(&fence), vec![Vec3::ZERO, Vec3::X * 2.0]);
        let deck = Piece { def: "Wooden Walkway", pts: vec![Vec3::ZERO, Vec3::X * 4.0, Vec3::NEG_Y, Vec3::new(4.0, -1.0, 0.0)], ..default() };
        assert_eq!(defining(&deck), vec![Vec3::ZERO, Vec3::X * 4.0]);
    }

    #[test]
    fn pick_takes_the_surface_the_ray_meets_not_a_box_round_the_camera() {
        // a hall's vault: a 10 x 10 m ceiling 6 m up, facing down; its box holds the camera
        let v = |x: f32, z: f32| Vec3::new(x, 6.0, z);
        let vault = PickMesh::new(vec![v(0.0, 0.0), v(10.0, 0.0), v(10.0, 10.0), v(0.0, 10.0)], vec![0, 1, 2, 0, 2, 3]);
        let (eye, down) = (Vec3::new(5.0, 2.0, 5.0), Vec3::new(0.3, -1.0, 0.2).normalize());
        assert!(slab(eye, Vec3::ONE / down, Vec3::ZERO, v(10.0, 10.0)).is_some_and(|s| s.0 < 0.0));
        // looking at the floor the ray never meets the vault (the old box pick took it)
        assert_eq!(vault.hit(eye, down, 100.0), None);
        // looking up it does, 4 m up, unless something nearer (or the voxel face) comes first
        let t = vault.hit(eye, Vec3::Y, 100.0).unwrap();
        assert!((t - 4.0).abs() < 1e-3, "{t}");
        assert_eq!(vault.hit(eye, Vec3::Y, 3.5), None);
        // from above, its back faces are culled on screen and don't pick either
        assert_eq!(vault.hit(Vec3::new(5.0, 9.0, 5.0), Vec3::NEG_Y, 100.0), None);
        // a box in front of the camera is entered ahead of it
        let s = slab(Vec3::new(-3.0, 2.0, 5.0), Vec3::ONE / Vec3::new(1.0, 0.01, 0.01).normalize(), Vec3::ZERO, v(10.0, 10.0)).unwrap();
        assert!((s.0 - 3.0).abs() < 0.01, "{s:?}");
    }

    /// Every piece builds a non-empty, finite mesh with sane triangles, in every material, at
    /// full ruin and none.
    #[test]
    fn every_piece_builds() {
        let mut heavy: Vec<(&str, usize, usize, f32)> = Vec::new();
        for d in DEFS.iter().filter(|d| !matches!(d.mode, Mode::Structure | Mode::Scatter)) {
            for ruin in [0.0f32, 1.0] {
                let mut p = Piece { id: 1, def: d.name, seed: 7, ruin, scale: 1.0, h: 4.0, w: 1.0, yaw: 0.3, ..default() };
                p.nrm = Vec3::Z;
                p.dir = Vec3::X;
                p.pts = match d.mode {
                    Mode::Ground => (0..6).map(|i| Vec3::new(i as f32 * d.spacing.max(0.5), (i as f32 * 0.7).sin() * 0.3, 0.0)).collect(),
                    Mode::Line | Mode::Level | Mode::Deck => vec![Vec3::ZERO, Vec3::new(6.0, 1.5, 2.0)],
                    Mode::Trim(_) | Mode::Top => vec![Vec3::ZERO, Vec3::new(5.0, 0.0, 0.0), Vec3::new(5.0, 0.0, 4.0), Vec3::new(0.0, 0.0, 4.0)],
                    Mode::Room => vec![Vec3::new(0.0, 5.0, 0.0), Vec3::new(8.0, 5.0, 5.0)],
                    Mode::FloorRoom => vec![Vec3::new(0.0, 0.5, 0.0), Vec3::new(8.0, 0.5, 5.0)],
                    Mode::Opening => vec![Vec3::ZERO, Vec3::new(1.5, 2.5, 0.0)],
                    Mode::Corner => vec![Vec3::ZERO, Vec3::new(0.0, 4.0, 0.0)],
                    Mode::Wall if d.auto_h => vec![Vec3::ZERO, Vec3::new(0.0, 4.0, 0.0)],
                    _ => vec![Vec3::ZERO],
                };
                if matches!(d.mode, Mode::Trim(_) | Mode::Top) {
                    p.closed = true;
                }
                let m = build(&p);
                assert!(!m.md.idx.is_empty(), "{} (ruin {ruin}) built nothing", d.name);
                assert_eq!(m.md.idx.len() % 3, 0);
                assert!(m.md.pos.iter().all(|q| q.iter().all(|c| c.is_finite())), "{} has NaN vertices", d.name);
                assert!(m.md.idx.iter().all(|&i| (i as usize) < m.md.pos.len()));
                assert!(m.md.idx.len() / 3 < 400_000, "{} is too heavy: {} tris", d.name, m.md.idx.len() / 3);
                // the far LOD mesh builds too: sound and never heavier
                let f = build_detail(&p, lod::Lod::default().detail);
                assert!(!f.md.idx.is_empty() && f.md.idx.len() <= m.md.idx.len(), "{} far mesh: {} vs {} tris", d.name, f.md.idx.len() / 3, m.md.idx.len() / 3);
                assert!(f.md.pos.iter().all(|q| q.iter().all(|c| c.is_finite())) && f.md.idx.iter().all(|&i| (i as usize) < f.md.pos.len()), "{} far mesh is broken", d.name);
                if ruin == 0.0 && m.md.idx.len() / 3 > lod::Lod::default().tris {
                    heavy.push((d.name, m.md.idx.len() / 3, f.md.idx.len() / 3, lod::bounds_drift(&m.md, &f.md)));
                }
            }
        }
        heavy.sort_by(|a, z| z.1.cmp(&a.1));
        let (full, far) = heavy.iter().fold((0, 0), |(a, b), h| (a + h.1, b + h.2));
        let worst = heavy.iter().fold(("", 0.0f32), |w, h| if h.3 > w.1 { (h.0, h.3) } else { w });
        eprintln!("lod: {} heavy pieces, {full} -> {far} tris ({:.0} %), worst bounds drift {:.1} % ({})", heavy.len(), 100.0 * far as f32 / full.max(1) as f32, worst.1 * 100.0, worst.0);
        for h in heavy.iter().take(15) {
            eprintln!("lod:   {:<24} {:>6} -> {:>6} tris  drift {:.1} %", h.0, h.1, h.2, h.3 * 100.0);
        }
    }

    /// A detail at a voxel's centre lands on the cell the voxel paste puts that voxel in, for
    /// every rotation and mirror (same mapping as `Blueprint::source`, inverted).
    #[test]
    fn pasted_details_follow_their_voxels() {
        let dims = IVec3::new(7, 3, 4);
        let source = |l: IVec3, rot: u8, mirror: bool| -> IVec3 {
            let d = dims;
            let mut s = match rot % 4 {
                0 => l,
                1 => IVec3::new(l.z, l.y, d.z - 1 - l.x),
                2 => IVec3::new(d.x - 1 - l.x, l.y, d.z - 1 - l.z),
                _ => IVec3::new(d.x - 1 - l.z, l.y, l.x),
            };
            if mirror {
                s.x = d.x - 1 - s.x;
            }
            s
        };
        for rot in 0..4u8 {
            for mirror in [false, true] {
                let rd = if rot % 2 == 1 { IVec3::new(dims.z, dims.y, dims.x) } else { dims };
                for z in 0..rd.z {
                    for x in 0..rd.x {
                        let l = IVec3::new(x, 1, z);
                        let s = source(l, rot, mirror);
                        let p = Piece { def: "Finial", pts: vec![(s.as_vec3() + Vec3::splat(0.5)) * VOXEL], scale: 1.0, ..default() };
                        let q = placed(&[p], dims, IVec3::ZERO, rot, mirror);
                        let want = (l.as_vec3() + Vec3::splat(0.5)) * VOXEL;
                        assert!(q[0].pts[0].distance(want) < 1e-4, "rot {rot} mirror {mirror}: {:?} vs {:?}", q[0].pts[0], want);
                    }
                }
            }
        }
    }

    /// Every piece survives odd parameters: tiny and huge sizes, partial ruin, many seeds,
    /// short and long runs, small and large openings.
    #[test]
    fn pieces_survive_odd_parameters() {
        for d in DEFS.iter().filter(|d| !matches!(d.mode, Mode::Structure | Mode::Scatter)) {
            for (k, (scale, ruin)) in [(0.5f32, 0.3f32), (2.5, 0.7), (1.0, 0.5), (1.7, 0.0)].iter().enumerate() {
                for seed in [1u32, 977, 65_537] {
                    let mut p = Piece { id: 1, def: d.name, seed: seed + k as u32, ruin: *ruin, scale: *scale, h: 2.0 + k as f32 * 3.0, w: 0.5 + k as f32 * 0.5, yaw: k as f32, mat: k as u8, nrm: Vec3::X, dir: Vec3::NEG_Z, ..default() };
                    let len = [0.7f32, 25.0, 3.0, 9.0][k];
                    p.pts = match d.mode {
                        Mode::Ground => ground_pts_flat(len, d.spacing.max(0.5)),
                        Mode::Line | Mode::Level => vec![Vec3::ZERO, Vec3::new(len, len * 0.2, 0.0)],
                        Mode::Deck => vec![Vec3::new(0.0, 2.0, 0.0), Vec3::new(len, 2.0, 0.0), Vec3::ZERO],
                        Mode::Trim(_) | Mode::Top => vec![Vec3::ZERO, Vec3::new(len, 0.0, 0.0), Vec3::new(len, 0.0, len * 0.6)],
                        Mode::Room | Mode::FloorRoom => vec![Vec3::new(0.0, 4.0, 0.0), Vec3::new(len.max(1.0), 4.0, (len * 0.7).max(1.0))],
                        Mode::Opening => vec![Vec3::ZERO, Vec3::new(0.0, (len * 0.4).max(0.5), -(len * 0.2).max(0.5))],
                        Mode::Corner => vec![Vec3::ZERO, Vec3::new(0.0, len, 0.0)],
                        Mode::Wall if d.auto_h => vec![Vec3::ZERO, Vec3::new(0.0, len.max(1.0), 0.0)],
                        _ => vec![Vec3::new(3.0, 1.0, -2.0)],
                    };
                    p.closed = k % 2 == 1 && matches!(d.mode, Mode::Trim(_) | Mode::Top);
                    let m = build(&p);
                    assert!(m.md.pos.iter().all(|q| q.iter().all(|c| c.is_finite())), "{} NaN at k {k} seed {seed}", d.name);
                    assert!(m.md.idx.len() / 3 < 600_000, "{} too heavy at k {k}: {}", d.name, m.md.idx.len() / 3);
                    let f = build_detail(&p, lod::Lod::default().detail);
                    assert!(f.md.idx.len() <= m.md.idx.len() && f.md.pos.iter().all(|q| q.iter().all(|c| c.is_finite())), "{} far mesh at k {k} seed {seed}", d.name);
                }
            }
        }
    }

    fn ground_pts_flat(len: f32, spacing: f32) -> Vec<Vec3> {
        let n = ((len / spacing).ceil() as usize).max(1);
        (0..=n).map(|i| Vec3::new(len * i as f32 / n as f32, (i as f32).sin() * 0.2, 0.0)).collect()
    }

    /// On a 30% terrain slope a mausoleum is raised to the uphill ground and gets a plinth
    /// reaching below the downhill side; on a built floor it is left alone.
    #[test]
    fn slopes_get_foundations() {
        let mut w = VWorld::default();
        let rock = crate::voxel::Vox { mat: crate::voxel::mats_of(crate::voxel::Family::Terrain)[0], den: 255 };
        for x in -20..20 {
            for z in -20..20 {
                // ground rises 0.3 m per metre along +z
                let top = ((z as f32 * VOXEL * 0.3 + 4.0) / VOXEL) as i32;
                for y in 0..=top {
                    w.set(IVec3::new(x, y, z), rock);
                }
            }
        }
        let g = trace::ground_at(&w, 0.0, 0.0, 6.0);
        let mut p = Piece { def: "Mausoleum", pts: vec![Vec3::new(0.0, g, 0.0)], scale: 1.0, ..default() };
        ground_piece(&w, &mut p);
        assert!(p.found > 0.8, "foundation {}", p.found);
        assert!(p.pts[0].y > g + 0.3, "raised to the uphill side: {} vs {g}", p.pts[0].y);
        let lowest = build(&p).md.pos.iter().map(|q| q[1]).fold(f32::MAX, f32::min);
        assert!(lowest < g - 0.4, "plinth reaches below the downhill ground: {lowest} vs {g}");
        // on a stone floor: untouched
        let stone = crate::voxel::Vox { mat: crate::voxel::mats_of(crate::voxel::Family::Building)[0], den: 255 };
        let mut w2 = VWorld::default();
        for x in -20..20 {
            for z in -20..20 {
                w2.set(IVec3::new(x, 0, z), stone);
            }
        }
        let mut q = Piece { def: "Mausoleum", pts: vec![Vec3::new(0.0, 0.5, 0.0)], scale: 1.0, ..default() };
        ground_piece(&w2, &mut q);
        assert_eq!(q.found, 0.0);
    }

    /// Long ladders carry walkable rest ledges every 6 m; short ones none.
    #[test]
    fn long_ladders_get_rest_ledges() {
        let tall = Piece { def: "Iron Ladder", pts: vec![Vec3::ZERO, Vec3::new(0.0, 14.0, 0.0)], nrm: Vec3::Z, scale: 1.0, ..default() };
        let f = floors_of(&tall);
        assert_eq!(f.len(), 2, "{f:?}");
        assert!((f[0].ya - 6.05).abs() < 1e-3 && (f[1].ya - 12.05).abs() < 1e-3);
        let half = Vec3::new(0.3, 0.9, 0.3);
        let on = Vec3::new(f[0].c.x, 6.05 + 0.9 + 0.05, f[0].c.y);
        assert!(floor_under(f.iter(), on, half).is_some(), "standing on the first ledge");
        let short = Piece { def: "Wooden Ladder", pts: vec![Vec3::ZERO, Vec3::new(0.0, 5.0, 0.0)], nrm: Vec3::Z, scale: 1.0, ..default() };
        assert!(floors_of(&short).is_empty());
        assert!(build(&tall).md.idx.len() > build(&short).md.idx.len());
    }

    /// The player stands on walkway decks and steps: level, sloped, and not from far below.
    #[test]
    fn decks_and_steps_carry_the_player() {
        let half = Vec3::new(0.3, 0.9, 0.3);
        let walk = Piece { def: "Wooden Walkway", pts: vec![Vec3::new(0.0, 1.0, 0.0), Vec3::new(6.0, 1.0, 0.0)], scale: 1.0, ..default() };
        let f = floors_of(&walk);
        assert_eq!(f.len(), 1);
        let top = floor_under(f.iter(), Vec3::new(3.0, 1.07 + 0.9 - 0.1, 0.2), half).expect("on the deck");
        assert!((top - 1.07).abs() < 1e-4);
        assert!(floor_under(f.iter(), Vec3::new(3.0, 0.9 - 1.0, 0.0), half).is_none(), "far below the deck");
        assert!(floor_under(f.iter(), Vec3::new(3.0, 1.97, 3.0), half).is_none(), "beside the deck");
        let steps = Piece { def: "Stone Steps", pts: vec![Vec3::ZERO, Vec3::new(4.0, 2.0, 0.0)], scale: 1.0, ..default() };
        let fs = floors_of(&steps);
        let t = floor_under(fs.iter(), Vec3::new(2.0, 1.0 + 0.9 + 0.1, 0.0), half).expect("on the steps");
        assert!((t - 1.0).abs() < 1e-3, "{t}");
    }

    /// A player walking into a fence or a column is pushed back out, sideways only; one
    /// passing above or beside it is left alone.
    #[test]
    fn colliders_push_the_player_out() {
        let half = Vec3::new(0.3, 0.9, 0.3);
        // a fence run along +x from (0,0,0) to (6,0,0): 0.35 thick, 2 m tall
        let fence = Piece { def: "Iron Spear Fence", pts: vec![Vec3::ZERO, Vec3::new(3.0, 0.0, 0.0), Vec3::new(6.0, 0.0, 0.0)], scale: 1.0, ..default() };
        let cols = colliders(&fence, Vec3::ZERO, Vec3::ONE);
        assert_eq!(cols.len(), 2);
        let mut c = Vec3::new(2.0, 0.9, 0.1);
        push_out(cols.iter(), &mut c, half);
        assert!(c.z.abs() >= 0.3 + 0.175 - 1e-3, "still inside the fence: {c:?}");
        assert!((c.x - 2.0).abs() < 1e-4 && (c.y - 0.9).abs() < 1e-6);
        let mut above = Vec3::new(2.0, 4.5, 0.0);
        push_out(cols.iter(), &mut above, half);
        assert_eq!(above, Vec3::new(2.0, 4.5, 0.0));
        let mut beside = Vec3::new(2.0, 0.9, 1.5);
        push_out(cols.iter(), &mut beside, half);
        assert_eq!(beside, Vec3::new(2.0, 0.9, 1.5));
        // a column's bounds
        let col = Piece { def: "Column", pts: vec![Vec3::ZERO], scale: 1.0, ..default() };
        let cc = colliders(&col, Vec3::new(-0.45, 0.0, -0.45), Vec3::new(0.45, 4.0, 0.45));
        let mut p = Vec3::new(0.5, 1.0, 0.0);
        push_out(cc.iter(), &mut p, half);
        assert!(p.x >= 0.41 + 0.3 - 1e-3, "{p:?}");
    }

    #[test]
    fn save_round_trips() {
        let p = Piece { id: 3, def: "Battlements", pts: vec![Vec3::new(1.0, 2.0, 3.0), Vec3::new(4.0, 2.0, 3.0)], closed: true, seed: 9, mat: 2, ruin: 0.3, scale: 1.1, h: 4.0, w: 0.5, yaw: 0.25, nrm: Vec3::Z, dir: Vec3::X, found: 0.75, paint: None };
        let s = save_text(std::iter::once(&p));
        let q = parse_line(s.lines().next().unwrap()).unwrap();
        assert_eq!(q.def, p.def);
        assert_eq!(q.pts.len(), 2);
        assert!(q.closed && q.mat == 2 && q.seed == 9);
        assert!((q.found - 0.75).abs() < 1e-3);
        // an old-format line (no foundation field) still loads
        let old = s.lines().next().unwrap().rsplit_once('|').unwrap().0.to_string();
        assert_eq!(parse_line(&old).map(|p| p.found), Some(0.0));
    }
}
