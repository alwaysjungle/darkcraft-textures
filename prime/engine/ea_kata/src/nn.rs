//! A small network library in f32, for the phase network (`phase`) and any small learning job.
//!
//! PUBLIC ITEMS (the API card)
//! - `Net`: the general network. Dense layers (sizes like `[in, h1, h2, out]`), ELU between layers, a straight
//!   (linear) output. It holds 1 or 4 "control sets" of weights. With 1 set it is a plain network; with 4 the
//!   weights used for a sample are the Catmull-Rom blend of the four by the sample's phase in 0..1, cyclic
//!   (Holden et al. 2017, "Phase-Functioned Neural Networks"). It also holds the input and output
//!   normalisation (`Norm`): callers always feed and read RAW values.
//!   - `Net::new(sizes, sets, seed)`, `n_in()`, `n_out()`, `sizes()`, `sets()`, `params()`, `params_mut()`
//!   - `run(&[f64], phase) -> Result<Vec<f64>>` (one sample, f64 boundary), `forward(&[f32], phase, &mut [f32])`,
//!     `forward_batch(x_rows, phases, y_rows)`, `forward_with(&mut Scratch, ..)` (no allocation; `scratch()`)
//!   - `loss(&Dataset)` = mean square error on NORMALISED outputs; `raw_mse(&Dataset)` = the same on raw values
//!   - `loss_and_grad(&Dataset) -> (loss, gradient)`: the gradient for every parameter of all control sets,
//!     laid out like `params()`
//!   - `save(path)`, `Net::load(path)`, `Net::load_expect(path, sets, sizes)` (refuses another shape)
//! - `PfNet`: a `Net` with 4 control sets and three layers. `PfNet::new(n_in, [h1, h2], n_out, seed)`,
//!   `PfNet::load(path)`, `PfNet::load_as(path, n_in, [h1, h2], n_out)`. Derefs to `Net`.
//! - `Mlp`: a `Net` with 1 control set and any number of layers. `Mlp::new(&sizes, seed)`, `Mlp::load(path)`,
//!   `Mlp::load_as(path, &sizes)`. Derefs to `Net`.
//! - `Dataset { n_in, n_out, x, y, phase }`: rows stored flat (row r of x is `x[r*n_in..(r+1)*n_in]`), one
//!   phase per row (may be left empty for an `Mlp`: then every phase is 0). `Dataset::new`, `push(&[f64],
//!   &[f64], phase)`, `push_f32`, `len()`.
//! - `Norm { in_mean, in_spread, out_mean, out_spread, fitted }`, `Norm::fit(&Dataset)`. `train` fits it from the
//!   data the first time a net is trained (when `fitted` is false) and keeps it after that.
//! - `TrainCfg { epochs, batch, lr, decay, threads, seed, dropout, chunks }` (`Default`), `TrainLog { epoch_loss,
//!   steps, samples }`, `train(&mut net, &Dataset, TrainCfg) -> Result<TrainLog>`.
//! - `Adam`: the optimiser `train` uses (`Adam::new(n, lr)`, `step(params, grad)`).
//! - `phase_weights(phase) -> [f32; 4]`: how much each of the four control sets counts at a phase.
//!
//! DETERMINISM. `train` shuffles with `geom::Rng(seed)`, cuts each mini-batch into `chunks` fixed pieces (NOT
//! one per thread), lets the threads work the pieces, and sums the pieces' gradients in piece order. The thread
//! count therefore never changes a single bit of the result. Dropout masks are seeded per sample from the seed
//! and the sample's place in training, so they do not depend on threads either.
use crate::geom::Rng;
use std::ops::{Deref, DerefMut};
use std::path::Path;

const MAGIC: &[u8; 8] = b"KATANN1\0";

// ---------------------------------------------------------------------------------------------------------
// tight loops

/// Dot product with eight running sums, so the compiler can use vector instructions (the order is fixed, so
/// the result is the same on every run).
#[inline]
fn dot(a: &[f32], b: &[f32]) -> f32 {
    let n = a.len().min(b.len());
    let (a, b) = (&a[..n], &b[..n]);
    let mut acc = [0f32; 8];
    let ca = a.chunks_exact(8);
    let cb = b.chunks_exact(8);
    let (ra, rb) = (ca.remainder(), cb.remainder());
    for (x, y) in ca.zip(cb) {
        for i in 0..8 {
            acc[i] += x[i] * y[i];
        }
    }
    let mut s = ((acc[0] + acc[4]) + (acc[1] + acc[5])) + ((acc[2] + acc[6]) + (acc[3] + acc[7]));
    for (x, y) in ra.iter().zip(rb) {
        s += x * y;
    }
    s
}

/// y += a * x
#[inline]
fn axpy(y: &mut [f32], a: f32, x: &[f32]) {
    for (yi, xi) in y.iter_mut().zip(x) {
        *yi += a * xi;
    }
}

#[inline]
fn elu(z: f32) -> f32 {
    if z > 0.0 { z } else { z.exp() - 1.0 }
}

