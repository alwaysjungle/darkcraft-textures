//! Asset-driven skeletal character presentation. The movement controller owns the
//! collision body; animations are in-place and follow the body's resolved motion.
use bevy::{
    asset::{LoadState, RecursiveDependencyLoadState},
    prelude::*,
    world_serialization::WorldInstanceReady,
};
use serde::Deserialize;
use std::time::Duration;

use crate::{
    player::{self, Move},
    state::{Player, Vw, Wtr},
};

const BUILTIN: &str = "characters/mannequin.glb";
const COUNT: usize = 8;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Motion {
    #[default]
    Idle,
    Walk,
    Run,
    Jump,
    Fall,
    Land,
    Swim,
    Fly,
}

impl Motion {
    const ALL: [Self; COUNT] = [
        Self::Idle,
        Self::Walk,
        Self::Run,
        Self::Jump,
        Self::Fall,
        Self::Land,
        Self::Swim,
        Self::Fly,
    ];
    fn looping(self) -> bool {
        !matches!(self, Self::Jump | Self::Land)
    }
}

/// Clip names, scale, orientation and gait speeds are asset-specific, never tied
/// to an animation's numeric index or to the character's bone naming convention.
#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CharacterConfig {
    pub model: String,
    pub scene: usize,
    pub scale: f32,
    pub yaw_degrees: f32,
    pub foot_offset: [f32; 3],
    pub walk_speed: f32,
    pub run_speed: f32,
    pub clips: [String; COUNT],
}

impl Default for CharacterConfig {
    fn default() -> Self {
        Self {
            model: BUILTIN.into(),
            scene: 0,
            scale: 1.,
            yaw_degrees: 0.,
            foot_offset: [0.; 3],
            walk_speed: 3.,
            run_speed: 6.,
            clips: ["Idle", "Walk", "Run", "Jump", "Fall", "Land", "Swim", "Fly"]
                .map(str::to_owned),
        }
    }
}

impl CharacterConfig {
    fn validate(&self) -> Result<(), String> {
        if self.model.is_empty() || !self.model.to_ascii_lowercase().ends_with(".glb") {
            return Err("model must name a .glb file under assets/".into());
        }
        if std::path::Path::new(&self.model).is_absolute()
            || self.model.split(['/', '\\']).any(|p| p == "..")
        {
            return Err("character model must stay inside assets/".into());
        }
        if !self.scale.is_finite()
            || !(0.001..=100.).contains(&self.scale)
            || !self.yaw_degrees.is_finite()
            || self.foot_offset.iter().any(|v| !v.is_finite())
            || !self.walk_speed.is_finite()
            || !self.run_speed.is_finite()
            || self.walk_speed <= 0.
            || self.run_speed <= self.walk_speed
        {
            return Err("invalid character scale, orientation, offset or gait speeds".into());
        }
        if self.clips[0].is_empty() || self.clips[1].is_empty() {
            return Err("Idle and Walk clip names are required".into());
        }
        Ok(())
    }

    fn read() -> Result<Self, String> {
        let args: Vec<_> = std::env::args().collect();
        let path = if let Some(i) = args.iter().position(|s| s == "--character") {
            std::path::PathBuf::from(
                args.get(i + 1)
                    .ok_or("--character needs a JSON configuration path")?,
            )
        } else if let Some(path) = crate::textures::asset_path("assets/characters/player.json") {
            path
        } else {
            return Ok(Self::default());
        };
        let config: Self = serde_json::from_slice(
            &std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?,
        )
        .map_err(|e| format!("{}: {e}", path.display()))?;
        config.validate()?;
        Ok(config)
    }
}

pub struct CharacterPlugin;
impl Plugin for CharacterPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, load.after(crate::setup))
            .add_systems(Update, prepare)
            .add_systems(Update, animate.after(crate::move_player));
    }
}

#[derive(Resource)]
struct Loading {
    config: CharacterConfig,
    gltf: Handle<Gltf>,
    fallback: bool,
}

#[derive(Resource)]
struct Rig {
    config: CharacterConfig,
    graph: Handle<AnimationGraph>,
    nodes: [AnimationNodeIndex; COUNT],
}

#[derive(Component)]
struct Visual {
    owner: Entity,
}

#[derive(Component)]
struct Animator {
    owner: Entity,
    state: Motion,
    started: bool,
}

/// Public telemetry also makes animation integration testable without inspecting
/// bone poses or relying on renderer timing.
#[derive(Component, Default)]
pub struct Locomotion {
    pub state: Motion,
    pub speed: f32,
    pub ready: bool,
    previous: Option<Vec3>,
    airborne: bool,
    vertical_speed: f32,
    landing: f32,
}

fn load(mut commands: Commands, server: Res<AssetServer>) {
    let config = CharacterConfig::read().unwrap_or_else(|e| {
        warn!("Character configuration: {e}; using the bundled mannequin");
        crate::ui::toast(format!("Character: {e}; using mannequin"));
        CharacterConfig::default()
    });
    let gltf = server.load(config.model.clone());
    commands.insert_resource(Loading {
        config,
        gltf,
        fallback: false,
    });
}

