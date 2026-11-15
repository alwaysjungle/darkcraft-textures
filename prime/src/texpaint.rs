//! Texture paint mode (P without the hand): the palette's pick (`Tool::tex`, a layer of the
//! texture library in textures.rs) repaints blocks and architecture pieces, each action one
//! undo step.
//! - LMB / a box drag on blocks: the stamp's paint drag (`stamp::Op::Tex`, main.rs)
//! - Shift+LMB on a block: its connected same-material region (at most `FLOOD_CAP` voxels)
//! - LMB on a piece: that piece (`Piece::paint`, saved with the level); Shift+LMB: every
//!   selected piece, or with none selected every piece of its type on the building under it
//! - Alt+LMB: the eyedropper (the texture under the cursor becomes the pick)
//! Blocks keep their family: building blocks take every texture (textures::mat_for), the
//! ground only the eight ground textures.

use crate::arch::{self, ArchCtx, Piece};
use crate::state::{History, Step, Tool};
use crate::textures;
use crate::voxel::{family, Family, Vox, World, VOXEL};
use bevy::prelude::*;
use std::collections::{HashSet, VecDeque};

/// Shift+click fills at most this many voxels (the message says when it stopped there).
pub const FLOOD_CAP: usize = 200_000;
/// With no building under a piece, Shift+click takes the pieces of its type this close (m).
const NEAR_M: f32 = 12.0;
const DIRS: [IVec3; 6] = [IVec3::X, IVec3::NEG_X, IVec3::Y, IVec3::NEG_Y, IVec3::Z, IVec3::NEG_Z];

/// The status line for a new pick.
pub fn pick_msg(l: u8) -> String {
    format!("Paint texture {} ({}/{}) | wheel or [ ] for the next, Alt+LMB picks one off a block or piece", textures::name(l), l as usize + 1, textures::LAYERS)
}

/// Solid voxels of `start`'s material connected to it through faces, at most `cap` of them;
/// true when the region goes on past the cap.
pub fn flood(w: &World, start: IVec3, cap: usize) -> (Vec<IVec3>, bool) {
    let v0 = w.get(start);
    if !v0.solid() || cap == 0 {
        return (Vec::new(), false);
    }
    let mut seen: HashSet<IVec3> = HashSet::new();
    let mut order = vec![start];
    let mut q = VecDeque::from([start]);
    seen.insert(start);
    while let Some(p) = q.pop_front() {
        for d in DIRS {
            let n = p + d;
            if seen.contains(&n) {
                continue;
            }
            let v = w.get(n);
            if v.solid() && v.mat == v0.mat {
                if order.len() >= cap {
                    return (order, true);
                }
                seen.insert(n);
                order.push(n);
                q.push_back(n);
            }
        }
    }
    (order, false)
}

/// Repaints `cells` with texture `layer` (a voxel keeps its family and density). The undo record.
pub fn paint_cells(w: &mut World, cells: &[IVec3], layer: u8) -> crate::stamp::Edit {
    let mut ed = Vec::new();
    for &p in cells {
        let old = w.get(p);
        if !old.solid() {
            continue;
        }
        if let Some(m) = textures::mat_for(layer, family(old.mat)).filter(|m| *m != old.mat) {
            ed.push((p, w.set(p, Vox { mat: m, den: old.den })));
        }
    }
    ed
}

/// Why a paint changed nothing on blocks of `mat`.
pub fn nothing_msg(layer: u8, mat: Option<u8>) -> String {
    let tn = textures::name(layer);
    match mat.map(family) {
        Some(Family::Terrain) if textures::mat_for(layer, Family::Terrain).is_none() => {
            format!("nothing painted: {tn} is a building texture - the ground takes the 8 ground textures ({} .. {})", textures::name(0), textures::name(7))
        }
        _ => format!("nothing painted: those blocks already show {tn}"),
    }
}

/// Distance along the ray (from `o` along `d`) to where it enters voxel `v`.
fn enter_t(o: Vec3, d: Vec3, v: IVec3) -> f32 {
    let (lo, hi) = (v.as_vec3() * VOXEL, (v + IVec3::ONE).as_vec3() * VOXEL);
    let inv = Vec3::ONE / d;
    let (t1, t2) = ((lo - o) * inv, (hi - o) * inv);
    t1.min(t2).max_element().max(0.0)
}

fn building(w: &World, p: IVec3) -> bool {
    let v = w.get(p);
    v.solid() && family(v.mat) == Family::Building
}

