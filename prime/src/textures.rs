//! Procedural PBR texture library (our own). Each material layer gets a tileable
//! 512x512 albedo + roughness map (sRGB, roughness in alpha) and a normal + AO + height map.
//! Layers: terrain ids 1..=8 -> 0..=7, building ids 10..=27 -> 8..=25, and the paint-only
//! building ids 28..=35 -> 0..=7 (ground textures on blocks; paint mode, texpaint.rs).
//! Texture v increases upward on walls (matches the shader's projection).

use crate::noise::*;
use bevy::asset::RenderAssetUsages;
use bevy::image::{Image, ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension};

pub const N: usize = 1024;
pub const LAYERS: usize = 26;

pub fn layer_of(mat: u8) -> u32 {
    match mat {
        1..=8 => mat as u32 - 1,
        10..=27 => mat as u32 - 2,
        28..=35 => mat as u32 - 28,
        _ => 0,
    }
}

/// The library's textures by layer: the paint palette (P) lists them in this order.
pub const NAMES: [&str; LAYERS] = [
    "Withered Grass", "Earth", "Cliff Rock", "Ash Gravel", "Grave Mud", "Old Snow", "Dark Basalt", "Mossy Earth",
    "Rubble Stone", "Castle Stone", "Pale Limestone", "Black Timber", "Aged Oak", "Old Brick", "Stained Plaster",
    "Weathered Tile", "Slate", "Moss Stone", "Wrought Iron", "Bronze", "Marble", "Crimson Wool", "Slate Blue Wool",
    "Stained Glass", "Ivy", "Burlap",
];

pub fn name(layer: u8) -> &'static str {
    NAMES.get(layer as usize).copied().unwrap_or("?")
}

/// The voxel material that shows texture `layer` on a voxel of family `fam`: building blocks
/// take every texture (ids 10..=27, the ground ones as 28..=35), the ground only its own eight.
pub fn mat_for(layer: u8, fam: crate::voxel::Family) -> Option<u8> {
    use crate::voxel::Family;
    match (fam, layer) {
        (Family::Terrain, 0..=7) => Some(layer + 1),
        (Family::Building, 0..=7) => Some(layer + 28),
        (Family::Building, 8..=25) => Some(layer + 2),
        _ => None,
    }
}

/// Swatch size (px) of the paint palette's thumbnails.
pub const THUMB: usize = 32;
static THUMBS: std::sync::OnceLock<Vec<Vec<u8>>> = std::sync::OnceLock::new();

/// One small sRGB image per layer (taken from the albedo mips `build` made), for the palette.
pub fn thumb_images() -> Vec<Option<Image>> {
    let Some(t) = THUMBS.get() else { return vec![None; LAYERS] };
    t.iter()
        .map(|d| {
            (d.len() == THUMB * THUMB * 4).then(|| {
                let mut img = Image::default();
                img.data = Some(d.clone());
                img.texture_descriptor.size = Extent3d { width: THUMB as u32, height: THUMB as u32, depth_or_array_layers: 1 };
                img.texture_descriptor.dimension = TextureDimension::D2;
                img.texture_descriptor.format = TextureFormat::Rgba8UnormSrgb;
                img.texture_descriptor.mip_level_count = 1;
                img.asset_usage = RenderAssetUsages::RENDER_WORLD;
                img
            })
        })
        .collect()
}

#[derive(Clone, Copy)]
struct Px {
    h: f32,
    c: [f32; 3],
    r: f32,
}

fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}
fn mul3(a: [f32; 3], k: f32) -> [f32; 3] {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn frac(x: f32) -> f32 {
    x - x.floor()
}

/// Masonry courses: (edge distance in tile units, block id, local x, local y).
fn ashlar(u: f32, v: f32, rows: i32, min_b: i32, max_b: i32, seed: u32) -> (f32, u32, f32, f32) {
    let ry = v * rows as f32;
    let row = ry.floor() as i32;
    let fy = ry - row as f32;
    let r = row.rem_euclid(rows);
    let nb = min_b + (hash(r, 0, 0, seed) % (max_b - min_b + 1) as u32) as i32;
    let xx = u * nb as f32 + rnd(r, 1, 0, seed);
    let col = xx.floor() as i32;
    let fx = xx - col as f32;
    let ex = fx.min(1.0 - fx) / nb as f32;
    let ey = fy.min(1.0 - fy) / rows as f32;
    (ex.min(ey), hash(r, col.rem_euclid(nb), 7, seed), fx, fy)
}

/// Running-bond bricks/boards: (edge distance in tile units, id, local x, local y).
fn bond(u: f32, v: f32, rows: i32, per_row: i32, seed: u32) -> (f32, u32, f32, f32) {
    let ry = v * rows as f32;
    let row = ry.floor() as i32;
    let fy = ry - row as f32;
    let shift = if row.rem_euclid(2) == 1 { 0.5 } else { 0.0 };
    let xx = u * per_row as f32 + shift;
    let col = xx.floor() as i32;
    let fx = xx - col as f32;
    let ex = fx.min(1.0 - fx) / per_row as f32;
    let ey = fy.min(1.0 - fy) / rows as f32;
    (ex.min(ey), hash(row.rem_euclid(rows), col.rem_euclid(per_row), 3, seed), fx, fy)
}

fn idf(id: u32, k: u32) -> f32 {
    ((id.wrapping_mul(2654435761).wrapping_add(k * 40503)) >> 8 & 0xffff) as f32 / 65535.0
}

fn stone_block(u: f32, v: f32, e_m: f32, id: u32, base: [f32; 3], chamfer: f32, seed: u32) -> Px {
    let bevel = smoothstep(0.004, chamfer, e_m + fbm_p(u, v, 24, 2, seed + 9) * 0.012);
    let pit = fbm_p(u, v, 32, 4, seed + 1) * 0.07 + fbm_p(u, v, 8, 3, seed + 2) * 0.05;
    let proud = (idf(id, 1) - 0.5) * 0.12;
    let chip = smoothstep(0.55, 0.75, fbm_p(u, v, 12, 3, seed + 3)) * (1.0 - smoothstep(0.0, 0.05, e_m)) * 0.35;
    let h = (0.55 + proud + pit) * bevel - chip;
    let tone = 0.82 + idf(id, 2) * 0.32;
    let warm = (idf(id, 3) - 0.5) * 0.06;
    let mut c = mul3([base[0] + warm, base[1], base[2] - warm], tone);
    let grime = fbm_p(u, v, 6, 4, seed + 4) * 0.5 + 0.5;
    c = mul3(c, 0.85 + 0.25 * grime);
    let mortar = [base[0] * 0.62, base[1] * 0.6, base[2] * 0.56];
    let c = mix3(mortar, c, bevel);
    Px { h: h.max(0.0), c, r: 0.92 - 0.12 * bevel }
}

fn gen_px(layer: usize, u: f32, v: f32) -> Px {
    let s = 1000 + layer as u32 * 97;
    match layer {
        // ---- terrain ----
        0 => {
            // withered grass mat: soft tufts, dry/green mottling, soil showing through
            let tuft = voronoi_p(u, v, 48, 1.0, s);
            let tip = (1.0 - smoothstep(0.0, 0.6, tuft.f1)).powf(1.2);
            let tuft2 = voronoi_p(u, v, 96, 1.0, s + 1);
            let tip2 = (1.0 - smoothstep(0.0, 0.55, tuft2.f1)).powf(1.6);
            let clump = fbm_p(u, v, 4, 4, s + 2) * 0.5 + 0.5;
            let dry = fbm_p(u, v, 6, 3, s + 3) * 0.5 + 0.5;
            let bare = smoothstep(0.62, 0.75, fbm_p(u, v, 5, 3, s + 4) * 0.5 + 0.5);
            let h = (0.3 + tip * 0.35 + tip2 * 0.2 + clump * 0.15) * (1.0 - bare * 0.5);
            let green = mix3([0.21, 0.24, 0.13], [0.33, 0.31, 0.19], dry * 0.8 + idf(tuft.id, 1) * 0.25);
            let lit = mul3(green, 0.82 + tip2 * 0.22);
            let soil = [0.15, 0.12, 0.09];
            let c = mix3(mix3(mul3(green, 0.55), lit, smoothstep(0.3, 0.6, h)), soil, bare * 0.8);
            Px { h, c, r: 0.93 }
        }
        1 => {
            // earth: crumbly soil, clods, a few small stones close to the soil tone
            let soil = fbm_p(u, v, 8, 5, s) * 0.5 + 0.5;
            let clod = voronoi_p(u, v, 18, 1.0, s + 3);
            let cl = (1.0 - smoothstep(0.0, 0.7, clod.f1)) * 0.25;
            let peb = voronoi_p(u, v, 34, 1.0, s + 1);
            let is_peb = (idf(peb.id, 1) > 0.86) as i32 as f32;
            let pb = (1.0 - smoothstep(0.05, 0.24, peb.f1)) * is_peb;
            let h = soil * 0.4 + cl + pb * 0.3;
            let mut c = mix3([0.15, 0.12, 0.09], [0.25, 0.20, 0.15], soil * 0.7 + cl);
            c = mix3(c, mul3([0.30, 0.27, 0.23], 0.85 + idf(peb.id, 2) * 0.25), pb * 0.8);
            Px { h, c, r: 0.95 - pb * 0.1 }
        }
        2 => {
            // layered sedimentary rock: wandering strata, slab facets, partial thin fractures
            let wu = u + fbm_p(u, v, 3, 3, s + 10) * 0.05;
            let wv = v + fbm_p(u, v, 3, 3, s + 11) * 0.05;
            let lf = wv * 7.0 + fbm_p(u, v, 2, 2, s + 12) * 0.9;
            let lid = lf.floor() as i32;
            let lt = frac(lf);
            let seam = smoothstep(0.0, 0.12, lt) * (1.0 - smoothstep(0.9, 1.0, lt));
            let fr = voronoi_p(wu, wv, 5, 1.0, s);
            let line = 1.0 - smoothstep(0.0, 0.03, fr.f2 - fr.f1);
            let vis = smoothstep(0.4, 0.62, fbm_p(u, v, 6, 3, s + 13) * 0.5 + 0.5);
            let crack = line * vis;
            let slab = voronoi_p(wu, wv * 1.5, 9, 1.0, s + 1);
            let facet = (idf(slab.id, 1) - 0.5) * 0.14;
            let rough = fbm_p(u, v, 16, 5, s + 2) * 0.16 + fbm_p(u, v, 48, 3, s + 3) * 0.06;
            let h = (0.56 + rough + facet + (seam - 1.0) * 0.16 - crack * 0.3).clamp(0.0, 1.0);
            let band = 0.84 + rnd(lid.rem_euclid(7), 0, 0, s + 14) * 0.3;
            let warm = (rnd(lid.rem_euclid(7), 1, 0, s + 14) - 0.5) * 0.05;
            let mut c = mul3([0.33 + warm, 0.32, 0.30 - warm], band * (0.9 + idf(slab.id, 2) * 0.2));
            c = mul3(c, 0.7 + 0.45 * h);
            let lichen = smoothstep(0.66, 0.72, fbm_p(u, v, 18, 3, s + 5) * 0.5 + 0.5);
            c = mix3(c, [0.42, 0.42, 0.35], lichen * 0.35);
            let dirt = 1.0 - smoothstep(0.35, 0.55, h);
            c = mix3(c, [0.17, 0.15, 0.12], dirt * 0.5);
            Px { h, c, r: 0.82 + 0.1 * dirt }
        }
        6 => {
            // columnar basalt: 5-7 sided columns, thin dark joints, cross fractures
            let col = voronoi_p(u, v, 6, 0.65, s);
            let joint = smoothstep(0.0, 0.04, col.f2 - col.f1);
            let cross_f = v * 5.0 + idf(col.id, 3) * 3.0;
            let cross = 1.0 - (1.0 - smoothstep(0.0, 0.05, frac(cross_f).min(1.0 - frac(cross_f)))) * smoothstep(0.5, 0.7, idf(col.id, 4));
            let surf = fbm_p(u, v, 20, 4, s + 2) * 0.08;
            let h = ((0.6 + (idf(col.id, 1) - 0.5) * 0.12 + surf) * joint * (0.75 + 0.25 * cross)).max(0.0);
            let c = mul3([0.14, 0.14, 0.15], (0.8 + idf(col.id, 2) * 0.35) * (0.55 + 0.45 * joint));
            Px { h, c, r: 0.74 }
        }
        3 => {
            // scree: rounded and broken stones of mixed size scattered in soil
            let soil_n = fbm_p(u, v, 10, 4, s + 3) * 0.5 + 0.5;
            let a = voronoi_p(u, v, 15, 1.0, s);
            let ka = (idf(a.id, 3) > 0.42) as i32 as f32;
            let ra = 0.30 + idf(a.id, 5) * 0.16;
            let da = (1.0 - (a.f1 / ra).powi(2)).max(0.0).sqrt() * ka;
            let b = voronoi_p(u, v, 40, 1.0, s + 1);
            let kb = (idf(b.id, 3) > 0.5) as i32 as f32;
            let db = (1.0 - (b.f1 / 0.32).powi(2)).max(0.0).sqrt() * kb;
            let ha = da * (0.5 + idf(a.id, 1) * 0.3) + fbm_p(u, v, 48, 2, s + 6) * 0.04 * ka;
            let hb = db * 0.35;
            let h = ha.max(hb).max(soil_n * 0.18);
            let stone = mul3([0.37, 0.35, 0.32], (0.8 + idf(a.id, 2) * 0.32) * (0.75 + 0.25 * da));
            let pebble = mul3([0.34, 0.32, 0.29], (0.8 + idf(b.id, 2) * 0.3) * (0.75 + 0.25 * db));
            let soil = mix3([0.14, 0.12, 0.09], [0.21, 0.18, 0.14], soil_n);
            let c = mix3(mix3(soil, pebble, smoothstep(0.02, 0.15, hb)), stone, smoothstep(0.02, 0.12, ha));
            Px { h, c, r: 0.9 }
        }
        4 => {
            // grave mud with wet puddles
            let m = fbm_p(u, v, 4, 5, s) * 0.5 + 0.5;
            let fine = fbm_p(u, v, 24, 3, s + 1) * 0.08;
            // fewer, darker, less glassy puddles: no SSR, so a mirror-smooth one just shows
            // flat sky blue
            let puddle = smoothstep(0.61, 0.67, fbm_p(u, v, 3, 3, s + 2) * 0.5 + 0.5);
            let h = (m * 0.45 + fine) * (1.0 - puddle * 0.8);
            let c = mul3(mix3([0.09, 0.075, 0.06], [0.16, 0.13, 0.10], m), 1.0 - puddle * 0.5);
            Px { h, c, r: 0.72 - puddle * 0.4 }
        }
        5 => {
            let m = fbm_p(u, v, 6, 5, s) * 0.5 + 0.5;
            let grit = smoothstep(0.68, 0.74, fbm_p(u, v, 22, 2, s + 1) * 0.5 + 0.5);
            let h = m * 0.4 + fbm_p(u, v, 30, 2, s + 2) * 0.05;
            let c = mix3([0.66, 0.68, 0.71], [0.42, 0.42, 0.42], grit * 0.6);
            Px { h, c, r: 0.62 }
        }
        7 => {
            // mossy earth: moss cushions over dark soil
            let soil = fbm_p(u, v, 10, 4, s) * 0.5 + 0.5;
            let moss = smoothstep(0.42, 0.58, fbm_p(u, v, 5, 4, s + 1) * 0.5 + 0.5 + fbm_p(u, v, 20, 2, s + 2) * 0.12);
            let cush = voronoi_p(u, v, 40, 1.0, s + 3);
            let bump = (1.0 - smoothstep(0.0, 0.6, cush.f1)) * moss;
            let h = soil * 0.25 + moss * 0.3 + bump * 0.3;
            let c = mix3(mix3([0.12, 0.10, 0.08], [0.20, 0.16, 0.12], soil), mul3([0.13, 0.18, 0.08], 0.8 + idf(cush.id, 1) * 0.4), moss);
            Px { h, c, r: 0.9 }
        }
        // ---- building (2 m tile) ----
        8 => {
            // rubble stone: irregular fieldstones in mortar
            let st = voronoi_p(u, v, 6, 1.0, s);
            let e_m = (st.f2 - st.f1) * (2.0 / 6.0) * 0.5;
            let dome = 1.0 - st.f1 * 0.6;
            let mut p = stone_block(u, v, e_m, st.id, [0.34, 0.33, 0.31], 0.05, s);
            p.h *= dome;
            p
        }
        9 | 17 => {
            // castle stone ashlar (0.5 m courses); 17 = moss stone
            let (e, id, _, fy) = ashlar(u, v, 4, 2, 3, s);
            let mut p = stone_block(u, v, e * 2.0, id, [0.40, 0.39, 0.37], 0.035, s);
            if layer == 17 {
                let moss = smoothstep(0.45, 0.62, fbm_p(u, v, 6, 4, s + 11) * 0.5 + 0.5 + (1.0 - smoothstep(0.0, 0.05, e * 2.0)) * 0.25 + fy * 0.12);
                p.c = mix3(p.c, [0.13, 0.17, 0.08], moss);
                p.h += moss * 0.08;
                p.r = p.r.max(0.9 * moss + p.r * (1.0 - moss));
            }
            p
        }
        10 => {
            // pale limestone: large smooth blocks, vertical rain stains
            let (e, id, _, _) = ashlar(u, v, 2, 1, 2, s);
            let mut p = stone_block(u, v, e * 2.0, id, [0.45, 0.43, 0.39], 0.03, s);
            let streak = fbm_p(u, v * 0.125, 24, 3, s + 5) * 0.5 + 0.5;
            p.c = mul3(p.c, 0.82 + 0.25 * smoothstep(0.3, 0.7, streak));
            p.h *= 0.8;
            p
        }
        11 | 12 => {
            // planks: 0.25 m boards with grain, seams, end joints, nails
            let dark = layer == 11;
            let rows = 8;
            let ry = v * rows as f32;
            let row = ry.floor() as i32;
            let fy = ry - row as f32;
            let joint = rnd(row.rem_euclid(rows), 0, 0, s);
            let jx = frac(u - joint);
            let seam_y = smoothstep(0.0, 0.08, fy.min(1.0 - fy));
            let seam_x = smoothstep(0.0, 0.012, jx.min(1.0 - jx));
            let grain = fbm_p(u, v, 2, 4, s + row.rem_euclid(rows) as u32) * 0.5 + 0.5;
            let lines = (std::f32::consts::TAU * (v * 64.0 + grain * 6.0)).sin() * 0.5 + 0.5;
            let knot = voronoi_p(u, v, 7, 1.0, s + 7);
            let kn = (1.0 - smoothstep(0.0, 0.18, knot.f1)) * (idf(knot.id, 1) > 0.75) as i32 as f32;
            let nail = (1.0 - smoothstep(0.0, 0.004, ((jx.min(1.0 - jx)) * 0.125 - 0.003).abs().max((fy - 0.5).abs() * 0.03))) * 0.0;
            let h = (0.55 + lines * 0.08 + grain * 0.1 - kn * 0.1) * seam_y * seam_x + nail;
            let (a, b) = if dark { ([0.06, 0.05, 0.04], [0.13, 0.10, 0.08]) } else { ([0.20, 0.17, 0.14], [0.34, 0.30, 0.25]) };
            let tone = 0.85 + rnd(row.rem_euclid(rows), 2, 0, s) * 0.3;
            let mut c = mul3(mix3(a, b, lines * 0.6 + grain * 0.4), tone);
            c = mix3(mul3(c, 0.5), c, seam_y * seam_x);
            c = mix3(c, mul3(a, 0.7), kn);
            Px { h, c, r: 0.78 }
        }
        13 => {
            // old brick, 12.5 cm courses, recessed mortar
            let (e, id, _, _) = bond(u, v, 16, 8, s);
            let e_m = e * 2.0;
            let bevel = smoothstep(0.003, 0.012, e_m + fbm_p(u, v, 32, 2, s + 1) * 0.004);
            let tone = 0.75 + idf(id, 1) * 0.45;
            let soot = fbm_p(u, v, 5, 4, s + 2) * 0.5 + 0.5;
            let brick = mul3([0.32 + idf(id, 2) * 0.06, 0.19, 0.15], tone * (0.7 + 0.4 * soot));
            let c = mix3([0.30, 0.28, 0.25], brick, bevel);
            let h = (0.6 + fbm_p(u, v, 40, 3, s + 3) * 0.08) * bevel;
            Px { h, c, r: 0.9 }
        }
        14 => {
            // stained plaster with cracks and spalled patches showing brick
            let st = fbm_p(u, v, 4, 5, s) * 0.5 + 0.5;
            let cr = voronoi_p(u + fbm_p(u, v, 6, 2, s + 1) * 0.03, v, 4, 1.0, s + 2);
            let crack = smoothstep(0.0, 0.015, cr.f2 - cr.f1);
            let spall = smoothstep(0.66, 0.70, fbm_p(u, v, 3, 4, s + 3) * 0.5 + 0.5);
            let (be, bid, _, _) = bond(u, v, 16, 8, s + 4);
            let brick = mul3([0.30, 0.19, 0.15], 0.75 + idf(bid, 1) * 0.4);
            let bmask = smoothstep(0.003, 0.01, be * 2.0);
            let mut c = mix3([0.33, 0.31, 0.28], [0.44, 0.42, 0.38], st);
            let drip = fbm_p(u * 2.0, v * 0.25, 12, 3, s + 9) * 0.5 + 0.5;
            c = mul3(c, 0.8 + 0.25 * smoothstep(0.35, 0.7, drip));
            c = mix3(mul3(c, 0.55), c, crack);
            c = mix3(c, mix3([0.3, 0.28, 0.25], brick, bmask), spall);
            let h = (0.6 + st * 0.06) * crack * (1.0 - spall * 0.5) + spall * bmask * 0.25;
            Px { h, c, r: 0.92 }
        }
        15 => {
            // weathered roof tiles: overlapping curved rows
            let rows = 8;
            let ry = v * rows as f32;
            let row = ry.floor() as i32;
            let fy = ry - row as f32;
            let shift = if row.rem_euclid(2) == 1 { 0.5 } else { 0.0 };
            let xx = u * 8.0 + shift;
            let col = xx.floor() as i32;
            let fx = xx - col as f32;
            let id = hash(row.rem_euclid(rows), col.rem_euclid(8), 0, s);
            let curve = (std::f32::consts::PI * fx).sin();
            let overlap = 1.0 - fy * 0.7;
            let gap = smoothstep(0.0, 0.05, fx.min(1.0 - fx));
            let h = (overlap * 0.6 + curve * 0.25) * gap;
            let moss = smoothstep(0.6, 0.7, fbm_p(u, v, 7, 3, s + 1) * 0.5 + 0.5) * (1.0 - curve * 0.5);
            let mut c = mul3([0.27, 0.16, 0.12], (0.75 + idf(id, 1) * 0.45) * (0.75 + 0.3 * overlap));
            c = mix3(c, [0.12, 0.15, 0.08], moss);
            Px { h, c, r: 0.8 }
        }
        16 => {
            // slate shingles
            let rows = 10;
            let ry = v * rows as f32;
            let row = ry.floor() as i32;
            let fy = ry - row as f32;
            let shift = rnd(row.rem_euclid(rows), 0, 0, s);
            let xx = u * 6.0 + shift;
            let col = xx.floor() as i32;
            let fx = xx - col as f32;
            let id = hash(row.rem_euclid(rows), col.rem_euclid(6), 1, s);
            let chip = fbm_p(u, v, 30, 2, s + 1) * 0.04;
            let edge = smoothstep(0.0, 0.03 + chip, fx.min(1.0 - fx));
            let h = (1.0 - fy * 0.6 + fbm_p(u, v, 24, 3, s + 2) * 0.05) * edge;
            let c = mul3([0.15, 0.16, 0.18], (0.75 + idf(id, 1) * 0.5) * (0.6 + 0.4 * edge));
            Px { h, c, r: 0.65 }
        }
        _ => Px { h: 0.5, c: [0.5, 0.5, 0.5], r: 0.9 },
    }
}

fn normal_strength(layer: usize) -> f32 {
    match layer {
        0 => 3.0,
        2 | 6 => 6.5,
        3 => 5.0,
        4 | 5 => 2.0,
        7 => 3.5,
        8..=10 | 17 => 5.5,
        11 | 12 => 3.5,
        13 => 5.0,
        15 | 16 => 5.0,
        _ => 4.0,
    }
}

fn srgb_to_lin(c: f32) -> f32 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}
fn lin_to_srgb(c: f32) -> f32 {
    if c <= 0.0031308 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }
}

