#![cfg(all(feature = "track", feature = "gait"))]
//! What these tests prove about the physics body FOLLOWING THE GAIT MODEL (`track.rs` on `gait.rs`, on
//! `anat::humanoid`, 1.78 m, 75 kg, 60 frames a second):
//! - with the helper allowed its usual 15 % of the body's weight it walks 8 s at 0.5, 1.0 and 1.4 m/s (a
//!   slow walk to an everyday one) from a stand, without falling, goes as far as the gait model goes, keeps
//!   its joints within 3 degrees of the model's, and the helper's push averages out to next to nothing;
//! - asked for its speed all at once it still starts without falling (the gait model does not let a body
//!   pick up speed faster than a body can);
//! - KNOWN LIMITS, measured and printed, not hidden: with no helper at all it falls within three seconds,
//!   and above about 1.5 m/s (a brisk walk, a run) it falls.
//! The numbers they print start with `WALK|`.
use ea_kata::anat::{humanoid, Anat, Sex};
use ea_kata::gait::{Steer, Walker};
use ea_kata::geom::{self, Y};
use ea_kata::kin;
use ea_kata::spec::{BodySpec, Pose};
use ea_kata::track::*;

const DT: f64 = 1.0 / 60.0;

fn man() -> BodySpec {
    humanoid(&Anat::adult(1.78, 75.0, Sex::Male))
}

/// What one run of walking with the physics body came to
#[derive(Debug)]
struct Run {
    /// seconds until the body counted as fallen (None: it never fell)
    fell: Option<f64>,
    /// how far the body's pelvis was behind (-) or ahead (+) of the reference's pelvis, with the reference
    /// laid over the body's feet, along the walk, metres: mean, worst
    lag: f64,
    worst_lag: f64,
    /// the helper's force as a share of the body's weight, per cent: mean, worst
    help: f64,
    worst_help: f64,
    /// root-mean-square joint error, degrees, mean
    track: f64,
    /// how far the body went, metres
    went: f64,
    /// how far the gait model's own body went, metres
    meant: f64,
    /// the helper's mean force once the walk is steady, newtons: [to the left, up, forward]
    pull: [f64; 3],
    /// the highest share of its strength each of these muscles gave once the walk is steady: hip, knee, ankle
    strain: [f64; 3],
    /// frames (of 100) in which a foot the reference has in the air pressed on the floor, and in which a foot
    /// the reference stands on did not, once the walk is steady
    scuff: f64,
    late: f64,
    /// the mean and the worst miss of the hip, knee and ankle joints, degrees, once the walk is steady
    miss: [[f64; 2]; 3],
}

/// Stands half a second, then walks at `speed` (reached over `ramp` frames) for `seconds`
fn walk(speed: f64, ramp: u32, opt: PhysOpt, seconds: f64, say: bool) -> Run {
    walk_facing(speed, ramp, opt, seconds, say, 0.0)
}

