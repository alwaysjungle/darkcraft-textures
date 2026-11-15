//! Ivy / grass cards on mossed areas. Pure data; the renderer builds crossed-quad grass tufts and
//! leafy ribbons along each ivy vine polyline. Deterministic per (moss map, seed).
use crate::{pos, to_surface, RuinStack};
use bevy_math::{IVec3, Vec3};
use ea_voxel::World;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardKind { Grass, Ivy }
/// Grass: a tuft at `pos`. Ivy: `pts` is the vine (on the surface, top to tip), `size` = leaf width.
#[derive(Clone, Debug)]
pub struct Card { pub kind: CardKind, pub pos: Vec3, pub normal: Vec3, pub size: f32, pub yaw: f32, pub pts: Vec<Vec3> }

fn rnd(iv: IVec3, s: u32) -> f32 { (((iv.x as u32).wrapping_mul(73856093) ^ (iv.y as u32).wrapping_mul(19349663) ^ (iv.z as u32).wrapping_mul(83492791) ^ s.wrapping_mul(2654435761)) % 10007) as f32 / 10007.0 }

/// Grow one vine: hangs (gravity) and crawls sideways (noise), hugging the surface; stops on a floor or in air.
fn vine(w: &World, start: Vec3, seed: u32, len: f32) -> Vec<Vec3> {
    let mut p = to_surface(w, start); let mut pts = vec![p]; let mut l = 0.0;
    let mut side = if seed & 1 == 0 { 1.0 } else { -1.0 }; let mut k = 0u32;
    while l < len {
        let n = w.normal(p); let tan = Vec3::Y.cross(n).normalize_or(Vec3::X);
        let wob = crate::fbm(p * 1.9 + Vec3::splat(seed as f32 * 0.01), seed);
        if crate::fbm(p * 0.7, seed ^ 9) > 0.35 { side = -side; }
        let step = (-Vec3::Y * (0.6 + 0.3 * wob) + tan * side * (0.55 + 0.4 * wob)).normalize() * 0.12;
        let q = to_surface(w, p + step + n * 0.02);
        if w.sample(q).abs() > 0.06 || (q - p).length() < 0.01 { break; }
        if w.normal(q).y > 0.7 { if k > 3 { break; } } // reached ground
        p = q; pts.push(p); l += 0.12; k += 1;
    }
    pts
}

pub fn cards(w: &World, st: &RuinStack, seed: u32) -> Vec<Card> {
    let mut keys: Vec<(&IVec3, &f32)> = st.moss().iter().collect();
    keys.sort_by_key(|(k, _)| (k.x, k.y, k.z));
    let mut out = vec![]; let mut vines = 0;
    for (iv, d) in keys {
        let h = crate::fbm(iv.as_vec3() * 1.37, seed) * 0.5 + 0.5; let r = rnd(*iv, seed);
        let p = to_surface(w, pos(*iv)); let n = w.normal(p);
        let soot = st.soot_at(p); if soot > 0.5 { continue; } // burned off
        if n.y > 0.55 {
            if r < d * 0.9 && h > 0.3 { out.push(Card { kind: CardKind::Grass, pos: p, normal: n, size: 0.25 + 0.35 * d * h, yaw: r * 6.283, pts: vec![] }); }
            // ledge lip: mossy top whose outward neighbour drops away -> vines spill over the edge
            for o in [IVec3::X, -IVec3::X, IVec3::Z, -IVec3::Z] {
                let e = pos(*iv + o * 2); if w.sample(e) > 0.3 && w.sample(e - Vec3::Y * 1.0) > 0.0 && rnd(*iv + o, seed ^ 3) < 0.5 * d + 0.12 && vines < 120 {
                    let pts = vine(w, p + o.as_vec3() * 0.45 - Vec3::Y * 0.15, seed ^ (iv.x as u32).wrapping_mul(31).wrapping_add(iv.z as u32), 1.5 + 3.0 * d * h);
                    if pts.len() > 3 { vines += 1; out.push(Card { kind: CardKind::Ivy, pos: pts[0], normal: w.normal(pts[0]), size: 0.18 + 0.1 * h, yaw: 0.0, pts }); }
                } }
        } else if n.y.abs() < 0.5 && r < d * 0.9 + 0.08 && vines < 120 {
            // crawling vine from wall moss
            let pts = vine(w, p, seed ^ (iv.y as u32).wrapping_mul(131).wrapping_add(iv.x as u32), 1.0 + 2.5 * d);
            if pts.len() > 3 { vines += 1; out.push(Card { kind: CardKind::Ivy, pos: pts[0], normal: n, size: 0.15 + 0.1 * h, yaw: 0.0, pts }); }
        }
    }
    out
}
