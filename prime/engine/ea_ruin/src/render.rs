//! RuinRenderPlugin: drop-in rendering of the ruin layers for the editor (feature "render").
//!
//! * Stone/terrain: per chunk, triangles split by dominant palette slot -> `WeatheredMaterial` of that
//!   MT id (triplanar). Vertex colours carry the weathering masks the shader already reads
//!   (R wet = 0, G = soot from `RuinStack::soot_at`, B salt = 0).
//! * Moss: overlay shell (same surface, +1 cm, depth-biased) with MT25 albedo_h (A = clump height),
//!   vertex alpha = min(2.5 x moss density, 1), alpha-mask 0.22 (A x vertex alpha) -> height-blended moss edges. MT25 normal/orm.
//! * Soot: multiply-blend shell, vertex rgb = 1 - 0.88 x soot (the shader's G mask alone tops out ~50% darker).
//! * Dressing: hairline/drip decal strips, grass tuft cards and ivy leaf strips (alpha-mask cards).
//!
//! Turnkey: insert `RuinScene { world, stack, .. }` and set `dirty`; or call `chunk_layers` /
//! NOTE: textures need a Repeat default sampler: `ImagePlugin { default_sampler: ea_materials::repeat_sampler() }`.
//! `dressing` yourself (what the editor does with its own `VoxWorld`). See README "Pass 4".
use crate::{foliage, stains::Layer, DecalKind, RuinOp, RuinStack};
use bevy::{asset::RenderAssetUsages, image::{ImageAddressMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor}, mesh::{Indices, PrimitiveTopology}, prelude::*};
use ea_materials::weathered::{weathered, WeatherOpts, WeatherPlugin, WeatheredMaterial};
use ea_voxel::{mesh_chunk, World, PALETTE};
use std::collections::{HashMap, HashSet};

pub struct RuinRenderPlugin;
impl Plugin for RuinRenderPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<WeatherPlugin>() { app.add_plugins(WeatherPlugin); }
        app.init_resource::<RuinPreview>().add_systems(Startup, init_assets).add_systems(Update, (rebuild_scene, preview_system).chain());
    }
}

/// Shared materials. `stone[slot]` follows `ea_voxel::PALETTE`.
#[derive(Resource, Clone)]
pub struct RuinAssets { /** pass 18: [fresh blood, old blood, claw gouge, cobweb, dust] */ pub fromsoft: [Handle<StandardMaterial>; 5], /** pass 16 */ pub tide_line: Handle<StandardMaterial>, /** pass 16 alligator char */ pub charred: Handle<StandardMaterial>, pub stone: Vec<Handle<WeatheredMaterial>>, /// [moss (MT25), blood, frost, scarlet rot] shells (see OV_*)
    pub overlays: [Handle<StandardMaterial>; N_OV], /// stain splat decal atlas (blood | frost | rot | salt)
    pub splats: Handle<StandardMaterial>, /// preview ghosts: result (cyan) and removed material (ember orange)
    pub ghost: Handle<StandardMaterial>, pub ghost_removed: Handle<StandardMaterial>, pub blood_drip: Handle<StandardMaterial>, pub rot_tuft: Handle<StandardMaterial>, pub soot: Handle<StandardMaterial>, pub hairline: Handle<StandardMaterial>, pub drip: Handle<StandardMaterial>, pub grass: Handle<StandardMaterial>, pub ivy: Handle<StandardMaterial>,
    /// pass 10: dangling/fallen boards (MT11 oak), roots, lead cames, leaded glass (tint via vertex colour)
    pub plank: Handle<StandardMaterial>, /** pass 12 thin pieces: oak / waterlogged (MT27) / rotted (MT28) */ pub piece_wood: [Handle<StandardMaterial>; 3], pub root: Handle<StandardMaterial>, pub lead: Handle<StandardMaterial>, pub glass: Handle<StandardMaterial> }

/// Optional turnkey scene. Set `dirty` (chunks) or `all_dirty` after edits.
#[derive(Resource)]
pub struct RuinScene { pub world: World, pub stack: RuinStack, pub offset: Vec3, pub dirty: HashSet<IVec3>, pub all_dirty: bool, pub seed: u32 }

#[derive(Component)] pub struct RuinChunk(pub IVec3);
#[derive(Component)] pub struct RuinDressingMesh;

fn repeat(s: &mut ImageLoaderSettings) { s.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor { address_mode_u: ImageAddressMode::Repeat, address_mode_v: ImageAddressMode::Repeat, ..ImageSamplerDescriptor::linear() }); }

pub fn make_assets(assets: &AssetServer, wm: &mut Assets<WeatheredMaterial>, sm: &mut Assets<StandardMaterial>) -> RuinAssets {
    // pass 16: palette slots keep their library look; ruin-side extra slot 8 (STAINED_OAK) = MT11 with a warm brown
    // tint for thick oak structures (the pale MT11 read as stone on a cabin)
    let mut stone: Vec<_> = PALETTE.iter().map(|id| wm.add(weathered(assets, id, WeatherOpts { triplanar: Some(0.5), soot: 0.0, salt: 0.0, vertex_masks: true, ..default() }))).collect();
    stone.push(wm.add(weathered(assets, "MT11", WeatherOpts { triplanar: Some(0.5), soot: 0.0, salt: 0.0, vertex_masks: true, tint: Color::srgb(0.78, 0.55, 0.34), ..default() })));
    // moss = registered library material MT25 "Ruin moss"; albedo swapped for the baked albedo+height
    // (A = height) so the overlay height-blends / alpha-masks into the stone
    let mut moss = ea_materials::material(assets, "MT25", ea_materials::MatOpts { tint: Color::srgb(0.62, 0.70, 0.52), ..default() });
    moss.base_color_texture = Some(assets.load_builder().with_settings(repeat).load("materials/MT25/albedo_h.png"));
    moss.alpha_mode = AlphaMode::Mask(0.22); moss.depth_bias = 40.0; moss.perceptual_roughness = 0.95;
    let moss = sm.add(moss);
    let stain = |sm: &mut Assets<StandardMaterial>, p: &'static str, tint: Color, rough: f32, cut: f32, bias: f32, refl: f32| sm.add(StandardMaterial {
        base_color: tint, base_color_texture: Some(assets.load_builder().with_settings(repeat).load(p)), perceptual_roughness: rough, reflectance: refl,
        alpha_mode: AlphaMode::Mask(cut), depth_bias: bias, ..default() });
    let blood = stain(sm, "ruin/blood.png", Color::WHITE, 0.35, 0.3, 42.0, 0.5);
    let frost = stain(sm, "ruin/frost.png", Color::srgb(0.82, 0.92, 1.0), 0.3, 0.3, 44.0, 0.7);
    let rot = stain(sm, "ruin/rot.png", Color::WHITE, 0.8, 0.45, 46.0, 0.4);
    let card = |sm: &mut Assets<StandardMaterial>, p: &'static str, tint: Color| sm.add(StandardMaterial { base_color: tint, base_color_texture: Some(assets.load(p)), alpha_mode: AlphaMode::Mask(0.4), double_sided: true, cull_mode: None, perceptual_roughness: 0.7, diffuse_transmission: 0.25, ..default() });
    // soot char shell: multiplicative, unlit -> darkens whatever is under it (stone, moss) by vertex rgb
    let soot = sm.add(StandardMaterial { base_color: Color::WHITE, unlit: true, alpha_mode: AlphaMode::Multiply, depth_bias: 45.0, ..default() });
    let flat = |sm: &mut Assets<StandardMaterial>, c: Color, bias: f32| sm.add(StandardMaterial { base_color: c, perceptual_roughness: 0.9, depth_bias: bias, double_sided: true, cull_mode: None, ..default() });
    let tide = flat(sm, Color::srgb(0.10, 0.085, 0.06), 52.0); let salt = flat(sm, Color::srgb(0.78, 0.76, 0.68), 52.0);
    let ghost = |sm: &mut Assets<StandardMaterial>, c: Color, e: LinearRgba| sm.add(StandardMaterial { base_color: c, emissive: e, alpha_mode: AlphaMode::Blend, double_sided: true, cull_mode: None, perceptual_roughness: 0.4, ..default() });
    // pass 8 algae: MT25 albedo+height, slimy (low roughness, higher reflectance), deep olive tint
    // pass 13: algae must read as slick, dark green-black and glossy — distinct from the matte bright moss (it
    // used the same MT25 albedo with a light green tint). Keep MT25 only for its alpha breakup; near-black olive
    // base, very low roughness, high reflectance + clearcoat so it catches specular highlights like wet slime.
    let mut algae = ea_materials::material(assets, "MT25", ea_materials::MatOpts { tint: Color::srgb(0.10, 0.16, 0.07), ..default() });
    algae.base_color_texture = Some(assets.load_builder().with_settings(repeat).load("materials/MT25/albedo_h.png"));
    algae.base_color = Color::srgb(0.10, 0.16, 0.07); algae.metallic_roughness_texture = None; algae.normal_map_texture = None;
    algae.alpha_mode = AlphaMode::Mask(0.24); algae.emissive = LinearRgba::BLACK; algae.depth_bias = 47.0; algae.perceptual_roughness = 0.06; algae.reflectance = 0.9;
    algae.clearcoat = 1.0; algae.clearcoat_perceptual_roughness = 0.03; algae.double_sided = true; algae.cull_mode = None;
    let algae = sm.add(algae);
    let tide_line = sm.add(StandardMaterial { base_color_texture: Some(assets.load_builder().with_settings(repeat).load("ruin/tide_line.png")), alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.9, double_sided: true, cull_mode: None, depth_bias: 60.0, ..default() });
    let charred = sm.add(StandardMaterial { base_color_texture: Some(assets.load_builder().with_settings(repeat).load("ruin/char_alligator_albedo.png")),
        normal_map_texture: Some(assets.load_builder().with_settings(|s: &mut ImageLoaderSettings| { repeat(s); s.is_srgb = false; }).load("ruin/char_alligator_normal.png")),
        base_color: Color::srgb(0.22, 0.18, 0.16), perceptual_roughness: 0.62, reflectance: 0.35, double_sided: true, cull_mode: None, ..default() });
    let mut fs = |file: &str, col: Color, rough: f32, unlit: bool, bias: f32| sm.add(StandardMaterial { base_color: col, base_color_texture: Some(assets.load(format!("ruin/{file}"))),
        alpha_mode: AlphaMode::Blend, perceptual_roughness: rough, reflectance: if rough < 0.3 { 0.6 } else { 0.2 }, unlit, double_sided: true, cull_mode: None, depth_bias: bias, ..default() });
    let fromsoft = [fs("blood_spat.png", Color::srgb(0.42, 0.015, 0.02), 0.12, false, 80.0), fs("blood_spat.png", Color::srgba(0.16, 0.07, 0.045, 0.92), 0.95, false, 70.0),
        fs("claw_gouge.png", Color::WHITE, 0.85, false, 90.0), fs("cobweb.png", Color::srgba(0.86, 0.85, 0.82, 0.85), 0.9, false, 0.0), fs("dust.png", Color::srgba(0.62, 0.58, 0.52, 0.9), 1.0, false, 60.0)];
    RuinAssets { fromsoft, tide_line, charred, stone, overlays: [moss, blood, frost, rot.clone(), tide, salt, rot, algae], soot,
        splats: sm.add(StandardMaterial { base_color_texture: Some(assets.load("ruin/splats.png")), alpha_mode: AlphaMode::Mask(0.5), perceptual_roughness: 0.45, depth_bias: 58.0, double_sided: true, cull_mode: None, ..default() }),
        ghost: ghost(sm, Color::srgba(0.35, 0.85, 1.0, 0.30), LinearRgba::rgb(0.08, 0.45, 0.75)),
        ghost_removed: ghost(sm, Color::srgba(1.0, 0.45, 0.12, 0.45), LinearRgba::rgb(0.9, 0.3, 0.05)),
        blood_drip: sm.add(StandardMaterial { base_color: Color::srgb(0.22, 0.015, 0.012), perceptual_roughness: 0.3, depth_bias: 55.0, ..default() }),
        // vivid baked petals (straight alpha, colour-dilated) + a little emissive so they stay saturated in shade
        rot_tuft: sm.add(StandardMaterial { base_color_texture: Some(assets.load("ruin/rot_flower.png")), base_color: Color::srgb(0.92, 0.92, 0.92), alpha_mode: AlphaMode::Mask(0.5), unlit: true, double_sided: true, cull_mode: None, ..default() }), // unlit: crossed cards have no consistent normal, lit back faces went muddy
        hairline: sm.add(StandardMaterial { base_color: Color::srgb(0.02, 0.018, 0.016), perceptual_roughness: 1.0, depth_bias: 60.0, ..default() }),
        drip: sm.add(StandardMaterial { base_color: Color::srgba(0.07, 0.075, 0.06, 0.5), alpha_mode: AlphaMode::Blend, perceptual_roughness: 1.0, depth_bias: 50.0, ..default() }),
        grass: card(sm, "ruin/grass_tuft.png", Color::WHITE), ivy: card(sm, "ruin/ivy_leaf.png", Color::WHITE),
        plank: { let mut m = ea_materials::material(assets, "MT11", ea_materials::MatOpts { tint: Color::srgb(0.78, 0.70, 0.60), ..default() }); m.double_sided = true; m.cull_mode = None; sm.add(m) },
        piece_wood: ["MT11", "MT27", "MT28"].map(|id| { let mut m = ea_materials::material(assets, id, ea_materials::MatOpts { tint: Color::srgb(0.80, 0.72, 0.62), ..default() }); m.double_sided = true; m.cull_mode = None; sm.add(m) }),
        root: sm.add(StandardMaterial { base_color: Color::srgb(0.20, 0.14, 0.09), perceptual_roughness: 0.85, depth_bias: 30.0, double_sided: true, cull_mode: None, ..default() }),
        lead: sm.add(StandardMaterial { base_color: Color::srgb(0.16, 0.16, 0.17), metallic: 0.6, perceptual_roughness: 0.45, double_sided: true, cull_mode: None, ..default() }),
        glass: sm.add(StandardMaterial { base_color: Color::srgba(1.0, 1.0, 1.0, 0.55), alpha_mode: AlphaMode::Blend, perceptual_roughness: 0.08, reflectance: 0.7, double_sided: true, cull_mode: None, emissive: LinearRgba::rgb(0.02, 0.025, 0.02), ..default() }) }
}
fn init_assets(mut c: Commands, a: Res<AssetServer>, mut wm: ResMut<Assets<WeatheredMaterial>>, mut sm: ResMut<Assets<StandardMaterial>>) { c.insert_resource(make_assets(&a, &mut wm, &mut sm)); }

