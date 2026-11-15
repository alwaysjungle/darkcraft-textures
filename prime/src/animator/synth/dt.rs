//! Exact squared Euclidean distance transform (Felzenszwalb and Huttenlocher 2012): two 1-D lower-envelope passes.
const INF: f64 = 1e20;

fn dt1(f: &[f64], d: &mut [f64], v: &mut [usize], z: &mut [f64]) {
    let n = f.len();
    if n == 0 {
        return;
    }
    let s_of = |q: usize, p: usize| ((f[q] + (q * q) as f64) - (f[p] + (p * p) as f64)) / (2.0 * q as f64 - 2.0 * p as f64);
    let mut k = 0usize;
    v[0] = 0;
    z[0] = f64::NEG_INFINITY;
    z[1] = f64::INFINITY;
    for q in 1..n {
        let mut s = s_of(q, v[k]);
        while s <= z[k] {
            k -= 1;
            s = s_of(q, v[k]);
        }
        k += 1;
        v[k] = q;
        z[k] = s;
        z[k + 1] = f64::INFINITY;
    }
    k = 0;
    for q in 0..n {
        while z[k + 1] < q as f64 {
            k += 1;
        }
        let dq = q as f64 - v[k] as f64;
        d[q] = dq * dq + f[v[k]];
    }
}

/// Per pixel: the squared distance to the nearest pixel where `feat` is nonzero (1e20 when there is none).
pub fn edt2(feat: &[u8], w: usize, h: usize) -> Vec<f64> {
    let mut f: Vec<f64> = feat.iter().map(|&x| if x != 0 { 0.0 } else { INF }).collect();
    let n = w.max(h);
    let (mut buf, mut out, mut v, mut z) = (vec![0.0; n], vec![0.0; n], vec![0usize; n], vec![0.0; n + 1]);
    for x in 0..w {
        for y in 0..h {
            buf[y] = f[y * w + x];
        }
        dt1(&buf[..h], &mut out[..h], &mut v, &mut z);
        for y in 0..h {
            f[y * w + x] = out[y];
        }
    }
    for y in 0..h {
        buf[..w].copy_from_slice(&f[y * w..y * w + w]);
        dt1(&buf[..w], &mut out[..w], &mut v, &mut z);
        f[y * w..y * w + w].copy_from_slice(&out[..w]);
    }
    f
}

/// Euclidean distance (not squared), capped at `cap`.
pub fn edt(feat: &[u8], w: usize, h: usize, cap: f64) -> Vec<f64> {
    edt2(feat, w, h).into_iter().map(|d| d.sqrt().min(cap)).collect()
}
