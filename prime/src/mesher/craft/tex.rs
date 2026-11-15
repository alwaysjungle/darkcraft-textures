//! Craft terrain textures (INTEG lane I2): the craft2 sets (assets/media/craft_textures.json, KTX2 at
//! 2048 px) that the terrain's painted craft materials sample, bound on the voxel materials
//! (vmat.rs `c2_*`, voxel.wesl `craft2_*`), plus the registry's decay masks and, once the registry
//! has them, the `<set>_detail` micro tiles.
//! - A terrain vertex names its set by slot (strata.rs `pack_s`: bits 18-20 of the tint code).
//! - Census: only the slots the map's paint and regions use are loaded, so VRAM tracks the scene;
//!   a paint that brings a new set in rebuilds the arrays (checked every 30 frames).
//! - Decay masks per slot and kind: `masks.<set>_<kind>` (GPT round 2's per-set masks) when the
//!   registry has it, else the shared `masks.<kind>`.
//! - Inert unless the craft terrain is on (K1): nothing loads and the bindings stay empty.
use super::{mat_id, PALETTE};
use crate::textures::{craft_mask_array, CraftMap as Map};
use crate::vmat::{Craft2U, VoxelMaterial};
use bevy::prelude::*;
use serde_json::Value;
use std::sync::Mutex;

/// `textures::craft_array` with the data order fixed: it concatenates whole single-layer KTX2
/// images, so the data is layer-major, but it keeps the KTX2 loader's mip-major mark (equal only
/// for one layer). Left so, every layer but the first (and the first's mips) read another set's
/// bytes: on the felt, a moss-green band a third of a tile tall every tile (I2b's close-up bands).
/// I1's pieces do the same in arch/craft/mat.rs.
fn craft_array(sets: &[&Value], map: Map, bc_ok: bool) -> Option<Image> {
    crate::textures::craft_array(sets, map, bc_ok).map(layer_major)
}

fn layer_major(mut i: Image) -> Image {
    i.data_order = Default::default();
    i
}

/// Terrain set slots; 0 = none (the medium's own layer grain, as before I2).
pub const SLOTS: [&str; 8] = ["", "felt_wool", "felt_needle", "felt_acrylic", "kraft_liner", "chipboard", "burlap", "paper_cartridge"];
/// Decay mask kinds in shader order (voxel.wesl `craft2_decay`): x dust, y stain, z mould, w soot.
pub const MASKS: [&str; 4] = ["dust", "stain", "mould", "soot"];

/// What is bound now (craft.info `terrain_tex`).
pub static INFO: Mutex<Option<Value>> = Mutex::new(None);

/// The set slot of a palette material: felt by colour family (wool moss green, needle cream,
/// acrylic red; the painted tint moves the set's own colour), boards kraft liner or chipboard,
/// burlap, paper skins cartridge.
pub fn slot_of(mat: u8) -> u8 {
    match PALETTE.get(mat as usize).map_or("none", |m| m.name) {
        "felt_moss" | "felt_olive" | "felt_charcoal" | "felt_mildew" => 1,
        "felt_cream" | "felt_path" => 2,
        "felt_orange" | "felt_rust" | "felt_ochre" | "felt_red" => 3,
        "chipboard" => 5,
        "burlap" => 6,
        "paper_white" | "paper_kraft" => 7,
        _ => 4,
    }
}

/// The slots the map uses (bit per slot): every painted material and every region's board.
fn census() -> u8 {
    super::read(|st| {
        let mut m = 0u8;
        for &id in st.paint.values() {
            m |= 1 << slot_of(id);
        }
        for r in std::iter::once(&st.map.base).chain(st.map.regions.iter()) {
            m |= 1 << slot_of(mat_id(&r.board).unwrap_or(10));
        }
        m & !1
    })
}

#[derive(Clone, Default)]
struct Arrays {
    albedo: Option<Handle<Image>>,
    normal: Option<Handle<Image>>,
    orm: Option<Handle<Image>>,
    mask: Option<Handle<Image>>,
    mask_mh: Option<Handle<Image>>,
    det_albedo: Option<Handle<Image>>,
    det_normal: Option<Handle<Image>>,
}

#[derive(Default)]
pub struct Bound {
    key: Option<u8>,
    tick: u32,
    arr: Arrays,
    u: Craft2U,
}

