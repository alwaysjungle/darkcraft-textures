//! Playback (docs/ANIMATION_KIT.md "play"): a baked clip on a spawned rig with inertialized transitions (the old
//! pose's offset decays over N frames, so a switch never pops), root motion, frame-exact events, and hot reload
//! (the beats file is re-baked when it changes on disk, then blended in). Inert: nothing runs until anim.play
//! spawns a rig.
use super::beats::{self, Baked};
use super::rig::{Pose, Rig};
use bevy::prelude::*;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

pub struct AnimPlugin;

impl Plugin for AnimPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (attach, bind, tick, follow).chain());
        // the Motion Draft panel (F11): Kimodo drafts in the background, judged on our rig (docs/DRAFT.md)
        app.add_plugins(super::draft_ui::DraftUiPlugin);
    }
}

/// Events fired by playing clips, oldest first (`anim.play {"events": true}` drains them). A static, not a
/// resource: a resource is an entity here, and an extra startup entity moves K1's near-camera shading
pub static EVENTS: std::sync::Mutex<Vec<Value>> = std::sync::Mutex::new(Vec::new());

/// The figures' clock (`anim.clock`): (on manual?, seconds still to be given out, seconds given out on manual
/// in all). On manual the figures move only when a step says so, by exactly that much, so every frame of a
/// recording is as long as the one before
static CLOCK: std::sync::Mutex<(bool, f32, f64)> = std::sync::Mutex::new((false, 0.0, 0.0));

/// `anim.clock`: `{manual: bool}` switches the figures between real time and steps; `{step: seconds}` moves
/// every figure on by exactly that much on the next frame (manual only); nothing = the clock as it stands
pub fn clock(p: &Value) -> Result<Value, String> {
    let mut c = CLOCK.lock().map_err(|_| "the clock is locked".to_string())?;
    if let Some(m) = p.get("manual").filter(|v| !v.is_null()) {
        c.0 = m.as_bool().ok_or("manual: true or false")?;
        if !c.0 {
            c.1 = 0.0;
        }
    }
    if let Some(s) = p.get("step").filter(|v| !v.is_null()) {
        let s = s.as_f64().filter(|s| s.is_finite() && *s > 0.0 && *s <= 1.0).ok_or("step: seconds, above 0 and at most 1 (a frame of a 30-a-second recording is 1/30)")?;
        if !c.0 {
            return Err("the figures follow real time, so a step has nothing to move: (anim-clock :manual #t) first, then (anim-step 1/30)".into());
        }
        c.1 += s as f32;
    }
    Ok(json!({"clock": {"manual": c.0, "time_s": (c.2 * 1e6).round() / 1e6, "pending_s": c.1}}))
}

#[derive(Component)]
pub struct AnimRig {
    pub rig: Arc<Rig>,
    pub gltf: Handle<Gltf>,
    pub attached: bool,
    pub bones: Vec<Option<Entity>>,
}

pub struct Inertial {
    pub off: Vec<Quat>,
    pub hips: Vec3,
    pub t: f32,
    pub dur: f32,
}

#[derive(Component)]
pub struct AnimPlayer {
    pub clip: Arc<Baked>,
    pub src: Option<(PathBuf, Option<SystemTime>)>,
    pub t: f32,
    pub speed: f32,
    pub blend: Option<Inertial>,
    pub last: i64,
    pub origin: Vec3,
    pub poll: f32,
    pub pose: Option<Pose>,
    pub blend_frames: f32,
    /// live changes to this figure's joints (mods.rs): they stay through a change of clip
    pub mods: Vec<super::mods::JointMod>,
    /// KATA (kata.rs): this figure's physics body, made the first time a KATA method names the figure or a
    /// joint-mod is given to it
    pub kata: Option<Box<super::kata::Figure>>,
    /// True when this rig cannot have a KATA body (it was tried once and the rig lacks what a body needs)
    pub no_kata: bool,
    /// A take (take.rs) being recorded: every frame of this figure as it is drawn, until it has what it asked for
    pub take: Option<Box<super::take::Take>>,
}

fn mtime(p: &Path) -> Option<SystemTime> {
    std::fs::metadata(p).and_then(|x| x.modified()).ok()
}

