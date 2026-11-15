#![cfg(feature = "track")]
//! What these tests prove about `track.rs` (all on `anat::humanoid`, 1.78 m, 75 kg, 60 frames a second):
//! - it stands 20 s with the helper allowed (0.15 of its weight) and the helper is hardly used; the floor
//!   carries its weight and the centre of mass is inside the support;
//! - with NO helper it stands 20 s and follows two slow squats;
//! - it follows a two-arm raise;
//! - the ankle feedback helps: after the same shove the body with feedback ends nearer to where it stood;
//! - shoves: how big a shove at the chest is ridden out and how big a one knocks it down (printed);
//! - with no muscle strength it falls; two runs are the same bit for bit; muscles can be read and set, the
//!   history gives the last frames back, bad input gives a message.
use ea_kata::anat::{humanoid, Anat, Sex};
use ea_kata::geom::{self, IDENT, V3, X, Z};
use ea_kata::kin;
use ea_kata::spec::{BodySpec, Pose};
use ea_kata::track::*;

const DT: f64 = 1.0 / 60.0;

fn man() -> BodySpec {
    humanoid(&Anat::adult(1.78, 75.0, Sex::Male))
}

fn opt(assist: f64) -> PhysOpt {
    PhysOpt { assist, ..PhysOpt::default() }
}

/// A balanced squat `depth` metres deep: feet where they are, trunk bent forward, pelvis back
fn squat(spec: &BodySpec, depth: f64) -> Pose {
    let rest = Pose::rest(spec);
    let com0 = kin::com(spec, &kin::fk(spec, &rest));
    let (hip, knee, foot) = (spec.find("thigh.L").unwrap(), spec.find("shin.L").unwrap(), spec.find("foot.L").unwrap());
    let (h, k, a) = (spec.links[hip].anchor, spec.links[knee].anchor, spec.links[foot].anchor);
    let (thigh, shin) = (geom::dist(h, k), geom::dist(k, a));
    // The shins tilt forward with the depth, but never more than 15 degrees: an ankle bends about 20, and a
    // body whose ankles stop tips over backward. The hips go back as far as the thighs then need, and the
    // trunk leans forward until the centre of mass is over the feet again (what a person does in a squat).
    let tilt = (depth / 0.15 * 0.26).min(0.26);
    let (knee_y, knee_z) = (a[1] + shin * tilt.cos(), a[2] + shin * tilt.sin());
    let hip_y = h[1] - depth - (k[1] - a[1] - shin).max(0.0);
    let hip_z = knee_z - (thigh * thigh - (hip_y - knee_y).powi(2)).max(0.0).sqrt();
    let pose = |lean: f64| {
        let mut p = rest.clone();
        p.root[1] += hip_y - h[1];
        p.root[2] += hip_z - h[2];
        // the lean comes mostly from the hips (the pelvis tips forward), a little from the back
        p.rot[0] = geom::qaxis(X, 0.7 * lean);
        for name in ["spine", "chest"] {
            if let Some(i) = spec.find(name) {
                p.rot[i] = geom::qaxis(X, 0.15 * lean);
            }
        }
        for side in ["foot.L", "foot.R"] {
            let f = spec.find(side).unwrap();
            let ankle = spec.links[f].anchor;
            kin::limb_to(spec, &mut p, f, ankle, [ankle[0], ankle[1] + 0.3, ankle[2] + 1.0], Some(IDENT));
        }
        p
    };
    let (mut lo, mut hi) = (0.0f64, 1.4f64);
    for _ in 0..24 {
        let mid = 0.5 * (lo + hi);
        if kin::com(spec, &kin::fk(spec, &pose(mid)))[2] < com0[2] { lo = mid } else { hi = mid }
    }
    pose(0.5 * (lo + hi))
}

fn flat(a: V3, b: V3) -> f64 {
    (a[0] - b[0]).hypot(a[2] - b[2])
}

#[test]
fn it_stands_twenty_seconds_and_the_numbers_are_real() {
    let spec = man();
    let rest = Pose::rest(&spec);
    let mut t = Tracker::new(&spec, &rest).unwrap();
    let (mut far, mut assist, mut worst_track) = (0.0f64, 0.0f64, 0.0f64);
    for _ in 0..1200 {
        let p = t.step(DT, &rest, None).unwrap();
        let s = t.state();
        far = far.max(geom::dist(p.root, rest.root));
        assist += s.assist_pct / 1200.0;
        worst_track = worst_track.max(s.track_deg);
    }
    let s = t.state();
    let weight = spec.mass * 9.81;
    let carried = s.feet[0].force + s.feet[1].force;
    println!(
        "TRACK| stand 20 s, helper cap 15 %: pelvis at most {:.1} mm away, helper used {assist:.3} % of weight on average, \
         worst joint error {worst_track:.2} deg rms, feet carry {carried:.1} N of {weight:.1} N (left {:.1}, right {:.1}), \
         margin {:.1} cm, fallen {}",
        far * 1e3,
        s.feet[0].force,
        s.feet[1].force,
        s.margin * 100.0,
        s.fallen
    );
    assert!(!s.fallen && far < 0.03 && worst_track < 3.0 && assist < 2.0);
    assert!((carried - weight).abs() < 0.03 * weight, "the feet carry {carried} N, the body weighs {weight} N");
    assert!(s.feet[0].down && s.feet[1].down && s.margin > 0.02 && (s.mass - 75.0).abs() < 0.1);
}

