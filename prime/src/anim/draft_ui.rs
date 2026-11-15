//! The Motion Draft panel (F11): write what the body should do in plain words and press Draft. Kimodo drafts it in
//! the background while the editor keeps running; each take comes back judged on our rig by the Crucible, with its
//! score, where the draft lied, and Play / Report / Folder. The panel is thin: it calls anim.draft,
//! anim.draft.status and anim.play, the same calls the AI makes (docs/DRAFT.md).

use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
use bevy_egui::{egui, EguiContexts};
use serde_json::{json, Value};

pub struct DraftUiPlugin;

impl Plugin for DraftUiPlugin {
    fn build(&self, app: &mut App) {
        super::draft::windowed();
        app.init_resource::<DraftDesk>()
            .add_systems(bevy_egui::EguiPrimaryContextPass, desk_ui.run_if(crate::game::engine))
            .add_systems(Update, desk_play);
    }
}

#[derive(Resource)]
pub struct DraftDesk {
    open: bool,
    prompt: String,
    seconds: f32,
    seed: u64,
    takes: u32,
    rig: String,
    rigs: Vec<String>,
    /// an anim.play request for desk_play, which has the world
    play: Option<Value>,
    msg: String,
    report: Option<String>,
}

impl Default for DraftDesk {
    fn default() -> Self {
        let mut rigs: Vec<String> = std::fs::read_dir(super::repo("assets/rigs"))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| e.file_name().to_str().and_then(|n| n.strip_suffix(".rig.json")).map(str::to_string))
            .collect();
        rigs.sort();
        DraftDesk {
            // WP_DRAFT_PANEL=1 opens it at start (tests and captures)
            open: std::env::var_os("WP_DRAFT_PANEL").is_some(),
            prompt: String::new(),
            seconds: 3.0,
            seed: 42,
            takes: 1,
            rig: super::draft::default_rig().unwrap_or_else(|| "kata3_m".into()),
            rigs,
            play: None,
            msg: String::new(),
            report: None,
        }
    }
}

const PASS: egui::Color32 = egui::Color32::from_rgb(110, 180, 100);
const FAIL: egui::Color32 = egui::Color32::from_rgb(220, 130, 60);