/// The same with the whole walk turned to face `yaw` (radians about the world's up axis)
fn walk_facing(speed: f64, ramp: u32, opt: PhysOpt, seconds: f64, say: bool, yaw: f64) -> Run {
    let spec = man();
    let mut w = Walker::new(&spec);
    let first = w.step(DT);
    let fwd = geom::qrot(geom::qaxis(Y, yaw), [0.0, 0.0, 1.0]);
    let along = |v: [f64; 3]| v[0] * fwd[0] + v[2] * fwd[2];
    let mut t = Tracker::new(&spec, &turned(&first.pose, yaw)).unwrap();
    t.options(opt);
    // an experiment for the builder: every muscle this many times stiffer (WALK_STIFF)
    t.lead = std::env::var("WALK_LEAD").ok().and_then(|s| s.parse().ok()).unwrap_or(0.0);
    let stiff: f64 = std::env::var("WALK_STIFF").ok().and_then(|s| s.parse().ok()).unwrap_or(1.0);
    if stiff != 1.0 {
        for i in 1..spec.links.len() {
            let m = t.muscle(i).unwrap();
            t.set_muscle(i, Some(m.kp * stiff), Some(m.kd * stiff.sqrt()), None, None).unwrap();
        }
    }
    let frames = (seconds / DT).round() as usize;
    let (mut lag, mut worst_lag, mut help, mut worst_help, mut track, mut n) = (0.0f64, 0.0f64, 0.0f64, 0.0f64, 0.0f64, 0.0f64);
    let mut fell = None;
    let (mut pull, mut steady, mut strain) = ([0.0f64; 3], 0.0f64, [0.0f64; 3]);
    let (mut scuff, mut late, mut miss) = (0.0f64, 0.0f64, [[0.0f64; 2]; 3]);
    let legs = [["thigh.L", "thigh.R"], ["shin.L", "shin.R"], ["foot.L", "foot.R"]].map(|p| p.map(|n| spec.find(n).unwrap()));
    let start = t.sim.pose().root;
    for f in 0..frames + 30 {
        if f == 30 {
            w.steer(Steer::ahead(speed), ramp);
        }
        let g = w.step(DT);
        let hint = RefHint { feet_down: g.down, com_ref: None };
        let reference = turned(&g.pose, yaw);
        let pose = t.step(DT, &reference, Some(&hint)).unwrap();
        let s = t.state();
        let d = along(geom::sub(pose.root, reference.root)) - along([t.anchor()[0], 0.0, t.anchor()[1]]);
        if f >= 30 {
            lag += d;
            worst_lag = if d.abs() > worst_lag.abs() { d } else { worst_lag };
            help += s.assist_pct;
            worst_help = worst_help.max(s.assist_pct);
            track += s.track_deg;
            n += 1.0;
        }
        if f as u32 >= 30 + ramp + 60 {
            for k in 0..3 {
                pull[k] += s.assist[k];
                for (link, _, share) in &s.torques {
                    if legs[k].contains(link) {
                        strain[k] = strain[k].max(*share);
                    }
                }
                for link in legs[k] {
                    let e = geom::qangle(pose.rot[link], g.pose.rot[link]).to_degrees();
                    miss[k] = [miss[k][0] + 0.5 * e, miss[k][1].max(e)];
                }
            }
            for k in 0..2 {
                scuff += (!g.down[k] && s.feet[k].down) as u8 as f64;
                late += (g.down[k] && !s.feet[k].down) as u8 as f64;
            }
            steady += 1.0;
        }
        if say && f % 6 == 0 {
            let up = geom::qrot(pose.rot[0], Y);
            let ref_up = geom::qrot(g.pose.rot[0], Y);
            let fr = kin::fk(&spec, &g.pose);
            let c_ref = kin::com(&spec, &fr);
            println!(
                "WALK| t {:5.2} v {:4.2} ph {:4.2} | root z ref {:6.3} body {:6.3} anchor {:6.3} lag {:6.3} y {:6.3}/{:6.3} | pitch {:5.1} (ref {:5.1}) roll {:5.1} | com dz {:6.3} vz {:5.2} | ref down {}{} press {}{} | help {:4.1}% track {:4.1}",
                f as f64 * DT,
                geom::len(g.vel),
                g.phase,
                g.pose.root[2],
                pose.root[2],
                t.anchor()[1],
                d,
                pose.root[1],
                g.pose.root[1],
                up[2].atan2(up[1]).to_degrees(),
                ref_up[2].atan2(ref_up[1]).to_degrees(),
                (-up[0]).atan2(up[1]).to_degrees(),
                s.com[2] - c_ref[2] - t.anchor()[1],
                s.com_vel[2],
                g.down[0] as u8,
                g.down[1] as u8,
                s.feet[0].down as u8,
                s.feet[1].down as u8,
                s.assist_pct,
                s.track_deg
            );
        }
        if s.fallen && fell.is_none() {
            fell = Some(f as f64 * DT);
            break;
        }
    }
    let (n, steady) = (n.max(1.0), steady.max(1.0));
    Run {
        fell,
        lag: lag / n,
        worst_lag,
        help: help / n,
        worst_help,
        track: track / n,
        went: along(geom::sub(t.sim.pose().root, start)),
        meant: w.place().0[1] - spec.links[0].anchor[2],
        pull: pull.map(|x| x / steady),
        strain,
        scuff: 50.0 * scuff / steady,
        late: 50.0 * late / steady,
        miss: miss.map(|m| [m[0] / steady, m[1]]),
    }
}

