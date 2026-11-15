//! `--script <file.wps>`: plays a scripted input session through the real interactive
//! systems on the demo world (built as `--shots` builds it) and checks the results.
//!
//! The window is a capture window (behind everything, never focused, see main.rs). Script
//! mode stands in for the cursor grab and the window focus (`grabbed()` and the focus gates
//! in main.rs), so `interact`, `tool_keys` and `move_player` take input without touching
//! the real cursor. Buttons and keys are injected into `ButtonInput` in PreUpdate after
//! Bevy's input update, which only clears the `just_*` sets: a pressed button stays held
//! until the script releases it. The camera rig is posed after `camera_follow`, exactly
//! where `--shots` poses it, so the tools aim with the centre ray of the posed camera.
//!
//! One step per line, `#` starts a comment.
//! Points: terms joined by `+` / `-`: `(x,y,z)`, an anchor (`ach` = chapter house origin,
//! `adoor` `ahall` `atower` `atop` `afront` `asite` `hamlet` `village` `side` `down` `g0`),
//! `player`, `cam`, or `@Piece` (bounds centre of the newest piece of that def; `.p0`.. its
//! points, `.f0`.. its floors, `.lo` `.hi`), each optionally scaled (`25*side`). A `^h`
//! suffix puts the point h m above the terrain there, `~h` above the top solid voxel.
//! Piece names: the def name with `_` for spaces, or the def's short name (use the short
//! name inside points: `-` splits terms).
//!
//!   pick [ROW/]Name           select a catalogue entry (as the panel's pick does)
//!   cam <eye> <target>        pose the camera rig; `view <name>` uses a `--shots` view
//!   camoff                    hand the camera back to the player follow
//!   press|release <btn>       lmb rmb mmb or a KeyCode name (KeyE ShiftLeft Comma ...)
//!   tap <btn> [frames]        press, hold, release
//!   drag <eye> <from> <to>    LMB drag of the centre ray from one target to the other
//!   wait <frames>
//!   undo <n>|all  redo <n>|all   taps Y / Shift+Y (all = back to the script's start)
//!   ruin <0..1> | apply | deselect   arch tool ruin | the panel's "Apply to selected"
//!   grab on|off               simulated cursor grab (off = a free cursor, e.g. on the panel)
//!   kb on|off                 simulated panel keyboard capture (a text box has the keys)
//!   player <point> walk|fly   teleport the player's feet and set the move mode
//!   let <name> = <value>
//!   expect <quantity> <op> <value> [tol]   ops == != < <= > >= ~= (|a-b| <= tol)
//!   expect msg ~ <text>       a status message since the last press contains the text
//!   shot <name>               screenshot to <script dir>/out/<name>.png
//!   log <text>
//! Quantities: pieces, pieces:Name, undo, redo, sel, moving, feet, walk, ruin:Name, yaw:Name (deg), floors:Name,
//! ledges:Name (floors of the newest Name that `floor_under` stands the player on),
//! vox@P (material of the top solid voxel at or below P), ground@P (its top), floor@P
//! (piece floor under feet at P, -999 = none), x@P y@P z@P. Values: a number, a `let`
//! name, `name+N` / `name-N`, or a quantity.

use crate::state::*;
use crate::{arch, player, voxel};
use bevy::app::AppExit;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};
use bevy::window::PrimaryWindow;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

static GRAB: AtomicBool = AtomicBool::new(true);
/// `cursor x y` / `cursor tex N`: the simulated mouse pointer (logical px) the paint palette's
/// clicks read in script mode; `cursor off` takes it away
static CURSOR: std::sync::Mutex<Option<Vec2>> = std::sync::Mutex::new(None);
/// `wheel n`: notches main.rs `read_wheel` turns the mouse wheel by the next frame
static WHEEL: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

/// The script's wheel notches for this frame (taken once).
pub fn take_wheel() -> i32 {
    if active() { WHEEL.swap(0, std::sync::atomic::Ordering::Relaxed) } else { 0 }
}

/// The key `type` taps for a character.
fn type_key(c: char) -> Option<KeyCode> {
    use KeyCode::*;
    Some(match c {
        '0' => Digit0,
        '1' => Digit1,
        '2' => Digit2,
        '3' => Digit3,
        '4' => Digit4,
        '5' => Digit5,
        '6' => Digit6,
        '7' => Digit7,
        '8' => Digit8,
        '9' => Digit9,
        ',' => Comma,
        '.' => Period,
        'x' => KeyX,
        '/' => Slash,
        '-' => Minus,
        _ => return None,
    })
}

/// The simulated pointer (script mode only).
pub fn cursor() -> Option<Vec2> {
    if active() { CURSOR.lock().ok().and_then(|c| *c) } else { None }
}

pub fn args_script() -> Option<String> {
    let a: Vec<String> = std::env::args().collect();
    a.iter().position(|s| s == "--script").and_then(|i| a.get(i + 1).cloned())
}

/// The script has `shot` ops: it runs on the capture clock (shots.rs), which steps game time
/// only on frames the world is ready (and the steps only run on those), from the script start.
static CAPTURE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn capture_clock() -> bool {
    CAPTURE.load(std::sync::atomic::Ordering::Relaxed)
}
pub fn started() -> bool {
    STARTED.load(std::sync::atomic::Ordering::Relaxed)
}

/// True for the whole process when it runs a `--script`.
pub fn active() -> bool {
    static A: OnceLock<bool> = OnceLock::new();
    *A.get_or_init(|| args_script().is_some() || crate::serve::port().is_some())
}

/// The simulated cursor grab (script mode only).
pub fn grabbed() -> bool {
    active() && GRAB.load(Ordering::Relaxed)
}

/// `pointer on`: pointer mode (and its Unreal-style navigation) runs in this script.
static POINTER: AtomicBool = AtomicBool::new(false);

pub fn pointer() -> bool {
    active() && POINTER.load(Ordering::Relaxed)
}

/// Raw mouse input, as the window sends it (`rawpress`, `rawrelease`, `rawmove`): it goes
/// through Bevy's input reading like a real mouse, so pointer-mode navigation sees it.
#[derive(SystemParam)]
pub struct RawMouse<'w, 's> {
    btn: MessageWriter<'w, bevy::input::mouse::MouseButtonInput>,
    mv: MessageWriter<'w, bevy::input::mouse::MouseMotion>,
    win: Query<'w, 's, Entity, With<bevy::window::PrimaryWindow>>,
}

