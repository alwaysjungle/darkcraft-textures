//! Shape stamps. Every tool (build, remove, terrain, pickaxe, blueprints) writes
//! voxels through `apply`. Sizes are in voxels: 0.5 m = 1, 1 m = 2, 2 m = 4, 4 m = 8.

use crate::voxel::{family, Family, Vox, World, AIR, ISO};
use bevy::math::IVec3;

pub const SIZES_M: [f32; 4] = [0.5, 1.0, 2.0, 4.0];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    // building (sharp)
    Cube,
    Foundation,
    Wall,
    NarrowWall,
    Column,
    Ceiling,
    Stair,
    SteppedWall,
    InvSteppedWall,
    DoorFrame,
    WindowFrame,
    RoofSide,
    RoofOuter,
    RoofInner,
    RoofPeak,
    RoofFlat,
    RoofPeakTop,
    RoofStraightTop,
    RoofStraightEnd,
    // terrain (smooth)
    TerrainCube,
    TerrainBox,
    Rock,
    FlatRamp,
    SteepRamp,
    Disc,
    // terrain brushes (centred on the hit point)
    Flatten,
    Smooth,
    // caves / paths
    PathRoad,
    CaveBlob,
    PathNatural,
    PathMine,
    PathCrypt,
}

pub const BUILD_SHAPES: [Shape; 15] = [
    Shape::Cube, Shape::Foundation, Shape::Wall, Shape::NarrowWall, Shape::Column,
    Shape::Ceiling, Shape::Stair, Shape::SteppedWall, Shape::InvSteppedWall, Shape::DoorFrame,
    Shape::WindowFrame, Shape::RoofSide, Shape::RoofOuter, Shape::RoofInner, Shape::RoofPeak,
];
// Flatten/Smooth brushes stay out until the rake's behaviour is confirmed.
pub const TERRAIN_SHAPES: [Shape; 5] = [Shape::TerrainCube, Shape::Rock, Shape::FlatRamp, Shape::SteepRamp, Shape::Disc];

