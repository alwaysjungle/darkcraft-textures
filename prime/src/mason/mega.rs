//! Megalithic Mason (fable_orch/E_BUILD_PLAN.md "Megalithic"): the same pieces from 0.1 m to 500 m, for
//! colossal architecture (giant gates, colonnaded bridges, stairs for giants, walls a hundred metres high).
//! - `leaves`: the skin adapts to the viewer. Chunks of `N` cells in levels: level 0 has the level's own cell
//!   (0.125 m), each level up doubles it, to `FAR_CELL`. A chunk is split while the focus is nearer than `lod`
//!   chunk widths, so the cell size grows with distance and a 300 m wall costs what is seen, not its size.
//!   A chunk's skin stops half a cell short of its upper borders, so every finer ring is laid one chunk over
//!   the coarser one round it: no hole opens between two cell sizes (test `mega_wall_is_cheap_and_has_no_hole`).
//! - `jointed`: cyclopean masonry. piece.joint = the course height: V joints are cut into the piece's own
//!   surface (courses, blocks two courses long, each course shifted half a block; drums get courses only).
//! - `make`: megalithic pieces built from the plain shapes (RPC mason.mega {kind, ..}): colonnade, bridge, gate
//!   (a giant arch, a leaf, a human door cut in it), stairs (giant treads, a human flight inset), ziggurat,
//!   plinth, dome, vault, buttress. Human-size parts are built in so the size reads.
//! - `array`, `mirror`: repeat a group of pieces along a step, round a centre, or across a plane.
use super::*;
use std::collections::HashSet;

/// The largest cell a far chunk is skinned with (m).
pub(super) const FAR_CELL: f32 = 2.0;
pub(super) const KINDS: &str = "kind: colonnade | bridge | gate | stairs | ziggurat | plinth | dome | vault | buttress";

/// Half the width, and the depth, of the V joint of courses `joint` metres high.
pub(super) fn joint_width(joint: f32) -> f32 {
    (0.07 * joint).clamp(0.05, 0.8)
}

/// The piece's own distance `d` at the local point `l` (half size `e`) with the joints cut in. The V is a
/// subtraction scaled by one half, so the answer still never over-estimates the distance to the jointed solid.
pub(super) fn jointed(q: &Piece, l: Vec3, e: Vec3, d: f32) -> f32 {
    let w = joint_width(q.joint);
    if d > w {
        return d;
    }
    let size = e * 2.0;
    let ny = (size.y / q.joint).round().max(1.0);
    let ly = size.y / ny;
    let fy = (l.y + e.y) / ly;
    let mut jd = f32::MAX;
    if ny > 1.0 {
        let k = fy.round().clamp(1.0, ny - 1.0);
        jd = (fy - k).abs() * ly;
    }
    if matches!(q.shape, Shape::Block | Shape::Arch) {
        let odd = (fy.floor().clamp(0.0, ny - 1.0) as i32) % 2 == 1;
        // the upright joints close before the top face: nobody trips in a groove on a deck, a tread or a wall walk
        // (E_8: the hero stood 0.28 m low in the joint down the middle of the bridge)
        let lift = (l.y - (e.y - 2.0 * w)).max(0.0);
        for (lx, sx) in [(l.x + e.x, size.x), (l.z + e.z, size.z)] {
            let nx = (sx / (2.0 * q.joint)).round().max(1.0);
            let len = sx / nx;
            let f = lx / len - if odd { 0.5 } else { 0.0 };
            // the nearest joint of this course (an even course has them between its blocks, an odd one at their middles)
            let (k0, k1) = (if odd { 0.0 } else { 1.0 }, nx - 1.0);
            if k1 >= k0 {
                jd = jd.min((f - f.round().clamp(k0, k1)).abs() * len + lift);
            }
        }
    }
    if jd == f32::MAX {
        return d;
    }
    d.max(0.5 * (d + w - jd))
}

/// The thinnest side of a piece (m): a far chunk that holds it is skinned finer than its distance asks.
fn thin(q: &Piece) -> f32 {
    match q.shape {
        Shape::Drum | Shape::Cone | Shape::Path => q.size.x.min(q.size.y),
        _ => q.size.min_element(),
    }
}

