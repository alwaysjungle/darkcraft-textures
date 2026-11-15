// Craft piece shading (craft C1; src/arch/craft/mat.rs). StandardMaterial lighting with the
// level's baked maps (normal and AO on uv_b at LOD >= 1, applied by the base material's own normal
// mapping), a per-class tiling detail (albedo modulation and normal on uv, metres along the
// material), fibre sheen and the decay layer (fading, dust on up faces, mould blotches).
// Vertex colour: linear tint (near 1: the set's albedo drives the colour), alpha = class + 16 x
// (registry set + 1) + ao * 0.999 (LOD0's ray-traced AO); each part names its own set.
// flags: x baked, y decay, z impostor (albedo + coverage from the base colour texture), w detail.

import bevy_pbr::render::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing, visibility_range_dither},
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::{view, lights},
};

struct CraftUni {
    layer: array<vec4<f32>, 4>,
    tile: array<vec4<f32>, 4>,
    rough: array<vec4<f32>, 4>,
    sheen: array<vec4<f32>, 4>,
    flags: vec4<f32>,
    mask: vec4<f32>,
    micro: array<vec4<f32>, 4>,
    mtile: array<vec4<f32>, 4>,
    dbg: vec4<f32>,
    // per registry set: (array layer or -1, tile m, micro layer or -1, micro tile m) and
    // (mean linear albedo, metal)
    sets: array<vec4<f32>, 64>,
    smean: array<vec4<f32>, 64>,
    // per registry set: (alpha cutout, ORM.B = normal variance, sheen, transmission)
    sprop: array<vec4<f32>, 64>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var detail_tex: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var detail_samp: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var detail_ntex: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var detail_nsamp: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var aux_tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(105) var aux_samp: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(106) var<uniform> cu: CraftUni;
@group(constants::MATERIAL_BIND_GROUP) @binding(107) var mask_tex: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(108) var mask_samp: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(109) var orm_tex: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(110) var orm_samp: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(111) var micro_tex: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(112) var micro_ntex: texture_2d_array<f32>;

// debug ramps: mip level (red 0 .. magenta 6+) and detail layer (black: none)
fn mip_col(m: f32) -> vec3<f32> {
    var c = array<vec3<f32>, 7>(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(1.0, 0.5, 0.0), vec3<f32>(1.0, 1.0, 0.0), vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(0.0, 1.0, 1.0), vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(1.0, 0.0, 1.0));
    return c[clamp(i32(m), 0, 6)];
}
fn layer_col(li: i32, has: bool) -> vec3<f32> {
    let f = f32(li) + 1.0;
    return select(vec3<f32>(0.03), vec3<f32>(fract(f * 0.37 + 0.1), fract(f * 0.61 + 0.5), fract(f * 0.83 + 0.3)), has);
}

fn h3(p: vec3<f32>) -> f32 {
    var q = fract(p * 0.1031);
    q = q + dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn vn3(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = mix(mix(h3(i), h3(i + vec3<f32>(1.0, 0.0, 0.0)), u.x), mix(h3(i + vec3<f32>(0.0, 1.0, 0.0)), h3(i + vec3<f32>(1.0, 1.0, 0.0)), u.x), u.y);
    let b = mix(mix(h3(i + vec3<f32>(0.0, 0.0, 1.0)), h3(i + vec3<f32>(1.0, 0.0, 1.0)), u.x), mix(h3(i + vec3<f32>(0.0, 1.0, 1.0)), h3(i + vec3<f32>(1.0, 1.0, 1.0)), u.x), u.y);
    return mix(a, b, u.z);
}

fn fbm3(p: vec3<f32>) -> f32 {
    return 0.5333 * vn3(p) + 0.2667 * vn3(p * 2.03 + 1.7) + 0.1333 * vn3(p * 4.01 + 3.1) + 0.0667 * vn3(p * 8.05 + 5.3);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
@if(VISIBILITY_RANGE_DITHER)
    visibility_range_dither(in.position, in.visibility_range_dither);
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    pbr_input.material.base_color = alpha_discard(pbr_input.material.flags, pbr_input.material.alpha_cutoff, pbr_input.material.base_color);
    let wp = in.world_position.xyz;
    // derivatives and samples first (uniform control flow)
    let dp1 = dpdx(wp);
    let dp2 = dpdy(wp);
    let duv1 = dpdx(in.uv);
    let duv2 = dpdy(in.uv);
    let imp = cu.flags.z > 0.5;
    var code = i32(floor(in.color.a + 0.0001));
    var vao = clamp(fract(in.color.a) / 0.999, 0.0, 1.0);
    if (imp) {
        code = 15;
        vao = 1.0;
    }
    let ci = clamp(code % 16, 0, 15);
    // the part's own set (its layer, tile, micro tile and mean), else the class table (PNG path)
    let sid = code / 16 - 1;
    let sv = sid >= 0 && sid < 64;
    let se = cu.sets[clamp(sid, 0, 63)];
    let sm = cu.smean[clamp(sid, 0, 63)];
    let sp = cu.sprop[clamp(sid, 0, 63)];
    let own = sv && se.x > -0.5;
    let lf = select(cu.layer[ci / 4][ci % 4], se.x, own);
    let has = lf > -0.5;
    let li = i32(max(lf, 0.0) + 0.5);
    let tile = max(select(cu.tile[ci / 4][ci % 4], se.y, own), 0.01);
    let duv = in.uv / tile;
    let ds = textureSample(detail_tex, detail_samp, duv, li);
    let ns = textureSample(detail_ntex, detail_nsamp, duv, li);
    let aux = textureSample(aux_tex, aux_samp, in.uv_b);
    let orm_s = textureSample(orm_tex, orm_samp, duv, li);
    // the micro tile (<set>_detail, fibre level) on its own physical tile, read under 1 m
    let mf = select(cu.micro[ci / 4][ci % 4], se.z, own);
    let hasm = mf > -0.5;
    let mli = i32(max(mf, 0.0) + 0.5);
    let mtile = max(select(cu.mtile[ci / 4][ci % 4], se.w, own), 0.005);
    let msa = textureSample(micro_tex, detail_samp, in.uv / mtile, mli);
    let msn = textureSample(micro_ntex, detail_nsamp, in.uv / mtile, mli);
    let mmean = textureSampleLevel(micro_tex, detail_samp, vec2<f32>(0.5, 0.5), mli, 15.0).rgb;
    // item 1: KTX2 sets carry raw albedo, the part's colour is the set's own albedo times its tint
    // (near 1; a dye is a value and hue shift); the PNG path is pre-normalised to a 0.5 mean, so it
    // takes the set's mean; a part whose set did not load is flat at its set's mean
    let lum3 = vec3<f32>(0.2126, 0.7152, 0.0722);
    let tint = in.color.rgb;
    let sm3 = select(vec3<f32>(1.0), sm.rgb, sv);
    let modu = select(tint * sm3 * ds.rgb * 2.0, tint * ds.rgb, cu.mask.y > 0.5);
    let orm = select(vec4<f32>(1.0, 0.5, 0.0, 0.5), orm_s, has);
    var n = pbr_input.N;
    var albedo = select(tint * sm3, modu, has);
    var nt = vec2<f32>(0.0);
    var px = 0.0;
    var k = 0.0;
    var mk = 0.0;
    if (imp) {
        albedo = pbr_input.material.base_color.rgb;
    } else {
        // the detail normal on the cotangent frame of (position, uv); it fades out where a
        // texel shrinks under a pixel
        let dp2perp = cross(dp2, n);
        let dp1perp = cross(n, dp1);
        let t = dp2perp * duv1.x + dp1perp * duv2.x;
        let b = dp2perp * duv1.y + dp1perp * duv2.y;
        let inv = inverseSqrt(max(max(dot(t, t), dot(b, b)), 1e-24));
        nt = ns.xy * 2.0 - 1.0;
        px = max(length(duv1), length(duv2)) / tile * max(cu.mask.z, 64.0);
        // the BC5 mips filter minification: the detail fades only past 16 texels a pixel
        k = select(0.0, cu.flags.w, has) * clamp((48.0 - px) / 32.0, 0.0, 1.0);
        n = normalize(n + (t * inv * nt.x + b * inv * nt.y) * k);
        // the micro tile under 1 m: its brightness pattern and normal, fading with distance and
        // with its own footprint
        let pxm = max(length(duv1), length(duv2)) / mtile * max(cu.dbg.y, 64.0);
        mk = select(0.0, 1.0, hasm) * (1.0 - smoothstep(0.6, 1.0, length(view.world_position.xyz - wp))) * clamp((48.0 - pxm) / 32.0, 0.0, 1.0);
        albedo = albedo * mix(1.0, dot(msa.rgb, lum3) / max(dot(mmean, lum3), 0.02), mk);
        let mnt = msn.xy * 2.0 - 1.0;
        n = normalize(n + (t * inv * mnt.x + b * inv * mnt.y) * mk);
        // baked cavities (height below the low surface) darken a touch
        if (cu.flags.x > 0.5) {
            albedo = albedo * mix(0.82, 1.0, clamp(aux.g * 1.6, 0.0, 1.0));
        }
    }
    let d = cu.flags.y;
    if (d > 0.001 && !imp) {
        let lum = dot(albedo, vec3<f32>(0.2126, 0.7152, 0.0722));
        albedo = mix(albedo, vec3<f32>(lum) * vec3<f32>(1.0, 0.97, 0.92), 0.5 * d);
        let up = clamp(n.y, 0.0, 1.0);
        let dust = d * up * up * smoothstep(0.35, 0.75, fbm3(wp * 2.3));
        albedo = mix(albedo, vec3<f32>(0.40, 0.38, 0.35), 0.55 * dust);
        let mould = d * smoothstep(0.6, 0.82, fbm3(wp * 1.1 + vec3<f32>(7.0, 1.0, 3.0))) * (0.6 + 0.4 * fbm3(wp * 9.0));
        albedo = mix(albedo, vec3<f32>(0.035, 0.04, 0.03), 0.75 * mould);
    }
    // ORM (item 4): the set's per-texel roughness (ORM.G; the PNG path keeps the class value); on the
    // non-metal sets ORM.B = sqrt(s2) / 0.5 is the normal variance, so Toksvig widens alpha = rough^2
    // by alpha^2 += 2 s2 (I3's encoding; G is not widened there); metal sets carry metal in ORM.B
    let rt = select(cu.rough[ci / 4][ci % 4] * (0.8 + 0.4 * orm.g), orm.g, own);
    let s2 = select(0.0, 0.25 * orm.b * orm.b, own && sp.y > 0.5);
    let rough = clamp(sqrt(sqrt(rt * rt * rt * rt + 2.0 * s2)), 0.045, 1.0);
    let metal = select(select(0.0, 0.85, ci == 11 && !own), clamp(orm.b, 0.0, 1.0), own && sm.w > 0.5);
    let tao = clamp(orm.r, 0.0, 1.0);
    let occ = max(vao * tao, 0.25);
    // light-aware cavity micro-shadowing on the key light (Chan): the direct diffuse darkens in the
    // texture's cavities as the light grazes; the ambient keeps the plain occlusion (occ / ms)
    var ms = 1.0;
    if (lights.n_directional_lights > 0u) {
        ms = clamp(abs(dot(n, lights.directional_lights[0].direction_to_light)) + 2.0 * tao * tao - 1.0, 0.25, 1.0);
    }
    let sheen = cu.sheen[ci / 4][ci % 4];
    let v = normalize(view.world_position.xyz - wp);
    let rim = pow(1.0 - clamp(dot(n, v), 0.0, 1.0), 3.0);
    pbr_input.material.base_color = vec4<f32>(albedo * ms, 1.0);
    pbr_input.material.perceptual_roughness = rough;
    pbr_input.material.metallic = metal;
    pbr_input.N = n;
    pbr_input.diffuse_occlusion = pbr_input.diffuse_occlusion * (occ / ms);
    pbr_input.specular_occlusion = pbr_input.specular_occlusion * occ;

    var out: FragmentOutput;
    // debug views (WP_CRAFT_DEBUG): unlit albedo, detail normal, detail strength (red macro k,
    // green micro), mip, layer
    let dm = i32(cu.dbg.x + 0.5);
    if (dm > 0) {
        var c = albedo;
        if (dm == 2) {
            c = vec3<f32>(0.5 + 0.5 * nt.x * k, 0.5 + 0.5 * nt.y * k, 1.0);
        } else if (dm == 3) {
            c = vec3<f32>(0.05 + 0.9 * k, 0.05 + 0.9 * mk, 0.9 - 0.85 * k);
        } else if (dm == 4) {
            c = mip_col(log2(max(px, 1.0)));
        } else if (dm == 5) {
            c = layer_col(li, has);
        }
        out.color = vec4<f32>(c, 1.0);
        return out;
    }
    out.color = apply_pbr_lighting(pbr_input);
    out.color = vec4<f32>(out.color.rgb * (1.0 + sheen * rim), 1.0);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
