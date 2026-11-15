//! The Mason drawing pad (user 11-13: "a window i can pull up i draw a crude mountain or ledge and boom the engine
//! adds a seamless shell of the ledge or mountain to the map and i scale in in map if needed", and "we do this for
//! all parts as an alternative way").
//! F8 in the editor opens it. Pick what the drawing is, draw it crudely with the mouse, press "Put it in the map":
//! it lands where the middle of the view meets the ground, facing the camera. The sliders (size, depth, turn) then
//! re-lay the same drawing in place, so it is scaled in the map, not redrawn. One undo step per drawing.
//! Three readings of a drawing:
//!   side, solid   the drawing is a silhouette seen from the side (a mountain, a ledge, a cliff face): a solid slab
//!   side, turned  the silhouette is turned round its middle (a rock spire, a mound, a vase of a tower)
//!   any brush piece  the drawing is a plan seen from above: the same stroke the brush paints on the ground
//! RPC mason.pad {kind: side | turned | <brush kind>, type, pts: [[x, y], ..] (0..1, y down), span, depth, yaw,
//! at: [x, y, z], place: true, clear: true, open: bool}.
use super::*;
use bevy_egui::{EguiContexts, egui};

/// The canvas is this many units wide and high (its width is `span` metres in the map).
const CW: f32 = 420.0;
const CH: f32 = 280.0;
const SIDE: [&str; 2] = ["side", "turned"];

#[derive(Resource)]
pub struct Pad {
    pub open: bool,
    /// 0 = side solid, 1 = side turned, 2.. = brush::KINDS seen from above
    pick: usize,
    mega: bool,
    /// a solid side drawing swells toward its middle (a body) instead of being a flat cut-out
    full: bool,
    /// the drawing, 0..1 across and down the canvas
    pts: Vec<Vec2>,
    /// metres across the canvas
    span: f32,
    /// a solid side drawing is this thick
    depth: f32,
    /// degrees, on top of facing the camera
    yaw: f32,
    /// where it was put, and the heading it faces there
    at: Option<Vec3>,
    face: f32,
    /// the drawing has pieces in the level (a re-lay takes them back first)
    live: bool,
    todo: Option<Todo>,
    note: String,
}

#[derive(Clone, Copy, PartialEq)]
enum Todo {
    /// lay it where the view's middle meets the ground
    Place,
    /// lay it again where it is (a slider moved)
    Relay,
    Undo,
}

impl Default for Pad {
    fn default() -> Self {
        Pad { open: false, pick: 0, mega: false, full: true, pts: Vec::new(), span: 40.0, depth: 20.0, yaw: 0.0, at: None, face: 0.0, live: false, todo: None, note: String::new() }
    }
}

fn kind_name(pick: usize) -> &'static str {
    if pick < 2 { SIDE[pick] } else { brush::KINDS[(pick - 2) % brush::KINDS.len()] }
}

/// At most `n` of the points, the two ends kept.
fn thin(pts: &[Vec2], n: usize) -> Vec<Vec2> {
    if pts.len() <= n {
        return pts.to_vec();
    }
    (0..n).map(|i| pts[i * (pts.len() - 1) / (n - 1)]).collect()
}