/// A building voxel the piece stands on or against: the block behind it on the ray, else the
/// lowest one in its box (one voxel round it, sampled when the box is big).
fn building_under(w: &World, lo: Vec3, hi: Vec3, behind: Option<IVec3>) -> Option<IVec3> {
    let (a, b) = (((lo / VOXEL).floor().as_ivec3()) - IVec3::ONE, (hi / VOXEL).floor().as_ivec3() + IVec3::ONE);
    if let Some(h) = behind.filter(|h| building(w, *h) && h.cmpge(a - IVec3::splat(2)).all() && h.cmple(b + IVec3::splat(2)).all()) {
        return Some(h);
    }
    let n = (b - a + IVec3::ONE).as_vec3();
    let step = ((n.x * n.y * n.z / 60_000.0).cbrt().ceil() as i32).max(1);
    for y in (a.y..=b.y).step_by(step as usize) {
        for z in (a.z..=b.z).step_by(step as usize) {
            for x in (a.x..=b.x).step_by(step as usize) {
                let p = IVec3::new(x, y, z);
                if building(w, p) {
                    return Some(p);
                }
            }
        }
    }
    None
}

/// Shift+click on a piece: the selection (and the piece), or every piece of its type on the
/// building under it (within `NEAR_M` with no building). The pieces and how they were found.
fn group(ctx: &ArchCtx, w: &World, pc: &Piece, lo: Vec3, hi: Vec3, behind: Option<IVec3>) -> (Vec<(Piece, Vec3, Vec3)>, String) {
    let t = &ctx.tool;
    if let Some(s) = &t.selected {
        let mut v = vec![s.clone()];
        v.extend(t.multi.iter().cloned());
        if !v.iter().any(|x| x.0.id == pc.id) {
            v.push((pc.clone(), lo, hi));
        }
        return (v, " (the selection)".into());
    }
    let same = |p: &Piece| p.def == pc.def;
    if let Some((slo, shi, _)) = building_under(w, lo, hi, behind).and_then(|s| arch::dress::structure(w, s, 1_500_000)) {
        let (blo, bhi) = (slo.as_vec3() * VOXEL - Vec3::splat(1.0), (shi + IVec3::ONE).as_vec3() * VOXEL + Vec3::splat(1.0));
        let mut v: Vec<(Piece, Vec3, Vec3)> = ctx.pieces.iter().filter(|(p, b)| same(p) && b.0.cmple(bhi).all() && b.1.cmpge(blo).all()).map(|(p, b)| (p.clone(), b.0, b.1)).collect();
        if !v.iter().any(|x| x.0.id == pc.id) {
            v.push((pc.clone(), lo, hi));
        }
        return (v, format!(" (every {} on the building)", pc.def));
    }
    let c = (lo + hi) * 0.5;
    let v = ctx.pieces.iter().filter(|(p, b)| same(p) && ((b.0 + b.1) * 0.5).distance(c) <= NEAR_M).map(|(p, b)| (p.clone(), b.0, b.1)).collect();
    (v, format!(" (no building under it: every {} within {NEAR_M:.0} m)", pc.def))
}

