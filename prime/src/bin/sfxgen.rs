//! sfxgen: World Planner's first-party procedural SFX synth (no samples, no third-party audio).
//!
//! Reads `assets/audio/sfx_recipes.json` (presets + sounds), renders each sound (and its variants or
//! series members) to 48 kHz 16-bit mono WAV, encodes `.ogg` with ffmpeg (Vorbis q5) into
//! `assets/audio/sfx/`, and writes the engine registry `assets/audio/sfx.json`.
//!
//! Synth: sine / triangle / polyBLEP saw / polyBLEP square with PWM / FM pairs (decaying index) /
//! white, pink and brown noise / dust (sparse impulses) / Karplus-Strong pluck; ADSR envelopes with
//! a curve; exponential pitch sweeps and vibrato; a TPT state-variable filter (lp/hp/bp) with sweep,
//! envelope follow and LFO; soft drive; chords, arpeggios and unison detune per layer; per-layer time
//! offsets; a damped multi-tap echo and a Freeverb-style reverb (8 combs + 4 allpasses) per sound.
//!
//! QC per file: DC removed (mean + 20 Hz high-pass), 1 ms fade-in, tail fade, peak normalised to
//! -1 dBFS, clip count, gated RMS (50 ms windows above -45 dBFS) against a per-category target; the
//! registry `volume` closes the gap so every category plays at its target loudness. A table prints.
//!
//! sfxgen [--recipes P] [--out DIR] [--wav DIR] [--registry P] [--only id,id] [--preview OUT.wav]
//!        [--no-ogg]
//! sfxgen --seam <music.ogg> <loop_start> <loop_end> <crossfade> <out.wav>
//!   renders the last 10 s before loop_end into the first 10 s from loop_start through the engine's
//!   own crossfade (src/audio_loop.rs), as the game plays the seam.
#[allow(dead_code)] // the engine uses successor_due; the seam proof computes it in closed form
#[path = "../audio_loop.rs"]
mod audio_loop;

use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::f32::consts::{PI, TAU};
use std::path::{Path, PathBuf};
use std::process::Command;

const SR: f32 = 48000.0;

// ---------------------------------------------------------------- rng

struct Rng(u64);
impl Rng {
    fn new(seed: u64) -> Self {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03)
    }
    fn u32(&mut self) -> u32 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 32) as u32
    }
    fn f(&mut self) -> f32 {
        self.u32() as f32 / 4_294_967_296.0
    }
    fn bi(&mut self) -> f32 {
        self.f() * 2.0 - 1.0
    }
}

fn hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}

// ---------------------------------------------------------------- recipe data

#[derive(Deserialize, Clone)]
#[serde(default)]
struct Layer {
    osc: String,
    note: String,
    freq: f32,
    semi: f32,
    to: f32,
    sweep_t: f32,
    sweep_curve: f32,
    at: f32,
    gain: f32,
    a: f32,
    d: f32,
    s: f32,
    hold: f32,
    r: f32,
    curve: f32,
    pw: f32,
    pwm_rate: f32,
    pwm_depth: f32,
    ratio: f32,
    index: f32,
    index_decay: f32,
    noise: String,
    density: f32,
    damp: f32,
    filter: String,
    cutoff: f32,
    cutoff_to: f32,
    q: f32,
    cutoff_env: f32,
    lfo_rate: f32,
    lfo_cut: f32,
    vib_rate: f32,
    vib_depth: f32,
    chord: Vec<f32>,
    arp: Vec<f32>,
    arp_step: f32,
    arp_gain: f32,
    drive: f32,
    detune: f32,
}

