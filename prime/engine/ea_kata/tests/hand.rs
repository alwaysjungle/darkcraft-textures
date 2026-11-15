#![cfg(feature = "hand")]
//! What the hand solver must do: surfaces measure distance; the hand wraps three handles, a ball and the
//! edge of a block; the palm cups more on thin handles; a lag of 3 starts the fingers 3 frames apart;
//! release opens to the relaxed cascade; the ring finger cannot curl alone; every joint stays in range;
//! nothing passes through the surface or through another finger; the same input gives the same output.
//! The pieces of the hand are measured here with `anat::finger_points` and dense sampling, not with the
//! solver's own geometry. Measured numbers are written to target/tmp/hand_*.txt.
use ea_kata::anat::{self, Anat, Sex};
use ea_kata::geom::*;
use ea_kata::hand::*;
use ea_kata::spec::*;

const L: f64 = 0.19;
const FRAME: f64 = 1.0 / 60.0;

fn note(name: &str, text: &str) {
    let _ = std::fs::write(std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("hand_{name}.txt")), text);
}

/// Steps until the hand has arrived; the pose and how many frames it took
fn settle(s: &mut HandSolver) -> (HandPose, usize) {
    let mut frames = 0;
    while !s.done() && frames < 4000 {
        s.step(FRAME);
        frames += 1;
    }
    (s.step(FRAME), frames)
}

/// The gap between every piece of every digit and the surface: `[digit][joint]`, negative = pressed in
fn gaps(spec: &HandSpec, pose: &HandPose, s: &Surface) -> Vec<Vec<f64>> {
    (0..spec.digits.len())
        .map(|d| {
            let pts = anat::finger_points(spec, pose, d);
            (0..spec.digits[d].joints.len())
                .map(|k| {
                    let mut m = f64::INFINITY;
                    for i in 0..=200 {
                        m = m.min(s.distance(lerp(pts[k], pts[k + 1], i as f64 / 200.0)));
                    }
                    m - spec.digits[d].joints[k].r
                })
                .collect()
        })
        .collect()
}

fn pt_seg(p: V3, a: V3, b: V3) -> f64 {
    let ab = sub(b, a);
    let t = (dot(sub(p, a), ab) / dot(ab, ab).max(1e-18)).clamp(0.0, 1.0);
    dist(p, lerp(a, b, t))
}

fn seg_dist(a0: V3, a1: V3, b0: V3, b1: V3) -> f64 {
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..60 {
        let (m1, m2) = (lo + (hi - lo) / 3.0, hi - (hi - lo) / 3.0);
        if pt_seg(lerp(a0, a1, m1), b0, b1) < pt_seg(lerp(a0, a1, m2), b0, b1) {
            hi = m2;
        } else {
            lo = m1;
        }
    }
    pt_seg(lerp(a0, a1, 0.5 * (lo + hi)), b0, b1)
}

/// The least gap between the pieces of two different digits (palm bones left out: the palm is one piece)
fn crossing(spec: &HandSpec, pose: &HandPose) -> f64 {
    crossing_at(spec, pose).0
}

/// The same, and which two pieces are nearest
fn crossing_at(spec: &HandSpec, pose: &HandPose) -> (f64, String) {
    let pts: Vec<Vec<V3>> = (0..spec.digits.len()).map(|d| anat::finger_points(spec, pose, d)).collect();
    let first = |d: usize| if spec.digits[d].palm_bone { 1 } else { 0 };
    let mut m = (f64::INFINITY, String::new());
    for d1 in 0..spec.digits.len() {
        for d2 in d1 + 1..spec.digits.len() {
            for i in first(d1)..spec.digits[d1].joints.len() {
                for j in first(d2)..spec.digits[d2].joints.len() {
                    let g = seg_dist(pts[d1][i], pts[d1][i + 1], pts[d2][j], pts[d2][j + 1]) - spec.digits[d1].joints[i].r - spec.digits[d2].joints[j].r;
                    if g < m.0 {
                        m = (g, format!("{} and {}", spec.digits[d1].joints[i].name, spec.digits[d2].joints[j].name));
                    }
                }
            }
        }
    }
    m
}

/// Every joint that is outside its range in this pose, in words
fn out_of_range(spec: &HandSpec, pose: &HandPose) -> Vec<String> {
    let mut bad = Vec::new();
    let b = bends(spec, pose);
    for (d, dg) in spec.digits.iter().enumerate() {
        for (k, j) in dg.joints.iter().enumerate() {
            let [bend, spread] = b[d][k];
            if bend < j.flex_range[0] - 1e-9 || bend > j.flex_range[1] + 1e-9 {
                bad.push(format!("{} bend {:.2} deg outside {:.0}..{:.0}", j.name, bend.to_degrees(), j.flex_range[0].to_degrees(), j.flex_range[1].to_degrees()));
            }
            if spread < j.spread_range[0] - 1e-9 || spread > j.spread_range[1] + 1e-9 {
                bad.push(format!("{} spread {:.2} deg outside its range", j.name, spread.to_degrees()));
            }
        }
    }
    bad
}

fn mm(v: &[f64]) -> String {
    v.iter().map(|x| format!("{:+.2}", x * 1000.0)).collect::<Vec<_>>().join(" ")
}

fn curl_deg(spec: &HandSpec, pose: &HandPose, d: usize) -> f64 {
    let b = bends(spec, pose);
    (b[d][1][0] + b[d][2][0]).to_degrees()
}

/// Grips a surface and holds; gives the solver, the pose, the frames it took
fn grip(spec: &HandSpec, surface: &Surface, tension: f64) -> (HandSolver, HandPose, usize) {
    let mut s = HandSolver::new(spec.clone());
    s.set(Intent { grip: Some(surface.clone()), tension, ..Intent::default() }).unwrap();
    let (pose, frames) = settle(&mut s);
    (s, pose, frames)
}

