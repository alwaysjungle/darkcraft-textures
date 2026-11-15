//! Platformer Controller: a generic, data-driven 3D platformer character. Momentum running with
//! skids, variable jumps with coyote time and a buffer, a three-jump chain (the third a flip), long
//! jump, backflip, side flip, wall kick, ground pound, dive and belly slide, a punch combo, ledge
//! grab and climb, steep-slope sliding with a slope jump, fall damage, wading, an 8-wedge health
//! ring with i-frames, knockback and lives. Every number is data:
//! `assets/characters/<id>.controller.json` ([`PfCfg`], camera settings included).
//!
//! It is active only when a game manifest (`"controller": "platformer"`) or player.json selects
//! it; it then replaces `move_player`'s walk mode. An engine boot registers nothing (K1, game.rs).
//! The simulation runs on fixed 1/60 s ticks, freezes while a capture runs, and can be driven
//! frame by frame through the agent API (`player.input`, `player.state`). Moves emit
//! [`PfEvent`] messages, so audio and VFX hook in without touching this file.
//!
//! TODO: full swimming (deep water floats the hero at the surface and wades for now).
use crate::arch::{self, Floor, Obb, PieceCollider, PieceFloor};
use crate::state::{Player, Vw, Wtr};
use crate::voxel::{World, VOXEL};
use bevy::input::mouse::AccumulatedMouseScroll;
use bevy::prelude::*;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::f32::consts::{PI, TAU};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::OnceLock;

pub const TICK: f32 = 1.0 / 60.0;

/// The character id (`<id>.controller.json`, `<id>.hero.json`), or None when the platformer is off.
pub fn character() -> Option<&'static str> {
    static ID: OnceLock<Option<String>> = OnceLock::new();
    ID.get_or_init(|| {
        if let Some(g) = crate::game::manifest() {
            if g.controller == "platformer" {
                return Some(if g.character.is_empty() { "explorer".into() } else { g.character.clone() });
            }
        }
        // player.json may select it too (`"controller": "platformer", "character": "<id>"`)
        let v: Value = crate::textures::asset_path("assets/characters/player.json")
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())?;
        (v.get("controller")?.as_str()? == "platformer").then(|| v.get("character").and_then(|c| c.as_str()).unwrap_or("explorer").to_string())
    })
    .as_deref()
}
/// The platformer controller replaces the walk mode.
pub fn active() -> bool {
    character().is_some()
}
static DRIVING: AtomicBool = AtomicBool::new(false);
/// The controller is moving the player (active and playing): move_player and camera_follow stand down.
pub fn driving() -> bool {
    DRIVING.load(Relaxed)
}

/// Reads `assets/characters/<id>.<kind>.json` into `T` (defaults for missing fields or files).
pub fn read_data<T: for<'de> Deserialize<'de> + Default>(id: &str, kind: &str) -> T {
    let rel = format!("assets/characters/{id}.{kind}.json");
    match crate::textures::asset_path(&rel).map(std::fs::read) {
        Some(Ok(b)) => serde_json::from_slice(&b).unwrap_or_else(|e| {
            eprintln!("PLATFORMER {rel}: {e} (defaults used)");
            T::default()
        }),
        _ => T::default(),
    }
}

/// Camera settings (platformer_cam.rs), part of the controller data.
#[derive(Deserialize, Clone, Debug)]
#[serde(default)]
pub struct CamCfg {
    /// orbit distances (m), cycled by the zoom input
    pub zooms: Vec<f32>,
    pub zoom: usize,
    pub pitch_deg: f32,
    pub pitch_min_deg: f32,
    pub pitch_max_deg: f32,
    /// the framed point above the feet (m)
    pub focus_height: f32,
    /// auto-follow: rate (1/s) toward the run direction and the quiet time after a manual orbit
    pub follow_rate: f32,
    pub follow_delay_s: f32,
    pub look_ahead_s: f32,
    pub look_ahead_max: f32,
    pub look_ahead_rate: f32,
    /// the hero may rise this far above the last ground before the camera re-frames upward
    pub rise_band: f32,
    pub vert_rate: f32,
    pub collide_margin: f32,
    pub min_dist: f32,
    pub out_rate: f32,
    pub mouse_sens: f32,
    pub stick_rate: f32,
    pub step_deg: f32,
    pub step_rate: f32,
}
impl Default for CamCfg {
    fn default() -> Self {
        Self {
            zooms: vec![6.0, 7.5, 9.0],
            zoom: 0,
            pitch_deg: -15.0,
            pitch_min_deg: -60.0,
            pitch_max_deg: 8.0,
            focus_height: 0.85,
            follow_rate: 1.6,
            follow_delay_s: 0.6,
            look_ahead_s: 0.28,
            look_ahead_max: 1.6,
            look_ahead_rate: 2.5,
            rise_band: 2.2,
            vert_rate: 3.5,
            collide_margin: 0.3,
            min_dist: 1.2,
            out_rate: 2.5,
            mouse_sens: 0.0025,
            stick_rate: 2.6,
            step_deg: 45.0,
            step_rate: 9.0,
        }
    }
}

