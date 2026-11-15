#![cfg(feature = "body")]
//! What these tests prove about `body.rs` and `dynamics.rs`, on small hand-made trees (a pendulum, a double
//! pendulum, a free two-link body, a small branching tree), on a hand-made 21-link stand-in and, with the
//! feature `anat`, on `anat::humanoid`:
//! - shapes give the inertia of the closed forms; the model reads a body as DESIGN.md section 1 lays it out;
//! - `fk` follows the Pose convention of spec.rs and its velocities are the rates of its positions;
//! - `rnea(q, v, a) == crba(q) * a + rnea(q, v, 0)`; the mass matrix is symmetric and positive and
//!   `v H v / 2` is the kinetic energy; `forward` undoes `rnea`;
//! - `jt` matches differences of `fk`, and `rnea` with one outside force and nothing else is minus `jt`;
//! - momentum changes by exactly the outside force; a thrown body keeps its parabola and its spin while
//!   its joints are driven; with no gravity and no joint forces energy and both momenta stay;
//! - a pendulum swings with the period of the formula; a double pendulum keeps its energy;
//! - the same step gives the same numbers on `f64`, `Dual` and the tape, and the slopes agree;
//! - bad input never stops the program; how long a step takes and how many tape nodes it writes.
//!
//! The conservation tests step time with the classical fourth-order Runge-Kutta rule written here from
//! the velocity convention (`rk4`), because they are there to prove the EQUATIONS to one part in a million.
//! `integrate` (the simulator's one-evaluation step) is first order; what it keeps is measured and printed
//! next to each of them.
use ea_kata::ad::{Dual, Var, gradient, gradient_dual, tape};
use ea_kata::body::*;
use ea_kata::geom::{self, Q4, Rng, V3};
use ea_kata::linalg::{Ldlt, MatD, solve_spd};
use ea_kata::math::{Quat, Scalar, Vec3};
use ea_kata::spec::{BodySpec, Joint, Link, Pose, Shape, hinge_angle};
use std::f64::consts::PI;
use std::hint::black_box;
use std::time::Instant;

// ---------------------------------------------------------------- bodies

fn link(name: &str, parent: Option<usize>, joint: Joint, anchor: V3, end: V3, mass: f64, shape: Shape) -> Link {
    let com = match &shape {
        Shape::Capsule { a, b, .. } => geom::lerp(*a, *b, 0.5),
        Shape::Box { lo, hi } => geom::lerp(*lo, *hi, 0.5),
        Shape::Ball { c, .. } => *c,
    };
    Link {
        name: name.into(),
        parent,
        joint,
        anchor,
        end,
        point: anchor,
        mass,
        com,
        shape,
        twist: 1,
        limit: [[-3.0, 3.0]; 3],
        kp: 0.0,
        kd: 0.0,
        strength: 0.0,
        contacts: Vec::new(),
    }
}

fn body(name: &str, links: Vec<Link>) -> BodySpec {
    let mass = links.iter().map(|l| l.mass).sum();
    BodySpec { name: name.into(), links, stature: 1.8, mass }
}

fn cap(a: V3, b: V3, r: f64) -> Shape {
    Shape::Capsule { a, b, r }
}

/// A rod of 2 kg, one metre long, hanging from a hinge about x on a block
fn pendulum() -> BodySpec {
    body(
        "pendulum",
        vec![
            link("base", None, Joint::Free, [0.0, 2.0, 0.0], [0.0, 2.1, 0.0], 5.0, Shape::Box { lo: [-0.2, 1.9, -0.2], hi: [0.2, 2.1, 0.2] }),
            link("rod", Some(0), Joint::Hinge { axis: [1.0, 0.0, 0.0] }, [0.0, 2.0, 0.0], [0.0, 1.0, 0.0], 2.0, cap([0.0, 2.0, 0.0], [0.0, 1.0, 0.0], 0.05)),
        ],
    )
}

/// Two rods on a block; the second hinge is askew so the motion is not flat
fn double_pendulum() -> BodySpec {
    body(
        "double pendulum",
        vec![
            link("base", None, Joint::Free, [0.0, 2.0, 0.0], [0.0, 2.1, 0.0], 5.0, Shape::Box { lo: [-0.2, 1.9, -0.2], hi: [0.2, 2.1, 0.2] }),
            link("upper", Some(0), Joint::Hinge { axis: [1.0, 0.0, 0.0] }, [0.0, 2.0, 0.0], [0.0, 1.2, 0.0], 1.5, cap([0.0, 2.0, 0.0], [0.0, 1.2, 0.0], 0.04)),
            link("lower", Some(1), Joint::Hinge { axis: [0.6, 0.0, 0.8] }, [0.0, 1.2, 0.0], [0.1, 0.5, 0.05], 1.0, cap([0.0, 1.2, 0.0], [0.1, 0.5, 0.05], 0.03)),
        ],
    )
}

/// Two capsules joined by a ball joint, free in space
fn two_link() -> BodySpec {
    body(
        "two links",
        vec![
            link("a", None, Joint::Free, [0.0, 1.0, 0.0], [0.4, 1.0, 0.0], 3.0, cap([-0.2, 1.0, 0.0], [0.4, 1.1, 0.1], 0.08)),
            link("b", Some(0), Joint::Ball, [0.4, 1.0, 0.0], [0.4, 0.4, 0.2], 2.0, cap([0.4, 1.0, 0.0], [0.4, 0.4, 0.2], 0.05)),
        ],
    )
}

/// A hub with two arms, each with a tip: balls and hinges mixed, centres of mass off the bones
fn small_tree() -> BodySpec {
    let mut links = vec![
        link("hub", None, Joint::Free, [0.0, 1.0, 0.0], [0.0, 1.2, 0.0], 4.0, Shape::Box { lo: [-0.15, 0.9, -0.1], hi: [0.2, 1.15, 0.12] }),
        link("arm.a", Some(0), Joint::Ball, [0.2, 1.1, 0.0], [0.6, 1.1, 0.0], 1.2, cap([0.2, 1.1, 0.0], [0.6, 1.1, 0.0], 0.05)),
        link("arm.b", Some(0), Joint::Hinge { axis: geom::unit([0.2, 0.3, 0.9]) }, [-0.15, 1.0, 0.05], [-0.5, 0.8, 0.05], 1.0, cap([-0.15, 1.0, 0.05], [-0.5, 0.8, 0.05], 0.04)),
        link("tip.a", Some(1), Joint::Hinge { axis: [0.0, 0.0, 1.0] }, [0.6, 1.1, 0.0], [0.6, 0.8, 0.0], 0.5, Shape::Ball { c: [0.62, 0.9, 0.03], r: 0.06 }),
        link("tip.b", Some(2), Joint::Ball, [-0.5, 0.8, 0.05], [-0.5, 0.5, 0.2], 0.7, Shape::Box { lo: [-0.56, 0.5, 0.0], hi: [-0.46, 0.8, 0.2] }),
    ];
    links[1].com = [0.45, 1.13, 0.02];
    body("small tree", links)
}

/// A hand-made body with the 21 links of DESIGN.md section 1 (rough sizes), so that these tests run
/// without the feature `anat` too
fn stand_in() -> BodySpec {
    let mut links = vec![
        link("pelvis", None, Joint::Free, [0.0, 0.95, 0.0], [0.0, 1.05, 0.0], 9.0, cap([-0.08, 0.98, 0.0], [0.08, 0.98, 0.0], 0.10)),
        link("spine", Some(0), Joint::Ball, [0.0, 1.05, 0.0], [0.0, 1.25, 0.0], 10.0, cap([-0.06, 1.15, 0.0], [0.06, 1.15, 0.0], 0.11)),
        link("chest", Some(1), Joint::Ball, [0.0, 1.25, 0.0], [0.0, 1.50, 0.0], 14.0, cap([-0.08, 1.38, 0.0], [0.08, 1.38, 0.0], 0.13)),
        link("neck", Some(2), Joint::Ball, [0.0, 1.50, 0.0], [0.0, 1.58, 0.0], 1.0, cap([0.0, 1.50, 0.0], [0.0, 1.58, 0.0], 0.05)),
        link("head", Some(3), Joint::Ball, [0.0, 1.58, 0.0], [0.0, 1.78, 0.0], 4.5, Shape::Ball { c: [0.0, 1.68, 0.01], r: 0.10 }),
    ];
    for (tag, sx) in [(".L", 1.0), (".R", -1.0)] {
        let base = links.len();
        let (x0, x1) = (0.03 * sx, 0.18 * sx);
        let elbow = Joint::Hinge { axis: [-1.0, 0.0, 0.0] };
        links.push(link(&format!("clavicle{tag}"), Some(2), Joint::Ball, [x0, 1.45, 0.0], [x1, 1.45, 0.0], 1.0, cap([x0, 1.45, 0.0], [x1, 1.45, 0.0], 0.04)));
        links.push(link(&format!("upperarm{tag}"), Some(base), Joint::Ball, [x1, 1.45, 0.0], [x1, 1.15, 0.0], 2.0, cap([x1, 1.45, 0.0], [x1, 1.15, 0.0], 0.045)));
        links.push(link(&format!("forearm{tag}"), Some(base + 1), elbow, [x1, 1.15, 0.0], [x1, 0.89, 0.0], 1.2, cap([x1, 1.15, 0.0], [x1, 0.89, 0.0], 0.04)));
        links.push(link(&format!("hand{tag}"), Some(base + 2), Joint::Ball, [x1, 0.89, 0.0], [x1, 0.70, 0.0], 0.45, cap([x1, 0.89, 0.0], [x1, 0.70, 0.0], 0.035)));
    }
    for (tag, sx) in [(".L", 1.0), (".R", -1.0)] {
        let base = links.len();
        let x = 0.09 * sx;
        let knee = Joint::Hinge { axis: [1.0, 0.0, 0.0] };
        let toe = Joint::Hinge { axis: [-1.0, 0.0, 0.0] };
        links.push(link(&format!("thigh{tag}"), Some(0), Joint::Ball, [x, 0.95, 0.0], [x, 0.52, 0.0], 8.0, cap([x, 0.95, 0.0], [x, 0.52, 0.0], 0.07)));
        links.push(link(&format!("shin{tag}"), Some(base), knee, [x, 0.52, 0.0], [x, 0.09, 0.0], 3.4, cap([x, 0.52, 0.0], [x, 0.09, 0.0], 0.05)));
        links.push(link(&format!("foot{tag}"), Some(base + 1), Joint::Ball, [x, 0.09, 0.0], [x, 0.02, 0.13], 0.9, Shape::Box { lo: [x - 0.045, 0.0, -0.06], hi: [x + 0.045, 0.09, 0.13] }));
        links.push(link(&format!("toe{tag}"), Some(base + 2), toe, [x, 0.02, 0.13], [x, 0.02, 0.20], 0.15, Shape::Box { lo: [x - 0.045, 0.0, 0.13], hi: [x + 0.045, 0.04, 0.20] }));
    }
    body("stand-in", links)
}

