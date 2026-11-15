#![cfg(feature = "hand")]
//! What these tests prove about `anat::hand_on`, the hand laid on a rig's own finger bones:
//! - the standard hand's own joints give the standard hand back;
//! - a rig whose hand lies another way at rest (arms out to the side) and is smaller gets the standard hand
//!   turned and sized to it, on either side, and the hand solver closes that hand on a handle with the SAME
//!   bends as the standard hand: nothing in the solver depends on which way a hand lies;
//! - a rig whose fingers have other lengths gets its own joints, exactly where it has them, and the solver
//!   still wraps a handle with it and holds a kilogram;
//! - a rig without palm bones gets fingers without them; a rig that lacks a joint is refused in plain words.
//! The numbers they print start with `HANDFIT|`.
use ea_kata::anat;
use ea_kata::geom::*;
use ea_kata::hand::*;
use ea_kata::spec::*;

const L: f64 = 0.19;
const FRAME: f64 = 1.0 / 60.0;

/// A rig's finger bones as `hand_on` takes them: the joints of `spec`, each `stretch` times as far from the
/// wrist, the whole turned by `turn`; `long` stretches the bones of the fingers after the knuckle once more
fn rig_joints(spec: &HandSpec, turn: Q4, stretch: f64, long: f64) -> Vec<(String, V3, f64)> {
    let mut out = Vec::new();
    for d in &spec.digits {
        let first = if d.palm_bone { 1 } else { 0 };
        let mut at = ZERO;
        for (k, j) in d.joints.iter().enumerate() {
            let to = d.joints.get(k + 1).map(|n| n.at).unwrap_or(d.tip);
            let grow = if k >= first { stretch * long } else { stretch };
            if k <= first {
                at = scale(j.at, stretch);
            }
            out.push((j.name.clone(), qrot(turn, at), dist(to, j.at) * grow));
            at = add(at, scale(sub(to, j.at), grow));
        }
    }
    out
}

fn grip(spec: &HandSpec, surface: &Surface, tension: f64) -> (HandSolver, HandPose) {
    let mut s = HandSolver::new(spec.clone());
    s.set(Intent { grip: Some(surface.clone()), tension, ..Intent::default() }).unwrap();
    let mut frames = 0;
    while !s.done() && frames < 4000 {
        s.step(FRAME);
        frames += 1;
    }
    let pose = s.step(FRAME);
    (s, pose)
}

#[test]
fn the_standard_hands_own_joints_give_it_back() {
    for side in [Side::Left, Side::Right] {
        let std = anat::hand(L, side);
        let same = anat::hand_on(side, &rig_joints(&std, IDENT, 1.0, 1.0)).unwrap();
        assert!((same.length - std.length).abs() < 1e-9, "{} against {}", same.length, std.length);
        assert!(dist(same.palm, std.palm) < 1e-9 && dist(same.normal, std.normal) < 1e-9 && dist(same.across, std.across) < 1e-9);
        assert_eq!(same.digits.len(), std.digits.len());
        for (a, b) in same.digits.iter().zip(&std.digits) {
            assert_eq!((a.name.as_str(), a.joints.len(), a.palm_bone), (b.name.as_str(), b.joints.len(), b.palm_bone));
            assert!(dist(a.tip, b.tip) < 1e-9, "{}: tip {:?} against {:?}", a.name, a.tip, b.tip);
            for (x, y) in a.joints.iter().zip(&b.joints) {
                assert_eq!(x.name, y.name);
                assert!(dist(x.at, y.at) < 1e-9 && dist(x.flex, y.flex) < 1e-9 && dist(x.spread, y.spread) < 1e-9, "{}: {x:?} against {y:?}", x.name);
                assert!(x.flex_range == y.flex_range && x.spread_range == y.spread_range && (x.r - y.r).abs() < 1e-9);
            }
        }
    }
}

#[test]
fn a_hand_that_lies_another_way_is_the_same_hand_turned() {
    for side in [Side::Left, Side::Right] {
        let std = anat::hand(0.9 * L, side);
        // arms out to the side, palms down and a little forward: nothing like the standard hand's lie
        let turn = qnorm(qmul(qaxis(Z, if side == Side::Left { 1.45 } else { -1.45 }), qmul(qaxis(Y, 0.3), qaxis(X, -0.2))));
        let rig = anat::hand_on(side, &rig_joints(&anat::hand(L, side), turn, 0.9, 1.0)).unwrap();
        assert!((rig.length - 0.9 * L).abs() < 1e-9);
        assert!(dist(rig.normal, qrot(turn, std.normal)) < 1e-9 && dist(rig.across, qrot(turn, std.across)) < 1e-9 && dist(rig.palm, qrot(turn, std.palm)) < 1e-9);
        for (a, b) in rig.digits.iter().zip(&std.digits) {
            assert!(dist(a.tip, qrot(turn, b.tip)) < 1e-9);
            for (x, y) in a.joints.iter().zip(&b.joints) {
                assert!(dist(x.at, qrot(turn, y.at)) < 1e-9 && dist(x.flex, qrot(turn, y.flex)) < 1e-9 && dist(x.spread, qrot(turn, y.spread)) < 1e-9, "{}", x.name);
            }
        }
        // the solver closes it on a handle exactly as it closes the standard hand
        let (s0, p0) = grip(&std, &Surface::handle(&std, 0.016, 0.26), 0.85);
        let (s1, p1) = grip(&rig, &Surface::handle(&rig, 0.016, 0.26), 0.85);
        let (b0, b1) = (bends(&std, &p0), bends(&rig, &p1));
        let mut worst = 0.0f64;
        for (d0, d1) in b0.iter().zip(&b1) {
            for (x, y) in d0.iter().zip(d1) {
                worst = worst.max((x[0] - y[0]).abs()).max((x[1] - y[1]).abs());
            }
        }
        let (r0, r1) = (s0.report(), s1.report());
        println!(
            "HANDFIT| {side:?} hand turned to a T-pose lie: bends differ by at most {:.5} deg from the standard hand's; contacts {} against {}, arch {:.2} against {:.2} deg, grip {:.0} against {:.0} N",
            worst.to_degrees(), r1.contacts.len(), r0.contacts.len(), r1.arch, r0.arch, r1.grip_force, r0.grip_force
        );
        assert!(worst.to_degrees() < 0.01, "the turned hand closes differently: {} degrees", worst.to_degrees());
        assert_eq!(r1.contacts.len(), r0.contacts.len());
        assert!(r1.holds == r0.holds && (r1.arch - r0.arch).abs() < 0.01);
    }
}

