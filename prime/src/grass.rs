//! Grass blades grown on terrain triangles with grass (or moss) weight. Each blade is a
//! tapered, bent 3-triangle strip with its own height, lean and dry-to-green tint.

use crate::mesher::MeshData;
use crate::noise::{fbm2, rnd};
use bevy::asset::RenderAssetUsages;
use bevy::math::Vec3;
use bevy::mesh::{Indices, Mesh, PrimitiveTopology};

const DENSITY: f32 = 40.0; // blades per m² on full grass

fn lin(c: f32) -> f32 {
    c.powf(2.2)
}

pub fn build(md: &MeshData, origin: Vec3, seed: u32) -> Option<Mesh> {
    let mut pos: Vec<[f32; 3]> = Vec::new();
    let mut nrm: Vec<[f32; 3]> = Vec::new();
    let mut col: Vec<[f32; 4]> = Vec::new();
    let mut idx: Vec<u32> = Vec::new();
    for (t, tri) in md.idx.chunks_exact(3).enumerate() {
        let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        // weight 7 is rebuilt from the others: uv1.y carries the sky darkening (mesher/sky.rs)
        let w7 = |i: usize| (1.0 - md.col[i].iter().sum::<f32>() - md.uv0[i][0] - md.uv0[i][1] - md.uv1[i][0]).max(0.0);
        let grass = |i: usize| md.col[i][0] + w7(i) * 0.35;
        let w = (grass(i0) + grass(i1) + grass(i2)) / 3.0;
        if w < 0.3 {
            continue;
        }
        let (p0, p1, p2) = (Vec3::from(md.pos[i0]), Vec3::from(md.pos[i1]), Vec3::from(md.pos[i2]));
        let fnorm = (p1 - p0).cross(p2 - p0);
        let area = fnorm.length() * 0.5;
        let up = fnorm.normalize_or_zero();
        if up.y < 0.72 {
            continue;
        }
        let wc = origin + p0;
        let patch = fbm2(wc.x / 7.0, wc.z / 7.0, 2, seed + 3) * 0.5 + 0.5;
        let expected = area * DENSITY * ((w - 0.3) / 0.7).clamp(0.0, 1.0) * (0.55 + 0.6 * patch);
        let tseed = (t as u32).wrapping_mul(7919) ^ seed;
        let mut count = expected.floor() as i32;
        if rnd(t as i32, 0, 1, tseed) < expected.fract() {
            count += 1;
        }
        for b in 0..count {
            let r = |k: i32| rnd(t as i32, b, k, tseed);
            let (mut a, mut c) = (r(0), r(1));
            if a + c > 1.0 {
                a = 1.0 - a;
                c = 1.0 - c;
            }
            let base = p0 + (p1 - p0) * a + (p2 - p0) * c;
            let h = (0.12 + r(2) * 0.28) * (0.65 + 0.55 * patch);
            let wd = 0.016 + r(3) * 0.014;
            let yaw = r(4) * std::f32::consts::TAU;
            let side = Vec3::new(yaw.cos(), 0.0, yaw.sin());
            let lean_yaw = yaw + 1.2 + r(5) * 0.8;
            let lean = Vec3::new(lean_yaw.cos(), 0.0, lean_yaw.sin()) * (0.06 + r(6) * 0.16) * h / 0.4;
            // shade like the ground under it (soft, consistent), not like a thin card
            let n = (up * 0.8 + Vec3::Y * 0.2).normalize();
            let dry = (patch * 0.6 + r(7) * 0.4).clamp(0.0, 1.0);
            let lum = 0.85 + r(8) * 0.3;
            let tip = [(0.30 + dry * 0.14) * lum, (0.33 + dry * 0.05) * lum, (0.17 + dry * 0.02) * lum];
            let mid = [tip[0] * 0.75, tip[1] * 0.75, tip[2] * 0.7];
            let root = [0.11, 0.12, 0.07];
            let start = pos.len() as u32;
            let verts = [
                (base - side * wd * 0.5, root),
                (base + side * wd * 0.5, root),
                (base - side * wd * 0.33 + Vec3::Y * h * 0.55 + lean * 0.35, mid),
                (base + side * wd * 0.33 + Vec3::Y * h * 0.55 + lean * 0.35, mid),
                (base + Vec3::Y * h + lean, tip),
            ];
            for (p, c) in verts {
                pos.push(p.to_array());
                nrm.push(n.to_array());
                col.push([lin(c[0]), lin(c[1]), lin(c[2]), 1.0]);
            }
            idx.extend([start, start + 1, start + 2, start + 1, start + 3, start + 2, start + 2, start + 3, start + 4]);
        }
    }
    if idx.is_empty() {
        return None;
    }
    Some(
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
            .with_inserted_indices(Indices::U32(idx)),
    )
}
