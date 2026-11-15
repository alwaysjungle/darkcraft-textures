#![cfg(feature = "sim")]
//! What these tests prove about `sim.rs`.
//! On a hand-made block (always):
//! - the smooth cap keeps small sizes, never passes the cap and its slope is its slope;
//! - a block on a slope (the floor stays level, gravity is tilted) holds below atan(mu) and slides above
//!   it with the acceleration of the textbook;
//! - bad input gives a message and never stops the program.
//! On `anat::humanoid` (with the feature `anat`: `--features "sim anat"`):
//! - standing in its rest pose with its muscles holding that pose it stays up for 10 s, no helper
//!   (pelvis within 2 cm, upright within 3 degrees, soles slide under 2 mm), and the feet carry its weight;
//!   a small woman and a big man stand too, and so does the standard body at half and at twice the
//!   usual number of steps;
//! - dropped from 20 cm it lands and comes to rest; tipped over it falls and lies still;
//! - a push changes its momentum by the impulse given (push, floor and gravity together);
//! - two runs are the same bit for bit;
//! - muscles bring joints to their targets and no light bone whips round; a target turn rate is
//!   followed in the parent's frame; a muscle gives no more than its strength; a joint pushed out of its
//!   range is held by the range spring; the helper carries the root and never pulls harder than its cap;
//!   a limp body falls into a heap and the numbers stay real; gravity is the params' whatever the model
//!   holds;
//! - the same step gives the same numbers on plain numbers and on the tape, and the slopes from the
//!   tape, from `Dual` and from differences agree;
//! - how long one step takes (printed).
//! Lines that start with "SIM|" are the numbers the report quotes (run with `-- --nocapture`).
use ea_kata::geom;
use ea_kata::math::Vec3;
use ea_kata::sim::*;
use ea_kata::spec::{BodySpec, Contact, Joint, Link, Shape};

// ---------------------------------------------------------------- a block

/// A 10 kg box, 40 by 20 by 30 cm, on four corner points
fn block(mu: f64) -> BodySpec {
    let (hx, hy, hz) = (0.2, 0.1, 0.15);
    let corner = |x: f64, z: f64| Contact { at: [x, 0.0, z], r: 0.0, mu };
    let link = Link {
        name: "pelvis".into(),
        parent: None,
        joint: Joint::Free,
        anchor: [0.0, hy, 0.0],
        end: [0.0, 2.0 * hy, 0.0],
        point: [0.0, hy, 0.0],
        mass: 10.0,
        com: [0.0, hy, 0.0],
        shape: Shape::Box { lo: [-hx, 0.0, -hz], hi: [hx, 2.0 * hy, hz] },
        twist: 1,
        limit: [[-3.0, 3.0]; 3],
        kp: 0.0,
        kd: 0.0,
        strength: 0.0,
        contacts: vec![corner(-hx, -hz), corner(hx, -hz), corner(-hx, hz), corner(hx, hz)],
    };
    BodySpec { name: "block".into(), links: vec![link], stature: 2.0 * hy, mass: 10.0 }
}

/// The block on a slope of `angle` for 3 s: (x at 1.5 s, x at 3 s, speed along the slope at 1 s, at 3 s,
/// how far the anchors moved)
fn on_a_slope(angle: f64, mu: f64) -> (f64, f64, f64, f64, f64) {
    let spec = block(mu);
    let mut sim = Sim::new(&spec).unwrap();
    sim.params.gravity = Vec3::new(9.81 * angle.sin(), -9.81 * angle.cos(), 0.0);
    let control = sim.rest_control();
    let (mut x_mid, mut v_one) = (0.0, 0.0);
    let mut first_anchor = None;
    for frame in 1..=180 {
        sim.frame(&control, 1.0 / 60.0, 8).unwrap();
        if first_anchor.is_none() && sim.contacts.on[0] {
            first_anchor = Some(sim.contacts.anchor[0]);
        }
        if frame == 60 {
            v_one = sim.state.v[3];
        }
        if frame == 90 {
            x_mid = sim.state.root_pos.x;
        }
    }
    let a0 = first_anchor.expect("the block never touched the floor");
    let dragged = (sim.contacts.anchor[0][0] - a0[0]).hypot(sim.contacts.anchor[0][1] - a0[1]);
    (x_mid, sim.state.root_pos.x, v_one, sim.state.v[3], dragged)
}

#[test]
fn a_block_on_a_slope_holds_below_the_friction_angle_and_slides_above_it() {
    let mu = 0.6f64;
    let edge = mu.atan();
    // below: it gives a little (the friction spring), then stays
    let (x_mid, x_end, _, v_end, dragged) = on_a_slope(0.95 * edge, mu);
    println!(
        "SIM| slope at 0.95 atan(mu): moved {:.3} mm in all, {:.5} mm in the last 1.5 s, speed {:.2e} m/s, anchor dragged {:.3} mm",
        x_end * 1e3,
        (x_end - x_mid) * 1e3,
        v_end,
        dragged * 1e3
    );
    assert!(x_end.abs() < 5e-3, "the block crept {x_end} m on a slope it should hold on");
    assert!((x_end - x_mid).abs() < 2e-5, "the block still creeps: {} m in 1.5 s", x_end - x_mid);
    assert!(v_end.abs() < 1e-4, "the block still moves at {v_end} m/s");
    // above: it slides with g (sin - mu cos)
    let steep = 1.05 * edge;
    let (_, x_end, v_one, v_end, dragged) = on_a_slope(steep, mu);
    let want = 9.81 * (steep.sin() - mu * steep.cos());
    let got = (v_end - v_one) / 2.0;
    println!(
        "SIM| slope at 1.05 atan(mu): slid {:.3} m, acceleration {:.4} m/s2 (textbook {:.4}), anchor dragged {:.3} m",
        x_end, got, want, dragged
    );
    assert!(x_end > 0.5, "the block should have slid, it moved {x_end} m");
    assert!((got - want).abs() < 0.03 * want, "sliding acceleration {got}, the textbook says {want}");
    assert!(dragged > 0.5, "the anchor of a sliding point must follow it (it moved {dragged} m)");
}

#[test]
fn the_smooth_cap_keeps_small_sizes_and_never_passes_the_cap() {
    let cap = 10.0;
    for i in 0..=400 {
        let m = i as f64 * 0.05;
        let (g, slope) = soft_cap(m, cap);
        assert!(g >= 0.0 && g <= cap + 1e-12 && g <= m + 1e-12, "cap({m}) = {g}");
        assert!((0.0..=1.0).contains(&slope));
        if m <= KNEE * cap {
            assert_eq!((g, slope), (m, 1.0));
        }
        if m >= (2.0 - KNEE) * cap {
            assert_eq!((g, slope), (cap, 0.0));
        }
        let (lo, hi) = ((m - 1e-6).max(0.0), m + 1e-6);
        let by_difference = (soft_cap(hi, cap).0 - soft_cap(lo, cap).0) / (hi - lo);
        assert!((by_difference - slope).abs() < 1e-5, "slope at {m}: {slope}, by difference {by_difference}");
    }
    assert_eq!(soft_cap(3.0, 0.0), (0.0, 0.0));
    assert_eq!(soft_cap(3.0, f64::INFINITY), (3.0, 1.0));
}

