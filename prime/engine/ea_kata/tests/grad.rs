#![cfg(feature = "grad")]
//! What these tests prove about `grad.rs`.
//! On a small hand-made body, a box on the floor with a rod on a ball joint and a tip on a hinge (always):
//! - the slopes from running the simulator backward, from `Dual` and from central differences agree, for
//!   kp, kd, strength and range ends, with a muscle held back by its strength and two joints against
//!   their range;
//! - the forward pass is the simulator, bit for bit; names come in the order of the settings; `shift`
//!   moves settings the way it says;
//! - bad input gives a message and never stops the program.
//! On `anat::humanoid` (ONLY with the feature `anat`: `--features "grad anat"`; with `--features grad`
//! alone these four tests are not built, and they are the ones DESIGN.md asks for):
//! - on a 0.25 s rollout of the standing humanoid whose arms move, feet on the floor, the three ways
//!   agree for kp and kd of six joints (what each step of the differences reaches is printed);
//! - each part of the loss alone, and every kind of setting, has the right slope;
//! - plain gradient descent on legs made three times too soft cuts the loss by more than half within ten
//!   rounds;
//! - how long one gradient of 60 frames takes and how long the tape of one step is (printed).
//! Lines that start with "GRAD|" are the numbers the report quotes (run with `-- --nocapture`).
use ea_kata::geom;
use ea_kata::grad::*;
use ea_kata::sim::*;
use ea_kata::spec::{BodySpec, Contact, Joint, Link, Pose, Shape};
use std::f64::consts::PI;

// ---------------------------------------------------------------- helpers

/// The biggest size in a list
fn top(a: &[f64]) -> f64 {
    a.iter().fold(0.0, |m: f64, x| m.max(x.abs()))
}

/// How far two lists of slopes are apart: the worst |a - b| over the bigger of the two sizes. A slope
/// smaller than a millionth of the biggest slope of the lists is measured against that millionth
fn apart(a: &[f64], b: &[f64]) -> f64 {
    assert_eq!(a.len(), b.len());
    let floor = 1e-6 * top(a).max(top(b));
    a.iter()
        .zip(b)
        .map(|(x, y)| {
            let size = x.abs().max(y.abs()).max(floor);
            if size == 0.0 { 0.0 } else { (x - y).abs() / size }
        })
        .fold(0.0, f64::max)
}

/// `apart`, and which slope of the list is the worst one
#[cfg(feature = "anat")]
fn worst(a: &[f64], b: &[f64]) -> (f64, usize) {
    let floor = 1e-6 * top(a).max(top(b));
    let mut found = (0.0, 0);
    for (k, (x, y)) in a.iter().zip(b).enumerate() {
        let size = x.abs().max(y.abs()).max(floor);
        let d = if size == 0.0 { 0.0 } else { (x - y).abs() / size };
        if d > found.0 {
            found = (d, k);
        }
    }
    found
}

/// The same with no floor: every slope against its own size
#[cfg(feature = "anat")]
fn apart_each(a: &[f64], b: &[f64]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(x, y)| {
            let size = x.abs().max(y.abs());
            if size == 0.0 { 0.0 } else { (x - y).abs() / size }
        })
        .fold(0.0, f64::max)
}

/// From 0 to 1 with a soft start and a soft end
fn ease(t: f64) -> f64 {
    0.5 - 0.5 * (PI * t.clamp(0.0, 1.0)).cos()
}

/// A hinge's turn by `angle`
#[cfg(feature = "anat")]
fn bend(spec: &BodySpec, link: usize, angle: f64) -> geom::Q4 {
    match &spec.links[link].joint {
        Joint::Hinge { axis } => geom::qaxis(*axis, angle),
        _ => panic!("link {link} is not a hinge"),
    }
}

// ---------------------------------------------------------------- a small body

