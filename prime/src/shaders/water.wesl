// Water surface: animated multi-octave waves, depth-tinted colour and opacity,
// foam on falls/shorelines, streaking sheets on falling water, PBR reflections.

import bevy_pbr::render::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::globals,
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> wparams: vec4<f32>;
// the biome's water colours (biomes::water_of)
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var<uniform> wshallow: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var<uniform> wdeep: vec4<f32>;

fn hash21(p: vec2<f32>) -> f32 {
    var q = fract(p * vec2<f32>(0.1031, 0.1030));
    q = q + dot(q, q.yx + 33.33);
    return fract((q.x + q.y) * q.x);
}

fn vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash21(i), hash21(i + vec2<f32>(1.0, 0.0)), u.x),
        mix(hash21(i + vec2<f32>(0.0, 1.0)), hash21(i + vec2<f32>(1.0, 1.0)), u.x),
        u.y
    );
}

fn wave_h(q: vec2<f32>, t: f32) -> f32 {
    return vnoise(q * 0.55 + vec2<f32>(t * 0.21, t * 0.08)) * 0.55
        + vnoise(q * 1.6 + vec2<f32>(-t * 0.37, t * 0.29)) * 0.28
        + vnoise(q * 4.3 + vec2<f32>(t * 0.83, -t * 0.61)) * 0.12
        + vnoise(q * 11.0 + vec2<f32>(-t * 1.7, t * 1.3)) * 0.05;
}

fn wave_normal(p: vec2<f32>, t: f32, strength: f32) -> vec3<f32> {
    let e = 0.04;
    let hx = wave_h(p + vec2<f32>(e, 0.0), t) - wave_h(p - vec2<f32>(e, 0.0), t);
    let hz = wave_h(p + vec2<f32>(0.0, e), t) - wave_h(p - vec2<f32>(0.0, e), t);
    return normalize(vec3<f32>(-hx / (2.0 * e) * strength, 1.0, -hz / (2.0 * e) * strength));
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let p = in.world_position.xyz;
    let t = globals.time;
    let geo = normalize(in.world_normal);
    let depth = in.color.r;
    let foam_in = in.color.g;
    var n = geo;
    var foam = foam_in;
    if (geo.y > 0.4) {
        let wn = wave_normal(p.xz, t, 0.55);
        n = normalize(vec3<f32>(wn.x + geo.x, 1.0, wn.z + geo.z));
        foam = foam_in * smoothstep(0.35, 0.75, vnoise(p.xz * 2.2 + vec2<f32>(t * 0.4, -t * 0.2)) + 0.25);
    } else {
        // falling sheet: fast downward streaks
        let s = vnoise(vec2<f32>((p.x + p.z) * 4.0, p.y * 1.6 + t * 9.0));
        let s2 = vnoise(vec2<f32>((p.x - p.z) * 9.0, p.y * 3.0 + t * 13.0));
        n = normalize(geo + vec3<f32>(0.0, s * 0.6 - 0.3, 0.0));
        foam = clamp(0.25 + s * 0.55 + s2 * 0.35 - 0.2, 0.0, 1.0);
    }
    let shallow = wshallow.rgb;
    let deep = wdeep.rgb;
    var colr = mix(shallow, deep, depth);
    colr = mix(colr, vec3<f32>(0.78, 0.80, 0.80), foam * 0.85);
    var alpha = clamp(mix(0.42, 0.94, depth) + foam * 0.35, 0.0, 1.0);
    if (geo.y <= 0.4) {
        // falling sheets stay see-through so columns read as streams, not cards
        alpha = clamp(0.18 + foam * 0.5, 0.0, 0.75);
    }
    @if(MEDIUM_RESIN)
    if (wparams.x > 0.5) {
        // resin (craft medium): poured, glossy, saturated turquoise; slow broad swells, crisp
        // highlights, faint trapped bubbles and a lighter meniscus rim at the shore
        if (geo.y > 0.4) {
            let rn = wave_normal(p.xz * 0.45, t * 0.25, 0.32);
            n = normalize(vec3<f32>(rn.x + geo.x, 1.0, rn.z + geo.z));
        }
        foam = foam * 0.15;
        let rim = 1.0 - smoothstep(0.0, 0.3, depth);
        colr = mix(shallow, deep, smoothstep(0.05, 0.95, depth));
        colr = mix(colr, wparams.yzw, rim * 0.75);
        let cell = floor(p.xz * 9.0);
        let b = hash21(cell + vec2<f32>(3.0, 7.0));
        let bp = fract(p.xz * 9.0) - vec2<f32>(0.5);
        let dot_ = (1.0 - smoothstep(0.05, 0.16, length(bp) * (0.6 + b))) * step(0.93, b) * wshallow.w;
        colr = mix(colr, vec3<f32>(0.85, 0.97, 0.95), dot_ * 0.55 * (1.0 - depth * 0.5));
        alpha = clamp(mix(0.72, 0.97, depth) + rim * 0.1, 0.0, 1.0);
        if (geo.y <= 0.4) {
            alpha = clamp(0.5 + foam, 0.0, 0.9);
        }
    }
    pbr_input.material.base_color = vec4<f32>(colr, alpha);
    pbr_input.material.perceptual_roughness = mix(0.03, 0.55, foam);
    @if(MEDIUM_RESIN)
    if (wparams.x > 0.5) {
        pbr_input.material.perceptual_roughness = 0.02;
    }
    pbr_input.material.metallic = 0.0;
    pbr_input.N = n;
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
