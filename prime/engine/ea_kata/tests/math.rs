#![cfg(feature = "math")]
//! Proofs for the math module (src/math.rs, src/ad.rs, src/linalg.rs).
//! Lines that begin with NUM are the measured numbers; see them with
//! `cargo test --no-default-features --features math -- --nocapture`.

use ea_kata::ad::{self, Dual, Var, tape};
use ea_kata::geom::{self, Q4, Rng, V3};
use ea_kata::linalg::{Ldlt, MatD, solve_spd, solve_spd_many};
use ea_kata::math::{Mat3, Quat, Scalar, Vec3};
use ea_kata::spec::hinge_angle;
use std::time::Instant;

// ---------------------------------------------------------------- helpers

fn rv(r: &mut Rng, a: f64) -> V3 {
    [r.range(-a, a), r.range(-a, a), r.range(-a, a)]
}

fn rq(r: &mut Rng) -> Q4 {
    geom::qnorm([r.gauss(), r.gauss(), r.gauss(), r.gauss()])
}

fn q64(q: Q4) -> Quat<f64> {
    Quat::cst(q)
}

fn v64(v: V3) -> Vec3<f64> {
    Vec3::cst(v)
}

fn vmax(a: V3, b: V3) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).abs()).fold(0.0, f64::max)
}

fn qmax(a: Q4, b: Q4) -> f64 {
    (0..4).map(|i| (a[i] - b[i]).abs()).fold(0.0, f64::max)
}

fn mmax(a: [[f64; 3]; 3], b: [[f64; 3]; 3]) -> f64 {
    (0..9).map(|k| (a[k / 3][k % 3] - b[k / 3][k % 3]).abs()).fold(0.0, f64::max)
}

/// How far apart two numbers are, relative to the larger (numbers under 1e-3 are compared as if 1e-3)
fn rel(a: f64, b: f64) -> f64 {
    (a - b).abs() / a.abs().max(b.abs()).max(1e-3)
}

/// The slope of `f` toward input `i` by central differences (the five-point rule, step 1e-3)
fn fd5(f: &dyn Fn(&[f64]) -> f64, x: &[f64], i: usize) -> f64 {
    let h = 1e-3 * x[i].abs().max(1.0);
    let at = |k: f64| {
        let mut y = x.to_vec();
        y[i] += k * h;
        f(&y)
    };
    (-at(2.0) + 8.0 * at(1.0) - 8.0 * at(-1.0) + at(-2.0)) / (12.0 * h)
}

/// All slopes of a function with R outputs and C inputs by central differences
fn jac_fd<const R: usize, const C: usize>(f: &dyn Fn(&[f64], usize) -> f64, x: &[f64; C]) -> [[f64; C]; R] {
    std::array::from_fn(|r| std::array::from_fn(|c| fd5(&|y: &[f64]| f(y, r), x, c)))
}

/// sin(a/2)/a, cos(a/2) and (cos(a/2)/2 - sin(a/2)/a)/a^2 from their power series in t = a squared: a
/// reference that uses no sin, no cos and no division by the angle
fn half_angle_series(t: f64) -> (f64, f64, f64) {
    let (mut s, mut c, mut g) = (0.0, 0.0, 0.0);
    let (mut sc, mut cc) = (0.5, 1.0);
    let (mut tk, mut tk1) = (1.0, 0.0);
    for k in 0..40 {
        let kf = k as f64;
        s += sc * tk;
        c += cc * tk;
        if k >= 1 {
            g += 2.0 * kf * sc * tk1;
        }
        cc = -cc / (4.0 * (2.0 * kf + 1.0) * (2.0 * kf + 2.0));
        sc = -sc / (4.0 * (2.0 * kf + 2.0) * (2.0 * kf + 3.0));
        tk1 = tk;
        tk *= t;
    }
    (s, c, g)
}

/// The slopes of exp (4 outputs, 3 inputs) written out by hand from the series above
fn exp_jac_ref(r: V3) -> [[f64; 3]; 4] {
    let (s, _, g) = half_angle_series(geom::dot(r, r));
    let mut j = [[0.0; 3]; 4];
    for a in 0..3 {
        for b in 0..3 {
            j[a][b] = r[a] * r[b] * g + if a == b { s } else { 0.0 };
        }
        j[3][a] = -0.5 * s * r[a];
    }
    j
}

fn exp_jac_dual(r: V3) -> [[f64; 3]; 4] {
    let q = Quat::exp(Vec3::new(Dual::<3>::input(r[0], 0), Dual::input(r[1], 1), Dual::input(r[2], 2)));
    [q.x.d, q.y.d, q.z.d, q.w.d]
}

fn exp_jac_var(r: V3) -> [[f64; 3]; 4] {
    tape::reset();
    let x = r.map(Var::input);
    let q = Quat::exp(Vec3::new(x[0], x[1], x[2]));
    [q.x, q.y, q.z, q.w].map(|out| {
        let adj = tape::backward(&[(out, 1.0)]);
        x.map(|v| adj.of(v))
    })
}

fn log_jac_dual(q: Q4) -> [[f64; 4]; 3] {
    let l = Quat::new(Dual::<4>::input(q[0], 0), Dual::input(q[1], 1), Dual::input(q[2], 2), Dual::input(q[3], 3)).log();
    [l.x.d, l.y.d, l.z.d]
}

fn log_jac_var(q: Q4) -> [[f64; 4]; 3] {
    tape::reset();
    let x = q.map(Var::input);
    let l = Quat::new(x[0], x[1], x[2], x[3]).log();
    [l.x, l.y, l.z].map(|out| {
        let adj = tape::backward(&[(out, 1.0)]);
        x.map(|v| adj.of(v))
    })
}

// ---------------------------------------------------------------- quaternions

#[test]
fn quaternion_identities() {
    let mut r = Rng::new(1);
    let mut worst = 0.0f64;
    for _ in 0..300 {
        let (a, b, c) = (q64(rq(&mut r)), q64(rq(&mut r)), q64(rq(&mut r)));
        let (v, u) = (v64(rv(&mut r, 2.0)), v64(rv(&mut r, 2.0)));
        let errs = [
            // a turn and its opposite cancel; a product of turns is a turn; products can be grouped either way
            qmax((a * a.conj()).val(), geom::IDENT),
            ((a * b).norm() - 1.0).abs(),
            qmax(((a * b) * c).val(), (a * (b * c)).val()),
            qmax((a * b).conj().val(), (b.conj() * a.conj()).val()),
            // "a * b" turns by b first, then by a
            vmax((a * b).rotate(v).val(), a.rotate(b.rotate(v)).val()),
            // the matrix says the same as the quaternion
            vmax((a.to_mat() * v).val(), a.rotate(v).val()),
            mmax((a * b).to_mat().val(), (a.to_mat() * b.to_mat()).val()),
            mmax((a.to_mat().transpose() * a.to_mat()).val(), Mat3::<f64>::ident().val()),
            (a.to_mat().det() - 1.0).abs(),
            vmax(a.to_mat().tmul_vec(a.rotate(v)).val(), v.val()),
            // a turn keeps lengths, angles and handedness
            (a.rotate(v).len() - v.len()).abs(),
            (a.rotate(v).dot(a.rotate(u)) - v.dot(u)).abs(),
            vmax(a.rotate(v.cross(u)).val(), a.rotate(v).cross(a.rotate(u)).val()),
            // q and -q are one turn; the opposite turn undoes it
            vmax((-a).rotate(v).val(), a.rotate(v).val()),
            vmax(a.conj().rotate(a.rotate(v)).val(), v.val()),
            // slerp ends where it should and its middle is half way
            qmax(Quat::slerp(a, b, 0.0).short().val(), a.short().val()),
            qmax(Quat::slerp(a, b, 1.0).short().val(), b.short().val()),
            (a.angle_to(Quat::slerp(a, b, 0.5)) - 0.5 * a.angle_to(b)).abs(),
        ];
        worst = errs.iter().fold(worst, |w, e| w.max(*e));
    }
    println!("NUM quaternion identities: worst error {worst:.2e} over 300 random turns (18 identities each)");
    assert!(worst < 1e-12, "a quaternion identity is off by {worst:e}");
}

#[test]
fn quat_and_vec_say_the_same_as_geom() {
    let mut r = Rng::new(2);
    let mut worst = 0.0f64;
    for _ in 0..300 {
        let (qa, qb) = (rq(&mut r), rq(&mut r));
        let (va, vb) = (rv(&mut r, 2.0), rv(&mut r, 2.0));
        let ang = r.range(-3.0, 3.0);
        // the same formulas in the same order: equal to the last bit
        assert_eq!((q64(qa) * q64(qb)).val(), geom::qmul(qa, qb));
        assert_eq!(q64(qa).rotate(v64(va)).val(), geom::qrot(qa, va));
        assert_eq!(q64(qa).conj().val(), geom::qconj(qa));
        assert_eq!(v64(va).cross(v64(vb)).val(), geom::cross(va, vb));
        assert_eq!(v64(va).dot(v64(vb)), geom::dot(va, vb));
        assert_eq!(v64(va).len(), geom::len(va));
        assert_eq!(v64(va).unit().val(), geom::unit(va));
        assert_eq!((v64(va) + v64(vb) - v64(va).scale(0.5)).val(), geom::sub(geom::add(va, vb), geom::scale(va, 0.5)));
        // different but equivalent formulas: equal to rounding
        let errs = [
            qmax(Quat::exp(v64(va)).val(), geom::qexp(va)),
            vmax(q64(qa).log().val(), geom::qlog(qa)),
            qmax(Quat::axis(v64(va), ang).val(), geom::qaxis(va, ang)),
            qmax(Quat::slerp(q64(qa), q64(qb), 0.3).short().val(), q64(geom::qslerp(qa, qb, 0.3)).short().val()),
            (q64(qa).angle_to(q64(qb)) - geom::qangle(qa, qb)).abs(),
            qmax(q64([qa[0] * 3.0, qa[1] * 3.0, qa[2] * 3.0, qa[3] * 3.0]).unit().val(), qa),
        ];
        worst = errs.iter().fold(worst, |w, e| w.max(*e));
    }
    println!("NUM Quat/Vec3 against geom: products, turns, cross, dot, length equal bit for bit; exp, log, axis, slerp within {worst:.2e}");
    assert!(worst < 1e-13, "math and geom disagree by {worst:e}");
}

