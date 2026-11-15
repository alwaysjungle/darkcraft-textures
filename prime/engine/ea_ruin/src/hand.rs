//! Pass 10 hand-ruin brushes: rigid resampled topple, arch collapse, stair break, floor hole with dangling
//! planks, vine/root overgrowth, broken leaded window. Sub-voxel parts (planks, lead cames, glass, vines,
//! roots) are emitted as decals so they stay crisp at 0.5 m voxels; all geometry goes through the undo Writer.
use super::*;

/// Dense snapshot of a region's BUILD field (non-build = air), sampled trilinearly. Used to move a piece
/// rigidly by resampling its true SDF at inverse-transformed points — no dilation, thin shafts stay thin.
pub(crate) struct Snap { m: HashMap<IVec3, (f32, u8)> }
impl Snap {
    pub(crate) fn take(w: &World, lo: Vec3, hi: Vec3, keep: impl Fn(Vec3) -> bool) -> Snap {
        let (a, b) = (vox(lo) - IVec3::splat(2), vox(hi) + IVec3::splat(2)); let mut m = HashMap::new();
        for z in a.z..=b.z { for y in a.y..=b.y { for x in a.x..=b.x { let iv = IVec3::new(x, y, z); let (d, mt, bl) = w.get(iv);
            if bl && keep(pos(iv)) { m.insert(iv, (d, mt)); } } } }
        Snap { m }
    }
    fn d(&self, iv: IVec3) -> f32 { self.m.get(&iv).map_or(BAND, |x| x.0) }
    pub(crate) fn sample(&self, p: Vec3) -> (f32, u8) {
        let f = p / VOX; let i = f.floor().as_ivec3(); let t = f - f.floor(); let mut acc = 0.0; let mut best = (f32::MAX, 0u8);
        for k in 0..8 { let o = IVec3::new(k & 1, (k >> 1) & 1, (k >> 2) & 1);
            let wt = (if o.x == 1 { t.x } else { 1.0 - t.x }) * (if o.y == 1 { t.y } else { 1.0 - t.y }) * (if o.z == 1 { t.z } else { 1.0 - t.z });
            acc += wt * self.d(i + o);
            // material: the most-inside corner that is in the snapshot (pass 11: nearest-cell lookup returned 0 on rims)
            if let Some(x) = self.m.get(&(i + o)) { if x.0 < best.0 { best = (x.0, x.1); } } }
        (acc, best.1)
    }
    pub(crate) fn solid(&self) -> impl Iterator<Item = Vec3> + '_ { self.m.iter().filter(|x| x.1 .0 < 0.0).map(|x| pos(*x.0)) }
    pub(crate) fn is_empty(&self) -> bool { self.m.values().all(|x| x.0 >= 0.0) }
}
/// Write `snap` moved by the rigid map p_new = xf(p_old) (we need the inverse `inv`). Hard union; build flag and
/// material are only claimed where the piece is actually inside (d < VOX/2), so nearby ground is never repainted.
pub(crate) fn stamp_snap(wr: &mut Writer, snap: &Snap, lo: Vec3, hi: Vec3, inv: impl Fn(Vec3) -> Vec3) {
    let (a, b) = (vox(lo) - IVec3::splat(2), vox(hi) + IVec3::splat(2));
    for z in a.z..=b.z { for y in a.y..=b.y { for x in a.x..=b.x { let iv = IVec3::new(x, y, z);
        let (d, m) = snap.sample(inv(pos(iv))); if d >= BAND * 0.99 { continue; }
        let (old, om, ob) = wr.get(iv);
        // inside the piece the piece owns the cell (build flag + material) even where rubble/ground already made it
        // solid: mixed build/non-build cells inside one solid leave open seams in the split build/terrain meshes
        // (the pass-10 "hollow shell" look)
        if d < 0.0 { if d < old - 1e-3 || !ob { wr.set(iv, d.min(old), m, true) } continue; }
        if d >= old - 1e-3 { continue; }
        // positive values only in free air: lowering near-surface terrain/air cells would pull the ground up
        // into a 0.5 m fillet plateau around the piece (the old "slab" look)
        // pass 11: always lower positive band values (sign never changes, so no plateau) — leaving stale terrain-air
        // values next to the piece made the build/terrain seam fold (dark see-through teeth along the fallen shaft)
        else { wr.set(iv, d, if d < VOX * 0.5 { m } else { om }, ob || d < VOX * 0.5) }
    } } }
}

fn axes(n: Vec3) -> (Vec3, Vec3) { let u = if n.y.abs() > 0.9 { Vec3::X } else { Vec3::Y }; let a = n.cross(u).normalize(); (a, a.cross(n).normalize()) }
fn decal(kind: DecalKind, pts: Vec<Vec3>, n: Vec3, width: f32) -> Decal { Decal { kind, pts: pts.into_iter().map(|p| p.to_array()).collect(), normal: n.to_array(), width } }