/// A 10 kg box on four corner points, a 4 kg rod standing on it on a ball joint and a 2 kg tip on a
/// hinge at the rod's end
fn small() -> BodySpec {
    let corner = |x: f64, z: f64| Contact { at: [x, 0.0, z], r: 0.0, mu: 0.9 };
    let limit = [[-1.0, 1.0]; 3];
    let base = Link {
        name: "pelvis".into(),
        parent: None,
        joint: Joint::Free,
        anchor: [0.0, 0.1, 0.0],
        end: [0.0, 0.2, 0.0],
        point: [0.0, 0.1, 0.0],
        mass: 10.0,
        com: [0.0, 0.1, 0.0],
        shape: Shape::Box { lo: [-0.2, 0.0, -0.15], hi: [0.2, 0.2, 0.15] },
        twist: 1,
        limit,
        kp: 0.0,
        kd: 0.0,
        strength: 0.0,
        contacts: vec![corner(-0.2, -0.15), corner(0.2, -0.15), corner(-0.2, 0.15), corner(0.2, 0.15)],
    };
    let rod = Link {
        name: "spine".into(),
        parent: Some(0),
        joint: Joint::Ball,
        anchor: [0.0, 0.2, 0.0],
        end: [0.0, 0.6, 0.0],
        point: [0.0, 0.2, 0.0],
        mass: 4.0,
        com: [0.0, 0.4, 0.0],
        shape: Shape::Capsule { a: [0.0, 0.2, 0.0], b: [0.0, 0.6, 0.0], r: 0.04 },
        twist: 1,
        limit,
        kp: 60.0,
        kd: 6.0,
        strength: 40.0,
        contacts: vec![],
    };
    let tip = Link {
        name: "head".into(),
        parent: Some(1),
        joint: Joint::Hinge { axis: [1.0, 0.0, 0.0] },
        anchor: [0.0, 0.6, 0.0],
        end: [0.0, 0.9, 0.0],
        point: [0.0, 0.6, 0.0],
        mass: 2.0,
        com: [0.0, 0.75, 0.0],
        shape: Shape::Capsule { a: [0.0, 0.6, 0.0], b: [0.0, 0.9, 0.0], r: 0.03 },
        twist: 1,
        limit,
        kp: 20.0,
        kd: 2.0,
        strength: 15.0,
        contacts: vec![],
    };
    BodySpec { name: "small".into(), links: vec![base, rod, tip], stature: 0.9, mass: 16.0 }
}

/// Targets for the small body: the rod leans sideways and forward and the tip bends, one pose per frame
fn lean(spec: &BodySpec, frames: usize) -> Vec<Pose> {
    (0..frames)
        .map(|f| {
            let s = ease((f + 1) as f64 / frames as f64);
            let mut p = Pose::rest(spec);
            p.rot[1] = geom::qmul(geom::qaxis(geom::Z, 0.6 * s), geom::qaxis(geom::X, 0.3 * s));
            p.rot[2] = geom::qaxis(geom::X, 0.5 * s);
            p
        })
        .collect()
}

