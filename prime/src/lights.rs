//! Light sources for crypts, caves and villages: wall torch, brazier, hanging lantern and
//! candle cluster. Each is a small procedural prop with an emissive flame (it blooms) and a
//! warm point light that flickers. Saved with the level.

use crate::noise::perlin2;
use bevy::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LightKind {
    Torch,
    Brazier,
    Lantern,
    Candles,
}

pub const LIGHT_KINDS: [(&str, LightKind); 4] = [
    ("Wall Torch", LightKind::Torch),
    ("Brazier", LightKind::Brazier),
    ("Hanging Lantern", LightKind::Lantern),
    ("Candle Cluster", LightKind::Candles),
];

impl LightKind {
    pub fn id(self) -> u8 {
        self as u8
    }
    pub fn from_id(i: u8) -> Option<LightKind> {
        LIGHT_KINDS.get(i as usize).map(|k| k.1)
    }
    pub fn from_name(n: &str) -> Option<LightKind> {
        LIGHT_KINDS.iter().find(|k| k.0 == n).map(|k| k.1)
    }
}

/// Root of a placed light prop.
#[derive(Component)]
pub struct LightProp {
    pub kind: LightKind,
    pub normal: Vec3,
}

#[derive(Component)]
pub struct Flicker {
    pub base: f32,
    seed: f32,
}

#[derive(Component)]
pub struct Flame {
    scale: Vec3,
    seed: f32,
}

#[derive(Resource)]
pub struct LightAssets {
    iron: Handle<StandardMaterial>,
    wood: Handle<StandardMaterial>,
    flame: Handle<StandardMaterial>,
    wax: Handle<StandardMaterial>,
    cube: Handle<Mesh>,
    sphere: Handle<Mesh>,
    cyl: Handle<Mesh>,
}

pub fn setup_lights(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>) {
    commands.insert_resource(LightAssets {
        iron: mats.add(StandardMaterial { base_color: Color::srgb(0.07, 0.07, 0.075), metallic: 0.85, perceptual_roughness: 0.55, ..default() }),
        wood: mats.add(StandardMaterial { base_color: Color::srgb(0.17, 0.11, 0.07), perceptual_roughness: 0.92, ..default() }),
        flame: mats.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.62, 0.28),
            emissive: LinearRgba::rgb(55.0, 20.0, 4.5),
            unlit: true,
            ..default()
        }),
        wax: mats.add(StandardMaterial { base_color: Color::srgb(0.82, 0.77, 0.64), perceptual_roughness: 0.6, ..default() }),
        cube: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        sphere: meshes.add(Sphere::new(0.5)),
        cyl: meshes.add(Cylinder::new(0.5, 1.0)),
    });
}

fn light(intensity: f32, range: f32, shadows: bool, seed: f32) -> impl Bundle {
    (
        PointLight { color: Color::srgb(1.0, 0.62, 0.32), intensity, range, shadow_maps_enabled: shadows, ..default() },
        Flicker { base: intensity, seed },
    )
}