#[test]
fn with_no_helper_it_stands_and_squats() {
    let spec = man();
    let rest = Pose::rest(&spec);
    let mut t = Tracker::new(&spec, &rest).unwrap();
    t.options(opt(0.0));
    let mut far = 0.0f64;
    for _ in 0..1200 {
        let p = t.step(DT, &rest, None).unwrap();
        far = far.max(geom::dist(p.root, rest.root));
    }
    assert!(!t.state().fallen && far < 0.03, "standing with no helper: pelvis {far} m away");
    // the reference itself must be a pose a human can take: every joint inside its range at the deepest point
    let env = ea_kata::anat::envelope(&spec, &Anat::adult(1.78, 75.0, Sex::Male));
    let deepest = squat(&spec, 0.15);
    let (held, pulled, over) = env.hold(&deepest);
    println!("TRACK| the deepest squat pose: {pulled} joints outside their range, the worst by {over:.2} deg");
    for (i, l) in spec.links.iter().enumerate() {
        let off = geom::qangle(held.rot[i], deepest.rot[i]).to_degrees();
        let at = geom::split(l.twist, deepest.rot[i]);
        if off > 0.01 || ["spine", "chest", "thigh.L", "shin.L", "foot.L"].contains(&l.name.as_str()) {
            println!(
                "TRACK|   {}: turned [{:.1} {:.1} {:.1}] deg, range x [{:.0} {:.0}] y [{:.0} {:.0}] z [{:.0} {:.0}], outside by {off:.2} deg",
                l.name, at[0].to_degrees(), at[1].to_degrees(), at[2].to_degrees(),
                l.limit[0][0].to_degrees(), l.limit[0][1].to_degrees(), l.limit[1][0].to_degrees(), l.limit[1][1].to_degrees(),
                l.limit[2][0].to_degrees(), l.limit[2][1].to_degrees()
            );
        }
    }
    assert!(over < 0.5, "the squat reference leaves the anatomical ranges by {over} deg: fix the reference, not the body");
    let (mut sum, mut worst, mut low, mut frames) = (0.0f64, 0.0f64, 0.0f64, 0);
    for f in 0..480 {
        let depth = 0.15 * 0.5 * (1.0 - (std::f64::consts::TAU * f as f64 / 240.0).cos());
        let want = squat(&spec, depth);
        let p = t.step(DT, &want, None).unwrap();
        let s = t.state();
        assert_eq!(s.assist_n, 0.0);
        sum += s.track_deg;
        worst = worst.max(s.track_deg);
        low = low.max(rest.root[1] - p.root[1]);
        frames += 1;
    }
    let s = t.state();
    println!(
        "TRACK| no helper: stood 20 s (pelvis at most {:.1} mm away), then two squats of 15 cm in 8 s: joint error \
         {:.2} deg rms on average, {worst:.2} at worst, pelvis went {:.1} cm down, fallen {}",
        far * 1e3,
        sum / frames as f64,
        low * 100.0,
        s.fallen
    );
    assert!(!s.fallen && sum / (frames as f64) < 6.0 && low > 0.10);
}

#[test]
fn it_follows_a_two_arm_raise() {
    let spec = man();
    let rest = Pose::rest(&spec);
    let mut t = Tracker::new(&spec, &rest).unwrap();
    let (l, r) = (spec.find("upperarm.L").unwrap(), spec.find("upperarm.R").unwrap());
    let (mut sum, mut worst) = (0.0f64, 0.0f64);
    for f in 0..300 {
        let u = (f as f64 / 120.0).min(1.0) - ((f as f64 - 180.0) / 120.0).clamp(0.0, 1.0);
        let a = 1.4 * (u * u * (3.0 - 2.0 * u));
        let mut want = rest.clone();
        want.rot[l] = geom::qaxis(Z, a);
        want.rot[r] = geom::qaxis(Z, -a);
        t.step(DT, &want, None).unwrap();
        let s = t.state();
        sum += s.track_deg / 300.0;
        worst = worst.max(s.track_deg);
    }
    println!("TRACK| two arms raised 80 deg to the side and lowered in 5 s: joint error {sum:.2} deg rms on average, {worst:.2} at worst");
    assert!(!t.state().fallen && sum < 6.0);
}

