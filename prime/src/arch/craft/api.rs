//! The craft API (docs/AGENT_API.md "craft"): craft.kinds, craft.piece, craft.sheet, craft.clear
//! and craft.perf, plus the spawn (every body's levels as children crossfaded by VisibilityRange,
//! springs on the chains), the neutral studio (maps/craft_studio: a grey floor board and a soft
//! 3-point light) and the close-up sheet (0.3, 1 and 5 m from the focus, a 3/4 view, the target
//! crop and an info cell with tris and switch distance per LOD, drawn with a 3 x 5 pixel font).
use super::bake::{self, Level};
use super::mat::{self, CraftMaterial};
use super::{class, geo, Brush, CMesh, ChainState, Spec, Springs};
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use image::{imageops, Rgba, RgbaImage};
use serde_json::{json, Value};

pub type Fail = (i64, String, String);
pub const HINT: &str = "{\"kind\": \"felt_sheet\", \"params\": {\"w\": 2.4, \"h\": 3.2}, \"decay\": 0.6, \"seed\": 1, \"pos\": [10, 2, 10], \"rot\": 30}; craft.kinds lists the kinds";
/// The studio's origin on the platform map's slab (maps/craft_studio; the cube stands at 24, 24).
pub const STUDIO: Vec3 = Vec3::new(14.0, 2.0, 14.0);
const FLOOR: f32 = 0.012;

pub enum Reply {
    Done(Value),
    Sheet(SheetJob),
}

/// A close-up sheet for serve.rs to shoot (`cells`) and compose (`compose`).
pub struct SheetJob {
    pub cells: Vec<SheetCam>,
    pub path: String,
    pub lines: Vec<String>,
    pub target: Option<(String, [u32; 4])>,
    pub size: (u32, u32),
}

pub struct SheetCam {
    pub name: String,
    pub path: String,
    pub eye: Vec3,
    pub target: Vec3,
}

/// A spawned craft piece (the root: its bodies and their LOD meshes are children).
#[derive(Component)]
pub struct CraftPiece {
    pub id: u32,
    pub kind: String,
    pub sheet: bool,
    /// the share key of its plan (`Spec::shared` hashed)
    pub key: u64,
}

#[derive(Component)]
pub struct CraftStudio;

#[derive(Resource, Default)]
struct NextId(u32);

/// craft.perf frame times (ms) while recording.
#[derive(Resource, Default)]
pub struct Perf {
    pub ms: Vec<f32>,
    last: Option<std::time::Instant>,
}

/// Frame times by the wall clock: a serve or capture run steps `Time<Real>` by a fixed manual
/// duration (shots.rs's capture clock), so its delta reads exactly 1/60 s whatever a frame took.
pub fn perf_tick(mut p: ResMut<Perf>) {
    let now = std::time::Instant::now();
    if let Some(t) = p.last.replace(now) {
        if p.ms.len() < 200_000 {
            p.ms.push((now - t).as_secs_f32() * 1000.0);
        }
    }
}

fn bad(e: String) -> Fail {
    (-32602, e, HINT.to_string())
}

fn v3(v: Vec3) -> Value {
    let r = |x: f32| (x * 1000.0).round() / 1000.0;
    json!([r(v.x), r(v.y), r(v.z)])
}

fn vec3_of(p: &Value, k: &str) -> Option<Vec3> {
    let a = p.get(k)?.as_array()?;
    let f = |i: usize| a.get(i).and_then(|v| v.as_f64()).map(|v| v as f32).filter(|v| v.is_finite() && v.abs() < 1e7);
    Some(Vec3::new(f(0)?, f(1)?, f(2)?))
}

/// `rot`: yaw degrees, or [pitch, yaw, roll] degrees.
fn rot_of(p: &Value) -> Quat {
    match p.get("rot") {
        Some(Value::Number(n)) => Quat::from_rotation_y((n.as_f64().unwrap_or(0.0) as f32).to_radians()),
        Some(Value::Array(_)) => {
            let e = vec3_of(p, "rot").unwrap_or(Vec3::ZERO);
            Quat::from_euler(EulerRot::YXZ, e.y.to_radians(), e.x.to_radians(), e.z.to_radians())
        }
        _ => Quat::IDENTITY,
    }
}

