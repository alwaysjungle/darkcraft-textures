//! Terrain sculpt brushes (after EverAfter's editor): Raise and Dig spray density into a soft
//! ball around the aim point, Flatten pulls the ground toward the plane the stroke started
//! on, Smooth relaxes it, Paint recolours it and Swap replaces one material with another.
//! Radius and strength are live; building voxels are never touched.

use crate::stamp::Edit;
use crate::voxel::{family, hash01, Family, Vox, World, AIR, VOXEL};
use bevy::math::{IVec3, Vec3};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BrushOp {
    Raise,
    Dig,
    Flatten,
    Smooth,
    Paint,
    Swap,
}

/// (catalogue name, hotbar label, op)
pub const BRUSHES: [(&str, &str, BrushOp); 6] = [
    ("Raise", "Raise", BrushOp::Raise),
    ("Dig", "Dig", BrushOp::Dig),
    ("Flatten", "Flat", BrushOp::Flatten),
    ("Smooth", "Smooth", BrushOp::Smooth),
    ("Paint Ground", "Paint", BrushOp::Paint),
    ("Swap Ground", "Swap", BrushOp::Swap),
];

impl BrushOp {
    pub fn from_name(n: &str) -> Option<BrushOp> {
        BRUSHES.iter().find(|b| b.0 == n).map(|b| b.2)
    }

    /// RMB does the opposite where there is one (raise <-> dig).
    pub fn opposite(self) -> BrushOp {
        match self {
            BrushOp::Raise => BrushOp::Dig,
            BrushOp::Dig => BrushOp::Raise,
            o => o,
        }
    }

    /// Seconds between applications while the button is held (smoothing reads 27 voxels
    /// per voxel, so it ticks slower).
    pub fn interval(self) -> f32 {
        if self == BrushOp::Smooth { 0.12 } else { 0.07 }
    }
}

/// Soft ball falloff: 1 at the centre, 0 at the rim, flat at both ends.
fn falloff(x: f32) -> f32 {
    if x >= 1.0 { 0.0 } else { (1.0 - x * x).powi(2) }
}

/// Material of a solid terrain voxel next to `p`, for ground that smoothing grows into air.
fn nearest_terrain_mat(w: &World, p: IVec3) -> Option<u8> {
    [IVec3::NEG_Y, IVec3::X, IVec3::NEG_X, IVec3::Z, IVec3::NEG_Z, IVec3::Y]
        .iter()
        .map(|d| w.get(p + *d))
        .find(|q| family(q.mat) == Family::Terrain && q.solid())
        .map(|q| q.mat)
}

