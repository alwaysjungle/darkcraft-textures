//! The default start level (a plain start, and a new map's first biome pick): a flat stone slab
//! marked with a metre grid and one 2 m cube on it, under the usual sky, sun and fog, like a new
//! Unreal level. No terrain generation, no terrain cache, no backdrop and no far terrain: it
//! boots in a few seconds. The starting land (the `worlds` level, "Starting Land" in the map
//! picker) stays exactly as it was: it is the backup start.

use crate::voxel::{Vox, World, VOXEL};
use bevy::asset::RenderAssetUsages;
use bevy::math::{IVec3, Vec3};
use bevy::mesh::{Indices, Mesh, PrimitiveTopology};

/// The map's side (m): the slab covers all of it.
pub const SIZE: f32 = 48.0;
/// The slab's top (m above the map floor).
pub const TOP: f32 = 2.0;
const CUBE: f32 = 2.0;
/// Stained Plaster slab, Castle Stone cube (voxel::MATS)
const SLAB_MAT: u8 = 16;
const CUBE_MAT: u8 = 11;

/// Lays the slab over the whole map (it replaces the flat floor under it) and the cube at its
/// centre, as building voxels (sharp, walkable, editable like any block).
pub fn build(w: &mut World, size: f32) {
    let n = (size / VOXEL) as i32;
    let top = (TOP / VOXEL) as i32;
    for z in 0..n {
        for y in 0..top {
            for x in 0..n {
                w.set(IVec3::new(x, y, z), Vox { mat: SLAB_MAT, den: 255 });
            }
        }
    }
    let (c, h) = (n / 2, (CUBE / VOXEL) as i32);
    for z in c - h / 2..c + h / 2 {
        for y in top..top + h {
            for x in c - h / 2..c + h / 2 {
                w.set(IVec3::new(x, y, z), Vox { mat: CUBE_MAT, den: 255 });
            }
        }
    }
}

/// The player start (eye) and yaw: on the slab 10 m south of the cube and 2.5 m west, so the
/// camera behind the character sees it to the right; facing north at it (yaw 0 looks
/// along -z).
pub fn spawn(size: f32, half_h: f32) -> (Vec3, f32) {
    (Vec3::new(size * 0.5 - 2.5, TOP + half_h + 0.1, size * 0.5 + 10.0), 0.0)
}

/// The grid marks, a few mm above the slab: thin lines every metre, bold ones every 4 m and at
/// the edges (vertex colours on a lit, matte material, so they shade and take shadows with the
/// slab).
pub fn grid_mesh(size: f32) -> Mesh {
    let (mut pos, mut col, mut idx): (Vec<[f32; 3]>, Vec<[f32; 4]>, Vec<u32>) = (Vec::new(), Vec::new(), Vec::new());
    let n = size.round() as i32;
    for i in 0..=n {
        let bold = i % 4 == 0 || i == n;
        // bold lines sit 2 mm higher, so crossings never z-fight
        let (w, c, y) = if bold { (0.05, [0.10, 0.10, 0.10, 1.0], TOP + 0.007) } else { (0.02, [0.22, 0.22, 0.21, 1.0], TOP + 0.005) };
        let t = (i as f32).clamp(w * 0.5, size - w * 0.5);
        // one line along z at x = t, one along x at z = t
        for (a, b) in [((t - w * 0.5, 0.0), (t + w * 0.5, size)), ((0.0, t - w * 0.5), (size, t + w * 0.5))] {
            let k = pos.len() as u32;
            pos.extend([[a.0, y, a.1], [b.0, y, a.1], [b.0, y, b.1], [a.0, y, b.1]]);
            col.extend([c; 4]);
            idx.extend([k, k + 2, k + 1, k, k + 3, k + 2]);
        }
    }
    let nrm = vec![[0.0, 1.0, 0.0]; pos.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
        .with_inserted_indices(Indices::U32(idx))
}

/// A map built from data on the slab: `<map dir>/blocks.json` =
/// `{"spawn": [x, y, z, yaw_deg], "boxes": [{"min": [x, y, z], "max": [x, y, z], "mat": id}],
/// "ramps": [{"min": [..], "max": [..], "rise": "+x" | "-x" | "+z" | "-z", "mat": id}]}` in metres.
/// A box of mat 0 carves (air). A ramp fills the wedge under a plane rising along `rise` from
/// min.y to max.y; terrain materials get a density gradient so the surface meshes smooth.
pub fn apply_blocks(w: &mut World, dir: &str) {
    let Some(v) = blocks(dir) else { return };
    let cells = |b: &serde_json::Value| -> Option<(IVec3, IVec3, u8)> {
        let p = |k: &str| -> Option<Vec3> {
            let a = b.get(k)?.as_array()?;
            Some(Vec3::new(a.first()?.as_f64()? as f32, a.get(1)?.as_f64()? as f32, a.get(2)?.as_f64()? as f32))
        };
        let (lo, hi) = (p("min")?, p("max")?);
        Some(((lo / VOXEL).round().as_ivec3(), (hi / VOXEL).round().as_ivec3(), b.get("mat")?.as_u64()? as u8))
    };
    for b in v.get("boxes").and_then(|x| x.as_array()).into_iter().flatten() {
        let Some((lo, hi, mat)) = cells(b) else { continue };
        let den = if mat == 0 { 0 } else { 255 };
        for z in lo.z..hi.z {
            for y in lo.y..hi.y {
                for x in lo.x..hi.x {
                    w.set(IVec3::new(x, y, z), Vox { mat, den });
                }
            }
        }
    }
    for b in v.get("ramps").and_then(|x| x.as_array()).into_iter().flatten() {
        let Some((lo, hi, mat)) = cells(b) else { continue };
        let rise = b.get("rise").and_then(|r| r.as_str()).unwrap_or("+x");
        let smooth = matches!(crate::voxel::family(mat), crate::voxel::Family::Terrain);
        for z in lo.z..hi.z {
            for x in lo.x..hi.x {
                // 0 at the low edge, 1 at the high edge (voxel centres)
                let f = |a: i32, l: i32, h: i32| (a as f32 + 0.5 - l as f32) / (h - l).max(1) as f32;
                let t = match rise {
                    "-x" => 1.0 - f(x, lo.x, hi.x),
                    "+z" => f(z, lo.z, hi.z),
                    "-z" => 1.0 - f(z, lo.z, hi.z),
                    _ => f(x, lo.x, hi.x),
                };
                let top = lo.y as f32 + t * (hi.y - lo.y) as f32;
                for y in lo.y..hi.y + 1 {
                    let d = top - (y as f32 + 0.5);
                    let den = if smooth { (128.0 + d * 127.0).clamp(0.0, 255.0) as u8 } else if d >= 0.0 { 255 } else { 0 };
                    if den > 0 {
                        w.set(IVec3::new(x, y, z), Vox { mat, den });
                    }
                }
            }
        }
    }
}
/// The spawn of a data-built map (`blocks.json` `spawn`): feet position and yaw (radians).
pub fn blocks_spawn(dir: &str) -> Option<(Vec3, f32)> {
    let a = blocks(dir)?.get("spawn")?.as_array()?.iter().filter_map(|x| x.as_f64()).map(|x| x as f32).collect::<Vec<_>>();
    (a.len() >= 3).then(|| (Vec3::new(a[0], a[1], a[2]), a.get(3).copied().unwrap_or(0.0).to_radians()))
}
fn blocks(dir: &str) -> Option<serde_json::Value> {
    serde_json::from_slice(&std::fs::read(format!("{dir}/blocks.json")).ok()?).ok()
}