/// The standard 21-link body: `anat::humanoid` when the feature is on, the stand-in otherwise
#[cfg(feature = "anat")]
fn standard() -> BodySpec {
    ea_kata::anat::humanoid(&ea_kata::anat::Anat::adult(1.75, 72.0, ea_kata::anat::Sex::Male))
}

#[cfg(not(feature = "anat"))]
fn standard() -> BodySpec {
    stand_in()
}

fn all_bodies() -> Vec<BodySpec> {
    let mut all = vec![pendulum(), double_pendulum(), two_link(), small_tree(), stand_in()];
    if cfg!(feature = "anat") {
        all.push(standard());
    }
    all
}

// ---------------------------------------------------------------- helpers

fn rand_vec(r: &mut Rng, s: f64) -> Vec3<f64> {
    Vec3::new(r.range(-s, s), r.range(-s, s), r.range(-s, s))
}

/// A state with every joint turned by up to `turn` radians and every velocity number up to `speed`
fn random_state(m: &Model<f64>, r: &mut Rng, turn: f64, speed: f64) -> State<f64> {
    let mut s = State::rest(m);
    s.root_pos = Vec3::new(r.range(-2.0, 2.0), r.range(0.5, 2.0), r.range(-2.0, 2.0));
    s.set_root_rot(Quat::exp(rand_vec(r, turn)));
    for i in 1..m.n() {
        s.rot[i] = match m.links[i].kind {
            JointKind::Hinge => Quat::axis(m.links[i].axis, r.range(-turn, turn)),
            _ => Quat::exp(rand_vec(r, turn)),
        };
    }
    for k in 0..m.nv {
        s.v[k] = r.range(-speed, speed);
    }
    s
}

/// The rate of change of `State::numbers()`, written out by hand from the velocity convention: the root
/// point moves at its world velocity, every turn `q` changes at `q * (rate, 0) / 2` with the rate in the
/// link's own frame, the velocities change at `acc`
fn rate(m: &Model<f64>, s: &State<f64>, acc: &[f64]) -> Vec<f64> {
    let spin = |q: Quat<f64>, w: Vec3<f64>| {
        let d = q * Quat::new(w.x, w.y, w.z, 0.0);
        [0.5 * d.x, 0.5 * d.y, 0.5 * d.z, 0.5 * d.w]
    };
    let mut out = vec![s.v[3], s.v[4], s.v[5]];
    out.extend(spin(s.root_rot, Vec3::new(s.v[0], s.v[1], s.v[2])));
    for i in 1..m.n() {
        let l = &m.links[i];
        let w = match l.kind {
            JointKind::Hinge => l.axis * s.v[l.first],
            _ => Vec3::new(s.v[l.first], s.v[l.first + 1], s.v[l.first + 2]),
        };
        out.extend(spin(s.rot[i], w));
    }
    out.extend_from_slice(acc);
    out
}

/// One step of the classical fourth-order Runge-Kutta rule on the flat state; `acc(state, time)` gives
/// the accelerations. Turns are brought back to unit length at the end of the step
fn rk4(m: &Model<f64>, s: &State<f64>, t: f64, h: f64, acc: &dyn Fn(&State<f64>, f64) -> Vec<f64>) -> State<f64> {
    let y0 = s.numbers();
    let f = |y: &[f64], t: f64| {
        let st = State::from_numbers(m, y).unwrap();
        rate(m, &st, &acc(&st, t))
    };
    let moved = |k: &[f64], c: f64| -> Vec<f64> { y0.iter().zip(k).map(|(y, k)| y + c * k).collect() };
    let k1 = f(&y0, t);
    let k2 = f(&moved(&k1, 0.5 * h), t + 0.5 * h);
    let k3 = f(&moved(&k2, 0.5 * h), t + 0.5 * h);
    let k4 = f(&moved(&k3, h), t + h);
    let y: Vec<f64> = (0..y0.len()).map(|i| y0[i] + h / 6.0 * (k1[i] + 2.0 * k2[i] + 2.0 * k3[i] + k4[i])).collect();
    let mut out = State::from_numbers(m, &y).unwrap();
    let q = out.root_rot.unit();
    out.set_root_rot(q);
    for q in out.rot.iter_mut().skip(1) {
        *q = q.unit();
    }
    out
}

/// The joints' accelerations when the root is held still, as if bolted to the world: the rows and columns
/// of the joints alone
fn held_acc(m: &Model<f64>, s: &State<f64>, tau: &[f64]) -> Vec<f64> {
    let h = crba(m, s);
    let bias = rnea(m, s, &[], &[]);
    let n = m.nv - 6;
    let sub = MatD::from_fn(n, n, |r, c| h.get(r + 6, c + 6));
    let rhs: Vec<f64> = (0..n).map(|k| tau[k + 6] - bias[k + 6]).collect();
    let mut acc = vec![0.0; 6];
    acc.extend(solve_spd(&sub, &rhs).unwrap());
    acc
}

/// The accelerations of a body whose joints are MADE to accelerate as `joints` says (its numbers from 6 on)
/// while nothing holds its root: the root's six numbers are what leaves no force on the root
fn driven_acc(m: &Model<f64>, s: &State<f64>, joints: &[f64]) -> Vec<f64> {
    let mut acc = vec![0.0; m.nv];
    acc[6..].copy_from_slice(&joints[6..]);
    let need = rnea(m, s, &acc, &[]);
    let h = crba(m, s);
    let block = MatD::from_fn(6, 6, |r, c| h.get(r, c));
    let rhs: Vec<f64> = need[..6].iter().map(|x| -x).collect();
    acc[..6].copy_from_slice(&solve_spd(&block, &rhs).unwrap());
    acc
}

/// (kinetic + potential energy, linear momentum, angular momentum about the centre of mass)
fn kept(m: &Model<f64>, s: &State<f64>) -> (f64, Vec3<f64>, Vec3<f64>) {
    let k = fk(m, s);
    let (ke, pe) = energy(m, &k);
    let (p, l) = momentum(m, &k);
    (ke + pe, p, l)
}

/// How far (energy, linear momentum, angular momentum) are from where they started, each relative to
/// its size at the start; the larger of this and `worst`
fn drift(first: &(f64, Vec3<f64>, Vec3<f64>), now: &(f64, Vec3<f64>, Vec3<f64>), worst: [f64; 3]) -> [f64; 3] {
    [
        worst[0].max((now.0 - first.0).abs() / first.0.abs()),
        worst[1].max((now.1 - first.1).len() / first.1.len()),
        worst[2].max((now.2 - first.2).len() / first.2.len()),
    ]
}

fn best_us(reps: usize, mut f: impl FnMut()) -> f64 {
    let mut best = f64::MAX;
    for _ in 0..7 {
        let t = Instant::now();
        for _ in 0..reps {
            f();
        }
        best = best.min(t.elapsed().as_secs_f64() * 1e6 / reps as f64);
    }
    best
}

// ---------------------------------------------------------------- the model