/// Named demo positions (metres) for script points.
#[derive(Resource)]
pub struct Anchors(pub Vec<(&'static str, Vec3)>);

/// The `--shots` views, for `view <name>`.
#[derive(Resource)]
pub struct Views(pub Vec<crate::shots::ShotView>);

#[derive(Clone, Copy, Debug)]
enum Btn {
    M(MouseButton),
    K(KeyCode),
}

#[derive(Clone, Debug)]
enum Op {
    Pick(String),
    /// box A B: the hand's / Select tool's box of voxels between two points
    Box(String, String),
    Cam(String, String),
    View(String),
    CamOff,
    Press(Btn),
    Release(Btn),
    Pointer(bool),
    RawBtn(MouseButton, bool),
    RawMove(Vec2),
    Wait(u32),
    Hist(bool, Option<u32>),
    Ruin(f32),
    Apply,
    Deselect,
    Grab(bool),
    Kb(bool),
    Player(String, bool),
    Let(String, String),
    Expect(String, String, String, f32),
    Msg(String),
    Toast(String),
    /// `expect ui ~ text`: this frame's guidance text (prompt, reason, Tab picker line) has it
    Ui(String),
    /// `tip on` / `tip off`: the architecture browser shows the current tile's tooltip
    Tip(bool),
    /// `dragmove on` / `off`: drag to move architecture pieces (pointer mode in the main tree)
    DragMove(bool),
    Shot(String),
    Log(String),
    Probe(String),
    /// `cursor x y` / `cursor tex N` (a paint palette swatch) / `cursor off`
    Cursor(Vec<String>),
    /// `wheel n`: the mouse wheel turns n notches (negative: the other way)
    Wheel(i32),
    /// `firegrid n P`: n Campfires in a grid round point P, 5 m apart (perf runs)
    FireGrid(u32, String),
}

struct Line {
    n: usize,
    op: Op,
}

#[derive(Resource)]
pub struct Script {
    path: String,
    steps: Vec<Line>,
    idx: usize,
    wait: u32,
    settle: u32,
    started: bool,
    frame: u32,
    pose: Option<(Vec3, Vec3)>,
    vars: HashMap<String, f32>,
    msgs: Vec<String>,
    /// undo / redo taps in progress: (taps left, redo, Y is down)
    hist: Option<(u32, bool, bool)>,
    base_undo: usize,
    /// screenshot in progress: (name, frames to wait)
    shot: Option<(String, u32)>,
    kb: bool,
    pass: u32,
    fail: u32,
    out: Vec<String>,
    done_at: Option<u32>,
    /// `--serve`: ops arrive by `script.run` (serve.rs); the app never exits when they run out
    serve: bool,
    /// serve mode: the loaded ops have all run
    done: bool,
}

impl Script {
    /// serve mode: replaces the ops with `text` (the .wps syntax), clears the log and counts.
    pub fn load(&mut self, text: &str) -> Result<usize, String> {
        let steps = parse(text)?;
        let n = steps.len();
        self.steps = steps;
        self.idx = 0;
        self.wait = 0;
        self.out.clear();
        self.pass = 0;
        self.fail = 0;
        self.done = false;
        Ok(n)
    }
    /// serve mode: the loaded ops have all run (and the start barrier has passed).
    pub fn done(&self) -> bool {
        self.done
    }
    /// (passed, failed, log lines) of the ops loaded last.
    pub fn report(&self) -> (u32, u32, &[String]) {
        (self.pass, self.fail, &self.out)
    }
    /// The camera pose the script holds (eye, target); `None` frees the camera.
    pub fn set_pose(&mut self, pose: Option<(Vec3, Vec3)>) {
        self.pose = pose;
    }
}

pub struct ScriptPlugin;

impl Plugin for ScriptPlugin {
    fn build(&self, app: &mut App) {
        let serve = crate::serve::port().is_some();
        let (path, text) = match args_script() {
            Some(path) => {
                let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("--script {path}: {e}"));
                (path, text)
            }
            // `--serve`: an empty script the API loads ops into, on the capture clock
            None if serve => ("scripts/serve.wps".to_string(), String::new()),
            None => return,
        };
        let steps = parse(&text).unwrap_or_else(|e| panic!("--script {path}: {e}"));
        // keeper K4: `WP_SERVE_CLOCK=real` keeps a `--serve` boot on the real clock (what players get),
        // for the keeper's game check; captures are then not exact. Unset: the capture clock, as before.
        let real = serve && std::env::var("WP_SERVE_CLOCK").is_ok_and(|v| v == "real");
        if (serve && !real) || steps.iter().any(|s| matches!(s.op, Op::Shot(_))) {
            CAPTURE.store(true, std::sync::atomic::Ordering::Relaxed);
            app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::ZERO));
        }
        app.insert_resource(Script {
            path,
            steps,
            idx: 0,
            wait: 0,
            settle: 0,
            started: false,
            frame: 0,
            pose: None,
            vars: HashMap::new(),
            msgs: Vec::new(),
            hist: None,
            base_undo: 0,
            shot: None,
            kb: false,
            pass: 0,
            fail: 0,
            out: Vec::new(),
            done_at: None,
            serve,
            done: false,
        })
        .add_systems(PreUpdate, tick.after(bevy::input::InputSystems));
    }
}

fn btn(s: &str) -> Option<Btn> {
    use KeyCode::*;
    let k = match s {
        "lmb" => return Some(Btn::M(MouseButton::Left)),
        "rmb" => return Some(Btn::M(MouseButton::Right)),
        "mmb" => return Some(Btn::M(MouseButton::Middle)),
        "KeyA" => KeyA, "KeyB" => KeyB, "KeyC" => KeyC, "KeyD" => KeyD, "KeyE" => KeyE, "KeyF" => KeyF,
        "KeyG" => KeyG, "KeyH" => KeyH, "KeyI" => KeyI, "KeyJ" => KeyJ, "KeyK" => KeyK, "KeyL" => KeyL,
        "KeyM" => KeyM, "KeyN" => KeyN, "KeyO" => KeyO, "KeyP" => KeyP, "KeyQ" => KeyQ, "KeyR" => KeyR,
        "KeyS" => KeyS, "KeyT" => KeyT, "KeyU" => KeyU, "KeyV" => KeyV, "KeyW" => KeyW, "KeyX" => KeyX,
        "KeyY" => KeyY, "KeyZ" => KeyZ, "Space" => Space, "ShiftLeft" => ShiftLeft,
        "ControlLeft" => ControlLeft, "AltLeft" => AltLeft, "Comma" => Comma, "Period" => Period,
        "Escape" => Escape, "Tab" => Tab, "Backspace" => Backspace, "Enter" => Enter,
        "BracketLeft" => BracketLeft, "BracketRight" => BracketRight, "Delete" => Delete,
        "Digit0" => Digit0, "Digit1" => Digit1, "Digit2" => Digit2, "Digit3" => Digit3, "Digit4" => Digit4,
        "Digit5" => Digit5, "Digit6" => Digit6, "Digit7" => Digit7, "Digit8" => Digit8, "Digit9" => Digit9,
        "Slash" => Slash, "Minus" => Minus, "F1" => F1, "F2" => F2, "F5" => F5, "F9" => F9,
        "F7" => F7, "F6" => F6, "F4" => F4, "F3" => F3, "PageUp" => PageUp, "PageDown" => PageDown,
        "ArrowRight" => ArrowRight, "ArrowLeft" => ArrowLeft, "ArrowUp" => ArrowUp, "ArrowDown" => ArrowDown,
        _ => return None,
    };
    Some(Btn::K(k))
}