impl Default for Layer {
    fn default() -> Self {
        Layer {
            osc: "sine".into(),
            note: String::new(),
            freq: 0.0,
            semi: 0.0,
            to: 1.0,
            sweep_t: 0.0,
            sweep_curve: 1.0,
            at: 0.0,
            gain: 1.0,
            a: 0.004,
            d: 0.25,
            s: 0.0,
            hold: 0.0,
            r: 0.05,
            curve: 2.0,
            pw: 0.5,
            pwm_rate: 0.0,
            pwm_depth: 0.0,
            ratio: 1.0,
            index: 0.0,
            index_decay: 0.0,
            noise: "white".into(),
            density: 200.0,
            damp: 0.4,
            filter: String::new(),
            cutoff: 2000.0,
            cutoff_to: 0.0,
            q: 0.707,
            cutoff_env: 0.0,
            lfo_rate: 0.0,
            lfo_cut: 0.0,
            vib_rate: 5.0,
            vib_depth: 0.0,
            chord: vec![],
            arp: vec![],
            arp_step: 0.06,
            arp_gain: 1.0,
            drive: 0.0,
            detune: 0.0,
        }
    }
}

#[derive(Deserialize, Clone)]
#[serde(default)]
struct Sound {
    id: String,
    cat: String,
    bus: String,
    priority: u8,
    layers: Vec<Value>,
    variants: usize,
    vary_semi: f32,
    vary_cut: f32,
    series: Vec<f32>,
    semi: f32,
    echo: Vec<[f32; 2]>,
    echo_lp: f32,
    reverb: f32,
    room: f32,
    damp: f32,
    pre: f32,
    lowpass: f32,
    highpass: f32,
    fade_ms: f32,
    #[serde(rename = "loop")]
    looped: bool,
    len: f32,
    pitch_var: f32,
    vol_var: f32,
    ref_dist: f32,
    max_dist: f32,
}

impl Default for Sound {
    fn default() -> Self {
        Sound {
            id: String::new(),
            cat: "player".into(),
            bus: "sfx".into(),
            priority: 5,
            layers: vec![],
            variants: 1,
            vary_semi: 0.0,
            vary_cut: 0.0,
            series: vec![],
            semi: 0.0,
            echo: vec![],
            echo_lp: 3000.0,
            reverb: 0.0,
            room: 0.5,
            damp: 0.5,
            pre: 0.01,
            lowpass: 0.0,
            highpass: 0.0,
            fade_ms: 30.0,
            looped: false,
            len: 0.0,
            pitch_var: 0.0,
            vol_var: 0.0,
            ref_dist: 2.0,
            max_dist: 40.0,
        }
    }
}

/// A layer object with `use` (one preset name or a list) merged under its own keys.
fn resolve(v: &Value, presets: &Map<String, Value>, depth: u32) -> Result<Value, String> {
    let Some(obj) = v.as_object() else { return Err("a layer must be an object".into()) };
    let mut out = Map::new();
    let uses: Vec<String> = match obj.get("use") {
        Some(Value::String(s)) => vec![s.clone()],
        Some(Value::Array(a)) => a.iter().filter_map(|x| x.as_str().map(String::from)).collect(),
        _ => vec![],
    };
    for u in uses {
        let p = presets.get(&u).ok_or(format!("no preset {u}"))?;
        if depth > 4 {
            return Err(format!("preset {u}: `use` nests too deep"));
        }
        if let Value::Object(m) = resolve(p, presets, depth + 1)? {
            out.extend(m);
        }
    }
    for (k, x) in obj {
        if k != "use" {
            out.insert(k.clone(), x.clone());
        }
    }
    Ok(Value::Object(out))
}

fn note_hz(n: &str) -> Option<f32> {
    let b = n.as_bytes();
    let base = match b.first()?.to_ascii_uppercase() {
        b'C' => 0,
        b'D' => 2,
        b'E' => 4,
        b'F' => 5,
        b'G' => 7,
        b'A' => 9,
        b'B' => 11,
        _ => return None,
    };
    let (acc, rest) = match b.get(1) {
        Some(b'#') => (1, &n[2..]),
        Some(b'b') => (-1, &n[2..]),
        _ => (0, &n[1..]),
    };
    let oct: i32 = rest.parse().ok()?;
    let midi = (oct + 1) * 12 + base + acc;
    Some(440.0 * 2f32.powf((midi - 69) as f32 / 12.0))
}