impl Shape {
    pub fn name(self) -> &'static str {
        match self {
            Shape::Cube => "Cube",
            Shape::Foundation => "Foundation",
            Shape::Wall => "Wall",
            Shape::NarrowWall => "Narrow Wall",
            Shape::Column => "Column",
            Shape::Ceiling => "Ceiling",
            Shape::Stair => "Stair",
            Shape::SteppedWall => "Stepped Wall",
            Shape::InvSteppedWall => "Inverted Stepped Wall",
            Shape::DoorFrame => "Door Frame",
            Shape::WindowFrame => "Window Frame",
            Shape::RoofSide => "Roof Side",
            Shape::RoofOuter => "Roof Outer Corner",
            Shape::RoofInner => "Roof Inner Corner",
            Shape::RoofPeak => "Roof Peak",
            Shape::RoofFlat => "Flat Roof",
            Shape::RoofPeakTop => "Peak Roof Top",
            Shape::RoofStraightTop => "Straight Roof Top",
            Shape::RoofStraightEnd => "Straight Roof Top End",
            Shape::TerrainCube => "Terrain Cube",
            Shape::TerrainBox => "Box",
            Shape::Rock => "Rock",
            Shape::FlatRamp => "Flat Ramp",
            Shape::SteepRamp => "Steep Ramp",
            Shape::Disc => "Disc",
            Shape::Flatten => "Flatten (level pad)",
            Shape::Smooth => "Smooth",
            Shape::CaveBlob => "Cave Blob",
            Shape::PathRoad => "Graded Road",
            Shape::PathNatural => "Natural Tunnel",
            Shape::PathMine => "Mine Tunnel",
            Shape::PathCrypt => "Crypt Corridor",
        }
    }

    pub fn smooth(self) -> bool {
        matches!(
            self,
            Shape::TerrainCube
                | Shape::TerrainBox
                | Shape::Rock
                | Shape::FlatRamp
                | Shape::SteepRamp
                | Shape::Disc
                | Shape::Flatten
                | Shape::Smooth
                | Shape::CaveBlob
        )
    }

    pub fn brush(self) -> bool {
        matches!(self, Shape::Flatten | Shape::Smooth)
    }

    /// Unrotated dims (W along x, H along y, D along z) for edge length `s` voxels.
    pub fn dims(self, s: i32) -> IVec3 {
        let t = (s / 4).max(1); // wall thickness: 0.5 m at 2 m, 1 m at 4 m
        match self {
            Shape::Foundation => IVec3::new(s, (s / 2).max(1), s),
            Shape::Wall | Shape::SteppedWall | Shape::InvSteppedWall | Shape::DoorFrame | Shape::WindowFrame => IVec3::new(s, s, t),
            Shape::NarrowWall => IVec3::new((s / 2).max(1), s, t),
            Shape::Column => IVec3::new(t, s, t),
            Shape::Ceiling | Shape::RoofFlat => IVec3::new(s, t, s),
            Shape::TerrainBox => IVec3::new(s, (s / 2).max(1), s),
            Shape::Disc => IVec3::new(s + s / 2, t, s + s / 2),
            _ => IVec3::splat(s),
        }
    }

    /// Building mask: is shape-space voxel (x,y,z) filled? (inside dims)
    /// `q` is a frame's border, which stays the stamp's own when a drag stretches it.
    fn mask(self, p: IVec3, d: IVec3, q: i32) -> bool {
        let (x, y, z) = (p.x, p.y, p.z);
        match self {
            Shape::Stair => y <= z * d.y / d.z,
            Shape::SteppedWall => y <= x * d.y / d.x,
            Shape::InvSteppedWall => y >= x * d.y / d.x,
            Shape::DoorFrame => !(x >= q && x < d.x - q && y < d.y - q),
            Shape::WindowFrame => !(x >= q && x < d.x - q && y >= q && y < d.y - q),
            Shape::RoofSide => {
                let h = z * d.y / d.z;
                y <= h && y + 1 >= h
            }
            Shape::RoofOuter => {
                let h = x.min(z) * d.y / d.z;
                y <= h && y + 1 >= h
            }
            Shape::RoofInner => {
                let h = x.max(z) * d.y / d.z;
                y <= h && y + 1 >= h
            }
            Shape::RoofPeak | Shape::RoofStraightTop => {
                let h = z.min(d.z - 1 - z) * 2 * d.y / d.z;
                y <= h && y + 1 >= h
            }
            Shape::RoofPeakTop => {
                let h = x.min(d.x - 1 - x).min(z).min(d.z - 1 - z) * 2 * d.y / d.z;
                y <= h && y + 1 >= h
            }
            Shape::RoofStraightEnd => {
                let h = z.min(d.z - 1 - z).min(x) * 2 * d.y / d.z;
                y <= h && y + 1 >= h
            }
            _ => true,
        }
    }

    /// Terrain density 0..1 for shape-space point (voxel centre, in voxels, float).
    fn density(self, p: [f32; 3], d: IVec3, seed: u32) -> f32 {
        let (w, h, dd) = (d.x as f32, d.y as f32, d.z as f32);
        let (x, y, z) = (p[0], p[1], p[2]);
        let boxd = |x: f32, y: f32, z: f32| {
            let qx = (x - w * 0.5).abs() - w * 0.5;
            let qy = (y - h * 0.5).abs() - h * 0.5;
            let qz = (z - dd * 0.5).abs() - dd * 0.5;
            let o = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2) + qz.max(0.0).powi(2)).sqrt();
            o + qx.max(qy).max(qz).min(0.0)
        };
        let sdf = match self {
            Shape::TerrainCube => boxd(x, y, z),
            Shape::Rock => {
                let c = [w * 0.5, h * 0.45, dd * 0.5];
                let r = w * 0.48;
                let l = ((x - c[0]).powi(2) + ((y - c[1]) * 1.25).powi(2) + (z - c[2]).powi(2)).sqrt();
                let n = crate::voxel::hash01(IVec3::new((x * 0.7) as i32, (y * 0.7) as i32, (z * 0.7) as i32), seed);
                l - r + (n - 0.5) * w * 0.18
            }
            Shape::FlatRamp | Shape::SteepRamp => {
                let k = if self == Shape::FlatRamp { 0.5 } else { 1.0 };
                let top = (z / dd) * h * k;
                boxd(x, y, z).max(y - top)
            }
            Shape::Disc => {
                let l = ((x - w * 0.5).powi(2) + (z - dd * 0.5).powi(2)).sqrt() - w * 0.5;
                l.max((y - h * 0.5).abs() - h * 0.5)
            }
            Shape::CaveBlob => {
                // organic hollow: noise-displaced sphere with a flatter floor
                let (cx, cy, cz) = (x - w * 0.5, y - h * 0.5, z - dd * 0.5);
                let l = (cx * cx + (cy * 1.15).powi(2) + cz * cz).sqrt();
                let n = crate::noise::fbm3(x * 0.3 + seed as f32 * 0.01, y * 0.3, z * 0.3, 3, seed);
                (l - w * 0.5 * (0.82 + 0.32 * n)).max(h * 0.16 - y)
            }
            _ => boxd(x, y, z),
        };
        (0.5 - sdf).clamp(0.0, 1.0)
    }
}

/// Which material list an entry offers (Enshrouded keeps roof materials separate).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Build,
    Roof,
    Terrain,
    /// terrain sculpt brush (raise, dig, flatten, smooth, paint, swap): radius + strength
    Brush,
    Water,
    /// two-click path tools (tunnels, crypt corridors)
    Path,
    /// box selection (copy / cut / delete / save blueprint)
    Select,
    /// paste the clipboard blueprint
    Paste,
    /// procedural structure kit (pasted like a blueprint)
    Kit,
    /// parametric structure (towers, keeps, houses, chapels, walls, terraces, crags): drag a
    /// footprint or click; built to that size (`structures`)
    Gen,
    /// one of the builder's own saved structures (`prefabs`), placed like a kit
    Prefab,
    /// light prop (torch, brazier, lantern, candles)
    Light,
    /// level-design marker (checkpoint, enemy, boss, item, shortcut...)
    Marker,
    /// dressing prop (barrel, crate, cart, banner...)
    Prop,
    /// atmosphere zone (placeable local fog volume)
    Fog,
    /// ruin lane: EverAfter ruin tool (ruin_bridge: chip, crack, breach, collapse...)
    Ruin,
    /// architecture detail kit (railings, parapets, trims, vaults, columns, arches, ornament)
    Arch,
}