/// First existing `rel` under the asset root (`asset_root`), else under the working directory.
pub fn asset_path(rel: &str) -> Option<std::path::PathBuf> {
    [asset_root().join(rel), std::path::PathBuf::from(rel)].into_iter().find(|p| p.exists())
}

/// The folder that holds `assets/`, absolute, found once: `BEVY_ASSET_ROOT` when set, else the
/// exe's folder or the nearest folder above it with an `assets` folder (a packaged build keeps
/// them side by side; a dev build in target/release finds the repo's), else the working
/// directory. The AssetPlugin gets `<root>/assets` absolute, so a directly launched exe
/// (play_game.bat) loads the character too: Bevy resolves a relative path against the exe.
pub fn asset_root() -> &'static std::path::Path {
    static ROOT: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
    ROOT.get_or_init(|| {
        let cwd = std::env::current_dir().unwrap_or_default();
        if let Some(r) = std::env::var_os("BEVY_ASSET_ROOT") {
            return cwd.join(r);
        }
        std::env::current_exe()
            .ok()
            .and_then(|exe| exe.ancestors().skip(1).find(|d| d.join("assets").is_dir()).map(|d| d.to_path_buf()))
            .unwrap_or(cwd)
    })
}

/// Base roughness of each layer's real texture (grain varies it by up to +-0.08).
pub(crate) fn real_roughness(layer: usize) -> f32 {
    match layer {
        4 => 0.55,      // wet mud
        5 => 0.6,       // icy snow
        11 | 12 => 0.8, // timber
        15 | 16 => 0.7, // roof tile, slate
        18 => 0.62,     // wrought iron
        19 => 0.5,      // bronze
        20 => 0.42,     // marble
        21 | 22 => 0.95, // wool cloth
        23 => 0.25,      // leaded glass
        24 => 0.8,       // ivy leaves
        25 => 0.95,      // burlap
        _ => 0.88,
    }
}