#[test]
fn the_three_ways_agree_on_a_small_body() {
    let spec = small();
    let mut params = Params::<f64>::from_spec(&spec);
    // both ranges end long before the targets do, so both range springs come in on the way (the rod,
    // on its weak muscle, leans about 0.15 rad in these 0.2 s)
    params.hi[2].x = 0.2;
    params.hi[1].z = 0.05;
    // and the rod's muscle is too weak for the lean: its torque passes half of this strength, where
    // the cut begins (sim::KNEE), so the strength is in the slopes
    params.strength[1] = 16.0;
    let poses = lean(&spec, 12);
    let rollout = Rollout::follow(&spec, &Pose::rest(&spec), &poses, 8).unwrap();
    let loss = Loss { w_track: 1.0, w_root: 10.0, w_effort: 1.0, w_smooth: 1.0 };
    let wrt = Wrt::named(&spec, &["spine", "head"], &["kp", "kd", "strength", "limit"]).unwrap();
    assert_eq!(wrt.len(), 3 + 6 + 3 + 2);

    let back = grad(&spec, &params, &rollout, &poses, &loss, &wrt).unwrap();
    let fwd = grad_forward(&spec, &params, &rollout, &poses, &loss, &wrt).unwrap();
    assert_eq!(back.loss, fwd.loss);
    assert_eq!(back.steps, 96);
    assert!(back.cut_steps > 0, "the rod's muscle was meant to reach its strength");
    assert!(back.grad.iter().all(|g| g.is_finite()));
    assert!(top(&back.grad) > 0.0);
    let dual = apart(&back.grad, &fwd.grad);
    let mut best = f64::INFINITY;
    let mut line = String::new();
    for eps in [1e-4, 1e-5, 1e-6, 1e-7] {
        let diff = grad_diff(&spec, &params, &rollout, &poses, &loss, &wrt, eps).unwrap();
        let d = apart(&back.grad, &diff.grad);
        line += &format!(" eps {eps:.0e}: {d:.1e};");
        best = best.min(d);
    }
    println!(
        "GRAD| small body, 96 steps, {} settings, muscle cut in {} steps: loss {:.5}, biggest slope {:.3e}",
        wrt.len(),
        back.cut_steps,
        back.loss,
        top(&back.grad)
    );
    println!("GRAD| small body: tape against Dual {dual:.1e}; tape against differences{line}");
    for (name, (a, b)) in back.names.iter().zip(back.grad.iter().zip(&fwd.grad)) {
        println!("GRAD|   {name:16} tape {a:+.9e}  dual {b:+.9e}");
    }
    assert!(dual < 1e-7, "the tape and Dual are {dual:.2e} apart");
    assert!(best < 1e-4, "the tape and the differences are {best:.2e} apart at best");
    // the range ends that are in use have a slope, and a strength that matters has one
    assert!(back.of("head.hi").unwrap() != 0.0);
    assert!(back.of("spine.hi.z").unwrap() != 0.0);
    assert!(back.of("spine.strength").unwrap() != 0.0);
    // a range end the joint never comes near has none
    assert_eq!(back.of("spine.lo.y"), Some(0.0));
    assert_eq!(back.of("spine.gain"), None);
}

#[test]
fn the_forward_pass_is_the_simulator_and_the_names_are_in_order() {
    let spec = small();
    let params = Params::<f64>::from_spec(&spec);
    let poses = lean(&spec, 6);
    let rollout = Rollout::follow(&spec, &Pose::rest(&spec), &poses, 8).unwrap();
    assert_eq!((rollout.frames(), rollout.steps()), (6, 48));
    let loss = Loss::default();
    let out = forward(&spec, &params, &rollout, &poses, &loss).unwrap();
    let mut sim = Sim::with_params(&spec, params.clone()).unwrap();
    for c in &rollout.controls {
        sim.frame(c, params.h * 8.0, 8).unwrap();
    }
    assert_eq!(sim.state, out.end, "the rollout and the simulator must end in the very same state");
    assert_eq!(sim.contacts, out.contacts);
    assert_eq!(out.poses.len(), 6);
    assert_eq!(out.poses[5], out.end.to_pose());
    assert!((out.parts.total() - out.loss).abs() < 1e-15);
    assert!(out.loss > 0.0 && out.parts.track > 0.0 && out.parts.effort > 0.0 && out.parts.smooth > 0.0);

    // a rollout that goes on from a Sim gives what the Sim gives
    let more = Rollout::from_sim(&sim, rollout.controls.clone(), 8);
    let on = forward(&spec, &params, &more, &poses, &loss).unwrap();
    for c in &rollout.controls {
        sim.frame(c, params.h * 8.0, 8).unwrap();
    }
    assert_eq!(sim.state, on.end);

    // names and order
    let wrt = Wrt::named(&spec, &["head", "spine"], &["kd", "limit", "kp"]).unwrap();
    let names = wrt.names(&spec);
    let want = [
        "head.kd", "head.lo", "head.hi", "head.kp", "spine.kd", "spine.lo.x", "spine.lo.y", "spine.lo.z", "spine.hi.x",
        "spine.hi.y", "spine.hi.z", "spine.kp",
    ];
    assert_eq!(names, want);
    let g = grad(&spec, &params, &rollout, &poses, &loss, &wrt).unwrap();
    assert_eq!(g.names, want);
    assert_eq!(g.grad.len(), want.len());
    assert_eq!(g.loss, out.loss);
    assert_eq!(g.log, [true, false, false, true, true, false, false, false, false, false, false, true]);
    let per = g.per_doubling();
    assert!((per[0] - g.grad[0] * 2f64.ln()).abs() < 1e-18 && per[1] == g.grad[1]);
    // no settings: the loss alone
    let none = grad(&spec, &params, &rollout, &poses, &loss, &Wrt::new()).unwrap();
    assert!(none.grad.is_empty() && none.loss == out.loss);

    // shift: muscles by a factor, range ends by an amount, and nothing on an error
    let w = Wrt::new().add(1, Setting::Kp).add(2, Setting::Hi(0));
    let mut p = params.clone();
    w.shift(&mut p, &[2f64.ln(), -0.25]).unwrap();
    assert!((p.kp[1] - 2.0 * params.kp[1]).abs() < 1e-12);
    assert!((p.hi[2].x - (params.hi[2].x - 0.25)).abs() < 1e-15);
    assert_eq!(w.values(&p), vec![p.kp[1], p.hi[2].x]);
    let was = p.clone();
    assert!(w.shift(&mut p, &[0.1]).is_err());
    assert!(w.shift(&mut p, &[0.1, f64::NAN]).is_err());
    assert_eq!(p, was);
}

