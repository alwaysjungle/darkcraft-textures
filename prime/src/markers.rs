//! Level-design markers (checkpoints, enemies, bosses, items, shortcuts, fog gates, NPCs,
//! notes): a coloured beam + base disc in the world and a floating screen label. Visible
//! from the map view, saved with the level.

use crate::state::CamRig;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

pub const MARKER_KINDS: [(&str, [f32; 3]); 9] = [
    ("Checkpoint", [1.0, 0.62, 0.2]),
    ("Enemy", [0.85, 0.18, 0.15]),
    ("Elite / Mini-boss", [0.75, 0.1, 0.45]),
    ("Boss Arena", [0.55, 0.0, 0.0]),
    ("Item", [0.95, 0.88, 0.35]),
    ("Shortcut", [0.3, 0.85, 0.4]),
    ("Fog Gate", [0.75, 0.78, 0.85]),
    ("NPC", [0.35, 0.6, 0.95]),
    ("Note", [0.85, 0.85, 0.85]),
];

#[derive(Component)]
pub struct Marker {
    pub kind: u8,
    pub label: Entity,
}

#[derive(Component)]
pub struct MarkerLabel {
    pub anchor: Vec3,
}

#[derive(Resource)]
pub struct MarkerAssets {
    beam: Handle<Mesh>,
    disc: Handle<Mesh>,
    mats: Vec<Handle<StandardMaterial>>,
}

pub fn setup_markers(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>) {
    let mats = MARKER_KINDS
        .iter()
        .map(|(_, c)| {
            mats.add(StandardMaterial {
                base_color: Color::srgba(c[0], c[1], c[2], 0.55),
                emissive: LinearRgba::rgb(c[0] * 3.0, c[1] * 3.0, c[2] * 3.0),
                alpha_mode: AlphaMode::Blend,
                unlit: true,
                ..default()
            })
        })
        .collect();
    commands.insert_resource(MarkerAssets { beam: meshes.add(Cylinder::new(0.12, 1.0)), disc: meshes.add(Cylinder::new(1.0, 0.05)), mats });
}

pub fn kind_from_name(n: &str) -> Option<u8> {
    MARKER_KINDS.iter().position(|k| k.0 == n).map(|i| i as u8)
}

pub fn spawn(commands: &mut Commands, ma: &MarkerAssets, kind: u8, pos: Vec3) -> Entity {
    let k = (kind as usize).min(MARKER_KINDS.len() - 1);
    let (name, col) = MARKER_KINDS[k];
    let label = commands
        .spawn((
            Text::new(name),
            TextFont { font_size: FontSize::Px(13.0), ..default() },
            TextColor(Color::srgb(col[0].max(0.4), col[1].max(0.4), col[2].max(0.4))),
            Node { position_type: PositionType::Absolute, ..default() },
            MarkerLabel { anchor: pos + Vec3::Y * 4.2 },
        ))
        .id();
    commands
        .spawn((Transform::from_translation(pos), Visibility::default(), Marker { kind: k as u8, label }))
        .with_children(|c| {
            c.spawn((Mesh3d(ma.beam.clone()), MeshMaterial3d(ma.mats[k].clone()), Transform::from_xyz(0.0, 2.0, 0.0).with_scale(Vec3::new(1.0, 4.0, 1.0)), NotShadowCaster));
            c.spawn((Mesh3d(ma.disc.clone()), MeshMaterial3d(ma.mats[k].clone()), Transform::from_xyz(0.0, 0.05, 0.0).with_scale(Vec3::new(0.9, 1.0, 0.9)), NotShadowCaster));
        })
        .id()
}

/// Keeps labels pinned over their markers on screen (hidden when behind / far away).
pub fn place_labels(cam: Query<(&Camera, &GlobalTransform), With<CamRig>>, mut labels: Query<(&MarkerLabel, &mut Node, &mut Visibility)>, tool: Res<crate::state::Tool>) {
    let Ok((camera, cgt)) = cam.single() else { return };
    let max_d = if tool.map_mode { 6000.0 } else { 140.0 };
    for (l, mut node, mut vis) in &mut labels {
        let d = l.anchor.distance(cgt.translation());
        match camera.world_to_viewport(cgt, l.anchor) {
            Ok(p) if d < max_d && tool.show_ui => {
                node.left = Val::Px(p.x - 30.0);
                node.top = Val::Px(p.y - 10.0);
                *vis = Visibility::Inherited;
            }
            _ => *vis = Visibility::Hidden,
        }
    }
}