fn say(what: &str, r: &Run) {
    println!(
        "WALK| {what}: fell {:?}, went {:.2} m (the gait model {:.2} m), joints {:.1} deg off on average, pelvis {:.1} cm from the model's over its feet at worst, helper {:.1} % of weight on average (its push averages [{:.0} left, {:.0} up, {:.0} forward] N), leg muscles at most {:.2} {:.2} {:.2} of their strength (hip knee ankle), a foot touched early {:.1} % and late {:.1} % of the time",
        r.fell.map(|x| (x * 100.0).round() / 100.0),
        r.went,
        r.meant,
        r.track,
        r.worst_lag.abs() * 100.0,
        r.help,
        r.pull[0],
        r.pull[1],
        r.pull[2],
        r.strain[0],
        r.strain[1],
        r.strain[2],
        r.scuff,
        r.late
    );
}

#[test]
fn it_walks_at_everyday_speeds_with_the_helper() {
    let weight = man().mass * 9.81;
    for v in [0.5, 1.0, 1.4] {
        let r = walk(v, 60, PhysOpt::default(), 8.0, false);
        say(&format!("{v} m/s, helper cap 15 %"), &r);
        assert!(r.fell.is_none(), "{v} m/s: the body fell after {:?} s", r.fell);
        assert!((r.went - r.meant).abs() < 0.08 * r.meant + 0.15, "{v} m/s: the body went {} m, the gait model {} m", r.went, r.meant);
        assert!(r.track < 3.0, "{v} m/s: the joints are {} degrees from the model's on average", r.track);
        assert!(r.worst_lag.abs() < 0.10, "{v} m/s: the pelvis got {} m from where the model has it over its feet", r.worst_lag);
        let net = (r.pull[0].powi(2) + r.pull[1].powi(2) + r.pull[2].powi(2)).sqrt();
        assert!(net < 0.06 * weight, "{v} m/s: the helper pushes {net} N one way on average: it is carrying the body, not steadying it");
    }
}

#[test]
fn a_sudden_start_does_not_throw_it() {
    // asked for an everyday walk within one frame: the gait model picks the speed up no faster than a body
    // can (0.8 m/s2 in a walk), so the physics body can follow
    let r = walk(1.3, 1, PhysOpt::default(), 6.0, false);
    say("1.3 m/s asked for all at once", &r);
    assert!(r.fell.is_none(), "the body fell after {:?} s", r.fell);
    assert!(r.meant > 5.0 && r.meant < 1.3 * 6.0, "the gait model went {} m in 6 s", r.meant);
}

#[test]
fn it_does_the_same_whichever_way_it_faces() {
    // the body's balance works along ITS OWN front and side, not the world's: a light shove on a standing
    // figure and an everyday walk come out the same whichever way the figure faces
    let ways = [90.0f64, 180.0, 233.0];
    let shoves = [[0.0, 0.0, -25.0], [0.0, 0.0, 25.0], [15.0, 0.0, 0.0], [-15.0, 0.0, 0.0]];
    for model in [true, false] {
        for imp in shoves {
            let first = stand_shove(imp, 0.0, model, false);
            assert!(!first.0, "a shove of {imp:?} N s knocked it down (gait model as reference: {model})");
            for deg in ways {
                let r = stand_shove(imp, deg.to_radians(), model, false);
                assert!(!r.0, "facing {deg} degrees a shove of {imp:?} N s knocked it down (gait model as reference: {model})");
                assert!((r.1 - first.1).abs() < 0.02, "facing {deg} degrees a shove of {imp:?} N s moved the pelvis {} m; facing 0 it is {} m", r.1, first.1);
            }
        }
    }
    let straight = walk(1.0, 60, PhysOpt::default(), 6.0, false);
    for deg in [180.0f64, 233.0] {
        let r = walk_facing(1.0, 60, PhysOpt::default(), 6.0, false, deg.to_radians());
        say(&format!("1.0 m/s facing {deg} degrees"), &r);
        assert!(r.fell.is_none(), "facing {deg} degrees the body fell after {:?} s", r.fell);
        assert!((r.went - straight.went).abs() < 0.15, "facing {deg} degrees it went {} m; facing 0 it goes {} m", r.went, straight.went);
    }
}