/// Soot weight fed to the shader's G mask (contrast-boosted, streaked vertically).
pub fn soot_weight(st: &RuinStack, p: Vec3) -> f32 {
    let s = st.soot_at(p); if s <= 0.0 { return 0.0; }
    let streak = 0.75 + 0.5 * (crate::fbm(p * Vec3::new(3.5, 0.8, 3.5), 3) * 0.5 + 0.5);
    ((s * 3.0 * streak).clamp(0.0, 1.0)).powf(0.6)
}

struct Acc { p: Vec<[f32; 3]>, n: Vec<[f32; 3]>, uv: Vec<[f32; 2]>, c: Vec<[f32; 4]>, i: Vec<u32> }
impl Acc {
    fn new() -> Self { Acc { p: vec![], n: vec![], uv: vec![], c: vec![], i: vec![] } }
    fn v(&mut self, p: Vec3, n: Vec3, uv: Vec2, c: [f32; 4]) -> u32 { self.p.push(p.to_array()); self.n.push(n.to_array()); self.uv.push(uv.to_array()); self.c.push(c); self.p.len() as u32 - 1 }
    fn quad(&mut self, q: [Vec3; 4], n: Vec3, uv: [Vec2; 4], c: [f32; 4]) { let b = self.p.len() as u32; for k in 0..4 { self.v(q[k], n, uv[k], c); } self.i.extend([b, b + 1, b + 2, b, b + 2, b + 3]); }
    fn mesh(self, tangents: bool) -> Option<Mesh> {
        if self.i.is_empty() { return None; }
        let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
        m.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.p); m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.n);
        m.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uv); m.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.c); m.insert_indices(Indices::U32(self.i));
        if tangents { m.generate_tangents().ok(); }
        Some(m)
    }
}

// pass 17: ruin's per-quad normal flip (orient_normals) removed — ea_voxel build-cell normals point outward now (tests/thin_normals.rs)
fn face_flip(pos: &[[f32; 3]], nrm: &[[f32; 3]], t: &[u32]) -> bool {
    let p = |k: u32| Vec3::from(pos[k as usize]);
    let f = (p(t[1]) - p(t[0])).cross(p(t[2]) - p(t[0]));
    let n: Vec3 = t.iter().map(|k| Vec3::from(nrm[*k as usize])).sum();
    f.dot(n) < 0.0
}