fn parse(text: &str) -> Result<Vec<Line>, String> {
    let mut out = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let n = i + 1;
        let l = raw.split('#').next().unwrap_or("").trim();
        if l.is_empty() {
            continue;
        }
        let (cmd, rest) = l.split_once(char::is_whitespace).map(|(a, b)| (a, b.trim())).unwrap_or((l, ""));
        let t: Vec<&str> = rest.split_whitespace().collect();
        let err = |m: &str| format!("line {n}: {m}: {raw}");
        let num = |s: Option<&&str>| -> Result<f32, String> { s.ok_or_else(|| err("missing number"))?.parse::<f32>().map_err(|_| err("bad number")) };
        let mut ops: Vec<Op> = Vec::new();
        match cmd {
            "pick" => ops.push(Op::Pick(rest.to_string())),
            "cam" if t.len() == 2 => ops.push(Op::Cam(t[0].into(), t[1].into())),
            "view" => ops.push(Op::View(rest.into())),
            "camoff" => ops.push(Op::CamOff),
            "pointer" => ops.push(Op::Pointer(t.first() != Some(&"off"))),
            // `rawpress rmb` / `rawrelease rmb`: the button as the window reports it
            "rawpress" | "rawrelease" => match btn(t.first().copied().unwrap_or("")) {
                Some(Btn::M(m)) => ops.push(Op::RawBtn(m, cmd == "rawpress")),
                _ => return Err(err("rawpress / rawrelease take lmb, rmb or mmb")),
            },
            // `rawmove dx dy n`: the mouse moves (dx, dy) pixels a frame for n frames
            "rawmove" => {
                let d = Vec2::new(num(t.first())?, num(t.get(1))?);
                for _ in 0..(if t.len() > 2 { num(t.get(2))? as u32 } else { 1 }) {
                    ops.push(Op::RawMove(d));
                }
            }
            "press" | "release" | "tap" => {
                let b = btn(t.first().copied().unwrap_or("")).ok_or_else(|| err("unknown button"))?;
                let frames = if t.len() > 1 { num(t.get(1))? as u32 } else { 1 };
                match cmd {
                    "press" => ops.push(Op::Press(b)),
                    "release" => ops.push(Op::Release(b)),
                    _ => {
                        ops.push(Op::Press(b));
                        if frames > 1 {
                            ops.push(Op::Wait(frames - 1));
                        }
                        ops.push(Op::Release(b));
                    }
                }
            }
            "drag" if t.len() == 3 => {
                let m = Btn::M(MouseButton::Left);
                ops.extend([Op::Cam(t[0].into(), t[1].into()), Op::Press(m), Op::Wait(2), Op::Cam(t[0].into(), t[2].into()), Op::Wait(2), Op::Release(m)]);
            }
            "wait" => ops.push(Op::Wait(num(t.first())? as u32)),
            "undo" | "redo" => ops.push(Op::Hist(cmd == "redo", if t.first() == Some(&"all") { None } else { Some(num(t.first())? as u32) })),
            "ruin" => ops.push(Op::Ruin(num(t.first())?)),
            "apply" => ops.push(Op::Apply),
            "deselect" => ops.push(Op::Deselect),
            "grab" => ops.push(Op::Grab(t.first() != Some(&"off"))),
            "tip" => ops.push(Op::Tip(t.first() != Some(&"off"))),
            "dragmove" => ops.push(Op::DragMove(t.first() != Some(&"off"))),
            "kb" => ops.push(Op::Kb(t.first() == Some(&"on"))),
            "player" if t.len() == 2 => ops.push(Op::Player(t[0].into(), t[1] == "walk")),
            "let" if t.len() == 3 && t[1] == "=" => ops.push(Op::Let(t[0].into(), t[2].into())),
            "expect" if t.first() == Some(&"msg") && t.get(1) == Some(&"~") => ops.push(Op::Msg(t[2..].join(" "))),
            "expect" if t.first() == Some(&"toast") && t.get(1) == Some(&"~") => ops.push(Op::Toast(t[2..].join(" "))),
            "expect" if t.first() == Some(&"ui") && t.get(1) == Some(&"~") => ops.push(Op::Ui(t[2..].join(" "))),
            "expect" if t.len() >= 3 => ops.push(Op::Expect(t[0].into(), t[1].into(), t[2].into(), if t.len() > 3 { num(t.get(3))? } else { 0.0 })),
            "box" if t.len() == 2 => ops.push(Op::Box(t[0].into(), t[1].into())),
            "shot" => ops.push(Op::Shot(rest.into())),
            "cursor" => ops.push(Op::Cursor(t.iter().map(|s| s.to_string()).collect())),
            "wheel" => ops.push(Op::Wheel(num(t.first())? as i32)),
            "firegrid" if t.len() == 2 => ops.push(Op::FireGrid(num(t.first())? as u32, t[1].into())),
            // `type 6,3,4 Enter`: taps the keys (digits , . x / -, and the words Enter,
            // Backspace, Esc), one key per two frames
            "type" => {
                for tok in &t {
                    let ks: Vec<KeyCode> = match *tok {
                        "Enter" | "enter" => vec![KeyCode::Enter],
                        "Backspace" => vec![KeyCode::Backspace],
                        "Esc" | "Escape" => vec![KeyCode::Escape],
                        s => s.chars().map(type_key).collect::<Option<Vec<_>>>().ok_or_else(|| err("type: digits , . x / - or Enter / Backspace / Esc"))?,
                    };
                    for k in ks {
                        ops.push(Op::Press(Btn::K(k)));
                        ops.push(Op::Release(Btn::K(k)));
                    }
                }
            }
            "log" => ops.push(Op::Log(rest.into())),
            "probe" => ops.push(Op::Probe(rest.into())),
            _ => return Err(err("unknown step")),
        }
        out.extend(ops.into_iter().map(|op| Line { n, op }));
    }
    Ok(out)
}

#[derive(SystemParam)]
pub struct Ctx<'w, 's> {
    raw: RawMouse<'w, 's>,
    cap: ResMut<'w, crate::shots::Capture>,
    curt: Option<Res<'w, crate::curtain::CurtainTool>>,
    fx: Option<Res<'w, crate::fire::FireFx>>,
    firesq: Query<'w, 's, &'static crate::fire::Fire>,
    far: Option<Res<'w, crate::far::Far>>,
    skyp: Option<Res<'w, crate::sky::SkyPaint>>,
    mouse: ResMut<'w, ButtonInput<MouseButton>>,
    keys: ResMut<'w, ButtonInput<KeyCode>>,
    cat: Res<'w, Catalogue>,
    tool: ResMut<'w, Tool>,
    hist: ResMut<'w, History>,
    at: ResMut<'w, arch::ArchTool>,
    ps: ResMut<'w, crate::panel::PanelState>,
    vw: Res<'w, Vw>,
    st: Res<'w, crate::streaming::Streamer>,
    pieces: Query<'w, 's, (&'static arch::Piece, &'static arch::PieceBounds, &'static arch::PieceFloor)>,
    players: Query<'w, 's, (&'static mut Transform, &'static mut Player)>,
    win: Query<'w, 's, &'static mut Window, With<PrimaryWindow>>,
    anchors: Option<Res<'w, Anchors>>,
    views: Option<Res<'w, Views>>,
    ux: Res<'w, crate::ui::Ux>,
    clip: Option<ResMut<'w, crate::state::Clip>>,
    commands: Commands<'w, 's>,
    exit: MessageWriter<'w, AppExit>,
    session: Res<'w, crate::runtime::Session>,
    locomotion: Query<'w, 's, &'static crate::character::Locomotion>,
}

/// Top solid voxel at or below `from_y` in the column at (x, z): (top surface y, material).
fn column_top(w: &voxel::World, x: f32, z: f32, from_y: f32, terrain_only: bool) -> Option<(f32, u8)> {
    let (vx, vz) = ((x / voxel::VOXEL).floor() as i32, (z / voxel::VOXEL).floor() as i32);
    let mut y = (from_y / voxel::VOXEL).floor() as i32;
    while y >= 0 {
        let v = w.get(IVec3::new(vx, y, vz));
        if v.solid() && (!terrain_only || voxel::family(v.mat) == voxel::Family::Terrain) {
            return Some(((y + 1) as f32 * voxel::VOXEL, v.mat));
        }
        y -= 1;
    }
    None
}

fn resolve_def(name: &str) -> Result<&'static str, String> {
    let n = name.replace('_', " ");
    if let Some(d) = arch::def(&n) {
        return Ok(d.name);
    }
    for (_, row) in arch::rows() {
        for (full, short) in row {
            if short == name || short == n {
                return Ok(full);
            }
        }
    }
    Err(format!("no piece called {name}"))
}

