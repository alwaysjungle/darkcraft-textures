//! Maps: each map is a folder its level saves to (F5 / F9), started from a biome. The
//! `worlds` folder is the starting land; new maps go to maps/<name>/ with a map.txt (name,
//! biome, seed, size, height). The MAPS tab (left end of the mode bar) opens the Maps window:
//! open a map, or pick a biome (every biome has its spot, defined by its materials; the ones not built yet
//! show greyed) and make a new map. Opening relaunches the engine on that folder. A plain start
//! (no arguments) opens the platform (platform.rs, maps/platform); `--last` comes back to the
//! map opened last.

use crate::biomes::{self, BIOMES, GROUPS};
use bevy::app::AppExit;
use bevy::prelude::*;
use bevy_egui::{egui, EguiContexts};

pub const DIR: &str = "maps";
pub const LAST: &str = "worlds/last_map.txt";
/// The default start level's folder (platform.rs): what a plain start opens.
pub const PLATFORM: &str = "maps/platform";
pub const SIZES: [(f32, &str); 3] = [(512.0, "512 m"), (1024.0, "1 km"), (2048.0, "2 km")];

#[derive(Clone, Debug, PartialEq)]
pub struct MapInfo {
    pub name: String,
    pub dir: String,
    pub biome: String,
    pub seed: u32,
    pub size: f32,
    pub height: f32,
}

impl MapInfo {
    /// The starting land (the `worlds` folder).
    pub fn starting() -> MapInfo {
        MapInfo { name: "Starting land".into(), dir: "worlds".into(), biome: "temperate".into(), seed: 1337, size: 1024.0, height: 128.0 }
    }

    pub fn biome_name(&self) -> &'static str {
        biomes::by_id(&self.biome).map_or("?", |b| b.name)
    }
}

/// A file-safe folder name for a map.
pub fn stem(name: &str) -> String {
    name.trim().chars().map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).collect::<String>().trim_matches('_').to_string()
}

pub fn read(dir: &str) -> Option<MapInfo> {
    let txt = std::fs::read_to_string(format!("{dir}/map.txt")).ok()?;
    let mut m = MapInfo { dir: dir.to_string(), name: dir.rsplit(['/', '\\']).next().unwrap_or(dir).to_string(), ..MapInfo::starting() };
    for line in txt.lines() {
        let Some((k, v)) = line.split_once(' ') else { continue };
        let v = v.trim();
        match k {
            "name" => m.name = v.into(),
            "biome" => m.biome = v.into(),
            "seed" => m.seed = v.parse().ok()?,
            "size" => m.size = v.parse().ok()?,
            "height" => m.height = v.parse().ok()?,
            _ => {}
        }
    }
    Some(m)
}

fn write(m: &MapInfo) -> std::io::Result<()> {
    std::fs::create_dir_all(&m.dir)?;
    std::fs::write(format!("{}/map.txt", m.dir), format!("name {}\nbiome {}\nseed {}\nsize {}\nheight {}\n", m.name, m.biome, m.seed, m.size, m.height))
}

/// The starting land, then every map in maps/ by name.
pub fn list() -> Vec<MapInfo> {
    let mut v = vec![read("worlds").unwrap_or_else(MapInfo::starting)];
    if let Ok(rd) = std::fs::read_dir(DIR) {
        let mut ms: Vec<MapInfo> = rd.flatten().filter_map(|e| read(&format!("{DIR}/{}", e.file_name().to_string_lossy()))).collect();
        ms.sort_by_key(|m| m.name.to_lowercase());
        v.extend(ms);
    }
    v
}

/// Makes a new map's folder (not opened yet).
pub fn create(name: &str, biome: &str, seed: u32, size: f32) -> Result<MapInfo, String> {
    let st = stem(name);
    if st.is_empty() {
        return Err("give the new map a name".into());
    }
    if biomes::by_id(biome).and_then(|b| b.land).is_none() {
        return Err("that biome is not built yet".into());
    }
    let dir = format!("{DIR}/{st}");
    if std::path::Path::new(&dir).exists() {
        return Err(format!("there is already a map called {}", name.trim()));
    }
    let (size, height) = biomes::by_id(biome).and_then(|b| b.fixed).unwrap_or((size, 128.0));
    let m = MapInfo { name: name.trim().into(), dir, biome: biome.into(), seed, size, height };
    write(&m).map_err(|e| e.to_string())?;
    Ok(m)
}