/// Overlay shells drawn over stone (index into `RuinAssets::overlays`).
pub const OV_MOSS: usize = 0; pub const OV_BLOOD: usize = 1; pub const OV_FROST: usize = 2; pub const OV_ROT: usize = 3;
/// Sub-voxel tide-line strips (dark mineral band + pale salt band), cut geometrically from the stone triangles.
/// Ruin-side extra voxel material slot (beyond ea_voxel::PALETTE): brown-stained oak.
pub const STAINED_OAK: u8 = ea_voxel::STAINED_OAK;
pub const OV_TIDE: usize = 4; pub const OV_SALT: usize = 5;
/// Pass 8: second scarlet-rot shell (rotated / rescaled UVs, complementary macro-noise weight -> breaks the
/// texture repeat on big walls) and the algae / slime shell.
pub const OV_ROT2: usize = 6; pub const OV_ALGAE: usize = 7; pub const N_OV: usize = 8;
const OV_LIFT: [f32; N_OV] = [0.012, 0.006, 0.009, 0.015, 0.0, 0.0, 0.016, 0.013];
const TEXTURED: [usize; 6] = [OV_MOSS, OV_BLOOD, OV_FROST, OV_ROT, OV_ROT2, OV_ALGAE];
fn smooth(a: f32, b: f32, x: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
/// Macro variation (pass 8): low-frequency (~6-8 m) noise for shell weights + tint, so a texture never
/// reads as the same tile twice across a wall.
pub fn macro_w(p: Vec3) -> f32 { (crate::fbm(p * 0.16, 0x51ac) * 0.9 + 0.5).clamp(0.0, 1.0) }
fn macro_tint(p: Vec3) -> [f32; 3] { let a = crate::fbm(p * 0.11, 0x7e1) ; let b = crate::fbm(p * 0.23, 0x7e2);
    let k = 0.86 + 0.28 * a; [k * (1.0 + 0.06 * b), k * (0.9 + 0.22 * b).min(1.12), k * (0.95 + 0.1 * a)] }

/// Soot weight that also looks one voxel into / around the surface: cracks, chips and debris
/// carved *after* a burn expose fresh faces whose own voxel never got soot (pass-4 light lines).
pub fn soot_weight_n(st: &RuinStack, p: Vec3, n: Vec3) -> f32 {
    let v = ea_voxel::VOX;
    let mut s = soot_weight(st, p);
    for q in [p - n * v, p - n * 2.0 * v, p + Vec3::X * v, p - Vec3::X * v, p + Vec3::Y * v, p - Vec3::Y * v, p + Vec3::Z * v, p - Vec3::Z * v] { s = s.max(soot_weight(st, q) * 0.92); }
    s
}

/// Meshes for one chunk: `(palette slot, stone mesh)`s, the soot multiply shell and the overlay shells.
pub struct ChunkLayers { pub stone: Vec<(usize, Mesh)>, pub soot: Option<Mesh>, pub overlays: Vec<(usize, Mesh)> }
pub fn chunk_layers(w: &World, st: &RuinStack, c: IVec3, clip: Option<(Vec3, Vec3)>) -> ChunkLayers {
    let mut m = mesh_chunk(w, c, 1); if m.idx.is_empty() { return ChunkLayers { stone: vec![], soot: None, overlays: vec![] }; }
    // pass 12: clip to a straight edge. Culling whole triangles by centroid left a sawtooth along every panel
    // border; instead keep any triangle with a vertex inside and clamp outside vertices onto the box (x/z).
    let inside: Vec<bool> = m.pos.iter().map(|p| clip.map_or(true, |(lo, hi)| { let p = Vec3::from(*p); !(p.cmplt(lo).any() || p.cmpgt(hi).any()) })).collect();
    if let Some((lo, hi)) = clip { for p in m.pos.iter_mut() { p[0] = p[0].clamp(lo.x, hi.x); p[2] = p[2].clamp(lo.z, hi.z); } }
    let mut soot = Acc::new(); let mut smap: HashMap<u32, u32> = HashMap::new();
    let mut by: HashMap<usize, (Acc, HashMap<u32, u32>)> = HashMap::new();
    let mut ov: Vec<(Acc, HashMap<(u32, u8), u32>)> = (0..N_OV).map(|_| (Acc::new(), HashMap::new())).collect();
    let floods: Vec<(Vec3, f32, [f32; 3], u32)> = st.ops.iter().filter_map(|o| match o.kind { crate::RuinKind::Flood { level } => Some((Vec3::from(o.at), o.radius, crate::stains::tide_lines(o, level), o.seed)),
        // pass 9: sunk structures get the same crisp tide strips at (and just under) the waterline -> readable from afar
        crate::RuinKind::Sunk { level, .. } => Some((Vec3::from(o.at), o.radius, [level + 0.05, level - 0.35, level - 0.9], o.seed)), _ => None }).collect();
    let sw_cache: HashMap<u32, f32> = m.idx.iter().map(|&k| (k, soot_weight_n(st, Vec3::from(m.pos[k as usize]), Vec3::from(m.nrm[k as usize])))).collect();
    for t in m.idx.chunks(3) {
        if !t.iter().any(|k| inside[*k as usize]) { continue; }
        { let q = |k: u32| Vec3::from(m.pos[k as usize]); if (q(t[1]) - q(t[0])).cross(q(t[2]) - q(t[0])).length_squared() < 1e-12 { continue; } }
        let mut wsum = [0.0f32; ea_voxel::NMAT]; for &k in t { for s in 0..ea_voxel::NMAT { wsum[s] += m.wx[k as usize][s]; } }
        let slot = (0..ea_voxel::NMAT).max_by(|a, b| wsum[*a].total_cmp(&wsum[*b])).unwrap();
        let (acc, map) = by.entry(slot).or_insert_with(|| (Acc::new(), HashMap::new()));
        let sw: Vec<f32> = t.iter().map(|k| sw_cache[k]).collect();
        let mut tri = [0u32; 3];
        for (j, &k) in t.iter().enumerate() {
            tri[j] = *map.entry(k).or_insert_with(|| { let p = Vec3::from(m.pos[k as usize]);
                // flooding: R = wet band below the waterline, B = salt / mineral tide lines
                let fl = st.stain_at(Layer::Water, p); let fr = st.stain_at(Layer::Frost, p); let salt = ((fl - 0.9) * 10.0).clamp(0.0, 1.0).max((fr * 1.2).min(0.9)); let wet = (fl * 1.3).min(1.0) * (1.0 - salt * 0.5);
                acc.v(p, Vec3::from(m.nrm[k as usize]), Vec2::ZERO, [wet, sw[j], salt, 1.0]) });
        }
        // mesh_chunk winding isn't consistent; orient each triangle CCW about its vertex normal
        let flip = face_flip(&m.pos, &m.nrm, t);
        acc.i.extend(if flip { [tri[0], tri[2], tri[1]] } else { tri });
        if sw.iter().any(|x| *x > 0.0) {
            let mut stt = [0u32; 3];
            for (j, &k) in t.iter().enumerate() { let p = Vec3::from(m.pos[k as usize]); let nn = Vec3::from(m.nrm[k as usize]);
                stt[j] = *smap.entry(k).or_insert_with(|| { let d = 1.0 - 0.9 * sw[j]; soot.v(p + nn * 0.002, nn, Vec2::ZERO, [d, d * 0.97, d * 0.95, 1.0]) }); }
            soot.i.extend(if flip { [stt[0], stt[2], stt[1]] } else { stt });
        }
        // projection axis from the FACE normal (pass 8). Overlay vertices are shared per (vertex, axis) only:
        // pass 7 shared them per vertex, so a wall triangle touching a floor-projected vertex at a wall base
        // inherited floor (x,z) UVs -> the texture stretched into vertical smears at every wall foot.
        let n = { let q = |k: u32| Vec3::from(m.pos[k as usize]); let f = (q(t[1]) - q(t[0])).cross(q(t[2]) - q(t[0]));
            if f.length_squared() > 1e-10 { f.normalize().abs() } else { Vec3::from(m.nrm[t[0] as usize]).abs() } };
        let axis: u8 = if n.y >= n.x && n.y >= n.z { 1 } else if n.x >= n.z { 0 } else { 2 };
        let proj0 = |p: Vec3| match axis { 1 => Vec2::new(p.x, p.z), 0 => Vec2::new(p.z, p.y), _ => Vec2::new(p.x, p.y) };
        let (ca, sa) = (0.61f32.cos(), 0.61f32.sin());
        let proj_b = |p: Vec3| { let u = proj0(p) * 1.17; Vec2::new(u.x * ca - u.y * sa + 0.37, u.x * sa + u.y * ca + 0.71) };
        // moss keeps its 0.6 tiling; stain shells tile finer (1.4) so their texture alpha carves sub-voxel edges
        let proj = |p: Vec3| proj0(p) * 0.6; let projs = |p: Vec3| proj0(p) * 1.4;
        // tide strips: intersect this triangle with each tide plane -> thin horizontal quads (crisp at any distance)
        if !floods.is_empty() {
            let tp: Vec<Vec3> = t.iter().map(|&k| Vec3::from(m.pos[k as usize])).collect();
            let tn = t.iter().map(|&k| Vec3::from(m.nrm[k as usize])).sum::<Vec3>().normalize_or(Vec3::Z);
            let ctr = (tp[0] + tp[1] + tp[2]) / 3.0;
            if tn.y.abs() < 0.75 { for (fc, fr, lines, seed) in &floods {
                if Vec3::new(ctr.x - fc.x, 0.0, ctr.z - fc.z).length() > *fr { continue; }
                let wob = crate::stains::tide_wob(ctr, *seed);
                for (li, l) in lines.iter().enumerate() {
                    let y = l + wob; let mut seg = vec![];
                    for e in 0..3 { let (a, b) = (tp[e], tp[(e + 1) % 3]); if (a.y - y) * (b.y - y) < 0.0 { seg.push(a.lerp(b, (y - a.y) / (b.y - a.y))); } }
                    if seg.len() != 2 { continue; }
                    let (a, b) = (seg[0], seg[1]); let e = tn * 0.015; let hw = if li == 0 { 0.11 } else { 0.07 };
                    let z = [Vec2::ZERO; 4]; let c1 = [1.0; 4];
                    ov[OV_TIDE].0.quad([a + e - Vec3::Y * hw, b + e - Vec3::Y * hw, b + e + Vec3::Y * hw, a + e + Vec3::Y * hw], tn, z, c1);
                    let (s0, s1) = (hw, hw + if li == 0 { 0.07 } else { 0.04 });
                    ov[OV_SALT].0.quad([a + e + Vec3::Y * s0, b + e + Vec3::Y * s0, b + e + Vec3::Y * s1, a + e + Vec3::Y * s1], tn, z, c1);
                }
            } }
        }
        let tri_c = t.iter().map(|&k| Vec3::from(m.pos[k as usize])).sum::<Vec3>() / 3.0;
        // stochastic tiling (pass 8): every 1.6 m cell (shell 2: grid offset by half a cell) gets its own random
        // rotation + offset, so the rot motif never repeats on a regular lattice; the two shells cross-fade
        let stoch = |c: Vec3, sh: f32, uv: Vec2| { let cell = ((c + Vec3::splat(sh)) / 1.6).floor().as_ivec3();
            let h = |s: u32| (crate::fbm(cell.as_vec3() * 7.31 + Vec3::splat(s as f32 * 3.7), s) * 0.5 + 0.5).fract();
            let a = h(11) * std::f32::consts::TAU; let (sa, ca) = a.sin_cos(); Vec2::new(uv.x * ca - uv.y * sa, uv.x * sa + uv.y * ca) + Vec2::new(h(12), h(13)) * 9.0 };
        let rot_base: Vec<f32> = t.iter().enumerate().map(|(j, &k)| { let p = Vec3::from(m.pos[k as usize]);
            let v = ea_voxel::VOX; let b = [Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y, Vec3::Z, -Vec3::Z].iter().map(|d| st.stain_at(Layer::Rot, p + *d * v)).sum::<f32>();
            let r = (st.stain_at(Layer::Rot, p) * 0.5 + b / 12.0) * 1.9; let r = if r > 0.08 { 0.55 + 0.45 * r.min(1.0) } else { 0.0 }; r * (1.0 - sw[j]) }).collect();
        for o in TEXTURED {
            let amt: Vec<f32> = t.iter().enumerate().map(|(j, &k)| { let p = Vec3::from(m.pos[k as usize]); match o {
                OV_MOSS => (st.moss_at(p) * 2.5).min(1.0) * (1.0 - sw[j]),
                OV_BLOOD => (st.stain_at(Layer::Blood, p) * 1.6).min(1.0),
                OV_FROST => (st.stain_at(Layer::Frost, p) * 2.0).min(1.0),
                OV_ALGAE => (st.stain_at(Layer::Algae, p) * 2.6).min(1.0) * (1.0 - sw[j]),
                // rot is split over two shells by macro noise; overlap in the blend zone so coverage never gaps
                OV_ROT => rot_base[j] * (1.0 - smooth(0.42, 0.72, macro_w(p)) * 0.95) * (0.75 + 0.35 * crate::fbm(p * 0.5, 0x3d)).clamp(0.45, 1.0),
                OV_ROT2 => rot_base[j] * smooth(0.28, 0.58, macro_w(p)) * (0.75 + 0.35 * crate::fbm(p * 0.5, 0x3e)).clamp(0.45, 1.0),
                _ => { // (unused) rot: blur the 0.5 m field over its 6 neighbours (kills the diamond/checker steps between
                    // vertices), then lift covered areas to >= 0.55 so the rot texture's own alpha decides the edge
                    let v = ea_voxel::VOX; let b = [Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y, Vec3::Z, -Vec3::Z].iter().map(|d| st.stain_at(Layer::Rot, p + *d * v)).sum::<f32>();
                    let r = (st.stain_at(Layer::Rot, p) * 0.5 + b / 12.0) * 1.9; let r = if r > 0.08 { 0.55 + 0.45 * r.min(1.0) } else { 0.0 }; r * (1.0 - sw[j]) } } }).collect();
            if !amt.iter().any(|a| *a > 0.05) { continue; }
            let (oa, om) = &mut ov[o]; let mut mt = [0u32; 3];
            for (j, &k) in t.iter().enumerate() { let p = Vec3::from(m.pos[k as usize]); let nn = Vec3::from(m.nrm[k as usize]);
                let uv = match o { OV_MOSS => proj(p), OV_ROT => stoch(tri_c, 0.0, projs(p)), OV_ROT2 => stoch(tri_c, 0.8, proj_b(p) * 1.4 * 0.83), OV_ALGAE => proj0(p) * 0.9, _ => projs(p) };
                if matches!(o, OV_ROT | OV_ROT2) { // stochastic tiling: unshared verts, so each 1.6 m cell keeps its own UV frame
                    mt[j] = oa.v(p + nn * OV_LIFT[o], nn, uv, { let q = macro_tint(p); [q[0], q[1], q[2], amt[j].max(0.0)] }); continue; }
                let tn = if matches!(o, OV_ALGAE | OV_BLOOD) { macro_tint(p) } else { [1.0; 3] };
                mt[j] = *om.entry((k, axis)).or_insert_with(|| oa.v(p + nn * OV_LIFT[o], nn, uv, [tn[0], tn[1], tn[2], amt[j].max(0.0)])); }
            oa.i.extend(if flip { [mt[0], mt[2], mt[1]] } else { mt });
        }
    }
    ChunkLayers { stone: by.into_iter().filter_map(|(s, (a, _))| a.mesh(false).map(|m| (s, m))).collect(), soot: soot.mesh(false),
        overlays: ov.into_iter().enumerate().filter_map(|(o, (a, _))| a.mesh(TEXTURED.contains(&o)).map(|m| (o, m))).collect() }
}

/// Debris piece (pass 5): stone cuboid + a multiply soot shell when it fell from a burned area.
pub fn spawn_debris(c: &mut Commands, meshes: &mut Assets<Mesh>, ra: &RuinAssets, st: &RuinStack, offset: Vec3, d: &crate::Debris) {
    let s = debris_soot(st, d.pos);
    let xf = Transform::from_translation(d.pos + offset + Vec3::Y * d.size * 0.3).with_rotation(Quat::from_rotation_y(d.yaw.to_radians())).with_scale(Vec3::splat(d.size));
    let mut m: Mesh = Cuboid::new(1.0, 0.7, 0.8).into(); let nv = m.count_vertices();
    m.insert_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.0, s, 0.0, 1.0]; nv]);
    c.spawn((Mesh3d(meshes.add(m)), MeshMaterial3d(ra.stone[d.mat as usize % ra.stone.len()].clone()), xf, RuinDressingMesh));
    if s > 0.0 {
        let mut m: Mesh = Cuboid::new(1.02, 0.714, 0.816).into(); let nv = m.count_vertices(); let k = 1.0 - 0.9 * s;
        m.insert_attribute(Mesh::ATTRIBUTE_COLOR, vec![[k, k * 0.97, k * 0.95, 1.0]; nv]);
        c.spawn((Mesh3d(meshes.add(m)), MeshMaterial3d(ra.soot.clone()), xf, RuinDressingMesh));
    }
}
/// Debris lands on unburned ground, so take the char of the burned area it came from
/// (max soot within ~2.5 m, falling off with distance).
pub fn debris_soot(st: &RuinStack, p: Vec3) -> f32 {
    let mut s: f32 = 0.0;
    for i in -4..=4 { for j in 0..=6 { for k in -4..=4 { let o = Vec3::new(i as f32, j as f32, k as f32) * 0.6; let f = 1.0 - (o.length() / 4.0).min(1.0) * 0.5; s = s.max(soot_weight(st, p + o) * f); } } }
    s
}

