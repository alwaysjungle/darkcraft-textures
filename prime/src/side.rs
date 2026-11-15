//! Side-scroller mode (F6): the camera faces down -z from a fixed side, so the map reads as a
//! 2D level with real depth. Every tool still builds in 3D; the depth layers are work planes at
//! set distances behind (or in front of) the play plane, as many as the map needs - sky and
//! vistas far back, mid-ground, back walls, the play plane, a foreground. Perspective gives each
//! layer its parallax: a far vista slides slower than the play plane, a foreground faster.
//! Walking (F3) on a side-view map is the platformer: A / D run along the play plane, Space jumps.

use crate::state::{CamRig, Tool};
use crate::voxel::VOXEL;
use bevy::prelude::*;
use bevy_egui::{egui, EguiContexts};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering::Relaxed};

/// A fov (f32 bits, 0 = none) the 3D view keeps from now on: look.compare sets its matched camera's
/// fov here, else the side-view lens guard below would put the first fov back the next frame.
pub static FOV_PIN: AtomicU32 = AtomicU32::new(0);
use std::sync::{Mutex, OnceLock};

pub struct Layer {
    pub name: String,
    /// depth of the plane (m) from the origin: 0 = the play plane, negative = behind it
    pub z: f32,
    /// the plane the player walks on (the first one ticked)
    pub play: bool,
}

static ON: AtomicBool = AtomicBool::new(false);
/// a 2D side-scroller map: side view stays on
static LOCK: AtomicBool = AtomicBool::new(false);
static ACTIVE: AtomicUsize = AtomicUsize::new(1);
static LAYERS: Mutex<Vec<Layer>> = Mutex::new(Vec::new());
static FILE: OnceLock<String> = OnceLock::new();
/// the walking camera's distance from the play plane (m, f32 bits)
/// world z of the layers' 0 (the map's middle unless set; f32 bits)
static ORIGIN: AtomicU32 = AtomicU32::new(0);
static DIST: AtomicU32 = AtomicU32::new(0x4200_0000); // 32.0
/// how far in front of the active plane the tools start looking (m): nearer layers never block it
const BAND: f32 = 3.0;

fn defaults() -> Vec<Layer> {
    [("Foreground", 5.0, false), ("Play", 0.0, true), ("Back wall", -3.0, false), ("Mid ground", -20.0, false), ("Far hills", -70.0, false), ("Vista", -220.0, false)]
        .into_iter()
        .map(|(n, z, play)| Layer { name: n.into(), z, play })
        .collect()
}

/// Reads the map's side-view settings (`side.txt` in its folder); a map without one starts
/// with the default layers and side view off, its origin at `origin` (the map's middle).
pub fn init(dir: &str, origin: f32) {
    ORIGIN.store(origin.to_bits(), Relaxed);
    let path = format!("{dir}/side.txt");
    let mut ls = Vec::new();
    for line in std::fs::read_to_string(&path).unwrap_or_default().lines() {
        let f: Vec<&str> = line.split('\t').collect();
        match f.as_slice() {
            ["on", v] => ON.store(*v == "1", Relaxed),
            ["lock", v] => LOCK.store(*v == "1", Relaxed),
            ["active", v] => ACTIVE.store(v.parse().unwrap_or(1), Relaxed),
            ["origin", v] => ORIGIN.store(v.parse::<f32>().unwrap_or(origin).to_bits(), Relaxed),
            ["dist", v] => DIST.store(v.parse::<f32>().unwrap_or(18.0).to_bits(), Relaxed),
            ["layer", n, z, p] => ls.push(Layer { name: n.to_string(), z: z.parse().unwrap_or(0.0), play: *p == "1" }),
            _ => {}
        }
    }
    if ls.is_empty() {
        ls = defaults();
    }
    if LOCK.load(Relaxed) {
        ON.store(true, Relaxed);
    }
    ACTIVE.store(ACTIVE.load(Relaxed).min(ls.len() - 1), Relaxed);
    *LAYERS.lock().unwrap() = ls;
    let _ = FILE.set(path);
}

fn save() {
    let Some(path) = FILE.get() else { return };
    let mut s = format!("on\t{}\nlock\t{}\nactive\t{}\norigin\t{}\ndist\t{}\n", on() as u8, LOCK.load(Relaxed) as u8, ACTIVE.load(Relaxed), origin(), dist());
    for l in LAYERS.lock().unwrap().iter() {
        s += &format!("layer\t{}\t{}\t{}\n", l.name.replace('\t', " "), l.z, l.play as u8);
    }
    let _ = std::fs::write(path, s);
}

/// A 2D side-scroller map (side view stays on, the world starts empty).
pub fn locked() -> bool {
    LOCK.load(Relaxed)
}

pub fn on() -> bool {
    ON.load(Relaxed)
}

fn origin() -> f32 {
    f32::from_bits(ORIGIN.load(Relaxed))
}

pub fn dist() -> f32 {
    f32::from_bits(DIST.load(Relaxed))
}