/// Mean linear luminance each real layer is pulled toward (the levels the procedural set and
/// the lighting were tuned for: dark soils and timber, mid stone, bright plaster and snow).
fn real_luma(layer: usize) -> f32 {
    match layer {
        0 => 0.085,
        1 => 0.045,
        2 => 0.12,
        3 => 0.11,
        4 => 0.035,
        5 => 0.42,
        6 => 0.045,
        7 => 0.055,
        8 => 0.11,
        9 => 0.13,
        10 => 0.25,
        11 => 0.035,
        12 => 0.09,
        13 => 0.075,
        14 => 0.28,
        15 => 0.095,
        16 => 0.055,
        18 => 0.03,
        19 => 0.07,
        20 => 0.33,
        21 => 0.085,
        22 => 0.075,
        23 => 0.08,
        24 => 0.055,
        25 => 0.07,
        _ => 0.08,
    }
}

/// A real material image for this layer (assets/textures/src/LNN.png, e.g. generated with
/// Nano Banana 2.1): sRGB colour at N x N, height from the high-passed luminance (dark joints
/// and crevices sink, stone faces stand up), roughness from the layer base plus grain.
fn load_real(layer: usize) -> Option<Vec<Px>> {
    // a medium (medium.rs) may show its own image on this layer, at its own albedo gain
    let craft = crate::medium::layer_file(layer);
    let path = asset_path(craft.as_deref().unwrap_or(&format!("assets/textures/src/L{layer:02}.png")))?;
    let bytes = std::fs::read(&path).ok()?;
    let img = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png).ok()?.to_rgb8();
    let img = if img.width() as usize == N && img.height() as usize == N { img } else { image::imageops::resize(&img, N as u32, N as u32, image::imageops::FilterType::Triangle) };
    let mut px = vec![Px { h: 0.0, c: [0.0; 3], r: 0.0 }; N * N];
    let mut lum = vec![0f32; N * N];
    for (i, p) in img.pixels().enumerate() {
        let c = [p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0];
        px[i].c = c;
        lum[i] = 0.2126 * srgb_to_lin(c[0]) + 0.7152 * srgb_to_lin(c[1]) + 0.0722 * srgb_to_lin(c[2]);
    }
    // high-pass: luminance minus a wide (wrapping) box blur, so baked lighting gradients drop out
    let r = (N / 24) as i64;
    let blur1 = |src: &[f32], horiz: bool| -> Vec<f32> {
        let mut out = vec![0f32; N * N];
        for y in 0..N as i64 {
            let mut acc = 0.0;
            for k in -r..=r {
                let (xx, yy) = if horiz { (k, y) } else { (y, k) };
                acc += src[(yy.rem_euclid(N as i64) as usize) * N + xx.rem_euclid(N as i64) as usize];
            }
            for x in 0..N as i64 {
                let (ox, oy) = if horiz { (x, y) } else { (y, x) };
                out[oy as usize * N + ox as usize] = acc / (2 * r + 1) as f32;
                let (ax, ay) = if horiz { (x + r + 1, y) } else { (y, x + r + 1) };
                let (sx, sy) = if horiz { (x - r, y) } else { (y, x - r) };
                acc += src[(ay.rem_euclid(N as i64) as usize) * N + ax.rem_euclid(N as i64) as usize];
                acc -= src[(sy.rem_euclid(N as i64) as usize) * N + sx.rem_euclid(N as i64) as usize];
            }
        }
        out
    };
    // brightness: 70% of the way to the layer's target mean, within 0.5x..1.6x
    let mean = lum.iter().sum::<f32>() / lum.len() as f32;
    // the cliff limestone (layer 2) may come down further: its source is a bright studio render
    let lo = if layer == 2 { 0.3 } else { 0.5 };
    let gain = match (&craft, crate::medium::albedo_gain()) {
        (Some(_), Some(g)) => g,
        _ => 1.0 + ((real_luma(layer) / mean.max(1e-4)).clamp(lo, 1.6) - 1.0) * 0.7,
    };
    for (i, l) in lum.iter_mut().enumerate() {
        *l *= gain;
        let c = px[i].c;
        px[i].c = [lin_to_srgb((srgb_to_lin(c[0]) * gain).min(1.0)), lin_to_srgb((srgb_to_lin(c[1]) * gain).min(1.0)), lin_to_srgb((srgb_to_lin(c[2]) * gain).min(1.0))];
    }
    let wide = blur1(&blur1(&lum, true), false);
    let mut hp: Vec<f32> = lum.iter().zip(&wide).map(|(l, b)| (l - b) / (b + 0.04)).collect();
    // stretch the 2nd..98th percentile to 0..1
    let mut sorted = hp.clone();
    sorted.sort_unstable_by(|a, b| a.total_cmp(b));
    let (lo, hi) = (sorted[sorted.len() / 50], sorted[sorted.len() * 49 / 50]);
    for (i, h) in hp.iter_mut().enumerate() {
        *h = ((*h - lo) / (hi - lo).max(1e-4)).clamp(0.0, 1.0);
        px[i].h = *h;
        px[i].r = (real_roughness(layer) + (0.5 - *h) * 0.16).clamp(0.05, 1.0);
    }
    // a material pack's own maps, when it ships them: LNN_h.png (height) and LNN_r.png
    // (roughness), linear greyscale, pixel-aligned with the colour (cavity AO follows the height)
    if craft.is_some() {
        return Some(px);
    }
    if let Some(h) = load_gray(&format!("assets/textures/src/L{layer:02}_h.png")) {
        for (p, v) in px.iter_mut().zip(h) {
            p.h = v;
        }
    }
    if let Some(r) = load_gray(&format!("assets/textures/src/L{layer:02}_r.png")) {
        for (p, v) in px.iter_mut().zip(r) {
            p.r = v.clamp(0.05, 1.0);
        }
    }
    Some(px)
}