/// Paint mode's own clicks; the frame is theirs when this hands back a message. A piece under
/// the cursor (outlined: LMB paints it, Shift+LMB its group, Alt+LMB picks its texture),
/// Alt+LMB on a block (the eyedropper) and Shift+LMB on a block (the fill). A plain click or
/// drag on blocks is left to the stamp code, which paints with `Op::Tex`.
#[allow(clippy::too_many_arguments)]
pub fn clicks(
    tool: &mut Tool,
    ctx: &mut ArchCtx,
    w: &mut World,
    hist: &mut History,
    commands: &mut Commands,
    gizmos: &mut Gizmos,
    keys: &ButtonInput<KeyCode>,
    mouse: &ButtonInput<MouseButton>,
    cam: Vec3,
    fwd: Vec3,
    reach: f32,
    vhit: Option<(IVec3, IVec3)>,
) -> Option<String> {
    let tex = tool.tex;
    let tn = textures::name(tex);
    let alt = keys.pressed(KeyCode::AltLeft) || keys.pressed(KeyCode::AltRight);
    let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    let lmb = mouse.just_pressed(MouseButton::Left);
    // the selection Shift+LMB on a piece paints (yellow, as the hand shows it)
    for (_, lo, hi) in ctx.tool.selected.iter().chain(ctx.tool.multi.iter()) {
        gizmos.cube(Transform::from_translation((*lo + *hi) * 0.5).with_scale(*hi - *lo + Vec3::splat(0.1)), Color::srgb(1.0, 0.9, 0.2));
    }
    // the piece the ray meets before the block it hits (a piece flush on the face counts)
    let max_t = vhit.map_or(reach, |(h, _)| enter_t(cam, fwd, h) + 0.02);
    let behind = vhit.map(|(h, _)| h);
    if let Some((pc, lo, hi)) = arch::piece_at(ctx, cam, fwd, max_t) {
        gizmos.cube(Transform::from_translation((lo + hi) * 0.5).with_scale(hi - lo + Vec3::splat(0.06)), Color::srgb(1.0, 0.55, 0.15));
        let def = pc.def;
        let now = textures::name(pc.layer().min(textures::LAYERS as u32 - 1) as u8);
        if !lmb {
            return Some(crate::ui::live(format!("PAINT {tn}: LMB paints this {def} ({now} now) | Shift+LMB the selected pieces or every {def} on the building | Alt+LMB picks {now}")));
        }
        if alt {
            tool.tex = pc.layer().min(textures::LAYERS as u32 - 1) as u8;
            return Some(format!("picked {now} off the {def} | {}", pick_msg(tool.tex)));
        }
        let (targets, how) = if shift { group(ctx, w, &pc, lo, hi, behind) } else { (vec![(pc.clone(), lo, hi)], String::new()) };
        let n = arch::repaint(&mut ctx.tool, hist, commands, targets, Some(tex), format!("Paint {tn}"));
        return Some(if n == 0 { format!("nothing painted: already {tn}{how}") } else { format!("painted {n} piece{} {tn}{how} - Y undoes it", if n == 1 { "" } else { "s" }) });
    }
    let (hit, _) = vhit?;
    if !lmb || !(alt || shift) {
        return None;
    }
    let v = w.get(hit);
    if !v.solid() {
        return None;
    }
    if alt {
        tool.tex = textures::layer_of(v.mat).min(textures::LAYERS as u32 - 1) as u8;
        return Some(format!("picked {} off a block | {}", textures::name(tool.tex), pick_msg(tool.tex)));
    }
    if textures::mat_for(tex, family(v.mat)).is_none() {
        return Some(nothing_msg(tex, Some(v.mat)));
    }
    let (cells, capped) = flood(w, hit, FLOOD_CAP);
    let ed = paint_cells(w, &cells, tex);
    if ed.is_empty() {
        return Some(nothing_msg(tex, Some(v.mat)));
    }
    let n = ed.len();
    hist.undo.push(Step::labeled(ed, format!("Fill {tn}")));
    hist.redo.clear();
    let cap = if capped { format!(" - capped at {FLOOD_CAP} voxels (the region goes on: Shift+click again further on)") } else { String::new() };
    Some(format!("filled {n} voxels {tn}{cap} - Y undoes it"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voxel::AIR;

    #[test]
    fn every_texture_paints_blocks_and_the_ground_keeps_its_family() {
        for l in 0..textures::LAYERS as u8 {
            let m = textures::mat_for(l, Family::Building).expect("building blocks take every texture");
            assert_eq!((textures::layer_of(m), family(m)), (l as u32, Family::Building), "layer {l}");
            match textures::mat_for(l, Family::Terrain) {
                Some(t) => assert_eq!((l < 8, textures::layer_of(t), family(t)), (true, l as u32, Family::Terrain)),
                None => assert!(l >= 8),
            }
        }
        // the stamps' own materials map back to themselves
        for &(id, _) in crate::voxel::MATS {
            if family(id) != Family::Air {
                assert_eq!(textures::mat_for(textures::layer_of(id) as u8, family(id)), Some(id));
            }
        }
        assert_eq!(textures::NAMES.len(), textures::LAYERS);
    }

    #[test]
    fn fill_takes_the_connected_same_material_region_and_stops_at_the_cap() {
        let mut w = World::default();
        for x in 0..10 {
            for z in 0..10 {
                w.set(IVec3::new(x, 0, z), Vox { mat: 11, den: 255 });
            }
        }
        // another material inside is left out (the fill goes round it); a cut splits the slab
        w.set(IVec3::new(2, 0, 2), Vox { mat: 15, den: 255 });
        for z in 0..10 {
            w.set(IVec3::new(7, 0, z), AIR);
        }
        let (cells, capped) = flood(&w, IVec3::ZERO, FLOOD_CAP);
        assert_eq!((cells.len(), capped), (7 * 10 - 1, false));
        let (cells, capped) = flood(&w, IVec3::ZERO, 20);
        assert_eq!((cells.len(), capped), (20, true));
        let ed = paint_cells(&mut w, &cells, 18);
        assert_eq!(ed.len(), 20);
        assert!(cells.iter().all(|c| textures::layer_of(w.get(*c).mat) == 18 && family(w.get(*c).mat) == Family::Building));
        assert_eq!(w.get(IVec3::new(2, 0, 2)).mat, 15);
        // the ground keeps its family: a building texture leaves it, a ground one paints it
        w.set(IVec3::new(0, 5, 0), Vox { mat: 2, den: 200 });
        assert!(paint_cells(&mut w, &[IVec3::new(0, 5, 0)], 18).is_empty());
        assert_eq!(paint_cells(&mut w, &[IVec3::new(0, 5, 0)], 6).len(), 1);
        assert_eq!(w.get(IVec3::new(0, 5, 0)), Vox { mat: 7, den: 200 });
    }
}
