//! Sprite stamps for side view (F6): the pieces cut from the pixel-art sheets (`spritecut`, in
//! assets/sprites) stand as flat cards on the active depth layer, so a level mixes built
//! geometry with painted arches, stairs, railings, lamps and backdrops, each layer sliding at
//! its own parallax. Pick a piece in the Sprites box: a click puts one down (centred on the
//! pointer), a drag lays a path of copies along the drag (floors and bridges sideways, ladders
//! and chains upward, stairs on the diagonal), right-click takes the card under the pointer
//! away, Ctrl+Z takes back the last click or path, [ / ] scale, Esc puts the stamp away.
//! The cards are saved with the map (`sprites.txt`). A card put on the play plane with "solid"
//! ticked is ground for the player: its opaque pixels, in 8 px cells, carry and stop it.

use crate::state::{CamRig, Tool};
use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_egui::{egui, EguiContexts};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

/// metres per sheet pixel at scale 1 (a 190 px door stands 3 m)
const M_PER_PX: f32 = 1.0 / 64.0;

static ARMED: AtomicBool = AtomicBool::new(false);
/// sheet pixels per collision cell
const CELL_PX: u32 = 8;

/// A solid card's collision: where it stands and its opaque cells (rows top-down).
struct Solid {
    min: Vec2,
    size: Vec2,
    flip: bool,
    mw: usize,
    mh: usize,
    mask: Arc<Vec<bool>>,
}

static SOLIDS: Mutex<Vec<Solid>> = Mutex::new(Vec::new());
/// where the walking player last stood (the canvas has no edge: a fall puts it back here)
static SAFE: Mutex<Option<Vec3>> = Mutex::new(None);

/// Remembers solid footing, or after a long fall (off the end of the level) gives it back.
pub fn safe_spot(c: Vec3, standing: bool) -> Option<Vec3> {
    let mut s = SAFE.lock().unwrap();
    if standing {
        *s = Some(c);
        return None;
    }
    (c.y < -40.0).then(|| s.unwrap_or(c + Vec3::Y * 80.0))
}

fn mask_of(img: &image::RgbaImage) -> (usize, usize, Arc<Vec<bool>>) {
    let (w, h) = img.dimensions();
    let (mw, mh) = (w.div_ceil(CELL_PX) as usize, h.div_ceil(CELL_PX) as usize);
    let mut m = vec![false; mw * mh];
    for cy in 0..mh as u32 {
        for cx in 0..mw as u32 {
            let (mut n, mut t) = (0, 0);
            for y in cy * CELL_PX..((cy + 1) * CELL_PX).min(h) {
                for x in cx * CELL_PX..((cx + 1) * CELL_PX).min(w) {
                    t += 1;
                    n += (img.get_pixel(x, y)[3] >= 128) as u32;
                }
            }
            m[(cy * mw as u32 + cx) as usize] = n * 2 >= t;
        }
    }
    (mw, mh, Arc::new(m))
}

/// A solid card's opaque pixels cover this point of the play plane.
pub fn solid_at(p: Vec2) -> bool {
    SOLIDS.lock().unwrap().iter().any(|s| {
        let mut u = (p - s.min) / s.size;
        if u.x < 0.0 || u.y < 0.0 || u.x >= 1.0 || u.y >= 1.0 {
            return false;
        }
        if s.flip {
            u.x = 1.0 - u.x;
        }
        let (cx, cy) = (((u.x * s.mw as f32) as usize).min(s.mw - 1), (((1.0 - u.y) * s.mh as f32) as usize).min(s.mh - 1));
        s.mask[cy * s.mw + cx]
    })
}

/// The player's feet rest on a solid card.
pub fn standing(c: Vec3, half: Vec3) -> bool {
    let f = c.y - half.y - 0.08;
    [-0.9, 0.0, 0.9].iter().any(|k| solid_at(Vec2::new(c.x + half.x * k, f)))
}