/// Column topple: cut the shaft above a ragged plane, rotate the SNAPSHOT of the shaft ~90° about a pivot on
/// the cut and lay it on the ground; a small spall pile at the stump.
pub(crate) fn column_topple(wr: &mut Writer, op: &RuinOp, dir: Vec3, debris: &mut Vec<Debris>) -> Vec<physics::Settled> {
    let (c, r) = (Vec3::from(op.at), op.radius.max(0.6)); let d = Vec3::new(dir.x, 0.0, dir.z).normalize_or(Vec3::X); let sd = op.seed;
    let n = (Vec3::Y + d * 0.25).normalize();
    let mut h = 0.0; while h < 30.0 && wr.w.sample(c + Vec3::Y * (h + 1.0)) < 0.25 { h += 0.5; }
    let top = c.y + h + 1.5; let cutp = move |q: Vec3| (q - c).dot(n) + 0.12 * fbm(q * 2.0, sd);
    let inside = move |q: Vec3| Vec3::new(q.x - c.x, 0.0, q.z - c.z).length() < r && q.y < top;
    let (lo, hi) = (Vec3::new(c.x - r, c.y - r, c.z - r), Vec3::new(c.x + r, top, c.z + r));
    // the snapshot also keeps the shaft's positive distance band (to r + BAND): without it the moved piece is
    // surrounded by stale terrain-air values and the build-cell dual contouring flips its faces (pass-10 "hollow
    // shell": the near side and top rendered see-through)
    let snap = Snap::take(wr.w, lo - Vec3::new(BAND, 0.0, BAND), hi + Vec3::new(BAND, 0.0, BAND), |q| { let rad = Vec3::new(q.x - c.x, 0.0, q.z - c.z).length();
        rad < r + BAND && q.y < top && cutp(q) > VOX * 0.6 });
    let snap = Snap { m: snap.m.into_iter().filter(|(iv, x)| x.0 >= 0.0 || inside(pos(*iv))).collect() };
    if snap.is_empty() { return vec![]; }
    let mat = snap.m.values().find(|x| x.0 < 0.0).map_or(0, |x| x.1);
    // remove the shaft (everything build above the cut inside the cylinder) + a thin kerf at the break
    wr.carve(lo, hi, |q| { let rad = Vec3::new(q.x - c.x, 0.0, q.z - c.z).length() - r; (VOX * 0.6 - cutp(q)).max(rad).max(q.y - top) });
    // pass 11: tip over EXACTLY 90 degrees toward the nearest grid axis about a voxel-centred pivot and rest on
    // a whole-voxel offset. The resample is then a lossless permutation of the standing shaft's SDF; off-grid
    // angles (pass 10) smeared the ~3-voxel-wide profile to ~2 near-zero cells, which the build-cell dual
    // contouring folded inside-out (the "hollow shell" look).
    let dg = if d.x.abs() >= d.z.abs() { Vec3::X * d.x.signum() } else { Vec3::Z * d.z.signum() };
    let axis = Vec3::Y.cross(dg).normalize(); let ang = std::f32::consts::FRAC_PI_2;
    let q = Quat::from_axis_angle(axis, ang); let pivot = pos(vox(c + dg * r * 0.4)); let d = dg;
    // rest: shift down so the lowest rotated solid point meets the ground below it
    let pts: Vec<Vec3> = snap.solid().map(|p| pivot + q * (p - pivot)).collect();
    let mut drop = f32::MAX;
    for p in pts.iter().step_by(3) { let g = wr.w.raycast(Vec3::new(p.x, p.y.max(c.y) + 1.0, p.z), -Vec3::Y, 30.0).map_or((wr.w.height)(p.x, p.z), |h| h.0.y); drop = drop.min(p.y - g); }
    let off = Vec3::Y * ((drop - VOX * 0.1) / VOX).round() * VOX;
    let (mut nlo, mut nhi) = (Vec3::MAX, Vec3::MIN); for p in &pts { nlo = nlo.min(*p - off); nhi = nhi.max(*p - off); }
    let qi = q.inverse();
    // spall pile first, then the shaft on top of it (the shaft must own its cells)
    let vol = pts.len() as f32 * VOX * VOX * VOX;
    let g = wr.w.raycast(pivot + d * 0.6 + Vec3::Y * 0.4, -Vec3::Y, 10.0).map_or(pivot, |h| h.0);
    rubble_pile(wr, g, (0.35 + vol * 0.03).min(0.9), 0.5, mat, sd ^ 0x7031, debris);
    stamp_snap(wr, &snap, nlo - Vec3::splat(r), nhi + Vec3::splat(r), |p| pivot + qi * (p + off - pivot));
    let cen = pts.iter().fold(Vec3::ZERO, |a, p| a + *p) / pts.len().max(1) as f32;
    vec![physics::Settled { centroid: cen - off, rot: q, steps: 0, asleep: true }]
}

