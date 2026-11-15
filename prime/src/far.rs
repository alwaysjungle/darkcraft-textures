//! Far detail (round 9): voxel buildings past the stream radius. Each edited chunk's building
//! voxels become a coarse mesh of `CELL`-voxel cells (2 m): a cell is solid when a quarter of it
//! is building blocks and takes their majority material; exposed faces merge greedily into big
//! one-material quads drawn with the voxel material (the same textures and colours). Meshes
//! build a few chunks a frame, are kept, and rebuild when their chunk is edited
//! (`World::far_dirty`) or a level loads. Past the stream radius (`FAR_R`) a chunk's own building
//! and roof meshes hide and its far mesh shows instead (its terrain mesh stays, so crags and
//! raised land keep full detail); a chunk not meshed at all shows its far mesh too. The two never
//! show together, so they can't z-fight - the same swap streaming's far terrain (`LodTile`)
//! does for the generator's ground. Each chunk meshes alone (no reads across its border), so an edit never
//! touches its neighbours' meshes. F7 or `WP_FAR=0` turns far detail off.

use crate::mesher::MeshData;
use crate::state::Vw;
use crate::streaming::Streamer;
use crate::voxel::{family, lidx, Family, World, CS, VOXEL};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use std::collections::{HashMap, HashSet, VecDeque};

/// Voxels per coarse cell along each axis (4 = 2 m).
pub const CELL: i32 = 4;
const N: i32 = CS / CELL;
/// Chunks meshed per frame.
const PER_FRAME: usize = 6;
/// Chunks (horizontally) past the stream radius where far meshes take over.
const FAR_R: i32 = 1;

#[derive(Resource)]
pub struct Far {
    pub on: bool,
    ents: HashMap<IVec3, Entity>,
    queue: VecDeque<IVec3>,
    queued: HashSet<IVec3>,
    known: HashSet<IVec3>,
    tris: HashMap<IVec3, usize>,
    /// far meshes drawn this frame
    pub shown: usize,
    /// frame time (ms), smoothed
    pub ms: f32,
}

impl Default for Far {
    fn default() -> Self {
        Far {
            on: std::env::var("WP_FAR").map_or(true, |v| v != "0"),
            ents: HashMap::new(),
            queue: VecDeque::new(),
            queued: HashSet::new(),
            known: HashSet::new(),
            tris: HashMap::new(),
            shown: 0,
            ms: 16.7,
        }
    }
}

impl Far {
    /// Chunks with a far mesh.
    pub fn meshes(&self) -> usize {
        self.tris.values().filter(|t| **t > 0).count()
    }
    pub fn triangles(&self) -> usize {
        self.tris.values().sum()
    }
}

#[derive(Component)]
pub struct FarChunk(pub IVec3);

/// The coarse cells of chunk `c` (N^3 materials, x fastest; 0 = empty).
pub fn cells(w: &World, c: IVec3) -> Vec<u8> {
    let mut g = vec![0u8; (N * N * N) as usize];
    let Some(ch) = w.chunks.get(&c) else { return g };
    let bld: [bool; 64] = std::array::from_fn(|i| family(i as u8) == Family::Building);
    let need = CELL * CELL * CELL / 4;
    for cz in 0..N {
        for cy in 0..N {
            for cx in 0..N {
                let mut counts = [0u16; 64];
                let mut total = 0;
                for z in 0..CELL {
                    for y in 0..CELL {
                        for x in 0..CELL {
                            let v = ch.v[lidx(cx * CELL + x, cy * CELL + y, cz * CELL + z)];
                            if v.solid() && (v.mat as usize) < 64 && bld[v.mat as usize] {
                                counts[v.mat as usize] += 1;
                                total += 1;
                            }
                        }
                    }
                }
                if total >= need {
                    let m = (0..64).max_by_key(|&i| counts[i]).unwrap_or(0) as u8;
                    g[(cx + N * (cy + N * cz)) as usize] = m;
                }
            }
        }
    }
    g
}