/// Every placed piece as one order-free number (type, points to the mm, turn, size, ruin,
/// height, material, seed; not ids): equal after an undo / redo chain that ends where it began.
fn archsig(cx: &Ctx) -> f32 {
    let mut s: u64 = 0;
    for (p, _, _) in cx.pieces.iter() {
        let mut h: u64 = 1469598103934665603;
        let mut mix = |v: u64| {
            h ^= v;
            h = h.wrapping_mul(1099511628211);
        };
        for b in p.def.bytes() {
            mix(b as u64);
        }
        for q in &p.pts {
            for c in [q.x, q.y, q.z] {
                mix((c * 1000.0).round() as i64 as u64);
            }
        }
        for c in [p.yaw.to_degrees() * 10.0, p.scale * 1000.0, p.ruin * 1000.0, p.h * 100.0] {
            mix(c.round() as i64 as u64);
        }
        mix(p.mat as u64);
        mix(p.seed as u64);
        s = s.wrapping_add(h);
    }
    (s % 1_000_003) as f32
}

/// The selected pieces' anchors (`selected` and the Shift+click rest): 0 = x extent, 1 = z
/// extent, 2 / 3 = centre x / z.
fn sel_stat(cx: &Ctx, i: usize) -> Result<f32, String> {
    let pts: Vec<Vec3> = cx.at.selected.iter().chain(cx.at.multi.iter()).filter_map(|s| s.0.pts.first().copied()).collect();
    if pts.is_empty() {
        return Err("nothing selected".into());
    }
    let (lo, hi) = pts.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
    let c = pts.iter().copied().sum::<Vec3>() / pts.len() as f32;
    Ok([hi.x - lo.x, hi.z - lo.z, c.x, c.z][i.min(3)])
}

/// The solid voxels (material, density) of the 33 m cube round `c` as one number.
fn vsig(w: &voxel::World, c: Vec3) -> f32 {
    let o = (c / voxel::VOXEL).floor().as_ivec3();
    let mut s: u64 = 0;
    for z in -33..33 {
        for y in -33..33 {
            for x in -33..33 {
                let p = o + IVec3::new(x, y, z);
                let v = w.get(p);
                if v.den > 0 {
                    let h = (p.x as i64 as u64).wrapping_mul(73856093) ^ (p.y as i64 as u64).wrapping_mul(19349663) ^ (p.z as i64 as u64).wrapping_mul(83492791);
                    s = s.wrapping_add(h.wrapping_add(v.mat as u64 * 1_000_033 + v.den as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
                }
            }
        }
    }
    (s % 1_000_003) as f32
}

fn newest<'a>(cx: &'a Ctx, def: &str) -> Option<(&'a arch::Piece, &'a arch::PieceBounds, &'a arch::PieceFloor)> {
    cx.pieces.iter().filter(|(p, _, _)| p.def == def).max_by_key(|(p, _, _)| p.id)
}

fn anchor(cx: &Ctx, sc: &Script, name: &str) -> Result<Vec3, String> {
    if let Some(r) = name.strip_prefix('@') {
        let (pname, part) = r.split_once('.').unwrap_or((r, ""));
        let def = resolve_def(pname)?;
        let (p, b, f) = newest(cx, def).ok_or_else(|| format!("no {def} placed"))?;
        let idx = |s: &str| s[1..].parse::<usize>().map_err(|_| format!("bad part {part}"));
        return match part {
            "" | "c" => Ok((b.0 + b.1) * 0.5),
            "lo" => Ok(b.0),
            "hi" => Ok(b.1),
            s if s.starts_with('p') => p.pts.get(idx(s)?).copied().ok_or_else(|| format!("{def} has no {s}")),
            s if s.starts_with('f') => f.0.get(idx(s)?).map(|f| Vec3::new(f.c.x, f.ya, f.c.y)).ok_or_else(|| format!("{def} has no floor {s}")),
            _ => Err(format!("bad part {part}")),
        };
    }
    match name {
        "player" => cx.players.single().map(|(t, _)| t.translation).map_err(|_| "no player".to_string()),
        "cam" => sc.pose.map(|p| p.0).ok_or_else(|| "no camera pose".to_string()),
        _ => cx.anchors.as_ref().and_then(|a| a.0.iter().find(|(n, _)| *n == name).map(|(_, v)| *v)).ok_or_else(|| format!("unknown anchor {name}")),
    }
}

fn point(cx: &Ctx, sc: &Script, s: &str) -> Result<Vec3, String> {
    // height suffix: ^h above the terrain, ~h above the top solid voxel
    let mut depth = 0;
    let mut cut = None;
    for (i, ch) in s.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth -= 1,
            '^' | '~' if depth == 0 => cut = Some(i),
            _ => {}
        }
    }
    let (body, suf) = match cut {
        Some(i) => (&s[..i], Some((s.as_bytes()[i], s[i + 1..].parse::<f32>().map_err(|_| format!("bad height in {s}"))?))),
        None => (s, None),
    };
    // terms split on + / - outside parentheses
    let mut terms: Vec<(f32, String)> = Vec::new();
    let (mut cur, mut sign, mut depth) = (String::new(), 1.0f32, 0);
    for ch in body.chars() {
        match ch {
            '(' => {
                depth += 1;
                cur.push(ch);
            }
            ')' => {
                depth -= 1;
                cur.push(ch);
            }
            '+' | '-' if depth == 0 && !cur.ends_with('*') => {
                if !cur.is_empty() {
                    terms.push((sign, std::mem::take(&mut cur)));
                }
                sign = if ch == '-' { -1.0 } else { 1.0 };
            }
            _ => cur.push(ch),
        }
    }
    if !cur.is_empty() {
        terms.push((sign, cur));
    }
    let mut p = Vec3::ZERO;
    for (sg, t) in terms {
        let (k, name) = match t.split_once('*') {
            Some((k, n)) => (k.parse::<f32>().map_err(|_| format!("bad factor in {t}"))?, n.to_string()),
            None => (1.0, t),
        };
        let v = if let Some(inner) = name.strip_prefix('(').and_then(|x| x.strip_suffix(')')) {
            // numbers, or script values (`let` names, name+1.5)
            let c: Vec<f32> = inner.split(',').map(|x| value(cx, sc, x.trim())).collect::<Result<_, _>>().map_err(|e| format!("bad vector {name}: {e}"))?;
            if c.len() != 3 {
                return Err(format!("bad vector {name}"));
            }
            Vec3::new(c[0], c[1], c[2])
        } else {
            anchor(cx, sc, &name)?
        };
        p += v * k * sg;
    }
    if let Some((kind, h)) = suf {
        let top = column_top(&cx.vw.0, p.x, p.z, 1500.0, kind == b'^').ok_or_else(|| format!("no ground under {s}"))?;
        p.y = top.0 + h;
    }
    Ok(p)
}