/// The mason.make call a drawing means. `pts` are 0..1 across and down the canvas, `at` where it stands, `face`
/// the heading (radians) that turns the drawing's left-to-right onto the camera's left-to-right.
/// `opt`: megalithic for a plan, a full body (not a flat cut-out) for a solid side drawing.
pub fn pad_call(pick: usize, opt: bool, pts: &[Vec2], span: f32, depth: f32, at: Vec3, face: f32, yaw: f32) -> Result<Value, String> {
    if pts.len() < 2 {
        return Err("draw something first".into());
    }
    let turn = face + yaw.to_radians();
    let tall = span * CH / CW;
    if pick < 2 {
        let mut o: Vec<Vec2> = thin(pts, 48).iter().map(|q| Vec2::new((q.x - 0.5) * span, (1.0 - q.y) * tall)).collect();
        let (a, z) = (o[0], o[o.len() - 1]);
        // an open line (a ridge) is stood on the ground: both ends drop to it; a closed loop (a ledge) is kept
        if (a - z).length() > 0.08 * span {
            if z.y > 0.02 * tall {
                o.push(Vec2::new(z.x, 0.0));
            }
            if a.y > 0.02 * tall {
                o.insert(0, Vec2::new(a.x, 0.0));
            }
        }
        if o.len() < 3 {
            return Err("a side drawing needs a shape, not a straight stroke".into());
        }
        return Ok(json!({"kind": "sketch", "outline": o.iter().map(|q| [q.x, q.y]).collect::<Vec<_>>(), "mode": if pick == 1 { "revolve" } else { "extrude" },
            "depth": depth, "pos": at.to_array(), "yaw": turn.to_degrees(), "base": 0.0, "swell": opt && pick == 0}));
    }
    // a plan: canvas right is the camera's right, canvas up is away from the camera
    let (r, f) = (Vec3::new(turn.cos(), 0.0, -turn.sin()), Vec3::new(-turn.sin(), 0.0, -turn.cos()));
    let w: Vec<Vec3> = thin(pts, 200).iter().map(|q| at + r * (q.x - 0.5) * span + f * (0.5 - q.y) * tall).collect();
    Ok(brush::stroke_call(kind_name(pick), opt, &w))
}

impl Pad {
    pub fn state(&self) -> Value {
        let mut kinds: Vec<&str> = SIDE.to_vec();
        kinds.extend(brush::KINDS);
        json!({"open": self.open, "kind": kind_name(self.pick), "type": if self.mega { "megalithic" } else { "standard" }, "points": self.pts.len(), "span": self.span, "full": self.full,
            "depth": self.depth, "yaw": self.yaw, "at": self.at.map(|a| a.to_array()), "in_map": self.live, "note": self.note, "kinds": kinds,
            "keys": "F8: open the pad; draw with the left button; Put it in the map; then size / depth / turn re-lay it in place"})
    }
    /// RPC mason.pad: the same things the window does.
    pub fn set(&mut self, p: &Value) -> Result<(), String> {
        let num = |k: &str| p.get(k).and_then(|v| v.as_f64()).map(|v| v as f32);
        if let Some(o) = p.get("open").and_then(|v| v.as_bool()) {
            self.open = o;
        }
        if let Some(k) = p.get("kind").and_then(|v| v.as_str()) {
            self.pick = SIDE.iter().position(|q| *q == k).or(brush::KINDS.iter().position(|q| *q == k).map(|i| i + 2)).ok_or(format!("pad kind: side | turned | {}", brush::KINDS.join(" | ")))?;
        }
        match p.get("type").and_then(|v| v.as_str()) {
            Some("megalithic") => self.mega = true,
            Some("standard") => self.mega = false,
            Some(t) => return Err(format!("type: standard | megalithic (got {t})")),
            None => {}
        }
        if p.get("clear").and_then(|v| v.as_bool()) == Some(true) {
            (self.live, self.at) = (false, None);
            self.pts.clear();
        }
        if let Some(a) = p.get("pts").and_then(|v| v.as_array()) {
            self.pts = a.iter().filter_map(|q| q.as_array()).filter(|q| q.len() >= 2).filter_map(|q| Some(Vec2::new(q[0].as_f64()? as f32, q[1].as_f64()? as f32).clamp(Vec2::ZERO, Vec2::ONE))).take(400).collect();
        }
        let moved = ["span", "depth", "yaw", "full"].iter().any(|k| p.get(*k).is_some());
        self.full = p.get("full").and_then(|v| v.as_bool()).unwrap_or(self.full);
        self.span = num("span").unwrap_or(self.span).clamp(1.0, 2000.0);
        self.depth = num("depth").unwrap_or(self.depth).clamp(0.5, 600.0);
        self.yaw = num("yaw").unwrap_or(self.yaw).clamp(-180.0, 180.0);
        if let Some(a) = f3(p.get("at")) {
            (self.at, self.face) = (Some(Vec3::from_array(a)), 0.0);
        }
        if p.get("place").and_then(|v| v.as_bool()) == Some(true) {
            self.todo = Some(if self.at.is_some() { Todo::Relay } else { Todo::Place });
        } else if moved && self.live {
            self.todo = Some(Todo::Relay);
        }
        Ok(())
    }
}