/// Arch collapse: knock the keystone/crown out, the unsupported voussoirs fall (rapier) and the haunches sag in.
pub(crate) fn arch_collapse(wr: &mut Writer, op: &RuinOp, debris: &mut Vec<Debris>, settled: &mut Vec<physics::Settled>) {
    let (c0, r) = (Vec3::from(op.at), op.radius); let sd = op.seed;
    // snap to the nearest masonry if the cursor is in the opening / beside a thin arch
    let c = if wr.get(vox(c0)).0 < 0.0 { c0 } else { let (a, b) = (vox(c0 - Vec3::splat(r * 1.5)), vox(c0 + Vec3::splat(r * 1.5))); let mut best = (f32::MAX, c0);
        for z in a.z..=b.z { for y in a.y..=b.y { for x in a.x..=b.x { let iv = IVec3::new(x, y, z); let (d, _, bl) = wr.get(iv); if bl && d < 0.0 { let dd = pos(iv).distance(c0); if dd < best.0 { best = (dd, pos(iv)); } } } } }
        Vec3::new(c0.x, best.1.y, c0.z) }; // keep the cursor's plan position (arch centreline), take the masonry height
    let mat = { let (a, b) = (vox(c - Vec3::splat(r)), vox(c + Vec3::splat(r))); let mut m = 0; 'f: for z in a.z..=b.z { for y in a.y..=b.y { for x in a.x..=b.x { let (d, mm, bl) = wr.get(IVec3::new(x, y, z)); if bl && d < 0.0 { m = mm; break 'f; } } } } m };
    let kr = r * (0.45 + 0.15 * op.strength);
    // keystone wedge: a ragged vertical slot through the whole crown, widening upward (voussoirs drop out as a V)
    let mut top = c.y; while top < c.y + 12.0 && (wr.w.sample(Vec3::new(c.x, top + 0.25, c.z)) < 0.3 || (-2..=2).any(|k| wr.w.sample(Vec3::new(c.x + k as f32 * 0.5, top + 0.25, c.z)) < 0.0)) { top += 0.25; }
    // ...and down through the lintel/intrados: lowest masonry within 4 m under the keystone in this column
    // pass 11: sample the whole slot disc (the masonry sits off the cursor's centreline) and keep descending until
    // a full metre of open air — the intrados — so the lintel strip under the crown goes too
    let disc = |y: f32| { let rr = kr * 0.75; let mut hit = false; let mut a = -rr; while a <= rr && !hit { let mut b = -rr; while b <= rr { if a * a + b * b <= rr * rr && wr.w.sample(Vec3::new(c.x + a, y, c.z + b)) < 0.0 { hit = true; break; } b += 0.25; } a += 0.25; } hit };
    let mut yb = c.y; let mut air = 0.0; let mut y = c.y; while y > c.y - 6.0 && air < 1.0 { if disc(y) { yb = y; air = 0.0; } else { air += 0.25; } y -= 0.25; }
    let y0 = yb.min(c.y - kr) - 0.3; let h = (top - y0).max(0.5);
    // pass 11: the slot is a ragged SLAB across the span (through the arch's whole depth), not a cylinder — a
    // cylinder left the front/back skins of a deep lintel standing as a strip across the gap
    let ext = |a: Vec3| { let pa = Vec3::new(a.z, 0.0, a.x); (-16..=16).filter(|k| { let o = a * (*k as f32 * 0.25); (0..6).any(|j| (-8..=8).any(|m| wr.w.sample(c + o + pa * (m as f32 * 0.25) + Vec3::Y * (yb - c.y + j as f32 * 0.4)) < 0.0)) }).count() };
    let span = if ext(Vec3::X) >= ext(Vec3::Z) { Vec3::X } else { Vec3::Z }; let depth = Vec3::new(span.z, 0.0, span.x);
    let slot = move |q: Vec3| { let t = ((q.y - y0) / h).clamp(0.0, 1.0); let e = q - c;
        let hw = kr * (0.75 + 0.6 * t) * (1.0 + 0.3 * fbm(q * 1.3, sd)); (e.dot(span).abs() - hw).max(e.dot(depth).abs() - 4.0).max(y0 - q.y) };
    let (slo, shi) = (Vec3::new(c.x - 4.5, y0, c.z - 4.5), Vec3::new(c.x + 4.5, top + 0.5, c.z + 4.5));
    wr.carve(slo, shi, slot);
    // haunches drop toward the gap (shear down, strongest next to it)
    // pass 11: only OUTSIDE the slot (a shear inside it pulled crown masonry back down into the gap -> the lintel
    // strip); strongest right at the slot edge
    let se = kr * 1.15;
    shift(wr, c, r * 1.6, 0.9, |p| { let hd = Vec3::new(p.x - c.x, 0.0, p.z - c.z).length(); if hd < se || p.y < c.y - r * 0.8 { 0.0 } else { let e = ((hd - se) / (r * 1.6 - se)).clamp(0.0, 1.0); 0.45 * op.strength * (1.0 - e).powf(0.7) } });
    let fr = split(wr, &RuinOp { radius: r * 1.2, ..op.clone() }, Vec3::Y, false);
    let st = physics::settle(wr.w, &fr, sd);
    for (f, s) in fr.iter().zip(&st) { physics::stamp(wr, f, s); }
    settled.extend(st);
    // pass 11: voussoirs wider than the gap come to rest wedged in it and re-form a lintel strip; they broke up
    // on the way down -> clear the slot again (their volume is represented by the rubble below)
    wr.carve(slo, shi, slot);
    if let Some((g, _)) = wr.w.raycast(c - Vec3::Y * (kr + 0.3), -Vec3::Y, 30.0) { rubble_pile(wr, g, r * 0.55, 0.6 + 0.4 * op.strength, mat, sd ^ 0xa4c, debris); }
}