pub fn start(world: &mut World, m: &str, p: &Value) -> Result<Reply, Fail> {
    if !super::enabled() {
        return Err((-32004, "craft is off in this boot".into(), "start the exe with --craft (or WP_CRAFT=1, or --world maps/craft_studio)".into()));
    }
    match m {
        "craft.kinds" => Ok(Reply::Done(kinds_json())),
        "craft.piece" => {
            let spec = Spec::from_json(p).map_err(bad)?;
            let tf = Transform::from_translation(vec3_of(p, "pos").unwrap_or(Vec3::ZERO)).with_rotation(rot_of(p));
            spawn(world, &spec, tf, false).map(Reply::Done).map_err(bad)
        }
        "craft.sheet" => sheet_job(world, p).map(Reply::Sheet),
        "craft.clear" | "craft.piece.clear" => Ok(Reply::Done(clear(world, false, p.get("studio").and_then(|v| v.as_bool()).unwrap_or(false)))),
        "craft.perf" => Ok(Reply::Done(perf(world, p))),
        "craft.census" => Ok(Reply::Done(census(world))),
        _ => Err((-32601, format!("no method {m}"), "craft.kinds, craft.piece, craft.sheet, craft.clear, craft.perf, craft.census (docs/AGENT_API.md)".into())),
    }
}

fn kinds_json() -> Value {
    let k: Vec<Value> = super::kinds().iter().map(|k| json!({"kind": k.name, "family": k.family, "about": k.about, "params": k.params})).collect();
    json!({"kinds": k, "classes": class::NAMES, "lod": {"details": super::DETAILS, "max_px": crate::arch::lod::MAX_PX, "px_per_rad": crate::arch::lod::PX_PER_RAD}})
}

fn mesh_of(l: &Level, off: Vec3) -> Mesh {
    let n = l.m.pos.len();
    let uv1: Vec<[f32; 2]> = if l.uv1.len() == n { l.uv1.iter().map(|u| [u.x, u.y]).collect() } else { vec![[0.0, 0.0]; n] };
    let mut me = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, l.m.pos.iter().map(|p| (*p - off).to_array()).collect::<Vec<[f32; 3]>>())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, l.m.nrm.iter().map(|p| p.to_array()).collect::<Vec<[f32; 3]>>())
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, l.m.col.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, l.m.uv.iter().map(|u| [u.x, u.y]).collect::<Vec<[f32; 2]>>())
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, uv1);
    if l.tan.len() == n {
        me.insert_attribute(Mesh::ATTRIBUTE_TANGENT, l.tan.clone());
    }
    me.with_inserted_indices(Indices::U32(l.m.idx.clone()))
}

/// Bytes an image of `n` rgba8 bytes takes with its mips.
fn img_bytes(n: usize) -> u64 {
    (n as u64 * 4).div_ceil(3)
}

/// GPU bytes of a level's mesh (positions, normals, colours, two uvs, tangents, u32 indices).
fn mesh_bytes(l: &Level) -> u64 {
    (l.m.pos.len() * (12 + 12 + 16 + 8 + 8) + l.tan.len() * 16 + l.m.idx.len() * 4) as u64
}

/// The level's material: its bakes as images (3 mips, render world only: nothing reads them
/// back), an impostor's albedo with coverage. Returns the handle and the image bytes.
fn level_material(world: &mut World, tex: &mat::CraftTex, l: &Level, decay: f32) -> (Handle<CraftMaterial>, u64) {
    let mut bytes = 0u64;
    let m = l.maps.as_ref().map(|mp| {
        let mut images = world.resource_mut::<Assets<Image>>();
        let mut up = |d: &[u8], srgb: bool| {
            bytes += img_bytes(d.len());
            let mut im = mat::image2d(mp.w, mp.h, d, srgb, 3);
            im.asset_usage = RenderAssetUsages::RENDER_WORLD;
            images.add(im)
        };
        let n = up(&mp.nrm, false);
        let a = up(&mp.aux, false);
        let al = (!mp.alb.is_empty()).then(|| up(&mp.alb, true));
        (n, a, al)
    });
    let material = match m {
        Some((n, a, al)) => mat::material(tex, decay, Some((n, a)), al),
        None => mat::material(tex, decay, None, None),
    };
    (world.resource_mut::<Assets<CraftMaterial>>().add(material), bytes)
}

type Range = bevy::camera::visibility::VisibilityRange;

