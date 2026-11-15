// Voxel surface shader: triplanar PBR from procedural texture arrays, with triplanar
// parallax occlusion (per-pixel relief from each layer's height channel: depth without
// geometry or memory cost; it fades out by 26 m).
// params.x = 0: terrain (8 material weights in color.xyzw, uv.xy, uv_b.xy, height-blended)
// params.x = 1: building (layer in uv.x, AO in color.r, per-voxel tone in color.g)
// params.y = 1: parallax on (WP_NO_POM=1 turns it off for A/B shots)

import bevy_pbr::render::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing, visibility_range_dither},
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::{view, lights},
    mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT,
    shadows::fetch_directional_shadow,
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var albedo_tex: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var albedo_samp: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var normal_tex: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var normal_samp: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var<uniform> params: vec4<f32>;
// params.z = 1: a medium (medium.rs, e.g. craft): per-layer shading class and tile size, key light
@if(MEDIUM_CRAFT)
struct Craft {
    klass: array<vec4<f32>, 7>,
    tile: array<vec4<f32>, 7>,
    sun: vec4<f32>,
    sun_col: vec4<f32>,
    sheen: vec4<f32>,
}
@if(MEDIUM_CRAFT)
@group(constants::MATERIAL_BIND_GROUP) @binding(105) var<uniform> craft: Craft;
// INTEG I2: the craft2 terrain sets (mesher/craft/tex.rs): KTX2 arrays (albedo BC7 sRGB, normal BC5,
// ORM BC7 = ao, rough, metal, height), the decay masks (albedo; mh = coverage, height) and the
// `<set>_detail` micro tiles. c2u is per slot (a craft terrain vertex's tint code bits 18-20).
@if(MEDIUM_CRAFT)
struct Craft2 {
    sets: array<vec4<f32>, 8>,
    det: array<vec4<f32>, 8>,
    mask: array<vec4<f32>, 8>,
    mask_tile: array<vec4<f32>, 8>,
    misc: vec4<f32>,
}
@if(MEDIUM_CRAFT)
@group(constants::MATERIAL_BIND_GROUP) @binding(106) var c2_albedo: texture_2d_array<f32>;
@if(MEDIUM_CRAFT)
@group(constants::MATERIAL_BIND_GROUP) @binding(107) var c2_samp: sampler;
@if(MEDIUM_CRAFT)
@group(constants::MATERIAL_BIND_GROUP) @binding(108) var c2_normal: texture_2d_array<f32>;
@if(MEDIUM_CRAFT)
@group(constants::MATERIAL_BIND_GROUP) @binding(109) var c2_orm: texture_2d_array<f32>;
@if(MEDIUM_CRAFT)
@group(constants::MATERIAL_BIND_GROUP) @binding(110) var c2_mask: texture_2d_array<f32>;
@if(MEDIUM_CRAFT)
@group(constants::MATERIAL_BIND_GROUP) @binding(111) var c2_mask_samp: sampler;
@if(MEDIUM_CRAFT)
@group(constants::MATERIAL_BIND_GROUP) @binding(112) var c2_mask_mh: texture_2d_array<f32>;
@if(MEDIUM_CRAFT)
@group(constants::MATERIAL_BIND_GROUP) @binding(113) var c2_det_albedo: texture_2d_array<f32>;
@if(MEDIUM_CRAFT)
@group(constants::MATERIAL_BIND_GROUP) @binding(114) var c2_det_normal: texture_2d_array<f32>;
@if(MEDIUM_CRAFT)
@group(constants::MATERIAL_BIND_GROUP) @binding(115) var<uniform> c2u: Craft2;

/// The medium's shading class of a layer (felt 1, cardboard 2, paper 3, wood 4, cotton 5,
/// pompom 6, yarn 7); 0 = semi-real shading.
@if(MEDIUM_CRAFT)
fn craft_class(layer: i32) -> i32 {
    if (params.z < 0.5) {
        return 0;
    }
    let l = clamp(layer, 0, 27);
    return i32(craft.klass[l / 4][l % 4] + 0.5);
}

/// Craft terrain (round C3, mesher/craft): uv.y >= 1000 is a packed tint (6-6-6 bits of
/// sqrt(c / 2)) that keeps the layer's grain and takes the tint's colour; decay in color.b; board faces (uv_b.x >= 2:
/// 2 + flute direction index + board thickness in m, uv_b.y = height in the board 0..1) get the
/// liner / fluted core / cavity pattern past ~6 m, where the mesh has no cavities of its own.
@if(MEDIUM_CRAFT)
struct CraftT {
    albedo: vec3<f32>,
    n: vec3<f32>,
    ao: f32,
}

// ---- craft fibre light (texture meeting items 2 and 6a; INTEG I2 darks + sheen/transmission):
// D:/WorldPlanner_bench/craft3c/wip/craft_fibre.wesl mirrored as craft_fibre_*, kept in its own functions
// so it can be deduped with the pieces' (I1) copy; keep the two identical ----
/// Sheen roughness and strength per shading class (felt 1, cardboard 2, paper 3, wood 4,
/// cotton 5, pom-pom 6, yarn 7): x roughness a, y strength k (0: no sheen lobe).
@if(MEDIUM_CRAFT)
fn craft_fibre_class(cls: i32) -> vec2<f32> {
    switch cls {
        case 1: { return vec2<f32>(0.55, 0.6); }
        case 5: { return vec2<f32>(0.7, 0.7); }
        case 6: { return vec2<f32>(0.6, 0.7); }
        case 7: { return vec2<f32>(0.45, 0.5); }
        default: { return vec2<f32>(0.5, 0.0); }
    }
}

/// Diffuse transmission per class (D10 start values: felt 0.15, pom-pom and yarn 0.35, paper
/// 0.25, cotton and stuffing 0.5, cardboard and wood 0).
@if(MEDIUM_CRAFT)
fn craft_fibre_transmission(cls: i32) -> f32 {
    switch cls {
        case 1: { return 0.15; }
        case 3: { return 0.25; }
        case 5: { return 0.5; }
        case 6, 7: { return 0.35; }
        default: { return 0.0; }
    }
}

