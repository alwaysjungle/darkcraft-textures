#![cfg(feature = "nn")]
//! Tests of the small network library: gradient against differences, learning a phase-dependent function,
//! save and load, determinism across thread counts, bad input, and training speed.
use ea_kata::geom::Rng;
use ea_kata::nn::*;

fn random_data(n_in: usize, n_out: usize, rows: usize, seed: u64) -> Dataset {
    let mut r = Rng::new(seed);
    let mut d = Dataset::new(n_in, n_out);
    for _ in 0..rows {
        let x: Vec<f64> = (0..n_in).map(|_| r.range(-2.0, 3.0)).collect();
        let y: Vec<f64> = (0..n_out).map(|_| r.range(-1.0, 4.0)).collect();
        d.push(&x, &y, r.unit()).unwrap();
    }
    d
}

/// Central differences in f32 against the backward pass; returns (whole-vector relative error, worst element)
fn grad_check(net: &mut Net, data: &Dataset) -> (f64, f64) {
    let (_, g) = net.loss_and_grad(data).unwrap();
    let eps = 1e-2f32;
    let mut num = vec![0f64; g.len()];
    for i in 0..g.len() {
        let p0 = net.params()[i];
        net.params_mut()[i] = p0 + eps;
        let lp = net.loss(data).unwrap();
        net.params_mut()[i] = p0 - eps;
        let lm = net.loss(data).unwrap();
        net.params_mut()[i] = p0;
        // the step actually taken in f32
        let h = ((p0 + eps) - (p0 - eps)) as f64;
        num[i] = (lp - lm) / h;
    }
    let mut d2 = 0f64;
    let mut n2 = 0f64;
    let mut worst = 0f64;
    let gmax = num.iter().fold(0f64, |a, v| a.max(v.abs()));
    for i in 0..g.len() {
        let e = (g[i] as f64 - num[i]).abs();
        d2 += e * e;
        n2 += num[i] * num[i];
        worst = worst.max(e / (num[i].abs().max(g[i].abs() as f64)).max(1e-2 * gmax));
    }
    ((d2 / n2).sqrt(), worst)
}

#[test]
fn gradient_matches_differences_on_a_tiny_net() {
    let data = random_data(3, 2, 7, 5);
    let mut pf = PfNet::new(3, [5, 4], 2, 9).unwrap();
    pf.norm = Norm::fit(&data);
    let (rel, worst) = grad_check(&mut pf, &data);
    println!("pfnet gradient: relative error {rel:.2e}, worst element {worst:.2e}");
    assert!(rel < 1e-3, "phase net gradient off by {rel}");
    assert!(worst < 2e-2, "phase net worst element off by {worst}");

    let mut mlp = Mlp::new(&[3, 6, 5, 2], 4).unwrap();
    mlp.norm = Norm::fit(&data);
    let (rel, worst) = grad_check(&mut mlp, &data);
    println!("mlp gradient: relative error {rel:.2e}, worst element {worst:.2e}");
    assert!(rel < 1e-3, "plain net gradient off by {rel}");
}

#[test]
fn phase_weights_are_a_cyclic_partition() {
    for i in 0..400 {
        let p = i as f32 / 100.0 - 1.3;
        let w = phase_weights(p);
        let s: f32 = w.iter().sum();
        assert!((s - 1.0).abs() < 1e-5);
    }
    // set 0 counts fully at phase 0 and 1, set 1 at 0.25
    assert_eq!(phase_weights(0.0)[0], 1.0);
    assert_eq!(phase_weights(1.0)[0], 1.0);
    assert!((phase_weights(0.25)[1] - 1.0).abs() < 1e-6);
    // smooth across the wrap
    let a = phase_weights(0.999_9);
    let b = phase_weights(0.000_1);
    for k in 0..4 {
        assert!((a[k] - b[k]).abs() < 1e-3);
    }
}