#[test]
fn bad_input_gives_a_message_and_never_stops_the_program() {
    let spec = block(0.6);
    let mut sim = Sim::new(&spec).unwrap();
    let good = sim.rest_control();
    assert!(sim.frame(&good, 0.0, 8).is_err());
    assert!(sim.frame(&good, f64::NAN, 8).is_err());
    let msg = sim.frame(&good, 1.0 / 60.0, 0).unwrap_err();
    assert!(msg.contains("frame"), "the message should say how to call it: {msg}");
    let mut bad = good.clone();
    bad.target.clear();
    assert!(sim.step(&bad).is_err());
    let mut bad = good.clone();
    bad.tau = vec![0.0; 3];
    assert!(sim.step(&bad).is_err());
    let mut bad = good.clone();
    bad.rate = vec![Vec3::zero(); 5];
    assert!(sim.step(&bad).is_err());
    // a push on a link that is not there is left out
    let mut odd = good.clone();
    odd.pushes.push(Push { link: 99, local: Vec3::zero(), force: Vec3::new(1.0, 0.0, 0.0) });
    assert!(sim.step(&odd).is_ok());
    // numbers of the wrong size or sign
    let mut p = sim.params.clone();
    p.kp.clear();
    assert!(Sim::with_params(&spec, p).is_err());
    let mut p = sim.params.clone();
    p.kn = -1.0;
    assert!(Sim::with_params(&spec, p).is_err());
    let mut p = sim.params.clone();
    p.h = 0.0;
    assert!(step(&sim.model, &p, &sim.state, &sim.contacts, &good).is_err());
    let wrong = Contacts::<f64>::new(1);
    assert!(step(&sim.model, &sim.params, &sim.state, &wrong, &good).is_err());
    // a state that is not real: an error, and the body is left as it was
    let mut lost = sim.clone();
    lost.state.v[4] = f64::NAN;
    let before = lost.state.clone();
    assert!(lost.step(&good).is_err());
    assert_eq!(lost.state.root_pos, before.root_pos);
    let mut far = sim.state.clone();
    far.root_pos.x = f64::INFINITY;
    assert!(sim.set_state(far).is_err());
    // a body description that is wrong
    let mut broken = spec.clone();
    broken.links[0].mass = 0.0;
    assert!(Sim::new(&broken).is_err());
    // and after all that the simulator still runs
    assert!(sim.frame(&good, 1.0 / 60.0, 8).is_ok());
}

#[test]
fn the_block_rests_on_the_floor_and_the_floor_carries_it() {
    let spec = block(0.6);
    let mut sim = Sim::new(&spec).unwrap();
    let control = sim.rest_control();
    for _ in 0..120 {
        sim.frame(&control, 1.0 / 60.0, 8).unwrap();
    }
    let weight = 10.0 * 9.81;
    let (force, centre) = sim.foot_force(0);
    println!(
        "SIM| block at rest: floor force {:.3} N of {:.3} N weight, sunk {:.3} mm, centre of pressure ({:.4}, {:.4})",
        force[1],
        weight,
        (0.1 - sim.state.root_pos.y) * 1e3,
        centre[0],
        centre[2]
    );
    assert!((force[1] - weight).abs() < 1e-3 * weight);
    assert!(geom::dist(sim.floor_force(), force) < 1e-12);
    assert!(centre[0].abs() < 1e-4 && centre[2].abs() < 1e-4 && centre[1] == 0.0);
    assert!(sim.state.v.iter().all(|x| x.abs() < 1e-6), "the block does not lie still: {:?}", sim.state.v);
    assert!(sim.contacts.on.iter().all(|&on| on));
    // lifted off the floor it feels nothing and forgets its anchors
    let mut up = sim.state.clone();
    up.root_pos.y += 0.5;
    sim.set_state(up).unwrap();
    sim.step(&control).unwrap();
    assert!(sim.contacts.on.iter().all(|&on| !on));
    assert_eq!(sim.floor_force(), geom::ZERO);
    assert!((sim.last.acc[4] + 9.81).abs() < 1e-9, "a body in the air falls with g, got {}", sim.last.acc[4]);
}

// ---------------------------------------------------------------- the humanoid

#[cfg(feature = "anat")]
mod human {
    use super::*;
    use ea_kata::ad::{Dual, Var, tape};
    use ea_kata::body::*;
    use ea_kata::geom::{Rng, V3};
    use ea_kata::math::{Quat, Scalar};
    use std::time::Instant;

    fn man() -> BodySpec {
        ea_kata::anat::humanoid(&ea_kata::anat::Anat::adult(1.78, 75.0, ea_kata::anat::Sex::Male))
    }

    /// How much the leg and trunk muscles are raised above anat's defaults for the standing test
    /// (1 = anat's own numbers)
    const STAND_MULT: f64 = 1.0;
    const LEG_AND_TRUNK: [&str; 6] = ["thigh", "shin", "foot", "toe", "spine", "chest"];

    fn link(sim: &Sim, name: &str) -> usize {
        sim.model.find(name).unwrap_or_else(|| panic!("the body has no link \"{name}\""))
    }

    /// The floor points under the feet and toes
    fn soles(sim: &Sim) -> Vec<usize> {
        (0..sim.params.points.len())
            .filter(|&k| {
                let name = &sim.model.links[sim.params.points[k].link].name;
                name.starts_with("foot") || name.starts_with("toe")
            })
            .collect()
    }

    fn places(sim: &Sim, points: &[usize]) -> Vec<V3> {
        let kin = fk(&sim.model, &sim.state);
        points.iter().map(|&k| kin.point(sim.params.points[k].link, sim.params.points[k].local).val()).collect()
    }

    fn fastest(sim: &Sim) -> f64 {
        sim.state.v.iter().fold(0.0f64, |m, x| m.max(x.abs()))
    }

    /// A body in empty space: no gravity, the floor far below
    fn floating() -> (BodySpec, Sim) {
        let spec = man();
        let mut sim = Sim::new(&spec).unwrap();
        sim.params.gravity = Vec3::zero();
        sim.params.floor = -100.0;
        (spec, sim)
    }

    struct Stood {
        pelvis: f64,
        tilt: f64,
        chest_tilt: f64,
        slide: f64,
        /// How far the soles moved in the second half of the time
        creep: f64,
        end_pelvis: f64,
        end_speed: f64,
        sim: Sim,
    }

    /// Stands for `seconds` with the leg and trunk muscles times `mult`; the worst of each measure
    fn stand(mult: f64, seconds: usize) -> Stood {
        stand_as(&man(), mult, seconds, 8)
    }

