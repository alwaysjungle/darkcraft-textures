//! PERF-1 min-tier controls: a render scale and the quality tiers low / med / high / ultra.
//!
//! Nothing is touched unless a tier or a scale is asked for, so the default path stays today's look
//! (G2/G4 bit-exact). Sources, first wins: `--tier <t>` / `--render-scale <s>` on the command line,
//! `WP_TIER` / `WP_RENDER_SCALE`, the settings key `render.tier` / `render.scale` in `settings.json`
//! (asset root), and at run time the serve method `render.quality {tier, scale, save}`.
//! `high` is exactly today's values (2048 shadow map, 4 cascades to 220 m, TAA, SSAO High, far 20 km).
//! Render scale < 1 draws the 3D camera into an image of scaled size and a 2D camera stretches it over
//! the window (bilinear); the image's scale factor keeps the camera's logical viewport equal to the
//! window's, so cursor rays still line up. Texture "mip bias": wgpu has no sampler LOD bias, so the tier
//! clamps the finest mip (lod_min_clamp) on every mipmapped image with its own sampler: it saves texture
//! bandwidth, not VRAM (images on the global default sampler are left alone).
use bevy::anti_alias::{fxaa::Fxaa, taa::TemporalAntiAliasing};
use bevy::camera::{ImageRenderTarget, RenderTarget};
use bevy::image::ImageSampler;
use bevy::light::{CascadeShadowConfig, CascadeShadowConfigBuilder, DirectionalLightShadowMap};
use bevy::pbr::{ScreenSpaceAmbientOcclusion, ScreenSpaceAmbientOcclusionQualityLevel as Ssao};
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::window::{PrimaryWindow, WindowRef};
use serde_json::{json, Value};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tier {
    Low,
    Med,
    High,
    Ultra,
}

/// What a tier sets.
#[derive(Clone, Copy, Debug)]
pub struct Spec {
    pub shadow: usize,
    pub cascades: usize,
    pub shadow_dist: f32,
    pub taa: bool,
    pub ssao: Option<Ssao>,
    pub far: f32,
    pub mip_min: f32,
    pub scale: f32,
}

impl Tier {
    pub fn parse(s: &str) -> Option<Tier> {
        Some(match s.to_ascii_lowercase().as_str() {
            "low" => Tier::Low,
            "med" | "medium" => Tier::Med,
            "high" => Tier::High,
            "ultra" => Tier::Ultra,
            _ => return None,
        })
    }
    pub fn name(self) -> &'static str {
        ["low", "med", "high", "ultra"][self as usize]
    }
    pub fn spec(self) -> Spec {
        let s = |shadow, cascades, shadow_dist, taa, ssao, far, mip_min, scale| Spec { shadow, cascades, shadow_dist, taa, ssao, far, mip_min, scale };
        match self {
            Tier::Low => s(1024, 2, 120.0, false, None, 8000.0, 1.0, 0.75),
            Tier::Med => s(2048, 3, 160.0, true, Some(Ssao::Low), 12000.0, 0.0, 1.0),
            Tier::High => s(2048, 4, 220.0, true, Some(Ssao::High), 20000.0, 0.0, 1.0),
            Tier::Ultra => s(4096, 4, 300.0, true, Some(Ssao::Ultra), 20000.0, 0.0, 1.0),
        }
    }
}

/// The asked-for quality; `tier: None` and `scale: None` = today's path, untouched.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Quality {
    pub tier: Option<Tier>,
    pub scale: Option<f32>,
}

impl Quality {
    /// The render scale in effect (an explicit scale, else the tier's, else 1).
    pub fn scale(&self) -> f32 {
        self.scale.or(self.tier.map(|t| t.spec().scale)).unwrap_or(1.0).clamp(0.25, 1.0)
    }
    fn startup() -> Quality {
        let args: Vec<String> = std::env::args().collect();
        let arg = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
        let file = settings().unwrap_or(Value::Null);
        let key = |k: &str| file.get("render").and_then(|r| r.get(k)).cloned();
        let tier = arg("--tier").or(std::env::var("WP_TIER").ok()).or(key("tier").and_then(|v| v.as_str().map(String::from)));
        let scale = arg("--render-scale").or(std::env::var("WP_RENDER_SCALE").ok()).and_then(|v| v.parse().ok()).or(key("scale").and_then(|v| v.as_f64()).map(|x| x as f32));
        let q = Quality { tier: tier.as_deref().and_then(Tier::parse), scale };
        if q != Quality::default() {
            info!("quality: {}", describe(&q));
        }
        q
    }
}