/// Every tuning number of the controller (`<id>.controller.json`; speeds m/s, times s).
#[derive(Deserialize, Clone, Debug, Resource)]
#[serde(default)]
pub struct PfCfg {
    pub radius: f32,
    pub height: f32,
    pub step_up: f32,
    pub snap_down: f32,
    pub gravity: f32,
    pub max_fall: f32,
    pub run_speed: f32,
    pub accel: f32,
    pub decel: f32,
    pub air_accel: f32,
    /// turn rate (deg/s) standing and at full speed: turning gets heavier with speed
    pub turn_rate_slow_deg: f32,
    pub turn_rate_fast_deg: f32,
    pub air_turn_deg: f32,
    pub skid_dot: f32,
    pub skid_min_speed: f32,
    pub skid_decel: f32,
    pub jump_v: [f32; 3],
    pub jump_cut: f32,
    pub coyote_s: f32,
    pub buffer_s: f32,
    pub chain_window_s: f32,
    pub triple_min_speed: f32,
    pub long_jump_vy: f32,
    pub long_jump_mul: f32,
    pub long_jump_min_speed: f32,
    pub long_jump_max_speed: f32,
    pub long_jump_gravity: f32,
    pub backflip_vy: f32,
    pub backflip_back: f32,
    pub side_flip_vy: f32,
    pub side_flip_speed: f32,
    pub wall_kick_window_s: f32,
    pub wall_kick_vy: f32,
    pub wall_kick_speed: f32,
    pub pound_hang_s: f32,
    pub pound_vy: f32,
    pub pound_land_s: f32,
    pub dive_vy: f32,
    pub dive_boost: f32,
    pub dive_min_speed: f32,
    pub belly_decel: f32,
    pub punch_s: f32,
    pub punch_lunge: f32,
    /// a ledge top this high above the feet (fractions of the height) can be grabbed
    pub ledge_lo: f32,
    pub ledge_hi: f32,
    pub ledge_climb_s: f32,
    pub ledge_regrab_s: f32,
    pub slide_deg: f32,
    pub slide_exit_deg: f32,
    pub slide_accel: f32,
    pub slide_max_speed: f32,
    pub slide_jump_vy: f32,
    /// building-block stairs (45 deg in voxels) slide too when true; terrain slopes always do
    pub slide_on_blocks: bool,
    pub fall_damage_m: f32,
    pub fall_damage_wedges: u8,
    pub fall_damage_extra_m: f32,
    pub wade_speed_mul: f32,
    pub wade_min_depth: f32,
    pub wedges: u8,
    pub lives: u8,
    pub iframes_s: f32,
    pub knockback_h: f32,
    pub knockback_v: f32,
    pub hurt_s: f32,
    pub respawn_s: f32,
    /// metres per footstep (the run cycle is two of them)
    pub stride_m: f32,
    pub camera: CamCfg,
}
impl Default for PfCfg {
    fn default() -> Self {
        Self {
            radius: 0.28,
            height: 1.1,
            step_up: 0.55,
            snap_down: 0.6,
            gravity: -32.0,
            max_fall: -30.0,
            run_speed: 7.0,
            accel: 20.0,
            decel: 26.0,
            air_accel: 11.0,
            turn_rate_slow_deg: 260.0,
            turn_rate_fast_deg: 900.0,
            air_turn_deg: 140.0,
            skid_dot: -0.45,
            skid_min_speed: 4.5,
            skid_decel: 30.0,
            jump_v: [9.0, 10.8, 13.2],
            jump_cut: 0.45,
            coyote_s: 0.1,
            buffer_s: 0.12,
            chain_window_s: 0.2,
            triple_min_speed: 5.0,
            long_jump_vy: 7.5,
            long_jump_mul: 1.4,
            long_jump_min_speed: 4.0,
            long_jump_max_speed: 12.0,
            long_jump_gravity: 0.62,
            backflip_vy: 14.0,
            backflip_back: 2.6,
            side_flip_vy: 13.0,
            side_flip_speed: 4.0,
            wall_kick_window_s: 0.15,
            wall_kick_vy: 11.5,
            wall_kick_speed: 6.0,
            pound_hang_s: 0.3,
            pound_vy: -26.0,
            pound_land_s: 0.3,
            dive_vy: 4.0,
            dive_boost: 3.0,
            dive_min_speed: 5.5,
            belly_decel: 9.0,
            punch_s: 0.26,
            punch_lunge: 2.5,
            ledge_lo: 0.55,
            ledge_hi: 1.25,
            ledge_climb_s: 0.42,
            ledge_regrab_s: 0.35,
            slide_deg: 40.0,
            slide_exit_deg: 30.0,
            slide_accel: 22.0,
            slide_max_speed: 12.0,
            slide_jump_vy: 9.5,
            slide_on_blocks: false,
            fall_damage_m: 7.0,
            fall_damage_wedges: 3,
            fall_damage_extra_m: 4.0,
            wade_speed_mul: 0.6,
            wade_min_depth: 0.12,
            wedges: 8,
            lives: 4,
            iframes_s: 1.4,
            knockback_h: 6.0,
            knockback_v: 6.5,
            hurt_s: 0.45,
            respawn_s: 1.6,
            stride_m: 0.55,
            camera: CamCfg::default(),
        }
    }
}

/// The move state (also drives the hero's procedural animation).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum St {
    #[default]
    Idle,
    Run,
    Skid,
    Crouch,
    Jump,
    Fall,
    LongJump,
    Backflip,
    SideFlip,
    WallKick,
    PoundHang,
    PoundDrop,
    PoundLand,
    Dive,
    BellySlide,
    Punch,
    LedgeHang,
    LedgeClimb,
    Slide,
    Hurt,
    Dead,
}
impl St {
    pub fn airborne(self) -> bool {
        matches!(self, St::Jump | St::Fall | St::LongJump | St::Backflip | St::SideFlip | St::WallKick | St::PoundHang | St::PoundDrop | St::Dive | St::Hurt)
    }
}