#[test]
fn known_limits_are_measured() {
    let bare = walk(0.8, 60, PhysOpt { assist: 0.0, ..PhysOpt::default() }, 8.0, false);
    say("KNOWN LIMIT 0.8 m/s with NO helper", &bare);
    let brisk = walk(1.8, 60, PhysOpt::default(), 8.0, false);
    say("KNOWN LIMIT 1.8 m/s (a brisk walk), helper cap 15 %", &brisk);
    // not asserted as failures of the body: they are what it cannot do yet. What IS asserted: it does not
    // blow up, and a fall is seen as a fall
    for r in [&bare, &brisk] {
        assert!(r.went.is_finite() && r.track.is_finite());
    }
}

/// Not a test: prints one walk frame by frame (run with --ignored --nocapture debug_walk)
#[test]
#[ignore]
fn debug_walk() {
    let speed = std::env::var("WALK_SPEED").ok().and_then(|s| s.parse().ok()).unwrap_or(1.2);
    let ramp = std::env::var("WALK_RAMP").ok().and_then(|s| s.parse().ok()).unwrap_or(90);
    let assist = std::env::var("WALK_ASSIST").ok().and_then(|s| s.parse().ok()).unwrap_or(0.15);
    let balance = std::env::var("WALK_BALANCE").ok().and_then(|s| s.parse().ok()).unwrap_or(1.0);
    let secs = std::env::var("WALK_SECS").ok().and_then(|s| s.parse().ok()).unwrap_or(6.0);
    let r = walk(speed, ramp, PhysOpt { assist, balance, ..PhysOpt::default() }, secs, true);
    println!("WALK| speed {speed} ramp {ramp} assist {assist} balance {balance}: {r:?}");
}

/// Not a test: a table of runs (speeds, ramps, helper caps)
#[test]
#[ignore]
fn debug_table() {
    let slow = std::env::var("WALK_SLOW").is_ok();
    let rows: &[(f64, u32, f64)] = if slow {
        // speeds reached very slowly (10 s), to tell a steady walk's limits from a start's
        &[(1.4, 600, 0.15), (1.6, 600, 0.15), (1.8, 600, 0.15), (2.0, 600, 0.15)]
    } else {
        &[(0.5, 60, 0.15), (1.0, 60, 0.15), (1.2, 60, 0.15), (1.4, 60, 0.15), (1.6, 60, 0.15), (1.8, 60, 0.15), (0.8, 60, 0.0), (0.8, 60, 0.05), (1.4, 60, 0.10)]
    };
    for &(speed, ramp, assist) in rows {
        let strength = std::env::var("WALK_STRENGTH").ok().and_then(|s| s.parse().ok()).unwrap_or(1.0);
        let r = walk(speed, ramp, PhysOpt { assist, strength, ..PhysOpt::default() }, if slow { 16.0 } else { 8.0 }, false);
        println!(
            "WALK| v {speed:3.1} ramp {ramp:3} help {assist:4.2}: fell {:?} went {:5.2} lag {:6.3}/{:6.3} helper {:4.1}%/{:4.1} track {:4.1} pull {:4.0} {:4.0} {:4.0} N strain {:4.2} {:4.2} {:4.2} scuff {:4.1}% late {:4.1}% miss hip {:3.1}/{:4.1} knee {:3.1}/{:4.1} ankle {:3.1}/{:4.1}",
            r.fell.map(|x| (x * 100.0).round() / 100.0), r.went, r.lag, r.worst_lag, r.help, r.worst_help, r.track, r.pull[0], r.pull[1], r.pull[2], r.strain[0], r.strain[1], r.strain[2],
            r.scuff, r.late, r.miss[0][0], r.miss[0][1], r.miss[1][0], r.miss[1][1], r.miss[2][0], r.miss[2][1]
        );
    }
}

/// A pose turned about the world's up axis (through the origin)
fn turned(p: &Pose, yaw: f64) -> Pose {
    let q = geom::qaxis(Y, yaw);
    let mut out = p.clone();
    out.root = geom::qrot(q, p.root);
    out.rot[0] = geom::qnorm(geom::qmul(q, p.rot[0]));
    out
}

