//! Rapier settling for Break / Collapse fragments: pieces fall onto a static trimesh of the
//! surrounding field, come to rest, and are re-stamped into the voxel field at their resting pose
//! (through the undo Writer, so it's all one exact patch). Deterministic: fixed 60 Hz steps, single thread.
use crate::{pos, vox, Fragment, Writer};
use bevy_math::{IVec3, Quat, Vec3};
use ea_voxel::{World, BAND, CH, VOX};
use rapier3d::prelude::*;

/// Resting pose of one fragment: new centroid + rotation about the old centroid.
#[derive(Clone, Debug)]
pub struct Settled { pub centroid: Vec3, pub rot: Quat, pub steps: u32, pub asleep: bool }

fn v(p: Vec3) -> Vector { Vector::new(p.x, p.y, p.z) }

pub fn settle(w: &World, frags: &[Fragment], seed: u32) -> Vec<Settled> {
    if frags.is_empty() { return vec![]; }
    let mut bodies = RigidBodySet::new(); let mut cols = ColliderSet::new();
    // static ground: mesh chunks around (and below) the fragments
    let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
    for f in frags { lo = lo.min(f.centroid); hi = hi.max(f.centroid); }
    let (cl, ch) = (vox(lo - Vec3::new(6.0, 14.0, 6.0)).div_euclid(IVec3::splat(CH)), vox(hi + Vec3::splat(6.0)).div_euclid(IVec3::splat(CH)));
    let (mut vs, mut ix): (Vec<Vector>, Vec<[u32; 3]>) = (vec![], vec![]);
    for z in cl.z..=ch.z { for y in cl.y..=ch.y { for x in cl.x..=ch.x {
        let c = IVec3::new(x, y, z); if !w.chunks.contains_key(&c) { continue; }
        let m = ea_voxel::mesh_chunk(w, c, 1); let b = vs.len() as u32;
        vs.extend(m.pos.iter().map(|p| Vector::new(p[0], p[1], p[2])));
        ix.extend(m.idx.chunks(3).map(|t| [t[0] + b, t[1] + b, t[2] + b]));
    } } }
    if !ix.is_empty() { if let Ok(cb) = ColliderBuilder::trimesh(vs, ix) { cols.insert(cb.friction(0.9).build()); } }
    let mut hs = vec![];
    for (i, f) in frags.iter().enumerate() {
        // voxel cell corners (centres alone are coplanar for 1-2 voxel thick walls -> zero-volume hull)
        let mut pts: Vec<Vector> = vec![];
        for x in f.voxels.iter().filter(|x| x.1 < 0.0) { for k in 0..8 { let o = Vec3::new((k & 1) as f32, ((k >> 1) & 1) as f32, ((k >> 2) & 1) as f32) - Vec3::splat(0.5); pts.push(v(pos(x.0) + o * VOX - f.centroid)); } }
        let shape = ColliderBuilder::convex_hull(&pts).unwrap_or_else(|| ColliderBuilder::ball((f.volume_m3 * 0.24).cbrt().max(0.2)));
        // tiny deterministic nudge so symmetric pieces tip instead of balancing
        let h = (seed.wrapping_mul(2654435761).wrapping_add(i as u32 * 97) % 1000) as f32 / 1000.0 - 0.5;
        let rb = RigidBodyBuilder::dynamic().translation(v(f.centroid)).angvel(Vector::new(h * 0.8, 0.0, -h * 0.6)).linear_damping(0.05).angular_damping(0.4).ccd_enabled(true).build();
        let hdl = bodies.insert(rb);
        { let a = bodies.get_mut(hdl).unwrap().activation_mut(); a.normalized_linear_threshold = 0.5; a.angular_threshold = 0.5; a.time_until_sleep = 0.25; }
        cols.insert_with_parent(shape.density(2400.0).friction(0.9).restitution(0.05).build(), hdl, &mut bodies);
        hs.push(hdl);
    }
    let mut params = IntegrationParameters::default(); params.num_solver_iterations = 2; params.num_internal_stabilization_iterations = 1;
    let mut pipe = PhysicsPipeline::new(); let mut isl = IslandManager::new(); let mut bp = BroadPhaseBvh::new();
    let mut np = NarrowPhase::new(); let mut ij = ImpulseJointSet::new(); let mut mj = MultibodyJointSet::new(); let mut ccd = CCDSolver::new(); let mut sb = SoftBodySet::new();
    let g = Vector::new(0.0, -9.81, 0.0);
    let mut steps = 0;
    while steps < 360 {
        pipe.step(g, &params, &mut isl, &mut bp, &mut np, &mut bodies, &mut cols, &mut ij, &mut mj, &mut sb, &mut ccd, &(), &());
        steps += 1;
        if steps > 30 && hs.iter().all(|h| bodies[*h].is_sleeping() || bodies[*h].linvel().length() < 0.06 && bodies[*h].angvel().length() < 0.08) { break; }
    }
    hs.iter().map(|h| { let b = &bodies[*h]; let t = b.translation(); let r = b.rotation();
        Settled { centroid: Vec3::new(t.x, t.y, t.z), rot: Quat::from_xyzw(r.x, r.y, r.z, r.w), steps, asleep: b.is_sleeping() } }).collect()
}

/// Write the fragment back into the field at its settled pose (smooth-min, keeps build flag so it reads as masonry).
pub(crate) fn stamp(wr: &mut Writer, f: &Fragment, s: &Settled) {
    use std::collections::HashMap;
    let src: HashMap<IVec3, (f32, u8)> = f.voxels.iter().map(|x| (x.0, (x.1, x.2))).collect();
    let mat = f.voxels.iter().find(|x| x.1 < 0.0).map(|x| x.2).unwrap_or(0);
    let sample = |p: Vec3| -> f32 { // trilinear in fragment's original frame, outside = BAND
        let g = p / VOX; let i = g.floor().as_ivec3(); let t = g - g.floor(); let mut acc = 0.0;
        for k in 0..8 { let o = IVec3::new(k & 1, (k >> 1) & 1, (k >> 2) & 1);
            let wgt = (if o.x == 1 { t.x } else { 1.0 - t.x }) * (if o.y == 1 { t.y } else { 1.0 - t.y }) * (if o.z == 1 { t.z } else { 1.0 - t.z });
            acc += wgt * src.get(&(i + o)).map(|x| x.0).unwrap_or(BAND); }
        acc };
    let inv = s.rot.inverse();
    let rad = f.voxels.iter().map(|x| (pos(x.0) - f.centroid).length()).fold(0.0, f32::max) + VOX * 2.0;
    let (a, b) = (vox(s.centroid - Vec3::splat(rad)), vox(s.centroid + Vec3::splat(rad)));
    for z in a.z..=b.z { for y in a.y..=b.y { for x in a.x..=b.x {
        let iv = IVec3::new(x, y, z); let p = pos(iv);
        let po = inv * (p - s.centroid) + f.centroid;
        let d = sample(po); if d >= BAND * 0.99 { continue; }
        let (old, m, bl) = wr.get(iv);
        let nd = ea_voxel::smin(old, d, VOX * 0.3);
        if nd < old - 1e-3 { let take = d < old; wr.set(iv, nd, if take { mat } else { m }, if take { true } else { bl }); }
    } } }
}
