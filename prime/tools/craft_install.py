#!/usr/bin/env python3
"""One-shot wiring of the craft kit skeleton (craft C1): the rigid stub, the studio map, the serve.rs
methods, the plugin, the arch module, the N-level LOD in lod.rs and the API doc. Idempotent: each
patch checks its marker first. Run from the repo root."""
import os, re, sys

def rd(p):
    with open(p, encoding="utf-8") as f:
        return f.read()

def wr(p, s):
    os.makedirs(os.path.dirname(p) or ".", exist_ok=True)
    with open(p, "w", encoding="utf-8", newline="\n") as f:
        f.write(s)

def patch(p, marker, old, new, count=1):
    s = rd(p)
    if marker in s:
        return
    if s.count(old) != count:
        sys.exit(f"PATCH FAIL {p}: {old[:60]!r} found {s.count(old)}x")
    wr(p, s.replace(old, new))

if not os.path.exists("src/arch/craft/rigid/mod.rs"):
    wr("src/arch/craft/rigid/mod.rs", '''//! Rigid family (craft C2: cardboard, paper, clay, wood, tin, wax). Owned by agent C2 on branch
//! craft2; this stub gives the dispatcher (craft/mod.rs `build`) its two entry points.
use super::{Built, KindInfo, Spec};

pub const KINDS: &[KindInfo] = &[];

pub fn build(_s: &Spec, _detail: f32) -> Option<Built> {
    None
}
''')
if not os.path.exists("maps/craft_studio/map.txt"):
    wr("maps/craft_studio/map.txt", "name Craft studio\nbiome platform\nseed 1\nsize 48\nheight 128\n")

patch("src/arch/craft/geo.rs", "#![allow(dead_code)]", "use super::{Brush, CMesh};", "// a shared toolkit: C2's rigid builders and later fabric kinds use what C1's first ones do not\n#![allow(dead_code)]\nuse super::{Brush, CMesh};")
patch("src/arch/craft/mod.rs", "#[allow(dead_code)]\npub mod class", "pub mod class {", "#[allow(dead_code)]\npub mod class {")
patch("src/arch/craft/api.rs", "let _ = world.despawn(e);", "        world.despawn(e);\n", "        let _ = world.despawn(e);\n", 2)

S = "src/serve.rs"
patch(S, "Kind::Craft {", "    Frames { prefix: String, step_s: f32 },\n}",
      "    Frames { prefix: String, step_s: f32 },\n    /// craft.sheet (arch/craft/api.rs): the cells composed with a target crop and an info cell\n    Craft { path: String, lines: Vec<String>, target: Option<(String, [u32; 4])> },\n}")
patch(S, "crate::arch::craft::api::compose", "        Kind::Frames { prefix, step_s } => {",
      """        Kind::Craft { path, lines, target } => {
            let files: Vec<String> = out.iter().map(|s| s["path"].as_str().unwrap_or("").to_string()).collect();
            let (w, h) = crate::arch::craft::api::compose(&files, path, lines, target.as_ref()).map_err(|e| fail(-32003, format!("craft sheet: {e}"), "the cell PNGs are in the _cells folder next to path"))?;
            Ok(json!({"path": path, "size": [w, h], "cells": files.len(), "info": lines}))
        }
        Kind::Frames { prefix, step_s } => {""")
patch(S, "crate::arch::craft::api::start", '        m if m.starts_with("audio.") =>',
      """        m if m.starts_with("craft.") => match crate::arch::craft::api::start(world, m, p) {
            Ok(crate::arch::craft::api::Reply::Done(v)) => Ok(Start::Done(v)),
            Ok(crate::arch::craft::api::Reply::Sheet(j)) => {
                let list = j.cells.into_iter().map(|c| Shot { name: c.name, path: c.path, cam: Some(Cam { eye: c.eye, target: c.target, fov: None }), time: None, subject: String::new(), now: false }).collect();
                Ok(Start::Job(Job::Shots { kind: Kind::Craft { path: j.path, lines: j.lines, target: j.target }, list, i: 0, stage: 0, waited: 0, size: size_of(p).or(Some(UVec2::new(j.size.0, j.size.1))), ui: false, out: Vec::new() }))
            }
            Err((c, msg, hint)) => Err(fail(c, msg, hint)),
        },
        m if m.starts_with("audio.") =>""")
patch("src/main.rs", "arch::craft::CraftPlugin", "        .add_plugins(medium::MediumPlugin)\n",
      "        .add_plugins(medium::MediumPlugin)\n        .add_plugins(arch::craft::CraftPlugin)\n")
patch("src/arch/mod.rs", "pub mod craft;", "pub mod lod;\n", "pub mod lod;\npub mod craft;\n")