/// Opens a map: remembers it for the next plain start and starts the engine on it (the
/// caller then ends this run).
pub fn launch(m: &MapInfo) -> Result<(), String> {
    let _ = std::fs::create_dir_all("worlds");
    std::fs::write(LAST, &m.dir).map_err(|e| e.to_string())?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut c = std::process::Command::new(exe);
    if m.dir != "worlds" {
        c.args(["--world", &m.dir]);
    }
    c.spawn().map_err(|e| e.to_string())?;
    Ok(())
}

/// Writes the platform's map.txt when it is missing (a fresh checkout or a dist folder).
pub fn ensure_platform() {
    if read(PLATFORM).is_none() {
        let _ = write(&MapInfo { name: "Platform".into(), dir: PLATFORM.into(), biome: "platform".into(), seed: 1, size: crate::platform::SIZE, height: 128.0 });
    }
}

/// The folder `--last` opens: the map opened last, while it is still there.
pub fn last_dir() -> Option<String> {
    let d = std::fs::read_to_string(LAST).ok()?.trim().to_string();
    (d != "worlds" && read(&d).is_some()).then_some(d)
}

#[derive(Resource)]
pub struct Maps {
    pub open: bool,
    pub current: MapInfo,
    list: Vec<MapInfo>,
    /// the biome picked for a new map (index into BIOMES)
    pick: usize,
    name: String,
    seed: u32,
    size: usize,
    msg: String,
    discard: bool,
    /// the History's step count at the last save (F5) or start
    saved: Option<u32>,
}

impl Default for Maps {
    fn default() -> Self {
        Maps { open: false, current: MapInfo::starting(), list: Vec::new(), pick: 0, name: String::new(), seed: 1, size: 1, msg: String::new(), discard: false, saved: None }
    }
}

impl Maps {
    pub fn mark_saved(&mut self, history: &crate::state::History) {
        self.saved = Some(history.next_id);
    }

    pub fn new(current: MapInfo) -> Maps {
        Maps { current, ..Default::default() }
    }

    /// Opens or closes the window (the list is re-read on opening).
    pub fn toggle(&mut self) {
        self.open = !self.open;
        if self.open {
            self.list = list();
            self.msg.clear();
            self.seed = (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |d| d.as_secs()) % 100_000) as u32;
        }
    }
}