/// Walking on the play plane among solid cards: stops the body at their sides (knee to head),
/// stands it on the highest top under its feet (stepping up to 0.5 m) and stops it at a
/// ceiling. `prev` is where the body was before this frame's move. Returns whether it stands.
pub fn collide(c: &mut Vec3, vel: &mut Vec3, prev: Vec3, half: Vec3) -> bool {
    if SOLIDS.lock().unwrap().is_empty() {
        return false;
    }
    let hw = half.x * 0.9;
    let dx = c.x - prev.x;
    if dx != 0.0 {
        let sx = c.x + hw * dx.signum();
        if [-0.45, 0.0, 0.8].iter().any(|k| solid_at(Vec2::new(sx, c.y + half.y * k))) {
            c.x = prev.x;
            vel.x = 0.0;
        }
    }
    if vel.y > 0.0 {
        if solid_at(Vec2::new(c.x, c.y + half.y)) {
            c.y = prev.y;
            vel.y = 0.0;
        }
        return false;
    }
    let f = c.y - half.y;
    let step = 1.0 / 16.0;
    let top = [c.x - hw, c.x, c.x + hw]
        .iter()
        .filter_map(|&x| {
            if solid_at(Vec2::new(x, f + 0.5)) {
                return None;
            }
            let mut y = f + 0.5;
            while y > f - 0.12 {
                y -= step;
                if solid_at(Vec2::new(x, y)) {
                    return Some(y + step);
                }
            }
            None
        })
        .fold(None, |a: Option<f32>, b| Some(a.map_or(b, |a| a.max(b))));
    if let Some(t) = top {
        c.y = t + half.y;
        vel.y = 0.0;
        return true;
    }
    false
}

/// A sprite stamp is in hand: the build tools leave the clicks to it.
pub fn armed() -> bool {
    ARMED.load(Relaxed)
}

struct Def {
    name: String,
    sheet: u32,
    px: Vec2,
}

#[derive(Resource, Default)]
pub struct Sprites {
    defs: Vec<Def>,
    by_name: HashMap<String, usize>,
    loaded: bool,
    sheets: u32,
    sheet: u32,
    pick: Option<usize>,
    scale: f32,
    flip: bool,
    /// new cards on the play plane are ground
    solid: bool,
    masks: HashMap<usize, (usize, usize, Arc<Vec<bool>>)>,
    thumbs: HashMap<usize, Option<egui::TextureId>>,
    mats: HashMap<usize, Handle<StandardMaterial>>,
    unit: Handle<Mesh>,
    undo: Vec<Vec<Entity>>,
    drag: Option<Vec3>,
    placed: u32,
    /// cards changed last frame: save once the commands have landed
    dirty: bool,
    rebuild_after_load: bool,
}

#[derive(Component)]
pub struct Card {
    def: usize,
    size: Vec2,
    solid: bool,
}

fn dir() -> Option<std::path::PathBuf> {
    crate::textures::asset_path("assets/sprites/index.txt").and_then(|p| p.parent().map(|d| d.to_path_buf()))
}

impl Sprites {
    fn load_defs(&mut self) {
        self.loaded = true;
        self.scale = 1.0;
        self.solid = true;
        let Some(d) = dir() else { return };
        for line in std::fs::read_to_string(d.join("index.txt")).unwrap_or_default().lines() {
            let f: Vec<&str> = line.split_whitespace().collect();
            if let [n, s, w, h] = f.as_slice() {
                let s: u32 = s.parse().unwrap_or(0);
                self.sheets = self.sheets.max(s + 1);
                self.by_name.insert(n.to_string(), self.defs.len());
                self.defs.push(Def { name: n.to_string(), sheet: s, px: Vec2::new(w.parse().unwrap_or(1.0), h.parse().unwrap_or(1.0)) });
            }
        }
    }