fn mb(i: &Image) -> f64 {
    i.data.as_ref().map_or(0, |d| d.len()) as f64 / (1024.0 * 1024.0)
}

fn f(v: &Value, k: &str, d: f32) -> f32 {
    v.get(k).and_then(|x| x.as_f64()).map_or(d, |x| x as f32)
}

/// Build the arrays for the slots in `key`; None when the registry or a KTX2 map is missing (the
/// terrain then keeps the medium's own layers).
fn build(images: &mut Assets<Image>, key: u8, bc_ok: bool) -> Option<(Arrays, Craft2U, Value)> {
    let reg: Value = crate::textures::asset_path("assets/media/craft_textures.json")
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str(&s).ok())?;
    let sets = reg.get("sets")?;
    let mut u = Craft2U::default();
    for s in 0..8 {
        u.sets[s] = Vec4::new(-1.0, 1.0, 0.0, 0.0);
        u.det[s] = Vec4::new(-1.0, 0.0, 0.0, 0.0);
        u.mask[s] = Vec4::splat(-1.0);
        u.mask_tile[s] = Vec4::splat(2.0);
    }
    // misc.z: the bisect switches (WP_C2_DEBUG bit mask, voxel.wesl `c2dbg`; 0 = off)
    let dbg = std::env::var("WP_C2_DEBUG").ok().and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
    u.misc = Vec4::new(-1.0, 0.4, dbg as f32, 0.0);
    // (the far strata faces keep the procedural liner/flute/cavity pattern: round 1's corrugated_edge
    // holds six strip rows per tile with the cavities in AO/normal only; round 2's 4096 x 512 strip
    // gets misc.x)
    let ids: Vec<&str> = (1..8).filter(|s| key & (1 << s) != 0).map(|s| SLOTS[s]).filter(|i| sets.get(*i).is_some()).collect();
    let vals: Vec<&Value> = ids.iter().map(|i| &sets[*i]).collect();
    let (a, n, o) = (craft_array(&vals, Map::Albedo, bc_ok)?, craft_array(&vals, Map::Normal, bc_ok)?, craft_array(&vals, Map::Orm, bc_ok)?);
    let mut vram = mb(&a) + mb(&n) + mb(&o);
    for (li, id) in ids.iter().enumerate() {
        let v = &sets[*id];
        if let Some(s) = SLOTS.iter().position(|x| x == id) {
            u.sets[s] = Vec4::new(li as f32, f(v, "tile_m", 0.4), f(v, "height_m", 0.0), 0.0);
        }
    }
    let mut arr = Arrays { albedo: Some(images.add(a)), normal: Some(images.add(n)), orm: Some(images.add(o)), ..Default::default() };
    // micro detail: the registry's `<set>_detail` rows (1K tiles), one array of the ones present
    let det: Vec<(usize, &Value)> = (1..8).filter(|s| u.sets[*s].x >= 0.0).filter_map(|s| sets.get(format!("{}_detail", SLOTS[s]).as_str()).map(|v| (s, v))).collect();
    let mut det_ids: Vec<String> = Vec::new();
    if !det.is_empty() {
        let dv: Vec<&Value> = det.iter().map(|d| d.1).collect();
        if let (Some(da), Some(dn)) = (craft_array(&dv, Map::Albedo, bc_ok), craft_array(&dv, Map::Normal, bc_ok)) {
            vram += mb(&da) + mb(&dn);
            for (i, (s, v)) in det.iter().enumerate() {
                u.det[*s] = Vec4::new(i as f32, f(v, "tile_m", 0.25), 0.0, 0.0);
                det_ids.push(format!("{}_detail", SLOTS[*s]));
            }
            arr.det_albedo = Some(images.add(da));
            arr.det_normal = Some(images.add(dn));
        }
    }
    // decay masks: per slot and kind, the set's own mask if the registry has one, else the shared kind
    let masks = reg.get("masks");
    let mut mids: Vec<String> = Vec::new();
    let mut mtile: Vec<f32> = Vec::new();
    for s in 1..8 {
        if u.sets[s].x < 0.0 {
            continue;
        }
        for (k, kind) in MASKS.iter().enumerate() {
            let own = format!("{}_{}", SLOTS[s], kind);
            let key = if masks.and_then(|m| m.get(own.as_str())).is_some() {
                own
            } else if masks.and_then(|m| m.get(*kind)).is_some() {
                kind.to_string()
            } else {
                continue;
            };
            let i = match mids.iter().position(|x| *x == key) {
                Some(i) => i,
                None => {
                    mtile.push(masks.and_then(|m| m.get(key.as_str())).map_or(2.0, |v| f(v, "tile_m", 2.0)));
                    mids.push(key);
                    mids.len() - 1
                }
            };
            u.mask[s][k] = i as f32;
            u.mask_tile[s][k] = mtile[i];
        }
    }
    let refs: Vec<&str> = mids.iter().map(|s| s.as_str()).collect();
    match craft_mask_array(&reg, &refs, bc_ok).map(|(a, b)| (layer_major(a), layer_major(b))) {
        Some((ma, mh)) if !refs.is_empty() => {
            vram += mb(&ma) + mb(&mh);
            arr.mask = Some(images.add(ma));
            arr.mask_mh = Some(images.add(mh));
        }
        _ => {
            for s in 0..8 {
                u.mask[s] = Vec4::splat(-1.0);
            }
            mids.clear();
        }
    }
    u.misc.w = 1.0;
    let info = serde_json::json!({"sets": ids, "detail": det_ids, "masks": mids, "vram_mb": (vram * 10.0).round() / 10.0, "census": key});
    Some((arr, u, info))
}

