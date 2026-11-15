//! Noise toolkit: gradient (Perlin-style) noise, fBm, ridged, Voronoi.
//! `*_p` variants are periodic (tileable) for texture generation.

#[inline]
pub fn hash(x: i32, y: i32, z: i32, seed: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343)
        ^ (y as u32).wrapping_mul(0xd816_3841)
        ^ (z as u32).wrapping_mul(0xcb1a_b31f)
        ^ seed.wrapping_mul(0x9e37_79b9);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297a_2d39);
    h ^ (h >> 15)
}

#[inline]
pub fn rnd(x: i32, y: i32, z: i32, seed: u32) -> f32 {
    (hash(x, y, z, seed) & 0x00ff_ffff) as f32 / 16_777_215.0
}

#[inline]
fn fade(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn grad2(h: u32, x: f32, y: f32) -> f32 {
    match h & 7 {
        0 => x + y,
        1 => -x + y,
        2 => x - y,
        3 => -x - y,
        4 => x * 1.4142,
        5 => -x * 1.4142,
        6 => y * 1.4142,
        _ => -y * 1.4142,
    }
}

#[inline]
fn grad3(h: u32, x: f32, y: f32, z: f32) -> f32 {
    match h % 12 {
        0 => x + y,
        1 => -x + y,
        2 => x - y,
        3 => -x - y,
        4 => x + z,
        5 => -x + z,
        6 => x - z,
        7 => -x - z,
        8 => y + z,
        9 => -y + z,
        10 => y - z,
        _ => -y - z,
    }
}

/// 2D gradient noise in about [-1, 1]. `period` > 0 makes it tile every `period` units.
fn perlin2_impl(x: f32, y: f32, seed: u32, period: i32) -> f32 {
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    let (xf, yf) = (x - xi as f32, y - yi as f32);
    let w = |a: i32| if period > 0 { a.rem_euclid(period) } else { a };
    let h = |i: i32, j: i32| hash(w(xi + i), w(yi + j), 0, seed);
    let (u, v) = (fade(xf), fade(yf));
    let n00 = grad2(h(0, 0), xf, yf);
    let n10 = grad2(h(1, 0), xf - 1.0, yf);
    let n01 = grad2(h(0, 1), xf, yf - 1.0);
    let n11 = grad2(h(1, 1), xf - 1.0, yf - 1.0);
    lerp(lerp(n00, n10, u), lerp(n01, n11, u), v) * 0.72
}

pub fn perlin2(x: f32, y: f32, seed: u32) -> f32 {
    perlin2_impl(x, y, seed, 0)
}

pub fn perlin3(x: f32, y: f32, z: f32, seed: u32) -> f32 {
    let (xi, yi, zi) = (x.floor() as i32, y.floor() as i32, z.floor() as i32);
    let (xf, yf, zf) = (x - xi as f32, y - yi as f32, z - zi as f32);
    let (u, v, w) = (fade(xf), fade(yf), fade(zf));
    let g = |i: i32, j: i32, k: i32| grad3(hash(xi + i, yi + j, zi + k, seed), xf - i as f32, yf - j as f32, zf - k as f32);
    let x00 = lerp(g(0, 0, 0), g(1, 0, 0), u);
    let x10 = lerp(g(0, 1, 0), g(1, 1, 0), u);
    let x01 = lerp(g(0, 0, 1), g(1, 0, 1), u);
    let x11 = lerp(g(0, 1, 1), g(1, 1, 1), u);
    lerp(lerp(x00, x10, v), lerp(x01, x11, v), w) * 0.85
}

/// fBm of 2D gradient noise, about [-1, 1].
pub fn fbm2(x: f32, y: f32, oct: u32, seed: u32) -> f32 {
    let (mut s, mut a, mut f, mut n) = (0.0, 1.0, 1.0, 0.0);
    for i in 0..oct {
        s += perlin2(x * f + i as f32 * 17.3, y * f - i as f32 * 9.1, seed.wrapping_add(i * 101)) * a;
        n += a;
        a *= 0.5;
        f *= 2.0;
    }
    s / n
}

pub fn fbm3(x: f32, y: f32, z: f32, oct: u32, seed: u32) -> f32 {
    let (mut s, mut a, mut f, mut n) = (0.0, 1.0, 1.0, 0.0);
    for i in 0..oct {
        s += perlin3(x * f, y * f, z * f, seed.wrapping_add(i * 131)) * a;
        n += a;
        a *= 0.5;
        f *= 2.0;
    }
    s / n
}

/// Ridged multifractal, 0..1 (sharp crests).
pub fn ridged2(x: f32, y: f32, oct: u32, seed: u32) -> f32 {
    let (mut s, mut a, mut f, mut n, mut prev) = (0.0, 1.0, 1.0, 0.0, 1.0);
    for i in 0..oct {
        let r = 1.0 - perlin2(x * f, y * f, seed.wrapping_add(i * 71)).abs() * 1.35;
        let r = r.clamp(0.0, 1.0);
        let r = r * r;
        s += r * a * prev;
        prev = r;
        n += a;
        a *= 0.5;
        f *= 2.0;
    }
    s / n
}

/// Periodic fBm over [0,1)^2 with integer base frequency (tileable texture noise).
pub fn fbm_p(u: f32, v: f32, freq: i32, oct: u32, seed: u32) -> f32 {
    let (mut s, mut a, mut n) = (0.0, 1.0, 0.0);
    let mut f = freq;
    for i in 0..oct {
        s += perlin2_impl(u * f as f32, v * f as f32, seed.wrapping_add(i * 57), f) * a;
        n += a;
        a *= 0.5;
        f *= 2;
    }
    s / n
}

#[derive(Clone, Copy, Debug)]
pub struct Cell {
    pub f1: f32,
    pub f2: f32,
    pub id: u32,
    /// offset from the sample to the nearest feature point
    pub dx: f32,
    pub dy: f32,
}

fn voronoi2_impl(x: f32, y: f32, jitter: f32, seed: u32, period: i32) -> Cell {
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    let w = |a: i32| if period > 0 { a.rem_euclid(period) } else { a };
    let mut c = Cell { f1: 9.0, f2: 9.0, id: 0, dx: 0.0, dy: 0.0 };
    for j in -1..=1 {
        for i in -1..=1 {
            let (cx, cy) = (xi + i, yi + j);
            let h = hash(w(cx), w(cy), 0, seed);
            let px = cx as f32 + 0.5 + (((h & 0xffff) as f32 / 65535.0) - 0.5) * jitter;
            let py = cy as f32 + 0.5 + (((h >> 16) as f32 / 65535.0) - 0.5) * jitter;
            let (dx, dy) = (px - x, py - y);
            let d = (dx * dx + dy * dy).sqrt();
            if d < c.f1 {
                c.f2 = c.f1;
                c.f1 = d;
                c.id = hash(w(cx), w(cy), 1, seed);
                c.dx = dx;
                c.dy = dy;
            } else if d < c.f2 {
                c.f2 = d;
            }
        }
    }
    c
}

pub fn voronoi2(x: f32, y: f32, jitter: f32, seed: u32) -> Cell {
    voronoi2_impl(x, y, jitter, seed, 0)
}

/// Tileable Voronoi over [0,1)^2 with `freq` cells per side.
pub fn voronoi_p(u: f32, v: f32, freq: i32, jitter: f32, seed: u32) -> Cell {
    voronoi2_impl(u * freq as f32, v * freq as f32, jitter, seed, freq)
}

/// 3D Voronoi: (f1, f2, nearest cell id).
pub fn voronoi3(x: f32, y: f32, z: f32, jitter: f32, seed: u32) -> (f32, f32, u32) {
    let (xi, yi, zi) = (x.floor() as i32, y.floor() as i32, z.floor() as i32);
    let (mut f1, mut f2, mut id) = (9.0f32, 9.0f32, 0u32);
    for k in -1..=1 {
        for j in -1..=1 {
            for i in -1..=1 {
                let (cx, cy, cz) = (xi + i, yi + j, zi + k);
                let h = hash(cx, cy, cz, seed);
                let px = cx as f32 + 0.5 + (((h & 0x3ff) as f32 / 1023.0) - 0.5) * jitter;
                let py = cy as f32 + 0.5 + ((((h >> 10) & 0x3ff) as f32 / 1023.0) - 0.5) * jitter;
                let pz = cz as f32 + 0.5 + ((((h >> 20) & 0x3ff) as f32 / 1023.0) - 0.5) * jitter;
                let d = ((px - x).powi(2) + (py - y).powi(2) + (pz - z).powi(2)).sqrt();
                if d < f1 {
                    f2 = f1;
                    f1 = d;
                    id = h;
                } else if d < f2 {
                    f2 = d;
                }
            }
        }
    }
    (f1, f2, id)
}