// ---------------------------------------------------------------- dsp

#[derive(Default)]
struct Svf {
    ic1: f32,
    ic2: f32,
}
impl Svf {
    fn run(&mut self, x: f32, fc: f32, q: f32, mode: &str) -> f32 {
        let g = (PI * fc.clamp(20.0, SR * 0.45) / SR).tan();
        let k = 1.0 / q.max(0.3);
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        let v3 = x - self.ic2;
        let v1 = a1 * self.ic1 + a2 * v3;
        let v2 = self.ic2 + a2 * self.ic1 + a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        match mode {
            "lp" => v2,
            "hp" => x - k * v1 - v2,
            "bp" => k * v1,
            _ => x,
        }
    }
}

fn blep(t: f32, dt: f32) -> f32 {
    if dt <= 0.0 {
        0.0
    } else if t < dt {
        let x = t / dt;
        2.0 * x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + 2.0 * x + 1.0
    } else {
        0.0
    }
}

fn adsr(l: &Layer, t: f32) -> f32 {
    let c = l.curve.max(0.1);
    if t < l.a {
        return t / l.a;
    }
    let t = t - l.a;
    if t < l.d {
        return l.s + (1.0 - l.s) * (1.0 - t / l.d).powf(c);
    }
    let t = t - l.d;
    if t < l.hold {
        return l.s;
    }
    let t = t - l.hold;
    if l.r > 0.0 && t < l.r {
        return l.s * (1.0 - t / l.r).powf(c);
    }
    0.0
}

struct Noise {
    b: [f32; 3],
    brown: f32,
}
impl Noise {
    fn next(&mut self, kind: &str, rng: &mut Rng) -> f32 {
        let w = rng.bi();
        match kind {
            "pink" => {
                self.b[0] = 0.99765 * self.b[0] + w * 0.099_046;
                self.b[1] = 0.963 * self.b[1] + w * 0.296_516_4;
                self.b[2] = 0.57 * self.b[2] + w * 1.052_691_3;
                (self.b[0] + self.b[1] + self.b[2] + w * 0.1848) * 0.3
            }
            "brown" => {
                self.brown = (self.brown + 0.02 * w) / 1.02;
                self.brown * 3.5
            }
            _ => w,
        }
    }
}