/// How much each of the four control sets counts at `phase` (cyclic, any real number is wrapped into 0..1).
/// Catmull-Rom over the four sets placed at phases 0, 0.25, 0.5, 0.75; the four numbers add up to 1.
pub fn phase_weights(phase: f32) -> [f32; 4] {
    let p = if phase.is_finite() { phase - phase.floor() } else { 0.0 };
    let t = p * 4.0;
    let i = (t.floor() as usize).min(3);
    let mu = t - i as f32;
    let (m2, m3) = (mu * mu, mu * mu * mu);
    let c = [
        -0.5 * mu + m2 - 0.5 * m3,
        1.0 - 2.5 * m2 + 1.5 * m3,
        0.5 * mu + 2.0 * m2 - 1.5 * m3,
        -0.5 * m2 + 0.5 * m3,
    ];
    let k = [(i + 3) % 4, i, (i + 1) % 4, (i + 2) % 4];
    let mut w = [0f32; 4];
    for j in 0..4 {
        w[k[j]] += c[j];
    }
    w
}

// ---------------------------------------------------------------------------------------------------------
// data

/// Training rows: inputs, outputs and one phase per row, stored flat (row r of `x` is `x[r*n_in..(r+1)*n_in]`)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dataset {
    pub n_in: usize,
    pub n_out: usize,
    pub x: Vec<f32>,
    pub y: Vec<f32>,
    /// One per row, or empty (every phase 0, for an `Mlp`)
    pub phase: Vec<f32>,
}

impl Dataset {
    pub fn new(n_in: usize, n_out: usize) -> Dataset {
        Dataset { n_in, n_out, ..Default::default() }
    }

    /// The number of rows
    pub fn len(&self) -> usize {
        if self.n_in == 0 { 0 } else { self.x.len() / self.n_in }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Add one row (raw values)
    pub fn push(&mut self, x: &[f64], y: &[f64], phase: f64) -> Result<(), String> {
        let xf: Vec<f32> = x.iter().map(|&v| v as f32).collect();
        let yf: Vec<f32> = y.iter().map(|&v| v as f32).collect();
        self.push_f32(&xf, &yf, phase as f32)
    }

    pub fn push_f32(&mut self, x: &[f32], y: &[f32], phase: f32) -> Result<(), String> {
        if x.len() != self.n_in || y.len() != self.n_out {
            return Err(format!(
                "a row needs {} inputs and {} outputs, it has {} and {}",
                self.n_in,
                self.n_out,
                x.len(),
                y.len()
            ));
        }
        if !x.iter().chain(y).all(|v| v.is_finite()) || !phase.is_finite() {
            return Err("a row holds a number that is not finite (NaN or infinity); leave the row out".into());
        }
        if self.phase.len() != self.len() {
            return Err("the phase list does not match the rows; give every row a phase or none".into());
        }
        self.x.extend_from_slice(x);
        self.y.extend_from_slice(y);
        self.phase.push(phase);
        Ok(())
    }

    fn check(&self, net: &Net) -> Result<(), String> {
        if self.n_in != net.n_in() || self.n_out != net.n_out() {
            return Err(format!(
                "the data has {} inputs and {} outputs but the network takes {} and gives {}",
                self.n_in,
                self.n_out,
                net.n_in(),
                net.n_out()
            ));
        }
        let n = self.len();
        if n == 0 {
            return Err("the data has no rows".into());
        }
        if self.x.len() != n * self.n_in || self.y.len() != n * self.n_out {
            return Err("the data's x and y do not hold the same number of whole rows".into());
        }
        if !self.phase.is_empty() && self.phase.len() != n {
            return Err(format!("the data has {} rows but {} phases; give one phase per row or none", n, self.phase.len()));
        }
        Ok(())
    }

    fn phase_of(&self, r: usize) -> f32 {
        if self.phase.is_empty() { 0.0 } else { self.phase[r] }
    }
}

/// Input and output normalisation: a network sees (raw - mean) / spread and its output is turned back the same way
#[derive(Clone, Debug, PartialEq)]
pub struct Norm {
    pub in_mean: Vec<f32>,
    pub in_spread: Vec<f32>,
    pub out_mean: Vec<f32>,
    pub out_spread: Vec<f32>,
    /// false until fitted from data (then every mean is 0 and every spread 1)
    pub fitted: bool,
}

impl Norm {
    pub fn identity(n_in: usize, n_out: usize) -> Norm {
        Norm {
            in_mean: vec![0.0; n_in],
            in_spread: vec![1.0; n_in],
            out_mean: vec![0.0; n_out],
            out_spread: vec![1.0; n_out],
            fitted: false,
        }
    }

