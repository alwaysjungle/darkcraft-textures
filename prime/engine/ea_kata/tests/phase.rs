#![cfg(feature = "phase")]
//! What these tests prove about `phase.rs` (on `anat::humanoid`, 1.78 m, 75 kg, 60 frames a second):
//! - a pose goes into the network's numbers and comes back the same pose;
//! - a small network trained here, in seconds, on walks the gait model makes, walks steerings it was never
//!   shown within 4 degrees a joint of the gait model (the check a network must pass to be used);
//! - a brain without a network IS the gait model, frame for frame; with the network on, the pose is the
//!   network's, a foot the model has on the floor is exactly where the model plants it, and a change of
//!   pace, of style and of turn brings no jump;
//! - a network is saved and read back the same; a file for another body is refused in words; a brain with no
//!   network says so when the network is asked for.
//! - (ignored: `train_the_net_the_engine_uses` trains the full network and writes `assets/kata/phase.pfn`.)
//! The numbers they print start with `PHASE|`.
use ea_kata::anat::{humanoid, Anat, Sex};
use ea_kata::gait::{Steer, Style, Walker};
use ea_kata::geom::*;
use ea_kata::kin;
use ea_kata::nn::{PfNet, TrainCfg};
use ea_kata::phase::*;
use ea_kata::spec::BodySpec;
use std::sync::OnceLock;

const DT: f64 = 1.0 / 60.0;

fn man() -> BodySpec {
    humanoid(&Anat::adult(1.78, 75.0, Sex::Male))
}

/// What the small network learns from: walks from a shuffle (0.05 m/s) to a brisk walk (1.7 m/s), and stands
fn small_cfg() -> DataCfg {
    DataCfg::spread(96, 0.05, 1.7, 0.6, 7)
}

/// A small network, trained once for all the tests
fn small() -> &'static PhaseNet {
    static NET: OnceLock<PhaseNet> = OnceLock::new();
    NET.get_or_init(|| {
        let spec = man();
        let t0 = std::time::Instant::now();
        let data = dataset(&spec, &small_cfg()).unwrap();
        let made = t0.elapsed().as_secs_f64();
        let cfg = TrainCfg { epochs: 40, batch: 32, lr: 2e-3, decay: 0.96, threads: 4, seed: 3, ..TrainCfg::default() };
        let (net, log) = PhaseNet::train(&spec, &data, [64, 64], cfg).unwrap();
        println!(
            "PHASE| the small net: {} rows made in {made:.1} s, trained in {:.1} s over {} steps; loss of the first epoch {:.4}, of the last {:.5}",
            data.len(),
            t0.elapsed().as_secs_f64() - made,
            log.steps,
            log.epoch_loss.first().copied().unwrap_or(0.0),
            log.epoch_loss.last().copied().unwrap_or(0.0)
        );
        net
    })
}

#[test]
fn a_pose_goes_into_the_networks_numbers_and_comes_back() {
    let spec = man();
    let mut w = Walker::new(&spec);
    w.steer(Steer::new(1.3, 0.4, Style::named("proud")), 0);
    for _ in 0..240 {
        let g = w.step(DT);
        let y = encode(&spec, &g.pose, g.down, w.place());
        assert_eq!(y.len(), n_out(spec.links.len()));
        let (pose, down) = decode(&spec, &y, w.place()).unwrap();
        assert!(dist(pose.root, g.pose.root) < 1e-9, "the root comes back {} m off", dist(pose.root, g.pose.root));
        for i in 0..spec.links.len() {
            assert!(qangle(pose.rot[i], g.pose.rot[i]) < 1e-7, "{} comes back turned", spec.links[i].name);
        }
        assert_eq!(down, g.down);
    }
    assert!(decode(&spec, &[0.0; 5], ([0.0, 0.0], 0.0)).is_none());
    let mut bad = encode(&spec, &w.step(DT).pose, [true, false], w.place());
    bad[7] = f64::NAN;
    assert!(decode(&spec, &bad, w.place()).is_none());
}