fn prepare(
    mut commands: Commands,
    loading: Option<ResMut<Loading>>,
    server: Res<AssetServer>,
    gltfs: Res<Assets<Gltf>>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    player: Query<Entity, With<Player>>,
) {
    let Some(mut loading) = loading else { return };
    // capture readiness (shots.rs): the glTF or its images still loading
    let id = loading.gltf.id();
    let busy = matches!(server.get_load_state(id), Some(bevy::asset::LoadState::Loading)) || matches!(server.get_recursive_dependency_load_state(id), Some(bevy::asset::RecursiveDependencyLoadState::Loading));
    crate::shots::CHAR_PENDING.store(busy, std::sync::atomic::Ordering::Relaxed);
    let failure = match server.get_load_state(loading.gltf.id()) {
        Some(LoadState::Failed(e)) => Some(e.to_string()),
        _ => match server.get_recursive_dependency_load_state(loading.gltf.id()) {
            Some(RecursiveDependencyLoadState::Failed(e)) => Some(e.to_string()),
            _ => None,
        },
    };
    if let Some(error) = failure {
        return fallback(&mut commands, &server, &mut loading, error);
    }
    if !server.is_loaded_with_dependencies(&loading.gltf) {
        return;
    }
    let Some(gltf) = gltfs.get(&loading.gltf) else {
        return;
    };
    let Some(scene) = gltf.scenes.get(loading.config.scene).cloned() else {
        return fallback(
            &mut commands,
            &server,
            &mut loading,
            "configured scene does not exist".into(),
        );
    };
    let find = |name: &str| {
        gltf.named_animations
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, h)| h.clone())
    };
    let (Some(idle), Some(walk)) = (
        find(&loading.config.clips[0]),
        find(&loading.config.clips[1]),
    ) else {
        return fallback(
            &mut commands,
            &server,
            &mut loading,
            "the model must contain the configured Idle and Walk clips".into(),
        );
    };
    let clips: Vec<_> = Motion::ALL
        .iter()
        .map(|&state| {
            find(&loading.config.clips[state as usize]).unwrap_or_else(|| {
                warn!(
                    "Character clip {:?} unavailable; using its locomotion fallback",
                    state
                );
                if state == Motion::Run {
                    walk.clone()
                } else {
                    idle.clone()
                }
            })
        })
        .collect();
    let (graph, indices) = AnimationGraph::from_clips(clips);
    let nodes = std::array::from_fn(|i| indices[i]);
    let config = loading.config.clone();
    let Ok(owner) = player.single() else { return };
    let visual = commands
        .spawn((
            Name::new("Player character"),
            Visual { owner },
            WorldAssetRoot(scene),
            Transform::from_translation(Vec3::from_array(config.foot_offset))
                .with_rotation(Quat::from_rotation_y(config.yaw_degrees.to_radians()))
                .with_scale(Vec3::splat(config.scale)),
            Visibility::default(),
        ))
        .observe(bind)
        .id();
    commands
        .entity(owner)
        .add_child(visual)
        .insert(Locomotion::default());
    commands.insert_resource(Rig {
        config,
        graph: graphs.add(graph),
        nodes,
    });
    // spawned: pending until `bind` sees its scene ready
    crate::shots::CHAR_PENDING.store(true, std::sync::atomic::Ordering::Relaxed);
    commands.remove_resource::<Loading>();
}

fn fallback(commands: &mut Commands, server: &AssetServer, loading: &mut Loading, error: String) {
    error!("Character {}: {error}", loading.config.model);
    if loading.fallback || loading.config.model == BUILTIN {
        crate::ui::toast(format!("Character failed to load: {error}"));
        commands.remove_resource::<Loading>();
    } else {
        crate::ui::toast(format!("Character: {error}; using mannequin"));
        loading.config = CharacterConfig::default();
        loading.gltf = server.load(BUILTIN);
        loading.fallback = true;
    }
}

fn bind(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    children: Query<&Children>,
    visuals: Query<&Visual>,
    mut players: Query<&mut AnimationPlayer>,
    rig: Res<Rig>,
    mut locomotion: Query<&mut Locomotion>,
) {
    crate::shots::CHAR_PENDING.store(false, std::sync::atomic::Ordering::Relaxed);
    let Ok(visual) = visuals.get(ready.entity) else {
        return;
    };
    let mut count = 0;
    for entity in children.iter_descendants(ready.entity) {
        if let Ok(mut player) = players.get_mut(entity) {
            let mut transitions = AnimationTransitions::new();
            transitions
                .play(&mut player, rig.nodes[0], Duration::ZERO)
                .repeat();
            commands.entity(entity).insert((
                AnimationGraphHandle(rig.graph.clone()),
                transitions,
                Animator {
                    owner: visual.owner,
                    state: Motion::Idle,
                    started: false,
                },
            ));
            count += 1;
        }
    }
    if let Ok(mut state) = locomotion.get_mut(visual.owner) {
        state.ready = count > 0;
    }
    if count == 0 {
        error!("Loaded character scene contains no animation player");
    } else {
        info!(
            "Character ready: {} ({} animation player(s))",
            rig.config.model, count
        );
    }
}