/// Stair break: chipped nosings along the flight, a missing section, the treads below it sunk and tilted, rubble in the gap.
pub(crate) fn stair_break(wr: &mut Writer, op: &RuinOp, dir: Vec3, debris: &mut Vec<Debris>) {
    let (c, r) = (Vec3::from(op.at), op.radius); let d = Vec3::new(dir.x, 0.0, dir.z).normalize_or(Vec3::X); let side = Vec3::new(-d.z, 0.0, d.x); let sd = op.seed;
    let mut rng = Rng(sd ^ 0x57a1); let mut prev: Option<Vec3> = None; let mut mat = 0;
    // walk down the flight: nosings are where the surface height steps
    let mut t = -r; while t <= r { for k in [-1.0f32, 0.0, 1.0] { let p = c + d * t + side * k * r * 0.35;
        if let Some((hit, _)) = wr.w.raycast(p + Vec3::Y * 4.0, -Vec3::Y, 10.0) {
            if k == 0.0 { if let Some(pv) = prev { if (pv.y - hit.y).abs() > 0.12 && rng.f() < 0.75 * op.strength + 0.15 {
                let nose = if pv.y > hit.y { pv } else { hit } ; let cr = rng.r(0.18, 0.34);
                let cc = nose + Vec3::new(0.0, -0.05, 0.0); wr.carve(cc - Vec3::splat(cr * 1.6), cc + Vec3::splat(cr * 1.6), |q| (q - cc).length() - cr * (1.0 + 0.4 * fbm(q * 4.0, sd))); } }
                prev = Some(hit); mat = wr.get(vox(hit - Vec3::Y * 0.2)).1; }
            else if rng.f() < 0.3 * op.strength { let cc = hit; let cr = rng.r(0.15, 0.28); wr.carve(cc - Vec3::splat(cr * 1.6), cc + Vec3::splat(cr * 1.6), |q| (q - cc).length() - cr); }
        } } t += 0.3; }
    // missing section: ragged elongated hole through the flight just past `at`
    // pass 11: the break cuts the FULL width of the flight and down to just above the terrain, so the flight's
    // silhouette is notched (reads at wide shot); a little longer, too
    let gc = c + d * r * 0.1; let gl = r * (0.32 + 0.2 * op.strength); let gw = r * 1.15;
    // never dig below the terrain under the flight
    let gdep = (gc.y - (wr.w.height)(gc.x, gc.z) - 0.15).clamp(0.2, 4.0);
    wr.carve(gc - Vec3::new(gl + gw, 2.0, gl + gw), gc + Vec3::new(gl + gw, 1.5, gl + gw), |q| { let e = q - gc;
        let u = Vec3::new(e.dot(d) / gl, 0.0, e.dot(side) / gw).length() - 1.0 + 0.3 * fbm(q * 1.4, sd); (u * gl.min(gw)).max(e.y - 1.5).max(-e.y - gdep) });
    // treads beyond the gap sink + tilt sideways
    let bc = gc + d * (gl + r * 0.5);
    shift(wr, bc, r * 0.8, 0.9, |p| { let s = (p - gc).dot(d); if s < gl * 0.8 { 0.0 } else { (0.55 + 0.3 * (p - bc).dot(side) / r) * op.strength } });
    crack(wr, &RuinOp { at: (gc - d * gl).to_array(), radius: r * 0.5, strength: 0.7, ..op.clone() }, side + Vec3::Y * 0.2, 0.25);
    if let Some((g, _)) = wr.w.raycast(gc + Vec3::Y * 0.5, -Vec3::Y, 20.0) { rubble_pile(wr, g, gl.max(0.5), 0.8, mat, sd ^ 0x1e, debris); }
    // spill: blocks tumbled off the open sides of the break onto the ground beside the flight
    for s in [-1.0f32, 1.0] { let p = gc + side * s * (gw + 0.6); if let Some((g, _)) = wr.w.raycast(Vec3::new(p.x, gc.y + 2.0, p.z), -Vec3::Y, 20.0) { if g.y < gc.y - 0.8 { rubble_pile(wr, g, (gl * 0.7).max(0.45), 0.6, mat, sd ^ (0x51 + s as u32), debris); } } }
}

/// Ragged ring of radius ~r around c in the horizontal plane.
fn ragged(_c: Vec3, r: f32, sd: u32, a: f32) -> f32 { r * (0.68 + 0.28 * fbm(Vec3::new(a.cos(), a.sin(), sd as f32 * 0.013) * 1.7, sd)) }