fn sine_data(rows: usize, seed: u64) -> Dataset {
    let mut r = Rng::new(seed);
    let mut d = Dataset::new(1, 1);
    for _ in 0..rows {
        let (x, p) = (r.range(-1.0, 1.0), r.unit());
        d.push(&[x], &[(std::f64::consts::TAU * p).sin() * x], p).unwrap();
    }
    d
}

#[test]
fn learns_sine_of_phase_times_x() {
    let train_set = sine_data(2048, 3);
    let held = sine_data(512, 77);
    let mut net = PfNet::new(1, [16, 16], 1, 12).unwrap();
    let cfg = TrainCfg { epochs: 150, batch: 32, lr: 3e-3, decay: 0.98, threads: 2, seed: 5, ..Default::default() };
    let log = train(&mut net, &train_set, cfg).unwrap();
    let mse = net.raw_mse(&held).unwrap();
    println!(
        "sine: first epoch loss {:.4}, last {:.6}, held-out raw mean square {mse:.2e}, {} steps",
        log.epoch_loss[0],
        log.epoch_loss.last().unwrap(),
        log.steps
    );
    assert!(mse < 1e-3, "held-out mean square {mse}");
}

#[test]
fn save_and_load_give_the_same_output_bit_for_bit() {
    let data = random_data(4, 3, 64, 8);
    let mut net = PfNet::new(4, [8, 6], 3, 2).unwrap();
    train(&mut net, &data, TrainCfg { epochs: 3, ..Default::default() }).unwrap();
    let dir = std::env::temp_dir();
    let path = dir.join(format!("kata_nn_test_{}.bin", std::process::id()));
    net.save(&path).unwrap();
    let back = PfNet::load(&path).unwrap();
    assert_eq!(back, net);
    for r in 0..data.len() {
        let x = &data.x[r * 4..r * 4 + 4];
        let (mut a, mut b) = ([0f32; 3], [0f32; 3]);
        net.forward(x, data.phase[r], &mut a).unwrap();
        back.forward(x, data.phase[r], &mut b).unwrap();
        assert_eq!(a.map(f32::to_bits), b.map(f32::to_bits));
    }
    assert!(PfNet::load_as(&path, 4, [8, 6], 3).is_ok());

    // another shape is refused in plain words
    let e = PfNet::load_as(&path, 4, [8, 7], 3).unwrap_err();
    println!("other shape: {e}");
    assert!(e.contains("sizes"));
    let e = Mlp::load(&path).unwrap_err();
    println!("wrong kind: {e}");

    // a damaged file
    let mut bytes = std::fs::read(&path).unwrap();
    let mid = bytes.len() / 2;
    bytes[mid] ^= 0x40;
    std::fs::write(&path, &bytes).unwrap();
    let e = PfNet::load(&path).unwrap_err();
    println!("damaged: {e}");
    assert!(e.contains("damaged"));
    // a cut-short file
    bytes[mid] ^= 0x40;
    std::fs::write(&path, &bytes[..bytes.len() - 13]).unwrap();
    assert!(PfNet::load(&path).is_err());
    // not a network at all
    std::fs::write(&path, b"hello").unwrap();
    assert!(PfNet::load(&path).unwrap_err().contains("not a KATA network"));
    let _ = std::fs::remove_file(&path);

    // a plain net round trip too
    let mut m = Mlp::new(&[4, 7, 3], 1).unwrap();
    train(&mut m, &data, TrainCfg { epochs: 2, ..Default::default() }).unwrap();
    let p2 = dir.join(format!("kata_nn_test_mlp_{}.bin", std::process::id()));
    m.save(&p2).unwrap();
    assert_eq!(Mlp::load_as(&p2, &[4, 7, 3]).unwrap(), m);
    assert!(Mlp::load_as(&p2, &[4, 8, 3]).is_err());
    let _ = std::fs::remove_file(&p2);
}

