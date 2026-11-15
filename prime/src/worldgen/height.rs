//! The heightfield recipes: the land's shape before erosion (rolling land, the great
//! mountain) and the droplet erosion. Everything here decides the eroded heights, so the
//! terrain cache's key hashes this file (worldgen.rs edits keep the cache).

use super::CELL;
use crate::biomes::{Land, Shape};
use crate::noise::*;

pub(super) fn base_height(x: f32, z: f32, size: f32, seed: u32, l: &Land) -> f32 {
    let wx = fbm2(x / 95.0, z / 95.0, 4, seed + 1) * l.warp;
    let wz = fbm2(x / 95.0 + 5.2, z / 95.0 + 1.3, 4, seed + 2) * l.warp;
    let (px, pz) = (x + wx, z + wz);
    let dx = (x - size * 0.5) / (size * 0.5);
    let dz = (z - size * 0.5) / (size * 0.5);
    let r = (dx * dx + dz * dz).sqrt() + fbm2(px / 70.0, pz / 70.0, 3, seed + 3) * 0.28;
    let rim = smoothstep(l.rim, 1.0, r);
    // broad regional relief: separate basins, uplands and ridges across a big map
    let region = fbm2(px / 420.0, pz / 420.0, 3, seed + 7) * l.region;
    let hills = fbm2(px / l.hill, pz / l.hill, 5, seed + 4) * l.hills;
    let ridge = ridged2(px / l.ridge, pz / l.ridge, 5, seed + 5);
    let inland = smoothstep(0.1, 0.6, fbm2(px / 260.0, pz / 260.0, 2, seed + 8) * 0.5 + 0.5);
    let mountains = (ridge.powf(1.25) * l.mountains + 8.0 * l.mountains / 36.0) * rim.max(inland * l.inland);
    let pn = fbm2(px / 52.0 + 9.0, pz / 52.0 - 4.0, 4, seed + 6);
    let plateau = (smoothstep(0.08, 0.13, pn) * 6.5 + smoothstep(0.30, 0.34, pn) * 7.5) * l.plateau;
    l.base + region + hills + mountains + plateau * (1.0 - rim * 0.6)
}

/// Ridged noise round a circle (no seam at the back): crests run outward along the radius,
/// wandering as they go. `a` = angle, `r` = radius share, `k` = the crests' frequency.
pub(super) fn ridged_round(a: f32, r: f32, k: f32, oct: u32, seed: u32) -> f32 {
    let (mut s, mut amp, mut f, mut n, mut prev) = (0.0, 1.0, 1.0, 0.0, 1.0);
    for i in 0..oct {
        let v = 1.0 - perlin3(a.cos() * k * f, a.sin() * k * f, r * 2.2 * f, seed.wrapping_add(i * 71)).abs() * 1.35;
        let v = v.clamp(0.0, 1.0);
        let v = v * v;
        s += v * amp * prev;
        prev = v;
        n += amp;
        amp *= 0.5;
        f *= 2.0;
    }
    s / n
}

/// The great mountain's centre (x, z) and foot radius (m).
pub(super) fn massif_frame(size: f32) -> (f32, f32, f32) {
    (size * 0.5, size * 0.45, size * 0.36)
}

/// How much a spot lies on the great mountain's coast side (0..1): the south-west, beyond the
/// foot, where the land runs down into the sea.
pub(super) fn coast_of(x: f32, z: f32, size: f32, seed: u32) -> f32 {
    let (cx, cz, foot) = massif_frame(size);
    let (dx, dz) = (x - cx, z - cz);
    // south-west: +z (south) and -x (west)
    let dir = (-dx * 0.7071 + dz * 0.7071) / (dx * dx + dz * dz).sqrt().max(1.0);
    let r = (dx * dx + dz * dz).sqrt() / foot;
    smoothstep(0.35, 0.8, dir + fbm2(x / 400.0, z / 400.0, 2, seed + 83) * 0.15) * smoothstep(0.95, 1.2, r)
}

/// Where a player starts on the great mountain: its one base area, on the south side.
pub fn massif_start(size: f32) -> (f32, f32) {
    let (cx, cz, foot) = massif_frame(size);
    (cx, cz + foot * 1.02)
}

