//! Voxel surface material: StandardMaterial lighting + our triplanar texture-array shader.

use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;

pub type VoxelMaterial = ExtendedMaterial<StandardMaterial, VoxelExt>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
#[bind_group_data(VoxelKey)]
pub struct VoxelExt {
    #[texture(100, dimension = "2d_array")]
    #[sampler(101)]
    pub albedo: Handle<Image>,
    #[texture(102, dimension = "2d_array")]
    #[sampler(103)]
    pub normal: Handle<Image>,
    /// x: 0 = terrain, 1 = building
    #[uniform(104)]
    pub params: Vec4,
    /// the medium's per-layer shading (medium.rs `craft_uniform`; zero in semi-real)
    #[uniform(105)]
    pub craft: CraftU,
    /// craft2 terrain sets (mesher/craft/tex.rs; read only under MEDIUM_CRAFT): KTX2 arrays of
    /// albedo (BC7 sRGB), normal (BC5) and ORM (BC7: ao, rough, metal, height), one layer per set
    #[texture(106, dimension = "2d_array")]
    #[sampler(107)]
    pub c2_albedo: Option<Handle<Image>>,
    #[texture(108, dimension = "2d_array")]
    pub c2_normal: Option<Handle<Image>>,
    #[texture(109, dimension = "2d_array")]
    pub c2_orm: Option<Handle<Image>>,
    /// the registry's decay masks: decay albedo, and mh (R coverage 0..1, G height)
    #[texture(110, dimension = "2d_array")]
    #[sampler(111)]
    pub c2_mask: Option<Handle<Image>>,
    #[texture(112, dimension = "2d_array")]
    pub c2_mask_mh: Option<Handle<Image>>,
    /// the registry's `<set>_detail` micro tiles (1K), when it has them
    #[texture(113, dimension = "2d_array")]
    pub c2_det_albedo: Option<Handle<Image>>,
    #[texture(114, dimension = "2d_array")]
    pub c2_det_normal: Option<Handle<Image>>,
    #[uniform(115)]
    pub c2: Craft2U,
}

/// The craft2 terrain sets per slot (mesher/craft/tex.rs SLOTS; a vertex's tint code bits 18-20).
#[derive(bevy::render::render_resource::ShaderType, Reflect, Debug, Clone, Copy, Default, PartialEq)]
pub struct Craft2U {
    /// x array layer (-1 none), y tile_m, z height_m
    pub sets: [Vec4; 8],
    /// x detail layer (-1: none, the set itself at a fifth of its tile stands in), y detail tile_m
    pub det: [Vec4; 8],
    /// decay mask layers for dust, stain, mould, soot (-1 none)
    pub mask: [Vec4; 8],
    /// those masks' tile_m
    pub mask_tile: [Vec4; 8],
    /// x strip layer (reserved for GPT round 2's corrugated_edge strip, -1 none), y its tile_m, w 1 = bound
    pub misc: Vec4,
}

/// Per texture layer (index l: [l / 4][l % 4]) the medium's shading class and tile size (m),
/// plus the key light (dir to the sun, wrap), its colour (linear rgb, lux / pi) and the sheen.
#[derive(bevy::render::render_resource::ShaderType, Reflect, Debug, Clone, Copy, Default)]
pub struct CraftU {
    pub class: [Vec4; 7],
    pub tile: [Vec4; 7],
    pub sun: Vec4,
    pub sun_col: Vec4,
    pub sheen: Vec4,
}

/// The voxel pipeline's medium key (E2): the craft shading compiles in (shader def MEDIUM_CRAFT)
/// only for a material whose params.z is on, so the semi-real look runs master's shader.
/// `WP_MEDIUM_SHADER=1` forces it on (a bench probe: the craft code's cost with the look off).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct VoxelKey {
    pub craft: bool,
}

fn force_medium_shader() -> bool {
    static F: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *F.get_or_init(|| std::env::var("WP_MEDIUM_SHADER").is_ok_and(|v| v == "1"))
}

impl From<&VoxelExt> for VoxelKey {
    fn from(e: &VoxelExt) -> Self {
        VoxelKey { craft: e.params.z > 0.5 || force_medium_shader() }
    }
}

/// The water pipeline's medium key: the resin branch compiles in (MEDIUM_RESIN) only when on.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct WaterKey {
    pub resin: bool,
}

impl From<&WaterExt> for WaterKey {
    fn from(e: &WaterExt) -> Self {
        WaterKey { resin: e.params.x > 0.5 || force_medium_shader() }
    }
}

fn push_def(descriptor: &mut bevy::render::render_resource::RenderPipelineDescriptor, on: bool, def: &'static str) {
    if let (true, Some(f)) = (on, descriptor.fragment.as_mut()) {
        f.shader_defs.push(def.into());
    }
}

impl MaterialExtension for VoxelExt {
    fn fragment_shader() -> ShaderRef {
        "embedded://worldplanner/shaders/voxel.wesl".into()
    }
    fn specialize(
        _pipeline: &bevy::pbr::MaterialExtensionPipeline,
        descriptor: &mut bevy::render::render_resource::RenderPipelineDescriptor,
        _layout: &bevy::mesh::MeshVertexBufferLayoutRef,
        key: bevy::pbr::MaterialExtensionKey<Self>,
    ) -> Result<(), bevy::render::render_resource::SpecializedMeshPipelineError> {
        push_def(descriptor, key.bind_group_data.craft, "MEDIUM_CRAFT");
        Ok(())
    }
}

pub type WaterMaterial = ExtendedMaterial<StandardMaterial, WaterExt>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
#[bind_group_data(WaterKey)]
pub struct WaterExt {
    #[uniform(100)]
    pub params: Vec4,
    /// the biome's water: shallow and deep colours (linear rgb)
    #[uniform(101)]
    pub shallow: Vec4,
    #[uniform(102)]
    pub deep: Vec4,
}

impl MaterialExtension for WaterExt {
    fn fragment_shader() -> ShaderRef {
        "embedded://worldplanner/shaders/water.wesl".into()
    }
    fn specialize(
        _pipeline: &bevy::pbr::MaterialExtensionPipeline,
        descriptor: &mut bevy::render::render_resource::RenderPipelineDescriptor,
        _layout: &bevy::mesh::MeshVertexBufferLayoutRef,
        key: bevy::pbr::MaterialExtensionKey<Self>,
    ) -> Result<(), bevy::render::render_resource::SpecializedMeshPipelineError> {
        push_def(descriptor, key.bind_group_data.resin, "MEDIUM_RESIN");
        Ok(())
    }
}

pub struct VoxelMatPlugin;

impl Plugin for VoxelMatPlugin {
    fn build(&self, app: &mut App) {
        bevy::asset::embedded_asset!(app, "shaders/voxel.wesl");
        bevy::asset::embedded_asset!(app, "shaders/water.wesl");
        app.add_plugins((MaterialPlugin::<VoxelMaterial>::default(), MaterialPlugin::<WaterMaterial>::default()));
    }
}