/// Floor hole with dangling planks: ragged hole through a deck/floor, broken boards hinged at the rim
/// hanging into it, splintered stubs around the edge, and a few boards fallen to whatever is below.
pub(crate) fn floor_hole(wr: &mut Writer, op: &RuinOp, decals: &mut Vec<Decal>, debris: &mut Vec<Debris>) {
    let (c0, r) = (Vec3::from(op.at), op.radius); let sd = op.seed;
    // pass 11: thin (sub-voxel) decks — most blueprint floors are 0.1-0.2 m boards the 0.5 m grid stores only as a
    // near-zero SDF dip with few or no negative cells. Find the sheet as the minimum of the sampled field under the
    // cursor; if it is shallower than any solid hit, work on the thin sheet: a thin carve plus a band of board
    // decals round the ragged rim so the broken edge reads even where the voxels can't hold the boards.
    let thin = { let mut best = (f32::MAX, c0.y); let mut y = c0.y + 1.0; while y > c0.y - 2.5 {
            let d = [Vec3::ZERO, Vec3::X * 0.6, -Vec3::X * 0.6, Vec3::Z * 0.6, -Vec3::Z * 0.6].iter().map(|o| wr.w.sample(Vec3::new(c0.x, y, c0.z) + *o)).fold(0.0, |a, b| a + b) / 5.0;
            if d < best.0 { best = (d, y); } y -= 0.05; }
        let solid_y = wr.w.raycast(c0 + Vec3::Y * 1.0, -Vec3::Y, 3.5).map(|h| h.0.y);
        if best.0 < VOX * 0.45 && best.0 > -VOX * 0.2 && solid_y.map_or(true, |sy| sy < best.1 - 0.2) { Some(best.1) } else { None } };
    // snap to the deck surface under the cursor (within 1.5 m), centre the cut just under its top
    let c = match thin { Some(y) => Vec3::new(c0.x, y, c0.z), None => wr.w.raycast(c0 + Vec3::Y * 1.0, -Vec3::Y, 2.5).map_or(c0, |h| h.0 - Vec3::Y * 0.2) };
    let mat = { let m = wr.get(vox(c)).1; if m == 0 { 7 } else { m } };
    let th = if thin.is_some() { 0.4 } else { 0.7 };
    wr.carve(c - Vec3::new(r, th, r), c + Vec3::new(r, th, r), |q| { let h = Vec3::new(q.x - c.x, 0.0, q.z - c.z); let a = h.z.atan2(h.x);
        (h.length() - ragged(c, r, sd, a)).max((q.y - c.y).abs() - th) });
    let mut rng = Rng(sd ^ 0xb0a4); let n = (6.0 + 8.0 * op.strength * r) as usize;
    let deck_y = if thin.is_some() { c.y + 0.1 } else { c.y + 0.05 }; let pw = 0.18; // board width (m)
    // boards run along one direction; the hole cuts them, so dangling pieces hinge on the two rims across it
    let run = Vec3::new((sd as f32 * 0.37).cos(), 0.0, (sd as f32 * 0.37).sin());
    let across = Vec3::new(-run.z, 0.0, run.x);
    if thin.is_some() { // rim band of boards on the thin deck: each board from the ragged rim out 0.4-1.0 m, only over deck
        let nb = (2.0 * r * 1.6 / (pw * 1.05)) as i32; let mut rb = Rng(sd ^ 0x7b1);
        for i in 0..=nb { let lat = (i as f32 / nb as f32 * 2.0 - 1.0) * r * 1.6;
            for s in [-1.0f32, 1.0] { let a = (across * lat + run * s).z.atan2((across * lat + run * s).x); let rr = ragged(c, r, sd, a);
                let reach = if lat.abs() < rr { (rr * rr - lat * lat).sqrt() } else { 0.0 };
                let (t0, t1) = (reach + rb.r(0.0, 0.12), reach + rb.r(0.4, 1.0) + (r * 1.6 - lat.abs()).max(0.0) * 0.3);
                let (p0, p1) = (c + across * lat + run * s * t0, c + across * lat + run * s * t1);
                let on = |p: Vec3| wr.w.sample(Vec3::new(p.x, c.y, p.z)) < VOX * 0.45;
                if on(p0) && on(p1) { decals.push(decal(DecalKind::Plank, vec![Vec3::new(p0.x, deck_y, p0.z), Vec3::new(p1.x, deck_y, p1.z)], across, pw * rb.r(0.9, 1.0))); } } } }
    for i in 0..n { let o = (i as f32 + 0.5) / n as f32 * 2.0 - 1.0; let lat = o * r * 0.85;
        for s in [-1.0f32, 1.0] { let a = (across * lat + run * s).z.atan2((across * lat + run * s).x);
            let rr = ragged(c, r, sd, a); let reach = (rr * rr - lat * lat).max(0.0).sqrt(); if reach < 0.05 { continue; }
            let hinge = c + across * lat + run * s * reach + Vec3::Y * (deck_y - c.y); let roll = rng.f();
            if roll < 0.45 * op.strength + 0.1 { // dangling board: rotated down into the hole
                let len = rng.r(0.5, 1.3).min(reach * 1.6 + 0.3); let tip_a = rng.r(0.7, 1.35);
                let dirv = (-run * s * tip_a.cos() - Vec3::Y * tip_a.sin()).normalize() + across * rng.r(-0.15, 0.15);
                decals.push(decal(DecalKind::Plank, vec![hinge, hinge + dirv.normalize() * len], across, pw));
            } else if roll < 0.85 { // splintered stub sticking out over the hole
                let len = rng.r(0.08, 0.35); decals.push(decal(DecalKind::Plank, vec![hinge + run * s * 0.02, hinge - run * s * len - Vec3::Y * len * 0.15], across, pw * rng.r(0.5, 1.0)));
            } } }
    // fallen boards below
    if let Some((g, _)) = wr.w.raycast(c - Vec3::Y * (th + 0.2), -Vec3::Y, 20.0) {
        for _ in 0..(3.0 + 4.0 * op.strength) as usize { let a = rng.r(0.0, 6.28); let p = g + Vec3::new(a.cos(), 0.0, a.sin()) * rng.r(0.0, r * 0.9) + Vec3::Y * 0.06;
            let yaw = rng.r(0.0, 6.28); let dv = Vec3::new(yaw.cos(), rng.r(0.0, 0.25), yaw.sin()); let len = rng.r(0.4, 1.2);
            decals.push(decal(DecalKind::Plank, vec![p - dv * len * 0.5, p + dv * len * 0.5], Vec3::new(-dv.z, 0.0, dv.x).normalize(), pw)); }
        debris.push(Debris { pos: g, size: 0.25, mat, yaw: rng.r(0.0, 360.0) });
    }
}

