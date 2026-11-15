//! wpctl methods of the craft terrain (round C3): every craft editor tool is a command, so a scene
//! is built from a script. Each edit is one undoable step on the editor's History (`edit.undo` /
//! `edit.redo`, the same stack as hand edits) and is saved to `<map>/craft.json` at once; voxel
//! sculpts are ordinary voxel steps (saved with the map by `map.save`).
use super::*;
use crate::voxel::{chunk_of, family, Family, Vox, AIR};
use serde_json::{json, Value};

pub const METHODS: [&str; 12] = [
    "craft.info",
    "craft.palette",
    "craft.paint",
    "craft.decay",
    "craft.region",
    "craft.step",
    "craft.sculpt",
    "craft.place",
    "craft.scatter",
    "craft.water",
    "craft.clear",
    "craft.save",
];

pub const HINT: &str = "craft terrain methods (docs/AGENT_API.md): paint {mat, shape}, decay {amount, mode: max|set|add|sub, soft, shape}, region {rect?, tear, overhang, stagger, boards, board, felt_inset, sag, face: strata|panel|auto, auto_h, pitch, panel_w, peel}, step {step}, sculpt {mode: raise|lower|flat|cliff, h, soft?, mat?, shape}, place {kind (craft.kinds builders, knight, pompom_tree, cloud), x, z | line:[[x,z],..] (panel_w?, overlap?, h?, crenels?:[w,h,period]), params?, yaw?, tilt?, decay?, sink?, align?, s?, seed?, lift?}, scatter {kind, n, area:[x0,z0,x1,z1], seed?, max_slope?, min_y?, max_y?, spacing?, on?:[mats], not_on?:[mats], s?, yaw?:[a,b], tilt?:[a,b], variants? (seeds per call, default 6)}, water {level, shape}, clear {what: paint|decay|pieces|regions}; a shape is x,z,r | rect:[x0,z0,x1,z1] | points:[[x,z],..],w";

pub fn owns(m: &str) -> bool {
    METHODS.contains(&m)
}

fn f(p: &Value, k: &str) -> Option<f32> {
    p.get(k).and_then(|v| v.as_f64()).map(|v| v as f32)
}

fn need(p: &Value, k: &str) -> Result<f32, String> {
    f(p, k).ok_or_else(|| format!("{k} must be a number"))
}

fn rect_of(v: Option<&Value>) -> Option<[f32; 4]> {
    let a = v?.as_array()?;
    if a.len() != 4 {
        return None;
    }
    let r: Vec<f32> = a.iter().filter_map(|x| x.as_f64().map(|x| x as f32)).collect();
    (r.len() == 4).then(|| [r[0].min(r[2]), r[1].min(r[3]), r[0].max(r[2]), r[1].max(r[3])])
}

enum Shape {
    Disc(Vec2, f32),
    Rect([f32; 4]),
    Band(Vec<Vec2>, f32),
}

fn shape(p: &Value) -> Result<Shape, String> {
    if let Some(r) = rect_of(p.get("rect")) {
        return Ok(Shape::Rect(r));
    }
    if let Some(a) = p.get("points").and_then(|v| v.as_array()) {
        let pts: Vec<Vec2> = a.iter().filter_map(|q| q.as_array().filter(|q| q.len() >= 2).map(|q| Vec2::new(q[0].as_f64().unwrap_or(0.0) as f32, q[1].as_f64().unwrap_or(0.0) as f32))).collect();
        if pts.len() < 2 {
            return Err("points needs at least two [x, z] points".into());
        }
        return Ok(Shape::Band(pts, f(p, "w").unwrap_or(2.0).max(0.1)));
    }
    Ok(Shape::Disc(Vec2::new(need(p, "x")?, need(p, "z")?), f(p, "r").unwrap_or(3.0).max(0.1)))
}

/// Signed distance (m) into the shape (+ inside).
fn inside(s: &Shape, q: Vec2) -> f32 {
    match s {
        Shape::Disc(c, r) => r - q.distance(*c),
        Shape::Rect(r) => (q.x - r[0]).min(r[2] - q.x).min(q.y - r[1]).min(r[3] - q.y),
        Shape::Band(pts, w) => {
            let mut d = f32::MAX;
            for s in pts.windows(2) {
                let (a, b) = (s[0], s[1]);
                let ab = b - a;
                let t = ((q - a).dot(ab) / ab.length_squared().max(1e-9)).clamp(0.0, 1.0);
                d = d.min(q.distance(a + ab * t));
            }
            w * 0.5 - d
        }
    }
}