/// Decal + foliage card meshes for the whole stack: (hairlines, drips, grass, ivy, blood drips, rot flowers, stain splats).
pub fn dressing(w: &World, st: &RuinStack, seed: u32) -> [Option<Mesh>; 11] {
    let (mut pl, mut ro, mut le, mut gl) = (Acc::new(), Acc::new(), Acc::new(), Acc::new());
    let (mut h, mut d, mut g, mut iv, mut bd, mut rt) = (Acc::new(), Acc::new(), Acc::new(), Acc::new(), Acc::new(), Acc::new());
    let sp = splat_decals(w, st, seed);
    let z = [Vec2::ZERO; 4]; let white = [1.0; 4];
    for dc in &st.decals {
        let dn = Vec3::from(dc.normal).normalize_or(Vec3::Y);
        match dc.kind {
            DecalKind::BloodSpat | DecalKind::BloodOld | DecalKind::Gouge | DecalKind::Cobweb | DecalKind::Dust => continue, // pass 18: fromsoft_meshes
            DecalKind::Plank => { // thin box from hinge to tip, slightly tapered/splintered tip
                let (a, b) = (Vec3::from(dc.pts[0]), Vec3::from(dc.pts[1])); let ax = (b - a).normalize_or(Vec3::X); let sdv = dn.cross(ax).normalize_or(Vec3::Z) * dc.width * 0.5; let th = ax.cross(sdv).normalize_or(Vec3::Y) * 0.025;
                let len = (b - a).length(); let tp = 0.6; let c8 = [a - sdv - th, a + sdv - th, a + sdv + th, a - sdv + th, b - sdv * tp - th, b + sdv * tp * 0.4 - th, b + sdv * tp * 0.4 + th, b - sdv * tp + th];
                let uvs = [Vec2::new(0.0, 0.0), Vec2::new(dc.width, 0.0), Vec2::new(dc.width, len), Vec2::new(0.0, len)];
                for f in [[0, 1, 5, 4], [3, 7, 6, 2], [0, 4, 7, 3], [1, 2, 6, 5], [0, 3, 2, 1], [4, 5, 6, 7]] { let q = [c8[f[0]], c8[f[1]], c8[f[2]], c8[f[3]]]; let fnrm = (q[1] - q[0]).cross(q[3] - q[0]).normalize_or(Vec3::Y);
                    pl.quad(q, fnrm, uvs.map(|u| u * 0.5), white); }
                continue; }
            DecalKind::Glass => { let tints = [[0.80, 0.90, 0.78, 1.0], [0.72, 0.84, 0.70, 1.0], [0.88, 0.86, 0.66, 1.0], [0.70, 0.80, 0.86, 1.0]]; let tc = tints[dc.width as usize % 4];
                let p: Vec<Vec3> = dc.pts.iter().map(|x| Vec3::from(*x)).collect(); for k in 1..p.len().saturating_sub(1) { gl.quad([p[0], p[k], p[k + 1], p[k + 1]], dn, z, tc); } continue; }
            DecalKind::Lead => { for s in dc.pts.windows(2) { let (a, b) = (Vec3::from(s[0]), Vec3::from(s[1])); let sd = (b - a).cross(dn).normalize_or(Vec3::X) * dc.width * 0.5; let e = dn * dc.width * 0.35;
                le.quad([a + e - sd, a + e + sd, b + e + sd, b + e - sd], dn, z, white); le.quad([a - e - sd, a - e + sd, b - e + sd, b - e - sd], -dn, z, white);
                le.quad([a + e, a - e, b - e, b + e], sd.normalize_or(Vec3::X), z, white); } continue; }
            DecalKind::Root => { for s in dc.pts.windows(2) { let (a, b) = (Vec3::from(s[0]), Vec3::from(s[1])); let sd = (b - a).cross(Vec3::Y).normalize_or(Vec3::X) * dc.width * 0.5; let up = Vec3::Y * dc.width * 0.45;
                // rounded-ish: two sloped sides meeting at a raised ridge
                ro.quad([a - sd, a + up, b + up, b - sd], (up - sd).cross(b - a).normalize_or(Vec3::Y) * -1.0, z, white); ro.quad([a + up, a + sd, b + sd, b + up], Vec3::Y, z, white); } continue; }
            DecalKind::Vine => { let cell = if dc.pts.len() % 2 == 0 { 0.0 } else { 0.5 }; let wdt = dc.width * 3.0; let mut v = 0.0;
                for s in dc.pts.windows(2) { let (a, b) = (Vec3::from(s[0]), Vec3::from(s[1])); let n = w.normal(a); let sd = (b - a).cross(n).normalize_or(Vec3::X) * wdt * 0.5; let e = n * 0.04; let lift = n * wdt * 0.3; let dv = (b - a).length() / (wdt * 2.0);
                    iv.quad([a + e - sd, a + e + sd, b + e + sd, b + e - sd], n, [Vec2::new(cell, v), Vec2::new(cell + 0.5, v), Vec2::new(cell + 0.5, v + dv), Vec2::new(cell, v + dv)], white);
                    iv.quad([a + e, a + e + lift + sd * 0.6, b + e + lift + sd * 0.6, b + e], n, [Vec2::new(0.5 - cell, v), Vec2::new(1.0 - cell, v), Vec2::new(1.0 - cell, v + dv), Vec2::new(0.5 - cell, v + dv)], white);
                    v = (v + dv) % 1.0; } continue; }
            _ => {} }
        let acc = match dc.kind { DecalKind::Hairline => &mut h, DecalKind::Drip => &mut d, _ => &mut bd };
        for s in dc.pts.windows(2) { let (a, b) = (Vec3::from(s[0]), Vec3::from(s[1])); let n = w.normal(a); let sd = (b - a).cross(n).normalize_or(Vec3::X) * dc.width * 0.5; let e = n * 0.015;
            acc.quad([a + e - sd, a + e + sd, b + e + sd, b + e - sd], n, z, white); }
    }
    for c in foliage::cards(w, st, seed) {
        match c.kind {
            foliage::CardKind::Grass => for k in 0..3 { let a = c.yaw + k as f32 * 1.047; let t = Vec3::new(a.cos(), 0.0, a.sin()) * c.size * 0.6; let up = (c.normal * 0.7 + Vec3::Y * 0.3).normalize() * c.size * 1.1; let p = c.pos - c.normal * 0.03;
                g.quad([p - t, p + t, p + t + up, p - t + up], Vec3::Y, [Vec2::new(0.0, 1.0), Vec2::new(1.0, 1.0), Vec2::new(1.0, 0.0), Vec2::new(0.0, 0.0)], white); },
            foliage::CardKind::Ivy => {
                // leaf strip along the vine: atlas cell picked per vine, v runs down the vine, strip tilted off the wall
                let cell = if c.pts.len() % 2 == 0 { 0.0 } else { 0.5 }; let wdt = c.size * 2.4; let mut v = 0.0;
                for s in c.pts.windows(2) { let (a, b) = (s[0], s[1]); let n = w.normal(a); let sd = (b - a).cross(n).normalize_or(Vec3::X) * wdt * 0.5;
                    let e = n * 0.05; let lift = n * wdt * 0.25; let dv = (b - a).length() / (wdt * 2.0);
                    // two cards per segment: one flat on the wall, one lifted -> leaves stand off the stone
                    iv.quad([a + e - sd, a + e + sd, b + e + sd, b + e - sd], n, [Vec2::new(cell, v), Vec2::new(cell + 0.5, v), Vec2::new(cell + 0.5, v + dv), Vec2::new(cell, v + dv)], white);
                    iv.quad([a + e, a + e + lift + sd * 0.6, b + e + lift + sd * 0.6, b + e], n, [Vec2::new(0.5 - cell, v), Vec2::new(1.0 - cell, v), Vec2::new(1.0 - cell, v + dv), Vec2::new(0.5 - cell, v + dv)], white);
                    v = (v + dv) % 1.0; }
            }
        }
    }
    // scarlet-rot bloom tufts: sparse on up-facing rotted voxels
    for (iv3, a) in st.stain(Layer::Rot) {
        if *a < 0.55 { continue; } let hsh = (iv3.x.wrapping_mul(73856093) ^ iv3.y.wrapping_mul(19349663) ^ iv3.z.wrapping_mul(83492791)) as u32 ^ seed;
        if hsh % 5 != 0 { continue; }
        let p = iv3.as_vec3() * ea_voxel::VOX; let n = w.normal(p); if n.y < 0.5 { continue; }
        let sz = 0.35 + 0.4 * a; let yaw = (hsh % 628) as f32 / 100.0;
        for k in 0..2 { let an = yaw + k as f32 * 1.57; let t = Vec3::new(an.cos(), 0.0, an.sin()) * sz * 0.5; let up = Vec3::Y * sz;
            rt.quad([p - t, p + t, p + t + up, p - t + up], Vec3::Y, [Vec2::new(0.0, 1.0), Vec2::new(1.0, 1.0), Vec2::new(1.0, 0.0), Vec2::new(0.0, 0.0)], white); }
    }
    [h.mesh(false), d.mesh(false), g.mesh(false), iv.mesh(false), bd.mesh(false), rt.mesh(false), sp.mesh(false), pl.mesh(true), ro.mesh(false), le.mesh(false), gl.mesh(false)]
}

