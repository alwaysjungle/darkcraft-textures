//! Builder UI: status line, crosshair, key prompts, material column, hotbar, shape catalogue,
//! and the guidance layer (ux2):
//! - the prompt above the hotbar: the one primary action (what LMB / RMB / E do now, on what)
//!   plus the active tool's live readout;
//! - a placement failure's reason under the crosshair, which turns red;
//! - toasts by the top of the screen for news (undo / redo, saves, builds, picks): `toast()`
//!   queues one, and any `tool.msg` change that isn't a per-frame readout (`live()`) is one;
//! - the help box lists only the keys of the current tool and state;
//! - the quick-start card: shown on the first interactive run (dismissal is remembered in
//!   `quickstart_seen.txt` next to the exe), F2 reopens it.

use crate::stamp::Kind;
use crate::state::*;
use crate::voxel;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use std::sync::Mutex;

const MAX_COLS: usize = 10;
const PANEL: Color = Color::srgba(0.06, 0.06, 0.07, 0.72);
const TILE: Color = Color::srgba(0.12, 0.12, 0.13, 0.85);
const TILE_ROW: Color = Color::srgba(0.20, 0.19, 0.17, 0.90);
const ACCENT: Color = Color::srgb(0.78, 0.66, 0.42);
const EDGE: Color = Color::srgba(0.35, 0.33, 0.30, 0.9);
const TEXT: Color = Color::srgb(0.86, 0.84, 0.79);
const DIM: Color = Color::srgb(0.55, 0.53, 0.50);
const BAD: Color = Color::srgb(1.0, 0.36, 0.30);
const SLOTS: usize = 4;
const TOASTS_MAX: usize = 3;

#[derive(Component)]
pub struct Status;
#[derive(Component)]
pub struct PickerRoot;
#[derive(Component)]
pub struct PickTile(usize, usize);
#[derive(Component)]
pub struct PickRow(usize);
#[derive(Component)]
pub struct HotSlot(usize);
#[derive(Component)]
pub struct HotText(usize);
#[derive(Component)]
pub struct HotLabel;
#[derive(Component)]
pub struct MatSlot(usize);
#[derive(Component)]
pub struct MatSwatch(usize);
#[derive(Component)]
pub struct MatText(usize);
/// Paint mode's palette swatch for texture library layer `.0` (its row: swatch + name).
#[derive(Component)]
pub struct TexCell(pub usize);
/// The inference label by the cursor (snap.rs): "Endpoint", "On Red Axis", ...
#[derive(Component)]
pub struct SnapLabel;

/// The palette swatches on screen this frame (layer, logical px box): clicks and `cursor tex`.
static TEX_CELLS: Mutex<Vec<(usize, Rect)>> = Mutex::new(Vec::new());