    /// The same for any body and any number of steps in a 60 Hz frame
    fn stand_as(spec: &BodySpec, mult: f64, seconds: usize, substeps: usize) -> Stood {
        let mut sim = Sim::new(spec).unwrap();
        for (i, l) in spec.links.iter().enumerate() {
            if LEG_AND_TRUNK.iter().any(|b| l.name.starts_with(b)) {
                sim.params.kp[i] *= mult;
                sim.params.kd[i] *= mult;
            }
        }
        let control = sim.rest_control();
        let chest = link(&sim, "chest");
        let points = soles(&sim);
        let start = places(&sim, &points);
        let root = sim.state.root_pos.val();
        let (mut pelvis, mut tilt, mut chest_tilt, mut slide) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
        let mut halfway = start.clone();
        for frame in 0..seconds * 60 {
            let out = sim.frame(&control, 1.0 / 60.0, substeps).expect("standing blew up");
            assert_eq!(out.helper_force, geom::ZERO);
            if frame + 1 == seconds * 30 {
                halfway = places(&sim, &points);
            }
            pelvis = pelvis.max(geom::dist(sim.state.root_pos.val(), root));
            tilt = tilt.max(geom::qangle(geom::IDENT, sim.state.root_rot.val()));
            let kin = fk(&sim.model, &sim.state);
            chest_tilt = chest_tilt.max(geom::qangle(geom::IDENT, kin.rot[chest].val()));
            for (p, s) in places(&sim, &points).iter().zip(&start) {
                slide = slide.max((p[0] - s[0]).hypot(p[2] - s[2]));
            }
        }
        let end_pelvis = geom::dist(sim.state.root_pos.val(), root);
        let end_speed = fastest(&sim);
        let creep = places(&sim, &points)
            .iter()
            .zip(&halfway)
            .fold(0.0f64, |m, (p, s)| m.max((p[0] - s[0]).hypot(p[2] - s[2])));
        Stood { pelvis, tilt: tilt.to_degrees(), chest_tilt: chest_tilt.to_degrees(), slide, creep, end_pelvis, end_speed, sim }
    }