fn split_jac_dual(ax: usize, q: Q4) -> [[f64; 4]; 3] {
    let v = Quat::new(Dual::<4>::input(q[0], 0), Dual::input(q[1], 1), Dual::input(q[2], 2), Dual::input(q[3], 3)).split(ax);
    [v.x.d, v.y.d, v.z.d]
}

fn split_jac_var(ax: usize, q: Q4) -> [[f64; 4]; 3] {
    tape::reset();
    let x = q.map(Var::input);
    let v = Quat::new(x[0], x[1], x[2], x[3]).split(ax);
    [v.x, v.y, v.z].map(|out| {
        let adj = tape::backward(&[(out, 1.0)]);
        x.map(|p| adj.of(p))
    })
}

#[test]
fn split_join_between_and_hinge_angle_say_the_same_as_geom() {
    let mut r = Rng::new(9);
    let (mut worst, mut worst_fd) = (0.0f64, 0.0f64);
    for round in 0..300 {
        let q = rq(&mut r);
        // a turn of a few millionths of a radian: joints sit at or near "no turn" most of the time
        let near_rest = geom::qexp(rv(&mut r, 1e-5));
        let (va, vb) = (rv(&mut r, 2.0), rv(&mut r, 2.0));
        for ax in 0..3 {
            let axis = [geom::X, geom::Y, geom::Z][ax];
            let v = rv(&mut r, 1.2);
            let errs = [
                vmax(q64(q).split(ax).val(), geom::split(ax, q)),
                vmax(q64(near_rest).split(ax).val(), geom::split(ax, near_rest)),
                qmax(Quat::join(ax, v64(v)).val(), geom::join(ax, v)),
                vmax(Quat::join(ax, v64(v)).split(ax).val(), v),
                (q64(q).angle_about(v64(axis)) - hinge_angle(axis, q)).abs(),
            ];
            worst = errs.iter().fold(worst, |w, e| w.max(*e));
            // the slopes of split by Dual, by Var and by central differences (away from the half turn,
            // where "the short way round" changes side and there is no slope)
            if round < 30 && q[3].abs() > 0.3 {
                let (jd, jv) = (split_jac_dual(ax, q), split_jac_var(ax, q));
                let jf: [[f64; 4]; 3] = jac_fd(&|x, c| q64([x[0], x[1], x[2], x[3]]).split(ax).val()[c], &q);
                for a in 0..3 {
                    for c in 0..4 {
                        assert!(jd[a][c].is_finite() && jv[a][c].is_finite());
                        worst_fd = worst_fd.max(rel(jd[a][c], jf[a][c])).max(rel(jv[a][c], jf[a][c]));
                    }
                }
            }
        }
        worst = worst.max(qmax(Quat::between(v64(va), v64(vb)).val(), geom::qbetween(va, vb)));
    }
    // the special cases of `between`: the same direction, and the opposite one
    assert_eq!(Quat::between(v64(geom::Y), v64(geom::Y)).val(), geom::IDENT);
    let down = geom::scale(geom::Y, -1.0);
    worst = worst.max(vmax(Quat::between(v64(geom::Y), v64(down)).rotate(v64(geom::Y)).val(), down));
    // at no turn (the rest pose of every joint) the three angles are twice the vector part: slopes 2, 2, 2
    for ax in 0..3 {
        for j in [split_jac_dual(ax, geom::IDENT), split_jac_var(ax, geom::IDENT)] {
            for a in 0..3 {
                for c in 0..4 {
                    let want = if a == c { 2.0 } else { 0.0 };
                    assert!((j[a][c] - want).abs() < 1e-14, "split about axis {ax} at no turn: slope [{a}][{c}] is {}", j[a][c]);
                }
            }
        }
    }
    println!("NUM split / join / between / angle_about against geom and spec: within {worst:.2e}; slopes of split by Dual and Var against central differences: {worst_fd:.1e} relative; at no turn the slopes are exactly 2");
    assert!(worst < 1e-12, "math and geom disagree by {worst:e}");
    assert!(worst_fd < 1e-6, "split slopes differ from central differences by {worst_fd:e}");
}

#[test]
fn exp_log_round_trip_incl_tiny_angles() {
    let mut r = Rng::new(3);
    let angles = [
        0.0, 1e-300, 1e-160, 1e-30, 1e-12, 1e-9, 1e-6, 1e-4, 9.99e-4, 1.0e-3, 1.001e-3, 2e-3, 1e-2, 0.1, 0.5, 1.0, 2.0, 3.0,
        3.1, 3.14,
    ];
    let (mut worst, mut worst_at) = (0.0f64, 0.0);
    for &ang in &angles {
        for _ in 0..40 {
            let v = geom::scale(geom::unit(rv(&mut r, 1.0)), ang);
            let q = Quat::exp(v64(v));
            assert!((q.norm() - 1.0).abs() < 5e-16, "exp of angle {ang} has length {}", q.norm());
            let back = q.log().val();
            if ang == 0.0 {
                assert_eq!(back, [0.0; 3]);
                assert_eq!(q.val(), geom::IDENT);
                continue;
            }
            let e = vmax(back, v) / ang;
            if e > worst {
                (worst, worst_at) = (e, ang);
            }
        }
    }
    // and the other way round: a turn, its rotation vector, the turn again
    let mut worst_q = 0.0f64;
    for _ in 0..300 {
        let q = q64(rq(&mut r));
        worst_q = worst_q.max(qmax(Quat::exp(q.log()).val(), q.short().val()));
    }
    println!("NUM exp/log round trip: log(exp(r)) off by at most {worst:.2e} of the angle (worst at angle {worst_at:e}), angles 1e-300..3.14; exp(log(q)) off by {worst_q:.2e}");
    assert!(worst < 1e-15, "log(exp(r)) is off by {worst:e} of the angle at angle {worst_at:e}");
    assert!(worst_q < 1e-15, "exp(log(q)) is off by {worst_q:e}");
}

#[test]
fn exp_is_exact_on_both_sides_of_the_series_switch() {
    // against the power series summed to 40 terms, along each axis and along a slanted direction
    let mut worst = 0.0f64;
    for &ang in &[1e-9, 1e-6, 1e-4, 5e-4, 9.99e-4, 0.999999e-3, 1.000001e-3, 1.001e-3, 2e-3, 1e-2, 0.1, 0.3] {
        for dir in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [0.6, 0.0, 0.8], [2.0 / 3.0, -1.0 / 3.0, 2.0 / 3.0]] {
            let v = geom::scale(dir, ang);
            let (s, c, _) = half_angle_series(geom::dot(v, v));
            let q = Quat::exp(v64(v)).val();
            for i in 0..3 {
                if v[i] != 0.0 {
                    worst = worst.max(((q[i] - v[i] * s) / (v[i] * s)).abs());
                } else {
                    assert_eq!(q[i], 0.0);
                }
            }
            worst = worst.max((q[3] - c).abs() / c.abs());
        }
    }
    println!("NUM exp against the 40-term series, angles 1e-9..0.3 on both sides of the switch at 1e-3: worst relative error {worst:.2e}");
    assert!(worst < 1e-15, "exp is off by {worst:e} relative");
}

#[test]
fn exp_and_log_slopes_at_and_near_zero_angle() {
    let mut r = Rng::new(5);
    let (mut worst_exp, mut worst_log, mut worst_fd) = (0.0f64, 0.0f64, 0.0f64);
    for &ang in &[0.0, 1e-9, 1e-4, 0.999e-3, 1.001e-3, 1.0, 3.0] {
        for _ in 0..12 {
            let v = geom::scale(geom::unit(rv(&mut r, 1.0)), ang);
            let (jd, jv, jr) = (exp_jac_dual(v), exp_jac_var(v), exp_jac_ref(v));
            let jf: [[f64; 3]; 4] = jac_fd(&|x, c| Quat::exp(v64([x[0], x[1], x[2]])).val()[c], &v);
            for c in 0..4 {
                for j in 0..3 {
                    assert!(jd[c][j].is_finite() && jv[c][j].is_finite(), "exp slope not finite at angle {ang}");
                    worst_exp = worst_exp.max((jd[c][j] - jr[c][j]).abs()).max((jv[c][j] - jr[c][j]).abs());
                    worst_fd = worst_fd.max(rel(jd[c][j], jf[c][j])).max(rel(jv[c][j], jf[c][j]));
                }
            }
            // log at q = exp(v): its slopes times exp's slopes must be the identity (log undoes exp), and
            // they must be blind to the length of q (slopes times q = 0). Together that pins all 12 numbers.
            let q = Quat::exp(v64(v)).val();
            let lf: [[f64; 4]; 3] = jac_fd(&|x, c| q64([x[0], x[1], x[2], x[3]]).log().val()[c], &q);
            for l in [log_jac_dual(q), log_jac_var(q)] {
                for a in 0..3 {
                    for b in 0..3 {
                        let p: f64 = (0..4).map(|c| l[a][c] * jr[c][b]).sum();
                        worst_log = worst_log.max((p - if a == b { 1.0 } else { 0.0 }).abs());
                    }
                    let radial: f64 = (0..4).map(|c| l[a][c] * q[c]).sum();
                    worst_log = worst_log.max(radial.abs());
                    for c in 0..4 {
                        assert!(l[a][c].is_finite(), "log slope not finite at angle {ang}");
                        worst_fd = worst_fd.max(rel(l[a][c], lf[a][c]));
                    }
                }
            }
        }
    }
    // exactly at zero angle the slopes are known numbers
    let half = [[0.5, 0.0, 0.0], [0.0, 0.5, 0.0], [0.0, 0.0, 0.5], [0.0, 0.0, 0.0]];
    assert_eq!(exp_jac_dual([0.0; 3]), half);
    assert_eq!(exp_jac_var([0.0; 3]), half);
    let two = [[2.0, 0.0, 0.0, 0.0], [0.0, 2.0, 0.0, 0.0], [0.0, 0.0, 2.0, 0.0]];
    assert_eq!(log_jac_dual(geom::IDENT), two);
    assert_eq!(log_jac_var(geom::IDENT), two);
    println!("NUM exp/log slopes at angles 0, 1e-9, 1e-4, 1e-3 (both sides of the switch), 1, 3: exp vs hand formula {worst_exp:.2e} (absolute), log (times exp = identity, blind to length) {worst_log:.2e}, both vs central differences {worst_fd:.2e} relative");
    assert!(worst_exp < 1e-14, "exp slopes off by {worst_exp:e}");
    assert!(worst_log < 1e-12, "log slopes off by {worst_log:e}");
    assert!(worst_fd < 1e-6, "exp/log slopes differ from central differences by {worst_fd:e} relative");
}