/// Spawn every layer for `world` at `offset` (used by the turnkey scene and the demo).
/// `clip`: optional local-space box; triangles outside are skipped (several worlds side by side).
pub fn spawn_all(c: &mut Commands, meshes: &mut Assets<Mesh>, ra: &RuinAssets, w: &World, st: &RuinStack, offset: Vec3, seed: u32, clip: Option<(Vec3, Vec3)>) {
    let mut keys: Vec<IVec3> = w.chunks.keys().copied().collect(); keys.sort_by_key(|k| (k.x, k.y, k.z));
    for k in keys { spawn_chunk(c, meshes, ra, w, st, k, offset, clip); }
    spawn_dressing(c, meshes, ra, w, st, offset, seed);
    spawn_pieces(c, meshes, ra, st, offset, clip);
    for (k, m) in fromsoft_meshes(st, clip).into_iter().enumerate() { if let Some(m) = m { c.spawn((Mesh3d(meshes.add(m)), MeshMaterial3d(ra.fromsoft[k].clone()), Transform::from_translation(offset), RuinDressingMesh)); } }
}

/// Pass 18: meshes for the FromSoft decals, one per `RuinAssets::fromsoft` material.
pub fn fromsoft_meshes(st: &RuinStack, clip: Option<(Vec3, Vec3)>) -> [Option<Mesh>; 5] {
    let mut a: [Acc; 5] = std::array::from_fn(|_| Acc::new()); let white = [1.0; 4];
    for (i, dc) in st.decals.iter().enumerate() {
        let k = match dc.kind { DecalKind::BloodSpat => 0, DecalKind::BloodOld => 1, DecalKind::Gouge => 2, DecalKind::Cobweb => 3, DecalKind::Dust => 4, _ => continue };
        let p0 = Vec3::from(dc.pts[0]); if let Some((lo, hi)) = clip { if p0.cmplt(lo).any() || p0.cmpgt(hi).any() { continue; } }
        let n = Vec3::from(dc.normal).normalize_or(Vec3::Y); let h = (i as u32).wrapping_mul(2654435761);
        match k {
            0 | 1 | 4 => { let ax = Vec3::from(dc.pts[1]) - p0; let len = ax.length().max(dc.width); let t = (ax - n * ax.dot(n)).normalize_or(n.any_orthonormal_vector()); let b = n.cross(t);
                let (mj, mn) = (len * 0.65, dc.width); let ctr = p0 + t * len * 0.3 + n * if k == 4 { 0.006 } else { 0.01 };
                let (u0, v0) = if k == 4 { (0.0, 0.0) } else { ((h & 1) as f32 * 0.5, ((h >> 1) & 1) as f32 * 0.5) }; let cs = if k == 4 { 1.0 } else { 0.5 };
                a[k].quad([ctr - t * mj - b * mn, ctr + t * mj - b * mn, ctr + t * mj + b * mn, ctr - t * mj + b * mn], n,
                    [Vec2::new(u0, v0 + cs), Vec2::new(u0 + cs, v0 + cs), Vec2::new(u0 + cs, v0), Vec2::new(u0, v0)], white); }
            2 => { let m = dc.pts.len(); let mut acc_l = 0.0;
                for (j, s) in dc.pts.windows(2).enumerate() { let (p, q) = (Vec3::from(s[0]), Vec3::from(s[1])); let tw = |jj: usize| (std::f32::consts::PI * jj as f32 / (m - 1) as f32).sin().powf(0.6) * dc.width;
                    let sd = (q - p).cross(n).normalize_or(Vec3::X); let e = n * 0.008; let l2 = acc_l + (q - p).length();
                    a[2].quad([p + e - sd * tw(j), q + e - sd * tw(j + 1), q + e + sd * tw(j + 1), p + e + sd * tw(j)], n, [Vec2::new(acc_l * 2.0, 1.0), Vec2::new(l2 * 2.0, 1.0), Vec2::new(l2 * 2.0, 0.0), Vec2::new(acc_l * 2.0, 0.0)], white); acc_l = l2; } }
            _ => { let (c0, pa, pb) = (p0, Vec3::from(dc.pts[1]), Vec3::from(dc.pts[2])); let mid = (pa + pb) * 0.5 + (c0 - (pa + pb) * 0.5) * 0.15 - Vec3::Y * dc.width;
                a[3].quad([c0, pa, mid, pb], n, [Vec2::new(0.0, 0.0), Vec2::new(1.0, 0.0), Vec2::new(0.75, 0.75), Vec2::new(0.0, 1.0)], white); } } }
    a.map(|x| x.mesh(false))
}