pub struct Entry {
    pub name: &'static str,
    pub short: &'static str,
    pub shape: Shape,
    pub size: i32,
    pub kind: Kind,
}

pub struct Row {
    pub label: &'static str,
    pub entries: Vec<Entry>,
}

/// What a catalogue row holds (the Tab picker's line).
pub fn row_help(label: &str) -> &'static str {
    match label {
        "FIRE" => "live flames (no smoke): candle, torch, campfire, bonfire, blaze, ember bed - click places, RMB removes, [ ] size",
        "SMOKE" => "live smoke (no flame): thin, chimney, column, low - place it on a fire or anywhere; N / B turn and strengthen the wind",
        "1M" => "the smallest blocks: single 0.5 m voxels and 1 m cubes, for fine detail",
        "2M" => "building parts on a 2 m grid: foundations, walls, window frames, columns, stairs",
        "4M" => "the same parts on a 4 m grid: wide walls, big windows, door frames",
        "2M ROOFS" | "4M ROOFS" => "roof slopes, corners, flats and ridges (on a 2 m or 4 m grid)",
        "TERRAIN" => "ground shapes: earth cubes, rocks, ramps, discs and boxes",
        "BRUSHES" => "sculpt the ground: hold LMB to raise, dig, flatten, smooth or paint",
        "PATHS+CAVES" => "roads and tunnels clicked point by point, and caves carved in one click",
        "SELECT" => "copy, cut, clear or save a box of the world, and paste it back",
        "KITS" => "ready-made buildings: one click places a whole tower, wall or gate",
        "MOUNTAIN KIT" => "real rock pieces to build a mountain from: cliff panels, corners, brows, ridges, pinnacles, boulders - R turns, M mirrors, they merge with the ground and each other",
        "MY STRUCTURES" => "your own saved structures: with the hand (V) double-click a building (or box it), Ctrl+S, name it",
        "STRUCTURES" => "whole buildings to any size: drag a footprint (or click), [ ] height, B style, T new details, R turn",
        "PROPS" => "small objects: barrels, crates, carts, banners, tables, wells",
        "MARKERS" => "gameplay markers saved for the game: checkpoints, enemies, bosses and more",
        "LIGHTS" => "light sources: wall torches, braziers, lanterns, candles",
        "ATMOSPHERE" => "fog zones: a mist volume where you click",
        "WATER" => "pour water that flows, an endless spring, or drain it",
        "RUIN" => "age and damage what is built: ruin brushes and whole-area ruin looks",
        _ => "architecture pieces (also in the Tools panel browser): LMB places, E selects, RMB removes",
    }
}