/// Bind (or rebind) the arrays on every craft voxel material.
fn apply(mats: &mut Assets<VoxelMaterial>, arr: &Arrays, u: Craft2U, all: bool) {
    let ids: Vec<_> = mats.iter().filter(|(_, m)| m.extension.params.z > 0.5 && (all || m.extension.c2.misc.w != u.misc.w)).map(|(id, _)| id).collect();
    for id in ids {
        if let Some(mut m) = mats.get_mut(id) {
            m.extension.c2_albedo = arr.albedo.clone();
            m.extension.c2_normal = arr.normal.clone();
            m.extension.c2_orm = arr.orm.clone();
            m.extension.c2_mask = arr.mask.clone();
            m.extension.c2_mask_mh = arr.mask_mh.clone();
            m.extension.c2_det_albedo = arr.det_albedo.clone();
            m.extension.c2_det_normal = arr.det_normal.clone();
            m.extension.c2 = u;
        }
    }
}

/// The system: craft terrain on -> census -> arrays; off -> bindings dropped (and the VRAM with them).
pub fn bind(mut mats: ResMut<Assets<VoxelMaterial>>, mut images: ResMut<Assets<Image>>, dev: Option<Res<bevy::render::renderer::RenderDevice>>, mut b: Local<Bound>) {
    if !super::on() {
        if b.key.take().is_some() {
            *b = Bound::default();
            apply(&mut mats, &Arrays::default(), Craft2U::default(), true);
            *INFO.lock().unwrap() = None;
        }
        return;
    }
    b.tick = b.tick.wrapping_add(1);
    if b.key.is_some() && b.tick % 30 != 0 {
        return;
    }
    let key = census();
    if b.key == Some(key) {
        // materials made since (thumbnails, a medium rebuild) get the same arrays
        let (arr, u) = (b.arr.clone(), b.u);
        apply(&mut mats, &arr, u, false);
        return;
    }
    let bc_ok = dev.is_some_and(|d| bevy::image::CompressedImageFormats::from_features(d.features()).contains(bevy::image::CompressedImageFormats::BC));
    b.key = Some(key);
    match build(&mut images, key, bc_ok) {
        Some((arr, u, info)) => {
            info!("CRAFT2 terrain: {info}");
            apply(&mut mats, &arr, u, true);
            b.arr = arr;
            b.u = u;
            *INFO.lock().unwrap() = Some(info);
        }
        None => {
            warn!("CRAFT2 terrain: no KTX2 arrays (registry or a map missing, or no BC on this GPU); the medium's layers stay");
            b.arr = Arrays::default();
            b.u = Craft2U::default();
            apply(&mut mats, &Arrays::default(), Craft2U::default(), true);
            *INFO.lock().unwrap() = Some(serde_json::json!({"sets": [], "census": key}));
        }
    }
}