/// Waterline (level, creep height) affecting a point: the highest swamp op whose footprint covers it.
pub fn swamp_level(st: &RuinStack, p: Vec3) -> Option<(f32, f32)> {
    let mut best: Option<(f32, f32)> = None;
    for o in &st.ops { let (l, h) = match o.kind { crate::RuinKind::StiltSag { level, .. } | crate::RuinKind::PlankSink { level } => (level, 0.0),
            crate::RuinKind::Sunk { level, .. } => (level, 0.0), crate::RuinKind::WaterlineCreep { level, height } => (level, height * o.strength.max(0.2)), _ => continue };
        let a = Vec3::from(o.at); if Vec3::new(p.x - a.x, 0.0, p.z - a.z).length() > o.radius * 1.5 + 3.0 { continue; }
        best = Some(match best { None => (l, h), Some((bl, bh)) => (bl.max(l), bh.max(h)) }); }
    best
}
/// Vertex tint for a thin wood piece: underwater darkening, algae band at the waterline, moss creeping up,
/// blotchy rot by `decay`.
pub fn piece_tint(st: &RuinStack, pc: &crate::pieces::Piece, p: Vec3, sd: u32) -> [f32; 4] {
    let mix = |a: Vec3, b: Vec3, t: f32| a.lerp(b, t.clamp(0.0, 1.0));
    let mut col = Vec3::ONE; let n1 = crate::fbm(p * 1.3, sd); let n2 = crate::fbm(p * 3.1, sd ^ 0x33);
    if let Some((l, hc)) = swamp_level(st, p) { let h = p.y - l;
        if h < 0.0 { col *= Vec3::new(0.40, 0.43, 0.34); }
        let band = 0.22 + 0.25 * n1 + 0.3 * hc.min(1.0); let a = if h < -0.4 { 0.3 } else { 1.0 - (h / band).max(0.0) };
        col = mix(col, Vec3::new(0.05, 0.08, 0.04), a * 0.92);
        if hc > 0.0 && h > -0.1 { let m = ((1.0 - h / hc) + 0.6 * (n1 - 0.5)) * (0.4 + 0.9 * n2); col = mix(col, Vec3::new(0.34, 0.50, 0.20), m * 0.9); }
        if (0.0..0.5).contains(&h) { col *= 0.85 + 0.3 * h; } }
    if let Some(m) = flood_mark(st, p) { let h = p.y - (m + 0.06 * (n1 - 0.5));
        if h < 0.0 { col *= Vec3::new(0.46, 0.42, 0.36); }
        if h.abs() < 0.1 { col = mix(col, Vec3::new(0.82, 0.78, 0.66), 0.85); } else if (-0.6..0.0).contains(&h) { col = mix(col, Vec3::new(0.40, 0.34, 0.24), (1.0 + h / 0.6) * 0.5); } }
    if pc.burn > 0.0 { let b = pc.burn; if b > 0.45 { return { let e = (0.85 + 0.3 * n2).min(1.0); [e, e * 0.97, e * 0.94, 1.0] }; }
        let sc = (b / 0.45 * (0.7 + 0.6 * n2)).min(1.0); col = mix(col, Vec3::new(0.10, 0.07, 0.05), sc * 0.85); }
    // pass 13: rot reads as blotchy near-black brown patches with a grey-green fungal rim, not a uniform dim
    let d = pc.decay; let n3 = crate::fbm(p * 5.3, sd ^ 0x7c);
    let patch = ((n2 * 0.7 + n3 * 0.5 + d * 0.9 - 0.95) / 0.25).clamp(0.0, 1.0) * (d * 2.5).min(1.0);
    col *= Vec3::new(1.0 - 0.35 * d, 1.0 - 0.38 * d, 1.0 - 0.42 * d);
    let rim = (patch * (1.0 - patch) * 4.0) * 0.5; col = mix(col, Vec3::new(0.42, 0.44, 0.34), rim * d);
    col = mix(col, Vec3::new(0.16, 0.10, 0.06), patch * 0.92);
    [col.x, col.y, col.z, 1.0]
}
/// Pass 12: thin pieces as real oriented boxes (subdivided ~0.25 m so the waterline tint reads).
/// Pass 15: highest flood high-water mark covering p (Flood ops).
pub fn flood_mark(st: &RuinStack, p: Vec3) -> Option<f32> {
    st.ops.iter().filter_map(|o| match o.kind { crate::RuinKind::FloodDamage { mark } => { let a = Vec3::from(o.at); (Vec3::new(p.x - a.x, 0.0, p.z - a.z).length() <= o.radius + 0.5).then_some(mark) } _ => None }).reduce(f32::max)
}
/// Pass 15: driftwood caught on posts at the flood mark — synthetic thin pieces, derived from the ops (undo-safe).
pub fn flood_debris(st: &RuinStack) -> Vec<crate::pieces::Piece> {
    let mut v = vec![];
    for (oi, o) in st.ops.iter().enumerate() { let crate::RuinKind::FloodDamage { mark } = o.kind else { continue }; let a = Vec3::from(o.at);
        for (pi, k) in st.pieces().iter().enumerate() { if k.gone || !k.is_post() || Vec3::new(k.centre().x - a.x, 0.0, k.centre().z - a.z).length() > o.radius { continue; }
            let h = |s: u32| { let x = (pi as u32).wrapping_mul(0x9E37_79B9) ^ (oi as u32).wrapping_mul(0x85EB_CA6B) ^ s.wrapping_mul(0xC2B2_AE35) ^ o.seed; let x = (x ^ (x >> 15)).wrapping_mul(0x2C1B_3C6D); ((x ^ (x >> 13)) >> 8) as f32 / 16_777_216.0 };
            if h(1) < 0.42 || k.min_y() > mark { continue; } let pc = k.centre(); let n = 2 + (h(2) * 3.0) as usize;
            for j in 0..n { let j = j as u32; let yaw = h(10 + j) * 6.28; let len = 0.5 + 1.1 * h(20 + j); let th = 0.04 + 0.05 * h(30 + j);
                let off = Vec3::new(yaw.cos(), 0.0, yaw.sin()) * (k.half[0].max(k.half[2]) + th + 0.05);
                let y = mark - 0.08 - 0.25 * h(40 + j);
                let q = bevy_math::Quat::from_rotation_y(yaw + 1.5708) * bevy_math::Quat::from_rotation_z((h(50 + j) - 0.5) * 0.7) * bevy_math::Quat::from_rotation_x((h(60 + j) - 0.5) * 0.6);
                v.push(crate::pieces::Piece { c: (Vec3::new(pc.x, y, pc.z) + off).to_array(), half: [len * 0.5, th, th * 1.2], rot: q.to_array(), mat: 7, decay: 0.7, wet: true, gone: false, burn: 0.0 }); } } }
    v
}
/// Algae (slime) shell weight on a piece at p: dense just above the waterline, thinning up a noisy band.
pub fn piece_algae(st: &RuinStack, p: Vec3, sd: u32) -> f32 {
    let Some((l, hc)) = swamp_level(st, p) else { return 0.0 }; let h = p.y - l; let n1 = crate::fbm(p * 1.3, sd);
    let band = 0.22 + 0.25 * n1 + 0.3 * hc.min(1.0); if h < -0.5 { return 0.0; }
    ((1.0 - (h / band).max(0.0)) * (0.6 + 0.8 * crate::fbm(p * 2.7, sd ^ 0x99))).clamp(0.0, 1.0)
}
pub fn spawn_pieces(c: &mut Commands, meshes: &mut Assets<Mesh>, ra: &RuinAssets, st: &RuinStack, offset: Vec3, clip: Option<(Vec3, Vec3)>) {
    let mut accs: [Acc; 4] = [Acc::new(), Acc::new(), Acc::new(), Acc::new()]; let mut slime = Acc::new(); let mut tide = Acc::new();
    let drift = flood_debris(st);
    for (pi, pc) in st.pieces().iter().chain(drift.iter()).enumerate() { if pc.gone { continue; }
        if let Some((lo, hi)) = clip { let q = pc.centre(); if q.cmplt(lo).any() || q.cmpgt(hi).any() { continue; } }
        let slot = pc.wood() as usize; let a = &mut accs[slot];
        let (q, h, ctr) = (pc.q(), Vec3::from(pc.half), pc.centre()); let sd = pi as u32 * 977 + 5;
        for f in 0..6 { let k = f / 2; let sg = if f % 2 == 0 { 1.0 } else { -1.0 }; let (u, v) = ((k + 1) % 3, (k + 2) % 3);
            let (nu, nv) = (((h[u] * 2.0 / 0.25).ceil() as usize).clamp(1, 40), ((h[v] * 2.0 / 0.25).ceil() as usize).clamp(1, 40));
            let nrm = q * (Vec3::AXES[k] * sg); let b = a.p.len() as u32;
            for j in 0..=nv { for i in 0..=nu { let (s, t) = (i as f32 / nu as f32 * 2.0 - 1.0, j as f32 / nv as f32 * 2.0 - 1.0);
                let mut l = Vec3::ZERO; l[k] = h[k] * sg; l[u] = h[u] * s; l[v] = h[v] * t; let wp = ctr + q * l;
                // UV along the board's long axis keeps the oak grain running lengthwise
                let uv = Vec2::new(l[u] * 0.45, l[v] * 0.45); let uv = if h[u] >= h[v] { uv } else { Vec2::new(uv.y, uv.x) };
                a.v(wp, nrm, uv, piece_tint(st, pc, wp, sd)); } }
            for j in 0..nv { for i in 0..nu { let i0 = b + (j * (nu + 1) + i) as u32; let (i1, i2, i3) = (i0 + 1, i0 + (nu + 1) as u32, i0 + (nu + 2) as u32);
                let tri = |x: u32, y: u32, z: u32| { let (p0, p1, p2) = (a.p[x as usize], a.p[y as usize], a.p[z as usize]); if (Vec3::from(p1) - Vec3::from(p0)).cross(Vec3::from(p2) - Vec3::from(p0)).dot(nrm) >= 0.0 { [x, y, z] } else { [x, z, y] } };
                let t1 = tri(i0, i1, i3); let t2 = tri(i0, i3, i2); a.i.extend(t1); a.i.extend(t2);
                // slime shell quad (lifted 8 mm) where any corner carries algae
                let ws: Vec<f32> = [i0, i1, i2, i3].iter().map(|&k| piece_algae(st, Vec3::from(a.p[k as usize]), sd)).collect();
                if ws.iter().any(|x| *x > 0.05) { let b2 = slime.p.len() as u32;
                    for (k, &vi) in [i0, i1, i2, i3].iter().enumerate() { let q = Vec3::from(a.p[vi as usize]); slime.v(q + nrm * 0.008, nrm, Vec2::from(a.uv[vi as usize]) * 2.0, [1.0, 1.0, 1.0, (ws[k] * 1.8).min(1.0)]); }
                    let m = |x: u32| x - i0; let _ = m; let map = |x: u32| if x == i0 { b2 } else if x == i1 { b2 + 1 } else if x == i2 { b2 + 2 } else { b2 + 3 };
                    slime.i.extend(t1.map(map)); slime.i.extend(t2.map(map)); }
                let _ = pi; } } } }
    // pass 16 high-water mark: fine irregular tide-line decal strips wrapped round each piece at the mark
    for (pi, pc) in st.pieces().iter().enumerate() { if pc.gone { continue; } let ctr = pc.centre(); let Some(m) = flood_mark(st, ctr) else { continue };
        if let Some((lo, hi)) = clip { if ctr.cmplt(lo).any() || ctr.cmpgt(hi).any() { continue; } }
        let (q, h) = (pc.q(), Vec3::from(pc.half)); let l = pc.long(); let ay = (q * Vec3::AXES[l]).y; if ay.abs() < 0.3 || pc.min_y() > m || ctr.y + h[l] * ay.abs() < m { continue; }
        let (u, v) = ((l + 1) % 3, (l + 2) % 3); let sh = 0.11; let sd = pi as u32 * 31 + 7;
        // perimeter loop in the (u,v) cross-section, 4 sides
        let side = [(Vec3::AXES[u] * h[u], Vec3::AXES[v] * h[v], Vec3::AXES[u]), (Vec3::AXES[v] * h[v], -Vec3::AXES[u] * h[u], Vec3::AXES[v]), (-Vec3::AXES[u] * h[u], -Vec3::AXES[v] * h[v], -Vec3::AXES[u]), (-Vec3::AXES[v] * h[v], Vec3::AXES[u] * h[u], -Vec3::AXES[v])];
        let mut s0 = (pi as f32 * 0.37) % 1.0;
        for (a, b, nl) in side { let len = (b - a).length(); let n = ((len / 0.04).ceil() as usize).max(2); let nw = (q * nl).normalize();
            let at = |t: f32, dy: f32| { let lp = a + (b - a) * t + nl * 0.012; let wp = ctr + q * lp; let wob = 0.035 * (crate::fbm(wp * 3.1, sd) - 0.5) + 0.02 * (crate::fbm(wp * 9.0, sd ^ 3) - 0.5);
                let tl = (m + wob + dy - wp.y) / ay; ctr + q * (lp + Vec3::AXES[l] * tl) };
            for k in 0..n { let (t0, t1) = (k as f32 / n as f32, (k + 1) as f32 / n as f32); let (u0, u1) = (s0 + t0 * len / 0.9, s0 + t1 * len / 0.9);
                tide.quad([at(t0, -sh * 0.5), at(t1, -sh * 0.5), at(t1, sh * 0.5), at(t0, sh * 0.5)], nw, [Vec2::new(u0, 1.0), Vec2::new(u1, 1.0), Vec2::new(u1, 0.0), Vec2::new(u0, 0.0)], [1.0; 4]); }
            s0 += len / 0.9; } }
    if let Some(m) = tide.mesh(false) { c.spawn((Mesh3d(meshes.add(m)), MeshMaterial3d(ra.tide_line.clone()), Transform::from_translation(offset), RuinDressingMesh)); }
    if let Some(m) = slime.mesh(false) { c.spawn((Mesh3d(meshes.add(m)), MeshMaterial3d(ra.overlays[OV_ALGAE].clone()), Transform::from_translation(offset), RuinDressingMesh)); }
    for (k, a) in accs.into_iter().enumerate() { let Some(m) = a.mesh(true) else { continue };
        let mat = if k == 3 { ra.charred.clone() } else { ra.piece_wood[k].clone() }; c.spawn((Mesh3d(meshes.add(m)), MeshMaterial3d(mat), Transform::from_translation(offset), RuinDressingMesh)); }
}
pub fn spawn_chunk(c: &mut Commands, meshes: &mut Assets<Mesh>, ra: &RuinAssets, w: &World, st: &RuinStack, k: IVec3, offset: Vec3, clip: Option<(Vec3, Vec3)>) {
    let ChunkLayers { stone, soot, overlays } = chunk_layers(w, st, k, clip);
    if let Some(m) = soot { c.spawn((Mesh3d(meshes.add(m)), MeshMaterial3d(ra.soot.clone()), Transform::from_translation(offset), RuinChunk(k))); }
    for (s, m) in stone { c.spawn((Mesh3d(meshes.add(m)), MeshMaterial3d(ra.stone[s].clone()), Transform::from_translation(offset), RuinChunk(k))); }
    for (o, m) in overlays { c.spawn((Mesh3d(meshes.add(m)), MeshMaterial3d(ra.overlays[o].clone()), Transform::from_translation(offset), RuinChunk(k))); }
}
pub fn spawn_dressing(c: &mut Commands, meshes: &mut Assets<Mesh>, ra: &RuinAssets, w: &World, st: &RuinStack, offset: Vec3, seed: u32) {
    let mats = [ra.hairline.clone(), ra.drip.clone(), ra.grass.clone(), ra.ivy.clone(), ra.blood_drip.clone(), ra.rot_tuft.clone(), ra.splats.clone(), ra.plank.clone(), ra.root.clone(), ra.lead.clone(), ra.glass.clone()];
    for (m, mat) in dressing(w, st, seed).into_iter().zip(mats) { if let Some(m) = m { c.spawn((Mesh3d(meshes.add(m)), MeshMaterial3d(mat), Transform::from_translation(offset), RuinDressingMesh)); } }
    // debris (with burned-area char) is part of the dressing so rebuild_scene refreshes it too
    for d in &st.debris { spawn_debris(c, meshes, ra, st, offset, d); }
}

