//! Ruin Area tool (overlay lane, pass 2): one drag or click ruins a whole area or structure with one of
//! EverAfter's presets (`ea_ruin::presets`, expanded per 8 m column by `ea_ruin::area`) or per-area FromSoft
//! styles (`ea_ruin::styles`, expanded per 12 m column here the same way, see `style_area`).
//!
//! - Drag (LMB held while the aim moves > 1 m): the dragged ground rectangle, from 2 m under the lower corner up
//!   to the highest building voxel inside (+1 m, at least 6 m tall).
//! - Click: on a building voxel = the connected structure's bounds (6-connected building voxels, capped);
//!   on terrain = a 16 m square around the aim.
//! - Gizmo: the box a release / click would ruin (orange while dragging, pale for the hovered structure).
//! - The whole run is ONE `ruin_bridge::apply_area` (one copied region, every op on it, one write-back) and
//!   ONE undo `Step` labelled "Ruin Area: <look>" (voxels + overlay diff + debris as rubble props).
//! - The region copy runs on release (main thread); expand + ops run on a worker thread while the status line
//!   says "working..."; `poll` (Update) writes the result back and pushes the step.
//! - Wheel = intensity, Ctrl+wheel = edge falloff (`RuinTool::wheel`); the panel section picks the look,
//!   intensity, falloff and rerolls the seed (`panel_ui`).

use crate::overlay::Overlays;
use crate::props::PropAssets;
use crate::ruin_bridge::{self, Applied, AreaTimes, RuinTool};
use crate::state::{Catalogue, History, Tool};
use crate::voxel::{family, Family, World, VOXEL};
use bevy::prelude::*;
use bevy_egui::egui;
use ea_ruin::area::AreaBrush;
use ea_ruin::presets::{self, Preset};
use ea_ruin::styles::{self, Style};
use ea_ruin::{RuinKind, RuinOp};
use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Look {
    P(Preset),
    S(Style),
}

/// (browser name, short label, look). Presets = generic damage; styles = FromSoft area recipes
/// (preset layers + stepped breaches + rubble piles + moss).
pub const AREA_TOOLS: [(&str, &str, Look); 16] = [
    ("Ruin Area: Abandoned (centuries, crumbling, moss)", "A.Abandoned", Look::P(Preset::AbandonedCenturies)),
    ("Ruin Area: War-torn (chips, cracks, scorch)", "A.War", Look::P(Preset::BattleDamaged)),
    ("Ruin Area: Ancient (weathered round, moss)", "A.Ancient", Look::P(Preset::Weathered)),
    ("Ruin Area: Burned (charred, soot)", "A.Burned", Look::P(Preset::Burned)),
    ("Ruin Area: Flooded (tide lines, algae)", "A.Flooded", Look::P(Preset::Flooded)),
    ("Ruin Area: Frozen (frost-cracked, rime)", "A.Frozen", Look::P(Preset::Frozen)),
    ("Ruin Area: Scarlet Rot (blooms in cavities)", "A.Rot", Look::P(Preset::ScarletRot)),
    ("Ruin Area: Bloodied (sprays, pools)", "A.Blood", Look::P(Preset::Bloodied)),
    ("Ruin Area: Stormveil siege (ER)", "A.Stormveil", Look::S(Style::Stormveil)),
    ("Ruin Area: Old Yharnam burned out (BB)", "A.Yharnam", Look::S(Style::OldYharnam)),
    ("Ruin Area: Undead Burg (DS1)", "A.Burg", Look::S(Style::UndeadBurg)),
    ("Ruin Area: Boletaria dragon-burned (DeS)", "A.Boletaria", Look::S(Style::Boletaria)),
    ("Ruin Area: Hemwick overgrown (BB)", "A.Hemwick", Look::S(Style::Hemwick)),
    ("Ruin Area: Ashen Capital (ER)", "A.Ashen", Look::S(Style::AshenCapital)),
    ("Ruin Area: Caelid rot (ER)", "A.Caelid", Look::S(Style::Caelid)),
    ("Ruin Area: Fishing Hamlet flooded (BB)", "A.Hamlet", Look::S(Style::Byrgenwerth)),
];

