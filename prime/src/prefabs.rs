//! The builder's own structures (the MY STRUCTURES row): a building is saved only when you ask.
//! With the hand, double-click a building to pick all of it (every connected building block
//! and the pieces on it, no ground), or box an area; Ctrl+S names it and saves it to
//! `prefabs/`, and it joins the MY STRUCTURES row, placed like a kit (R turns, M mirrors, it
//! settles on the ground with a footing). Ctrl+Del twice takes one off the row; its files go
//! to `prefabs/.trash` (nothing is ever deleted).

use crate::arch::Piece;
use crate::blueprint::Blueprint;
use crate::stamp::{Entry, Kind, Shape};
use crate::state::Catalogue;
use crate::voxel::{family, Family, World};
use bevy::prelude::*;
use bevy_egui::{egui, EguiContexts};
use std::collections::HashSet;

pub const DIR: &str = "prefabs";
pub const ROW: &str = "MY STRUCTURES";
/// the row's only entry while nothing is saved: picking it says how
pub const HOWTO: &str = "How to save a structure";
pub const HOWTO_MSG: &str = "MY STRUCTURES: take the hand (V), double-click a building to pick all of it (or drag a box), then Ctrl+S and name it - it appears here";

#[derive(Resource, Default)]
pub struct Prefabs {
    /// a save waiting for its name: the blueprint, its pieces (relative to its box), the name
    pub naming: Option<(Blueprint, Vec<Piece>, String)>,
    focused: bool,
    /// the hand's last click (time, voxel): another soon after on the same spot is a double-click
    pub last_click: Option<(f64, IVec3)>,
    /// what a double-click picked: its box (voxels) and the blueprint of just its blocks
    pub picked: Option<((IVec3, IVec3), Blueprint)>,
    /// a removal waiting for its second Ctrl+Del: (name, when)
    pub confirm: Option<(String, f64)>,
    /// catalogue changes the sync applies: names saved, names taken off
    pub add: Vec<String>,
    pub remove: Vec<String>,
}

fn stem(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_alphanumeric() || " -_()".contains(c) { c } else { '_' }).collect();
    let s = s.trim().to_string();
    if s.is_empty() { "structure".into() } else { s }
}

pub fn path(name: &str) -> String {
    format!("{DIR}/{}.wbp", stem(name))
}