/// The wheel while walking: the camera closer to or further from the play plane.
pub fn zoom(steps: i32) {
    DIST.store((dist() * 0.88f32.powi(steps)).clamp(6.0, 120.0).to_bits(), Relaxed);
}

/// Depth of the active layer's plane (m).
pub fn plane_z() -> f32 {
    origin() + LAYERS.lock().unwrap().get(ACTIVE.load(Relaxed)).map_or(0.0, |l| l.z)
}

/// Depth of the plane the player walks on.
pub fn play_z() -> f32 {
    origin() + LAYERS.lock().unwrap().iter().find(|l| l.play).map_or(0.0, |l| l.z)
}

/// In side view the tools look for blocks from just in front of the active plane (so a
/// foreground in the way never catches the pointer): where that search starts, and how far.
pub fn ray_start(o: Vec3, d: Vec3) -> Option<(Vec3, f32)> {
    if !on() || d.z > -1e-3 {
        return None;
    }
    let t = ((plane_z() + BAND - o.z) / d.z).max(0.0);
    Some((o + d * t, (BAND * 2.0) / -d.z))
}

/// Where a ray meets the active plane.
pub fn plane_point(o: Vec3, d: Vec3) -> Option<Vec3> {
    let z = plane_z();
    (on() && d.z < -1e-3).then(|| o + d * ((z - o.z) / d.z)).filter(|p| (p.z - z).abs() < 1e-3 && (p - o).dot(d) > 0.0)
}

/// A file in the map's folder (next to `side.txt`).
pub fn map_file(name: &str) -> Option<String> {
    FILE.get().map(|f| f.replace("side.txt", name))
}

/// The active plane under the pointer, as a hit on a face looking at the camera: the voxel
/// just behind the plane and +z, so whatever a tool puts there stands on the plane.
pub fn plane_hit(o: Vec3, d: Vec3) -> Option<(IVec3, IVec3)> {
    if !on() || d.z > -1e-3 {
        return None;
    }
    let z = plane_z();
    let t = (z - o.z) / d.z;
    if t <= 0.0 {
        return None;
    }
    let p = o + d * t;
    let zc = (z / VOXEL).round() as i32;
    Some((IVec3::new((p.x / VOXEL).floor() as i32, (p.y / VOXEL).floor() as i32, zc - 1), IVec3::Z))
}

/// How fast a layer slides against the play plane as the walking camera moves (1 = with it).
fn parallax(z: f32, play: f32) -> f32 {
    let d = dist();
    d / (d - (z - play)).max(0.1)
}

/// F6 toggles side view; PageUp / PageDown pick the layer nearer / further; a grid shows the
/// active plane round the middle of the view.
#[allow(clippy::too_many_arguments)]
pub fn side_keys(keys: Res<ButtonInput<KeyCode>>, mut tool: ResMut<Tool>, ps: Res<crate::panel::PanelState>, cam: Query<&Transform, With<CamRig>>, mut proj: Query<&mut Projection, With<CamRig>>, mut fov0: Local<Option<f32>>, mut gizmos: Gizmos) {
    if keys.just_pressed(KeyCode::F6) && !ps.kb && LOCK.load(Relaxed) {
        tool.msg = "A 2D side-scroller map: it stays in side view".into();
    } else if keys.just_pressed(KeyCode::F6) && !ps.kb {
        ON.store(!on(), Relaxed);
        save();
        tool.msg = if on() {
            "Side view: a 2D level with depth - pick a depth layer (PgUp / PgDn or the layers box) and build on it; F3 walks the play plane (A / D, Space); F6 back to 3D".into()
        } else {
            "3D view - F6 for side view".into()
        };
    }
    // a long lens in side view: the play plane reads flat while the depth layers still slide
    if let Ok(mut p) = proj.single_mut() {
        if let Projection::Perspective(pp) = &mut *p {
            let pin = FOV_PIN.swap(0, Relaxed);
            if pin != 0 {
                *fov0 = Some(f32::from_bits(pin));
            }
            let base = *fov0.get_or_insert(pp.fov);
            let want = if on() { 0.42 } else { base };
            if (pp.fov - want).abs() > 1e-4 {
                pp.fov = want;
            }
        }
    }
    if !on() {
        return;
    }
    let n = LAYERS.lock().unwrap().len();
    let a = ACTIVE.load(Relaxed);
    let pick = if keys.just_pressed(KeyCode::PageUp) && a > 0 { Some(a - 1) } else if keys.just_pressed(KeyCode::PageDown) && a + 1 < n { Some(a + 1) } else { None };
    if let Some(i) = pick {
        ACTIVE.store(i, Relaxed);
        save();
        let ls = LAYERS.lock().unwrap();
        tool.msg = format!("Layer: {} ({:+.0} m)", ls[i].name, ls[i].z);
    }
    let Ok(c) = cam.single() else { return };
    if !tool.show_ui {
        return;
    }
    let z = plane_z();
    let depth = (c.translation.z - z).max(1.0);
    let step = if depth < 40.0 { 2.0 } else if depth < 160.0 { 8.0 } else { 32.0 };
    let half = Vec2::new(depth * 0.9, depth * 0.5);
    let (x0, x1) = (((c.translation.x - half.x) / step).floor() * step, c.translation.x + half.x);
    let (y0, y1) = (((c.translation.y - half.y) / step).floor() * step, c.translation.y + half.y);
    let col = Color::srgba(0.9, 0.85, 0.6, 0.12);
    let mut x = x0;
    while x <= x1 {
        gizmos.line(Vec3::new(x, y0, z), Vec3::new(x, y1, z), col);
        x += step;
    }
    let mut y = y0;
    while y <= y1 {
        gizmos.line(Vec3::new(x0, y, z), Vec3::new(x1, y, z), col);
        y += step;
    }
}