/// Most debris stones one area run keeps as props (largest first).
const MAX_DEBRIS: usize = 240;

/// Ruin Area state, kept inside `RuinTool` (no extra system params).
pub struct AreaState {
    /// an area tool is the current tool (set by the RUIN handler each frame; routes the wheel)
    pub on: bool,
    pub amount: f32,
    pub falloff: f32,
    pub seed: u32,
    pub last: String,
    drag: Option<Vec3>,
    hover: Option<(IVec3, IVec3)>,
    job: Option<Job>,
}

/// A Ruin Area run in flight: the copy was taken on the main thread, expand + ops run on a worker thread.
pub struct Job {
    handle: std::thread::JoinHandle<ruin_bridge::AreaDone>,
    k: usize,
    lo: Vec3,
    hi: Vec3,
    t: std::time::Instant,
}

impl Default for AreaState {
    fn default() -> Self {
        AreaState { on: false, amount: 0.8, falloff: 0.5, seed: 0x5eed_2026, last: String::new(), drag: None, hover: None, job: None }
    }
}

impl AreaState {
    pub fn wheel(&mut self, steps: i32, ctrl: bool) {
        if ctrl {
            self.falloff = (self.falloff + steps as f32 * 0.1).clamp(0.0, 1.0);
        } else {
            self.amount = (self.amount + steps as f32 * 0.05).clamp(0.1, 1.0);
        }
    }

    pub fn reroll(&mut self) {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_nanos());
        self.seed = (self.seed ^ t).wrapping_mul(2654435761).rotate_left(13) | 1;
    }
}

/// Index of an area tool by its browser name.
pub fn index(name: &str) -> Option<usize> {
    AREA_TOOLS.iter().position(|t| t.0 == name)
}

/// "Ruin Area: Abandoned (centuries ...)" -> "Ruin Area: Abandoned" (undo label).
fn label(name: &str) -> &str {
    name.split(" (").next().unwrap_or(name).trim()
}

fn is_build(w: &World, iv: IVec3) -> bool {
    let v = w.get(iv);
    v.solid() && family(v.mat) == Family::Building
}

/// Voxel bounds of the structure holding `start` (6-connected building voxels, at most `cap` visited).
pub fn structure(w: &World, start: IVec3, cap: usize) -> Option<(IVec3, IVec3)> {
    if !is_build(w, start) {
        return None;
    }
    let mut seen: HashSet<IVec3> = HashSet::from([start]);
    let mut stack = vec![start];
    let (mut lo, mut hi) = (start, start);
    while let Some(v) = stack.pop() {
        lo = lo.min(v);
        hi = hi.max(v);
        for d in [IVec3::X, IVec3::NEG_X, IVec3::Y, IVec3::NEG_Y, IVec3::Z, IVec3::NEG_Z] {
            let u = v + d;
            if seen.len() < cap && !seen.contains(&u) && is_build(w, u) {
                seen.insert(u);
                stack.push(u);
            }
        }
    }
    Some((lo, hi))
}

/// Highest building voxel top (m) over the xz rect, scanning from `from` down to `to` (m) every `step` voxels.
fn top_in(w: &World, lo: Vec3, hi: Vec3, from: f32, to: f32, step: usize) -> Option<f32> {
    let (x0, x1) = ((lo.x / VOXEL).floor() as i32, (hi.x / VOXEL).floor() as i32);
    let (z0, z1) = ((lo.z / VOXEL).floor() as i32, (hi.z / VOXEL).floor() as i32);
    let (y0, y1) = ((to / VOXEL).floor() as i32, (from / VOXEL).floor() as i32);
    let mut best: Option<i32> = None;
    for x in (x0..=x1).step_by(step) {
        for z in (z0..=z1).step_by(step) {
            let floor = best.map_or(y0, |b| b + 1);
            for y in (floor..=y1).rev() {
                if is_build(w, IVec3::new(x, y, z)) {
                    best = Some(y);
                    break;
                }
            }
        }
    }
    best.map(|y| (y + 1) as f32 * VOXEL)
}