#[test]
fn shapes_give_the_inertia_of_the_closed_forms() {
    // a box and a ball: the textbook formulas
    let b = shape_inertia(&Shape::Box { lo: [0.1, 0.2, 0.3], hi: [0.3, 0.6, 0.9] }, 3.0);
    assert!((b[0][0] - 3.0 / 12.0 * (0.16 + 0.36)).abs() < 1e-14);
    assert!((b[1][1] - 3.0 / 12.0 * (0.04 + 0.36)).abs() < 1e-14);
    assert!((b[2][2] - 3.0 / 12.0 * (0.04 + 0.16)).abs() < 1e-14);
    assert!(b[0][1] == 0.0 && b[0][2] == 0.0 && b[1][2] == 0.0);
    let s = shape_inertia(&Shape::Ball { c: [1.0, 2.0, 3.0], r: 0.1 }, 4.5);
    assert!((s[0][0] - 0.4 * 4.5 * 0.01).abs() < 1e-15 && s[0][0] == s[1][1] && s[1][1] == s[2][2]);

    // a capsule against its own slices: a solid of revolution is a stack of thin discs along its line
    let (a, bb, r, mass) = ([0.1, 0.2, -0.1], [0.5, 0.9, 0.3], 0.12, 2.7);
    let l = geom::dist(a, bb);
    let (n, half) = (200_000, 0.5 * l + r);
    let (mut vol, mut along, mut across) = (0.0, 0.0, 0.0);
    for i in 0..n {
        let s = -half + (i as f64 + 0.5) * 2.0 * half / n as f64;
        let over = (s.abs() - 0.5 * l).max(0.0);
        let rho2 = r * r - over * over;
        vol += rho2;
        along += 0.5 * rho2 * rho2;
        across += rho2 * (0.25 * rho2 + s * s);
    }
    let (along, across) = (mass * along / vol, mass * across / vol);
    let c = shape_inertia(&cap(a, bb, r), mass);
    let e = geom::unit(geom::sub(bb, a));
    let side = geom::unit(geom::cross(e, [0.0, 0.0, 1.0]));
    let times = |v: V3| [geom::dot(c[0], v), geom::dot(c[1], v), geom::dot(c[2], v)];
    let (got_along, got_across) = (geom::dot(e, times(e)), geom::dot(side, times(side)));
    assert!((got_along - along).abs() < 1e-8 * along, "about its line: {got_along} against {along}");
    assert!((got_across - across).abs() < 1e-8 * across, "across its line: {got_across} against {across}");
    assert!(geom::dot(side, times(e)).abs() < 1e-15, "the capsule's own line is a main axis");
    for i in 0..3 {
        for j in 0..3 {
            assert_eq!(c[i][j], c[j][i]);
        }
    }
    // a capsule with no length is a ball; a shape with no thickness still has inertia every way
    let ball = shape_inertia(&cap([0.0; 3], [0.0; 3], 0.1), 2.0);
    assert!((ball[0][0] - 0.4 * 2.0 * 0.01).abs() < 1e-15 && ball[0][1] == 0.0);
    let thin = shape_inertia(&cap([0.0; 3], [0.0, 1.0, 0.0], 0.0), 2.0);
    assert!(thin[1][1] > 0.0 && thin[0][0] > 0.16);
    println!(
        "NUM shape inertia: box and ball equal the textbook formulas; capsule against 200000 disc slices: about its \
         line {:.1e}, across {:.1e} (relative)",
        (got_along - along).abs() / along,
        (got_across - across).abs() / across
    );
}

#[test]
fn the_model_reads_a_body() {
    let spec = standard();
    let m = Model::<f64>::new(&spec).unwrap();
    assert_eq!(m.n(), 21);
    assert_eq!(m.nv, 54);
    assert_eq!(m.nv, spec.dof());
    assert!((m.mass - spec.links.iter().map(|l| l.mass).sum::<f64>()).abs() < 1e-12);
    assert_eq!(m.gravity.val(), [0.0, -GRAVITY, 0.0]);
    let mut next = 0;
    for (i, (l, sl)) in m.links.iter().zip(&spec.links).enumerate() {
        assert_eq!(l.first, next);
        assert_eq!(l.dof, sl.joint.dof());
        next += l.dof;
        assert_eq!(l.name, sl.name);
        assert_eq!(l.parent, sl.parent);
        assert_eq!(m.find(&sl.name), Some(i));
        let want = match sl.joint {
            Joint::Free => JointKind::Free,
            Joint::Ball => JointKind::Ball,
            Joint::Hinge { .. } => JointKind::Hinge,
        };
        assert_eq!(l.kind, want);
        if let Some(p) = sl.parent {
            assert_eq!(l.offset.val(), geom::sub(sl.anchor, spec.links[p].anchor));
        }
        assert_eq!(l.com.val(), geom::sub(sl.com, sl.anchor));
        // the inertia about the joint is never less than the mass at the distance of its centre
        let d2 = l.com.len2();
        assert!(l.inertia.trace() > 2.0 * l.mass * d2, "link {}", l.name);
        assert_eq!(m.local(i, sl.end).val(), geom::sub(sl.end, sl.anchor));
    }
    // a box hanging half a metre under its joint, by hand: 3/12 (0.4² + 0.6²) + 3 * 0.5² about x
    let hang = body(
        "hang",
        vec![link("box", None, Joint::Free, [0.0, 1.0, 0.0], [0.0, 0.0, 0.0], 3.0, Shape::Box { lo: [-0.1, 0.3, -0.3], hi: [0.1, 0.7, 0.3] })],
    );
    let hm = Model::<f64>::new(&hang).unwrap();
    assert!((hm.links[0].inertia.m[0][0] - 0.88).abs() < 1e-12);
    assert!((hm.links[0].inertia.m[1][1] - 3.0 / 12.0 * (0.04 + 0.36)).abs() < 1e-12);

    // the same model for the tape: equal to one made from the spec, and a changed gravity goes with it
    assert!(m.cast::<Var>() == Model::<Var>::new(&spec).unwrap());
    let mut moon = m.clone();
    moon.gravity = Vec3::new(0.0, -1.62, 0.0);
    assert_eq!(moon.cast::<Dual<2>>().gravity.val(), [0.0, -1.62, 0.0]);
    assert!(moon.cast::<f64>() == moon);

    // what is wrong is said, with the link's name
    let mut bad = pendulum();
    bad.links[1].mass = f64::NAN;
    assert!(Model::<f64>::new(&bad).unwrap_err().contains("rod"));
    let mut bad = pendulum();
    bad.links[1].com[1] = f64::INFINITY;
    let msg = Model::<f64>::new(&bad).unwrap_err();
    assert!(msg.contains("rod") && msg.contains("real numbers"), "{msg}");
    let mut bad = pendulum();
    bad.links[1].parent = Some(1);
    assert!(Model::<f64>::new(&bad).is_err());
    assert!(Model::<f64>::new(&body("empty", Vec::new())).is_err());
}

// ---------------------------------------------------------------- where things are

/// Positions and orientations straight from the POSE paragraph of spec.rs, with geom only
fn plain_fk(spec: &BodySpec, pose: &Pose) -> (Vec<V3>, Vec<Q4>) {
    let (mut pos, mut rot): (Vec<V3>, Vec<Q4>) = (Vec::new(), Vec::new());
    for (i, l) in spec.links.iter().enumerate() {
        match l.parent {
            None => {
                pos.push(pose.root);
                rot.push(pose.rot[0]);
            }
            Some(p) => {
                pos.push(geom::add(pos[p], geom::qrot(rot[p], geom::sub(l.anchor, spec.links[p].anchor))));
                rot.push(geom::qmul(rot[p], pose.rot[i]));
            }
        }
    }
    (pos, rot)
}

fn random_pose(spec: &BodySpec, r: &mut Rng, turn: f64) -> Pose {
    let rot = spec
        .links
        .iter()
        .map(|l| match &l.joint {
            Joint::Hinge { axis } => geom::qaxis(*axis, r.range(-turn, turn)),
            _ => geom::qexp([r.range(-turn, turn), r.range(-turn, turn), r.range(-turn, turn)]),
        })
        .collect();
    Pose { root: [r.range(-3.0, 3.0), r.range(0.0, 2.0), r.range(-3.0, 3.0)], rot }
}

#[test]
fn fk_follows_the_pose_convention() {
    let mut rng = Rng::new(3);
    let mut worst = 0.0f64;
    for spec in all_bodies() {
        let m = Model::<f64>::new(&spec).unwrap();
        // at rest every joint is at its anchor and nothing is turned
        let rest = fk(&m, &State::rest(&m));
        for (i, l) in spec.links.iter().enumerate() {
            assert!(geom::dist(rest.pos[i].val(), l.anchor) < 1e-14, "{} {}", spec.name, l.name);
            assert_eq!(rest.rot[i].val(), geom::IDENT);
            assert!(geom::dist(rest.point(i, m.local(i, l.end)).val(), l.end) < 1e-14);
        }
        for _ in 0..20 {
            let pose = random_pose(&spec, &mut rng, 1.5);
            let s = State::<f64>::from_pose(&m, &pose);
            let k = fk(&m, &s);
            let (pos, rot) = plain_fk(&spec, &pose);
            for i in 0..m.n() {
                worst = worst.max(geom::dist(k.pos[i].val(), pos[i]));
                worst = worst.max(geom::qangle(k.rot[i].val(), rot[i]));
                let v = [0.3, -0.2, 0.5];
                worst = worst.max(geom::dist((k.mat[i] * Vec3::cst(v)).val(), geom::qrot(rot[i], v)));
                let back = k.local(i, k.point(i, Vec3::cst(v)));
                worst = worst.max(geom::dist(back.val(), v));
            }
            // a pose goes into a state and comes back the same
            let back = s.to_pose();
            assert_eq!(back.root, pose.root);
            for i in 0..m.n() {
                worst = worst.max(geom::qangle(back.rot[i], pose.rot[i]));
            }
        }
    }
    assert!(worst < 1e-12, "fk is off by {worst:e}");

    // a known turn: the rod of the pendulum hangs down; a quarter turn about +x takes up toward forward,
    // so down goes to backward and the rod's end lands one metre behind the hinge
    let m = Model::<f64>::new(&pendulum()).unwrap();
    let mut s = State::rest(&m);
    s.rot[1] = Quat::axis(Vec3::axis(0), 0.5 * PI);
    let end = fk(&m, &s).point(1, m.local(1, [0.0, 1.0, 0.0]));
    assert!(geom::dist(end.val(), [0.0, 2.0, -1.0]) < 1e-15, "{:?}", end.val());

    // the standard body: a quarter turn of the left upper arm about +z lifts the hanging arm out to the left
    let spec = standard();
    let m = Model::<f64>::new(&spec).unwrap();
    let (ua, fa) = (m.find("upperarm.L").unwrap(), m.find("forearm.L").unwrap());
    let mut s = State::rest(&m);
    s.rot[ua] = Quat::axis(Vec3::axis(2), 0.5 * PI);
    let k = fk(&m, &s);
    let d = geom::sub(spec.links[fa].anchor, spec.links[ua].anchor);
    let want = geom::add(spec.links[ua].anchor, [-d[1], d[0], d[2]]);
    assert!(geom::dist(k.pos[fa].val(), want) < 1e-14);
    assert!(k.pos[fa].x > spec.links[ua].anchor[0] + 0.15, "the elbow went out to the left (+x)");
    println!("NUM fk against the Pose rule of spec.rs worked out with geom, 20 random poses on each body: worst {worst:.1e}");
}