#[test]
fn surfaces_measure_distance_and_face_outward() {
    let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
    let ball = Surface::Ball { c: ZERO, r: 0.05 };
    assert!(near(ball.distance([0.1, 0.0, 0.0]), 0.05) && near(ball.distance(ZERO), -0.05));
    assert!(dist(ball.normal([0.1, 0.0, 0.0]), X) < 1e-6);
    assert_eq!(ball.normal(ZERO), Y, "no way out can be told at the very middle: up");
    let (a, b) = (ZERO, [0.0, 0.1, 0.0]);
    let cap = Surface::Capsule { a, b, r: 0.02 };
    assert!(near(cap.distance([0.05, 0.05, 0.0]), 0.03) && near(cap.distance([0.0, 0.15, 0.0]), 0.03) && near(cap.distance([0.0, 0.05, 0.0]), -0.02));
    let cyl = Surface::Cylinder { a, b, r: 0.02 };
    assert!(near(cyl.distance([0.05, 0.05, 0.0]), 0.03), "beside the round wall");
    assert!(near(cyl.distance([0.0, 0.15, 0.0]), 0.05), "past a flat end");
    assert!(near(cyl.distance([0.05, 0.15, 0.0]), (0.03f64 * 0.03 + 0.05 * 0.05).sqrt()), "past the rim");
    assert!(near(cyl.distance([0.0, 0.05, 0.0]), -0.02) && near(cyl.distance([0.0, 0.005, 0.0]), -0.005));
    assert!(dist(cyl.normal([0.0, 0.2, 0.0]), Y) < 1e-6 && dist(cyl.normal([0.1, 0.05, 0.0]), X) < 1e-6);
    let bx = Surface::Box { c: ZERO, half: [0.01, 0.02, 0.03], rot: qaxis(Z, std::f64::consts::FRAC_PI_2) };
    assert!(near(bx.distance([0.0, 0.05, 0.0]), 0.04), "its own x now lies along y");
    assert!(near(bx.distance(ZERO), -0.01) && near(bx.distance([0.05, 0.0, 0.0]), 0.03));
    assert!(dist(bx.normal([0.0, 0.05, 0.0]), Y) < 1e-6);
    for s in [&ball, &cap, &cyl, &bx] {
        assert!(s.check().is_ok());
    }
    for bad in [
        Surface::Ball { c: ZERO, r: 0.0 },
        Surface::Ball { c: [f64::NAN, 0.0, 0.0], r: 0.1 },
        Surface::Cylinder { a, b: a, r: 0.02 },
        Surface::Capsule { a, b, r: -1.0 },
        Surface::Box { c: ZERO, half: [0.01, 0.0, 0.03], rot: IDENT },
        Surface::Box { c: ZERO, half: [0.01, 0.02, 0.03], rot: [0.0; 4] },
    ] {
        let why = bad.check().unwrap_err();
        assert!(why.len() > 20, "{why}");
        assert!(bad.distance(X).is_finite() || bad.distance(X).is_nan(), "never panics");
        assert!(HandSolver::new(anat::hand(L, Side::Left)).set(Intent::grip(bad.clone())).is_err());
    }
}

#[test]
fn wraps_a_16_a_30_and_a_60_mm_cylinder() {
    let mut out = String::new();
    let mut fails: Vec<String> = Vec::new();
    for side in [Side::Left, Side::Right] {
        let spec = anat::hand(L, side);
        for r in [0.016, 0.030, 0.060] {
            let surface = Surface::handle(&spec, r, 0.26);
            let (s, pose, frames) = grip(&spec, &surface, 0.85);
            let g = gaps(&spec, &pose, &surface);
            let rep = s.report();
            out += &format!("{side:?} r {:.0} mm: frames {frames}, state {}, contacts {}, arch {:.2} deg, grip {:.0} N, crossing {:+.3} mm\n", r * 1000.0, rep.state.name(), rep.contacts.len(), rep.arch, rep.grip_force, crossing(&spec, &pose) * 1000.0);
            for (d, dg) in spec.digits.iter().enumerate() {
                let b = bends(&spec, &pose);
                out += &format!("  {:6} gaps mm [{}]  bends deg [{}]  spread deg {:.1}\n", dg.name, mm(&g[d]), b[d].iter().map(|x| format!("{:.1}", x[0].to_degrees())).collect::<Vec<_>>().join(" "), b[d][if d == 0 { 0 } else { 1 }][1].to_degrees());
                if d >= 1 {
                    let near = (1..4).filter(|k| g[d][*k] <= 0.001).count();
                    if near < 2 {
                        fails.push(format!("{side:?} r {r}: {} has {near} pieces within 1 mm", dg.name));
                    }
                }
                if g[d].iter().any(|x| *x < -0.0025) {
                    fails.push(format!("{side:?} r {r}: {} is deeper than 2.5 mm: {}", dg.name, mm(&g[d])));
                }
            }
            if rep.state != State::Holding {
                fails.push(format!("{side:?} r {r}: state {}", rep.state.name()));
            }
            fails.extend(out_of_range(&spec, &pose).into_iter().map(|w| format!("{side:?} r {r}: {w}")));
            if crossing(&spec, &pose) < -1e-4 {
                fails.push(format!("{side:?} r {r}: fingers cross by {:.3} mm", -crossing(&spec, &pose) * 1000.0));
            }
            // the thumb comes across: it ends on the surface or on a finger
            let thumb_on_surface = g[0].iter().cloned().fold(f64::INFINITY, f64::min);
            out += &format!("  thumb: nearest piece {:+.2} mm from the surface\n", thumb_on_surface * 1000.0);
            if thumb_on_surface > 0.001 && crossing(&spec, &pose) > 0.001 {
                fails.push(format!("{side:?} r {r}: the thumb touches neither the surface nor a finger"));
            }
            // the report's contacts agree with what is measured here
            for t in &rep.contacts {
                if g[t.digit][t.joint] > 0.001 || t.depth > 0.0025 || (surface.distance(t.at)).abs() > 1e-4 {
                    fails.push(format!("{side:?} r {r}: contact {t:?} does not match the measured gap {:.2} mm", g[t.digit][t.joint] * 1000.0));
                }
            }
        }
    }
    note("cylinders", &out);
    assert!(fails.is_empty(), "{fails:#?}");
}