fn bbox(s: &Shape, m: f32) -> [f32; 4] {
    match s {
        Shape::Disc(c, r) => [c.x - r - m, c.y - r - m, c.x + r + m, c.y + r + m],
        Shape::Rect(r) => [r[0] - m, r[1] - m, r[2] + m, r[3] + m],
        Shape::Band(pts, w) => {
            let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
            for p in pts {
                lo = lo.min(*p);
                hi = hi.max(*p);
            }
            [lo.x - w - m, lo.y - w - m, hi.x + w + m, hi.y + w + m]
        }
    }
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The cells (0.5 m columns) a shape covers, with a weight (a soft edge `soft` m wide inside).
fn cells(s: &Shape, soft: f32) -> Vec<((i32, i32), f32)> {
    let b = bbox(s, 0.5);
    let (x0, z0, x1, z1) = ((b[0] / VOXEL).floor() as i32, (b[1] / VOXEL).floor() as i32, (b[2] / VOXEL).ceil() as i32, (b[3] / VOXEL).ceil() as i32);
    let mut out = Vec::new();
    for k in z0..=z1 {
        for i in x0..=x1 {
            let q = Vec2::new((i as f32 + 0.5) * VOXEL, (k as f32 + 0.5) * VOXEL);
            let d = inside(s, q);
            let w = if soft <= 0.0 { (d >= 0.0) as u8 as f32 } else { smooth(-0.25 * VOXEL, soft, d) };
            if w > 0.0 {
                out.push(((i, k), w));
            }
        }
    }
    out
}

fn hu(seed: u32, i: u32) -> f32 {
    let mut h = seed.wrapping_mul(0x9e37_79b9) ^ i.wrapping_mul(0x85eb_ca6b);
    h ^= h >> 16;
    h = h.wrapping_mul(0x7feb_352d);
    h ^= h >> 15;
    (h & 0xff_ffff) as f32 / 16_777_216.0
}

/// One undoable step on the editor's History, and the chunks it touches re-mesh.
fn commit(world: &mut bevy::prelude::World, d: Diff, label: String) {
    let cells: Vec<(i32, i32)> = d.paint.iter().chain(d.decay.iter()).map(|x| x.0).collect();
    if let Some(mut vw) = world.get_resource_mut::<crate::state::Vw>() {
        if d.map.is_some() {
            dirty_all(&mut vw.0);
        } else {
            dirty_cells(&mut vw.0, &cells);
        }
    }
    if let Some(mut h) = world.get_resource_mut::<crate::state::History>() {
        h.undo.push(crate::state::Step { label, craft: Some(d), ..Default::default() });
        h.redo.clear();
    }
}

pub fn call(world: &mut bevy::prelude::World, m: &str, p: &Value) -> Result<Value, String> {
    match m {
        "craft.info" => Ok(read(|st| {
            json!({"on": on(), "medium": crate::medium::name(), "file": path(), "step": st.map.step, "base": st.map.base,
                "regions": st.map.regions, "paint_cells": st.paint.len(), "decay_cells": st.decay.len(), "pieces": st.map.pieces.len(), "terrain_tex": super::tex::INFO.lock().unwrap().clone()})
        })),
        "craft.palette" => Ok(json!({"materials": PALETTE.iter().enumerate().skip(1).map(|(i, c)| json!({"id": i, "name": c.name, "skin": format!("{:?}", c.skin), "srgb": c.srgb})).collect::<Vec<_>>()})),
        "craft.paint" => paint(world, p),
        "craft.decay" => decay(world, p),
        "craft.region" | "craft.step" => settings(world, m, p),
        "craft.sculpt" => sculpt(world, p),
        "craft.place" => place(world, p, false),
        "craft.scatter" => place(world, p, true),
        "craft.water" => water(world, p),
        "craft.clear" => clear(world, p),
        "craft.save" => read(|st| save(st)).map(|path| json!({"saved": path})),
        _ => Err(format!("unknown craft method {m}")),
    }
}

fn paint(world: &mut bevy::prelude::World, p: &Value) -> Result<Value, String> {
    let name = p.get("mat").and_then(|v| v.as_str().map(String::from).or_else(|| v.as_u64().map(|n| n.to_string()))).ok_or("mat must be a craft material (craft.palette)")?;
    let id = if name == "none" { 0 } else { mat_id(&name).filter(|&i| i > 0).ok_or_else(|| format!("no craft material {name} (craft.palette lists them)"))? };
    let cs = cells(&shape(p)?, 0.0);
    let mut d = Diff::default();
    write(|st| {
        for (c, _) in &cs {
            let old = st.paint.get(c).copied().unwrap_or(0);
            if old != id {
                d.paint.push((*c, old, id));
                if id == 0 {
                    st.paint.remove(c);
                } else {
                    st.paint.insert(*c, id);
                }
            }
        }
        save(st)
    })?;
    let n = d.paint.len();
    commit(world, d, format!("craft paint {name} ({n} cells)"));
    Ok(json!({"cells": n, "mat": name, "id": id}))
}

fn decay(world: &mut bevy::prelude::World, p: &Value) -> Result<Value, String> {
    let amount = f(p, "amount").unwrap_or(1.0).clamp(0.0, 1.0);
    let mode = p.get("mode").and_then(|v| v.as_str()).unwrap_or("max").to_string();
    let cs = cells(&shape(p)?, f(p, "soft").unwrap_or(1.0));
    let mut d = Diff::default();
    write(|st| {
        for (c, w) in &cs {
            let old = st.decay.get(c).copied().unwrap_or(0);
            let o = old as f32 / 255.0;
            let a = amount * w;
            let n = match mode.as_str() {
                "set" => o + (amount - o) * w,
                "add" => o + a,
                "sub" => o - a,
                _ => o.max(a),
            };
            let nv = (n.clamp(0.0, 1.0) * 255.0).round() as u8;
            if nv != old {
                d.decay.push((*c, old, nv));
                if nv == 0 {
                    st.decay.remove(c);
                } else {
                    st.decay.insert(*c, nv);
                }
            }
        }
        save(st)
    })?;
    let n = d.decay.len();
    commit(world, d, format!("craft decay {mode} {amount:.2} ({n} cells)"));
    Ok(json!({"cells": n}))
}

fn settings(world: &mut bevy::prelude::World, m: &str, p: &Value) -> Result<Value, String> {
    let mut d = Diff::default();
    let out = write(|st| {
        let old = st.map.clone();
        if m == "craft.step" {
            st.map.step = need(p, "step")?.clamp(0.05, 2.0);
        } else {
            let rect = rect_of(p.get("rect"));
            let mut r = match rect {
                Some(q) => Region { rect: Some(q), ..st.map.base.clone() },
                None => st.map.base.clone(),
            };
            if let Some(v) = f(p, "tear") {
                r.tear = v;
            }
            if let Some(v) = f(p, "overhang") {
                r.overhang = v;
            }
            if let Some(v) = f(p, "stagger") {
                r.stagger = v;
            }
            if let Some(v) = p.get("boards").and_then(|v| v.as_u64()) {
                r.boards = v as u32;
            }
            if let Some(v) = p.get("board").and_then(|v| v.as_str()) {
                mat_id(v).ok_or_else(|| format!("no board material {v}"))?;
                r.board = v.into();
            }
            if let Some(v) = f(p, "felt_inset") {
                r.felt_inset = v;
            }
            if let Some(v) = f(p, "sag") {
                r.sag = v;
            }
            if let Some(v) = p.get("face").and_then(|v| v.as_str()) {
                if v != "strata" && v != "panel" && v != "auto" {
                    return Err(format!("face must be strata, panel or auto, not {v}"));
                }
                r.face = v.into();
            }
            if let Some(v) = f(p, "auto_h") {
                r.auto_h = v;
            }
            if let Some(v) = f(p, "pitch") {
                r.pitch = v;
            }
            if let Some(v) = f(p, "panel_w") {
                r.panel_w = v;
            }
            if let Some(v) = f(p, "peel") {
                r.peel = v;
            }
            if rect.is_some() {
                st.map.regions.push(r);
            } else {
                st.map.base = r;
            }
        }
        d.map = Some((old, st.map.clone()));
        save(st)?;
        Ok::<Value, String>(json!({"step": st.map.step, "base": st.map.base, "regions": st.map.regions.len()}))
    })?;
    commit(world, d, format!("{m}"));
    Ok(out)
}

/// Surface height (m) of a terrain column at cell (i, k) and its top material, from the density
/// (the iso level between the top solid voxel and the one above).
fn column(w: &crate::voxel::World, i: i32, k: i32) -> Option<(f32, u8)> {
    for j in (-64..320).rev() {
        let p = IVec3::new(i, j, k);
        let v = w.get(p);
        if family(v.mat) == Family::Terrain && v.solid() {
            let a = v.den as f32 / 255.0;
            let up = w.get(p + IVec3::Y);
            let b = if family(up.mat) == Family::Terrain { up.den as f32 / 255.0 } else { 0.0 };
            let t = if (a - b).abs() > 1e-4 { ((a - 0.5) / (a - b)).clamp(0.0, 1.0) } else { 0.5 };
            return Some(((j as f32 + 0.5 + t) * VOXEL, v.mat));
        }
    }
    None
}

fn write_column(w: &mut crate::voxel::World, i: i32, k: i32, cur: f32, target: f32, mat: u8, edit: &mut crate::stamp::Edit) {
    let lo = (cur.min(target) / VOXEL - 0.5).floor() as i32 - 2;
    let hi = (cur.max(target) / VOXEL - 0.5).ceil() as i32 + 2;
    for j in lo..=hi {
        let p = IVec3::new(i, j, k);
        // loaded chunks and known-empty air chunks only (never a chunk still to stream in)
        let ck = chunk_of(p).0;
        if !w.chunks.contains_key(&ck) && !w.empty.contains(&ck) {
            continue;
        }
        let v = w.get(p);
        if family(v.mat) == Family::Building {
            continue;
        }
        let yc = (j as f32 + 0.5) * VOXEL;
        let d = (0.5 + (target - yc) / VOXEL).clamp(0.0, 1.0);
        let den = (d * 255.0).round() as u8;
        let nv = if den == 0 { AIR } else { Vox { mat: if family(v.mat) == Family::Terrain { v.mat } else { mat }, den } };
        if nv != v {
            let old = w.set(p, nv);
            edit.push((p, old));
        }
    }
}

fn sculpt(world: &mut bevy::prelude::World, p: &Value) -> Result<Value, String> {
    let mode = p.get("mode").and_then(|v| v.as_str()).unwrap_or("raise").to_string();
    let h = f(p, "h").unwrap_or(1.0);
    let sh = shape(p)?;
    let soft = f(p, "soft").unwrap_or(if mode == "cliff" { 0.12 } else { 1.5 });
    let mat = p.get("mat").and_then(|v| v.as_u64()).map(|m| m as u8).filter(|m| (1..=8).contains(m));
    let cs = cells(&sh, soft.max(0.01));
    let mut edit: crate::stamp::Edit = Vec::new();
    let (mut cols, mut skipped) = (0u32, 0u32);
    {
        let mut vw = world.resource_mut::<crate::state::Vw>();
        let w = &mut vw.0;
        for ((i, k), wt) in cs {
            let Some((cur, top)) = column(w, i, k) else {
                skipped += 1;
                continue;
            };
            let target = match mode.as_str() {
                "lower" => cur - h * wt,
                "flat" | "cliff" => cur + (h - cur) * wt,
                _ => cur + h * wt,
            };
            if (target - cur).abs() < 0.004 {
                continue;
            }
            write_column(w, i, k, cur, target, mat.unwrap_or(top), &mut edit);
            cols += 1;
        }
    }
    let n = edit.len();
    if n > 0 {
        if let Some(mut hist) = world.get_resource_mut::<crate::state::History>() {
            hist.undo.push(crate::state::Step::labeled(edit, format!("craft sculpt {mode} {h:.2}")));
            hist.redo.clear();
        }
    }
    Ok(json!({"columns": cols, "voxels": n, "skipped_no_ground": skipped}))
}

/// Ground under (x, z): height bilinear over the four columns, normal from +-0.5 m.
fn ground(w: &crate::voxel::World, x: f32, z: f32) -> Option<(f32, [f32; 3])> {
    let h = |x: f32, z: f32| -> Option<f32> {
        let (fx, fz) = (x / VOXEL - 0.5, z / VOXEL - 0.5);
        let (i, k) = (fx.floor() as i32, fz.floor() as i32);
        let (tx, tz) = (fx - i as f32, fz - k as f32);
        let a = column(w, i, k)?.0;
        let b = column(w, i + 1, k)?.0;
        let c = column(w, i, k + 1)?.0;
        let d = column(w, i + 1, k + 1)?.0;
        Some((a * (1.0 - tx) + b * tx) * (1.0 - tz) + (c * (1.0 - tx) + d * tx) * tz)
    };
    let y = h(x, z)?;
    let (hx0, hx1, hz0, hz1) = (h(x - 0.5, z)?, h(x + 0.5, z)?, h(x, z - 0.5)?, h(x, z + 0.5)?);
    let n = Vec3::new(hx0 - hx1, 1.0, hz0 - hz1).normalize();
    Some((y, n.to_array()))
}

fn names(p: &Value, k: &str) -> Vec<u8> {
    p.get(k).and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().and_then(mat_id)).collect()).unwrap_or_default()
}