/// Gameplay events for audio, VFX, enemies and HUD (Bevy messages).
#[derive(Message, Clone, Debug)]
#[allow(dead_code)]
pub enum PfEvent {
    Jumped { kind: &'static str, pos: Vec3 },
    Landed { impact: f32, pos: Vec3 },
    /// landing on a stompable target (enemies, round A2)
    Stomped { pos: Vec3 },
    Hurt { wedges: u8, hp: u8, pos: Vec3 },
    Died { lives: u8, pos: Vec3 },
    GroundPoundImpact { pos: Vec3 },
    WallKick { pos: Vec3 },
    Footstep { surface: &'static str, pos: Vec3 },
    Attack { n: u8, pos: Vec3 },
}
impl PfEvent {
    fn tag(&self) -> String {
        match self {
            PfEvent::Jumped { kind, .. } => format!("jumped:{kind}"),
            PfEvent::Landed { impact, .. } => format!("landed:{impact:.1}"),
            PfEvent::Stomped { .. } => "stomped".into(),
            PfEvent::Hurt { wedges, hp, .. } => format!("hurt:{wedges}>{hp}"),
            PfEvent::Died { lives, .. } => format!("died:{lives}"),
            PfEvent::GroundPoundImpact { .. } => "ground_pound_impact".into(),
            PfEvent::WallKick { .. } => "wall_kick".into(),
            PfEvent::Footstep { surface, .. } => format!("footstep:{surface}"),
            PfEvent::Attack { n, .. } => format!("attack:{n}"),
        }
    }
}

/// One frame of pad input: a camera-relative stick (y forward) and three buttons, plus camera
/// orbit and buttons (platformer_cam.rs).
#[derive(Clone, Copy, Default, Debug)]
pub struct Pad {
    pub stick: Vec2,
    pub jump: bool,
    pub crouch: bool,
    pub attack: bool,
    /// the stick is in world axes (x = +X, y = -Z), not camera-relative
    pub world: bool,
    pub cam: Vec2,
    pub cam_step: i8,
    pub recentre: bool,
    pub zoom: bool,
}

/// Scripted input (agent API `player.input`): frames are used one per tick, before the devices.
#[derive(Resource, Default)]
pub struct PfInput {
    pub script: VecDeque<Pad>,
    pub hurt: Option<(u8, Option<Vec3>)>,
    /// lockstep: once a script is queued the controller ticks only on scripted frames (an agent
    /// round trip never runs free ticks) until `player.input {"release": true}`
    pub lockstep: bool,
    /// ticks run this frame (the camera steps by these in lockstep and on the capture clock)
    pub ticked: u32,
    /// the frame the last tick used, and the one before (edges)
    pub cur: Pad,
    pub prev: Pad,
}

/// The controller state on the player entity.
#[derive(Component, Debug)]
pub struct Platformer {
    pub st: St,
    pub st_t: f32,
    pub ticks: u64,
    pub vel: Vec3,
    pub speed: f32,
    pub facing: f32,
    pub grounded: bool,
    pub air_t: f32,
    pub coyote_ok: bool,
    pub jump_n: u8,
    pub chain_t: f32,
    pub cut: bool,
    pub buf_t: f32,
    pub wall_t: f32,
    pub wall_n: Vec3,
    pub skid_dir: Vec3,
    pub ledge: (Vec3, Vec3),
    pub regrab_t: f32,
    pub punch_n: u8,
    pub fall_top: f32,
    pub slope_deg: f32,
    pub downhill: Vec3,
    pub hp: u8,
    pub lives: u8,
    pub iframes: f32,
    pub depth: f32,
    pub surface: &'static str,
    pub run_phase: f32,
    pub spawn: Vec3,
    pub spawn_yaw: f32,
    pub last_pos: Vec3,
    pub events: VecDeque<String>,
}
impl Platformer {
    fn new(c: &PfCfg, pos: Vec3, yaw: f32) -> Self {
        Self {
            st: St::Fall,
            st_t: 0.0,
            ticks: 0,
            vel: Vec3::ZERO,
            speed: 0.0,
            facing: yaw,
            grounded: false,
            air_t: 1.0,
            coyote_ok: false,
            jump_n: 0,
            chain_t: 9.0,
            cut: false,
            buf_t: 9.0,
            wall_t: 9.0,
            wall_n: Vec3::ZERO,
            skid_dir: Vec3::ZERO,
            ledge: (Vec3::ZERO, Vec3::ZERO),
            regrab_t: 9.0,
            punch_n: 0,
            fall_top: pos.y,
            slope_deg: 0.0,
            downhill: Vec3::ZERO,
            hp: c.wedges,
            lives: c.lives,
            iframes: 0.0,
            depth: 0.0,
            surface: "none",
            run_phase: 0.0,
            spawn: pos,
            spawn_yaw: yaw,
            last_pos: pos,
            events: VecDeque::new(),
        }
    }
    fn set(&mut self, st: St) {
        if self.st != st {
            self.st = st;
            self.st_t = 0.0;
        }
    }
    /// The state as the agent API reports it.
    pub fn json(&self, pos: Vec3) -> Value {
        let r = |v: f32| (v * 100.0).round() / 100.0;
        json!({
            "move": format!("{:?}", self.st), "t": r(self.st_t), "pos": [r(pos.x), r(pos.y), r(pos.z)],
            "vel": [r(self.vel.x), r(self.vel.y), r(self.vel.z)], "speed": r(Vec2::new(self.vel.x, self.vel.z).length()),
            "facing_deg": r(self.facing.to_degrees()), "grounded": self.grounded, "jump_n": self.jump_n,
            "health": self.hp, "lives": self.lives, "iframes": r(self.iframes), "slope_deg": r(self.slope_deg),
            "water": r(self.depth), "surface": self.surface, "ticks": self.ticks,
            "events": self.events.iter().rev().take(12).rev().cloned().collect::<Vec<_>>(),
        })
    }
}

/// Forward (yaw 0 looks along -Z, as the camera rig and body_yaw do).
pub fn fwd(yaw: f32) -> Vec3 {
    Vec3::new(-yaw.sin(), 0.0, -yaw.cos())
}
pub fn yaw_of(d: Vec3) -> f32 {
    (-d.x).atan2(-d.z)
}
pub fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}
fn approach(v: f32, t: f32, d: f32) -> f32 {
    if v < t { (v + d).min(t) } else { (v - d).max(t) }
}
fn hz(v: Vec3) -> Vec3 {
    Vec3::new(v.x, 0.0, v.z)
}

/// The world the body moves in: voxels, water and nearby architecture boxes and decks.
pub struct Env<'a> {
    pub w: &'a World,
    pub wtr: &'a crate::water::Water,
    pub cols: Vec<Obb>,
    pub floors: Vec<Floor>,
    /// the Mason level's pieces near the body (`Mason::near`): free-form ground and walls, collided with as drawn
    pub mason: Vec<crate::mason::Piece>,
    pub r: f32,
    pub h: f32,
}
/// `ground_y`'s material for free-form (Mason) ground: no voxel has it.
const MASON: u8 = 255;
#[derive(Default)]
struct Hit {
    ground: bool,
    ceiling: bool,
    wall: Option<Vec3>,
}
impl Env<'_> {
    /// A vertical capsule (feet at `p`, radius r, height h) against everything solid: voxels and the Mason
    /// level's fused pieces.
    pub fn hits(&self, p: Vec3) -> bool {
        self.hits_vox(p) || self.hits_mason(p)
    }
    fn hits_mason(&self, p: Vec3) -> bool {
        !self.mason.is_empty() && crate::mason::capsule_hits(&self.mason, p, self.r, self.h)
    }
    /// Free-form ground has no voxel tops to land on: the lowest the feet can go between `p` (free) and the
    /// height `low` (in the solid), to a few millimetres.
    fn rest(&self, p: Vec3, low: f32) -> f32 {
        let (mut lo, mut hi) = (low, p.y);
        for _ in 0..7 {
            let mid = (lo + hi) * 0.5;
            if self.hits(Vec3::new(p.x, mid, p.z)) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        hi
    }
    /// A body caught inside the free-form solid (a piece was set down on it) is pushed out the nearest way.
    fn free(&self, p: &mut Vec3) {
        for _ in 0..4 {
            if !self.hits_mason(*p) {
                return;
            }
            let Some((n, _)) = crate::mason::ground(&self.mason, *p + Vec3::Y * self.h * 0.5, 4.0) else { return };
            *p += n * 0.08;
        }
    }
    /// Free-form ground can be any angle. What stands in the way at `np` is a step (or a slope a body can walk)
    /// when one body radius further along axis `ax` there is ground no steeper than 50 degrees within the step
    /// height; a steep face or a wall has none. Voxel steps are flat-topped and always pass.
    fn climbable(&self, np: Vec3, ax: usize, sign: f32, step: f32) -> bool {
        if !self.hits_mason(np) {
            return true;
        }
        let mut q = np + Vec3::Y * step;
        q[ax] += sign * self.r;
        if self.hits(q) {
            return false;
        }
        if !self.snap(&mut q, step + 0.05) {
            return true;
        }
        crate::mason::ground(&self.mason, q, 0.3).is_none_or(|g| g.0.y >= 0.64)
    }
    /// The capsule against solid voxels: exact.
    fn hits_vox(&self, p: Vec3) -> bool {
        let (r, h) = (self.r, self.h);
        let mn = ((p - Vec3::new(r, 0.0, r)) / VOXEL).floor().as_ivec3();
        let mx = ((p + Vec3::new(r, h, r)) / VOXEL - Vec3::splat(1e-4)).floor().as_ivec3();
        let (a, b) = (p.y + r, p.y + h - r);
        let rr = (r - 1e-3) * (r - 1e-3);
        for z in mn.z..=mx.z {
            for y in mn.y..=mx.y {
                for x in mn.x..=mx.x {
                    let c = IVec3::new(x, y, z);
                    if !self.w.solid(c) {
                        continue;
                    }
                    let lo = c.as_vec3() * VOXEL;
                    let hi = lo + Vec3::splat(VOXEL);
                    let dx = (lo.x - p.x).max(p.x - hi.x).max(0.0);
                    let dz = (lo.z - p.z).max(p.z - hi.z).max(0.0);
                    let dy = (lo.y - b).max(a - hi.y).max(0.0);
                    if dx * dx + dy * dy + dz * dz < rr {
                        return true;
                    }
                }
            }
        }
        false
    }
    fn center(&self, p: Vec3) -> (Vec3, Vec3) {
        (p + Vec3::Y * self.h * 0.5, Vec3::new(self.r, self.h * 0.5, self.r))
    }
    fn deck(&self, p: Vec3) -> Option<f32> {
        let (c, half) = self.center(p);
        arch::floor_under(self.floors.iter(), c, half)
    }
    pub fn on_ground(&self, p: Vec3) -> bool {
        self.hits(p - Vec3::Y * 0.04) || self.deck(p - Vec3::Y * 0.06).is_some()
    }
    /// Moves the body by `d`: horizontal axes first (steps up small ledges when `step`), then
    /// vertical; voxel contacts land exactly on voxel tops.
    fn mv(&self, p: &mut Vec3, d: Vec3, step: f32) -> Hit {
        let mut hit = Hit::default();
        self.free(p);
        let n = (d.abs().max_element() / 0.1).ceil().max(1.0) as i32;
        let s = d / n as f32;
        for _ in 0..n {
            for ax in [0usize, 2] {
                if s[ax] == 0.0 {
                    continue;
                }
                let mut np = *p;
                np[ax] += s[ax];
                if !self.hits(np) {
                    *p = np;
                } else if step > 0.0 && !self.hits(np + Vec3::Y * step) && !self.hits(*p + Vec3::Y * step) && self.climbable(np, ax, s[ax].signum(), step) {
                    *p = np + Vec3::Y * step;
                    self.snap(p, step + 0.05);
                } else {
                    let mut nrm = Vec3::ZERO;
                    nrm[ax] = -s[ax].signum();
                    hit.wall = Some((hit.wall.unwrap_or(Vec3::ZERO) + nrm).normalize_or_zero());
                }
            }
            if s.y != 0.0 {
                let mut np = *p;
                np.y += s.y;
                if !self.hits(np) {
                    *p = np;
                } else if s.y < 0.0 {
                    hit.ground = true;
                    if self.hits_vox(np) {
                        // settle on the voxel top between here and there
                        let top = (np.y / VOXEL).ceil() * VOXEL;
                        if top <= p.y && !self.hits(Vec3::new(p.x, top, p.z)) {
                            p.y = top;
                        }
                    } else {
                        // free-form ground: as low as the body goes
                        p.y = self.rest(*p, np.y);
                    }
                } else {
                    hit.ceiling = true;
                }
            }
        }
        // architecture: boxes push out, decks carry
        let (mut c, half) = self.center(*p);
        let before = c;
        arch::push_out(self.cols.iter(), &mut c, half);
        if (c - before).length_squared() > 1e-8 {
            hit.wall = Some(hz(c - before).normalize_or_zero());
        }
        if d.y <= 0.0 {
            if let Some(top) = arch::floor_under(self.floors.iter(), c, half) {
                if top >= c.y - half.y - 0.02 {
                    c.y = c.y.max(top + half.y);
                    hit.ground = true;
                }
            }
        }
        *p = c - Vec3::Y * half.y;
        hit
    }
    /// Snaps down onto ground within `max` (slopes and stairs going down).
    fn snap(&self, p: &mut Vec3, max: f32) -> bool {
        let n = (max / 0.05).ceil() as i32;
        for k in 1..=n {
            let q = *p - Vec3::Y * 0.05 * k as f32;
            if self.hits(q) {
                if !self.hits_vox(q) {
                    // free-form ground: as low as the body goes (the step above `q` was free)
                    p.y = self.rest(Vec3::new(p.x, q.y + 0.05, p.z), q.y);
                    return true;
                }
                let top = (q.y / VOXEL).ceil() * VOXEL;
                p.y = if !self.hits(Vec3::new(p.x, top, p.z)) && top <= p.y { top } else { q.y + 0.05 };
                return true;
            }
            if let Some(top) = self.deck(q) {
                p.y = top.max(q.y);
                return true;
            }
        }
        false
    }
    /// The top of the ground in the column (x, z) within 1.75 m around `y`.
    fn ground_y(&self, x: f32, z: f32, y: f32) -> Option<(f32, u8)> {
        let vox = self.ground_vox(x, z, y);
        if self.mason.is_empty() {
            return vox;
        }
        // the free-form level's top in the same column: the higher of the two is what is stood on
        match (crate::mason::top(&self.mason, x, z, y + 0.75, 2.0), vox) {
            (Some(m), Some(v)) if m <= v.0 => Some(v),
            (Some(m), _) => Some((m, MASON)),
            (None, v) => v,
        }
    }
    fn ground_vox(&self, x: f32, z: f32, y: f32) -> Option<(f32, u8)> {
        let (cx, cz) = ((x / VOXEL).floor() as i32, (z / VOXEL).floor() as i32);
        let top = ((y + 0.75) / VOXEL).floor() as i32;
        for cy in (top - 4..=top).rev() {
            let v = self.w.get(IVec3::new(cx, cy, cz));
            if v.solid() {
                return Some(((cy + 1) as f32 * VOXEL, v.mat));
            }
        }
        None
    }
    /// The slope under the feet (deg), its downhill direction and whether it may slide.
    fn slope(&self, p: Vec3, blocks: bool) -> (f32, Vec3, bool) {
        let Some((h0, mat)) = self.ground_y(p.x, p.z, p.y) else { return (0.0, Vec3::ZERO, false) };
        let s = |dx: f32, dz: f32| self.ground_y(p.x + dx, p.z + dz, p.y).map(|g| g.0).filter(|h| (h - h0).abs() < 0.6).unwrap_or(h0);
        let g = Vec2::new(s(0.5, 0.0) - s(-0.5, 0.0), s(0.0, 0.5) - s(0.0, -0.5));
        let deg = g.length().atan().to_degrees();
        // (free-form ground slides when steep, whatever it is made of: a battered wall is no floor)
        let terrain = mat == MASON || matches!(crate::voxel::family(mat), crate::voxel::Family::Terrain);
        (deg, Vec3::new(-g.x, 0.0, -g.y).normalize_or_zero(), terrain || blocks)
    }
    fn surface(&self, p: Vec3, depth: f32) -> &'static str {
        if depth > 0.05 {
            return "water";
        }
        match self.ground_y(p.x, p.z, p.y) {
            Some((_, m)) => crate::voxel::mat(m).map(|d| d.name).unwrap_or("stone"),
            None => "deck",
        }
    }
    fn water_depth(&self, p: Vec3) -> f32 {
        let mut c = (p / VOXEL).floor().as_ivec3();
        if self.wtr.get(c) == 0 {
            return 0.0;
        }
        let mut n = 0;
        while self.wtr.get(c + IVec3::Y) > 0 && n < 12 {
            c += IVec3::Y;
            n += 1;
        }
        ((c.y as f32 + self.wtr.get(c) as f32 / 255.0) * VOXEL - p.y).max(0.0)
    }
    /// A grabbable ledge ahead: (hang feet position, climb target).
    fn ledge(&self, c: &PfCfg, p: Vec3, dir: Vec3) -> Option<(Vec3, Vec3)> {
        if !self.hits(p + dir * 0.12) {
            return None;
        }
        let f = p + dir * (self.r + 0.22);
        let (cx, cz) = ((f.x / VOXEL).floor() as i32, (f.z / VOXEL).floor() as i32);
        let hi = ((p.y + c.ledge_hi * self.h) / VOXEL).floor() as i32;
        let lo = ((p.y + c.ledge_lo * self.h) / VOXEL).floor() as i32;
        for cy in (lo..=hi).rev() {
            if self.w.solid(IVec3::new(cx, cy, cz)) && !self.w.solid(IVec3::new(cx, cy + 1, cz)) {
                let top = (cy + 1) as f32 * VOXEL;
                let target = Vec3::new(f.x, top, f.z) + dir * 0.08;
                if self.hits(target) || self.hits(Vec3::new(p.x, top + 0.05, p.z)) {
                    return None;
                }
                return Some((Vec3::new(p.x, top - self.h * 0.92, p.z), target));
            }
        }
        None
    }
}