/// A greyscale map at N x N, 0..1 (None if the file is missing or unreadable).
fn load_gray(rel: &str) -> Option<Vec<f32>> {
    let bytes = std::fs::read(asset_path(rel)?).ok()?;
    let img = image::load_from_memory(&bytes).ok()?.to_luma8();
    let img = if img.width() as usize == N && img.height() as usize == N { img } else { image::imageops::resize(&img, N as u32, N as u32, image::imageops::FilterType::Triangle) };
    Some(img.pixels().map(|p| p[0] as f32 / 255.0).collect())
}

/// One layer: (albedo mips, normal mips) as RGBA8 byte vectors.
fn build_layer(layer: usize) -> (Vec<Vec<u8>>, Vec<Vec<u8>>) {
    let real = load_real(layer);
    let is_real = real.is_some();
    let px = real.unwrap_or_else(|| {
        let mut px = vec![Px { h: 0.0, c: [0.0; 3], r: 0.0 }; N * N];
        for y in 0..N {
            for x in 0..N {
                let (u, v) = ((x as f32 + 0.5) / N as f32, (y as f32 + 0.5) / N as f32);
                px[y * N + x] = gen_px(layer, u, v);
            }
        }
        px
    });
    let at = |x: i64, y: i64| -> f32 { px[(y.rem_euclid(N as i64) as usize) * N + x.rem_euclid(N as i64) as usize].h };
    // blurred height for cavity AO
    let mut blur = vec![0.0f32; N * N];
    let r = 4i64;
    for y in 0..N as i64 {
        for x in 0..N as i64 {
            let mut s = 0.0;
            for k in -r..=r {
                s += at(x + k, y) + at(x, y + k);
            }
            blur[y as usize * N + x as usize] = s / (4 * r + 2) as f32;
        }
    }
    // real images get gentler normals: their height is a normalised high-pass, not a model
    let k = normal_strength(layer) * N as f32 / 512.0 * if is_real { 0.55 } else { 1.0 };
    let mut alb = vec![[0f32; 4]; N * N];
    let mut nrm = vec![[0f32; 4]; N * N];
    for y in 0..N as i64 {
        for x in 0..N as i64 {
            let i = y as usize * N + x as usize;
            let dx = (at(x + 1, y - 1) + 2.0 * at(x + 1, y) + at(x + 1, y + 1)) - (at(x - 1, y - 1) + 2.0 * at(x - 1, y) + at(x - 1, y + 1));
            let dy = (at(x - 1, y + 1) + 2.0 * at(x, y + 1) + at(x + 1, y + 1)) - (at(x - 1, y - 1) + 2.0 * at(x, y - 1) + at(x + 1, y - 1));
            let n = bevy::math::Vec3::new(-dx * k * 0.25, -dy * k * 0.25, 1.0).normalize();
            let p = px[i];
            let ao = (1.0 - (blur[i] - p.h).max(0.0) * 2.5).clamp(0.35, 1.0);
            // photographs already carry their occlusion; only procedural layers get it baked in
            let c = if is_real { p.c } else { mul3(p.c, 0.55 + 0.45 * ao) };
            alb[i] = [srgb_to_lin(c[0].clamp(0.0, 1.0)), srgb_to_lin(c[1].clamp(0.0, 1.0)), srgb_to_lin(c[2].clamp(0.0, 1.0)), p.r.clamp(0.04, 1.0)];
            nrm[i] = [n.x, n.y, ao, p.h.clamp(0.0, 1.0)];
        }
    }
    let mut amips = Vec::new();
    let mut nmips = Vec::new();
    let mut size = N;
    loop {
        amips.push(alb.iter().flat_map(|a| [
            (lin_to_srgb(a[0]) * 255.0 + 0.5) as u8,
            (lin_to_srgb(a[1]) * 255.0 + 0.5) as u8,
            (lin_to_srgb(a[2]) * 255.0 + 0.5) as u8,
            (a[3] * 255.0 + 0.5) as u8,
        ]).collect::<Vec<u8>>());
        nmips.push(nrm.iter().flat_map(|n| {
            let len = (n[0] * n[0] + n[1] * n[1]).sqrt().max(1.0);
            [((n[0] / len) * 127.5 + 127.5) as u8, ((n[1] / len) * 127.5 + 127.5) as u8, (n[2] * 255.0 + 0.5) as u8, (n[3] * 255.0 + 0.5) as u8]
        }).collect::<Vec<u8>>());
        if size == 1 {
            break;
        }
        let ns = size / 2;
        let down = |src: &Vec<[f32; 4]>| -> Vec<[f32; 4]> {
            let mut out = vec![[0f32; 4]; ns * ns];
            for y in 0..ns {
                for x in 0..ns {
                    let mut s = [0f32; 4];
                    for (ox, oy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        let p = src[(y * 2 + oy) * size + x * 2 + ox];
                        for c in 0..4 {
                            s[c] += p[c] * 0.25;
                        }
                    }
                    out[y * ns + x] = s;
                }
            }
            out
        };
        alb = down(&alb);
        nrm = down(&nrm);
        size = ns;
    }
    (amips, nmips)
}

