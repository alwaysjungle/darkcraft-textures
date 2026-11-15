//! The crafted hero: a handmade-diorama character built in code from primitives and parametric
//! meshes (no external models), with its own felt, knit and brushed-copper materials, and a
//! procedural animation layer driven by the Platformer Controller's state: idle breathing, run
//! cycle, jump stretch and land squash, flips, dives, ground-pound tuck, wall kick, ledge hang,
//! slide, hurt flinch and punches, a spring-simulated scarf (secondary motion) and felt dust puffs
//! on landings. Colours and secondary-motion numbers are data: `assets/characters/<id>.hero.json`.
use crate::platformer::{read_data, PfCfg, PfEvent, Platformer, St, TICK};
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use serde::Deserialize;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

#[derive(Deserialize, Clone, Debug)]
#[serde(default)]
pub struct HeroCfg {
    /// standing height (m); the builder's proportions are for 1.1 m and scale with it
    pub height: f32,
    pub copper: [f32; 3],
    pub visor: [f32; 3],
    pub visor_glow: f32,
    pub coat: [f32; 3],
    pub coat_hem: [f32; 3],
    pub scarf: [f32; 3],
    pub mitten: [f32; 3],
    pub boot: [f32; 3],
    pub toe: [f32; 3],
    pub sole: [f32; 3],
    pub leg: [f32; 3],
    pub satchel: [f32; 3],
    pub button: [f32; 3],
    pub sprout: [f32; 3],
    pub puff: [f32; 3],
    pub felt_roughness: f32,
    pub copper_metallic: f32,
    pub copper_roughness: f32,
    pub scarf_segments: usize,
    pub scarf_seg_m: f32,
    pub scarf_damping: f32,
    pub scarf_gravity: f32,
    pub puff_count: usize,
    pub puff_min_impact: f32,
}
impl Default for HeroCfg {
    fn default() -> Self {
        Self {
            height: 1.1,
            copper: [0.74, 0.38, 0.21],
            visor: [1.0, 0.45, 0.07],
            visor_glow: 0.9,
            coat: [0.05, 0.37, 0.40],
            coat_hem: [0.035, 0.27, 0.30],
            scarf: [0.86, 0.38, 0.12],
            mitten: [0.63, 0.51, 0.39],
            boot: [0.05, 0.37, 0.40],
            toe: [0.40, 0.25, 0.14],
            sole: [0.55, 0.42, 0.28],
            leg: [0.24, 0.14, 0.09],
            satchel: [0.38, 0.21, 0.10],
            button: [0.80, 0.66, 0.47],
            sprout: [0.36, 0.62, 0.24],
            puff: [0.88, 0.82, 0.72],
            felt_roughness: 0.96,
            copper_metallic: 0.9,
            copper_roughness: 0.35,
            scarf_segments: 6,
            scarf_seg_m: 0.062,
            scarf_damping: 0.9,
            scarf_gravity: 9.0,
            puff_count: 9,
            puff_min_impact: 6.0,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    Root,
    Spin,
    Body,
    Torso,
    Head,
    ArmL,
    ArmR,
    LegL,
    LegR,
}
#[derive(Component, Clone, Copy)]
pub struct HeroPart {
    pub kind: Part,
    pub base: Vec3,
}
#[derive(Component)]
pub struct ScarfSeg {
    tail: usize,
    i: usize,
}
#[derive(Component)]
pub struct Puff {
    vel: Vec3,
    life: f32,
    max: f32,
    size: f32,
}
#[derive(Resource)]
pub struct PuffAssets {
    mesh: Handle<Mesh>,
    mat: Handle<StandardMaterial>,
    count: usize,
    min_impact: f32,
}

#[derive(Clone, Copy, Default)]
struct Pose {
    spin: Quat,
    lift: f32,
    bob: f32,
    torso: Quat,
    head: Quat,
    arm: [Quat; 2],
    leg: [Quat; 2],
    /// squash target (crouch) and whether `spin` is set directly (flips)
    crouch: f32,
    direct: bool,
}

/// The hero's runtime: smoothed pose, squash spring, scarf points.
#[derive(Component)]
pub struct HeroRt {
    pose: Pose,
    sq: f32,
    sq_v: f32,
    last_tick: u64,
    tails: [Vec<Vec3>; 2],
    prev: [Vec<Vec3>; 2],
    scale: f32,
    cfg: HeroCfg,
}

/// Torso-local scarf anchors: the front tail (character's right) and the back tail.
const ANCHORS: [Vec3; 2] = [Vec3::new(0.07, 0.335, -0.10), Vec3::new(0.08, 0.345, 0.095)];
const SPIN_Y: f32 = 0.55;

fn srgb(c: [f32; 3]) -> Color {
    Color::srgb(c[0], c[1], c[2])
}

/// A parametric surface (u, v in 0..1) to a mesh; `f` gives the point and a rough outward
/// direction, which fixes the normals' side and the winding.
fn param_mesh(nu: usize, nv: usize, close_u: bool, f: impl Fn(f32, f32) -> (Vec3, Vec3)) -> Mesh {
    let (mut pos, mut nrm, mut uv) = (Vec::new(), Vec::new(), Vec::new());
    let e = 1e-3;
    let wrap_u = |u: f32| if close_u { u.rem_euclid(1.0) } else { u.clamp(0.0, 1.0) };
    for j in 0..=nv {
        for i in 0..=nu {
            let (u, v) = (i as f32 / nu as f32, j as f32 / nv as f32);
            let (p, hint) = f(u, v);
            let du = f(wrap_u(u + e), v).0 - f(wrap_u(u - e), v).0;
            let dv = f(u, (v + e).min(1.0)).0 - f(u, (v - e).max(0.0)).0;
            let mut n = du.cross(dv).normalize_or_zero();
            if n == Vec3::ZERO {
                n = hint.normalize_or_zero();
            } else if n.dot(hint) < 0.0 {
                n = -n;
            }
            pos.push(p.to_array());
            nrm.push(n.to_array());
            uv.push([u, v]);
        }
    }
    let mut idx: Vec<u32> = Vec::new();
    let w = nu + 1;
    for j in 0..nv {
        for i in 0..nu {
            let (a, b, c, d) = (j * w + i, j * w + i + 1, (j + 1) * w + i, (j + 1) * w + i + 1);
            let pa = Vec3::from(pos[a]);
            let face = (Vec3::from(pos[b]) - pa).cross(Vec3::from(pos[c]) - pa);
            let n = Vec3::from(nrm[a]) + Vec3::from(nrm[d]);
            let (a, b, c, d) = (a as u32, b as u32, c as u32, d as u32);
            if face.dot(n) >= 0.0 {
                idx.extend([a, b, c, b, d, c]);
            } else {
                idx.extend([a, c, b, b, c, d]);
            }
        }
    }
    let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nrm);
    m.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    m.insert_indices(Indices::U32(idx));
    m
}

/// A chunky knitted ring (the scarf's neck wrap): rib columns along it, stitch rows across.
fn knit_ring(major: f32, half_h: f32, half_t: f32) -> Mesh {
    param_mesh(120, 22, true, |u, v| {
        let (th, ph) = (u * TAU, v * TAU);
        let radial = Vec3::new(th.cos(), 0.0, th.sin());
        let knit = 1.0 + 0.11 * ((ph * 3.0).sin().abs() - 0.5) + 0.08 * ((th * 30.0).sin().abs() - 0.5);
        let off = (radial * ph.cos() * half_t + Vec3::Y * ph.sin() * half_h) * knit;
        (radial * major + off, off)
    })
}
/// One knitted scarf-tail segment: a soft flat band along -Y with knit ribs and stitch rows.
fn knit_band(w: f32, t: f32, len: f32) -> Mesh {
    param_mesh(36, 8, true, |u, v| {
        let th = u * TAU;
        let (c, s) = (th.cos(), th.sin());
        let x = 0.5 * w * c.signum() * c.abs().powf(0.45);
        let rib = 1.0 + 0.22 * (((x / (0.5 * w)) * PI * 2.0).sin().abs() - 0.5);
        let y = 0.5 * len - v * len;
        let row = 1.0 + 0.06 * ((y / 0.026 * PI).sin().abs() - 0.5);
        let z = 0.5 * t * s.signum() * s.abs().powf(0.6) * rib * row;
        (Vec3::new(x * row, y, z), Vec3::new(x, 0.0, z))
    })
}
/// A patch of a sphere (radius r) facing -Z: latitudes and longitudes in radians.
fn sphere_patch(r: f32, lat: (f32, f32), lon: (f32, f32)) -> Mesh {
    param_mesh(28, 8, false, |u, v| {
        let (lo, la) = (lon.0 + (lon.1 - lon.0) * u, lat.0 + (lat.1 - lat.0) * v);
        let p = r * Vec3::new(lo.sin() * la.cos(), la.sin(), -lo.cos() * la.cos());
        (p, p)
    })
}

/// Builds the hero under the player entity (feet at its origin, facing -Z).
pub fn spawn(c: &mut Commands, player: Entity, id: &str, meshes: &mut Assets<Mesh>, mats: &mut Assets<StandardMaterial>) {
    let h: HeroCfg = read_data(id, "hero");
    let felt = |mats: &mut Assets<StandardMaterial>, col: [f32; 3]| {
        mats.add(StandardMaterial { base_color: srgb(col), perceptual_roughness: h.felt_roughness, reflectance: 0.18, ..default() })
    };
    let m_coat = felt(mats, h.coat);
    let m_hem = felt(mats, h.coat_hem);
    let m_scarf = mats.add(StandardMaterial { base_color: srgb(h.scarf), perceptual_roughness: 0.92, reflectance: 0.2, ..default() });
    let m_mitt = felt(mats, h.mitten);
    let m_boot = felt(mats, h.boot);
    let m_toe = felt(mats, h.toe);
    let m_sole = mats.add(StandardMaterial { base_color: srgb(h.sole), perceptual_roughness: 0.85, reflectance: 0.25, ..default() });
    let m_leg = felt(mats, h.leg);
    let m_bag = mats.add(StandardMaterial { base_color: srgb(h.satchel), perceptual_roughness: 0.6, reflectance: 0.35, ..default() });
    let m_btn = mats.add(StandardMaterial { base_color: srgb(h.button), perceptual_roughness: 0.55, ..default() });
    let m_sprout = felt(mats, h.sprout);
    let m_copper = mats.add(StandardMaterial { base_color: srgb(h.copper), metallic: h.copper_metallic, perceptual_roughness: h.copper_roughness, ..default() });
    let g = h.visor_glow;
    let m_visor = mats.add(StandardMaterial {
        base_color: srgb(h.visor),
        emissive: LinearRgba::rgb(h.visor[0] * g, h.visor[1] * g * 0.75, h.visor[2] * g * 0.5),
        perceptual_roughness: 0.25,
        ..default()
    });
    let sphere = |meshes: &mut Assets<Mesh>, r: f32| meshes.add(Sphere::new(r).mesh().uv(32, 18));
    let scale = h.height / 1.1;
    let root = c
        .spawn((
            Transform::from_scale(Vec3::splat(scale)),
            Visibility::Inherited,
            HeroPart { kind: Part::Root, base: Vec3::ZERO },
            ChildOf(player),
            Name::new("Crafted hero"),
        ))
        .id();
    let node = |c: &mut Commands, parent: Entity, kind: Part, at: Vec3| c.spawn((Transform::from_translation(at), Visibility::Inherited, HeroPart { kind, base: at }, ChildOf(parent))).id();
    let part = |c: &mut Commands, parent: Entity, mesh: Handle<Mesh>, mat: &Handle<StandardMaterial>, tf: Transform| {
        c.spawn((Mesh3d(mesh), MeshMaterial3d(mat.clone()), tf, ChildOf(parent)));
    };
    let spin = node(c, root, Part::Spin, Vec3::Y * SPIN_Y);
    let body = node(c, spin, Part::Body, Vec3::Y * -SPIN_Y);
    // ---- legs and stitched felt boots with cardboard soles ----
    for (kind, x) in [(Part::LegL, -0.07), (Part::LegR, 0.07)] {
        let leg = node(c, body, kind, Vec3::new(x, 0.27, 0.0));
        part(c, leg, meshes.add(Cylinder::new(0.03, 0.09)), &m_leg, Transform::from_xyz(0.0, -0.04, 0.0));
        part(c, leg, meshes.add(Cylinder::new(0.064, 0.15)), &m_boot, Transform::from_xyz(0.0, -0.17, 0.004));
        part(c, leg, meshes.add(Torus::new(0.058, 0.072)), &m_hem, Transform::from_xyz(0.0, -0.096, 0.004));
        part(c, leg, sphere(meshes, 1.0), &m_boot, Transform::from_xyz(0.0, -0.212, -0.02).with_scale(Vec3::new(0.066, 0.052, 0.085)));
        part(c, leg, sphere(meshes, 1.0), &m_toe, Transform::from_xyz(0.0, -0.222, -0.062).with_scale(Vec3::new(0.062, 0.042, 0.052)));
        part(c, leg, meshes.add(Cuboid::new(0.14, 0.018, 0.215)), &m_sole, Transform::from_xyz(0.0, -0.261, -0.028));
    }
    // ---- teal felt coat: A-line body, rounded shoulders, hem, buttons, satchel ----
    let torso = node(c, body, Part::Torso, Vec3::Y * 0.27);
    part(c, torso, meshes.add(ConicalFrustum { radius_top: 0.105, radius_bottom: 0.158, height: 0.33 }), &m_coat, Transform::from_xyz(0.0, 0.165, 0.0));
    part(c, torso, sphere(meshes, 1.0), &m_coat, Transform::from_xyz(0.0, 0.325, 0.0).with_scale(Vec3::new(0.118, 0.06, 0.108)));
    part(c, torso, meshes.add(Torus::new(0.148, 0.164)), &m_hem, Transform::from_xyz(0.0, 0.006, 0.0));
    for (bx, by) in [(-0.032, 0.235), (0.032, 0.235), (-0.034, 0.165), (0.034, 0.165)] {
        let r = 0.158 - 0.053 * (by / 0.33);
        part(c, torso, meshes.add(Cylinder::new(0.016, 0.008)), &m_btn, Transform::from_xyz(bx, by, -r - 0.002).with_rotation(Quat::from_rotation_x(FRAC_PI_2 + 0.15)));
    }
    part(c, torso, meshes.add(Cuboid::new(0.105, 0.088, 0.042)), &m_bag, Transform::from_xyz(-0.15, 0.085, -0.05).with_rotation(Quat::from_rotation_y(0.7)));
    part(c, torso, meshes.add(Cuboid::new(0.108, 0.05, 0.046)), &m_bag, Transform::from_xyz(-0.15, 0.113, -0.052).with_rotation(Quat::from_rotation_y(0.7) * Quat::from_rotation_x(-0.12)));
    let (a, b) = (Vec3::new(0.085, 0.31, -0.115), Vec3::new(-0.13, 0.12, -0.13));
    let strap = Transform::from_translation((a + b) * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::Y, (a - b).normalize()));
    part(c, torso, meshes.add(Cuboid::new(0.016, (a - b).length(), 0.008)), &m_bag, strap);
    // ---- chunky knitted scarf wrap (the tails are simulated, see `animate`) ----
    part(c, torso, meshes.add(knit_ring(0.108, 0.05, 0.05)), &m_scarf, Transform::from_xyz(0.0, 0.345, 0.0));
    part(c, torso, meshes.add(knit_ring(0.1, 0.046, 0.046)), &m_scarf, Transform::from_xyz(0.0, 0.405, 0.004).with_rotation(Quat::from_rotation_x(0.12)));
    // ---- felt sleeves and mittens ----
    for (kind, x, s) in [(Part::ArmL, -0.125, -1.0f32), (Part::ArmR, 0.125, 1.0)] {
        let arm = node(c, torso, kind, Vec3::new(x, 0.305, 0.0));
        part(c, arm, meshes.add(Capsule3d::new(0.043, 0.12)), &m_coat, Transform::from_xyz(0.0, -0.095, 0.0));
        part(c, arm, meshes.add(Torus::new(0.036, 0.05)), &m_hem, Transform::from_xyz(0.0, -0.17, 0.0));
        part(c, arm, sphere(meshes, 1.0), &m_mitt, Transform::from_xyz(0.0, -0.225, 0.0).with_scale(Vec3::new(0.05, 0.064, 0.046)));
        part(c, arm, sphere(meshes, 0.022), &m_mitt, Transform::from_xyz(-s * 0.03, -0.205, -0.028));
    }
    // ---- the copper papier-mache lantern helmet: rim band, visor slit, side discs, sprout ----
    let head = node(c, torso, Part::Head, Vec3::Y * 0.36);
    let r = 0.165;
    let hc = Vec3::Y * 0.215;
    part(c, head, sphere(meshes, r), &m_copper, Transform::from_translation(hc));
    part(c, head, meshes.add(Torus::new(0.074, 0.094)), &m_copper, Transform::from_translation(hc - Vec3::Y * 0.125));
    part(c, head, meshes.add(sphere_patch(r + 0.01, (-0.56, 0.02), (-0.86, 0.86))), &m_copper, Transform::from_translation(hc));
    part(c, head, meshes.add(sphere_patch(r + 0.016, (-0.44, -0.1), (-0.72, 0.72))), &m_visor, Transform::from_translation(hc));
    for (la, lb) in [(-0.56, -0.45), (-0.09, 0.02)] {
        part(c, head, meshes.add(sphere_patch(r + 0.02, (la, lb), (-0.86, 0.86))), &m_copper, Transform::from_translation(hc));
    }
    for lo in [-0.86f32, 0.73] {
        part(c, head, meshes.add(sphere_patch(r + 0.02, (-0.56, 0.02), (lo, lo + 0.13))), &m_copper, Transform::from_translation(hc));
    }
    for s in [-1.0f32, 1.0] {
        let side = Transform::from_translation(hc + Vec3::X * s * (r - 0.004)).with_rotation(Quat::from_rotation_z(FRAC_PI_2));
        part(c, head, meshes.add(Cylinder::new(0.046, 0.03)), &m_copper, side);
        part(c, head, meshes.add(Cylinder::new(0.028, 0.044)), &m_copper, side);
    }
    let top = hc + Vec3::Y * r;
    part(c, head, meshes.add(Cylinder::new(0.034, 0.03)), &m_copper, Transform::from_translation(top));
    part(c, head, meshes.add(Torus::new(0.03, 0.04)), &m_copper, Transform::from_translation(top + Vec3::Y * 0.014));
    part(c, head, meshes.add(Cylinder::new(0.008, 0.07)), &m_sprout, Transform::from_translation(top + Vec3::Y * 0.05));
    for s in [-1.0f32, 1.0] {
        let leaf = Transform::from_translation(top + Vec3::new(s * 0.034, 0.088, 0.0)).with_rotation(Quat::from_rotation_z(s * 0.45)).with_scale(Vec3::new(0.042, 0.009, 0.021));
        part(c, head, sphere(meshes, 1.0), &m_sprout, leaf);
    }
    // ---- scarf tails: world-space chains (secondary motion) ending in tassels ----
    let n = h.scarf_segments.max(2);
    let band = meshes.add(knit_band(0.1, 0.038, h.scarf_seg_m * 1.25));
    let tassel = meshes.add(Cylinder::new(0.0075, 0.075));
    for tail in 0..2 {
        for i in 0..n {
            let seg = c.spawn((Mesh3d(band.clone()), MeshMaterial3d(m_scarf.clone()), Transform::from_scale(Vec3::splat(scale)), ScarfSeg { tail, i }, Name::new("Scarf tail"))).id();
            if i == n - 1 {
                for k in 0..5 {
                    let x = -0.034 + 0.017 * k as f32;
                    c.spawn((Mesh3d(tassel.clone()), MeshMaterial3d(m_scarf.clone()), Transform::from_xyz(x, -h.scarf_seg_m * 0.5 - 0.035, 0.0).with_rotation(Quat::from_rotation_z(x * 2.5)), ChildOf(seg)));
                }
            }
        }
    }
    c.insert_resource(PuffAssets { mesh: sphere(meshes, 1.0), mat: felt(mats, h.puff), count: h.puff_count, min_impact: h.puff_min_impact });
    c.entity(root).insert(HeroRt { pose: Pose::default(), sq: 0.0, sq_v: 0.0, last_tick: 0, tails: [Vec::new(), Vec::new()], prev: [Vec::new(), Vec::new()], scale, cfg: h });
}

fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t) * (1.0 - t)
}

/// The pose each move asks for (local rotations; the arms and legs hang along -Y, -Z is forward).
fn target_pose(pf: &Platformer, cfg: &PfCfg) -> Pose {
    let rx = Quat::from_rotation_x;
    let rz = Quat::from_rotation_z;
    let ry = Quat::from_rotation_y;
    let t = pf.ticks as f32 * TICK;
    let st = pf.st_t;
    let speed = Vec2::new(pf.vel.x, pf.vel.z).length();
    let k = (speed / cfg.run_speed).min(1.3);
    let rest = [rz(-0.2), rz(0.2)];
    let mut p = Pose { arm: rest, ..default() };
    match pf.st {
        St::Idle | St::PoundLand => {
            let b = (t * 2.3).sin();
            p.torso = rx(0.025 * b);
            p.head = ry(0.18 * (t * 0.45).sin()) * rx(-0.03 * b);
            p.arm = [rz(-0.2 - 0.04 * b) * rx(0.05 * b), rz(0.2 + 0.04 * b) * rx(0.05 * b)];
            if pf.st == St::PoundLand {
                p.arm = [rz(-1.3), rz(1.3)];
                p.torso = rx(-0.35);
                p.crouch = -0.12;
            }
        }
        St::Run => {
            let ph = pf.run_phase;
            let s = ph.sin();
            p.leg = [rx(s * 0.95 * k), rx(-s * 0.95 * k)];
            p.arm = [rx(-s * 0.9 * k) * rz(-0.32), rx(s * 0.9 * k) * rz(0.32)];
            p.bob = ph.cos().abs() * 0.04 * k;
            p.torso = rx(-0.2 * k) * ry(s * 0.14 * k);
            p.head = rx(0.12 * k) * ry(-s * 0.08 * k);
        }
        St::Skid => {
            p.torso = rx(0.4);
            p.leg = [rx(0.7), rx(0.35)];
            p.arm = [rx(1.1) * rz(-0.5), rx(1.1) * rz(0.5)];
            p.head = rx(-0.15);
        }
        St::Crouch => {
            p.crouch = -0.2;
            p.torso = rx(-0.25);
            p.arm = [rx(0.4) * rz(-0.3), rx(0.4) * rz(0.3)];
        }
        St::Jump if pf.jump_n == 3 => {
            p.spin = rx(-TAU * ease(st / 0.62));
            p.direct = true;
            let tuck = (1.0 - ((st - 0.3) / 0.3).abs()).clamp(0.0, 1.0);
            p.leg = [rx(1.4 * tuck), rx(1.4 * tuck)];
            p.arm = [rx(1.6 * tuck) * rz(-0.3 - 0.9 * (1.0 - tuck)), rx(1.6 * tuck) * rz(0.3 + 0.9 * (1.0 - tuck))];
        }
        St::Jump | St::Fall | St::WallKick => {
            if pf.vel.y > 0.0 && pf.st != St::Fall {
                let both = pf.jump_n == 2;
                p.arm = [rx(2.7) * rz(-0.25), if both { rx(2.7) * rz(0.25) } else { rx(-0.5) * rz(0.5) }];
                p.leg = [rx(0.65), rx(-0.3)];
                p.torso = rx(-0.1);
                p.head = rx(-0.15);
            } else {
                let f = (t * 13.0).sin() * 0.18;
                p.arm = [rz(-1.15 - f), rz(1.15 - f)];
                p.leg = [rx(0.3 + f), rx(-0.1 - f)];
                p.head = rx(0.1);
            }
            if pf.st == St::WallKick {
                p.spin = ry(PI * (1.0 - ease(st / 0.14)));
                p.direct = true;
                p.arm = [rx(0.4) * rz(-1.5), rx(0.4) * rz(1.5)];
                p.leg = [rx(0.9), rx(-0.6)];
            }
        }
        St::LongJump | St::Dive => {
            let a = if pf.st == St::Dive { -1.4 } else { -1.2 };
            p.spin = rx(a * ease(st / 0.12));
            p.direct = true;
            p.arm = [rx(3.0) * rz(-0.18), rx(3.0) * rz(0.18)];
            p.leg = [rx(-0.4), rx(-0.25)];
            p.head = rx(0.5);
        }
        St::BellySlide => {
            p.spin = rx(-1.5);
            p.lift = -0.4;
            p.arm = [rx(3.0) * rz(-0.2), rx(3.0) * rz(0.2)];
            p.leg = [rx(-0.3), rx(-0.2)];
            p.head = rx(0.7);
        }
        St::Backflip => {
            p.spin = rx(TAU * ease(st / 0.8));
            p.direct = true;
            let tuck = (1.0 - ((st - 0.4) / 0.35).abs()).clamp(0.0, 1.0);
            p.leg = [rx(1.3 * tuck), rx(1.3 * tuck)];
            p.arm = [rx(2.4) * rz(-0.4), rx(2.4) * rz(0.4)];
        }
        St::SideFlip => {
            p.spin = rz(-TAU * ease(st / 0.75));
            p.direct = true;
            p.arm = [rz(-1.5), rz(1.5)];
            p.leg = [rz(-0.3), rz(0.3)];
        }
        St::PoundHang => {
            p.spin = rx(-TAU * ease(st / cfg.pound_hang_s.max(0.05)));
            p.direct = true;
            p.leg = [rx(1.5), rx(1.5)];
            p.arm = [rx(1.3) * rz(-0.2), rx(1.3) * rz(0.2)];
            p.crouch = -0.1;
        }
        St::PoundDrop => {
            p.arm = [rx(2.9) * rz(-0.45), rx(2.9) * rz(0.45)];
            p.crouch = 0.12;
        }
        St::Punch => {
            let e = ease(st / 0.08);
            match pf.punch_n {
                1 => {
                    p.arm = [rx(-0.4) * rz(-0.3), rx(1.6 * e) * rz(0.1)];
                    p.torso = ry(-0.35 * e) * rx(-0.12);
                }
                2 => {
                    p.arm = [rx(1.6 * e) * rz(-0.1), rx(-0.4) * rz(0.3)];
                    p.torso = ry(0.35 * e) * rx(-0.12);
                }
                _ => {
                    p.leg = [rx(-0.3), rx(1.5 * e)];
                    p.arm = [rz(-1.0), rz(1.0)];
                    p.torso = rx(0.25 * e);
                }
            }
        }
        St::LedgeHang => {
            let sw = (t * 2.6).sin() * 0.15;
            p.arm = [rx(3.05) * rz(-0.3), rx(3.05) * rz(0.3)];
            p.leg = [rx(sw), rx(-sw)];
            p.torso = rx(0.08);
            p.head = rx(-0.25);
        }
        St::LedgeClimb => {
            let u = (st / cfg.ledge_climb_s.max(0.05)).min(1.0);
            p.arm = [rx(3.0 - 3.3 * u) * rz(-0.3), rx(3.0 - 3.3 * u) * rz(0.3)];
            let knee = (1.0 - (u - 0.55).abs() * 2.5).clamp(0.0, 1.0);
            p.leg = [rx(1.4 * knee), rx(0.3 * knee)];
            p.torso = rx(-0.5 * knee);
        }
        St::Slide => {
            p.spin = rx(0.55);
            p.lift = -0.16;
            p.leg = [rx(1.35), rx(1.25)];
            p.arm = [rz(-0.95) * rx(0.3), rz(0.95) * rx(0.3)];
            p.head = rx(-0.3);
        }
        St::Hurt => {
            let f = 1.0 - ease(st / cfg.hurt_s.max(0.05));
            p.spin = rx(0.6 * f);
            p.torso = rx(0.45 * f);
            p.arm = [rx(2.3) * rz(-0.9), rx(2.3) * rz(0.9)];
            p.head = rx(0.35 * f);
            p.leg = [rx(0.6 * f), rx(-0.2)];
        }
        St::Dead => {
            p.spin = rx(1.45 * ease(st / 0.4));
            p.lift = -0.4 * ease(st / 0.4);
            p.arm = [rz(-1.4), rz(1.4)];
        }
    }
    p
}