    /// Mean and spread (standard deviation) of every column. A spread is never below 1e-5 + 1e-4 * |mean|, so a
    /// column that never changes does not blow up.
    pub fn fit(data: &Dataset) -> Norm {
        let n = data.len().max(1);
        let col = |v: &[f32], w: usize| -> (Vec<f32>, Vec<f32>) {
            let mut mean = vec![0f64; w];
            for r in 0..n.min(v.len() / w.max(1)) {
                for c in 0..w {
                    mean[c] += v[r * w + c] as f64;
                }
            }
            mean.iter_mut().for_each(|m| *m /= n as f64);
            let mut var = vec![0f64; w];
            for r in 0..n.min(v.len() / w.max(1)) {
                for c in 0..w {
                    let d = v[r * w + c] as f64 - mean[c];
                    var[c] += d * d;
                }
            }
            let spread = var
                .iter()
                .zip(&mean)
                .map(|(s, m)| ((s / n as f64).sqrt()).max(1e-5 + 1e-4 * m.abs()) as f32)
                .collect();
            (mean.iter().map(|&m| m as f32).collect(), spread)
        };
        let (in_mean, in_spread) = col(&data.x, data.n_in);
        let (out_mean, out_spread) = col(&data.y, data.n_out);
        Norm { in_mean, in_spread, out_mean, out_spread, fitted: true }
    }
}

// ---------------------------------------------------------------------------------------------------------
// the network

/// A dense network with 1 control set (plain) or 4 (phase-blended). See the module header.
#[derive(Clone, Debug, PartialEq)]
pub struct Net {
    sizes: Vec<usize>,
    sets: usize,
    /// For layer l: set 0's weights (out x in, row by row) then its biases, then set 1's, ...
    params: Vec<f32>,
    /// Where layer l's set 0 starts in `params`
    base: Vec<usize>,
    pub norm: Norm,
}

/// Working memory for one sample at a time; make one with `Net::scratch` and reuse it
#[derive(Clone, Debug)]
pub struct Scratch {
    /// blended weights and biases per layer (4 sets only)
    wb: Vec<Vec<f32>>,
    /// activations before dropout, act[0] = normalised input, act[L] = normalised output
    act: Vec<Vec<f32>>,
    /// each layer's input after dropout
    inp: Vec<Vec<f32>>,
    /// dropout factors (0 or 1/keep) per layer input
    mask: Vec<Vec<f32>>,
    /// error signal at each layer's output
    dz: Vec<Vec<f32>>,
    dropping: bool,
}

impl Net {
    /// A new network with layer sizes `sizes` (at least input and output) and `sets` control sets (1 or 4).
    /// Weights start uniform in +-sqrt(6 / (in + out)), every set drawn on its own; biases start at 0.
    pub fn new(sizes: &[usize], sets: usize, seed: u64) -> Result<Net, String> {
        if sizes.len() < 2 {
            return Err("a network needs at least two sizes: inputs and outputs".into());
        }
        if sizes.iter().any(|&s| s == 0 || s > 1 << 20) {
            return Err(format!("every layer size must be 1 to {}; got {:?}", 1 << 20, sizes));
        }
        if sets != 1 && sets != 4 {
            return Err(format!("a network has 1 control set (plain) or 4 (phase-blended), not {sets}"));
        }
        let mut base = Vec::new();
        let mut total = 0usize;
        for l in 0..sizes.len() - 1 {
            base.push(total);
            total += sets * (sizes[l] * sizes[l + 1] + sizes[l + 1]);
        }
        if total > 1 << 28 {
            return Err(format!("{total} weights is too many for this small network library"));
        }
        let mut params = vec![0f32; total];
        let mut rng = Rng::new(seed);
        for l in 0..sizes.len() - 1 {
            let (ni, no) = (sizes[l], sizes[l + 1]);
            let bound = (6.0 / (ni + no) as f64).sqrt();
            for k in 0..sets {
                let o = base[l] + k * (ni * no + no);
                for p in &mut params[o..o + ni * no] {
                    *p = rng.range(-bound, bound) as f32;
                }
            }
        }
        let norm = Norm::identity(sizes[0], sizes[sizes.len() - 1]);
        Ok(Net { sizes: sizes.to_vec(), sets, params, base, norm })
    }

    pub fn n_in(&self) -> usize {
        self.sizes[0]
    }

    pub fn n_out(&self) -> usize {
        self.sizes[self.sizes.len() - 1]
    }

    pub fn sizes(&self) -> &[usize] {
        &self.sizes
    }

    pub fn sets(&self) -> usize {
        self.sets
    }

    pub fn params(&self) -> &[f32] {
        &self.params
    }

    pub fn params_mut(&mut self) -> &mut [f32] {
        &mut self.params
    }

    fn layers(&self) -> usize {
        self.sizes.len() - 1
    }

    fn set_len(&self, l: usize) -> usize {
        self.sizes[l] * self.sizes[l + 1] + self.sizes[l + 1]
    }

    fn coef(&self, phase: f32) -> [f32; 4] {
        if self.sets == 1 { [1.0, 0.0, 0.0, 0.0] } else { phase_weights(phase) }
    }

    /// Working memory for `forward_with`
    pub fn scratch(&self) -> Scratch {
        let ls = self.layers();
        Scratch {
            wb: (0..ls).map(|l| if self.sets > 1 { vec![0.0; self.set_len(l)] } else { Vec::new() }).collect(),
            act: self.sizes.iter().map(|&s| vec![0.0; s]).collect(),
            inp: (0..ls).map(|l| vec![0.0; self.sizes[l]]).collect(),
            mask: (0..ls).map(|l| vec![1.0; self.sizes[l]]).collect(),
            dz: (0..ls).map(|l| vec![0.0; self.sizes[l + 1]]).collect(),
            dropping: false,
        }
    }