/// One voice of a layer at a transpose, start time and gain, mixed into `out`.
fn voice(l: &Layer, semi: f32, at: f32, gain: f32, cut_mul: f32, rng: &mut Rng, out: &mut Vec<f32>) {
    let f0 = if l.freq > 0.0 { l.freq } else { note_hz(&l.note).unwrap_or(440.0) };
    let base = f0 * 2f32.powf((l.semi + semi) / 12.0);
    let dur = l.a + l.d + l.hold + l.r;
    let n = (dur * SR) as usize;
    let off = (at.max(0.0) * SR) as usize;
    if out.len() < off + n {
        out.resize(off + n, 0.0);
    }
    let (mut ph, mut ph2) = (rng.f(), rng.f());
    let mut svf = Svf::default();
    let mut nz = Noise { b: [0.0; 3], brown: 0.0 };
    let mut ks: Vec<f32> = vec![];
    let mut ks_i = 0usize;
    if l.osc == "pluck" {
        let len = (SR / base).round().max(2.0) as usize;
        let mut lp = 0.0;
        ks = (0..len)
            .map(|_| {
                lp += (rng.bi() - lp) * (1.0 - l.damp * 0.9);
                lp
            })
            .collect();
    }
    let lfo_ph = rng.f();
    let sweep_t = if l.sweep_t > 0.0 { l.sweep_t } else { dur.max(1e-3) };
    let drive_norm = (1.0 + l.drive).tanh();
    let filtered = matches!(l.filter.as_str(), "lp" | "hp" | "bp");
    for i in 0..n {
        let t = i as f32 / SR;
        let x = (t / sweep_t).clamp(0.0, 1.0).powf(l.sweep_curve);
        let mut f = base * l.to.max(1e-3).powf(x);
        if l.vib_depth != 0.0 {
            f *= 2f32.powf(l.vib_depth / 12.0 * (TAU * l.vib_rate * t).sin());
        }
        let env = adsr(l, t);
        let dt = (f / SR).min(0.49);
        let s = match l.osc.as_str() {
            "sine" => (TAU * ph).sin(),
            "tri" => 4.0 * (ph - 0.5).abs() - 1.0,
            "saw" => 2.0 * ph - 1.0 - blep(ph, dt),
            "square" => {
                let pw = (l.pw + l.pwm_depth * (TAU * l.pwm_rate * t).sin()).clamp(0.05, 0.95);
                let v = if ph < pw { 1.0 } else { -1.0 };
                v + blep(ph, dt) - blep((ph - pw).rem_euclid(1.0), dt)
            }
            "fm" => {
                let idx = if l.index_decay > 0.0 { l.index * (-t / l.index_decay).exp() } else { l.index };
                let m = (TAU * ph2).sin();
                ph2 = (ph2 + dt * l.ratio).fract();
                (TAU * ph + idx * m).sin()
            }
            "noise" => nz.next(&l.noise, rng),
            "dust" => {
                if rng.f() < l.density / SR {
                    (if rng.f() < 0.5 { -1.0 } else { 1.0 }) * (0.35 + 0.65 * rng.f())
                } else {
                    0.0
                }
            }
            "pluck" => {
                let len = ks.len();
                let a = ks[ks_i];
                let b = ks[(ks_i + 1) % len];
                ks[ks_i] = (a + b) * 0.5 * (0.9995 - 0.004 * l.damp);
                ks_i = (ks_i + 1) % len;
                a
            }
            _ => 0.0,
        };
        ph = (ph + dt).fract();
        let s = if filtered {
            let mut c = l.cutoff * cut_mul;
            if l.cutoff_to > 0.0 {
                c *= (l.cutoff_to / l.cutoff).powf((t / sweep_t).clamp(0.0, 1.0));
            }
            if l.cutoff_env != 0.0 {
                c *= 2f32.powf(l.cutoff_env * env);
            }
            if l.lfo_cut != 0.0 {
                c *= 2f32.powf(l.lfo_cut * (TAU * (l.lfo_rate * t + lfo_ph)).sin());
            }
            svf.run(s, c, l.q, &l.filter)
        } else {
            s
        };
        let mut v = s * env;
        if l.drive > 0.0 {
            v = (v * (1.0 + l.drive)).tanh() / drive_norm;
        }
        out[off + i] += v * gain;
    }
}

/// A layer: its arpeggio notes in time, chord notes together, unison detune pairs.
fn render_layer(l: &Layer, semi: f32, cut_mul: f32, rng: &mut Rng, out: &mut Vec<f32>) {
    let arp = if l.arp.is_empty() { vec![0.0] } else { l.arp.clone() };
    let chord = if l.chord.is_empty() { vec![0.0] } else { l.chord.clone() };
    let det = if l.detune > 0.0 { vec![-l.detune / 100.0, l.detune / 100.0] } else { vec![0.0] };
    let norm = ((chord.len() * det.len()) as f32).sqrt();
    for (i, a) in arp.iter().enumerate() {
        let g = l.gain * l.arp_gain.powi(i as i32) / norm;
        let at = l.at + i as f32 * l.arp_step;
        for c in &chord {
            for d in &det {
                voice(l, semi + a + c + d, at, g, cut_mul, rng, out);
            }
        }
    }
}