fn rebuild_scene(mut c: Commands, sc: Option<ResMut<RuinScene>>, ra: Option<Res<RuinAssets>>, mut meshes: ResMut<Assets<Mesh>>, chunks: Query<(Entity, &RuinChunk)>, dress: Query<Entity, With<RuinDressingMesh>>) {
    let (Some(mut sc), Some(ra)) = (sc, ra) else { return };
    if !sc.all_dirty && sc.dirty.is_empty() { return; }
    let all = sc.all_dirty; let dirty: HashSet<IVec3> = if all { sc.world.chunks.keys().copied().collect() } else { std::mem::take(&mut sc.dirty) };
    for (e, rc) in &chunks { if all || dirty.contains(&rc.0) { c.entity(e).despawn(); } }
    for e in &dress { c.entity(e).despawn(); }
    for k in &dirty { spawn_chunk(&mut c, &mut meshes, &ra, &sc.world, &sc.stack, *k, sc.offset, None); }
    spawn_dressing(&mut c, &mut meshes, &ra, &sc.world, &sc.stack, sc.offset, sc.seed);
    sc.all_dirty = false; sc.dirty.clear();
}

fn hsh(i: IVec3, s: u32) -> u32 { let mut x = (i.x.wrapping_mul(73856093) ^ i.y.wrapping_mul(19349663) ^ i.z.wrapping_mul(83492791)) as u32 ^ s.wrapping_mul(0x9e3779b9); x ^= x >> 15; x = x.wrapping_mul(0x2c1b3c6d); x ^ (x >> 12) }
/// Sub-voxel stain detail: projected splat quads (atlas cell per layer) scattered on the surface of stained
/// voxels with jitter, random spin and size, so blood / frost / rot read as spatter, crystals and pustules
/// instead of 0.5 m vertex blotches up close.
fn splat_decals(w: &World, st: &RuinStack, seed: u32) -> Acc {
    let mut a = Acc::new(); let v = ea_voxel::VOX;
    for (l, cell, per, thr) in [(Layer::Blood, Vec2::new(0.0, 0.0), 3u32, 0.35), (Layer::Frost, Vec2::new(0.5, 0.0), 2, 0.3), (Layer::Rot, Vec2::new(0.0, 0.5), 3, 0.25)] { // (water salt is drawn by the tide strips)
        let mut keys: Vec<(&IVec3, &f32)> = st.stain(l).iter().collect(); keys.sort_by_key(|(k, _)| (k.x, k.y, k.z));
        for (iv, amt) in keys { if *amt < thr { continue; }
            for j in 0..per { let h = hsh(*iv, seed ^ (l as u32 * 977) ^ j);
                if h % 3 == 0 { continue; }
                let f = |b: u32| ((h >> b) & 255) as f32 / 255.0;
                let p0 = iv.as_vec3() * v; let n0 = w.normal(p0);
                let t1 = n0.cross(if n0.y.abs() < 0.9 { Vec3::Y } else { Vec3::X }).normalize(); let t2 = n0.cross(t1);
                let p = crate::to_surface(w, p0 + (t1 * (f(0) - 0.5) + t2 * (f(8) - 0.5)) * v * 1.2);
                if w.sample(p).abs() > 0.08 { continue; }
                let n = w.normal(p); let t1 = n.cross(if n.y.abs() < 0.9 { Vec3::Y } else { Vec3::X }).normalize(); let t2 = n.cross(t1);
                let (sa, ca) = (f(16) * 6.283).sin_cos(); let (u, vv) = (t1 * ca + t2 * sa, -t1 * sa + t2 * ca);
                let sz = (0.12 + 0.35 * f(24)) * amt.min(1.0) * if l == Layer::Water { 2.0 } else { 1.0 } * 0.5;
                let e = n * (0.02 + 0.002 * j as f32);
                a.quad([p + e - u * sz - vv * sz, p + e + u * sz - vv * sz, p + e + u * sz + vv * sz, p + e - u * sz + vv * sz], n,
                    [cell, cell + Vec2::new(0.5, 0.0), cell + Vec2::new(0.5, 0.5), cell + Vec2::new(0.0, 0.5)], [1.0; 4]);
            }
        }
    }
    a
}