/// One set of builder inputs made ready to place: per body its levels' GPU handles (shared by
/// every instance with the same inputs) and ranges, the instanced fuzz, the chains' rest shapes
/// and the reply. The handles live as long as the plan.
struct Plan {
    kind: String,
    bodies: Vec<PBody>,
    fuzz: Option<(Handle<Mesh>, Handle<CraftMaterial>, Vec<(Vec3, Quat, f32)>, Range)>,
    chains: Vec<(Vec<Vec3>, usize, f32, f32, f32)>,
    info: Value,
    img: u64,
    mesh: u64,
}

struct PBody {
    origin: Vec3,
    seg: Option<(usize, usize)>,
    levels: Vec<(Handle<Mesh>, Handle<CraftMaterial>, Vec3, Range)>,
}

/// Plans by share key (`Spec::shared` hashed); `WP_CRAFT_SHARE=0` keys them per instance. A plan
/// no live piece uses goes at the first spawn a frame later (a re-sync that despawns and respawns
/// the same pieces in one frame keeps its handles) or at craft.clear. Inserted on first use.
#[derive(Resource, Default)]
struct Shared {
    plans: std::collections::HashMap<u64, (std::sync::Arc<Plan>, Option<u32>)>,
    hits: u32,
    builds: u32,
}

fn evict(world: &mut World, now: bool) {
    let live: std::collections::HashSet<u64> = world.query::<&CraftPiece>().iter(world).map(|c| c.key).collect();
    let frame = world.get_resource::<bevy::diagnostic::FrameCount>().map_or(0, |f| f.0);
    let Some(mut sh) = world.get_resource_mut::<Shared>() else { return };
    sh.plans.retain(|k, (_, orphan)| {
        if live.contains(k) {
            *orphan = None;
            return true;
        }
        if now {
            return false;
        }
        match orphan {
            None => {
                *orphan = Some(frame);
                true
            }
            Some(f) => frame <= *f + 1,
        }
    });
}