/// The centre of palette swatch `i` on screen, while the palette shows.
pub fn tex_cell_center(i: usize) -> Option<Vec2> {
    TEX_CELLS.lock().ok()?.iter().find(|c| c.0 == i).map(|c| c.1.center())
}
/// Texts the guidance layer rewrites each frame.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum UxText {
    Key(usize),
    Act(usize),
    Info,
    Why,
    HelpHead,
    HelpTool,
    HelpAll,
    Toast(usize),
    /// the Tab picker's line: the highlighted shape and what its row holds
    PickDesc,
}
/// Nodes the guidance layer shows, hides or tints.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum UxNode {
    Prompt,
    Slot(usize),
    Why,
    Cross,
    Toast(usize),
    Intro,
}
/// A screen box that must stay on screen and clear of the others (the script's `ui_overlap`).
#[derive(Component)]
pub struct UiBox(pub &'static str);

/// The per-frame readout of the active tool (set through `live`): never a toast.
static LIVE: Mutex<String> = Mutex::new(String::new());
/// Toasts queued by `toast` since the guidance layer last ran.
static QUEUE: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Marks a per-frame status message (brush readout, drag size, the arch tool's aim line): it
/// shows in the prompt's readout and never becomes a toast. Returns it for `tool.msg`.
pub fn live(s: String) -> String {
    if let Ok(mut l) = LIVE.lock() {
        if *l != s {
            l.clone_from(&s);
        }
    }
    s
}

/// Queues a short-lived message by the top of the screen. A toast queued in a frame also
/// stands for that frame's `tool.msg` change (no second toast for the long text).
pub fn toast(s: impl Into<String>) {
    if let Ok(mut q) = QUEUE.lock() {
        q.push(s.into());
    }
}

/// `toast`s a message and hands it back (for `tool.msg = toasted(m)`).
pub fn toasted(s: String) -> String {
    toast(s.clone());
    s
}

/// Toasts, the quick-start card and this frame's screen boxes.
#[derive(Resource, Default)]
pub struct Ux {
    /// shown toasts: (text, seconds left)
    pub toasts: Vec<(String, f32)>,
    /// every toast so far, newest last (capped): the script's `expect toast ~`
    pub log: Vec<String>,
    seen: String,
    /// the quick-start card is open
    pub intro: bool,
    intro_init: bool,
    /// visible screen boxes (logical px) this frame, and the window size
    pub boxes: Vec<(&'static str, Rect)>,
    pub screen: Vec2,
    /// this frame's guidance text (prompt, reason, Tab picker line): the script's `expect ui ~`
    pub shown: String,
}

impl Ux {
    fn push(&mut self, s: &str) {
        let s = short(s);
        if s.is_empty() || self.toasts.last().is_some_and(|t| t.0 == s && t.1 > 1.0) {
            return;
        }
        let secs = (2.4 + s.len() as f32 * 0.025).min(4.5);
        self.toasts.push((s.clone(), secs));
        if self.toasts.len() > TOASTS_MAX {
            self.toasts.remove(0);
        }
        self.log.push(s);
        if self.log.len() > 32 {
            self.log.remove(0);
        }
    }

    /// Pairs of screen boxes that overlap (the quick-start card is meant to cover the rest).
    pub fn overlaps(&self) -> Vec<String> {
        let mut out = Vec::new();
        for (i, a) in self.boxes.iter().enumerate() {
            for b in &self.boxes[i + 1..] {
                let o = a.1.intersect(b.1);
                if a.0 != "intro" && b.0 != "intro" && !o.is_empty() && o.size().min_element() > 0.5 {
                    out.push(format!("{} x {}", a.0, b.0));
                }
            }
        }
        out
    }

    /// Screen boxes that reach past the window's edge.
    pub fn offscreen(&self) -> Vec<String> {
        let win = Rect::from_corners(Vec2::ZERO, self.screen);
        self.boxes
            .iter()
            .filter(|(_, r)| r.min.x < win.min.x - 0.5 || r.min.y < win.min.y - 0.5 || r.max.x > win.max.x + 0.5 || r.max.y > win.max.y + 0.5)
            .map(|(n, r)| format!("{n} {:.0},{:.0}..{:.0},{:.0}", r.min.x, r.min.y, r.max.x, r.max.y))
            .collect()
    }
}

/// A toast's text: the news part of a status message (before its key list), capitalised.
fn short(m: &str) -> String {
    let mut s = m.split(" | ").next().unwrap_or(m).trim().to_string();
    if s.len() > 60 {
        if let Some(i) = s.find(": ").filter(|i| (5..44).contains(i)) {
            s.truncate(i);
        }
    }
    if s.chars().count() > 90 {
        s = s.chars().take(87).collect::<String>() + "...";
    }
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => s,
    }
}

/// Not a capture run: the quick-start card may show and its dismissal is remembered.
fn interactive() -> bool {
    !std::env::args().any(|a| matches!(a.as_str(), "--shots" | "--script" | "--export" | "--thumbs"))
}

fn intro_file() -> Option<std::path::PathBuf> {
    std::env::current_exe().ok()?.parent().map(|d| d.join("quickstart_seen.txt"))
}

const INTRO: &str = "  Tab           the catalogue: every tool, row by row (1-0 picks on the bar)
  LMB / RMB     build / remove: the prompt above the bar says what, on what
  Drag          stretch one piece (walls, windows and doors grow up their plane)
  Wheel         next shape   (Ctrl+wheel material, R rotate)
  E             select a placed architecture piece: G move, Q rotate, Del remove
  Y / Shift+Y   undo / redo (a toast says what)
  Esc           free the mouse for the Tools panel; click the world to grab it
  F / N         walk-fly / noclip        F5 / F9   save / load the level

  More: Z first person   O map view   K sky studio   H / Shift+H pawn   F1 hide UI";

type Rows = &'static [(&'static str, &'static str)];

/// Help rows for the current tool and state: (heading, rows).
fn help_rows(kind: Kind, at: &crate::arch::ArchTool) -> (&'static str, Rows) {
    use Kind::*;
    match kind {
        Arch if at.rotating.is_some() => (
            "ROTATING A PIECE",
            &[
                ("LMB", "centre, arm, then put down"),
                ("Q", "use the piece's own centre"),
                ("0-9 Enter", "type an angle"),
                ("Shift", "free angle (no 15 deg snap)"),
                ("Ctrl", "rotate a copy instead"),
                ("RMB / Esc / Y", "cancel"),
            ],
        ),
        Arch if at.moving.is_some() => (
            "HOLDING A PIECE",
            &[
                ("LMB", "put it down"),
                ("RMB / Esc / Y", "put it back"),
                ("R / Shift+R", "turn 15 / 90 deg"),
                ("Wheel", "turn 15 deg"),
                ("Shift", "free move (runs)"),
                ("Del", "remove it"),
            ],
        ),
        Arch if at.selected.is_some() => (
            "SELECTED PIECE (yellow box)",
            &[
                ("G", "move it"),
                ("Q", "rotate round a centre"),
                ("R / Shift+R", "turn 15 / 90 deg"),
                ("Ctrl+D", "duplicate"),
                ("Del", "remove"),
                ("E", "select another (sky: none)"),
                ("LMB", "still places a new piece"),
            ],
        ),
        Arch if crate::arch::drag_moves() => (
            "ARCHITECTURE PIECE",
            &[
                ("LMB", "place (runs: drag)"),
                ("Drag a piece", "move it, let go to drop"),
                ("RMB", "remove the outlined piece"),
                ("E", "select the outlined piece"),
                ("R / Wheel", "turn 15 deg (Shift+R 90)"),
                ("Ctrl+Wheel", "material"),
                ("Alt+Wheel", "size"),
                (", / .", "less / more ruin"),
                ("T", "vary (a new random look)"),
            ],
        ),
        Arch => (
            "ARCHITECTURE PIECE",
            &[
                ("LMB", "place (runs: drag)"),
                ("RMB", "remove the outlined piece"),
                ("E", "select the outlined piece"),
                ("R / Wheel", "turn 15 deg (Shift+R 90)"),
                ("Ctrl+Wheel", "material"),
                ("Alt+Wheel", "size"),
                (", / .", "less / more ruin"),
                ("T", "vary (a new random look)"),
            ],
        ),
        Build | Roof | Terrain => (
            "VOXEL STAMP",
            &[
                ("LMB / drag", "build (drag stretches it)"),
                ("RMB / drag", "remove"),
                ("Shift+drag", "raise blocks upward"),
                ("Wheel", "next shape in the row"),
                ("Ctrl+Wheel", "material"),
                ("R", "rotate the stamp 90 deg"),
                ("Q+Wheel", "push it forward / back"),
                ("X", "snap to its own grid"),
                ("P", "paint mode (recolour)"),
            ],
        ),
        Brush => ("SCULPT BRUSH", &[("LMB hold", "apply"), ("RMB hold", "the opposite"), ("Wheel", "radius"), ("Alt+Wheel", "strength"), ("Ctrl+Wheel", "material")]),
        Ruin => ("RUIN BRUSH", &[("LMB", "apply"), ("RMB", "clean"), ("Wheel", "radius"), ("Ctrl+Wheel", "strength")]),
        Prop => ("PROP", &[("LMB", "place"), ("RMB", "remove the nearest"), ("R", "turn the next one 90 deg"), ("Wheel", "next prop")]),
        Light | Marker => ("PLACE", &[("LMB", "place"), ("RMB", "remove the nearest"), ("Wheel", "next kind")]),
        Kit => ("KIT", &[("LMB", "place the kit"), ("R", "rotate 90 deg"), ("Wheel", "next kit")]),
        Prefab => ("YOUR STRUCTURE", &[("LMB", "place it"), ("R", "rotate 90 deg"), ("M", "mirror"), ("Ctrl+Del x2", "take it off the row")]),
        Gen => ("STRUCTURE", &[("LMB drag", "a footprint: let go to build"), ("LMB", "build at the size shown"), ("[ / ]", "height (Shift: 2 m steps)"), ("B", "next style"), ("T", "new details"), ("R / M", "turn 90 deg / mirror"), ("RMB", "cancel the drag")]),
        Paste => ("PASTE", &[("LMB", "paste the clipboard"), ("R", "rotate 90 deg"), ("M", "mirror"), ("[ / ]", "saved blueprints"), ("Q+Wheel", "push it forward / back"), ("Wheel", "back to Select")]),
        Select => ("SELECT A BOX", &[("LMB", "a corner, then the other"), ("RMB", "drop the box"), ("Ctrl+C / X", "copy / cut"), ("Del", "clear the box"), ("Ctrl+S", "save as a blueprint"), ("Wheel", "on to Paste")]),
        Path => ("PATH", &[("LMB", "start, then each point"), ("RMB", "stop"), ("Q+Wheel", "deeper"), ("Wheel", "next path / cave")]),
        Water => ("WATER", &[("LMB", "pour (Drain: drain)"), ("RMB", "drain"), ("Wheel", "next water tool")]),
        Fog => ("FOG ZONE", &[("LMB", "place"), ("Wheel", "zone size"), ("Ctrl+Wheel", "zone height")]),
    }
}

/// The hand's prompt line (V / Esc).
pub const HAND_LINE: &str = "HAND: click select (Shift adds) | drag move (Ctrl: copy) | drag blocks: box | double-click a building: all of it | P push/pull";
/// the hand's line while it holds a box of blocks
pub const BOX_LINE: &str = "BOX: G move | Ctrl+D copy | R / Shift+R turn 90 | M mirror | T scale | Del delete (bare ground: clear the site; Shift+Del: a site anyway) | Ctrl+S save as your own";

fn pieces_n(n: usize) -> String {
    if n == 1 { "1 piece".into() } else { format!("{n} pieces") }
}

const HAND_ROWS: Rows = &[
    ("LMB", "select (Shift: add / remove)"),
    ("Drag a piece", "move the selection"),
    ("Ctrl (let go)", "a copy, not a move"),
    ("x5 / /5 Enter", "array, after a copy"),
    ("Drag blocks", "box-select them"),
    ("Box: G ^D Del", "move / copy / delete"),
    ("Box: R M T", "turn 90 / mirror / scale"),
    ("Piece: G Q R", "move / rotate / turn"),
    ("P", "push / pull a block face"),
];

const PUSH_ROWS: Rows = &[
    ("LMB drag", "push / pull the face"),
    ("Click, click", "start, then set it"),
    ("0-9 . Enter", "type a distance (m)"),
    ("-", "the other way"),
    ("RMB / Esc", "cancel"),
    ("P / Esc", "back to the hand"),
];

const PAINT_ROWS: Rows = &[
    ("LMB / drag", "paint blocks (the stamp's box)"),
    ("Shift+LMB", "fill the connected blocks"),
    ("LMB on a piece", "paint that piece"),
    ("Shift+LMB piece", "the selection / its kind"),
    ("Alt+LMB", "pick the texture under it"),
    ("Wheel / [ ]", "next texture (or click one)"),
    ("Esc / P", "free the mouse / leave"),
];

const HELP_ALL: Rows = &[("Tab / 1-0", "catalogue / bar slot"), ("Y / Ctrl+Z", "undo (+ Shift: redo)"), ("V / Esc", "hand: select and move"), ("MMB drag", "orbit (+Shift pan)"), ("F2", "quick start + all keys")];

fn rows_text(rows: &[(&str, &str)]) -> String {
    rows.iter().map(|(k, v)| format!("{k:>13}  {v}")).collect::<Vec<_>>().join("\n")
}

/// The prompt for the current tool and state: actions (key, what), the failure reason, and
/// the readout line.
fn prompt(e: &crate::stamp::Entry, tool: &Tool, at: &crate::arch::ArchTool, clip: &crate::state::Clip, fresh: bool, live: &str, mname: &str) -> (Vec<(&'static str, String)>, String, String) {
    let mut a: Vec<(&'static str, String)> = Vec::new();
    let mut why = String::new();
    let mut info = live.to_string();
    let h = &at.hint;
    // paint mode (P without the hand): the pick and its keys (texpaint.rs); a drag keeps its own
    if tool.paint && !tool.hand && tool.drag.is_none() {
        let tn = crate::textures::name(tool.tex);
        a.extend([("LMB / drag", format!("Paint {tn}")), ("Shift+LMB", "Fill / all of a kind".to_string()), ("Alt+LMB", "Pick a texture".into())]);
        if info.is_empty() {
            info = format!("PAINT {tn}: click or drag on blocks, click a piece | wheel or [ ] the next texture | P leaves");
        }
        return (a, why, info);
    }
    // the HAND: select and move, never build (a held or turning piece shows the ARCH prompt)
    if tool.hand && at.moving.is_none() && at.rotating.is_none() {
        // three short slots: the prompt row stays clear of the Tools panel at 1600 x 900
        if let Some((f, typed)) = &tool.scaling {
            a.extend([("HAND", "Scaling the box".to_string()), ("Enter", format!("Scale x{f:.2}")), ("RMB", "Cancel".into())]);
            let t = if typed.is_empty() { String::new() } else { format!(" [{typed}]") };
            return (a, String::new(), format!("SCALE x{f:.2}{t}: type a factor, + / - double / halve, T x2 / x0.5"));
        }
        // P: Push/Pull a block face (the distance live, a typed one in brackets)
        if tool.push {
            a.extend([("HAND", "Push/Pull".to_string()), ("Drag", "Out / in".into()), ("P", "The hand".into())]);
            let line = match &tool.pushing {
                Some(pp) => {
                    let t = if pp.typed.is_empty() { String::new() } else { format!(" [{}]", pp.typed) };
                    format!("PUSH/PULL {:+.1} m{t}: {} faces - type a distance + Enter, RMB / Esc cancel", pp.dist() as f32 * crate::voxel::VOXEL, pp.faces.len())
                }
                None => "PUSH/PULL: press on a block face and drag it out or in | P / Esc: the hand".to_string(),
            };
            return (a, String::new(), line);
        }
        a.push(("HAND", "V builds".into()));
        if clip.sel_a.is_some() {
            a.push(("Release", "Box the blocks".into()));
        } else if let Some(n) = h.hover.filter(|_| fresh) {
            a.extend([("LMB", format!("Select {n}")), ("Drag", "Move it".into())]);
        } else if clip.sel.is_some() {
            a.extend([("G", "Move the box".to_string()), ("Del", "Delete".into())]);
        } else if at.selected.is_some() {
            a.extend([("G / Q / R", "Move / turn".to_string()), ("Del", "Remove".into())]);
        } else {
            a.push(("Drag", "Box-select blocks".into()));
        }
        // while a box is drawn the line is its live size
        let n = at.selected.is_some() as usize + at.multi.len();
        let arr = at.arr.as_ref().map(|x| x.typed.as_str()).or(tool.arr.as_ref().map(|x| x.typed.as_str()));
        let line = if clip.sel_a.is_some() && !live.is_empty() {
            live.to_string()
        } else if let Some(t) = arr {
            format!("COPY PLACED: x5 + Enter = 5 copies in all, /5 = 5 evenly up to it [{t}] | click: done")
        } else if clip.sel.is_some() && at.boxed > 0 {
            format!("BOX, {} selected: G move | Ctrl+D copy | R turn 90 | M mirror | T scale | Del", pieces_n(at.boxed))
        } else if clip.sel.is_some() {
            BOX_LINE.to_string()
        } else if n > 1 {
            format!("{n} pieces selected: drag one, all move (Ctrl: copy) | R turn | Ctrl+D copy | Del remove")
        } else {
            HAND_LINE.to_string()
        };
        return (a, String::new(), line);
    }
    match if tool.hand { Kind::Arch } else { e.kind } {
        Kind::Arch if !fresh => {
            why = "out of reach - aim at the ground, a floor or a wall".into();
            info.clear();
        }
        Kind::Arch => {
            info = h.info.clone();
            why = h.why.clone();
            if !h.lmb.is_empty() {
                a.push(("LMB", h.lmb.clone()));
            }
            if !h.rmb.is_empty() {
                a.push(("RMB", h.rmb.clone()));
            }
            // the outlined piece: RMB removes it, E selects it (one slot, so the prompt stays
            // clear of the Tools panel and the help box; G / Q / Del are in the help box)
            let idle = at.moving.is_none() && at.rotating.is_none();
            if let Some(n) = h.hover.filter(|_| idle) {
                a.retain(|x| x.0 != "RMB");
                a.push(("RMB / E", format!("Remove / select {n}")));
                if crate::arch::drag_moves() {
                    a.push(("Drag", format!("Move {n}")));
                }
            }
            if a.is_empty() && why.is_empty() {
                a.push(("LMB", live.split(" | ").next().unwrap_or("").to_string()));
                info.clear();
            }
        }
        Kind::Build | Kind::Roof | Kind::Terrain => match &tool.drag {
            Some(d) if d.remove => a.extend([("Release", "Remove the box".to_string()), ("LMB", "Cancel".into())]),
            Some(_) => a.extend([("Release", format!("Build {}", e.name)), ("RMB", "Cancel".into())]),
            None if tool.paint => a.extend([("LMB", format!("Paint {mname}")), ("RMB", "Remove".into())]),
            None => a.extend([("LMB", format!("Build {}", e.name)), ("Drag", "stretch it".into()), ("RMB", "Remove".into())]),
        },
        Kind::Brush => a.extend([("LMB hold", e.name.to_string()), ("RMB hold", "the opposite".into())]),
        Kind::Ruin => a.extend([("LMB", format!("Apply {}", e.name)), ("RMB", "Clean".into())]),
        Kind::Prop | Kind::Light | Kind::Marker => a.extend([("LMB", format!("Place {}", e.name)), ("RMB", "Remove the nearest".into())]),
        Kind::Kit => a.extend([("LMB", format!("Place {}", e.name)), ("R", "Rotate 90 deg".into())]),
        Kind::Prefab => a.extend([("LMB", format!("Place {}", e.name)), ("R", "Rotate 90 deg".into())]),
        Kind::Gen => a.extend([("LMB drag", format!("Build {}", e.name)), ("[ ]", "Height".into()), ("B", "Style".into())]),
        // Paste and Select say what the clipboard holds and which corner comes next
        Kind::Paste => match clip.bp.as_ref() {
            None => {
                why = "the clipboard is empty - copy a box with Select (Ctrl+C) or load a blueprint with [ ]".into();
                a.push(("[ / ]", "Load a saved blueprint".into()));
                info = "Paste puts down what Select copied (Ctrl+C), or a saved blueprint".into();
            }
            Some(bp) => {
                let d = bp.rotated_dims(tool.rot).as_vec3() * crate::voxel::VOXEL;
                let m = if clip.mirror { "Unmirror" } else { "Mirror" };
                a.extend([("LMB", format!("Paste {}", bp.name)), ("R", "Turn 90 deg".into()), ("M", m.into()), ("[ / ]", "Saved blueprints".into())]);
                info = format!("clipboard: {} {:.1}x{:.1}x{:.1} m, {} details | turned {} deg{}", bp.name, d.x, d.y, d.z, clip.arch.len(), tool.rot as u32 * 90, if clip.mirror { ", mirrored" } else { "" });
            }
        },
        Kind::Select => {
            let cb = clip.bp.as_ref().map_or("clipboard empty".to_string(), |bp| {
                let d = bp.dims.as_vec3() * crate::voxel::VOXEL;
                format!("clipboard: {} {:.1}x{:.1}x{:.1} m, {} details", bp.name, d.x, d.y, d.z, clip.arch.len())
            });
            if clip.sel_a.is_some() {
                a.extend([("LMB", "Mark the opposite corner".to_string()), ("RMB", "Cancel the box".into())]);
                info = format!("{} | {cb}", if live.is_empty() { "first corner set: the yellow box follows the crosshair" } else { live });
            } else if let Some((lo, hi)) = clip.sel {
                let d = (hi - lo + IVec3::ONE).as_vec3() * crate::voxel::VOXEL;
                let save = if clip.bp.is_some() { "Save the clipboard" } else { "Save the box" };
                a.extend([("Ctrl+C", "Copy".to_string()), ("Ctrl+X", "Cut".into()), ("Del", "Clear the box".into()), ("Ctrl+S", save.into())]);
                info = format!("box {:.1}x{:.1}x{:.1} m (blue): LMB a new box, RMB drop it | {cb}", d.x, d.y, d.z);
            } else {
                a.push(("LMB", "Mark the first corner".to_string()));
                if clip.bp.is_some() {
                    a.push(("Ctrl+S", "Save the clipboard".into()));
                }
                info = format!("two clicks mark a box's opposite corners | {cb}");
            }
        }
        Kind::Path => a.extend([("LMB", format!("{}: start / next point", e.name)), ("RMB", "Stop".into())]),
        Kind::Water if e.name == "Drain" => a.push(("LMB", "Drain".into())),
        Kind::Water => a.extend([("LMB", format!("Pour {}", e.name)), ("RMB", "Drain".into())]),
        Kind::Fog => a.extend([("LMB", format!("Place {}", e.name)), ("Wheel", "Zone size".into())]),
    }
    a.truncate(SLOTS);
    if info.chars().count() > 110 {
        info = info.chars().take(107).collect::<String>() + "...";
    }
    (a, why, info)
}

fn font(px: f32) -> TextFont {
    TextFont { font_size: FontSize::Px(px), ..default() }
}

fn border(c: Color) -> BorderColor {
    BorderColor { top: c, right: c, bottom: c, left: c }
}

pub fn setup_ui(mut commands: Commands, cat: Res<Catalogue>, mut images: ResMut<Assets<Image>>) {
    commands.spawn((
        Text::new(""),
        font(13.0),
        TextColor(TEXT),
        // a dark backing: the line stays readable over bright sky, snow or a stamp's ghost
        Node { position_type: PositionType::Absolute, top: Val::Px(8.0), left: Val::Px(10.0), padding: UiRect::axes(Val::Px(6.0), Val::Px(3.0)), ..default() },
        BackgroundColor(PANEL),
        Status,
        UiRoot,
        UiBox("status"),
    ));
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Percent(50.0),
            top: Val::Percent(50.0),
            width: Val::Px(4.0),
            height: Val::Px(4.0),
            ..default()
        },
        BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.8)),
        UiRoot,
        UxNode::Cross,
    ));
    // the failure reason, just under the crosshair
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                right: Val::Px(0.0),
                top: Val::Percent(50.0),
                margin: UiRect::top(Val::Px(16.0)),
                justify_content: JustifyContent::Center,
                ..default()
            },
            UiRoot,
        ))
        .with_children(|p| {
            p.spawn((
                Node { display: Display::None, padding: UiRect::axes(Val::Px(10.0), Val::Px(4.0)), border: UiRect::all(Val::Px(1.0)), ..default() },
                BackgroundColor(Color::srgba(0.16, 0.03, 0.02, 0.82)),
                border(BAD),
                UxNode::Why,
                UiBox("why"),
            ))
            .with_children(|w| {
                w.spawn((Text::new(""), font(15.0), TextColor(BAD), UxText::Why));
            });
        });
    // toasts, top centre
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                right: Val::Px(0.0),
                // under the mode bar
                top: Val::Px(128.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(4.0),
                ..default()
            },
            UiRoot,
        ))
        .with_children(|p| {
            for i in 0..TOASTS_MAX {
                p.spawn((
                    Node { display: Display::None, max_width: Val::Px(620.0), padding: UiRect::axes(Val::Px(12.0), Val::Px(5.0)), border: UiRect::all(Val::Px(1.0)), ..default() },
                    BackgroundColor(PANEL),
                    border(ACCENT),
                    UxNode::Toast(i),
                    UiBox("toast"),
                ))
                .with_children(|t| {
                    t.spawn((Text::new(""), font(15.0), TextColor(TEXT), UxText::Toast(i)));
                });
            }
        });
    // help box: the current tool's keys (accent), then the few that always apply
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(16.0),
                bottom: Val::Px(16.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(4.0),
                padding: UiRect::all(Val::Px(10.0)),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(PANEL),
            border(EDGE),
            UiRoot,
            UiBox("help"),
        ))
        .with_children(|p| {
            p.spawn((Text::new(""), font(12.0), TextColor(DIM), UxText::HelpHead));
            p.spawn((Text::new(""), font(13.0), TextColor(ACCENT), UxText::HelpTool));
            p.spawn((Text::new(rows_text(HELP_ALL)), font(13.0), TextColor(TEXT), UxText::HelpAll));
        });
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(16.0),
                top: Val::Px(60.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(4.0),
                padding: UiRect::all(Val::Px(8.0)),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(PANEL),
            border(EDGE),
            UiRoot,
            UiBox("materials"),
        ))
        .with_children(|p| {
            p.spawn((Text::new("MATERIALS"), font(12.0), TextColor(DIM)));
            for i in 0..8 {
                p.spawn((
                    Node {
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(8.0),
                        padding: UiRect::axes(Val::Px(6.0), Val::Px(3.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    border(Color::NONE),
                    MatSlot(i),
                ))
                .with_children(|r| {
                    r.spawn((Node { width: Val::Px(18.0), height: Val::Px(18.0), ..default() }, BackgroundColor(Color::NONE), MatSwatch(i)));
                    r.spawn((Text::new(""), font(13.0), TextColor(TEXT), MatText(i)));
                });
            }
        });
    commands.spawn((
        Text::new(""),
        font(12.0),
        TextColor(ACCENT),
        Node { position_type: PositionType::Absolute, padding: UiRect::axes(Val::Px(4.0), Val::Px(1.0)), ..default() },
        BackgroundColor(PANEL),
        Visibility::Hidden,
        SnapLabel,
    ));
    // paint mode's palette (P): every texture of the library with its swatch, the pick
    // outlined; it takes the MATERIALS box's place while paint mode is on (update_tex_palette)
    let thumbs = crate::textures::thumb_images();
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(16.0),
                top: Val::Px(60.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(4.0),
                padding: UiRect::all(Val::Px(8.0)),
                border: UiRect::all(Val::Px(1.0)),
                display: Display::None,
                ..default()
            },
            BackgroundColor(PANEL),
            border(EDGE),
            UiRoot,
            UiBox("textures"),
        ))
        .with_children(|p| {
            p.spawn((Text::new("PAINT TEXTURE   wheel / [ ] / click"), font(12.0), TextColor(DIM)));
            p.spawn(Node { flex_direction: FlexDirection::Row, flex_wrap: FlexWrap::Wrap, width: Val::Px(452.0), column_gap: Val::Px(4.0), row_gap: Val::Px(2.0), ..default() })
                .with_children(|g| {
                    for (i, (name, thumb)) in crate::textures::NAMES.iter().zip(thumbs).enumerate() {
                        g.spawn((
                            Node {
                                width: Val::Px(148.0),
                                flex_direction: FlexDirection::Row,
                                align_items: AlignItems::Center,
                                column_gap: Val::Px(6.0),
                                padding: UiRect::axes(Val::Px(4.0), Val::Px(1.0)),
                                border: UiRect::all(Val::Px(1.0)),
                                ..default()
                            },
                            border(Color::NONE),
                            BackgroundColor(Color::NONE),
                            TexCell(i),
                        ))
                        .with_children(|r| {
                            let sw = Node { width: Val::Px(20.0), height: Val::Px(20.0), ..default() };
                            match thumb {
                                Some(img) => {
                                    r.spawn((sw, ImageNode::new(images.add(img))));
                                }
                                None => {
                                    r.spawn((sw, BackgroundColor(Color::srgb(0.4, 0.4, 0.4))));
                                }
                            }
                            r.spawn((Text::new(*name), font(12.0), TextColor(TEXT)));
                        });
                    }
                });
        });
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(16.0),
                left: Val::Px(0.0),
                right: Val::Px(0.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(4.0),
                ..default()
            },
            UiRoot,
        ))
        .with_children(|p| {
            // the prompt: what LMB / RMB / E do now (key caps), then the tool's live readout
            p.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(3.0),
                    max_width: Val::Px(740.0),
                    padding: UiRect::axes(Val::Px(12.0), Val::Px(5.0)),
                    margin: UiRect::bottom(Val::Px(4.0)),
                    ..default()
                },
                BackgroundColor(PANEL),
                UxNode::Prompt,
                UiBox("prompt"),
            ))
            .with_children(|pr| {
                pr.spawn(Node { flex_direction: FlexDirection::Row, align_items: AlignItems::Center, column_gap: Val::Px(18.0), ..default() }).with_children(|row| {
                    for i in 0..SLOTS {
                        row.spawn((Node { flex_direction: FlexDirection::Row, align_items: AlignItems::Center, column_gap: Val::Px(6.0), ..default() }, BackgroundColor(Color::NONE), UxNode::Slot(i))).with_children(|s| {
                            s.spawn((Node { padding: UiRect::axes(Val::Px(5.0), Val::Px(1.0)), border: UiRect::all(Val::Px(1.0)), ..default() }, BackgroundColor(TILE), border(ACCENT)))
                                .with_children(|k| {
                                    k.spawn((Text::new(""), font(13.0), TextColor(ACCENT), UxText::Key(i)));
                                });
                            s.spawn((Text::new(""), font(15.0), TextColor(Color::WHITE), UxText::Act(i)));
                        });
                    }
                });
                pr.spawn((Text::new(""), font(12.0), TextColor(DIM), UxText::Info));
            });
            p.spawn((Text::new(""), font(13.0), TextColor(ACCENT), Node { padding: UiRect::axes(Val::Px(8.0), Val::Px(1.0)), ..default() }, BackgroundColor(PANEL), HotLabel, UiBox("hot label")));
            p.spawn((Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(4.0), ..default() }, UiBox("hotbar"))).with_children(|r| {
                for i in 0..MAX_COLS {
                    r.spawn((
                        Node {
                            width: Val::Px(70.0),
                            height: Val::Px(44.0),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border: UiRect::all(Val::Px(2.0)),
                            ..default()
                        },
                        BackgroundColor(TILE),
                        border(EDGE),
                        HotSlot(i),
                    ))
                    .with_children(|t| {
                        t.spawn((Text::new(""), font(12.0), TextColor(TEXT), HotText(i)));
                    });
                }
            });
        });
    // the quick-start card (first run, F2)
    commands
        .spawn((
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                right: Val::Px(0.0),
                top: Val::Px(0.0),
                bottom: Val::Px(0.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            UiRoot,
            BackgroundColor(Color::NONE),
            UxNode::Intro,
        ))
        .with_children(|root| {
            root.spawn((
                Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(10.0), padding: UiRect::all(Val::Px(18.0)), border: UiRect::all(Val::Px(2.0)), ..default() },
                BackgroundColor(Color::srgba(0.05, 0.05, 0.06, 0.94)),
                border(ACCENT),
                UiBox("intro"),
            ))
            .with_children(|c| {
                c.spawn((Text::new("WORLD PLANNER  -  QUICK START"), font(18.0), TextColor(ACCENT)));
                c.spawn((Text::new(format!("{INTRO}\nV or Esc: the HAND - click a piece to select it, drag it to move it,\n    drag on blocks to box-select them (G moves, R turns, M mirrors, T scales,\n    Del deletes, Ctrl+C copies, Ctrl+D a copy); V builds again\n    Shift+click adds a piece (drag one: all move) | Ctrl as you let go: a copy,\n    then x5 + Enter 5 copies in all, /5 five between | P: push / pull a block face")), font(14.0), TextColor(TEXT)));
                c.spawn((Text::new("F2, Enter or Esc closes this card  -  F2 opens it again any time"), font(12.0), TextColor(DIM)));
            });
        });
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                right: Val::Px(0.0),
                top: Val::Px(0.0),
                bottom: Val::Px(0.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            Visibility::Hidden,
            PickerRoot,
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(6.0),
                    padding: UiRect::all(Val::Px(14.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(PANEL),
                border(EDGE),
            ))
            .with_children(|panel| {
                panel.spawn((
                    Text::new("SHAPE CATALOGUE    W/S or Wheel: row    A/D or 1-0: shape    Tab/Enter: close"),
                    font(12.0),
                    TextColor(DIM),
                ));
                for (ri, row) in cat.0.iter().enumerate() {
                    panel
                        .spawn((
                            Node {
                                flex_direction: FlexDirection::Row,
                                align_items: AlignItems::Center,
                                column_gap: Val::Px(4.0),
                                padding: UiRect::all(Val::Px(4.0)),
                                ..default()
                            },
                            BackgroundColor(Color::NONE),
                            PickRow(ri),
                        ))
                        .with_children(|r| {
                            r.spawn(Node { width: Val::Px(84.0), ..default() }).with_children(|l| {
                                l.spawn((Text::new(row.label), font(13.0), TextColor(TEXT)));
                            });
                            for (ci, e) in row.entries.iter().enumerate() {
                                r.spawn((
                                    Node {
                                        width: Val::Px(66.0),
                                        height: Val::Px(40.0),
                                        justify_content: JustifyContent::Center,
                                        align_items: AlignItems::Center,
                                        border: UiRect::all(Val::Px(2.0)),
                                        ..default()
                                    },
                                    BackgroundColor(TILE),
                                    border(EDGE),
                                    PickTile(ri, ci),
                                ))
                                .with_children(|t| {
                                    t.spawn((Text::new(e.short), font(11.0), TextColor(TEXT)));
                                });
                            }
                        });
                }
                panel.spawn((Text::new(""), font(13.0), TextColor(TEXT), UxText::PickDesc, Node { max_width: Val::Px(860.0), ..default() }));
            });
        });
}

