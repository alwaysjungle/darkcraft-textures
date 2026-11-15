//! SketchUp's VCB (the measurements box) for every sized placement: typed metres go to
//! - a voxel stretch-stamp drag while it is held, or the one just let go (`Owner::Drag` /
//!   `Owner::Last`): `6` + Enter = the length along the drag's main axis, `6,3` = length and
//!   width, `6,3,4` = length, width and height (an empty field keeps the dragged size),
//! - a structure in hand (`Owner::Gen`): `8,8,20` + Enter builds it at the cursor, W x D x H;
//!   `,,30` only sets the height,
//! - an architecture run being dragged (`Owner::Arch`, Line / Level / Ground / Deck pieces):
//!   a length + Enter fixes the run along the way it points.
//! `capture` takes the keys before the hotbar and the tools see them; the owner (main.rs
//! `interact`, arch::aim) takes the Enter with `take_enter`. With nothing dragged or sized the
//! digits pick hotbar slots as before; with a structure in hand or a drag just let go, a lone
//! first digit still picks its slot, and the pick is taken back as soon as more typing follows.

use crate::state::{Catalogue, History, Tool};
use crate::stamp::Kind;
use bevy::prelude::*;
use std::sync::Mutex;

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Owner {
    #[default]
    None,
    Drag,
    Last,
    Gen,
    Arch,
}

/// A voxel drag just let go: typed sizes + Enter redo it at that size while its step is still
/// the newest (`n` = the history length right after it).
#[derive(Clone, Copy)]
pub struct LastDrag {
    pub shape: crate::stamp::Shape,
    pub size: i32,
    pub rot: u8,
    pub a0: IVec3,
    pub a1: IVec3,
    pub layers: i32,
    pub lift: i32,
    pub op: crate::stamp::Op,
    pub fwd: Vec3,
    pub name: &'static str,
    pub n: usize,
    /// the typed sizes it was made at (fields typed later override them)
    pub dims: [Option<f32>; 3],
}

struct State {
    text: String,
    enter: bool,
    /// the just-let-go window ends (s)
    until: f64,
    /// a lone first digit that also picked a hotbar slot: (row, column before, when)
    prov: Option<(usize, usize, f64)>,
    owner: Owner,
}

static ST: Mutex<State> = Mutex::new(State { text: String::new(), enter: false, until: 0.0, prov: None, owner: Owner::None });

/// How long typed sizes still resize a drag after it is let go (s).
const WINDOW_S: f64 = 4.0;
/// How long a lone first digit waits for more typing before it stays a hotbar pick (s).
const PROV_S: f64 = 1.2;

const KEYS: &[(KeyCode, char)] = &[
    (KeyCode::Digit0, '0'), (KeyCode::Digit1, '1'), (KeyCode::Digit2, '2'), (KeyCode::Digit3, '3'), (KeyCode::Digit4, '4'),
    (KeyCode::Digit5, '5'), (KeyCode::Digit6, '6'), (KeyCode::Digit7, '7'), (KeyCode::Digit8, '8'), (KeyCode::Digit9, '9'),
    (KeyCode::Numpad0, '0'), (KeyCode::Numpad1, '1'), (KeyCode::Numpad2, '2'), (KeyCode::Numpad3, '3'), (KeyCode::Numpad4, '4'),
    (KeyCode::Numpad5, '5'), (KeyCode::Numpad6, '6'), (KeyCode::Numpad7, '7'), (KeyCode::Numpad8, '8'), (KeyCode::Numpad9, '9'),
    (KeyCode::Comma, ','), (KeyCode::NumpadComma, ','), (KeyCode::Period, '.'), (KeyCode::NumpadDecimal, '.'),
    (KeyCode::Backspace, '\x08'), (KeyCode::Enter, '\n'), (KeyCode::NumpadEnter, '\n'), (KeyCode::Escape, '\x1b'),
];

/// "6" / "6,3" / "6,3,4" / ",,30" -> (along, across, up) in metres; empty or bad fields: None.
pub fn parse(s: &str) -> [Option<f32>; 3] {
    let mut out = [None; 3];
    for (i, f) in s.split(',').take(3).enumerate() {
        out[i] = f.trim().parse::<f32>().ok().filter(|v| v.is_finite() && *v > 0.0).map(|v| v.min(400.0));
    }
    out
}

/// The typed text (whoever has the box).
pub fn text() -> String {
    ST.lock().map(|s| s.text.clone()).unwrap_or_default()
}

pub fn owner() -> Owner {
    ST.lock().map(|s| s.owner).unwrap_or_default()
}

/// The typed sizes while `o` has the box and something parses (a live preview).
pub fn typed(o: Owner) -> Option<[Option<f32>; 3]> {
    let s = ST.lock().ok()?;
    let t = parse(&s.text);
    (s.owner == o && t.iter().any(|v| v.is_some())).then_some(t)
}

/// Enter this frame for `o`: the typed sizes (the text is used up).
pub fn take_enter(o: Owner) -> Option<[Option<f32>; 3]> {
    let mut s = ST.lock().ok()?;
    if !s.enter || s.owner != o {
        return None;
    }
    s.enter = false;
    let t = parse(&s.text);
    s.text.clear();
    t.iter().any(|v| v.is_some()).then_some(t)
}

/// A drag was let go at `now`: typed sizes resize it for a while.
pub fn open_window(now: f64) {
    if let Ok(mut s) = ST.lock() {
        s.until = now + WINDOW_S;
    }
}