impl AnimPlayer {
    pub fn new(clip: Arc<Baked>, src: Option<PathBuf>, origin: Vec3, blend_frames: f32) -> AnimPlayer {
        let src = src.map(|p| {
            let m = mtime(&p);
            (p, m)
        });
        AnimPlayer { clip, src, t: 0.0, speed: 1.0, blend: None, last: -1, origin, poll: 0.5, pose: None, blend_frames, mods: vec![], kata: None, no_kata: false, take: None }
    }

    /// Switch clips: the current pose's offset from the new clip's first frame decays (inertialization), and the
    /// root carries on from where it is
    pub fn switch(&mut self, clip: Arc<Baked>) {
        if let (Some(cur), Some(f0)) = (self.pose.clone(), clip.frames.first()) {
            self.blend = Some(Inertial { off: cur.rot.iter().zip(&f0.pose.rot).map(|(c, n)| *c * n.inverse()).collect(), hips: cur.hips - f0.pose.hips, t: 0.0, dur: self.blend_frames.max(1.0) });
            self.origin += cur.root - f0.pose.root;
        }
        self.clip = clip;
        self.t = 0.0;
        self.last = -1;
    }
}

fn attach(mut commands: Commands, gltfs: Res<Assets<Gltf>>, mut q: Query<(Entity, &mut AnimRig)>) {
    for (e, mut r) in &mut q {
        if r.attached {
            continue;
        }
        let Some(scene) = gltfs.get(&r.gltf).and_then(|g| g.scenes.first().cloned()) else { continue };
        commands.entity(e).insert(WorldAssetRoot(scene));
        r.attached = true;
    }
}

fn bind(mut q: Query<(Entity, &mut AnimRig)>, children: Query<&Children>, names: Query<&Name>) {
    for (e, mut r) in &mut q {
        // round goal: bound means every bone found then is still there. The scene under a rig can be rebuilt
        // after it was bound (the first rig to ask for a model has it loaded once more, and its scene is
        // spawned again): the bones are new entities then, so the rig looks for them again instead of driving
        // ones that are gone, which left that first character standing still for ever
        let bound = !r.bones.is_empty() && r.bones.iter().all(|b| b.is_some_and(|b| names.contains(b)));
        if !r.attached || bound {
            continue;
        }
        let mut found: Vec<Option<Entity>> = vec![None; r.rig.bones.len()];
        for d in children.iter_descendants(e) {
            if let Ok(n) = names.get(d) {
                if let Some(i) = r.rig.bones.iter().position(|b| b.name == n.as_str()) {
                    found[i] = Some(d);
                }
            }
        }
        if found.iter().all(Option::is_some) {
            r.bones = found;
        }
    }
}

/// `anim.play {name, follow: {dist?, height?, look?, side?}}` (or `follow: true`) holds the camera in front of a
/// playing rig and follows it every frame: the eye sits `dist` m out on the rig's front (+Z, the kit's forward),
/// `height` m up, looking at `look` m above its feet. `{follow: false}` frees the camera. A static for the same
/// reason as EVENTS.
struct Follow {
    name: String,
    dist: f32,
    height: f32,
    look: f32,
    side: f32,
}
static FOLLOW: std::sync::Mutex<Option<Follow>> = std::sync::Mutex::new(None);

fn follow(q: Query<(&Name, &Transform), With<AnimPlayer>>, sc: Option<ResMut<crate::script::Script>>) {
    let Some(mut sc) = sc else { return };
    let Ok(g) = FOLLOW.lock() else { return };
    let Some(f) = g.as_ref() else { return };
    let Some((_, t)) = q.iter().find(|(n, _)| n.as_str() == f.name) else { return };
    let (fwd, right) = (t.rotation * Vec3::Z, t.rotation * Vec3::X);
    let eye = t.translation + fwd * f.dist + right * f.side + Vec3::Y * f.height;
    sc.set_pose(Some((eye, t.translation + Vec3::Y * f.look)));
}

fn smooth(x: f32) -> f32 {
    x * x * x * (x * (x * 6.0 - 15.0) + 10.0)
}

