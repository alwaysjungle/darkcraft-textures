//! Dressing props built from primitives (our own designs): barrel, crate, cart, banner, sack
//! pile, table, bench, well, weapon rack, signpost. Placed on surfaces, saved with the level.

use bevy::prelude::*;

pub const PROP_KINDS: [&str; 11] = ["Barrel", "Crate", "Hand Cart", "Banner", "Sack Pile", "Table", "Bench", "Well", "Weapon Rack", "Signpost", "Rubble Stone"];

/// Rubble stone: ruin debris (overlay lane). Spawned by RUIN ops in the same undo step as their voxels.
pub const RUBBLE: u8 = 10;

/// Rubble yaw carrying the stone's EverAfter size (m): whole turns = size in cm, so the rotation is unchanged
/// and the size survives `Step.props`, props.txt and undo/redo as plain (kind, pos, yaw).
pub fn rubble_yaw(yaw: f32, size: f32) -> f32 {
    yaw.rem_euclid(std::f32::consts::TAU) + std::f32::consts::TAU * (size * 100.0).round().clamp(1.0, 300.0)
}

/// Size (m) of a rubble stone from its yaw; hand-placed ones (yaw < one turn) are 0.3 m.
pub fn rubble_size(yaw: f32) -> f32 {
    let cm = (yaw / std::f32::consts::TAU).floor();
    if cm >= 1.0 { cm / 100.0 } else { 0.3 }
}

/// Broken flat-bedded stone: displaced icosphere, faceted (flat normals), 1 m across before scaling.
fn rubble_mesh(seed: u32) -> Mesh {
    let mut m = Sphere::new(0.5).mesh().ico(1).unwrap();
    if let Ok(Some(bevy::mesh::VertexAttributeValues::Float32x3(ps))) = m.try_attribute_mut_option(Mesh::ATTRIBUTE_POSITION) {
        for v in ps.iter_mut() {
            let d = Vec3::from(*v);
            let k = (d * 100.0).round().as_ivec3();
            let h = crate::voxel::hash01(k, seed);
            let mut q = d * (0.72 + 0.5 * h) * Vec3::new(1.15, 0.72, 0.95);
            q.y = q.y.max(-0.18);
            *v = q.to_array();
        }
    }
    m.with_duplicated_vertices().with_computed_flat_normals()
}

#[derive(Component)]
pub struct Prop {
    pub kind: u8,
    pub yaw: f32,
}

#[derive(Resource)]
pub struct PropAssets {
    oak: Handle<StandardMaterial>,
    dark: Handle<StandardMaterial>,
    iron: Handle<StandardMaterial>,
    cloth: Handle<StandardMaterial>,
    burlap: Handle<StandardMaterial>,
    stone: Handle<StandardMaterial>,
    cube: Handle<Mesh>,
    cyl: Handle<Mesh>,
    sphere: Handle<Mesh>,
    rubble: [Handle<Mesh>; 3],
}

pub fn setup_props(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>) {
    let m = |mats: &mut Assets<StandardMaterial>, c: [f32; 3], r: f32, metal: f32| {
        mats.add(StandardMaterial { base_color: Color::srgb(c[0], c[1], c[2]), perceptual_roughness: r, metallic: metal, ..default() })
    };
    commands.insert_resource(PropAssets {
        oak: m(&mut mats, [0.30, 0.22, 0.15], 0.85, 0.0),
        dark: m(&mut mats, [0.13, 0.09, 0.07], 0.9, 0.0),
        iron: m(&mut mats, [0.10, 0.10, 0.11], 0.5, 0.8),
        cloth: m(&mut mats, [0.33, 0.08, 0.07], 0.95, 0.0),
        burlap: m(&mut mats, [0.42, 0.36, 0.26], 0.98, 0.0),
        stone: m(&mut mats, [0.36, 0.35, 0.33], 0.9, 0.0),
        cube: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        cyl: meshes.add(Cylinder::new(0.5, 1.0)),
        sphere: meshes.add(Sphere::new(0.5)),
        rubble: [meshes.add(rubble_mesh(11)), meshes.add(rubble_mesh(23)), meshes.add(rubble_mesh(37))],
    });
}