/// The far mesh of chunk `c` from its cells: exposed cell faces, merged greedily per slice into
/// one-material rectangles (world space; the voxel material's attributes).
pub fn mesh(c: IVec3, g: &[u8]) -> MeshData {
    let mut md = MeshData::default();
    let at = |p: [i32; 3]| -> u8 {
        if p.iter().any(|v| *v < 0 || *v >= N) {
            0
        } else {
            g[(p[0] + N * (p[1] + N * p[2])) as usize]
        }
    };
    let o = (c * CS).as_vec3() * VOXEL;
    let cm = CELL as f32 * VOXEL;
    let mut mask = vec![0u8; (N * N) as usize];
    for axis in 0..3usize {
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        for dir in [-1i32, 1] {
            for d in 0..N {
                for b in 0..N {
                    for a in 0..N {
                        let mut p = [0i32; 3];
                        p[axis] = d;
                        p[u] = a;
                        p[v] = b;
                        let m = at(p);
                        let mut q = p;
                        q[axis] += dir;
                        mask[(a + N * b) as usize] = if m != 0 && at(q) == 0 { m } else { 0 };
                    }
                }
                for b in 0..N {
                    let mut a = 0;
                    while a < N {
                        let m = mask[(a + N * b) as usize];
                        if m == 0 {
                            a += 1;
                            continue;
                        }
                        let mut w = 1;
                        while a + w < N && mask[(a + w + N * b) as usize] == m {
                            w += 1;
                        }
                        let mut h = 1;
                        'grow: while b + h < N {
                            for k in 0..w {
                                if mask[(a + k + N * (b + h)) as usize] != m {
                                    break 'grow;
                                }
                            }
                            h += 1;
                        }
                        for bb in b..b + h {
                            for aa in a..a + w {
                                mask[(aa + N * bb) as usize] = 0;
                            }
                        }
                        let plane = (d + (dir > 0) as i32) as f32 * cm;
                        let corner = |aa: i32, bb: i32| {
                            let mut p = [0.0f32; 3];
                            p[axis] = plane;
                            p[u] = aa as f32 * cm;
                            p[v] = bb as f32 * cm;
                            o + Vec3::from_array(p)
                        };
                        let mut nrm = [0.0f32; 3];
                        nrm[axis] = dir as f32;
                        let base = md.pos.len() as u32;
                        let layer = crate::textures::layer_of(m) as f32;
                        for q in [corner(a, b), corner(a + w, b), corner(a + w, b + h), corner(a, b + h)] {
                            md.pos.push(q.into());
                            md.nrm.push(nrm);
                            md.col.push([1.0, 0.5, 0.0, 1.0]);
                            md.uv0.push([layer, 0.0]);
                            md.uv1.push([0.0, 0.0]);
                        }
                        // counter-clockwise seen from the face's side (u x v points along +axis)
                        if dir > 0 {
                            md.idx.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
                        } else {
                            md.idx.extend([base, base + 2, base + 1, base, base + 3, base + 2]);
                        }
                        a += w;
                    }
                }
            }
        }
    }
    md
}