/// Box (m) of a ground drag from `a` to `b`: the rectangle, 2 m under the lower corner up to the highest
/// building voxel inside + 1 m (at least 6 m tall). `step` = column stride of the height scan (voxels).
pub fn drag_box(w: &World, a: Vec3, b: Vec3, step: usize) -> (Vec3, Vec3) {
    let (mut lo, mut hi) = (a.min(b) - Vec3::new(0.25, 0.0, 0.25), a.max(b) + Vec3::new(0.25, 0.0, 0.25));
    lo.y = a.y.min(b.y) - 2.0;
    let top = top_in(w, lo, hi, a.y.max(b.y) + 40.0, lo.y, step).map_or(lo.y + 6.0, |t| t + 1.0);
    hi.y = top.max(lo.y + 6.0);
    (lo, hi)
}

/// Box (m) a click would take: the hovered structure (cached until the aim leaves it) or a 16 m square.
fn click_box(st: &mut AreaState, w: &World, hit: IVec3, p: Vec3) -> (Vec3, Vec3) {
    if is_build(w, hit) {
        let inside = |c: &(IVec3, IVec3)| hit.cmpge(c.0 - IVec3::ONE).all() && hit.cmple(c.1 + IVec3::ONE).all();
        let (lo, hi) = match st.hover.filter(inside) {
            Some(c) => c,
            None => {
                let c = structure(w, hit, 250_000).unwrap_or((hit, hit));
                st.hover = Some(c);
                c
            }
        };
        return (lo.as_vec3() * VOXEL - Vec3::ONE, (hi + IVec3::ONE).as_vec3() * VOXEL + Vec3::ONE);
    }
    drag_box(w, p - Vec3::new(8.0, 0.0, 8.0), p + Vec3::new(8.0, 0.0, 8.0), 2)
}

/// A look's ops over the box (EverAfter world and metres).
/// Area tuning on top of EverAfter's expansion: the closing Settle covers the whole box (its corners too, so no
/// cut-loose piece is left floating at a tall keep's top), and moss creeps half as far at 60 % strength (every
/// 8 m column brings its own wide Moss op; at full value they turned whole facades uniformly green).
pub fn expand(ea: &ea_voxel::World, look: Look, lo: Vec3, hi: Vec3, seed: u32, amount: f32, falloff: f32) -> Vec<RuinOp> {
    let mut ops = match look {
        Look::P(p) => ea_ruin::area::expand(ea, &AreaBrush { amount, falloff, ..AreaBrush::new(lo, hi, p, seed) }),
        Look::S(s) => style_area(ea, s, lo, hi, seed, amount, falloff),
    };
    for o in ops.iter_mut() {
        match &mut o.kind {
            RuinKind::Moss { steps } => {
                *steps = (*steps / 2).max(4);
                o.strength *= 0.6;
            }
            RuinKind::Settle => {
                o.at = ((lo + hi) * 0.5).to_array();
                o.radius = (hi - lo).length() * 0.5 + 1.0;
            }
            _ => {}
        }
    }
    ops
}