#[test]
fn bad_input_gives_a_message_and_never_stops_the_program() {
    let spec = small();
    let params = Params::<f64>::from_spec(&spec);
    let poses = lean(&spec, 3);
    let rollout = Rollout::follow(&spec, &Pose::rest(&spec), &poses, 4).unwrap();
    let loss = Loss::default();
    let wrt = Wrt::named(&spec, &["spine"], &["kp"]).unwrap();
    let ask = |p: &Params<f64>, r: &Rollout, refs: &[Pose], l: &Loss, w: &Wrt| {
        let a = grad(&spec, p, r, refs, l, w);
        let b = grad_forward(&spec, p, r, refs, l, w);
        let c = grad_diff(&spec, p, r, refs, l, w, 1e-6);
        assert!(a.is_err() && b.is_err() && c.is_err(), "all three must refuse");
        a.unwrap_err()
    };
    // a reference pose too few
    assert!(ask(&params, &rollout, &poses[..2], &loss, &wrt).contains("reference"));
    // a reference pose of another body
    let mut other = poses.clone();
    other[1].rot.pop();
    assert!(ask(&params, &rollout, &other, &loss, &wrt).contains("reference pose 1"));
    // no steps, no frames
    let mut r = rollout.clone();
    r.substeps = 0;
    assert!(ask(&params, &r, &poses, &loss, &wrt).contains("steps"));
    let mut r = rollout.clone();
    r.controls.clear();
    assert!(ask(&params, &r, &[], &loss, &wrt).contains("frames"));
    // contacts of another body
    let mut r = rollout.clone();
    r.contacts = Contacts::new(2);
    assert!(ask(&params, &r, &poses, &loss, &wrt).contains("floor points"));
    // a control of another body
    let mut r = rollout.clone();
    r.controls[2].target.pop();
    assert!(ask(&params, &r, &poses, &loss, &wrt).contains("frame 2"));
    // the root has no muscle; a link that is not there
    assert!(ask(&params, &rollout, &poses, &loss, &Wrt::new().add(0, Setting::Kp)).contains("root"));
    assert!(ask(&params, &rollout, &poses, &loss, &Wrt::new().add(7, Setting::Kd)).contains("link 7"));
    // a setting at zero has no slope per doubling
    let mut p = params.clone();
    p.kd[1] = 0.0;
    assert!(ask(&p, &rollout, &poses, &loss, &Wrt::new().add(1, Setting::Kd)).contains("zero"));
    // a hinge has one range angle; the same setting twice
    assert!(ask(&params, &rollout, &poses, &loss, &Wrt::new().add(2, Setting::Lo(1))).contains("hinge"));
    assert!(ask(&params, &rollout, &poses, &loss, &Wrt::new().add(1, Setting::Kp).add(1, Setting::Kp)).contains("twice"));
    // a weight below zero
    let l = Loss { w_effort: -1.0, ..loss };
    assert!(ask(&params, &rollout, &poses, &l, &wrt).contains("w_effort"));
    // names that are not there
    assert!(Wrt::named(&spec, &["knee"], &["kp"]).unwrap_err().contains("spine"));
    assert!(Wrt::named(&spec, &["spine"], &["stiffness"]).unwrap_err().contains("strength"));
    assert!(Wrt::named(&spec, &["pelvis"], &["kp"]).unwrap_err().contains("root"));
    // a step of the differences that is not above zero
    assert!(grad_diff(&spec, &params, &rollout, &poses, &loss, &wrt, 0.0).is_err());
    // poses of another body
    assert!(Rollout::follow(&spec, &other[1], &poses, 4).is_err());
    // a rollout that blows up says so (a start far below the floor at a huge speed)
    let mut r = rollout.clone();
    r.start.v[4] = 1e200;
    r.start.v[0] = 1e200;
    let e = grad(&spec, &params, &r, &poses, &loss, &wrt);
    assert!(e.is_err(), "a rollout that blows up must give an error");
    // and the good input still works after all that
    assert!(grad(&spec, &params, &rollout, &poses, &loss, &wrt).is_ok());
}

