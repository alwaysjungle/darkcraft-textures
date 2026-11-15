//! The Mason brush (user 11-13: "a paint brush that lets me paint a line in any shape or form and it make a wall
//! or mega wall following that path i drew, and it draws straight into the engines ground").
//! In the editor: hold L and move the mouse over the ground (or over Mason itself): the picked piece is laid
//! along the stroke as it is drawn, smooth through the points; let go and it stays, one undo step.
//! I = the next piece, J = standard / megalithic, U = undo the last stroke. RPC mason.brush {kind, type}.
//! The stroke is a key, not the left button, so it never fights the voxel tools for a click.
use super::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};

/// The pieces a stroke can lay, in the order I steps through them: every part can be drawn (user 11-13: "we do
/// this for all parts as an alternative way, the normal way and the crude drawing way").
pub const KINDS: [&str; 62] = [
    // the stroke IS the piece: it follows the line drawn
    "wall", "corridor", "gallery", "causeway", "palisade", "canal", "sewer", "root", "trail", "road", "cliff", "cave", "floor",
    // the stroke's two ends are the piece's two ends
    "bridge", "arcade", "viaduct", "aqueduct", "plank_bridge", "drawbridge", "ramp", "stair", "grand_stair", "stairs",
    // the stroke's extent is the piece's footprint (draw a rough box or a loop round it)
    "room", "hall", "keep", "nave", "courtyard", "cloister", "cells", "crypt", "temple", "portico", "plaza", "platform", "roof", "quay", "stilt_platform", "shack", "pyramid",
    // the stroke's middle is where it stands, its length how big round it is, its direction how it is turned
    "tower", "pillar", "rotunda", "arena", "well", "pit", "basin", "bastion", "stone_circle", "gatehouse", "arch", "trilithon", "obelisk", "monolith", "tomb", "altar",
    "torii", "spiral", "switchback", "lift", "pagoda", "bell_tower",
];

/// The mason.make call a stroke means for `kind` (see KINDS for the four ways a stroke is read).
pub fn stroke_call(kind: &str, mega: bool, pts: &[Vec3]) -> Value {
    let ty = if mega { "megalithic" } else { "standard" };
    let i = KINDS.iter().position(|k| *k == kind).unwrap_or(0);
    let arr = |q: Vec3| json!(q.to_array());
    if i < 13 {
        return json!({"kind": kind, "type": ty, "pts": pts.iter().map(|q| q.to_array()).collect::<Vec<_>>()});
    }
    let (a, z) = (pts[0], pts[pts.len() - 1]);
    if i < 23 {
        // a climb needs somewhere to climb to: flat strokes rise one metre in three
        let flat = Vec3::new(z.x - a.x, 0.0, z.z - a.z).length();
        let climbs = matches!(kind, "stair" | "grand_stair" | "stairs" | "ramp");
        let to = if climbs && (z.y - a.y).abs() < 0.5 { z + Vec3::Y * (flat / 3.0).max(0.6) } else { z };
        return json!({"kind": kind, "type": ty, "from": arr(a), "to": arr(to)});
    }
    // the stroke's box, turned along its longest reach from where it began
    let far = pts.iter().copied().max_by(|p, q| (*p - a).length().total_cmp(&(*q - a).length())).unwrap_or(z);
    let dir = Vec3::new(far.x - a.x, 0.0, far.z - a.z).normalize_or_zero();
    let dir = if dir == Vec3::ZERO { Vec3::Z } else { dir };
    let side = Vec3::new(dir.z, 0.0, -dir.x);
    let (mut u0, mut u1, mut v0, mut v1, mut y) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN, f32::MAX);
    for q in pts {
        let (u, v) = ((*q - a).dot(dir), (*q - a).dot(side));
        (u0, u1, v0, v1, y) = (u0.min(u), u1.max(u), v0.min(v), v1.max(v), y.min(q.y));
    }
    let mid = a + dir * 0.5 * (u0 + u1) + side * 0.5 * (v0 + v1);
    let pos = Vec3::new(mid.x, y, mid.z);
    let yaw = dir.x.atan2(dir.z).to_degrees();
    let (along, across) = (u1 - u0, v1 - v0);
    let mut c = json!({"kind": kind, "type": ty, "pos": arr(pos), "yaw": yaw});
    if i < 40 {
        // a thin stroke is a line, not a box: its footprint is as deep as the kind's own size says
        if across > 0.25 * along && along > 1.0 {
            c["size"] = json!([across, along]);
            c["length"] = json!(along);
        }
    } else if along > 2.0 && matches!(kind, "rotunda" | "arena" | "well" | "pit" | "basin" | "bastion" | "stone_circle") {
        c["diameter"] = json!(along);
        c["radius"] = json!(0.5 * along);
        c["width"] = json!(along);
    }
    c
}