/// Builds (bake::lods) and uploads a plan, or takes the shared one.
fn prepare(world: &mut World, spec: &Spec, key: u64) -> Result<(std::sync::Arc<Plan>, bool), String> {
    if let Some(p) = world.get_resource::<Shared>().and_then(|s| s.plans.get(&key)).map(|(p, _)| p.clone()) {
        world.resource_mut::<Shared>().hits += 1;
        return Ok((p, true));
    }
    let set = bake::lods(spec)?;
    // the census: the registry sets this piece's parts use load before its materials are made
    let mut gids = Vec::new();
    for body in &set.bodies {
        for lv in &body.levels {
            mat::census(&lv.m.col, &mut gids);
        }
    }
    if let Some(fz) = set.built.fuzz.as_ref() {
        mat::census(&fz.mesh.col, &mut gids);
    }
    let tex = mat::need(world, &gids);
    let (mut img, mut mbytes) = (0u64, 0u64);
    let mut tris = vec![0usize; 5];
    let mut lods: Vec<Value> = Vec::new();
    let mut bodies = Vec::new();
    for body in &set.bodies {
        let origin = body.seg.map_or(Vec3::ZERO, |(c, s)| set.built.chains[c].nodes[s]);
        let ranges = crate::arch::lod::ranges_n(&body.switch, body.end);
        let ctr = (body.lo + body.hi) * 0.5 - origin;
        let mut levels = Vec::new();
        for (k, (lv, r)) in body.levels.iter().zip(ranges).enumerate() {
            tris[k.min(4)] += lv.m.tris();
            if body.seg.is_none() {
                // where the level draws (ranges_n pushes shared switches apart): crossfade middles
                let mid = |x: &std::ops::Range<f32>| 0.5 * (x.start + x.end);
                let from = if k == 0 { 0.0 } else { (mid(&r.start_margin) * 10.0).round() / 10.0 };
                let to = if k + 1 == body.levels.len() { r.end_margin.start } else { mid(&r.end_margin) };
                let imp = lv.maps.as_ref().is_some_and(|m| !m.alb.is_empty());
                lods.push(json!({"lod": if imp { "impostor".to_string() } else { k.to_string() }, "tris": lv.m.tris(), "from_m": from, "to_m": (to * 10.0).round() / 10.0,
                    "err_mm": (lv.err * 1e4).round() / 10.0, "bake": lv.maps.as_ref().map(|m| json!([m.w, m.h]))}));
            }
            mbytes += mesh_bytes(lv);
            let mh = world.resource_mut::<Assets<Mesh>>().add(mesh_of(lv, origin + ctr));
            let (mt, ib) = level_material(world, &tex, lv, spec.decay);
            img += ib;
            levels.push((mh, mt, ctr, r));
        }
        bodies.push(PBody { origin, seg: body.seg, levels });
    }
    // instanced micro detail (fibre tufts): one mesh at many places, drawn near the camera only;
    // fibres light nearly unoccluded (thin, light goes through); `fuzz_debug` paints them magenta
    let mut fuzz_info = Value::Null;
    let mut fuzz = None;
    if let Some(fz) = set.built.fuzz.as_ref().filter(|f| !f.at.is_empty() && !f.mesh.idx.is_empty()) {
        let mut fm = fz.mesh.clone();
        let dbg = spec.params.get("fuzz_debug").and_then(|v| v.as_bool()).unwrap_or(false);
        for c in &mut fm.col {
            c[3] = c[3].floor() + 0.93 * 0.999;
            if dbg {
                (c[0], c[1], c[2]) = (1.0, 0.0, 0.8);
            }
        }
        let lv = bake::Level { m: fm, uv1: Vec::new(), tan: Vec::new(), maps: None, err: 0.0 };
        mbytes += mesh_bytes(&lv);
        let mh = world.resource_mut::<Assets<Mesh>>().add(mesh_of(&lv, Vec3::ZERO));
        let (mt, _) = level_material(world, &tex, &lv, spec.decay);
        fuzz = Some((mh, mt, fz.at.clone(), crate::arch::lod::near_range(fz.range)));
        fuzz_info = json!({"instances": fz.at.len(), "tris_each": fz.mesh.tris(), "range_m": fz.range, "debug": dbg});
    }
    let chains = set.built.chains.iter().map(|c| (c.nodes.clone(), c.segs.len(), c.stiff, c.damp, c.wind)).collect();
    let (lo, hi) = set.bodies.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(a, b), x| (a.min(x.lo), b.max(x.hi)));
    let focus: Vec<Value> = set.built.focus.iter().map(|(p, n)| json!({"pos": v3(*p), "nrm": v3(*n)})).collect();
    let info = json!({"kind": spec.kind, "seed": spec.seed, "decay": spec.decay, "build_ms": set.ms.round(), "cached": set.cached,
        "tris": tris.iter().take_while(|t| **t > 0).collect::<Vec<_>>(), "lods": lods, "bodies": set.bodies.len(), "chains": set.built.chains.len(),
        "bounds": [v3(lo), v3(hi)], "focus": focus, "note": set.built.note, "fuzz": fuzz_info, "textures": format!("parts {} | {}", mat::names(&gids), tex.source),
        "gpu_mb": ((img + mbytes) as f64 / 1048576.0 * 10.0).round() / 10.0});
    let plan = std::sync::Arc::new(Plan { kind: spec.kind.clone(), bodies, fuzz, chains, info, img, mesh: mbytes });
    let mut sh = world.resource_mut::<Shared>();
    sh.builds += 1;
    sh.plans.insert(key, (plan.clone(), None));
    Ok((plan, false))
}