/// Stand 1 s, shove the chest, go on for `seconds`: (fallen, how far the pelvis ended from its start on the
/// floor plane, the furthest it got, the most the helper gave as % of weight)
fn shove(impulse: V3, assist: f64, balance: f64, seconds: usize) -> (bool, f64, f64, f64) {
    let spec = man();
    let rest = Pose::rest(&spec);
    let mut t = Tracker::new(&spec, &rest).unwrap();
    t.options(PhysOpt { assist, balance, ..PhysOpt::default() });
    for _ in 0..60 {
        t.step(DT, &rest, None).unwrap();
    }
    t.push(spec.find("chest").unwrap(), impulse);
    let (mut far, mut help) = (0.0f64, 0.0f64);
    let mut p = rest.clone();
    for _ in 0..seconds * 60 {
        match t.step(DT, &rest, None) {
            Ok(q) => p = q,
            Err(_) => return (true, f64::INFINITY, f64::INFINITY, help),
        }
        far = far.max(flat(p.root, rest.root));
        help = help.max(t.state().assist_pct);
    }
    (t.state().fallen, flat(p.root, rest.root), far, help)
}

#[test]
fn the_ankle_feedback_helps_after_a_shove() {
    let with = shove([0.0, 0.0, 12.0], 0.0, 1.0, 4);
    let without = shove([0.0, 0.0, 12.0], 0.0, 0.0, 4);
    let side_with = shove([10.0, 0.0, 0.0], 0.0, 1.0, 4);
    let side_without = shove([10.0, 0.0, 0.0], 0.0, 0.0, 4);
    println!(
        "TRACK| 12 N s forward at the chest, no helper: with ankle feedback fallen {} (pelvis got {:.1} cm away, ended \
         {:.1} cm away); without: fallen {} ({:.1} cm, ended {:.1} cm). 10 N s to the left: with {} ({:.1} cm, {:.1} cm), \
         without {} ({:.1} cm, {:.1} cm)",
        with.0,
        with.2 * 100.0,
        with.1 * 100.0,
        without.0,
        without.2 * 100.0,
        without.1 * 100.0,
        side_with.0,
        side_with.2 * 100.0,
        side_with.1 * 100.0,
        side_without.0,
        side_without.2 * 100.0,
        side_without.1 * 100.0
    );
    assert!(!with.0 && !side_with.0, "with the feedback a light shove must be ridden out");
    assert!(with.2 < without.2 || without.0, "forward: the feedback must not make it worse");
    assert!(side_with.2 < side_without.2 || side_without.0, "sideways: the feedback must not make it worse");
}

#[test]
fn how_big_a_shove_it_rides_out() {
    // forward shoves at the chest, in newton-seconds; the largest ridden out and the smallest that fells it
    let mut line = String::new();
    let mut rides = [0.0f64; 2];
    for (k, assist) in [0.0, 0.15].into_iter().enumerate() {
        let mut all_stood = true;
        for imp in [10.0, 20.0, 30.0, 40.0, 60.0, 80.0, 110.0, 150.0] {
            let r = shove([0.0, 0.0, imp], assist, 1.0, 4);
            if r.0 {
                all_stood = false;
            } else if all_stood {
                rides[k] = imp;
            }
            line += &format!(" [{imp:.0} N s: {} far {:.0} cm help {:.0} %]", if r.0 { "FELL" } else { "stood" }, r.2.min(9.99) * 100.0, r.3);
        }
        line += if k == 0 { " || helper 15 %:" } else { "" };
    }
    println!("TRACK| shoves forward at the chest, no helper:{line}");
    println!("TRACK| largest shove ridden out: {:.0} N s with no helper, {:.0} N s with the helper at 15 % of weight", rides[0], rides[1]);
    assert!(rides[0] >= 10.0, "with no helper a 10 N s shove must be ridden out");
    assert!(rides[1] >= rides[0], "the helper must not make it worse");
    assert!(shove([0.0, 0.0, 150.0], 0.15, 1.0, 4).0, "a 150 N s shove must knock it down");
}

#[test]
fn with_no_muscle_strength_it_falls() {
    let spec = man();
    let rest = Pose::rest(&spec);
    let mut t = Tracker::new(&spec, &rest).unwrap();
    t.options(PhysOpt { assist: 0.0, strength: 0.0, ..PhysOpt::default() });
    let mut when = None;
    for f in 0..180 {
        t.step(DT, &rest, None).unwrap();
        if t.state().fallen && when.is_none() {
            when = Some(f);
        }
    }
    println!("TRACK| muscles at zero strength, no helper: fallen after {:?} frames, pelvis {:.2} m above the floor", when, t.sim.pose().root[1]);
    assert!(when.is_some(), "a body with no muscles must fall");
}