/// Poses the hero from the controller each tick, springs the squash and the scarf, flickers in
/// i-frames.
#[allow(clippy::type_complexity)]
pub fn animate(
    mut ev: MessageReader<PfEvent>,
    cfg: Res<PfCfg>,
    pq: Query<(&Transform, &Platformer), (Without<HeroPart>, Without<ScarfSeg>)>,
    mut rq: Query<(&mut HeroRt, &mut Visibility)>,
    mut parts: Query<(&HeroPart, &mut Transform), Without<ScarfSeg>>,
    mut segs: Query<(&ScarfSeg, &mut Transform), Without<HeroPart>>,
) {
    let (Ok((ptf, pf)), Ok((mut rt, mut vis))) = (pq.single(), rq.single_mut()) else { return };
    for e in ev.read() {
        match e {
            PfEvent::Jumped { kind, .. } if *kind != "ground_pound" => rt.sq_v += 1.6,
            PfEvent::Landed { impact, .. } => rt.sq_v -= (impact * 0.085).min(2.8),
            PfEvent::GroundPoundImpact { .. } => rt.sq_v -= 2.4,
            PfEvent::Hurt { .. } => rt.sq_v -= 1.0,
            _ => {}
        }
    }
    let steps = if rt.last_tick == 0 { 1 } else { pf.ticks.saturating_sub(rt.last_tick).min(8) };
    rt.last_tick = pf.ticks.max(1);
    let want = target_pose(pf, &cfg);
    for _ in 0..steps {
        let p = &mut rt.pose;
        let a = 0.28;
        p.torso = p.torso.slerp(want.torso, a);
        p.head = p.head.slerp(want.head, a);
        for i in 0..2 {
            p.arm[i] = p.arm[i].slerp(want.arm[i], a);
            p.leg[i] = p.leg[i].slerp(want.leg[i], a);
        }
        p.spin = if want.direct { want.spin } else { p.spin.slerp(want.spin, 0.3) };
        p.lift += (want.lift - p.lift) * 0.3;
        p.bob += (want.bob - p.bob) * 0.5;
        // squash and stretch: a spring toward the crouch target
        let acc = -420.0 * (rt.sq - want.crouch) - 15.0 * rt.sq_v;
        rt.sq_v += acc * TICK;
        rt.sq = (rt.sq + rt.sq_v * TICK).clamp(-0.32, 0.28);
    }
    let pose = rt.pose;
    let sq = rt.sq;
    let s = rt.scale;
    let mut chain = [Transform::IDENTITY; 4];
    for (hp, mut tf) in &mut parts {
        match hp.kind {
            Part::Root => {
                tf.scale = Vec3::new(1.0 - sq * 0.45, 1.0 + sq, 1.0 - sq * 0.45) * s;
                chain[0] = *tf;
            }
            Part::Spin => {
                tf.rotation = pose.spin;
                chain[1] = *tf;
            }
            Part::Body => {
                tf.translation = hp.base + Vec3::Y * (pose.bob + pose.lift);
                chain[2] = *tf;
            }
            Part::Torso => {
                tf.rotation = pose.torso;
                chain[3] = *tf;
            }
            Part::Head => tf.rotation = pose.head,
            Part::ArmL => tf.rotation = pose.arm[0],
            Part::ArmR => tf.rotation = pose.arm[1],
            Part::LegL => tf.rotation = pose.leg[0],
            Part::LegR => tf.rotation = pose.leg[1],
        }
    }
    *vis = if pf.iframes > 0.0 && pf.st != St::Dead && (pf.ticks / 4) % 2 == 0 { Visibility::Hidden } else { Visibility::Inherited };
    // ---- scarf tails: verlet chains pinned at the neck, kept off the coat and the ground ----
    let torso = chain.iter().fold(*ptf, |acc, t| acc.mul_transform(*t));
    let to_local = |p: Vec3| (torso.rotation.inverse() * (p - torso.translation)) / torso.scale;
    let to_world = |l: Vec3| torso.translation + torso.rotation * (l * torso.scale);
    let (n, seg) = (rt.cfg.scarf_segments.max(2), rt.cfg.scarf_seg_m * s);
    let (damp, grav) = (rt.cfg.scarf_damping, rt.cfg.scarf_gravity);
    let feet_y = ptf.translation.y;
    for k in 0..2 {
        let anchor = to_world(ANCHORS[k]);
        if rt.tails[k].len() != n + 1 || (rt.tails[k][0] - anchor).length() > 2.0 {
            rt.tails[k] = (0..=n).map(|i| anchor - Vec3::Y * seg * i as f32).collect();
            rt.prev[k] = rt.tails[k].clone();
        }
        for _ in 0..steps {
            let HeroRt { tails, prev, .. } = &mut *rt;
            let (pts, old) = (&mut tails[k], &mut prev[k]);
            pts[0] = anchor;
            for i in 1..=n {
                let v = (pts[i] - old[i]) * damp;
                old[i] = pts[i];
                pts[i] += v - Vec3::Y * grav * TICK * TICK;
            }
            for _ in 0..5 {
                for i in 0..n {
                    let d = pts[i + 1] - pts[i];
                    let l = d.length().max(1e-5);
                    let fix = d * ((l - seg) / l);
                    if i == 0 {
                        pts[1] -= fix;
                    } else {
                        pts[i] += fix * 0.5;
                        pts[i + 1] -= fix * 0.5;
                    }
                }
                for p in pts.iter_mut().skip(1) {
                    let mut l = to_local(*p);
                    if l.y > -0.06 && l.y < 0.42 {
                        let r = 0.158 - 0.053 * (l.y / 0.33).clamp(0.0, 1.0) + 0.02;
                        let d = Vec2::new(l.x, l.z);
                        if d.length() < r {
                            let dir = if d.length() > 1e-4 { d.normalize() } else { Vec2::new(0.0, -1.0) };
                            l.x = dir.x * r;
                            l.z = dir.y * r;
                            *p = to_world(l);
                        }
                    }
                    p.y = p.y.max(feet_y + 0.015);
                }
            }
        }
    }
    let right = torso.rotation * Vec3::X;
    for (sg, mut tf) in &mut segs {
        let pts = &rt.tails[sg.tail];
        if sg.i + 1 >= pts.len() {
            continue;
        }
        let (a, b) = (pts[sg.i], pts[sg.i + 1]);
        let y = (a - b).normalize_or(Vec3::Y);
        let x = (right - y * right.dot(y)).normalize_or(Vec3::X);
        tf.translation = (a + b) * 0.5;
        tf.rotation = Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y)));
        tf.scale = Vec3::new(s, (a - b).length() / rt.cfg.scarf_seg_m.max(1e-3), s);
    }
}