/// Spawns a piece at `tf`: one entity per body (the static mesh, each chain segment), its levels
/// as children with their visibility ranges, on the plan its shared inputs key. Returns the info
/// (tris, switches, bakes, focus; `shared` when the plan was already up).
pub fn spawn(world: &mut World, spec: &Spec, tf: Transform, sheet: bool) -> Result<Value, String> {
    let spec = &spec.shared();
    world.get_resource_or_insert_with(Shared::default);
    evict(world, false);
    let id = {
        let mut n = world.get_resource_or_insert_with(NextId::default);
        n.0 += 1;
        n.0
    };
    let key = if super::share_on() { spec.hash() } else { spec.hash() ^ ((id as u64) << 40) ^ 0x5EED };
    let (plan, hit) = prepare(world, spec, key)?;
    let root = world.spawn((tf, Visibility::default(), CraftPiece { id, kind: spec.kind.clone(), sheet, key }, Name::new(format!("Craft {} {id}", spec.kind)))).id();
    let mut segs: Vec<Vec<Entity>> = plan.chains.iter().map(|c| vec![Entity::PLACEHOLDER; c.1]).collect();
    for b in &plan.bodies {
        let be = world.spawn((Transform::from_translation(b.origin), Visibility::default(), ChildOf(root))).id();
        if let Some((c, s)) = b.seg {
            segs[c][s] = be;
        }
        for (mh, mt, ctr, r) in &b.levels {
            world.spawn((Mesh3d(mh.clone()), MeshMaterial3d(mt.clone()), Transform::from_translation(*ctr), r.clone(), ChildOf(be)));
        }
    }
    if let Some((mh, mt, at, r)) = &plan.fuzz {
        let fe = world.spawn((Transform::default(), Visibility::default(), ChildOf(root))).id();
        for (p, q, sc) in at {
            world.spawn((Mesh3d(mh.clone()), MeshMaterial3d(mt.clone()), Transform { translation: *p, rotation: *q, scale: Vec3::splat(*sc) }, r.clone(), ChildOf(fe)));
        }
    }
    if !plan.chains.is_empty() {
        let st: Vec<ChainState> = plan
            .chains
            .iter()
            .zip(segs)
            .enumerate()
            .map(|(i, ((rest, _, stiff, damp, wind), e))| ChainState { rest: rest.clone(), cur: rest.clone(), vel: vec![Vec3::ZERO; rest.len()], segs: e, stiff: *stiff, damp: *damp, wind: *wind, phase: i as f32 * 1.7 + id as f32 * 0.37 })
            .collect();
        world.entity_mut(root).insert(Springs(st));
    }
    let mut info = plan.info.clone();
    info["id"] = json!(id);
    info["shared"] = json!(hit);
    Ok(info)
}

/// craft.census: asset counts and the craft plans' GPU bytes (images, meshes) by kind, live
/// pieces against plans (what sharing saves).
fn census(world: &mut World) -> Value {
    let meshes = world.get_resource::<Assets<Mesh>>().map_or(0, |a| a.len());
    let images = world.get_resource::<Assets<Image>>().map_or(0, |a| a.len());
    let mut per: std::collections::BTreeMap<String, (u32, u32, u64, u64)> = Default::default();
    for c in world.query::<&CraftPiece>().iter(world) {
        per.entry(c.kind.clone()).or_default().0 += 1;
    }
    let mb = |b: u64| (b as f64 / 1048576.0 * 10.0).round() / 10.0;
    let (mut ti, mut tm, mut nlv) = (0u64, 0u64, 0usize);
    let (np, hits, builds) = match world.get_resource::<Shared>() {
        Some(s) => {
            for (p, _) in s.plans.values() {
                let e = per.entry(p.kind.clone()).or_default();
                e.1 += 1;
                e.2 += p.img;
                e.3 += p.mesh;
                ti += p.img;
                tm += p.mesh;
                nlv += p.bodies.iter().map(|b| b.levels.len()).sum::<usize>();
            }
            (s.plans.len(), s.hits, s.builds)
        }
        None => (0, 0, 0),
    };
    let kinds: serde_json::Map<String, Value> = per.into_iter().map(|(k, (n, pl, i, m))| (k, json!({"pieces": n, "plans": pl, "img_mb": mb(i), "mesh_mb": mb(m)}))).collect();
    json!({"assets": {"images": images, "meshes": meshes}, "share": super::share_on(), "plans": np, "hits": hits, "builds": builds, "level_meshes": nlv,
        "craft_img_mb": mb(ti), "craft_mesh_mb": mb(tm), "kinds": kinds})
}

/// The studio floor and lights (once).
fn studio(world: &mut World) -> Vec3 {
    let mut q = world.query_filtered::<Entity, With<CraftStudio>>();
    if q.iter(world).next().is_some() {
        return STUDIO;
    }
    let tex = mat::ensure(world);
    let mut m = CMesh::default();
    geo::slab(&mut m, &Brush::new(class::NEUTRAL, [0.34, 0.34, 0.33]), Vec3::new(-9.0, -FLOOR, -9.0), Vec3::new(9.0, 0.0, 9.0));
    let lv = Level { m, uv1: Vec::new(), tan: Vec::new(), maps: None, err: 0.0 };
    let mh = world.resource_mut::<Assets<Mesh>>().add(mesh_of(&lv, Vec3::ZERO));
    let mt = world.resource_mut::<Assets<CraftMaterial>>().add(mat::material(&tex, 0.0, None, None));
    world.spawn((Mesh3d(mh), MeshMaterial3d(mt), Transform::from_translation(STUDIO + Vec3::Y * FLOOR), CraftStudio, Name::new("Craft studio floor")));
    // key (front left, shadows), fill (front right), rim (behind)
    for (p, lm, sh) in [(Vec3::new(-3.5, 4.5, 5.0), 9.0e6, true), (Vec3::new(5.0, 2.2, 4.0), 3.0e6, false), (Vec3::new(1.0, 5.5, -6.0), 6.0e6, false)] {
        world.spawn((
            PointLight { color: Color::srgb(1.0, 0.97, 0.92), intensity: lm, range: 45.0, radius: 0.8, shadow_maps_enabled: sh, ..default() },
            Transform::from_translation(STUDIO + p),
            CraftStudio,
        ));
    }
    STUDIO
}