// ---------------------------------------------------------------- ten composite functions, three ways

fn f01_rational<S: Scalar>(x: &[S]) -> S {
    (x[0] * x[1] + x[2]) / (x[0] * x[0] + 1.0) - x[1] * x[2] * x[3] + x[3].powi(3) - (x[0] - x[2]) * 0.5
}

fn f02_trig<S: Scalar>(x: &[S]) -> S {
    (x[0] * x[1]).sin() * x[2].cos() + x[0].atan2(x[1] + 2.5) - (x[3] * 0.7).tan()
        + (x[1] * 0.5).asin() * (x[2] * 0.6).acos()
}

fn f03_exp_ln_sqrt<S: Scalar>(x: &[S]) -> S {
    (x[0].exp() + 1.0).ln() * (x[1] * x[1] + x[2] * x[2] + 1.0).sqrt() + (x[3] * 0.5).exp() / (x[0].sq() + 2.0)
        - x[2].ln() * x[3].recip()
}

fn f04_kinks<S: Scalar>(x: &[S]) -> S {
    (x[0] - x[1]).tanh() * (x[2] - 0.8).abs() + x[1].powi(-2) * 0.1 + x[0].max(x[3]) * x[2].min(x[1])
        + ((x[3] - 0.8) * 3.0).clamp_val(-1.0, 1.0) * x[0]
        - (-x[1]).abs()
}

fn f05_vectors<S: Scalar>(x: &[S]) -> S {
    let a = Vec3::new(x[0], x[1], x[2]);
    let b = Vec3::new(x[1] * x[3], x[0].sin(), x[2] + 1.0);
    a.cross(b).len() + a.dot(b) * a.unit().x - a.len_soft(0.1) + a.lerp(b, x[3]).len2()
        + (a - b.scale(0.5)).mul_each(b).y
        + (-a / x[3]).z
}

fn f06_turned_vector<S: Scalar>(x: &[S]) -> S {
    let q = Quat::exp(Vec3::new(x[0], x[1], x[2]));
    let w = q.rotate(Vec3::new(x[3], S::cst(1.0) - x[0], S::cst(0.5)));
    w.x * 1.3 - w.y * 0.7 + w.z * x[3] + q.w
}

fn f07_log_of_a_product<S: Scalar>(x: &[S]) -> S {
    let q = Quat::exp(Vec3::new(x[0], x[1], x[2]).scale(0.6)) * Quat::axis(Vec3::cst([0.3, -0.5, 0.8]), x[3]);
    let r = q.log();
    let s = Quat::slerp(Quat::ident(), q, x[3] * 0.5);
    r.x + r.y * 2.0 - r.z * r.x + s.w + s.y
}

fn f08_inertia_matrix<S: Scalar>(x: &[S]) -> S {
    let r = Quat::exp(Vec3::new(x[0], x[1], x[2])).to_mat();
    let m = r * Mat3::diag(Vec3::new(x[3] * x[3] + 1.0, S::cst(2.0), S::cst(3.0))) * r.transpose()
        + Mat3::ident().scale(0.5);
    let v = Vec3::new(x[1], S::cst(-0.4), x[0] * x[3]);
    m.inverse().unwrap().mul_vec(v).dot(v) + m.det() * 0.01 + m.trace() - (m * x[2]).row(1).dot(m.col(2))
        + v.skew().mul_vec(m.row(0)).y
}

fn f09_solve<S: Scalar>(x: &[S]) -> S {
    // a small symmetric positive definite system whose matrix and right-hand side depend on the inputs
    let n = 5;
    let mut a = MatD::<S>::new(n, n);
    for i in 0..n {
        for j in 0..=i {
            let base = if i == j { 4.0 + i as f64 } else { 0.3 * ((i * 3 + j) as f64).sin() };
            let v = x[0] * (0.2 * ((i + 2 * j) as f64).cos()) + x[3] * x[3] * (if i == j { 1.0 } else { 0.1 }) + base;
            a.set(i, j, v);
            a.set(j, i, v);
        }
    }
    let b: Vec<S> = (0..n).map(|i| x[1] * (i as f64 + 1.0) - x[2] * x[i % 4] + 0.5).collect();
    let s = solve_spd(&a, &b).unwrap();
    s[0] + s[1] * 2.0 - s[2] * s[3] + s[4] * x[1]
}

fn f10_bouncing_point<S: Scalar>(x: &[S]) -> S {
    // a point on a soft floor: 40 small steps of a spring that switches on smoothly, damping and grip
    let soft = |z: S| ((z * 8.0).exp() + 1.0).ln() / 8.0;
    let dt = 0.01;
    let mut p = x[0] * 0.1;
    let mut v = -x[1];
    let mut slide = x[1] * 0.5;
    for _ in 0..40 {
        let press = soft(-p) * (x[2] * 60.0);
        let mut f = press - v * x[3] * soft(-p) * 4.0;
        f -= 9.81;
        let grip = (slide / 0.3).tanh() * press * 0.5;
        v += f * dt;
        p += v * dt;
        slide -= grip * dt;
        slide *= 0.99;
        p /= 1.0 + 1e-3;
    }
    p + v * 0.1 + slide + (v / 3.0).tanh()
}

type PlainFn = fn(&[f64]) -> f64;
type DualFn = fn(&[Dual<4>]) -> Dual<4>;
type VarFn = fn(&[Var]) -> Var;

macro_rules! three_ways {
    ($($f:ident),*) => {
        [$((stringify!($f), $f::<f64> as PlainFn, $f::<Dual<4>> as DualFn, $f::<Var> as VarFn)),*]
    };
}

#[test]
fn ten_functions_three_ways() {
    let table: [(&str, PlainFn, DualFn, VarFn); 10] = three_ways!(
        f01_rational,
        f02_trig,
        f03_exp_ln_sqrt,
        f04_kinks,
        f05_vectors,
        f06_turned_vector,
        f07_log_of_a_product,
        f08_inertia_matrix,
        f09_solve,
        f10_bouncing_point
    );
    let mut r = Rng::new(6);
    let (mut worst_dv, mut worst_fd) = (0.0f64, 0.0f64);
    let mut redrawn = 0;
    for (name, f, fdual, fvar) in table {
        let (mut wdv, mut wfd) = (0.0f64, 0.0f64);
        for _ in 0..8 {
            let mut x: [f64; 4] = std::array::from_fn(|_| r.range(0.3, 1.3));
            // f04 has corners (abs, min, max, clamp). At a corner there is no slope to compare, and central
            // differences taken across one are simply wrong, so its points are drawn again until every
            // corner is at least 0.005 away (the differences reach 0.002 to each side). Dual and Var are
            // still compared with each other at every point drawn.
            while name == "f04_kinks" && !f04_far_from_corners(&x) {
                let (_, gd) = ad::gradient_dual(&x, |xs| fdual(xs));
                let (_, gv) = ad::gradient(&x, |xs| fvar(xs));
                for i in 0..4 {
                    wdv = wdv.max(rel(gd[i], gv[i]));
                }
                redrawn += 1;
                x = std::array::from_fn(|_| r.range(0.3, 1.3));
            }
            let value = f(&x);
            let (vd, gd) = ad::gradient_dual(&x, |xs| fdual(xs));
            let (vv, gv) = ad::gradient(&x, |xs| fvar(xs));
            assert_eq!(tape::stale(), 0);
            // one value, to the last bit, whichever kind of number carries it
            assert_eq!(value.to_bits(), vd.to_bits(), "{name}: the f64 and Dual values differ at {x:?}");
            assert_eq!(value.to_bits(), vv.to_bits(), "{name}: the f64 and Var values differ at {x:?}");
            for i in 0..4 {
                let gf = fd5(&|y: &[f64]| f(y), &x, i);
                assert!(gd[i].is_finite() && gv[i].is_finite(), "{name}: a slope is not finite at {x:?}");
                wdv = wdv.max(rel(gd[i], gv[i]));
                wfd = wfd.max(rel(gd[i], gf)).max(rel(gv[i], gf));
            }
        }
        println!("NUM {name}: Dual vs Var {wdv:.1e}, both vs central differences {wfd:.1e} (relative, worst of 8 points x 4 inputs)");
        assert!(wdv < 1e-6, "{name}: Dual and Var slopes differ by {wdv:e} relative");
        assert!(wfd < 1e-6, "{name}: slopes differ from central differences by {wfd:e} relative");
        worst_dv = worst_dv.max(wdv);
        worst_fd = worst_fd.max(wfd);
    }
    println!("NUM ten functions: worst Dual vs Var {worst_dv:.1e}, worst vs central differences {worst_fd:.1e} (required: 1e-6); {redrawn} point(s) of f04 drawn again for lying on a corner");
}