/// The great mountain (`Shape::Massif`): one massif in the middle of the map, built for areas
/// going up it, round it and through it. Not a cone and not a mesa: a broad concave foot
/// steepening into a crown of several summits, warped into lobes and spurs; aretes and gullies
/// running down the flanks; benches (natural shelves for areas) with cliff bands between them,
/// in broken stretches; cirques (level-floored bowls under steep back walls) bitten into the
/// flanks; foothills round it, and one wide apron at its foot on the south side.
pub(super) fn massif_height(x: f32, z: f32, size: f32, seed: u32, l: &Land) -> f32 {
    use std::f32::consts::TAU;
    let top = l.mountains;
    let (cx, cz, foot_r) = massif_frame(size);
    // lobes and spurs: warp the plan
    let wx = fbm2(x / 760.0, z / 760.0, 3, seed + 61) * foot_r * 0.2;
    let wz = fbm2(x / 760.0 + 3.1, z / 760.0 - 1.7, 3, seed + 62) * foot_r * 0.2;
    let (dx, dz) = (x + wx - cx, z + wz - cz);
    let a = dz.atan2(dx);
    let lobe = 1.0 + 0.2 * fbm2(a.cos() * 1.4 + 7.0, a.sin() * 1.4, 3, seed + 63);
    let r = (dx * dx + dz * dz).sqrt() / (foot_r * lobe);
    let t = (1.0 - r).clamp(0.0, 1.0);
    // the body: concave foot, steep flanks, a broad crown with several summits
    let body = t * t * (3.0 - 2.0 * t);
    let crown = ridged2(x / 340.0, z / 340.0, 4, seed + 64) * smoothstep(0.55, 0.85, t) * (0.6 + 0.8 * smoothstep(0.8, 0.86, t));
    let mut h = top * (0.8 * body + 0.2 * crown);
    // shoulders: lower massifs leaning on the main one, each off centre at its own height, so
    // the silhouette has sub-peaks and saddles instead of a cone (x, z offsets and radius as
    // shares of the foot radius; height as a share of the summit)
    const SHOULDERS: [(f32, f32, f32, f32); 4] = [(0.42, -0.2, 0.5, 0.7), (-0.46, 0.02, 0.48, 0.62), (-0.22, -0.46, 0.44, 0.56), (0.3, 0.36, 0.36, 0.45)];
    for (i, (ox, oz, rr, hh)) in SHOULDERS.iter().enumerate() {
        let (sx, sz) = (cx + ox * foot_r, cz + oz * foot_r);
        let d = ((x + wx * 0.6 - sx).powi(2) + (z + wz * 0.6 - sz).powi(2)).sqrt() / (rr * foot_r);
        let ts = (1.0 - d).clamp(0.0, 1.0);
        if ts > 0.0 {
            let peak = ridged2(x / 260.0 + i as f32 * 7.3, z / 260.0, 4, seed + 74 + i as u32) * smoothstep(0.5, 1.0, ts);
            h = h.max(top * hh * (0.82 * ts * ts * (3.0 - 2.0 * ts) + 0.18 * peak));
        }
    }
    // aretes and gullies down the flanks
    let flank = t * (1.0 - t) * 4.0;
    let ar = ridged_round(a + fbm2(x / 300.0, z / 300.0, 2, seed + 65) * 0.25, r, 3.2, 3, seed + 66);
    h += (ar - 0.45) * top * 0.13 * flank;
    // benches: shelves with cliff bands between them, in broken stretches round the mountain
    let step = 145.0;
    let off = fbm2(x / 520.0, z / 520.0, 2, seed + 67) * 0.4;
    let k = h / step + off;
    let bench = (k.floor() + smoothstep(0.5, 0.92, k.fract()) - off) * step;
    let mask = smoothstep(-0.1, 0.25, fbm2(x / 610.0 + 11.0, z / 610.0, 2, seed + 68)) * smoothstep(0.05, 0.2, t) * (1.0 - smoothstep(0.85, 0.97, t));
    h += (bench - h) * mask * 0.85;
    // cirques: level floors under steep back walls, opening downhill
    for i in 0..9 {
        let ai = rnd(i, 1, 0, seed + 69) * TAU;
        let ti = 0.25 + 0.5 * rnd(i, 2, 0, seed + 69);
        let ri = (1.0 - ti) * foot_r;
        let (bx, bz) = (cx + ai.cos() * ri, cz + ai.sin() * ri);
        let br = 150.0 + 110.0 * rnd(i, 3, 0, seed + 69);
        let d = ((x - bx).powi(2) + (z - bz).powi(2)).sqrt() / br;
        if d < 1.8 {
            let floor = top * 0.8 * ti * ti * (3.0 - 2.0 * ti) - 10.0;
            h = h.min(floor.max(0.0) + top * 0.25 * d.powf(2.4));
        }
    }
    // the summit: a level shelf some 400 m across for the last area, cupped by the crown's
    // jagged peaks round its rim (they rise above it: a high basin, not a flattened top)
    let shelf = top * 0.86 + fbm2(x / 70.0, z / 70.0, 3, seed + 73) * 4.0;
    let sm = 1.0 - smoothstep(0.1, 0.15, r);
    h += (shelf - h) * sm;
    // the foothills round it (the mountain stands on them)
    let out = smoothstep(0.92, 1.25, r);
    let land = l.base + fbm2(x / 90.0, z / 90.0, 4, seed + 70) * l.hills + ridged2(x / 260.0, z / 260.0, 3, seed + 71) * l.region * out;
    h += land;
    // the coast: on the south-west the foothills run down under the sea
    h -= coast_of(x, z, size, seed) * (l.base + 25.0);
    // the one base area: a wide apron at the foot
    let (ax, az) = massif_start(size);
    let da = ((x - ax).powi(2) + (z - az).powi(2)).sqrt() / 280.0;
    let am = 1.0 - smoothstep(0.6, 1.0, da);
    h + (l.base + 2.0 + fbm2(x / 60.0, z / 60.0, 2, seed + 72) * 2.0 - h) * am
}