/// Removes craft pieces (all, or only sheet ones) and, with `studio_too`, the studio.
pub fn clear(world: &mut World, sheet_only: bool, studio_too: bool) -> Value {
    let mut q = world.query::<(Entity, &CraftPiece)>();
    let v: Vec<(Entity, Value)> = q.iter(world).filter(|(_, c)| !sheet_only || c.sheet).map(|(e, c)| (e, json!({"id": c.id, "kind": c.kind}))).collect();
    let n: Vec<Value> = v.iter().map(|(_, j)| j.clone()).collect();
    for (e, _) in v {
        let _ = world.despawn(e);
    }
    let mut ns = 0;
    if studio_too {
        let mut q = world.query_filtered::<Entity, With<CraftStudio>>();
        let s: Vec<Entity> = q.iter(world).collect();
        ns = s.len();
        for e in s {
            let _ = world.despawn(e);
        }
    }
    evict(world, true);
    json!({"removed": n, "studio_removed": ns})
}

fn perf(world: &mut World, p: &Value) -> Value {
    if p.get("start").and_then(|v| v.as_bool()).unwrap_or(false) {
        world.insert_resource(Perf::default());
        // a perf run draws flat out (the sheet runs hidden, where winit would idle at 60 Hz)
        world.insert_resource(bevy::winit::WinitSettings { focused_mode: bevy::winit::UpdateMode::Continuous, unfocused_mode: bevy::winit::UpdateMode::Continuous });
        return json!({"recording": true});
    }
    let Some(pf) = world.remove_resource::<Perf>() else { return json!({"error": "call craft.perf {\"start\": true} first"}) };
    let mut v = pf.ms;
    if v.len() > 3 {
        v.drain(..2);
    }
    if v.is_empty() {
        return json!({"frames": 0});
    }
    let mean = v.iter().sum::<f32>() / v.len() as f32;
    let mut s = v.clone();
    s.sort_by(|a, b| a.total_cmp(b));
    let pct = |q: f32| s[((s.len() - 1) as f32 * q) as usize];
    let r = |x: f32| (x * 100.0).round() / 100.0;
    json!({"frames": v.len(), "fps": r(1000.0 / mean), "mean_ms": r(mean), "p50_ms": r(pct(0.5)), "p99_ms": r(pct(0.99)), "max_ms": r(s[s.len() - 1])})
}

fn sheet_job(world: &mut World, p: &Value) -> Result<SheetJob, Fail> {
    let spec = Spec::from_json(p).map_err(bad)?;
    let o = studio(world) + Vec3::Y * FLOOR;
    clear(world, true, false);
    let rot = rot_of(p);
    let tf = Transform::from_translation(o).with_rotation(rot);
    let info = spawn(world, &spec, tf, true).map_err(bad)?;
    let get = |v: &Value| Vec3::new(v[0].as_f64().unwrap_or(0.0) as f32, v[1].as_f64().unwrap_or(0.0) as f32, v[2].as_f64().unwrap_or(0.0) as f32);
    let (lo, hi) = (tf.transform_point(get(&info["bounds"][0])), tf.transform_point(get(&info["bounds"][1])));
    let fi = p.get("focus").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
    let f = &info["focus"][fi.min(info["focus"].as_array().map_or(1, |a| a.len().max(1)) - 1)];
    let (fp, fnr) = if f.is_null() { ((lo + hi) * 0.5, rot * Vec3::Z) } else { (tf.transform_point(get(&f["pos"])), rot * get(&f["nrm"])) };
    let path = p.get("path").and_then(|v| v.as_str()).map(String::from).unwrap_or_else(|| format!("scripts/out/craft_{}_d{:03}.png", spec.kind, (spec.decay * 100.0).round() as i32));
    let dir = format!("{}_cells", path.trim_end_matches(".png"));
    let cells = cams(lo, hi, fp, fnr, rot)
        .into_iter()
        .enumerate()
        .map(|(i, (name, eye, target))| SheetCam { name: name.to_string(), path: format!("{dir}/{i:02}_{name}.png"), eye, target })
        .collect();
    let target = p.get("target").and_then(|v| v.as_str()).map(|t| {
        let c = p.get("crop").and_then(|v| v.as_array()).map(|a| [0, 1, 2, 3].map(|i| a.get(i).and_then(|x| x.as_u64()).unwrap_or(0) as u32)).unwrap_or([0; 4]);
        (t.to_string(), c)
    });
    Ok(SheetJob { cells, path, lines: lines(&info), target, size: (1280, 720) })
}