#[derive(Resource, Default)]
pub struct Brush {
    /// which of KINDS
    pub pick: usize,
    pub mega: bool,
    /// the stroke being drawn
    pts: Vec<Vec3>,
    /// the stroke has pieces in the level already (re-laid as it grows)
    live: bool,
}

impl Brush {
    pub fn kind(&self) -> &'static str {
        KINDS[self.pick % KINDS.len()]
    }
    pub fn state(&self) -> Value {
        json!({"kind": self.kind(), "type": if self.mega { "megalithic" } else { "standard" }, "painting": !self.pts.is_empty(), "points": self.pts.len(),
            "kinds": KINDS.to_vec(), "keys": "hold L and move the mouse: paint; I: next piece; J: standard / megalithic; U: undo the last stroke"})
    }
    /// RPC mason.brush {kind, type}.
    pub fn set(&mut self, p: &Value) -> Result<(), String> {
        if let Some(k) = p.get("kind").and_then(|v| v.as_str()) {
            self.pick = KINDS.iter().position(|q| *q == k).ok_or(format!("brush kind: {}", KINDS.join(" | ")))?;
        }
        match p.get("type").and_then(|v| v.as_str()) {
            Some("megalithic") => self.mega = true,
            Some("standard") => self.mega = false,
            Some(t) => return Err(format!("type: standard | megalithic (got {t})")),
            None => {}
        }
        Ok(())
    }
}

/// Where the ray from `o` along `d` first meets the Mason solid (cuts are not seen), within `far` metres.
fn march(ps: &[Piece], o: Vec3, d: Vec3, far: f32) -> Option<f32> {
    let mut t = 0.0f32;
    for _ in 0..160 {
        let x = o + d * t;
        let dist = ps.iter().filter(|q| !q.cut).map(|q| q.dist(x)).fold(f32::MAX, f32::min);
        if dist < 0.03 {
            return Some(t);
        }
        t += dist.max(0.03);
        if t > far {
            break;
        }
    }
    None
}

/// The point under the mouse: the voxel ground or the Mason surface, whichever the ray meets first.
fn under_mouse(world: &mut World) -> Option<Vec3> {
    under_view(world, false)
}

/// The point under the mouse, or (`mid`) under the middle of the view.
pub(super) fn under_view(world: &mut World, mid: bool) -> Option<Vec3> {
    let mut wq = world.query_filtered::<(&Window, &CursorOptions), With<PrimaryWindow>>();
    let (win, cur) = wq.single(world).ok()?;
    let centre = Vec2::new(win.width() * 0.5, win.height() * 0.5);
    // a captured mouse aims with the middle of the view
    let c = if !mid && cur.grab_mode == CursorGrabMode::None { crate::script::cursor().or(win.cursor_position()).unwrap_or(centre) } else { centre };
    let mut cq = world.query_filtered::<(&Camera, &GlobalTransform), With<crate::state::CamRig>>();
    let (cam, gt) = cq.iter(world).next()?;
    let ray = cam.viewport_to_world(gt, c).ok()?;
    let (o, d) = (ray.origin, ray.direction.as_vec3());
    let vox = world.resource::<crate::state::Vw>().0.raycast(o, d, 800.0).map(|(h, n)| (h.as_vec3() + Vec3::splat(0.5) + n.as_vec3() * 0.5) * crate::voxel::VOXEL);
    let far = vox.map_or(800.0, |v| (v - o).length());
    let mason = world.get_resource::<Mason>().and_then(|m| march(&m.last, o, d, far)).map(|t| o + d * t);
    mason.or(vox)
}