fn quantity(cx: &Ctx, sc: &Script, q: &str) -> Result<f32, String> {
    if let Some((k, ps)) = q.split_once('@') {
        let p = point(cx, sc, ps)?;
        return match k {
            "vox" => column_top(&cx.vw.0, p.x, p.z, p.y, false).map(|t| t.1 as f32).ok_or_else(|| format!("no voxel under {ps}")),
            "ground" => column_top(&cx.vw.0, p.x, p.z, p.y, false).map(|t| t.0).ok_or_else(|| format!("no voxel under {ps}")),
            "floor" => Ok(arch::floor_under(cx.pieces.iter().flat_map(|(_, _, f)| f.0.iter()), p + Vec3::Y * player::HALF.y, player::HALF).unwrap_or(-999.0)),
            "x" => Ok(p.x),
            "y" => Ok(p.y),
            "z" => Ok(p.z),
            "vsig" => Ok(vsig(&cx.vw.0, p)),
            // the texture (library layer) of the top voxel under the point
            "vtex" => column_top(&cx.vw.0, p.x, p.z, p.y, false).map(|t| crate::textures::layer_of(t.1) as f32).ok_or_else(|| format!("no voxel under {ps}")),
            _ => Err(format!("unknown quantity {k}@")),
        };
    }
    if let Some((k, name)) = q.split_once(':') {
        let def = resolve_def(name)?;
        if k == "pieces" {
            return Ok(cx.pieces.iter().filter(|(p, _, _)| p.def == def).count() as f32);
        }
        // pieces of the type with a paint mode texture
        if k == "painted" {
            return Ok(cx.pieces.iter().filter(|(p, _, _)| p.def == def && p.paint.is_some()).count() as f32);
        }
        // the openings the type's generated round facings carry, summed (re-cut to breaches)
        if k == "opens" {
            let n: usize = cx
                .pieces
                .iter()
                .filter(|(p, _, _)| p.def == def && !p.closed && p.pts.len() > 3)
                .map(|(p, _, _)| p.pts[3..].iter().filter(|q| (**q - p.pts[0]).with_y(0.0).length() >= 0.05).count() / 2)
                .sum();
            return Ok(n as f32);
        }
        // the outlined piece under the crosshair is this one (precise picking)
        if k == "hover" {
            return Ok((cx.at.hint.hover == Some(def)) as u8 as f32);
        }
        let (p, _, fl) = newest(cx, def).ok_or_else(|| format!("no {def} placed"))?;
        return match k {
            "ruin" => Ok(p.ruin),
            // the texture (library layer) the newest one shows
            "ptex" => Ok(p.layer() as f32),
            // the run from the first point to the last (m)
            "len" => Ok(p.pts.first().zip(p.pts.last()).map_or(0.0, |(a, b)| a.distance(*b))),
            "yaw" => Ok(p.yaw.to_degrees()),
            "scale" => Ok(p.scale),
            "floors" => Ok(fl.0.len() as f32),
            "ledges" => Ok(fl
                .0
                .iter()
                .filter(|f| {
                    let c = Vec3::new(f.c.x, f.ya + player::HALF.y, f.c.y);
                    arch::floor_under(cx.pieces.iter().flat_map(|(_, _, f)| f.0.iter()), c, player::HALF).is_some_and(|t| (t - f.ya).abs() < 0.05)
                })
                .count() as f32),
            _ => Err(format!("unknown quantity {k}:")),
        };
    }
    match q {
        "pieces" => Ok(cx.pieces.iter().count() as f32),
        "playing" => Ok(cx.session.playing() as u8 as f32),
        "paused" => Ok(cx.session.paused() as u8 as f32),
        "character_ready" => Ok(cx.locomotion.iter().any(|m| m.ready) as u8 as f32),
        "character_state" => Ok(cx.locomotion.iter().next().map_or(-1., |m| m.state as usize as f32)),
        "character_speed" => Ok(cx.locomotion.iter().next().map_or(0., |m| m.speed)),
        // the guidance layer (ux2): a placement failure's reason, the outlined piece under the
        // crosshair, the arch tool's turn, toasts on screen, the quick-start card, screen boxes
        "why" => Ok((!cx.at.hint.why.is_empty()) as u8 as f32),
        "hover" => Ok(cx.at.hint.hover.is_some() as u8 as f32),
        "tyaw" => Ok(cx.at.yaw.to_degrees()),
        "toasts" => Ok(cx.ux.toasts.len() as f32),
        "intro" => Ok(cx.ux.intro as u8 as f32),
        "ui_overlap" => match cx.ux.overlaps() {
            o if o.is_empty() => Ok(0.0),
            o => Err(format!("{} overlapping: {}", o.len(), o.join(", "))),
        },
        "ui_offscreen" => match cx.ux.offscreen() {
            o if o.is_empty() => Ok(0.0),
            o => Err(format!("{} off screen: {}", o.len(), o.join(", "))),
        },
        "undo" => Ok(cx.hist.undo.len() as f32),
        "redo" => Ok(cx.hist.redo.len() as f32),
        "sel" => Ok(cx.at.selected.is_some() as u8 as f32),
        "hand" => Ok(cx.tool.hand as u8 as f32),
        "moving" => Ok(cx.at.moving.is_some() as u8 as f32),
        "rotating" => Ok(cx.at.rotating.is_some() as u8 as f32),
        // edit4: the world's pieces as one number, a held piece's snap, a red (failing) preview,
        // the hand's box scale, a hand-moved area waiting to be pasted, the box's size (voxels)
        "archsig" => Ok(archsig(cx)),
        "snap" => Ok(cx.at.hint.snap.is_some() as u8 as f32),
        "ghostbad" => Ok(cx.at.bad as u8 as f32),
        "scaling" => Ok(cx.tool.scaling.is_some() as u8 as f32),
        "nsel" => Ok((cx.at.selected.is_some() as usize + cx.at.multi.len()) as f32),
        "boxsel" => Ok(cx.at.boxed as f32),
        "selx" => sel_stat(cx, 0),
        "selz" => sel_stat(cx, 1),
        "selcx" => sel_stat(cx, 2),
        "selcz" => sel_stat(cx, 3),
        "push" => Ok(cx.tool.push as u8 as f32),
        "pushing" => Ok(cx.tool.pushing.is_some() as u8 as f32),
        "pushk" => Ok(cx.tool.pushing.as_ref().map_or(0.0, |p| p.dist() as f32)),
        "pushfaces" => Ok(cx.tool.pushing.as_ref().map_or(0.0, |p| p.faces.len() as f32)),
        "arr" => Ok((cx.at.arr.is_some() || cx.tool.arr.is_some()) as u8 as f32),
        "paint" => Ok(cx.tool.paint as u8 as f32),
        // paint mode's texture pick (a texture library layer)
        "tex" => Ok(cx.tool.tex as f32),
        // snapping (X) on
        "snapon" => Ok(cx.tool.snap as u8 as f32),
        // far detail (far.rs): chunks with a far mesh, drawn now, their triangles, F7 on; frame rate
        "farmeshes" => Ok(cx.far.as_ref().map_or(0.0, |f| f.meshes() as f32)),
        // live fires (fire.rs): placed fires (not torch / brazier flames), all fires, particles,
        // embers, flames drawn, lights given out
        "fires" => Ok(cx.firesq.iter().filter(|f| !f.attached).count() as f32),
        // a curtain wall's clicked points so far (curtain.rs)
        "curtainpts" => Ok(cx.curt.as_ref().map_or(0.0, |c| c.pts.len() as f32)),
        "fireall" => Ok(cx.firesq.iter().count() as f32),
        "particles" => Ok(cx.fx.as_ref().map_or(0.0, |f| f.particles() as f32)),
        "embers" => Ok(cx.fx.as_ref().map_or(0.0, |f| f.embers() as f32)),
        "flames" => Ok(cx.fx.as_ref().map_or(0.0, |f| f.drawn as f32)),
        "firelights" => Ok(cx.fx.as_ref().map_or(0.0, |f| f.lit as f32)),
        "farshown" => Ok(cx.far.as_ref().map_or(0.0, |f| f.shown as f32)),
        "fartris" => Ok(cx.far.as_ref().map_or(0.0, |f| f.triangles() as f32)),
        "faron" => Ok(cx.far.as_ref().map_or(0.0, |f| f.on as u8 as f32)),
        "flyspeed" => Ok(crate::nav_speed()),
        "camyaw" => Ok(crate::nav_turn().0),
        "campitch" => Ok(crate::nav_turn().1),
        "px" | "py" | "pz" => cx.players.single().map(|(t, _)| t.translation[(q.as_bytes()[1] - b'x') as usize]).map_err(|_| "no player".into()),
        "navrmb" => Ok(crate::nav_rmb() as u8 as f32),
        "fps" => Ok(cx.far.as_ref().map_or(0.0, |f| 1000.0 / f.ms.max(0.01))),
        // the haze (sky.rs): density per km, start (m)
        "hazed" => cx.skyp.as_ref().map(|s| s.haze.density * 1000.0).ok_or_else(|| "no sky".to_string()),
        "hazestart" => cx.skyp.as_ref().map(|s| s.haze.start).ok_or_else(|| "no sky".to_string()),
        // voxels the newest undo step changed (a drag, a typed size, a build)
        "lastvox" => Ok(cx.hist.undo.last().map_or(0.0, |s| s.edit.len() as f32)),
        // the box the newest step's voxels fill (m): lastx0 / lastx1 (min / max x), y, z
        "lastx0" | "lastx1" | "lasty0" | "lasty1" | "lastz0" | "lastz1" => {
            let e = &cx.hist.undo.last().ok_or("no undo step")?.edit;
            if e.is_empty() {
                return Err("the newest step changed no voxels".into());
            }
            let lo = e.iter().fold(IVec3::MAX, |a, (p, _)| a.min(*p));
            let hi = e.iter().fold(IVec3::MIN, |a, (p, _)| a.max(*p)) + IVec3::ONE;
            let k = match &q[4..5] {
                "x" => 0,
                "y" => 1,
                _ => 2,
            };
            Ok((if q.ends_with('0') { lo[k] } else { hi[k] }) as f32 * crate::voxel::VOXEL)
        }
        // the hotbar slot picked in the current row
        "slot" => Ok(cx.tool.col.get(cx.tool.row).copied().unwrap_or(0) as f32),
        // the texture (library layer) of the voxel the script camera's aim meets
        "aimtex" => {
            let (eye, target) = sc.pose.ok_or("no cam pose (cam A B first)")?;
            let w = &cx.vw.0;
            w.raycast(eye, (target - eye).normalize_or_zero(), 400.0).map(|(h, _)| crate::textures::layer_of(w.get(h).mat) as f32).ok_or_else(|| "the aim meets no voxel".to_string())
        }
        "areamove" => Ok(cx.tool.area_move as u8 as f32),
        "boxdx" | "boxdy" | "boxdz" => match cx.clip.as_ref().and_then(|c| c.sel) {
            Some((lo, hi)) => {
                let d = hi - lo + IVec3::ONE;
                Ok(match q {
                    "boxdx" => d.x,
                    "boxdy" => d.y,
                    _ => d.z,
                } as f32)
            }
            None => Err("no box".into()),
        },
        "feet" => cx.players.single().map(|(t, _)| t.translation.y).map_err(|_| "no player".into()),
        "walk" => cx.players.single().map(|(_, p)| (p.mode == crate::player::Move::Walk) as u8 as f32).map_err(|_| "no player".into()),
        _ => Err(format!("unknown quantity {q}")),
    }
}