    fn mat(&mut self, i: usize, images: &mut Assets<Image>, mats: &mut Assets<StandardMaterial>) -> Option<Handle<StandardMaterial>> {
        if let Some(m) = self.mats.get(&i) {
            return Some(m.clone());
        }
        let img = image::open(dir()?.join(format!("{}.png", self.defs[i].name))).ok()?;
        self.masks.insert(i, mask_of(&img.to_rgba8()));
        let mut im = Image::from_dynamic(img, true, RenderAssetUsages::RENDER_WORLD);
        im.sampler = ImageSampler::nearest();
        let base = images.add(im);
        // the relief maps spritecut made (linear): parallax depth and normals, lit like the
        // voxel textures; the emissive share keeps the painted light when the sun is behind
        let mut lin = |k: &str| -> Option<Handle<Image>> {
            let img = image::open(dir()?.join(format!("{}_{k}.png", self.defs[i].name))).ok()?;
            let mut im = Image::from_dynamic(img, false, RenderAssetUsages::RENDER_WORLD);
            im.sampler = ImageSampler::nearest();
            Some(images.add(im))
        };
        let (normal, depth) = (lin("n"), lin("d"));
        let m = mats.add(StandardMaterial {
            base_color_texture: Some(base.clone()),
            emissive_texture: Some(base),
            emissive: LinearRgba::rgb(0.45, 0.45, 0.45),
            normal_map_texture: normal,
            depth_map: depth,
            parallax_depth_scale: 0.04,
            max_parallax_layer_count: 16.0,
            perceptual_roughness: 0.85,
            reflectance: 0.2,
            alpha_mode: AlphaMode::Mask(0.5),
            cull_mode: None,
            double_sided: true,
            ..default()
        });
        self.mats.insert(i, m.clone());
        Some(m)
    }
}

fn save(q: &Query<(Entity, &Card, &Transform)>, defs: &[Def]) {
    let Some(path) = crate::side::map_file("sprites.txt") else { return };
    let mut s = String::new();
    for (_, c, t) in q.iter() {
        let p = t.translation;
        s += &format!("{} {} {} {} {} {} {}\n", defs[c.def].name, p.x, p.y, p.z, t.scale.x, t.scale.y, c.solid as u8);
    }
    if let Err(e) = crate::persistence::atomic_write(std::path::Path::new(&path), s.as_bytes()) {
        error!("Could not save sprites: {e}");
        crate::ui::toast(format!("Sprite save failed: {e}"));
    }
}

