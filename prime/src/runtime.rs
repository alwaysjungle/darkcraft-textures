//! Explicit editor/play boundary. Playtest never writes the authored level.
//! F4 enters/exits, Escape pauses, and --play starts a saved map directly.
use crate::state::{CamRig, Ghost, Pawn, Player, Tool};
use bevy::{
    prelude::*,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};
use bevy_egui::{EguiContexts, egui};

#[derive(Resource, Default)]
pub struct Session {
    playing: bool,
    paused: bool,
    request: Option<bool>,
    editor: Option<EditorSnapshot>,
}

struct EditorSnapshot {
    transform: Transform,
    mode: crate::player::Move,
    yaw: f32,
    rig: (f32, f32, f32),
    flags: (bool, bool, bool, bool, bool, bool),
    hidden: Vec<(Entity, Visibility)>,
}

impl Session {
    pub fn playing(&self) -> bool {
        self.playing
    }
    pub fn paused(&self) -> bool {
        self.paused
    }
    /// Asks for play (true) or the editor (false) next frame, as F4 does (serve.rs play.*).
    pub fn request(&mut self, play: bool) {
        self.request = Some(play);
    }
}

pub fn editing(session: Res<Session>) -> bool {
    !session.playing && !crate::game::is_game()
}

pub struct RuntimePlugin;
impl Plugin for RuntimePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Session {
            request: std::env::args().any(|a| a == "--play").then_some(true),
            ..default()
        })
        .add_systems(Update, controls.before(crate::read_wheel))
        .add_systems(
            PostUpdate,
            hide_loaded_helpers
                .before(bevy::camera::visibility::VisibilitySystems::VisibilityPropagate),
        )
        .add_systems(bevy_egui::EguiPrimaryContextPass, play_ui.run_if(crate::game::engine));
    }
}