/// 0.3, 1 and 5 m from the focus along its normal (tilted a little for depth), and a 3/4 view.
pub fn cams(lo: Vec3, hi: Vec3, focus: Vec3, n: Vec3, rot: Quat) -> Vec<(&'static str, Vec3, Vec3)> {
    let n = n.normalize_or(Vec3::Z);
    let side = n.cross(Vec3::Y).normalize_or(Vec3::X);
    let dir = (n * 0.93 + side * 0.25 + Vec3::Y * 0.24).normalize();
    let c = (lo + hi) * 0.5;
    let q = c + (rot * Vec3::new(0.62, 0.4, 0.68)).normalize() * ((hi - lo).length() * 0.95 + 0.6);
    vec![("0.3m", focus + dir * 0.3, focus), ("1m", focus + dir, focus), ("5m", focus + dir * 5.0, focus.lerp(c, 0.7)), ("3-4 view", q, c)]
}

fn lines(info: &Value) -> Vec<String> {
    let mut l = vec![format!("{} decay {:.2} seed {}", info["kind"].as_str().unwrap_or(""), info["decay"].as_f64().unwrap_or(0.0), info["seed"])];
    for x in info["lods"].as_array().into_iter().flatten() {
        let bake = x["bake"].as_array().map(|b| format!(" bake {}x{}", b[0], b[1])).unwrap_or_default();
        let f1 = |v: &Value| v.as_f64().map(|x| format!("{x:.1}")).unwrap_or_default();
        l.push(format!("lod {} {} tris {}-{} m err {} mm{bake}", x["lod"].as_str().unwrap_or(""), x["tris"], f1(&x["from_m"]), f1(&x["to_m"]), f1(&x["err_mm"])));
    }
    l.push(format!("bodies {} chains {} build {} ms{}", info["bodies"], info["chains"], info["build_ms"], if info["cached"].as_bool() == Some(true) { " cached" } else { "" }));
    if let Some(n) = info["note"].as_str().filter(|n| !n.is_empty()) {
        l.push(n.to_string());
    }
    l.push(format!("textures {}", info["textures"].as_str().unwrap_or("")));
    l
}

const FONT: &[(char, &str)] = &[
    ('0', "111101101101111"), ('1', "010110010010111"), ('2', "111001111100111"), ('3', "111001111001111"), ('4', "101101111001001"),
    ('5', "111100111001111"), ('6', "111100111101111"), ('7', "111001001001001"), ('8', "111101111101111"), ('9', "111101111001111"),
    ('A', "010101111101101"), ('B', "110101110101110"), ('C', "011100100100011"), ('D', "110101101101110"), ('E', "111100110100111"),
    ('F', "111100110100100"), ('G', "011100101101011"), ('H', "101101111101101"), ('I', "111010010010111"), ('J', "001001001101010"),
    ('K', "101101110101101"), ('L', "100100100100111"), ('M', "101111111101101"), ('N', "110101101101101"), ('O', "010101101101010"),
    ('P', "110101110100100"), ('Q', "010101101110011"), ('R', "110101110101101"), ('S', "011100010001110"), ('T', "111010010010010"),
    ('U', "101101101101111"), ('V', "101101101101010"), ('W', "101101111111101"), ('X', "101101010101101"), ('Y', "101101010010010"),
    ('Z', "111001010100111"), ('.', "000000000000010"), (':', "000010000010000"), ('-', "000000111000000"), ('/', "001001010100100"),
    ('%', "101001010100101"), ('=', "000111000111000"), ('(', "001010010010001"), (')', "100010010010100"), ('_', "000000000000111"),
    (',', "000000000010100"), ('+', "000010111010000"), ('\'', "010010000000000"), ('[', "011010010010011"), (']', "110010010010110"),
];

