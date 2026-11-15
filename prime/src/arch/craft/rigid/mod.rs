//! Rigid family (craft C2: cardboard, paper, clay, wood, tin, wax) on C1's dispatcher (craft/mod.rs `build`).
//! The builders are deterministic pure functions returning `crate::mesher::MeshData` (cardboard.rs: material id
//! per vertex in uv1.x, sheet metres in uv0), converted here to the dispatcher's `CMesh` with C1's shading classes:
//! liners CARDBOARD (outer kraft, inner grey), the fluted medium FLUTE, gummed tape PAPER, torn fibres CARDBOARD
//! (paler). `--craft-rigid-proof <dir>` (proof.rs) exports glb + CPU studio shots without a craft boot.
pub mod cardboard;
pub mod proof;

use super::{class, Brush, Built, CMesh, KindInfo, Spec};
use crate::mesher::MeshData;
use bevy::math::{Vec2, Vec3};

pub const KINDS: &[KindInfo] = &[
    KindInfo {
        name: "cardboard_slab",
        family: "rigid",
        about: "single-wall C-flute board stack as real plies (two liners + sinusoid medium per board, flute tunnels at every edge); tears follow the flutes (straight splits along them, per-flute steps and a comb of medium across them); torn or crenellated top, a factory-cut stretch under peeling kraft tape; decay: breaches through every ply with a hanging flap, ragged tears, liner peel zones with remnant crest strips and a drooping liner flap, blisters, crush with creases, warp, sag, tide lines",
        params: "width 2.4, height 2.0, bend 0.22 (1/m), thickness 0.04 (one board), boards 1, flutes \"v\"|\"h\", pitch 0.075, tear 0.16, tape true, tape_u 0.7, breaches 3, crenels 0 (merlons across the top), breach_mask [[u, v, r], ...] (explicit breaches, board m), path [[x, z], ...] (a footprint polyline folded at its corners; replaces width and bend) (game m; 1 real mm = 1 game cm)",
    },
    KindInfo { name: "cardboard_cliff", family: "rigid", about: "hero torn cardboard cliff (A01, B13): a tall bent board and a low terrace board in front, both cardboard_slab masses", params: "(seed and decay only)" },
    KindInfo { name: "cardboard_wall", family: "rigid", about: "hero siege wall (B13): a designed hollow mass (two cross-laminated boards in front folded round a corner, crenellated with staggered board edges, internal ribs, a back skin and a wall-walk cap) carved by decay: breaches through every ply (one right through, a board flap hanging), ragged tears, liner peel zones baring the horizontal flutes, a drooping liner flap, broken merlons, blisters, a crushed base", params: "(seed and decay only; a 4.2 m path, 3 m tall)" },
    KindInfo { name: "cardboard_tower", family: "rigid", about: "hero crenellated tower (B13): two laminated boards folded round four corners and closed by a glued tab, a merlon on every corner and mid side, an internal floor; decay carves breaches, flaps, tears, peel zones, crush and broken merlons", params: "(seed and decay only; 1.6 m square, 3.6 m tall)" },
    KindInfo { name: "cardboard_shard", family: "rigid", about: "scatter debris: a torn piece of board lying on the ground (snapped straight on one side, flutes at every edge, bent); decay warps it and opens a tear", params: "size 0.35 (its longest side, m)" },
];

/// The rigid kinds as `MeshData` (the proof and C3 call this directly).
pub fn mesh(s: &Spec, detail: f32) -> Option<MeshData> {
    match s.kind.as_str() {
        "cardboard_slab" => {
            let d = cardboard::Slab::default();
            let width = s.f("width", d.width).clamp(0.1, 20.0);
            let nums = |k: &str, n: usize| -> Vec<Vec<f32>> {
                s.params.get(k).and_then(|a| a.as_array()).map(|a| a.iter().filter_map(|p| p.as_array().map(|q| q.iter().filter_map(|x| x.as_f64()).map(|x| x as f32).collect::<Vec<f32>>())).filter(|q| q.len() >= n).take(64).collect()).unwrap_or_default()
            };
            let slab = cardboard::Slab {
                width,
                height: s.f("height", d.height).clamp(0.05, 10.0),
                bend: s.f("bend", d.bend).clamp(-2.0, 2.0),
                pitch: s.f("pitch", d.pitch).clamp(0.02, 0.3),
                board: s.f("thickness", s.f("board", d.board)).clamp(0.01, 0.2),
                boards: s.u("boards", 1).clamp(1, 4),
                flutes_v: s.params.get("flutes").and_then(|v| v.as_str()) != Some("h"),
                tear: s.f("tear", d.tear).clamp(0.0, 1.0),
                tape: s.b("tape", true).then(|| s.f("tape_u", 0.7).clamp(0.12, (width - 0.12).max(0.12))),
                breaches: s.u("breaches", d.breaches).min(12),
                crenels: s.u("crenels", 0).min(64),
                mask: nums("breach_mask", 3).iter().take(16).map(|q| [q[0], q[1], q[2].clamp(0.02, 2.0)]).collect(),
                path: nums("path", 2).iter().map(|q| Vec2::new(q[0], q[1])).collect(),
                ..d
            };
            Some(cardboard::slab(&slab, s.seed, s.decay, detail))
        }
        "cardboard_cliff" => Some(cardboard::cliff(s.seed, s.decay, detail)),
        "cardboard_wall" => Some(cardboard::wall(s.seed, s.decay, detail)),
        "cardboard_tower" => Some(cardboard::tower(s.seed, s.decay, detail)),
        "cardboard_shard" => Some(cardboard::shard(s.seed, s.decay, detail, s.f("size", 0.35))),
        _ => None,
    }
}