#[test]
fn a_small_net_walks_steerings_it_was_not_shown() {
    let spec = man();
    let net = small();
    let seen = net.error(&spec, &small_cfg().steers[30..36], DT).unwrap();
    let each: Vec<f64> = held_out().iter().map(|s| net.error(&spec, &[*s], DT).unwrap()).collect();
    let all = net.check(&spec);
    println!("PHASE| mean joint error against the gait model: {seen:.2} deg on walks it learned from; on walks it was not shown {each:.2?} deg, check {all:.2?}");
    assert!(seen < 3.0, "the net is {seen} degrees a joint off on what it was trained on");
    let e = all.expect("the small net must pass the check a net needs to be used");
    assert!(e < CHECK_DEG);
}

#[test]
fn a_brain_without_a_net_is_the_gait_model_and_with_one_the_feet_stay_planted() {
    let spec = man();
    // no net: the same frames as the walker, bit for bit
    let (mut brain, mut w) = (Brain::new(&spec, None), Walker::new(&spec));
    assert_eq!(brain.brain(), "model");
    assert!(!brain.has_net() && brain.use_net(true).unwrap_err().contains("no phase network"));
    for f in 0..240 {
        if f == 20 {
            brain.steer(Steer::new(1.2, 0.3, Style::named("old")), 20);
            w.steer(Steer::new(1.2, 0.3, Style::named("old")), 20);
        }
        assert_eq!(brain.step(DT), w.step(DT), "frame {f}");
    }
    assert_eq!((brain.place(), brain.asked(), brain.steering()), (w.place(), w.asked(), w.steering()));
    // with the net: the pose is the network's, the planted feet are the model's, steering changes do not jump
    let (mut brain, mut w) = (Brain::new(&spec, Some(small().clone())), Walker::new(&spec));
    brain.use_net(true).unwrap();
    assert_eq!(brain.brain(), "net");
    let feet = [spec.find("foot.L").unwrap(), spec.find("foot.R").unwrap()];
    let (mut prev, mut jump, mut who, mut off, mut apart, mut planted) = (None::<ea_kata::spec::Pose>, 0.0f64, String::new(), 0.0f64, 0.0f64, [0usize; 2]);
    let (mut model_prev, mut model_jump) = (None::<ea_kata::spec::Pose>, 0.0f64);
    for f in 0..900 {
        let to = match f {
            30 => Some(Steer::new(0.9, 0.0, Style::NEUTRAL)),
            240 => Some(Steer::new(1.5, 0.0, Style::NEUTRAL)),
            420 => Some(Steer::new(1.5, 0.0, Style::named("exhausted"))),
            600 => Some(Steer::new(1.2, 0.6, Style::named("exhausted"))),
            _ => None,
        };
        if let Some(s) = to {
            brain.steer(s, 20);
            w.steer(s, 20);
        }
        let (g, m) = (brain.step(DT), w.step(DT));
        assert_eq!((g.phase, g.down), (m.phase, m.down), "the clock and the feet are the gait model's");
        if std::env::var("PHASE_SAY").is_ok() && (92..102).contains(&f) {
            let shin = spec.find("shin.L").unwrap();
            let raw = small().pose(&spec, &w.steering(), m.phase, w.place()).unwrap().0;
            let knee = |p: &ea_kata::spec::Pose| qangle(IDENT, p.rot[shin]).to_degrees();
            println!(
                "PHASE| f {f} phase {:.3} speed {:.3} down {:?} | knee L: model {:6.2} net {:6.2} given {:6.2} | root y model {:.4} given {:.4}",
                m.phase, w.steering().speed, m.down, knee(&m.pose), knee(&raw), knee(&g.pose), m.pose.root[1], g.pose.root[1]
            );
        }
        let (mine, model) = (kin::fk(&spec, &g.pose), kin::fk(&spec, &m.pose));
        for k in 0..2 {
            planted[k] = if m.down[k] { planted[k] + 1 } else { 0 };
            if planted[k] > 0 {
                off = off.max(dist(mine.pos[feet[k]], model.pos[feet[k]]));
            }
        }
        if let Some(p) = &model_prev {
            for i in 0..spec.links.len() {
                model_jump = model_jump.max(qangle(p.rot[i], m.pose.rot[i]).to_degrees());
            }
        }
        model_prev = Some(m.pose.clone());
        if f > 60 {
            apart += (1..spec.links.len()).map(|i| qangle(g.pose.rot[i], m.pose.rot[i])).sum::<f64>() / (spec.links.len() - 1) as f64 / 840.0;
        }
        if let Some(p) = &prev {
            for i in 0..spec.links.len() {
                let step = qangle(p.rot[i], g.pose.rot[i]).to_degrees();
                if step > jump {
                    (jump, who) = (step, format!("{} at frame {f}", spec.links[i].name));
                }
            }
        }
        prev = Some(g.pose);
    }
    println!(
        "PHASE| brain with the net, 15 s with changes of pace, style and turn: joints {:.2} deg from the gait model on average, a planted ankle at most {:.4} mm from the model's, the largest joint step in a frame {jump:.2} deg ({who}); the gait model's own largest is {model_jump:.2} deg",
        apart.to_degrees(),
        off * 1000.0
    );
    assert!(off < 1e-6, "a planted foot is {off} m from where the gait model plants it");
    assert!(jump < model_jump + 3.0, "a joint jumped {jump} degrees in one frame ({who}); the gait model's own largest step is {model_jump}");
    assert!(apart.to_degrees() < 3.0);
}