// ---------------------------------------------------------------- the humanoid

#[cfg(feature = "anat")]
mod human {
    use super::*;
    use ea_kata::anat::{Anat, Sex, humanoid};
    use std::time::Instant;

    fn body() -> BodySpec {
        humanoid(&Anat::adult(1.78, 75.0, Sex::Male))
    }

    /// Standing, the left arm reaching forward with its elbow bending and the right arm lifting out
    /// sideways: the pose at the end of each of the first `frames` frames of a move `whole` frames long
    fn reach(spec: &BodySpec, frames: usize, whole: usize, size: f64) -> Vec<Pose> {
        let id = |name: &str| spec.find(name).unwrap();
        (0..frames)
            .map(|f| {
                let s = size * ease((f + 1) as f64 / whole as f64);
                let mut p = Pose::rest(spec);
                p.rot[id("upperarm.L")] = geom::qaxis(geom::X, -0.6 * s);
                p.rot[id("forearm.L")] = bend(spec, id("forearm.L"), 0.8 * s);
                p.rot[id("upperarm.R")] = geom::qaxis(geom::Z, -0.4 * s);
                p
            })
            .collect()
    }

    /// A knee bend: hips, knees and ankles fold by `deep`, twice `deep` and `deep` radians with the
    /// trunk upright and the soles flat, and the pelvis comes down so that the ankles stay where they
    /// stood. One pose per frame
    fn knee_bend(spec: &BodySpec, frames: usize, deep: f64) -> Vec<Pose> {
        let id = |name: &str| spec.find(name).unwrap();
        let at = |name: &str| spec.links[id(name)].anchor;
        let rest = Pose::rest(spec);
        let ankle = |p: &Pose| -> geom::V3 {
            let thigh = geom::qmul(p.rot[0], p.rot[id("thigh.L")]);
            let shin = geom::qmul(thigh, p.rot[id("shin.L")]);
            let hip = geom::add(p.root, geom::qrot(p.rot[0], geom::sub(at("thigh.L"), spec.links[0].anchor)));
            let knee = geom::add(hip, geom::qrot(thigh, geom::sub(at("shin.L"), at("thigh.L"))));
            geom::add(knee, geom::qrot(shin, geom::sub(at("foot.L"), at("shin.L"))))
        };
        let stood = ankle(&rest);
        (0..frames)
            .map(|f| {
                let a = deep * ease((f + 1) as f64 / frames as f64);
                let mut p = rest.clone();
                for side in [".L", ".R"] {
                    p.rot[id(&format!("thigh{side}"))] = geom::qaxis(geom::X, -a);
                    p.rot[id(&format!("shin{side}"))] = bend(spec, id(&format!("shin{side}")), 2.0 * a);
                    p.rot[id(&format!("foot{side}"))] = geom::qaxis(geom::X, -a);
                }
                p.root = geom::add(p.root, geom::sub(stood, ankle(&p)));
                p
            })
            .collect()
    }