pub fn build(s: &Spec, detail: f32) -> Option<Built> {
    let md = mesh(s, detail)?;
    let mut focus = Vec::new();
    // the torn top where the plies show (highest medium point in the left half), then the breaches / tape
    if let Some((i, _)) = md.uv1.iter().enumerate().filter(|(i, u)| u[0] == cardboard::M_MEDIUM && md.pos[*i][0] < 0.0).max_by(|a, b| md.pos[a.0][1].total_cmp(&md.pos[b.0][1])) {
        focus.push((Vec3::from(md.pos[i]), Vec3::new(0.25, 0.45, 0.85).normalize()));
    }
    if s.kind == "cardboard_cliff" {
        for (_, p) in cardboard::landmarks(s.seed, s.decay) {
            focus.push((p, Vec3::Z));
        }
    } else if s.kind == "cardboard_wall" || s.kind == "cardboard_tower" {
        // the wall faces +z; the tower's faces look out from its centre (0.8, -0.8)
        for (_, p) in cardboard::landmarks_of(&s.kind, s.seed, s.decay) {
            let d = if s.kind == "cardboard_wall" { Vec3::Z } else { Vec3::new(p.x - 0.8, 0.0, p.z + 0.8).normalize_or_zero() };
            focus.push((p, if d == Vec3::ZERO { Vec3::Z } else { d }));
        }
    }
    let note = format!("{} tris: two liners + fluted medium as real plies, decay {:.2} geometry (C2 rigid)", md.idx.len() / 3, s.decay);
    // each level states its own facet error (contour shrink + grid chord, flat flutes at the last): the dispatcher
    // switches on the larger of this and its baked measurement, so LOD1..3 spread out instead of all sharing the cap
    let err_m = (detail < 0.99).then(|| 0.0045 / detail);
    Some(Built { mesh: to_cmesh(&md), chains: Vec::new(), focus, note, err_m, ..Default::default() })
}

fn to_cmesh(md: &MeshData) -> CMesh {
    // the craft2 sets per material code (made once, not per vertex): liner kraft_liner, flute medium
    // corrugated_edge, grey inner board chipboard, paper tape and torn fibre kraft dyed darker / lighter
    let bs = [
        Brush::set(class::FLUTE, "corrugated_edge", None, 0.0),
        Brush::set(class::CARDBOARD, "chipboard", None, 0.0),
        Brush::set(class::PAPER, "kraft_liner", Some([0.50, 0.36, 0.22]), 0.0),
        Brush::set(class::CARDBOARD, "kraft_liner", Some([0.72, 0.58, 0.41]), 0.0),
        Brush::set(class::CARDBOARD, "kraft_liner", None, 0.0),
    ];
    let brush = |m: f32| -> Brush {
        if m == cardboard::M_MEDIUM {
            bs[0]
        } else if m == cardboard::M_INNER {
            bs[1]
        } else if m == cardboard::M_TAPE {
            bs[2]
        } else if m == cardboard::M_FIBRE {
            bs[3]
        } else {
            bs[4]
        }
    };
    CMesh {
        pos: md.pos.iter().map(|p| Vec3::from(*p)).collect(),
        nrm: md.nrm.iter().map(|n| Vec3::from(*n)).collect(),
        col: md.uv1.iter().zip(&md.col).map(|(u, c)| Brush { ao: c[0], ..brush(u[0]) }.col()).collect(),
        uv: md.uv0.iter().map(|u| Vec2::from(*u)).collect(),
        idx: md.idx.clone(),
    }
}
