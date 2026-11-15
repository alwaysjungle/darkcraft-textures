//! Tools panel (after EverAfter's editor), one collapsible window on the left:
//! - Browser: search every catalogue entry, right-click to favourite, recent picks
//!   (favourites and recents persist in worlds/editor_prefs.txt)
//! - Changes: every undo step newest-first with its label, a note for an AI fix pass and a
//!   done tick; "go" flies the player there, "undo to" rolls back to just before a step
//! - the active brush's radius / strength, and an export of the notes plus a screenshot.
//! - ARCH: a selected or held piece's actions pinned at the top; everything under them
//!   scrolls when the window is shorter than the panel (the Changes list starts closed).
//! Esc frees the mouse to use it; clicking the world grabs the mouse again.

use crate::state::*;
use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
use bevy_egui::{egui, EguiContexts};

const PREFS: &str = "worlds/editor_prefs.txt";

#[derive(Resource, Default)]
pub struct PanelState {
    /// screen rects (logical px) the panel covers: a click there doesn't grab the mouse
    pub rects: Vec<Rect>,
    /// a text box has the keyboard: hotkeys and WASD stand down
    pub kb: bool,
    pub selected: Option<u32>,
    /// requests the builder carries out next frame
    pub go: Option<Vec3>,
    pub undo_to: Option<u32>,
    pub search: String,
    pub favs: Vec<String>,
    pub recent: Vec<String>,
    prefs_loaded: bool,
}

impl PanelState {
    pub fn over(&self, p: Option<Vec2>) -> bool {
        p.is_some_and(|p| self.rects.iter().any(|r| r.contains(p)))
    }

    fn load_prefs(&mut self) {
        self.prefs_loaded = true;
        let Ok(txt) = std::fs::read_to_string(PREFS) else { return };
        for line in txt.lines() {
            match line.split_once('\t') {
                Some(("fav", k)) => self.favs.push(k.to_string()),
                Some(("recent", k)) => self.recent.push(k.to_string()),
                _ => {}
            }
        }
    }

    fn save_prefs(&self) {
        let mut s = String::new();
        for f in &self.favs {
            s.push_str(&format!("fav\t{f}\n"));
        }
        for r in &self.recent {
            s.push_str(&format!("recent\t{r}\n"));
        }
        let _ = std::fs::create_dir_all("worlds");
        let _ = std::fs::write(PREFS, s);
    }
}

/// Stable key of a catalogue entry (names repeat across sizes, so the label goes in too).
fn key(row: &crate::stamp::Row, e: &crate::stamp::Entry) -> String {
    format!("{}/{}/{}", row.label, e.name, e.short)
}

fn find(cat: &Catalogue, k: &str) -> Option<(usize, usize)> {
    cat.0.iter().enumerate().find_map(|(r, row)| row.entries.iter().position(|e| key(row, e) == k).map(|c| (r, c)))
}

/// Numbers new undo steps (in push order) and names the ones a tool pushed bare.
pub fn number_steps(mut hist: ResMut<History>) {
    let mut next = hist.next_id;
    for st in hist.undo.iter_mut().filter(|s| s.id == 0) {
        next += 1;
        st.id = next;
        if st.label.is_empty() {
            st.label = "Edit".into();
        }
    }
    hist.next_id = next;
}