fn reverb(x: &[f32], room: f32, damp: f32, pre: f32) -> Vec<f32> {
    let sc = SR / 44100.0;
    let fb = 0.7 + 0.28 * room.clamp(0.0, 1.0);
    let damp = damp.clamp(0.0, 0.95);
    let pre_n = (pre.max(0.0) * SR) as usize;
    let mut combs: Vec<(Vec<f32>, usize, f32)> =
        [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617].iter().map(|&n| (vec![0.0; (n as f32 * sc) as usize], 0, 0.0)).collect();
    let mut aps: Vec<(Vec<f32>, usize)> = [556, 441, 341, 225].iter().map(|&n| (vec![0.0; (n as f32 * sc) as usize], 0)).collect();
    let mut out = vec![0.0; x.len()];
    for i in 0..x.len() {
        let inp = if i >= pre_n { x[i - pre_n] } else { 0.0 } * 0.05;
        let mut s = 0.0;
        for (buf, idx, store) in combs.iter_mut() {
            let y = buf[*idx];
            *store = y * (1.0 - damp) + *store * damp;
            buf[*idx] = inp + *store * fb;
            *idx = (*idx + 1) % buf.len();
            s += y;
        }
        for (buf, idx) in aps.iter_mut() {
            let b = buf[*idx];
            let y = b - s;
            buf[*idx] = s + b * 0.5;
            *idx = (*idx + 1) % buf.len();
            s = y;
        }
        out[i] = s;
    }
    out
}

/// One take of a sound (dry layers, master filters, echo, reverb), before QC.
fn render(snd: &Sound, presets: &Map<String, Value>, semi: f32, cut_mul: f32, seed: u64) -> Result<Vec<f32>, String> {
    let mut dry = Vec::new();
    for (li, lv) in snd.layers.iter().enumerate() {
        let l: Layer = serde_json::from_value(resolve(lv, presets, 0)?).map_err(|e| format!("{} layer {li}: {e}", snd.id))?;
        let mut rng = Rng::new(seed ^ (li as u64 + 1).wrapping_mul(0x51ED_2701));
        render_layer(&l, semi + snd.semi, cut_mul, &mut rng, &mut dry);
    }
    if dry.is_empty() {
        return Err(format!("{}: no layers", snd.id));
    }
    for (fc, mode) in [(snd.lowpass, "lp"), (snd.highpass, "hp")] {
        if fc > 0.0 {
            let mut f = Svf::default();
            dry.iter_mut().for_each(|x| *x = f.run(*x, fc, 0.707, mode));
        }
    }
    let echo_tail = snd.echo.iter().map(|t| t[0]).fold(0.0, f32::max);
    let rev_tail = if snd.reverb > 0.0 { 0.3 + 1.6 * snd.room } else { 0.0 };
    let total = if snd.looped { ((snd.len + 0.6) * SR) as usize } else { dry.len() + ((echo_tail + 0.1 + rev_tail) * SR) as usize };
    dry.resize(total.max(dry.len()), 0.0);
    let mut out = dry.clone();
    for (k, tap) in snd.echo.iter().enumerate() {
        let dn = (tap[0] * SR) as usize;
        let mut lp = Svf::default();
        let cut = snd.echo_lp / (1.0 + k as f32 * 0.5);
        for i in 0..dry.len().saturating_sub(dn) {
            out[i + dn] += tap[1] * lp.run(dry[i], cut, 0.6, "lp");
        }
    }
    if snd.reverb > 0.0 {
        let wet = reverb(&out, snd.room, snd.damp, snd.pre);
        out.iter_mut().zip(wet).for_each(|(o, w)| *o += w * snd.reverb);
    }
    Ok(out)
}

// ---------------------------------------------------------------- QC

struct Qc {
    len: f32,
    peak_db: f32,
    rms_db: f32,
    clips: usize,
    dc: f32,
}

fn db(x: f32) -> f32 {
    20.0 * x.max(1e-9).log10()
}