/// `ea_ruin::area::expand` for a style: per 12 m column holding >= 20 build voxels, the style over that column's
/// structure bounds (per-column seed, amount fading toward the border), guarded, one Settle at the end.
fn style_area(w: &ea_voxel::World, s: Style, lo: Vec3, hi: Vec3, seed: u32, amount: f32, falloff: f32) -> Vec<RuinOp> {
    let vox = ea_voxel::VOX;
    let ext = hi - lo;
    let cell = 12.0;
    let nx = (ext.x / cell).ceil().max(1.0) as i32;
    let nz = (ext.z / cell).ceil().max(1.0) as i32;
    let (cx, cz) = (ext.x / nx as f32, ext.z / nz as f32);
    let ctr = (lo + hi) * 0.5;
    let mut ops = vec![];
    for iz in 0..nz {
        for ix in 0..nx {
            let clo = Vec3::new(lo.x + ix as f32 * cx, lo.y, lo.z + iz as f32 * cz);
            let chi = Vec3::new(clo.x + cx, hi.y, clo.z + cz);
            let (a, z) = ((clo / vox).floor().as_ivec3(), (chi / vox).ceil().as_ivec3());
            let (mut slo, mut shi, mut n) = (Vec3::MAX, Vec3::MIN, 0);
            for k in a.z..z.z {
                for j in a.y..z.y {
                    for i in a.x..z.x {
                        let iv = IVec3::new(i, j, k);
                        let (d, _, bl) = w.get(iv);
                        if bl && d < 0.0 {
                            let p = iv.as_vec3() * vox;
                            slo = slo.min(p);
                            shi = shi.max(p);
                            n += 1;
                        }
                    }
                }
            }
            if n < 20 {
                continue;
            }
            let m = (clo + chi) * 0.5 - ctr;
            let e = Vec2::new(m.x / (ext.x * 0.5).max(1e-3), m.z / (ext.z * 0.5).max(1e-3)).abs().max_element();
            let amt = amount * (1.0 - falloff * e.clamp(0.0, 1.0) * 0.85);
            let cs = seed ^ (ix as u32).wrapping_mul(73856093) ^ (iz as u32).wrapping_mul(19349663);
            let raw = styles::expand_raw(w, s, slo, shi + Vec3::splat(vox), cs, amt);
            ops.extend(presets::guard(w, raw, presets::PRESERVE_DEFAULT).into_iter().filter(|o| !matches!(o.kind, RuinKind::Settle)));
        }
    }
    ops.push(RuinOp { kind: RuinKind::Settle, at: ctr.to_array(), radius: ext.x.max(ext.z) * 0.5 + 1.0, strength: 1.0, seed });
    ops
}

/// One area run on the world (no undo bookkeeping): the batched bridge call, debris capped to the largest stones.
pub fn run_box(w: &mut World, ov: &mut Overlays, lo: Vec3, hi: Vec3, look: Look, seed: u32, amount: f32, falloff: f32) -> (Applied, AreaTimes) {
    let (mut a, tm) = ruin_bridge::apply_area(w, ov, lo, hi, |ea, l, h| expand(ea, look, l, h, seed, amount, falloff), false);
    cap_debris(&mut a);
    (a, tm)
}

fn cap_debris(a: &mut Applied) {
    if a.debris.len() > MAX_DEBRIS {
        a.debris.sort_by(|x, y| y.size.total_cmp(&x.size));
        a.debris.truncate(MAX_DEBRIS);
    }
}

fn report(short: &str, a: &Applied, tm: &AreaTimes) -> String {
    format!(
        "{short}: {} voxels, {} ops, {} debris, {} overlay cells, {} decals in {:.0} ms (copy {:.0} [{} chunks], expand {:.0}, ops {:.0}, write {:.0})",
        a.edit.len(),
        tm.n_ops,
        a.debris.len(),
        a.overlay.cells.len(),
        a.overlay.decals.len(),
        tm.total,
        tm.copy,
        tm.chunks,
        tm.expand,
        tm.ops,
        tm.write
    )
}

/// Starts a run: the region copy on this thread, expand + ops on a worker thread (`poll` finishes it).
fn start(st: &mut AreaState, w: &mut World, ov: &Overlays, lo: Vec3, hi: Vec3, k: usize) {
    let look = AREA_TOOLS[k].2;
    let seed = st.seed ^ ((lo.x * 2.0) as i32 as u32).wrapping_mul(73856093) ^ ((lo.z * 2.0) as i32 as u32).wrapping_mul(19349663);
    let (amount, falloff) = (st.amount, st.falloff);
    let job = ruin_bridge::area_begin(w, ov, lo, hi, false);
    let handle = std::thread::spawn(move || job.run(move |ea, l, h| expand(ea, look, l, h, seed, amount, falloff)));
    st.job = Some(Job { handle, k, lo, hi, t: std::time::Instant::now() });
}