pub fn maps_ui(mut ctxs: EguiContexts, mut mp: ResMut<Maps>, mut ps: ResMut<crate::panel::PanelState>, hist: Res<crate::state::History>, mut exit: MessageWriter<AppExit>) -> Result {
    let saved = *mp.saved.get_or_insert(hist.next_id);
    if !mp.open {
        return Ok(());
    }
    let ctx = ctxs.ctx_mut()?.clone();
    let unsaved = hist.next_id.saturating_sub(saved);
    let gold = egui::Color32::from_rgb(214, 170, 74);
    let mut go: Option<MapInfo> = None;
    let mut close = false;
    let shown = egui::Window::new("Maps").collapsible(false).resizable(false).default_width(780.0).anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0)).show(&ctx, |ui| {
        let cur = mp.current.clone();
        ui.label(egui::RichText::new(format!("This map: {}  ({}, {:.0} m, seed {})", cur.name, cur.biome_name(), cur.size, cur.seed)).strong());
        ui.separator();
        ui.label(egui::RichText::new("OPEN A MAP").color(gold).strong());
        let list = mp.list.clone();
        egui::ScrollArea::vertical().id_salt("maplist").max_height(130.0).show(ui, |ui| {
            for m in &list {
                ui.horizontal(|ui| {
                    let here = m.dir == cur.dir;
                    if ui.add_enabled(!here, egui::Button::new(if here { "open now" } else { "Open" })).clicked() {
                        go = Some(m.clone());
                    }
                    ui.label(egui::RichText::new(&m.name).strong());
                    ui.label(format!("{}, {:.0} m", m.biome_name(), m.size));
                });
            }
        });
        ui.separator();
        ui.label(egui::RichText::new("NEW MAP: PICK A BIOME").color(gold).strong());
        ui.label(egui::RichText::new("Every biome has its spot, defined by what it is made of. Greyed ones are not built yet; they open up as each is built.").size(11.5).color(egui::Color32::from_gray(160)));
        for g in GROUPS {
            ui.horizontal_wrapped(|ui| {
                ui.add_sized([86.0, 18.0], egui::Label::new(egui::RichText::new(g).size(11.0).color(egui::Color32::from_gray(150))));
                for (i, b) in BIOMES.iter().enumerate().filter(|(_, b)| b.group == g) {
                    let built = b.land.is_some();
                    let on = i == mp.pick;
                    let text = egui::RichText::new(b.name).size(13.0).color(if on {
                        egui::Color32::from_gray(12)
                    } else if built {
                        egui::Color32::from_gray(230)
                    } else {
                        egui::Color32::from_gray(105)
                    });
                    let fill = if on { gold } else if built { egui::Color32::from_gray(52) } else { egui::Color32::from_gray(28) };
                    let tip = format!("{}\n{}\n{}", b.name, b.materials, if built { b.about.to_string() } else { format!("{} (not built yet)", b.about) });
                    if ui.add(egui::Button::new(text).fill(fill)).on_hover_text(tip).clicked() {
                        if built {
                            mp.pick = i;
                            mp.msg.clear();
                        } else {
                            mp.msg = format!("{} is not built yet: its spot is here, and it opens when it is built", b.name);
                        }
                    }
                }
            });
        }
        let b = &BIOMES[mp.pick];
        ui.add_space(4.0);
        ui.label(egui::RichText::new(format!("{}: {}", b.name, b.about)).strong());
        ui.label(egui::RichText::new(format!("made of {}", b.materials)).size(11.5).color(egui::Color32::from_gray(170)));
        ui.horizontal(|ui| {
            ui.label("Name");
            ui.add(egui::TextEdit::singleline(&mut mp.name).hint_text(format!("{} 1", b.name)).desired_width(180.0));
            ui.label("Seed");
            ui.add(egui::DragValue::new(&mut mp.seed).range(0..=999_999));
            if ui.button("new seed").clicked() {
                mp.seed = (mp.seed.wrapping_mul(1_103_515_245).wrapping_add(12_345) >> 3) % 1_000_000;
            }
            ui.label("Size");
            if let Some((sz, ht)) = b.fixed {
                ui.label(format!("{:.0} km across, {:.1} km tall (set by the landform)", sz / 1000.0, ht / 1000.0));
            } else {
                for (k, (_, label)) in SIZES.iter().enumerate() {
                    let on = mp.size == k;
                    if ui.selectable_label(on, *label).clicked() {
                        mp.size = k;
                    }
                }
            }
        });
        if unsaved > 0 {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(format!("{unsaved} changes here since the last save (F5).")).color(egui::Color32::from_rgb(230, 150, 90)));
                ui.checkbox(&mut mp.discard, "leave without saving");
            });
        }
        ui.horizontal(|ui| {
            if ui.add(egui::Button::new(egui::RichText::new("Create and open").strong()).fill(egui::Color32::from_rgb(70, 58, 30))).clicked() {
                let name = if mp.name.trim().is_empty() { format!("{} {}", b.name, mp.seed) } else { mp.name.clone() };
                match create(&name, b.id, mp.seed, SIZES[mp.size].0) {
                    Ok(m) => go = Some(m),
                    Err(e) => mp.msg = e,
                }
            }
            // a 2D side-scroller: its own map, always in side view (src/side.rs)
            if ui.button("Create 2D side-scroller").on_hover_text("a map of its own for 2D levels: side view always on, depth layers, sprite stamps").clicked() {
                let name = if mp.name.trim().is_empty() { format!("Side {}", mp.seed) } else { mp.name.clone() };
                match create(&name, "kit", mp.seed, SIZES[mp.size].0) {
                    Ok(m) => {
                        let _ = std::fs::write(format!("{}/side.txt", m.dir), format!("on	1
lock	1
origin	{}
", m.size * 0.5));
                        go = Some(m);
                    }
                    Err(e) => mp.msg = e,
                }
            }
            if ui.button("Close").clicked() {
                close = true;
            }
        });
        if !mp.msg.is_empty() {
            ui.label(egui::RichText::new(&mp.msg).color(egui::Color32::from_rgb(230, 190, 120)));
        }
    });
    if let Some(r) = shown.map(|s| s.response.rect) {
        ps.rects.push(Rect::new(r.min.x, r.min.y, r.max.x, r.max.y));
    }
    if close {
        mp.open = false;
    }
    if let Some(m) = go {
        if unsaved > 0 && !mp.discard {
            mp.msg = "save first (F5), or tick 'leave without saving'".into();
        } else {
            match launch(&m) {
                Ok(()) => {
                    exit.write(AppExit::Success);
                }
                Err(e) => mp.msg = format!("could not open {}: {e}", m.name),
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_files_round_trip() {
        assert_eq!(stem("  Misty Lakes 2! "), "misty_lakes_2");
        let dir = std::env::temp_dir().join(format!("wp_map_test_{}", std::process::id()));
        let m = MapInfo { name: "Fen".into(), dir: dir.to_string_lossy().into_owned(), biome: "wetland".into(), seed: 42, size: 512.0, height: 128.0 };
        write(&m).unwrap();
        assert_eq!(read(&m.dir), Some(m.clone()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(create("x", "sewer", 1, 512.0).is_err(), "an unbuilt biome makes no map");
    }
}