L = "src/arch/lod.rs"
s = rd(L)
if "pub fn ranges_n" not in s:
    s += '''
// ---- N-level LOD (craft pieces, arch/craft; craft round C1). The two-level path above keeps the
// existing arch pieces exactly as they were (G4); craft pieces build 4 levels plus an impostor.

/// Pixels per radian of the reference view (1080 rows over a 60 degree vertical field of view).
pub const PX_PER_RAD: f32 = 935.3;
/// Largest on-screen facet error (px) a level may show where it draws.
pub const MAX_PX: f32 = 0.5;

/// Distance (m, camera to the bounds centre) from which a level with facet error `err_m` (m,
/// against LOD0) stays under `MAX_PX` on screen, plus the bounding radius (a surface point can be
/// that much nearer); stepped (Bevy keeps a GPU slot per distinct range).
pub fn switch_px(err_m: f32, radius: f32) -> f32 {
    let s = err_m.max(0.0) * PX_PER_RAD / MAX_PX + radius;
    let q = if s < 8.0 { 0.25 } else if s < 64.0 { 1.0 } else { 4.0 };
    (s / q).ceil() * q
}

/// Distance (m) at which something `size` m across spans `px` pixels.
pub fn size_px(size: f32, px: f32) -> f32 {
    size * PX_PER_RAD / px.max(0.1)
}

/// Crossfade (m) either side of a switch at `s` m.
pub fn fade_at(s: f32) -> f32 {
    (0.12 * s).clamp(0.05, FADE)
}

/// The visibility ranges of N levels: level k draws from `switch[k - 1]` (level 0 from 0) to
/// `switch[k]` (the last to `end`), crossfaded `fade_at` either side; the switches are pushed
/// apart so the fades never overlap.
pub fn ranges_n(switch: &[f32], end: f32) -> Vec<VisibilityRange> {
    let mut s: Vec<f32> = Vec::with_capacity(switch.len());
    let mut last = 0.0f32;
    for &x in switch {
        let v = x.max((last + 0.05) / 0.88);
        s.push(v);
        last = v + fade_at(v);
    }
    let fr = |x: f32| x - fade_at(x)..x + fade_at(x);
    (0..=s.len())
        .map(|k| {
            let start = if k == 0 { 0.0..0.0 } else { fr(s[k - 1]) };
            let end_m = if k < s.len() {
                fr(s[k])
            } else {
                let e = end.max(start.end + 1.0);
                e..e + 1.0
            };
            VisibilityRange { start_margin: start, end_margin: end_m, use_aabb: false }
        })
        .collect()
}

#[cfg(test)]
mod n_level_tests {
    use super::*;

    /// Consecutive levels meet in one crossfade, the fades never overlap, the switch follows
    /// the half-pixel facet rule.
    #[test]
    fn n_level_ranges_meet_and_increase() {
        let r = ranges_n(&[1.0, 1.0, 6.0], 500.0);
        assert_eq!(r.len(), 4);
        for k in 1..r.len() {
            assert_eq!(r[k].start_margin, r[k - 1].end_margin);
            assert!(r[k].start_margin.start >= r[k - 1].start_margin.end);
        }
        let s = switch_px(0.001, 0.0);
        assert!((1.8..=2.0).contains(&s), "{s}");
    }
}
'''
    wr(L, s)

D = "docs/AGENT_API.md"
patch(D, "## craft (", "\n## Gate", '''
## craft (craft C1; src/arch/craft/, plan row E7a)
Deterministic craft hero pieces: real geometry for every defining form, `decay` 0..1 as geometry
(holes onto the backing, fibres, broken threads, sag), 4 LODs plus an impostor with normal, AO and
height maps baked from LOD0, springs on hanging parts. Inert unless called.
- `craft.kinds {}` -> `{kinds: [{kind, family, about, params}], classes, lod: {details, max_px, px_per_rad}}`.
- `craft.piece {kind, params?, decay? 0, seed? 1, pos? [x,y,z], rot? yaw_deg | [pitch, yaw, roll]}` ->
  spawns it; `{id, kind, tris: [per LOD], lods: [{lod, tris, from_m, to_m, err_mm, bake}], bodies, chains,
  bounds, focus, note, build_ms, cached}`. The same kind + params + seed + decay is bit-exact; bakes cache in
  target/craft_bake (WP_CRAFT_CACHE). Switch distances keep the facet error under 0.5 px (1080 p, 60 deg).
- `craft.sheet {kind, params?, decay?, seed?, rot?, focus? 0, path?, target? png, crop? [x,y,w,h], w?, h?}` ->
  the close-up sheet: the piece in the studio (maps/craft_studio: neutral floor, soft 3-point light), shots at
  0.3, 1 and 5 m from its focus point and a 3/4 view, the target crop, an info cell (tris, switch distances,
  facet error and bake size per LOD) -> `{path, size, cells, info}`. It replaces the previous sheet piece.
  `tools/craft_sheet.py --out DIR --jobs felt,stitch [--vignette]` runs the set (decay 0 and 1 each).
- `craft.clear {studio? false}` -> removes the craft pieces (and the studio rig) -> `{removed, studio_removed}`.
- `craft.perf {start: true}` records frame times; `craft.perf {}` stops -> `{frames, fps, mean_ms, p50_ms, p99_ms, max_ms}`.

Kinds: fabric (C1) felt_sheet, seam_stitch; rigid (C2) in src/arch/craft/rigid/. Builder contract:
`build(spec, detail) -> Option<Built>`, `Built {mesh: CMesh, chains, focus, note}`; vertices by
`CMesh::v(pos, nrm, uv_m, &Brush::new(class::FELT, srgb))` (colour alpha = class + ao); detail 1 is the
hero LOD0 (up to ~250k tris), then 0.5, 0.25, 0.125, and the layout never depends on detail. Detail
texture sets: assets/media/craft_textures.json (C2 writes `sets` and `masks`, mat.rs loads them; until
then assets/textures/craft/C00-C09).

## Gate''')
print("INSTALL OK")