#[test]
fn one_thread_and_four_threads_give_the_same_weights() {
    let data = random_data(6, 4, 300, 21);
    let run = |threads: usize, dropout: f32| {
        let mut net = PfNet::new(6, [12, 10], 4, 33).unwrap();
        let cfg = TrainCfg { epochs: 4, batch: 37, lr: 2e-3, threads, seed: 99, dropout, ..Default::default() };
        let log = train(&mut net, &data, cfg).unwrap();
        (net, log)
    };
    for dropout in [0.0, 0.3] {
        let (a, la) = run(1, dropout);
        let (b, lb) = run(4, dropout);
        let (c, _) = run(3, dropout);
        let bits = |n: &PfNet| n.params().iter().map(|v| v.to_bits()).collect::<Vec<_>>();
        assert_eq!(bits(&a), bits(&b), "dropout {dropout}: 1 and 4 threads differ");
        assert_eq!(bits(&a), bits(&c), "dropout {dropout}: 1 and 3 threads differ");
        assert_eq!(la, lb);
    }
    // and a different seed does change them
    let mut n1 = PfNet::new(6, [12, 10], 4, 33).unwrap();
    train(&mut n1, &data, TrainCfg { seed: 100, epochs: 1, ..Default::default() }).unwrap();
    let (a, _) = run(1, 0.0);
    assert_ne!(n1.params(), a.params());
}

#[test]
fn bad_input_is_an_error_not_a_panic() {
    assert!(Net::new(&[3], 1, 0).is_err());
    assert!(Net::new(&[3, 0, 2], 1, 0).is_err());
    assert!(Net::new(&[3, 2], 3, 0).is_err());
    let mut net = PfNet::new(3, [4, 4], 2, 0).unwrap();
    let wrong = random_data(2, 2, 10, 1);
    assert!(train(&mut net, &wrong, TrainCfg::default()).is_err());
    assert!(train(&mut net, &Dataset::new(3, 2), TrainCfg::default()).is_err());
    let ok = random_data(3, 2, 10, 1);
    assert!(train(&mut net, &ok, TrainCfg { batch: 0, ..Default::default() }).is_err());
    assert!(train(&mut net, &ok, TrainCfg { dropout: 1.0, ..Default::default() }).is_err());
    assert!(net.run(&[1.0, 2.0], 0.0).is_err());
    assert!(net.run(&[1.0, f64::NAN, 2.0], 0.0).is_err());
    assert!(net.run(&[1.0, 2.0, 3.0], 0.3).unwrap().len() == 2);
    let mut d = Dataset::new(2, 1);
    assert!(d.push(&[1.0], &[1.0], 0.0).is_err());
    assert!(d.push(&[1.0, f64::INFINITY], &[1.0], 0.0).is_err());
    assert!(PfNet::load("this/file/does/not/exist.bin").is_err());
}

#[test]
fn training_speed_of_the_phase_net_size() {
    // 200 in, 2 x 192 hidden, 150 out, as the phase module will use
    let data = random_data(200, 150, 1024, 4);
    for threads in [1, 4] {
        let mut net = PfNet::new(200, [192, 192], 150, 1).unwrap();
        let cfg = TrainCfg { epochs: 1, batch: 32, threads, ..Default::default() };
        let t = std::time::Instant::now();
        train(&mut net, &data, cfg).unwrap();
        let s = t.elapsed().as_secs_f64();
        println!("SPEED: {threads} thread(s) train {:.0} samples a second (200-192-192-150 phase net)", 1024.0 / s);
    }
    let net = PfNet::new(200, [192, 192], 150, 1).unwrap();
    let mut w = net.scratch();
    let mut y = vec![0f32; 150];
    let t = std::time::Instant::now();
    for r in 0..1024 {
        net.forward_with(&mut w, &data.x[r * 200..(r + 1) * 200], data.phase[r], &mut y).unwrap();
    }
    println!("SPEED: forward alone {:.1} microseconds a sample", t.elapsed().as_secs_f64() * 1e6 / 1024.0);
}