    #[test]
    fn it_stands_for_ten_seconds_on_its_muscles_alone() {
        // anat's own muscles hold it (x1). The stiffer rows are printed for comparison only
        for mult in [1.0, 2.0] {
            let s = stand(mult, 10);
            println!(
                "SIM| standing 10 s, leg and trunk muscles x{mult}: pelvis moved {:.2} mm at most ({:.2} mm at the end), \
                 pelvis tilt {:.3} deg, chest tilt {:.3} deg, soles slid {:.4} mm (in the last 5 s: {:.5} mm), fastest \
                 joint at the end {:.2e} rad/s",
                s.pelvis * 1e3,
                s.end_pelvis * 1e3,
                s.tilt,
                s.chest_tilt,
                s.slide * 1e3,
                s.creep * 1e3,
                s.end_speed
            );
        }
        let s = stand(STAND_MULT, 10);
        assert!(s.creep < 1e-4, "the soles still creep: {} m in the last 5 s", s.creep);
        assert!(s.pelvis < 0.02, "the pelvis moved {} m (2 cm allowed)", s.pelvis);
        assert!(s.tilt < 3.0, "the pelvis tilted {} degrees (3 allowed)", s.tilt);
        assert!(s.chest_tilt < 3.0, "the chest tilted {} degrees (3 allowed)", s.chest_tilt);
        assert!(s.slide < 0.002, "the soles slid {} m (2 mm allowed)", s.slide);
        // the feet carry the weight, each about half, through a point inside its sole
        let sim = &s.sim;
        let weight = 75.0 * 9.81;
        let mut carried = 0.0;
        for side in ["L", "R"] {
            let foot = link(sim, &format!("foot.{side}"));
            let (force, centre) = sim.foot_force(foot);
            carried += force[1];
            let under: Vec<V3> = places(sim, &soles(sim))
                .into_iter()
                .zip(soles(sim))
                .filter(|(_, k)| sim.model.links[sim.params.points[*k].link].name.ends_with(side))
                .map(|(p, _)| p)
                .collect();
            let (x0, x1) = under.iter().fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p[0]), b.max(p[0])));
            let (z0, z1) = under.iter().fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p[2]), b.max(p[2])));
            println!(
                "SIM| foot.{side}: carries {:.1} N, centre of pressure x {:.4} z {:.4} (sole x {:.3}..{:.3}, z {:.3}..{:.3})",
                force[1], centre[0], centre[2], x0, x1, z0, z1
            );
            assert!(force[1] > 0.3 * weight && force[1] < 0.7 * weight);
            assert!(centre[0] > x0 && centre[0] < x1 && centre[2] > z0 && centre[2] < z1);
        }
        assert!((carried - weight).abs() < 0.01 * weight, "the feet carry {carried} N of {weight} N");
        let (kinetic, _) = sim.energy();
        println!("SIM| standing: energy of motion after 10 s {kinetic:.3e} J, centre of mass {:?}", sim.com());
    }

    #[test]
    fn other_bodies_and_other_step_lengths_stand_too() {
        use ea_kata::anat::{Anat, Sex, humanoid};
        let people = [
            (1.55, 50.0, Sex::Female, "a woman of 1.55 m and 50 kg"),
            (1.95, 105.0, Sex::Male, "a man of 1.95 m and 105 kg"),
        ];
        for (tall, mass, sex, who) in people {
            let s = stand_as(&humanoid(&Anat::adult(tall, mass, sex)), 1.0, 10, 8);
            println!(
                "SIM| standing 10 s, {who}: pelvis moved {:.2} mm at most, pelvis tilt {:.3} deg, chest tilt {:.3} deg, \
                 soles slid {:.4} mm (in the last 5 s: {:.5} mm)",
                s.pelvis * 1e3,
                s.tilt,
                s.chest_tilt,
                s.slide * 1e3,
                s.creep * 1e3
            );
            assert!(
                s.pelvis < 0.02 && s.tilt < 3.0 && s.chest_tilt < 3.0 && s.slide < 0.002 && s.creep < 1e-4,
                "{who} does not stand on the default muscles and floor"
            );
        }
        // half and twice the usual number of steps (a blow-up would stop inside `stand_as`)
        for substeps in [4, 16] {
            let s = stand_as(&man(), 1.0, 10, substeps);
            println!(
                "SIM| standing 10 s at {} steps a second: pelvis moved {:.2} mm at most, pelvis tilt {:.3} deg, soles slid \
                 {:.4} mm (in the last 5 s: {:.5} mm), fastest joint at the end {:.2e} rad/s",
                substeps * 60,
                s.pelvis * 1e3,
                s.tilt,
                s.slide * 1e3,
                s.creep * 1e3,
                s.end_speed
            );
            assert!(s.pelvis < 0.02 && s.tilt < 3.0 && s.slide < 0.002, "it does not stand at {} steps a second", substeps * 60);
        }
    }

    #[test]
    fn dropped_from_twenty_centimetres_it_lands_and_comes_to_rest() {
        let spec = man();
        let mut sim = Sim::new(&spec).unwrap();
        sim.state.root_pos.y += 0.20;
        let control = sim.rest_control();
        let weight = spec.mass * 9.81;
        let (mut deepest, mut hardest) = (0.0f64, 0.0f64);
        let mut landed = None;
        let (mut cuts, mut lifted) = (0, 0);
        for frame in 0..8 * 60 {
            let out = sim.frame(&control, 1.0 / 60.0, 8).expect("the drop blew up");
            cuts += out.cut;
            lifted += out.lifted;
            let kin = fk(&sim.model, &sim.state);
            for pt in &sim.params.points {
                deepest = deepest.min(kin.point(pt.link, pt.local).val()[1] - pt.r);
            }
            let load: f64 = out.floor.iter().map(|f| f[1]).sum();
            hardest = hardest.max(load);
            if landed.is_none() && load > 1.0 {
                landed = Some(frame);
            }
        }
        let (kinetic, _) = sim.energy();
        let speed = fastest(&sim);
        let carried = sim.floor_force()[1];
        let height = sim.state.root_pos.y;
        let tilt = geom::qangle(geom::IDENT, sim.state.root_rot.val()).to_degrees();
        println!(
            "SIM| drop from 20 cm: touched down in frame {:?}, hardest frame {:.0} N ({:.1} body weights), deepest point \
             {:.2} mm under the floor, muscle cuts {cuts}, floor points let go {lifted}; after 8 s: energy of motion {kinetic:.2e} J, fastest joint \
             {speed:.2e} rad/s, floor carries {carried:.1} N of {weight:.1}, pelvis at {height:.3} m (stands at {:.3}), \
             tilt {tilt:.2} deg",
            landed,
            hardest,
            hardest / weight,
            deepest * 1e3,
            spec.links[0].anchor[1]
        );
        // 0.2 m of free fall takes sqrt(2 * 0.2 / 9.81) = 0.202 s: 12 frames
        let landed = landed.expect("it never reached the floor");
        assert!((11..=13).contains(&landed), "it should touch down after 0.2 s, it did in frame {landed}");
        assert!(deepest > -0.03, "a point went {deepest} m under the floor");
        assert!(kinetic < 1e-3 && speed < 0.02, "it has not come to rest: {kinetic} J, {speed} rad/s");
        assert!((carried - weight).abs() < 0.01 * weight, "the floor carries {carried} N of {weight} N");
    }

    #[test]
    fn a_push_changes_the_momentum_by_the_impulse_given() {
        // standing: the push, the floor and gravity together
        let spec = man();
        let mut sim = Sim::new(&spec).unwrap();
        let rest = sim.rest_control();
        for _ in 0..60 {
            sim.frame(&rest, 1.0 / 60.0, 8).unwrap();
        }
        let chest = link(&sim, "chest");
        let force = [40.0, 0.0, 120.0];
        let mut pushed = rest.clone();
        pushed.push(&sim.model, chest, spec.links[chest].com, force);
        let weight = geom::scale(sim.params.gravity.val(), spec.mass);
        let h = sim.params.h;
        let (before, _) = sim.momentum();
        let (mut given, mut by_push, mut by_floor) = (geom::ZERO, geom::ZERO, geom::ZERO);
        for _ in 0..96 {
            sim.step(&pushed).unwrap();
            let floor = sim.floor_force();
            given = geom::add(given, geom::scale(geom::add(geom::add(force, floor), weight), h));
            by_push = geom::add(by_push, geom::scale(force, h));
            by_floor = geom::add(by_floor, geom::scale(geom::add(floor, weight), h));
        }
        let (after, _) = sim.momentum();
        let gained = geom::sub(after, before);
        let miss = geom::dist(gained, given);
        println!(
            "SIM| push 0.2 s on the standing body: push gave {by_push:?} N s, floor and gravity {by_floor:?} N s, \
             momentum gained {gained:?} N s, off by {miss:.2e} N s ({:.2e} of the push)",
            miss / geom::len(by_push)
        );
        assert!(miss < 0.01 * geom::len(by_push), "momentum is off by {miss} N s");

        // in empty space: the push alone, and its turning part about the centre of mass
        let (spec, mut sim) = floating();
        let rest = sim.rest_control();
        let mut pushed = rest.clone();
        pushed.push(&sim.model, chest, spec.links[chest].com, force);
        let (mut by_push, mut turned) = (geom::ZERO, geom::ZERO);
        let h = sim.params.h;
        for _ in 0..96 {
            let kin = fk(&sim.model, &sim.state);
            let at = kin.point(chest, pushed.pushes[0].local).val();
            let arm = geom::sub(at, sim.com());
            sim.step(&pushed).unwrap();
            by_push = geom::add(by_push, geom::scale(force, h));
            turned = geom::add(turned, geom::scale(geom::cross(arm, force), h));
        }
        let (lin, ang) = sim.momentum();
        let (miss, miss_turn) = (geom::dist(lin, by_push), geom::dist(ang, turned));
        println!(
            "SIM| push 0.2 s in empty space: momentum {lin:?} for an impulse {by_push:?} (off {:.2e}); turning \
             momentum {ang:?} for {turned:?} (off {:.2e})",
            miss / geom::len(by_push),
            miss_turn / geom::len(turned).max(1e-9)
        );
        assert!(miss < 5e-3 * geom::len(by_push), "momentum is off by {miss} N s");
        assert!(miss_turn < 0.01 * geom::len(turned).max(1.0), "turning momentum is off by {miss_turn} N m s");
    }

    #[test]
    fn two_runs_are_the_same_bit_for_bit() {
        let run = || {
            let spec = man();
            let mut sim = Sim::new(&spec).unwrap();
            let rest = sim.rest_control();
            let chest = link(&sim, "chest");
            let mut pushed = rest.clone();
            pushed.push(&sim.model, chest, spec.links[chest].com, [30.0, 10.0, -80.0]);
            let mut reach = rest.clone();
            reach.target[link(&sim, "upperarm.R")] = Quat::cst(geom::qaxis(geom::X, -1.0));
            for frame in 0..90 {
                let control = if frame < 20 {
                    &rest
                } else if frame < 30 {
                    &pushed
                } else {
                    &reach
                };
                sim.frame(control, 1.0 / 60.0, 8).unwrap();
            }
            let mut bits: Vec<u64> = sim.state.numbers().iter().map(|x| x.to_bits()).collect();
            bits.extend(sim.contacts.numbers().iter().map(|x| x.to_bits()));
            bits.extend(sim.last.floor.iter().flat_map(|f| f.val()).map(|x| x.to_bits()));
            bits.extend(sim.last.torque.iter().flat_map(|f| f.val()).map(|x| x.to_bits()));
            bits
        };
        let (a, b) = (run(), run());
        assert!(a.len() > 200);
        assert_eq!(a, b);
    }

    #[test]
    fn muscles_bring_joints_to_their_targets_and_light_bones_stay_calm() {
        let (_, mut sim) = floating();
        let mut control = sim.rest_control();
        let (arm, knee, clav) = (link(&sim, "upperarm.L"), link(&sim, "shin.R"), link(&sim, "clavicle.L"));
        let knee_axis = sim.model.links[knee].axis.val();
        control.target[arm] = Quat::cst(geom::qaxis(geom::X, -0.6));
        control.target[knee] = Quat::cst(geom::qaxis(knee_axis, 0.8));
        let (mut top, mut clav_top, mut cuts) = (0.0f64, 0.0f64, 0);
        let first = sim.model.links[clav].first;
        for _ in 0..180 {
            cuts += sim.frame(&control, 1.0 / 60.0, 8).unwrap().cut;
            top = top.max(sim.state.v[6..].iter().fold(0.0f64, |m, x| m.max(x.abs())));
            clav_top = clav_top.max(sim.state.v[first..first + 3].iter().fold(0.0f64, |m, x| m.max(x.abs())));
        }
        let arm_off = geom::qangle(sim.state.rot[arm].val(), control.target[arm].val());
        let knee_off = (sim.state.rot[knee].angle_about(sim.model.links[knee].axis) - 0.8).abs();
        let (lin, ang) = sim.momentum();
        println!(
            "SIM| muscles in empty space, arm 0.6 rad and knee 0.8 rad: after 3 s the arm is {arm_off:.2e} rad off, the \
             knee {knee_off:.2e}; fastest joint on the way {top:.2} rad/s, clavicle {clav_top:.3} rad/s; muscles over \
             their strength in {cuts} joint-steps; momentum left {:.1e} N s, {:.1e} N m s",
            geom::len(lin),
            geom::len(ang)
        );
        assert!(arm_off < 0.01 && knee_off < 0.01, "targets not reached: arm {arm_off}, knee {knee_off}");
        assert!(top < 20.0, "a joint whipped round at {top} rad/s");
        // at the start the shoulder's spring asks for more than its strength, and a shoulder at full
        // strength (90 N m) is more than the clavicle's muscles hold (80 N m): the clavicle gives a
        // little. It must not spin
        assert!(clav_top < 5.0, "the clavicle span at {clav_top} rad/s");
        // muscles are inner forces: they give the body no momentum (as far as the first-order step of
        // `integrate` keeps it: 0.1 N s is 1.3 mm/s for this body)
        assert!(geom::len(lin) < 0.1 && geom::len(ang) < 0.1, "muscles gave the body momentum: {lin:?}, {ang:?}");
    }

    #[test]
    fn a_target_turn_rate_is_followed_in_the_parents_frame() {
        let (_, mut sim) = floating();
        let mut control = sim.rest_control();
        let (elbow, arm) = (link(&sim, "forearm.L"), link(&sim, "upperarm.R"));
        // damping only: these two joints follow the rate they are given, wherever that takes them
        for i in [elbow, arm] {
            sim.params.kp[i] = 0.0;
        }
        let axis = sim.model.links[elbow].axis;
        control.rate = vec![Vec3::zero(); sim.model.links.len()];
        control.rate[elbow] = axis * 1.0;
        control.rate[arm] = Vec3::new(-0.5, 0.0, 0.2);
        for _ in 0..30 {
            sim.frame(&control, 1.0 / 60.0, 8).unwrap();
        }
        let elbow_rate = sim.state.v[sim.model.links[elbow].first];
        let arm_rate = sim.state.turn_rate(&sim.model, arm).val();
        let turned = sim.state.rot[elbow].angle_about(axis);
        println!(
            "SIM| target turn rates after 0.5 s: elbow asked 1 rad/s, turns at {elbow_rate:.4} (it has turned {turned:.3} \
             rad); upper arm asked (-0.5, 0, 0.2) rad/s in its parent's frame, turns at {arm_rate:?}"
        );
        assert!((elbow_rate - 1.0).abs() < 0.02, "the elbow turns at {elbow_rate} rad/s, asked for 1");
        assert!((turned - 0.5).abs() < 0.05);
        assert!(geom::dist(arm_rate, [-0.5, 0.0, 0.2]) < 0.02, "the upper arm turns at {arm_rate:?}");
    }

    #[test]
    fn gravity_comes_from_the_params_whatever_the_model_holds() {
        // a standing body with every joint moving a little; the params ask for a tilted, weaker gravity
        let spec = man();
        let mut sim = Sim::new(&spec).unwrap();
        let control = sim.rest_control();
        for _ in 0..10 {
            sim.frame(&control, 1.0 / 60.0, 8).unwrap();
        }
        let mut rng = Rng::new(9);
        let mut state = sim.state.clone();
        for v in state.v.iter_mut() {
            *v += rng.range(-0.3, 0.3);
        }
        let mut params = sim.params.clone();
        params.gravity = Vec3::new(1.5, -6.0, 0.7);
        // the model still holds the usual gravity: `step` makes up the difference
        let (a, _, out_a) = step(&sim.model, &params, &state, &sim.contacts, &control).unwrap();
        let mut model = sim.model.clone();
        model.gravity = params.gravity;
        let (b, _, out_b) = step(&model, &params, &state, &sim.contacts, &control).unwrap();
        let off = a.numbers().iter().zip(b.numbers()).fold(0.0f64, |m, (x, y)| m.max((x - y).abs()));
        let off_acc = out_a.acc.iter().zip(&out_b.acc).fold(0.0f64, |m, (x, y)| m.max((x - y).abs()));
        // and it differs from the usual gravity's answer, so the test means something
        let (c, _, _) = step(&sim.model, &sim.params, &state, &sim.contacts, &control).unwrap();
        let apart = a.numbers().iter().zip(c.numbers()).fold(0.0f64, |m, (x, y)| m.max((x - y).abs()));
        println!(
            "SIM| gravity from the params: the two ways differ by {off:.1e} in the next state and {off_acc:.1e} rad/s2 in \
             the accelerations (the usual gravity's answer is {apart:.1e} away)"
        );
        assert!(off < 1e-11 && off_acc < 1e-8, "the two ways differ by {off} and {off_acc}");
        assert!(apart > 1e-4);
    }

    #[test]
    fn a_muscle_gives_no_more_than_its_strength() {
        let (_, mut sim) = floating();
        let mut control = sim.rest_control();
        let (elbow, hip) = (link(&sim, "forearm.L"), link(&sim, "thigh.R"));
        let axis = sim.model.links[elbow].axis.val();
        control.target[elbow] = Quat::cst(geom::qaxis(axis, 2.0));
        control.target[hip] = Quat::cst(geom::qaxis(geom::X, -1.2));
        for i in [elbow, hip] {
            sim.params.kp[i] *= 30.0;
            sim.params.kd[i] *= 30.0;
        }
        // what the springs ask for at the start is far above what the muscles have
        let asked = [sim.params.kp[elbow] * 2.0 / sim.params.strength[elbow], sim.params.kp[hip] * 1.2 / sim.params.strength[hip]];
        assert!(asked[0] > 3.0 && asked[1] > 3.0, "the test must ask for more than the strength: {asked:?}");
        let (mut most, mut cuts) = ([0.0f64; 2], 0);
        for _ in 0..3 * 480 {
            sim.step(&control).unwrap();
            cuts += sim.last.cut;
            for (j, i) in [elbow, hip].into_iter().enumerate() {
                most[j] = most[j].max(geom::len(sim.last.torque[i].val()) / sim.params.strength[i]);
            }
        }
        let elbow_off = (sim.state.rot[elbow].angle_about(sim.model.links[elbow].axis) - 2.0).abs();
        let hip_off = geom::qangle(sim.state.rot[hip].val(), control.target[hip].val());
        println!(
            "SIM| strength: springs asked for {:.1} and {:.1} times the strength; most torque given: elbow {:.4}, hip \
             {:.4} of the strength; cut in {cuts} joint-steps; after 3 s off target by {elbow_off:.2e} and {hip_off:.2e} rad",
            asked[0], asked[1], most[0], most[1]
        );
        assert!(cuts > 0, "nothing was cut");
        assert!(most[0] > 0.9 && most[1] > 0.9, "the muscles should have been used to the full: {most:?}");
        assert!(most[0] <= 1.02 && most[1] <= 1.02, "a muscle gave more than its strength: {most:?}");
        assert!(elbow_off < 0.02 && hip_off < 0.02, "they still arrive: {elbow_off}, {hip_off}");
    }

    #[test]
    fn a_joint_pushed_out_of_its_range_is_held_by_the_range_spring() {
        let (_, mut sim) = floating();
        let control = sim.rest_control();
        let (elbow, head) = (link(&sim, "forearm.R"), link(&sim, "head"));
        // the muscles of these two joints keep only their damping (no spring), and a steady torque pushes
        // the elbow backward and the head forward: at rest the range spring alone holds against it
        for i in [elbow, head] {
            sim.params.kp[i] = 0.0;
        }
        let mut pushed = control.clone();
        pushed.tau = vec![0.0; sim.model.nv];
        pushed.tau[sim.model.links[elbow].first] = -6.0;
        pushed.tau[sim.model.links[head].first] = 3.0;
        for _ in 0..240 {
            sim.frame(&pushed, 1.0 / 60.0, 8).unwrap();
        }
        let angle = sim.state.rot[elbow].angle_about(sim.model.links[elbow].axis);
        let lo = sim.params.lo[elbow].x;
        let want = 6.0 / sim.params.limit_k[elbow];
        let spring = sim.last.limit[elbow].dot(sim.model.links[elbow].axis);
        println!(
            "SIM| range spring, elbow pushed back by 6 N m: {:.4} rad past its end (spring alone: {want:.4}), spring \
             torque {spring:.3} N m",
            lo - angle
        );
        assert!(lo - angle > 0.5 * want && lo - angle < 1.5 * want, "elbow is {} rad past its end", lo - angle);
        assert!((spring - 6.0).abs() < 0.3, "the range spring gives {spring} N m against 6");
        let turn = geom::split(sim.params.twist[head], sim.state.rot[head].val());
        let (lo, hi) = (sim.params.lo[head].val(), sim.params.hi[head].val());
        let past = (0..3).map(|j| (lo[j] - turn[j]).max(turn[j] - hi[j]).max(0.0)).fold(0.0f64, f64::max);
        let want = 3.0 / sim.params.limit_k[head];
        println!(
            "SIM| range spring, head pushed forward by 3 N m: {past:.4} rad past its range (spring alone: {want:.4}), \
             spring torque {:.3} N m, fastest joint {:.2e} rad/s",
            geom::len(sim.last.limit[head].val()),
            fastest(&sim)
        );
        assert!(past > 0.5 * want && past < 1.5 * want, "the head is {past} rad past its range");
        assert!(fastest(&sim) < 0.5, "the body should have settled");
    }

    #[test]
    fn the_helper_carries_the_root_and_never_pulls_harder_than_its_cap() {
        // no floor: only the helper holds the body
        let spec = man();
        let weight = spec.mass * 9.81;
        let mut sim = Sim::new(&spec).unwrap();
        sim.params.floor = -100.0;
        let mut control = sim.rest_control();
        control.helper_cap = 3.0 * weight;
        for _ in 0..300 {
            sim.frame(&control, 1.0 / 60.0, 8).unwrap();
        }
        let sag = control.root_target.0.y - sim.state.root_pos.y;
        let want = weight / sim.params.helper_kp;
        let pull = sim.last.helper_force.val();
        let tilt = geom::qangle(geom::IDENT, sim.state.root_rot.val()).to_degrees();
        println!(
            "SIM| helper, cap 3 body weights, no floor: the root hangs {:.2} mm under its target (weight / spring = {:.2} \
             mm), helper force {pull:?} N of {weight:.1} N weight, torque {:.2} N m, tilt {tilt:.3} deg",
            sag * 1e3,
            want * 1e3,
            geom::len(sim.last.helper_torque.val())
        );
        assert!((sag - want).abs() < 0.02 * want, "sag {sag}, expected {want}");
        assert!((pull[1] - weight).abs() < 1e-3 * weight && pull[0].abs() < 0.5 && pull[2].abs() < 0.5);
        assert!(tilt < 2.0);

        // a helper weaker than the body's weight: the body falls, the helper stays under its cap
        let mut sim = Sim::new(&spec).unwrap();
        sim.params.floor = -100.0;
        control.helper_cap = 200.0;
        let (mut most, mut most_turn) = (0.0f64, 0.0f64);
        for _ in 0..480 {
            sim.step(&control).unwrap();
            most = most.max(geom::len(sim.last.helper_force.val()));
            most_turn = most_turn.max(geom::len(sim.last.helper_torque.val()));
        }
        let fell = control.root_target.0.y - sim.state.root_pos.y;
        println!(
            "SIM| helper, cap 200 N: most force {most:.3} N, most torque {most_turn:.3} N m (cap {:.0}), the body fell {fell:.2} m in 1 s",
            200.0 * HELPER_ARM
        );
        assert!(most > 199.0 && most <= 200.0 * 1.02, "helper force {most} N with a cap of 200");
        assert!(most_turn <= 200.0 * HELPER_ARM * 1.02);
        assert!(fell > 2.0);

        // off: nothing
        control.helper_cap = 0.0;
        sim.step(&control).unwrap();
        assert_eq!(sim.last.helper_force.val(), geom::ZERO);
        assert_eq!(sim.last.helper_torque.val(), geom::ZERO);
    }

    #[test]
    fn a_limp_body_falls_into_a_heap_and_the_numbers_stay_real() {
        let spec = man();
        let mut sim = Sim::new(&spec).unwrap();
        for i in 0..spec.links.len() {
            sim.params.kp[i] = 0.0;
            sim.params.kd[i] = 0.0;
        }
        // a small shove so it does not fold straight down
        sim.state.v[3] = 0.2;
        let control = sim.rest_control();
        let (mut deepest, mut top) = (0.0f64, 0.0f64);
        // the link whose joint turns fastest, and how fast
        let liveliest = |sim: &Sim| {
            let (mut best, mut who) = (0.0f64, String::new());
            for l in sim.model.links.iter().skip(1) {
                for j in 0..l.dof {
                    if sim.state.v[l.first + j].abs() > best {
                        best = sim.state.v[l.first + j].abs();
                        who = l.name.clone();
                    }
                }
            }
            (who, best)
        };
        let mut at_six = (String::new(), 0.0, 0.0);
        for frame in 0..12 * 60 {
            sim.frame(&control, 1.0 / 60.0, 8).expect("the limp body blew up");
            let kin = fk(&sim.model, &sim.state);
            for pt in &sim.params.points {
                deepest = deepest.min(kin.point(pt.link, pt.local).val()[1] - pt.r);
            }
            top = top.max(fastest(&sim));
            if frame + 1 == 6 * 60 {
                let (who, speed) = liveliest(&sim);
                at_six = (who, speed, sim.energy().0);
            }
        }
        let (kinetic, _) = sim.energy();
        let (who, speed) = liveliest(&sim);
        println!(
            "SIM| limp body: pelvis ends at {:.3} m, deepest floor point {:.2} mm under the floor, fastest joint on the \
             way {top:.1} rad/s; after 6 s: {} at {:.2} rad/s, energy of motion {:.3e} J; after 12 s: {who} at {speed:.2} \
             rad/s, energy of motion {kinetic:.3e} J",
            sim.state.root_pos.y,
            deepest * 1e3,
            at_six.0,
            at_six.1,
            at_six.2
        );
        assert!(sim.state.check(&sim.model).is_ok());
        assert!(sim.state.root_pos.y < 0.5, "a limp body should be on the floor, its pelvis is at {}", sim.state.root_pos.y);
        assert!(deepest > -0.03, "a floor point went {deepest} m under the floor");
        assert!(kinetic < 1.0, "the heap still moves: {kinetic} J");
    }

    #[test]
    fn tipped_over_with_its_muscles_on_it_falls_and_lies_still() {
        let spec = man();
        let mut sim = Sim::new(&spec).unwrap();
        // leaning 26 degrees forward about the hips: the feet hang 9 cm over the floor and it topples
        sim.state.set_root_rot(Quat::cst(geom::qaxis(geom::X, 0.45)));
        let control = sim.rest_control();
        let (mut deepest, mut top, mut cuts, mut lifted) = (0.0f64, 0.0f64, 0, 0);
        for _ in 0..8 * 60 {
            let out = sim.frame(&control, 1.0 / 60.0, 8).expect("the fall blew up");
            cuts += out.cut;
            lifted += out.lifted;
            let kin = fk(&sim.model, &sim.state);
            for pt in &sim.params.points {
                deepest = deepest.min(kin.point(pt.link, pt.local).val()[1] - pt.r);
            }
            top = top.max(fastest(&sim));
        }
        let (kinetic, _) = sim.energy();
        let down = sim.contacts.on.iter().filter(|&&on| on).count();
        let weight = spec.mass * 9.81;
        let kin = fk(&sim.model, &sim.state);
        let resting = sim.params.points.iter().fold(0.0f64, |m, pt| m.min(kin.point(pt.link, pt.local).val()[1] - pt.r));
        println!(
            "SIM| tipped over, muscles on, 8 s: pelvis ends at {:.3} m, lying on {down} floor points that carry {:.1} N of \
             {weight:.1}, deepest point {:.2} mm under the floor at the hardest moment and {:.2} mm at rest, fastest joint \
             on the way {top:.1} rad/s, at the end {:.2e} rad/s, energy of motion {kinetic:.2e} J, muscle cuts {cuts}, \
             floor points let go {lifted}",
            sim.state.root_pos.y,
            sim.floor_force()[1],
            deepest * 1e3,
            resting * 1e3,
            fastest(&sim)
        );
        assert!(sim.state.check(&sim.model).is_ok());
        assert!(sim.state.root_pos.y < 0.5, "it should have fallen, its pelvis is at {} m", sim.state.root_pos.y);
        // a whole body landing on one pad at several metres a second sinks centimetres into a floor of
        // 8e4 N/m a point; it must not go through, and at rest it lies on top
        assert!(deepest > -0.10, "a floor point went {deepest} m under the floor");
        assert!(resting > -0.01, "at rest a floor point is {resting} m under the floor");
        assert!(kinetic < 1e-3, "it does not lie still: {kinetic} J");
        assert!((sim.floor_force()[1] - weight).abs() < 0.01 * weight);
    }

    /// Two steps, then one number made of everything that came out, and the numbers themselves
    fn two_steps<S: Scalar>(
        model: &Model<S>,
        params: &Params<S>,
        state: &State<S>,
        contacts: &Contacts<S>,
        control: &Control<S>,
        weights: &[f64],
    ) -> (S, Vec<S>, usize) {
        let (s1, c1, o1) = step(model, params, state, contacts, control).unwrap();
        let (s2, c2, o2) = step(model, params, &s1, &c1, control).unwrap();
        let mut numbers = s2.numbers();
        numbers.extend(c2.numbers());
        numbers.extend(o2.floor.iter().map(|f| f.y));
        numbers.extend(o2.torque.iter().map(|t| t.x));
        assert!(numbers.len() <= weights.len());
        let mut loss = S::zero();
        for (x, w) in numbers.iter().zip(weights) {
            loss += *x * *w;
        }
        (loss, numbers, o1.cut + o2.cut)
    }

    #[test]
    fn the_step_runs_on_the_tape_and_its_slopes_agree_three_ways() {
        // a lively state: standing half a second, then every joint moving a little, an arm and a knee
        // asked to go somewhere, the elbow asked for more than its muscle has
        let spec = man();
        let mut sim = Sim::new(&spec).unwrap();
        let rest = sim.rest_control();
        for _ in 0..30 {
            sim.frame(&rest, 1.0 / 60.0, 8).unwrap();
        }
        // how much tape one quiet standing step writes
        tape::reset();
        step(
            &sim.model.cast::<Var>(),
            &sim.params.cast::<Var>(),
            &sim.state.map(Var::input),
            &sim.contacts.map(Var::input),
            &rest.cast::<Var>(),
        )
        .unwrap();
        let quiet_nodes = tape::len();
        let mut rng = Rng::new(5);
        let mut state = sim.state.clone();
        for v in state.v.iter_mut() {
            *v += rng.range(-0.05, 0.05);
        }
        let (thigh, shin, elbow, arm) = (link(&sim, "thigh.L"), link(&sim, "shin.R"), link(&sim, "forearm.L"), link(&sim, "upperarm.L"));
        let mut control = rest.clone();
        control.target[arm] = Quat::cst(geom::qaxis(geom::X, -0.4));
        control.target[shin] = Quat::cst(geom::qaxis(sim.model.links[shin].axis.val(), 0.3));
        control.target[elbow] = Quat::cst(geom::qaxis(sim.model.links[elbow].axis.val(), 1.6));
        control.rate = vec![Vec3::zero(); spec.links.len()];
        control.rate[arm] = Vec3::new(-0.5, 0.0, 0.1);
        control.helper_cap = 500.0;
        control.root_target.0.x += 0.05;
        control.push(&sim.model, link(&sim, "chest"), spec.links[link(&sim, "chest")].com, [20.0, 0.0, 30.0]);
        let (model, params, contacts) = (sim.model.clone(), sim.params.clone(), sim.contacts.clone());
        let held = contacts.on.iter().position(|&on| on).expect("no floor point is down");
        let weights: Vec<f64> = (0..600).map(|_| rng.range(-1.0, 1.0)).collect();
        let spine = model.links[link(&sim, "spine")].first;

        // plain numbers
        let (plain, plain_numbers, cuts) = two_steps(&model, &params, &state, &contacts, &control, &weights);
        assert!(cuts > 0, "the test state should have a muscle at its strength");

        // the tape: same numbers bit for bit, and the slopes
        tape::reset();
        let state_v = state.map(Var::input);
        let contacts_v = contacts.map(Var::input);
        let mut params_v = params.cast::<Var>();
        params_v.kp[thigh] = Var::input(params.kp[thigh]);
        params_v.kd[shin] = Var::input(params.kd[shin]);
        params_v.strength[elbow] = Var::input(params.strength[elbow]);
        let before = tape::len();
        let (loss, numbers, _) =
            two_steps(&model.cast::<Var>(), &params_v, &state_v, &contacts_v, &control.cast::<Var>(), &weights);
        let nodes = tape::len() - before;
        assert_eq!(loss.val().to_bits(), plain.to_bits());
        for (a, b) in numbers.iter().zip(&plain_numbers) {
            assert_eq!(a.val().to_bits(), b.to_bits());
        }
        let adj = tape::backward(&[(loss, 1.0)]);
        let inputs = [
            state_v.v[spine],
            state_v.v[4],
            state_v.root_pos.y,
            params_v.kp[thigh],
            params_v.kd[shin],
            params_v.strength[elbow],
            contacts_v.anchor[held][0],
        ];
        let by_tape = adj.of_all(&inputs);
        tape::reset();

        // Dual
        let mut state_d = state.map(Dual::<7>::cst);
        state_d.v[spine] = Dual::input(state.v[spine], 0);
        state_d.v[4] = Dual::input(state.v[4], 1);
        state_d.root_pos.y = Dual::input(state.root_pos.y, 2);
        let mut params_d = params.cast::<Dual<7>>();
        params_d.kp[thigh] = Dual::input(params.kp[thigh], 3);
        params_d.kd[shin] = Dual::input(params.kd[shin], 4);
        params_d.strength[elbow] = Dual::input(params.strength[elbow], 5);
        let mut contacts_d = contacts.cast::<Dual<7>>();
        contacts_d.anchor[held][0] = Dual::input(contacts.anchor[held][0], 6);
        let (loss_d, _, _) =
            two_steps(&model.cast::<Dual<7>>(), &params_d, &state_d, &contacts_d, &control.cast::<Dual<7>>(), &weights);
        assert_eq!(loss_d.v.to_bits(), plain.to_bits());

        // differences
        let run = |which: usize, by: f64| -> f64 {
            let (mut s, mut p, mut c) = (state.clone(), params.clone(), contacts.clone());
            match which {
                0 => s.v[spine] += by,
                1 => s.v[4] += by,
                2 => s.root_pos.y += by,
                3 => p.kp[thigh] += by,
                4 => p.kd[shin] += by,
                5 => p.strength[elbow] += by,
                _ => c.anchor[held][0] += by,
            }
            two_steps(&model, &p, &s, &c, &control, &weights).0
        };
        let sizes = [1e-6, 1e-6, 1e-7, 1e-4 * params.kp[thigh], 1e-4 * params.kd[shin], 1e-4 * params.strength[elbow], 1e-7];
        let names = ["spine rate", "root speed up", "root height", "kp thigh", "kd shin", "strength elbow", "anchor x"];
        let mut worst = (0.0f64, 0.0f64);
        for i in 0..7 {
            let by_difference = (run(i, sizes[i]) - run(i, -sizes[i])) / (2.0 * sizes[i]);
            let size = by_tape[i].abs().max(by_difference.abs()).max(1e-12);
            let off_dual = (by_tape[i] - loss_d.d[i]).abs() / size;
            let off_difference = (by_tape[i] - by_difference).abs() / size;
            println!(
                "SIM| slope toward {:>14}: tape {:+.9e}, dual {:+.9e}, differences {:+.9e}",
                names[i], by_tape[i], loss_d.d[i], by_difference
            );
            worst = (worst.0.max(off_dual), worst.1.max(off_difference));
            assert!(by_tape[i] != 0.0, "the slope toward {} is zero: the test does not reach it", names[i]);
            assert!(off_dual < 1e-9, "tape and dual differ for {}: {} against {}", names[i], by_tape[i], loss_d.d[i]);
            assert!(off_difference < 1e-5, "tape and differences differ for {}: {} against {by_difference}", names[i], by_tape[i]);
        }
        println!(
            "SIM| tape: a quiet standing step writes {quiet_nodes} nodes ({:.2} MB); the two lively steps (push, helper, a \
             muscle at its strength) {nodes} nodes ({} a step); slopes: tape against dual {:.1e}, against differences {:.1e}",
            quiet_nodes as f64 * tape::NODE_BYTES as f64 / 1e6,
            nodes / 2,
            worst.0,
            worst.1
        );
    }

    #[test]
    fn how_long_one_step_takes() {
        let spec = man();
        let mut sim = Sim::new(&spec).unwrap();
        let control = sim.rest_control();
        for _ in 0..480 {
            sim.step(&control).unwrap();
        }
        let clock = Instant::now();
        for _ in 0..5000 {
            sim.step(&control).unwrap();
        }
        let standing = clock.elapsed().as_secs_f64() * 1e6 / 5000.0;
        // and with nothing on the floor
        let (_, mut air) = floating();
        let clock = Instant::now();
        for _ in 0..5000 {
            air.step(&control).unwrap();
        }
        let in_air = clock.elapsed().as_secs_f64() * 1e6 / 5000.0;
        println!(
            "SIM| one step of the 21-link body (mean over 5000): standing on {} floor points {standing:.1} microseconds, \
             in empty space {in_air:.1} microseconds (the limit is 300)",
            sim.contacts.on.iter().filter(|&&on| on).count()
        );
        assert!(standing < 300.0 && in_air < 300.0, "a step takes {standing} / {in_air} microseconds, over the 0.3 ms limit");
    }
}