/// Keeps the far meshes: F7 toggles; edited chunks (re)mesh a few a frame; each shows only
/// where its chunk's own mesh isn't.
#[allow(clippy::too_many_arguments)]
pub fn update(
    mut far: ResMut<Far>,
    mut vw: ResMut<Vw>,
    st: Res<Streamer>,
    assets: Option<Res<crate::arch::ArchAssets>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    tool: Res<crate::state::Tool>,
    ps: Res<crate::panel::PanelState>,
    time: Res<Time>,
    ents: Res<crate::state::ChunkEnts>,
    cam: Query<&Transform, With<crate::state::CamRig>>,
    mut q: Query<(&FarChunk, &mut Visibility)>,
    mut full: Query<&mut Visibility, Without<FarChunk>>,
) {
    let far = &mut *far;
    far.ms += (time.delta_secs() * 1000.0 - far.ms) * 0.05;
    if keys.just_pressed(KeyCode::F7) && !ps.kb && !tool.sky_mode {
        far.on = !far.on;
        crate::ui::toast(if far.on { "Far detail on (F7): buildings past the stream radius drawn coarse" } else { "Far detail off (F7)" });
    }
    // edits (and a loaded level's chunks) to (re)mesh; chunks no longer edited lose theirs
    for c in vw.0.far_dirty.drain() {
        if far.queued.insert(c) {
            far.queue.push_back(c);
        }
    }
    if far.known.len() != vw.0.edited.len() || far.known.iter().any(|c| !vw.0.edited.contains(c)) {
        let gone: Vec<IVec3> = far.known.iter().filter(|c| !vw.0.edited.contains(*c)).copied().collect();
        for c in gone {
            far.known.remove(&c);
            far.tris.remove(&c);
            if let Some(e) = far.ents.remove(&c) {
                commands.entity(e).despawn();
            }
        }
        for &c in &vw.0.edited {
            if far.known.insert(c) && far.queued.insert(c) {
                far.queue.push_back(c);
            }
        }
    }
    let Some(assets) = assets else { return };
    for _ in 0..PER_FRAME {
        let Some(c) = far.queue.pop_front() else { break };
        far.queued.remove(&c);
        let md = mesh(c, &cells(&vw.0, c));
        let tris = md.idx.len() / 3;
        far.tris.insert(c, tris);
        if let Some(e) = far.ents.remove(&c) {
            commands.entity(e).despawn();
        }
        if tris > 0 {
            let e = commands.spawn((Mesh3d(meshes.add(crate::to_mesh(md))), MeshMaterial3d(assets.mat.clone()), Transform::default(), Visibility::Hidden, NotShadowCaster, FarChunk(c))).id();
            far.ents.insert(c, e);
        }
    }
    // past the radius the far mesh stands in for the chunk's building and roof meshes; a chunk
    // with no mesh of its own shows its far mesh wherever it is
    let cc = cam.single().map_or(IVec2::ZERO, |t| (t.translation.xz() / (CS as f32 * VOXEL)).floor().as_ivec2());
    let reach = st.radius + FAR_R;
    let mut set = |e: Entity, on: bool| {
        if let Ok(mut v) = full.get_mut(e) {
            let want = if on { Visibility::Inherited } else { Visibility::Hidden };
            if *v != want {
                *v = want;
            }
        }
    };
    let mut shown = 0;
    for (fc, mut vis) in &mut q {
        let k = fc.0;
        let d = IVec2::new(k.x, k.z) - cc;
        let beyond = d.length_squared() > reach * reach;
        let own = ents.0.get(&k).filter(|s| s[1].is_some() || s[3].is_some());
        let on = far.on && (beyond || own.is_none() || !st.meshed.contains(&k));
        if let Some(s) = own {
            for e in [s[1], s[3]].into_iter().flatten() {
                set(e, !on);
            }
        }
        let want = if on { Visibility::Inherited } else { Visibility::Hidden };
        if *vis != want {
            *vis = want;
        }
        shown += on as usize;
    }
    far.shown = shown;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voxel::Vox;

    #[test]
    fn far_cells_take_the_majority_and_faces_merge_greedily() {
        let mut w = World::default();
        // a 4 x 2 x 2 m block of castle stone (8 x 4 x 4 voxels) with a brick quarter, and a
        // single stray voxel (under a quarter of its cell: no far cell)
        for x in 0..8 {
            for y in 0..4 {
                for z in 0..4 {
                    w.set(IVec3::new(x, y, z), Vox { mat: if x < 2 && y < 2 { 15 } else { 11 }, den: 255 });
                }
            }
        }
        w.set(IVec3::new(20, 20, 20), Vox { mat: 11, den: 255 });
        let g = cells(&w, IVec3::ZERO);
        let solid: Vec<u8> = g.iter().copied().filter(|m| *m != 0).collect();
        assert_eq!(solid, vec![11, 11], "two 2 m cells, castle stone the majority in both");
        let md = mesh(IVec3::ZERO, &g);
        // a 4 x 2 x 2 m box: 6 sides, each one merged quad
        assert_eq!((md.idx.len() / 6, md.pos.len()), (6, 24));
        let (lo, hi) = md.pos.iter().fold((Vec3::MAX, Vec3::MIN), |(l, h), p| (l.min(Vec3::from(*p)), h.max(Vec3::from(*p))));
        assert_eq!((lo, hi), (Vec3::ZERO, Vec3::new(4.0, 2.0, 2.0)));
        // the top quad faces up, wound counter-clockwise from above
        let top = (0..md.pos.len()).find(|i| md.nrm[*i] == [0.0, 1.0, 0.0]).unwrap() as u32;
        let tri = md.idx.chunks(3).find(|t| t[0] == top).unwrap();
        let p = |i: u32| Vec3::from(md.pos[i as usize]);
        assert!((p(tri[1]) - p(tri[0])).cross(p(tri[2]) - p(tri[0])).y > 0.0);
    }
}

impl Far {
    /// No far tile left to mesh (capture readiness, shots.rs).
    pub fn idle(&self) -> bool {
        self.queue.is_empty()
    }
}