fn settings_path() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var("BEVY_ASSET_ROOT").unwrap_or_else(|_| ".".into())).join("settings.json")
}

fn settings() -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(settings_path()).ok()?).ok()
}

pub fn describe(q: &Quality) -> String {
    let t = q.tier.map(|t| {
        let s = t.spec();
        format!("tier {} (shadow {} x{} cascades to {} m, {}, ssao {:?}, far {} m, mip clamp {})", t.name(), s.shadow, s.cascades, s.shadow_dist, if s.taa { "taa" } else { "fxaa" }, s.ssao, s.far, s.mip_min)
    });
    format!("{}, render scale {:.2}", t.unwrap_or_else(|| "tier default (today)".into()), q.scale())
}

pub struct QualityPlugin;

impl Plugin for QualityPlugin {
    fn build(&self, app: &mut App) {
        // Bevy 0.20 resources are entities: a resource inserted by default would shift every later entity id,
        // and the demo dressing picks depend on them (G4 arch_court 14 dB), so `Quality` exists only once asked for
        let q = Quality::startup();
        if q != Quality::default() {
            app.insert_resource(q);
        }
        app.add_systems(PostUpdate, (tier_sys, scale_sys, mip_sys).run_if(asked));
    }
}

/// Until a tier or scale is asked for, the systems do not run at all (the default schedule stays as it was).
fn asked(q: Option<Res<Quality>>, mut on: Local<bool>) -> bool {
    *on |= q.is_some_and(|q| *q != Quality::default());
    *on
}

/// Applies the tier when it changes and to cameras / suns spawned later.
#[allow(clippy::type_complexity)]
fn tier_sys(
    q: Res<Quality>,
    mut commands: Commands,
    mut cams: Query<(Entity, &mut Projection, Ref<Camera3d>), With<crate::state::CamRig>>,
    mut suns: Query<(&mut CascadeShadowConfig, Ref<DirectionalLight>)>,
    mut was: Local<Option<Tier>>,
) {
    let Some(t) = q.tier else {
        *was = None;
        return;
    };
    let fresh = *was != Some(t);
    *was = Some(t);
    let s = t.spec();
    if fresh {
        commands.insert_resource(DirectionalLightShadowMap { size: s.shadow });
    }
    for (e, mut proj, c) in &mut cams {
        if !fresh && !c.is_added() {
            continue;
        }
        let mut ec = commands.entity(e);
        match s.ssao {
            Some(l) => ec.insert(ScreenSpaceAmbientOcclusion { quality_level: l, ..default() }),
            None => ec.remove::<ScreenSpaceAmbientOcclusion>(),
        };
        if s.taa {
            ec.remove::<Fxaa>().insert(TemporalAntiAliasing::default());
        } else {
            ec.remove::<TemporalAntiAliasing>().insert(Fxaa::default());
        }
        if let Projection::Perspective(p) = &mut *proj {
            p.far = s.far;
        }
    }
    for (mut c, l) in &mut suns {
        if fresh || l.is_added() {
            *c = CascadeShadowConfigBuilder { num_cascades: s.cascades, maximum_distance: s.shadow_dist, ..default() }.build();
        }
    }
}

#[derive(Component)]
struct Scaled;
#[derive(Component)]
struct Blit;

/// Render scale: below 1 the world cameras draw into a scaled image that a 2D camera stretches over the window.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn scale_sys(
    q: Res<Quality>,
    win: Query<&Window, With<PrimaryWindow>>,
    mut cams: Query<(Entity, &mut RenderTarget, Has<Scaled>), (With<Camera3d>, With<crate::state::CamRig>)>,
    blits: Query<Entity, With<Blit>>,
    mut sprites: Query<&mut Sprite, With<Blit>>,
    mut images: ResMut<Assets<Image>>,
    mut st: Local<UVec2>,
    mut commands: Commands,
) {
    let Ok(w) = win.single() else { return };
    let s = q.scale();
    let phys = UVec2::new(w.physical_width(), w.physical_height());
    let want = if s < 0.999 && phys.x > 0 && phys.y > 0 { (phys.as_vec2() * s).round().as_uvec2().max(UVec2::ONE) } else { UVec2::ZERO };
    let new_cam = cams.iter().any(|(_, t, sc)| !sc && matches!(*t, RenderTarget::Window(WindowRef::Primary)));
    if want == *st && !(want != UVec2::ZERO && new_cam) {
        return;
    }
    *st = want;
    if want == UVec2::ZERO {
        for (e, mut t, sc) in &mut cams {
            if sc {
                *t = RenderTarget::Window(WindowRef::Primary);
                commands.entity(e).remove::<Scaled>();
            }
        }
        for e in &blits {
            commands.entity(e).despawn();
        }
        return;
    }
    let mut im = Image::new_target_texture(want.x, want.y, TextureFormat::Rgba8UnormSrgb, None);
    im.sampler = ImageSampler::linear();
    let h = images.add(im);
    for (e, mut t, sc) in &mut cams {
        if sc || matches!(*t, RenderTarget::Window(WindowRef::Primary)) {
            *t = RenderTarget::Image(ImageRenderTarget { handle: h.clone(), scale_factor: w.scale_factor() * s });
            commands.entity(e).insert(Scaled);
        }
    }
    let size = Vec2::new(w.width(), w.height());
    if sprites.is_empty() {
        commands.spawn((Name::new("RenderScaleBlit"), Camera2d, Camera { order: 100, ..default() }, Blit));
        commands.spawn((Name::new("RenderScaleImage"), Sprite { image: h, custom_size: Some(size), ..default() }, Blit));
    } else {
        for mut sp in &mut sprites {
            sp.image = h.clone();
            sp.custom_size = Some(size);
        }
    }
    info!("quality: render scale {s:.2}: {}x{} -> {}x{}", want.x, want.y, phys.x, phys.y);
}

