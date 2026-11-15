//! Fabric family (craft C1): felt, stitches, quilt patches, yarn and knit, pom-poms, cotton,
//! stuffing, fibres and ribbon banners. Each takes `decay` 0..1 as real geometry. Stitches live
//! here: thread as twisted swept plies that come up out of the cloth, lie pressed into it (the
//! cloth builders pinch round the needle holes and under the thread) and dive back in; decay breaks
//! threads (the cut ends lift, curl and unply) or leaves them out (only the needle holes stay).
pub mod felt;
pub mod pieces;

use super::geo::{self, Rng};
use super::{Brush, Built, CMesh, KindInfo, Spec};
use bevy::prelude::*;

pub const KINDS: &[KindInfo] = &[
    KindInfo {
        name: "felt_sheet",
        family: "fabric",
        about: "matted felt draped over a backing: thickness +-20 %, lumpy surface, pills, a fuzz halo on every cut edge and fuzz tufts along a varying nap, hand-stitched seams and hem; decay: ragged moth and rot holes (peeled tongues, delaminated top layer, compressed rims, bridging and webbing fibres), torn flaps (one hangs, one curls), a torn bottom of hanging strips, glue loss so the felt slumps and bulges (settled cloth), broken threads",
        params: "w 2.4, h 3.2, t 0.04, edge_r 0.024, pillow 0.024, seam 1.2 (0 none), stitch whip|none, hem true (running stitch), thread_r 0.007, plies 2, fuzz 1, pills 1, color [0.45,0.43,0.4], thread_color [0.56,0.5,0.42], backed true (TEMP plain cardboard slab behind)",
    },
    KindInfo {
        name: "seam_stitch",
        family: "fabric",
        about: "a whip-stitched seam on its own: two felt strips butted, thread twisted plies through them",
        params: "len 0.6, w 0.36, t 0.04, thread_r 0.007, plies 2, stitch_pitch 0.075, color, thread_color",
    },
    KindInfo {
        name: "pompom_tree",
        family: "fabric",
        about: "yarn pom-pom tree (A01): 3-6 strand-shell balls (cut yarn strands rooted in a lumpy core, capped cut ends frayed into fibre tips) on a twig wound tight with yarn, in a hot-glue foot on the ground, one branch; decay mats it grey (strands shorten, lie down and clump, bald patches, the crown sags, the wrap loosens with a hanging end)",
        params: "h 2.2, crown_r 0.62, balls 4 (3-6), trunk_r 0.045, yarn_r 0.008, strand_r 0.0045, gap 0.017 (strand spacing), strand_len 0.13, density 1, tufts 1 (instanced yarn tufts < 1.4 m, 0 off), color [0.55,0.12,0.1], twig_color, yarn_color",
    },
    KindInfo {
        name: "doll_knight",
        family: "fabric",
        about: "stuffed burlap doll knight (the 0.9 m scale cue), standing: sack head gathered and tied with twine at the neck, stuffed limbs tied at wrists and ankles, whipstitched side seams, a stitched face (cross-stitch eyes, stitched mouth) pinching the cloth, a cloth tabard over the shoulders with a stitched felt cross and a knotted twine belt; decay greys it, splits the arm seam with stuffing coming out, frays and tears the hem, breaks an eye stitch",
        params: "h 0.9, color [0.6,0.49,0.33] (burlap), tabard_color [0.5,0.09,0.07], emblem_color [0.86,0.74,0.4], thread_color, twine_color",
    },
    KindInfo {
        name: "cotton_cloud",
        family: "fabric",
        about: "cotton-wool cloud (A01) on a taut twisted thread from its anchor, knotted at the top, on a spring: a lumpy mass (flat-ish bottom) under a shell of curly fibres at grazing angles and wisps at the sides; decay greys it, tears bites out, straggly fibres, tufts sagging below",
        params: "w 1.2, h 0.5, d 0.7, lumps 10, alt 1.2 (its bottom above the origin), hang 1.2 (thread up to its anchor), thread_r 0.0035, fuzz 1, spring true, color [0.93,0.92,0.9], thread_color",
    },
    KindInfo {
        name: "running_stitch",
        family: "fabric",
        about: "dashed running stitch along a polyline (C3's felt seam contours): twisted plied thread coming up out of the cloth and diving back in, hand-irregular; without points it runs an S over its own felt band; decay breaks threads (loose curling ends) and pulls some out",
        params: "points [[x,y,z],...] (piece space, on the surface), up [0,1,0], stitch 0.036, gap 0.024, thread_r 0.0045, plies 2, base (own felt band; default when no points) t 0.02 band_w 0.13, color [0.92,0.74,0.3], felt_color",
    },
    KindInfo {
        name: "sprig",
        family: "fabric",
        about: "yarn sprig (A01 bud stems): twisted two-ply yarn stem pushed into the ground (glue dot at its foot), side stems, wound yarn buds (a core in two crossing layers of yarn), two felt leaves; decay droops the stems, fades the yarn, unwinds the buds",
        params: "h 0.32, buds 3, stem_r 0.0042, bud_r 0.017, color [0.78,0.2,0.1], stem_color, leaf_color",
    },
];

pub fn build(s: &Spec, detail: f32) -> Option<Built> {
    match s.kind.as_str() {
        "felt_sheet" => Some(felt::felt_sheet(s, detail)),
        "seam_stitch" => Some(seam_stitch(s, detail)),
        "pompom_tree" => Some(pieces::pompom_tree(s, detail)),
        "cotton_cloud" => Some(pieces::cotton_cloud(s, detail)),
        "doll_knight" => Some(pieces::doll_knight(s, detail)),
        "running_stitch" => Some(pieces::running_stitch(s, detail)),
        "sprig" => Some(pieces::sprig(s, detail)),
        _ => None,
    }
}