/// Gated RMS: mean power of the 50 ms windows louder than -45 dBFS.
fn gated_rms(x: &[f32]) -> f32 {
    let w = (0.05 * SR) as usize;
    let (mut sum, mut n) = (0.0f64, 0usize);
    for c in x.chunks(w) {
        let p = c.iter().map(|v| (*v as f64) * (*v as f64)).sum::<f64>() / c.len() as f64;
        if p > 10f64.powf(-4.5) {
            sum += p;
            n += 1;
        }
    }
    if n == 0 { -120.0 } else { (10.0 * (sum / n as f64).log10()) as f32 }
}

fn finish(mut x: Vec<f32>, snd: &Sound) -> (Vec<f32>, Qc) {
    // DC: mean, then a 20 Hz one-pole high-pass
    let mean = x.iter().sum::<f32>() / x.len().max(1) as f32;
    let rc = 1.0 - TAU * 20.0 / SR;
    let (mut x1, mut y1) = (0.0, 0.0);
    for v in x.iter_mut() {
        let s = *v - mean;
        let y = s - x1 + rc * y1;
        x1 = s;
        y1 = y;
        *v = y;
    }
    if snd.looped {
        // seamless loop: the rendered overhang crossfades (equal power) into the head
        let n = (snd.len * SR) as usize;
        let xf = ((0.5 * SR) as usize).min(n / 3).min(x.len().saturating_sub(n));
        for i in 0..xf {
            let t = i as f32 / xf as f32;
            x[i] = x[i] * audio_loop::fade_in(t) + x[n + i] * audio_loop::fade_out(t);
        }
        x.truncate(n);
    } else {
        // trim the silent tail (-70 dB under the peak), then fades
        let pk = x.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        let floor = pk * 10f32.powf(-70.0 / 20.0);
        let last = x.iter().rposition(|v| v.abs() > floor).unwrap_or(0);
        x.truncate((last + (0.01 * SR) as usize).min(x.len()).max(1));
        let fi = ((0.001 * SR) as usize).min(x.len());
        for i in 0..fi {
            x[i] *= i as f32 / fi as f32;
        }
        let fo = ((snd.fade_ms / 1000.0 * SR) as usize).min(x.len());
        let l = x.len();
        for i in 0..fo {
            let t = i as f32 / fo as f32;
            x[l - fo + i] *= (t * PI * 0.5).cos();
        }
    }
    let pk = x.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    let g = if pk > 0.0 { 10f32.powf(-1.0 / 20.0) / pk } else { 1.0 };
    x.iter_mut().for_each(|v| *v *= g);
    let clips = x.iter().filter(|v| v.abs() >= 1.0).count();
    let dc = x.iter().sum::<f32>() / x.len() as f32;
    let peak = x.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    let qc = Qc { len: x.len() as f32 / SR, peak_db: db(peak), rms_db: gated_rms(&x), clips, dc };
    (x, qc)
}

// ---------------------------------------------------------------- io