fn desk_ui(
    mut ctxs: EguiContexts,
    mut desk: ResMut<DraftDesk>,
    keys: Res<ButtonInput<KeyCode>>,
    tool: Res<crate::state::Tool>,
    cur: Single<&CursorOptions, With<PrimaryWindow>>,
) -> Result {
    let ctx = ctxs.ctx_mut()?.clone();
    if keys.just_pressed(KeyCode::F11) && !ctx.egui_wants_keyboard_input() {
        desk.open = !desk.open;
    }
    if !desk.open || !tool.show_ui || tool.sky_mode || tool.picker {
        return Ok(());
    }
    let locked = cur.grab_mode != CursorGrabMode::None;
    let st = super::draft::desk();
    let d = &mut *desk;
    let (mut open, mut go, mut stop_server) = (true, false, false);
    let (mut play, mut folder): (Option<(String, String)>, Option<String>) = (None, None);
    // below the mode bar on the right; it can be dragged
    let start = egui::pos2(ctx.content_rect().right() - 10.0, 110.0);
    egui::Window::new("Motion Draft")
        .open(&mut open)
        .pivot(egui::Align2::RIGHT_TOP)
        .default_pos(start)
        .default_width(390.0)
        .resizable(true)
        .show(&ctx, |ui| {
            if locked {
                ui.label(egui::RichText::new("Esc frees the mouse to use this panel").weak().size(12.0));
                ui.disable();
            }
            ui.label("What should the body do? Plain words, one or two sentences.");
            let edit = ui.add(
                egui::TextEdit::multiline(&mut d.prompt)
                    .desired_rows(3)
                    .desired_width(f32::INFINITY)
                    .hint_text("a person jumps high into the air and punches upward with the right fist"),
            );
            // Ctrl+Enter in the prompt drafts
            if edit.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter) && i.modifiers.ctrl) && !d.prompt.trim().is_empty() {
                go = true;
            }
            ui.horizontal(|ui| {
                ui.label("seconds");
                ui.add(egui::DragValue::new(&mut d.seconds).range(1.0..=10.0).speed(0.1).max_decimals(1));
                ui.label("seed");
                ui.add(egui::DragValue::new(&mut d.seed).range(0..=999_999));
                if ui.small_button("new").on_hover_text("another seed: another take of the same words").clicked() {
                    d.seed = super::draft::now_ms() % 1_000_000;
                }
                ui.label("takes");
                ui.add(egui::DragValue::new(&mut d.takes).range(1..=4)).on_hover_text("several seeds in a row; play the best");
            });
            let rigs = d.rigs.clone();
            egui::ComboBox::from_label("rig").selected_text(d.rig.clone()).show_ui(ui, |ui| {
                for r in rigs {
                    ui.selectable_value(&mut d.rig, r.clone(), r);
                }
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let draft = egui::Button::new(egui::RichText::new("Draft").size(15.0).strong());
                if ui
                    .add_enabled(!d.prompt.trim().is_empty(), draft.min_size(egui::vec2(110.0, 28.0)))
                    .on_hover_text("Ctrl+Enter in the prompt does the same")
                    .clicked()
                {
                    go = true;
                }
                ui.label(egui::RichText::new(st["server"].as_str().unwrap_or("")).weak().size(12.0));
            });
            ui.horizontal(|ui| {
                if st["server_on"].as_bool() == Some(true)
                    && ui.small_button("free memory").on_hover_text("stop the Kimodo server (about 9 GB); the next draft starts it again").clicked()
                {
                    stop_server = true;
                }
            });
            if !d.msg.is_empty() {
                ui.label(egui::RichText::new(&d.msg).size(12.0));
            }
            ui.separator();
            egui::ScrollArea::vertical().max_height(460.0).show(ui, |ui| {
                let jobs = st["jobs"].as_array().cloned().unwrap_or_default();
                if jobs.is_empty() {
                    ui.label(egui::RichText::new("No drafts yet this session. Every take is judged on the rig and saved to the archive.").weak().size(12.0));
                }
                for j in jobs.iter().rev() {
                    job_row(ui, j, &mut d.report, &mut play, &mut folder);
                }
            });
        });
    if !open {
        d.open = false;
    }
    if go {
        let p = json!({"prompt": d.prompt.trim(), "seconds": d.seconds, "seed": d.seed, "takes": d.takes, "rig": d.rig});
        d.msg = match super::draft::call("draft", &p) {
            Ok(v) => format!("queued {}", v["queued"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(", ")).unwrap_or_default()),
            Err(e) => e,
        };
    }
    if stop_server {
        if let Err(e) = super::draft::call("draft.server", &json!({"stop": true})) {
            d.msg = e;
        }
    }
    if let Some((name, rig)) = play {
        d.play = Some(json!({"clip": format!("crucible_draft_{name}"), "rig": rig, "name": "draft"}));
    }
    if let Some(f) = folder {
        let _ = std::process::Command::new("explorer").arg(f.replace('/', "\\")).spawn();
    }
    Ok(())
}

