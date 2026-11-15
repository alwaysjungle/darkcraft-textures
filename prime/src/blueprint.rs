//! Blueprints: a box of voxels you can copy, cut, paste (rotated / mirrored), save to disk
//! and load back. Kits generate blueprints procedurally. `carve` blueprints also write
//! their air (so a crypt chamber hollows out the rock it is pasted into).

use crate::stamp::Edit;
use crate::voxel::{family, Family, Vox, World, AIR, ISO, VOXEL};
use bevy::math::IVec3;

/// "Leave the world as it is" marker: lets carve blueprints cut exact shapes.
pub const KEEP: Vox = Vox { mat: 255, den: 0 };

#[derive(Clone)]
pub struct Blueprint {
    pub name: String,
    pub dims: IVec3,
    pub v: Vec<Vox>,
    pub carve: bool,
}

impl Blueprint {
    pub fn new(name: &str, dims: IVec3, carve: bool) -> Self {
        Self { name: name.into(), dims, v: vec![AIR; (dims.x * dims.y * dims.z) as usize], carve }
    }

    #[inline]
    fn idx(&self, p: IVec3) -> usize {
        (p.x + self.dims.x * (p.y + self.dims.y * p.z)) as usize
    }

    pub fn get(&self, p: IVec3) -> Vox {
        if p.x < 0 || p.y < 0 || p.z < 0 || p.x >= self.dims.x || p.y >= self.dims.y || p.z >= self.dims.z {
            return AIR;
        }
        self.v[self.idx(p)]
    }

    pub fn set(&mut self, p: IVec3, v: Vox) {
        if p.x < 0 || p.y < 0 || p.z < 0 || p.x >= self.dims.x || p.y >= self.dims.y || p.z >= self.dims.z {
            return;
        }
        let i = self.idx(p);
        self.v[i] = v;
    }

    pub fn fill(&mut self, lo: IVec3, hi: IVec3, mat: u8) {
        for z in lo.z..=hi.z {
            for y in lo.y..=hi.y {
                for x in lo.x..=hi.x {
                    self.set(IVec3::new(x, y, z), Vox { mat, den: 255 });
                }
            }
        }
    }

    pub fn clear(&mut self, lo: IVec3, hi: IVec3) {
        for z in lo.z..=hi.z {
            for y in lo.y..=hi.y {
                for x in lo.x..=hi.x {
                    self.set(IVec3::new(x, y, z), AIR);
                }
            }
        }
    }

    /// Copies the world box [lo, hi] (inclusive).
    pub fn copy(w: &World, lo: IVec3, hi: IVec3) -> Self {
        let dims = hi - lo + IVec3::ONE;
        let mut b = Blueprint::new("selection", dims, false);
        for z in 0..dims.z {
            for y in 0..dims.y {
                for x in 0..dims.x {
                    let p = IVec3::new(x, y, z);
                    let v = w.get(lo + p);
                    b.set(p, if v.den > 0 { v } else { AIR });
                }
            }
        }
        b
    }

    /// Resized by `f` with nearest-neighbour sampling (blocks stay crisp): each cell of the new
    /// box takes the voxel under its centre in this one, so x2 then x0.5 gives this back.
    pub fn scaled(&self, f: f32) -> Blueprint {
        let nd = scaled_dims(self.dims, f);
        let mut b = Blueprint::new(&self.name, nd, self.carve);
        let k = self.dims.as_vec3() / nd.as_vec3();
        for z in 0..nd.z {
            for y in 0..nd.y {
                for x in 0..nd.x {
                    let l = IVec3::new(x, y, z);
                    let s = ((l.as_vec3() + 0.5) * k).floor().as_ivec3().min(self.dims - IVec3::ONE);
                    b.set(l, self.get(s));
                }
            }
        }
        b
    }

    pub fn rotated_dims(&self, rot: u8) -> IVec3 {
        if rot % 2 == 1 { IVec3::new(self.dims.z, self.dims.y, self.dims.x) } else { self.dims }
    }

    /// Placed-space -> blueprint-space for rotation (90 deg steps) and mirror.
    fn source(&self, l: IVec3, rot: u8, mirror: bool) -> IVec3 {
        let d = self.dims;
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
    }

    /// Voxels in placed space (for ghosts): (local position, voxel) of solid cells.
    pub fn placed_solids(&self, rot: u8, mirror: bool) -> Vec<IVec3> {
        let rd = self.rotated_dims(rot);
        let mut out = Vec::new();
        for z in 0..rd.z {
            for y in 0..rd.y {
                for x in 0..rd.x {
                    let l = IVec3::new(x, y, z);
                    if self.get(self.source(l, rot, mirror)).solid() {
                        out.push(l);
                    }
                }
            }
        }
        out
    }

