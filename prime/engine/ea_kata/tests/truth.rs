#![cfg(feature = "sim")]
//! PHYSICS TRUTH TESTS: the simulator against answers known from physics, not from its own code.
//! Every test prints one line: TRUTH <name>: expected <x>, measured <y>, error <e>, tolerance <t>.
//! Tolerances were chosen from the physics and the step size before the first run and are not changed.
//! A truth the simulator fails stays in, marked #[ignore = "FAULT: ..."].
//! Run with `--features "sim anat" --test truth -- --nocapture`.
#![allow(dead_code)]
use ea_kata::geom::{self, IDENT, V3};
use ea_kata::math::Vec3;
use ea_kata::sim::*;
use ea_kata::spec::{BodySpec, Contact, Joint, Link, Pose, Shape};

const G: f64 = 9.81;

fn truth(name: &str, expected: f64, measured: f64, error: f64, tolerance: f64) {
    println!("TRUTH {name}: expected {expected:.9e}, measured {measured:.9e}, error {error:.3e}, tolerance {tolerance:.3e}");
}

/// A box of mass `m` with half sizes `half`, its joint (and centre of mass) at its middle, standing with
/// its underside on y = 0, on four corner points with friction `mu`
fn brick(m: f64, half: V3, mu: f64) -> BodySpec {
    let (hx, hy, hz) = (half[0], half[1], half[2]);
    let corner = |x: f64, z: f64| Contact { at: [x, 0.0, z], r: 0.0, mu };
    let link = Link {
        name: "pelvis".into(),
        parent: None,
        joint: Joint::Free,
        anchor: [0.0, hy, 0.0],
        end: [0.0, 2.0 * hy, 0.0],
        point: [0.0, hy, 0.0],
        mass: m,
        com: [0.0, hy, 0.0],
        shape: Shape::Box { lo: [-hx, 0.0, -hz], hi: [hx, 2.0 * hy, hz] },
        twist: 1,
        limit: [[-3.0, 3.0]; 3],
        kp: 0.0,
        kd: 0.0,
        strength: 0.0,
        contacts: vec![corner(-hx, -hz), corner(hx, -hz), corner(-hx, hz), corner(hx, hz)],
    };
    BodySpec { name: "brick".into(), links: vec![link], stature: 2.0 * hy, mass: m }
}

/// The brick let go at rest (or thrown with `vel`) from height `y0`, stepped `steps` times at step `h`
fn thrown(y0: f64, vel: V3, h: f64, steps: usize) -> Sim {
    let spec = brick(10.0, [0.2, 0.1, 0.15], 0.6);
    let mut sim = Sim::new(&spec).unwrap();
    sim.set_pose(&Pose { root: [0.0, y0, 0.0], rot: vec![IDENT] });
    sim.state.set_root_vel(Vec3::new(vel[0], vel[1], vel[2]), Vec3::zero());
    sim.params.h = h;
    let control = sim.rest_control();
    for _ in 0..steps {
        sim.step(&control).unwrap();
    }
    sim
}

/// 1. A body let go at rest is at y0 - g t t / 2 after t.
#[test]
fn free_fall() {
    let (y0, t) = (10.0, 0.5);
    let want = y0 - 0.5 * G * t * t;
    // The documented scheme is semi-implicit Euler (dynamics.rs: velocity first, then the place with the
    // NEW velocity). Under a constant force that gives y_n = y0 - g h h n (n + 1) / 2, which is the exact
    // parabola less g t h / 2: the predicted error. The truth allows twice that.
    let predicted = |h: f64| 0.5 * G * t * h;
    let at = |h: f64, steps: usize| thrown(y0, [0.0; 3], h, steps).state.root_pos.y;
    let (h1, h2) = (STEP, 0.5 * STEP);
    let (e1, e2) = ((at(h1, 240) - want).abs(), (at(h2, 480) - want).abs());
    truth("free_fall", want, at(h1, 240), e1, 2.0 * predicted(h1));
    println!(
        "TRUTH free_fall (more): predicted error {:.6e} at 1/480 s; at half the step error {:.6e} (predicted {:.6e}); ratio of the two errors {:.4} (2 = first order, 4 = second)",
        predicted(h1),
        e2,
        predicted(h2),
        e1 / e2
    );
    assert!(e1 <= 2.0 * predicted(h1), "free fall is {e1} m off, the scheme predicts {}", predicted(h1));
    assert!(e2 <= 2.0 * predicted(h2), "free fall at half the step is {e2} m off, the scheme predicts {}", predicted(h2));
}

/// 2. Thrown sideways at 3 m/s, the sideways speed stays 3 m/s (no header documents air drag).
#[test]
fn projectile() {
    let sim = thrown(10.0, [3.0, 0.0, 0.0], STEP, 240);
    let (lin, _) = sim.state.root_vel();
    let vx = lin.x;
    // relative 1e-6, as the truth asks: nothing acts sideways in free flight, so only rounding may show
    let tol = 3.0e-6;
    truth("projectile", 3.0, vx, (vx - 3.0).abs(), tol);
    let x = sim.state.root_pos.x;
    println!("TRUTH projectile (more): sideways distance after 0.5 s {x:.9} m (1.5 expected), off by {:.3e}", (x - 1.5).abs());
    assert!((vx - 3.0).abs() <= tol, "sideways speed {vx} m/s after 0.5 s, 3 expected");
    assert!((x - 1.5).abs() <= 1.5e-6, "sideways distance {x} m, 1.5 expected");
}