/// Not asked for by the build contract: what happens on rods thinner than a sword's handle (if "16 mm"
/// were a width and not a radius). Only what must always hold is asserted; the rest is written down.
#[test]
fn thinner_rods_are_held_without_passing_through() {
    let spec = anat::hand(L, Side::Left);
    let mut out = String::new();
    for r in [0.008, 0.012, 0.015] {
        let surface = Surface::handle(&spec, r, 0.26);
        let (s, pose, _) = grip(&spec, &surface, 0.85);
        let g = gaps(&spec, &pose, &surface);
        let near: Vec<usize> = (1..5).map(|d| (1..4).filter(|k| g[d][*k] <= 0.001).count()).collect();
        out += &format!("r {:.0} mm: finger pieces within 1 mm (index, middle, ring, pinky): {near:?}, arch {:.2} deg, deepest {:+.2} mm, least gap between digits {:+.3} mm\n", r * 1000.0, s.report().arch, g.iter().flatten().cloned().fold(f64::INFINITY, f64::min) * 1000.0, crossing(&spec, &pose) * 1000.0);
        let (x, which) = crossing_at(&spec, &pose);
        let b = bends(&spec, &pose);
        out += &format!("   nearest two pieces: {which} ({:+.3} mm); bend/spread deg {:?}\n", x * 1000.0, b.iter().map(|d| d.iter().map(|a| (a[0].to_degrees().round(), a[1].to_degrees().round())).collect::<Vec<_>>()).collect::<Vec<_>>());
        note("thin_rods", &out);
        assert!(g.iter().flatten().all(|x| *x > -0.0025), "{g:?}");
        assert!(near.iter().all(|n| *n >= 1), "every finger still touches it: {near:?}");
        assert!(out_of_range(&spec, &pose).is_empty(), "{:?}", out_of_range(&spec, &pose));
        assert!(x > -2e-4, "r {r}: {which} cross by {:.3} mm", -x * 1000.0);
    }
}

/// A sword's handle appears in a resting hand and the hand closes on it: nothing jumps
#[test]
fn a_prop_that_appears_in_a_resting_hand_is_taken_without_a_jump() {
    let spec = anat::hand(L, Side::Left);
    let mut out = String::new();
    for r in [0.016, 0.030, 0.060] {
        let surface = Surface::handle(&spec, r, 0.26);
        let mut s = HandSolver::new(spec.clone());
        let inside = gaps(&spec, &s.pose(), &surface).iter().flatten().cloned().fold(f64::INFINITY, f64::min);
        s.set(Intent { grip: Some(surface.clone()), tension: 0.85, ..Intent::default() }).unwrap();
        let mut last = bends(&spec, &s.pose());
        let (mut first_step, mut biggest) = (0.0f64, 0.0f64);
        let mut frames = 0;
        while !s.done() {
            let pose = s.step(FRAME);
            frames += 1;
            let b = bends(&spec, &pose);
            for d in 0..5 {
                for k in 0..b[d].len() {
                    let step = (b[d][k][0] - last[d][k][0]).abs().max((b[d][k][1] - last[d][k][1]).abs());
                    biggest = biggest.max(step);
                    if frames == 1 {
                        first_step = first_step.max(step);
                    }
                }
            }
            last = b;
            let deep = gaps(&spec, &pose, &surface).iter().flatten().cloned().fold(f64::INFINITY, f64::min);
            assert!(frames <= 4 || deep > -0.002, "r {r} frame {frames}: {:.2} mm inside", -deep * 1000.0);
        }
        out += &format!("r {:.0} mm appears in the relaxed hand ({:.1} mm inside a digit): largest joint step in the first frame {:.1} deg, in any frame {:.1} deg, {frames} frames\n", r * 1000.0, -inside.min(0.0) * 1000.0, first_step.to_degrees(), biggest.to_degrees());
        note("appears", &out);
        // no jump at the start: a digit that starts inside the handle comes out over four frames, and the
        // first of them is the gentlest (a sword's handle: under 3 degrees; a digit 37 mm inside a thick
        // handle has further to go in the same four frames)
        assert!(first_step < 0.6 * biggest, "r {r}: first step {:.1} deg, biggest {:.1} deg", first_step.to_degrees(), biggest.to_degrees());
        assert!(r > 0.02 || first_step.to_degrees() < 3.0, "r {r}: first step {:.1} deg", first_step.to_degrees());
    }
}

#[test]
fn the_arch_is_larger_on_thin_handles() {
    let spec = anat::hand(L, Side::Left);
    let arch: Vec<f64> = [0.016, 0.030, 0.060].iter().map(|r| grip(&spec, &Surface::handle(&spec, *r, 0.26), 0.85).0.report().arch).collect();
    note("arch", &format!("arch deg on 16 / 30 / 60 mm handles: {:.2} / {:.2} / {:.2}\n", arch[0], arch[1], arch[2]));
    assert!(arch[0] > arch[1] + 0.5 && arch[1] > arch[2] + 0.5, "{arch:?}");
    assert!(arch[2] > 1.0, "a gripping palm is never flat: {arch:?}");
    // the pinky side cups most
    let (s, pose, _) = grip(&spec, &Surface::handle(&spec, 0.016, 0.26), 0.85);
    let b = bends(&spec, &pose);
    assert!(b[4][0][0] > b[3][0][0] && b[3][0][0] >= b[2][0][0] && b[4][0][0] > 3.0 * b[1][0][0], "{:?}", (1..5).map(|d| b[d][0][0].to_degrees()).collect::<Vec<_>>());
    assert!((s.report().arch - b[4][0][0].to_degrees()).abs() < 1e-9);
}