#[test]
fn a_pose_becomes_a_state_that_holds_the_rules() {
    let spec = small_tree();
    let m = Model::<f64>::new(&spec).unwrap();
    // a hinge keeps only its turn about its axis; turns are brought to unit length
    let mut pose = Pose::rest(&spec);
    let off = geom::qexp([0.3, -0.4, 0.5]);
    pose.rot[2] = off;
    pose.rot[1] = [0.0, 0.0, 2.0, 2.0];
    let s = State::<f64>::from_pose(&m, &pose);
    let axis = m.links[2].axis;
    assert!(s.rot[2].vec().cross(axis).len() < 1e-15, "the hinge's turn is about its axis only");
    assert!((s.rot[2].angle_about(axis) - hinge_angle(axis.val(), off)).abs() < 1e-14);
    assert!((s.rot[1].norm2() - 1.0).abs() < 1e-15);
    assert!(s.check(&m).is_ok());
    assert_eq!(s.rot[0], s.root_rot);
    assert!(s.v.iter().all(|&x| x == 0.0) && s.v.len() == m.nv);
    // from one hinge angle to another goes the short way round
    let (mut a, mut b) = (State::<f64>::rest(&m), State::<f64>::rest(&m));
    a.rot[3] = Quat::axis(m.links[3].axis, 3.0);
    b.rot[3] = Quat::axis(m.links[3].axis, -3.0);
    assert!((a.delta(&m, &b)[m.links[3].first] - (2.0 * PI - 6.0)).abs() < 1e-12);
    // a pose that is too short, or has numbers that are not real, counts as rest there
    let short = Pose { root: [f64::NAN, 0.0, 0.0], rot: vec![[f64::NAN, 0.0, 0.0, 1.0]] };
    let s = State::<f64>::from_pose(&m, &short);
    assert_eq!(s.to_pose(), Pose { root: [0.0; 3], rot: vec![geom::IDENT; m.n()] });
    // check says what is wrong
    let mut s = State::rest(&m);
    s.v.pop();
    assert!(s.check(&m).unwrap_err().contains("velocity"));
    let mut s = State::rest(&m);
    s.rot[3] = Quat::new(0.0, 0.0, 0.0, 2.0);
    assert!(s.check(&m).unwrap_err().contains("tip.a"));
    let mut s = State::rest(&m);
    s.root_pos.x = f64::NAN;
    assert!(s.check(&m).is_err());
}

#[test]
fn velocities_are_the_rates_of_the_positions() {
    let mut rng = Rng::new(17);
    let (mut worst_point, mut worst_turn, mut worst_round) = (0.0f64, 0.0f64, 0.0f64);
    for spec in all_bodies() {
        let m = Model::<f64>::new(&spec).unwrap();
        for _ in 0..5 {
            let s = random_state(&m, &mut rng, 1.0, 2.0);
            let k = fk(&m, &s);
            // move the pose on by the velocity for a moment each way and see where things went
            let eps = 1e-6;
            let fwd: Vec<f64> = s.v.iter().map(|v| v * eps).collect();
            let bwd: Vec<f64> = s.v.iter().map(|v| -v * eps).collect();
            let (ka, kb) = (fk(&m, &s.advance(&m, &bwd)), fk(&m, &s.advance(&m, &fwd)));
            for i in 0..m.n() {
                let local = rand_vec(&mut rng, 0.3);
                let moved = (kb.point(i, local) - ka.point(i, local)).scale(0.5 / eps);
                worst_point = worst_point.max((k.point_vel(i, local) - moved).len());
                let turned = (kb.rot[i] * ka.rot[i].conj()).log().scale(0.5 / eps);
                worst_turn = worst_turn.max((k.turn_world(i) - turned).len());
            }
            // the root's velocity in world terms, and every link's turn rate in its parent's frame
            let (lin, turn) = s.root_vel();
            assert!((k.point_vel(0, Vec3::zero()) - lin).len() < 1e-13);
            assert!((k.turn_world(0) - turn).len() < 1e-13);
            let mut t = s.clone();
            t.v = vec![0.0; m.nv];
            t.set_root_vel(lin, turn);
            for i in 0..m.n() {
                let rate = s.turn_rate(&m, i);
                if i > 0 {
                    // relative to the parent, in the parent's frame: the difference of the two world rates
                    let p = m.links[i].parent.unwrap();
                    let want = k.mat[p].tmul_vec(k.turn_world(i) - k.turn_world(p));
                    assert!((rate - want).len() < 1e-12);
                    t.set_turn_rate(&m, i, rate);
                }
            }
            for j in 0..m.nv {
                worst_round = worst_round.max((t.v[j] - s.v[j]).abs());
            }
            // advance and delta undo each other
            let d: Vec<f64> = (0..m.nv).map(|_| rng.range(-1.0, 1.0)).collect();
            let back = s.delta(&m, &s.advance(&m, &d));
            for j in 0..m.nv {
                worst_round = worst_round.max((back[j] - d[j]).abs());
            }
        }
    }
    assert!(worst_point < 1e-7 && worst_turn < 1e-7, "point {worst_point:e}, turn {worst_turn:e}");
    assert!(worst_round < 1e-12, "{worst_round:e}");
    println!(
        "NUM velocities against differences of fk (pose moved by v * 1e-6 each way): points {worst_point:.1e} m/s, \
         turn rates {worst_turn:.1e} rad/s; world/parent-frame velocity helpers and advance/delta round trips {worst_round:.1e}"
    );
}

// ---------------------------------------------------------------- forces and accelerations

#[test]
fn inverse_dynamics_agrees_with_the_mass_matrix() {
    let mut rng = Rng::new(11);
    let (mut worst_all, mut worst_std) = (0.0f64, 0.0f64);
    for spec in all_bodies() {
        let m = Model::<f64>::new(&spec).unwrap();
        let (mut worst, mut size) = (0.0f64, 0.0f64);
        for _ in 0..40 {
            let s = random_state(&m, &mut rng, 1.2, 3.0);
            let acc: Vec<f64> = (0..m.nv).map(|_| rng.range(-5.0, 5.0)).collect();
            let kin = fk(&m, &s);
            let ext: Vec<Ext<f64>> = (0..2)
                .map(|_| {
                    let l = (rng.next_u64() % m.n() as u64) as usize;
                    (l, kin.point(l, rand_vec(&mut rng, 0.3)), rand_vec(&mut rng, 80.0))
                })
                .collect();
            let full = rnea(&m, &s, &acc, &ext);
            let rest = rnea(&m, &s, &[], &ext);
            let ha = crba(&m, &s).mul_vec(&acc);
            for k in 0..m.nv {
                worst = worst.max((full[k] - (ha[k] + rest[k])).abs());
                size = size.max(full[k].abs());
            }
        }
        assert!(worst < 1e-8, "{}: rnea(q, v, a) and crba(q) a + rnea(q, v, 0) differ by {worst:e}", spec.name);
        worst_all = worst_all.max(worst);
        if m.n() == 21 {
            worst_std = worst_std.max(worst / size);
        }
    }
    println!(
        "NUM rnea(q, v, a) against crba(q) * a + rnea(q, v, 0), 40 random states per body with two outside forces: \
         worst difference {worst_all:.2e} (required < 1e-8); on the 21-link bodies {worst_std:.1e} of the largest joint force"
    );
}

#[test]
fn the_mass_matrix_is_symmetric_and_positive() {
    let mut rng = Rng::new(13);
    let (mut worst_ke, mut least_pivot) = (0.0f64, f64::MAX);
    for spec in all_bodies() {
        let m = Model::<f64>::new(&spec).unwrap();
        for _ in 0..20 {
            let s = random_state(&m, &mut rng, 1.5, 3.0);
            let h = crba(&m, &s);
            assert_eq!((h.rows(), h.cols()), (m.nv, m.nv));
            assert_eq!(h.sym_gap(), 0.0, "{}: the two halves differ", spec.name);
            let l = Ldlt::new(&h).unwrap_or_else(|e| panic!("{}: {e}", spec.name));
            assert!(l.pivots().iter().all(|&p| p > 0.0));
            least_pivot = l.pivots().iter().fold(least_pivot, |a, &p| a.min(p));
            // half of v H v is the kinetic energy that fk adds up link by link
            let hv = h.mul_vec(&s.v);
            let half = 0.5 * s.v.iter().zip(&hv).map(|(a, b)| a * b).sum::<f64>();
            let (ke, _) = energy(&m, &fk(&m, &s));
            assert!(ke > 0.0);
            worst_ke = worst_ke.max((half - ke).abs() / ke);
            // moving the root without turning anything is moving the whole mass
            for a in 0..3 {
                for b in 0..3 {
                    if a == b {
                        assert!((h.get(3 + a, 3 + b) - m.mass).abs() < 1e-12 * m.mass);
                    } else {
                        assert_eq!(h.get(3 + a, 3 + b), 0.0);
                    }
                }
            }
        }
    }
    assert!(worst_ke < 1e-12, "{worst_ke:e}");
    // links of separate limbs have nothing to do with each other: those entries are never written
    let m = Model::<f64>::new(&standard()).unwrap();
    let h = crba(&m, &random_state(&m, &mut rng, 1.5, 0.0));
    let zeros = (0..m.nv * m.nv).filter(|&k| h.get(k / m.nv, k % m.nv) == 0.0).count();
    let (arm, leg) = (m.find("hand.L").unwrap(), m.find("foot.R").unwrap());
    assert_eq!(h.get(m.links[arm].first, m.links[leg].first), 0.0);
    assert!(zeros > m.nv * m.nv / 3);
    // the lightest way to move: the smallest pivot, and whose it is
    let solved = Ldlt::new(&h).unwrap();
    let (row, pivot) = solved.pivots().iter().enumerate().fold((0, f64::MAX), |a, (k, &p)| if p < a.1 { (k, p) } else { a });
    let owner = m.links.iter().find(|l| row >= l.first && row < l.first + l.dof).unwrap();
    println!(
        "NUM mass matrix, 20 random poses per body: halves equal exactly, smallest pivot {least_pivot:.2e}, \
         v H v / 2 against the kinetic energy of fk {worst_ke:.1e} (relative); 21-link body: {zeros} of {} entries are \
         exact zeros; its smallest pivot is {pivot:.2e} kg·m² (number {} of \"{}\")",
        m.nv * m.nv,
        row - owner.first,
        owner.name
    );
}