    /// Forward pass on `w.act[0]` (already normalised); the normalised output lands in `w.act[L]`.
    /// With `drop = Some((rng, keep))` each layer's input is masked (kept with chance `keep`, scaled 1/keep).
    fn fwd(&self, w: &mut Scratch, coef: &[f32; 4], mut drop: Option<(&mut Rng, f32)>) {
        let ls = self.layers();
        w.dropping = drop.is_some();
        for l in 0..ls {
            let (ni, no) = (self.sizes[l], self.sizes[l + 1]);
            let sl = self.set_len(l);
            if self.sets > 1 {
                let p = &self.params[self.base[l]..self.base[l] + 4 * sl];
                let (p0, r) = p.split_at(sl);
                let (p1, r) = r.split_at(sl);
                let (p2, p3) = r.split_at(sl);
                let [c0, c1, c2, c3] = *coef;
                for ((((o, a), b), c), d) in w.wb[l].iter_mut().zip(p0).zip(p1).zip(p2).zip(p3) {
                    *o = c0 * a + c1 * b + c2 * c + c3 * d;
                }
            }
            match drop.as_mut() {
                Some((rng, keep)) => {
                    let s = 1.0 / *keep;
                    for ((d, m), &a) in w.inp[l].iter_mut().zip(w.mask[l].iter_mut()).zip(&w.act[l]) {
                        *m = if (rng.unit() as f32) < *keep { s } else { 0.0 };
                        *d = a * *m;
                    }
                }
                None => w.inp[l].copy_from_slice(&w.act[l]),
            }
            let wl: &[f32] = if self.sets > 1 { &w.wb[l] } else { &self.params[self.base[l]..self.base[l] + sl] };
            let (wm, bm) = wl.split_at(ni * no);
            let x = &w.inp[l];
            let out = &mut w.act[l + 1];
            for (o, (y, row)) in out.iter_mut().zip(wm.chunks_exact(ni)).enumerate() {
                *y = bm[o] + dot(row, x);
            }
            if l + 1 < ls {
                out.iter_mut().for_each(|v| *v = elu(*v));
            }
        }
    }

    /// Backward pass after `fwd`: adds the gradient of scale * sum((out - y)^2) for all control sets into
    /// `grad` (laid out like `params`) and returns the unscaled sum of squares.
    fn bwd(&self, w: &mut Scratch, coef: &[f32; 4], y: &[f32], scale: f32, grad: &mut [f32]) -> f64 {
        let ls = self.layers();
        let mut loss = 0f64;
        {
            let yh = &w.act[ls];
            let d = &mut w.dz[ls - 1];
            for ((di, &h), &t) in d.iter_mut().zip(yh).zip(y) {
                let e = h - t;
                loss += (e as f64) * (e as f64);
                *di = 2.0 * scale * e;
            }
        }
        for l in (0..ls).rev() {
            let (ni, no) = (self.sizes[l], self.sizes[l + 1]);
            let sl = self.set_len(l);
            let (lo, hi) = w.dz.split_at_mut(l);
            let dz = &hi[0];
            let x = &w.inp[l];
            for k in 0..self.sets {
                let c = coef[k];
                if c == 0.0 {
                    continue;
                }
                let off = self.base[l] + k * sl;
                let (gw, gb) = grad[off..off + sl].split_at_mut(ni * no);
                for ((g, row), &d) in gb.iter_mut().zip(gw.chunks_exact_mut(ni)).zip(dz.iter()) {
                    let s = c * d;
                    *g += s;
                    axpy(row, s, x);
                }
            }
            if l > 0 {
                let wl: &[f32] = if self.sets > 1 { &w.wb[l] } else { &self.params[self.base[l]..self.base[l] + sl] };
                let wm = &wl[..ni * no];
                let dp = &mut lo[l - 1];
                dp.fill(0.0);
                for (row, &d) in wm.chunks_exact(ni).zip(dz.iter()) {
                    axpy(dp, d, row);
                }
                if w.dropping {
                    for (v, m) in dp.iter_mut().zip(&w.mask[l]) {
                        *v *= m;
                    }
                }
                // ELU slope: 1 above zero, exp(z) = a + 1 below
                for (v, &a) in dp.iter_mut().zip(&w.act[l]) {
                    if a <= 0.0 {
                        *v *= a + 1.0;
                    }
                }
            }
        }
        loss
    }

    fn load_input(&self, w: &mut Scratch, x: &[f32]) {
        for (((d, &v), m), s) in w.act[0].iter_mut().zip(x).zip(&self.norm.in_mean).zip(&self.norm.in_spread) {
            *d = (v - m) / s;
        }
    }