fn stick_world(p: &Pad, cam_yaw: f32) -> (Vec3, f32) {
    let m = p.stick.length().min(1.0);
    if m < 0.12 {
        return (Vec3::ZERO, 0.0);
    }
    let s = p.stick / p.stick.length();
    let d = if p.world { Vec3::new(s.x, 0.0, -s.y) } else { fwd(cam_yaw) * s.y + Vec3::new(cam_yaw.cos(), 0.0, -cam_yaw.sin()) * s.x };
    (d.normalize_or_zero(), m)
}

fn emit(pf: &mut Platformer, out: &mut Vec<PfEvent>, e: PfEvent) {
    pf.events.push_back(format!("{}@{}", e.tag(), pf.ticks));
    while pf.events.len() > 32 {
        pf.events.pop_front();
    }
    out.push(e);
}

/// Damage with i-frames and knockback; at zero health a life is lost and the hero respawns.
pub fn hurt(c: &PfCfg, pf: &mut Platformer, pos: Vec3, wedges: u8, from: Option<Vec3>, out: &mut Vec<PfEvent>) {
    if pf.iframes > 0.0 || pf.st == St::Dead || wedges == 0 {
        return;
    }
    pf.hp = pf.hp.saturating_sub(wedges);
    pf.iframes = c.iframes_s;
    let hp = pf.hp;
    emit(pf, out, PfEvent::Hurt { wedges, hp, pos });
    if pf.hp == 0 {
        pf.lives = pf.lives.saturating_sub(1);
        let lives = pf.lives;
        emit(pf, out, PfEvent::Died { lives, pos });
        pf.set(St::Dead);
        pf.vel = Vec3::ZERO;
        return;
    }
    let away = from.map(|f| hz(pos - f).normalize_or_zero()).filter(|d| *d != Vec3::ZERO).unwrap_or(-fwd(pf.facing));
    pf.vel = away * c.knockback_h + Vec3::Y * c.knockback_v;
    pf.facing = yaw_of(-away);
    pf.grounded = false;
    pf.set(St::Hurt);
}