/// A one-line description of a catalogue entry (the Tab picker's line; the architecture
/// pieces' come from their generators' doc comments, `thumbs::arch_desc`).
pub fn describe(e: &Entry) -> String {
    use Kind::*;
    use Shape::*;
    let what = match (&e.kind, &e.shape) {
        (Arch, _) => {
            return crate::thumbs::arch_desc(e.name).map(str::to_string).or_else(|| crate::arch::def(e.name).map(|d| crate::arch::mode_help(d.mode).to_string())).unwrap_or_default();
        }
        (Build, Cube) => "solid wall stone: one block, or a stack when dragged",
        (Roof, Cube) => "a block of solid roof tiles",
        (_, TerrainCube) => "a solid cube of earth",
        (_, Foundation) => "a solid base slab that levels the ground under a building",
        (_, NarrowWall) => "a thin wall panel",
        (_, Wall) => "a full wall panel",
        (_, WindowFrame) => "a wall panel with a window opening",
        (_, DoorFrame) => "a wall panel with a doorway you can walk through",
        (_, Column) => "a square pillar",
        (_, Ceiling) => "a flat floor or ceiling slab",
        (_, Stair) => "a flight of steps",
        (_, SteppedWall) => "a wall that steps down, for stair sides and gables",
        (_, InvSteppedWall) => "a stepped wall the other way round",
        (_, RoofSide) => "a sloped run of roof",
        (_, RoofOuter) => "a roof's outer corner",
        (_, RoofInner) => "a roof's inner corner",
        (_, RoofFlat) => "a flat roof slab",
        (_, RoofPeak) | (_, RoofPeakTop) => "the pointed cap where four slopes meet",
        (_, RoofStraightTop) => "the ridge along the top of two slopes",
        (_, RoofStraightEnd) => "the end cap of a ridge",
        (_, Rock) => "a rough boulder",
        (_, FlatRamp) => "a gentle earth ramp",
        (_, SteepRamp) => "a steep earth ramp",
        (_, Disc) => "a round, flat platform of earth",
        (_, TerrainBox) => "a big box of earth",
        (_, CaveBlob) => "carves a rounded cave out of the ground where you click",
        (Path, PathRoad) => "a graded road: click the start, then each point; RMB stops",
        (Path, PathNatural) => "a natural tunnel through the rock along the clicked points",
        (Path, PathMine) => "a timbered mine tunnel along the clicked points",
        (Path, PathCrypt) => "a stone-lined crypt corridor along the clicked points",
        (Brush, _) => "a sculpt brush: hold LMB to apply, RMB for the opposite; wheel radius, Alt+wheel strength",
        (Select, _) => "two clicks mark a box; then Ctrl+C copy, Ctrl+X cut, Del clear, Ctrl+S save as a blueprint",
        (Paste, _) => "puts down the clipboard or a saved blueprint ([ ]); R turns it, M mirrors it",
        (Kit, _) if e.name.contains("scatter") => "a whole hamlet of houses and props scattered round the click",
        (Kit, _) => "a ready-made building: click the ground to place it whole; R turns it",
        (Prop, _) => "a small object: LMB places it, RMB removes the nearest, R turns the next",
        (Marker, _) => "a gameplay marker saved with the map for the game: LMB places, RMB removes",
        (Light, _) => "a light source: LMB places it, RMB removes the nearest",
        (Fog, _) => "a fog zone: LMB places it; wheel sets its size, Ctrl+wheel its height",
        (Water, _) if e.name == "Drain" => "removes the water round the click",
        (Water, _) if e.name.starts_with("Spring") => "an endless source: water keeps flowing out of it",
        (Water, _) => "pours water that flows downhill and fills hollows",
        (Ruin, _) if e.name.starts_with("Ruin Area") => "ruins a whole area in one look: drag a box on the ground or click a building",
        (Ruin, _) => "a ruin brush: LMB applies it, RMB cleans; wheel radius, Ctrl+wheel strength",
        _ => "",
    };
    what.to_string()
}