/// The chunks to skin, as (level, key): the chunk `key` of the lattice with cells of h * 2^level metres.
pub(super) fn leaves(ps: &[Piece], h: f32, lod: f32, focus: Vec3) -> HashSet<(u8, IVec3)> {
    let mut out = HashSet::new();
    let Some((lo, hi)) = bounds(ps) else { return out };
    let top = ((FAR_CELL / h).log2().floor().max(0.0) as u8).min(6);
    let boxes: Vec<(Vec3, Vec3, f32)> = ps.iter().filter(|q| !q.cut).map(|q| (q.mid(), q.half() + Vec3::splat(q.blend + 0.01), thin(q))).collect();
    let width = |l: u8| N as f32 * h * (1u32 << l) as f32;
    let wt = width(top);
    let (k0, k1) = ((lo / wt).floor().as_ivec3(), (hi / wt).floor().as_ivec3());
    let mut stack: Vec<(u8, IVec3)> = Vec::new();
    for z in k0.z..=k1.z {
        for y in k0.y..=k1.y {
            for x in k0.x..=k1.x {
                stack.push((top, IVec3::new(x, y, z)));
            }
        }
    }
    // chunks that were split: finer chunks cover them
    let mut inner: HashSet<(u8, IVec3)> = HashSet::new();
    while let Some((l, k)) = stack.pop() {
        let wl = width(l);
        let (c0, c1) = (k.as_vec3() * wl, (k + IVec3::ONE).as_vec3() * wl);
        let (mut any, mut thinnest) = (false, f32::MAX);
        for (c, e, t) in &boxes {
            if ((*c - c.clamp(c0, c1)).abs() - *e).max_element() <= 0.0 {
                any = true;
                thinnest = thinnest.min(*t);
            }
        }
        if !any {
            continue;
        }
        let dist = (focus - focus.clamp(c0, c1)).length();
        let cell = wl / N as f32;
        // near the focus; or it holds a piece thinner than its cells can show (two levels finer at most)
        if l > 0 && (dist < lod * wl || (thinnest < 1.5 * cell && dist < 4.0 * lod * wl)) {
            inner.insert((l, k));
            for i in 0..8 {
                stack.push((l - 1, k * 2 + IVec3::new(i & 1, (i >> 1) & 1, (i >> 2) & 1)));
            }
        } else {
            out.insert((l, k));
        }
    }
    // every finer ring laid one chunk over the coarser chunks round it
    let mut apron: Vec<(u8, IVec3)> = Vec::new();
    for (l, k) in out.iter().filter(|c| c.0 < top) {
        for i in 0..27 {
            let n = (*l, *k + IVec3::new(i % 3 - 1, (i / 3) % 3 - 1, i / 9 - 1));
            if !out.contains(&n) && !inner.contains(&n) {
                apron.push(n);
            }
        }
    }
    out.extend(apron);
    out
}

/// A megalithic piece under construction: parts are placed in its own frame (x along it, y up from its base).
struct B {
    o: Vec3,
    r: Quat,
    tint: [f32; 3],
    joint: f32,
    out: Vec<Piece>,
}

impl B {
    fn put(&mut self, shape: Shape, c: Vec3, size: Vec3) -> &mut Piece {
        let q = Piece { shape, pos: self.o + self.r * c, rot: self.r, size, tint: self.tint, joint: self.joint, ..Default::default() };
        self.out.push(q);
        let i = self.out.len() - 1;
        &mut self.out[i]
    }
}

/// A row of `n` columns `h` high along x (plinth, tapered shaft of drums, capital) under one beam.
fn colonnade(b: &mut B, c0: Vec3, len: f32, h: f32, d: f32, n: usize) {
    let (hp, hc, hb) = (0.6 * d, 0.5 * d, 0.8 * d);
    let hs = (h - hp - hc - hb).max(d);
    let drums = if b.joint > 0.0 { 1.2 * d } else { 0.0 };
    for i in 0..n {
        let x = -0.5 * len + 0.75 * d + i as f32 * (len - 1.5 * d) / (n.max(2) - 1) as f32;
        b.put(Shape::Block, c0 + Vec3::new(x, 0.5 * hp, 0.0), Vec3::new(1.5 * d, hp, 1.5 * d)).joint = 0.0;
        let q = b.put(Shape::Cone, c0 + Vec3::new(x, hp + 0.5 * hs, 0.0), Vec3::new(d, hs, d));
        q.a = 0.84;
        q.joint = drums;
        b.put(Shape::Block, c0 + Vec3::new(x, hp + hs + 0.5 * hc, 0.0), Vec3::new(1.5 * d, hc, 1.5 * d)).joint = 0.0;
    }
    b.put(Shape::Block, c0 + Vec3::new(0.0, hp + hs + hc + 0.5 * hb, 0.0), Vec3::new(len, hb, 1.5 * d));
}