/// Update system: finishes a run whose worker is done (overlay diffs + one voxel write-back on the main thread)
/// and pushes ONE undo step "Ruin Area: <look>" (voxels + overlay diff + debris rubble props), spawning the props.
pub fn poll(
    mut rt: ResMut<RuinTool>,
    mut vw: ResMut<crate::state::Vw>,
    mut ov: ResMut<Overlays>,
    mut hist: ResMut<History>,
    pa: Option<Res<PropAssets>>,
    pieces: Query<(&crate::arch::Piece, &crate::arch::PieceBounds)>,
    mut commands: Commands,
) {
    if !rt.area.job.as_ref().is_some_and(|j| j.handle.is_finished()) {
        return;
    }
    let Some(job) = rt.area.job.take() else { return };
    let (name, short, _) = AREA_TOOLS[job.k];
    let Ok(done) = job.handle.join() else {
        rt.area.last = format!("{short}: the ruin worker failed, nothing changed");
        return;
    };
    let (mut a, tm) = ruin_bridge::area_finish(&mut vw.0, &mut ov, done, false);
    cap_debris(&mut a);
    rt.area.hover = None;
    let msg = format!("{} | main thread {:.0} ms", report(short, &a, &tm), tm.copy + tm.write);
    info!("ruin area {msg}");
    let mut step = ruin_bridge::step_of(a, label(name));
    // architecture details inside the box decay with it
    let (old, new) = crate::arch::decay_box(pieces.iter(), job.lo, job.hi, 0.35, &mut commands);
    step.arch_del = old;
    step.arch = new;
    if !(step.edit.is_empty() && step.overlay.is_empty() && step.props.is_empty() && step.arch.is_empty()) {
        if let Some(pa) = &pa {
            for &(kind, p, yaw) in &step.props {
                crate::props::spawn(&mut commands, pa, kind, p, yaw);
            }
        }
        hist.undo.push(step);
        hist.redo.clear();
    }
    rt.area.last = msg;
}

/// RUIN handler for the area tools: drag / click box, gizmo, run start, status line (returned).
#[allow(clippy::too_many_arguments)]
pub fn aim(rt: &mut RuinTool, w: &mut World, ov: &Overlays, gizmos: &mut Gizmos, name: &str, hit: IVec3, mouse: &ButtonInput<MouseButton>, grabbed: bool) -> String {
    let Some(k) = index(name) else { return String::new() };
    let short = AREA_TOOLS[k].1;
    let st = &mut rt.area;
    if let Some(j) = &st.job {
        gizmos.cube(Transform::from_translation((j.lo + j.hi) * 0.5).with_scale(j.hi - j.lo), Color::srgb(1.0, 0.3, 0.15));
        st.drag = None;
        return format!("RUIN AREA {}: working... {:.1} s", AREA_TOOLS[j.k].1, j.t.elapsed().as_secs_f32());
    }
    let p = (hit.as_vec3() + Vec3::splat(0.5)) * VOXEL;
    if grabbed && mouse.just_pressed(MouseButton::Left) {
        st.drag = Some(p);
    }
    let dragging = st.drag.filter(|a| Vec2::new(p.x - a.x, p.z - a.z).length() > 1.0);
    let (lo, hi, col) = match dragging {
        Some(a) => {
            let (lo, hi) = drag_box(w, a, p, 4);
            (lo, hi, Color::srgb(1.0, 0.55, 0.2))
        }
        None => {
            let (lo, hi) = click_box(st, w, hit, p);
            (lo, hi, Color::srgba(0.95, 0.9, 0.8, 0.9))
        }
    };
    gizmos.cube(Transform::from_translation((lo + hi) * 0.5).with_scale(hi - lo), col);
    gizmos.sphere(Isometry3d::from_translation(p), 0.12, Color::srgb(1.0, 0.9, 0.6));
    if st.drag.is_some() && !mouse.pressed(MouseButton::Left) {
        st.drag = None;
        let (lo, hi) = match dragging {
            Some(a) => drag_box(w, a, p, 1),
            None => (lo, hi),
        };
        start(st, w, ov, lo, hi, k);
        let e = hi - lo;
        return format!("RUIN AREA {short}: working... {:.0} x {:.0} x {:.0} m", e.x, e.y, e.z);
    }
    let e = hi - lo;
    format!(
        "RUIN AREA {short}: drag a box or click a structure ({:.0} x {:.0} x {:.0} m)  intensity {:.2} (wheel)  edge falloff {:.1} (Ctrl+wheel)  seed {}   {}",
        e.x, e.y, e.z, st.amount, st.falloff, st.seed, st.last
    )
}