#[test]
fn a_rigs_own_finger_lengths_are_kept_and_the_hand_still_grips() {
    let std = anat::hand(L, Side::Left);
    let turn = qnorm(qmul(qaxis(Z, 1.3), qaxis(Y, -0.25)));
    for long in [0.88, 1.12] {
        let joints = rig_joints(&std, turn, 1.0, long);
        let rig = anat::hand_on(Side::Left, &joints).unwrap();
        // every joint is where the rig has it, and each bone runs along the rig's bone
        for d in &rig.digits {
            for (k, j) in d.joints.iter().enumerate() {
                let given = joints.iter().find(|g| g.0 == j.name).unwrap();
                assert!(dist(j.at, given.1) < 1e-12, "{} is not where the rig has it", j.name);
                let to = d.joints.get(k + 1).map(|n| n.at).unwrap_or(d.tip);
                assert!((dist(to, j.at) - given.2).abs() < 1e-9, "{}: the bone is {} m long, the rig's {}", j.name, dist(to, j.at), given.2);
                assert!(dot(j.flex, unit(sub(to, j.at))).abs() < 1e-9, "{}: it would not bend square to its bone", j.name);
                assert!((len(j.flex) - 1.0).abs() < 1e-9);
            }
        }
        let surface = Surface::handle(&rig, 0.016, 0.26);
        let (s, pose) = grip(&rig, &surface, 0.85);
        let rep = s.report();
        let b = bends(&rig, &pose);
        println!(
            "HANDFIT| fingers {long} times as long: contacts {}, arch {:.1} deg, grip {:.0} N, holds 1 kg {} (margin {:.1}); knuckle bends index {:.0} middle {:.0} ring {:.0} pinky {:.0} deg",
            rep.contacts.len(), rep.arch, rep.grip_force, rep.holds, rep.slip_margin,
            b[1][1][0].to_degrees(), b[2][1][0].to_degrees(), b[3][1][0].to_degrees(), b[4][1][0].to_degrees()
        );
        assert!(rep.contacts.len() >= 8, "only {} pads on the handle", rep.contacts.len());
        assert!(rep.holds, "the grip does not hold a kilogram");
        for d in &rep.contacts {
            assert!(surface.distance(d.at).abs() < 0.004, "a contact is {} m off the surface", surface.distance(d.at));
        }
    }
}

#[test]
fn a_rig_without_palm_bones_and_a_rig_with_a_joint_missing() {
    let std = anat::hand(L, Side::Right);
    let all = rig_joints(&std, IDENT, 1.0, 1.0);
    // no palm bones (digit.*.0): fingers of three joints
    let bare: Vec<_> = all.iter().filter(|j| !j.0.contains(".0.")).cloned().collect();
    let rig = anat::hand_on(Side::Right, &bare).unwrap();
    for d in &rig.digits {
        assert_eq!(d.joints.len(), 3, "{}", d.name);
        assert!(!d.palm_bone);
    }
    let (s, _) = grip(&rig, &Surface::handle(&rig, 0.02, 0.26), 0.7);
    println!("HANDFIT| no palm bones: contacts {}, holds 1 kg {}", s.report().contacts.len(), s.report().holds);
    assert!(s.report().contacts.len() >= 6);
    // a joint missing: said in words, with the role that is missing
    let short: Vec<_> = all.iter().filter(|j| j.0 != "digit.ring.2.R").cloned().collect();
    let e = anat::hand_on(Side::Right, &short).unwrap_err();
    assert!(e.contains("digit.ring.2.R"), "{e}");
    // no fingers at all, and a place that is not a number
    assert!(anat::hand_on(Side::Left, &[]).is_err());
    let mut bad = rig_joints(&anat::hand(L, Side::Left), IDENT, 1.0, 1.0);
    bad[5].1[0] = f64::NAN;
    assert!(anat::hand_on(Side::Left, &bad).is_err());
}