fn tick(time: Res<Time>, mut q: Query<(&AnimRig, &mut AnimPlayer, &mut Transform, Option<&Name>)>, mut tf: Query<&mut Transform, Without<AnimRig>>, cams: Query<&GlobalTransform, With<Camera3d>>) {
    // real time, or on a manual clock exactly what the steps since the last frame add up to (`anim.clock`)
    let dt = match CLOCK.lock() {
        Ok(mut c) if c.0 => {
            let d = c.1;
            c.1 = 0.0;
            c.2 += d as f64;
            d
        }
        _ => time.delta_secs(),
    };
    // for joint-mods that aim at another figure or at the camera: where every figure stood on the last frame
    let figures: Vec<(String, Arc<Rig>, Vec3, Pose)> = if q.iter().any(|(_, p, _, _)| !p.mods.is_empty()) {
        q.iter().filter_map(|(r, p, _, n)| Some((n?.as_str().to_string(), r.rig.clone(), p.origin, p.pose.clone()?))).collect()
    } else {
        vec![]
    };
    let cam = cams.iter().next().map(|c| c.translation());
    for (r, mut p, mut root_tf, who) in &mut q {
        if r.bones.is_empty() {
            continue;
        }
        // hot reload: the beats file changed on disk -> re-bake and blend into it
        p.poll -= dt;
        if p.poll <= 0.0 {
            p.poll = 0.5;
            if let Some((path, m)) = p.src.clone() {
                let now = mtime(&path);
                if now != m {
                    match beats::bake_file(&r.rig, &path) {
                        Ok(b) => p.switch(Arc::new(b)),
                        Err(e) => warn!("anim hot reload {}: {e}", path.display()),
                    }
                    p.src = Some((path, now));
                }
            }
        }
        let n = p.clip.frames.len();
        if n == 0 {
            continue;
        }
        let fps = p.clip.fps;
        let spd = p.speed;
        p.t += dt * fps * spd;
        let len = n as f32;
        let looped = p.clip.looped;
        let (ft, cycle) = if looped { (p.t.rem_euclid(len), (p.t / len).floor()) } else { (p.t.clamp(0.0, len - 1.0), 0.0) };
        let i0 = (ft.floor() as usize).min(n - 1);
        let i1 = if looped { (i0 + 1) % n } else { (i0 + 1).min(n - 1) };
        let a = ft - ft.floor();
        let mut pose = p.clip.frames[i0].pose.lerp(&p.clip.frames[i1].pose, a);
        if looped && i1 == 0 && i0 != 0 {
            pose.root = p.clip.frames[i0].pose.root.lerp(p.clip.frames[0].pose.root + p.clip.root_motion, a);
        }
        pose.root += p.clip.root_motion * cycle;
        let now = if looped { p.t.floor() as i64 } else { (p.t.floor() as i64).min(n as i64 - 1) };
        while p.last < now {
            p.last += 1;
            let lf = if looped { p.last.rem_euclid(n as i64) as usize } else { p.last as usize };
            for (f, ev) in &p.clip.events {
                if *f == lf {
                    if let Ok(mut e) = EVENTS.lock() {
                        e.push(json!({"clip": p.clip.name, "frame": lf, "event": ev}));
                    }
                }
            }
        }
        if let Ok(mut e) = EVENTS.lock() {
            let excess = e.len().saturating_sub(256);
            e.drain(0..excess);
        }
        if let Some(b) = p.blend.as_mut() {
            b.t += dt * fps;
            let w = 1.0 - smooth((b.t / b.dur).clamp(0.0, 1.0));
            for (q, o) in pose.rot.iter_mut().zip(&b.off) {
                *q = Quat::IDENTITY.slerp(*o, w) * *q;
            }
            pose.hips += b.hips * w;
        }
        if p.blend.as_ref().is_some_and(|b| b.t >= b.dur) {
            p.blend = None;
        }
        if !p.mods.is_empty() {
            // joint-mods: live changes on top of the clip, then the lessons' locks
            let origin = p.origin;
            let find = |a: &super::mods::Aim| -> Option<Vec3> {
                match a {
                    super::mods::Aim::Point(x) => Some(*x - origin),
                    super::mods::Aim::Camera => cam.map(|c| c - origin),
                    super::mods::Aim::Figure(n, role) => figures.iter().find(|f| &f.0 == n).and_then(|f| {
                        let b = f.1.role(role)?;
                        Some(f.2 + f.1.fk(&f.3).pos[b] - origin)
                    }),
                    super::mods::Aim::None => None,
                }
            };
            let mut ms = std::mem::take(&mut p.mods);
            let before = pose.clone();
            super::mods::apply(&r.rig, &mut pose, &mut ms, dt, time.elapsed_secs(), &find);
            p.mods = ms;
            // KATA's anatomy (kata_anat.rs): what the joint-mods added is held to the body's envelope. The
            // clip's own pose is not touched
            if p.kata.is_none() && !p.no_kata {
                match super::kata::Figure::new(&r.rig, Some(&before)) {
                    Ok(f) => p.kata = Some(Box::new(f)),
                    Err(_) => p.no_kata = true,
                }
            }
            if let Some(k) = p.kata.as_ref() {
                k.hold_mods(&r.rig, &before, &mut pose);
            }
        }
        // KATA: with physics on, the pose so far is what the body's muscles aim for, and the pose drawn is
        // where the body really is
        if let Some(mut k) = p.kata.take() {
            k.step(&r.rig, &mut pose, dt);
            p.kata = Some(k);
        }
        root_tf.translation = p.origin + pose.root;
        root_tf.rotation = Quat::from_rotation_y(pose.yaw);
        for (i, b) in r.rig.bones.iter().enumerate() {
            let Some(e) = r.bones.get(i).copied().flatten() else { continue };
            let Ok(mut t) = tf.get_mut(e) else { continue };
            let ps = b.parent.map(|k| r.rig.bones[k].size).unwrap_or(1.0);
            let tr = if b.parent.is_none() { b.rest_t + pose.hips } else { b.rest_t };
            t.translation = tr / ps;
            t.rotation = b.rest_r * (b.w_rest.inverse() * pose.rot[i] * b.w_rest);
            t.scale = Vec3::splat(b.size / ps);
        }
        // a take records the pose as it is drawn
        if let Some(mut t) = p.take.take() {
            if t.push(dt, &pose) {
                t.keep(&r.rig, who.map(|n| n.as_str()).unwrap_or("anim"));
            } else {
                p.take = Some(t);
            }
        }
        p.pose = Some(pose);
    }
}