// ---------------- ruin preview (ghosted, Enshrouded build-style) ----------------
/// Preview entity marker (despawned on every preview refresh / commit / cancel).
#[derive(Component)] pub struct RuinPreviewMesh;
/// Ghost meshes for a not-yet-committed set of ops (preset / area brush): `result` = the surface after the
/// ops (cyan hologram), `removed` = original surface that the ops carve away (ember orange), `touched` chunks
/// (hide their real meshes while previewing).
pub struct PreviewMeshes { pub result: Vec<Mesh>, pub removed: Vec<Mesh>, pub touched: Vec<IVec3> }
/// Build preview ghosts on a *forked* world + stack (`fork_world` / `RuinStack::fork`): the real world, undo
/// and redo are never touched. Only chunks the ops touch are meshed. `settle = false` skips the final physics
/// Settle (the slowest op; debris from crumbles is still shown) for interactive previews.
pub fn preview_meshes(w: &World, st: &RuinStack, ops: &[RuinOp], clip: Option<(Vec3, Vec3)>, settle: bool) -> PreviewMeshes {
    let mut fw = crate::fork_world(w); let mut fs = st.fork(); let d0 = fs.debris.len();
    let ops: Vec<RuinOp> = ops.iter().filter(|o| settle || !matches!(o.kind, crate::RuinKind::Settle)).cloned().collect();
    let touched = fs.apply_all(&mut fw, ops);
    let tris = |w: &World, c: IVec3| { let m = mesh_chunk(w, c, 1); let mut out = vec![];
        for t in m.idx.chunks(3) { let p: [Vec3; 3] = [0, 1, 2].map(|j| Vec3::from(m.pos[t[j] as usize])); let nn = t.iter().map(|&k| Vec3::from(m.nrm[k as usize])).sum::<Vec3>().normalize_or(Vec3::Y);
            let ctr = (p[0] + p[1] + p[2]) / 3.0; if let Some((lo, hi)) = clip { if ctr.cmplt(lo).any() || ctr.cmpgt(hi).any() { continue; } }
            out.push((p, nn)); } out };
    let mut rem = Acc::new(); let mut res = Acc::new();
    let put = |a: &mut Acc, p: [Vec3; 3], n: Vec3, lift: f32| { let b = a.p.len() as u32; for q in p { a.v(q + n * lift, n, Vec2::ZERO, [1.0; 4]); } a.i.extend([b, b + 1, b + 2]); };
    for c in &touched { for (p, n) in tris(w, *c) { let ctr = (p[0] + p[1] + p[2]) / 3.0; if fw.sample(ctr) > 0.12 { put(&mut rem, p, n, 0.0); } } }
    for c in &touched { for (p, n) in tris(&fw, *c) { put(&mut res, p, n, 0.01); } }
    for d in fs.debris[d0..].to_vec() { let m: Mesh = Cuboid::new(d.size, d.size * 0.7, d.size * 0.8).into();
        if let (Some(bevy::mesh::VertexAttributeValues::Float32x3(ps)), Some(bevy::mesh::VertexAttributeValues::Float32x3(ns)), Some(idx)) = (m.attribute(Mesh::ATTRIBUTE_POSITION), m.attribute(Mesh::ATTRIBUTE_NORMAL), m.indices()) {
            let q = Quat::from_rotation_y(d.yaw.to_radians()); let base = d.pos + Vec3::Y * d.size * 0.3;
            let b = res.p.len() as u32; for (pp, nn) in ps.iter().zip(ns.iter()) { res.v(base + q * Vec3::from(*pp), q * Vec3::from(*nn), Vec2::ZERO, [1.0; 4]); }
            res.i.extend(idx.iter().map(|i| b + i as u32)); } }
    PreviewMeshes { result: res.mesh(false).into_iter().collect(), removed: rem.mesh(false).into_iter().collect(), touched }
}
pub fn spawn_preview(c: &mut Commands, meshes: &mut Assets<Mesh>, ra: &RuinAssets, pm: PreviewMeshes, offset: Vec3) {
    for m in pm.removed { c.spawn((Mesh3d(meshes.add(m)), MeshMaterial3d(ra.ghost_removed.clone()), Transform::from_translation(offset), RuinPreviewMesh)); }
    for m in pm.result { c.spawn((Mesh3d(meshes.add(m)), MeshMaterial3d(ra.ghost.clone()), Transform::from_translation(offset), RuinPreviewMesh)); }
}
/// Editor-facing preview state for the turnkey `RuinScene`. Set `ops` (e.g. `presets::expand` or
/// `area::expand`), `active = true`, bump `version` whenever the brush changes. The ghost rebuilds when the
/// brush is released (`released = true`) or after `debounce` s without a new version, never per frame.
/// `commit = true` applies the ops as normal undo steps; `active = false` cancels. History is never touched
/// by previewing (forked world). Real chunk meshes under the ghost are hidden while previewing.
#[derive(Resource)]
pub struct RuinPreview { pub ops: Vec<RuinOp>, pub active: bool, pub commit: bool, pub version: u32, pub released: bool, pub debounce: f32,
    /// include the physics Settle in the ghost (slower; off by default)
    pub settle: bool, /// last ghost build time (ms), for the editor HUD
    pub last_ms: f32, shown: Option<u32>, seen: Option<u32>, since: f32, hidden: Vec<IVec3> }
impl Default for RuinPreview { fn default() -> Self { RuinPreview { ops: vec![], active: false, commit: false, version: 0, released: false, debounce: 0.25, settle: false, last_ms: 0.0, shown: None, seen: None, since: 0.0, hidden: vec![] } } }
fn preview_system(mut c: Commands, time: Res<Time>, pv: Option<ResMut<RuinPreview>>, sc: Option<ResMut<RuinScene>>, ra: Option<Res<RuinAssets>>, mut meshes: ResMut<Assets<Mesh>>,
    ghosts: Query<Entity, With<RuinPreviewMesh>>, mut chunks: Query<(&RuinChunk, &mut Visibility)>) {
    let (Some(mut pv), Some(mut sc), Some(ra)) = (pv, sc, ra) else { return };
    let want = if pv.active { Some(pv.version) } else { None };
    // debounce: count time since the version last changed
    if want != pv.seen { pv.seen = want; pv.since = 0.0; } else { pv.since += time.delta_secs(); }
    let settled_in = pv.released || pv.since >= pv.debounce;
    if !pv.commit && (want == pv.shown || (want.is_some() && !settled_in)) { return; }
    for e in &ghosts { c.entity(e).despawn(); }
    let hidden = std::mem::take(&mut pv.hidden);
    for (rc, mut v) in &mut chunks { if hidden.contains(&rc.0) { *v = Visibility::Inherited; } }
    if pv.commit {
        let ops = std::mem::take(&mut pv.ops); let sc = &mut *sc; let t = sc.stack.apply_all(&mut sc.world, ops);
        sc.dirty.extend(t); pv.commit = false; pv.active = false; pv.shown = None; pv.released = false; return;
    }
    if pv.active {
        let t0 = std::time::Instant::now();
        let pm = preview_meshes(&sc.world, &sc.stack, &pv.ops, None, pv.settle);
        for (rc, mut v) in &mut chunks { if pm.touched.contains(&rc.0) { *v = Visibility::Hidden; } }
        pv.hidden = pm.touched.clone(); spawn_preview(&mut c, &mut meshes, &ra, pm, sc.offset);
        pv.last_ms = t0.elapsed().as_secs_f32() * 1e3;
    }
    pv.shown = want; pv.released = false;
}

/// Pass 17: draw a stamped blueprint's thin wood (from `ea_voxel::thin::split_thin`) as crisp board meshes with
/// the oak / wood_wet (MT27) / wood_rot (MT28) / char materials — no RuinStack needed (editor blueprint stamp).
pub fn spawn_thin(c: &mut Commands, meshes: &mut Assets<Mesh>, ra: &RuinAssets, pieces: &[ea_voxel::thin::Piece], offset: Vec3) {
    let mut st = RuinStack::default(); st.ctx.pieces = pieces.to_vec(); spawn_pieces(c, meshes, ra, &st, offset, None);
}
