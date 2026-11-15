//! The mode bar: the builder's modes as tabs along the top of the screen (BUILD, TERRAIN,
//! STRUCTURES, ARCHITECTURE, DRESSING, RUIN, GAMEPLAY, SELECT, PAINT), always showing which
//! one is on. Click a tab (Esc frees the mouse) or press Alt+1..9. Each mode comes back to the
//! row last used in it, so after selecting or pasting one click on BUILD is back on the blocks.
//! The active mode's rows sit under it as smaller tabs.

use crate::stamp::Kind;
use crate::state::{Catalogue, Tool};
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
use bevy_egui::{egui, EguiContexts};

pub const MODES: [(&str, &str); 9] = [
    ("BUILD", "blocks: walls, floors, foundations, columns, roofs, stairs"),
    ("TERRAIN", "ground and rock, sculpt brushes, paths and caves, water"),
    ("STRUCTURES", "whole buildings to any size, kits, and your own saved structures"),
    ("ARCHITECTURE", "smart pieces: wall tops, roofs, openings, trims, columns, bridges and stairs"),
    ("DRESSING", "dress buildings and rooms: dressers, props, interiors, cloth, fire, overgrowth"),
    ("RUIN", "break, collapse and weather what is built"),
    ("GAMEPLAY", "level-design markers: checkpoints, enemies, bosses, items, shortcuts"),
    ("SELECT", "the hand: select, move, copy, box, paste - and save your own structures"),
    ("PAINT", "repaint blocks and pieces with any library texture"),
];
pub const SELECT: usize = 7;
pub const PAINT: usize = 8;

/// The mode a catalogue row belongs to.
pub fn mode_of(label: &str, kind: Kind) -> usize {
    match label {
        "1M" | "2M" | "4M" | "2M ROOFS" | "4M ROOFS" => 0,
        "TERRAIN" | "BRUSHES" | "PATHS+CAVES" | "WATER" => 1,
        "STRUCTURES" | "MY STRUCTURES" | "KITS" | "MOUNTAIN KIT" => 2,
        "DRESS" | "PROPS+" | "INTERIOR" | "VILLAGE" | "CLOTH" | "FIRE+LIGHT" | "FIRE" | "SMOKE" | "SCATTER" | "OVERGROWTH" | "GROUNDS" | "DUNGEON" | "PROPS" | "LIGHTS" | "ATMOSPHERE" => 4,
        "RUIN" => 5,
        "MARKERS" => 6,
        "SELECT" => SELECT,
        _ if kind == Kind::Arch => 3,
        _ => 4,
    }
}

/// A mode's rows, its main one first (STRUCTURES before the older kits).
fn rows_of(cat: &Catalogue, m: usize) -> Vec<usize> {
    let mut v: Vec<usize> = (0..cat.0.len()).filter(|&r| row_mode(cat, r) == m).collect();
    v.sort_by_key(|&r| match cat.0[r].label {
        "STRUCTURES" => 0,
        "MY STRUCTURES" => 1,
        "KITS" | "MOUNTAIN KIT" => 2,
        _ => 10,
    });
    v
}

fn row_mode(cat: &Catalogue, r: usize) -> usize {
    let row = &cat.0[r];
    mode_of(row.label, row.entries.first().map(|e| e.kind).unwrap_or(Kind::Build))
}

/// The mode the tool is in now.
pub fn active(tool: &Tool, cat: &Catalogue) -> usize {
    if tool.paint {
        PAINT
    } else if tool.hand {
        SELECT
    } else {
        row_mode(cat, tool.row)
    }
}

/// What a click on a tab (or a sub-tab) asks for.
enum Go {
    Mode(usize),
    Row(usize),
    Hand,
    Entry(usize, usize),
}