/// Panel section (shown while an area tool is current): look, intensity, edge falloff, seed reroll.
/// A Ruin Area look's tooltip.
fn look_tip(l: &Look) -> &'static str {
    match l {
        Look::P(_) => "A damage preset: weathers and breaks everything in the area one way (in brackets), with its debris",
        _ => "A game's ruined look: that world's damage, debris and dressing over the whole area",
    }
}

const LOOK_TIP: &str = "The ruin look painted over the area. The presets age or damage it one way; the game styles (ER, BB, DS1, DeS) copy that world's ruins";

pub fn panel_ui(ui: &mut egui::Ui, rt: &mut RuinTool, tool: &mut Tool, cat: &Catalogue) {
    let r = tool.row;
    let Some(row) = cat.0.get(r) else { return };
    let Some(k) = tool.col.get(r).and_then(|c| row.entries.get(*c)).and_then(|e| index(e.name)) else { return };
    egui::CollapsingHeader::new("Ruin Area").default_open(true).show(ui, |ui| {
        let mut pick = k;
        let combo = egui::ComboBox::from_label("look")
            .selected_text(label(AREA_TOOLS[k].0).trim_start_matches("Ruin Area: "))
            .show_ui(ui, |ui| {
                for (i, t) in AREA_TOOLS.iter().enumerate() {
                    ui.selectable_value(&mut pick, i, t.0.trim_start_matches("Ruin Area: ")).on_hover_text(look_tip(&t.2));
                }
            })
            .response
            .on_hover_text(LOOK_TIP);
        if crate::thumbs::tip_forced() {
            combo.show_tooltip_ui(|ui| {
                ui.label(LOOK_TIP);
            });
        }
        if pick != k {
            if let Some(c) = row.entries.iter().position(|e| e.name == AREA_TOOLS[pick].0) {
                tool.col[r] = c;
            }
        }
        ui.add(egui::Slider::new(&mut rt.area.amount, 0.1..=1.0).text("intensity")).on_hover_text("How hard the area is ruined: 0.1 a light weathering, 1.0 heavy damage (the wheel sets it too)");
        ui.add(egui::Slider::new(&mut rt.area.falloff, 0.0..=1.0).text("edge falloff")).on_hover_text("How softly the ruin fades out towards the area's edge: 0 a hard edge, 1 the softest (Ctrl+wheel)");
        ui.horizontal(|ui| {
            ui.label(format!("seed {}", rt.area.seed)).on_hover_text("The random pattern: the same seed and settings give the same ruin");
            if ui.button("Reroll").on_hover_text("A new random pattern with the same look and settings").clicked() {
                rt.area.reroll();
            }
        });
        ui.label(egui::RichText::new("drag a box on the ground or click a structure; one undo step").weak().size(11.0))
            .on_hover_text("Drag on the ground for a box that follows the terrain, or click a building to ruin all of it; Y undoes the whole area at once");
        if !rt.area.last.is_empty() {
            ui.label(egui::RichText::new(&rt.area.last).weak().size(11.0));
        }
    });
}

/// First solid voxel top (m) under (x, z), scanning down from `from` m.
fn ground_y(w: &World, x: f32, z: f32, from: f32) -> f32 {
    let (ix, iz) = ((x / VOXEL).floor() as i32, (z / VOXEL).floor() as i32);
    let top = (from / VOXEL).floor() as i32;
    (0..=top).rev().find(|&y| w.get(IVec3::new(ix, y, iz)).solid()).map_or(from - 8.0, |y| (y + 1) as f32 * VOXEL)
}