/// True when every corner of `f04_kinks` (where abs, min, max or clamp switch branch) is at least 0.005 away
/// from the point in each input
fn f04_far_from_corners(x: &[f64]) -> bool {
    let gaps = [x[2] - 0.8, x[0] - x[3], x[2] - x[1], x[3] - (0.8 - 1.0 / 3.0), x[3] - (0.8 + 1.0 / 3.0)];
    gaps.iter().all(|g| g.abs() > 0.005)
}

// ---------------------------------------------------------------- the solve

/// A random symmetric positive definite matrix: B B^T + 0.1 I
fn random_spd(r: &mut Rng, n: usize) -> MatD<f64> {
    let b = MatD::from_fn(n, n, |_, _| r.range(-1.0, 1.0));
    let bbt = b.mul(&b.transpose()).unwrap();
    MatD::from_fn(n, n, |i, j| {
        if i == j {
            bbt.get(i, i) + 0.1
        } else if i > j {
            bbt.get(i, j)
        } else {
            bbt.get(j, i)
        }
    })
}

#[test]
fn solve_random_spd_systems_up_to_60() {
    let mut r = Rng::new(7);
    let (mut worst, mut worst_n, mut worst_scaled) = (0.0f64, 0, 0.0f64);
    for n in 1..=60 {
        for _ in 0..4 {
            let a = random_spd(&mut r, n);
            let b: Vec<f64> = (0..n).map(|_| r.range(-1.0, 1.0)).collect();
            let x = solve_spd(&a, &b).unwrap();
            let ax = a.mul_vec(&x);
            let res = (0..n).map(|i| (ax[i] - b[i]).abs()).fold(0.0, f64::max);
            if res > worst {
                (worst, worst_n) = (res, n);
            }
            // the same system with rows and columns scaled by factors from 0.01 to 100 (as a mass matrix
            // mixes kilograms and small inertias): judged entry by entry, relative to the sizes involved
            let s: Vec<f64> = (0..n).map(|_| 10f64.powf(r.range(-2.0, 2.0))).collect();
            let a2 = MatD::from_fn(n, n, |i, j| if i >= j { s[i] * a.get(i, j) * s[j] } else { s[j] * a.get(j, i) * s[i] });
            let b2: Vec<f64> = (0..n).map(|i| s[i] * b[i]).collect();
            let y = solve_spd(&a2, &b2).unwrap();
            let ay = a2.mul_vec(&y);
            for i in 0..n {
                let size: f64 = (0..n).map(|j| (a2.get(i, j) * y[j]).abs()).sum::<f64>() + b2[i].abs();
                worst_scaled = worst_scaled.max((ay[i] - b2[i]).abs() / size);
            }
        }
    }
    println!("NUM solve_spd, 240 random systems of 1..60 unknowns: worst residual {worst:.2e} (at n = {worst_n}; required < 1e-9); badly scaled versions: worst relative residual {worst_scaled:.2e}");
    assert!(worst < 1e-9, "residual {worst:e} at n = {worst_n}");
    assert!(worst_scaled < 1e-12, "scaled systems: relative residual {worst_scaled:e}");

    // several right-hand sides at once, and the worked-out matrix kept for reuse
    let a = random_spd(&mut r, 20);
    let bs: Vec<Vec<f64>> = (0..3).map(|_| (0..20).map(|_| r.range(-1.0, 1.0)).collect()).collect();
    let xs = solve_spd_many(&a, &bs).unwrap();
    let kept = Ldlt::new(&a).unwrap();
    assert_eq!(kept.n(), 20);
    assert!(kept.pivots().iter().all(|d| *d > 0.0));
    for (b, x) in bs.iter().zip(&xs) {
        assert_eq!(*x, solve_spd(&a, b).unwrap());
        assert_eq!(*x, kept.solve(b).unwrap());
    }
    assert_eq!(solve_spd(&MatD::<f64>::new(0, 0), &[]).unwrap(), Vec::<f64>::new());
}

/// `A(p) x = b(p)` with a matrix and right-hand side that depend on two inputs; the result is one number
struct SolveCase {
    a0: MatD<f64>,
    a1: MatD<f64>,
    a2: MatD<f64>,
    b0: Vec<f64>,
    b1: Vec<f64>,
    b2: Vec<f64>,
    c: Vec<f64>,
}

impl SolveCase {
    fn new(r: &mut Rng, n: usize) -> SolveCase {
        let mut v = |k: f64| -> Vec<f64> { (0..n).map(|_| r.range(-k, k)).collect() };
        let (b0, b1, b2, c) = (v(1.0), v(1.0), v(1.0), v(1.0));
        let small = |m: MatD<f64>| MatD::from_fn(n, n, |i, j| 0.2 * m.get(i, j));
        SolveCase { a0: random_spd(r, n), a1: small(random_spd(r, n)), a2: small(random_spd(r, n)), b0, b1, b2, c }
    }

    fn matrix<S: Scalar>(&self, p: &[S]) -> MatD<S> {
        let n = self.a0.rows();
        MatD::from_fn(n, n, |i, j| p[0] * self.a1.get(i, j) + p[1] * p[1] * self.a2.get(i, j) + self.a0.get(i, j))
    }

    fn run<S: Scalar>(&self, p: &[S]) -> S {
        let n = self.a0.rows();
        let b: Vec<S> = (0..n).map(|i| p[0] * self.b1[i] + p[1].sin() * self.b2[i] + self.b0[i]).collect();
        let x = solve_spd(&self.matrix(p), &b).unwrap();
        let mut out = x[0] * x[1];
        for i in 0..n {
            out += x[i] * self.c[i];
        }
        out
    }

    /// The same slopes worked out by hand: with `A x = b` and `A lam = d(out)/dx`,
    /// d(out)/dp = lam . (db/dp - dA/dp x)
    fn by_hand(&self, p: &[f64; 2]) -> [f64; 2] {
        let n = self.a0.rows();
        let a = self.matrix(&p[..]);
        let b: Vec<f64> = (0..n).map(|i| p[0] * self.b1[i] + p[1].sin() * self.b2[i] + self.b0[i]).collect();
        let x = solve_spd(&a, &b).unwrap();
        let mut w = self.c.clone();
        w[0] += x[1];
        w[1] += x[0];
        let lam = solve_spd(&a, &w).unwrap();
        let (a1x, a2x) = (self.a1.mul_vec(&x), self.a2.mul_vec(&x));
        let d0: f64 = (0..n).map(|i| lam[i] * (self.b1[i] - a1x[i])).sum();
        let d1: f64 = (0..n).map(|i| lam[i] * (p[1].cos() * self.b2[i] - 2.0 * p[1] * a2x[i])).sum();
        [d0, d1]
    }
}

#[test]
fn solve_slopes_three_ways_and_by_hand() {
    let mut r = Rng::new(8);
    let (mut w_dv, mut w_fd, mut w_hand) = (0.0f64, 0.0f64, 0.0f64);
    for &n in &[2usize, 5, 12, 30, 60] {
        for _ in 0..3 {
            let case = SolveCase::new(&mut r, n);
            let p = [r.range(0.3, 1.3), r.range(0.3, 1.3)];
            let value = case.run(&p[..]);
            let (vd, gd) = ad::gradient_dual(&p, |x| case.run(&x[..]));
            let (vv, gv) = ad::gradient(&p, |x| case.run(x));
            assert_eq!(tape::stale(), 0);
            assert_eq!(value.to_bits(), vd.to_bits());
            assert_eq!(value.to_bits(), vv.to_bits());
            let hand = case.by_hand(&p);
            for i in 0..2 {
                let gf = fd5(&|y: &[f64]| case.run(y), &p, i);
                w_dv = w_dv.max(rel(gd[i], gv[i]));
                w_fd = w_fd.max(rel(gd[i], gf)).max(rel(gv[i], gf));
                w_hand = w_hand.max(rel(gd[i], hand[i])).max(rel(gv[i], hand[i]));
            }
        }
    }
    println!("NUM slope through solve_spd (n = 2, 5, 12, 30, 60): Dual vs Var {w_dv:.1e}, vs central differences {w_fd:.1e}, vs the slope worked out by hand {w_hand:.1e} (relative)");
    assert!(w_dv < 1e-6 && w_fd < 1e-6 && w_hand < 1e-6);
    assert!(w_dv < 1e-9 && w_hand < 1e-9, "Dual, Var and the hand formula should agree far closer than differences do");
}