/// The brush, every frame in the editor (an exclusive system: a stroke edits the level through the same RPC as
/// everything else).
pub fn paint(world: &mut World) {
    if !world.contains_resource::<Brush>() || world.get_resource::<crate::runtime::Session>().is_some_and(|s| s.playing()) {
        return;
    }
    if world.get_resource::<crate::panel::PanelState>().is_some_and(|p| p.kb) {
        return;
    }
    let Some(keys) = world.get_resource::<ButtonInput<KeyCode>>() else { return };
    let (hold, next, flip, undo) = (keys.pressed(KeyCode::KeyL), keys.just_pressed(KeyCode::KeyI), keys.just_pressed(KeyCode::KeyJ), keys.just_pressed(KeyCode::KeyU));
    if next || flip {
        let mut b = world.resource_mut::<Brush>();
        if next {
            b.pick = (b.pick + 1) % KINDS.len();
        }
        if flip {
            b.mega = !b.mega;
        }
        info!("Mason brush: {} ({})", b.kind(), if b.mega { "megalithic" } else { "standard" });
    }
    if undo && !hold {
        let _ = call(world, "mason.undo", &json!({}));
    }
    if !hold {
        // the stroke is done: what it laid stays
        let mut b = world.resource_mut::<Brush>();
        if !b.pts.is_empty() {
            info!("Mason brush: laid a {} through {} points", b.kind(), b.pts.len());
            b.pts.clear();
            b.live = false;
        }
        return;
    }
    let Some(hit) = under_mouse(world) else { return };
    let (kind, mega, grew, live, pts) = {
        let mut b = world.resource_mut::<Brush>();
        let step = if b.mega { 4.0 } else { 1.0 };
        let grew = b.pts.len() < 400 && b.pts.last().is_none_or(|l| (*l - hit).length() >= step);
        if grew {
            b.pts.push(hit);
        }
        (b.kind(), b.mega, grew, b.live, b.pts.clone())
    };
    if !grew || pts.len() < 2 {
        return;
    }
    // re-lay the stroke with its new point: take back the last lay, lay it again (one undo step in the end)
    if live {
        let _ = call(world, "mason.undo", &json!({}));
    }
    let made = call(world, "mason.make", &stroke_call(kind, mega, &pts));
    if let Err(e) = &made {
        warn!("Mason brush: {e}");
    }
    world.resource_mut::<Brush>().live = made.is_ok();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ray_finds_the_mason_surface() {
        let ps = prepare(&[Piece { pos: Vec3::new(0.0, 0.0, 0.0), size: Vec3::new(20.0, 1.0, 20.0), ..Default::default() }]);
        let t = march(&ps, Vec3::new(0.0, 10.0, 0.0), Vec3::NEG_Y, 100.0).expect("the slab is under the ray");
        assert!((t - 9.5).abs() < 0.06, "the slab's top is 9.5 m down: {t}");
        assert!(march(&ps, Vec3::new(40.0, 10.0, 0.0), Vec3::NEG_Y, 100.0).is_none(), "nothing beside it");
        let mut b = Brush::default();
        b.set(&json!({"kind": "palisade", "type": "megalithic"})).unwrap();
        assert!(b.kind() == "palisade" && b.mega && b.set(&json!({"kind": "sofa"})).is_err());
        // every part can be drawn: a line, two ends, a footprint, or a spot
        let stroke = [Vec3::new(0.0, 2.0, 0.0), Vec3::new(10.0, 2.0, 0.0), Vec3::new(10.0, 2.0, 6.0), Vec3::new(0.0, 2.0, 6.0)];
        assert!(stroke_call("wall", false, &stroke)["pts"].as_array().unwrap().len() == 4);
        let st = stroke_call("stair", false, &stroke[..2]);
        assert!(st["to"][1].as_f64().unwrap() > 4.0, "a flat stroke still climbs: {st}");
        let room = stroke_call("room", true, &stroke);
        assert!(room["type"] == "megalithic" && room["size"].is_array() && room["pos"][1].as_f64().unwrap() == 2.0, "{room}");
        assert!(stroke_call("arena", false, &stroke[..2])["diameter"].as_f64().unwrap() > 9.0);
        // and every kind the brush offers is one mason.make knows
        for k in KINDS {
            let c = stroke_call(k, false, &stroke);
            let known = kit::make(&c, &[]).is_some() || shell::make(&c).is_some() || mega::make(&c).is_ok();
            assert!(known, "the brush offers '{k}' but nothing makes it: {c}");
        }
    }
}