/// One fixed tick of the controller.
pub fn step(c: &PfCfg, pf: &mut Platformer, pos: &mut Vec3, p: &Pad, prev: &Pad, cam_yaw: f32, env: &Env, out: &mut Vec<PfEvent>) {
    let dt = TICK;
    pf.ticks += 1;
    pf.st_t += dt;
    pf.air_t += dt;
    pf.chain_t += dt;
    pf.buf_t += dt;
    pf.wall_t += dt;
    pf.regrab_t += dt;
    pf.iframes = (pf.iframes - dt).max(0.0);
    let jump_pressed = p.jump && !prev.jump;
    let crouch_pressed = p.crouch && !prev.crouch;
    let attack_pressed = p.attack && !prev.attack;
    if jump_pressed {
        pf.buf_t = 0.0;
    }
    let (wish, mag) = stick_world(p, cam_yaw);
    pf.depth = env.water_depth(*pos);
    let wade = if pf.depth > c.wade_min_depth { c.wade_speed_mul } else { 1.0 };
    let max = c.run_speed * wade;
    let want_jump = pf.buf_t <= c.buffer_s;
    let st = pf.st;
    let mut h = hz(pf.vel);
    let mut vy = pf.vel.y;
    // ---- ground states ----
    if matches!(st, St::Idle | St::Run | St::Crouch | St::Skid | St::Punch | St::BellySlide | St::PoundLand | St::Slide) {
        let (deg, down, can) = env.slope(*pos, c.slide_on_blocks);
        pf.slope_deg = deg;
        pf.downhill = down;
        if !pf.grounded {
            pf.coyote_ok = st != St::Slide;
            pf.set(St::Fall);
        } else if want_jump && !matches!(st, St::Punch | St::Skid) {
            pf.buf_t = 9.0;
            ground_jump(c, pf, &mut h, &mut vy, wish, mag, p.crouch, *pos, out);
        } else if attack_pressed && matches!(st, St::Idle | St::Run | St::Crouch) {
            if pf.speed >= c.dive_min_speed {
                h = fwd(pf.facing) * (pf.speed + c.dive_boost).max(c.dive_min_speed);
                vy = c.dive_vy;
                pf.grounded = false;
                pf.set(St::Dive);
                emit(pf, out, PfEvent::Attack { n: 0, pos: *pos });
            } else {
                pf.punch_n = 1;
                pf.set(St::Punch);
                emit(pf, out, PfEvent::Attack { n: 1, pos: *pos });
            }
        } else if can && deg > c.slide_deg && st != St::Slide {
            pf.set(St::Slide);
        } else {
            match st {
                St::Skid => {
                    pf.speed = approach(pf.speed, 0.0, c.skid_decel * dt);
                    if pf.speed <= 0.6 {
                        pf.facing = yaw_of(if mag > 0.0 { wish } else { pf.skid_dir });
                        pf.speed = 1.0;
                        pf.set(St::Run);
                    }
                    h = fwd(pf.facing) * pf.speed;
                }
                St::Punch => {
                    pf.speed = approach(pf.speed, 0.0, c.decel * dt);
                    let lunge = if pf.st_t < 0.08 { c.punch_lunge } else { 0.0 };
                    h = fwd(pf.facing) * (pf.speed + lunge);
                    if attack_pressed && pf.st_t > 0.07 && pf.punch_n < 3 {
                        pf.punch_n += 1;
                        pf.st_t = 0.0;
                        let n = pf.punch_n;
                        emit(pf, out, PfEvent::Attack { n, pos: *pos });
                    } else if pf.st_t > c.punch_s * if pf.punch_n == 3 { 1.5 } else { 1.0 } {
                        pf.punch_n = 0;
                        pf.set(St::Idle);
                    }
                }
                St::BellySlide => {
                    pf.speed = approach(pf.speed, 0.0, c.belly_decel * dt);
                    h = fwd(pf.facing) * pf.speed;
                    if pf.speed < 0.4 && pf.st_t > 0.3 {
                        pf.set(St::Idle);
                    }
                }
                St::PoundLand => {
                    h = Vec3::ZERO;
                    pf.speed = 0.0;
                    if pf.st_t > c.pound_land_s {
                        pf.set(St::Idle);
                    }
                }
                St::Slide => {
                    let along = (deg.to_radians()).sin();
                    h += pf.downhill * c.slide_accel * along * dt + wish * mag * 4.0 * dt;
                    h = h.clamp_length_max(c.slide_max_speed);
                    if h.length() > 0.3 {
                        pf.facing = yaw_of(h);
                    }
                    pf.speed = h.length();
                    if deg < c.slide_exit_deg || !can {
                        h = h * (1.0 - 6.0 * dt);
                        pf.speed = h.length();
                        if pf.speed < 3.0 {
                            pf.set(if pf.speed > 0.3 { St::Run } else { St::Idle });
                        }
                    }
                }
                _ => {
                    // Idle / Run / Crouch: momentum, turn rate falling with speed, skids
                    if p.crouch {
                        pf.speed = approach(pf.speed, 0.0, c.decel * 1.3 * dt);
                        pf.set(St::Crouch);
                    } else if mag > 0.0 {
                        let f = fwd(pf.facing);
                        if wish.dot(f) < c.skid_dot && pf.speed > c.skid_min_speed {
                            pf.skid_dir = wish;
                            pf.set(St::Skid);
                        } else {
                            let k = (pf.speed / c.run_speed).clamp(0.0, 1.0);
                            let rate = (c.turn_rate_fast_deg + (c.turn_rate_slow_deg - c.turn_rate_fast_deg) * k).to_radians();
                            let d = wrap(yaw_of(wish) - pf.facing);
                            pf.facing = wrap(pf.facing + d.clamp(-rate * dt, rate * dt));
                            // a sharp turn bleeds speed
                            let align = fwd(pf.facing).dot(wish).max(0.0);
                            let target = mag * max * (0.35 + 0.65 * align);
                            pf.speed = approach(pf.speed, target, if pf.speed < target { c.accel } else { c.decel } * dt);
                            pf.set(St::Run);
                        }
                    } else {
                        pf.speed = approach(pf.speed, 0.0, c.decel * dt);
                        pf.set(if pf.speed > 0.2 { St::Run } else { St::Idle });
                    }
                    h = fwd(pf.facing) * pf.speed;
                }
            }
        }
        if pf.st == St::Skid && want_jump {
            // side flip out of a skid
            pf.buf_t = 9.0;
            let d = if mag > 0.0 { wish } else { pf.skid_dir };
            pf.facing = yaw_of(d);
            h = d * c.side_flip_speed;
            vy = c.side_flip_vy;
            pf.grounded = false;
            pf.set(St::SideFlip);
            emit(pf, out, PfEvent::Jumped { kind: "side_flip", pos: *pos });
        }
    }
    // ---- air, ledge and special states ----
    match pf.st {
        St::PoundHang => {
            h = Vec3::ZERO;
            vy = 0.0;
            if pf.st_t >= c.pound_hang_s {
                pf.set(St::PoundDrop);
                vy = c.pound_vy;
            }
        }
        St::PoundDrop => {
            h = Vec3::ZERO;
            vy = c.pound_vy;
        }
        St::LedgeHang => {
            h = Vec3::ZERO;
            vy = 0.0;
            *pos = pf.ledge.0;
            let f = fwd(pf.facing);
            if jump_pressed || (mag > 0.5 && wish.dot(f) > 0.5 && pf.st_t > 0.2) {
                pf.set(St::LedgeClimb);
            } else if crouch_pressed || (mag > 0.5 && wish.dot(f) < -0.5) {
                pf.regrab_t = 0.0;
                pf.set(St::Fall);
            }
        }
        St::LedgeClimb => {
            let t = (pf.st_t / c.ledge_climb_s).min(1.0);
            let (a, b) = pf.ledge;
            let up = (t / 0.6).min(1.0);
            let over = ((t - 0.45) / 0.55).clamp(0.0, 1.0);
            *pos = Vec3::new(a.x + (b.x - a.x) * over, a.y + (b.y - a.y) * (1.0 - (1.0 - up) * (1.0 - up)), a.z + (b.z - a.z) * over);
            h = Vec3::ZERO;
            vy = 0.0;
            if t >= 1.0 {
                *pos = b;
                pf.grounded = true;
                pf.speed = 0.0;
                pf.fall_top = pos.y;
                pf.set(St::Idle);
            }
        }
        St::Dead => {
            h = Vec3::ZERO;
            vy = 0.0;
            if pf.st_t >= c.respawn_s {
                *pos = pf.spawn;
                pf.facing = pf.spawn_yaw;
                pf.hp = c.wedges;
                pf.iframes = c.iframes_s;
                pf.fall_top = pos.y;
                pf.set(St::Fall);
            }
        }
        s if s.airborne() => {
            // variable height: letting go of jump while rising cuts the jump
            if s == St::Jump && !p.jump && vy > 0.0 && !pf.cut {
                vy *= c.jump_cut;
                pf.cut = true;
            }
            let g = if s == St::LongJump { c.long_jump_gravity } else { 1.0 };
            vy = (vy + c.gravity * g * dt).max(c.max_fall);
            if pf.depth > 0.6 * c.height {
                // TODO swimming: deep water floats the hero at the surface for now
                vy = vy.max(1.5).min(2.0 * (pf.depth - 0.6 * c.height) + 0.5);
            }
            // air control keeps momentum: it steers, it never brakes a fast jump to run speed
            let ctrl = match s {
                St::LongJump | St::Dive => 0.3,
                St::Backflip | St::SideFlip | St::Hurt => 0.5,
                _ => 1.0,
            };
            if mag > 0.0 && s != St::Hurt {
                let before = h.length();
                h += wish * mag * c.air_accel * ctrl * dt;
                h = h.clamp_length_max(before.max(max * mag));
                if matches!(s, St::Jump | St::Fall | St::WallKick) {
                    let d = wrap(yaw_of(wish) - pf.facing);
                    let r = c.air_turn_deg.to_radians() * dt;
                    pf.facing = wrap(pf.facing + d.clamp(-r, r));
                }
            }
            // triggers need the hero airborne at the tick start: the crouch that made a long jump
            // this tick is not a ground pound
            if crouch_pressed && st.airborne() && !matches!(s, St::Hurt | St::Dive) {
                pf.set(St::PoundHang);
                emit(pf, out, PfEvent::Jumped { kind: "ground_pound", pos: *pos });
                h = Vec3::ZERO;
                vy = 0.0;
            } else if attack_pressed && matches!(s, St::Jump | St::Fall | St::SideFlip | St::WallKick) && h.length() >= c.dive_min_speed * 0.6 {
                h = fwd(pf.facing) * (h.length() + c.dive_boost).max(c.dive_min_speed);
                vy = c.dive_vy.max(vy);
                pf.set(St::Dive);
                emit(pf, out, PfEvent::Attack { n: 0, pos: *pos });
            } else if jump_pressed && st.airborne() && pf.wall_t <= c.wall_kick_window_s && !matches!(s, St::Dive | St::Hurt) {
                pf.facing = yaw_of(pf.wall_n);
                h = pf.wall_n * c.wall_kick_speed;
                vy = c.wall_kick_vy;
                pf.wall_t = 9.0;
                pf.fall_top = pos.y;
                pf.cut = true;
                pf.set(St::WallKick);
                emit(pf, out, PfEvent::WallKick { pos: *pos });
                emit(pf, out, PfEvent::Jumped { kind: "wall_kick", pos: *pos });
            } else if s == St::Fall && pf.coyote_ok && pf.air_t <= c.coyote_s && want_jump {
                pf.buf_t = 9.0;
                ground_jump(c, pf, &mut h, &mut vy, wish, mag, false, *pos, out);
            } else if matches!(s, St::Jump | St::Fall | St::WallKick | St::SideFlip | St::Backflip) && vy <= 1.5 && pf.regrab_t > c.ledge_regrab_s {
                if let Some(l) = env.ledge(c, *pos, fwd(pf.facing)) {
                    pf.ledge = l;
                    *pos = l.0;
                    h = Vec3::ZERO;
                    vy = 0.0;
                    pf.fall_top = pos.y;
                    pf.set(St::LedgeHang);
                }
            }
        }
        _ => {}
    }
    // ---- move ----
    let air = pf.st.airborne();
    let held = matches!(pf.st, St::LedgeHang | St::LedgeClimb | St::Dead);
    let was_grounded = pf.grounded;
    if !held {
        if !air {
            vy = if pf.grounded { 0.0 } else { vy };
        }
        let step_up = if air { 0.0 } else { c.step_up };
        let hit = env.mv(pos, (h + Vec3::Y * vy) * dt, step_up);
        if let Some(n) = hit.wall {
            if air {
                pf.wall_t = 0.0;
                pf.wall_n = n;
                // only the velocity into the wall stops
                h -= n * h.dot(n).min(0.0);
            } else if !matches!(pf.st, St::Slide) {
                pf.speed *= 0.9;
            }
        }
        if hit.ceiling && vy > 0.0 {
            vy = 0.0;
        }
        let mut ground = hit.ground && vy <= 0.0;
        if !ground && !air && was_grounded && vy <= 0.0 {
            ground = env.snap(pos, c.snap_down);
        }
        if !ground && vy <= 0.0 {
            ground = env.on_ground(*pos);
        }
        pf.grounded = ground;
    }
    if pf.grounded {
        pf.air_t = 0.0;
    } else if !held {
        pf.fall_top = pf.fall_top.max(pos.y);
    }
    // ---- landing ----
    if pf.grounded && air {
        let impact = (-vy).max(0.0);
        emit(pf, out, PfEvent::Landed { impact, pos: *pos });
        let drop = pf.fall_top - pos.y;
        let s = pf.st;
        pf.speed = h.dot(fwd(pf.facing)).max(0.0);
        match s {
            St::PoundDrop => {
                emit(pf, out, PfEvent::GroundPoundImpact { pos: *pos });
                pf.set(St::PoundLand);
            }
            St::Dive => pf.set(St::BellySlide),
            St::Jump => {
                pf.chain_t = 0.0;
                if pf.jump_n >= 3 {
                    pf.jump_n = 0;
                }
                pf.set(if pf.speed > 0.2 { St::Run } else { St::Idle });
            }
            St::Hurt => {
                pf.jump_n = 0;
                pf.speed = 0.0;
                pf.set(St::Idle);
            }
            _ => {
                pf.jump_n = 0;
                pf.set(if pf.speed > 0.2 { St::Run } else { St::Idle });
            }
        }
        vy = 0.0;
        h = fwd(pf.facing) * pf.speed;
        if s == St::BellySlide || s == St::Dive {
            h = fwd(pf.facing) * pf.speed;
        }
        if drop > c.fall_damage_m && pf.depth < 0.3 {
            let extra = ((drop - c.fall_damage_m) / c.fall_damage_extra_m.max(0.1)) as u8;
            hurt(c, pf, *pos, c.fall_damage_wedges.saturating_add(extra), None, out);
            if pf.st == St::Hurt {
                pf.vel = Vec3::ZERO;
                pf.grounded = true;
                pf.set(St::PoundLand);
                h = Vec3::ZERO;
            }
        }
        pf.fall_top = pos.y;
    } else if pf.grounded && pf.st == St::Hurt && pf.st_t > c.hurt_s {
        pf.set(St::Idle);
    }
    if pf.st == St::Hurt && pf.grounded && pf.st_t > c.hurt_s {
        pf.set(St::Idle);
    }
    if pf.st != St::Dead && pf.st != St::Hurt {
        pf.vel = h + Vec3::Y * vy;
    } else if pf.st == St::Hurt {
        pf.vel = Vec3::new(h.x, vy, h.z);
    }
    // ---- footsteps, in step with the run cycle ----
    pf.surface = env.surface(*pos, pf.depth);
    if pf.grounded && matches!(pf.st, St::Run | St::Skid) {
        let before = (pf.run_phase / PI).floor();
        pf.run_phase += hz(pf.vel).length() * dt / c.stride_m * PI;
        if (pf.run_phase / PI).floor() != before {
            let surface = pf.surface;
            emit(pf, out, PfEvent::Footstep { surface, pos: *pos });
        }
    }
    // a fall out of the world costs a life
    if pos.y < -20.0 && pf.st != St::Dead {
        pf.iframes = 0.0;
        let hp = pf.hp;
        hurt(c, pf, *pos, hp, None, out);
    }
}