/// The sun's shadow at world position `p` (1 lit, 0 in a cast shadow); `nrm` the geometric normal
/// (bias), `frag_xy` the fragment coordinate.
@if(MEDIUM_CRAFT)
fn craft_fibre_sun_shadow(p: vec3<f32>, nrm: vec3<f32>, frag_xy: vec2<f32>) -> f32 {
    let view_z = dot(vec4<f32>(view.view_from_world[0].z, view.view_from_world[1].z, view.view_from_world[2].z, view.view_from_world[3].z), vec4<f32>(p, 1.0));
    for (var i = 0u; i < lights.n_directional_lights; i = i + 1u) {
        if ((lights.directional_lights[i].flags & DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u) {
            return fetch_directional_shadow(i, vec4<f32>(p, 1.0), nrm, view_z, frag_xy);
        }
    }
    return 1.0;
}

/// Charlie sheen distribution, roughness `a` in (0, 1].
@if(MEDIUM_CRAFT)
fn craft_fibre_charlie_d(a: f32, noh: f32) -> f32 {
    let inv = 1.0 / max(a, 0.07);
    let s2 = max(1.0 - noh * noh, 0.0078125);
    return (2.0 + inv) * pow(s2, 0.5 * inv) / 6.2831853;
}

/// Neubelt-Pettineo sheen visibility.
@if(MEDIUM_CRAFT)
fn craft_fibre_neubelt_v(nol: f32, nov: f32) -> f32 {
    return clamp(1.0 / (4.0 * (nol + nov - nol * nov)), 0.0, 1.0);
}

/// Directional albedo of the sheen lobe E_s(NoV, a) (a fit, 0.04-0.42): the ambient sheen weight
/// and the share the diffuse gives up.
@if(MEDIUM_CRAFT)
fn craft_fibre_sheen_albedo(nov: f32, a: f32) -> f32 {
    let g = 1.0 - nov;
    return a * (0.12 + 0.3 * g * g * g) + 0.04 * (1.0 - a);
}

/// Sheen colour: the albedo half desaturated, at most 1.3x the albedo.
@if(MEDIUM_CRAFT)
fn craft_fibre_sheen_col(albedo: vec3<f32>, k: f32) -> vec3<f32> {
    let l = dot(albedo, vec3<f32>(0.2126, 0.7152, 0.0722));
    return min(mix(albedo, vec3<f32>(l), 0.5) * k, albedo * 1.3);
}

@if(MEDIUM_CRAFT)
struct CraftFibre {
    /// diffuse albedo after the sheen's share
    albedo: vec3<f32>,
    /// light to add on top of the PBR result; the caller multiplies it by diffuse occlusion
    extra: vec3<f32>,
}

/// Fibre light at one fragment: `albedo`, shading normal `n`, view `v`, direction to the sun
/// `l`, sun radiance `sun_l` (exposure applied), sun shadow `sh`, class sheen `ak` (craft_fibre_class),
/// diffuse wrap `w` (0 none), ambient irradiance `amb` (exposure applied).
@if(MEDIUM_CRAFT)
fn craft_fibre_light(albedo: vec3<f32>, n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, sun_l: vec3<f32>, sh: f32, ak: vec2<f32>, w: f32, amb: vec3<f32>) -> CraftFibre {
    var o: CraftFibre;
    let nov = clamp(dot(n, v), 1e-3, 1.0);
    let nl = dot(n, l);
    let nol = clamp(nl, 0.0, 1.0);
    let noh = clamp(dot(n, normalize(l + v)), 0.0, 1.0);
    let sc = craft_fibre_sheen_col(albedo, ak.y);
    let ea = craft_fibre_sheen_albedo(nov, ak.x);
    o.albedo = albedo * (1.0 - min(ea * ak.y, 0.5));
    let spec = sc * craft_fibre_charlie_d(ak.x, noh) * craft_fibre_neubelt_v(nol, nov) * nol;
    let wrap = clamp((nl + w) / (1.0 + w), 0.0, 1.0) - nol;
    o.extra = (spec + o.albedo * wrap * 0.5) * sun_l * sh + sc * ea * amb;
    return o;
}

// ---- INTEG I2: the craft terrain on the craft2 sets (mesher/craft/tex.rs binds them) ----

/// The craft rig's unshadowed bounce where the sun is shadowed (craft2_micro_shadow).
const CRAFT2_BOUNCE_SHADOW: f32 = 0.3;

/// Bisect switches (env WP_C2_DEBUG -> c2u.misc.z, a bit mask, 0 = off): 1 the fibre/micro sun
/// shadow forced lit, 2 craft2_layer keeps the medium layer's normal, 4 no micro-shadowing, 8 no
/// craft2 detail, 16 no decay; views (unlit): 32 the sun shadow c2sh, 64 the micro-shadow ao,
/// 128 the shadow cascade (red, green, blue, yellow) times c2sh, 256 the slot (hue), 512 the albedo,
/// 1024 the shading normal, 2048 the vertex colour (ao, tone, decay), 8192 the painted tint, 16384 the
/// layer (hue), 32768 the decay x4, 65536 the medium layer albedo, 131072 the craft2 texels; 4096 no
/// craft2 sets (slot 0, shaded).
@if(MEDIUM_CRAFT)
fn c2dbg(bit: u32) -> bool {
    return (u32(c2u.misc.z + 0.5) & bit) != 0u;
}

/// The sun's shadow cascade at view depth `view_z` (debug view 128).
@if(MEDIUM_CRAFT)
fn c2_cascade(view_z: f32) -> u32 {
    for (var i = 0u; i < lights.n_directional_lights; i = i + 1u) {
        if ((lights.directional_lights[i].flags & DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u) {
            for (var c = 0u; c < lights.directional_lights[i].num_cascades; c = c + 1u) {
                if (-view_z < lights.directional_lights[i].cascades[c].far_bound) {
                    return c;
                }
            }
            return 9u;
        }
    }
    return 8u;
}

/// Darks: micro-shadowing (Chan 2018) of the direct light in cavities. Bevy's AO only reaches the
/// ambient; here it also occludes the directional lights (the shadowed sun, the unshadowed bounce):
/// the direct diffuse radiance to take away, (1 - saturate(NoL + 2 ao^2 - 1)) of each light's
/// Lambert share (the sun's times its cast shadow `sh_sun`), exposure applied. The unshadowed
/// lights (the craft rig's bounce off the sunlit ground) also fall to CRAFT2_BOUNCE_SHADOW of
/// themselves where the sun is shadowed: the ground they bounce from is mostly shadowed there too.
@if(MEDIUM_CRAFT)
fn craft2_micro_shadow(albedo: vec3<f32>, n: vec3<f32>, ao: f32, sh_sun: f32) -> vec3<f32> {
    var o = vec3<f32>(0.0);
    let a2 = 2.0 * ao * ao - 1.0;
    var sun_seen = false;
    for (var i = 0u; i < lights.n_directional_lights; i = i + 1u) {
        let dl = &lights.directional_lights[i];
        let nl = dot(n, (*dl).direction_to_light);
        if (nl <= 0.0) {
            continue;
        }
        let ms = clamp(nl + a2, 0.0, 1.0);
        // sh: the share Bevy applied (the sun's cast shadow), keep: the share of it that stays
        var sh = 1.0;
        var keep = mix(CRAFT2_BOUNCE_SHADOW, 1.0, sh_sun) * ms;
        if (!sun_seen && ((*dl).flags & DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u) {
            sh = sh_sun;
            keep = ms;
            sun_seen = true;
        }
        o = o + albedo * (*dl).color.rgb * (nl * sh * (1.0 - keep) * 0.31830989);
    }
    return o * view.exposure;
}

/// A craft terrain vertex's craft2 slot (tint code bits 18-20, strata.rs `pack_s`); 0 when none or
/// the arrays are not bound (the medium's own layer grain then, as before).
@if(MEDIUM_CRAFT)
fn craft2_slot(code: f32) -> i32 {
    if (code < 999.5 || c2u.misc.w < 0.5 || c2dbg(4096u)) {
        return 0;
    }
    let s = i32((u32(round(code - 1000.0)) >> 18u) & 7u);
    if (c2u.sets[s].x < 0.0) {
        return 0;
    }
    return s;
}

/// One projection of a craft2 set: albedo, ORM and the tangent normal.
@if(MEDIUM_CRAFT)
struct C2P {
    a: vec3<f32>,
    orm: vec4<f32>,
    n: vec3<f32>,
}

@if(MEDIUM_CRAFT)
fn craft2_proj(li: i32, uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> C2P {
    var o: C2P;
    o.a = textureSampleGrad(c2_albedo, c2_samp, uv, li, dx, dy).rgb;
    o.orm = textureSampleGrad(c2_orm, c2_samp, uv, li, dx, dy);
    o.n = unpack_n(textureSampleGrad(c2_normal, c2_samp, uv, li, dx, dy));
    return o;
}

/// A craft2 set on the terrain: triplanar at the registry's tile (game metres) with the projections,
/// signs and blend of `triplanar`; projections under 1 % weight are skipped. No parallax: the sets'
/// height_m is real scale (0.4-9 mm), below what the march resolves.
@if(MEDIUM_CRAFT)
fn craft2_triplanar(slot: i32, q: Proj, gx: Proj, gy: Proj, nrm: vec3<f32>, sgn: vec3<f32>, sharp: f32) -> Surf {
    let st = c2u.sets[slot];
    let li = i32(st.x + 0.5);
    let t = st.y;
    let bw = blend_w(nrm, sharp);
    var a = vec3<f32>(0.0);
    var orm = vec4<f32>(0.0);
    var nn = vec3<f32>(0.0);
    var ws = 0.0;
    if (bw.x > 0.01) {
        let s = craft2_proj(li, q.x / t, gx.x / t, gy.x / t);
        let tn = vec3<f32>(s.n.x * sgn.x, s.n.y, s.n.z);
        a = a + bw.x * s.a;
        orm = orm + bw.x * s.orm;
        nn = nn + bw.x * vec3<f32>(tn.xy + nrm.zy, abs(tn.z) * nrm.x).zyx;
        ws = ws + bw.x;
    }
    if (bw.y > 0.01) {
        let s = craft2_proj(li, q.y / t, gx.y / t, gy.y / t);
        let tn = vec3<f32>(s.n.x * sgn.y, s.n.y, s.n.z);
        a = a + bw.y * s.a;
        orm = orm + bw.y * s.orm;
        nn = nn + bw.y * vec3<f32>(tn.xy + nrm.xz, abs(tn.z) * nrm.y).xzy;
        ws = ws + bw.y;
    }
    if (bw.z > 0.01) {
        let s = craft2_proj(li, q.z / t, gx.z / t, gy.z / t);
        let tn = vec3<f32>(-s.n.x * sgn.z, s.n.y, s.n.z);
        a = a + bw.z * s.a;
        orm = orm + bw.z * s.orm;
        nn = nn + bw.z * vec3<f32>(tn.xy + nrm.xy, abs(tn.z) * nrm.z);
        ws = ws + bw.z;
    }
    let iw = 1.0 / max(ws, 1e-4);
    var o: Surf;
    o.albedo = a * iw;
    o.rough = orm.g * iw;
    o.ao = orm.r * iw;
    o.h = orm.a * iw;
    o.n = normalize(nn + nrm * 1e-4);
    return o;
}

/// The craft2 set layered on the medium layer's own grain `s0` (the before look: its macro relief,
/// AO and normal at 1.6-2.6 m tiles stay): the set adds its fine texels as a ratio around 1 (70 %
/// per channel, 30 % luma; craft_terrain moves the mean to the painted tint), its normal
/// perturbation, its AO and its roughness.
@if(MEDIUM_CRAFT)
fn craft2_layer(s0: Surf, slot: i32, q: Proj, gx: Proj, gy: Proj, nrm: vec3<f32>, sgn: vec3<f32>) -> Surf {
    let c = craft2_triplanar(slot, q, gx, gy, nrm, sgn, 12.0);
    let li = i32(c2u.sets[slot].x + 0.5);
    let m2 = max(textureSampleLevel(c2_albedo, c2_samp, vec2<f32>(0.5), li, 11.0).rgb, vec3<f32>(0.004));
    let lw = vec3<f32>(0.2126, 0.7152, 0.0722);
    let r = clamp(mix(vec3<f32>(dot(c.albedo, lw) / max(dot(m2, lw), 0.004)), c.albedo / m2, 0.7), vec3<f32>(0.25), vec3<f32>(2.5));
    var o = s0;
    o.albedo = vec3<f32>(dot(s0.albedo, lw)) * r;
    o.n = select(normalize(s0.n + (c.n - nrm)), s0.n, c2dbg(2u));
    o.ao = s0.ao * c.ao;
    o.rough = c.rough;
    return o;
}

/// The dominant projection of a point: x (z, y), y (x, z) or z (-x, y), as `Proj`.
@if(MEDIUM_CRAFT)
fn craft2_axis(nrm: vec3<f32>) -> i32 {
    let ax = abs(nrm);
    if (ax.x > ax.y && ax.x > ax.z) {
        return 0;
    }
    if (ax.z > ax.y) {
        return 2;
    }
    return 1;
}

@if(MEDIUM_CRAFT)
fn craft2_pick(pr: Proj, axis: i32) -> vec2<f32> {
    if (axis == 0) {
        return pr.x;
    }
    if (axis == 2) {
        return pr.z;
    }
    return pr.y;
}

/// Micro detail under 1 m (full by 0.6 m) on the dominant projection: the registry's `<set>_detail`
/// tile (GPT round 2, 1K) when it has one, else the set itself at a fifth of its tile at half
/// strength 0.35, rotated (a stand-in). A luma ratio on the albedo (the set keeps its colour) and a whiteout normal.
@if(MEDIUM_CRAFT)
fn craft2_detail(albedo: vec3<f32>, n: vec3<f32>, ao: f32, slot: i32, q: Proj, gx: Proj, gy: Proj, nrm: vec3<f32>, sgn: vec3<f32>, dist: f32) -> CraftT {
    var o: CraftT;
    o.albedo = albedo;
    o.n = n;
    o.ao = ao;
    let f = 1.0 - smoothstep(0.6, 1.0, dist);
    if (f < 0.001) {
        return o;
    }
    let axis = craft2_axis(nrm);
    let uv = craft2_pick(q, axis);
    let dx = craft2_pick(gx, axis);
    let dy = craft2_pick(gy, axis);
    let d = c2u.det[slot];
    var a = vec3<f32>(0.5);
    var m = vec3<f32>(0.5);
    var tn = vec3<f32>(0.0, 0.0, 1.0);
    var k = 1.0;
    if (d.x >= 0.0) {
        let li = i32(d.x + 0.5);
        let t = d.y;
        a = textureSampleGrad(c2_det_albedo, c2_samp, uv / t, li, dx / t, dy / t).rgb;
        m = textureSampleLevel(c2_det_albedo, c2_samp, vec2<f32>(0.5), li, 10.0).rgb;
        tn = unpack_n(textureSampleGrad(c2_det_normal, c2_samp, uv / t, li, dx / t, dy / t));
    } else {
        let li = i32(c2u.sets[slot].x + 0.5);
        let t = c2u.sets[slot].y * 0.2;
        // rotated 37 degrees and shifted, so its rows never line up with the base tile
        let ru = rot37(uv) / t + vec2<f32>(0.31, 0.57);
        a = textureSampleGrad(c2_albedo, c2_samp, ru, li, rot37(dx) / t, rot37(dy) / t).rgb;
        m = textureSampleLevel(c2_albedo, c2_samp, vec2<f32>(0.5), li, 11.0).rgb;
        tn = unpack_n(textureSampleGrad(c2_normal, c2_samp, ru, li, rot37(dx) / t, rot37(dy) / t));
        k = 0.35;
    }
    let lw = vec3<f32>(0.2126, 0.7152, 0.0722);
    let g = clamp(dot(a, lw) / max(dot(m, lw), 0.004), 0.6, 1.5);
    let w = f * k;
    o.albedo = albedo * mix(1.0, g, w);
    var dn = vec3<f32>(-tn.x * sgn.z, tn.y, 0.0);
    if (axis == 0) {
        dn = vec3<f32>(0.0, tn.y, tn.x * sgn.x);
    } else if (axis == 1) {
        dn = vec3<f32>(tn.x * sgn.y, 0.0, tn.y);
    }
    o.n = normalize(n + dn * w);
    return o;
}

/// Decay from the registry's masks (0..1 coverage plus the decay albedo), driven by the painted
/// decay field (its 1/8 steps kept): faded first, dust from 0.1, water stains from 0.2, mould from
/// 0.35, soot from 0.55. A mask's coverage threshold falls as decay rises, so stronger decay spreads
/// the same stains. Per set when the registry has `<set>_<kind>` masks (GPT round 2), else shared.
@if(MEDIUM_CRAFT)
fn craft2_decay(albedo: vec3<f32>, slot: i32, q: Proj, gx: Proj, gy: Proj, nrm: vec3<f32>, dec: f32) -> vec3<f32> {
    let axis = craft2_axis(nrm);
    let uv = craft2_pick(q, axis);
    let dx = craft2_pick(gx, axis);
    let dy = craft2_pick(gy, axis);
    let amt = vec4<f32>(smoothstep(0.1, 0.6, dec), smoothstep(0.2, 0.75, dec), smoothstep(0.35, 0.9, dec), smoothstep(0.55, 1.0, dec));
    // gentle: the painted field steps per 0.5 m cell (felt tops are built per cell), so strong
    // masks would print the cell edges
    let kk = vec4<f32>(0.25, 0.35, 0.45, 0.55);
    let lw = vec3<f32>(0.2126, 0.7152, 0.0722);
    var a = mix(albedo, vec3<f32>(dot(albedo, lw)), 0.25 * dec);
    for (var k = 0; k < 4; k = k + 1) {
        let li = c2u.mask[slot][k];
        if (li < 0.0 || amt[k] < 0.001) {
            continue;
        }
        let t = c2u.mask_tile[slot][k];
        let suv = uv / t + vec2<f32>(0.37, 0.61) * f32(k);
        let l = i32(li + 0.5);
        let cov = textureSampleGrad(c2_mask_mh, c2_mask_samp, suv, l, dx / t, dy / t).r;
        let ma = textureSampleGrad(c2_mask, c2_mask_samp, suv, l, dx / t, dy / t).rgb;
        // the mask's own pattern at an intensity that rises with decay (no moving threshold, so the
        // painted field's 1/8 steps never show as column edges)
        let w = smoothstep(0.1, 0.7, cov) * amt[k] * kk[k];
        a = mix(a, ma, w);
    }
    return a;
}

@if(MEDIUM_CRAFT)
fn craft_terrain(albedo_in: vec3<f32>, n_in: vec3<f32>, ao_in: f32, layer: i32, p: vec3<f32>, code: f32, ub: vec2<f32>, dec: f32, slot: i32, gxz: vec4<f32>) -> CraftT {
    var o: CraftT;
    let c = u32(round(code - 1000.0));
    let t = vec3<f32>(f32((c >> 12u) & 63u), f32((c >> 6u) & 63u), f32(c & 63u)) / 63.0;
    let tint = t * t * 2.0;
    let lw = vec3<f32>(0.2126, 0.7152, 0.0722);
    if (slot > 0) {
        // I2: the medium layer's grain (its luma against its mean, as before) times the craft2 set's
        // texels (craft2_layer folded them in as a ratio around 1, chroma kept): the painted tint
        // stays the mean
        let mean = textureSampleLevel(albedo_tex, albedo_samp, vec2<f32>(0.5), layer, 12.0).rgb;
        o.albedo = tint * clamp(albedo_in / max(dot(mean, lw), 0.02), vec3<f32>(0.3), vec3<f32>(2.6));
    } else {
        let mean = textureSampleLevel(albedo_tex, albedo_samp, vec2<f32>(0.5), layer, 12.0).rgb;
        let g = clamp(dot(albedo_in, lw) / max(dot(mean, lw), 0.02), 0.55, 1.6);
        o.albedo = tint * g;
    }
    o.n = n_in;
    o.ao = ao_in;
    // decay (color.b): faded and dusty, water tide lines, mould patches, char (with craft2 masks
    // bound, craft2_decay does this from the registry's masks instead)
    if (dec > 0.002 && (slot == 0 || c2u.mask[slot].x < 0.0)) {
        o.albedo = mix(o.albedo, vec3<f32>(dot(o.albedo, lw)), 0.55 * dec);
        let tide = dec * smoothstep(0.8, 0.97, abs(sin(p.y * 6.2831853 / 0.37 + 2.5 * vnoise(p.xz * 0.5))));
        o.albedo = o.albedo * (1.0 - 0.4 * tide);
        let mo = smoothstep(0.35, 0.8, dec) * smoothstep(0.5, 0.78, vnoise(p.xz * 1.3 + vec2<f32>(3.1, 7.7)));
        o.albedo = mix(o.albedo, vec3<f32>(0.16, 0.19, 0.12), 0.65 * mo);
        let ch = smoothstep(0.55, 0.9, dec) * smoothstep(0.4, 0.7, vnoise(p.xz * 0.8 + vec2<f32>(11.0, 5.0)));
        o.albedo = mix(o.albedo, vec3<f32>(0.012, 0.010, 0.009), ch);
    }
    // near the camera the mesh has real cavities; past ~6 m the pattern stands in (mesher/craft R0)
    let relief = smoothstep(4.5, 7.0, distance(p, view.world_position.xyz));
    let v = ub.y;
    let fw = max(fwidth(v), 1e-4);
    if (ub.x > 1.5 && relief > 0.01) {
        let x = ub.x - 2.0;
        let ai = floor(x);
        let bt = max(x - ai, 0.01);
        let ang = ai / 64.0 * 3.14159265;
        let lam = 1.75 * bt;
        let tl = min(bt * 0.12, 0.0045) / bt;
        let tc = min(bt * 0.1, 0.004) / bt;
        let amp = max(0.5 - tl - tc * 0.5, 0.0) * 0.92;
        let ph = dot(p.xz, vec2<f32>(cos(ang), sin(ang))) / lam * 6.2831853;
        let vc = 0.5 + amp * sin(ph);
        let liner = clamp(1.0 - smoothstep(tl - fw, tl + fw, v) + smoothstep(1.0 - tl - fw, 1.0 - tl + fw, v), 0.0, 1.0);
        let core = 1.0 - smoothstep(tc * 0.5 - fw, tc * 0.5 + fw, abs(v - vc));
        let cav = (1.0 - liner) * (1.0 - core);
        // the pattern fades where it gets finer than a pixel (facet error)
        let vis = relief * (1.0 - smoothstep(0.12, 0.35, fw));
        o.albedo = o.albedo * mix(1.0, mix(1.0, 0.32, cav) * mix(1.0, 1.12, core), vis);
        o.ao = ao_in * mix(1.0, mix(1.0, 0.55, cav), vis);
        o.n = normalize(n_in + vec3<f32>(0.0, (core * 0.2 - cav * 0.15) * vis, 0.0));
    }
    return o;
}

struct Surf {
    albedo: vec3<f32>,
    rough: f32,
    n: vec3<f32>,
    ao: f32,
    h: f32,
}

/// Planar coordinates (metres) of a point in the three triplanar projections, signed so the
/// texture never mirrors: x-facing uses (z, y), y-facing (x, z), z-facing (-x, y).
struct Proj {
    x: vec2<f32>,
    y: vec2<f32>,
    z: vec2<f32>,
}

fn tile_size(layer: i32) -> f32 {
    @if(MEDIUM_CRAFT)
    if (params.z > 0.5) {
        let l = clamp(layer, 0, 27);
        let t = craft.tile[l / 4][l % 4];
        if (t > 0.0) {
            return t;
        }
    }
    return tile_size_sr(layer);
}

fn tile_size_sr(layer: i32) -> f32 {
    switch layer {
        case 0: { return 2.2; }
        case 1: { return 2.6; }
        case 2: { return 4.0; }
        case 3: { return 1.8; }
        case 4: { return 4.0; }
        case 5: { return 5.0; }
        case 6: { return 4.5; }
        case 7: { return 3.0; }
        case 9: { return 3.0; }
        case 18, 19, 21, 22, 23, 24: { return 1.0; }
        case 25: { return 0.5; }
        case 20: { return 2.5; }
        default: { return 2.0; }
    }
}

/// Relief depth (m) per texture layer: deep joints on rock, scree, rubble and brick; none on
/// noisy organic ground (grass, snow: parallax turns their grain into streaky fur) and only a
/// little on soil, wood and the sloped roofs.
fn relief(layer: i32) -> f32 {
    // craft: no parallax on felt, cotton and yarn; soft relief on paper and wood
    @if(MEDIUM_CRAFT)
    switch craft_class(layer) {
        case 1, 5, 7: { return 0.0; }
        case 2: { return 0.05; }
        case 3: { return 0.025; }
        case 4: { return 0.01; }
        case 6: { return 0.04; }
        default: {}
    }
    return relief_sr(layer);
}

fn relief_sr(layer: i32) -> f32 {
    switch layer {
        case 0, 5: { return 0.0; }
        case 1, 4: { return 0.006; }
        case 2: { return 0.12; }
        case 3: { return 0.06; }
        case 6: { return 0.08; }
        case 7: { return 0.008; }
        case 8: { return 0.05; }
        case 9: { return 0.035; }
        case 10: { return 0.02; }
        case 11, 12: { return 0.008; }
        case 13: { return 0.03; }
        case 14: { return 0.015; }
        case 15: { return 0.014; }
        case 16: { return 0.01; }
        case 17: { return 0.04; }
        case 18: { return 0.004; }
        case 19: { return 0.003; }
        case 20: { return 0.0; }
        case 21, 22: { return 0.003; }
        case 23, 24: { return 0.0; }
        case 25: { return 0.003; }
        default: { return 0.02; }
    }
}

fn hash21(p: vec2<f32>) -> f32 {
    var q = fract(p * vec2<f32>(0.1031, 0.1030));
    q = q + dot(q, q.yx + 33.33);
    return fract((q.x + q.y) * q.x);
}

fn vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn unpack_n(t: vec4<f32>) -> vec3<f32> {
    let xy = t.xy * 2.0 - 1.0;
    return vec3<f32>(xy, sqrt(max(0.0, 1.0 - dot(xy, xy))));
}

fn blend_w(nrm: vec3<f32>, sharp: f32) -> vec3<f32> {
    let bw = pow(abs(nrm), vec3<f32>(sharp));
    return bw / (bw.x + bw.y + bw.z);
}

/// Parallax occlusion along one projection: march the view ray down into `layer`'s height
/// field. `q` = planar coords (m), `vt` = view direction in that plane's frame (xy along q,
/// z out of the surface), `depth` = relief (m). Explicit gradients keep the loop legal and
/// stop mip seams. Returns the planar offset (m) of the point actually seen.
fn pom(layer: i32, q: vec2<f32>, vt: vec3<f32>, depth: f32, t: f32, gx: vec2<f32>, gy: vec2<f32>) -> vec2<f32> {
    let steps = i32(mix(24.0, 8.0, clamp(vt.z, 0.0, 1.0)));
    let shift = vt.xy / max(vt.z, 0.25) * depth;
    let n = f32(steps);
    var d = 0.0;
    var hd = 1.0 - textureSampleGrad(normal_tex, normal_samp, q / t, layer, gx / t, gy / t).a;
    var pd = 0.0;
    var phd = hd;
    for (var i = 0; i < steps; i++) {
        if (d >= hd) {
            break;
        }
        pd = d;
        phd = hd;
        d = d + 1.0 / n;
        hd = 1.0 - textureSampleGrad(normal_tex, normal_samp, (q - shift * d) / t, layer, gx / t, gy / t).a;
    }
    // refine between the last step above the surface and the first one below it
    let fp = phd - pd;
    let fc = hd - d;
    let w = clamp(fp / max(fp - fc, 1e-5), 0.0, 1.0);
    return -shift * (pd + (d - pd) * w);
}

/// Parallax offsets for every projection that carries real weight, from the dominant layer.
fn pom_all(dom: i32, q: Proj, gx: Proj, gy: Proj, nrm: vec3<f32>, sgn: vec3<f32>, v: vec3<f32>, fade: f32, sharp: f32) -> Proj {
    var o: Proj;
    o.x = vec2<f32>(0.0);
    o.y = vec2<f32>(0.0);
    o.z = vec2<f32>(0.0);
    let depth = relief(dom) * fade;
    if (depth <= 0.001) {
        return o;
    }
    let t = tile_size(dom);
    let bw = blend_w(nrm, sharp);
    if (bw.x > 0.15) {
        o.x = pom(dom, q.x, vec3<f32>(v.z * sgn.x, v.y, v.x * sgn.x), depth, t, gx.x, gy.x);
    }
    if (bw.y > 0.15) {
        o.y = pom(dom, q.y, vec3<f32>(v.x * sgn.y, v.z, v.y * sgn.y), depth, t, gx.y, gy.y);
    }
    if (bw.z > 0.15) {
        o.z = pom(dom, q.z, vec3<f32>(-v.x * sgn.z, v.y, v.z * sgn.z), depth, t, gx.z, gy.z);
    }
    return o;
}

fn triplanar(layer: i32, qq: Proj, gx: Proj, gy: Proj, nrm: vec3<f32>, sgn: vec3<f32>, sharp: f32) -> Surf {
    let t = tile_size(layer);
    let bw = blend_w(nrm, sharp);
    let ax = textureSampleGrad(albedo_tex, albedo_samp, qq.x / t, layer, gx.x / t, gy.x / t);
    let ay = textureSampleGrad(albedo_tex, albedo_samp, qq.y / t, layer, gx.y / t, gy.y / t);
    let az = textureSampleGrad(albedo_tex, albedo_samp, qq.z / t, layer, gx.z / t, gy.z / t);
    let nx = textureSampleGrad(normal_tex, normal_samp, qq.x / t, layer, gx.x / t, gy.x / t);
    let ny = textureSampleGrad(normal_tex, normal_samp, qq.y / t, layer, gx.y / t, gy.y / t);
    let nz = textureSampleGrad(normal_tex, normal_samp, qq.z / t, layer, gx.z / t, gy.z / t);
    var tx = unpack_n(nx);
    tx.x = tx.x * sgn.x;
    var ty = unpack_n(ny);
    ty.x = ty.x * sgn.y;
    var tz = unpack_n(nz);
    tz.x = -tz.x * sgn.z;
    let wx = vec3<f32>(tx.xy + nrm.zy, abs(tx.z) * nrm.x);
    let wy = vec3<f32>(ty.xy + nrm.xz, abs(ty.z) * nrm.y);
    let wz = vec3<f32>(tz.xy + nrm.xy, abs(tz.z) * nrm.z);
    var s: Surf;
    s.n = normalize(wx.zyx * bw.x + wy.xzy * bw.y + wz.xyz * bw.z);
    let a = ax * bw.x + ay * bw.y + az * bw.z;
    let m = nx * bw.x + ny * bw.y + nz * bw.z;
    s.albedo = a.rgb;
    s.rough = a.a;
    s.ao = m.b;
    s.h = m.a;
    return s;
}

/// Anti-tiling (terrain): rotate planar coords by atan(0.6 / 0.8), about 36.9 degrees.
fn rot37(v: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(0.8 * v.x - 0.6 * v.y, 0.6 * v.x + 0.8 * v.y);
}

/// Anti-tiling (terrain): the layer's albedo at 3.7x its tile size, rotated and shifted, so its
/// period never lines up with the base tile. Projections with almost no weight are skipped.
fn far_albedo(layer: i32, q: Proj, gx: Proj, gy: Proj, nrm: vec3<f32>, sharp: f32, shift: vec2<f32>) -> vec3<f32> {
    let t = tile_size(layer) * 3.7;
    let bw = blend_w(nrm, sharp);
    var a = vec3<f32>(0.0);
    var ws = 0.0;
    if (bw.x > 0.02) {
        a = a + bw.x * textureSampleGrad(albedo_tex, albedo_samp, rot37(q.x) / t + shift, layer, rot37(gx.x) / t, rot37(gy.x) / t).rgb;
        ws = ws + bw.x;
    }
    if (bw.y > 0.02) {
        a = a + bw.y * textureSampleGrad(albedo_tex, albedo_samp, rot37(q.y) / t + shift.yx, layer, rot37(gx.y) / t, rot37(gy.y) / t).rgb;
        ws = ws + bw.y;
    }
    if (bw.z > 0.02) {
        a = a + bw.z * textureSampleGrad(albedo_tex, albedo_samp, rot37(q.z) / t - shift, layer, rot37(gx.z) / t, rot37(gy.z) / t).rgb;
        ws = ws + bw.z;
    }
    return a / max(ws, 1e-4);
}

/// Roof plane frame: `r` runs along the ridge (horizontal), `d` runs up/down the slope inside
/// the roof plane. Flat roofs fall back to world x / z.
fn roof_r(nrm: vec3<f32>) -> vec3<f32> {
    let h = vec2<f32>(nrm.x, nrm.z);
    if (length(h) < 0.05) {
        return vec3<f32>(1.0, 0.0, 0.0);
    }
    let dh = normalize(h);
    return vec3<f32>(-dh.y, 0.0, dh.x);
}

fn roof_d(nrm: vec3<f32>) -> vec3<f32> {
    return normalize(cross(nrm, roof_r(nrm)));
}

/// Roof tiles / slate mapped along the roof plane (rows parallel to the ridge, one projection,
/// no triplanar double rows on 45 degree slopes), with parallax along the slope.
fn roof_surf(layer: i32, uv: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>, nrm: vec3<f32>, v: vec3<f32>, fade: f32) -> Surf {
    let t = tile_size(layer);
    let r = roof_r(nrm);
    let d = roof_d(nrm);
    var o = vec2<f32>(0.0);
    let depth = relief(layer) * fade;
    if (depth > 0.001) {
        o = pom(layer, uv, vec3<f32>(dot(v, r), dot(v, d), dot(v, nrm)), depth, t, gx, gy);
    }
    let a = textureSampleGrad(albedo_tex, albedo_samp, (uv + o) / t, layer, gx / t, gy / t);
    let m = textureSampleGrad(normal_tex, normal_samp, (uv + o) / t, layer, gx / t, gy / t);
    let tn = unpack_n(m);
    var s: Surf;
    s.n = normalize(tn.x * r + tn.y * d + abs(tn.z) * nrm);
    s.albedo = a.rgb;
    s.rough = a.a;
    s.ao = m.b;
    s.h = m.a;
    return s;
}

fn add(a: Proj, b: Proj) -> Proj {
    var r: Proj;
    r.x = a.x + b.x;
    r.y = a.y + b.y;
    r.z = a.z + b.z;
    return r;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    // screen-door crossfade in visibility range margins (architecture LOD, arch/lod.rs), as
    // StandardMaterial does it
@if(VISIBILITY_RANGE_DITHER)
    visibility_range_dither(in.position, in.visibility_range_dither);
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let p = in.world_position.xyz;
    let nrm = normalize(in.world_normal);
    var albedo = vec3<f32>(0.5);
    var rough = 0.9;
    var n = nrm;
    var ao = 1.0;
    var metal = 0.0;
    var glow = 0.0;
    var glow_col = vec3<f32>(1.0, 0.5, 0.17);
    // the dominant layer and its height (the medium's shading class follows it)
    var dom = 0;
    var hdom = 0.5;

    // planar coords and their screen gradients, taken in uniform control flow
    let sgn = select(vec3<f32>(-1.0), vec3<f32>(1.0), nrm >= vec3<f32>(0.0));
    var q: Proj;
    q.x = vec2<f32>(p.z * sgn.x, p.y);
    q.y = vec2<f32>(p.x * sgn.y, p.z);
    q.z = vec2<f32>(-p.x * sgn.z, p.y);
    var gx: Proj;
    gx.x = dpdx(q.x);
    gx.y = dpdx(q.y);
    gx.z = dpdx(q.z);
    var gy: Proj;
    gy.x = dpdy(q.x);
    gy.y = dpdy(q.y);
    gy.z = dpdy(q.z);
    // roof-plane coords (used by the tile and slate layers) and their gradients
    // (gradients from dp/dx with the frame held fixed: the frame turns with the normal over
    // ridges and eaves, and differentiating that would blow the mip level up)
    let rr = roof_r(nrm);
    let rd = roof_d(nrm);
    let ruv = vec2<f32>(dot(p, rr), dot(p, rd));
    let dpx = dpdx(p);
    let dpy = dpdy(p);
    let rgx = vec2<f32>(dot(dpx, rr), dot(dpx, rd));
    let rgy = vec2<f32>(dot(dpy, rr), dot(dpy, rd));
    // INTEG I2: the craft terrain vertex's craft2 set slot (0: none) and the sun's shadow (only set
    // under MEDIUM_CRAFT)
    var c2slot = 0;
    var c2sh = 1.0;
    var c2ao = 1.0;
    var c2s0 = vec3<f32>(0.0);
    let to_cam = view.world_position - p;
    let v = normalize(to_cam);
    // relief fades with distance and at grazing angles (edge-on parallax smears texels)
    let fade = (1.0 - smoothstep(14.0, 26.0, length(to_cam))) * params.y * smoothstep(0.08, 0.35, abs(dot(v, nrm)));

    if (params.x < 0.5) {
        // weights sum to 1: weight 7 is rebuilt, uv_b.y carries the sky darkening (mesher/sky.rs)
        let w6 = in.color.x + in.color.y + in.color.z + in.color.w + in.uv.x + in.uv.y + in.uv_b.x;
        var w = array<f32, 8>(in.color.x, in.color.y, in.color.z, in.color.w, in.uv.x, in.uv.y, in.uv_b.x, max(0.0, 1.0 - w6));
        var best = array<i32, 3>(0, 0, 0);
        var bw = array<f32, 3>(-1.0, -1.0, -1.0);
        for (var i = 0; i < 8; i++) {
            let v = w[i];
            if (v > bw[0]) {
                bw[2] = bw[1];
                best[2] = best[1];
                bw[1] = bw[0];
                best[1] = best[0];
                bw[0] = v;
                best[0] = i;
            } else if (v > bw[1]) {
                bw[2] = bw[1];
                best[2] = best[1];
                bw[1] = v;
                best[1] = i;
            } else if (v > bw[2]) {
                bw[2] = v;
                best[2] = i;
            }
        }
        // one relief march for the dominant material; the blend partners reuse its offset
        let qq = add(q, pom_all(best[0], q, gx, gy, nrm, sgn, v, fade, 6.0));
        let s0 = triplanar(best[0], qq, gx, gy, nrm, sgn, 6.0);
        // blend partners with no weight are skipped (step(0.002) below zeroes them anyway)
        var s1 = s0;
        var s2 = s0;
        if (bw[1] >= 0.002) {
            s1 = triplanar(best[1], qq, gx, gy, nrm, sgn, 6.0);
        }
        if (bw[2] >= 0.002) {
            s2 = triplanar(best[2], qq, gx, gy, nrm, sgn, 6.0);
        }
        // height blend: crisp, natural transitions instead of smeared fades
        let k = 0.75;
        let depth = 0.16;
        let e0 = step(0.002, bw[0]);
        let e1 = step(0.002, bw[1]);
        let e2 = step(0.002, bw[2]);
        let a0 = bw[0] + s0.h * k;
        let a1 = bw[1] + s1.h * k;
        let a2 = bw[2] + s2.h * k;
        let mx = max(a0 * e0, max(a1 * e1, a2 * e2)) - depth;
        var b0 = max(a0 - mx, 0.0) * e0;
        var b1 = max(a1 - mx, 0.0) * e1;
        var b2 = max(a2 - mx, 0.0) * e2;
        let sum = b0 + b1 + b2 + 1e-5;
        b0 = b0 / sum;
        b1 = b1 / sum;
        b2 = b2 / sum;
        albedo = s0.albedo * b0 + s1.albedo * b1 + s2.albedo * b2;
        rough = s0.rough * b0 + s1.rough * b1 + s2.rough * b2;
        ao = (s0.ao * b0 + s1.ao * b1 + s2.ao * b2) * (1.0 - in.uv_b.y);
        n = normalize(s0.n * b0 + s1.n * b1 + s2.n * b2);
        dom = best[0];
        hdom = s0.h;
        // anti-tiling at distance: the dominant layer blends toward its own 3.7x rotated copy;
        // the share varies by region and the copy drifts slowly, so neither period repeats cleanly
        // (nothing changes inside 9 m: close-up detail and parallax stay as they were)
        let dist = length(to_cam);
        let region = vnoise(p.xz / 37.0 + vec2<f32>(5.3, 9.1));
        let wf = smoothstep(9.0, 40.0, dist) * mix(0.3, 0.85, region);
        if (wf > 0.001) {
            let drift = vec2<f32>(vnoise(p.xz / 61.0), vnoise(p.xz / 61.0 + vec2<f32>(31.0, 11.0))) * 0.3;
            let fa = far_albedo(best[0], qq, gx, gy, nrm, 6.0, drift);
            albedo = albedo + (fa - s0.albedo) * (b0 * wf);
        }
        // large-scale tonal variation breaks texture repetition
        let m1 = vnoise(p.xz / 23.0);
        let m2 = vnoise(p.xz / 6.5 + vec2<f32>(17.0, 3.0));
        albedo = albedo * (0.84 + 0.24 * m1) * (0.94 + 0.12 * m2);
    } else {
        let layer = i32(in.uv.x + 0.5);
        var s: Surf;
        if (layer == 15 || layer == 16) {
            s = roof_surf(layer, ruv, rgx, rgy, nrm, v, fade);
        } else {
            let qq = add(q, pom_all(layer, q, gx, gy, nrm, sgn, v, fade, 12.0));
            s = triplanar(layer, qq, gx, gy, nrm, sgn, 12.0);
        }
        // I2: a craft terrain vertex's craft2 set layered on the medium layer's grain (craft2_layer)
        @if(MEDIUM_CRAFT) {
            c2slot = craft2_slot(in.uv.y);
            c2s0 = s.albedo;
            if (c2slot > 0) {
                s = craft2_layer(s, c2slot, q, gx, gy, nrm, sgn);
            }
        }
        albedo = s.albedo * (0.88 + 0.24 * in.color.g);
        dom = layer;
        hdom = s.h;
        rough = s.rough;
        n = s.n;
        ao = s.ao * in.color.r;
        // wrought iron and bronze (architecture details); emissive flames and embers
        if (layer == 18) {
            metal = 0.55;
        } else if (layer == 19) {
            metal = 0.8;
        }
        glow = in.color.b;
        @if(MEDIUM_CRAFT)
        if (in.uv.y > 999.5) {
            let ct = craft_terrain(albedo, n, ao, layer, p, in.uv.y, in.uv_b, in.color.b, c2slot, vec4<f32>(gx.y, gy.y));
            // the geometric occlusion only (vertex AO times the far strata cavities) drives the
            // micro-shadowing; the textures' fine AO stays on the ambient
            c2ao = in.color.r * ct.ao / max(ao, 1e-4);
            albedo = ct.albedo;
            n = ct.n;
            ao = ct.ao;
            glow = 0.0;
            if (c2slot > 0 && !c2dbg(8u)) {
                let cd = craft2_detail(albedo, n, ao, c2slot, q, gx, gy, nrm, sgn, length(to_cam));
                albedo = cd.albedo;
                n = cd.n;
                if (in.color.b > 0.002 && c2u.mask[c2slot].x >= 0.0 && !c2dbg(16u)) {
                    albedo = craft2_decay(albedo, c2slot, q, gx, gy, nrm, in.color.b);
                }
            }
        }
        // moss on weathered architecture pieces (vertex alpha = 1 - moss)
        let moss = 1.0 - in.color.a;
        if (moss > 0.001) {
            let l = dot(albedo, vec3<f32>(0.3, 0.5, 0.2));
            albedo = mix(albedo, vec3<f32>(0.11, 0.14, 0.05) * (0.7 + 2.0 * l), moss);
            rough = mix(rough, 0.95, moss);
        }
        // stained glass glows in its own colours (light from behind)
        if (layer == 23) {
            glow_col = albedo * 2.4;
        }
        // cave light: glowing marble is crystal (cold blue-white), glowing moss is fungus (green)
        if (layer == 20) {
            glow_col = vec3<f32>(0.42, 0.62, 1.0);
        } else if (layer == 17) {
            glow_col = vec3<f32>(0.4, 1.0, 0.55);
        }
    }

    // ---- the medium's material classes (craft) ----
    // (compiled in only with the medium on: shader def MEDIUM_CRAFT, vmat.rs VoxelKey)
    var extra = vec3<f32>(0.0);
    @if(MEDIUM_CRAFT) {
    let cls = craft_class(dom);
    // (derivatives in uniform control flow)
    let nfw = length(fwidth(nrm));
    if (cls == 1 || cls == 5 || cls == 6 || cls == 7 || in.uv.y > 999.5) {
        c2sh = craft_fibre_sun_shadow(p, nrm, in.position.xy);
        if (c2dbg(1u)) {
            c2sh = 1.0;
        }
    }
    if (cls > 0) {
        let ndv = clamp(dot(n, v), 0.0, 1.0);
        let rim = pow(1.0 - ndv, 3.0);
        let lk = normalize(craft.sun.xyz);
        let sun_l = craft.sun_col.rgb * craft.sun_col.w * view.exposure;
        if (cls == 1 || cls == 5 || cls == 6) {
            // felt, cotton, pom-pom: fully matte, micro-fibre normals, fuzz rim (sheen) and wrap
            rough = 1.0;
            let fq = p * 41.0;
            let fib = vec3<f32>(vnoise(fq.xz + fq.yy * 0.7) - 0.5, vnoise(fq.zy + vec2<f32>(7.1, 3.3)) - 0.5, vnoise(fq.xy + vec2<f32>(1.7, 9.2)) - 0.5);
            n = normalize(n + fib * select(0.35, 0.2, cls == 5));
            // fibre light (craft_fibre_*): Charlie sheen and the wrap only where the sun reaches (cast
            // shadows stay dark), an ambient sheen, the diffuse giving up the sheen's share
            let sh = c2sh;
            let fl = craft_fibre_light(albedo, n, v, lk, sun_l, sh, craft_fibre_class(cls) * vec2<f32>(1.0, craft.sheen.w), craft.sun.w, lights.ambient_color.rgb * view.exposure);
            albedo = fl.albedo;
            extra = fl.extra;
            // transmission (craft_fibre_transmission): the sun through the thin sheet past the
            // terminator, shadowed on the sheet's sun side (one felt thickness, 3 cm, toward the sun)
            let nlt = dot(n, lk);
            let tr = craft_fibre_transmission(cls);
            if (tr > 0.0 && nlt < 0.0) {
                extra = extra + albedo * (tr * 0.5 * min(-nlt * 2.0, 1.0)) * sun_l * craft_fibre_sun_shadow(p + lk * 0.03, nrm, in.position.xy);
            }
            if (cls == 6) {
                // pom-pom clumps: the hollows between balls sink into shadow
                ao = ao * mix(0.45, 1.0, smoothstep(0.15, 0.7, hdom));
            }
        } else if (cls == 2) {
            // cardboard: matte paper (a craft2 set keeps its ORM roughness); creases and cut edges
            // catch a lighter, fresher layer
            rough = select(0.93, clamp(rough, 0.7, 1.0), c2slot > 0);
            let edge = clamp(nfw * 1.5, 0.0, 1.0);
            albedo = mix(albedo, min(albedo * 1.3 + vec3<f32>(0.03, 0.025, 0.01), vec3<f32>(0.9)), edge * 0.7);
        } else if (cls == 3) {
            // paper and papier-mache: matte (a craft2 set keeps its ORM roughness), softened relief
            rough = select(0.88, clamp(rough, 0.6, 1.0), c2slot > 0);
            n = normalize(mix(n, nrm, 0.35));
        } else if (cls == 4) {
            // painted wood: semi-matte
            rough = 0.45 + 0.2 * rough;
        } else if (cls == 7) {
            // yarn: procedural twisted strands, wrapped round the dominant plane
            let ax = abs(nrm);
            var uv = q.y;
            var tg = vec3<f32>(0.0, 0.0, 1.0);
            if (ax.y < 0.6) {
                uv = select(q.z, q.x, ax.x > ax.z);
                tg = vec3<f32>(0.0, 1.0, 0.0);
            }
            let sy = uv.y * 11.0;
            let fy = fract(sy);
            let ply = fract(uv.x * 22.0 + fy * 1.6 + floor(sy) * 0.37);
            let prof = sin(3.14159 * fy);
            let groove = smoothstep(0.0, 0.22, min(ply, 1.0 - ply));
            albedo = albedo * (0.55 + 0.45 * prof) * (0.78 + 0.22 * groove) * 1.25;
            n = normalize(n + tg * cos(3.14159 * fy) * 0.8 + cross(nrm, tg) * (ply - 0.5) * 0.3);
            rough = 1.0;
            let fl = craft_fibre_light(albedo, n, v, lk, sun_l, c2sh, craft_fibre_class(7) * vec2<f32>(1.0, craft.sheen.w), 0.0, lights.ambient_color.rgb * view.exposure);
            albedo = fl.albedo;
            extra = fl.extra;
        }
    }
    }

    pbr_input.material.base_color = vec4<f32>(albedo, 1.0);
    pbr_input.material.perceptual_roughness = rough;
    pbr_input.material.metallic = metal;
    pbr_input.N = n;
    pbr_input.diffuse_occlusion = pbr_input.diffuse_occlusion * ao;
    pbr_input.specular_occlusion = pbr_input.specular_occlusion * ao;

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = vec4<f32>(out.color.rgb + glow_col * glow * 0.7 + extra * ao, out.color.a);
    // the craft terrain's cavities (flute tunnels, delaminated gaps: geometric AO 0.2-0.3) lose the
    // direct light too; open faces (geometric AO 0.6 and up) are untouched
    @if(MEDIUM_CRAFT)
    if (in.uv.y > 999.5 && params.z > 0.5) {
        if (!c2dbg(4u)) {
            let msub = craft2_micro_shadow(albedo * (1.0 - metal), n, smoothstep(0.15, 0.6, c2ao), c2sh);
            out.color = vec4<f32>(out.color.rgb - min(msub, out.color.rgb * 0.9), out.color.a);
        }
        if ((u32(c2u.misc.z + 0.5) & 0xFFFFEFE0u) != 0u) {
            var dv = vec3<f32>(c2sh);
            if (c2dbg(64u)) {
                dv = vec3<f32>(smoothstep(0.15, 0.6, c2ao));
            }
            if (c2dbg(128u)) {
                let vz = dot(vec4<f32>(view.view_from_world[0].z, view.view_from_world[1].z, view.view_from_world[2].z, view.view_from_world[3].z), vec4<f32>(p, 1.0));
                let ci = c2_cascade(vz);
                var cc = vec3<f32>(0.5);
                if (ci == 0u) { cc = vec3<f32>(1.0, 0.15, 0.1); } else if (ci == 1u) { cc = vec3<f32>(0.1, 1.0, 0.15); } else if (ci == 2u) { cc = vec3<f32>(0.15, 0.3, 1.0); } else if (ci == 3u) { cc = vec3<f32>(1.0, 0.9, 0.1); }
                dv = cc * (0.25 + 0.75 * c2sh);
            }
            if (c2dbg(256u)) {
                var sc = array<vec3<f32>, 8>(vec3<f32>(0.0), vec3<f32>(0.2, 0.8, 0.2), vec3<f32>(0.9, 0.9, 0.6), vec3<f32>(0.9, 0.2, 0.1), vec3<f32>(0.7, 0.45, 0.2), vec3<f32>(0.4, 0.4, 0.4), vec3<f32>(0.6, 0.5, 0.3), vec3<f32>(0.2, 0.4, 1.0));
                dv = sc[c2slot & 7];
            }
            if (c2dbg(512u)) {
                dv = pbr_input.material.base_color.rgb;
            }
            if (c2dbg(1024u)) {
                dv = n * 0.5 + 0.5;
            }
            if (c2dbg(2048u)) {
                dv = in.color.rgb;
            }
            let tc = u32(round(in.uv.y - 1000.0));
            let tt = vec3<f32>(f32((tc >> 12u) & 63u), f32((tc >> 6u) & 63u), f32(tc & 63u)) / 63.0;
            if (c2dbg(8192u)) {
                dv = tt * tt;
            }
            if (c2dbg(16384u)) {
                let lf = floor(in.uv.x + 0.5);
                dv = vec3<f32>(fract(lf * 0.37), fract(lf * 0.61), fract(lf * 0.13));
            }
            if (c2dbg(32768u)) {
                dv = vec3<f32>(in.color.b * 4.0);
            }
            if (c2dbg(65536u)) {
                dv = c2s0;
            }
            if (c2dbg(131072u) && c2slot > 0) {
                dv = craft2_triplanar(c2slot, q, gx, gy, nrm, sgn, 12.0).albedo;
            }
            out.color = vec4<f32>(dv, 1.0);
            return out;
        }
    }
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
