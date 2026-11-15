//! Splash particles: droplets and spray from falling water, wading/landing in water and
//! pouring. Simulated on the CPU (gravity + drag) and drawn as camera-facing sprites.

use crate::noise::rnd;
use crate::state::CamRig;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

const MAX_DROPS: usize = 5000;

pub struct Drop {
    pos: Vec3,
    vel: Vec3,
    life: f32,
    max: f32,
    size: f32,
}

/// Soft round droplet sprite (radial falloff), generated once.
pub fn droplet_image() -> Image {
    let n = 32usize;
    let mut data = vec![0u8; n * n * 4];
    for y in 0..n {
        for x in 0..n {
            let dx = (x as f32 + 0.5) / n as f32 * 2.0 - 1.0;
            let dy = (y as f32 + 0.5) / n as f32 * 2.0 - 1.0;
            let a = (1.0 - (dx * dx + dy * dy)).max(0.0).powf(1.6);
            let i = (y * n + x) * 4;
            data[i..i + 4].copy_from_slice(&[255, 255, 255, (a * 255.0) as u8]);
        }
    }
    Image::new(
        bevy::render::render_resource::Extent3d { width: n as u32, height: n as u32, depth_or_array_layers: 1 },
        bevy::render::render_resource::TextureDimension::D2,
        data,
        bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

#[derive(Resource)]
pub struct Splashes {
    pub drops: Vec<Drop>,
    pub counter: u32,
    pub mesh: Handle<Mesh>,
    /// drops in the mesh now: an empty spray leaves an empty mesh alone (no per-frame upload)
    pub shown: usize,
}

impl Splashes {
    /// Throws `count` droplets from `at`; `strength` 0..1 scales speed and height.
    pub fn burst(&mut self, at: Vec3, strength: f32, count: usize) {
        for _ in 0..count {
            let c = self.counter as i32;
            self.counter = self.counter.wrapping_add(1);
            let r = |k: i32| rnd(c, k, 0, 77);
            let ang = r(0) * std::f32::consts::TAU;
            let sp = (0.5 + r(1) * 1.9) * (0.45 + strength);
            let up = (1.2 + r(2) * 3.2) * (0.35 + strength);
            self.drops.push(Drop {
                pos: at + Vec3::new(r(3) - 0.5, 0.0, r(4) - 0.5) * 0.35,
                vel: Vec3::new(ang.cos() * sp, up, ang.sin() * sp),
                life: 0.0,
                max: 0.45 + r(5) * 0.75,
                size: 0.025 + r(6) * 0.05,
            });
        }
        if self.drops.len() > MAX_DROPS {
            let n = self.drops.len() - MAX_DROPS;
            self.drops.drain(0..n);
        }
    }
}

pub fn empty_mesh() -> Mesh {
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0f32; 3]; 3])
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 1.0, 0.0]; 3])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.0f32; 4]; 3])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0f32; 2]; 3])
        .with_inserted_indices(Indices::U32(vec![0, 1, 2]))
}

pub fn update(time: Res<Time>, mut s: ResMut<Splashes>, cam: Query<&Transform, With<CamRig>>, mut meshes: ResMut<Assets<Mesh>>) {
    let dt = time.delta_secs().min(0.05);
    for d in &mut s.drops {
        d.vel.y -= 9.8 * dt;
        d.vel *= 1.0 - 0.7 * dt;
        d.pos += d.vel * dt;
        d.life += dt;
    }
    s.drops.retain(|d| d.life < d.max);
    if s.drops.is_empty() && s.shown == 0 {
        return;
    }
    s.shown = s.drops.len();
    let Ok(ct) = cam.single() else { return };
    let (right, up) = (ct.right().as_vec3(), ct.up().as_vec3());
    let mesh = if s.drops.is_empty() {
        empty_mesh()
    } else {
        let n = s.drops.len();
        let (mut pos, mut nrm, mut col, mut idx) = (Vec::with_capacity(n * 4), Vec::with_capacity(n * 4), Vec::with_capacity(n * 4), Vec::with_capacity(n * 6));
        let mut uv: Vec<[f32; 2]> = Vec::with_capacity(n * 4);
        let back = ct.back().as_vec3();
        for d in &s.drops {
            let k = d.life / d.max;
            let sz = d.size * (1.0 + k * 1.6);
            let a = (1.0 - k) * 0.75;
            let start = pos.len() as u32;
            for (cx, cy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                pos.push((d.pos + right * cx * sz + up * cy * sz).to_array());
                uv.push([cx * 0.5 + 0.5, cy * 0.5 + 0.5]);
                nrm.push(back.to_array());
                col.push([0.72, 0.78, 0.82, a]);
            }
            idx.extend([start, start + 1, start + 2, start, start + 2, start + 3]);
        }
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
            .with_inserted_indices(Indices::U32(idx))
    };
    let h = s.mesh.clone();
    if let Some(mut m) = meshes.get_mut(&h) {
        *m = mesh;
    }
}
