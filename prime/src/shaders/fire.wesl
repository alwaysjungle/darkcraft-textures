// Live fire (fire.rs): one material, three modes (params.x):
// 0 flame - noise scrolling up a vertical gradient, licking tongues, white-yellow core to deep
//   red edges, emissive (blooms), additive; uv_b = (the fire's phase, its heat)
// 1 smoke - a soft round puff with slowly turning wisps; vertex colour = lit tint, alpha = fade
// 2 ember - a bright dot; vertex colour = its glow (cooling on the CPU)

import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_view_bindings::globals,
};

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> fparams: vec4<f32>;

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

fn fbm(p: vec2<f32>) -> f32 {
    var a = 0.5;
    var s = 0.0;
    var q = p;
    for (var i = 0; i < 4; i = i + 1) {
        s = s + a * vnoise(q);
        q = q * 2.03 + vec2<f32>(1.7, 9.2);
        a = a * 0.5;
    }
    return s;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let mode = fparams.x;
    let uv = in.uv;
    let ph = in.uv_b.x;
    let heat = in.uv_b.y;
    let c = in.color;
    let t = globals.time;
    if (mode < 0.5) {
        // flame: v = 0 at its root, 1 at its tip
        let x = (uv.x - 0.5) * 2.0;
        let y = 1.0 - uv.y;
        let n = fbm(vec2<f32>(x * 2.2 + ph * 5.0, y * 3.0 - t * 2.4 - ph * 3.1));
        let n2 = fbm(vec2<f32>(x * 4.7 - ph * 2.0, y * 6.5 - t * 4.3));
        // the body narrows upward and sways; noise eats its sides into licking tongues
        let sway = (n - 0.5) * 0.9 * y + sin(t * 1.7 + ph * 6.28 + y * 3.0) * 0.07 * y;
        let width = ((1.0 - y) * 0.8 + 0.08) * (0.75 + 0.5 * n2);
        let body = width - abs(x + sway);
        let tongue = (n2 - 0.5) * 1.1 * y;
        let h = body * 2.0 + tongue - y * 0.45;
        let a = smoothstep(0.0, 0.25, h) * smoothstep(0.0, 0.12, y) * (1.0 - smoothstep(0.75, 1.0, y));
        let k = clamp(h, 0.0, 1.6);
        // deep red rims, an orange body, yellow inside, white only in the hot core low down
        var col = mix(vec3<f32>(0.7, 0.07, 0.01), vec3<f32>(1.0, 0.36, 0.05), smoothstep(0.02, 0.45, k));
        col = mix(col, vec3<f32>(1.0, 0.68, 0.22), smoothstep(0.55, 1.05, k));
        col = mix(col, vec3<f32>(1.0, 0.92, 0.7), smoothstep(1.25, 1.6, k) * (1.0 - y));
        let e = col * (0.9 + 1.5 * heat) * (1.0 - 0.45 * y) * a;
        return vec4<f32>(e, a);
    } else if (mode < 1.5) {
        // smoke puff
        let d = uv - vec2<f32>(0.5);
        let r = length(d) * 2.0;
        let w = fbm(d * 3.0 + vec2<f32>(ph * 7.0, ph * 3.0 + t * 0.12));
        let a = pow(clamp(1.0 - r, 0.0, 1.0), 1.5) * (0.5 + 0.9 * w) * c.a;
        return vec4<f32>(c.rgb, clamp(a, 0.0, 1.0));
    }
    // ember
    let r = length(uv - vec2<f32>(0.5)) * 2.0;
    let a = clamp(1.0 - r, 0.0, 1.0);
    let a2 = a * a * c.a;
    return vec4<f32>(c.rgb * a2, a2);
}