#[derive(bevy::ecs::system::SystemParam)]
pub struct UiRes<'w> {
    vw: Res<'w, Vw>,
    time: Res<'w, Time>,
    sky: Option<Res<'w, crate::sky::SkyPaint>>,
    arch: Res<'w, crate::arch::ArchTool>,
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn update_ui(
    tool: Res<Tool>,
    cat: Res<Catalogue>,
    ur: UiRes,
    pq: Query<&Player>,
    mut roots: Query<&mut Visibility, (With<UiRoot>, Without<PickerRoot>, Without<HotSlot>, Without<MatSlot>)>,
    mut status: Query<&mut Text, (With<Status>, Without<HotText>, Without<MatText>, Without<HotLabel>)>,
    mut hot_label: Query<&mut Text, (With<HotLabel>, Without<HotText>, Without<MatText>, Without<Status>)>,
    mut picker: Query<&mut Visibility, (With<PickerRoot>, Without<UiRoot>, Without<HotSlot>, Without<MatSlot>)>,
    mut tiles: Query<(&PickTile, &mut BorderColor, &mut BackgroundColor), (Without<HotSlot>, Without<PickRow>, Without<MatSwatch>)>,
    mut rows: Query<(&PickRow, &mut BackgroundColor), (Without<PickTile>, Without<HotSlot>, Without<MatSwatch>)>,
    mut hot: Query<(&HotSlot, &mut BorderColor, &mut BackgroundColor, &mut Visibility), (Without<PickTile>, Without<PickRow>, Without<MatSwatch>, Without<PickerRoot>, Without<MatSlot>, Without<UiRoot>)>,
    mut hot_text: Query<(&HotText, &mut Text), (Without<Status>, Without<MatText>, Without<HotLabel>)>,
    mut mat_slot: Query<(&MatSlot, &mut BorderColor, &mut Visibility), (Without<PickTile>, Without<HotSlot>, Without<PickerRoot>, Without<UiRoot>)>,
    mut mat_sw: Query<(&MatSwatch, &mut BackgroundColor), (Without<PickTile>, Without<HotSlot>, Without<PickRow>)>,
    mut mat_text: Query<(&MatText, &mut Text), (Without<Status>, Without<HotText>, Without<HotLabel>)>,
) {
    let (vw, time, sky) = (&ur.vw, &ur.time, &ur.sky);
    let Ok(pl) = pq.single() else { return };
    for mut v in &mut roots {
        *v = if tool.show_ui { Visibility::Inherited } else { Visibility::Hidden };
    }
    let e = tool.entry(&cat);
    let row = &cat.0[tool.row];
    let sel = tool.col[tool.row].min(row.entries.len() - 1);
    let material = tool.material(e);
    let mname = voxel::mat(material).map(|m| m.name).unwrap_or("?");
    if let (Ok(mut t), true, Some(sky)) = (status.single_mut(), tool.sky_mode, sky.as_ref()) {
        t.0 = format!(
            "SKY STUDIO  |  layer {}  |  colour {}  |  brush {:.0} deg  strength {:.1}  |  drift {}\n\
             LMB paint  RMB erase  1 clouds  2 sky tint  [ ] colour  wheel size  Ctrl+wheel strength  arrows sun  T time preset  V light shafts  Shift+D drift  F5 save  F9 load  H G C haze  K exit   {}",
            if sky.layer == 0 { "CLOUDS" } else { "SKY TINT" },
            crate::sky::PALETTE[sky.color_i].0,
            sky.size_deg,
            sky.strength,
            if sky.drift > 0.0 { "on" } else { "off" },
            tool.msg
        );
    } else if let Ok(mut t) = status.single_mut() {
        // the settings at a glance; what the buttons do is the prompt's job (above the bar)
        let fps = 1.0 / time.delta_secs().max(1e-4);
        let at = &ur.arch;
        let what = match e.kind {
            Kind::Arch => crate::arch::def(e.name)
                .map(|d| format!("{}  |  ruin {:.0}%  |  size {:.0}%  |  turn {:.0} deg", crate::arch::layer_name(d.mats[(at.mat as usize) % d.mats.len()]), at.ruin * 100.0, at.scale * 100.0, at.yaw.to_degrees()))
                .unwrap_or_default(),
            Kind::Build | Kind::Roof | Kind::Terrain => format!(
                "{mname}  |  rot {} deg  |  snap {}  |  shift {}{}",
                tool.rot as u32 * 90,
                if tool.snap { "on" } else { "off" },
                tool.shift,
                if tool.paint { "  |  PAINT" } else { "" }
            ),
            Kind::Brush => format!("{mname}  |  radius {:.1} m  |  strength {:.2}", tool.brush_r, tool.brush_s),
            _ => String::new(),
        };
        // snapping: the inference under the cursor, or that X turned it off
        let sl = crate::snap::label();
        let what = if !tool.snap && !what.contains("snap off") {
            if what.is_empty() { "snap off".to_string() } else { format!("{what}  |  snap off") }
        } else if !sl.is_empty() {
            if what.is_empty() { sl } else { format!("{what}  |  {sl}") }
        } else {
            what
        };
        // paint mode: the texture pick on the status line whatever the tool
        let what = if tool.paint && !tool.hand {
            let tn = crate::textures::name(tool.tex);
            if what.ends_with("PAINT") { format!("{what} {tn}") } else if what.is_empty() { format!("PAINT {tn}") } else { format!("{what}  |  PAINT {tn}") }
        } else {
            what
        };
        t.0 = format!(
            "{}{}{}      {:?}{}  |  {:.0} fps  |  remesh {}",
            e.name,
            if what.is_empty() { "" } else { "  |  " },
            what,
            pl.mode,
            if tool.first_person { " (1st person)" } else { "" },
            fps,
            vw.0.dirty.len(),
        );
    }
    if let Ok(mut t) = hot_label.single_mut() {
        let pages = row.entries.len().div_ceil(10);
        t.0 = if pages > 1 {
            format!("{} {}/{}  -  {}", row.label, sel / 10 + 1, pages, e.name)
        } else {
            format!("{}  -  {}", row.label, e.name)
        };
    }
    if let Ok(mut v) = picker.single_mut() {
        *v = if tool.picker && tool.show_ui { Visibility::Inherited } else { Visibility::Hidden };
    }
    for (pt, mut bc, mut bg) in &mut tiles {
        let on = pt.0 == tool.row && pt.1 == tool.col[pt.0];
        *bc = border(if on { ACCENT } else { EDGE });
        bg.0 = if on { TILE_ROW } else { TILE };
    }
    for (pr, mut bg) in &mut rows {
        bg.0 = if pr.0 == tool.row { Color::srgba(0.78, 0.66, 0.42, 0.12) } else { Color::NONE };
    }
    let page = sel / 10 * 10;
    for (hs, mut bc, mut bg, mut vis) in &mut hot {
        let i = page + hs.0;
        *vis = if i < row.entries.len() { Visibility::Inherited } else { Visibility::Hidden };
        *bc = border(if i == sel { ACCENT } else { EDGE });
        bg.0 = if i == sel { TILE_ROW } else { TILE };
    }
    for (ht, mut t) in &mut hot_text {
        t.0 = row.entries.get(page + ht.0).map(|x| format!("{} {}", (ht.0 + 1) % 10, x.short)).unwrap_or_default();
    }
    let list = kind_mats(e.kind);
    let msel = tool.mat_i[kind_i(e.kind)] % list.len();
    for (ms, mut bc, mut vis) in &mut mat_slot {
        *vis = if ms.0 < list.len() { Visibility::Inherited } else { Visibility::Hidden };
        *bc = border(if ms.0 == msel { ACCENT } else { Color::NONE });
    }
    for (sw, mut bg) in &mut mat_sw {
        bg.0 = list.get(sw.0).and_then(|&id| voxel::mat(id)).map(|m| Color::srgb(m.color[0], m.color[1], m.color[2])).unwrap_or(Color::NONE);
    }
    for (mt, mut t) in &mut mat_text {
        t.0 = list.get(mt.0).and_then(|&id| voxel::mat(id)).map(|m| m.name.to_string()).unwrap_or_default();
    }
}

