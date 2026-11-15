//! Distant backdrop terrain: a non-editable heightfield around the playable map that
//! continues its mountains to the horizon (about 3 km out), so vistas never end at a flat plane.

use crate::noise::*;
use crate::worldgen::Heightfield;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

const EXTENT: f32 = 3000.0;

fn far_height(x: f32, z: f32, size: f32, seed: u32, f: &Heightfield) -> f32 {
    let c = size * 0.5;
    let dx = ((x - c).abs() - c).max(0.0);
    let dz = ((z - c).abs() - c).max(0.0);
    let out = (dx * dx + dz * dz).sqrt();
    let wx = fbm2(x / 420.0, z / 420.0, 3, seed + 60) * 170.0;
    let wz = fbm2(x / 420.0 + 7.0, z / 420.0, 3, seed + 61) * 170.0;
    let (px, pz) = (x + wx, z + wz);
    let ranges = ridged2(px / 560.0, pz / 560.0, 6, seed + 62).powf(1.3) * 280.0;
    let near = ridged2(px / 150.0, pz / 150.0, 5, seed + 63).powf(1.2) * 70.0;
    let rise = smoothstep(0.0, 1100.0, out);
    let far = 55.0 + near * (1.0 - rise * 0.4) + ranges * rise + fbm2(px / 60.0, pz / 60.0, 4, seed + 64) * 9.0;
    let edge = f.at(x.clamp(0.5, size - 0.5), z.clamp(0.5, size - 0.5));
    let t = smoothstep(0.0, 90.0, out);
    edge + (far - edge) * t - 0.4
}

/// Grid lines: 8 m near the map, growing geometrically toward the horizon.
fn lines(size: f32) -> Vec<f32> {
    let mut v: Vec<f32> = Vec::new();
    let mut x = 0.0;
    while x <= size + 0.01 {
        v.push(x);
        x += 8.0;
    }
    let mut step = 8.0;
    let mut hi = size;
    let mut lo = 0.0;
    while hi < size + EXTENT {
        step = (step * 1.08f32).min(36.0);
        hi += step;
        lo -= step;
        v.push(hi);
        v.push(lo);
    }
    v.sort_by(|a, b| a.total_cmp(b));
    v
}

pub fn mesh(f: &Heightfield, size: f32, seed: u32) -> Mesh {
    let xs = lines(size);
    let n = xs.len();
    let h = |x: f32, z: f32| far_height(x, z, size, seed, f);
    let mut pos = Vec::with_capacity(n * n);
    let mut nrm = Vec::with_capacity(n * n);
    let mut col = Vec::with_capacity(n * n);
    let mut uv0 = Vec::with_capacity(n * n);
    let mut uv1 = Vec::with_capacity(n * n);
    for &z in &xs {
        for &x in &xs {
            let y = h(x, z);
            let e = 2.0;
            let g = Vec3::new(h(x + e, z) - h(x - e, z), 2.0 * e, h(x, z + e) - h(x, z - e));
            let normal = Vec3::new(-g.x, g.y, -g.z).normalize();
            let slope = (1.0 - normal.y * normal.y).max(0.0).sqrt() / normal.y.max(0.05);
            let rock = smoothstep(0.55, 0.95, slope);
            let snow = smoothstep(170.0, 230.0, y) * (1.0 - rock * 0.7);
            let earth = (1.0 - rock) * (1.0 - snow) * (0.3 + 0.3 * fbm2(x / 90.0, z / 90.0, 2, seed + 65));
            let grass = ((1.0 - rock) * (1.0 - snow) - earth).max(0.0);
            pos.push([x, y, z]);
            nrm.push(normal.to_array());
            col.push([grass, earth, rock * 0.75, 0.0]);
            uv0.push([0.0, snow]);
            uv1.push([rock * 0.25, 0.0]);
        }
    }
    let mut idx: Vec<u32> = Vec::new();
    for j in 0..n - 1 {
        for i in 0..n - 1 {
            let (x0, x1, z0, z1) = (xs[i], xs[i + 1], xs[j], xs[j + 1]);
            if x0 >= -0.01 && x1 <= size + 0.01 && z0 >= -0.01 && z1 <= size + 0.01 {
                continue;
            }
            let a = (j * n + i) as u32;
            let b = a + 1;
            let c = a + n as u32;
            let d = c + 1;
            idx.extend([a, c, b, b, c, d]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv0)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, uv1)
        .with_inserted_indices(Indices::U32(idx))
}