fn place(world: &mut bevy::prelude::World, p: &Value, scatter: bool) -> Result<Value, String> {
    let kind = p.get("kind").and_then(|v| v.as_str()).ok_or("kind must be a piece kind: a craft.kinds builder (cardboard_slab, felt_sheet, ..), knight, pompom_tree or cloud")?.to_string();
    let builder = is_builder(&kind);
    if !builder && !["knight", "pompom_tree", "cloud"].contains(&kind.as_str()) {
        return Err(format!("no piece kind {kind}: craft.kinds lists the builders; also knight, pompom_tree, cloud"));
    }
    if builder && !crate::arch::craft::enabled() {
        return Err("builder pieces need a craft boot (--craft or WP_CRAFT=1)".into());
    }
    let s = f(p, "s").unwrap_or(1.0).clamp(0.05, 20.0);
    let seed = p.get("seed").and_then(|v| v.as_u64()).unwrap_or(1) as u32;
    let lift = f(p, "lift").unwrap_or(if kind == "cloud" { 7.0 } else { 0.0 });
    let sink = f(p, "sink").unwrap_or(if builder { 0.03 } else { 0.0 });
    let params = p.get("params").cloned().unwrap_or_else(|| json!({}));
    if !params.is_object() {
        return Err("params must be an object (the builder's, see craft.kinds)".into());
    }
    let decay = f(p, "decay").map(|v| v.clamp(0.0, 1.0));
    let yaw_r = rng2(p, "yaw", if scatter { [0.0, 360.0] } else { [0.0, 0.0] });
    let tilt_r = rng2(p, "tilt", [0.0, 0.0]);
    let lerp = |r: [f32; 2], t: f32| r[0] + (r[1] - r[0]) * t;
    let mut out: Vec<Piece> = Vec::new();
    let mut rejected = 0u32;
    let base_n = read(|st| st.map.pieces.len());
    {
        let w = &world.resource::<crate::state::Vw>().0;
        if let Some(line) = p.get("line") {
            // a wall line: one seeded panel per panel_w along the polyline, standing on the lowest
            // ground under it; merlons glued on each panel's top
            let pts: Vec<Vec2> = line.as_array().ok_or("line must be [[x, z], ..]")?.iter().filter_map(|q| Some(Vec2::new(q.get(0)?.as_f64()? as f32, q.get(1)?.as_f64()? as f32))).collect();
            if pts.len() < 2 {
                return Err("line needs 2 or more [x, z] points".into());
            }
            let pw = f(p, "panel_w").unwrap_or(2.4).clamp(0.3, 12.0);
            let ov = f(p, "overlap").unwrap_or(0.08).clamp(0.0, 1.0);
            let hr = rng2(p, "h", [2.0, 2.0]);
            let cren = p.get("crenels").and_then(|v| v.as_array()).filter(|a| a.len() == 3).map(|a| [0, 1, 2].map(|i| a[i].as_f64().unwrap_or(0.5) as f32));
            let mut i = 0u32;
            for seg in pts.windows(2) {
                let (a, b) = (seg[0], seg[1]);
                let len = (b - a).length();
                if len < 0.05 {
                    continue;
                }
                let dir = (b - a) / len;
                let side = Vec2::new(-dir.y, dir.x);
                let cnt = (len / pw).round().max(1.0) as u32;
                let wi = len / cnt as f32;
                let yaw0 = (-dir.y).atan2(dir.x).to_degrees();
                for j in 0..cnt {
                    let (pa, pb) = (a + dir * (wi * j as f32), a + dir * (wi * (j + 1) as f32));
                    let c = (pa + pb) * 0.5;
                    let ys: Vec<f32> = [pa, c, pb].iter().filter_map(|q| ground(w, q.x, q.y).map(|g| g.0)).collect();
                    if ys.len() < 3 {
                        rejected += 1;
                        i += 1;
                        continue;
                    }
                    let y = ys.iter().copied().fold(f32::MAX, f32::min) - sink;
                    let h = lerp(hr, hu(seed, 5 * i + 3));
                    let mut pr = params.clone();
                    pr["width"] = json!(wi + ov);
                    pr["height"] = json!(h + sink);
                    // alternate panels a little in and out so the overlaps never z-fight
                    let off = side * if i % 2 == 0 { 0.015 } else { -0.015 };
                    let yaw = yaw0 + lerp(yaw_r, hu(seed, 5 * i + 4));
                    let ps = seed.wrapping_add(i.wrapping_mul(7919));
                    let panel_ix = base_n + out.len();
                    out.push(Piece { kind: kind.clone(), pos: [c.x + off.x, y, c.y + off.y], nrm: [0.0, 1.0, 0.0], seed: ps, s: 1.0, params: pr, yaw, tilt: 0.0, decay });
                    if let Some([mw, mh, per]) = cren {
                        let m = ((wi / per.max(0.1)).floor() as u32).max(1);
                        for q in 0..m {
                            let t = (q as f32 + 0.5) / m as f32 - 0.5;
                            let mc = c + dir * (t * wi) + off * 2.0;
                            let mut mp = params.clone();
                            mp["width"] = json!(mw);
                            mp["height"] = json!(mh + 0.25);
                            mp["_on"] = json!(panel_ix);
                            mp["breaches"] = json!(0);
                            mp["tape"] = json!(false);
                            mp["tear"] = json!(0.12);
                            mp["bend"] = json!(0.0);
                            out.push(Piece { kind: kind.clone(), pos: [mc.x, y + h + sink - 0.25, mc.y], nrm: [0.0, 1.0, 0.0], seed: ps ^ (q + 1).wrapping_mul(0x9e37), s: 1.0, params: mp, yaw, tilt: 0.0, decay });
                        }
                    }
                    i += 1;
                }
            }
        } else if scatter {
            let n = p.get("n").and_then(|v| v.as_u64()).unwrap_or(20).min(2000) as usize;
            let a = rect_of(p.get("area")).ok_or("area must be [x0, z0, x1, z1]")?;
            let max_slope = f(p, "max_slope").unwrap_or(0.35);
            let (y0, y1) = (f(p, "min_y").unwrap_or(-1e9), f(p, "max_y").unwrap_or(1e9));
            let spacing = f(p, "spacing").unwrap_or(1.5);
            let (on, not_on) = (names(p, "on"), names(p, "not_on"));
            let skin = |x: f32, z: f32, top: u8| -> u8 {
                let c = ((x / VOXEL).floor() as i32, (z / VOXEL).floor() as i32);
                read(|st| st.paint.get(&c).copied()).unwrap_or_else(|| default_skin(top))
            };
            // a few seeds per call: identical builder inputs repeat (and share one bake)
            let variants = p.get("variants").and_then(|v| v.as_u64()).unwrap_or(6).clamp(1, 1 << 20) as u32;
            for i in 0..(n as u32) * 40 {
                if out.len() >= n {
                    break;
                }
                let x = a[0] + (a[2] - a[0]) * hu(seed, 2 * i);
                let z = a[1] + (a[3] - a[1]) * hu(seed, 2 * i + 1);
                let Some((y, nrm)) = ground(w, x, z) else {
                    rejected += 1;
                    continue;
                };
                let slope = (1.0 - nrm[1] * nrm[1]).max(0.0).sqrt() / nrm[1].max(1e-3);
                let top = column(w, (x / VOXEL).floor() as i32, (z / VOXEL).floor() as i32).map(|c| c.1).unwrap_or(1);
                let sk = skin(x, z, top);
                if slope > max_slope || y < y0 || y > y1 || (!on.is_empty() && !on.contains(&sk)) || not_on.contains(&sk) || out.iter().any(|q| (q.pos[0] - x).powi(2) + (q.pos[2] - z).powi(2) < spacing * spacing) {
                    rejected += 1;
                    continue;
                }
                out.push(Piece {
                    kind: kind.clone(),
                    pos: [x, y + lift - sink, z],
                    nrm,
                    seed: seed ^ (out.len() as u32 % variants + 1).wrapping_mul(0x2545_f491),
                    s: s * (0.8 + 0.4 * hu(seed, 3 * i + 7)),
                    params: params.clone(),
                    yaw: lerp(yaw_r, hu(seed, 3 * i + 11)),
                    tilt: lerp(tilt_r, hu(seed, 3 * i + 13)),
                    decay,
                });
            }
        } else {
            let (x, z) = (need(p, "x")?, need(p, "z")?);
            let (y, nrm) = ground(w, x, z).ok_or("no ground under x, z (is the chunk loaded?)")?;
            out.push(Piece { kind: kind.clone(), pos: [x, y + lift - sink, z], nrm, seed, s, params: params.clone(), yaw: yaw_r[0], tilt: tilt_r[0], decay });
        }
    }
    let n = out.len();
    let mut d = Diff::default();
    write(|st| {
        let old = st.map.pieces.clone();
        st.map.pieces.extend(out.iter().cloned());
        d.pieces = Some((old, st.map.pieces.clone()));
        save(st)?;
        write_kit(st)
    })?;
    commit(world, d, format!("craft place {kind} x{n}"));
    let spawned = sync_pieces(world)?;
    Ok(json!({"placed": n, "rejected": rejected, "first": out.iter().take(6).map(|q| json!({"pos": q.pos, "yaw": q.yaw})).collect::<Vec<_>>(), "spawned": spawned,
        "note": "builder kinds spawn through C1's dispatcher with the decay field as their decay (again on every craft load); pom-pom trees and clouds come from <map>/craft_kit.json"}))
}