#[test]
fn two_runs_are_the_same_and_the_books_are_kept() {
    let spec = man();
    let rest = Pose::rest(&spec);
    let run = || {
        let mut t = Tracker::new(&spec, &rest).unwrap();
        t.push(spec.find("chest").unwrap(), [5.0, 0.0, 8.0]);
        let mut p = rest.clone();
        for f in 0..120 {
            p = t.step(DT, &squat(&spec, 0.05 * (f as f64 / 120.0)), None).unwrap();
        }
        (p, t)
    };
    let (a, mut t) = run();
    let (b, _) = run();
    assert_eq!(a, b, "two identical runs gave different poses");
    let h = t.history(10);
    assert_eq!(h.len(), 10);
    assert!(h.iter().all(|x| x.dt == DT && x.substeps == 8 && x.reference.rot.len() == spec.links.len()));
    assert_eq!(t.history(100_000).len(), 120);
    let knee = spec.find("shin.L").unwrap();
    let m = t.muscle(knee).unwrap();
    let m2 = t.set_muscle(knee, Some(m.kp * 2.0), None, None, None).unwrap();
    assert_eq!((m2.kp, m2.kd, m2.strength), (m.kp * 2.0, m.kd, m.strength));
    assert!(t.set_muscle(0, Some(1.0), None, None, None).is_err());
    assert!(t.set_muscle(knee, Some(-1.0), None, None, None).is_err());
    assert!(t.set_muscle(knee, None, None, None, Some([[1.0, 0.0], [0.0, 0.0], [0.0, 0.0]])).is_err());
    assert!(t.step(0.0, &rest, None).is_err());
    assert!(t.step(DT, &Pose { root: rest.root, rot: vec![IDENT; 3] }, None).is_err());
    t.reset(&rest);
    assert!(!t.state().fallen && t.history(5).is_empty());
}

#[test]
#[ignore = "prints the no-helper squat frame by frame, for the builder"]
fn debug_squat() {
    let spec = man();
    let rest = Pose::rest(&spec);
    let mut t = Tracker::new(&spec, &rest).unwrap();
    t.options(opt(0.0));
    for _ in 0..120 {
        t.step(DT, &rest, None).unwrap();
    }
    let foot = spec.find("foot.L").unwrap();
    for f in 0..300 {
        let depth = 0.15 * 0.5 * (1.0 - (std::f64::consts::TAU * f as f64 / 240.0).cos());
        let want = squat(&spec, depth);
        let p = t.step(DT, &want, None).unwrap();
        if f % 12 == 0 || t.state().fallen {
            let s = t.state();
            let fr = kin::fk(&spec, &p);
            let rf = kin::fk(&spec, &want);
            let sole = fr.point(&spec, foot, spec.links[foot].point);
            let rsole = rf.point(&spec, foot, spec.links[foot].point);
            let rc = kin::com(&spec, &rf);
            let up = geom::qrot(p.rot[0], geom::Y);
            println!(
                "DBG f{f:3} depth {:.3} | com z-foot {:+.3} (ref {:+.3}) vz {:+.3} | pelvis y {:.3} (ref {:.3}) z {:+.3} (ref {:+.3}) pitch {:+.1} deg | tilt fwd {:+.3} | feet {:.0}+{:.0} N cop z-foot {:+.3} | margin {:+.3} track {:.1} fallen {}",
                depth, s.com[2] - sole[2], rc[2] - rsole[2], s.com_vel[2], p.root[1], want.root[1], p.root[2], want.root[2],
                up[2].atan2(up[1]).to_degrees(), t.feedback()[1], s.feet[0].force, s.feet[1].force, s.feet[0].cop[1] - sole[2], s.margin, s.track_deg, s.fallen
            );
            let mut legs = String::new();
            for name in ["thigh.L", "shin.L", "foot.L", "toe.L", "spine", "chest"] {
                let i = spec.find(name).unwrap();
                let e = geom::qlog(geom::qmul(geom::qconj(p.rot[i]), want.rot[i]));
                let have = geom::qlog(p.rot[i]);
                let share = s.torques.iter().find(|x| x.0 == i).map(|x| (x.1, x.2)).unwrap_or((0.0, 0.0));
                legs += &format!(" {name}: at {:+.1} off {:+.1} deg, {:.0} N m = {:.0} %;", have[0].to_degrees(), e[0].to_degrees(), share.0, share.1 * 100.0);
            }
            println!("DBG      {legs}");
            if f == 0 {
                for name in ["thigh.L", "shin.L", "foot.L", "toe.L", "spine"] {
                    let m = t.muscle(spec.find(name).unwrap()).unwrap();
                    println!("DBG muscle {name}: kp {:.0} kd {:.1} strength {:.0}", m.kp, m.kd, m.strength);
                }
            }
            if s.fallen { break; }
        }
    }
}
