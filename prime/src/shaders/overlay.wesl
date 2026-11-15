// Ruin overlay shell (overlay lane): EverAfter's ruin surface layers drawn as one alpha-blended shell
// 1.2-4 cm off the voxel surface (see src/overlay.rs). Per-vertex channel weights 0..1:
//   color = (moss, soot, blood, water), uv = (frost, rot), uv_b = (algae, tide level in world y)
// Ribbons (decals) have color.r < 0: -color.r = mode (1 hairline crack, 2 drip stain, 3 blood drip),
// color.g = along 0..1, color.b = across 0..1.
// Layers composite bottom-up: damp + tide lines, algae, moss, scarlet rot, soot, blood, frost.
// Moss follows EverAfter: coverage = min(params.x * moss, 1), height-blended clump edges.

import bevy_pbr::render::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    forward_io::{VertexOutput, FragmentOutput},
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> params: vec4<f32>;

fn hash3(p: vec3<f32>) -> f32 {
    var q = fract(p * vec3<f32>(0.1031, 0.1030, 0.0973));
    q = q + dot(q, q.yxz + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn vnoise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = mix(mix(hash3(i), hash3(i + vec3<f32>(1.0, 0.0, 0.0)), u.x), mix(hash3(i + vec3<f32>(0.0, 1.0, 0.0)), hash3(i + vec3<f32>(1.0, 1.0, 0.0)), u.x), u.y);
    let b = mix(mix(hash3(i + vec3<f32>(0.0, 0.0, 1.0)), hash3(i + vec3<f32>(1.0, 0.0, 1.0)), u.x), mix(hash3(i + vec3<f32>(0.0, 1.0, 1.0)), hash3(i + vec3<f32>(1.0, 1.0, 1.0)), u.x), u.y);
    return mix(a, b, u.z);
}

fn fbm(p: vec3<f32>) -> f32 {
    return vnoise(p) * 0.5 + vnoise(p * 2.03 + vec3<f32>(17.1, 3.3, 9.7)) * 0.3 + vnoise(p * 4.11 + vec3<f32>(3.7, 21.9, 5.1)) * 0.2;
}

// premultiplied accumulation: c = sum(colour x alpha), r = roughness x alpha
struct Acc {
    c: vec3<f32>,
    a: f32,
    r: f32,
    g: vec3<f32>,
}

fn over(acc: Acc, col: vec3<f32>, alpha: f32, rough: f32) -> Acc {
    let k = clamp(alpha, 0.0, 1.0);
    var o: Acc;
    o.c = col * k + acc.c * (1.0 - k);
    o.r = rough * k + acc.r * (1.0 - k);
    o.a = k + acc.a * (1.0 - k);
    o.g = acc.g * (1.0 - k);
    return o;
}

fn shell(p: vec3<f32>, nrm: vec3<f32>, facet: f32, in: VertexOutput) -> Acc {
    var acc = Acc(vec3<f32>(0.0), 0.0, 0.0, vec3<f32>(0.0));
    let moss = in.color.r;
    let soot = in.color.g;
    let blood = in.color.b;
    let wet = in.color.a;
    let frost = in.uv.x;
    let rot = in.uv.y;
    let algae = in.uv_b.x;
    let tide = in.uv_b.y;
    let up = clamp(nrm.y, 0.0, 1.0);

    // water damage: damp darkening below the waterline, wicking above it, pale mineral tide lines
    if wet > 0.01 {
        let damp = smoothstep(0.02, 0.6, wet) * (0.62 + 0.25 * vnoise(p * 2.7));
        acc = over(acc, vec3<f32>(0.018, 0.016, 0.013), damp * 0.8, 0.3);
        let wob = (fbm(vec3<f32>(p.x, 0.0, p.z) * 0.8) - 0.5) * 0.24;
        let h = p.y - (tide + wob);
        let grain = vnoise(p * vec3<f32>(9.0, 40.0, 9.0));
        var tl0 = 1.0 - smoothstep(0.018, 0.05, abs(h));
        tl0 = max(tl0, (1.0 - smoothstep(0.01, 0.035, abs(h + 0.65))) * 0.7);
        tl0 = max(tl0, (1.0 - smoothstep(0.008, 0.03, abs(h + 1.4))) * 0.45);
        // crust just under each line, salt bloom fading down
        let crust = (1.0 - smoothstep(0.0, 0.22, -h)) * step(h, 0.0) * 0.35;
        let tl = max(tl0 * (0.75 + 0.25 * grain), crust * grain) * smoothstep(0.25, 0.5, wet);
        // (subtle: pale salt stains, not paint stripes)
        acc = over(acc, vec3<f32>(0.25, 0.235, 0.2), tl * 0.5, 0.9);
    }
    // algae: green slime, glossy
    if algae > 0.01 {
        let n = vnoise(p * 4.0);
        let a = smoothstep(0.1, 0.5, algae + (n - 0.5) * 0.35) * 0.88;
        let col = mix(vec3<f32>(0.016, 0.034, 0.006), vec3<f32>(0.05, 0.085, 0.012), vnoise(p * 11.0));
        acc = over(acc, col, a, 0.28);
    }
    // moss: cushions (height field) - thin moss shows only the tall clumps (height-blended edge); on walls it
    // keeps to vertical streaks; coverage never closes into a flat sheet; cushions get a bump so they catch light
    if moss > 0.004 {
        let m = clamp(moss * params.x, 0.0, 1.0);
        let q = mix(p, vec3<f32>(p.x, p.y * 0.45, p.z), 1.0 - up);
        let big = fbm(q * 3.2);
        let h = big * 0.55 + vnoise(q * 14.0) * 0.3 + vnoise(q * 41.0) * 0.15;
        let thr = 1.0 - m * 0.62;
        let cov = smoothstep(thr - 0.025, thr + 0.025, h) * smoothstep(0.0, 0.06, moss);
        let tip = smoothstep(thr, thr + 0.3, h);
        var col = mix(vec3<f32>(0.022, 0.032, 0.007), vec3<f32>(0.058, 0.078, 0.016), tip);
        col = mix(col, vec3<f32>(0.10, 0.118, 0.026), smoothstep(0.78, 1.0, h) * 0.6);
        col = mix(col, vec3<f32>(0.085, 0.075, 0.034), smoothstep(0.62, 0.85, vnoise(p * 1.7)) * 0.4);
        acc = over(acc, col, cov, 0.97);
        let e = 0.05;
        let gr = vec3<f32>(fbm((q + vec3<f32>(e, 0.0, 0.0)) * 3.2), fbm((q + vec3<f32>(0.0, e, 0.0)) * 3.2), fbm((q + vec3<f32>(0.0, 0.0, e)) * 3.2)) - vec3<f32>(big);
        acc.g = acc.g + gr / e * 0.07 * cov;
    }
    // scarlet rot: crimson mycelium with raised orange-scarlet bloom heads
    if rot > 0.01 {
        let bb = fbm(p * 2.2);
        let cells = vnoise(p * 7.0);
        let fine = vnoise(p * 23.0);
        let rr = rot + (bb - 0.5) * 0.55;
        let a = smoothstep(0.18, 0.42, rr) * (0.75 + 0.25 * fine);
        let bloom = smoothstep(0.55, 0.75, cells * 0.7 + fine * 0.3) * smoothstep(0.3, 0.6, rr);
        var col = mix(vec3<f32>(0.12, 0.01, 0.006), vec3<f32>(0.32, 0.03, 0.012), fine);
        col = mix(col, vec3<f32>(0.75, 0.16, 0.03), bloom);
        acc = over(acc, col, a, mix(0.7, 0.45, bloom));
    }
    // soot: char gradient (brown smoke stain at the edge, near-black at the seat), streaks climbing
    if soot > 0.01 {
        let st = vnoise(vec3<f32>(p.x * 4.0, p.y * 0.5, p.z * 4.0)) * 0.55 + vnoise(p * 11.0) * 0.45;
        let sv = soot * (0.65 + 0.7 * st);
        let col = mix(vec3<f32>(0.035, 0.028, 0.02), vec3<f32>(0.008, 0.007, 0.006), smoothstep(0.3, 0.9, sv));
        acc = over(acc, col, smoothstep(0.02, 0.9, sv) * 0.88, 0.9);
    }
    // blood: the weight thresholds a spatter noise (no triangle-shaped gradients), dark brown-red, mostly matte
    // (dried). Only flat true floors keep a satin pool sheen. On facets whose shading normal disagrees with the
    // triangle plane (`facet` low: twisted / sliver terrain triangles, e.g. the crypt mouth) the stain thins and
    // goes fully matte, so torch and sky highlights no longer streak along glossy red shards.
    if blood > 0.01 {
        let s = fbm(p * 5.0);
        let nb = s * 0.7 + vnoise(p * 19.0) * 0.3;
        let thr = 1.0 - clamp(blood * 1.6, 0.0, 1.0) * 0.9;
        let a = smoothstep(thr - 0.04, thr + 0.04, nb) * mix(0.4, 0.92, facet);
        let col = mix(vec3<f32>(0.032, 0.004, 0.003), vec3<f32>(0.075, 0.007, 0.005), s);
        let pool = smoothstep(0.85, 0.97, up) * facet;
        acc = over(acc, col, a, mix(0.74, 0.46, pool));
    }
    // frost: white rime, crystalline edge, brightest on up faces
    if frost > 0.01 {
        let c = vnoise(p * 17.0) * 0.55 + vnoise(p * 46.0) * 0.45;
        let a = smoothstep(0.22, 0.6, frost + (c - 0.5) * 0.45) * (0.6 + 0.4 * up);
        acc = over(acc, mix(vec3<f32>(0.62, 0.68, 0.75), vec3<f32>(0.86, 0.9, 0.95), c), a, 0.42);
    }
    return acc;
}

fn ribbon(p: vec3<f32>, in: VertexOutput) -> Acc {
    var acc = Acc(vec3<f32>(0.0), 0.0, 0.0, vec3<f32>(0.0));
    let mode = i32(-in.color.r + 0.5);
    let along = in.color.g;
    let core = 1.0 - abs(in.color.b * 2.0 - 1.0);
    let ends = smoothstep(0.0, 0.12, along) * (1.0 - smoothstep(0.88, 1.0, along));
    if mode == 1 {
        let a = smoothstep(0.05, 0.7, core) * ends * (0.75 + 0.25 * vnoise(p * 30.0));
        acc = over(acc, vec3<f32>(0.012, 0.011, 0.010), a * 0.95, 0.95);
    } else if mode == 2 {
        let a = sqrt(core) * smoothstep(0.0, 0.1, along) * (1.0 - along * 0.6) * 0.55;
        acc = over(acc, vec3<f32>(0.03, 0.028, 0.024), a, 0.45);
    } else {
        // blood drip: runs thinner, beads at the tip
        let bead = smoothstep(0.85, 0.97, along) * 0.35;
        let a = smoothstep(0.0, 0.5 - bead, core) * smoothstep(0.0, 0.08, along) * (1.0 - smoothstep(0.97, 1.0, along)) * 0.95;
        acc = over(acc, vec3<f32>(0.06, 0.005, 0.004), a, 0.5);
    }
    return acc;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let p = in.world_position.xyz;
    let nrm = normalize(in.world_normal);
    // triangle plane vs shading normal (derivatives must run before any non-uniform branch): 1 = flat facet,
    // 0 = the triangle stands edge-on to its own normal (twisted / sliver)
    let facet = smoothstep(0.55, 0.9, abs(dot(normalize(cross(dpdx(p), dpdy(p))), nrm)));
    var acc: Acc;
    if in.color.r < -0.5 {
        acc = ribbon(p, in);
    } else {
        acc = shell(p, nrm, facet, in);
    }
    if acc.a < 0.004 {
        discard;
    }
    pbr_input.material.base_color = vec4<f32>(acc.c / acc.a, acc.a);
    pbr_input.material.perceptual_roughness = clamp(acc.r / acc.a, 0.08, 1.0);
    pbr_input.material.metallic = 0.0;
    let gt = acc.g / acc.a;
    pbr_input.N = normalize(nrm - (gt - nrm * dot(gt, nrm)));

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