/// Vine/root overgrowth: vines hang down walls from ledges and tops, roots creep from wall feet over the ground;
/// also seeds moss on the same area. Returns moss diff.
pub(crate) fn overgrowth(w: &World, op: &RuinOp, ctx: &Ctx, steps: u32, decals: &mut Vec<Decal>) -> Vec<(IVec3, f32, f32)> {
    let (c, r) = (Vec3::from(op.at), op.radius); let sd = op.seed; let mut rng = Rng(sd ^ 0x7e3);
    let sv = surface_voxels(w, c, r);
    let ground_y = |p: Vec3| w.raycast(p + Vec3::Y * 0.3, -Vec3::Y, 30.0).map_or((w.height)(p.x, p.z), |h| h.0.y);
    // vine roots: top-ish surface points whose next step outward-down is a wall (ledges / wall tops)
    let mut starts: Vec<(Vec3, Vec3)> = vec![];
    for iv in &sv { let p = pos(*iv); let nrm = w.normal(p); if nrm.y < 0.6 || !w.get(*iv).2 { continue; }
        for a in 0..4 { let o = [Vec3::X, -Vec3::X, Vec3::Z, -Vec3::Z][a]; let q = p + o * VOX * 1.2;
            if w.sample(q) > 0.2 && w.sample(q - Vec3::Y * 1.0) > 0.2 && (h3(*iv, sd + a as u32) < 0.22 * op.strength + 0.05) { starts.push((to_surface(w, p + o * VOX * 0.55), o)); } } }
    let nv = (6.0 + 22.0 * op.strength * (r / 3.0)) as usize;
    for (i, (s, o)) in starts.into_iter().take(nv * 3).enumerate().filter(|(i, _)| i % 3 == 0) {
        let len = rng.r(1.0, 4.5) * (0.5 + 0.5 * op.strength); let mut p = s + Vec3::Y * 0.05; let mut pts = vec![p]; let mut l = 0.0; let ph = rng.r(0.0, 6.28);
        while l < len { let nrm = w.normal(p); let down = (-Vec3::Y - nrm * (-Vec3::Y).dot(nrm)).normalize_or(-Vec3::Y);
            let lat = nrm.cross(down).normalize_or(o) * (0.35 * (l * 2.3 + ph).sin());
            let nx = to_surface(w, p + (down + lat).normalize() * 0.18 + nrm * 0.0); if (nx - p).length() < 0.02 || w.sample(nx).abs() > 0.15 { break; }
            if nx.y < ground_y(nx) + 0.1 { break; } p = nx; pts.push(p); l += 0.18; }
        if pts.len() >= 3 { decals.push(decal(DecalKind::Vine, pts, -o, rng.r(0.05, 0.09))); let _ = i; }
    }
    // roots: wall feet (build voxels near ground with sideways normal) → creep outward over the ground
    let mut feet: Vec<(Vec3, Vec3)> = vec![];
    for iv in &sv { let p = pos(*iv); if !w.get(*iv).2 { continue; } let nrm = w.normal(p); if nrm.y.abs() > 0.4 { continue; }
        if p.y - ground_y(p + Vec3::new(nrm.x, 0.0, nrm.z) * 0.6) > 0.6 { continue; } if h3(*iv, sd ^ 0x400) < 0.35 * op.strength + 0.05 { feet.push((p, Vec3::new(nrm.x, 0.0, nrm.z).normalize_or(Vec3::X))); } }
    for (p0, out) in feet.into_iter().take((4.0 + 10.0 * op.strength) as usize) {
        let n_roots = 1 + (rng.f() * 2.5) as usize;
        for _ in 0..n_roots { let mut p = p0 + Vec3::Y * 0.25; let mut d = (out + Vec3::new(-out.z, 0.0, out.x) * rng.r(-0.6, 0.6)).normalize(); let len = rng.r(0.8, 2.6) * (0.6 + 0.4 * op.strength);
            let mut pts = vec![p]; let mut l = 0.0; let mut wd = rng.r(0.09, 0.16);
            while l < len { d = (d + Vec3::new(rng.r(-0.35, 0.35), 0.0, rng.r(-0.35, 0.35))).normalize(); let q = p + d * 0.2; let g = ground_y(q); let nx = Vec3::new(q.x, g + 0.03, q.z);
                if (nx.y - p.y).abs() > 0.5 { break; } p = nx; pts.push(p); l += 0.2;
                if pts.len() == 5 { decals.push(decal(DecalKind::Root, pts.clone(), Vec3::Y, wd)); pts = vec![p]; wd *= 0.7; } }
            if pts.len() >= 2 { decals.push(decal(DecalKind::Root, pts, Vec3::Y, wd)); } } }
    let seeds: HashSet<IVec3> = sv.iter().copied().filter(|iv| w.get(*iv).2).collect();
    moss(w, op, &seeds, &ctx.moss, steps)
}

