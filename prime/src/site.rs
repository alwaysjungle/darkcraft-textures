//! Site clearing: mass earthworks, as on a real building site. A box drawn on bare ground
//! (with the hand, from any view, the bird's-eye one too) and Del gives a preview pad at the
//! footprint's middle ground height; [ ] raise and lower it, B switches the edges between
//! graded embankments (45 deg cut and fill slopes into the land round it) and sheer cuts,
//! Del / Enter levels it as one undo step: every bit of ground above the pad in the footprint
//! is dug away (however high the hill), hollows below it are filled with earth, and the pad
//! is topped with gravel. Building blocks are never touched (a box holding any keeps the old
//! exact delete); loose pieces standing in the footprint (rocks, props, markers) go with the
//! ground they stood on, in the same undo step.

use crate::stamp::Edit;
use crate::voxel::{family, Family, Vox, World, AIR, VOXEL};
use bevy::math::IVec3;
use bevy::prelude::Resource;

const EARTH: u8 = 2;
const GRAVEL: u8 = 4;
/// the widest a graded embankment runs out from the footprint (voxels)
const MARGIN: i32 = 28;

#[derive(Clone, Debug)]
pub struct Site {
    pub lo: IVec3,
    pub hi: IVec3,
    /// the pad's top: cells below it solid, from it up clear (voxel y)
    pub level: i32,
    pub graded: bool,
    /// (cut, fill) estimates in voxels, refreshed when the settings change
    pub stats: Option<(usize, usize)>,
}

#[derive(Resource, Default)]
pub struct SiteTool {
    pub site: Option<Site>,
}

/// The highest solid terrain voxel in a column (none: None); building voxels are skipped.
fn top_terrain(w: &World, x: i32, z: i32, top: i32) -> Option<i32> {
    (0..=top).rev().find(|&y| {
        let v = w.get(IVec3::new(x, y, z));
        v.den >= crate::voxel::ISO && family(v.mat) == Family::Terrain
    })
}

/// A site for the box, if it holds only ground (no building blocks; `force`, Shift+Del:
/// building blocks are allowed and left standing): the pad at the footprint's median ground
/// height.
pub fn start(w: &World, lo: IVec3, hi: IVec3, top: i32, force: bool) -> Option<Site> {
    let mut terrain = 0usize;
    for z in lo.z..=hi.z {
        for y in lo.y..=hi.y {
            for x in lo.x..=hi.x {
                let v = w.get(IVec3::new(x, y, z));
                if v.den > 0 {
                    if family(v.mat) == Family::Building {
                        if !force {
                            return None;
                        }
                        continue;
                    }
                    terrain += 1;
                }
            }
        }
    }
    // a box drawn flat on the ground may hold nothing but air: the ground below still counts
    let mut hs: Vec<i32> = Vec::new();
    let step = (((hi.x - lo.x).max(hi.z - lo.z)) / 48).max(1);
    for z in (lo.z..=hi.z).step_by(step as usize) {
        for x in (lo.x..=hi.x).step_by(step as usize) {
            if let Some(y) = top_terrain(w, x, z, top) {
                hs.push(y + 1);
            }
        }
    }
    if hs.is_empty() || (terrain == 0 && hs.len() < 4) {
        return None;
    }
    hs.sort_unstable();
    let level = hs[hs.len() / 2];
    let mut s = Site { lo, hi, level, graded: true, stats: None };
    s.stats = Some(estimate(w, &s, top));
    Some(s)
}

/// How far (voxels) a column lies outside the footprint (0 inside).
fn outside(s: &Site, x: i32, z: i32) -> f32 {
    let dx = (s.lo.x - x).max(x - s.hi.x).max(0) as f32;
    let dz = (s.lo.z - z).max(z - s.hi.z).max(0) as f32;
    (dx * dx + dz * dz).sqrt()
}

/// The ground height a column is graded to (None: left as it is).
fn target(s: &Site, x: i32, z: i32, ground: i32) -> Option<i32> {
    let d = outside(s, x, z);
    if d <= 0.0 {
        return Some(s.level);
    }
    if !s.graded || d > MARGIN as f32 {
        return None;
    }
    // 45 deg embankments: up from the pad edge in a cut, down in a fill, meeting the land
    let t = if ground > s.level { ground.min(s.level + d.round() as i32) } else { ground.max(s.level - d.round() as i32) };
    (t != ground).then_some(t)
}