/// The pieces of one megalithic structure (RPC mason.mega). `pos` is the middle of its base, `yaw` turns it
/// (degrees); a bridge and stairs run `from` .. `to` instead. `joint` = course height of its cyclopean
/// masonry (0: smooth).
pub(super) fn make(p: &Value) -> Result<Vec<Piece>, String> {
    let kind = p.get("kind").and_then(|v| v.as_str()).ok_or(KINDS)?;
    let num = |k: &str, d: f32| p.get(k).and_then(|v| v.as_f64()).map(|v| v as f32).unwrap_or(d);
    let vec = |k: &str| f3(p.get(k)).map(Vec3::from_array);
    let flag = |k: &str| p.get(k).and_then(|v| v.as_bool()).unwrap_or(true);
    let mut b = B { o: vec("pos").unwrap_or(Vec3::ZERO), r: Quat::from_rotation_y(num("yaw", 0.0).to_radians()), tint: f3(p.get("tint")).unwrap_or([0.6, 0.59, 0.57]), joint: 0.0, out: Vec::new() };
    match kind {
        "colonnade" => {
            let (len, h) = (num("length", 60.0).clamp(1.0, 600.0), num("height", 20.0).clamp(1.0, 400.0));
            let d = num("diameter", h / 8.0).clamp(0.1, 60.0);
            let n = (num("count", (len / (d * 3.2)).round()).max(2.0) as usize).min(200);
            b.joint = num("joint", 0.0);
            colonnade(&mut b, Vec3::ZERO, len, h, d, n);
        }
        "bridge" => {
            let a = vec("from").ok_or("bridge: from: [x, y, z] and to: [x, y, z], the ends of the deck's top")?;
            let z = vec("to").ok_or("bridge: to: [x, y, z]")?;
            let flat = Vec3::new(z.x - a.x, 0.0, z.z - a.z);
            let len = flat.length().clamp(2.0, 600.0);
            b.o = (a + z) * 0.5;
            b.r = Quat::from_rotation_y(-flat.z.atan2(flat.x));
            let w = num("width", 14.0).clamp(1.0, 200.0);
            // how far under the deck the ground lies: the piers go down to it
            let g = num("depth", 40.0).clamp(1.0, 500.0);
            let n = (num("bays", (len / 30.0).round()).max(1.0) as usize).min(64);
            b.joint = num("joint", 4.0);
            let td = (0.1 * w).clamp(0.6, 6.0);
            let lb = len / n as f32;
            let (ow, ct) = (0.39 * lb, 0.12 * lb);
            let ha = (g - td).clamp(ow + ct, ow + ct + 0.6 * lb);
            for i in 0..n {
                let x = -0.5 * len + (i as f32 + 0.5) * lb;
                let q = b.put(Shape::Arch, Vec3::new(x, -td - 0.5 * ha, 0.0), Vec3::new(lb + 0.02, ha, 0.8 * w));
                q.a = 0.78;
                q.b = (ha - ow - ct) / ha;
            }
            let hp = g - td - ha;
            if hp > 0.5 {
                for i in 0..=n {
                    let x = -0.5 * len + i as f32 * lb;
                    b.put(Shape::Block, Vec3::new(x, -td - ha - 0.5 * hp, 0.0), Vec3::new(0.22 * lb, hp, 0.8 * w));
                }
            }
            b.put(Shape::Block, Vec3::new(0.0, -0.5 * td, 0.0), Vec3::new(len, td, w));
            if flag("parapet") {
                // waist-high parapets: a human measure along the whole span
                for s in [-1.0f32, 1.0] {
                    b.put(Shape::Block, Vec3::new(0.0, 0.55, s * (0.5 * w - 0.3)), Vec3::new(len, 1.1, 0.6)).joint = 0.0;
                }
            }
            let ch = num("colonnade", 0.0);
            if ch > 0.0 {
                let d = num("diameter", ch / 8.0).clamp(0.1, 60.0);
                let cn = (num("count", (len / (d * 4.0)).round()).max(2.0) as usize).min(200);
                for s in [-1.0f32, 1.0] {
                    colonnade(&mut b, Vec3::new(0.0, 0.0, s * (0.5 * w - 0.7 - 0.75 * d)), len, ch, d, cn);
                }
            }
        }
        "gate" => {
            let (w, h, dp) = (num("width", 40.0).clamp(2.0, 400.0), num("height", 60.0).clamp(3.0, 500.0), num("depth", 12.0).clamp(0.5, 100.0));
            b.joint = num("joint", 5.0);
            let (fa, fb) = (0.5f32, ((h - 0.25 * w - 0.12 * h).max(0.0) / h).min(0.55));
            let q = b.put(Shape::Arch, Vec3::new(0.0, 0.5 * h, 0.0), Vec3::new(w, h, dp));
            q.a = fa;
            q.b = fb;
            if flag("door") {
                // the leaf that closes the opening, a human door cut through it and a stone frame round the door
                let (lw, lh, lt) = (fa * w + 0.4, fb * h + 0.5 * fa * w, (0.25 * dp).clamp(0.4, 4.0));
                let leaf = b.put(Shape::Block, Vec3::new(0.0, 0.5 * lh, 0.0), Vec3::new(lw, lh, lt));
                leaf.joint = 0.0;
                leaf.kind = Kind::Timber;
                leaf.tint = [0.36, 0.27, 0.19];
                let (dw, dh) = (num("door_width", 1.2).clamp(0.5, 20.0), num("door_height", 2.2).clamp(1.0, 40.0));
                let cut = b.put(Shape::Block, Vec3::new(0.0, 0.5 * dh, 0.0), Vec3::new(dw, dh, lt + 1.0));
                cut.cut = true;
                cut.joint = 0.0;
                cut.blend = 0.0;
                cut.round = 0.0;
                for s in [-1.0f32, 1.0] {
                    let zf = s * (0.5 * lt + 0.1);
                    for sx in [-1.0f32, 1.0] {
                        b.put(Shape::Block, Vec3::new(sx * (0.5 * dw + 0.15), 0.5 * (dh + 0.3), zf), Vec3::new(0.3, dh + 0.3, 0.3)).joint = 0.0;
                    }
                    b.put(Shape::Block, Vec3::new(0.0, dh + 0.15, zf), Vec3::new(dw + 0.9, 0.3, 0.36)).joint = 0.0;
                }
            }
        }
        "stairs" => {
            let a = vec("from").ok_or("stairs: from: [x, y, z] (the foot) and to: [x, y, z] (the top)")?;
            let z = vec("to").ok_or("stairs: to: [x, y, z]")?;
            let flat = Vec3::new(z.x - a.x, 0.0, z.z - a.z);
            let (len, dy) = (flat.length().clamp(1.0, 600.0), (z.y - a.y).clamp(0.2, 500.0));
            b.o = a;
            b.r = Quat::from_rotation_y(-flat.z.atan2(flat.x));
            let w = num("width", 30.0).clamp(0.6, 300.0);
            let n = ((dy / num("rise", 1.5).clamp(0.1, 20.0)).round().max(1.0) as usize).min(400);
            let (r, run) = (dy / n as f32, len / n as f32);
            b.joint = num("joint", 0.0);
            for i in 0..n {
                let top = (i + 1) as f32 * r;
                b.put(Shape::Block, Vec3::new((i as f32 + 0.5) * run, 0.5 * top, 0.0), Vec3::new(run + 0.02, top, w));
            }
            // a flight a person can climb, inset in front of every giant riser
            let k = (r / 0.19).round() as usize;
            let hw = num("human", 2.4);
            if k >= 2 && hw > 0.0 && n * k <= 3000 {
                let (sr, sh) = (run / k as f32, r / k as f32);
                for i in 0..n {
                    for j in 1..k {
                        let lj = (k - j) as f32 * sr;
                        b.put(Shape::Block, Vec3::new(i as f32 * run - 0.5 * lj, i as f32 * r + 0.5 * j as f32 * sh, 0.0), Vec3::new(lj, j as f32 * sh, hw)).joint = 0.0;
                    }
                }
            }
        }
        "ziggurat" | "terraces" => {
            let s = vec("size").unwrap_or(Vec3::new(120.0, 60.0, 120.0)).clamp(Vec3::splat(1.0), Vec3::splat(600.0));
            let n = (num("tiers", 5.0).max(1.0) as usize).min(40);
            let k = num("step", 0.15).clamp(0.0, 0.9 / n as f32);
            b.joint = num("joint", 5.0);
            for i in 0..n {
                let f = 1.0 - k * i as f32;
                b.put(Shape::Block, Vec3::new(0.0, (i as f32 + 0.5) * s.y / n as f32, 0.0), Vec3::new(s.x * f, s.y / n as f32 + 0.02, s.z * f));
            }
        }
        "plinth" => {
            let s = vec("size").unwrap_or(Vec3::new(16.0, 10.0, 16.0)).clamp(Vec3::splat(0.3), Vec3::splat(600.0));
            b.joint = num("joint", 0.0);
            for (f, y0, y1) in [(1.0f32, 0.0f32, 0.2f32), (0.84, 0.2, 0.82), (0.94, 0.82, 1.0)] {
                b.put(Shape::Block, Vec3::new(0.0, 0.5 * (y0 + y1) * s.y, 0.0), Vec3::new(s.x * f, (y1 - y0) * s.y + 0.02, s.z * f));
            }
        }
        "dome" => {
            let d = num("diameter", 40.0).clamp(1.0, 500.0);
            let hd = num("height", 0.35 * d).clamp(0.5, 400.0);
            b.joint = num("joint", 4.0);
            b.put(Shape::Drum, Vec3::new(0.0, 0.5 * hd, 0.0), Vec3::new(d, hd, d));
            let rise = (0.5 * d).min(hd);
            b.put(Shape::Ball, Vec3::new(0.0, hd, 0.0), Vec3::new(0.97 * d, 2.0 * rise, 0.97 * d)).joint = 0.0;
        }
        "vault" => {
            let (w, h) = (num("width", 24.0).clamp(2.0, 300.0), num("height", 36.0).clamp(3.0, 400.0));
            let n = (num("bays", 6.0).max(1.0) as usize).min(64);
            let bay = num("bay", 0.5 * w).clamp(1.0, 100.0);
            b.joint = num("joint", 4.0);
            let len = n as f32 * bay;
            let q = b.put(Shape::Arch, Vec3::new(0.0, 0.5 * h, 0.0), Vec3::new(w, h, len));
            q.a = 0.72;
            q.b = ((h - 0.36 * w - 0.1 * h) / h).clamp(0.0, 0.9);
            // piers outside every bay line carry the thrust
            for i in 0..=n {
                let z = -0.5 * len + i as f32 * bay;
                for s in [-1.0f32, 1.0] {
                    b.put(Shape::Block, Vec3::new(s * 0.56 * w, 0.45 * h, z), Vec3::new(0.12 * w, 0.9 * h, 0.2 * bay));
                }
            }
        }
        "buttress" => {
            let (h, reach) = (num("height", 30.0).clamp(2.0, 400.0), num("reach", 14.0).clamp(1.0, 200.0));
            let t = num("thick", 0.1 * h).clamp(0.3, 40.0);
            b.joint = num("joint", 4.0);
            b.put(Shape::Block, Vec3::new(0.0, 0.5 * h, 0.0), Vec3::new(1.4 * t, h, t));
            // the flyer: from the pier's head up to the wall `reach` metres along +x
            let (p0, p1) = (Vec3::new(0.0, 0.82 * h, 0.0), Vec3::new(reach, 0.98 * h, 0.0));
            let dv = p1 - p0;
            let rot = b.r * Quat::from_rotation_z(dv.y.atan2(dv.x));
            let q = b.put(Shape::Block, (p0 + p1) * 0.5, Vec3::new(dv.length() + 0.5 * t, 0.5 * t, 0.7 * t));
            q.rot = rot;
            q.joint = 0.0;
        }
        o => return Err(format!("kind '{o}': {KINDS}")),
    }
    Ok(b.out)
}