#[test]
fn wraps_a_ball_and_the_edge_of_a_block() {
    let mut out = String::new();
    let mut fails: Vec<String> = Vec::new();
    let spec = anat::hand(L, Side::Left);
    for (name, surface, need) in [("ball 33 mm", Surface::ball_in(&spec, 0.033), 2), ("block edge 25 mm", Surface::block_in(&spec, 0.025, 0.06, 0.075), 1)] {
        let (s, pose, frames) = grip(&spec, &surface, 0.7);
        let g = gaps(&spec, &pose, &surface);
        let rep = s.report();
        out += &format!("{name}: frames {frames}, contacts {}, arch {:.2} deg, holds 1 kg {} margin {:.1}, crossing {:+.3} mm\n", rep.contacts.len(), rep.arch, rep.holds, rep.slip_margin, crossing(&spec, &pose) * 1000.0);
        for (d, dg) in spec.digits.iter().enumerate() {
            let b = bends(&spec, &pose);
            out += &format!("  {:6} gaps mm [{}]  bends deg [{}]\n", dg.name, mm(&g[d]), b[d].iter().map(|x| format!("{:.1}", x[0].to_degrees())).collect::<Vec<_>>().join(" "));
            if d >= 1 {
                let near = (1..4).filter(|k| g[d][*k] <= 0.001).count();
                if near < need {
                    fails.push(format!("{name}: {} has {near} pieces within 1 mm", dg.name));
                }
            }
            if g[d].iter().any(|x| *x < -0.0025) {
                fails.push(format!("{name}: {} is deeper than 2.5 mm: {}", dg.name, mm(&g[d])));
            }
        }
        fails.extend(out_of_range(&spec, &pose).into_iter().map(|w| format!("{name}: {w}")));
        if crossing(&spec, &pose) < -1e-4 {
            fails.push(format!("{name}: fingers cross"));
        }
    }
    note("ball_block", &out);
    assert!(fails.is_empty(), "{fails:#?}");
}

#[test]
fn with_lag_3_the_fingers_start_3_frames_apart() {
    let spec = anat::hand(L, Side::Left);
    let mut out = String::new();
    for order in [Order::PinkyFirst, Order::IndexFirst] {
        let mut s = HandSolver::new(spec.clone());
        s.set(Intent::form("open")).unwrap();
        let (begin, _) = settle(&mut s);
        let begin = bends(&spec, &begin);
        s.set(Intent { grip: Some(Surface::handle(&spec, 0.030, 0.26)), lag: 3.0, order, close_frames: 30.0, ..Intent::default() }).unwrap();
        let mut started = [0usize; 5];
        for frame in 1..=80 {
            let b = bends(&spec, &s.step(FRAME));
            for d in 0..5 {
                let moved = (0..b[d].len()).any(|k| (b[d][k][0] - begin[d][k][0]).abs() > 1e-7 || (b[d][k][1] - begin[d][k][1]).abs() > 1e-7);
                if moved && started[d] == 0 {
                    started[d] = frame;
                }
            }
        }
        out += &format!("{order:?}: first frame each digit moves (thumb, index, middle, ring, pinky): {started:?}\n");
        note(if order == Order::PinkyFirst { "lag_pinky" } else { "lag_index" }, &out);
        let fingers = if order == Order::PinkyFirst { [4, 3, 2, 1] } else { [1, 2, 3, 4] };
        assert_eq!(started[fingers[0]], 1, "{started:?}");
        for w in fingers.windows(2) {
            assert_eq!(started[w[1]], started[w[0]] + 3, "{order:?} {started:?}");
        }
        assert!(s.done() && s.report().state == State::Holding);
    }
    // no lag: all four start together
    let mut s = HandSolver::new(spec.clone());
    let begin = bends(&spec, &s.pose());
    s.set(Intent { lag: 0.0, ..Intent::form("fist") }).unwrap();
    let b = bends(&spec, &s.step(FRAME));
    assert!((1..5).all(|d| (b[d][1][0] - begin[d][1][0]).abs() > 1e-7));
}

#[test]
fn release_opens_to_the_relaxed_cascade() {
    for side in [Side::Left, Side::Right] {
        let spec = anat::hand(L, side);
        let relaxed = anat::hand_pose(&spec, &[]);
        let mut s = HandSolver::new(spec.clone());
        // a new hand rests in the relaxed cascade, never flat
        let first = s.step(0.0);
        for d in 0..5 {
            for k in 0..first.rot[d].len() {
                assert!(qangle(first.rot[d][k], relaxed.rot[d][k]) < 1e-9);
            }
        }
        assert_eq!(s.report().state, State::Free);
        assert_eq!(s.report().intent, "relaxed");
        s.set(Intent { grip: Some(Surface::handle(&spec, 0.016, 0.26)), tension: 0.85, ..Intent::default() }).unwrap();
        settle(&mut s);
        assert_eq!(s.report().state, State::Holding);
        s.set(Intent::release()).unwrap();
        s.step(FRAME);
        assert_eq!(s.report().state, State::Opening);
        assert_eq!(s.report().intent, "release");
        let (pose, frames) = settle(&mut s);
        assert!(frames >= 8 && frames <= 20, "{frames}");
        assert_eq!(s.report().state, State::Free);
        for d in 0..5 {
            for k in 0..pose.rot[d].len() {
                assert!(qangle(pose.rot[d][k], relaxed.rot[d][k]) < 1e-9, "{side:?} digit {d} joint {k}");
            }
        }
        // the cascade: the curl grows from the index to the little finger, the palm is a little cupped
        let c: Vec<f64> = (1..5).map(|d| curl_deg(&spec, &pose, d)).collect();
        assert!(c[0] > 30.0 && c.windows(2).all(|w| w[1] > w[0] + 5.0), "{c:?}");
        assert!(s.report().arch > 2.0 && s.report().contacts.is_empty() && s.report().grip_force == 0.0);
    }
}