/// Shape catalogue in rows, laid out like the in-game picker (1M, 2M, 4M, roofs, terrain).
pub fn catalogue() -> Vec<Row> {
    use Kind::*;
    use Shape::*;
    let e = |name, short, shape, size, kind| Entry { name, short, shape, size, kind };
    // Picker order from the screenshot. Unconfirmed tiles (2M #5 "small raised square",
    // 4M #5 "thin bar") are left out until identified.
    let tail = |s: i32| {
        vec![
            e("Column", "Column", Column, s, Build),
            e("Ceiling", "Ceiling", Ceiling, s, Build),
            e("Stair", "Stair", Stair, s, Build),
            e("Stepped Wall", "Step W", SteppedWall, s, Build),
            e("Inverted Stepped Wall", "Inv St", InvSteppedWall, s, Build),
        ]
    };
    let mut two = vec![
        e("Foundation", "Found", Foundation, 4, Build),
        e("Narrow Wall", "Narrow", NarrowWall, 4, Build),
        e("Wall", "Wall", Wall, 4, Build),
        e("Window Frame", "Window", WindowFrame, 4, Build),
    ];
    two.extend(tail(4));
    let mut four = vec![
        e("Foundation", "Found", Foundation, 8, Build),
        e("Wide Wall", "Wide", Wall, 8, Build),
        e("Window Frame", "Window", WindowFrame, 8, Build),
        e("Door Frame", "Door", DoorFrame, 8, Build),
    ];
    four.extend(tail(8));
    let roofs = |s: i32| {
        vec![
            e("Roof Side", "Side", RoofSide, s, Roof),
            e("Outer Roof Corner", "Outer", RoofOuter, s, Roof),
            e("Inner Roof Corner", "Inner", RoofInner, s, Roof),
            e("Flat Roof", "Flat", RoofFlat, s, Roof),
            e("Peak Roof Top", "Peak", RoofPeakTop, s, Roof),
            e("Straight Roof Top", "Ridge", RoofStraightTop, s, Roof),
            e("Straight Roof Top End", "Ridge E", RoofStraightEnd, s, Roof),
        ]
    };
    let mut rows = vec![
        Row {
            label: "1M",
            entries: vec![
                e("Single Wall Block", "Block", Cube, 1, Build),
                e("Single Roof Block", "Roof Blk", Cube, 1, Roof),
                e("Single Terrain Block", "Ter Blk", TerrainCube, 1, Terrain),
                e("Wall Blocks", "Wall Blk", Cube, 2, Build),
                e("Cube", "Cube", TerrainCube, 2, Terrain),
            ],
        },
        Row { label: "2M", entries: two },
        Row { label: "4M", entries: four },
        Row { label: "2M ROOFS", entries: roofs(4) },
        Row { label: "4M ROOFS", entries: roofs(8) },
        Row {
            label: "TERRAIN",
            entries: vec![
                e("Terrain Cube", "Cube", TerrainCube, 4, Terrain),
                e("Rock", "Rock", Rock, 4, Terrain),
                e("Flat Ramp", "Flat R", FlatRamp, 4, Terrain),
                e("Steep Ramp", "Steep R", SteepRamp, 4, Terrain),
                e("Disc", "Disc", Disc, 4, Terrain),
                e("Box", "Box", TerrainBox, 8, Terrain),
                e("Clear Site (click two corners, then Del: a level pad)", "Clear", Cube, 1, Select),
                e("Flat Ramp", "Flat R 4", FlatRamp, 8, Terrain),
                e("Steep Ramp", "Steep R 4", SteepRamp, 8, Terrain),
            ],
        },
        Row {
            label: "BRUSHES",
            entries: crate::brushes::BRUSHES.iter().map(|b| e(b.0, b.1, Smooth, 1, Brush)).collect(),
        },
        Row {
            label: "PATHS+CAVES",
            entries: vec![
                e("Graded Road (path, 3 m)", "Road", PathRoad, 6, Path),
                e("Wide Road (path, 6 m)", "Road 6", PathRoad, 12, Path),
                e("Cave Blob (carve)", "Cave", CaveBlob, 8, Terrain),
                e("Cave Chamber (carve)", "Chamber", CaveBlob, 16, Terrain),
                e("Natural Tunnel (path)", "Tunnel", PathNatural, 6, Path),
                e("Mine Tunnel (path)", "Mine", PathMine, 6, Path),
                e("Crypt Corridor (path, lined)", "Crypt", PathCrypt, 8, Path),
                e("Great Vault (path, lined)", "Vault", PathCrypt, 16, Path),
            ],
        },
        Row {
            label: "SELECT",
            entries: vec![
                e("Select Box (Ctrl+C copy, Ctrl+X cut, Del clear, Ctrl+S save)", "Select", Cube, 1, Select),
                e("Paste Blueprint (R rotate, M mirror, [ ] library)", "Paste", Cube, 1, Paste),
            ],
        },
        Row {
            label: "KITS",
            entries: crate::kits::KITS.iter().map(|n| e(n, n.split(' ').last().unwrap_or(n), Cube, 1, Kit)).collect(),
        },
        Row {
            label: "MOUNTAIN KIT",
            entries: crate::rockkit::MODULES.iter().map(|m| e(m.name, m.short, Cube, 1, Kit)).collect(),
        },
        Row {
            label: "STRUCTURES",
            entries: crate::structures::STRUCTURES.iter().map(|&(n, s)| e(n, s, Cube, 1, Gen)).collect(),
        },
        Row { label: crate::prefabs::ROW, entries: crate::prefabs::entries() },
        Row {
            label: "PROPS",
            entries: crate::props::PROP_KINDS.iter().map(|n| e(n, n.split(' ').last().unwrap_or(n), Cube, 1, Prop)).collect(),
        },
        Row {
            label: "MARKERS",
            entries: crate::markers::MARKER_KINDS.iter().map(|(n, _)| e(n, n.split(' ').next().unwrap_or(n), Cube, 1, Marker)).collect(),
        },
        Row {
            label: "LIGHTS",
            entries: crate::lights::LIGHT_KINDS.iter().map(|(n, _)| e(n, n.split(' ').last().unwrap_or(n), Cube, 1, Light)).collect(),
        },
        // live fires and smoke (fire.rs): placed through the light tool's branch
        Row {
            label: "FIRE",
            entries: crate::fire::FIRE_KINDS.iter().filter(|(_, k)| !k.is_smoke()).map(|(n, _)| e(n, n.split(' ').next().unwrap_or(n), Cube, 1, Light)).collect(),
        },
        Row {
            label: "SMOKE",
            entries: crate::fire::FIRE_KINDS.iter().filter(|(_, k)| k.is_smoke()).map(|(n, _)| e(n, n.split(' ').next().unwrap_or(n), Cube, 1, Light)).collect(),
        },
        Row {
            label: "ATMOSPHERE",
            entries: crate::fog::PRESETS.iter().map(|p| e(p.name, p.short, Cube, 1, Fog)).collect(),
        },
        Row {
            label: "WATER",
            entries: vec![
                e("Pour Water", "Pour", TerrainCube, 4, Water),
                e("Spring (endless source)", "Spring", Cube, 1, Water),
                e("Drain", "Drain", TerrainCube, 8, Water),
            ],
        },
        // ruin lane: EverAfter ruin toolkit (geometry kinds), kept last so earlier row indices stay put
        Row {
            label: "RUIN",
            entries: crate::ruin_bridge::RUIN_TOOLS
                .iter()
                .map(|&(n, s)| e(n, s, Cube, 1, Ruin))
                .chain(crate::ruin_area::AREA_TOOLS.iter().map(|&(n, s, _)| e(n, s, Cube, 1, Ruin)))
                .collect(),
        },
    ];
    for (label, list) in crate::arch::rows() {
        rows.push(Row { label, entries: list.into_iter().map(|(n, s)| e(n, s, Cube, 1, Arch)).collect() });
    }
    rows
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Op {
    Add(u8),
    Remove,
    /// paint mode (P): texture library layer `l` on every solid voxel, each keeping its family
    /// (textures::mat_for; the ground takes only the ground textures)
    Tex(u8),
}

pub fn rotated_dims(d: IVec3, rot: u8) -> IVec3 {
    if rot % 2 == 1 { IVec3::new(d.z, d.y, d.x) } else { d }
}

/// World-local (lx, lz) inside rotated box -> shape space.
fn unrotate(l: IVec3, d: IVec3, rot: u8) -> IVec3 {
    match rot % 4 {
        0 => l,
        1 => IVec3::new(l.z, l.y, d.z - 1 - l.x),
        2 => IVec3::new(d.x - 1 - l.x, l.y, d.z - 1 - l.z),
        _ => IVec3::new(d.x - 1 - l.z, l.y, l.x),
    }
}

pub type Edit = Vec<(IVec3, Vox)>;

/// Fill amount 0..1 of box-local voxel `l` (may be one outside the box for smooth shapes).
fn fill(shape: Shape, d: IVec3, rd: IVec3, rot: u8, l: IVec3, seed: u32, q: i32) -> f32 {
    let sp = unrotate(l, d, rot);
    if shape.smooth() {
        shape.density([sp.x as f32 + 0.5, sp.y as f32 + 0.5, sp.z as f32 + 0.5], d, seed)
    } else if l.x >= 0 && l.y >= 0 && l.z >= 0 && l.x < rd.x && l.y < rd.y && l.z < rd.z && shape.mask(sp, d, q) {
        1.0
    } else {
        0.0
    }
}

/// Box-local voxels a stamp fills (>= half), for the ghost preview.
pub fn footprint(shape: Shape, size: i32, rot: u8) -> Vec<IVec3> {
    footprint_box(shape, shape.dims(size), frame(size), rot)
}

/// A door or window frame's border (voxels) at stamp size `s`: the wall's thickness.
pub fn frame(s: i32) -> i32 {
    (s / 4).max(1)
}

/// `footprint` of a stamp of any shape-space size `d` (one a drag stretched), frame border `q`.
pub fn footprint_box(shape: Shape, d: IVec3, q: i32, rot: u8) -> Vec<IVec3> {
    let rd = rotated_dims(d, rot);
    let mut out = Vec::new();
    for lz in 0..rd.z {
        for ly in 0..rd.y {
            for lx in 0..rd.x {
                let l = IVec3::new(lx, ly, lz);
                if fill(shape, d, rd, rot, l, 0, q) >= 0.5 {
                    out.push(l);
                }
            }
        }
    }
    out
}

/// Applies a stamp with its rotated box at `anchor`. Returns the undo record.
pub fn apply(w: &mut World, shape: Shape, size: i32, rot: u8, anchor: IVec3, op: Op) -> Edit {
    apply_box(w, shape, shape.dims(size), frame(size), rot, anchor, op)
}

/// `apply` for a stamp of any shape-space size `d` (one a drag stretched), frame border `q`.
pub fn apply_box(w: &mut World, shape: Shape, d: IVec3, q: i32, rot: u8, anchor: IVec3, op: Op) -> Edit {
    let rd = rotated_dims(d, rot);
    let mut undo = Edit::new();
    let pad = if shape.smooth() { 1 } else { 0 };
    let seed = (anchor.x * 31 + anchor.z * 17 + anchor.y) as u32;
    for lz in -pad..rd.z + pad {
        for ly in -pad..rd.y + pad {
            for lx in -pad..rd.x + pad {
                let l = IVec3::new(lx, ly, lz);
                let p = anchor + l;
                let f = fill(shape, d, rd, rot, l, seed, q);
                if f <= 0.0 {
                    continue;
                }
                let old = w.get(p);
                let new = match op {
                    Op::Add(m) => {
                        let fam = family(m);
                        if fam == Family::Building {
                            Vox { mat: m, den: 255 }
                        } else {
                            let den = ((f * 255.0) as u8).max(old.den);
                            // terrain never overwrites building voxels
                            if family(old.mat) == Family::Building && old.solid() { old } else { Vox { mat: if old.solid() && f < 0.5 { old.mat } else { m }, den } }
                        }
                    }
                    Op::Remove => {
                        if !shape.smooth() || family(old.mat) == Family::Building {
                            if f >= 0.5 { AIR } else { old }
                        } else {
                            let den = old.den.min(((1.0 - f) * 255.0) as u8);
                            if den < 8 { AIR } else { Vox { mat: old.mat, den } }
                        }
                    }
                    Op::Tex(l) => match crate::textures::mat_for(l, family(old.mat)) {
                        Some(m) if old.solid() && f >= 0.5 => Vox { mat: m, den: old.den },
                        _ => old,
                    },
                };
                if new != old {
                    undo.push((p, w.set(p, new)));
                }
            }
        }
    }
    let _ = ISO;
    undo
}

fn smoothstep01(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Terrain brushes, centred on `center` (voxel coords) with radius `r` voxels.
/// Flatten: levels to the plane at the top of `center`, cutting above and filling below.
/// Smooth: blurs terrain density. Building voxels are never touched.
pub fn brush(w: &mut World, shape: Shape, r: i32, center: IVec3, fill_mat: u8) -> Edit {
    let mut undo = Edit::new();
    let rf = r as f32 + 0.5;
    let reach_y = if shape == Shape::Flatten { r * 2 + 2 } else { r + 1 };
    let target_top = center.y as f32 + 1.0; // plane at the hit voxel's top face (voxel units)
    let mut writes: Vec<(IVec3, Vox)> = Vec::new();
    for dz in -r - 1..=r + 1 {
        for dx in -r - 1..=r + 1 {
            let dist = ((dx * dx + dz * dz) as f32).sqrt();
            let wgt = smoothstep01((rf + 0.5 - dist) / 1.5);
            if wgt <= 0.0 {
                continue;
            }
            for dy in -reach_y..=reach_y {
                let p = center + IVec3::new(dx, dy, dz);
                let old = w.get(p);
                if family(old.mat) == Family::Building && old.solid() {
                    continue;
                }
                let new = match shape {
                    Shape::Flatten => {
                        let yc = p.y as f32 + 0.5;
                        let want = ((target_top - yc) + 0.5).clamp(0.0, 1.0) * 255.0;
                        let den = (old.den as f32 + (want - old.den as f32) * wgt).round().clamp(0.0, 255.0) as u8;
                        let m = if old.den > 0 && family(old.mat) == Family::Terrain { old.mat } else { fill_mat };
                        if den < 4 { AIR } else { Vox { mat: m, den } }
                    }
                    _ => {
                        if (dy as f32).abs() > rf || dist * dist + (dy * dy) as f32 > rf * rf {
                            continue;
                        }
                        let mut sum = 0.0;
                        let mut best = (0u8, 0u32);
                        let mut counts = [0u32; 32];
                        for oz in -1..=1 {
                            for oy in -1..=1 {
                                for ox in -1..=1 {
                                    let q = w.get(p + IVec3::new(ox, oy, oz));
                                    sum += match family(q.mat) {
                                        Family::Building if q.solid() => 255.0,
                                        Family::Terrain => q.den as f32,
                                        _ => 0.0,
                                    };
                                    if family(q.mat) == Family::Terrain && q.solid() && (q.mat as usize) < 32 {
                                        counts[q.mat as usize] += 1;
                                        if counts[q.mat as usize] > best.1 {
                                            best = (q.mat, counts[q.mat as usize]);
                                        }
                                    }
                                }
                            }
                        }
                        let avg = sum / 27.0;
                        let den = (old.den as f32 + (avg - old.den as f32) * wgt).round().clamp(0.0, 255.0) as u8;
                        let m = if family(old.mat) == Family::Terrain { old.mat } else if best.0 != 0 { best.0 } else { fill_mat };
                        if den < 4 { AIR } else { Vox { mat: m, den } }
                    }
                };
                if new != old {
                    writes.push((p, new));
                }
            }
        }
    }
    // write after reading so Smooth samples the original field
    for (p, v) in writes {
        undo.push((p, w.set(p, v)));
    }
    let _ = ISO;
    undo
}

/// Places the stamp box against a ray hit. `build` = adjacent to the face, else into it.
/// `snap` aligns the box to multiples of the stamp size on the face plane.
pub fn anchor_for(hit: IVec3, n: IVec3, rd: IVec3, build: bool, snap: i32) -> IVec3 {
    let t = if build { hit + n } else { hit };
    let mut a = t - IVec3::new(rd.x / 2, rd.y / 2, rd.z / 2);
    for ax in 0..3 {
        let ni = n[ax];
        if ni != 0 {
            // flush with the face along the normal axis
            let into_pos = (ni > 0) == build;
            a[ax] = if into_pos { t[ax] } else { t[ax] - rd[ax] + 1 };
        } else if snap > 1 {
            a[ax] = (t[ax]).div_euclid(snap) * snap;
        }
    }
    a
}

// ---------------------------------------------------------------- push / pull (the hand's P)

/// At most this many faces in one Push/Pull region.
pub const FACE_CAP: usize = 4096;

/// The flat face region round the `n` side of `hit`: the connected solid voxels of the same
/// material family whose `n` side is open, in one plane (4-way flood fill), at most `cap`.
/// Empty when `hit`'s `n` side isn't an open face.
pub fn face_region(w: &World, hit: IVec3, n: IVec3, cap: usize) -> Vec<IVec3> {
    let v0 = w.get(hit);
    if !v0.solid() || w.get(hit + n).solid() || n.abs().element_sum() != 1 {
        return Vec::new();
    }
    let fam = family(v0.mat);
    let (u, v) = if n.x != 0 { (IVec3::Y, IVec3::Z) } else if n.y != 0 { (IVec3::X, IVec3::Z) } else { (IVec3::X, IVec3::Y) };
    let mut seen = std::collections::HashSet::from([hit]);
    let mut out = vec![hit];
    let mut i = 0;
    while i < out.len() && out.len() < cap {
        let c = out[i];
        i += 1;
        for d in [u, -u, v, -v] {
            let q = c + d;
            if out.len() < cap && seen.insert(q) {
                let vq = w.get(q);
                if vq.solid() && family(vq.mat) == fam && !w.get(q + n).solid() {
                    out.push(q);
                }
            }
        }
    }
    out
}

/// What a Push/Pull of `faces` by `k` voxels along `n` changes (cell, new voxel): out (k > 0)
/// the open cells in front of each face, filled with that face's block; in (k < 0) the solids
/// of the face's own family in the `-k` layers behind it, cleared.
pub fn push_cells(w: &World, faces: &[IVec3], n: IVec3, k: i32) -> Vec<(IVec3, Vox)> {
    let mut out = Vec::new();
    for &c in faces {
        let v = w.get(c);
        if k > 0 {
            for j in 1..=k {
                let q = c + n * j;
                if !w.get(q).solid() {
                    out.push((q, v));
                }
            }
        } else {
            for j in 0..-k {
                let q = c - n * j;
                let vq = w.get(q);
                if vq.solid() && family(vq.mat) == family(v.mat) {
                    out.push((q, AIR));
                }
            }
        }
    }
    out
}

/// Applies `push_cells` and returns the old voxels (one undo step).
pub fn push_pull(w: &mut World, faces: &[IVec3], n: IVec3, k: i32) -> Edit {
    let mut ed = Edit::new();
    for (p, v) in push_cells(w, faces, n, k) {
        ed.push((p, w.set(p, v)));
    }
    ed
}

#[cfg(test)]
mod push_tests {
    use super::*;

    #[test]
    fn push_pull_extrudes_and_carves_a_flat_face() {
        let ground = crate::voxel::mats_of(Family::Terrain)[0];
        let (a, b) = (16u8, 18u8);
        assert_eq!(family(a), Family::Building);
        let mut w = World::default();
        // ground at y 0, a 6 x 4 wall (x 0..6, y 1..=4) one voxel thick at z 0 in two
        // materials, and a lone block at (8, 1, 0) that doesn't touch it
        for x in -2..12 {
            for z in -3..4 {
                w.set(IVec3::new(x, 0, z), Vox { mat: ground, den: 255 });
            }
        }
        for x in 0..6 {
            for y in 1..=4 {
                w.set(IVec3::new(x, y, 0), Vox { mat: if x < 3 { a } else { b }, den: 255 });
            }
        }
        w.set(IVec3::new(8, 1, 0), Vox { mat: a, den: 255 });
        let snap = |w: &World| -> Vec<(u8, u8)> {
            let mut s = Vec::new();
            for x in -2..12 {
                for y in 0..7 {
                    for z in -3..5 {
                        let v = w.get(IVec3::new(x, y, z));
                        s.push((v.mat, v.den));
                    }
                }
            }
            s
        };
        let before = snap(&w);
        // the +z face: the wall's 24 faces (not the lone block, not the ground)
        let f = face_region(&w, IVec3::new(2, 2, 0), IVec3::Z, FACE_CAP);
        assert_eq!(f.len(), 24);
        assert!(face_region(&w, IVec3::new(2, 2, 1), IVec3::Z, FACE_CAP).is_empty());
        assert_eq!(face_region(&w, IVec3::new(2, 2, 0), IVec3::Z, 10).len(), 10);
        // the top: the wall's 6 top faces only
        assert_eq!(face_region(&w, IVec3::new(0, 4, 0), IVec3::Y, FACE_CAP).len(), 6);
        // out 2: 48 new blocks, each its face's material; undone, the world is as it was
        let ed = push_pull(&mut w, &f, IVec3::Z, 2);
        assert_eq!(ed.len(), 48);
        assert_eq!(w.get(IVec3::new(1, 3, 2)).mat, a);
        assert_eq!(w.get(IVec3::new(4, 3, 2)).mat, b);
        assert!(!w.get(IVec3::new(4, 3, 3)).solid());
        for (p, v) in ed.into_iter().rev() {
            w.set(p, v);
        }
        assert!(snap(&w) == before);
        // in 1: the wall is carved away, the ground under it stays
        let ed = push_pull(&mut w, &f, IVec3::Z, -1);
        assert_eq!(ed.len(), 24);
        assert!(!w.get(IVec3::new(2, 2, 0)).solid());
        assert!(w.get(IVec3::new(2, 0, 0)).solid());
        for (p, v) in ed.into_iter().rev() {
            w.set(p, v);
        }
        assert!(snap(&w) == before);
    }
}