/// One stitch on a cloth (cloth uv in m): `a` to `b`; state 0 whole, 1 broken at `cut`, 2 missing.
/// Hand stitching: `tension` (1 = even; tight threads sink in and pinch deeper, loose ones arch)
/// and `twist` (ply pitch scale) vary per stitch.
#[derive(Clone, Copy)]
pub struct Stitch {
    pub a: Vec2,
    pub b: Vec2,
    pub state: u8,
    pub cut: f32,
    pub tension: f32,
    pub twist: f32,
}

/// Thread at a detail: twisted plies near, one tube far.
#[allow(clippy::too_many_arguments)]
pub fn thread(m: &mut CMesh, b: &Brush, path: &[Vec3], r: f32, plies: usize, detail: f32, loosen: &dyn Fn(f32) -> f32, caps: (bool, bool), twist: f32) {
    if detail >= 0.5 {
        let (sides, per) = if detail >= 1.0 { (7, 6) } else { (6, 5) };
        geo::twisted(m, b, path, r, plies, r * 7.5 * twist.clamp(0.6, 1.6), sides, per, loosen, caps);
    } else {
        let len = geo::arclen(path).last().copied().unwrap_or(0.0);
        let pp = geo::resample(path, ((len / (r * 2.0)) * detail * 4.0).clamp(4.0, 200.0) as usize);
        geo::tube(m, b, &pp, &|_| r * 0.95, if detail >= 0.25 { 6 } else { 4 }, None, 1.0, caps);
    }
}

/// Lays a stitch on a cloth: `surf` maps cloth uv to its front surface, `nrm` to the normal. The
/// thread lies straight and taut, pressed into the cloth (centre r * 0.7 above the surface, never
/// under it), its ends dive in through the needle holes.
#[allow(clippy::too_many_arguments)]
pub fn stitch(m: &mut CMesh, b: &Brush, st: &Stitch, surf: &dyn Fn(Vec2) -> Vec3, nrm: &dyn Fn(Vec2) -> Vec3, r: f32, plies: usize, detail: f32, seed: u32) {
    let mut rng = Rng::new(seed);
    let n = 24;
    // hand stitching: tight threads sink into the felt, loose ones arch off it, none runs dead straight
    let ten = st.tension.clamp(0.5, 1.6);
    let sink = r * (0.95 - 0.3 * ten);
    let arch = r * (1.45 - 0.5 * ten);
    let wob = rng.s() * r * 0.9;
    let pa = surf(st.a) + nrm(st.a) * sink;
    let pb = surf(st.b) + nrm(st.b) * sink;
    let side = (pb - pa).cross(nrm((st.a + st.b) * 0.5)).normalize_or(Vec3::X);
    let mut pts: Vec<Vec3> = (0..=n)
        .map(|k| {
            let u = k as f32 / n as f32;
            let q = st.a.lerp(st.b, u);
            let line = pa.lerp(pb, u);
            let nn = nrm(q);
            let lift = (surf(q) + nn * sink - line).dot(nn).max(0.0);
            line + nn * (lift + arch * u * (1.0 - u)) + side * (wob * (std::f32::consts::PI * u).sin())
        })
        .collect();
    let dir = (pb - pa).normalize_or(Vec3::X);
    pts.insert(0, pa - nrm(st.a) * (r * 2.4) - dir * (r * 0.5));
    pts.push(pb - nrm(st.b) * (r * 2.4) + dir * (r * 0.5));
    if st.state == 1 {
        // broken: two loose ends lift off and curl, their plies opening
        let k = ((st.cut * n as f32) as usize + 1).clamp(3, pts.len() - 3);
        let (mut first, mut second) = (pts[..k].to_vec(), pts[k..].to_vec());
        let up_a = nrm(st.a);
        let up_b = nrm(st.b);
        lift_end(&mut first, (rng.dir() * 0.5 + up_a).normalize_or(up_a), r, false);
        lift_end(&mut second, (rng.dir() * 0.5 + up_b).normalize_or(up_b), r, true);
        thread(m, b, &first, r, plies, detail, &|s| ((s - 0.5) / 0.5).clamp(0.0, 1.0), (true, true), st.twist);
        thread(m, b, &second, r, plies, detail, &|s| ((0.5 - s) / 0.5).clamp(0.0, 1.0), (true, true), st.twist);
    } else {
        thread(m, b, &pts, r, plies, detail, &|_| 0.0, (true, true), st.twist);
    }
}

/// The free end of a cut thread (the last points, or the first with `start`) lifts and curls.
fn lift_end(p: &mut [Vec3], curl: Vec3, r: f32, start: bool) {
    let n = p.len().max(2);
    for (i, q) in p.iter_mut().enumerate() {
        let u = i as f32 / (n - 1) as f32;
        let u = if start { 1.0 - u } else { u };
        let w = ((u - 0.3) / 0.7).clamp(0.0, 1.0);
        *q += curl * (w * w * r * 10.0);
    }
}

/// A stitched seam on its own: two felt strips butted and whip stitched (a narrow felt_sheet).
pub fn seam_stitch(s: &Spec, detail: f32) -> Built {
    let mut p = s.params.clone();
    let len = s.f("len", 0.6);
    if let Some(o) = p.as_object_mut() {
        for (k, v) in [("w", serde_json::json!(0.36)), ("h", serde_json::json!(len)), ("seam", serde_json::json!(0.18)), ("backed", serde_json::json!(false)), ("pillow", serde_json::json!(0.012)), ("hem", serde_json::json!(false))] {
            o.entry(k).or_insert(v);
        }
    }
    felt::felt_sheet(&Spec { params: p, ..s.clone() }, detail)
}