/// (cut, fill) voxel counts, sampled.
pub fn estimate(w: &World, s: &Site, top: i32) -> (usize, usize) {
    let m = if s.graded { MARGIN } else { 0 };
    let step = (((s.hi.x - s.lo.x).max(s.hi.z - s.lo.z) + 2 * m) / 64).max(1);
    let (mut cut, mut fill) = (0usize, 0usize);
    for z in ((s.lo.z - m)..=(s.hi.z + m)).step_by(step as usize) {
        for x in ((s.lo.x - m)..=(s.hi.x + m)).step_by(step as usize) {
            let g = top_terrain(w, x, z, top).map_or(0, |y| y + 1);
            if let Some(t) = target(s, x, z, g) {
                if g > t {
                    cut += (g - t) as usize;
                } else {
                    fill += (t - g) as usize;
                }
            }
        }
    }
    let k = (step * step) as usize;
    (cut * k, fill * k)
}

/// Levels the site: cuts the ground above each column's grade (to the top of the world),
/// fills below it with earth, tops the pad with gravel. Returns the undo record and the cells
/// worth waking water round (one per changed column).
pub fn apply(w: &mut World, s: &Site, top: i32) -> (Edit, Vec<IVec3>) {
    let m = if s.graded { MARGIN } else { 0 };
    let (lo, hi) = (IVec3::new(s.lo.x - m, 0, s.lo.z - m), IVec3::new(s.hi.x + m, top, s.hi.z + m));
    w.ensure(lo, hi);
    let mut ed = Edit::new();
    let mut wake = Vec::new();
    for z in lo.z..=hi.z {
        for x in lo.x..=hi.x {
            let g = top_terrain(w, x, z, top).map_or(0, |y| y + 1);
            let Some(t) = target(s, x, z, g) else { continue };
            let inside = outside(s, x, z) <= 0.0;
            let mut changed = false;
            // cut: every bit of ground from the grade up
            for y in t..=top.max(g) {
                let p = IVec3::new(x, y, z);
                let v = w.get(p);
                if v.den > 0 && family(v.mat) == Family::Terrain {
                    ed.push((p, w.set(p, AIR)));
                    changed = true;
                }
            }
            // fill: earth from the ground up to the grade
            for y in g.max(0)..t {
                let p = IVec3::new(x, y, z);
                let v = w.get(p);
                if family(v.mat) != Family::Building && v.den < 255 {
                    ed.push((p, w.set(p, Vox { mat: EARTH, den: 255 })));
                    changed = true;
                }
            }
            // the surface: a clean gravel pad, packed earth on the embankments
            let p = IVec3::new(x, t - 1, z);
            let v = w.get(p);
            if t > 0 && family(v.mat) == Family::Terrain {
                let want = Vox { mat: if inside { GRAVEL } else { EARTH }, den: 255 };
                if v != want {
                    ed.push((p, w.set(p, want)));
                    changed = true;
                }
            }
            if changed {
                wake.push(IVec3::new(x, t, z));
            }
        }
    }
    (ed, wake)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn site(level: i32, graded: bool) -> Site {
        Site { lo: IVec3::new(0, 0, 0), hi: IVec3::new(9, 0, 9), level, graded, stats: None }
    }

    #[test]
    fn grades_run_at_45_degrees_into_the_land() {
        let s = site(20, true);
        assert_eq!(target(&s, 5, 5, 40), Some(20), "inside: the pad");
        assert_eq!(target(&s, 13, 5, 40), Some(24), "4 out in a cut: 4 up");
        assert_eq!(target(&s, 13, 5, 10), Some(16), "4 out in a fill: 4 down");
        assert_eq!(target(&s, 13, 5, 22), Some(22).filter(|_| false), "the slope already met the land");
        assert_eq!(target(&s, 50, 5, 40), None, "beyond the margin");
        assert_eq!(target(&site(20, false), 13, 5, 40), None, "sheer: nothing outside");
    }

    /// A box of plain ground starts a site; one building block in it keeps the exact delete.
    #[test]
    fn building_blocks_keep_the_exact_delete() {
        let mut w = World::default();
        for x in 0..10 {
            for z in 0..10 {
                for y in 0..6 {
                    w.set(IVec3::new(x, y, z), Vox { mat: EARTH, den: 255 });
                }
            }
        }
        let (lo, hi) = (IVec3::new(0, 0, 0), IVec3::new(9, 8, 9));
        assert_eq!(start(&w, lo, hi, 20, false).map(|s| s.level), Some(6));
        w.set(IVec3::new(4, 6, 4), Vox { mat: 11, den: 255 });
        assert!(start(&w, lo, hi, 20, false).is_none());
        assert_eq!(start(&w, lo, hi, 20, true).map(|s| s.level), Some(6), "Shift+Del: a site anyway");
    }
}