/// Paint mode's palette: shown in place of the MATERIALS box while paint mode is on (P without
/// the hand), the pick outlined; the swatches' screen boxes go to `TEX_CELLS` for clicks.
#[allow(clippy::type_complexity)]
pub fn update_tex_palette(
    tool: Res<Tool>,
    mut boxes: Query<(&UiBox, &mut Node), Without<SnapLabel>>,
    mut cells: Query<(&TexCell, &mut BorderColor, &mut BackgroundColor, &ComputedNode, &UiGlobalTransform)>,
    win: Single<&Window, With<PrimaryWindow>>,
    mut label: Query<(&mut Node, &mut Text, &mut Visibility), (With<SnapLabel>, Without<UiBox>)>,
) {
    // the inference label rides by the cursor (the pointer, or the crosshair)
    let l = crate::snap::label();
    for (mut node, mut text, mut vis) in &mut label {
        if l.is_empty() || !tool.show_ui || tool.picker || tool.sky_mode {
            *vis = Visibility::Hidden;
            continue;
        }
        *vis = Visibility::Inherited;
        if text.0 != l {
            text.0 = l.clone();
        }
        let c = win.cursor_position().filter(|_| tool.pointer).unwrap_or(Vec2::new(win.width() * 0.5, win.height() * 0.5));
        node.left = Val::Px(c.x + 16.0);
        node.top = Val::Px(c.y + 12.0);
    }
    let on = tool.paint && !tool.hand && tool.show_ui && !tool.picker && !tool.sky_mode;
    for (b, mut node) in &mut boxes {
        match b.0 {
            "textures" => set_display(&mut node, on),
            "materials" => set_display(&mut node, !on),
            _ => {}
        }
    }
    let mut rects = Vec::new();
    for (c, mut bc, mut bg, cn, gt) in &mut cells {
        let picked = c.0 == tool.tex as usize;
        *bc = border(if picked { ACCENT } else { Color::NONE });
        bg.0 = if picked { TILE_ROW } else { Color::NONE };
        let size = cn.size() * cn.inverse_scale_factor();
        if on && size.min_element() >= 1.0 {
            rects.push((c.0, Rect::from_center_size(gt.translation * cn.inverse_scale_factor(), size)));
        }
    }
    if let Ok(mut t) = TEX_CELLS.lock() {
        *t = rects;
    }
}