fn value(cx: &Ctx, sc: &Script, s: &str) -> Result<f32, String> {
    if let Ok(v) = s.parse::<f32>() {
        return Ok(v);
    }
    if let Some(v) = sc.vars.get(s) {
        return Ok(*v);
    }
    if let Some(i) = s.rfind(['+', '-']).filter(|i| *i > 0) {
        if let (Some(v), Ok(d)) = (sc.vars.get(&s[..i]), s[i..].parse::<f32>()) {
            return Ok(v + d);
        }
    }
    quantity(cx, sc, s)
}

impl Script {
    fn result(&mut self, n: usize, ok: bool, what: String) {
        let line = format!("{} L{n}: {what}", if ok { "PASS" } else { "FAIL" });
        if ok {
            self.pass += 1;
            info!("{line}");
        } else {
            self.fail += 1;
            warn!("{line}");
        }
        self.out.push(line);
    }
    fn note(&mut self, s: String) {
        info!("script: {s}");
        self.out.push(format!("     {s}"));
    }
    fn out_dir(&self) -> std::path::PathBuf {
        std::path::Path::new(&self.path).parent().unwrap_or(std::path::Path::new(".")).join("out")
    }
}

fn press(cx: &mut Ctx, b: Btn, down: bool) {
    match (b, down) {
        (Btn::M(m), true) => cx.mouse.press(m),
        (Btn::M(m), false) => cx.mouse.release(m),
        (Btn::K(k), true) => cx.keys.press(k),
        (Btn::K(k), false) => cx.keys.release(k),
    }
}