    /// Writes the blueprint with its rotated box at `anchor`. Returns the undo record.
    /// `paste` that merges: each voxel keeps the denser of the two, so rock grows out of the
    /// ground and into the rock beside it instead of cutting into them.
    pub fn paste_union(&self, w: &mut World, anchor: IVec3, rot: u8, mirror: bool) -> Edit {
        let rd = self.rotated_dims(rot);
        w.ensure(anchor, anchor + rd);
        let mut undo = Edit::new();
        for z in 0..rd.z {
            for y in 0..rd.y {
                for x in 0..rd.x {
                    let l = IVec3::new(x, y, z);
                    let v = self.get(self.source(l, rot, mirror));
                    let p = anchor + l;
                    if v.mat == crate::rockkit::CARVE {
                        if w.get(p).den > 0 {
                            undo.push((p, w.set(p, AIR)));
                        }
                        continue;
                    }
                    if v.den == 0 || v.mat == KEEP.mat {
                        continue;
                    }
                    let old = w.get(p);
                    if v.den > old.den {
                        undo.push((p, w.set(p, v)));
                    }
                }
            }
        }
        undo
    }

    pub fn paste(&self, w: &mut World, anchor: IVec3, rot: u8, mirror: bool) -> Edit {
        let rd = self.rotated_dims(rot);
        let mut undo = Edit::new();
        for z in 0..rd.z {
            for y in 0..rd.y {
                for x in 0..rd.x {
                    let l = IVec3::new(x, y, z);
                    let v = self.get(self.source(l, rot, mirror));
                    if v.mat == KEEP.mat || (v.den == 0 && !self.carve) {
                        continue;
                    }
                    let p = anchor + l;
                    let old = w.get(p);
                    let new = if v.den == 0 { AIR } else { v };
                    if new != old {
                        undo.push((p, w.set(p, new)));
                    }
                }
            }
        }
        undo
    }

    /// Anchor that sits the rotated box on the ground around `center` (voxel x/z, aim y):
    /// the base goes at the 70th-percentile ground height under the footprint, so the kit is
    /// cut into the high side and stands on a foundation on the low side, and one boulder
    /// doesn't lift the whole building.
    pub fn grounded_anchor(&self, w: &World, center: IVec3, rot: u8) -> IVec3 {
        let rd = self.rotated_dims(rot);
        let (lo_x, lo_z) = (center.x - rd.x / 2, center.z - rd.z / 2);
        let mut hs: Vec<i32> = Vec::with_capacity((rd.x * rd.z).max(0) as usize);
        for dz in 0..rd.z {
            for dx in 0..rd.x {
                hs.push(dry_ground_y(w, lo_x + dx, lo_z + dz, center.y));
            }
        }
        hs.sort_unstable();
        IVec3::new(lo_x, hs.get(hs.len() * 7 / 10).copied().unwrap_or(center.y), lo_z)
    }

    /// Pastes on the ground with cut and fill: terrain inside the box above the base is cut
    /// away, a rubble foundation goes down to the ground under the kit's footing, and the
    /// open parts of the footprint are terraced up with the local soil.
    pub fn paste_grounded(&self, w: &mut World, center: IVec3, rot: u8, mirror: bool) -> Edit {
        let rd = self.rotated_dims(rot);
        let lo = IVec3::new(center.x - rd.x / 2, center.y - 40, center.z - rd.z / 2);
        w.ensure(lo, lo + IVec3::new(rd.x, 80 + rd.y, rd.z));
        let a = self.grounded_anchor(w, center, rot);
        // footing = the kit's bottom layer; open ground is terraced only where footing
        // encloses it (a graveyard's yard), never in the eave margin around a house
        let foot = |dx: i32, dz: i32| self.get(self.source(IVec3::new(dx, 0, dz), rot, mirror)).solid();
        let mut fx = vec![(i32::MAX, i32::MIN); rd.z.max(0) as usize];
        let mut fz = vec![(i32::MAX, i32::MIN); rd.x.max(0) as usize];
        for dz in 0..rd.z {
            for dx in 0..rd.x {
                if foot(dx, dz) {
                    let r = &mut fx[dz as usize];
                    (r.0, r.1) = (r.0.min(dx), r.1.max(dx));
                    let c = &mut fz[dx as usize];
                    (c.0, c.1) = (c.0.min(dz), c.1.max(dz));
                }
            }
        }
        let mut undo = Edit::new();
        for dz in 0..rd.z {
            for dx in 0..rd.x {
                let (x, z) = (a.x + dx, a.z + dz);
                let g = ground_y(w, x, z, a.y);
                for y in a.y..a.y + rd.y {
                    let p = IVec3::new(x, y, z);
                    if family(w.get(p).mat) == Family::Terrain {
                        put(w, &mut undo, p, AIR);
                    }
                }
                let footing = foot(dx, dz);
                let (r, c) = (fx[dz as usize], fz[dx as usize]);
                if !footing && !(r.0 < dx && dx < r.1 && c.0 < dz && dz < c.1) {
                    continue;
                }
                let soil = w.get(IVec3::new(x, g - 1, z));
                let fill = if footing || family(soil.mat) != Family::Terrain { Vox { mat: 10, den: 255 } } else { Vox { mat: soil.mat, den: 255 } };
                for y in (if footing { g - 1 } else { g })..a.y {
                    put(w, &mut undo, IVec3::new(x, y, z), fill);
                }
            }
        }
        undo.extend(self.paste(w, a, rot, mirror));
        undo
    }

