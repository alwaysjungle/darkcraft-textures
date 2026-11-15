//! Re-shades architecture after voxel edits. A piece's sky term is baked when it spawns
//! (`spawn_now` -> `mesher::sky::shade_arch`), so pieces near an edit kept the old light (a
//! ruined roof left its vaults dark). Streaming hands over the edited chunks
//! (`Streamer::sky_arch`); pieces whose bounds come within the sky reach of one (rays 12 m,
//! sky columns 16 m up) are queued and respawned, one per frame (about 2 ms each).
use super::{spawn_now, Piece, PieceBounds};
use crate::voxel::{CS, VOXEL};
use bevy::prelude::*;

/// Pieces waiting to be re-shaded.
#[derive(Resource, Default)]
pub struct SkyRefresh(Vec<Entity>);

/// Exclusive system: queue the pieces near this frame's edits, then respawn one.
pub fn refresh(world: &mut World) {
    let keys = match world.get_resource_mut::<crate::streaming::Streamer>() {
        Some(mut st) => std::mem::take(&mut st.sky_arch),
        None => return,
    };
    if !keys.is_empty() {
        let cm = CS as f32 * VOXEL;
        let boxes: Vec<(Vec3, Vec3)> = keys
            .iter()
            .map(|k| {
                let lo = k.as_vec3() * cm;
                (lo - Vec3::new(12.0, 16.0, 12.0), lo + Vec3::splat(cm + 12.0))
            })
            .collect();
        let mut q = world.query::<(Entity, &PieceBounds)>();
        let hits: Vec<Entity> = q.iter(world).filter(|(_, b)| boxes.iter().any(|(lo, hi)| b.0.cmple(*hi).all() && b.1.cmpge(*lo).all())).map(|(e, _)| e).collect();
        let mut rq = world.get_resource_or_insert_with(SkyRefresh::default);
        for e in hits {
            if !rq.0.contains(&e) {
                rq.0.push(e);
            }
        }
    }
    let Some(e) = world.get_resource_mut::<SkyRefresh>().and_then(|mut rq| rq.0.pop()) else { return };
    let Some(p) = world.get::<Piece>(e).cloned() else { return };
    world.entity_mut(e).despawn();
    spawn_now(world, p);
}