/// The saved structures' names, sorted.
pub fn list() -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(DIR)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .filter_map(|e| {
                    let p = e.path();
                    (p.extension().and_then(|x| x.to_str()) == Some("wbp")).then(|| p.file_stem().and_then(|s| s.to_str()).map(|s| s.to_string())).flatten()
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort_by_key(|s| s.to_lowercase());
    v
}

/// A free name like "My Structure 3".
pub fn next_name() -> String {
    let have: HashSet<String> = list().into_iter().map(|s| s.to_lowercase()).collect();
    (1..).map(|n| format!("My Structure {n}")).find(|n| !have.contains(&n.to_lowercase())).unwrap_or_default()
}

pub fn exists(name: &str) -> bool {
    std::path::Path::new(&path(name)).exists()
}

pub fn save(name: &str, bp: &Blueprint, arch: &[Piece]) -> std::io::Result<String> {
    let p = path(name);
    let mut bp = bp.clone();
    bp.name = name.to_string();
    bp.save(&p)?;
    std::fs::write(format!("{p}.arch.txt"), crate::arch::save_text(arch.iter()))?;
    Ok(p)
}

pub fn load(name: &str) -> Option<(Blueprint, Vec<Piece>)> {
    let p = path(name);
    let bp = Blueprint::load(&p).ok()?;
    let arch = std::fs::read_to_string(format!("{p}.arch.txt")).map(|t| t.lines().filter_map(crate::arch::parse_line).collect()).unwrap_or_default();
    Some((bp, arch))
}

/// Moves a saved structure's files into `prefabs/.trash` (a free name there).
pub fn trash(name: &str) -> std::io::Result<()> {
    let p = path(name);
    let dir = format!("{DIR}/.trash");
    std::fs::create_dir_all(&dir)?;
    let base = stem(name);
    let dest = (0..).map(|k| if k == 0 { format!("{dir}/{base}.wbp") } else { format!("{dir}/{base} ({k}).wbp") }).find(|d| !std::path::Path::new(d).exists()).unwrap_or_default();
    std::fs::rename(&p, &dest)?;
    let _ = std::fs::rename(format!("{p}.arch.txt"), format!("{dest}.arch.txt"));
    Ok(())
}

/// The structure under `hit`: every building block 6-connected to it (up to `cap`) as a
/// blueprint of just those blocks (ground and anything not joined to it left out), its
/// foundation courses trimmed so it stands where its walls start; with its box (voxels).
pub fn pick(w: &World, hit: IVec3, cap: usize) -> Option<((IVec3, IVec3), Blueprint)> {
    let building = |p: IVec3| {
        let v = w.get(p);
        v.solid() && family(v.mat) == Family::Building
    };
    if !building(hit) {
        return None;
    }
    let mut seen: HashSet<IVec3> = HashSet::new();
    let mut stack = vec![hit];
    seen.insert(hit);
    let (mut lo, mut hi) = (hit, hit);
    while let Some(p) = stack.pop() {
        if seen.len() > cap {
            return None;
        }
        lo = lo.min(p);
        hi = hi.max(p);
        for d in [IVec3::X, IVec3::NEG_X, IVec3::Y, IVec3::NEG_Y, IVec3::Z, IVec3::NEG_Z] {
            let q = p + d;
            if !seen.contains(&q) && building(q) {
                seen.insert(q);
                stack.push(q);
            }
        }
    }
    // the base: the lowest course that covers at least half the widest of the low courses
    let layers = (hi.y - lo.y + 1).min(16);
    let mut count = vec![0usize; layers as usize];
    for p in &seen {
        let k = p.y - lo.y;
        if k < layers {
            count[k as usize] += 1;
        }
    }
    let most = count.iter().copied().max().unwrap_or(0);
    let base = lo.y + count.iter().position(|c| *c * 2 >= most).unwrap_or(0) as i32;
    let lo = IVec3::new(lo.x, base, lo.z);
    let mut bp = Blueprint::new("structure", hi - lo + IVec3::ONE, false);
    for p in &seen {
        if p.y >= base {
            bp.set(*p - lo, w.get(*p));
        }
    }
    Some(((lo, hi), bp))
}

/// The blueprint `bp` (box low corner `lo`) placed in a bigger box `lo2..=hi2`.
pub fn grow(bp: &Blueprint, lo: IVec3, lo2: IVec3, hi2: IVec3) -> Blueprint {
    let mut out = Blueprint::new(&bp.name, hi2 - lo2 + IVec3::ONE, bp.carve);
    let o = lo - lo2;
    for z in 0..bp.dims.z {
        for y in 0..bp.dims.y {
            for x in 0..bp.dims.x {
                let v = bp.get(IVec3::new(x, y, z));
                if v.solid() {
                    out.set(IVec3::new(x, y, z) + o, v);
                }
            }
        }
    }
    out
}

fn entry(name: &str) -> Entry {
    let name: &'static str = Box::leak(name.to_string().into_boxed_str());
    let short: &'static str = Box::leak(name.chars().take(9).collect::<String>().into_boxed_str());
    Entry { name, short, shape: Shape::Cube, size: 1, kind: Kind::Prefab }
}

fn howto() -> Entry {
    Entry { name: HOWTO, short: "How to", shape: Shape::Cube, size: 1, kind: Kind::Prefab }
}

/// The row's entries: the saved structures, or the how-to while there are none.
pub fn entries() -> Vec<Entry> {
    let names = list();
    if names.is_empty() {
        return vec![howto()];
    }
    names.iter().map(|n| entry(n)).collect()
}

/// The naming prompt (Enter saves, Esc cancels), and the MY STRUCTURES row kept in step
/// with what is saved or taken off.
pub fn naming_ui(mut ctxs: EguiContexts, mut pf: ResMut<Prefabs>, mut cat: ResMut<Catalogue>, mut tool: ResMut<crate::state::Tool>, mut ps: ResMut<crate::panel::PanelState>, keys: Res<ButtonInput<KeyCode>>) -> Result {
    if let Some(r) = cat.0.iter().position(|r| r.label == ROW) {
        for n in std::mem::take(&mut pf.add) {
            let row = &mut cat.0[r];
            row.entries.retain(|e| e.name != HOWTO && e.name != n);
            row.entries.push(entry(&n));
            row.entries.sort_by_key(|e| e.name.to_lowercase());
            tool.row = r;
            tool.col[r] = row.entries.iter().position(|e| e.name == n).unwrap_or(0);
            tool.hand = false;
        }
        for n in std::mem::take(&mut pf.remove) {
            let row = &mut cat.0[r];
            row.entries.retain(|e| e.name != n);
            if row.entries.is_empty() {
                row.entries.push(howto());
            }
            tool.col[r] = tool.col[r].min(row.entries.len() - 1);
        }
    }
    if pf.naming.is_none() {
        pf.focused = false;
        return Ok(());
    }
    let ctx = ctxs.ctx_mut()?.clone();
    let (mut save, mut cancel) = (false, false);
    let first = !pf.focused;
    pf.focused = true;
    let Some((bp, arch, name)) = pf.naming.as_mut() else { return Ok(()) };
    let (dims, pieces) = (bp.dims, arch.len());
    let shown = egui::Window::new("Save as your own structure")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, -90.0))
        .show(&ctx, |ui| {
            let m = dims.as_vec3() * crate::voxel::VOXEL;
            ui.label(format!("{:.1} x {:.1} x {:.1} m, {pieces} pieces. It joins the MY STRUCTURES row.", m.x, m.z, m.y));
            let r = ui.add(egui::TextEdit::singleline(name).desired_width(280.0).hint_text("a name"));
            if first {
                r.request_focus();
            }
            if exists(name) {
                ui.colored_label(egui::Color32::from_rgb(230, 170, 70), "a structure of that name exists: Save replaces it");
            }
            ui.horizontal(|ui| {
                save |= ui.button("Save  (Enter)").clicked();
                cancel |= ui.button("Cancel  (Esc)").clicked();
            });
        });
    if let Some(w) = &shown {
        let r = w.response.rect;
        ps.rects.push(Rect::new(r.min.x, r.min.y, r.max.x, r.max.y));
    }
    ps.kb = true;
    save |= ctx.input(|i| i.key_pressed(egui::Key::Enter)) || (!first && (keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::NumpadEnter)));
    cancel |= ctx.input(|i| i.key_pressed(egui::Key::Escape)) || keys.just_pressed(KeyCode::Escape);
    if cancel {
        pf.naming = None;
        tool.msg = "not saved".into();
    } else if save {
        let (bp, arch, name) = pf.naming.take().unwrap();
        let name = name.trim().to_string();
        let name = if name.is_empty() { next_name() } else { name };
        match save_files(&name, &bp, &arch) {
            Ok(p) => {
                crate::ui::toast(format!("Saved \"{name}\" - it is in the MY STRUCTURES row"));
                tool.msg = format!("saved \"{name}\" ({p}): pick it in MY STRUCTURES to place it (R turns, M mirrors)");
                pf.add.push(stem(&name));
            }
            Err(e) => tool.msg = format!("save failed: {e}"),
        }
    }
    Ok(())
}

fn save_files(name: &str, bp: &Blueprint, arch: &[Piece]) -> std::io::Result<String> {
    save(name, bp, arch)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_make_safe_file_stems() {
        assert_eq!(stem("Gate: West/Main"), "Gate_ West_Main");
        assert_eq!(stem("   "), "structure");
        assert_eq!(path("Round Keep (ruin)"), "prefabs/Round Keep (ruin).wbp");
    }

    #[test]
    fn grow_keeps_the_blocks_in_place() {
        let mut bp = Blueprint::new("t", IVec3::new(2, 2, 2), false);
        bp.fill(IVec3::ZERO, IVec3::ONE, 11);
        let g = grow(&bp, IVec3::new(10, 5, 10), IVec3::new(9, 5, 8), IVec3::new(12, 9, 12));
        assert_eq!(g.dims, IVec3::new(4, 5, 5));
        assert!(g.get(IVec3::new(1, 0, 2)).solid() && g.get(IVec3::new(2, 1, 3)).solid());
        assert!(!g.get(IVec3::new(0, 0, 0)).solid());
    }
}