/// Writes the notes (and a screenshot of the current view) to notes/ for an AI pass.
fn export_notes(hist: &History, commands: &mut Commands) -> String {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let mut md = format!("# World Planner notes for an AI fix pass (export {t})\n\nView: notes/view_{t}.png\n\n| # | change | status | where (x, y, z m) | note |\n|---|---|---|---|---|\n");
    for st in &hist.undo {
        if st.note.is_empty() && !st.done {
            continue;
        }
        let c = st.center().map(|c| format!("{:.0}, {:.0}, {:.0}", c.x, c.y, c.z)).unwrap_or_default();
        md.push_str(&format!("| {} | {} | {} | {} | {} |\n", st.id, st.label, if st.done { "done" } else { "open" }, c, st.note.replace('|', "/").replace('\n', " ")));
    }
    if std::fs::create_dir_all("notes").is_err() {
        return "could not create notes/".into();
    }
    let path = format!("notes/ai_notes_{t}.md");
    match std::fs::write(&path, md) {
        Ok(()) => {
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("notes/view_{t}.png")));
            format!("exported {path} + view_{t}.png")
        }
        Err(e) => format!("export failed: {e}"),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn panel(
    mut ctxs: EguiContexts,
    mut ps: ResMut<PanelState>,
    mut hist: ResMut<History>,
    mut tool: ResMut<Tool>,
    cat: Res<Catalogue>,
    mut ruin: ResMut<crate::ruin_bridge::RuinTool>,
    cur: Single<&CursorOptions, With<PrimaryWindow>>,
    mut arch_tool: ResMut<crate::arch::ArchTool>,
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut thumbs: Local<crate::thumbs::ThumbCache>,
) -> Result {
    let ctx = ctxs.ctx_mut()?.clone();
    if !ps.prefs_loaded {
        ps.load_prefs();
    }
    ps.rects.clear();
    ps.kb = ctx.egui_wants_keyboard_input();
    if !tool.show_ui || tool.sky_mode || tool.picker {
        return Ok(());
    }
    let locked = cur.grab_mode != CursorGrabMode::None;
    let (mut pick, mut go, mut undo_to, mut export) = (None, None, None, false);
    let (mut pick_entry, mut fav_toggle): (Option<(usize, usize)>, Option<String>) = (None, None);
    let sel = ps.selected;
    let cur_key = cat.0.get(tool.row).and_then(|row| row.entries.get(tool.col[tool.row]).map(|e| key(row, e)));
    let shown = egui::Window::new("Tools")
        .anchor(egui::Align2::LEFT_TOP, egui::vec2(10.0, 40.0))
        // wide enough for the five selection buttons and five browser tiles a row
        .default_width(372.0)
        .collapsible(true)
        .resizable(false)
        .show(&ctx, |ui| {
            if locked {
                ui.label(egui::RichText::new("Esc frees the mouse to use this panel").weak().size(12.0));
                ui.disable();
            }
            let e = tool.entry(&cat);
            let arch_on = e.kind == crate::stamp::Kind::Arch;
            // the selected (or held) ARCH piece's actions sit at the top, outside the scroll: they
            // show as soon as E picks a piece, however long the rest of the panel is
            if arch_on {
                if let Some((sp, _, _)) = arch_tool.selected.clone() {
                    ui.group(|ui| {
                        ui.label(egui::RichText::new(format!("SELECTED PIECE   {}", sp.def)).strong()).on_hover_text("picked with E (the yellow box); E on the sky deselects");
                        // a little inspector: the piece's own settings beside the tool's (Apply
                        // copies the tool's onto the piece; a changed value is highlighted)
                        let d = sp.def();
                        let mat_of = |m: u8| crate::arch::layer_name(d.mats[(m as usize) % d.mats.len()]).to_string();
                        let (tm, tr, ts, ty) = (arch_tool.mat, arch_tool.ruin, arch_tool.scale, arch_tool.yaw);
                        egui::Grid::new("sel_inspector").num_columns(3).spacing([16.0, 2.0]).show(ui, |ui| {
                            ui.label("");
                            ui.label(egui::RichText::new("piece").weak());
                            ui.label(egui::RichText::new("tool (Apply sets)").weak());
                            ui.end_row();
                            for (k, a, b) in [
                                ("material", mat_of(sp.mat), mat_of(tm)),
                                ("ruin", format!("{:.0}%", sp.ruin * 100.0), format!("{:.0}%", tr * 100.0)),
                                ("size", format!("{:.0}%", sp.scale * 100.0), format!("{:.0}%", ts * 100.0)),
                                ("turn", format!("{:.0} deg", sp.yaw.to_degrees()), format!("{:.0} deg", ty.to_degrees())),
                            ] {
                                ui.label(k);
                                ui.label(&a);
                                let b = if a == b { egui::RichText::new(b).weak() } else { egui::RichText::new(b).color(egui::Color32::from_rgb(230, 190, 110)) };
                                ui.label(b);
                                ui.end_row();
                            }
                        });
                        // wrapped: six buttons on one row would widen the panel into the prompt
                        ui.horizontal_wrapped(|ui| {
                            if ui.button("Apply to selected").on_hover_text("material, ruin, size, turn and vary from the tool settings below").clicked() {
                                if let Some(m) = crate::arch::apply_selected(&mut arch_tool, &mut hist, &mut commands) {
                                    tool.msg = crate::ui::toasted(m);
                                }
                            }
                            // Move / Duplicate pick the piece up: it follows the aim until LMB puts it down
                            if ui.button("Move").on_hover_text("G: pick it up - it follows the aim until LMB puts it down (RMB / Esc puts it back)").clicked() {
                                if let Some(m) = crate::arch::start_move(&mut arch_tool, &mut commands, false) {
                                    tool.msg = crate::ui::toasted(m);
                                }
                            }
                            if ui.button("Duplicate").on_hover_text("Ctrl+D: a copy follows the aim until LMB puts it down").clicked() {
                                if let Some(m) = crate::arch::start_move(&mut arch_tool, &mut commands, true) {
                                    tool.msg = crate::ui::toasted(m);
                                }
                            }
                            if ui.button("Rotate").on_hover_text("Q: SketchUp-style - LMB the centre, LMB the reference arm, sweep, LMB puts it down (or type an angle + Enter)").clicked() {
                                if let Some(m) = crate::arch::start_rotate(&mut arch_tool) {
                                    tool.msg = crate::ui::toasted(m);
                                }
                            }
                            if ui.button("Remove").on_hover_text("Del: remove it (Y brings it back)").clicked() {
                                if let Some(m) = crate::arch::remove_selected(&mut arch_tool, &mut hist, &mut commands) {
                                    tool.msg = crate::ui::toasted(m);
                                }
                            }
                            if ui.button("Deselect").on_hover_text("E on the sky does the same").clicked() {
                                arch_tool.selected = None;
                            }
                        });
                        ui.label(egui::RichText::new("G move | Q rotate | R / Shift+R turn 15 / 90 deg | Ctrl+D duplicate | Del remove").weak().size(12.0));
                    });
                }
                if let Some((name, copy)) = arch_tool.rotating.as_ref().map(|r| (r.sel.0.def, r.copy)) {
                    ui.group(|ui| {
                        ui.label(egui::RichText::new(format!("Rotating {name}{}", if copy { " (a copy)" } else { "" })).strong());
                        ui.label(egui::RichText::new("LMB centre (Q: its own) | LMB reference arm | sweep, LMB put down | type an angle + Enter | Shift free | Ctrl copy | after a copy: x4 or /4 + Enter").weak().size(12.0));
                        if ui.button("Cancel rotate").on_hover_text("RMB, Esc or Y do the same: the piece goes back").clicked() {
                            if let Some(m) = crate::arch::cancel_rotate(&mut arch_tool, &mut commands) {
                                tool.msg = crate::ui::toasted(m);
                            }
                        }
                    });
                }
                if let Some((dup, name)) = arch_tool.moving.as_ref().map(|g| (g.dup, g.piece.def)) {
                    ui.group(|ui| {
                        ui.label(egui::RichText::new(format!("{} {name}", if dup { "Placing a copy of" } else { "Moving" })).strong());
                        ui.label(egui::RichText::new("LMB put down | RMB / Esc / Y cancel | R / Shift+R / wheel turn | Shift: free move (runs)").weak().size(12.0));
                        if ui.button("Cancel move").on_hover_text("RMB, Esc or Y do the same: the piece goes back").clicked() {
                            if let Some(m) = crate::arch::cancel_move(&mut arch_tool, &mut commands) {
                                tool.msg = crate::ui::toasted(m);
                            }
                        }
                    });
                }
            }
            // the rest scrolls when the window is shorter than the panel (1600 x 900 with a big
            // row and a long history). min_scrolled_height: a window only grows to last frame's
            // content and a scroll area only fills what it's offered, so without it neither grows
            let room = (ctx.content_rect().bottom() - ui.cursor().top() - 16.0).max(160.0);
            egui::ScrollArea::vertical().id_salt("tools_panel").max_height(room).min_scrolled_height(room).show(ui, |ui| {
                egui::CollapsingHeader::new("Browser").default_open(false).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("search");
                        ui.add(egui::TextEdit::singleline(&mut ps.search).hint_text("wall, stair, crypt, raise...").desired_width(190.0)).on_hover_text("type part of a name: every tool and piece that matches is listed");
                    });
                    let label = |k: &str| k.split('/').nth(1).unwrap_or(k).to_string();
                    for (title, list) in [("Favourites (right-click to remove)", &ps.favs), ("Recent", &ps.recent)] {
                        if list.is_empty() {
                            continue;
                        }
                        ui.label(egui::RichText::new(title).weak());
                        ui.horizontal_wrapped(|ui| {
                            for k in list.iter() {
                                let r = ui.selectable_label(cur_key.as_deref() == Some(k.as_str()), label(k)).on_hover_text("click to use it, right-click to favourite / unfavourite");
                                if r.clicked() {
                                    pick_entry = find(&cat, k);
                                }
                                if r.secondary_clicked() {
                                    fav_toggle = Some(k.clone());
                                }
                            }
                        });
                    }
                    let q = ps.search.trim().to_lowercase();
                    if !q.is_empty() {
                        egui::ScrollArea::vertical().id_salt("browse").max_height(220.0).show(ui, |ui| {
                            for (r, row) in cat.0.iter().enumerate() {
                                for (c, en) in row.entries.iter().enumerate() {
                                    if !(en.name.to_lowercase().contains(&q) || row.label.to_lowercase().contains(&q)) {
                                        continue;
                                    }
                                    let k = key(row, en);
                                    let star = if ps.favs.contains(&k) { "* " } else { "" };
                                    let resp = ui.selectable_label(cur_key.as_deref() == Some(k.as_str()), format!("{star}{}  ({} {})", en.name, row.label.to_lowercase(), en.short)).on_hover_text("click to use, right-click to favourite");
                                    if resp.clicked() {
                                        pick_entry = Some((r, c));
                                    }
                                    if resp.secondary_clicked() {
                                        fav_toggle = Some(k);
                                    }
                                }
                            }
                        });
                    }
                })
                .header_response
                .on_hover_text("search every tool and piece; favourites (right-click) and recent picks");
                crate::ruin_area::panel_ui(ui, &mut ruin, &mut tool, &cat);
                // closed by default and capped to a few rows: the history grows all session
                egui::CollapsingHeader::new(format!("Changes ({} | {} undone)", hist.undo.len(), hist.redo.len())).default_open(false).show(ui, |ui| {
                    if let Some(st) = sel.and_then(|id| hist.undo.iter_mut().find(|s| s.id == id)) {
                        ui.group(|ui| {
                            ui.label(egui::RichText::new(format!("#{} {}", st.id, st.label)).strong());
                            ui.add(egui::TextEdit::multiline(&mut st.note).hint_text("Note for the AI, e.g. 'collapsed chapel, more rubble, candles'").desired_rows(3).desired_width(f32::INFINITY));
                            ui.checkbox(&mut st.done, "Refined (done)").on_hover_text("tick when the AI pass (or you) has refined this change");
                        });
                    }
                    egui::ScrollArea::vertical().id_salt("changes").max_height(150.0).show(ui, |ui| {
                        for st in hist.undo.iter().rev() {
                            ui.horizontal(|ui| {
                                let dot = if st.done { "v" } else if st.note.is_empty() { "-" } else { "*" };
                                let tip = if st.note.is_empty() { "(no note)" } else { st.note.as_str() };
                                if ui.selectable_label(sel == Some(st.id), format!("{dot} #{} {}", st.id, st.label)).on_hover_text(tip).clicked() {
                                    pick = Some(st.id);
                                }
                                if ui.small_button("go").on_hover_text("fly there").clicked() {
                                    go = st.center();
                                }
                                if ui.small_button("undo to").on_hover_text("undo this and everything after it").clicked() {
                                    undo_to = Some(st.id);
                                }
                            });
                        }
                    });
                    if ui.button("Export notes for AI").on_hover_text("notes/ai_notes_<time>.md + a screenshot").clicked() {
                        export = true;
                    }
                })
                .header_response
                .on_hover_text("every undo step, newest first: a note for an AI fix pass, fly there, or undo back to it");
                ui.separator();
                ui.label(egui::RichText::new(format!("TOOL SETTINGS   {}", e.name)).strong()).on_hover_text("the settings the next placement uses");
                if e.kind == crate::stamp::Kind::Brush {
                    ui.add(egui::Slider::new(&mut tool.brush_r, 0.5..=8.0).text("radius m")).on_hover_text("the brush ball's radius (wheel)");
                    ui.add(egui::Slider::new(&mut tool.brush_s, 0.05..=1.0).text("strength")).on_hover_text("how much each tick moves (Alt+wheel)");
                }
                if e.kind == crate::stamp::Kind::Kit && crate::rockkit::is_module(e.name) {
                    if let Some(rc) = crate::thumbs::rock_grid(ui, &mut thumbs, &mut ctxs, &mut images, &cat, tool.row, e.name) {
                        pick_entry = Some(rc);
                    }
                } else if e.kind == crate::stamp::Kind::Kit {
                    ui.checkbox(&mut arch_tool.auto_dress, "auto-dress kits (details, rooms, furniture)").on_hover_text("a placed kit gets its details, rooms and furniture in the same undo step");
                }
                if arch_on {
                    if let Some(rc) = crate::thumbs::arch_grid(ui, &mut thumbs, &mut ctxs, &mut images, &cat, tool.row, &tool.col, &arch_tool.recent) {
                        pick_entry = Some(rc);
                    }
                    if let Some(d) = crate::arch::def(e.name) {
                        let at = &mut *arch_tool;
                        let cur_m = (at.mat as usize) % d.mats.len();
                        egui::ComboBox::from_label("material")
                            .selected_text(crate::arch::layer_name(d.mats[cur_m]))
                            .show_ui(ui, |ui| {
                                for (i, l) in d.mats.iter().enumerate() {
                                    if ui.selectable_label(i == cur_m, crate::arch::layer_name(*l)).clicked() {
                                        at.mat = i as u8;
                                    }
                                }
                            })
                            .response
                            .on_hover_text("this piece's materials (Ctrl+wheel)");
                        ui.add(egui::Slider::new(&mut at.ruin, 0.0..=1.0).text("ruin")).on_hover_text("broken edges, missing stones (the , and . keys: 10% less / more)");
                        ui.add(egui::Slider::new(&mut at.scale, 0.5..=2.5).text("size")).on_hover_text("scale of the next piece (Alt+wheel)");
                        ui.horizontal(|ui| {
                            ui.add(egui::Slider::new(&mut at.yaw, -3.1416..=3.1416).text("turn")).on_hover_text("turn of the next piece (wheel or R: 15 deg, Shift+R: 90 deg)");
                            if ui.button("vary").on_hover_text("T: a new random look (the piece's seed)").clicked() {
                                at.seed = at.seed.wrapping_mul(747796405).wrapping_add(2891336453) | 1;
                            }
                        });
                    }
                }
                ui.label(egui::RichText::new("F2 quick start and all keys  |  Esc frees the mouse  |  F1 hides the UI").weak().size(12.0));
            });
        });
    if let Some(r) = shown {
        let rr = r.response.rect;
        ps.rects.push(Rect::new(rr.min.x, rr.min.y, rr.max.x, rr.max.y));
    }
    if pick.is_some() {
        ps.selected = pick;
    }
    ps.go = go.or(ps.go.take());
    if undo_to.is_some() {
        // a held ARCH piece goes back first (its original is despawned while held, and the steps
        // undone may hold it); the selection is dropped, as the steps may remove its piece
        if let Some(m) = crate::arch::cancel_move(&mut arch_tool, &mut commands) {
            tool.msg = crate::ui::toasted(m);
        }
        if let Some(m) = crate::arch::cancel_rotate(&mut arch_tool, &mut commands) {
            tool.msg = crate::ui::toasted(m);
        }
        arch_tool.selected = None;
    }
    ps.undo_to = undo_to.or(ps.undo_to.take());
    if let Some((r, c)) = pick_entry {
        tool.row = r;
        tool.col[r] = c;
        tool.hand = false;
        let k = key(&cat.0[r], &cat.0[r].entries[c]);
        ps.recent.retain(|x| *x != k);
        ps.recent.insert(0, k);
        ps.recent.truncate(10);
        ps.save_prefs();
    }
    if let Some(k) = fav_toggle {
        if let Some(i) = ps.favs.iter().position(|x| *x == k) {
            ps.favs.remove(i);
        } else {
            ps.favs.push(k);
        }
        ps.save_prefs();
    }
    if export {
        tool.msg = crate::ui::toasted(export_notes(&hist, &mut commands));
    }
    Ok(())
}