/// Felt dust puffs on hard landings and ground-pound impacts (stepped on the controller's ticks).
pub fn puffs(
    mut commands: Commands,
    assets: Option<Res<PuffAssets>>,
    mut ev: MessageReader<PfEvent>,
    pq: Query<&Platformer>,
    mut q: Query<(Entity, &mut Puff, &mut Transform)>,
    mut last: Local<u64>,
) {
    let (Some(a), Ok(pf)) = (assets, pq.single()) else { return };
    for e in ev.read() {
        let (pos, big) = match e {
            PfEvent::Landed { impact, pos } if *impact >= a.min_impact => (*pos, (*impact / 20.0).min(1.0)),
            PfEvent::GroundPoundImpact { pos } => (*pos, 1.4),
            _ => continue,
        };
        let n = a.count + (big * 4.0) as usize;
        for i in 0..n {
            let ang = i as f32 / n as f32 * TAU + 0.37 * (i % 3) as f32;
            let d = Vec3::new(ang.cos(), 0.0, ang.sin());
            let sp = 1.3 + 1.4 * big + 0.35 * ((i * 7) % 3) as f32;
            let size = 0.045 + 0.02 * ((i * 5) % 3) as f32;
            commands.spawn((
                Mesh3d(a.mesh.clone()),
                MeshMaterial3d(a.mat.clone()),
                Transform::from_translation(pos + d * 0.16 + Vec3::Y * 0.04).with_scale(Vec3::splat(size)),
                Puff { vel: d * sp + Vec3::Y * (0.5 + 0.4 * big), life: 0.5, max: 0.5, size },
            ));
        }
    }
    let steps = pf.ticks.saturating_sub(*last).min(8) as usize;
    *last = pf.ticks;
    for (e, mut p, mut tf) in &mut q {
        for _ in 0..steps {
            p.life -= TICK;
            tf.translation += p.vel * TICK;
            p.vel *= 0.9;
            p.vel.y -= 1.5 * TICK;
        }
        if p.life <= 0.0 {
            commands.entity(e).despawn();
            continue;
        }
        let f = 1.0 - p.life / p.max;
        tf.scale = Vec3::splat(p.size * (1.0 + 1.6 * f) * (1.0 - f * f).max(0.0));
    }
}