/// The depth-layers box (side view only): pick, rename, move, add and remove layers.
pub fn layers_ui(mut ctxs: EguiContexts, mut ps: ResMut<crate::panel::PanelState>, tool: Res<Tool>) -> Result {
    if !on() || !tool.show_ui {
        return Ok(());
    }
    let ctx = ctxs.ctx_mut()?;
    let mut changed = false;
    let r = egui::Window::new("Depth layers").anchor(egui::Align2::RIGHT_BOTTOM, [-10.0, -10.0]).resizable(false).collapsible(true).show(ctx, |ui| {
        let mut ls = LAYERS.lock().unwrap();
        let a = ACTIVE.load(Relaxed);
        // (not play_z(): this already holds the lock)
        let play = ls.iter().find(|l| l.play).map_or(0.0, |l| l.z);
        let mut remove = None;
        for (i, l) in ls.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                if ui.radio(a == i, "").clicked() {
                    ACTIVE.store(i, Relaxed);
                    changed = true;
                }
                changed |= ui.add(egui::TextEdit::singleline(&mut l.name).desired_width(96.0)).lost_focus();
                changed |= ui.add(egui::DragValue::new(&mut l.z).speed(0.25).range(-3000.0..=60.0).suffix(" m")).changed();
                changed |= ui.checkbox(&mut l.play, "play").on_hover_text("the plane the player walks on").changed();
                ui.weak(format!("x{:.2}", parallax(l.z, play))).on_hover_text("parallax: how fast it slides against the play plane");
                if ui.small_button("x").on_hover_text("remove this layer (its blocks stay)").clicked() {
                    remove = Some(i);
                }
            });
        }
        if let Some(i) = remove.filter(|_| ls.len() > 1) {
            ls.remove(i);
            ACTIVE.store(a.min(ls.len() - 1), Relaxed);
            changed = true;
        }
        ui.horizontal(|ui| {
            let z = ls.get(ACTIVE.load(Relaxed)).map_or(0.0, |l| l.z);
            if ui.button("+ behind").clicked() {
                let at = ls.iter().position(|l| l.z < z).unwrap_or(ls.len());
                let name = format!("Layer {}", ls.len() + 1);
                ls.insert(at, Layer { name, z: z - 10.0, play: false });
                ACTIVE.store(at, Relaxed);
                changed = true;
            }
            if ui.button("+ in front").clicked() {
                let at = ls.iter().position(|l| l.z <= z).unwrap_or(0);
                let name = format!("Layer {}", ls.len() + 1);
                ls.insert(at, Layer { name, z: z + 2.0, play: false });
                ACTIVE.store(at, Relaxed);
                changed = true;
            }
            if ui.button("sort").on_hover_text("nearest first").clicked() {
                let cur = ls.get(ACTIVE.load(Relaxed)).map(|l| l.z);
                ls.sort_by(|p, q| q.z.total_cmp(&p.z));
                if let Some(z) = cur {
                    ACTIVE.store(ls.iter().position(|l| l.z == z).unwrap_or(0), Relaxed);
                }
                changed = true;
            }
        });
        ui.weak("PgUp / PgDn layer - F3 walk the play plane - F6 3D");
    });
    if let Some(r) = r {
        let rr = r.response.rect;
        ps.rects.push(Rect::new(rr.min.x, rr.min.y, rr.max.x, rr.max.y));
    }
    if changed {
        save();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plane_hit_stands_on_the_plane() {
        *LAYERS.lock().unwrap() = defaults();
        ACTIVE.store(3, Relaxed);
        ON.store(true, Relaxed);
        let (o, d) = (Vec3::new(4.0, 6.0, 18.0), Vec3::new(0.1, -0.05, -1.0).normalize());
        let (h, n) = plane_hit(o, d).unwrap();
        let surface = (h.as_vec3() + Vec3::splat(0.5) + n.as_vec3() * 0.5) * VOXEL;
        assert!((surface.z - plane_z()).abs() < 1e-4, "{surface}");
        let (s, reach) = ray_start(o, d).unwrap();
        assert!((s.z - (plane_z() + BAND)).abs() < 1e-3 && reach > BAND);
        ON.store(false, Relaxed);
        assert!(plane_hit(o, d).is_none());
    }
}
