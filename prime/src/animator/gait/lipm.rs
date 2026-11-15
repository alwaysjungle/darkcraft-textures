//! gait/lipm.rs: the centre of mass, closed form. Walks: the periodic linear inverted pendulum (Kajita 2001),
//! x(t) = x0 cosh(wt) + (v0/w) sinh(wt), w = sqrt(g/z0), symmetric about the support foot. Runs: ballistic flight
//! plus a linear-spring stance dip (SLIP-lite). Capture point for stops: the COM settles over x + v/w.
pub const G: f64 = 9.81;
use std::f64::consts::PI;

pub fn omega(z0: f64) -> f64 { (G / z0.max(0.05)).sqrt() }

/// COM x relative to the support foot at time t of a step of ts seconds and length s (m), pendulum height z0 (m).
pub fn walk_x(t: f64, ts: f64, s: f64, z0: f64) -> f64 {
    let w = omega(z0);
    let x0 = -s / 2.0;
    let v0 = -x0 * w * (1.0 + (w * ts).cosh()) / (w * ts).sinh().max(1e-9);
    x0 * (w * t).cosh() + v0 / w * (w * t).sinh()
}

/// Surge: the LIPM COM minus uniform travel over step phase u in [0, 1) (m); 0 at both ends, so it loops.
pub fn surge(u: f64, ts: f64, s: f64, z0: f64) -> f64 { walk_x(u * ts, ts, s, z0) - (-s / 2.0 + s * u) }

/// Run vertical over step phase u (0 = touchdown), stance fraction c of the step: height relative to touchdown (m).
pub fn run_y(u: f64, ts: f64, c: f64) -> f64 {
    let tc = (c * ts).max(1e-3);
    let tf = (ts - tc).max(0.0);
    let vz = G * tf / 2.0;
    let t = u * ts;
    if t < tc { -vz * tc / PI * (PI * t / tc).sin() } else { let tt = t - tc; vz * tt - 0.5 * G * tt * tt }
}

/// Inverted-pendulum walk bob (m, peak to peak) for leg length l and step length s.
pub fn walk_bob(l: f64, s: f64) -> f64 { l * (1.0 - (1.0 - (s / (2.0 * l)).powi(2)).max(0.0).sqrt()) }

/// Capture-point stop: travel after the stop begins, from speed v (m/s), pendulum height z0 (m).
pub fn stop_travel(t: f64, v: f64, z0: f64) -> f64 { let w = omega(z0); v / w * (1.0 - (-w * t.max(0.0)).exp()) }