    pub fn save(&self, path: &str) -> std::io::Result<()> {
        let mut out: Vec<u8> = b"WPB1".to_vec();
        for c in [self.dims.x, self.dims.y, self.dims.z] {
            out.extend(c.to_le_bytes());
        }
        out.push(self.carve as u8);
        let name = self.name.as_bytes();
        out.extend((name.len() as u16).to_le_bytes());
        out.extend(name);
        let mut i = 0;
        while i < self.v.len() {
            let v = self.v[i];
            let mut n = 1;
            while i + n < self.v.len() && n < u16::MAX as usize && self.v[i + n] == v {
                n += 1;
            }
            out.extend((n as u16).to_le_bytes());
            out.push(v.mat);
            out.push(v.den);
            i += n;
        }
        if let Some(dir) = std::path::Path::new(path).parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, out)
    }

    pub fn load(path: &str) -> std::io::Result<Self> {
        let b = std::fs::read(path)?;
        let bad = || std::io::Error::new(std::io::ErrorKind::InvalidData, "bad blueprint");
        if b.len() < 19 || &b[0..4] != b"WPB1" {
            return Err(bad());
        }
        let r = |o: usize| i32::from_le_bytes(b[o..o + 4].try_into().unwrap());
        let dims = IVec3::new(r(4), r(8), r(12));
        let carve = b[16] != 0;
        let nl = u16::from_le_bytes([b[17], b[18]]) as usize;
        let name = String::from_utf8_lossy(b.get(19..19 + nl).ok_or_else(bad)?).to_string();
        let mut bp = Blueprint::new(&name, dims, carve);
        let mut i = 0;
        for run in b[19 + nl..].chunks_exact(4) {
            let n = u16::from_le_bytes([run[0], run[1]]) as usize;
            let v = Vox { mat: run[2], den: run[3] };
            for j in i..(i + n).min(bp.v.len()) {
                bp.v[j] = v;
            }
            i += n;
        }
        Ok(bp)
    }
}

/// Saved blueprint files in `dir`, sorted.
pub fn library(dir: &str) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.path().to_string_lossy().to_string()).filter(|p| p.ends_with(".wbp")).collect())
        .unwrap_or_default();
    v.sort();
    v
}

fn put(w: &mut World, undo: &mut Edit, p: IVec3, v: Vox) {
    if w.get(p) != v {
        undo.push((p, w.set(p, v)));
    }
}

/// First air voxel above the ground in column (x, z), nearest `near_y`: climbs out of solid
/// or drops through air, so roofs and overhangs above the aim point don't catch it.
pub fn ground_y(w: &World, x: i32, z: i32, near_y: i32) -> i32 {
    let solid = |y: i32| w.get(IVec3::new(x, y, z)).solid();
    let mut y = near_y;
    if solid(y) {
        while y < near_y + 60 && solid(y) {
            y += 1;
        }
        return y;
    }
    while y > near_y - 60 {
        if solid(y - 1) {
            return y;
        }
        y -= 1;
    }
    near_y
}

/// Like `ground_y`, but open lake water counts as ground at its surface (plus a little
/// freeboard), so a kit over the lake stands on a plinth instead of sinking. Cave floors
/// below the lake level are not affected (the column's terrain above is high).
fn dry_ground_y(w: &World, x: i32, z: i32, near_y: i32) -> i32 {
    let gy = ground_y(w, x, z, near_y);
    let Some(g) = w.base.as_ref() else { return gy };
    let ll = g.lake_level;
    if (gy as f32) * VOXEL < ll && g.height((x as f32 + 0.5) * VOXEL, (z as f32 + 0.5) * VOXEL) < ll {
        return gy.max((ll / VOXEL).ceil() as i32 + 1);
    }
    gy
}