pub(super) struct Rng(pub(super) u64);
impl Rng {
    pub(super) fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 40) as f32) / 16_777_216.0
    }
}

pub(crate) fn erode(h: &mut [f32], flow: &mut [f32], dep: &mut [f32], n: usize, droplets: usize, seed: u32) {
    const INERTIA: f32 = 0.06;
    const CAPACITY: f32 = 4.0;
    const MIN_SLOPE: f32 = 0.01;
    const DEPOSIT: f32 = 0.3;
    const ERODE: f32 = 0.28;
    const EVAPORATE: f32 = 0.012;
    const GRAVITY: f32 = 0.3;
    const LIFE: usize = 70;
    const RADIUS: i32 = 2;
    let mut brush: Vec<(i32, i32, f32)> = Vec::new();
    for dy in -RADIUS..=RADIUS {
        for dx in -RADIUS..=RADIUS {
            let dist = ((dx * dx + dy * dy) as f32).sqrt();
            if dist < RADIUS as f32 + 0.5 {
                brush.push((dx, dy, RADIUS as f32 + 0.5 - dist));
            }
        }
    }
    let total: f32 = brush.iter().map(|b| b.2).sum();
    for b in &mut brush {
        b.2 /= total;
    }
    // the brush as rows of neighbouring cells (same order), for droplets clear of the border:
    // one slice per row instead of a bounds test per cell
    let mut rows: Vec<(isize, usize, usize)> = Vec::new(); // (offset of the row's first cell, first brush entry, cells)
    for (k, &(bx, by, _)) in brush.iter().enumerate() {
        match rows.last_mut() {
            Some(r) if brush[r.1].1 == by => r.2 += 1,
            _ => rows.push((by as isize * n as isize + bx as isize, k, 1)),
        }
    }
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15 ^ seed as u64);
    let sample = |h: &[f32], x: f32, y: f32| -> (f32, f32, f32) {
        let (cx, cy) = (x as usize, y as usize);
        let (u, v) = (x - cx as f32, y - cy as f32);
        let i = cy * n + cx;
        let (h00, h10, h01, h11) = (h[i], h[i + 1], h[i + n], h[i + n + 1]);
        let gx = (h10 - h00) * (1.0 - v) + (h11 - h01) * v;
        let gy = (h01 - h00) * (1.0 - u) + (h11 - h10) * u;
        (h00 * (1.0 - u) * (1.0 - v) + h10 * u * (1.0 - v) + h01 * (1.0 - u) * v + h11 * u * v, gx, gy)
    };
    for _ in 0..droplets {
        let mut x = rng.next() * (n - 2) as f32;
        let mut y = rng.next() * (n - 2) as f32;
        let (mut dx, mut dy) = (0.0f32, 0.0f32);
        let (mut speed, mut water, mut sed) = (1.0f32, 1.0f32, 0.0f32);
        for _ in 0..LIFE {
            let (cx, cy) = (x as usize, y as usize);
            let (u, v) = (x - cx as f32, y - cy as f32);
            let (hh, gx, gy) = sample(h, x, y);
            dx = dx * INERTIA - gx * (1.0 - INERTIA);
            dy = dy * INERTIA - gy * (1.0 - INERTIA);
            let len = (dx * dx + dy * dy).sqrt();
            if len < 1e-6 {
                break;
            }
            dx /= len;
            dy /= len;
            x += dx;
            y += dy;
            if x < 1.0 || y < 1.0 || x >= (n - 2) as f32 || y >= (n - 2) as f32 {
                break;
            }
            let i0 = cy * n + cx;
            flow[i0] += water;
            let (nh, _, _) = sample(h, x, y);
            let dh = nh - hh;
            let cap = (-dh).max(MIN_SLOPE) * speed * water * CAPACITY;
            if sed > cap || dh > 0.0 {
                let amt = if dh > 0.0 { dh.min(sed) } else { (sed - cap) * DEPOSIT };
                sed -= amt;
                for (o, wt) in [(0, (1.0 - u) * (1.0 - v)), (1, u * (1.0 - v)), (n, (1.0 - u) * v), (n + 1, u * v)] {
                    h[i0 + o] += amt * wt;
                    dep[i0 + o] += amt * wt;
                }
            } else {
                let amt = ((cap - sed) * ERODE).min(-dh);
                if cx >= RADIUS as usize && cy >= RADIUS as usize && cx + (RADIUS as usize) < n && cy + (RADIUS as usize) < n {
                    for &(off, k0, len) in &rows {
                        let j0 = (i0 as isize + off) as usize;
                        let ws = &brush[k0..k0 + len];
                        for ((hj, dj), &(_, _, bw)) in h[j0..j0 + len].iter_mut().zip(&mut dep[j0..j0 + len]).zip(ws) {
                            let take = (amt * bw).min(*hj);
                            *hj -= take;
                            *dj -= take * 0.5;
                            sed += take;
                        }
                    }
                } else {
                    for &(bx, by, bw) in &brush {
                        let (px, py) = (cx as i32 + bx, cy as i32 + by);
                        if px < 0 || py < 0 || px >= n as i32 || py >= n as i32 {
                            continue;
                        }
                        let j = py as usize * n + px as usize;
                        let take = (amt * bw).min(h[j]);
                        h[j] -= take;
                        dep[j] -= take * 0.5;
                        sed += take;
                    }
                }
            }
            speed = (speed * speed - dh * GRAVITY).max(0.0).sqrt();
            water *= 1.0 - EVAPORATE;
        }
    }
}