/// Runs one step; returns the frames it takes (0 = the next step runs this frame too).
fn run(sc: &mut Script, cx: &mut Ctx, n: usize, op: Op) -> u32 {
    match op {
        Op::Pick(want) => {
            let (row, name) = match want.split_once('/') {
                Some((r, e)) => (Some(r.trim()), e.trim()),
                None => (None, want.trim()),
            };
            let mut found: Option<(usize, usize, bool)> = None;
            for (r, rw) in cx.cat.0.iter().enumerate() {
                if row.is_some_and(|x| x != rw.label) {
                    continue;
                }
                for (c, e) in rw.entries.iter().enumerate() {
                    let is_arch = e.kind == crate::stamp::Kind::Arch;
                    if e.name == name && found.is_none_or(|f| is_arch && !f.2) {
                        found = Some((r, c, is_arch));
                    }
                }
            }
            match found {
                Some((r, c, _)) => {
                    // as the panel's pick_entry does
                    cx.tool.hand = false;
                    cx.tool.row = r;
                    cx.tool.col[r] = c;
                    sc.note(format!("L{n} picked {} / {name}", cx.cat.0[r].label));
                }
                None => sc.result(n, false, format!("pick {want}: no such entry")),
            }
            0
        }
        Op::Box(a, b) => {
            // what the hand's drag-box (or the Select tool's two corners) leaves
            match (point(cx, sc, &a), point(cx, sc, &b)) {
                (Ok(pa), Ok(pb)) => {
                    let (va, vb) = ((pa / voxel::VOXEL).floor().as_ivec3(), (pb / voxel::VOXEL).floor().as_ivec3());
                    if let Some(clip) = cx.clip.as_mut() {
                        clip.sel = Some((va.min(vb), va.max(vb)));
                        clip.sel_a = None;
                    }
                    sc.note(format!("L{n} box {} .. {}", va.min(vb), va.max(vb)));
                }
                (Err(er), _) | (_, Err(er)) => sc.result(n, false, format!("box: {er}")),
            }
            0
        }
        Op::Cam(e, t) => {
            match (point(cx, sc, &e), point(cx, sc, &t)) {
                (Ok(eye), Ok(target)) => {
                    sc.pose = Some((eye, target));
                    let d = (target - eye).normalize_or(Vec3::NEG_Z);
                    let hit = cx.vw.0.raycast(eye, d, 300.0);
                    let what = match hit {
                        Some((h, nn)) => format!("hits voxel {h} mat {} n {nn} at {:.1} m", cx.vw.0.get(h).mat, ((h.as_vec3() + Vec3::splat(0.5)) * voxel::VOXEL).distance(eye)),
                        None => "hits nothing".into(),
                    };
                    sc.note(format!("L{n} cam {eye:.2} -> {target:.2}: {what}"));
                }
                (Err(er), _) | (_, Err(er)) => sc.result(n, false, format!("cam: {er}")),
            }
            0
        }
        Op::View(v) => {
            match cx.views.as_ref().and_then(|vs| vs.0.iter().find(|x| x.name == v).cloned()) {
                Some(view) => sc.pose = Some((view.eye, view.target)),
                None => sc.result(n, false, format!("no view {v}")),
            }
            0
        }
        Op::CamOff => {
            sc.pose = None;
            0
        }
        Op::Press(b) => {
            sc.msgs.clear();
            press(cx, b, true);
            1
        }
        Op::Release(b) => {
            press(cx, b, false);
            1
        }
        Op::Pointer(on) => {
            POINTER.store(on, Ordering::Relaxed);
            cx.tool.pointer = on;
            sc.note(format!("L{n} pointer mode {}", if on { "on" } else { "off" }));
            1
        }
        Op::RawBtn(button, down) => {
            if let Ok(window) = cx.raw.win.single() {
                let state = if down { bevy::input::ButtonState::Pressed } else { bevy::input::ButtonState::Released };
                cx.raw.btn.write(bevy::input::mouse::MouseButtonInput { button, state, window });
            }
            1
        }
        Op::RawMove(delta) => {
            cx.raw.mv.write(bevy::input::mouse::MouseMotion { delta });
            1
        }
        Op::Wait(f) => f,
        Op::Hist(redo, k) => {
            sc.hist = Some((k.unwrap_or(u32::MAX), redo, false));
            0
        }
        Op::Ruin(r) => {
            cx.at.ruin = r;
            0
        }
        Op::Apply => {
            // what the panel's "Apply to selected" button does
            match arch::apply_selected(&mut cx.at, &mut cx.hist, &mut cx.commands) {
                Some(m) => {
                    sc.note(format!("L{n} apply: {m}"));
                    cx.tool.msg = m.clone();
                    sc.msgs.push(m);
                }
                None => sc.note(format!("L{n} apply: nothing selected")),
            }
            1
        }
        Op::Deselect => {
            cx.at.selected = None;
            0
        }
        Op::Grab(g) => {
            GRAB.store(g, Ordering::Relaxed);
            0
        }
        Op::Kb(k) => {
            // now, too: the tick applied the flag before this step ran
            sc.kb = k;
            cx.ps.kb = k;
            0
        }
        Op::Player(p, walk) => {
            match point(cx, sc, &p) {
                Ok(at) => {
                    if let Ok((mut t, mut pl)) = cx.players.single_mut() {
                        t.translation = at;
                        pl.mode = if walk { crate::player::Move::Walk } else { crate::player::Move::Fly };
                        pl.vel = Vec3::ZERO;
                    }
                    sc.note(format!("L{n} player at {at:.2} ({})", if walk { "walk" } else { "fly" }));
                }
                Err(er) => sc.result(n, false, format!("player: {er}")),
            }
            1
        }
        Op::Let(name, v) => {
            match value(cx, sc, &v) {
                Ok(x) => {
                    sc.note(format!("L{n} let {name} = {x:.3}"));
                    sc.vars.insert(name, x);
                }
                Err(er) => sc.result(n, false, format!("let {name}: {er}")),
            }
            0
        }
        Op::Expect(q, o, rhs, tol) => {
            match (quantity(cx, sc, &q), value(cx, sc, &rhs)) {
                (Ok(a), Ok(b)) => {
                    let ok = match o.as_str() {
                        "==" => (a - b).abs() < 1e-4,
                        "!=" => (a - b).abs() >= 1e-4,
                        "<" => a < b,
                        "<=" => a <= b + 1e-4,
                        ">" => a > b,
                        ">=" => a >= b - 1e-4,
                        "~=" => (a - b).abs() <= tol + 1e-4,
                        _ => false,
                    };
                    sc.result(n, ok, format!("{q} {o} {rhs}{}: got {a:.3}, want {b:.3}", if o == "~=" { format!(" (tol {tol})") } else { String::new() }));
                }
                (Err(er), _) | (_, Err(er)) => sc.result(n, false, format!("{q} {o} {rhs}: {er}")),
            }
            0
        }
        Op::Ui(text) => {
            let ok = cx.ux.shown.contains(&text);
            sc.result(n, ok, format!("ui ~ {text}: {}", if ok { "shown".to_string() } else { format!("not shown (now: {})", cx.ux.shown) }));
            0
        }
        Op::Tip(on) => {
            crate::thumbs::force_tip(on);
            0
        }
        Op::DragMove(on) => {
            crate::arch::set_drag_moves(on);
            0
        }
        Op::Toast(text) => {
            let hit = cx.ux.log.iter().rev().find(|m| m.contains(&text)).cloned();
            let last = cx.ux.log.last().cloned().unwrap_or_default();
            sc.result(n, hit.is_some(), format!("toast ~ {text}: {}", hit.unwrap_or(format!("not seen (last: {last})"))));
            0
        }
        Op::FireGrid(count, at) => {
            match point(cx, sc, &at) {
                Ok(c) => {
                    let side = (count as f32).sqrt().ceil() as u32;
                    for i in 0..count {
                        let (gx, gz) = ((i % side) as f32 - side as f32 * 0.5, (i / side) as f32 - side as f32 * 0.5);
                        let (x, z) = (c.x + gx * 5.0, c.z + gz * 5.0);
                        let y = column_top(&cx.vw.0, x, z, c.y + 40.0, false).map_or(c.y, |t| t.0);
                        crate::fire::spawn(&mut cx.commands, crate::fire::FireKind::Campfire, Vec3::new(x, y, z), 1.0);
                    }
                    sc.note(format!("firegrid: {count} campfires round {:.0}, {:.0}", c.x, c.z));
                }
                Err(e) => sc.result(n, false, format!("firegrid: {e}")),
            }
            1
        }
        Op::Wheel(n) => {
            WHEEL.fetch_add(n, std::sync::atomic::Ordering::Relaxed);
            1
        }
        Op::Cursor(args) => {
            let at = match args.iter().map(|s| s.as_str()).collect::<Vec<_>>()[..] {
                ["off"] => Ok(None),
                ["tex", i] => i.parse::<usize>().ok().and_then(crate::ui::tex_cell_center).map(Some).ok_or(format!("no palette swatch {i} on screen (paint mode on?)")),
                [x, y] => x.parse::<f32>().ok().zip(y.parse::<f32>().ok()).map(|(x, y)| Some(Vec2::new(x, y))).ok_or("bad cursor x y".to_string()),
                _ => Err("cursor x y | cursor tex N | cursor off".to_string()),
            };
            match at {
                Ok(p) => {
                    if let Ok(mut c) = CURSOR.lock() {
                        *c = p;
                    }
                    sc.note(format!("cursor {}", p.map_or("off".to_string(), |p| format!("{:.0}, {:.0}", p.x, p.y))));
                }
                Err(e) => sc.result(n, false, format!("cursor: {e}")),
            }
            0
        }
        Op::Msg(text) => {
            let hit = sc.msgs.iter().find(|m| m.contains(&text)).cloned();
            let last = sc.msgs.last().cloned().unwrap_or_default();
            sc.result(n, hit.is_some(), format!("msg ~ {text}: {}", hit.unwrap_or(format!("not seen (last: {last})"))));
            0
        }
        Op::Shot(name) => {
            sc.shot = Some((name, 40));
            0
        }
        Op::Log(s) => {
            crate::bench::mark(&s);
            sc.note(format!("L{n} {s}"));
            0
        }
        Op::Probe(s) => {
            // the voxel column from 1 m above the point to 3 m below it: y mat/den
            match point(cx, sc, &s) {
                Ok(p) => {
                    let (x, z, y0) = ((p.x / voxel::VOXEL).floor() as i32, (p.z / voxel::VOXEL).floor() as i32, (p.y / voxel::VOXEL).floor() as i32);
                    let col: Vec<String> = (y0 - 6..=y0 + 2).rev().map(|y| { let v = cx.vw.0.get(IVec3::new(x, y, z)); format!("{:.1}:{}/{}", y as f32 * voxel::VOXEL, v.mat, v.den) }).collect();
                    sc.note(format!("L{n} probe {p:.2}: {}", col.join(" ")));
                }
                Err(er) => sc.result(n, false, format!("probe: {er}")),
            }
            0
        }
    }
}