/// `anim.play {clip, rig?, name?, pos?, blend?}` spawns (or switches, with an inertialized blend) a playing rig;
/// `{name, stop: true}` removes it; `{events: true}` drains the fired events
/// `anim.mod {name, id, role, mode, target, deg, weight, blend, max}` sets a joint-mod on a playing figure, or
/// changes the one of that id; `{name, id, off: true}` fades it out; `{name}` lists the figure's joint-mods
pub fn joint_mod(world: &mut World, p: &Value) -> Result<Value, String> {
    // KATA's muscles (kata_grad.rs): a joint-mod that changes a muscle or a joint's range of the physics body
    if matches!(p.get("mode").and_then(|v| v.as_str()), Some("muscle") | Some("limit")) {
        return super::kata::muscle_mod(world, p);
    }
    let name = p.get("name").and_then(|v| v.as_str()).ok_or("name: the playing figure (the name given to anim.play)")?;
    let mut q = world.query::<(&Name, &AnimRig, &mut AnimPlayer)>();
    let Some((_, rig, mut pl)) = q.iter_mut(world).find(|(n, _, _)| n.as_str() == name) else {
        return Err(format!("no figure named {name} is playing (anim.play {{name, clip}} starts one)"));
    };
    let Some(id) = p.get("id").and_then(|v| v.as_str()) else {
        return Ok(json!({"name": name, "mods": pl.mods.iter().map(|m| m.json()).collect::<Vec<_>>()}));
    };
    if p.get("off").and_then(|v| v.as_bool()) == Some(true) {
        let found = pl.mods.iter_mut().find(|m| m.id == id).map(|m| m.off = true).is_some();
        return Ok(json!({"name": name, "id": id, "off": found}));
    }
    let old = pl.mods.iter().position(|m| m.id == id);
    let m = super::mods::JointMod::parse(p, old.map(|i| &pl.mods[i]))?;
    if rig.rig.role(&m.role).is_none() {
        return Err(format!("the rig {} has no bone with the role {} (rig.describe lists its roles)", rig.rig.file.name, m.role));
    }
    let out = m.json();
    // KATA's anatomy: what the body's envelope makes of this joint-mod (it is held to it every frame anyway)
    if pl.kata.is_none() && !pl.no_kata {
        match super::kata::Figure::new(&rig.rig, pl.pose.as_ref()) {
            Ok(f) => pl.kata = Some(Box::new(f)),
            Err(_) => pl.no_kata = true,
        }
    }
    let anat = match (pl.kata.as_ref(), pl.pose.as_ref()) {
        (Some(k), Some(pose)) => Some(k.verdict(&rig.rig, pose, &m)),
        _ => None,
    };
    match old {
        Some(i) => pl.mods[i] = m,
        None => pl.mods.push(m),
    }
    let mut reply = json!({"name": name, "mod": out, "count": pl.mods.len()});
    if let Some(a) = anat {
        reply["anat"] = a;
    }
    Ok(reply)
}