/// The window. It only records what was asked; `pad_apply` does it (the level is edited through the RPC).
pub fn pad_ui(mut ctxs: EguiContexts, pad: Option<ResMut<Pad>>, mut ps: ResMut<crate::panel::PanelState>, keys: Res<ButtonInput<KeyCode>>) -> Result {
    let Some(mut pad) = pad else { return Ok(()) };
    if keys.just_pressed(KeyCode::F8) && !ps.kb {
        pad.open = !pad.open;
    }
    if !pad.open {
        return Ok(());
    }
    let ctx = ctxs.ctx_mut()?.clone();
    let gold = egui::Color32::from_rgb(214, 170, 74);
    let (mut pick, mut mega, mut span, mut depth, mut yaw, mut full) = (pad.pick, pad.mega, pad.span, pad.depth, pad.yaw, pad.full);
    let mut pts = std::mem::take(&mut pad.pts);
    let mut todo = None;
    let mut wipe = false;
    let note = pad.note.clone();
    let live = pad.live;
    let shown = egui::Window::new("Mason: draw it").collapsible(true).resizable(false).default_pos(egui::pos2(10.0, 178.0)).show(&ctx, |ui| {
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("pad_kind").selected_text(match pick {
                0 => "from the side: a solid shape".to_string(),
                1 => "from the side: turned round".to_string(),
                _ => format!("from above: {}", kind_name(pick)),
            }).height(320.0).show_ui(ui, |ui| {
                ui.selectable_value(&mut pick, 0, "from the side: a solid shape (mountain, ledge, cliff)");
                ui.selectable_value(&mut pick, 1, "from the side: turned round (spire, mound)");
                for (i, k) in brush::KINDS.iter().enumerate() {
                    ui.selectable_value(&mut pick, i + 2, format!("from above: {k}"));
                }
            });
            if pick >= 2 {
                ui.checkbox(&mut mega, "megalithic");
            }
            if pick == 0 {
                ui.checkbox(&mut full, "full body").on_hover_text("on: thin at the outline, thick in the middle. off: a flat cut-out of even thickness (a ledge to stand on)");
            }
        });
        let (resp, painter) = ui.allocate_painter(egui::vec2(CW, CH), egui::Sense::drag());
        let rect = resp.rect;
        painter.rect_filled(rect, 0.0, egui::Color32::from_rgb(24, 26, 30));
        let line = egui::Stroke::new(1.0, egui::Color32::from_rgb(70, 74, 82));
        if pick < 2 {
            // the ground, and a person for scale
            painter.line_segment([rect.left_bottom() + egui::vec2(0.0, -1.0), rect.right_bottom() + egui::vec2(0.0, -1.0)], egui::Stroke::new(2.0, gold));
            let man = (1.8 / span * CW).max(1.0);
            painter.line_segment([rect.left_bottom() + egui::vec2(12.0, -1.0), rect.left_bottom() + egui::vec2(12.0, -1.0 - man)], egui::Stroke::new(3.0, egui::Color32::WHITE));
        } else {
            painter.line_segment([rect.center_top(), rect.center_bottom()], line);
            painter.line_segment([rect.left_center(), rect.right_center()], line);
        }
        if resp.drag_started() && live {
            // a new drawing after one was put in the map: start clean
            wipe = true;
            pts.clear();
        }
        if resp.dragged() {
            if let Some(m) = resp.interact_pointer_pos() {
                let q = Vec2::new(((m.x - rect.left()) / CW).clamp(0.0, 1.0), ((m.y - rect.top()) / CH).clamp(0.0, 1.0));
                if pts.len() < 400 && pts.last().is_none_or(|l| (*l - q).length() > 0.012) {
                    pts.push(q);
                }
            }
        }
        if pts.len() >= 2 {
            let shape: Vec<egui::Pos2> = pts.iter().map(|q| egui::pos2(rect.left() + q.x * CW, rect.top() + q.y * CH)).collect();
            painter.add(egui::Shape::line(shape, egui::Stroke::new(2.5, egui::Color32::from_rgb(235, 235, 225))));
        }
        ui.label(if pick < 2 { "Draw the outline. The gold line is the ground; the white tick is a person." } else { "Draw the plan. Up is away from you." });
        ui.add(egui::Slider::new(&mut span, 2.0..=1200.0).logarithmic(true).text("metres across"));
        if pick == 0 {
            ui.add(egui::Slider::new(&mut depth, 0.5..=400.0).logarithmic(true).text("metres thick"));
        }
        ui.add(egui::Slider::new(&mut yaw, -180.0..=180.0).text("turn"));
        ui.horizontal(|ui| {
            if ui.button(egui::RichText::new("Put it in the map").color(gold).strong()).clicked() {
                todo = Some(Todo::Place);
            }
            if ui.button("Clear").clicked() {
                pts.clear();
                wipe = true;
            }
            if ui.button("Undo").clicked() {
                todo = Some(Todo::Undo);
            }
        });
        if !note.is_empty() {
            ui.label(note);
        }
    });
    if let Some(r) = shown.map(|s| s.response.rect) {
        ps.rects.push(Rect::new(r.min.x, r.min.y, r.max.x, r.max.y));
    }
    let moved = live && !wipe && (pick != pad.pick || mega != pad.mega || full != pad.full || span != pad.span || depth != pad.depth || yaw != pad.yaw);
    (pad.pick, pad.mega, pad.full, pad.span, pad.depth, pad.yaw, pad.pts) = (pick, mega, full, span, depth, yaw, pts);
    if wipe {
        // what is in the map stays; the next "Put it in the map" is a new piece
        (pad.live, pad.at) = (false, None);
    }
    if todo.is_some() {
        pad.todo = todo;
    } else if moved && pad.todo.is_none() {
        pad.todo = Some(Todo::Relay);
    }
    Ok(())
}