/// Builder kinds of C1's dispatcher (craft.kinds: C1 fabric, C2 rigid).
fn is_builder(kind: &str) -> bool {
    crate::arch::craft::kinds().iter().any(|k| k.name == kind)
}

/// A `[lo, hi]` param (a single number is both ends).
fn rng2(p: &Value, k: &str, d: [f32; 2]) -> [f32; 2] {
    match p.get(k) {
        Some(Value::Array(a)) if a.len() == 2 => [a[0].as_f64().map_or(d[0], |v| v as f32), a[1].as_f64().map_or(d[1], |v| v as f32)],
        Some(v) => v.as_f64().map_or(d, |x| [x as f32; 2]),
        None => d,
    }
}

fn clear(world: &mut bevy::prelude::World, p: &Value) -> Result<Value, String> {
    let what = p.get("what").and_then(|v| v.as_str()).ok_or("what must be paint, decay, pieces or regions")?.to_string();
    let mut d = Diff::default();
    write(|st| {
        match what.as_str() {
            "paint" => d.paint = st.paint.drain().map(|(c, v)| (c, v, 0)).collect(),
            "decay" => d.decay = st.decay.drain().map(|(c, v)| (c, v, 0)).collect(),
            "pieces" => {
                d.pieces = Some((std::mem::take(&mut st.map.pieces), Vec::new()));
                write_kit(st)?;
                PIECES_RESET.store(true, std::sync::atomic::Ordering::Relaxed);
            }
            "regions" => {
                let old = st.map.clone();
                st.map.regions.clear();
                d.map = Some((old, st.map.clone()));
            }
            _ => return Err(format!("cannot clear {what}")),
        }
        save(st).map(|_| ())
    })?;
    commit(world, d, format!("craft clear {what}"));
    Ok(json!({"cleared": what}))
}