fn make_array(layers: Vec<Vec<Vec<u8>>>, format: TextureFormat) -> Image {
    let mips = layers[0].len() as u32;
    let data: Vec<u8> = layers.into_iter().flat_map(|l| l.into_iter().flatten()).collect();
    let mut img = Image::default();
    img.data = Some(data);
    img.texture_descriptor.size = Extent3d { width: N as u32, height: N as u32, depth_or_array_layers: LAYERS as u32 };
    img.texture_descriptor.dimension = TextureDimension::D2;
    img.texture_descriptor.format = format;
    img.texture_descriptor.mip_level_count = mips;
    img.texture_view_descriptor = Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::D2Array), ..Default::default() });
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        address_mode_w: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 16,
        ..Default::default()
    });
    img.asset_usage = RenderAssetUsages::RENDER_WORLD;
    img
}

/// Builds (albedo+roughness array, normal+ao+height array). Layers generate in parallel.
pub fn build() -> (Image, Image) {
    let t0 = std::time::Instant::now();
    let results: Vec<(Vec<Vec<u8>>, Vec<Vec<u8>>)> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..LAYERS).map(|l| s.spawn(move || build_layer(l))).collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let (a, n): (Vec<_>, Vec<_>) = results.into_iter().unzip();
    // the paint palette's swatches: the 32 px albedo mip, opaque
    let k = (N / THUMB).trailing_zeros() as usize;
    let _ = THUMBS.set(a.iter().map(|m| m.get(k).map(|d| d.chunks(4).flat_map(|p| [p[0], p[1], p[2], 255]).collect()).unwrap_or_default()).collect());
    let real = (0..LAYERS).filter(|l| asset_path(&format!("assets/textures/src/L{l:02}.png")).is_some()).count();
    bevy::log::info!("textures: {} layers {}px ({} real) in {:.2}s", LAYERS, N, real, t0.elapsed().as_secs_f32());
    (make_array(a, TextureFormat::Rgba8UnormSrgb), make_array(n, TextureFormat::Rgba8Unorm))
}