/// A click on a palette swatch picks its texture. It runs before the pointer, the mouse grab
/// and the tools, and takes the click from them (it never paints or grabs the mouse).
pub fn tex_palette_click(mut tool: ResMut<Tool>, mut mouse: ResMut<ButtonInput<MouseButton>>, win: Single<(&Window, &bevy::window::CursorOptions), With<PrimaryWindow>>) {
    if !(tool.paint && !tool.hand && tool.show_ui) || !mouse.just_pressed(MouseButton::Left) {
        return;
    }
    let (w, cur) = *win;
    let at = if crate::script::active() { crate::script::cursor() } else if cur.visible { w.cursor_position() } else { None };
    let Some(at) = at else { return };
    let hit = TEX_CELLS.lock().ok().and_then(|c| c.iter().find(|x| x.1.contains(at)).map(|x| x.0));
    if let Some(i) = hit {
        tool.tex = i as u8;
        tool.msg = toasted(crate::texpaint::pick_msg(tool.tex));
        mouse.clear_just_pressed(MouseButton::Left);
    }
}

fn set_display(node: &mut Node, on: bool) {
    let d = if on { Display::Flex } else { Display::None };
    if node.display != d {
        node.display = d;
    }
}

/// The guidance layer: the prompt, the failure reason and red crosshair, toasts, the
/// contextual help box, the quick-start card (F2) and the screen-box check.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn update_ux(
    mut ux: ResMut<Ux>,
    tool: Res<Tool>,
    cat: Res<Catalogue>,
    at: Res<crate::arch::ArchTool>,
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    ps: Res<crate::panel::PanelState>,
    win: Single<&Window, With<PrimaryWindow>>,
    mut texts: Query<(&UxText, &mut Text, &mut TextColor)>,
    mut nodes: Query<(&UxNode, &mut Node, &mut BackgroundColor)>,
    boxes: Query<(&UiBox, &ComputedNode, &UiGlobalTransform, &InheritedVisibility)>,
    clip: Option<Res<crate::state::Clip>>,
    mut pick_rows: Query<(&PickRow, &mut Node), (Without<UxNode>, Without<PickTile>)>,
    mut pick_tiles: Query<(&PickTile, &mut Node), (Without<UxNode>, Without<PickRow>)>,
) {
    let dt = time.delta_secs();
    // ---- the quick-start card: first interactive run, F2 toggles, Enter / Esc close
    if !ux.intro_init {
        ux.intro_init = true;
        ux.intro = interactive() && intro_file().is_some_and(|f| !f.exists());
    }
    if (win.focused || crate::script::active()) && !ps.kb {
        let close = ux.intro && (keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::Escape));
        if keys.just_pressed(KeyCode::F2) || close {
            ux.intro = !ux.intro && !close;
            if !ux.intro && interactive() {
                if let Some(f) = intro_file() {
                    let _ = std::fs::write(f, "the quick-start card was closed; F2 opens it again\n");
                }
            }
        }
    }
    // ---- toasts: queued ones, else a tool.msg change that isn't a per-frame readout
    let queued: Vec<String> = QUEUE.lock().map(|mut q| std::mem::take(&mut *q)).unwrap_or_default();
    let live_msg = LIVE.lock().map(|l| l.clone()).unwrap_or_default();
    if !queued.is_empty() {
        for q in &queued {
            ux.push(q);
        }
        ux.seen.clone_from(&tool.msg);
    } else if tool.msg != ux.seen {
        ux.seen.clone_from(&tool.msg);
        if !tool.msg.is_empty() && tool.msg != live_msg {
            let m = tool.msg.clone();
            ux.push(&m);
        }
    }
    for t in &mut ux.toasts {
        t.1 -= dt;
    }
    ux.toasts.retain(|t| t.1 > 0.0);
    // ---- the prompt and the reason
    let e = tool.entry(&cat);
    let busy = tool.picker || tool.sky_mode || !tool.show_ui;
    let fresh = time.elapsed_secs_f64() - at.hint.at < 0.1;
    let live = if tool.msg == live_msg { tool.msg.as_str() } else { "" };
    let mname = voxel::mat(tool.material(e)).map(|m| m.name).unwrap_or("?");
    let clip_none = crate::state::Clip::default();
    let clip = clip.as_deref().unwrap_or(&clip_none);
    let (acts, why, info) = if busy { (Vec::new(), String::new(), String::new()) } else { prompt(e, &tool, &at, clip, fresh, live, mname) };
    let held = at.moving.is_some() || at.rotating.is_some();
    let (head, rows) = if tool.hand && tool.push { ("PUSH / PULL", PUSH_ROWS) } else if tool.hand && !held { ("HAND", HAND_ROWS) } else if tool.paint && !tool.hand { ("PAINT", PAINT_ROWS) } else { help_rows(if tool.hand { Kind::Arch } else { e.kind }, &at) };
    // ---- the Tab picker: the rows that fit the window round the current one, each at the
    // page of ten its 1-0 keys reach, and a line on the highlighted shape and its row
    let pick_line = if tool.picker {
        let n_rows = cat.0.len();
        let fit = (((win.height() - 190.0) / 56.0).floor().max(4.0) as usize).min(n_rows);
        let start = tool.row.saturating_sub(fit / 2).min(n_rows - fit);
        for (r, mut node) in &mut pick_rows {
            set_display(&mut node, (start..start + fit).contains(&r.0));
        }
        for (t, mut node) in &mut pick_tiles {
            let page = tool.col.get(t.0).copied().unwrap_or(0) / 10;
            set_display(&mut node, t.1 / 10 == page);
        }
        let rw = &cat.0[tool.row];
        let (c, n) = (tool.col[tool.row] + 1, rw.entries.len());
        let more = if n > 10 { format!(", A/D for all {n}") } else { String::new() };
        format!("{}: {}\n{} - {} (row {} of {}, W/S for the rest; shape {c} of {n}{more})", e.name, crate::stamp::describe(e), rw.label, crate::stamp::row_help(rw.label), tool.row + 1, n_rows)
    } else {
        String::new()
    };
    ux.shown = format!("{} | {info} | {why} | {pick_line}", acts.iter().map(|a| format!("{}: {}", a.0, a.1)).collect::<Vec<_>>().join(" / "));
    for (k, mut t, mut c) in &mut texts {
        let s: String = match *k {
            UxText::Key(i) => acts.get(i).map(|a| a.0.to_string()).unwrap_or_default(),
            UxText::Act(i) => acts.get(i).map(|a| a.1.clone()).unwrap_or_default(),
            UxText::Info => info.clone(),
            UxText::Why => format!("Can't place: {why}"),
            UxText::HelpHead if tool.hand && tool.push => format!("{head}  -  a block face out or in (P: the hand)"),
            UxText::HelpHead if tool.hand => format!("{head}  -  select and move (V builds)"),
            UxText::HelpHead => format!("{head}  -  {}", e.name.split(" (").next().unwrap_or(e.name)),
            UxText::HelpTool => rows_text(rows),
            UxText::HelpAll => continue,
            UxText::PickDesc if tool.picker => pick_line.clone(),
            UxText::PickDesc => continue,
            UxText::Toast(i) => {
                let n = ux.toasts.len();
                // newest at the top
                let Some((s, left)) = (i < n).then(|| ux.toasts[n - 1 - i].clone()) else {
                    if !t.0.is_empty() {
                        t.0.clear();
                    }
                    continue;
                };
                let a = (left / 0.4).clamp(0.0, 1.0);
                c.0 = TEXT.with_alpha(a);
                s
            }
        };
        if t.0 != s {
            t.0 = s;
        }
    }
    let n_toasts = ux.toasts.len();
    for (k, mut node, mut bg) in &mut nodes {
        match *k {
            UxNode::Prompt => set_display(&mut node, !busy && (!acts.is_empty() || !info.is_empty())),
            UxNode::Slot(i) => set_display(&mut node, i < acts.len()),
            UxNode::Why => set_display(&mut node, !busy && !why.is_empty()),
            UxNode::Cross => {
                // pointer mode aims with the mouse pointer: no crosshair
                set_display(&mut node, !crate::pointer_on(&tool));
                let bad = !busy && !why.is_empty();
                bg.0 = if bad { BAD } else { Color::srgba(1.0, 1.0, 1.0, 0.8) };
                let s = Val::Px(if bad { 6.0 } else { 4.0 });
                if node.width != s {
                    (node.width, node.height) = (s, s);
                }
            }
            UxNode::Toast(i) => {
                set_display(&mut node, i < n_toasts);
                if let Some((_, left)) = (i < n_toasts).then(|| &ux.toasts[n_toasts - 1 - i]) {
                    bg.0 = PANEL.with_alpha(0.72 * (left / 0.4).clamp(0.0, 1.0));
                }
            }
            UxNode::Intro => set_display(&mut node, ux.intro),
        }
    }
    // ---- the screen boxes (logical px) for the overlap / off-screen checks
    ux.screen = Vec2::new(win.width(), win.height());
    ux.boxes.clear();
    for (b, cn, gt, vis) in &boxes {
        let size = cn.size() * cn.inverse_scale_factor();
        if !vis.get() || size.min_element() < 1.0 {
            continue;
        }
        let c = gt.translation * cn.inverse_scale_factor();
        ux.boxes.push((b.0, Rect::from_center_size(c, size)));
    }
    for r in &ps.rects {
        ux.boxes.push(("tools panel", *r));
    }
}