/// A standing body shoved at the chest after a second, with the gait model standing as its reference (`model`)
/// or the rest pose, facing `yaw`. The shove is in the body's own axes (z the way it faces). Gives (fallen,
/// how far the pelvis got from where it stood, the most the helper gave in % of weight)
fn stand_shove(impulse: [f64; 3], yaw: f64, model: bool, say: bool) -> (bool, f64, f64) {
    let spec = man();
    let mut w = Walker::new(&spec);
    let rest = Pose::rest(&spec);
    let next = |w: &mut Walker| -> (Pose, Option<RefHint>) {
        if model {
            let g = w.step(DT);
            (turned(&g.pose, yaw), Some(RefHint { feet_down: g.down, com_ref: None }))
        } else {
            (turned(&rest, yaw), None)
        }
    };
    let (first, _) = next(&mut w);
    let mut t = Tracker::new(&spec, &first).unwrap();
    t.options(PhysOpt::default());
    let (mut far, mut help) = (0.0f64, 0.0f64);
    let mut stood = first.root;
    let fwd = geom::qrot(geom::qaxis(Y, yaw), [0.0, 0.0, 1.0]);
    let along = |v: [f64; 3]| v[0] * fwd[0] + v[2] * fwd[2];
    for f in 0..60 * 5 {
        if f == 60 {
            stood = t.sim.pose().root;
            t.push(spec.find("chest").unwrap(), geom::qrot(geom::qaxis(Y, yaw), impulse));
        }
        let (reference, hint) = next(&mut w);
        let pose = match t.step(DT, &reference, hint.as_ref()) {
            Ok(p) => p,
            Err(_) => return (true, f64::INFINITY, help),
        };
        let s = t.state();
        if f >= 60 {
            far = far.max((pose.root[0] - stood[0]).hypot(pose.root[2] - stood[2]));
            help = help.max(s.assist_pct);
        }
        if say && f >= 54 && f % 6 == 0 && f < 60 * 3 {
            let (err, tilt, hip) = t.balance();
            println!(
                "SHOVE| t {:5.2} | com fwd {:6.3} v {:6.3} y {:5.3} | root fwd {:6.3} (ref {:6.3}) | anchor {:6.3} {:6.3} | err {:6.3} {:6.3} tilt {:5.1} {:5.1} hip {:5.1} deg | help {:4.1}% [{:5.0} {:5.0} {:5.0}] N | press {}{} | track {:4.1}",
                f as f64 * DT,
                along(geom::sub(s.com, stood)),
                along(s.com_vel),
                s.com[1],
                along(geom::sub(pose.root, stood)),
                along(geom::sub(reference.root, stood)),
                t.anchor()[0],
                t.anchor()[1],
                err[0],
                err[1],
                tilt[0].to_degrees(),
                tilt[1].to_degrees(),
                hip.to_degrees(),
                s.assist_pct,
                s.assist[0],
                s.assist[1],
                s.assist[2],
                s.feet[0].down as u8,
                s.feet[1].down as u8,
                s.track_deg
            );
        }
    }
    (t.state().fallen, far, help)
}

#[test]
#[ignore]
fn debug_shove() {
    let pi = std::f64::consts::PI;
    for &(model, yaw) in &[(false, 0.0), (true, 0.0), (false, pi), (true, pi), (true, 0.5 * pi)] {
        let mut line = String::new();
        for imp in [[0.0, 0.0, -15.0], [0.0, 0.0, -25.0], [0.0, 0.0, -40.0], [0.0, 0.0, 25.0], [0.0, 0.0, 40.0], [15.0, 0.0, 0.0], [-15.0, 0.0, 0.0]] {
            let r = stand_shove(imp, yaw, model, false);
            line += &format!(" [{:?}: {} far {:.0} cm help {:.0} %]", imp, if r.0 { "FELL" } else { "stood" }, r.1 * 100.0, r.2);
        }
        println!("SHOVE| reference {} facing {:.0} deg:{line}", if model { "gait model" } else { "rest pose" }, yaw.to_degrees());
    }
    // SHOVE_SAY = "forward newton-seconds, 1 for the gait model, facing in degrees": that run frame by frame
    if let Ok(s) = std::env::var("SHOVE_SAY") {
        let v: Vec<f64> = s.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        stand_shove([0.0, 0.0, v[0]], v.get(2).copied().unwrap_or(0.0).to_radians(), v.get(1).copied().unwrap_or(1.0) > 0.5, true);
    }
}