#[test]
fn forward_undoes_inverse() {
    let mut rng = Rng::new(19);
    let mut worst = 0.0f64;
    for spec in all_bodies() {
        let m = Model::<f64>::new(&spec).unwrap();
        for _ in 0..10 {
            let s = random_state(&m, &mut rng, 1.2, 3.0);
            let acc: Vec<f64> = (0..m.nv).map(|_| rng.range(-5.0, 5.0)).collect();
            let kin = fk(&m, &s);
            let ext = [(m.n() - 1, kin.point(m.n() - 1, rand_vec(&mut rng, 0.2)), rand_vec(&mut rng, 50.0))];
            let tau = rnea(&m, &s, &acc, &ext);
            let back = forward(&m, &s, &tau, &ext).unwrap();
            // the form that takes a Kin gives the very same numbers
            assert_eq!(back, forward_kin(&m, &s, &kin, &tau, &ext).unwrap());
            assert_eq!(tau, rnea_kin(&m, &s, &kin, &acc, &ext));
            assert_eq!(crba(&m, &s), crba_kin(&m, &kin));
            for k in 0..m.nv {
                worst = worst.max((back[k] - acc[k]).abs());
            }
        }
    }
    assert!(worst < 1e-8, "{worst:e}");
    println!("NUM forward(rnea(a)) against a, 10 random states per body: worst {worst:.1e} rad/s² or m/s²");
}

#[test]
fn a_force_at_a_point_matches_differences_of_fk() {
    let mut rng = Rng::new(23);
    let (mut worst, mut worst_static) = (0.0f64, 0.0f64);
    for spec in all_bodies() {
        let mut m = Model::<f64>::new(&spec).unwrap();
        for _ in 0..6 {
            let s = random_state(&m, &mut rng, 1.2, 0.0);
            let kin = fk(&m, &s);
            let link = (rng.next_u64() % m.n() as u64) as usize;
            let local = rand_vec(&mut rng, 0.3);
            let (at, push) = (kin.point(link, local), rand_vec(&mut rng, 60.0));
            let tau = jt(&m, &kin, link, at, push);
            // work done on each joint number = force . (how the point moves when that number moves)
            let eps = 1e-6;
            for k in 0..m.nv {
                let mut d = vec![0.0; m.nv];
                d[k] = eps;
                let ahead = fk(&m, &s.advance(&m, &d)).point(link, local);
                d[k] = -eps;
                let behind = fk(&m, &s.advance(&m, &d)).point(link, local);
                let want = (ahead - behind).scale(0.5 / eps).dot(push);
                worst = worst.max((tau[k] - want).abs() / (1.0 + want.abs()));
            }
            // jt_add adds on top of what is there
            let mut twice = tau.clone();
            jt_add(&m, &kin, link, at, push, &mut twice);
            assert!(twice.iter().zip(&tau).all(|(a, b)| (a - 2.0 * b).abs() < 1e-12));
            // standing still in space with that one force from outside, the joints must give minus jt
            m.gravity = Vec3::zero();
            let hold = rnea(&m, &s, &[], &[(link, at, push)]);
            for k in 0..m.nv {
                worst_static = worst_static.max((hold[k] + tau[k]).abs());
            }
            m.gravity = Vec3::cst([0.0, -GRAVITY, 0.0]);
        }
    }
    assert!(worst < 1e-6, "jt against differences of fk: {worst:e}");
    assert!(worst_static < 1e-10, "{worst_static:e}");
    println!(
        "NUM jt against central differences of fk (every degree of freedom, 6 random poses per body): worst {worst:.1e} \
         (relative, required 1e-6); rnea with one outside force and nothing else against minus jt: {worst_static:.1e}"
    );
}

#[test]
fn momentum_changes_by_exactly_the_outside_force() {
    let mut rng = Rng::new(31);
    let mut worst = [0.0f64; 2];
    for spec in [two_link(), small_tree(), standard()] {
        let m = Model::<f64>::new(&spec).unwrap();
        let s = random_state(&m, &mut rng, 0.6, 2.0);
        let link = m.n() - 1;
        let (local, push) = (Vec3::new(0.02, -0.1, 0.03), Vec3::new(40.0, -25.0, 60.0));
        // joint forces are inside the body: they must not show in the momentum
        let tau: Vec<f64> = (0..m.nv).map(|k| if k < 6 { 0.0 } else { rng.range(-3.0, 3.0) }).collect();
        let acc = |s: &State<f64>, _t: f64| {
            let k = fk(&m, s);
            forward_kin(&m, s, &k, &tau, &[(link, k.point(link, local), push)]).unwrap()
        };
        // a moment before and a moment after (short, because a toe pushed with 80 N does not move evenly)
        let h = 1e-5;
        let (before, after, now) = (fk(&m, &rk4(&m, &s, 0.0, -h, &acc)), fk(&m, &rk4(&m, &s, 0.0, h, &acc)), fk(&m, &s));
        let ((pa, la), (pb, lb)) = (momentum(&m, &before), momentum(&m, &after));
        let (dp, dl) = ((pb - pa).scale(0.5 / h), (lb - la).scale(0.5 / h));
        let want_p = push + m.gravity * m.mass;
        let want_l = (now.point(link, local) - com(&m, &now)).cross(push);
        worst[0] = worst[0].max((dp - want_p).len() / want_p.len());
        worst[1] = worst[1].max((dl - want_l).len() / want_l.len());
    }
    assert!(worst[0] < 1e-6 && worst[1] < 1e-6, "{worst:?}");
    println!(
        "NUM rate of momentum against gravity plus one outside force, with joint forces on (two links, small tree, \
         21-link body): linear {:.1e}, angular about the centre of mass {:.1e} (relative)",
        worst[0], worst[1]
    );
}

// ---------------------------------------------------------------- motion in time

#[test]
fn a_thrown_body_keeps_its_parabola_and_its_spin_while_its_joints_are_driven() {
    // The standard body. Every joint is MADE to speed up and slow down, up to 15 rad/s² at its own pace
    // between 1 and 3 times a second, by whatever joint forces that takes; nothing holds the root, so the
    // root moves as the rest of the body makes it (a diver in the air)
    let spec = standard();
    let m = Model::<f64>::new(&spec).unwrap();
    let mut rng = Rng::new(5);
    let mut s = random_state(&m, &mut rng, 0.3, 1.0);
    s.root_pos = Vec3::new(0.0, 1.5, 0.0);
    s.set_root_vel(Vec3::new(1.5, 4.0, 2.0), Vec3::new(2.0, 1.0, -1.5));
    let pace: Vec<(f64, f64)> = (0..m.nv).map(|_| (rng.range(1.0, 3.0), rng.range(0.0, 2.0 * PI))).collect();
    let acc = |s: &State<f64>, t: f64| {
        let joints: Vec<f64> = pace.iter().map(|&(f, p)| 15.0 * (2.0 * PI * f * t + p).sin()).collect();
        driven_acc(&m, s, &joints)
    };
    // the joint forces this takes are real ones, and they are all inside the body
    let need = rnea(&m, &s, &acc(&s, 0.0), &[]);
    assert!(need[..6].iter().all(|x| x.abs() < 1e-9) && need[6..].iter().any(|x| x.abs() > 10.0));
    let [(off, spin, bent), (off_e, spin_e, _)] = throw(&m, &s, &acc);
    assert!(bent > 0.5, "the joints did move: {bent} rad");
    assert!(off < 1e-6, "the centre of mass left its parabola by {off:e} m");
    assert!(spin < 1e-6, "the angular momentum changed by {spin:e} of itself");
    assert!(off_e < 0.01 && spin_e < 0.02, "integrate: {off_e} m, {spin_e}");
    println!(
        "NUM thrown 21-link body, 1 s at 1 ms, gravity on, every joint made to move (up to {bent:.2} rad): centre of \
         mass off its parabola by {off:.1e} m, angular momentum about it changed by {spin:.1e} of itself (fourth-order \
         steps; required 1e-6). With integrate (semi-implicit Euler): {:.2} mm off, {spin_e:.1e}",
        off_e * 1e3
    );

    // The small tree, driven by joint FORCES: each joint has a muscle sized to what it really has to turn
    // (one over its entry on the diagonal of the inverse mass matrix), pushing up to 15 rad/s² at its own
    // pace and braking 4 rad/s² for every rad/s. The root's six forces are zero
    let spec = small_tree();
    let m = Model::<f64>::new(&spec).unwrap();
    let mut s = random_state(&m, &mut rng, 0.5, 1.0);
    s.set_root_vel(Vec3::new(-1.0, 3.0, 0.5), Vec3::new(1.0, 2.0, -1.0));
    let solved = Ldlt::new(&crba(&m, &s)).unwrap();
    let muscle: Vec<(f64, f64, f64)> = (0..m.nv)
        .map(|k| {
            let mut unit = vec![0.0; m.nv];
            unit[k] = 1.0;
            let own = if k < 6 { 0.0 } else { 1.0 / solved.solve(&unit).unwrap()[k] };
            (own, rng.range(1.0, 3.0), rng.range(0.0, 2.0 * PI))
        })
        .collect();
    let acc = |s: &State<f64>, t: f64| {
        let tau: Vec<f64> =
            muscle.iter().zip(&s.v).map(|(&(own, f, p), v)| own * (15.0 * (2.0 * PI * f * t + p).sin() - 4.0 * v)).collect();
        forward(&m, s, &tau, &[]).unwrap()
    };
    let [(off, spin, bent), (off_e, spin_e, _)] = throw(&m, &s, &acc);
    assert!(bent > 0.5, "the joints did move: {bent} rad");
    assert!(off < 1e-6, "the centre of mass left its parabola by {off:e} m");
    assert!(spin < 1e-6, "the angular momentum changed by {spin:e} of itself");
    assert!(off_e < 0.01 && spin_e < 0.02, "integrate: {off_e} m, {spin_e}");
    println!(
        "NUM thrown small tree, 1 s at 1 ms, gravity on, every joint driven by a joint force (up to {bent:.2} rad): \
         centre of mass off its parabola by {off:.1e} m, angular momentum changed by {spin:.1e} of itself (fourth-order \
         steps; required 1e-6). With integrate (semi-implicit Euler): {:.2} mm off, {spin_e:.1e}",
        off_e * 1e3
    );
}