fn classify(
    speed: f32,
    grounded: bool,
    wet: bool,
    flying: bool,
    vertical: f32,
    run_threshold: f32,
) -> Motion {
    if flying {
        Motion::Fly
    } else if wet {
        Motion::Swim
    } else if !grounded {
        if vertical > 0.25 {
            Motion::Jump
        } else {
            Motion::Fall
        }
    } else if speed < 0.12 {
        Motion::Idle
    } else if speed >= run_threshold {
        Motion::Run
    } else {
        Motion::Walk
    }
}

fn animate(
    time: Res<Time>,
    rig: Option<Res<Rig>>,
    vw: Res<Vw>,
    water: Res<Wtr>,
    floors: Query<&crate::arch::PieceFloor>,
    session: Res<crate::runtime::Session>,
    mut characters: Query<(&Transform, &Player, &mut Locomotion)>,
    mut players: Query<(
        &mut AnimationPlayer,
        &mut AnimationTransitions,
        &mut Animator,
    )>,
) {
    let Some(rig) = rig else { return };
    let dt = time.delta_secs();
    if session.paused() || dt <= f32::EPSILON {
        return;
    }
    for (transform, body, mut motion) in &mut characters {
        let position = transform.translation;
        let delta = motion
            .previous
            .replace(position)
            .map_or(Vec3::ZERO, |p| position - p);
        // Teleports and editor camera jumps are not a locomotion stride.
        let velocity = if delta.length() < 2.0 {
            delta / dt
        } else {
            Vec3::ZERO
        };
        let speed = velocity.xz().length();
        let center = position + Vec3::Y * player::HALF.y;
        let grounded = player::collides(&vw.0, center - Vec3::Y * 0.08)
            || crate::arch::floor_under(
                floors.iter().flat_map(|f| f.0.iter()),
                center - Vec3::Y * 0.06,
                player::HALF,
            )
            .is_some()
            || (crate::side::on() && crate::sprites::standing(center, player::HALF));
        let wet = water
            .0
            .get((center / crate::voxel::VOXEL).floor().as_ivec3())
            > 60;
        let flying = body.mode != Move::Walk;
        let landed = motion.airborne && grounded && motion.vertical_speed < -2. && !wet && !flying;
        motion.landing = if landed {
            0.16
        } else {
            (motion.landing - dt).max(0.)
        };
        let mut state = classify(speed, grounded, wet, flying, body.vel.y, 7.0);
        if motion.landing > 0. && state == Motion::Idle {
            state = Motion::Land;
        }
        motion.airborne = !grounded && !wet && !flying;
        motion.vertical_speed = body.vel.y;
        motion.speed = speed;
        motion.state = state;
    }
    for (mut player, mut transitions, mut animator) in &mut players {
        let Ok((_, _, motion)) = characters.get(animator.owner) else {
            continue;
        };
        let node = rig.nodes[motion.state as usize];
        if !animator.started || animator.state != motion.state {
            let active = transitions.play(&mut player, node, Duration::from_millis(120));
            if motion.state.looping() {
                active.repeat();
            }
            animator.state = motion.state;
            animator.started = true;
        }
        let rate = match motion.state {
            Motion::Walk => motion.speed / rig.config.walk_speed,
            Motion::Run => motion.speed / rig.config.run_speed,
            _ => 1.,
        };
        if let Some(active) = player.animation_mut(node) {
            active.set_speed(rate.clamp(0.35, 2.5));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resolved_motion_selects_ground_air_and_water_states() {
        assert_eq!(classify(0., true, false, false, 0., 7.), Motion::Idle);
        assert_eq!(classify(5., true, false, false, 0., 7.), Motion::Walk);
        assert_eq!(classify(9., true, false, false, 0., 7.), Motion::Run);
        assert_eq!(classify(5., false, false, false, 3., 7.), Motion::Jump);
        assert_eq!(classify(0., false, false, false, -3., 7.), Motion::Fall);
        assert_eq!(classify(0., false, true, false, -3., 7.), Motion::Swim);
        assert_eq!(classify(0., false, true, true, -3., 7.), Motion::Fly);
    }
    #[test]
    fn character_configuration_rejects_invalid_transforms_and_paths() {
        let mut config = CharacterConfig::default();
        assert!(config.validate().is_ok());
        config.scale = f32::NAN;
        assert!(config.validate().is_err());
        config = CharacterConfig::default();
        config.model = "../outside.glb".into();
        assert!(config.validate().is_err());
        assert!(serde_json::from_str::<CharacterConfig>(r#"{"unknown_setting":true}"#).is_err());
    }
    #[test]
    fn bundled_asset_has_skin_and_all_locomotion_clips() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("assets/characters/mannequin.glb");
        let asset = gltf::Gltf::open(path).unwrap();
        assert_eq!(asset.skins().next().unwrap().joints().count(), 16);
        let names: Vec<_> = asset.animations().filter_map(|a| a.name()).collect();
        for name in CharacterConfig::default().clips {
            assert!(names.contains(&name.as_str()), "missing {name}");
        }
    }
}