    #[test]
    fn the_three_ways_agree_on_the_standing_reaching_humanoid() {
        let spec = body();
        let params = Params::<f64>::from_spec(&spec);
        // 15 frames of 8 steps: 0.25 s
        let poses = reach(&spec, 15, 15, 0.5);
        let rollout = Rollout::follow(&spec, &Pose::rest(&spec), &poses, 8).unwrap();
        assert!((rollout.steps() as f64 * params.h - 0.25).abs() < 1e-12);
        let loss = Loss::default();
        let joints = ["upperarm.L", "forearm.L", "clavicle.L", "spine", "thigh.L", "shin.L"];
        let wrt = Wrt::named(&spec, &joints, &["kp", "kd"]).unwrap();
        assert_eq!(wrt.len(), 12);

        let back = grad(&spec, &params, &rollout, &poses, &loss, &wrt).unwrap();
        let fwd = grad_forward(&spec, &params, &rollout, &poses, &loss, &wrt).unwrap();
        // the feet carry the body the whole time: the floor is in every step's slopes
        let end = forward(&spec, &params, &rollout, &poses, &loss).unwrap();
        let down = end.contacts.on.iter().filter(|on| **on).count();
        assert!(down >= 8, "the humanoid should stand on its soles ({down} floor points down)");
        assert!((end.end.root_pos.y - spec.links[0].anchor[1]).abs() < 0.02, "the humanoid should still stand");

        let dual = apart(&back.grad, &fwd.grad);
        println!(
            "GRAD| humanoid 0.25 s (120 steps), kp and kd of six joints: loss {:.6} (track {:.6}, root {:.6}, effort {:.6}, \
             smooth {:.6}); {} floor points down; muscle cut in {} steps, floor point let go in {} steps",
            back.loss, back.parts.track, back.parts.root, back.parts.effort, back.parts.smooth, down, back.cut_steps, back.lifted_steps
        );
        let mut best = (f64::INFINITY, 0.0, 0.0);
        let mut at_6 = f64::INFINITY;
        let mut shown = Vec::new();
        for eps in [1e-3, 1e-4, 1e-5, 1e-6, 1e-7] {
            let diff = grad_diff(&spec, &params, &rollout, &poses, &loss, &wrt, eps).unwrap();
            let (d, each) = (apart(&back.grad, &diff.grad), apart_each(&back.grad, &diff.grad));
            println!("GRAD| humanoid: tape against differences with step {eps:.0e}: {d:.2e} (every slope against its own size: {each:.2e})");
            if d < best.0 {
                best = (d, eps, each);
            }
            if eps == 1e-6 {
                at_6 = d;
                shown = diff.grad.clone();
            }
        }
        println!(
            "GRAD| humanoid: tape against Dual {dual:.2e} (every slope against its own size: {:.2e}); best differences {:.2e} at \
             step {:.0e}",
            apart_each(&back.grad, &fwd.grad),
            best.0,
            best.1
        );
        for (k, name) in back.names.iter().enumerate() {
            println!("GRAD|   {name:14} tape {:+.8e}  dual {:+.8e}  diff(1e-6) {:+.8e}", back.grad[k], fwd.grad[k], shown[k]);
        }
        assert!(top(&back.grad) > 0.0 && back.grad.iter().all(|g| g.is_finite() && *g != 0.0));
        assert!(dual < 1e-7, "the tape and Dual are {dual:.2e} apart");
        assert!(at_6 < 1e-4, "the tape and the differences (step 1e-6) are {at_6:.2e} apart");
    }