/// Throws a body and follows it for a second at 1 ms under gravity; `acc(state, time)` gives its
/// accelerations. Gives back (how far the centre of mass left its parabola, metres; how much the angular
/// momentum about it changed, relative to itself; the largest joint turn, radians), first for fourth-order
/// steps and then for `integrate`
fn throw(m: &Model<f64>, s: &State<f64>, acc: &dyn Fn(&State<f64>, f64) -> Vec<f64>) -> [(f64, f64, f64); 2] {
    let k0 = fk(m, s);
    let (c0, (p0, l0)) = (com(m, &k0), momentum(m, &k0));
    let v0 = p0.scale(1.0 / m.mass);
    let (dt, steps) = (1e-3, 1000);
    let mut out = [(0.0f64, 0.0f64, 0.0f64); 2];
    for (which, o) in out.iter_mut().enumerate() {
        let mut a = s.clone();
        for i in 0..steps {
            let t = (i + 1) as f64 * dt;
            // a point stepped by integrate is on c0 + v0 t + g t (t + dt) / 2: that is ITS parabola
            let (next, fall) = if which == 0 {
                (rk4(m, &a, i as f64 * dt, dt, acc), 0.5 * t * t)
            } else {
                (integrate(m, &a, &acc(&a, i as f64 * dt), dt), 0.5 * t * (t + dt))
            };
            a = next;
            let k = fk(m, &a);
            o.0 = o.0.max((com(m, &k) - (c0 + v0.scale(t) + m.gravity.scale(fall))).len());
            o.1 = o.1.max((momentum(m, &k).1 - l0).len() / l0.len());
            o.2 = s.delta(m, &a)[6..].iter().fold(o.2, |b, d| b.max(d.abs()));
        }
    }
    out
}

#[test]
fn with_no_gravity_and_no_joint_forces_energy_and_both_momenta_stay() {
    for (spec, speed) in [(two_link(), 3.0), (small_tree(), 2.0), (stand_in(), 1.0), (standard(), 1.0)] {
        let mut m = Model::<f64>::new(&spec).unwrap();
        m.gravity = Vec3::zero();
        let mut rng = Rng::new(21);
        let mut s = random_state(&m, &mut rng, 0.4, speed);
        s.set_root_vel(Vec3::new(0.5, 1.0, -0.3), Vec3::new(1.0, -0.5, 0.8));
        let zero = vec![0.0; m.nv];
        let acc = |s: &State<f64>, _t: f64| forward(&m, s, &zero, &[]).unwrap();
        let first = kept(&m, &s);
        assert!(first.0 > 0.1 && first.1.len() > 0.1 && first.2.len() > 0.1);
        // 2 s at 1 ms
        let (dt, steps) = (1e-3, 2000);
        let mut worst = [0.0f64; 3];
        let mut a = s.clone();
        let mut bent = 0.0f64;
        for i in 0..steps {
            a = rk4(&m, &a, i as f64 * dt, dt, &acc);
            worst = drift(&first, &kept(&m, &a), worst);
            bent = s.delta(&m, &a)[6..].iter().fold(bent, |b, d| b.max(d.abs()));
        }
        assert!(bent > 1.0, "{}: the joints moved, {bent} rad", spec.name);
        assert!(
            worst.iter().all(|&w| w < 1e-6),
            "{}: energy, linear and angular momentum changed by {worst:?} of themselves",
            spec.name
        );
        // the simulator's own step, at 1 ms and at half that
        let euler = |dt: f64| -> [f64; 3] {
            let mut b = s.clone();
            let mut w = [0.0f64; 3];
            for _ in 0..(2.0 / dt).round() as usize {
                let acc = forward(&m, &b, &zero, &[]).unwrap();
                b = integrate(&m, &b, &acc, dt);
                w = drift(&first, &kept(&m, &b), w);
            }
            w
        };
        let (e1, e2) = (euler(1e-3), euler(0.5e-3));
        assert!(e1.iter().all(|&w| w < 0.05), "{}: integrate lost {e1:?} at 1 ms", spec.name);
        if m.n() == 2 {
            // a first-order step: half the step, half the drift
            let ratio = e1[0] / e2[0];
            assert!(e1[0] < 0.02 && ratio > 1.5 && ratio < 2.7, "integrate: energy drift {e1:?} at 1 ms, {e2:?} at 0.5 ms");
        }
        println!(
            "NUM {} in space, no gravity, no joint forces, 2 s at 1 ms: energy {:.1e}, linear momentum {:.1e}, angular \
             momentum {:.1e} (relative change, fourth-order steps; required 1e-6). With integrate (semi-implicit Euler): \
             {:.1e} / {:.1e} / {:.1e} at 1 ms and {:.1e} / {:.1e} / {:.1e} at 0.5 ms",
            spec.name, worst[0], worst[1], worst[2], e1[0], e1[1], e1[2], e2[0], e2[1], e2[2]
        );
    }
}

#[test]
fn a_pendulum_swings_with_the_period_of_the_formula() {
    let m = Model::<f64>::new(&pendulum()).unwrap();
    let rod = &m.links[1];
    // inertia about the hinge's axis, mass, distance of the centre of mass from the hinge
    let (inertia, mass, arm) = (rod.axis.dot(rod.inertia * rod.axis), rod.mass, rod.com.len());
    assert!((arm - 0.5).abs() < 1e-15 && mass == 2.0);
    let formula = 2.0 * PI * (inertia / (mass * GRAVITY * arm)).sqrt();

    let mut s = State::rest(&m);
    s.rot[1] = Quat::axis(rod.axis, 0.05);
    let dt = 1e-3;
    let zero = vec![0.0; m.nv];
    let mut crossings: Vec<f64> = Vec::new();
    let mut last = s.rot[1].angle_about(rod.axis);
    let mut high = 0.0f64;
    for i in 0..(6.2 * formula / dt) as usize {
        // the simulator's own step, with the block held still
        s = integrate(&m, &s, &held_acc(&m, &s, &zero), dt);
        let angle = s.rot[1].angle_about(rod.axis);
        high = high.max(angle.abs());
        if last > 0.0 && angle <= 0.0 {
            crossings.push((i as f64 + last / (last - angle)) * dt);
        }
        last = angle;
    }
    assert!(crossings.len() >= 6);
    let period = (crossings[crossings.len() - 1] - crossings[0]) / (crossings.len() - 1) as f64;
    assert!(high < 0.0502, "the swing does not grow: {high}");
    assert!((period / formula - 1.0).abs() < 0.005, "period {period} s against {formula} s");

    // the same pendulum hanging from a block a million times heavier that is held up by a force from
    // outside and otherwise free: the whole-body forward() must give the same swing
    let mut heavy = pendulum();
    heavy.links[0].mass = 2.0e6;
    let hm = Model::<f64>::new(&heavy).unwrap();
    let mut hs = State::rest(&hm);
    hs.rot[1] = Quat::axis(rod.axis, 0.05);
    let mut down = 0.0;
    let mut last = 0.05;
    for i in 0..(0.5 * formula / dt) as usize {
        let k = fk(&hm, &hs);
        let lift = (0, com(&hm, &k), Vec3::new(0.0, GRAVITY * hm.mass, 0.0));
        hs = integrate(&hm, &hs, &forward_kin(&hm, &hs, &k, &vec![0.0; hm.nv], &[lift]).unwrap(), dt);
        let angle = hs.rot[1].angle_about(rod.axis);
        if last > 0.0 && angle <= 0.0 {
            down = (i as f64 + last / (last - angle)) * dt;
        }
        last = angle;
    }
    assert!((4.0 * down / formula - 1.0).abs() < 0.005, "quarter period {down} s against {}", formula / 4.0);
    println!(
        "NUM pendulum (2 kg rod, 1 m, hinge at its end), integrate at 1 ms, 5 swings: period {period:.6} s, formula \
         2 pi sqrt(I / m g l) = {formula:.6} s, off by {:.4} % (required 0.5 %); on a held block a million times heavier, \
         through forward(): quarter period off by {:.4} %",
        100.0 * (period / formula - 1.0),
        100.0 * (4.0 * down / formula - 1.0)
    );
}