/// Shots demo, only with `WP_AREA_DEMO` set: the same path as the tool on the hamlet. A dragged 26 m box over the
/// hamlet centre (Abandoned) and a clicked structure (Old Yharnam style); debris goes to `Overlays::pending`.
pub fn demo(w: &mut World, ov: &mut Overlays, kits: &[(&str, IVec3, IVec3)], hamlet: Vec3) -> Vec<String> {
    let mut log = vec![];
    if std::env::var_os("WP_AREA_DEMO").is_none() {
        return log;
    }
    let corner = |dx: f32, dz: f32| {
        let (x, z) = (hamlet.x + dx, hamlet.z + dz);
        Vec3::new(x, ground_y(w, x, z, hamlet.y + 60.0), z)
    };
    let (a, b) = (corner(-13.0, -13.0), corner(13.0, 13.0));
    let (lo, hi) = drag_box(w, a, b, 1);
    let (ap, tm) = run_box(w, ov, lo, hi, Look::P(Preset::AbandonedCenturies), 11, 0.85, 0.5);
    log.push(format!("ruin area demo drag {lo:.1?}..{hi:.1?} {}", report("A.Abandoned", &ap, &tm)));
    ov.pending.extend(ruin_bridge::step_of(ap, "Ruin Area: Abandoned").props);
    let pick = kits.iter().find(|k| k.0 == "Gatehouse").or(kits.first());
    if let Some(&(name, klo, khi)) = pick {
        let c = (klo + khi) / 2;
        let start = (klo.y..=khi.y).map(|y| IVec3::new(c.x, y, c.z)).chain((klo.x..=khi.x).map(|x| IVec3::new(x, klo.y + 2, c.z))).find(|v| is_build(w, *v));
        if let Some((slo, shi)) = start.and_then(|s| structure(w, s, 250_000)) {
            let (lo, hi) = (slo.as_vec3() * VOXEL - Vec3::ONE, (shi + IVec3::ONE).as_vec3() * VOXEL + Vec3::ONE);
            let (ay, tm) = run_box(w, ov, lo, hi, Look::S(Style::OldYharnam), 23, 0.9, 0.3);
            log.push(format!("ruin area demo click {name} {}", report("A.Yharnam", &ay, &tm)));
            ov.pending.extend(ruin_bridge::step_of(ay, "Ruin Area: Old Yharnam").props);
        }
    }
    log
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voxel::{Vox, AIR};

    /// 64 x 64 m flat ground (top 4.1 m) with a walled hall, a bigger roofed house and a solid tower.
    fn town() -> World {
        let mut w = World::default();
        for z in 0..128 {
            for x in 0..128 {
                for y in 0..60 {
                    let yc = (y as f32 + 0.5) * VOXEL;
                    let dm = 4.1 - yc;
                    let den = (0.5 + dm / VOXEL).clamp(0.0, 1.0);
                    let v = if den <= 0.0 { AIR } else { Vox { mat: if dm > 1.0 { 3 } else { 1 }, den: (den * 255.0) as u8 } };
                    w.set_raw(IVec3::new(x, y, z), v);
                }
            }
        }
        let mut walls = |x0: i32, x1: i32, z0: i32, z1: i32, top: i32| {
            for z in z0..z1 {
                for x in x0..x1 {
                    for y in 8..top {
                        let wall = x < x0 + 2 || x >= x1 - 2 || z < z0 + 2 || z >= z1 - 2 || y >= top - 1;
                        if wall {
                            w.set_raw(IVec3::new(x, y, z), Vox { mat: 11, den: 255 });
                        }
                    }
                }
            }
        };
        walls(20, 40, 20, 36, 22);
        walls(56, 76, 44, 68, 26);
        walls(88, 96, 20, 28, 40);
        w
    }

    fn snapshot(w: &World) -> Vec<Vox> {
        let mut v = vec![];
        for z in -8..136 {
            for y in -4..72 {
                for x in -8..136 {
                    v.push(w.get(IVec3::new(x, y, z)));
                }
            }
        }
        v
    }

    #[test]
    fn structure_bounds_and_drag_box() {
        let w = town();
        assert_eq!(structure(&w, IVec3::new(20, 10, 25), 1_000_000), Some((IVec3::new(20, 8, 20), IVec3::new(39, 21, 35))));
        assert_eq!(structure(&w, IVec3::new(30, 10, 28), 1000), None, "inside the hall is air");
        let (lo, hi) = drag_box(&w, Vec3::new(8.0, 4.0, 8.0), Vec3::new(24.0, 4.0, 24.0), 1);
        assert!((hi.y - 12.0).abs() < 1e-3 && (lo.y - 2.0).abs() < 1e-3, "box y {lo} {hi}");
        assert_eq!(label(AREA_TOOLS[0].0), "Ruin Area: Abandoned");
        assert!(AREA_TOOLS.iter().all(|t| index(t.0).is_some()));
    }

    #[test]
    fn area_run_is_one_step_and_undoes() {
        for (look, nm) in [(Look::P(Preset::AbandonedCenturies), "abandoned"), (Look::S(Style::Stormveil), "stormveil")] {
            let mut w = town();
            let mut ov = Overlays::default();
            let before = snapshot(&w);
            let (a, tm) = run_box(&mut w, &mut ov, Vec3::new(6.0, 2.0, 6.0), Vec3::new(42.0, 21.0, 38.0), look, 7, 0.9, 0.5);
            println!("area {nm}: {}", report(nm, &a, &tm));
            assert!(tm.n_ops > 10 && !a.edit.is_empty(), "{nm}: ops {} edit {}", tm.n_ops, a.edit.len());
            let st = ruin_bridge::step_of(a, "Ruin Area: test");
            assert!(st.props.len() <= MAX_DEBRIS);
            for (p, v) in st.edit.iter().rev() {
                w.set(*p, *v);
            }
            ov.apply(&st.overlay, false);
            assert!(snapshot(&w) == before, "{nm}: undo restores every voxel");
            assert_eq!(ov.cell_count(), 0, "{nm}: undo clears the overlay store");
        }
    }

    #[test]
    fn threaded_run_applies_and_undoes() {
        let mut w = town();
        let mut ov = Overlays::default();
        let before = snapshot(&w);
        let look = Look::S(Style::OldYharnam);
        let job = ruin_bridge::area_begin(&mut w, &ov, Vec3::new(26.0, 2.0, 20.0), Vec3::new(40.0, 15.0, 36.0), false);
        let done = std::thread::spawn(move || job.run(move |ea, l, h| expand(ea, look, l, h, 9, 0.8, 0.4))).join().expect("worker");
        let (mut a, tm) = ruin_bridge::area_finish(&mut w, &mut ov, done, false);
        cap_debris(&mut a);
        println!("area threaded: {}", report("yharnam", &a, &tm));
        assert!(!a.edit.is_empty() && !a.overlay.is_empty());
        let st = ruin_bridge::step_of(a, "Ruin Area: Old Yharnam");
        for (p, v) in st.edit.iter().rev() {
            w.set(*p, *v);
        }
        ov.apply(&st.overlay, false);
        assert!(snapshot(&w) == before && ov.cell_count() == 0 && ov.decal_count() == 0);
    }

    #[test]
    fn clean_brush_removes_channel_and_undoes() {
        use crate::overlay::BLOOD;
        let mut w = town();
        let mut ov = Overlays::default();
        let at = Vec3::new(9.0, 5.5, 14.0);
        let op = RuinOp { kind: RuinKind::Blood { dir: [1.0, -0.2, 0.0] }, at: at.to_array(), radius: 2.5, strength: 1.0, seed: 3 };
        ruin_bridge::apply_op_ov(&mut w, &mut ov, &op, false);
        let all = |ov: &Overlays| {
            let mut v = ov.cells_in(IVec3::splat(-8), IVec3::splat(140));
            v.sort_by_key(|c| (c.0.x, c.0.y, c.0.z));
            v
        };
        let (cells0, decals0) = (all(&ov), ov.decal_count());
        assert!(cells0.iter().any(|c| c.1[BLOOD] > 0), "blood written");
        assert!(ruin_bridge::clean(&mut ov, "Chip", at, 6.0).is_none(), "geometry tools do not clean");
        let d = ruin_bridge::clean(&mut ov, "Blood", at, 6.0).expect("blood to clean");
        let near = |iv: IVec3| ((iv.as_vec3() + 0.5) * VOXEL).distance(at) < 4.0;
        assert!(all(&ov).iter().all(|c| c.1[BLOOD] == 0 || !near(c.0)), "no blood left inside the brush");
        assert!(d.removed.len() <= decals0);
        ov.apply(&d, false);
        assert!(all(&ov) == cells0 && ov.decal_count() == decals0, "undo restores cells and drip decals");
        ov.apply(&d, true);
        assert_eq!(ov.decal_count(), decals0 - d.removed.len(), "redo removes them again");
    }
}