#[test]
fn solve_refuses_bad_input_with_a_plain_message() {
    let m = |rows: &[&[f64]]| MatD::from_rows(&rows.iter().map(|r| r.to_vec()).collect::<Vec<_>>()).unwrap();
    let cases: [(MatD<f64>, Vec<f64>, &str); 9] = [
        (MatD::new(2, 3), vec![0.0; 2], "square"),
        (m(&[&[2.0, 0.0], &[0.0, 2.0]]), vec![1.0; 3], "right-hand side"),
        (m(&[&[2.0, 0.5], &[0.1, 2.0]]), vec![1.0; 2], "symmetric"),
        (m(&[&[1.0, 2.0], &[2.0, 1.0]]), vec![1.0; 2], "not positive definite"),
        (m(&[&[1.0, 1.0], &[1.0, 1.0]]), vec![1.0; 2], "not positive definite"),
        (MatD::new(3, 3), vec![1.0; 3], "not positive definite"),
        (m(&[&[-1.0]]), vec![1.0], "not positive definite"),
        (m(&[&[1.0, 0.0], &[0.0, f64::NAN]]), vec![1.0; 2], "not positive definite"),
        (m(&[&[1.0, f64::NAN], &[f64::NAN, 1.0]]), vec![1.0; 2], "not positive definite"),
    ];
    for (a, b, word) in &cases {
        let e = solve_spd(a, b).expect_err("a bad system was solved");
        assert!(e.contains(word), "the message should say \"{word}\": {e}");
        assert!(e.len() > 60, "the message should also say what to do: {e}");
        // the same refusal, not a stop, when the numbers carry slopes
        assert!(solve_spd(&MatD::<Var>::cst(a), &b.iter().map(|&x| Var::cst(x)).collect::<Vec<_>>()).is_err());
        assert!(solve_spd(&MatD::<Dual<2>>::cst(a), &b.iter().map(|&x| Dual::cst(x)).collect::<Vec<_>>()).is_err());
        assert!(solve_spd_many(a, &[b.clone()]).is_err());
    }
    assert!(MatD::from_rows(&[vec![1.0, 2.0], vec![3.0]]).is_err());
    assert!(MatD::<f64>::new(2, 3).mul(&MatD::new(2, 3)).is_err());
    assert_eq!(MatD::<f64>::new(2, 3).sym_gap(), f64::INFINITY);
    assert_eq!(m(&[&[2.0, 0.5], &[0.1, 2.0]]).sym_gap(), 0.4);
    println!("NUM solve_spd refuses 9 kinds of bad input with a message (not square, wrong length, not symmetric, not positive definite, NaN)");
}

// ---------------------------------------------------------------- the tape

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-13 * (1.0 + a.abs().max(b.abs()))
}

/// `n` multiply-adds on the tape (two nodes each) after one input; gives the input and the result
fn churn(n: usize) -> (Var, Var) {
    let x = Var::input(0.3);
    let mut y = x;
    for _ in 0..n {
        y = y * x + 0.5;
    }
    (x, y)
}

#[test]
fn a_node_is_24_bytes_and_a_var_16() {
    assert_eq!(tape::NODE_BYTES, 24);
    assert_eq!(std::mem::size_of::<Var>(), 16);
    println!("NUM tape: {} bytes per node, {} bytes per Var handle", tape::NODE_BYTES, std::mem::size_of::<Var>());
}

#[test]
fn a_constant_costs_no_node() {
    tape::reset();
    let (a, b) = (Var::cst(2.0), <Var as Scalar>::cst(3.0));
    let c = ((a * b + a / b - b).sqrt().sin().exp().tanh().abs().powi(3).atan2(a) + 1.0).ln() * 2.0 - 0.5;
    let d = -c + Var::default() + [a, b, c].into_iter().sum::<Var>() + 1.0 / a - 2.0 * b;
    assert!(c.is_cst() && d.is_cst() && d.val().is_finite());
    // vectors, turns, matrices and a solve made of constants
    let q = Quat::<Var>::exp(Vec3::cst([0.1, 0.2, 0.3])) * Quat::axis(Vec3::axis(1), Var::cst(0.4));
    let v = q.rotate(Vec3::cst([1.0, 2.0, 3.0])) + q.log() + q.to_mat().inverse().unwrap().mul_vec(Vec3::axis(0));
    let x = solve_spd(&MatD::<Var>::ident(3), &[v.x, v.y, v.z]).unwrap();
    assert!(x.iter().all(|s| s.is_cst()));
    assert_eq!(tape::len(), 0, "work on constants wrote on the tape");

    // every operation with a live operand writes exactly one node
    let x = Var::input(1.5);
    assert_eq!((tape::len(), x.id()), (1, 1));
    let y = x * a;
    let z = y + b;
    let s = z.sin();
    let t = s * y;
    assert_eq!((tape::len(), t.id()), (5, 5));

    // adding 0 and multiplying or dividing by 1 write nothing: the result is the very same tape entry
    let n0 = tape::len();
    let same = [x + 0.0, x - 0.0, x * 1.0, x / 1.0, Var::cst(0.0) + x, Var::cst(1.0) * x, 0.0 + x, 1.0 * x];
    assert!(same.iter().all(|s| s.id() == x.id() && s.val() == 1.5));
    // times a constant zero is a constant
    assert!((x * 0.0).is_cst() && (Var::cst(0.0) * x).is_cst() && (Var::cst(0.0) / x).is_cst());
    // min, max and clamp hand back an operand
    assert_eq!((x.max(y).id(), x.min(y).id(), x.clamp_val(0.0, 2.0).id()), (y.id(), x.id(), x.id()));
    assert!(x.clamp_val(2.0, 3.0).is_cst() && x.clamp_val(2.0, 3.0).val() == 2.0);
    assert_eq!(tape::len(), n0);
    // and the slopes through those free paths are right: d/dx of ((x + 0) * 1) * x is 2x
    let g = tape::backward(&[((x + 0.0) * 1.0 * x, 1.0)]);
    assert_eq!(g.of(x), 3.0);
    assert_eq!(g.of(a), 0.0);
    assert_eq!(tape::stale(), 0);
}

#[test]
fn tape_reset_frees_the_nodes_for_reuse() {
    tape::release();
    assert_eq!((tape::len(), tape::capacity()), (0, 0));
    let n = 50_000;
    let (x1, y1) = churn(n);
    let (len1, cap1) = (tape::len(), tape::capacity());
    assert_eq!(len1, 2 * n + 1);
    assert!(cap1 >= len1);
    let g1 = tape::backward(&[(y1, 1.0)]);
    // the slope by hand: y' = y * x + 0.5 gives d' = d * x + y
    let (mut y, mut d) = (0.3f64, 1.0f64);
    for _ in 0..n {
        d = d * 0.3 + y;
        y = y * 0.3 + 0.5;
    }
    assert_eq!(y.to_bits(), y1.val().to_bits());
    assert!(close(g1.of(x1), d), "slope {} against {d} by hand", g1.of(x1));

    tape::reset();
    // empty again, and the memory is still there
    assert_eq!((tape::len(), tape::capacity()), (0, cap1));
    // the first new node sits in the first place again
    let x = Var::input(1.0);
    assert_eq!((x.id(), tape::len()), (1, 1));
    // slopes found before the reset can still be read after it
    assert!(close(g1.of(x1), d));
    // round after round: the same nodes in the same places, never a byte more
    for _ in 0..30 {
        tape::reset();
        let (xk, yk) = churn(n);
        assert_eq!((tape::len(), tape::capacity()), (len1, cap1));
        assert_eq!((xk.id(), yk.id() as usize), (1, len1));
        assert_eq!(tape::backward(&[(yk, 1.0)]).of(xk).to_bits(), g1.of(x1).to_bits());
    }
    println!("NUM tape reset: {len1} nodes written 31 times over into the same {cap1}-node memory ({} kB), slopes equal bit for bit every round", cap1 * tape::NODE_BYTES / 1024);
    tape::release();
    assert_eq!(tape::capacity(), 0);
    // room made ahead of time
    tape::reserve(1000);
    assert!(tape::capacity() >= 1000 && tape::len() == 0);
    tape::release();
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "tape::reset")]
fn an_old_var_used_after_a_reset_stops_a_debug_build() {
    tape::reset();
    let x = Var::input(1.0);
    tape::reset();
    let _ = x * 2.0;
}

#[test]
#[cfg(not(debug_assertions))]
fn an_old_var_used_after_a_reset_is_counted_in_a_release_build() {
    tape::reset();
    let x = Var::input(1.0);
    tape::reset();
    let y = Var::input(5.0);
    let z = x * y;
    assert_eq!(tape::stale(), 1);
    assert_eq!(z.val(), 5.0);
    let adj = tape::backward(&[(z, 1.0)]);
    assert_eq!(adj.of(y), 1.0);
    tape::reset();
    assert_eq!(tape::stale(), 0);
}

#[test]
fn one_sweep_from_several_outputs() {
    tape::reset();
    let (xv, yv) = (0.7, -1.3);
    let (x, y) = (Var::input(xv), Var::input(yv));
    let a = x * y;
    let b = a.sin() + x;
    let c = a * a - y;
    let adj = tape::backward(&[(b, 2.0), (c, -3.0)]);
    // by hand: the slope of 2b - 3c toward a, then on to x and y
    let av = a.val();
    let da = 2.0 * av.cos() - 6.0 * av;
    assert!(close(adj.of(a), da));
    assert!(close(adj.of(x), da * yv + 2.0));
    assert!(close(adj.of(y), da * xv + 3.0));
    assert_eq!((adj.of(b), adj.of(c), adj.of(Var::cst(5.0))), (2.0, -3.0, 0.0));
    assert_eq!(adj.of_all(&[b, c]), vec![2.0, -3.0]);
    // a sweep leaves the tape as it was: sweep again for one output, or name an output twice
    let n = tape::len();
    let only_b = tape::backward(&[(b, 1.0)]);
    assert!(close(only_b.of(x), av.cos() * yv + 1.0));
    assert_eq!(only_b.of(c), 0.0);
    let twice = tape::backward(&[(b, 1.0), (b, 1.0)]);
    assert!(close(twice.of(x), 2.0 * only_b.of(x)));
    assert_eq!(tape::len(), n);
    // a Var made after a sweep is not part of it; no outputs or a constant output: all slopes zero
    let late = x * 3.0;
    assert_eq!(only_b.of(late), 0.0);
    // nodes written above an output do not disturb a sweep from it
    assert_eq!(tape::backward(&[(b, 1.0)]).of(x).to_bits(), only_b.of(x).to_bits());
    assert_eq!(tape::backward(&[(b, 1.0), (late, 1.0)]).of(x), only_b.of(x) + 3.0);
    assert_eq!(tape::backward(&[]).of(x), 0.0);
    assert_eq!(tape::backward(&[(Var::cst(1.0), 1.0)]).of(x), 0.0);
    assert_eq!(tape::stale(), 0);
}