    #[test]
    fn each_part_of_the_loss_and_each_kind_of_setting_has_the_right_slope() {
        let spec = body();
        let id = |name: &str| spec.find(name).unwrap();
        let mut params = Params::<f64>::from_spec(&spec);
        // a weak left shoulder (its muscle is held back by its strength), a right elbow that starts below
        // its range and a right shoulder that starts above its range in one of its swing angles
        params.strength[id("upperarm.L")] = 6.0;
        params.lo[id("forearm.R")].x = 0.1;
        params.hi[id("upperarm.R")].x = -0.05;
        let poses = reach(&spec, 6, 6, 0.6);
        let rollout = Rollout::follow(&spec, &Pose::rest(&spec), &poses, 8).unwrap();
        let wrt = Wrt::named(&spec, &["upperarm.L", "shin.L"], &["kp", "kd", "strength"])
            .unwrap()
            .add(id("forearm.R"), Setting::Lo(0))
            .add(id("upperarm.R"), Setting::Hi(0))
            .add(id("upperarm.R"), Setting::Lo(2));
        let zero = Loss { w_track: 0.0, w_root: 0.0, w_effort: 0.0, w_smooth: 0.0 };
        let cases = [
            ("track", Loss { w_track: 1.0, ..zero }),
            ("root", Loss { w_root: 10.0, ..zero }),
            ("effort", Loss { w_effort: 1.0, ..zero }),
            ("smooth", Loss { w_smooth: 1.0, ..zero }),
        ];
        for (name, loss) in cases {
            let back = grad(&spec, &params, &rollout, &poses, &loss, &wrt).unwrap();
            let fwd = grad_forward(&spec, &params, &rollout, &poses, &loss, &wrt).unwrap();
            let dual = apart(&back.grad, &fwd.grad);
            let mut best = f64::INFINITY;
            let mut line = String::new();
            for eps in [1e-4, 3e-5, 1e-5, 3e-6, 1e-6, 1e-7] {
                let diff = grad_diff(&spec, &params, &rollout, &poses, &loss, &wrt, eps).unwrap();
                let (d, k) = worst(&back.grad, &diff.grad);
                line += &format!(" step {eps:.0e}: {d:.1e} ({} {:+.3e} / {:+.3e});", back.names[k], back.grad[k], diff.grad[k]);
                best = best.min(d);
            }
            println!(
                "GRAD| part {name:6} alone (48 steps, cut in {}): loss {:.3e}, biggest slope {:.3e}; tape against Dual {dual:.1e}; \
                 against differences{line}",
                back.cut_steps,
                back.loss,
                top(&back.grad)
            );
            assert!(back.cut_steps > 0, "the weak shoulder was meant to reach its strength");
            assert!(back.loss > 0.0 && top(&back.grad) > 0.0);
            assert!(dual < 1e-7, "{name}: the tape and Dual are {dual:.2e} apart");
            assert!(best < 1e-4, "{name}: the tape and the differences are {best:.2e} apart at best");
            // only this part is in the loss
            let p = back.parts;
            let others = p.total() - [p.track, p.root, p.effort, p.smooth][cases.iter().position(|c| c.0 == name).unwrap()];
            assert_eq!(others, 0.0);
            // a range end the joint is against has a slope, one it never comes near has none
            assert!(back.of("forearm.R.lo").unwrap() != 0.0, "{name}");
            assert!(back.of("upperarm.R.hi.x").unwrap() != 0.0, "{name}");
            assert_eq!(back.of("upperarm.R.lo.z"), Some(0.0), "{name}");
        }
    }