fn glyph(c: char) -> u16 {
    FONT.iter().find(|(k, _)| *k == c).map(|(_, s)| s.bytes().fold(0u16, |a, b| (a << 1) | (b == b'1') as u16)).unwrap_or(0)
}

/// Text on a black box at (x, y), `sc` pixels a font pixel.
pub fn text(img: &mut RgbaImage, x: u32, y: u32, s: &str, sc: u32, col: [u8; 4]) {
    let (w, h) = (s.chars().count() as u32 * 4 * sc + sc, 7 * sc);
    for yy in y..(y + h).min(img.height()) {
        for xx in x..(x + w).min(img.width()) {
            img.put_pixel(xx, yy, Rgba([0, 0, 0, 255]));
        }
    }
    for (k, ch) in s.chars().enumerate() {
        let g = glyph(ch.to_ascii_uppercase());
        for row in 0..5u32 {
            for cl in 0..3u32 {
                if (g >> (14 - (row * 3 + cl))) & 1 == 1 {
                    for dy in 0..sc {
                        for dx in 0..sc {
                            let (px, py) = (x + sc + (k as u32 * 4 + cl) * sc + dx, y + sc + row * sc + dy);
                            if px < img.width() && py < img.height() {
                                img.put_pixel(px, py, Rgba(col));
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The sheet: the shot cells, the target crop and the info cell, 3 columns of 960 x 540.
pub fn compose(files: &[String], path: &str, lines: &[String], target: Option<&(String, [u32; 4])>) -> Result<(u32, u32), String> {
    let (cw, ch) = (960u32, 540u32);
    let mut cells: Vec<(RgbaImage, String)> = Vec::new();
    for f in files {
        let im = image::open(f).map_err(|e| format!("{f}: {e}"))?.to_rgba8();
        let name = std::path::Path::new(f).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let label = name.split_once('_').map(|(_, b)| b.to_string()).unwrap_or(name);
        cells.push((imageops::resize(&im, cw, ch, imageops::FilterType::Triangle), label));
    }
    if let Some((t, c)) = target {
        let im = image::open(t).map_err(|e| format!("{t}: {e}"))?.to_rgba8();
        let (iw, ih) = im.dimensions();
        let (x, y) = (c[0].min(iw - 1), c[1].min(ih - 1));
        let (w, h) = (if c[2] == 0 { iw - x } else { c[2].min(iw - x) }, if c[3] == 0 { ih - y } else { c[3].min(ih - y) });
        let sub = imageops::crop_imm(&im, x, y, w, h).to_image();
        let s = (cw as f32 / w as f32).min(ch as f32 / h as f32);
        let (rw, rh) = (((w as f32 * s) as u32).clamp(1, cw), ((h as f32 * s) as u32).clamp(1, ch));
        let small = imageops::resize(&sub, rw, rh, imageops::FilterType::Triangle);
        let mut cell = RgbaImage::from_pixel(cw, ch, Rgba([20, 20, 20, 255]));
        imageops::overlay(&mut cell, &small, ((cw - rw) / 2) as i64, ((ch - rh) / 2) as i64);
        let stem = std::path::Path::new(t).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        cells.push((cell, format!("target {}", stem.split('_').next().unwrap_or(""))));
    }
    let mut info = RgbaImage::from_pixel(cw, ch, Rgba([16, 16, 18, 255]));
    for (i, l) in lines.iter().enumerate() {
        text(&mut info, 12, 14 + i as u32 * 27, l, 3, [235, 235, 225, 255]);
    }
    cells.push((info, String::new()));
    let cols = 3u32;
    let rows = (cells.len() as u32).div_ceil(cols);
    let mut out = RgbaImage::from_pixel(cols * cw, rows * ch, Rgba([0, 0, 0, 255]));
    for (k, (im, label)) in cells.iter().enumerate() {
        let (x, y) = ((k as u32 % cols) * cw, (k as u32 / cols) * ch);
        imageops::overlay(&mut out, im, x as i64, y as i64);
        if !label.is_empty() {
            text(&mut out, x + 8, y + 8, label, 4, [255, 255, 255, 255]);
        }
    }
    if let Some(d) = std::path::Path::new(path).parent() {
        let _ = std::fs::create_dir_all(d);
    }
    out.save(path).map_err(|e| e.to_string())?;
    Ok((out.width(), out.height()))
}