/// A --play launch may load saved markers after the mode transition. Hide them
/// before visibility propagation and remember their editor state for F4.
fn hide_loaded_helpers(
    mut session: ResMut<Session>,
    mut helpers: Query<
        (Entity, &mut Visibility),
        Or<(
            With<Ghost>,
            With<crate::arch::ArchGhost>,
            With<crate::arch::BadGhostTag>,
            With<crate::markers::Marker>,
            With<Pawn>,
        )>,
    >,
) {
    if crate::game::is_game() {
        // a game never shows the editor's helpers (markers, ghosts, pawns)
        for (_, mut visibility) in &mut helpers {
            if *visibility != Visibility::Hidden {
                *visibility = Visibility::Hidden;
            }
        }
        return;
    }
    if !session.playing {
        return;
    }
    let Some(editor) = session.editor.as_mut() else {
        return;
    };
    for (entity, mut visibility) in &mut helpers {
        if *visibility != Visibility::Hidden {
            if !editor.hidden.iter().any(|(e, _)| *e == entity) {
                editor.hidden.push((entity, *visibility));
            }
            *visibility = Visibility::Hidden;
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn controls(
    mut session: ResMut<Session>,
    keys: Res<ButtonInput<KeyCode>>,
    mut tool: ResMut<Tool>,
    mut ps: ResMut<crate::panel::PanelState>,
    mut players: Query<(&mut Transform, &mut Player)>,
    mut cameras: Query<&mut CamRig>,
    mut cur: Single<&mut CursorOptions, With<PrimaryWindow>>,
    win: Single<&Window, With<PrimaryWindow>>,
    mut clock: ResMut<Time<Virtual>>,
    mut arch: ResMut<crate::arch::ArchTool>,
    mut hidden: Query<
        (Entity, &mut Visibility),
        Or<(
            With<Ghost>,
            With<crate::arch::ArchGhost>,
            With<crate::arch::BadGhostTag>,
            With<crate::markers::Marker>,
            With<Pawn>,
        )>,
    >,
) {
    if keys.just_pressed(KeyCode::F4) && !crate::game::is_game() && !ps.kb && (win.focused || crate::script::active()) {
        session.request = Some(!session.playing);
    }
    if let Some(playing) = session.request.take() {
        if playing == session.playing {
            return;
        }
        let (Ok((mut transform, mut player)), Ok(mut rig)) =
            (players.single_mut(), cameras.single_mut())
        else {
            return;
        };
        if playing {
            if tool.drag.is_some()
                || tool.stroke.is_some()
                || tool.pushing.is_some()
                || tool.area_move
                || arch.drag.is_some()
                || arch.moving.is_some()
                || arch.rotating.is_some()
            {
                crate::ui::toast("Finish or cancel the current edit before entering Play");
                return;
            }
            let snapshot = EditorSnapshot {
                transform: *transform,
                mode: player.mode,
                yaw: player.body_yaw,
                rig: (rig.yaw, rig.pitch, rig.dist),
                flags: (
                    tool.pointer,
                    tool.show_ui,
                    tool.first_person,
                    tool.map_mode,
                    tool.sky_mode,
                    tool.picker,
                ),
                hidden: hidden
                    .iter_mut()
                    .map(|(e, mut v)| {
                        let previous = *v;
                        *v = Visibility::Hidden;
                        (e, previous)
                    })
                    .collect(),
            };
            session.editor = Some(snapshot);
            player.mode = crate::player::Move::Walk;
            player.vel = Vec3::ZERO;
            tool.pointer = false;
            tool.show_ui = false;
            tool.first_person = false;
            tool.map_mode = false;
            tool.sky_mode = false;
            tool.picker = false;
            tool.aim = None;
            ps.kb = false;
            ps.rects.clear();
            arch.selected = None;
            rig.dist = 4.5;
            rig.pitch = -0.12;
            cur.grab_mode = CursorGrabMode::Locked;
            cur.visible = false;
            info!("Play mode entered");
        } else if let Some(snapshot) = session.editor.take() {
            *transform = snapshot.transform;
            player.mode = snapshot.mode;
            player.body_yaw = snapshot.yaw;
            player.vel = Vec3::ZERO;
            (rig.yaw, rig.pitch, rig.dist) = snapshot.rig;
            (
                tool.pointer,
                tool.show_ui,
                tool.first_person,
                tool.map_mode,
                tool.sky_mode,
                tool.picker,
            ) = snapshot.flags;
            for (entity, previous) in snapshot.hidden {
                if let Ok((_, mut v)) = hidden.get_mut(entity) {
                    *v = previous;
                }
            }
            cur.grab_mode = CursorGrabMode::None;
            cur.visible = true;
            ps.kb = false;
            info!("Editor mode restored");
        }
        session.playing = playing;
        session.paused = false;
        clock.unpause();
    }
    if session.playing
        && (keys.just_pressed(KeyCode::Escape) || !win.focused && !crate::script::active())
    {
        pause(&mut session, &mut clock, &mut cur);
    }
    if session.playing
        && session.paused
        && keys.just_pressed(KeyCode::Enter)
        && !crate::game::is_game()
        && (win.focused || crate::script::active())
    {
        resume(&mut session, &mut clock, &mut cur);
    }
}

pub(crate) fn pause(session: &mut Session, clock: &mut Time<Virtual>, cursor: &mut CursorOptions) {
    session.paused = true;
    clock.pause();
    cursor.grab_mode = CursorGrabMode::None;
    cursor.visible = true;
}

pub(crate) fn resume(session: &mut Session, clock: &mut Time<Virtual>, cursor: &mut CursorOptions) {
    session.paused = false;
    clock.unpause();
    cursor.grab_mode = CursorGrabMode::Locked;
    cursor.visible = false;
}

fn play_ui(
    mut ctxs: EguiContexts,
    mut session: ResMut<Session>,
    mut clock: ResMut<Time<Virtual>>,
    mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>,
) -> Result {
    if !session.playing {
        return Ok(());
    }
    let ctx = ctxs.ctx_mut()?;
    egui::Area::new("play_controls".into())
        .anchor(egui::Align2::LEFT_BOTTOM, egui::vec2(18., -18.))
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(egui::Color32::from_black_alpha(170))
                .inner_margin(10.)
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(
                            "PLAY  |  WASD move   Shift run   Space jump   Esc pause   F4 editor",
                        )
                        .color(egui::Color32::WHITE),
                    );
                });
        });
    if session.paused {
        egui::Window::new("Paused")
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                if ui.button("Resume  (Enter)").clicked() {
                    resume(&mut session, &mut clock, &mut cursor);
                }
                if ui.button("Return to editor  (F4)").clicked() {
                    session.request = Some(false);
                }
            });
    }
    Ok(())
}