    /// One sample, raw in and raw out, using `w` as working memory (no allocation)
    pub fn forward_with(&self, w: &mut Scratch, x: &[f32], phase: f32, y: &mut [f32]) -> Result<(), String> {
        if x.len() != self.n_in() || y.len() != self.n_out() {
            return Err(format!(
                "the network takes {} inputs and gives {} outputs; got room for {} and {}",
                self.n_in(),
                self.n_out(),
                x.len(),
                y.len()
            ));
        }
        if w.act.len() != self.sizes.len() || w.act.iter().zip(&self.sizes).any(|(a, &s)| a.len() != s) {
            return Err("this working memory belongs to a network of another shape; make one with net.scratch()".into());
        }
        let coef = self.coef(phase);
        self.load_input(w, x);
        self.fwd(w, &coef, None);
        let out = &w.act[self.layers()];
        for (((d, &v), m), s) in y.iter_mut().zip(out).zip(&self.norm.out_mean).zip(&self.norm.out_spread) {
            *d = v * s + m;
        }
        Ok(())
    }

    /// One sample, raw in and raw out
    pub fn forward(&self, x: &[f32], phase: f32, y: &mut [f32]) -> Result<(), String> {
        let mut w = self.scratch();
        self.forward_with(&mut w, x, phase, y)
    }

    /// Many samples: `x` holds whole input rows, `phases` one per row (or is empty: all 0), `y` whole output rows
    pub fn forward_batch(&self, x: &[f32], phases: &[f32], y: &mut [f32]) -> Result<(), String> {
        let (ni, no) = (self.n_in(), self.n_out());
        let n = x.len() / ni;
        if x.len() != n * ni || y.len() != n * no || (!phases.is_empty() && phases.len() != n) {
            return Err(format!(
                "a batch needs whole rows: {} inputs and {} outputs per row and one phase per row (or none)",
                ni, no
            ));
        }
        let mut w = self.scratch();
        for r in 0..n {
            let ph = if phases.is_empty() { 0.0 } else { phases[r] };
            self.forward_with(&mut w, &x[r * ni..(r + 1) * ni], ph, &mut y[r * no..(r + 1) * no])?;
        }
        Ok(())
    }

    /// One sample at the f64 boundary
    pub fn run(&self, x: &[f64], phase: f64) -> Result<Vec<f64>, String> {
        if !phase.is_finite() || !x.iter().all(|v| v.is_finite()) {
            return Err("the input or the phase is not a finite number".into());
        }
        let xf: Vec<f32> = x.iter().map(|&v| v as f32).collect();
        let mut y = vec![0f32; self.n_out()];
        self.forward(&xf, phase as f32, &mut y)?;
        Ok(y.iter().map(|&v| v as f64).collect())
    }

    /// The training loss over the data: mean square error on NORMALISED outputs (no dropout)
    pub fn loss(&self, data: &Dataset) -> Result<f64, String> {
        data.check(self)?;
        let mut w = self.scratch();
        let mut sum = 0f64;
        let no = self.n_out();
        for r in 0..data.len() {
            self.load_input(&mut w, &data.x[r * self.n_in()..(r + 1) * self.n_in()]);
            self.fwd(&mut w, &self.coef(data.phase_of(r)), None);
            let out = &w.act[self.layers()];
            for c in 0..no {
                let t = (data.y[r * no + c] - self.norm.out_mean[c]) / self.norm.out_spread[c];
                let e = (out[c] - t) as f64;
                sum += e * e;
            }
        }
        Ok(sum / (data.len() * no) as f64)
    }

    /// Mean square error on RAW outputs
    pub fn raw_mse(&self, data: &Dataset) -> Result<f64, String> {
        data.check(self)?;
        let (ni, no) = (self.n_in(), self.n_out());
        let mut w = self.scratch();
        let mut y = vec![0f32; no];
        let mut sum = 0f64;
        for r in 0..data.len() {
            self.forward_with(&mut w, &data.x[r * ni..(r + 1) * ni], data.phase_of(r), &mut y)?;
            for c in 0..no {
                let e = (y[c] - data.y[r * no + c]) as f64;
                sum += e * e;
            }
        }
        Ok(sum / (data.len() * no) as f64)
    }

    /// The normalised loss (as `loss`) and its gradient for every parameter of every control set
    pub fn loss_and_grad(&self, data: &Dataset) -> Result<(f64, Vec<f32>), String> {
        data.check(self)?;
        let (ni, no) = (self.n_in(), self.n_out());
        let n = data.len();
        let mut grad = vec![0f32; self.params.len()];
        let mut w = self.scratch();
        let mut t = vec![0f32; no];
        let scale = 1.0 / (n * no) as f32;
        let mut sum = 0f64;
        for r in 0..n {
            self.load_input(&mut w, &data.x[r * ni..(r + 1) * ni]);
            for c in 0..no {
                t[c] = (data.y[r * no + c] - self.norm.out_mean[c]) / self.norm.out_spread[c];
            }
            let coef = self.coef(data.phase_of(r));
            self.fwd(&mut w, &coef, None);
            sum += self.bwd(&mut w, &coef, &t, scale, &mut grad);
        }
        Ok((sum / (n * no) as f64, grad))
    }

    // ----- save and load