/// The stamp under the pointer in side view: places, paths, removes and undoes cards.
#[allow(clippy::too_many_arguments)]
pub fn sprite_place(
    mut sp: ResMut<Sprites>,
    mut tool: ResMut<Tool>,
    ps: Res<crate::panel::PanelState>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    win: Single<&Window, With<PrimaryWindow>>,
    cam: Query<(&Camera, &GlobalTransform), With<CamRig>>,
    cards: Query<(Entity, &Card, &Transform)>,
    mut images: ResMut<Assets<Image>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
    mut gizmos: Gizmos,
    session: Res<crate::runtime::Session>,
) {
    if !sp.loaded {
        sp.load_defs();
        sp.unit = meshes.add(Mesh::from(Rectangle::new(1.0, 1.0)).with_generated_tangents().unwrap());
        // the map's saved cards
        let path = crate::side::map_file("sprites.txt").unwrap_or_default();
        for line in std::fs::read_to_string(path).unwrap_or_default().lines() {
            let f: Vec<&str> = line.split_whitespace().collect();
            let v: Vec<f32> = f.iter().skip(1).filter_map(|x| x.parse().ok()).collect();
            let (Some(&i), [x, y, z, sx, sy, rest @ ..]) = (f.first().and_then(|n| sp.by_name.get(*n)), v.as_slice()) else { continue };
            let Some(m) = sp.mat(i, &mut images, &mut mats) else { continue };
            commands.spawn((Mesh3d(sp.unit.clone()), MeshMaterial3d(m), Transform::from_xyz(*x, *y, *z).with_scale(Vec3::new(*sx, *sy, 1.0)), Card { def: i, size: Vec2::new(sx.abs(), *sy), solid: rest.first() == Some(&1.0) }));
        }
        sp.rebuild_after_load = true;
        return;
    }
    if sp.dirty || sp.rebuild_after_load {
        // Loading is read-only; only an authored edit requests persistence.
        if sp.dirty { save(&cards, &sp.defs); }
        sp.dirty = false;
        sp.rebuild_after_load = false;
        // the play plane's solid cards, for the walking player
        let pz = crate::side::play_z();
        *SOLIDS.lock().unwrap() = cards
            .iter()
            .filter(|(_, c, t)| c.solid && (t.translation.z - pz).abs() < 1.0)
            .filter_map(|(_, c, t)| {
                let (mw, mh, mask) = sp.masks.get(&c.def)?.clone();
                Some(Solid { min: t.translation.truncate() - c.size * 0.5, size: c.size, flip: t.scale.x < 0.0, mw, mh, mask })
            })
            .collect();
    }
    let on = !session.playing() && crate::side::on() && tool.show_ui && sp.pick.is_some();
    ARMED.store(on, Relaxed);
    if !on {
        sp.drag = None;
        return;
    }
    let i = sp.pick.unwrap();
    if keys.just_pressed(KeyCode::Escape) {
        sp.pick = None;
        tool.msg = "Sprite stamp put away".into();
        return;
    }
    if keys.just_pressed(KeyCode::BracketLeft) || keys.just_pressed(KeyCode::BracketRight) {
        let k = if keys.just_pressed(KeyCode::BracketRight) { 1.25 } else { 0.8 };
        sp.scale = (sp.scale * k).clamp(0.1, 12.0);
        tool.msg = format!("Sprite scale x{:.2}", sp.scale);
    }
    let ctrl = keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight);
    if ctrl && keys.just_pressed(KeyCode::KeyZ) {
        if let Some(batch) = sp.undo.pop() {
            for e in batch {
                commands.entity(e).despawn();
            }
            tool.msg = "Sprite undo".into();
            sp.dirty = true;
        }
    }
    let (Ok((camera, gt)), Some(c)) = (cam.single(), win.cursor_position()) else { return };
    if ps.over(Some(c)) {
        return;
    }
    let Ok(ray) = camera.viewport_to_world(gt, c) else { return };
    let Some(p) = crate::side::plane_point(ray.origin, ray.direction.as_vec3()) else { return };
    let size = sp.defs[i].px * M_PER_PX * sp.scale;
    // the path from the press to here: copies stepping by the piece's own width, height or
    // diagonal, whichever the drag's direction meets first
    let path = |a: Vec3, b: Vec3| -> Vec<Vec3> {
        let d = (b - a).truncate();
        if d.x.abs() < size.x * 0.5 && d.y.abs() < size.y * 0.5 {
            return vec![a];
        }
        let u = d.normalize();
        let t = (if u.x.abs() > 1e-3 { size.x / u.x.abs() } else { f32::MAX }).min(if u.y.abs() > 1e-3 { size.y / u.y.abs() } else { f32::MAX });
        let n = (d.length() / t).floor() as usize + 1;
        (0..n).map(|k| a + (u * t * k as f32).extend(0.0)).collect()
    };
    let at = sp.drag.unwrap_or(p);
    let col = Color::srgb(1.0, 0.85, 0.3);
    for q in path(at, p) {
        gizmos.rect(Isometry3d::from_translation(q), size, col);
    }
    if mouse.just_pressed(MouseButton::Left) {
        sp.drag = Some(p);
    }
    if mouse.just_released(MouseButton::Left) && sp.drag.is_some() {
        let Some(m) = sp.mat(i, &mut images, &mut mats) else { return };
        let flip = if sp.flip { -1.0 } else { 1.0 };
        let mut batch = Vec::new();
        for q in path(at, p) {
            // later cards a hair nearer, so overlaps don't flicker
            sp.placed += 1;
            let z = q.z + (sp.placed % 200) as f32 * 0.002;
            batch.push(commands.spawn((Mesh3d(sp.unit.clone()), MeshMaterial3d(m.clone()), Transform::from_xyz(q.x, q.y, z).with_scale(Vec3::new(size.x * flip, size.y, 1.0)), Card { def: i, size, solid: sp.solid })).id());
        }
        tool.msg = format!("{} x{}", sp.defs[i].name, batch.len());
        sp.undo.push(batch);
        sp.drag = None;
        sp.dirty = true;
    }
    if mouse.just_pressed(MouseButton::Right) {
        // the nearest card on this layer whose rectangle holds the pointer
        let hit = cards.iter().filter(|(_, c, t)| (t.translation.z - p.z).abs() < 0.6 && (t.translation.truncate() - p.truncate()).abs().cmple(c.size * 0.5).all()).max_by(|a, b| a.2.translation.z.total_cmp(&b.2.translation.z));
        if let Some((e, c, _)) = hit {
            tool.msg = format!("Removed {}", sp.defs[c.def].name);
            commands.entity(e).despawn();
            sp.dirty = true;
        }
    }
}