/// Export maps of one layer at N x N, taken from mip 0 of the render arrays (src/export.rs):
/// - normal: tangent-space RGB in the OpenGL convention (+G = up in the image = -v with glTF's
///   top-left UV origin). The render array keeps +G along +v (`triplanar` adds it along +v), so
///   G is flipped here, and B is the reconstructed z.
/// - ORM (glTF): R = cavity occlusion, G = roughness, B = `metallic`.
pub(crate) fn export_maps(layer: usize, metallic: f32) -> (Vec<u8>, Vec<u8>) {
    let (amips, nmips) = build_layer(layer);
    let (a, n) = (&amips[0], &nmips[0]);
    let mb = (metallic.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    let (mut nrm, mut orm) = (Vec::with_capacity(N * N * 3), Vec::with_capacity(N * N * 3));
    for i in 0..N * N {
        let (r, g) = (n[i * 4], n[i * 4 + 1]);
        let (x, y) = (r as f32 / 127.5 - 1.0, g as f32 / 127.5 - 1.0);
        let z = (1.0 - x * x - y * y).max(0.0).sqrt();
        nrm.extend([r, 255 - g, (z * 127.5 + 128.0).min(255.0) as u8]);
        orm.extend([n[i * 4 + 2], a[i * 4 + 3], mb]);
    }
    (nrm, orm)
}

// ---- craft2 texture sets (C2): KTX2 (BC7 / BC5, full mips) when present, the PNG masters otherwise ----

/// One map of a craft2 set (assets/media/craft_textures.json `sets.<id>`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CraftMap {
    /// sRGB colour (+ alpha for cutout/blend sets): BC7 sRGB
    Albedo,
    /// tangent normal, OpenGL +Y: BC5 (rg; Bevy's StandardMaterial rebuilds z for Bc5RgUnorm)
    Normal,
    /// linear R = ao, G = roughness, B = metal, A = height: BC7
    Orm,
    /// a decay mask's R = mask, G = height: BC5 (masks ship `ktx2.mh`; PNG masters `mask` + `height`)
    #[allow(dead_code)]
    MaskMh,
}

impl CraftMap {
    fn key(self) -> &'static str {
        match self {
            Self::Albedo => "albedo",
            Self::Normal => "normal",
            Self::Orm => "orm",
            Self::MaskMh => "mh",
        }
    }
}

fn craft_sampled(mut img: Image) -> Image {
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        address_mode_w: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 16,
        ..Default::default()
    });
    img.asset_usage = RenderAssetUsages::RENDER_WORLD;
    img
}

/// RGBA8 mip chain to 1 x 1 (2 x 2 box, colour channels in linear light when `srgb`), mip 0 first.
fn craft_mips(px: Vec<u8>, w: usize, h: usize, srgb: bool) -> (Vec<u8>, u32) {
    let lut: Vec<f32> = (0..256).map(|i| if srgb { srgb_to_lin(i as f32 / 255.0) } else { i as f32 / 255.0 }).collect();
    let enc = |v: f32| (if srgb { lin_to_srgb(v.clamp(0.0, 1.0)) } else { v.clamp(0.0, 1.0) } * 255.0 + 0.5) as u8;
    let (mut out, mut cur, mut cw, mut ch, mut n) = (px.clone(), px, w, h, 1u32);
    while cw > 1 || ch > 1 {
        let (nw, nh) = ((cw / 2).max(1), (ch / 2).max(1));
        let mut nx = vec![0u8; nw * nh * 4];
        for y in 0..nh {
            for x in 0..nw {
                for c in 0..4 {
                    let at = |xx: usize, yy: usize| cur[(yy.min(ch - 1) * cw + xx.min(cw - 1)) * 4 + c];
                    let s = [at(2 * x, 2 * y), at(2 * x + 1, 2 * y), at(2 * x, 2 * y + 1), at(2 * x + 1, 2 * y + 1)];
                    nx[(y * nw + x) * 4 + c] = if c < 3 {
                        enc(s.iter().map(|&v| lut[v as usize]).sum::<f32>() * 0.25)
                    } else {
                        ((s.iter().map(|&v| v as u32).sum::<u32>() + 2) / 4) as u8
                    };
                }
            }
        }
        out.extend_from_slice(&nx);
        cur = nx;
        cw = nw;
        ch = nh;
        n += 1;
    }
    (out, n)
}

/// A craft2 map as a GPU-ready image (repeat sampler, 16x anisotropy, the CPU copy dropped after upload) and
/// whether it came from KTX2: `ktx2.<map>` (tools/craft_tex2/ktxenc: BC7 sRGB albedo, BC5 normal, BC7 linear ORM
/// with height in A, full mips) when the file is there and the GPU takes BC (`bc_ok`); else the PNG masters
/// (assets_src/textures/craft2, RGBA8 with box mips; ORM packed from the rough / ao / height PNGs).
pub fn craft_image(set: &serde_json::Value, map: CraftMap, bc_ok: bool) -> Option<(Image, bool)> {
    let srgb = map == CraftMap::Albedo;
    if bc_ok {
        if let Some(p) = set.get("ktx2").and_then(|k| k.get(map.key())).and_then(|v| v.as_str()).and_then(asset_path) {
            let img = std::fs::read(&p)
                .map_err(|e| e.to_string())
                .and_then(|b| bevy::image::ktx2_buffer_to_image(&b, bevy::image::CompressedImageFormats::BC, srgb).map_err(|e| format!("{e:?}")));
            match img {
                Ok(img) => return Some((craft_sampled(img), true)),
                Err(e) => bevy::log::warn!("craft2 {}: {e}; using the PNG master", p.display()),
            }
        }
    }
    let png = |k: &str| set.get(k).and_then(|v| v.as_str()).and_then(asset_path).and_then(|p| image::open(p).ok());
    let (w, h, px) = match map {
        CraftMap::Albedo | CraftMap::Normal => {
            let i = png(if srgb { "albedo" } else { "normal" })?.to_rgba8();
            (i.width(), i.height(), i.into_raw())
        }
        CraftMap::Orm => {
            let (ao, ro, hg) = (png("ao")?.to_luma8(), png("rough")?.to_luma8(), png("height")?.to_luma8());
            let m = if set.get("metal").and_then(|v| v.as_i64()).unwrap_or(0) != 0 { 255 } else { 0 };
            let px = ao.as_raw().iter().zip(ro.as_raw()).zip(hg.as_raw()).flat_map(|((a, r), hh)| [*a, *r, m, *hh]).collect();
            (ao.width(), ao.height(), px)
        }
        CraftMap::MaskMh => {
            let (mk, hg) = (png("mask")?.to_luma8(), png("height")?.to_luma8());
            let px = mk.as_raw().iter().zip(hg.as_raw()).flat_map(|(m, hh)| [*m, *hh, 0, 255]).collect();
            (mk.width(), mk.height(), px)
        }
    };
    let (data, mips) = craft_mips(px, w as usize, h as usize, srgb);
    let mut img = Image::default();
    img.data = Some(data);
    img.texture_descriptor.size = Extent3d { width: w, height: h, depth_or_array_layers: 1 };
    img.texture_descriptor.dimension = TextureDimension::D2;
    img.texture_descriptor.format = if srgb { TextureFormat::Rgba8UnormSrgb } else { TextureFormat::Rgba8Unorm };
    img.texture_descriptor.mip_level_count = mips;
    Some((craft_sampled(img), false))
}