    /// Write the network to one little-endian binary file: a magic header, the shape, the normalisation, the
    /// weights and a check sum.
    pub fn save(&self, path: impl AsRef<Path>) -> Result<(), String> {
        let mut b: Vec<u8> = Vec::with_capacity(64 + 4 * self.params.len());
        b.extend_from_slice(MAGIC);
        b.extend_from_slice(&(self.sets as u32).to_le_bytes());
        b.extend_from_slice(&(self.sizes.len() as u32).to_le_bytes());
        for &s in &self.sizes {
            b.extend_from_slice(&(s as u32).to_le_bytes());
        }
        b.push(self.norm.fitted as u8);
        for v in [&self.norm.in_mean, &self.norm.in_spread, &self.norm.out_mean, &self.norm.out_spread] {
            for x in v.iter() {
                b.extend_from_slice(&x.to_le_bytes());
            }
        }
        b.extend_from_slice(&(self.params.len() as u64).to_le_bytes());
        for x in &self.params {
            b.extend_from_slice(&x.to_le_bytes());
        }
        let h = fnv(&b);
        b.extend_from_slice(&h.to_le_bytes());
        std::fs::write(path.as_ref(), &b)
            .map_err(|e| format!("could not write the network to {}: {e}", path.as_ref().display()))
    }

    /// Read a network written by `save` (any shape)
    pub fn load(path: impl AsRef<Path>) -> Result<Net, String> {
        let p = path.as_ref();
        let b = std::fs::read(p).map_err(|e| format!("could not read the network file {}: {e}", p.display()))?;
        Net::from_bytes(&b).map_err(|e| format!("{}: {e}", p.display()))
    }

    /// Read a network and refuse it unless it has exactly `sets` control sets and these layer sizes
    pub fn load_expect(path: impl AsRef<Path>, sets: usize, sizes: &[usize]) -> Result<Net, String> {
        let n = Net::load(path.as_ref())?;
        if n.sets != sets || n.sizes != sizes {
            return Err(format!(
                "{} holds a network of {} control set(s) and sizes {:?}, but one of {} set(s) and sizes {:?} was asked \
                 for; train a new one for this shape or load the matching file",
                path.as_ref().display(),
                n.sets,
                n.sizes,
                sets,
                sizes
            ));
        }
        Ok(n)
    }

    fn from_bytes(b: &[u8]) -> Result<Net, String> {
        const SHORT: &str = "the file is cut short (damaged or not fully written)";
        if b.len() < 8 || &b[..8] != MAGIC {
            return Err("this is not a KATA network file (the header is wrong)".into());
        }
        if b.len() < 16 {
            return Err(SHORT.into());
        }
        let body = &b[..b.len() - 8];
        let want = u64::from_le_bytes(b[b.len() - 8..].try_into().unwrap());
        let mut r = Reader { b: body, at: 8 };
        let sets = r.u32().ok_or(SHORT)? as usize;
        let nl = r.u32().ok_or(SHORT)? as usize;
        if !(2..=64).contains(&nl) {
            return Err(format!("the file says the network has {nl} sizes, which cannot be right (damaged file)"));
        }
        let mut sizes = Vec::with_capacity(nl);
        for _ in 0..nl {
            sizes.push(r.u32().ok_or(SHORT)? as usize);
        }
        if fnv(body) != want {
            return Err("the file is damaged (its check sum does not match)".into());
        }
        let mut net = Net::new(&sizes, sets, 0).map_err(|e| format!("the file holds a bad shape: {e}"))?;
        let fitted = r.byte().ok_or(SHORT)?;
        let (ni, no) = (net.n_in(), net.n_out());
        net.norm.fitted = fitted != 0;
        for (v, n) in [(&mut net.norm.in_mean, ni), (&mut net.norm.in_spread, ni), (&mut net.norm.out_mean, no), (&mut net.norm.out_spread, no)] {
            for i in 0..n {
                v[i] = r.f32().ok_or(SHORT)?;
            }
        }
        let count = r.u64().ok_or(SHORT)? as usize;
        if count != net.params.len() {
            return Err(format!("the file holds {count} weights but its shape needs {} (damaged file)", net.params.len()));
        }
        for i in 0..count {
            net.params[i] = r.f32().ok_or(SHORT)?;
        }
        if r.at != body.len() {
            return Err("the file has extra bytes after the weights (damaged file)".into());
        }
        Ok(net)
    }
}

struct Reader<'a> {
    b: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Option<&[u8]> {
        let s = self.b.get(self.at..self.at.checked_add(n)?)?;
        self.at += n;
        Some(s)
    }
    fn byte(&mut self) -> Option<u8> {
        self.take(1).map(|s| s[0])
    }
    fn u32(&mut self) -> Option<u32> {
        self.take(4).map(|s| u32::from_le_bytes(s.try_into().unwrap()))
    }
    fn u64(&mut self) -> Option<u64> {
        self.take(8).map(|s| u64::from_le_bytes(s.try_into().unwrap()))
    }
    fn f32(&mut self) -> Option<f32> {
        self.take(4).map(|s| f32::from_le_bytes(s.try_into().unwrap()))
    }
}

