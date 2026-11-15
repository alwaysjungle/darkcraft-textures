// Painted sky dome: hand-painted cloud coverage/colour + sky tint, given live structure by
// seamless 3D noise on the view direction, lit by the sun (silver linings, darker cores).

import bevy_pbr::render::{
    forward_io::VertexOutput,
    mesh_view_bindings::{view, globals},
};

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var cloud_tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var cloud_samp: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var tint_tex: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(3) var tint_samp: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(4) var<uniform> sun: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(5) var<uniform> params: vec4<f32>;

const PI: f32 = 3.14159265;

fn hash31(p: vec3<f32>) -> f32 {
    var q = fract(p * 0.1031);
    q = q + dot(q, q.zyx + 31.32);
    return fract((q.x + q.y) * q.z);
}

fn noise3(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let n000 = hash31(i);
    let n100 = hash31(i + vec3<f32>(1.0, 0.0, 0.0));
    let n010 = hash31(i + vec3<f32>(0.0, 1.0, 0.0));
    let n110 = hash31(i + vec3<f32>(1.0, 1.0, 0.0));
    let n001 = hash31(i + vec3<f32>(0.0, 0.0, 1.0));
    let n101 = hash31(i + vec3<f32>(1.0, 0.0, 1.0));
    let n011 = hash31(i + vec3<f32>(0.0, 1.0, 1.0));
    let n111 = hash31(i + vec3<f32>(1.0, 1.0, 1.0));
    return mix(
        mix(mix(n000, n100, u.x), mix(n010, n110, u.x), u.y),
        mix(mix(n001, n101, u.x), mix(n011, n111, u.x), u.y),
        u.z
    );
}

fn fbm3(p: vec3<f32>) -> f32 {
    var s = 0.0;
    var a = 0.5;
    var q = p;
    for (var i = 0; i < 5; i++) {
        s = s + noise3(q) * a;
        q = q * 2.03 + vec3<f32>(1.7, 9.2, 3.1);
        a = a * 0.5;
    }
    return s;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let dir = normalize(in.world_position.xyz - view.world_position);
    let t = globals.time;
    let drift = t * sun.w;
    let u = fract(atan2(dir.z, dir.x) / (2.0 * PI) + 0.5 - drift);
    let v = acos(clamp(dir.y, -1.0, 1.0)) / PI;
    let c = textureSampleLevel(cloud_tex, cloud_samp, vec2<f32>(u, v), 0.0);
    let tn = textureSampleLevel(tint_tex, tint_samp, vec2<f32>(u, v), 0.0);

    // live cloud structure from seamless 3D noise on the view direction
    let rot = drift * 2.0 * PI;
    let cr = cos(rot);
    let sr = sin(rot);
    let d2 = vec3<f32>(dir.x * cr - dir.z * sr, dir.y, dir.x * sr + dir.z * cr);
    let q = d2 * 5.0 + vec3<f32>(0.0, t * 0.004, 0.0);
    let detail = fbm3(q) * 0.65 + fbm3(q * 3.3 + vec3<f32>(5.0, 1.0, 9.0)) * 0.35;
    let dens = clamp((c.a * 1.3 - (1.0 - detail) * params.y) * 1.7, 0.0, 1.0);

    let sd = max(dot(dir, normalize(sun.xyz)), 0.0);
    let core = smoothstep(0.35, 1.0, dens);
    // lit cloud bodies: cores only a little darker than the rims, so clouds read as bright
    // volumes rather than flat grey blots
    var col = c.rgb * mix(1.08, 0.74, core) * (0.84 + 0.32 * detail) * (0.92 + 0.16 * smoothstep(0.0, 0.6, dir.y));
    col = col + vec3<f32>(1.0, 0.86, 0.66) * pow(sd, 10.0) * (1.0 - core) * 0.9;
    col = col * params.x;

    let horizon = smoothstep(-0.02, 0.10, dir.y);
    let a_cloud = dens * horizon;
    let a_tint = tn.a * smoothstep(-0.12, 0.04, dir.y);
    let rgb = tn.rgb * params.x * a_tint * (1.0 - a_cloud) + col * a_cloud;
    let a = a_tint * (1.0 - a_cloud) + a_cloud;
    return vec4<f32>(rgb / max(a, 1e-4), a);
}