/// The land's heightfield (`n` x `n` cells), eroded and clamped: (heights, flow, deposit).
pub(super) fn erode_land(size: f32, height: f32, seed: u32, land: &Land, n: usize, t0: std::time::Instant) -> (Vec<f32>, Vec<f32>, Vec<f32>) {
    let max_h = height - 8.0;
    let mut h = vec![0.0f32; n * n];
    // rows in parallel (the great mountain's 4 km map is 16 M cells); same numbers either way
    let shape_at = |x: f32, z: f32| match land.shape {
        Shape::Rolling | Shape::Kit => base_height(x, z, size, seed, land),
        Shape::Massif => massif_height(x, z, size, seed, land),
    };
    let nt = std::thread::available_parallelism().map_or(4, |c| c.get()).clamp(1, 16);
    let per = n.div_ceil(nt);
    std::thread::scope(|sc| {
        for (t, rows) in h.chunks_mut(per * n).enumerate() {
            let shape_at = &shape_at;
            sc.spawn(move || {
                for (i, v) in rows.iter_mut().enumerate() {
                    let (x, z) = (i % n, t * per + i / n);
                    *v = shape_at(x as f32 * CELL, z as f32 * CELL).clamp(2.0, max_h);
                }
            });
        }
    });
    let t_fill = t0.elapsed().as_secs_f32();
    let mut flow = vec![0.0f32; n * n];
    let mut dep = vec![0.0f32; n * n];
    erode(&mut h, &mut flow, &mut dep, n, n * n / land.erode_div.max(1), seed);
    let t_erode = t0.elapsed().as_secs_f32();
    for v in &mut h {
        *v = v.clamp(1.0, max_h);
    }
    bevy::log::info!("gen stages: shape {t_fill:.2}s, erosion {:.2}s", t_erode - t_fill);
    (h, flow, dep)
}