fn part(c: &mut ChildSpawnerCommands, mesh: &Handle<Mesh>, mat: &Handle<StandardMaterial>, t: Transform) {
    c.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), t));
}

fn at(x: f32, y: f32, z: f32, sx: f32, sy: f32, sz: f32) -> Transform {
    Transform::from_xyz(x, y, z).with_scale(Vec3::new(sx, sy, sz))
}

pub fn spawn(commands: &mut Commands, pa: &PropAssets, kind: u8, pos: Vec3, yaw: f32) -> Entity {
    let k = (kind as usize).min(PROP_KINDS.len() - 1) as u8;
    let root = commands.spawn((Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(yaw)), Visibility::default(), Prop { kind: k, yaw })).id();
    let (oak, dark, iron, cloth, burlap, stone) = (&pa.oak, &pa.dark, &pa.iron, &pa.cloth, &pa.burlap, &pa.stone);
    let (cube, cyl, sphere) = (&pa.cube, &pa.cyl, &pa.sphere);
    commands.entity(root).with_children(|c| match k {
        0 => {
            // barrel: bulged staves, two iron hoops, lid
            part(c, cyl, oak, at(0.0, 0.18, 0.0, 0.56, 0.36, 0.56));
            part(c, cyl, oak, at(0.0, 0.5, 0.0, 0.62, 0.3, 0.62));
            part(c, cyl, oak, at(0.0, 0.82, 0.0, 0.56, 0.36, 0.56));
            part(c, cyl, iron, at(0.0, 0.25, 0.0, 0.6, 0.05, 0.6));
            part(c, cyl, iron, at(0.0, 0.76, 0.0, 0.6, 0.05, 0.6));
            part(c, cyl, dark, at(0.0, 1.0, 0.0, 0.5, 0.02, 0.5));
        }
        1 => {
            // crate: plank box with dark edge battens
            part(c, cube, oak, at(0.0, 0.4, 0.0, 0.78, 0.78, 0.78));
            for (x, z) in [(-0.39, -0.39), (0.39, -0.39), (0.39, 0.39), (-0.39, 0.39)] {
                part(c, cube, dark, at(x, 0.4, z, 0.06, 0.82, 0.06));
            }
            for y in [0.02, 0.78] {
                part(c, cube, dark, at(0.0, y, -0.39, 0.82, 0.06, 0.06));
                part(c, cube, dark, at(0.0, y, 0.39, 0.82, 0.06, 0.06));
            }
        }
        2 => {
            // hand cart: plank bed, two wheels, pull handles
            part(c, cube, oak, at(0.0, 0.62, 0.0, 1.0, 0.08, 1.6));
            for s in [-1.0, 1.0] {
                part(c, cube, oak, at(s * 0.5, 0.78, 0.0, 0.06, 0.3, 1.6));
                part(c, cyl, dark, Transform::from_xyz(s * 0.58, 0.45, 0.1).with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)).with_scale(Vec3::new(0.9, 0.08, 0.9)));
                part(c, cube, oak, at(s * 0.3, 0.6, 1.25, 0.06, 0.06, 1.0));
            }
            part(c, cube, iron, at(0.0, 0.45, 0.1, 1.2, 0.05, 0.05));
        }
        3 => {
            // banner: pole, crossbar, faded cloth hanging
            part(c, cube, dark, at(0.0, 1.5, 0.0, 0.08, 3.0, 0.08));
            part(c, cube, dark, at(0.0, 2.85, 0.25, 0.06, 0.06, 0.6));
            part(c, cube, cloth, at(0.0, 2.05, 0.4, 0.03, 1.5, 0.75));
            part(c, cube, iron, at(0.0, 3.05, 0.0, 0.12, 0.12, 0.12));
        }
        4 => {
            for (x, y, z, s) in [(0.0, 0.2, 0.0, 0.62), (0.45, 0.18, 0.2, 0.55), (0.2, 0.18, -0.4, 0.5), (0.2, 0.52, 0.0, 0.5)] {
                part(c, sphere, burlap, at(x, y, z, s, s * 0.7, s * 0.85));
            }
        }
        5 => {
            // table: thick top, four legs
            part(c, cube, oak, at(0.0, 0.78, 0.0, 1.6, 0.08, 0.9));
            for (x, z) in [(-0.7, -0.35), (0.7, -0.35), (0.7, 0.35), (-0.7, 0.35)] {
                part(c, cube, dark, at(x, 0.38, z, 0.08, 0.76, 0.08));
            }
        }
        6 => {
            part(c, cube, oak, at(0.0, 0.45, 0.0, 1.6, 0.06, 0.32));
            for x in [-0.65, 0.65] {
                part(c, cube, dark, at(x, 0.22, 0.0, 0.08, 0.44, 0.3));
            }
        }
        7 => {
            // well: rubble ring, two posts, crossbeam, bucket
            for i in 0..10 {
                let a = i as f32 / 10.0 * std::f32::consts::TAU;
                c.spawn((
                    Mesh3d(cube.clone()),
                    MeshMaterial3d(stone.clone()),
                    Transform::from_xyz(a.cos() * 0.75, 0.4, a.sin() * 0.75).with_rotation(Quat::from_rotation_y(-a)).with_scale(Vec3::new(0.3, 0.8, 0.52)),
                ));
            }
            for x in [-0.85, 0.85] {
                part(c, cube, dark, at(x, 1.2, 0.0, 0.12, 1.6, 0.12));
            }
            part(c, cube, dark, at(0.0, 1.95, 0.0, 1.9, 0.12, 0.12));
            part(c, cyl, oak, at(0.0, 1.3, 0.0, 0.3, 0.3, 0.3));
            part(c, cube, iron, at(0.0, 1.6, 0.0, 0.02, 0.6, 0.02));
        }
        8 => {
            // weapon rack: frame with three leaning spears
            part(c, cube, dark, at(0.0, 0.1, 0.0, 1.2, 0.08, 0.3));
            part(c, cube, dark, at(0.0, 1.1, -0.12, 1.2, 0.08, 0.08));
            for x in [-0.55, 0.55] {
                part(c, cube, dark, at(x, 0.6, -0.12, 0.08, 1.2, 0.08));
            }
            for (i, x) in [-0.35f32, 0.0, 0.35].iter().enumerate() {
                c.spawn((
                    Mesh3d(cyl.clone()),
                    MeshMaterial3d(oak.clone()),
                    Transform::from_xyz(*x, 0.95, -0.02).with_rotation(Quat::from_rotation_x(0.15 + i as f32 * 0.03)).with_scale(Vec3::new(0.04, 1.9, 0.04)),
                ));
                part(c, cube, iron, at(*x, 1.95, -0.16, 0.05, 0.22, 0.02));
            }
        }
        10 => {
            // rubble stone: one broken chunk bedded into the ground, sized by its yaw (rubble_yaw)
            let size = rubble_size(yaw);
            let pick = (crate::voxel::hash01((pos * 10.0).round().as_ivec3(), 5) * 3.0) as usize % 3;
            part(c, &pa.rubble[pick], stone, at(0.0, size * 0.1, 0.0, size, size, size));
        }
        _ => {
            // signpost: post and two arrow boards
            part(c, cube, dark, at(0.0, 1.1, 0.0, 0.1, 2.2, 0.1));
            part(c, cube, oak, Transform::from_xyz(0.35, 1.8, 0.0).with_rotation(Quat::from_rotation_y(0.2)).with_scale(Vec3::new(0.8, 0.18, 0.04)));
            part(c, cube, oak, Transform::from_xyz(-0.3, 1.45, 0.0).with_rotation(Quat::from_rotation_y(2.6)).with_scale(Vec3::new(0.7, 0.18, 0.04)));
        }
    });
    root
}