/// The Sprites box (side view): a sheet at a time, its pieces as thumbnails to pick from.
pub fn sprite_ui(mut ctxs: EguiContexts, mut sp: ResMut<Sprites>, mut ps: ResMut<crate::panel::PanelState>, tool: Res<Tool>, mut images: ResMut<Assets<Image>>) -> Result {
    if !crate::side::on() || !tool.show_ui || sp.defs.is_empty() {
        return Ok(());
    }
    let ctx = ctxs.ctx_mut()?.clone();
    let sp = &mut *sp;
    let r = egui::Window::new("Sprites").anchor(egui::Align2::RIGHT_TOP, [-10.0, 60.0]).default_width(330.0).resizable(false).collapsible(true).show(&ctx, |ui| {
        ui.horizontal(|ui| {
            let mut s = sp.sheet as i32;
            ui.label("sheet");
            if ui.add(egui::DragValue::new(&mut s).range(0..=sp.sheets as i32 - 1)).changed() {
                sp.sheet = s as u32;
            }
            if ui.small_button("<").clicked() && sp.sheet > 0 {
                sp.sheet -= 1;
            }
            if ui.small_button(">").clicked() && sp.sheet + 1 < sp.sheets {
                sp.sheet += 1;
            }
            ui.add(egui::Slider::new(&mut sp.scale, 0.1..=12.0).logarithmic(true).text("scale"));
            ui.checkbox(&mut sp.flip, "flip");
            ui.checkbox(&mut sp.solid, "solid").on_hover_text("cards put on the play plane are ground the player walks on");
        });
        if ui.add_enabled(sp.pick.is_some(), egui::Button::new("put the stamp away (Esc)")).clicked() {
            sp.pick = None;
        }
        egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                let ids: Vec<usize> = (0..sp.defs.len()).filter(|i| sp.defs[*i].sheet == sp.sheet).collect();
                for i in ids {
                    let t = *sp.thumbs.entry(i).or_insert_with(|| {
                        let img = image::open(dir()?.join("thumbs").join(format!("{}.png", sp.defs[i].name))).ok()?;
                        let h = images.add(Image::from_dynamic(img, true, RenderAssetUsages::default()));
                        Some(ctxs.add_image(bevy_egui::EguiTextureHandle::Strong(h)))
                    });
                    let sel = sp.pick == Some(i);
                    let resp = match t {
                        Some(t) => ui.add(egui::Button::image(egui::Image::new(egui::load::SizedTexture::new(t, [56.0, 56.0]))).selected(sel)),
                        None => ui.add(egui::Button::new(&sp.defs[i].name).selected(sel)),
                    };
                    let px = sp.defs[i].px;
                    if resp.on_hover_text(format!("{} ({}x{} px)", sp.defs[i].name, px.x, px.y)).clicked() {
                        sp.pick = Some(i);
                    }
                }
            });
        });
        ui.weak("click: one - drag: a path - RMB: remove - Ctrl+Z - [ ]: scale");
    });
    if let Some(r) = r {
        let rr = r.response.rect;
        ps.rects.push(Rect::new(rr.min.x, rr.min.y, rr.max.x, rr.max.y));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solid_cards_carry_and_stop_the_player() {
        // a 4 x 1 m slab at x 0..4, y 0..1, with a 1 m high block on its right end
        let (mw, mh) = (8, 4);
        let mut m = vec![false; mw * mh];
        for cy in 0..mh {
            for cx in 0..mw {
                m[cy * mw + cx] = cy >= 2 || cx >= 6;
            }
        }
        *SOLIDS.lock().unwrap() = vec![Solid { min: Vec2::ZERO, size: Vec2::new(4.0, 2.0), flip: false, mw, mh, mask: Arc::new(m) }];
        let half = Vec3::new(0.3, 0.9, 0.3);
        // falling onto the slab: stands on its top (y = 1)
        let prev = Vec3::new(1.0, 2.0, 0.0);
        let (mut c, mut v) = (Vec3::new(1.0, 1.85, 0.0), Vec3::new(0.0, -5.0, 0.0));
        assert!(collide(&mut c, &mut v, prev, half));
        assert!((c.y - (1.0 + half.y)).abs() < 0.07 && v.y == 0.0, "{c}");
        assert!(standing(c, half));
        // walking right into the 1 m block: stopped
        let prev = c;
        let mut c2 = c + Vec3::X * 1.8;
        assert!(collide(&mut c2, &mut v, prev, half) && c2.x == prev.x, "{c2}");
        SOLIDS.lock().unwrap().clear();
    }
}