#[test]
fn a_net_is_saved_and_read_back_and_a_wrong_file_is_refused() {
    let spec = man();
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"));
    let path = dir.join("phase_small.pfn");
    let net = small();
    net.save(&path).unwrap();
    let back = PhaseNet::load(&path, &spec).unwrap();
    let s = Steer::new(1.1, 0.2, Style::named("heavy"));
    assert_eq!(net.pose(&spec, &s, 0.37, ([1.0, 2.0], 0.4)).unwrap(), back.pose(&spec, &s, 0.37, ([1.0, 2.0], 0.4)).unwrap());
    // a network of another shape is no phase network for this body
    let other = dir.join("phase_other.pfn");
    PfNet::new(N_IN, [8, 8], 7, 1).unwrap().0.save(&other).unwrap();
    let e = PhaseNet::load(&other, &spec).unwrap_err();
    assert!(e.contains("7") && e.contains(&n_out(spec.links.len()).to_string()), "{e}");
    assert!(PhaseNet::load(dir.join("no_such_file.pfn"), &spec).is_err());
}

/// Not a test: trains the network the engine uses and writes it to the repository's `assets/kata/phase.pfn`
/// (run with --ignored --nocapture train_the_net_the_engine_uses; about a minute)
#[test]
#[ignore]
fn train_the_net_the_engine_uses() {
    let spec = man();
    let t0 = std::time::Instant::now();
    let data = dataset(&spec, &DataCfg::spread(420, 0.3, 3.6, 0.8, 11)).unwrap();
    let made = t0.elapsed().as_secs_f64();
    let cfg = TrainCfg { epochs: 60, batch: 64, lr: 2e-3, decay: 0.96, threads: 8, seed: 5, ..TrainCfg::default() };
    let (net, log) = PhaseNet::train(&spec, &data, [128, 128], cfg).unwrap();
    let each: Vec<f64> = held_out().iter().map(|s| net.error(&spec, &[*s], DT).unwrap()).collect();
    let runs = net.error(&spec, &[Steer::new(2.8, 0.0, Style::NEUTRAL), Steer::new(3.3, 0.2, Style::named("light"))], DT).unwrap();
    println!(
        "PHASE| the engine's net: {} rows made in {made:.1} s, trained in {:.1} s ({} steps), loss {:.4} -> {:.5}; mean joint error on walks it was not shown {each:.2?} deg, on runs {runs:.2} deg",
        data.len(),
        t0.elapsed().as_secs_f64() - made,
        log.steps,
        log.epoch_loss.first().copied().unwrap_or(0.0),
        log.epoch_loss.last().copied().unwrap_or(0.0)
    );
    let e = net.check(&spec).expect("the engine's net must pass its check");
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/kata");
    std::fs::create_dir_all(&dir).unwrap();
    net.save(dir.join("phase.pfn")).unwrap();
    println!("PHASE| written to assets/kata/phase.pfn; check {e:.2} deg");
}