/// Spawns a light prop at `pos` (on a surface with normal `normal`). Returns the root entity.
pub fn spawn(commands: &mut Commands, la: &LightAssets, kind: LightKind, pos: Vec3, normal: Vec3) -> Entity {
    let seed = (pos.x * 13.1 + pos.z * 7.7 + pos.y * 3.3).fract() * 100.0;
    let wall = normal.y.abs() < 0.5;
    let out = if wall { Vec3::new(normal.x, 0.0, normal.z).normalize_or(Vec3::Z) } else { Vec3::Z };
    let yaw = (out.x).atan2(out.z);
    let root = commands
        .spawn((Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(yaw)), Visibility::default(), LightProp { kind, normal }))
        .id();
    let (iron, wood, flame, wax) = (la.iron.clone(), la.wood.clone(), la.flame.clone(), la.wax.clone());
    let (cube, sphere, cyl) = (la.cube.clone(), la.sphere.clone(), la.cyl.clone());
    commands.entity(root).with_children(|c| match kind {
        LightKind::Torch => {
            // iron bracket from the wall, wooden shaft leaning out, flame on top
            let (base_y, lean) = if wall { (1.7, 0.45) } else { (0.0, 0.0) };
            c.spawn((Mesh3d(cube.clone()), MeshMaterial3d(iron.clone()), Transform::from_xyz(0.0, base_y, 0.12).with_scale(Vec3::new(0.06, 0.06, 0.26))));
            let shaft = Transform::from_xyz(0.0, base_y + 0.2, 0.24).with_rotation(Quat::from_rotation_x(lean)).with_scale(Vec3::new(0.07, 0.55, 0.07));
            c.spawn((Mesh3d(cyl.clone()), MeshMaterial3d(wood), shaft));
            let tip = Vec3::new(0.0, base_y + 0.2 + 0.27 * lean.cos(), 0.24 + 0.27 * lean.sin());
            // a live flame (fire.rs) on the torch's head
            c.spawn(crate::fire::attached(crate::fire::FireKind::Torch, tip + Vec3::Y * 0.02, 0.5, seed));
            c.spawn((Transform::from_translation(tip + Vec3::Y * 0.25), light(450_000.0, 12.0, false, seed)));
        }
        LightKind::Brazier => {
            for k in 0..3 {
                let a = k as f32 * std::f32::consts::TAU / 3.0;
                c.spawn((
                    Mesh3d(cube.clone()),
                    MeshMaterial3d(iron.clone()),
                    Transform::from_xyz(a.cos() * 0.26, 0.38, a.sin() * 0.26).with_rotation(Quat::from_rotation_z(a.cos() * 0.15)).with_scale(Vec3::new(0.05, 0.78, 0.05)),
                ));
            }
            c.spawn((Mesh3d(cyl.clone()), MeshMaterial3d(iron.clone()), Transform::from_xyz(0.0, 0.8, 0.0).with_scale(Vec3::new(0.72, 0.16, 0.72))));
            // a live fire (fire.rs) in the bowl
            c.spawn(crate::fire::attached(crate::fire::FireKind::Campfire, Vec3::new(0.0, 0.86, 0.0), 0.55, seed));
            c.spawn((Transform::from_xyz(0.0, 1.4, 0.0), light(1_500_000.0, 20.0, true, seed)));
        }
        LightKind::Lantern => {
            // hangs from a chain: on walls it hangs off a short arm
            let hang = if wall { Vec3::new(0.0, 1.9, 0.45) } else { Vec3::new(0.0, 2.2, 0.0) };
            if wall {
                c.spawn((Mesh3d(cube.clone()), MeshMaterial3d(iron.clone()), Transform::from_xyz(0.0, 2.25, 0.22).with_scale(Vec3::new(0.05, 0.05, 0.45))));
            } else {
                c.spawn((Mesh3d(cube.clone()), MeshMaterial3d(iron.clone()), Transform::from_xyz(0.0, 1.1, 0.0).with_scale(Vec3::new(0.06, 2.2, 0.06))));
            }
            c.spawn((Mesh3d(cube.clone()), MeshMaterial3d(iron.clone()), Transform::from_translation(hang + Vec3::Y * 0.2).with_scale(Vec3::new(0.02, 0.4, 0.02))));
            for (dx, dz) in [(-0.1, -0.1), (0.1, -0.1), (0.1, 0.1), (-0.1, 0.1)] {
                c.spawn((Mesh3d(cube.clone()), MeshMaterial3d(iron.clone()), Transform::from_translation(hang + Vec3::new(dx, -0.15, dz)).with_scale(Vec3::new(0.02, 0.3, 0.02))));
            }
            c.spawn((Mesh3d(cube.clone()), MeshMaterial3d(iron.clone()), Transform::from_translation(hang).with_scale(Vec3::new(0.26, 0.03, 0.26))));
            c.spawn((Mesh3d(cube.clone()), MeshMaterial3d(iron), Transform::from_translation(hang - Vec3::Y * 0.3).with_scale(Vec3::new(0.24, 0.03, 0.24))));
            c.spawn((Mesh3d(sphere.clone()), MeshMaterial3d(flame), Transform::from_translation(hang - Vec3::Y * 0.17).with_scale(Vec3::splat(0.1)), Flame { scale: Vec3::splat(0.1), seed }));
            c.spawn((Transform::from_translation(hang - Vec3::Y * 0.17), light(320_000.0, 10.0, false, seed)));
        }
        LightKind::Candles => {
            for k in 0..5 {
                let a = k as f32 * 2.39;
                let r = 0.05 + (k as f32 * 0.37).fract() * 0.12;
                let h = 0.1 + ((k as f32 * 0.61 + seed).fract()) * 0.18;
                let p = Vec3::new(a.cos() * r, h * 0.5, a.sin() * r);
                c.spawn((Mesh3d(cyl.clone()), MeshMaterial3d(wax.clone()), Transform::from_translation(p).with_scale(Vec3::new(0.05, h, 0.05))));
                c.spawn((Mesh3d(sphere.clone()), MeshMaterial3d(flame.clone()), Transform::from_translation(p + Vec3::Y * (h * 0.5 + 0.025)).with_scale(Vec3::new(0.025, 0.05, 0.025)), Flame { scale: Vec3::new(0.025, 0.05, 0.025), seed: seed + k as f32 }));
            }
            c.spawn((Transform::from_xyz(0.0, 0.4, 0.0), light(60_000.0, 5.0, false, seed)));
        }
    });
    root
}

/// Fire flicker: light intensity and flame size wobble with smooth noise.
pub fn flicker(time: Res<Time>, mut lights: Query<(&mut PointLight, &Flicker)>, mut flames: Query<(&mut Transform, &Flame)>) {
    let t = time.elapsed_secs();
    for (mut l, f) in &mut lights {
        let n = perlin2(t * 7.0, f.seed, 3) * 0.6 + perlin2(t * 17.0, f.seed + 9.0, 4) * 0.4;
        l.intensity = f.base * (0.82 + 0.18 * n);
    }
    for (mut tr, f) in &mut flames {
        let n = perlin2(t * 9.0, f.seed + 3.0, 5);
        tr.scale = f.scale * Vec3::new(1.0 - n * 0.08, 1.0 + n * 0.22, 1.0 - n * 0.08);
    }
}