/// One job: its name and state; when done its score, Play / Report / Folder, and the report when opened
fn job_row(ui: &mut egui::Ui, j: &Value, report: &mut Option<String>, play: &mut Option<(String, String)>, folder: &mut Option<String>) {
    let name = j["name"].as_str().unwrap_or("?").to_string();
    let state = j["state"].as_str().unwrap_or("?");
    let sum = &j["summary"];
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(&name).strong());
        match state {
            "done" => {
                let pass = sum["pass"].as_bool() == Some(true);
                let score = sum["score"].as_f64().map(|s| format!("{s:.0}")).unwrap_or_else(|| "-".into());
                ui.label(egui::RichText::new(format!("{score} {}", if pass { "PASS" } else { "FAIL" })).color(if pass { PASS } else { FAIL }))
                    .on_hover_text("the score on our rig with every lesson in force (the Crucible's locked pass)");
                if let Some(rig) = sum["rig"].as_str() {
                    if ui.small_button("Play").on_hover_text(format!("play it on {rig}, 4 m in front of the camera")).clicked() {
                        *play = Some((name.clone(), rig.to_string()));
                    }
                }
                let shown = report.as_deref() == Some(name.as_str());
                if ui.small_button(if shown { "Hide" } else { "Report" }).clicked() {
                    *report = if shown { None } else { Some(name.clone()) };
                }
                if let Some(a) = j["archived"].as_str() {
                    if ui.small_button("Folder").on_hover_text(a).clicked() {
                        *folder = Some(a.to_string());
                    }
                }
                match j["film"].as_str() {
                    Some("done") => {
                        if let Some(f) = j["film_path"].as_str() {
                            if ui.small_button("Film").on_hover_text("open the film (GIF) of it on the rig").clicked() {
                                *folder = Some(f.to_string());
                            }
                        }
                    }
                    Some("waiting") | Some("rendering") => {
                        ui.label(egui::RichText::new("film...").weak().size(11.0))
                            .on_hover_text("the film (GIF) is made after any drafts waiting behind this one");
                    }
                    Some(f) if f.starts_with("failed") => {
                        ui.label(egui::RichText::new("no film").weak().size(11.0)).on_hover_text(f);
                    }
                    _ => {}
                }
            }
            "failed" => {
                ui.label(egui::RichText::new("failed").color(FAIL));
            }
            s => {
                let since = j["started_ms"].as_u64().or(j["queued_ms"].as_u64()).unwrap_or(0);
                let secs = super::draft::now_ms().saturating_sub(since) / 1000;
                ui.spinner();
                ui.label(format!("{s} {secs} s"));
            }
        }
    });
    let prompt = j["prompt"].as_str().unwrap_or("");
    let short: String = prompt.chars().take(140).collect();
    ui.label(egui::RichText::new(if short.len() < prompt.len() { format!("{short}...") } else { short }).weak().size(11.0));
    if state == "failed" {
        ui.label(egui::RichText::new(j["error"].as_str().unwrap_or("")).size(11.0).color(FAIL));
    }
    if state == "done" && report.as_deref() == Some(name.as_str()) {
        let lines = |ui: &mut egui::Ui, head: &str, v: &Value| {
            let items: Vec<String> = v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default();
            ui.label(egui::RichText::new(head).size(11.0).strong());
            if items.is_empty() {
                ui.label(egui::RichText::new("  none").weak().size(11.0));
            }
            for x in items {
                ui.label(egui::RichText::new(format!("  {x}")).size(11.0));
            }
        };
        lines(ui, "Where the draft lied (on its own body):", &sum["lies"]);
        lines(ui, "Where it fails on our rig:", &sum["fails"]);
        lines(ui, "What our laws caught:", &sum["caught"]);
        ui.label(
            egui::RichText::new(format!(
                "raw pass {} | {} frames | drafted in {} s{}",
                sum["raw_score"],
                sum["frames"],
                sum["seconds_taken"],
                if sum["cached"].as_bool() == Some(true) { " (cached)" } else { "" }
            ))
            .weak()
            .size(11.0),
        );
    }
    ui.add_space(6.0);
}

/// Plays a take the panel asked for, 4 m in front of the camera at standing height below it
fn desk_play(world: &mut World) {
    let Some(mut p) = world.resource_mut::<DraftDesk>().play.take() else {
        return;
    };
    let mut cams = world.query_filtered::<&GlobalTransform, With<Camera3d>>();
    if let Some(g) = cams.iter(world).next().copied() {
        let f = g.forward();
        let flat = Vec3::new(f.x, 0.0, f.z).normalize_or_zero();
        let at = g.translation() + flat * 4.0 - Vec3::Y * 1.6;
        p["pos"] = json!([at.x, at.y, at.z]);
    }
    let msg = match super::play::start(world, &p) {
        Ok(v) => format!("playing {} on {}", p["clip"].as_str().unwrap_or(""), v["rig"].as_str().unwrap_or(p["rig"].as_str().unwrap_or(""))),
        Err(e) => format!("play: {e}"),
    };
    world.resource_mut::<DraftDesk>().msg = msg;
}