#[test]
fn the_ring_finger_cannot_curl_alone() {
    let spec = anat::hand(L, Side::Left);
    let bent = |d: usize, k: usize, deg: f64| qaxis(spec.digits[d].joints[k].flex, deg.to_radians());
    // ring finger: knuckle 60, middle joint 60, end joint 40; everything else straight
    let mut wanted = HandPose::rest(&spec);
    wanted.rot[3][1] = bent(3, 1, 60.0);
    wanted.rot[3][2] = bent(3, 2, 60.0);
    wanted.rot[3][3] = bent(3, 3, 40.0);
    let got = tendons(&spec, &wanted);
    let b = bends(&spec, &got);
    let (middle, ring, pinky) = (curl_deg(&spec, &got, 2), curl_deg(&spec, &got, 3), curl_deg(&spec, &got, 4));
    note("ring_alone", &format!("ring asked 60+60 deg alone: ring {ring:.1}, middle pulled to {middle:.1}, pinky pulled to {pinky:.1}, index {:.1} (curl = knuckle + middle joint, deg)\n", curl_deg(&spec, &got, 1)));
    assert!((ring - 120.0).abs() < 1e-6, "the ring finger itself goes where it was asked: {ring}");
    assert!(middle > 40.0 && pinky > 60.0, "its neighbours are taken along: middle {middle}, pinky {pinky}");
    assert!(b[2][1][0].to_degrees() > 15.0 && b[4][1][0].to_degrees() > 25.0, "at the knuckle too");
    assert!(curl_deg(&spec, &got, 1).abs() < 1e-9, "the index finger is free");
    // an end joint cannot bend without its middle joint
    let mut wanted = HandPose::rest(&spec);
    wanted.rot[1][3] = bent(1, 3, 60.0);
    let b = bends(&spec, &tendons(&spec, &wanted));
    assert!(b[1][3][0].to_degrees() < 6.0 && b[1][2][0].abs() < 1e-9, "{:?}", b[1]);
    // the index finger may curl alone, and every named shape is already a shape the tendons allow
    let mut wanted = HandPose::rest(&spec);
    wanted.rot[1][1] = bent(1, 1, 80.0);
    wanted.rot[1][2] = bent(1, 2, 90.0);
    let b = bends(&spec, &tendons(&spec, &wanted));
    assert!((b[1][1][0].to_degrees() - 80.0).abs() < 1e-6 && b[2][1][0].abs() < 1e-9 && b[2][2][0].abs() < 1e-9);
    for syn in anat::SYNERGIES.iter() {
        let pose = anat::hand_pose(&spec, &[(syn.name, 1.0)]);
        let tied = tendons(&spec, &pose);
        for d in 0..5 {
            for k in 0..pose.rot[d].len() {
                assert!(qangle(pose.rot[d][k], tied.rot[d][k]) < 1e-9, "{} digit {d} joint {k}", syn.name);
            }
        }
    }
    // out of range is pulled back in
    let mut wanted = HandPose::rest(&spec);
    wanted.rot[2][2] = bent(2, 2, 150.0);
    assert!(out_of_range(&spec, &tendons(&spec, &wanted)).is_empty());
}

#[test]
fn joints_stay_in_range_and_nothing_passes_through_anything_all_the_way() {
    let a = Anat::adult(1.76, 75.0, Sex::Male);
    let env = anat::envelope(&anat::humanoid(&a), &a);
    let mut out = String::new();
    for side in [Side::Left, Side::Right] {
        let spec = anat::hand(L, side);
        let mut s = HandSolver::new(spec.clone());
        let script: Vec<Intent> = vec![
            Intent { grip: Some(Surface::handle(&spec, 0.016, 0.26)), tension: 1.0, lag: 2.0, ..Intent::default() },
            Intent::release(),
            Intent { tension: 1.0, ..Intent::form("fist") },
            Intent::form("point"),
            Intent { lag: 3.0, order: Order::IndexFirst, ..Intent::form("spread") },
            Intent { grip: Some(Surface::ball_in(&spec, 0.033)), tension: 0.6, ..Intent::default() },
            Intent { grip: Some(Surface::handle(&spec, 0.060, 0.26)), tension: 0.3, lag: 3.0, ..Intent::default() },
            Intent { grip: Some(Surface::handle(&spec, 0.060, 0.26)), release: true, ..Intent::default() },
            Intent { grip: Some(Surface::block_in(&spec, 0.025, 0.06, 0.075)), ..Intent::default() },
            Intent::form("pinch"),
            Intent::default(),
        ];
        let (mut worst_cross, mut worst_deep, mut biggest_step, mut sunk_at_first, mut biggest_early) = (f64::INFINITY, f64::INFINITY, 0.0f64, f64::INFINITY, 0.0f64);
        let mut last = bends(&spec, &s.pose());
        for (n, intent) in script.iter().enumerate() {
            s.set(intent.clone()).unwrap();
            let mut frames = 0;
            // how deep the hand is in the new surface as the intent comes
            let first_deep = match &intent.grip {
                Some(surface) => gaps(&spec, &s.pose(), surface).iter().flatten().cloned().fold(f64::INFINITY, f64::min),
                None => f64::INFINITY,
            };
            while frames < 6 || !s.done() {
                let pose = s.step(FRAME);
                frames += 1;
                let bad = out_of_range(&spec, &pose);
                assert!(bad.is_empty(), "{side:?} intent {n} frame {frames}: {bad:?}");
                for (d, dg) in spec.digits.iter().enumerate() {
                    for (k, j) in dg.joints.iter().enumerate() {
                        let v = env.check_turn(&j.name, pose.rot[d][k]);
                        assert!(v.ok, "{side:?} intent {n} frame {frames}: {}", v.why);
                    }
                }
                let (x, which) = crossing_at(&spec, &pose);
                worst_cross = worst_cross.min(x);
                assert!(x > -2e-4, "{side:?} intent {n} frame {frames}: {which} cross by {:.3} mm; bends deg {:?}", -x * 1000.0, bends(&spec, &pose).iter().map(|d| d.iter().map(|a| (a[0].to_degrees().round(), a[1].to_degrees().round())).collect::<Vec<_>>()).collect::<Vec<_>>());
                if let Some(surface) = &intent.grip {
                    let deep = gaps(&spec, &pose, surface).iter().flatten().cloned().fold(f64::INFINITY, f64::min);
                    if frames > 4 {
                        // from the fifth frame on nothing is inside the surface
                        worst_deep = worst_deep.min(deep);
                        assert!(deep > -(0.002 * intent.tension + 3e-4), "{side:?} intent {n} frame {frames}: {:.3} mm inside the surface", -deep * 1000.0);
                    } else {
                        // what was inside when the surface appeared comes out; on the way it is never more
                        // than 3 mm deeper than it was when the surface appeared
                        sunk_at_first = sunk_at_first.min(deep);
                        assert!(deep > first_deep.min(-(0.002 * intent.tension + 3e-4)) - 0.003, "{side:?} intent {n} frame {frames}: went deeper, {:.3} mm after {:.3} mm at first", -deep * 1000.0, -first_deep * 1000.0);
                    }
                }
                let b = bends(&spec, &pose);
                for d in 0..5 {
                    for k in 0..b[d].len() {
                        let step = (b[d][k][0] - last[d][k][0]).abs();
                        if frames > 4 {
                            biggest_step = biggest_step.max(step);
                        } else {
                            biggest_early = biggest_early.max(step);
                        }
                    }
                }
                last = b;
                assert!(frames < 400);
            }
        }
        out += &format!("{side:?}: least gap between digits {:+.3} mm, deepest in a surface from an intent's fifth frame on {:+.3} mm (in its first four frames, coming out of a surface that appeared in the hand: {:+.1} mm), largest joint step in a frame {:.1} deg from the fifth frame on and {:.1} deg in the first four\n", worst_cross * 1000.0, worst_deep * 1000.0, sunk_at_first * 1000.0, biggest_step.to_degrees(), biggest_early.to_degrees());
    }
    note("all_the_way", &out);
}