/// Carries out what the pad asked, every frame in the editor.
pub fn pad_apply(world: &mut World) {
    let Some(todo) = world.get_resource_mut::<Pad>().and_then(|mut p| p.todo.take()) else { return };
    if todo == Todo::Undo {
        let r = call(world, "mason.undo", &json!({}));
        let mut p = world.resource_mut::<Pad>();
        (p.live, p.at) = (false, None);
        p.note = r.err().unwrap_or_default();
        return;
    }
    let place = todo == Todo::Place || world.resource::<Pad>().at.is_none();
    if place {
        // where the middle of the view meets the ground, facing the camera
        let hit = brush::under_view(world, true);
        let mut cq = world.query_filtered::<&GlobalTransform, With<crate::state::CamRig>>();
        let f = cq.iter(world).next().map(|g| g.forward().as_vec3()).unwrap_or(Vec3::NEG_Z);
        let mut p = world.resource_mut::<Pad>();
        let Some(hit) = hit else {
            p.note = "look at the ground where it should stand, then press again".into();
            return;
        };
        (p.at, p.face, p.live) = (Some(hit), (-f.x).atan2(-f.z), false);
    }
    let (made, live) = {
        let p = world.resource::<Pad>();
        (pad_call(p.pick, if p.pick < 2 { p.full } else { p.mega }, &p.pts, p.span, p.depth, p.at.unwrap_or(Vec3::ZERO), p.face, p.yaw), p.live)
    };
    let made = made.and_then(|c| {
        if live {
            let _ = call(world, "mason.undo", &json!({}));
        }
        call(world, "mason.make", &c)
    });
    let mut p = world.resource_mut::<Pad>();
    p.live = made.is_ok();
    p.note = match made {
        Ok(_) => format!("in the map: {} ({:.0} m across). Move the sliders to resize it there.", kind_name(p.pick), p.span),
        Err(e) => e,
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crude_drawing_becomes_a_piece() {
        // a mountain ridge drawn left to right, well above the ground line
        let ridge: Vec<Vec2> = (0..=60).map(|i| {
            let x = 0.05 + 0.9 * i as f32 / 60.0;
            Vec2::new(x, 0.85 - 0.6 * (1.0 - (2.0 * x - 1.0).abs()).powf(1.5))
        }).collect();
        let at = Vec3::new(10.0, 2.0, 5.0);
        for pick in 0..2 {
            let c = pad_call(pick, false, &ridge, 80.0, 12.0, at, 0.3, 20.0).unwrap();
            let ps = shell::make(&c).expect("sketch is a shell kind").unwrap();
            assert!(!ps.is_empty(), "{c}");
            let q = &ps[0];
            // it stands on the ground at `at`: solid just above it, air well over its top
            assert!(q.dist(at + Vec3::Y * 2.0) < 0.0, "pick {pick}: not solid over its foot: {}", q.dist(at + Vec3::Y * 2.0));
            assert!(q.dist(at + Vec3::Y * 80.0) > 0.0, "pick {pick}: solid in the sky");
            // twice the span is twice the size
            let big = shell::make(&pad_call(pick, false, &ridge, 160.0, 12.0, at, 0.3, 20.0).unwrap()).unwrap().unwrap();
            assert!(big[0].size.max_element() > 1.8 * q.size.max_element(), "pick {pick}");
        }
        // a full body: the same outline seen from the front, thin at its edge, thick in its middle, flat on the ground
        let flat = shell::make(&pad_call(0, false, &ridge, 80.0, 12.0, at, 0.0, 0.0).unwrap()).unwrap().unwrap();
        let body = shell::make(&pad_call(0, true, &ridge, 80.0, 12.0, at, 0.0, 0.0).unwrap()).unwrap().unwrap();
        let (flat, body) = (&flat[0], &body[0]);
        let mid = at + Vec3::Y * 3.0;
        assert!(body.dist(mid) < 0.0 && body.dist(mid + Vec3::Z * 5.0) < 0.0, "thick in the middle, down at the ground: {}", body.dist(mid + Vec3::Z * 5.0));
        assert!(body.dist(mid + Vec3::Z * 7.0) > 0.0 && body.dist(mid - Vec3::Y * 4.0) > 0.0, "no thicker than asked, nothing under the ground");
        // near the peak (the drawing's top is 0.25 down the canvas: about 40 m up) the cut-out is 12 m thick, the body thin
        let peak = at + Vec3::Y * 36.0;
        assert!(flat.dist(peak) < 0.0 && flat.dist(peak + Vec3::Z * 5.0) < 0.0, "the cut-out is as thick at its peak");
        assert!(body.dist(peak) < 0.0 && body.dist(peak + Vec3::Z * 5.0) > 0.0, "the body thins toward its edge: {}", body.dist(peak + Vec3::Z * 5.0));
        // a ledge drawn above the ground line stays that high
        let loop_: Vec<Vec2> = [[0.2, 0.5], [0.8, 0.5], [0.8, 0.6], [0.2, 0.6], [0.2, 0.51]].iter().map(|q| Vec2::new(q[0], q[1])).collect();
        let ledge = shell::make(&pad_call(0, false, &loop_, 60.0, 6.0, at, 0.0, 0.0).unwrap()).unwrap().unwrap();
        // 60 m across is 40 m high: the loop spans 16 to 20 m over the ground
        assert!(ledge[0].dist(at + Vec3::Y * 18.0) < 0.0 && ledge[0].dist(at + Vec3::Y * 10.0) > 0.0 && ledge[0].dist(at + Vec3::Y * 24.0) > 0.0, "the ledge floats where it was drawn");
        // a plan: the brush's pieces, laid round `at`
        for (i, k) in brush::KINDS.iter().enumerate() {
            let c = pad_call(i + 2, i % 2 == 1, &ridge, 60.0, 8.0, at, 0.0, 0.0).unwrap();
            assert_eq!(c["kind"].as_str(), Some(*k));
        }
        let wall = pad_call(2, false, &ridge, 60.0, 8.0, at, 0.0, 0.0).unwrap();
        let w = wall["pts"].as_array().unwrap();
        assert_eq!(w.len(), ridge.len());
        // canvas left is map -x when facing -z, and the plan is flat at the ground it was put on
        assert!(w[0][0].as_f64().unwrap() < 10.0 && w[60][0].as_f64().unwrap() > 10.0 && (w[0][1].as_f64().unwrap() - 2.0).abs() < 1e-4);
        assert!(pad_call(0, false, &[], 60.0, 8.0, at, 0.0, 0.0).is_err());
        // the RPC takes a drawing and a place
        let mut p = Pad::default();
        p.set(&json!({"kind": "turned", "pts": [[0.2, 0.9], [0.5, 0.2], [0.8, 0.9]], "span": 30, "at": [0, 0, 0], "place": true})).unwrap();
        assert!(p.todo == Some(Todo::Relay) && p.pick == 1 && p.pts.len() == 3 && p.state()["kind"] == "turned");
        assert!(p.set(&json!({"kind": "banana"})).is_err());
    }
}