#[test]
fn every_operator_path_of_var_and_dual_against_the_slope_by_hand() {
    let mut worst = 0.0f64;
    let mut cases = 0;

    // one-operand functions: (name, on Var, on Dual, the slope written out by hand)
    type One = (&'static str, fn(Var) -> Var, fn(Dual<1>) -> Dual<1>, fn(f64) -> f64);
    let ones: [One; 17] = [
        ("neg", |a| -a, |a| -a, |_| -1.0),
        ("sqrt", |a| a.sqrt(), |a| a.sqrt(), |x| 0.5 / x.sqrt()),
        ("sin", |a| a.sin(), |a| a.sin(), |x| x.cos()),
        ("cos", |a| a.cos(), |a| a.cos(), |x| -x.sin()),
        ("exp", |a| a.exp(), |a| a.exp(), |x| x.exp()),
        ("ln", |a| a.ln(), |a| a.ln(), |x| 1.0 / x),
        ("tanh", |a| a.tanh(), |a| a.tanh(), |x| 1.0 - x.tanh() * x.tanh()),
        ("abs", |a| (a - 0.5).abs(), |a| (a - 0.5).abs(), |x| if x > 0.5 { 1.0 } else { -1.0 }),
        ("powi 3", |a| a.powi(3), |a| a.powi(3), |x| 3.0 * x * x),
        ("powi -2", |a| a.powi(-2), |a| a.powi(-2), |x| -2.0 / (x * x * x)),
        ("powi 1", |a| a.powi(1), |a| a.powi(1), |_| 1.0),
        ("powi 0", |a| a.powi(0), |a| a.powi(0), |_| 0.0),
        ("recip", |a| a.recip(), |a| a.recip(), |x| -1.0 / (x * x)),
        ("sq", |a| a.sq(), |a| a.sq(), |x| 2.0 * x),
        ("tan", |a| a.tan(), |a| a.tan(), |x| 1.0 / (x.cos() * x.cos())),
        ("asin", |a| a.asin(), |a| a.asin(), |x| 1.0 / (1.0 - x * x).sqrt()),
        ("acos", |a| a.acos(), |a| a.acos(), |x| -1.0 / (1.0 - x * x).sqrt()),
    ];
    for (name, fv, fd, slope) in ones {
        for x0 in [0.37, 0.9] {
            tape::reset();
            let x = Var::input(x0);
            let y = fv(x);
            let gv = tape::backward(&[(y, 1.0)]).of(x);
            let d = fd(Dual::input(x0, 0));
            assert_eq!(y.val().to_bits(), d.v.to_bits(), "{name}: Var and Dual values differ at {x0}");
            assert!(close(gv, slope(x0)) && close(d.d[0], slope(x0)), "{name} at {x0}: Var {gv}, Dual {}, by hand {}", d.d[0], slope(x0));
            // of a constant: a constant, and nothing on the tape
            let n = tape::len();
            assert!(fv(Var::cst(x0)).is_cst() && tape::len() == n, "{name} of a constant wrote on the tape");
            worst = worst.max(rel(gv, slope(x0))).max(rel(d.d[0], slope(x0)));
            cases += 1;
        }
    }

    // two-operand functions: (name, on Var, on Dual, the slopes toward a and toward b by hand)
    type Two = (&'static str, fn(Var, Var) -> Var, fn(Dual<2>, Dual<2>) -> Dual<2>, fn(f64, f64) -> (f64, f64));
    let twos: [Two; 5] = [
        ("+", |a, b| a + b, |a, b| a + b, |_, _| (1.0, 1.0)),
        ("-", |a, b| a - b, |a, b| a - b, |_, _| (1.0, -1.0)),
        ("*", |a, b| a * b, |a, b| a * b, |a, b| (b, a)),
        ("/", |a, b| a / b, |a, b| a / b, |a, b| (1.0 / b, -a / (b * b))),
        ("atan2", |a, b| a.atan2(b), |a, b| a.atan2(b), |a, b| (b / (a * a + b * b), -a / (a * a + b * b))),
    ];
    let (xv, yv) = (1.3, -0.6);
    for (name, fv, fd, slopes) in twos {
        // both live, the same Var twice, and a constant on either side (0 and 1 take the free paths)
        for pattern in 0..10 {
            let c = [0.0, 1.0, -2.5, 0.75][pattern % 4];
            tape::reset();
            let (x, y) = (Var::input(xv), Var::input(yv));
            let (dx, dy) = (Dual::<2>::input(xv, 0), Dual::<2>::input(yv, 1));
            let (rv, rd, by_hand) = match pattern {
                0 => (fv(x, y), fd(dx, dy), slopes(xv, yv)),
                1 => (fv(x, x), fd(dx, dx), (slopes(xv, xv).0 + slopes(xv, xv).1, 0.0)),
                2..=5 => (fv(x, Var::cst(c)), fd(dx, Dual::cst(c)), (slopes(xv, c).0, 0.0)),
                _ => (fv(Var::cst(c), y), fd(Dual::cst(c), dy), (0.0, slopes(c, yv).1)),
            };
            if !rv.val().is_finite() {
                continue; // a division by the constant 0
            }
            let adj = tape::backward(&[(rv, 1.0)]);
            assert_eq!(rv.val().to_bits(), rd.v.to_bits(), "{name}, pattern {pattern}: Var and Dual values differ");
            for (got_v, got_d, want) in [(adj.of(x), rd.d[0], by_hand.0), (adj.of(y), rd.d[1], by_hand.1)] {
                assert!(close(got_v, want) && close(got_d, want), "{name}, pattern {pattern}: Var {got_v}, Dual {got_d}, by hand {want}");
                worst = worst.max(rel(got_v, want)).max(rel(got_d, want));
            }
            cases += 1;
        }
    }
    assert_eq!(tape::stale(), 0);
    println!("NUM every operator and function of Var and Dual against its slope by hand: {cases} cases (live and constant operands on either side), worst {worst:.1e} relative");
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "asked of a table")]
fn an_entry_outside_a_table_stops_a_debug_build() {
    let m = MatD::<f64>::new(2, 2);
    let _ = m.get(0, 5);
}

#[test]
#[cfg(not(debug_assertions))]
fn outside_a_table_a_release_build_carries_on() {
    let mut m = MatD::<f64>::ident(2);
    assert_eq!((m.get(0, 5), m.get(7, 0)), (0.0, 0.0));
    m.set(9, 9, 3.0);
    m.add_at(0, 2, 1.0);
    assert_eq!(m, MatD::ident(2));
    assert!(m.row(4).is_empty() && m.row_mut(2).is_empty());
    assert_eq!(m.mul_vec(&[2.0]), vec![2.0, 0.0]);
    assert_eq!(m.mul_vec(&[2.0, 3.0, 4.0]), vec![2.0, 3.0]);
    assert_eq!(Vec3::new(1.0, 2.0, 3.0)[9], 3.0);
}

#[test]
fn each_thread_has_its_own_tape() {
    tape::reset();
    let x = Var::input(2.0);
    let n = tape::len();
    let other = std::thread::spawn(|| {
        let (v, g) = ad::gradient(&[3.0], |p| p[0] * p[0]);
        (v, g[0], tape::len())
    });
    assert_eq!(other.join().unwrap(), (9.0, 6.0, 2));
    assert_eq!(tape::len(), n);
    assert_eq!(tape::backward(&[(x * x, 1.0)]).of(x), 4.0);
}

/// A body turning for 3000 small steps: each step multiplies its orientation by a small turn that depends
/// on the three inputs and on time
fn spin_chain<S: Scalar>(p: &[S]) -> S {
    let mut q = Quat::<S>::ident();
    for k in 0..3000 {
        let t = k as f64 * 0.01;
        let w = Vec3::new(p[0] * t.sin() + p[1], p[1] * (t * 1.7).cos() - p[2] * 0.5, p[2] + p[0] * p[1] * 0.3);
        q = q * Quat::exp(w.scale(0.01));
    }
    let v = q.rotate(Vec3::cst([0.3, -0.8, 0.5]));
    v.x + v.y * 2.0 - v.z * 0.5 + q.w
}

#[test]
fn a_3000_step_chain_of_quaternion_products_on_the_tape_matches_dual() {
    let p = [0.7, -0.4, 1.1];
    let t0 = Instant::now();
    let (vv, gv) = ad::gradient(&p, |x| spin_chain(x));
    let tape_ms = t0.elapsed().as_secs_f64() * 1e3;
    let nodes = tape::len();
    assert_eq!(tape::stale(), 0);
    // once more, now that the tape has its memory: the cost that repeats
    let t0 = Instant::now();
    let (vv2, gv2) = ad::gradient(&p, |x| spin_chain(x));
    let warm_ms = t0.elapsed().as_secs_f64() * 1e3;
    assert_eq!((vv2.to_bits(), tape::len()), (vv.to_bits(), nodes));
    assert_eq!(gv2, gv);
    let t1 = Instant::now();
    let (vd, gd) = ad::gradient_dual(&p, |x| spin_chain(&x[..]));
    let dual_ms = t1.elapsed().as_secs_f64() * 1e3;
    let t2 = Instant::now();
    let plain = spin_chain(&p[..]);
    let plain_ms = t2.elapsed().as_secs_f64() * 1e3;
    assert_eq!(plain.to_bits(), vv.to_bits());
    assert_eq!(plain.to_bits(), vd.to_bits());
    let (mut worst, mut worst_fd) = (0.0f64, 0.0f64);
    for i in 0..3 {
        // a smaller step than usual: over 30 simulated seconds the function wiggles fast
        let h = 1e-4;
        let at = |k: f64| {
            let mut y = p;
            y[i] += k * h;
            spin_chain(&y[..])
        };
        let gf = (-at(2.0) + 8.0 * at(1.0) - 8.0 * at(-1.0) + at(-2.0)) / (12.0 * h);
        worst = worst.max(rel(gv[i], gd[i]));
        worst_fd = worst_fd.max(rel(gv[i], gf));
    }
    println!("NUM 3000 quaternion products on the tape: {nodes} nodes ({:.1} MB); slopes {gv:.6?} against Dual {gd:.6?}: {worst:.1e} relative, against central differences {worst_fd:.1e}; tape (forward and sweep) {tape_ms:.2} ms the first time, {warm_ms:.2} ms once the tape has its memory ({:.1} ns per node), Dual<3> {dual_ms:.2} ms, plain f64 {plain_ms:.2} ms", (nodes * tape::NODE_BYTES) as f64 / 1e6, warm_ms * 1e6 / nodes as f64);
    assert!(worst < 1e-9, "tape and Dual slopes differ by {worst:e} relative after 3000 products");
    assert!(worst_fd < 1e-6, "tape slopes differ from central differences by {worst_fd:e} relative");
}

// ---------------------------------------------------------------- scalars, vectors, matrices

#[test]
fn slopes_that_do_not_exist_are_zero_not_nan() {
    // sqrt at 0, abs at 0, atan2(0, 0), and what is built on them: the length and direction of a zero vector,
    // exp at zero angle, log of no turn
    let d0 = Dual::<1>::input(0.0, 0);
    assert_eq!((d0.sqrt().d, d0.abs().d, d0.atan2(d0).d), ([0.0], [0.0], [0.0]));
    fn f<S: Scalar>(x: &[S]) -> S {
        let v = Vec3::new(x[0], x[1], x[2]);
        v.len() + v.unit().x + x[0].abs() + x[1].sqrt() + x[2].atan2(x[0]) + Quat::exp(v).w + Quat::exp(v).log().len()
    }
    let (value, g) = ad::gradient(&[0.0; 3], |x| f(x));
    let (value_d, gd) = ad::gradient_dual(&[0.0; 3], |x| f(&x[..]));
    assert_eq!((value, value_d), (1.0, 1.0));
    assert_eq!(g, vec![0.0; 3]);
    assert_eq!(gd, [0.0; 3]);
    // just beside zero everything is finite and right
    let (_, g) = ad::gradient(&[1e-200, 0.0, 0.0], |x| Vec3::new(x[0], x[1], x[2]).len_soft(1e-3));
    assert!(g.iter().all(|s| s.is_finite()));
    let (_, g) = ad::gradient(&[3e-7, -4e-7, 0.0], |x| Vec3::new(x[0], x[1], x[2]).len());
    assert!(close(g[0], 0.6) && close(g[1], -0.8) && g[2] == 0.0);
}

fn scalar_laws<S: Scalar>(mk: impl Fn(f64) -> S) {
    let (a, b) = (mk(2.0), mk(3.0));
    // comparisons go by value, against a scalar and against a plain number
    assert!(a < b && b > a && a <= a && a >= a && a != b && a == mk(2.0));
    assert!(a < 2.5 && a > 1.5 && a == 2.0 && a != 2.1 && a <= 2.0);
    assert_eq!((a.min(b).val(), a.max(b).val()), (2.0, 3.0));
    assert_eq!((S::default().val(), S::zero().val(), S::one().val()), (0.0, 0.0, 1.0));
    assert!(S::zero().is_zero() && S::default().is_zero() && !S::one().is_zero());
    // the four operators and negation, with a scalar and with a plain number on the right; the += family
    assert_eq!([(a + b).val(), (a - b).val(), (a * b).val(), (a / b).val(), (-a).val()], [5.0, -1.0, 6.0, 2.0 / 3.0, -2.0]);
    assert_eq!([(a + 3.0).val(), (a - 3.0).val(), (a * 3.0).val(), (a / 3.0).val()], [5.0, -1.0, 6.0, 2.0 / 3.0]);
    let mut c = a;
    c += b;
    c -= 1.0;
    c *= a;
    c /= 4.0;
    c *= 1.5;
    c += 0.25;
    c -= a;
    c /= b;
    assert_eq!(c.val(), 1.25 / 3.0);
    assert_eq!([a, b, a].into_iter().sum::<S>().val(), 7.0);
    // the functions give exactly what f64 gives
    let x = mk(0.4);
    let h: f64 = 0.4;
    let pairs = [
        (x.sqrt().val(), h.sqrt()),
        (x.sin().val(), h.sin()),
        (x.cos().val(), h.cos()),
        (x.exp().val(), h.exp()),
        (x.ln().val(), h.ln()),
        (x.tanh().val(), h.tanh()),
        ((-x).abs().val(), h),
        (x.atan2(a).val(), h.atan2(2.0)),
        (x.powi(3).val(), h.powi(3)),
        (x.powi(-2).val(), h.powi(-2)),
        (x.powi(0).val(), 1.0),
        (x.sq().val(), h * h),
        (x.recip().val(), 1.0 / h),
        (x.tan().val(), h.sin() / h.cos()),
        (x.sin_cos().0.val(), h.sin()),
        (x.sin_cos().1.val(), h.cos()),
        (x.clamp_val(0.5, 1.0).val(), 0.5),
        (x.clamp_val(0.0, 0.3).val(), 0.3),
        (x.clamp_val(0.0, 1.0).val(), h),
        (x.clamp_val(1.0, 0.0).val(), 1.0),
    ];
    for (k, (got, want)) in pairs.into_iter().enumerate() {
        assert_eq!(got, want, "function number {k}");
    }
    assert!((x.asin().val() - h.asin()).abs() < 1e-15 && (x.acos().val() - h.acos()).abs() < 1e-15);
    assert!(x.finite() && !(x / S::zero()).finite());
}

#[test]
fn every_kind_of_scalar_behaves_the_same() {
    scalar_laws::<f64>(|x| x);
    scalar_laws::<Dual<2>>(|x| Dual::input(x, 0));
    scalar_laws::<Dual<2>>(Dual::cst);
    tape::reset();
    scalar_laws::<Var>(Var::input);
    scalar_laws::<Var>(Var::cst);
    assert_eq!(tape::stale(), 0);
    // a plain number on the left works for the concrete kinds: 2x + 1 - 6/x at x = 3 is 5, slope 2 + 6/9
    let d = Dual::<1>::input(3.0, 0);
    let e = 2.0 * d + 1.0 - 6.0 / d + (10.0 - d) * 0.0;
    assert!(e.v == 5.0 && close(e.d[0], 2.0 + 6.0 / 9.0));
    let (v, g) = ad::gradient(&[3.0], |x| 2.0 * x[0] + 1.0 - 6.0 / x[0] + (10.0 - x[0]) * 0.0);
    assert!(v == 5.0 && close(g[0], 2.0 + 6.0 / 9.0));
    // a Dual input out of range is a constant, not a stop
    assert_eq!(Dual::<2>::input(1.0, 7).d, [0.0, 0.0]);
}

#[test]
fn vec3_and_mat3_basics() {
    let mut r = Rng::new(16);
    let mut worst = 0.0f64;
    let ident = Mat3::<f64>::ident();
    for _ in 0..200 {
        let (a, b) = (v64(rv(&mut r, 2.0)), v64(rv(&mut r, 2.0)));
        let m = Mat3::<f64>::cst([rv(&mut r, 1.0), rv(&mut r, 1.0), rv(&mut r, 1.0)]) + ident.scale(4.0);
        let n = Mat3::<f64>::cst([rv(&mut r, 1.0), rv(&mut r, 1.0), rv(&mut r, 1.0)]);
        let inv = m.inverse().unwrap();
        let errs = [
            mmax((m * inv).val(), ident.val()),
            mmax((inv * m).val(), ident.val()),
            vmax((a.skew() * b).val(), a.cross(b).val()),
            vmax((a.outer(b) * b).val(), (a * b.dot(b)).val()),
            vmax(m.tmul_vec(a).val(), (m.transpose() * a).val()),
            vmax(((m * n) * a).val(), (m * (n * a)).val()),
            ((m * n).det() - m.det() * n.det()).abs(),
            (m.transpose().det() - m.det()).abs(),
            ((m + n).trace() - m.trace() - n.trace()).abs(),
            mmax((m - m).val(), Mat3::<f64>::zero().val()),
            mmax((-(m * 2.0)).val(), m.scale(-2.0).val()),
            vmax(Mat3::from_rows(a, b, a.cross(b)).row(1).val(), b.val()),
            vmax(Mat3::from_cols(a, b, a.cross(b)).col(2).val(), a.cross(b).val()),
            mmax(Mat3::from_rows(a, b, a).transpose().val(), Mat3::from_cols(a, b, a).val()),
            vmax((Mat3::diag(a) * b).val(), a.mul_each(b).val()),
            (a.len_soft(0.0) - a.len()).abs(),
            vmax(a.lerp(b, 0.25).val(), (a.scale(0.75) + b.scale(0.25)).val()),
            (a.unit().len() - 1.0).abs(),
            vmax([a[0], a[1], a[2]], [a.get(0), a.get(1), a.get(2)]),
        ];
        worst = errs.iter().fold(worst, |w, e| w.max(*e));
    }
    println!("NUM Vec3/Mat3 identities (inverse, skew, outer, transpose, det, trace...): worst error {worst:.2e} over 200 random cases");
    assert!(worst < 1e-12, "a vector or matrix identity is off by {worst:e}");

    // a zero vector has no direction: unit gives zero, not NaN
    assert_eq!(Vec3::<f64>::zero().unit().val(), [0.0; 3]);
    assert_eq!([Vec3::<f64>::axis(0).val(), Vec3::<f64>::axis(1).val(), Vec3::<f64>::axis(2).val()], [geom::X, geom::Y, geom::Z]);
    let mut v = v64([1.0, 2.0, 3.0]);
    v[1] = 5.0;
    v += v64([1.0; 3]);
    v -= v64([0.5; 3]);
    v *= 2.0;
    assert_eq!(v.val(), [3.0, 11.0, 7.0]);
    assert_eq!([v, v].into_iter().sum::<Vec3<f64>>().val(), [6.0, 22.0, 14.0]);
    assert_eq!(Vec3::<f64>::default().val(), [0.0; 3]);
    assert_eq!(Quat::<f64>::default().val(), geom::IDENT);
    assert_eq!(Mat3::<f64>::default().val(), [[0.0; 3]; 3]);
    // a flat matrix has no inverse, and says so instead of stopping
    let flat = Mat3::from_rows(v64([1.0, 2.0, 3.0]), v64([2.0, 4.0, 6.0]), v64([0.0, 1.0, 0.0]));
    assert!(flat.inverse().unwrap_err().contains("cannot be inverted"));
    assert!(Mat3::<f64>::zero().inverse().is_err());
    assert!(Mat3::<Var>::zero().inverse().is_err());
    assert!(Mat3::<f64>::cst([[f64::NAN; 3]; 3]).inverse().is_err());
}

// ---------------------------------------------------------------- a body-shaped matrix, and speed

/// A symmetric positive definite matrix with the zero pattern of a body's mass matrix: a root block and
/// `limbs` blocks of `len` unknowns each, where unknowns of two different limbs never meet. Also says which
/// entries are filled.
fn limb_matrix(r: &mut Rng, root: usize, limbs: usize, len: usize) -> (MatD<f64>, Vec<Vec<bool>>) {
    let n = root + limbs * len;
    let mut a = MatD::<f64>::new(n, n);
    let mut filled = vec![vec![false; n]; n];
    for b in 0..limbs {
        let rows: Vec<usize> = (0..root).chain(root + b * len..root + (b + 1) * len).collect();
        let g: Vec<Vec<f64>> = rows.iter().map(|_| (0..rows.len()).map(|_| r.range(-1.0, 1.0)).collect()).collect();
        for (p, &i) in rows.iter().enumerate() {
            for (q, &j) in rows.iter().enumerate() {
                let dot: f64 = (0..rows.len()).map(|k| g[p][k] * g[q][k]).sum();
                a.add_at(i, j, dot);
                filled[i][j] = true;
            }
        }
    }
    for i in 0..n {
        a.add_at(i, i, 0.1);
    }
    (a, filled)
}

#[test]
fn the_solve_keeps_the_zeros_between_limbs() {
    let mut r = Rng::new(21);
    // 54 unknowns, as the 21-link body has: 6 for the root and four limbs of 12
    let (a, filled) = limb_matrix(&mut r, 6, 4, 12);
    let n = a.rows();
    assert_eq!((n, a.sym_gap()), (54, 0.0));
    let b: Vec<f64> = (0..n).map(|_| r.range(-1.0, 1.0)).collect();
    let x = solve_spd(&a, &b).unwrap();
    let ax = a.mul_vec(&x);
    let res = (0..n).map(|i| (ax[i] - b[i]).abs()).fold(0.0, f64::max);
    assert!(res < 1e-9, "residual {res:e}");

    // on the tape: `pattern` says which entries are inputs; the others are constant zeros
    let nodes_and_answer = |pattern: &dyn Fn(usize, usize) -> bool| -> (usize, Vec<f64>) {
        tape::reset();
        let mut m = MatD::<Var>::new(n, n);
        for i in 0..n {
            for j in 0..=i {
                if pattern(i, j) {
                    let v = Var::input(a.get(i, j));
                    m.set(i, j, v);
                    m.set(j, i, v);
                }
            }
        }
        let rhs: Vec<Var> = b.iter().map(|&v| Var::input(v)).collect();
        let before = tape::len();
        let x = solve_spd(&m, &rhs).unwrap();
        (tape::len() - before, x.iter().map(|v| v.val()).collect())
    };
    let (thin, x_thin) = nodes_and_answer(&|i, j| filled[i][j]);
    let (dense, x_dense) = nodes_and_answer(&|_, _| true);
    assert_eq!(x_thin, x);
    assert_eq!(x_dense, x);
    println!("NUM a 54x54 solve on the tape: {dense} nodes when every entry is live, {thin} nodes with the zero pattern of a body with four limbs ({:.1} times fewer, {:.2} MB instead of {:.2} MB)", dense as f64 / thin as f64, (thin * tape::NODE_BYTES) as f64 / 1e6, (dense * tape::NODE_BYTES) as f64 / 1e6);
    assert!(thin * 3 < dense, "the zero pattern should save most of the nodes: {thin} against {dense}");

    // slopes through a solve whose matrix is mostly constants: toward three entries and one right-hand side
    let picks = [(20usize, 3usize), (40, 40), (17, 9)];
    let weight = |i: usize| 1.0 + i as f64 * 0.1;
    tape::reset();
    let mut m = MatD::<Var>::cst(&a);
    let mut ins: Vec<Var> = picks
        .iter()
        .map(|&(i, j)| {
            let v = Var::input(a.get(i, j));
            m.set(i, j, v);
            m.set(j, i, v);
            v
        })
        .collect();
    let mut rhs: Vec<Var> = b.iter().map(|&v| Var::cst(v)).collect();
    rhs[5] = Var::input(b[5]);
    ins.push(rhs[5]);
    let out: Var = solve_spd(&m, &rhs).unwrap().iter().enumerate().map(|(i, v)| *v * weight(i)).sum();
    let adj = tape::backward(&[(out, 1.0)]);
    let plain = |y: &[f64]| -> f64 {
        let mut m = a.clone();
        for (k, &(i, j)) in picks.iter().enumerate() {
            m.set(i, j, y[k]);
            m.set(j, i, y[k]);
        }
        let mut rhs = b.clone();
        rhs[5] = y[3];
        solve_spd(&m, &rhs).unwrap().iter().enumerate().map(|(i, v)| v * weight(i)).sum()
    };
    let y0 = [a.get(20, 3), a.get(40, 40), a.get(17, 9), b[5]];
    assert_eq!(plain(&y0).to_bits(), out.val().to_bits());
    let mut worst = 0.0f64;
    for k in 0..4 {
        worst = worst.max(rel(adj.of(ins[k]), fd5(&plain, &y0, k)));
    }
    println!("NUM slopes through the thinned solve toward 3 matrix entries and 1 right-hand side: {worst:.1e} relative against central differences");
    assert!(worst < 1e-6);
    assert_eq!(tape::stale(), 0);
}

#[test]
fn speed_numbers() {
    // 1. what a tape node costs: 500,000 multiply-adds (two nodes each) on a tape that already has its memory
    let n = 500_000;
    tape::reset();
    churn(n);
    tape::reset();
    let t = Instant::now();
    let (x, y) = churn(n);
    let write_ns = t.elapsed().as_nanos() as f64;
    let nodes = tape::len();
    let t = Instant::now();
    let adj = tape::backward(&[(y, 1.0)]);
    let sweep_ns = t.elapsed().as_nanos() as f64;
    assert!(adj.of(x).is_finite());
    let t = Instant::now();
    let mut plain = 0.3f64;
    for _ in 0..n {
        plain = std::hint::black_box(plain * 0.3 + 0.5);
    }
    let plain_ns = t.elapsed().as_nanos() as f64;
    assert_eq!(plain.to_bits(), y.val().to_bits());
    println!("NUM tape speed: {:.1} ns to write a node, {:.1} ns to sweep one back ({nodes} nodes, {:.0} MB); the same loop in plain f64 takes {:.1} ns per multiply-add", write_ns / nodes as f64, sweep_ns / nodes as f64, (nodes * tape::NODE_BYTES) as f64 / 1e6, plain_ns / n as f64);
    drop(adj);
    tape::release();

    // 2. the solve at the size of the 21-link body (54 unknowns), in f64
    let mut r = Rng::new(22);
    let dense = random_spd(&mut r, 54);
    let (limbs, _) = limb_matrix(&mut r, 6, 4, 12);
    let b: Vec<f64> = (0..54).map(|_| r.range(-1.0, 1.0)).collect();
    let time_us = |a: &MatD<f64>| -> f64 {
        let reps = 2000;
        let t = Instant::now();
        let mut sum = 0.0;
        for _ in 0..reps {
            sum += solve_spd(std::hint::black_box(a), &b).unwrap()[0];
        }
        std::hint::black_box(sum);
        t.elapsed().as_secs_f64() * 1e6 / reps as f64
    };
    let (dense_us, limbs_us) = (time_us(&dense), time_us(&limbs));
    println!("NUM solve_spd 54x54 in f64 (work the matrix out, solve once): {dense_us:.1} us dense, {limbs_us:.1} us with the zero pattern of a body with four limbs");

    // 3. the same dense solve on the tape, sweep included
    let t = Instant::now();
    let reps = 20;
    let mut nodes = 0;
    for _ in 0..reps {
        tape::reset();
        let m = MatD::from_fn(54, 54, |i, j| if i >= j { Var::input(dense.get(i, j)) } else { Var::cst(0.0) });
        let m = MatD::from_fn(54, 54, |i, j| if i >= j { m.get(i, j) } else { m.get(j, i) });
        let rhs: Vec<Var> = b.iter().map(|&v| Var::input(v)).collect();
        let x = solve_spd(&m, &rhs).unwrap();
        let adj = tape::backward(&[(x[0], 1.0)]);
        std::hint::black_box(adj.of(rhs[0]));
        nodes = tape::len();
    }
    println!("NUM solve_spd 54x54 dense on the tape with one sweep back: {:.2} ms, {nodes} nodes", t.elapsed().as_secs_f64() * 1e3 / reps as f64);
    tape::release();
}