#[allow(clippy::too_many_arguments)]
fn ground_jump(c: &PfCfg, pf: &mut Platformer, h: &mut Vec3, vy: &mut f32, wish: Vec3, mag: f32, crouch: bool, pos: Vec3, out: &mut Vec<PfEvent>) {
    let f = fwd(pf.facing);
    pf.grounded = false;
    pf.cut = false;
    pf.fall_top = pos.y;
    if pf.st == St::Slide {
        // the slope jump keeps the slide's speed
        *vy = c.slide_jump_vy;
        pf.jump_n = 0;
        pf.cut = true;
        pf.set(St::Jump);
        emit(pf, out, PfEvent::Jumped { kind: "slope", pos });
        return;
    }
    if crouch && pf.speed >= c.long_jump_min_speed {
        *h = f * (pf.speed * c.long_jump_mul).clamp(c.long_jump_min_speed, c.long_jump_max_speed);
        *vy = c.long_jump_vy;
        pf.jump_n = 0;
        pf.set(St::LongJump);
        emit(pf, out, PfEvent::Jumped { kind: "long_jump", pos });
    } else if crouch {
        *h = -f * c.backflip_back;
        *vy = c.backflip_vy;
        pf.jump_n = 0;
        pf.set(St::Backflip);
        emit(pf, out, PfEvent::Jumped { kind: "backflip", pos });
    } else {
        let n = if pf.chain_t <= c.chain_window_s && pf.jump_n < 3 && (pf.jump_n < 2 || pf.speed >= c.triple_min_speed) { pf.jump_n + 1 } else { 1 };
        pf.jump_n = n;
        *vy = c.jump_v[(n - 1) as usize];
        if mag > 0.0 && n < 3 {
            // a standing jump can still be aimed a little
            let d = wrap(yaw_of(wish) - pf.facing);
            if pf.speed < 1.0 {
                pf.facing = wrap(pf.facing + d);
            }
        }
        *h = fwd(pf.facing) * pf.speed;
        pf.set(St::Jump);
        pf.st_t = 0.0;
        emit(pf, out, PfEvent::Jumped { kind: ["single", "double", "triple"][(n - 1) as usize], pos });
    }
}