/// The tier's finest-mip clamp on every mipmapped image with its own sampler (on a tier change and on load).
fn mip_sys(q: Res<Quality>, mut ev: MessageReader<AssetEvent<Image>>, mut images: ResMut<Assets<Image>>, mut last: Local<f32>) {
    let want = q.tier.map_or(0.0, |t| t.spec().mip_min);
    let ids: Vec<AssetId<Image>> = if want != *last {
        ev.clear();
        images.iter().map(|(id, _)| id).collect()
    } else if want > 0.0 {
        ev.read().filter_map(|e| if let AssetEvent::LoadedWithDependencies { id } | AssetEvent::Added { id } = e { Some(*id) } else { None }).collect()
    } else {
        ev.clear();
        return;
    };
    *last = want;
    for id in ids {
        let needs = images.get(id).is_some_and(|i| i.texture_descriptor.mip_level_count > 1 && matches!(&i.sampler, ImageSampler::Descriptor(d) if d.lod_min_clamp != want));
        if needs {
            if let Some(mut i) = images.get_mut(id) {
                if let ImageSampler::Descriptor(d) = &mut i.sampler {
                    d.lod_min_clamp = want;
                }
            }
        }
    }
}

/// Serve: `render.quality {tier?: "low|med|high|ultra|default", scale?: 0.25..1 | null, save?: bool}`
/// sets and/or reads the quality; `save` writes it to settings.json (render.tier / render.scale).
pub fn api(world: &mut World, m: &str, p: &Value) -> Result<Value, (i64, String, String)> {
    if m != "render.quality" {
        return Err((-32601, format!("no method {m}"), "render.quality {tier, scale, save}".into()));
    }
    let was = world.get_resource::<Quality>().copied();
    let mut q = was.unwrap_or_default();
    if let Some(t) = p.get("tier") {
        q.tier = match t.as_str() {
            // "default" once a tier ran = today's values (high): the tier systems never undo themselves
            None | Some("default") => q.tier.map(|_| Tier::High),
            Some(s) => Some(Tier::parse(s).ok_or((-32602, format!("unknown tier {s}"), "low, med, high, ultra or default".into()))?),
        };
    }
    if let Some(s) = p.get("scale") {
        q.scale = s.as_f64().map(|x| (x as f32).clamp(0.25, 1.0));
    }
    if Some(q) != was {
        world.insert_resource(q);
    }
    if p.get("save").and_then(|v| v.as_bool()).unwrap_or(false) {
        let mut f = settings().filter(|v| v.is_object()).unwrap_or_else(|| json!({}));
        f["render"] = json!({"tier": q.tier.map(|t| t.name()), "scale": q.scale});
        std::fs::write(settings_path(), serde_json::to_string_pretty(&f).unwrap_or_default()).map_err(|e| (-32000, format!("settings.json: {e}"), String::new()))?;
    }
    let spec = q.tier.map(|t| t.spec());
    Ok(json!({
        "tier": q.tier.map_or("default", |t| t.name()),
        "scale": q.scale(),
        "describe": describe(&q),
        "spec": spec.map(|s| json!({"shadow_map": s.shadow, "cascades": s.cascades, "shadow_dist_m": s.shadow_dist, "aa": if s.taa { "taa" } else { "fxaa" }, "ssao": format!("{:?}", s.ssao), "far_m": s.far, "mip_min_clamp": s.mip_min})),
    }))
}