    #[test]
    fn descent_stiffens_legs_that_were_made_three_times_too_soft() {
        let spec = body();
        let id = |name: &str| spec.find(name).unwrap();
        let legs = ["thigh.L", "thigh.R", "shin.L", "shin.R"];
        let good = Params::<f64>::from_spec(&spec);
        let mut params = good.clone();
        for name in legs {
            params.kp[id(name)] /= 3.0;
        }
        // a slow knee bend, 45 frames (0.75 s), hips and ankles folding 0.25 rad and the knees 0.5 rad
        let poses = knee_bend(&spec, 45, 0.25);
        let rollout = Rollout::follow(&spec, &Pose::rest(&spec), &poses, 8).unwrap();
        let loss = Loss::default();
        let wrt = Wrt::named(&spec, &legs, &["kp", "kd"]).unwrap();
        let sound = forward(&spec, &good, &rollout, &poses, &loss).unwrap();

        let mut out = grad(&spec, &params, &rollout, &poses, &loss, &wrt).unwrap();
        let first = out.loss;
        // plain descent in log space, one rate for all rounds: the first round moves the setting with the
        // steepest slope by 0.7 (a factor of two)
        let rate = 0.7 / top(&out.grad);
        println!(
            "GRAD| descent: loss with anat's own legs {:.5}; with hip and knee kp divided by 3: {:.5} (track {:.5}, root {:.5}, \
             effort {:.5}, smooth {:.5}); rate {:.3}",
            sound.loss, first, out.parts.track, out.parts.root, out.parts.effort, out.parts.smooth, rate
        );
        let mut half_at = None;
        let mut losses = vec![first];
        for round in 1..=10 {
            let by: Vec<f64> = out.grad.iter().map(|g| -rate * g).collect();
            wrt.shift(&mut params, &by).unwrap();
            out = grad(&spec, &params, &rollout, &poses, &loss, &wrt).unwrap();
            losses.push(out.loss);
            if half_at.is_none() && out.loss < 0.5 * first {
                half_at = Some(round);
            }
            println!(
                "GRAD| descent round {round:2}: loss {:.5} ({:.1} % of the start), biggest slope {:.3e}",
                out.loss,
                100.0 * out.loss / first,
                top(&out.grad)
            );
        }
        for (name, x) in out.names.iter().zip(wrt.values(&params)) {
            let (link, what) = wrt.items[out.names.iter().position(|n| n == name).unwrap()];
            let was = if what == Setting::Kp { good.kp[link] } else { good.kd[link] };
            println!("GRAD|   {name:12} ends at {x:9.2} (anat's own {was:9.2})");
        }
        println!("GRAD| descent: below half of the start after round {half_at:?}; after ten rounds {:.1} %", 100.0 * losses[10] / first);
        assert!(losses[10] < 0.5 * first, "ten rounds of descent left {:.1} % of the loss", 100.0 * losses[10] / first);
        assert!(half_at.is_some());
    }

    #[test]
    fn one_gradient_of_sixty_frames_is_timed() {
        let spec = body();
        let params = Params::<f64>::from_spec(&spec);
        let poses = reach(&spec, 60, 60, 1.0);
        let rollout = Rollout::follow(&spec, &Pose::rest(&spec), &poses, 8).unwrap();
        assert_eq!(rollout.steps(), 480);
        let names: Vec<&str> = spec.links.iter().skip(1).map(|l| l.name.as_str()).collect();
        let wrt = Wrt::named(&spec, &names, &["kp", "kd"]).unwrap();
        let loss = Loss::default();
        let mut best = f64::INFINITY;
        let mut out = None;
        for _ in 0..3 {
            let clock = Instant::now();
            let g = grad(&spec, &params, &rollout, &poses, &loss, &wrt).unwrap();
            best = best.min(clock.elapsed().as_secs_f64());
            // the same inputs give the same slopes, bit for bit
            if let Some(before) = &out {
                assert_eq!(before, &g);
            }
            out = Some(g);
        }
        let out = out.unwrap();
        let mut plain = f64::INFINITY;
        for _ in 0..3 {
            let clock = Instant::now();
            let f = forward(&spec, &params, &rollout, &poses, &loss).unwrap();
            plain = plain.min(clock.elapsed().as_secs_f64());
            assert_eq!(f.loss, out.loss);
        }
        println!(
            "GRAD| one gradient of 60 frames (480 steps, {} settings): {:.0} ms (best of 3); the plain rollout {:.1} ms; \
             so {:.0} times a plain rollout, {:.2} ms a step backward",
            wrt.len(),
            best * 1e3,
            plain * 1e3,
            best / plain,
            (best - plain) * 1e3 / 480.0
        );
        println!(
            "GRAD| the tape of one step: {} nodes at most ({:.2} MB at {} bytes a node); loss {:.5}; muscle cut in {} steps",
            out.tape_nodes,
            (out.tape_nodes * ea_kata::ad::tape::NODE_BYTES) as f64 / 1e6,
            ea_kata::ad::tape::NODE_BYTES,
            out.loss,
            out.cut_steps
        );
        assert!(out.tape_nodes > 1000);
        assert!(out.grad.iter().all(|g| g.is_finite()));
        assert!(best < 2.0, "one gradient of 60 frames took {best:.2} s (the aim is under 2 s)");
    }
}