/// Reads keyboard, mouse and gamepad into a pad frame (scripted frames win, see [`tick`]).
fn device_pad(keys: &ButtonInput<KeyCode>, mouse: &ButtonInput<MouseButton>, pads: &Query<&Gamepad>, scroll: &AccumulatedMouseScroll) -> Pad {
    let k = |c: KeyCode| keys.pressed(c);
    let mut stick = Vec2::new((k(KeyCode::KeyD) as i32 - k(KeyCode::KeyA) as i32) as f32, (k(KeyCode::KeyW) as i32 - k(KeyCode::KeyS) as i32) as f32);
    let mut pad = Pad {
        jump: k(KeyCode::Space),
        crouch: k(KeyCode::ShiftLeft) || k(KeyCode::KeyC),
        attack: mouse.pressed(MouseButton::Left) || k(KeyCode::KeyF),
        cam_step: keys.just_pressed(KeyCode::KeyE) as i8 - keys.just_pressed(KeyCode::KeyQ) as i8,
        recentre: keys.just_pressed(KeyCode::KeyR),
        zoom: keys.just_pressed(KeyCode::KeyZ) || scroll.delta.y.abs() > 0.0,
        ..default()
    };
    for g in pads.iter() {
        let l = g.left_stick();
        if l.length() > stick.length() {
            stick = l;
        }
        pad.cam += g.right_stick();
        pad.jump |= g.pressed(GamepadButton::South);
        pad.crouch |= g.pressed(GamepadButton::LeftTrigger2) || g.pressed(GamepadButton::RightTrigger2);
        pad.attack |= g.pressed(GamepadButton::West);
        pad.recentre |= g.just_pressed(GamepadButton::RightThumb);
        pad.zoom |= g.just_pressed(GamepadButton::North);
        pad.cam_step += g.just_pressed(GamepadButton::RightTrigger) as i8 - g.just_pressed(GamepadButton::LeftTrigger) as i8;
    }
    if stick.length() > 1.0 {
        stick = stick.normalize();
    }
    pad.stick = stick;
    pad
}

pub struct PlatformerPlugin;
impl Plugin for PlatformerPlugin {
    fn build(&self, app: &mut App) {
        // engine boots register nothing (K1: early resources and entities shift the shots)
        let Some(id) = character() else { return };
        let cfg: PfCfg = read_data(id, "controller");
        app.insert_resource(cfg)
            .init_resource::<PfInput>()
            .init_resource::<crate::platformer_cam::PfCam>()
            .add_message::<PfEvent>()
            .add_systems(
                Update,
                (attach, tick, crate::platformer_cam::follow, crate::craft_hero::animate, crate::craft_hero::puffs)
                    .chain()
                    .after(crate::move_player)
                    .before(crate::shots::run_shots)
                    .run_if(crate::game::cam_follows),
            );
    }
}