/// `<map>/craft_kit.json` items from the placed pieces the craft kit spawns (pom-pom trees,
/// cotton clouds); other items and the kit's scatter rules are kept.
pub fn write_kit(st: &State) -> Result<(), String> {
    let path = format!("{}/craft_kit.json", crate::level_dir());
    let mut kit: Value = std::fs::read_to_string(&path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_else(|| json!({"about": "craft kit; items tagged by craft3 come from craft.place / craft.scatter (src/mesher/craft/api.rs)"}));
    let mut items: Vec<Value> = kit.get("items").and_then(|v| v.as_array()).map(|a| a.iter().filter(|i| i.get("by").and_then(|b| b.as_str()) != Some("craft3")).cloned().collect()).unwrap_or_default();
    for pc in &st.map.pieces {
        if pc.kind == "pompom_tree" || pc.kind == "cloud" {
            items.push(json!({"kind": pc.kind, "x": pc.pos[0], "y": pc.pos[1], "z": pc.pos[2], "s": pc.s, "by": "craft3"}));
        }
    }
    kit["items"] = Value::Array(items);
    std::fs::write(&path, serde_json::to_string_pretty(&kit).unwrap_or_default()).map_err(|e| format!("{path}: {e}"))
}

/// AN1's mannequin height (m): the doll knight stand-in is scaled to `params.h` (0.9 m).
const MANNEQUIN_H: f32 = 1.8;

/// Spawns the placed pieces not up yet (all of them after an undo, redo or clear, or a map load):
/// builder kinds through C1's dispatcher (`crate::arch::craft::api::spawn`) with the decay field
/// under them as their decay, the doll knight as the AN1 mannequin scaled to its height. Runs the
/// water fills once per boot (again each frame until their chunks are loaded).
pub fn sync_pieces(world: &mut bevy::prelude::World) -> Result<Value, String> {
    use std::sync::atomic::Ordering::Relaxed;
    if PIECES_RESET.swap(false, Relaxed) {
        let mut q = world.query_filtered::<Entity, With<TerrainPiece>>();
        let es: Vec<Entity> = q.iter(world).collect();
        for e in es {
            let _ = world.despawn(e);
        }
        *PIECES_UP.lock().unwrap() = 0;
    }
    if !WATER_DONE.load(Relaxed) {
        let recs = read(|st| st.map.water.clone());
        let ok = recs.iter().all(|r| water_fill(world, r).is_ok());
        if ok || WATER_TRIES.fetch_add(1, Relaxed) > 900 {
            WATER_DONE.store(true, Relaxed);
        }
    }
    let pieces = read(|st| st.map.pieces.clone());
    let from = std::mem::replace(&mut *PIECES_UP.lock().unwrap(), pieces.len()).min(pieces.len());
    let t0 = std::time::Instant::now();
    let (mut n, mut tris, mut errs) = (0u32, 0u64, Vec::<String>::new());
    // merlons (`_on`: their panel's index) sit on the panel's real top (its built bounds), 25 cm overlap
    let mut tops: HashMap<usize, f32> = HashMap::new();
    for (i, pc) in pieces.iter().enumerate().skip(from) {
        let mut pc = pc.clone();
        if let Some(t) = pc.params.get("_on").and_then(|v| v.as_u64()) {
            if let Some(&y) = tops.get(&(t as usize)) {
                pc.pos[1] = y - 0.25;
            }
            if let Some(o) = pc.params.as_object_mut() {
                o.remove("_on");
            }
        }
        match spawn_piece(world, &pc) {
            Ok((t, top)) => {
                n += 1;
                tris += t;
                if let Some(y) = top {
                    tops.insert(i, y);
                }
            }
            Err(e) => errs.push(format!("{} #{i}: {e}", pc.kind)),
        }
    }
    Ok(json!({"spawned": n, "tris_lod0": tris, "ms": t0.elapsed().as_millis() as u64, "errors": errs.into_iter().take(6).collect::<Vec<_>>()}))
}

/// A piece's transform: yaw about +Y, then tilt about its own X (90 lays a board flat); `align`
/// stands it on the ground normal.
fn piece_tf(pc: &Piece) -> Transform {
    let up = Vec3::from(pc.nrm);
    let align = pc.params.get("align").and_then(|v| v.as_bool()).unwrap_or(false);
    let base = if align && up.y > 0.2 { Quat::from_rotation_arc(Vec3::Y, up.normalize()) } else { Quat::IDENTITY };
    let rot = base * Quat::from_rotation_y(pc.yaw.to_radians()) * Quat::from_rotation_x(-pc.tilt.to_radians());
    Transform::from_translation(Vec3::from(pc.pos)).with_rotation(rot).with_scale(Vec3::splat(pc.s))
}

/// One piece up; returns its LOD0 tris (0 for the knight and the kit kinds) and its top (world y).
/// The first spawned piece of each builder input (kind, params, seed, 1/8 decay): later pieces with
/// the same inputs clone its entity tree. Entries whose entity is gone (clear, undo, respawn) are
/// replaced on the next spawn.
type Shared = std::collections::HashMap<String, (Entity, u64, Option<f32>)>;
static SHARE: std::sync::Mutex<Option<Shared>> = std::sync::Mutex::new(None);

fn spawn_piece(world: &mut bevy::prelude::World, pc: &Piece) -> Result<(u64, Option<f32>), String> {
    let tf = piece_tf(pc);
    match pc.kind.as_str() {
        // the craft kit spawns these from craft_kit.json
        "pompom_tree" | "cloud" => Ok((0, None)),
        "knight" => {
            let h = pc.params.get("h").and_then(|v| v.as_f64()).unwrap_or(0.9) as f32;
            let k = h / pc.params.get("rig_h").and_then(|v| v.as_f64()).map_or(MANNEQUIN_H, |v| v as f32).max(0.1);
            let name = format!("craft knight {}", pc.seed);
            let rig = pc.params.get("rig").and_then(|v| v.as_str()).unwrap_or("mannequin").to_string();
            let clip = pc.params.get("clip").and_then(|v| v.as_str()).unwrap_or("idle").to_string();
            crate::anim::play::start(world, &json!({"rig": rig, "clip": clip, "pos": [0.0, 0.0, 0.0], "name": name}))?;
            let mut q = world.query::<(Entity, &Name)>();
            let e = q.iter(world).find(|(_, n)| n.as_str() == name).map(|(e, _)| e).ok_or("the knight did not spawn")?;
            // the rig plays at its own origin; a scaled parent puts it on the ground at the cue height
            let parent = world.spawn((Transform { scale: Vec3::splat(k), ..tf }, Visibility::default(), TerrainPiece, Name::new(format!("{name} (x{k:.2})")))).id();
            world.entity_mut(e).insert(ChildOf(parent));
            Ok((0, None))
        }
        _ => {
            // decay in 1/8 steps: identical builder inputs repeat, and repeats share one bake
            let decay = (pc.decay.unwrap_or_else(|| decay_at(pc.pos[0], pc.pos[2])).clamp(0.0, 1.0) * 8.0).round() / 8.0;
            let spec = crate::arch::craft::Spec { kind: pc.kind.clone(), params: pc.params.clone(), seed: pc.seed, decay };
            let key = format!("{}|{}|{}|{}", spec.kind, spec.params, spec.seed, decay);
            let hit = SHARE.lock().unwrap().as_ref().and_then(|m| m.get(&key).copied());
            if let Some((src, tris, top)) = hit {
                if world.get_entity(src).is_ok() {
                    // the first piece's entity tree again: its mesh and material handles (GPU
                    // buffers and baked maps) are shared, only the transform is new
                    let e = world.entity_mut(src).clone_and_spawn_with_opt_out(|b| {
                        b.linked_cloning(true);
                    });
                    world.entity_mut(e).insert((tf, TerrainPiece));
                    return Ok((tris, top.map(|t| pc.pos[1] + t)));
                }
            }
            let info = crate::arch::craft::api::spawn(world, &spec, tf, false)?;
            let id = info["id"].as_u64().unwrap_or(0) as u32;
            let mut q = world.query::<(Entity, &crate::arch::craft::api::CraftPiece)>();
            let root = q.iter(world).find(|(_, c)| c.id == id).map(|(e, _)| e);
            let tris = info["tris"].get(0).and_then(|v| v.as_u64()).unwrap_or(0);
            let top = info["bounds"][1][1].as_f64().map(|t| t as f32);
            if let Some(e) = root {
                world.entity_mut(e).insert(TerrainPiece);
                if info["chains"].as_u64().unwrap_or(0) == 0 {
                    SHARE.lock().unwrap().get_or_insert_with(std::collections::HashMap::new).insert(key, (e, tris, top));
                }
            }
            Ok((tris, top.map(|t| pc.pos[1] + t)))
        }
    }
}

/// craft.water {level, shape}: engine water (the craft medium shades it as resin) filling the
/// terrain up to `level` (m) inside the shape; kept in craft.json and filled again on load.
fn water(world: &mut bevy::prelude::World, p: &Value) -> Result<Value, String> {
    let n = water_fill(world, p)?;
    write(|st| {
        st.map.water.push(p.clone());
        save(st).map(|_| ())
    })?;
    Ok(json!({"cells": n, "note": "engine water cells (resin in the craft medium), filled again from craft.json on load"}))
}

/// One craft.water record into the water simulation; an error while its columns are not loaded.
fn water_fill(world: &mut bevy::prelude::World, p: &Value) -> Result<usize, String> {
    let level = need(p, "level")?;
    let cs = cells(&shape(p)?, 0.0);
    if !world.contains_resource::<crate::state::Wtr>() {
        return Err("no water simulation in this boot".into());
    }
    world.resource_scope(|world, mut wtr: bevy::prelude::Mut<crate::state::Wtr>| -> Result<usize, String> {
        let w = &world.resource::<crate::state::Vw>().0;
        let mut n = 0usize;
        for &((i, k), a) in &cs {
            if a < 0.5 {
                continue;
            }
            let (top, _) = column(w, i, k).ok_or("water: a column is not loaded yet")?;
            if top >= level {
                continue;
            }
            for j in (top / VOXEL).floor() as i32..(level / VOXEL).ceil() as i32 {
                let q = IVec3::new(i, j, k);
                if wtr.0.blocked(w, q) {
                    continue;
                }
                let v = (((level - j as f32 * VOXEL) / VOXEL).clamp(0.0, 1.0) * crate::water::FULL as f32).round() as u8;
                if v > wtr.0.get(q) {
                    wtr.0.set(q, v);
                    wtr.0.activate(q);
                    n += 1;
                }
            }
        }
        Ok(n)
    })
}