/// One brush application at `at` (metres, on the surface) with radius `r` (m) and
/// `strength` (0..1). `plane_y` is the Flatten target (where the stroke started), `from`
/// the Swap source material. Returns the undo record.
#[allow(clippy::too_many_arguments)]
pub fn apply(w: &mut World, op: BrushOp, at: Vec3, r: f32, strength: f32, mat: u8, plane_y: f32, from: u8) -> Edit {
    let c = (at / VOXEL).floor().as_ivec3();
    let rv = (r / VOXEL).ceil() as i32 + 1;
    let reach_y = if op == BrushOp::Flatten { rv * 2 } else { rv };
    let keep_or = |old: Vox, m: u8| if family(old.mat) == Family::Terrain && old.den > 0 { old.mat } else { m };
    let mut writes: Vec<(IVec3, Vox)> = Vec::new();
    for dz in -rv..=rv {
        for dy in -reach_y..=reach_y {
            for dx in -rv..=rv {
                let p = c + IVec3::new(dx, dy, dz);
                let pc = (p.as_vec3() + 0.5) * VOXEL;
                let old = w.get(p);
                if family(old.mat) == Family::Building && old.solid() {
                    continue;
                }
                let new = match op {
                    BrushOp::Raise | BrushOp::Dig => {
                        let k = falloff(pc.distance(at) / r) * strength * 150.0;
                        if k <= 0.0 {
                            continue;
                        }
                        let den = if op == BrushOp::Raise { old.den as f32 + k } else { old.den as f32 - k };
                        let den = den.round().clamp(0.0, 255.0) as u8;
                        if den < 4 { AIR } else { Vox { mat: keep_or(old, mat), den } }
                    }
                    BrushOp::Flatten => {
                        let flat = ((pc.x - at.x).powi(2) + (pc.z - at.z).powi(2)).sqrt() / r;
                        let wgt = falloff(flat) * strength;
                        if wgt <= 0.0 || (pc.y - plane_y).abs() > r * 2.0 {
                            continue;
                        }
                        let want = ((plane_y - pc.y) / VOXEL + 0.5).clamp(0.0, 1.0) * 255.0;
                        let den = (old.den as f32 + (want - old.den as f32) * wgt).round().clamp(0.0, 255.0) as u8;
                        if den < 4 { AIR } else { Vox { mat: keep_or(old, mat), den } }
                    }
                    BrushOp::Smooth => {
                        let wgt = falloff(pc.distance(at) / r) * strength;
                        if wgt <= 0.0 {
                            continue;
                        }
                        // 3x3x3 average; building voxels count as solid so ground hugs walls
                        let mut sum = 0.0;
                        for oz in -1..=1 {
                            for oy in -1..=1 {
                                for ox in -1..=1 {
                                    let q = w.get(p + IVec3::new(ox, oy, oz));
                                    sum += match family(q.mat) {
                                        Family::Building if q.solid() => 255.0,
                                        Family::Terrain => q.den as f32,
                                        _ => 0.0,
                                    };
                                }
                            }
                        }
                        let den = (old.den as f32 + (sum / 27.0 - old.den as f32) * wgt).round().clamp(0.0, 255.0) as u8;
                        if den < 4 {
                            AIR
                        } else {
                            let m = if family(old.mat) == Family::Terrain && old.den > 0 { old.mat } else { nearest_terrain_mat(w, p).unwrap_or(mat) };
                            Vox { mat: m, den }
                        }
                    }
                    BrushOp::Paint | BrushOp::Swap => {
                        let x = pc.distance(at) / r;
                        if x >= 1.0 || family(old.mat) != Family::Terrain || old.den == 0 || old.mat == mat {
                            continue;
                        }
                        if op == BrushOp::Swap && old.mat != from {
                            continue;
                        }
                        // ragged rim: the outer quarter only takes paint where a hash allows
                        if x > 0.75 && hash01(p, 911) > (1.0 - x) * 4.0 * strength.max(0.25) {
                            continue;
                        }
                        Vox { mat, den: old.den }
                    }
                };
                if new != old {
                    writes.push((p, new));
                }
            }
        }
    }
    // write after reading, so Smooth samples the original field
    let mut undo = Edit::new();
    for (p, v) in writes {
        undo.push((p, w.set(p, v)));
    }
    undo
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat() -> World {
        let mut w = World::default();
        for z in -20..20 {
            for x in -20..20 {
                for y in 0..=10 {
                    w.set(IVec3::new(x, y, z), Vox { mat: 1, den: 255 });
                }
            }
        }
        w
    }

    fn top(w: &World, x: i32, z: i32) -> i32 {
        (0..40).rev().find(|&y| w.get(IVec3::new(x, y, z)).solid()).unwrap_or(-1)
    }

    /// Raise grows a mound under the brush that falls off toward the rim; Dig undoes it.
    #[test]
    fn raise_builds_a_mound_and_dig_removes_it() {
        let mut w = flat();
        let at = Vec3::new(0.25, 5.5, 0.25);
        for _ in 0..4 {
            apply(&mut w, BrushOp::Raise, at, 2.0, 1.0, 2, 0.0, 0);
        }
        let (centre, rim, out) = (top(&w, 0, 0), top(&w, 3, 0), top(&w, 6, 0));
        assert!(centre > 10 && centre > rim && rim >= out && out == 10, "{centre} {rim} {out}");
        assert_eq!(w.get(IVec3::new(0, 11, 0)).mat, 2, "new ground takes the brush material");
        for _ in 0..8 {
            apply(&mut w, BrushOp::Dig, at, 2.0, 1.0, 2, 0.0, 0);
        }
        assert!(top(&w, 0, 0) < 10, "dig cuts below the original ground");
    }

    /// Flatten pulls a bump down to the stroke's plane; building voxels are left alone.
    #[test]
    fn flatten_levels_terrain_but_not_buildings() {
        let mut w = flat();
        for y in 11..=14 {
            w.set(IVec3::new(0, y, 0), Vox { mat: 1, den: 255 });
            w.set(IVec3::new(2, y, 0), Vox { mat: 11, den: 255 });
        }
        for _ in 0..6 {
            apply(&mut w, BrushOp::Flatten, Vec3::new(0.25, 5.5, 0.25), 2.5, 1.0, 1, 5.5, 0);
        }
        assert_eq!(top(&w, 0, 0), 10);
        assert_eq!(top(&w, 2, 0), 14, "the stone column survives");
    }
}