/// `copies` more of the group, each moved by `step` from the one before, or turned `deg` about the upright
/// through `centre` (a radial array; with a step as well: a spiral).
pub(super) fn array(group: &[Piece], copies: usize, step: Vec3, radial: Option<(Vec3, f32)>) -> Vec<Piece> {
    let mut out = Vec::new();
    for i in 1..=copies {
        for q in group {
            let mut q = q.clone();
            match radial {
                Some((c, deg)) => {
                    let r = Quat::from_rotation_y((deg * i as f32).to_radians());
                    q.pos = c + r * (q.pos - c) + step * i as f32;
                    q.rot = r * q.rot;
                }
                None => q.pos += step * i as f32,
            }
            q.path = None;
            out.push(q);
        }
    }
    out
}

/// The group mirrored across the upright plane x = `at` (or z = `at`).
pub(super) fn mirror(group: &[Piece], across_x: bool, at: f32) -> Vec<Piece> {
    group
        .iter()
        .map(|q| {
            let mut q = q.clone();
            if across_x {
                q.pos.x = 2.0 * at - q.pos.x;
                q.rot = Quat::from_xyzw(q.rot.x, -q.rot.y, -q.rot.z, q.rot.w);
                for p in q.pts.iter_mut() {
                    p.x = -p.x;
                }
            } else {
                q.pos.z = 2.0 * at - q.pos.z;
                q.rot = Quat::from_xyzw(-q.rot.x, -q.rot.y, q.rot.z, q.rot.w);
                for p in q.pts.iter_mut() {
                    p.z = -p.z;
                }
            }
            q.path = None;
            q
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 300 m wall costs what is seen, not its size, and the rings of cell sizes leave no hole in its face.
    #[test]
    fn mega_wall_is_cheap_and_has_no_hole() {
        let wall = Piece { pos: Vec3::new(0.0, 50.0, 0.0), size: Vec3::new(300.0, 100.0, 12.0), ..Default::default() };
        let laid = prepare(&[wall]);
        // a person 24 m in front of the south face (z = 6)
        let focus = Vec3::new(-20.0, 1.7, 30.0);
        let t0 = std::time::Instant::now();
        let want = leaves(&laid, 0.125, 4.0, focus);
        let sk: Vec<(u8, Skin)> = want.iter().filter_map(|(l, k)| skin_chunk(&laid, *k, 0.125 * (1u32 << *l) as f32).map(|s| (*l, s))).collect();
        let ms = t0.elapsed().as_secs_f32() * 1000.0;
        let tris: usize = sk.iter().map(|s| s.1.idx.len() / 3).sum();
        let per: Vec<usize> = (0..5u8).map(|l| sk.iter().filter(|s| s.0 == l).count()).collect();
        // the same wall in 0.125 m cells everywhere: two triangles a cell of its surface
        let uniform = 2.0 * (300.0 * 100.0 + 300.0 * 12.0 + 100.0 * 12.0) / (0.125 * 0.125) * 2.0;
        eprintln!("mason mega wall 300 x 100 x 12 m: {} leaf chunks, {} hold surface (by level {per:?}), {tris} triangles ({:.1} M in 0.125 m cells everywhere), one core {ms:.0} ms", want.len(), sk.len(), uniform / 1e6);
        assert!((tris as f32) < uniform / 4.0, "the adaptive skin must cost a fraction of the uniform one: {tris} triangles");
        assert!(per[0] > 0 && per[3] > 0, "fine chunks near the focus and 1 m cells far away (2 m ones only past 384 m): {per:?}");
        // the south face, 240 m x 90 m round the focus: every 0.2 m square of it lies under a triangle
        let (x0, y0, cell, w, hgt) = (-140.0f32, 5.0f32, 0.2f32, 1200usize, 450usize);
        let mut cover = vec![false; w * hgt];
        let edge = |a: Vec3, b: Vec3, px: f32, py: f32| (b.x - a.x) * (py - a.y) - (b.y - a.y) * (px - a.x);
        for (_, s) in &sk {
            for t in s.idx.chunks(3) {
                let p: Vec<Vec3> = t.iter().map(|i| Vec3::from_array(s.pos[*i as usize])).collect();
                if p.iter().any(|q| (q.z - 6.0).abs() > 5e-3) {
                    continue;
                }
                let (lo, hi) = (p[0].min(p[1]).min(p[2]), p[0].max(p[1]).max(p[2]));
                let (ix0, ix1) = (((lo.x - x0) / cell).floor().max(0.0) as usize, (((hi.x - x0) / cell).ceil().max(0.0) as usize).min(w));
                let (iy0, iy1) = (((lo.y - y0) / cell).floor().max(0.0) as usize, (((hi.y - y0) / cell).ceil().max(0.0) as usize).min(hgt));
                for iy in iy0..iy1 {
                    for ix in ix0..ix1 {
                        let (px, py) = (x0 + (ix as f32 + 0.5) * cell, y0 + (iy as f32 + 0.5) * cell);
                        let (d0, d1, d2) = (edge(p[0], p[1], px, py), edge(p[1], p[2], px, py), edge(p[2], p[0], px, py));
                        if (d0 >= -1e-3 && d1 >= -1e-3 && d2 >= -1e-3) || (d0 <= 1e-3 && d1 <= 1e-3 && d2 <= 1e-3) {
                            cover[iy * w + ix] = true;
                        }
                    }
                }
            }
        }
        let holes: Vec<usize> = (0..w * hgt).filter(|i| !cover[*i]).collect();
        let at = holes.first().map(|i| (x0 + (i % w) as f32 * cell, y0 + (i / w) as f32 * cell));
        eprintln!("mason mega wall face: {} of {} squares of 0.2 m uncovered (first at {at:?})", holes.len(), w * hgt);
        assert!(holes.is_empty(), "holes between cell sizes: {} squares, first at {at:?}", holes.len());
    }

    /// Joints are V grooves in the piece's own surface, and the jointed distance is still a lower bound.
    #[test]
    fn joints_cut_grooves_and_the_field_stays_a_lower_bound() {
        let q = Piece { pos: Vec3::new(1.0, 6.0, -2.0), size: Vec3::new(24.0, 12.0, 6.0), round: 0.0, joint: 4.0, ..Default::default() };
        let w = joint_width(4.0);
        // courses 4 m high: joints at y = 4 and 8. On the south face (z = 1): a joint line is open air, the
        // groove is w deep, the middle of a block is untouched
        assert!(q.dist(Vec3::new(3.0, 4.0, 1.0)) > 0.3 * w, "a joint line is a groove");
        assert!(q.dist(Vec3::new(3.0, 4.0, 1.0 - w)).abs() < 1e-3, "the groove is {w} m deep");
        assert!(q.dist(Vec3::new(3.0, 6.0, 1.0)).abs() < 1e-4, "the middle of a block lies on the face");
        // the upright joints of the course above are shifted half a block: x = 1 in the middle course, x = 5 above
        assert!(q.dist(Vec3::new(1.0, 6.0, 1.0)) > 0.3 * w && q.dist(Vec3::new(1.0, 10.0, 1.0)).abs() < 1e-4);
        assert!(q.dist(Vec3::new(5.0, 10.0, 1.0)) > 0.3 * w && q.dist(Vec3::new(5.0, 6.0, 1.0)).abs() < 1e-4);
        // never steeper than 1 m a metre
        let mut rng = 12345u32;
        let mut rnd = || {
            rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
            (rng >> 8) as f32 / 16777216.0
        };
        let mut worst = 0.0f32;
        for _ in 0..20000 {
            let a = Vec3::new(1.0 + (rnd() - 0.5) * 26.0, 6.0 + (rnd() - 0.5) * 14.0, -2.0 + (rnd() - 0.5) * 8.0);
            let b = a + Vec3::new(rnd() - 0.5, rnd() - 0.5, rnd() - 0.5) * 0.4;
            worst = worst.max((q.dist(a) - q.dist(b)).abs() / a.distance(b).max(1e-4));
        }
        eprintln!("mason joints: steepest change of the jointed distance {worst:.4} m a metre");
        assert!(worst <= 1.001, "the jointed distance over-estimates: {worst}");
    }

    /// The megalithic pieces: a bridge spans its ends and reaches the ground, a gate holds a human door, an
    /// array and a mirror repeat a group.
    #[test]
    fn mega_pieces_and_arrays() {
        let v: Value = serde_json::from_str(r#"{"kind": "bridge", "from": [-75, 65, 0], "to": [75, 65, 0], "width": 16, "depth": 66, "colonnade": 14}"#).unwrap();
        let ps = make(&v).unwrap();
        let (lo, hi) = bounds(&ps).unwrap();
        eprintln!("mason mega bridge: {} pieces, bounds {lo} .. {hi}", ps.len());
        assert!(lo.x < -74.9 && hi.x > 74.9 && lo.y < 0.5 && hi.y > 65.0 + 13.0, "the bridge spans 150 m, stands on the ground 66 m down and carries its colonnade: {lo} .. {hi}");
        let top = field(&prepare(&ps), Vec3::new(10.0, 65.0, 3.0)).0;
        assert!(top.abs() < 0.02, "the deck's top is at the height asked: {top}");
        let v: Value = serde_json::from_str(r#"{"kind": "gate", "pos": [0, 0, 0], "width": 40, "height": 60, "depth": 12}"#).unwrap();
        let gate = make(&v).unwrap();
        let laid = prepare(&gate);
        assert!(gate.iter().any(|q| q.cut && (q.size.y - 2.2).abs() < 1e-3), "a human door is cut in the leaf");
        assert!(field(&laid, Vec3::new(0.0, 1.0, 0.0)).0 > 0.3, "the human door is a real passage");
        assert!(field(&laid, Vec3::new(0.0, 8.0, 0.0)).0 < -0.3 && field(&laid, Vec3::new(5.0, 1.0, 0.0)).0 < -0.3, "the leaf closes the rest of the opening");
        assert!(field(&laid, Vec3::new(0.0, 20.0, 5.0)).0 > 1.0, "in front of the leaf the giant opening is open");
        let more = array(&gate, 3, Vec3::new(50.0, 0.0, 0.0), None);
        assert!(more.len() == 3 * gate.len() && (more.last().unwrap().pos.x - gate.last().unwrap().pos.x - 150.0).abs() < 1e-3);
        let ring = array(&gate[..1], 5, Vec3::ZERO, Some((Vec3::new(0.0, 0.0, 100.0), 60.0)));
        assert!(ring.iter().all(|q| (Vec2::new(q.pos.x, q.pos.z - 100.0).length() - 100.0).abs() < 1e-2), "a radial array keeps its radius");
        let m = mirror(&ring[..1], true, 10.0);
        assert!((m[0].pos.x + ring[0].pos.x - 20.0).abs() < 1e-3 && (m[0].rot * Vec3::X).x * (ring[0].rot * Vec3::X).x <= 0.0 + 1.0);
        for k in ["colonnade", "stairs", "ziggurat", "plinth", "dome", "vault", "buttress"] {
            let v: Value = serde_json::from_str(&format!(r#"{{"kind": "{k}", "pos": [0, 0, 0], "from": [0, 0, 0], "to": [40, 20, 0]}}"#)).unwrap();
            let ps = make(&v).unwrap();
            let (lo, hi) = bounds(&ps).unwrap();
            eprintln!("mason mega {k}: {} pieces, {:.0} x {:.0} x {:.0} m", ps.len(), hi.x - lo.x, hi.y - lo.y, hi.z - lo.z);
            assert!(!ps.is_empty() && (hi - lo).max_element() > 9.0);
        }
    }

    /// The hero's body walks the human door of a turned gate standing on a deck (E_8: he was stopped at the leaf).
    #[test]
    fn a_body_walks_the_human_door_of_a_turned_gate() {
        for yaw in [0.0f32, 90.0] {
            let v: Value = serde_json::from_str(&format!(r#"{{"kind": "gate", "pos": [0, 0, 0], "yaw": {yaw}, "width": 40, "height": 60, "depth": 12, "joint": 5}}"#)).unwrap();
            let mut ps = make(&v).unwrap();
            ps.push(Piece { shape: Shape::Block, pos: Vec3::new(0.0, -1.0, 0.0), size: Vec3::new(80.0, 2.0, 80.0), ..Default::default() });
            let laid = prepare(&ps);
            let axis = Quat::from_rotation_y(yaw.to_radians()) * Vec3::Z;
            let mut first: Option<f32> = None;
            let mut t = -8.0f32;
            while t <= 8.0 {
                let feet = axis * t + Vec3::Y * 0.004;
                let near: Vec<Piece> = laid.iter().filter_map(|q| q.clipped(feet - Vec3::splat(4.0), feet + Vec3::splat(4.0), 0.5)).collect();
                if capsule_hits(&near, feet, 0.3, 1.8) && first.is_none() {
                    first = Some(t);
                    for i in 0..=5 {
                        let c = feet + Vec3::Y * (0.3 + 1.2 * i as f32 / 5.0);
                        eprintln!("mason door yaw {yaw}: t {t:.2} ball y {:.2} field {:.3} gap {:.3} (clipped {} of {})", c.y, field(&near, c).0, gap(&near, c, 0.3), near.len(), laid.len());
                    }
                }
                t += 0.05;
            }
            eprintln!("mason door yaw {yaw}: first hit along the door axis {first:?}");
            assert!(first.is_none(), "yaw {yaw}: the body is stopped in the door at {first:?}");
        }
    }
}