fn wav_bytes(x: &[f32], ch: u16) -> Vec<u8> {
    let data_len = (x.len() * 2) as u32;
    let mut b = Vec::with_capacity(44 + data_len as usize);
    b.extend(b"RIFF");
    b.extend((36 + data_len).to_le_bytes());
    b.extend(b"WAVEfmt ");
    b.extend(16u32.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(ch.to_le_bytes());
    b.extend((SR as u32).to_le_bytes());
    b.extend((SR as u32 * ch as u32 * 2).to_le_bytes());
    b.extend((ch * 2).to_le_bytes());
    b.extend(16u16.to_le_bytes());
    b.extend(b"data");
    b.extend(data_len.to_le_bytes());
    let mut rng = Rng::new(7);
    for v in x {
        let d = (rng.f() - rng.f()) / 32768.0; // TPDF dither
        b.extend((((v + d).clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes());
    }
    b
}

fn encode_ogg(wav: &Path, ogg: &Path) -> bool {
    let run = |codec: &[&str]| {
        Command::new("ffmpeg")
            .args(["-y", "-loglevel", "error", "-i"])
            .arg(wav)
            .args(codec)
            .arg(ogg)
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    };
    run(&["-c:a", "libvorbis", "-q:a", "5"]) || run(&["-c:a", "vorbis", "-strict", "-2", "-ac", "2", "-q:a", "5"])
}

fn arg(a: &[String], k: &str) -> Option<String> {
    a.iter().position(|s| s == k).and_then(|i| a.get(i + 1).cloned())
}

fn seam(a: &[String]) -> Result<(), String> {
    let f = |i: usize| a.get(i).and_then(|s| s.parse::<f32>().ok()).ok_or("usage: sfxgen --seam <ogg> <loop_start> <loop_end> <crossfade> <out.wav>");
    let (src, ls, le, xf) = (a.get(2).ok_or("no ogg")?, f(3)?, f(4)?, f(5)?);
    let out = a.get(6).ok_or("no out.wav")?;
    let o = Command::new("ffmpeg")
        .args(["-loglevel", "error", "-i", src, "-f", "f32le", "-ac", "2", "-ar", "48000", "-"])
        .output()
        .map_err(|e| format!("ffmpeg: {e}"))?;
    let pcm: Vec<f32> = o.stdout.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
    let frames = pcm.len() / 2;
    let at = |pos: f32, c: usize| -> f32 {
        let i = (pos * SR) as usize;
        if i < frames { pcm[i * 2 + c] } else { 0.0 }
    };
    // the game's timeline: voice A plays from le-10 to le; voice B (successor) starts at le-xf
    let n = (20.0 * SR) as usize;
    let mut y = vec![0.0f32; n * 2];
    let t_b = 10.0 - xf;
    for i in 0..n {
        let t = i as f32 / SR;
        let pa = le - 10.0 + t;
        let ga = audio_loop::loop_gain(pa, le - 10.0, le, xf, false);
        let (pb, gb) = if t >= t_b { let p = ls + (t - t_b); (p, audio_loop::loop_gain(p, ls, le, xf, true)) } else { (0.0, 0.0) };
        for c in 0..2 {
            y[i * 2 + c] = at(pa, c) * ga + if gb > 0.0 { at(pb, c) * gb } else { 0.0 };
        }
    }
    std::fs::write(out, wav_bytes(&y, 2)).map_err(|e| e.to_string())?;
    println!("seam {src}: loop [{ls}, {le}] xf {xf}s, file {:.2}s, A last 10 s -> B from {ls}s, wrote {out}", frames as f32 / SR);
    Ok(())
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.get(1).map(|s| s == "--seam").unwrap_or(false) {
        if let Err(e) = seam(&a) {
            eprintln!("sfxgen: {e}");
            std::process::exit(2);
        }
        return;
    }
    let recipes = arg(&a, "--recipes").unwrap_or("assets/audio/sfx_recipes.json".into());
    let out_dir = PathBuf::from(arg(&a, "--out").unwrap_or("assets/audio/sfx".into()));
    let wav_dir = PathBuf::from(arg(&a, "--wav").unwrap_or("target/sfxgen_wav".into()));
    let registry = arg(&a, "--registry").unwrap_or("assets/audio/sfx.json".into());
    let only: Option<Vec<String>> = arg(&a, "--only").map(|s| s.split(',').map(String::from).collect());
    let preview = arg(&a, "--preview");
    let ogg = !a.iter().any(|s| s == "--no-ogg");
    let text = std::fs::read_to_string(&recipes).unwrap_or_else(|e| panic!("{recipes}: {e}"));
    let root: Value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{recipes}: {e}"));
    let presets = root["presets"].as_object().cloned().unwrap_or_default();
    let targets = root["targets"].as_object().cloned().unwrap_or_default();
    let sounds: Vec<Sound> = serde_json::from_value(root["sounds"].clone()).unwrap_or_else(|e| panic!("sounds: {e}"));
    std::fs::create_dir_all(&out_dir).ok();
    std::fs::create_dir_all(&wav_dir).ok();
    let mut reg: BTreeMap<String, Value> = std::fs::read_to_string(&registry)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let mut all: Vec<f32> = vec![];
    let gap = vec![0.0f32; (0.4 * SR) as usize];
    let (mut files, mut bad) = (0usize, 0usize);
    println!("{:<16} {:>3} {:>6} {:>7} {:>7} {:>6} {:>6} {:>5} {:>8}", "id", "var", "len_s", "peak_db", "rms_db", "target", "vol", "clips", "dc");
    for snd in &sounds {
        if only.as_ref().is_some_and(|o| !o.contains(&snd.id)) {
            continue;
        }
        let members: Vec<(String, f32)> = if snd.series.is_empty() {
            vec![(snd.id.clone(), 0.0)]
        } else {
            snd.series.iter().enumerate().map(|(k, s)| (format!("{}_{}", snd.id, k + 1), *s)).collect()
        };
        let target = targets.get(&snd.cat).and_then(|v| v.as_f64()).unwrap_or(-20.0) as f32;
        for (id, ssemi) in members {
            let nv = snd.variants.max(1);
            let mut paths = vec![];
            let mut rms_sum = 0.0;
            for v in 0..nv {
                let seed = hash(&id) ^ (v as u64 * 0x9E37);
                let mut r = Rng::new(seed);
                let (vs, vc) = if nv > 1 { (r.bi() * snd.vary_semi, 2f32.powf(r.bi() * snd.vary_cut)) } else { (0.0, 1.0) };
                let take = match render(snd, &presets, ssemi + vs, vc, seed) {
                    Ok(t) => t,
                    Err(e) => {
                        eprintln!("sfxgen: {e}");
                        bad += 1;
                        continue;
                    }
                };
                let (x, qc) = finish(take, snd);
                let name = if nv > 1 { format!("{id}_{}", v + 1) } else { id.clone() };
                let wav = wav_dir.join(format!("{name}.wav"));
                std::fs::write(&wav, wav_bytes(&x, 1)).expect("write wav");
                if ogg && !encode_ogg(&wav, &out_dir.join(format!("{name}.ogg"))) {
                    eprintln!("sfxgen: ffmpeg failed on {name}");
                    bad += 1;
                }
                let vol = 10f32.powf((target - qc.rms_db) / 20.0).clamp(0.05, 1.0);
                println!(
                    "{:<16} {:>3} {:>6.2} {:>7.2} {:>7.2} {:>6.1} {:>6.3} {:>5} {:>8.5}",
                    name, v + 1, qc.len, qc.peak_db, qc.rms_db, target, vol, qc.clips, qc.dc
                );
                if qc.clips > 0 || qc.peak_db > -0.99 {
                    bad += 1;
                }
                rms_sum += qc.rms_db;
                files += 1;
                if preview.is_some() {
                    all.extend(&x);
                    all.extend(&gap);
                }
                paths.push(format!("audio/sfx/{name}.ogg"));
            }
            if paths.is_empty() {
                continue;
            }
            let rms = rms_sum / paths.len() as f32;
            let vol = 10f32.powf((target - rms) / 20.0).clamp(0.05, 1.0);
            reg.insert(
                id.clone(),
                json!({
                    "files": paths, "bus": snd.bus, "priority": snd.priority, "volume": (vol * 1000.0).round() / 1000.0,
                    "pitch_var": snd.pitch_var, "vol_var": snd.vol_var, "ref_dist": snd.ref_dist, "max_dist": snd.max_dist,
                    "loop": snd.looped, "cat": snd.cat
                }),
            );
        }
    }
    std::fs::write(&registry, serde_json::to_string_pretty(&reg).unwrap() + "\n").expect("write registry");
    if let Some(p) = preview {
        std::fs::write(&p, wav_bytes(&all, 1)).expect("write preview");
        println!("preview {p}: {:.1}s", all.len() as f32 / SR);
    }
    println!("sfxgen: {files} files, {} ids in {registry}, {bad} problems", reg.len());
    if bad > 0 {
        std::process::exit(1);
    }
}