pub fn start(world: &mut World, p: &Value) -> Result<Value, String> {
    if p.get("events").and_then(|v| v.as_bool()) == Some(true) {
        let ev = EVENTS.lock().map(|mut e| std::mem::take(&mut *e)).unwrap_or_default();
        return Ok(json!({"events": ev}));
    }
    if let Some(fv) = p.get("follow") {
        let who = p.get("name").and_then(|v| v.as_str()).unwrap_or("anim").to_string();
        let mut g = FOLLOW.lock().map_err(|_| "follow: lock poisoned".to_string())?;
        if fv.as_bool() == Some(false) {
            *g = None;
            if let Some(mut sc) = world.get_resource_mut::<crate::script::Script>() {
                sc.set_pose(None);
            }
            return Ok(json!({"follow": false}));
        }
        let num = |k: &str, d: f64| fv.get(k).and_then(|v| v.as_f64()).unwrap_or(d) as f32;
        let f = Follow { name: who.clone(), dist: num("dist", 3.0), height: num("height", 1.5), look: num("look", 1.0), side: num("side", 0.0) };
        let out = json!({"follow": who, "dist": f.dist, "height": f.height, "look": f.look, "side": f.side});
        *g = Some(f);
        return Ok(out);
    }    let name = p.get("name").and_then(|v| v.as_str()).unwrap_or("anim").to_string();
    let mut q = world.query_filtered::<(Entity, &Name), With<AnimPlayer>>();
    let existing = q.iter(world).find(|(_, n)| n.as_str() == name).map(|(e, _)| e);
    if p.get("stop").and_then(|v| v.as_bool()) == Some(true) {
        if let Some(e) = existing {
            let _ = world.despawn(e);
        }
        return Ok(json!({"stopped": existing.is_some()}));
    }
    let clip_name = p.get("clip").and_then(|v| v.as_str()).ok_or("clip: a beats name (assets/anims/<name>.beats.json) or a path")?;
    // a take (take.rs) is named like a clip; it has no beats file to watch
    let take = super::take::find(clip_name);
    let path = super::api::clip_path(clip_name);
    let clip = if take.is_some() { None } else { Some(beats::Clip::load(&path)?) };
    let rig_name = p.get("rig").and_then(|v| v.as_str()).or(take.as_ref().map(|t| t.rig.as_str())).or(clip.as_ref().map(|c| c.rig.as_str())).unwrap_or("mannequin").to_string();
    let bake = |rig: &Rig| -> Result<beats::Baked, String> {
        match (&take, &clip) {
            (Some(t), _) => super::take::baked(rig, t),
            (_, Some(c)) => beats::bake(rig, c),
            _ => Err("no clip".into()),
        }
    };
    let path = if take.is_some() { None } else { Some(path) };
    if let Some(e) = existing {
        let rig = world.get::<AnimRig>(e).map(|r| r.rig.clone()).ok_or("the player has no rig")?;
        let baked = Arc::new(bake(&rig)?);
        let frames = baked.frames.len();
        let mut pl = world.get_mut::<AnimPlayer>(e).ok_or("no player")?;
        if let Some(b) = p.get("blend").and_then(|v| v.as_f64()) {
            pl.blend_frames = b as f32;
        }
        pl.switch(baked);
        pl.src = path.map(|p| {
            let m = mtime(&p);
            (p, m)
        });
        return Ok(json!({"entity": e.to_bits(), "name": name, "switched": clip_name, "frames": frames}));
    }
    let rig = Arc::new(super::api::load_rig(&rig_name)?);
    let baked = Arc::new(bake(&rig)?);
    let pos = p.get("pos").and_then(|v| v.as_array()).and_then(|a| Some(Vec3::new(a.first()?.as_f64()? as f32, a.get(1)?.as_f64()? as f32, a.get(2)?.as_f64()? as f32))).unwrap_or(Vec3::ZERO);
    let asset = rig.file.source.strip_prefix("assets/").unwrap_or(&rig.file.source).to_string();
    let gltf: Handle<Gltf> = world.resource::<AssetServer>().load(asset);
    let (frames, looped, fps) = (baked.frames.len(), baked.looped, baked.fps);
    let player = AnimPlayer::new(baked, path, pos, p.get("blend").and_then(|v| v.as_f64()).unwrap_or(6.0) as f32);
    let e = world.spawn((Name::new(name.clone()), Transform::from_translation(pos), Visibility::default(), AnimRig { rig, gltf, attached: false, bones: vec![] }, player)).id();
    // round goal: "rebind" tells a client that this player finds its bones again when its scene is rebuilt
    // (see bind), so it need not work round a first character that never moved (GOAL's play did)
    Ok(json!({"entity": e.to_bits(), "name": name, "rig": rig_name, "frames": frames, "loop": looped, "fps": fps, "rebind": true}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    /// round goal: a rig whose scene is rebuilt after it was bound (its bones become new entities) finds its
    /// bones again, instead of driving the ones that are gone. This is what "rebind" in the reply promises
    /// `anim.clock`: on manual the figures are given exactly the steps asked for, and a step on real time is
    /// refused in words
    #[test]
    fn the_clock_on_manual_gives_out_exactly_the_steps_it_is_given() {
        assert_eq!(clock(&json!({})).unwrap()["clock"]["manual"], json!(false));
        assert!(clock(&json!({"step": 0.1})).unwrap_err().contains("manual"));
        clock(&json!({"manual": true})).unwrap();
        clock(&json!({"step": 1.0 / 30.0})).unwrap();
        let c = clock(&json!({"step": 1.0 / 30.0})).unwrap();
        assert!((c["clock"]["pending_s"].as_f64().unwrap() - 2.0 / 30.0).abs() < 1e-6, "{c}");
        assert!(clock(&json!({"step": 5})).is_err() && clock(&json!({"manual": "yes"})).is_err());
        let c = clock(&json!({"manual": false})).unwrap();
        assert_eq!((c["clock"]["manual"].clone(), c["clock"]["pending_s"].as_f64()), (json!(false), Some(0.0)));
    }

    #[test]
    fn a_rig_finds_its_bones_again_when_its_scene_is_rebuilt() {
        let rig = Arc::new(super::super::api::load_rig("mannequin").expect("the mannequin rig loads"));
        let mut world = World::new();
        let root = world.spawn(AnimRig { rig: rig.clone(), gltf: Handle::default(), attached: true, bones: vec![] }).id();
        let scene = |world: &mut World| -> Entity {
            let top = world.spawn(ChildOf(root)).id();
            for b in &rig.bones {
                world.spawn((Name::new(b.name.clone()), ChildOf(top)));
            }
            top
        };
        let bones = |world: &World| world.get::<AnimRig>(root).map(|r| r.bones.clone()).unwrap_or_default();
        let living = |world: &World, bones: &[Option<Entity>]| bones.len() == rig.bones.len() && bones.iter().all(|b| b.is_some_and(|b| world.get::<Name>(b).is_some()));

        let first = scene(&mut world);
        world.run_system_once(bind).expect("bind runs");
        let bound = bones(&world);
        assert!(living(&world, &bound), "bound to the first scene");

        // the scene goes: until the new one is there the rig keeps what it had, and tries again every frame
        world.entity_mut(first).despawn();
        assert!(!living(&world, &bound), "the old bones are gone with their scene");
        world.run_system_once(bind).expect("bind runs");
        assert_eq!(bones(&world), bound);

        // the new scene: every bone is found again, and none is one of the old ones
        scene(&mut world);
        world.run_system_once(bind).expect("bind runs");
        let again = bones(&world);
        assert!(living(&world, &again), "bound to the new scene");
        assert!(again.iter().zip(&bound).all(|(a, b)| a != b));

        // and a rig that is bound is left alone
        world.run_system_once(bind).expect("bind runs");
        assert_eq!(bones(&world), again);
    }
}