#[test]
fn the_same_input_gives_the_same_output() {
    let run = || {
        let spec = anat::hand(0.183, Side::Right);
        let mut s = HandSolver::new(spec.clone());
        let mut all: Vec<HandPose> = Vec::new();
        let mut reports = Vec::new();
        for intent in [
            Intent { grip: Some(Surface::handle(&spec, 0.02, 0.3)), tension: 0.9, lag: 2.0, ..Intent::default() },
            Intent::form("fist"),
            Intent { grip: Some(Surface::ball_in(&spec, 0.03)), ..Intent::default() },
            Intent::release(),
        ] {
            s.set(intent).unwrap();
            for _ in 0..25 {
                all.push(s.step(FRAME));
            }
            reports.push(s.report());
        }
        (all, reports)
    };
    let (a, b) = (run(), run());
    assert!(a.0 == b.0, "poses differ between two runs");
    assert!(a.1 == b.1, "reports differ between two runs");
    assert!(a.0.iter().all(|p| p.rot.iter().flatten().flatten().all(|x| x.is_finite())));
}

#[test]
fn never_a_flat_hand_and_a_fist_cups_the_palm() {
    let spec = anat::hand(L, Side::Left);
    let mut s = HandSolver::new(spec.clone());
    // no grip and no shape: the relaxed cascade, and setting it again changes nothing
    s.set(Intent::default()).unwrap();
    let (pose, _) = settle(&mut s);
    assert!((1..5).all(|d| curl_deg(&spec, &pose, d) > 30.0));
    let relaxed_arch = s.report().arch;
    let mut arch = Vec::new();
    for tension in [0.0, 1.0] {
        s.set(Intent { tension, ..Intent::form("fist") }).unwrap();
        s.step(FRAME);
        assert_eq!(s.report().state, State::Closing);
        let (pose, _) = settle(&mut s);
        assert_eq!(s.report().state, State::Holding);
        assert_eq!(s.report().intent, "form");
        assert!((1..5).all(|d| curl_deg(&spec, &pose, d) > 150.0));
        arch.push(s.report().arch);
    }
    let (fist, wanted) = (bends(&spec, &s.pose()), bends(&spec, &anat::hand_pose(&spec, &[("fist", 1.0)])));
    let deg = |a: &Vec<[f64; 2]>| a.iter().map(|x| format!("{:.1}/{:.1}", x[0].to_degrees(), x[1].to_degrees())).collect::<Vec<_>>().join(" ");
    note("fist", &format!("arch deg: relaxed {relaxed_arch:.2}, fist at tension 0 {:.2}, fist at tension 1 {:.2}; tendon pull in a fist {:?}\nfist thumb bend/spread deg: solver [{}], anat's shape [{}]; least gap between digits {:+.3} mm; spreads deg {:?}\n", arch[0], arch[1], s.report().tendon, deg(&fist[0]), deg(&wanted[0]), crossing(&spec, &s.pose()) * 1000.0, (1..5).map(|d| (fist[d][1][1].to_degrees() * 10.0).round() / 10.0).collect::<Vec<_>>()));
    assert!(arch[0] > relaxed_arch + 5.0 && arch[1] > arch[0] + 1.0, "{relaxed_arch} {arch:?}");
    // the tendon pull grows toward the little finger; the index finger is free
    let t = s.report().tendon;
    assert!(t[0] == 0.0 && t[1] == 0.0 && t[2] > 0.3 && t[3] > t[2] && t[4] > t[3] && t[4] <= 1.0, "{t:?}");
    // flat only when `open` is asked for
    s.set(Intent::form("open")).unwrap();
    let (pose, _) = settle(&mut s);
    assert!((1..5).all(|d| curl_deg(&spec, &pose, d).abs() < 5.0) && s.report().arch < 0.5);
}