/// The registry's decay masks `ids` (e.g. mould, stain, soot, moth) as two 2D arrays (albedo, mh), layer i = ids[i]:
/// one decay-mask binding (C3's voxel material under MEDIUM_CRAFT). KTX2 only; None when a mask is missing or the
/// masks differ in size or mips.
#[allow(dead_code)]
pub fn craft_mask_array(reg: &serde_json::Value, ids: &[&str], bc_ok: bool) -> Option<(Image, Image)> {
    let masks: Vec<&serde_json::Value> = ids.iter().map(|i| reg.get("masks").and_then(|m| m.get(*i))).collect::<Option<_>>()?;
    Some((craft_array(&masks, CraftMap::Albedo, bc_ok)?, craft_array(&masks, CraftMap::MaskMh, bc_ok)?))
}

/// The registry's decay masks `ids` as one mh array (R mask, G the set's height; layer i = ids[i]): the mask rows
/// I3's importer writes ship only `ktx2.mh` (no albedo), so this is the load path for them (I2's decay masks).
/// KTX2 only; None when a mask is missing or they differ in size or mips.
#[allow(dead_code)]
pub fn craft_mask_mh(reg: &serde_json::Value, ids: &[&str], bc_ok: bool) -> Option<Image> {
    let masks: Vec<&serde_json::Value> = ids.iter().map(|i| reg.get("masks").and_then(|m| m.get(*i))).collect::<Option<_>>()?;
    craft_array(&masks, CraftMap::MaskMh, bc_ok)
}

/// A single-layer image without its top `k` mips (a 4K hero set joining a 2048 array from mip 1).
fn drop_top(mut img: Image, k: u32) -> Image {
    let d = img.texture_descriptor.clone();
    let (bw, bh) = d.format.block_dimensions();
    let bs = d.format.block_copy_size(None).unwrap_or(16) as usize;
    let size = |m: u32| ((d.size.width >> m).max(1).div_ceil(bw) * (d.size.height >> m).max(1).div_ceil(bh)) as usize * bs;
    let skip: usize = (0..k).map(size).sum();
    if k == 0 || k >= d.mip_level_count || d.size.depth_or_array_layers != 1 || img.data.as_ref().is_none_or(|x| x.len() < skip) {
        return img;
    }
    img.data = img.data.take().map(|x| x[skip..].to_vec());
    img.texture_descriptor.size.width = (d.size.width >> k).max(1);
    img.texture_descriptor.size.height = (d.size.height >> k).max(1);
    img.texture_descriptor.mip_level_count = d.mip_level_count - k;
    img
}

/// Several sets' maps as one 2D array (layer i = sets[i], e.g. C1's per-set detail arrays): KTX2 when every set
/// ships the map in one format and shape (a larger power-of-two hero set joins from the mip that matches the
/// smallest), else None (the caller keeps its PNG path).
#[allow(dead_code)]
pub fn craft_array(sets: &[&serde_json::Value], map: CraftMap, bc_ok: bool) -> Option<Image> {
    let imgs: Vec<Image> = sets.iter().map(|s| craft_image(s, map, bc_ok).filter(|(_, k)| *k).map(|(i, _)| i)).collect::<Option<_>>()?;
    let w0 = imgs.iter().map(|i| i.texture_descriptor.size.width).min()?;
    let imgs: Vec<Image> = imgs
        .into_iter()
        .map(|i| {
            let w = i.texture_descriptor.size.width;
            let k = if w > w0 && w % w0 == 0 && (w / w0).is_power_of_two() { (w / w0).trailing_zeros() } else { 0 };
            drop_top(i, k)
        })
        .collect();
    let d0 = imgs.first()?.texture_descriptor.clone();
    if imgs.iter().any(|i| i.texture_descriptor.size != d0.size || i.texture_descriptor.format != d0.format || i.texture_descriptor.mip_level_count != d0.mip_level_count) {
        return None;
    }
    let data: Vec<u8> = imgs.iter().flat_map(|i| i.data.clone().unwrap_or_default()).collect();
    let mut img = imgs.into_iter().next()?;
    img.data = Some(data);
    img.texture_descriptor.size.depth_or_array_layers = sets.len() as u32;
    img.texture_view_descriptor = Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::D2Array), ..Default::default() });
    Some(img)
}

#[cfg(test)]
mod craft2_tests {
    use super::*;

    #[test]
    fn craft2_ktx2_or_png() {
        let Some(reg) = asset_path("assets/media/craft_textures.json").and_then(|p| std::fs::read_to_string(p).ok()).and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok()) else {
            return;
        };
        let (Some(felt), Some(kraft)) = (reg["sets"].get("felt_wool"), reg["sets"].get("kraft_liner")) else { return };
        if felt.get("ktx2").is_none() {
            return;
        }
        let (a, ktx) = craft_image(felt, CraftMap::Albedo, true).unwrap();
        assert!(ktx);
        assert_eq!(a.texture_descriptor.format, TextureFormat::Bc7RgbaUnormSrgb);
        let n = a.texture_descriptor.mip_level_count as usize;
        let s = a.texture_descriptor.size.width as usize;
        assert_eq!(n, s.trailing_zeros() as usize + 1);
        let bytes: usize = (0..n).map(|k| (((s >> k).max(1) + 3) / 4).pow(2) * 16).sum();
        assert_eq!(a.data.as_ref().unwrap().len(), bytes);
        assert_eq!(craft_image(felt, CraftMap::Normal, true).unwrap().0.texture_descriptor.format, TextureFormat::Bc5RgUnorm);
        assert_eq!(craft_image(felt, CraftMap::Orm, true).unwrap().0.texture_descriptor.format, TextureFormat::Bc7RgbaUnorm);
        let (p, ktx) = craft_image(kraft, CraftMap::Orm, false).unwrap();
        assert!(!ktx);
        assert_eq!(p.texture_descriptor.format, TextureFormat::Rgba8Unorm);
        assert_eq!(p.texture_descriptor.mip_level_count as usize, (p.texture_descriptor.size.width as usize).trailing_zeros() as usize + 1);
        let arr = craft_array(&[felt, kraft], CraftMap::Albedo, true).unwrap();
        assert_eq!(arr.texture_descriptor.size.depth_or_array_layers, 2);
        assert_eq!(arr.data.as_ref().unwrap().len(), 2 * bytes);
    }
}
