//! Equal-power loop-region crossfade math, shared by the engine music player (src/audio.rs) and
//! `sfxgen --seam` (the offline seam proof), so the proof renders exactly what the game plays.
//! A looping track plays [0, loop_end); `crossfade` s before loop_end a successor voice starts at
//! loop_start; the tail fades out with cos, the successor fades in with sin (cos^2 + sin^2 = 1).
use std::f32::consts::FRAC_PI_2;

/// sin ramp 0 -> 1 over x in [0, 1].
pub fn fade_in(x: f32) -> f32 {
    (x.clamp(0.0, 1.0) * FRAC_PI_2).sin()
}

/// cos ramp 1 -> 0 over x in [0, 1].
pub fn fade_out(x: f32) -> f32 {
    (x.clamp(0.0, 1.0) * FRAC_PI_2).cos()
}

/// Gain of one music voice `pos` seconds into its file. `entry` is where the voice started (0, or
/// loop_start for a successor); a successor fades in over `xf`, every voice fades out over the last
/// `xf` before `loop_end` and is silent from loop_end on.
pub fn loop_gain(pos: f32, entry: f32, loop_end: f32, xf: f32, successor: bool) -> f32 {
    if pos >= loop_end {
        return 0.0;
    }
    let mut g = 1.0;
    if xf > 0.0 {
        if successor {
            g *= fade_in((pos - entry) / xf);
        }
        if pos > loop_end - xf {
            g *= fade_out((pos - (loop_end - xf)) / xf);
        }
    }
    g
}

/// The file position at which the successor must start: `crossfade` s before loop_end.
pub fn successor_due(pos: f32, loop_end: f32, xf: f32) -> bool {
    pos >= loop_end - xf.max(0.0)
}