/// Gives the player entity the controller and the crafted hero (once), and hides the mannequin.
#[allow(clippy::too_many_arguments)]
fn attach(
    mut commands: Commands,
    cfg: Res<PfCfg>,
    mut pq: Query<(Entity, &Transform, &mut Player, &mut Visibility), Without<Platformer>>,
    mut named: Query<(&Name, &mut Visibility), (Added<Name>, Without<Player>)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    for (n, mut v) in &mut named {
        if n.as_str() == "Player character" {
            *v = Visibility::Hidden;
        }
    }
    for (e, tf, mut pl, mut vis) in &mut pq {
        let yaw = pl.body_yaw;
        pl.mode = crate::player::Move::Walk;
        *vis = Visibility::Visible;
        commands.entity(e).insert(Platformer::new(&cfg, tf.translation, yaw));
        crate::craft_hero::spawn(&mut commands, e, character().unwrap_or("explorer"), &mut meshes, &mut mats);
    }
}

/// Runs the controller on fixed ticks: one per frame on the capture clock (frozen while a capture
/// settles), else 60 Hz from virtual time.
#[allow(clippy::too_many_arguments)]
fn tick(
    time: Res<Time<Virtual>>,
    session: Res<crate::runtime::Session>,
    cap: Option<Res<crate::shots::Capture>>,
    cfg: Res<PfCfg>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    scroll: Res<AccumulatedMouseScroll>,
    pads: Query<&Gamepad>,
    mut inp: ResMut<PfInput>,
    cam: Res<crate::platformer_cam::PfCam>,
    (vw, wtr, mason): (Res<Vw>, Res<Wtr>, Option<Res<crate::mason::Mason>>),
    cols: Query<&PieceCollider>,
    floors: Query<&PieceFloor>,
    mut pq: Query<(&mut Transform, &mut Player, &mut Platformer)>,
    mut ev: MessageWriter<PfEvent>,
    mut acc: Local<f32>,
) {
    DRIVING.store(session.playing(), Relaxed);
    inp.ticked = 0;
    if !session.playing() || session.paused() || cap.as_ref().is_some_and(|c| c.busy()) {
        return;
    }
    let Ok((mut tf, mut pl, mut pf)) = pq.single_mut() else { return };
    let n = if crate::shots::clock_on() {
        (time.delta_secs() > 0.0) as u32
    } else {
        *acc += time.delta_secs().min(0.1);
        let n = (*acc / TICK).floor() as u32;
        *acc -= n as f32 * TICK;
        n.min(6)
    };
    let n = if inp.lockstep { n.min(inp.script.len() as u32) } else { n };
    if n == 0 {
        return;
    }
    inp.ticked = n;
    let mut pos = tf.translation;
    // a teleport (agent API, respawn, New Game) restarts the body where it was put
    if (pos - pf.last_pos).length() > 0.4 {
        pf.vel = Vec3::ZERO;
        pf.speed = 0.0;
        pf.fall_top = pos.y;
        pf.grounded = false;
        pf.set(St::Fall);
    }
    let near = |c: Vec2| (c - pos.xz()).length_squared() < 24.0 * 24.0;
    let env = Env {
        w: &vw.0,
        wtr: &wtr.0,
        cols: cols.iter().flat_map(|c| c.0.iter()).filter(|o| near(o.c)).copied().collect(),
        floors: floors.iter().flat_map(|f| f.0.iter()).filter(|f| near(f.c)).copied().collect(),
        mason: mason.as_ref().map(|m| m.near(pos, 4.0)).unwrap_or_default(),
        r: cfg.radius,
        h: cfg.height,
    };
    let mut out = Vec::new();
    for _ in 0..n {
        let pad = inp.script.pop_front().unwrap_or_else(|| device_pad(&keys, &mouse, &pads, &scroll));
        inp.prev = inp.cur;
        inp.cur = pad;
        if let Some((w, from)) = inp.hurt.take() {
            hurt(&cfg, &mut pf, pos, w, from, &mut out);
        }
        let (cur, prev) = (inp.cur, inp.prev);
        step(&cfg, &mut pf, &mut pos, &cur, &prev, cam.yaw, &env, &mut out);
    }
    for e in out {
        ev.write(e);
    }
    pf.last_pos = pos;
    tf.translation = pos;
    tf.rotation = Quat::from_rotation_y(pf.facing);
    pl.vel = pf.vel;
    pl.body_yaw = pf.facing;
}

/// Agent API `player.input`: queues `frames` ticks of `{buttons, stick}` (or a `seq` of such
/// steps). Returns the frames queued, or an error text.
pub fn queue_input(world: &mut bevy::ecs::world::World, p: &Value) -> Result<usize, String> {
    let Some(mut inp) = world.get_resource_mut::<PfInput>() else {
        return Err("the platformer controller is off (a game.json with \"controller\": \"platformer\" turns it on)".into());
    };
    let steps: Vec<&Value> = match p.get("seq").and_then(|s| s.as_array()) {
        Some(a) => a.iter().collect(),
        None => vec![p],
    };
    if p.get("release").and_then(|v| v.as_bool()) == Some(true) {
        inp.lockstep = false;
        inp.script.clear();
        return Ok(0);
    }
    let mut n = 0;
    for s in steps {
        let frames = s.get("frames").and_then(|v| v.as_u64()).unwrap_or(1).min(3600) as usize;
        let st = s.get("stick").and_then(|v| v.as_array()).map(|a| Vec2::new(a.first().and_then(|x| x.as_f64()).unwrap_or(0.0) as f32, a.get(1).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32)).unwrap_or(Vec2::ZERO);
        let b: Vec<&str> = s.get("buttons").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default();
        for unknown in b.iter().filter(|x| !["jump", "crouch", "attack", "cam_left", "cam_right", "recentre", "zoom"].contains(x)) {
            return Err(format!("unknown button {unknown}"));
        }
        let has = |x: &str| b.contains(&x);
        let cam = s.get("cam").and_then(|v| v.as_array()).map(|a| Vec2::new(a.first().and_then(|x| x.as_f64()).unwrap_or(0.0) as f32, a.get(1).and_then(|x| x.as_f64()).unwrap_or(0.0) as f32)).unwrap_or(Vec2::ZERO);
        let world_axes = s.get("space").and_then(|v| v.as_str()) == Some("world");
        for i in 0..frames {
            inp.script.push_back(Pad {
                stick: st,
                jump: has("jump"),
                crouch: has("crouch"),
                attack: has("attack"),
                world: world_axes,
                cam,
                // camera steps and toggles fire on the first frame of a step only
                cam_step: if i == 0 { has("cam_right") as i8 - has("cam_left") as i8 } else { 0 },
                recentre: i == 0 && has("recentre"),
                zoom: i == 0 && has("zoom"),
            });
        }
        n += frames;
    }
    inp.lockstep |= n > 0;
    if let Some(w) = p.get("hurt").and_then(|v| v.as_u64()) {
        inp.hurt = Some((w.min(255) as u8, None));
    }
    Ok(n)
}
/// Frames still queued (the `player.input` job waits for zero).
pub fn queued(world: &bevy::ecs::world::World) -> usize {
    world.get_resource::<PfInput>().map(|i| i.script.len()).unwrap_or(0)
}
/// The platformer part of `player.state` (None when off).
pub fn state_json(world: &mut bevy::ecs::world::World) -> Option<Value> {
    let mut q = world.query::<(&Transform, &Platformer)>();
    q.single(world).ok().map(|(t, p)| p.json(t.translation))
}