#[test]
fn a_double_pendulum_keeps_its_energy() {
    let m = Model::<f64>::new(&double_pendulum()).unwrap();
    let mut s = State::rest(&m);
    s.rot[1] = Quat::axis(m.links[1].axis, 1.9);
    s.rot[2] = Quat::axis(m.links[2].axis, -1.1);
    let zero = vec![0.0; m.nv];
    let acc = |s: &State<f64>, _t: f64| held_acc(&m, s, &zero);
    let total = |s: &State<f64>| {
        let (ke, pe) = energy(&m, &fk(&m, s));
        (ke + pe, ke)
    };
    let first = total(&s).0;
    let (dt, steps) = (1e-3, 2000);
    let (mut worst, mut fastest) = (0.0f64, 0.0f64);
    let mut a = s.clone();
    for i in 0..steps {
        a = rk4(&m, &a, i as f64 * dt, dt, &acc);
        let (e, ke) = total(&a);
        fastest = fastest.max(ke);
        worst = worst.max((e - first).abs());
    }
    assert!(fastest > 5.0, "it fell and swung: {fastest} J of motion");
    assert!(worst < 1e-6 * fastest, "energy changed by {worst:e} J of {fastest} J");
    let mut worst_e = 0.0f64;
    let mut b = s.clone();
    for _ in 0..steps {
        b = integrate(&m, &b, &held_acc(&m, &b, &zero), dt);
        worst_e = worst_e.max((total(&b).0 - first).abs());
    }
    assert!(worst_e < 0.02 * fastest, "integrate: {worst_e} J of {fastest} J");
    // a hinge stepped two thousand times is still an exact turn about its axis, at unit length
    for i in 1..3 {
        assert!(b.rot[i].vec().cross(m.links[i].axis).len() < 1e-15);
        assert!((b.rot[i].norm2() - 1.0).abs() < 1e-14);
    }
    println!(
        "NUM double pendulum under gravity from 1.9 and -1.1 rad, block held, 2 s at 1 ms: kinetic + potential energy \
         changed by {:.1e} of the {fastest:.1} J it moves with (fourth-order steps; required 1e-6); with integrate {:.1e}",
        worst / fastest,
        worst_e / fastest
    );
}

#[test]
fn a_spinning_block_thrown_with_integrate_flies_true() {
    // One free link with its joint at its centre of mass, turning once a second about a main axis: the
    // reason the root's linear velocity is kept in world axes (the velocity convention in body.rs)
    let block = Shape::Box { lo: [-0.2, 0.9, -0.05], hi: [0.2, 1.1, 0.05] };
    let spec = body("block", vec![link("block", None, Joint::Free, [0.0, 1.0, 0.0], [0.0, 1.2, 0.0], 3.0, block)]);
    let m = Model::<f64>::new(&spec).unwrap();
    let (v0, spin) = (Vec3::new(3.0, 4.0, 1.0), Vec3::new(0.0, 2.0 * PI, 0.0));
    let mut s = State::rest(&m);
    s.set_root_vel(v0, spin);
    let c0 = s.root_pos;
    let dt = 1e-3;
    let mut off = 0.0f64;
    // the same throw with the linear velocity kept in the block's OWN frame and stepped the same way:
    // v' = v + (v x spin + gravity as the block sees it) dt
    let (mut own, mut turned) = (v0, Quat::<f64>::ident());
    for i in 0..2000 {
        let acc = forward(&m, &s, &[0.0; 6], &[]).unwrap();
        s = integrate(&m, &s, &acc, dt);
        let t = (i + 1) as f64 * dt;
        off = off.max((s.root_pos - (c0 + v0.scale(t) + m.gravity.scale(0.5 * t * (t + dt)))).len());
        own = own + (own.cross(spin) + turned.conj().rotate(m.gravity)).scale(dt);
        turned = (turned * Quat::exp(spin.scale(dt))).unit();
    }
    let level = |v: Vec3<f64>| (v.x * v.x + v.z * v.z).sqrt();
    let kept = level(s.root_vel().0) / level(v0) - 1.0;
    let grown = level(turned.rotate(own)) / level(v0) - 1.0;
    assert!(off < 1e-9, "off the parabola of the step by {off:e} m");
    assert!((s.root_vel().0 - (v0 + m.gravity.scale(2.0))).len() < 1e-9);
    assert!(kept.abs() < 1e-12 && grown > 0.03, "{kept:e}, {grown}");
    println!(
        "NUM a block turning once a second, thrown and stepped by integrate for 2 s at 1 ms: {off:.1e} m off the \
         parabola of the step, level speed changed by {kept:.1e} of itself; with its linear velocity kept in its own \
         frame the same step makes the level speed grow by {:.2} %",
        100.0 * grown
    );
}

#[test]
fn integrate_takes_the_new_velocity_and_keeps_turns_whole() {
    let spec = standard();
    let m = Model::<f64>::new(&spec).unwrap();
    let mut rng = Rng::new(41);
    let s = random_state(&m, &mut rng, 0.8, 2.0);
    let acc: Vec<f64> = (0..m.nv).map(|_| rng.range(-20.0, 20.0)).collect();
    let dt = 1.0 / 480.0;
    let next = integrate(&m, &s, &acc, dt);
    for k in 0..m.nv {
        assert_eq!(next.v[k], s.v[k] + acc[k] * dt);
    }
    // the pose moved with the NEW velocity: the root point in world axes, turns on the right
    let moved = (next.root_pos - s.root_pos).scale(1.0 / dt);
    assert!((moved - Vec3::new(next.v[3], next.v[4], next.v[5])).len() < 1e-12);
    let d: Vec<f64> = next.v.iter().map(|v| v * dt).collect();
    let back = s.delta(&m, &next);
    for k in 0..m.nv {
        assert!((back[k] - d[k]).abs() < 1e-13, "number {k}: {} against {}", back[k], d[k]);
    }
    assert_eq!(next.rot[0], next.root_rot);
    assert!(next.check(&m).is_ok());
    // many steps: turns stay unit length, hinges stay on their axes
    let mut t = s.clone();
    for _ in 0..5000 {
        t = integrate(&m, &t, &acc, dt * 0.01);
    }
    for i in 0..m.n() {
        assert!((t.joint_rot(i).norm2() - 1.0).abs() < 1e-14);
        if m.links[i].kind == JointKind::Hinge {
            assert!(t.rot[i].vec().cross(m.links[i].axis).len() < 1e-15);
        }
    }
    // an acceleration list that is too short counts as zeros: nothing changes speed
    assert_eq!(integrate(&m, &s, &[], dt).v, s.v);
}

// ---------------------------------------------------------------- the same code on Dual and on the tape

/// One whole step of a body pushed from outside, as one number, for any kind of number. `x` = (a factor on
/// every velocity, a turn of link 1's joint, a joint force and part of the outside force, a lift of the root)
fn one_step<S: Scalar>(spec: &BodySpec, base: &State<f64>, x: &[S]) -> S {
    let model = Model::<S>::new(spec).unwrap();
    let mut s = base.map(S::cst);
    for v in s.v.iter_mut() {
        *v = *v * x[0];
    }
    s.rot[1] = s.rot[1] * Quat::exp(Vec3::new(x[1], x[1] * 0.5, x[1] * -0.3));
    s.root_pos.y += x[3];
    let mut tau = vec![S::zero(); model.nv];
    tau[7] = x[2];
    tau[model.nv - 1] = x[2] * 0.2;
    let ext = [(1, Vec3::cst([0.1, 1.0, 0.2]) + s.root_pos, Vec3::new(x[2], S::cst(3.0), S::zero()))];
    let acc = forward(&model, &s, &tau, &ext).unwrap();
    let next = integrate(&model, &s, &acc, 0.002);
    let kin = fk(&model, &next);
    let (ke, pe) = energy(&model, &kin);
    let (p, l) = momentum(&model, &kin);
    let reach = kin.point(model.links.len() - 1, Vec3::cst([0.0, -0.1, 0.05]));
    ke + pe * 0.1 + p.x + l.z + com(&model, &kin).y + reach.z * 10.0 + acc[9]
}

#[test]
fn the_same_step_on_plain_numbers_dual_and_the_tape() {
    let mut rng = Rng::new(43);
    let mut worst = [0.0f64; 2];
    for spec in [small_tree(), standard()] {
        let m = Model::<f64>::new(&spec).unwrap();
        for _ in 0..3 {
            let base = random_state(&m, &mut rng, 0.7, 2.0);
            let x = [rng.range(0.5, 1.5), rng.range(-0.5, 0.5), rng.range(-20.0, 20.0), rng.range(-0.2, 0.2)];
            let plain = one_step::<f64>(&spec, &base, &x);
            let (vd, gd) = gradient_dual::<4, _>(&x, |d: &[Dual<4>; 4]| one_step(&spec, &base, &d[..]));
            let (vv, gv) = gradient(&x, |v: &[Var]| one_step(&spec, &base, v));
            assert_eq!(tape::stale(), 0);
            // the values are the same to the last bit, whatever carries them
            assert_eq!(plain.to_bits(), vd.to_bits());
            assert_eq!(plain.to_bits(), vv.to_bits());
            for i in 0..4 {
                // central differences of fourth order: (8 (f(+h) - f(-h)) - (f(+2h) - f(-2h))) / 12 h
                let h = 2e-3 * x[i].abs().max(1.0);
                let at = |k: f64| {
                    let mut y = x;
                    y[i] += k * h;
                    one_step::<f64>(&spec, &base, &y)
                };
                let fd = (8.0 * (at(1.0) - at(-1.0)) - (at(2.0) - at(-2.0))) / (12.0 * h);
                let size = gd[i].abs().max(1e-3);
                worst[0] = worst[0].max((gd[i] - gv[i]).abs() / size);
                worst[1] = worst[1].max((gd[i] - fd).abs() / size);
            }
        }
    }
    assert!(worst[0] < 1e-10, "Dual against the tape: {:e}", worst[0]);
    assert!(worst[1] < 1e-6, "against central differences: {:e}", worst[1]);
    println!(
        "NUM one step (forward with an outside force, integrate, then energy, momentum, centre of mass, a point) on \
         f64, Dual and the tape: values equal bit for bit; slopes toward 4 inputs: Dual against tape {:.1e}, against \
         central differences {:.1e} (relative)",
        worst[0], worst[1]
    );
}