#[test]
fn holds_follows_mass_tension_and_what_is_touched() {
    let spec = anat::hand(L, Side::Right);
    let sword = Surface::handle(&spec, 0.016, 0.26);
    let (mut s, _, _) = grip(&spec, &sword, 0.85);
    let rep = s.report();
    assert!((rep.grip_force - 0.85 * 400.0).abs() < 1e-9, "{}", rep.grip_force);
    let light = s.holds(1.2, 0.0);
    let swung = s.holds(1.2, 80.0);
    let heavy = s.holds(60.0, 0.0);
    assert!(light.holds && light.margin > 3.0 && (light.must - 1.2 * 9.81).abs() < 1e-9, "{light:?}");
    assert!((swung.must - 1.2 * 89.81).abs() < 1e-9 && swung.margin < light.margin && (swung.can - light.can).abs() < 1e-9);
    assert!(!heavy.holds && heavy.margin < 1.0, "{heavy:?}");
    assert!((light.margin - light.can / light.must).abs() < 1e-9);
    s.carry(60.0, 0.0);
    assert!(!s.report().holds && (s.report().slip_margin - heavy.margin).abs() < 1e-12);
    s.carry(1.2, 0.0);
    assert!(s.report().holds);
    // friction 0.6 to 0.9: more friction holds more, and it is held inside that range
    s.friction = Some(0.6);
    let low = s.holds(1.2, 0.0).can;
    s.friction = Some(5.0);
    let high = s.holds(1.2, 0.0).can;
    assert!((high / low - 1.5).abs() < 1e-9, "{low} {high}");
    // a light squeeze holds less; a smaller hand squeezes less
    let (soft, _, _) = grip(&spec, &sword, 0.1);
    assert!(soft.holds(1.2, 0.0).can < 0.2 * light.can);
    let small = anat::hand(0.1755, Side::Right);
    let (s2, _, _) = grip(&small, &Surface::handle(&small, 0.016, 0.26), 0.85);
    assert!((s2.report().grip_force - 290.0).abs() < 1.0, "{}", s2.report().grip_force);
    // nothing touched: nothing held
    let mut free = HandSolver::new(spec.clone());
    free.set(Intent::form("fist")).unwrap();
    settle(&mut free);
    let none = free.holds(0.5, 0.0);
    assert!(!none.holds && none.can == 0.0 && free.report().grip_force == 0.0 && free.report().contacts.is_empty());
    note("holds", &format!("sword handle r 16 mm, tension 0.85, hand 0.19 m: grip {:.0} N, contacts {}, can hold {:.0} N of friction; 1.2 kg at rest needs {:.1} N, margin {:.1}; swung at 80 m/s2 margin {:.1}; 60 kg margin {:.2}\n", rep.grip_force, rep.contacts.len(), light.can, light.must, light.margin, swung.margin, heavy.margin));
}

#[test]
fn bad_input_is_refused_in_plain_words_and_never_panics() {
    let spec = anat::hand(L, Side::Left);
    let mut s = HandSolver::new(spec.clone());
    let before = s.pose();
    let why = s.set(Intent::form("claw")).unwrap_err();
    assert!(why.contains("claw") && why.contains("fist") && why.contains("relaxed"), "{why}");
    assert!(s.set(Intent { tension: f64::NAN, ..Intent::default() }).is_err());
    assert!(s.set(Intent { lag: f64::INFINITY, ..Intent::form("fist") }).is_err());
    assert!(s.set(Intent::grip(Surface::Ball { c: ZERO, r: -0.1 })).is_err());
    // nothing changed
    assert!(s.step(FRAME) == before && s.report().state == State::Free);
    // time that is not time moves nothing
    s.set(Intent::form("fist")).unwrap();
    let p0 = s.step(0.0);
    assert!(s.step(f64::NAN) == p0 && s.step(-1.0) == p0 && s.step(f64::INFINITY) == p0);
    // numbers out of range are held in range
    s.set(Intent { tension: 7.0, lag: -3.0, close_frames: 0.0, ..Intent::form("point") }).unwrap();
    let (pose, frames) = settle(&mut s);
    assert!(frames <= 2 && out_of_range(&spec, &pose).is_empty());
    // a hand with nothing in it, a digit without joints, a surface through the palm
    let empty = HandSpec { side: Side::Left, digits: vec![], palm: ZERO, normal: X, across: Z, length: 0.19 };
    let mut e = HandSolver::new(empty.clone());
    e.set(Intent::grip(Surface::handle(&empty, 0.02, 0.2))).unwrap();
    assert!(e.step(FRAME).rot.is_empty() && e.report().contacts.is_empty());
    let mut odd = spec.clone();
    odd.digits[2].joints.clear();
    odd.digits[4].joints.truncate(2);
    odd.digits[1].name = "feeler".into();
    let mut o = HandSolver::new(odd.clone());
    o.set(Intent::grip(Surface::handle(&odd, 0.02, 0.2))).unwrap();
    settle(&mut o);
    o.set(Intent::form("fist")).unwrap();
    settle(&mut o);
    assert!(o.pose().rot.iter().flatten().flatten().all(|x| x.is_finite()));
    let mut t = HandSolver::new(spec.clone());
    t.set(Intent::grip(Surface::Ball { c: spec.palm, r: 0.05 })).unwrap();
    let (pose, _) = settle(&mut t);
    assert!(out_of_range(&spec, &pose).is_empty() && pose.rot.iter().flatten().flatten().all(|x| x.is_finite()));
    assert!(tendons(&empty, &HandPose::rest(&empty)).rot.is_empty());
    assert!(bends(&spec, &HandPose { rot: vec![] }).len() == 5);
}