/// FNV-1a, 64 bit: a plain check sum
fn fnv(b: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &x in b {
        h ^= x as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

// ---------------------------------------------------------------------------------------------------------
// the two named kinds

/// The phase-functioned network: three layers, four control sets blended by phase
#[derive(Clone, Debug, PartialEq)]
pub struct PfNet(pub Net);

impl PfNet {
    pub fn new(n_in: usize, hidden: [usize; 2], n_out: usize, seed: u64) -> Result<PfNet, String> {
        Ok(PfNet(Net::new(&[n_in, hidden[0], hidden[1], n_out], 4, seed)?))
    }

    pub fn load(path: impl AsRef<Path>) -> Result<PfNet, String> {
        let n = Net::load(path.as_ref())?;
        if n.sets != 4 || n.sizes.len() != 4 {
            return Err(format!(
                "{} holds a plain network (sizes {:?}), not a phase network; load it with Mlp::load",
                path.as_ref().display(),
                n.sizes
            ));
        }
        Ok(PfNet(n))
    }

    pub fn load_as(path: impl AsRef<Path>, n_in: usize, hidden: [usize; 2], n_out: usize) -> Result<PfNet, String> {
        Ok(PfNet(Net::load_expect(path, 4, &[n_in, hidden[0], hidden[1], n_out])?))
    }
}

/// A plain network: any number of layers, one set of weights, the phase is ignored
#[derive(Clone, Debug, PartialEq)]
pub struct Mlp(pub Net);

impl Mlp {
    pub fn new(sizes: &[usize], seed: u64) -> Result<Mlp, String> {
        Ok(Mlp(Net::new(sizes, 1, seed)?))
    }

    pub fn load(path: impl AsRef<Path>) -> Result<Mlp, String> {
        let n = Net::load(path.as_ref())?;
        if n.sets != 1 {
            return Err(format!(
                "{} holds a phase network, not a plain one; load it with PfNet::load",
                path.as_ref().display()
            ));
        }
        Ok(Mlp(n))
    }

    pub fn load_as(path: impl AsRef<Path>, sizes: &[usize]) -> Result<Mlp, String> {
        Ok(Mlp(Net::load_expect(path, 1, sizes)?))
    }
}

macro_rules! wrap {
    ($t:ty) => {
        impl Deref for $t {
            type Target = Net;
            fn deref(&self) -> &Net {
                &self.0
            }
        }
        impl DerefMut for $t {
            fn deref_mut(&mut self) -> &mut Net {
                &mut self.0
            }
        }
        impl AsMut<Net> for $t {
            fn as_mut(&mut self) -> &mut Net {
                &mut self.0
            }
        }
    };
}
wrap!(PfNet);
wrap!(Mlp);

impl AsMut<Net> for Net {
    fn as_mut(&mut self) -> &mut Net {
        self
    }
}

// ---------------------------------------------------------------------------------------------------------
// training

/// Adam (Kingma and Ba 2015): a step size per weight from running averages of the gradient and its square
#[derive(Clone, Debug)]
pub struct Adam {
    pub lr: f32,
    pub beta1: f32,
    pub beta2: f32,
    pub eps: f32,
    m: Vec<f32>,
    v: Vec<f32>,
    t: u32,
}

impl Adam {
    pub fn new(n: usize, lr: f32) -> Adam {
        Adam { lr, beta1: 0.9, beta2: 0.999, eps: 1e-8, m: vec![0.0; n], v: vec![0.0; n], t: 0 }
    }

    /// Move `params` one step against `grad`
    pub fn step(&mut self, params: &mut [f32], grad: &[f32]) {
        self.t += 1;
        let (b1, b2) = (self.beta1, self.beta2);
        let bc1 = 1.0 - (b1 as f64).powi(self.t as i32);
        let bc2 = 1.0 - (b2 as f64).powi(self.t as i32);
        let a = (self.lr as f64 * bc2.sqrt() / bc1) as f32;
        let eps = self.eps;
        for (((p, &g), m), v) in params.iter_mut().zip(grad).zip(self.m.iter_mut()).zip(self.v.iter_mut()) {
            *m = b1 * *m + (1.0 - b1) * g;
            *v = b2 * *v + (1.0 - b2) * g * g;
            *p -= a * *m / (v.sqrt() + eps);
        }
    }
}

/// How to train
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrainCfg {
    /// passes over the data
    pub epochs: usize,
    /// rows per step
    pub batch: usize,
    /// Adam step size at the start
    pub lr: f32,
    /// the step size is multiplied by this after every epoch (1 = constant)
    pub decay: f32,
    /// worker threads (never changes the result)
    pub threads: usize,
    /// seed for the shuffle and dropout
    pub seed: u64,
    /// the chance each layer input is dropped while training (0 = no dropout; below 1)
    pub dropout: f32,
    /// fixed pieces each batch is cut into (the threads share them); changing it may change the last bits
    pub chunks: usize,
}

impl Default for TrainCfg {
    fn default() -> TrainCfg {
        TrainCfg { epochs: 10, batch: 32, lr: 1e-3, decay: 1.0, threads: 1, seed: 1, dropout: 0.0, chunks: 8 }
    }
}

/// What training did
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TrainLog {
    /// mean square error on normalised outputs over each epoch (measured while the weights move)
    pub epoch_loss: Vec<f64>,
    /// optimiser steps taken
    pub steps: usize,
    /// samples seen (rows times epochs)
    pub samples: usize,
}

/// Train `net` on `data` with mean square error on normalised outputs. Fits the normalisation from the data if
/// the net has none yet. Same seed and data give the same weights whatever `threads` is.
pub fn train<N: AsMut<Net>>(net: &mut N, data: &Dataset, cfg: TrainCfg) -> Result<TrainLog, String> {
    let net = net.as_mut();
    data.check(net)?;
    if cfg.batch == 0 || cfg.threads == 0 || cfg.chunks == 0 {
        return Err("batch, threads and chunks must each be at least 1".into());
    }
    if !(cfg.lr.is_finite() && cfg.lr > 0.0) || !(cfg.decay.is_finite() && cfg.decay > 0.0) {
        return Err("the step size (lr) and decay must be positive numbers".into());
    }
    if !(0.0..1.0).contains(&cfg.dropout) {
        return Err(format!("dropout is a chance from 0 up to (not including) 1, not {}", cfg.dropout));
    }
    if !data.x.iter().chain(&data.y).chain(&data.phase).all(|v| v.is_finite()) {
        return Err("the data holds a number that is not finite (NaN or infinity)".into());
    }
    if !net.norm.fitted {
        net.norm = Norm::fit(data);
    }
    let (ni, no, n) = (net.n_in(), net.n_out(), data.len());
    // normalised copies
    let mut xn = vec![0f32; n * ni];
    let mut yn = vec![0f32; n * no];
    for r in 0..n {
        for c in 0..ni {
            xn[r * ni + c] = (data.x[r * ni + c] - net.norm.in_mean[c]) / net.norm.in_spread[c];
        }
        for c in 0..no {
            yn[r * no + c] = (data.y[r * no + c] - net.norm.out_mean[c]) / net.norm.out_spread[c];
        }
    }
    let ph: Vec<f32> = (0..n).map(|r| data.phase_of(r)).collect();

    let np = net.params.len();
    let chunks = cfg.chunks;
    let threads = cfg.threads.min(chunks);
    let per = chunks.div_ceil(threads);
    let mut adam = Adam::new(np, cfg.lr);
    let mut grads = vec![vec![0f32; np]; chunks];
    let mut losses = vec![0f64; chunks];
    let mut works: Vec<Scratch> = (0..threads).map(|_| net.scratch()).collect();
    let mut order: Vec<usize> = (0..n).collect();
    let mut rng = Rng::new(cfg.seed);
    let keep = 1.0 - cfg.dropout;
    let mut log = TrainLog::default();

    for epoch in 0..cfg.epochs {
        for i in (1..n).rev() {
            let j = (rng.next_u64() % (i as u64 + 1)) as usize;
            order.swap(i, j);
        }
        let mut epoch_sum = 0f64;
        let mut start = 0;
        while start < n {
            let end = (start + cfg.batch).min(n);
            let idx = &order[start..end];
            let bn = idx.len();
            let scale = 1.0 / (bn * no) as f32;
            let netr: &Net = net;
            let (xn, yn, ph) = (&xn, &yn, &ph);
            let tick = (epoch * n + start) as u64;
            let job = |w: &mut Scratch, gs: &mut [Vec<f32>], ls: &mut [f64], first: usize| {
                for (j, (g, l)) in gs.iter_mut().zip(ls.iter_mut()).enumerate() {
                    let c = first + j;
                    g.fill(0.0);
                    *l = 0.0;
                    for pos in c * bn / chunks..(c + 1) * bn / chunks {
                        let s = idx[pos];
                        w.act[0].copy_from_slice(&xn[s * ni..(s + 1) * ni]);
                        let coef = netr.coef(ph[s]);
                        if keep < 1.0 {
                            let mut dr = Rng::new(cfg.seed ^ 0x5DEE_CE66_D1CE_4E5B ^ (tick + pos as u64).wrapping_mul(0x9E37_79B9));
                            dr.next_u64();
                            netr.fwd(w, &coef, Some((&mut dr, keep)));
                        } else {
                            netr.fwd(w, &coef, None);
                        }
                        *l += netr.bwd(w, &coef, &yn[s * no..(s + 1) * no], scale, g);
                    }
                }
            };
            if threads == 1 {
                job(&mut works[0], &mut grads, &mut losses, 0);
            } else {
                let job = &job;
                std::thread::scope(|sc| {
                    for (t, ((w, gs), ls)) in
                        works.iter_mut().zip(grads.chunks_mut(per)).zip(losses.chunks_mut(per)).enumerate()
                    {
                        sc.spawn(move || job(w, gs, ls, t * per));
                    }
                });
            }
            // sum in piece order
            let (first, rest) = grads.split_first_mut().unwrap();
            for g in rest.iter() {
                axpy(first, 1.0, g);
            }
            for l in &losses {
                epoch_sum += l;
            }
            adam.step(&mut net.params, first);
            log.steps += 1;
            start = end;
        }
        log.epoch_loss.push(epoch_sum / (n * no) as f64);
        log.samples += n;
        adam.lr *= cfg.decay;
    }
    Ok(log)
}