#[test]
fn a_step_on_the_tape_gives_the_plain_numbers_and_this_many_nodes() {
    let spec = standard();
    let (mf, mv) = (Model::<f64>::new(&spec).unwrap(), Model::<Var>::new(&spec).unwrap());
    let mut rng = Rng::new(47);
    let base = random_state(&mf, &mut rng, 0.6, 2.0);
    let tau_f: Vec<f64> = (0..mf.nv).map(|k| if k < 6 { 0.0 } else { rng.range(-30.0, 30.0) }).collect();
    let kf = fk(&mf, &base);
    let foot = mf.find("foot.L").unwrap();
    let ext_f: Vec<Ext<f64>> = (0..8).map(|i| (foot + i % 2, kf.point(foot + i % 2, rand_vec(&mut rng, 0.05)), rand_vec(&mut rng, 200.0))).collect();
    let dt = 1.0 / 480.0;
    let next_f = integrate(&mf, &base, &forward(&mf, &base, &tau_f, &ext_f).unwrap(), dt);

    tape::reset();
    let s = base.map(Var::input);
    let tau: Vec<Var> = tau_f.iter().map(|&t| Var::input(t)).collect();
    let ext: Vec<Ext<Var>> = ext_f.iter().map(|&(l, p, f)| (l, Vec3::new(Var::input(p.x), Var::input(p.y), Var::input(p.z)), Vec3::new(Var::input(f.x), Var::input(f.y), Var::input(f.z)))).collect();
    let n0 = tape::len();
    let kin = fk(&mv, &s);
    let n1 = tape::len();
    let h = crba_kin(&mv, &kin);
    let n2 = tape::len();
    let bias = rnea_kin(&mv, &s, &kin, &[], &ext);
    let n3 = tape::len();
    let rhs: Vec<Var> = tau.iter().zip(&bias).map(|(&t, &b)| t - b).collect();
    let acc = solve_spd(&h, &rhs).unwrap();
    let n4 = tape::len();
    let next = integrate(&mv, &s, &acc, dt);
    let n5 = tape::len();
    assert_eq!(next.map(|x| x.val()), next_f, "the tape step and the plain step give the same state");
    // one sweep back from the new state's energy reaches every input
    let (ke, _) = energy(&mv, &fk(&mv, &next));
    let adj = tape::backward(&[(ke, 1.0)]);
    let slopes = adj.of_all(&s.numbers());
    assert!(slopes.iter().all(|g| g.is_finite()) && slopes.iter().filter(|g| **g != 0.0).count() > 100);
    assert_eq!(tape::stale(), 0);
    let nodes = n5 - n0;
    println!(
        "NUM tape nodes for one step of the 21-link body (state, joint forces and 8 outside forces as inputs): fk {}, \
         crba {}, rnea {}, solve {}, integrate {}, together {} ({:.2} MB at {} bytes a node)",
        n1 - n0,
        n2 - n1,
        n3 - n2,
        n4 - n3,
        n5 - n4,
        nodes,
        (nodes * tape::NODE_BYTES) as f64 / 1e6,
        tape::NODE_BYTES
    );
    tape::release();
}

// ---------------------------------------------------------------- speed and bad input

#[test]
fn one_step_of_the_standard_body_is_fast() {
    let spec = standard();
    let m = Model::<f64>::new(&spec).unwrap();
    let mut rng = Rng::new(53);
    let s = random_state(&m, &mut rng, 0.6, 2.0);
    let tau: Vec<f64> = (0..m.nv).map(|k| if k < 6 { 0.0 } else { rng.range(-30.0, 30.0) }).collect();
    let kin = fk(&m, &s);
    let foot = m.find("foot.L").unwrap();
    let ext: Vec<Ext<f64>> = (0..8).map(|i| (foot + i % 2, kin.point(foot + i % 2, rand_vec(&mut rng, 0.05)), rand_vec(&mut rng, 200.0))).collect();
    let dt = 1.0 / 480.0;
    let t_fk = best_us(2000, || {
        black_box(fk(black_box(&m), black_box(&s)));
    });
    let t_crba = best_us(2000, || {
        black_box(crba_kin(black_box(&m), black_box(&kin)));
    });
    let t_rnea = best_us(2000, || {
        black_box(rnea_kin(black_box(&m), black_box(&s), black_box(&kin), &[], black_box(&ext)));
    });
    let t_step = best_us(2000, || {
        let k = fk(black_box(&m), black_box(&s));
        let acc = forward_kin(&m, &s, &k, black_box(&tau), black_box(&ext)).unwrap();
        black_box(integrate(&m, &s, &acc, dt));
    });
    println!(
        "NUM time in f64 for the 21-link body (best of 7 runs of 2000): fk {t_fk:.1} us, crba {t_crba:.1} us, rnea with 8 \
         outside forces {t_rnea:.1} us, a whole step (fk, forward, integrate) {t_step:.1} us (DESIGN.md allows 300 us \
         for a physics step)"
    );
    assert!(t_step < 300.0, "a step took {t_step} microseconds");
}

#[test]
fn bad_input_never_stops_the_program() {
    let m = Model::<f64>::new(&standard()).unwrap();
    let other = Model::<f64>::new(&pendulum()).unwrap();
    let s = State::rest(&m);
    let empty = State { root_pos: Vec3::zero(), root_rot: Quat::ident(), rot: Vec::new(), v: Vec::new() };
    // a state with nothing in it counts as the rest pose at the world's origin, not moving
    let k = fk(&m, &empty);
    assert_eq!(k.n(), m.n());
    assert!(k.pos.iter().all(|p| p.finite()));
    assert_eq!(rnea(&m, &empty, &[], &[]).len(), m.nv);
    assert_eq!(crba(&m, &empty).rows(), m.nv);
    assert_eq!(integrate(&m, &empty, &[1.0], 0.01).v.len(), m.nv);
    assert_eq!(empty.advance(&m, &[]).rot.len(), m.n());
    assert_eq!(empty.delta(&m, &s).len(), m.nv);
    // lists that are too long or too short, links that do not exist
    let long = vec![1.0; 500];
    assert_eq!(rnea(&m, &s, &long, &[(999, Vec3::zero(), Vec3::axis(1))]), rnea(&m, &s, &long[..m.nv], &[]));
    let kin = fk(&m, &s);
    assert!(jt(&m, &kin, 999, Vec3::zero(), Vec3::axis(1)).iter().all(|&x| x == 0.0));
    assert_eq!(kin.point(999, Vec3::axis(0)), Vec3::zero());
    assert_eq!(kin.point_vel(999, Vec3::axis(0)), Vec3::zero());
    assert_eq!(m.local(999, [1.0, 2.0, 3.0]), Vec3::zero());
    assert_eq!(s.turn_rate(&m, 999), Vec3::zero());
    // a Kin of another body: all zeros, and forward says so
    let wrong = fk(&other, &State::rest(&other));
    assert!(rnea_kin(&m, &s, &wrong, &[], &[]).iter().all(|&x| x == 0.0));
    assert_eq!(crba_kin(&m, &wrong).sym_gap(), 0.0);
    assert_eq!(momentum(&m, &wrong), (Vec3::zero(), Vec3::zero()));
    assert!(forward_kin(&m, &s, &wrong, &vec![0.0; m.nv], &[]).unwrap_err().contains("fk(model, state)"));
    // forward: the wrong number of joint forces, a state that is not real
    assert!(forward(&m, &s, &[0.0; 3], &[]).unwrap_err().contains("54"));
    let mut broken = s.clone();
    broken.rot[5] = Quat::new(f64::NAN, 0.0, 0.0, 1.0);
    assert!(forward(&m, &broken, &vec![0.0; m.nv], &[]).unwrap_err().contains("State::check"));
    assert!(broken.check(&m).is_err());
    assert!(State::from_numbers(&m, &[0.0; 10]).unwrap_err().contains("State::numbers"));
    // a model changed by hand into something that makes no sense: still no stop
    let mut odd = m.clone();
    odd.nv = 10;
    assert_eq!(crba(&odd, &s).rows(), 10);
    assert_eq!(rnea(&odd, &s, &[], &[]).len(), 10);
    assert_eq!(integrate(&odd, &s, &[], 0.01).v.len(), 10);
    assert!(forward(&odd, &s, &[0.0; 10], &[]).is_err());
    for which in 0..2 {
        let mut odd = m.clone();
        if which == 0 {
            odd.links[3].parent = Some(7);
        } else {
            odd.links[9].first = 400;
        }
        let k = fk(&odd, &s);
        assert_eq!(k.n(), m.n());
        assert_eq!(rnea_kin(&odd, &s, &k, &[], &[]).len(), m.nv);
        assert_eq!(crba_kin(&odd, &k).rows(), m.nv);
        assert_eq!(jt(&odd, &k, 12, Vec3::zero(), Vec3::axis(1)).len(), m.nv);
        let _ = (momentum(&odd, &k), energy(&odd, &k), com(&odd, &k), s.delta(&odd, &s), s.advance(&odd, &[]));
        let _ = forward(&odd, &s, &vec![0.0; m.nv], &[]);
    }
    // the flat list and back
    let mut rng = Rng::new(59);
    let r = random_state(&m, &mut rng, 1.0, 2.0);
    assert_eq!(State::from_numbers(&m, &r.numbers()).unwrap(), r);
    assert_eq!(r.numbers().len(), 3 + 4 * m.n() + m.nv);
    assert_eq!(r.map(|x| x), r);
}