/// A key for previews that must redraw when the typed text changes.
pub fn key() -> u64 {
    ST.lock().map(|s| s.text.bytes().fold(1469598103934665603u64, |h, b| (h ^ b as u64).wrapping_mul(1099511628211))).unwrap_or(0)
}

/// The message tail for `o`: the typed text, or how to type one.
pub fn note(o: Owner) -> String {
    let t = text();
    match (o, t.is_empty()) {
        (Owner::Gen, true) => " | type W,D,H m + Enter to build it here".into(),
        (Owner::Gen, false) => format!(" | typed {t} m - Enter builds it here (W,D,H; ,,30 sets the height only)"),
        (Owner::Arch, true) => " | type a length in m + Enter".into(),
        (Owner::Arch, false) => format!(" | typed {t} m - Enter places the run that long"),
        (_, true) => " | type m + Enter: 6 / 6,3 / 6,3,4".into(),
        (_, false) => format!(" | typed {t} m - Enter sets length, width, height"),
    }
}

fn unpick(st: &mut State, tool: &mut Tool) {
    if let Some((row, col, _)) = st.prov.take() {
        if let Some(c) = tool.col.get_mut(row) {
            *c = col;
        }
    }
}

/// Takes the typed keys for whoever has the box this frame (before the hotbar and the tools
/// read them): digits , . Backspace Enter Esc.
#[allow(clippy::too_many_arguments)]
pub fn capture(
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    time: Res<Time>,
    cat: Res<Catalogue>,
    mut tool: ResMut<Tool>,
    at: Res<crate::arch::ArchTool>,
    hist: Res<History>,
    ps: Res<crate::panel::PanelState>,
) {
    let now = time.elapsed_secs_f64();
    let Ok(mut st) = ST.lock() else { return };
    st.enter = false;
    // a provisional digit's pick is not the tool in hand yet
    let e = match st.prov {
        Some((r, c, _)) => cat.0.get(r).and_then(|row| row.entries.get(c)).unwrap_or(tool.entry(&cat)),
        None => tool.entry(&cat),
    };
    let arr_typing = tool.arr.as_ref().is_some_and(|a| !a.typed.is_empty()) || at.arr.as_ref().is_some_and(|a| !a.typed.is_empty());
    let busy = tool.hand || tool.picker || tool.sky_mode || ps.kb || tool.pushing.is_some() || tool.scaling.is_some() || at.rotating.is_some() || at.moving.is_some() || arr_typing;
    let line = crate::arch::def(e.name).is_some_and(|d| matches!(d.mode, crate::arch::Mode::Line | crate::arch::Mode::Level | crate::arch::Mode::Ground | crate::arch::Mode::Deck));
    let last_ok = now < st.until && tool.last_drag.as_ref().is_some_and(|l| l.n == hist.undo.len() && l.name == e.name);
    let owner = if busy {
        Owner::None
    } else if tool.drag.is_some() {
        Owner::Drag
    } else if e.kind == Kind::Arch && at.drag.is_some() && line {
        Owner::Arch
    } else if e.kind == Kind::Gen {
        Owner::Gen
    } else if last_ok {
        Owner::Last
    } else {
        Owner::None
    };
    if owner != st.owner {
        st.text.clear();
        st.prov = None;
        st.owner = owner;
    }
    if owner == Owner::None {
        return;
    }
    if let Some((row, _, t0)) = st.prov {
        if now - t0 > PROV_S || tool.row != row {
            st.prov = None;
            st.text.clear();
        }
    }
    if mouse.just_pressed(MouseButton::Right) {
        st.text.clear();
        st.prov = None;
    }
    let soft = matches!(owner, Owner::Gen | Owner::Last);
    for &(k, c) in KEYS {
        if !keys.just_pressed(k) {
            continue;
        }
        match c {
            '0'..='9' if soft && st.text.is_empty() && st.prov.is_none() => {
                // a lone digit is still a hotbar pick (it goes through); more typing takes it back
                st.text.push(c);
                st.prov = Some((tool.row, tool.col[tool.row], now));
                continue;
            }
            '0'..='9' | ',' | '.' => {
                unpick(&mut st, &mut tool);
                if st.text.len() < 24 {
                    st.text.push(c);
                }
            }
            '\x08' => {
                if st.text.is_empty() {
                    continue;
                }
                unpick(&mut st, &mut tool);
                st.text.pop();
            }
            '\n' => {
                if st.text.is_empty() {
                    continue;
                }
                unpick(&mut st, &mut tool);
                st.enter = true;
            }
            _ => {
                // Esc: cancels a held drag, clears typed text; with nothing typed it does what it did
                if owner == Owner::Drag {
                    tool.drag = None;
                    tool.msg = "drag cancelled".into();
                } else if st.text.is_empty() {
                    continue;
                }
                st.text.clear();
                st.prov = None;
            }
        }
        keys.clear_just_pressed(k);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_sizes_parse_like_sketchup() {
        assert_eq!(parse("6"), [Some(6.0), None, None]);
        assert_eq!(parse("6,3"), [Some(6.0), Some(3.0), None]);
        assert_eq!(parse("6,3,4.5"), [Some(6.0), Some(3.0), Some(4.5)]);
        assert_eq!(parse(",,30"), [None, None, Some(30.0)]);
        assert_eq!(parse("0,-2,x"), [None, None, None]);
        assert_eq!(parse("9000"), [Some(400.0), None, None]);
    }
}