pub(crate) fn tick(mut sc: ResMut<Script>, mut cx: Ctx) {
    sc.frame += 1;
    if sc.kb {
        cx.ps.kb = true;
    }
    if !cx.tool.msg.is_empty() && sc.msgs.last() != Some(&cx.tool.msg) {
        let m = cx.tool.msg.clone();
        sc.msgs.push(m);
        if sc.msgs.len() > 64 {
            sc.msgs.remove(0);
        }
    }
    if let Some(at) = sc.done_at {
        if sc.frame >= at {
            cx.exit.write(if sc.fail == 0 { AppExit::Success } else { AppExit::from_code(1) });
        }
        return;
    }
    if !sc.started {
        if let Ok(mut w) = cx.win.single_mut() {
            if w.physical_width() < 64 || w.physical_height() < 64 {
                w.set_minimized(false);
                sc.settle = 0;
                return;
            }
        }
        if !cx.vw.0.dirty.is_empty() || cx.st.busy || (capture_clock() && !crate::shots::world_ready()) {
            sc.settle = 0;
            return;
        }
        sc.settle += 1;
        if sc.settle < 60 {
            return;
        }
        sc.started = true;
        STARTED.store(true, std::sync::atomic::Ordering::Relaxed);
        sc.base_undo = cx.hist.undo.len();
        let names: Vec<String> = cx.anchors.as_ref().map(|a| a.0.iter().map(|(k, v)| format!("{k} {v:.1}")).collect()).unwrap_or_default();
        let msg = format!("start at frame {}: {} pieces, undo {}, anchors: {}", sc.frame, cx.pieces.iter().count(), sc.base_undo, names.join(", "));
        sc.note(msg);
    }
    // on the capture clock the steps only run on frames the world is ready (the frames game time
    // steps on), so waits cover the same game time in every run
    if capture_clock() && !crate::shots::world_ready() && !cx.cap.busy() {
        return;
    }
    // screenshot: the capture (shots.rs: readiness barrier, the shot's fixed game time, TAA reset);
    // the script waits while it runs. `shot <name> [subject...]` names what the view must show
    if let Some((line, left)) = sc.shot.take() {
        let (name, subject) = line.split_once(' ').map(|(a, b)| (a.to_string(), b.trim().to_string())).unwrap_or((line.clone(), String::new()));
        let dir = sc.out_dir();
        let path = dir.join(format!("{name}.png")).to_string_lossy().to_string();
        if left > 0 {
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::remove_file(&path);
            cx.cap.begin(&name, path, subject, sc.pose.map(|p| p.1));
            sc.shot = Some((line, 0));
            return;
        }
        if cx.cap.busy() {
            sc.shot = Some((line, 0));
            return;
        }
        sc.note(format!("shot {path}"));
        sc.wait = 3;
    }
    // undo / redo taps: Y down one frame, up the next
    if let Some((left, redo, down)) = sc.hist {
        if down {
            cx.keys.release(KeyCode::KeyY);
            sc.hist = Some((left, redo, false));
            return;
        }
        let more = if redo { !cx.hist.redo.is_empty() } else { cx.hist.undo.len() > sc.base_undo };
        if left == 0 || !more {
            cx.keys.release(KeyCode::ShiftLeft);
            sc.hist = None;
        } else {
            if redo {
                cx.keys.press(KeyCode::ShiftLeft);
            }
            cx.keys.press(KeyCode::KeyY);
            sc.hist = Some((left - 1, redo, true));
            return;
        }
    }
    if sc.wait > 0 {
        sc.wait -= 1;
        if sc.wait > 0 {
            return;
        }
    }
    while sc.idx < sc.steps.len() {
        let (n, op) = (sc.steps[sc.idx].n, sc.steps[sc.idx].op.clone());
        sc.idx += 1;
        let f = run(&mut sc, &mut cx, n, op);
        if f > 0 || sc.hist.is_some() || sc.shot.is_some() {
            sc.wait = f;
            return;
        }
    }
    if sc.serve {
        if !sc.done {
            sc.done = true;
            let sum = format!("{} passed, {} failed", sc.pass, sc.fail);
            sc.note(sum);
        }
        return;
    }
    let sum = format!("SCRIPT {}: {} passed, {} failed (frame {})", sc.path, sc.pass, sc.fail, sc.frame);
    sc.note(sum.clone());
    println!("{sum}");
    let dir = sc.out_dir();
    let _ = std::fs::create_dir_all(&dir);
    let stem = std::path::Path::new(&sc.path).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or("script".into());
    let _ = std::fs::write(dir.join(format!("{stem}.log")), sc.out.join("\n") + "\n");
    sc.done_at = Some(sc.frame + 30);
}

/// Poses the camera rig for the script (in the Update chain right after `run_shots`).
pub fn script_cam(sc: Option<Res<Script>>, mut cam: Query<(&mut Transform, &mut CamRig)>) {
    let Some((eye, target)) = sc.and_then(|s| s.pose) else { return };
    if let Ok((mut t, mut rig)) = cam.single_mut() {
        *t = Transform::from_translation(eye).looking_at(target, Vec3::Y);
        let d = (target - eye).normalize_or(Vec3::NEG_Z);
        rig.yaw = (-d.x).atan2(-d.z);
        rig.pitch = d.y.clamp(-1.0, 1.0).asin();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smoke_script_parses() {
        let txt = std::fs::read_to_string("scripts/smoke.wps").unwrap();
        assert!(parse(&txt).unwrap().len() > 150);
    }

    #[test]
    fn tap_and_drag_expand_into_frames() {
        let s = parse("tap lmb 3
drag a b c
undo all
").unwrap();
        assert_eq!(s.len(), 10);
        assert!(matches!(s[0].op, Op::Press(Btn::M(MouseButton::Left))));
        assert!(matches!(s[1].op, Op::Wait(2)));
        assert!(matches!(s[2].op, Op::Release(Btn::M(MouseButton::Left))));
        assert!(matches!(s[4].op, Op::Press(_)));
        assert!(matches!(s[9].op, Op::Hist(false, None)));
        assert!(parse("bogus step").is_err());
    }
}