#[test]
fn the_same_intent_again_changes_nothing_and_a_moved_surface_keeps_the_clock() {
    let spec = anat::hand(L, Side::Left);
    let intent = Intent { grip: Some(Surface::handle(&spec, 0.03, 0.26)), lag: 2.0, close_frames: 20.0, ..Intent::default() };
    let mut plain = HandSolver::new(spec.clone());
    let mut nagged = HandSolver::new(spec.clone());
    plain.set(intent.clone()).unwrap();
    nagged.set(intent.clone()).unwrap();
    for frame in 0..30 {
        nagged.set(intent.clone()).unwrap();
        assert!(plain.step(FRAME) == nagged.step(FRAME), "frame {frame}");
    }
    assert!(plain.done());
    // the handle slides 4 mm along the fingers while the hand closes: the hand still arrives on time, on it
    let mut moved = HandSolver::new(spec.clone());
    moved.set(intent.clone()).unwrap();
    let mut surface = Surface::handle(&spec, 0.03, 0.26);
    let mut frames = 0;
    while !moved.done() && frames < 100 {
        if let Surface::Cylinder { a, b, .. } = &mut surface {
            if frames < 8 {
                a[1] -= 0.0005;
                b[1] -= 0.0005;
            }
        }
        moved.set(Intent { grip: Some(surface.clone()), ..intent.clone() }).unwrap();
        moved.step(FRAME);
        frames += 1;
    }
    assert_eq!(frames, 20, "the clock was not started again");
    let pose = moved.step(FRAME);
    let g = gaps(&spec, &pose, &surface);
    assert!((1..5).all(|d| (1..4).filter(|k| g[d][*k] <= 0.001).count() >= 2), "{g:?}");
    assert!(g.iter().flatten().all(|x| *x > -0.0025));
    // another prop is not a moved prop: the hand closes on it in its own time, with no jump
    let before = bends(&spec, &moved.pose());
    moved.set(Intent { grip: Some(Surface::handle(&spec, 0.027, 0.26)), ..intent.clone() }).unwrap();
    assert!(!moved.done() && moved.report().state == State::Closing);
    let after = bends(&spec, &moved.step(FRAME));
    for d in 0..5 {
        for k in 0..before[d].len() {
            assert!((after[d][k][0] - before[d][k][0]).abs() < 0.05, "digit {d} joint {k} jumped {:.1} deg", (after[d][k][0] - before[d][k][0]).to_degrees());
        }
    }
}

#[test]
fn every_joint_eases_in_and_out_with_no_jumps() {
    let spec = anat::hand(L, Side::Left);
    let mut out = String::new();
    for r in [0.016, 0.030, 0.060] {
        let mut s = HandSolver::new(spec.clone());
        s.set(Intent::form("open")).unwrap();
        settle(&mut s);
        // five digits two frames apart: every digit takes 24 - 8 = 16 frames
        s.set(Intent { grip: Some(Surface::handle(&spec, r, 0.26)), lag: 2.0, close_frames: 24.0, ..Intent::default() }).unwrap();
        let bend_of = |p: &HandPose| -> Vec<Vec<f64>> { bends(&spec, p).iter().map(|d| d.iter().map(|a| a[0]).collect()).collect() };
        let mut track = vec![bend_of(&s.pose())];
        while !s.done() && track.len() < 200 {
            track.push(bend_of(&s.step(FRAME)));
        }
        let frames = track.len() - 1;
        assert_eq!(frames, 24);
        let mut worst = 0.0f64;
        for d in 1..5 {
            for k in 0..4 {
                let total = (track[frames][d][k] - track[0][d][k]).abs();
                let steps: Vec<f64> = (1..=frames).map(|f| (track[f][d][k] - track[f - 1][d][k]).abs()).collect();
                let peak = steps.iter().cloned().fold(0.0, f64::max);
                // a move of `total` eased over 15 frames or more never goes faster than 1.875 * total / 15 a frame
                let most = 1.875 * total / 15.0 + 0.004;
                worst = worst.max(peak / most);
                assert!(peak <= most, "r {r} digit {d} joint {k}: a step of {:.2} deg where an eased move peaks at {:.2}", peak.to_degrees(), most.to_degrees());
                if total > 0.2 {
                    let moving: Vec<usize> = (0..frames).filter(|i| steps[*i] > 1e-9).collect();
                    let (first, last) = (steps[moving[0]], steps[moving[moving.len() - 1]]);
                    assert!(first < 0.15 * peak && last < 0.15 * peak, "r {r} digit {d} joint {k}: starts at {:.2} and stops at {:.2} deg a frame, peak {:.2}", first.to_degrees(), last.to_degrees(), peak.to_degrees());
                }
            }
        }
        out += &format!("r {:.0} mm from the open hand, 24 frames, lag 2: the fastest joint step is {:.0} % of what an eased move allows\n", r * 1000.0, worst * 100.0);
    }
    note("smooth", &out);
}

#[test]
fn the_right_hand_is_the_left_hand_in_a_mirror() {
    let (l, r) = (anat::hand(L, Side::Left), anat::hand(L, Side::Right));
    for radius in [0.016, 0.060] {
        let (_, pl, _) = grip(&l, &Surface::handle(&l, radius, 0.26), 0.85);
        let (_, pr, _) = grip(&r, &Surface::handle(&r, radius, 0.26), 0.85);
        let (bl, br) = (bends(&l, &pl), bends(&r, &pr));
        for d in 0..5 {
            for k in 0..bl[d].len() {
                assert!((bl[d][k][0] - br[d][k][0]).abs() < 1e-6 && (bl[d][k][1] - br[d][k][1]).abs() < 1e-6, "digit {d} joint {k}: {:?} {:?}", bl[d][k], br[d][k]);
            }
        }
    }
}

#[test]
fn how_long_a_grip_and_a_frame_take() {
    let spec = anat::hand(L, Side::Left);
    let surface = Surface::handle(&spec, 0.016, 0.26);
    let mut s = HandSolver::new(spec.clone());
    let t0 = std::time::Instant::now();
    let rounds = 20;
    for i in 0..rounds {
        s.set(Intent { grip: Some(surface.clone()), tension: 0.5 + 0.01 * i as f64, ..Intent::default() }).unwrap();
    }
    let per_set = t0.elapsed().as_secs_f64() / rounds as f64;
    let t1 = std::time::Instant::now();
    let frames = 2000;
    for _ in 0..frames {
        s.step(FRAME);
    }
    let per_step = t1.elapsed().as_secs_f64() / frames as f64;
    note("speed", &format!("solving a grip (set): {:.2} ms; one frame (step): {:.1} microseconds\n", per_set * 1e3, per_step * 1e6));
    assert!(per_set < 0.5 && per_step < 0.01, "{per_set} {per_step}");
}