#[allow(clippy::too_many_arguments)]
pub fn mode_bar(
    mut ctxs: EguiContexts,
    mut tool: ResMut<Tool>,
    cat: Res<Catalogue>,
    mut ps: ResMut<crate::panel::PanelState>,
    keys: Res<ButtonInput<KeyCode>>,
    cur: Single<&CursorOptions, With<PrimaryWindow>>,
    mut last: Local<[Option<usize>; 9]>,
    ux: Res<crate::ui::Ux>,
    mut placed: Local<Option<Rect>>,
    mut maps: ResMut<crate::maps::Maps>,
) -> Result {
    if !tool.show_ui || tool.sky_mode || tool.picker || cat.0.is_empty() {
        return Ok(());
    }
    let ctx = ctxs.ctx_mut()?.clone();
    let act = active(&tool, &cat);
    if !tool.paint && !tool.hand {
        last[act] = Some(tool.row);
    }
    let mut go: Option<Go> = None;
    let alt = keys.pressed(KeyCode::AltLeft) || keys.pressed(KeyCode::AltRight);
    if alt && !ps.kb {
        let digits = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5, KeyCode::Digit6, KeyCode::Digit7, KeyCode::Digit8, KeyCode::Digit9];
        for (i, k) in digits.iter().enumerate() {
            if keys.just_pressed(*k) {
                go = Some(Go::Mode(i));
            }
        }
    }
    let locked = cur.grab_mode != CursorGrabMode::None;
    let gold = egui::Color32::from_rgb(214, 170, 74);
    let select_row = cat.0.iter().position(|r| r.label == "SELECT");
    // top centre, clear of everything else up there (the status line, the tools panel, the
    // materials or texture box): slid aside, or else down below what is in the way; a narrow
    // window gets smaller tabs
    let wide = if ux.screen.x > 1.0 { ux.screen.x } else { 1600.0 };
    let fs = if wide < 1500.0 { 12.5 } else { 15.0 };
    let size = placed.map_or(Vec2::new(720.0, 64.0), |r| r.size());
    let mut pos = Vec2::new((wide - size.x) * 0.5, 6.0);
    let mine = *placed;
    let others: Vec<Rect> = ux.boxes.iter().map(|b| b.1).filter(|r| mine.is_none_or(|m| (m.min - r.min).length() > 2.0 || (m.max - r.max).length() > 2.0)).filter(|r| r.min.y < 140.0).collect();
    for _ in 0..4 {
        let me = Rect::from_corners(pos, pos + size);
        let Some(o) = others.iter().find(|o| !o.intersect(me).is_empty() && o.intersect(me).size().min_element() > 0.5) else { break };
        let right = o.center().x > wide * 0.5;
        let slid = if right { o.min.x - 8.0 - size.x } else { o.max.x + 8.0 };
        if slid >= 4.0 && slid + size.x <= wide - 4.0 && others.iter().all(|q| q.intersect(Rect::from_corners(Vec2::new(slid, pos.y), Vec2::new(slid, pos.y) + size)).is_empty()) {
            pos.x = slid;
        } else {
            pos.y = o.max.y + 4.0;
        }
    }
    let shown = egui::Area::new(egui::Id::new("modebar")).fixed_pos(egui::pos2(pos.x, pos.y)).show(&ctx, |ui| {
        egui::Frame::new().fill(egui::Color32::from_rgba_unmultiplied(16, 16, 18, 220)).corner_radius(6.0).inner_margin(egui::Margin::symmetric(8, 6)).show(ui, |ui| {
            ui.horizontal(|ui| {
                // the map: open another, or make a new one from a biome
                let mt = egui::RichText::new("MAPS").size(fs).strong().color(egui::Color32::from_rgb(235, 205, 140));
                let tip = format!("this map: {} ({})
open another map, or make a new one from any biome", maps.current.name, maps.current.biome_name());
                if ui.add(egui::Button::new(mt).fill(egui::Color32::from_rgb(58, 44, 22)).min_size(egui::vec2(0.0, fs + 12.0))).on_hover_text(tip).clicked() {
                    maps.toggle();
                }
                ui.separator();
                for (i, (name, help)) in MODES.iter().enumerate() {
                    let on = i == act;
                    let text = egui::RichText::new(*name).size(fs).strong().color(if on { egui::Color32::from_gray(12) } else { egui::Color32::from_gray(225) });
                    let b = egui::Button::new(text).fill(if on { gold } else { egui::Color32::from_gray(46) }).min_size(egui::vec2(0.0, fs + 12.0));
                    if ui.add(b).on_hover_text(format!("{help}   (Alt+{})", i + 1)).clicked() {
                        go = Some(Go::Mode(i));
                    }
                }
            });
            // the active mode's rows (SELECT: the hand, the box select and paste)
            ui.horizontal_wrapped(|ui| {
                ui.set_max_width(1180.0);
                let small = |s: &str| egui::RichText::new(s.to_string()).size(12.5);
                match act {
                    SELECT => {
                        if ui.selectable_label(tool.hand, small("Hand (V): select, move, box")).clicked() {
                            go = Some(Go::Hand);
                        }
                        if let Some(r) = select_row {
                            for (c, e) in cat.0[r].entries.iter().enumerate() {
                                let on = !tool.hand && tool.row == r && tool.col[r] == c;
                                let label = e.name.split(" (").next().unwrap_or(e.name);
                                if ui.selectable_label(on, small(label)).on_hover_text(e.name).clicked() {
                                    go = Some(Go::Entry(r, c));
                                }
                            }
                        }
                    }
                    PAINT => {
                        ui.label(small("click paints | Shift+click fills | Alt+click picks | wheel: texture"));
                    }
                    _ => {
                        for r in rows_of(&cat, act) {
                            let on = !tool.hand && r == tool.row;
                            if ui.selectable_label(on, small(cat.0[r].label)).on_hover_text(crate::stamp::row_help(cat.0[r].label)).clicked() {
                                go = Some(Go::Row(r));
                            }
                        }
                    }
                }
            });
            if locked {
                ui.label(egui::RichText::new("Esc frees the mouse to click a tab, or press Alt+1..9").size(11.0).color(egui::Color32::from_gray(150)));
            }
        });
    });
    let r = shown.response.rect;
    let rr = Rect::new(r.min.x, r.min.y, r.max.x, r.max.y);
    *placed = Some(rr);
    ps.rects.push(rr);
    match go {
        Some(Go::Mode(m)) => {
            tool.picker = false;
            match m {
                PAINT => {
                    tool.paint = true;
                    tool.hand = false;
                    tool.tex_seeded = true;
                    crate::ui::toast("PAINT: click or drag to paint, Shift+click fills, wheel picks the texture");
                }
                SELECT => {
                    tool.paint = false;
                    tool.hand = true;
                    crate::ui::toast("SELECT: the hand - click selects, drag moves, drag on blocks boxes, double-click a building picks all of it");
                }
                _ => {
                    let rows = rows_of(&cat, m);
                    if let Some(&first) = rows.first() {
                        tool.paint = false;
                        tool.hand = false;
                        tool.row = last[m].filter(|r| rows.contains(r)).unwrap_or(first);
                        crate::ui::toast(format!("{}: {}", MODES[m].0, cat.0[tool.row].label));
                    }
                }
            }
        }
        Some(Go::Row(r)) => {
            tool.row = r;
            tool.hand = false;
            tool.paint = false;
            tool.picker = false;
        }
        Some(Go::Hand) => {
            tool.hand = true;
            tool.paint = false;
        }
        Some(Go::Entry(r, c)) => {
            tool.row = r;
            tool.col[r] = c;
            tool.hand = false;
            tool.paint = false;
        }
        None => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every catalogue row lands in a mode, and every mode but PAINT has rows (SELECT has the
    /// SELECT row besides the hand).
    #[test]
    fn every_row_has_a_mode_and_every_mode_rows() {
        let rows = crate::stamp::catalogue();
        let mut seen = [0usize; 9];
        for r in &rows {
            let m = mode_of(r.label, r.entries.first().map(|e| e.kind).unwrap_or(Kind::Build));
            assert!(m < 9);
            seen[m] += 1;
        }
        for (m, n) in seen.iter().enumerate() {
            if m != PAINT {
                assert!(*n > 0, "mode {} has no rows", MODES[m].0);
            }
        }
        assert_eq!(seen[0], 5, "BUILD rows");
    }
}