/// Height (m) of the visible ground in column (x, z) near `near_y`: the interpolated iso
/// crossing for terrain (surface nets sit between voxel centres), the top face for cubes.
pub fn surface_m(w: &World, x: i32, z: i32, near_y: i32) -> f32 {
    let g = ground_y(w, x, z, near_y);
    let below = w.get(IVec3::new(x, g - 1, z));
    if family(below.mat) != Family::Terrain {
        return g as f32 * VOXEL;
    }
    let (d0, d1) = (below.den as f32, w.get(IVec3::new(x, g, z)).den as f32);
    let t = ((d0 - ISO as f32) / (d0 - d1).max(1.0)).clamp(0.0, 1.0);
    (g as f32 - 0.5 + t) * VOXEL
}

/// The size of a box of `d` voxels scaled by `f` (at least one voxel each way).
pub fn scaled_dims(d: IVec3, f: f32) -> IVec3 {
    (d.as_vec3() * f).round().as_ivec3().max(IVec3::ONE)
}

#[cfg(test)]
mod scale_tests {
    use super::*;

    #[test]
    fn scaled_doubles_crisp_and_halves_back() {
        let mut b = Blueprint::new("t", IVec3::new(3, 2, 2), false);
        b.set(IVec3::new(0, 0, 0), Vox { mat: 7, den: 255 });
        b.set(IVec3::new(2, 1, 1), Vox { mat: 9, den: 255 });
        let up = b.scaled(2.0);
        assert_eq!(up.dims, IVec3::new(6, 4, 4));
        for z in 0..2 {
            for y in 0..2 {
                for x in 0..2 {
                    assert_eq!(up.get(IVec3::new(x, y, z)).mat, 7);
                    assert_eq!(up.get(IVec3::new(4 + x, 2 + y, 2 + z)).mat, 9);
                }
            }
        }
        assert_eq!(up.v.iter().filter(|v| v.den > 0).count(), 16);
        let back = up.scaled(0.5);
        assert_eq!(back.dims, b.dims);
        assert!(back.v == b.v);
        assert_eq!(scaled_dims(IVec3::new(5, 1, 3), 0.5), IVec3::new(3, 1, 2));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sloped hillside: solid up to y = 10 + x / 3.
    fn slope() -> World {
        let mut w = World::default();
        for z in -6..48 {
            for x in -6..48 {
                for y in 0..=10 + x / 3 {
                    w.set(IVec3::new(x, y, z), Vox { mat: 1, den: 255 });
                }
            }
        }
        w
    }

    fn snapshot(w: &World) -> Vec<Vox> {
        let mut out = Vec::new();
        for z in -6..48 {
            for y in 0..64 {
                for x in -6..48 {
                    out.push(w.get(IVec3::new(x, y, z)));
                }
            }
        }
        out
    }

    /// A house pasted with cut and fill on a slope, then its undo record applied in reverse
    /// (as the Y key does), leaves the world exactly as it was.
    #[test]
    fn grounded_paste_undoes_exactly() {
        let mut w = slope();
        let before = snapshot(&w);
        for (seed, rot) in [(7u32, 0u8), (8, 1), (9, 2), (10, 3)] {
            let bp = crate::kits::village_house(seed);
            let ed = bp.paste_grounded(&mut w, IVec3::new(20, 18, 20), rot, false);
            assert!(!ed.is_empty());
            for (p, v) in ed.into_iter().rev() {
                w.set(p, v);
            }
            assert!(snapshot(&w) == before, "seed {seed} rot {rot} did not undo cleanly");
        }
    }

    /// Under every footing column the foundation reaches the ground: no floating floors.
    #[test]
    fn grounded_paste_leaves_no_gap_under_the_floor() {
        let mut w = slope();
        let bp = crate::kits::village_house(3);
        let c = IVec3::new(20, 18, 20);
        let a = bp.grounded_anchor(&w, c, 0);
        bp.paste_grounded(&mut w, c, 0, false);
        let rd = bp.rotated_dims(0);
        for dz in 0..rd.z {
            for dx in 0..rd.x {
                if !bp.get(IVec3::new(dx, 0, dz)).solid() {
                    continue;
                }
                let (x, z) = (a.x + dx, a.z + dz);
                for y in (10 + x / 3)..a.y {
                    assert!(w.get(IVec3::new(x, y, z)).solid(), "gap under the floor at {x},{y},{z}");
                }
            }
        }
    }
}