/// Broken leaded window: quarry-glazed diamond lattice of lead cames filling the opening in a wall (normal
/// `n`), with glass panes; a ragged smash hole where cames bend outward/down and only jagged shards cling,
/// and glass glinting on the floor in front.
pub(crate) fn broken_window(w: &World, op: &RuinOp, n: Vec3, decals: &mut Vec<Decal>) {
    let (c, r) = (Vec3::from(op.at), op.radius); let sd = op.seed; let n = n.normalize_or(Vec3::Z); let (u, v) = axes(n);
    let (u, v) = if v.y < 0.0 { (-u, -v) } else { (u, v) }; // v points up
    // opening extents: march from c along ±u, ±v until solid
    let ext = |a: Vec3| { let mut t = 0.0; while t < r * 2.0 && w.sample(c + a * (t + 0.05)) > 0.0 { t += 0.05; } t.max(0.1) - 0.02 };
    let (ul, uh, vl, vh) = (-ext(-u), ext(u), -ext(-v), ext(v));
    let inside = |a: f32, b: f32| a >= ul && a <= uh && b >= vl && b <= vh && w.sample(c + u * a + v * b) > 0.0;
    let at = |a: f32, b: f32| c + u * a + v * b;
    let mut rng = Rng(sd ^ 0x91a55);
    let hc = (rng.r(ul * 0.4, uh * 0.4), rng.r(vl * 0.3, vh * 0.3)); let hr = (uh - ul).min(vh - vl) * (0.25 + 0.3 * op.strength);
    let hole = |a: f32, b: f32| { let (x, y) = (a - hc.0, b - hc.1); let ang = y.atan2(x); (x * x + y * y).sqrt() - hr * (0.75 + 0.45 * fbm(Vec3::new(ang.cos(), ang.sin(), 0.3) * 2.0, sd)) };
    // bent lead: inside the hole cames sag down and bow outward (toward +n), more toward the centre
    let bend = |a: f32, b: f32| { let hd = hole(a, b); if hd >= 0.0 { Vec3::ZERO } else { let k = (-hd / hr).min(1.0); -v * 0.25 * k * k + n * 0.18 * k } };
    let sp = 0.24; // diamond spacing
    // lead cames: two families of diagonals; each split into short pieces so bending reads; pieces deep in the hole are gone
    let span = (uh - ul).abs() + (vh - vl).abs() + sp;
    for fam in [1.0f32, -1.0] { let mut m = (-span / sp).floor() as i32; while (m as f32) * sp <= span { let l = (m as f32 + 0.5) * sp;
        // family +: a - b = l ; family -: a + b = l (diamond edges of panes centred on the sp lattice)
        let mut cur: Vec<Vec3> = vec![]; let mut t = -span; while t <= span { let (a, b) = if fam > 0.0 { (t + l * 0.5, t - l * 0.5) } else { (l * 0.5 + t, l * 0.5 - t) };
            let ok = inside(a, b) && hole(a, b) > -hr * 0.55 + 0.15 * hr * fbm(Vec3::new(a, b, 1.0) * 3.0, sd);
            if ok { cur.push(at(a, b) + bend(a, b)); } else if cur.len() > 1 { decals.push(decal(DecalKind::Lead, std::mem::take(&mut cur), n, 0.022)); } else { cur.clear(); }
            t += sp * 0.2; }
        if cur.len() > 1 { decals.push(decal(DecalKind::Lead, cur, n, 0.022)); }
        m += 1; } }
    // perimeter came (frame)
    let fr = vec![at(ul, vl), at(uh, vl), at(uh, vh), at(ul, vh), at(ul, vl)]; decals.push(decal(DecalKind::Lead, fr, n, 0.045));
    // glass: one pane per diamond; intact outside the hole, jagged shard triangles on the rim, nothing inside
    let mut i = (ul / sp).floor() as i32 - 1; while (i as f32) * sp <= uh + sp { let mut j = (vl / sp).floor() as i32 - 1; while (j as f32) * sp <= vh + sp {
        for off in [0.0f32, 0.5] { let (a0, b0) = ((i as f32 + off) * sp, (j as f32 + off) * sp); let hw = sp * 0.5;
            let q = [(a0 - hw, b0), (a0, b0 - hw), (a0 + hw, b0), (a0, b0 + hw)];
            let clamp = |(a, b): (f32, f32)| (a.clamp(ul, uh), b.clamp(vl, vh));
            if !inside(a0.clamp(ul + 0.01, uh - 0.01), b0.clamp(vl + 0.01, vh - 0.01)) { continue; }
            let hd = hole(a0, b0); let tint = (h3(IVec3::new(i, j, off as i32), sd) * 4.0) as u32;
            let pts: Vec<Vec3> = if hd > hw { q.iter().map(|x| { let y = clamp(*x); at(y.0, y.1) + bend(y.0, y.1) - n * 0.004 }).collect() }
                else if hd > -hw * 0.8 { // shard: keep the corner furthest from the hole centre + a jagged tip toward it
                    let far = q.iter().copied().max_by(|x, y| hole(x.0, x.1).total_cmp(&hole(y.0, y.1))).unwrap(); let k = q.iter().position(|x| *x == far).unwrap();
                    let (p1, p2) = (q[(k + 1) % 4], q[(k + 3) % 4]); let t = rng.r(0.3, 0.8); let tip = (far.0 + (a0 - far.0) * 2.0 * t, far.1 + (b0 - far.1) * 2.0 * t);
                    let m1 = (far.0 + (p1.0 - far.0) * rng.r(0.3, 1.0), far.1 + (p1.1 - far.1) * rng.r(0.3, 1.0)); let m2 = (far.0 + (p2.0 - far.0) * rng.r(0.3, 1.0), far.1 + (p2.1 - far.1) * rng.r(0.3, 1.0));
                    [far, m1, tip, m2].iter().map(|x| { let y = clamp(*x); at(y.0, y.1) + bend(y.0, y.1) - n * 0.004 }).collect() }
                else { continue };
            decals.push(Decal { kind: DecalKind::Glass, pts: pts.iter().map(|p| p.to_array()).collect(), normal: n.to_array(), width: tint as f32 }); }
        j += 1; } i += 1; }
    // floor glitter in front (both sides)
    for side in [1.0f32, -1.0] { let base = at(hc.0, vl) + n * side * 0.6;
        if let Some((g, _)) = w.raycast(base + Vec3::Y * 0.2, -Vec3::Y, 10.0) {
            for _ in 0..(6.0 + 14.0 * op.strength * if side > 0.0 { 1.0 } else { 0.4 }) as usize { let p = g + u * rng.r(-hr, hr) + n * side * rng.r(0.0, 1.2) + Vec3::Y * 0.012; let s = rng.r(0.03, 0.09); let a = rng.r(0.0, 6.28);
                let pts = (0..3).map(|k| { let t = a + k as f32 * 2.1 + rng.r(-0.4, 0.4); p + Vec3::new(t.cos(), 0.0, t.sin()) * s * rng.r(0.6, 1.3) }).collect();
                decals.push(decal(DecalKind::Glass, pts, Vec3::Y, (rng.f() * 4.0).floor())); } } }
}

/// Pass 13: the thick (voxel) part of a blueprint carried by sagging stilts moves rigidly with the post heads.
/// Fit a plane to the head displacements (dy = a x + b z + c) -> small tilt about z and x through the heads'
/// centroid + their mean shift; snapshot the build voxels above `ycut` inside radius `rad`, carve them, and
/// resample them through the inverse transform (same machinery as column topple).
pub(crate) fn rigid_follow(wr: &mut Writer, c: Vec3, rad: f32, ycut: f32, heads: &[(Vec3, Vec3)]) -> Option<(Vec3, Quat, Vec3)> {
    if heads.is_empty() { return None; }
    let n = heads.len() as f32; let pc = heads.iter().fold(Vec3::ZERO, |a, h| a + h.0) / n; let dm = heads.iter().fold(Vec3::ZERO, |a, h| a + h.1) / n;
    // least squares for (a, b) on centred coordinates
    let (mut sxx, mut szz, mut sxz, mut sxy, mut szy) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for (h, d) in heads { let (x, z, y) = (h.x - pc.x, h.z - pc.z, d.y - dm.y); sxx += x * x; szz += z * z; sxz += x * z; sxy += x * y; szy += z * y; }
    let det = sxx * szz - sxz * sxz; let (a, b) = if det.abs() > 1e-4 { ((sxy * szz - szy * sxz) / det, (szy * sxx - sxy * sxz) / det) } else if sxx > 1e-4 { (sxy / sxx, 0.0) } else if szz > 1e-4 { (0.0, szy / szz) } else { (0.0, 0.0) };
    let q = Quat::from_rotation_z(a.atan().clamp(-0.35, 0.35)) * Quat::from_rotation_x((-b.atan()).clamp(-0.35, 0.35)); let qi = q.inverse();
    let (lo, hi) = (Vec3::new(c.x - rad, ycut, c.z - rad), Vec3::new(c.x + rad, ycut + 24.0, c.z + rad));
    let keep = move |p: Vec3| p.y >= ycut && Vec3::new(p.x - c.x, 0.0, p.z - c.z).length() <= rad;
    let snap = Snap::take(wr.w, lo, hi, keep);
    if snap.is_empty() { return None; }
    let (mut slo, mut shi) = (Vec3::MAX, Vec3::MIN); for p in snap.solid() { slo = slo.min(p); shi = shi.max(p); }
    wr.carve(slo - Vec3::splat(VOX), shi + Vec3::splat(VOX), |p| if keep(p) && snap.sample(p).0 < 0.0 { -BAND * 2.0 } else { BAND * 2.0 });
    let xf = |p: Vec3| pc + dm + q * (p - pc);
    let (mut nlo, mut nhi) = (Vec3::MAX, Vec3::MIN); for p in [slo, shi, Vec3::new(slo.x, shi.y, slo.z), Vec3::new(shi.x, slo.y, shi.z), Vec3::new(slo.x, slo.y, shi.z), Vec3::new(shi.x, shi.y, slo.z), Vec3::new(slo.x, shi.y, shi.z), Vec3::new(shi.x, slo.y, slo.z)] { let t = xf(p); nlo = nlo.min(t); nhi = nhi.max(t); }
    stamp_snap(wr, &snap, nlo - Vec3::splat(BAND), nhi + Vec3::splat(BAND), |p| pc + qi * (p - pc - dm));
    Some((pc, q, dm))
}
