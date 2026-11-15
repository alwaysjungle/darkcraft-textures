#![cfg(feature = "kin")]
//! Tests of `kin` on a small hand-built body (so they do not need `anat`), plus a few on the standard
//! humanoid when the `anat` feature is on.
use ea_kata::geom::*;
use ea_kata::kin::*;
use ea_kata::spec::{hinge_angle, BodySpec, Contact, Joint, Link, Pose, Shape};

const PI: f64 = std::f64::consts::PI;

fn link(name: &str, parent: Option<usize>, joint: Joint, anchor: V3, end: V3, mass: f64) -> Link {
    let twist = dominant(sub(end, anchor));
    let lim = match &joint {
        Joint::Hinge { .. } if name.starts_with("forearm") => [[0.0, 2.6], [0.0, 0.0], [0.0, 0.0]],
        Joint::Hinge { .. } => [[0.0, 2.4], [0.0, 0.0], [0.0, 0.0]],
        _ => [[-1.5, 1.5]; 3],
    };
    Link {
        name: name.into(),
        parent,
        joint,
        anchor,
        end,
        point: anchor,
        mass,
        com: lerp(anchor, end, 0.45),
        shape: Shape::Capsule { a: anchor, b: end, r: 0.05 },
        twist,
        limit: lim,
        kp: 100.0,
        kd: 10.0,
        strength: 100.0,
        contacts: Vec::new(),
    }
}

/// A 15-link body: pelvis, spine, chest, head, arms (upperarm, forearm, hand), legs (thigh, shin, foot).
/// `k` scales every length; `tpose` holds the arms out sideways instead of hanging.
fn body(k: f64, tpose: bool) -> BodySpec {
    let s = |v: V3| scale(v, k);
    let mut l = vec![
        link("pelvis", None, Joint::Free, s([0.0, 1.0, 0.0]), s([0.0, 1.1, 0.0]), 11.0),
        link("spine", Some(0), Joint::Ball, s([0.0, 1.1, 0.0]), s([0.0, 1.3, 0.0]), 9.0),
        link("chest", Some(1), Joint::Ball, s([0.0, 1.3, 0.0]), s([0.0, 1.55, 0.0]), 16.0),
        link("head", Some(2), Joint::Ball, s([0.0, 1.55, 0.0]), s([0.0, 1.8, 0.0]), 5.0),
    ];
    for (side, sx) in [(".L", 1.0), (".R", -1.0)] {
        let x = 0.2 * sx;
        let (e, w, t) = if tpose {
            ([x + 0.3 * sx, 1.5, 0.0], [x + 0.55 * sx, 1.5, 0.0], [x + 0.72 * sx, 1.5, 0.0])
        } else {
            ([x, 1.2, 0.0], [x, 0.95, 0.0], [x, 0.78, 0.0])
        };
        let u = l.len();
        l.push(link(&format!("upperarm{side}"), Some(2), Joint::Ball, s([x, 1.5, 0.0]), s(e), 2.0));
        l.push(link(&format!("forearm{side}"), Some(u), Joint::Hinge { axis: [-1.0, 0.0, 0.0] }, s(e), s(w), 1.3));
        l.push(link(&format!("hand{side}"), Some(u + 1), Joint::Ball, s(w), s(t), 0.5));
    }
    for (side, sx) in [(".L", 1.0), (".R", -1.0)] {
        let x = 0.1 * sx;
        let t = l.len();
        l.push(link(&format!("thigh{side}"), Some(0), Joint::Ball, s([x, 1.0, 0.0]), s([x, 0.55, 0.0]), 8.0));
        l.push(link(&format!("shin{side}"), Some(t), Joint::Hinge { axis: X }, s([x, 0.55, 0.0]), s([x, 0.08, 0.0]), 3.5));
        let mut f = link(&format!("foot{side}"), Some(t + 1), Joint::Ball, s([x, 0.08, 0.0]), s([x, 0.02, 0.18]), 1.0);
        f.contacts = [[-0.04, -0.05], [0.04, -0.05], [-0.04, 0.17], [0.04, 0.17]]
            .iter()
            .map(|c| Contact { at: s([x + c[0], 0.0, c[1]]), r: 0.0, mu: 0.9 })
            .collect();
        l.push(f);
    }
    let mass = l.iter().map(|x| x.mass).sum();
    let spec = BodySpec { name: "test".into(), links: l, stature: 1.8 * k, mass };
    spec.check().unwrap();
    spec
}

fn id(s: &BodySpec, n: &str) -> usize {
    s.find(n).unwrap_or_else(|| panic!("no link {n}"))
}

fn near(a: V3, b: V3, eps: f64) -> bool {
    dist(a, b) < eps
}

#[test]
fn fk_of_rest_gives_the_anchors() {
    let s = body(1.0, false);
    let f = fk(&s, &Pose::rest(&s));
    for (i, l) in s.links.iter().enumerate() {
        assert!(near(f.pos[i], l.anchor, 1e-12), "{}", l.name);
        assert!(qangle(f.rot[i], IDENT) < 1e-12);
    }
    let c = com(&s, &f);
    let want = scale(s.links.iter().fold(ZERO, |a, l| add(a, scale(l.com, l.mass))), 1.0 / s.mass);
    assert!(near(c, want, 1e-12));
}

#[test]
fn a_known_turn_gives_the_hand_computed_position() {
    let s = body(1.0, false);
    let mut p = Pose::rest(&s);
    // thigh turned 90 degrees about +X: that takes -Y to -Z, the leg kicked straight back
    p.rot[id(&s, "thigh.L")] = qaxis(X, PI / 2.0);
    // elbow bent 90 degrees (positive about -X): the forearm points forward (+Z)
    p.rot[id(&s, "forearm.L")] = qaxis([-1.0, 0.0, 0.0], PI / 2.0);
    p.root = [0.5, 1.0, 2.0];
    let f = fk(&s, &p);
    assert!(near(f.pos[id(&s, "shin.L")], [0.6, 1.0, 2.0 - 0.45], 1e-12));
    assert!(near(f.pos[id(&s, "foot.L")], [0.6, 1.0, 2.0 - 0.92], 1e-12));
    assert!(near(f.pos[id(&s, "hand.L")], [0.7, 1.2, 2.25], 1e-12));
    // a rest point of the hand (its tip) is carried along
    assert!(near(f.point(&s, id(&s, "hand.L"), [0.2, 0.78, 0.0]), [0.7, 1.2, 2.42], 1e-12));
}

/// Checks a limb solve: the hit, the hinge about its axis only, inside its limits, the middle joint on the
/// pole side. Returns the miss.
fn check_limb(s: &BodySpec, p: &mut Pose, end: usize, t: V3, pole: V3) -> f64 {
    let miss = limb(s, p, end, t, pole);
    let m = s.links[end].parent.unwrap();
    let u = s.links[m].parent.unwrap();
    let Joint::Hinge { axis } = s.links[m].joint else { panic!() };
    let a = hinge_angle(axis, p.rot[m]);
    assert!(a >= -1e-12 && a <= s.links[m].limit[0][1] + 1e-12, "hinge angle {a}");
    assert!((qangle(IDENT, p.rot[m]) - a.abs()).abs() < 1e-9, "the hinge turned off its axis");
    let f = fk(s, p);
    assert!((dist(f.pos[end], t) - miss).abs() < 1e-12);
    let dir = unit(sub(t, f.pos[u]));
    let pv = sub(pole, f.pos[u]);
    let side = unit(sub(pv, scale(dir, dot(pv, dir))));
    let mid = sub(f.pos[m], f.pos[u]);
    let off = dot(mid, side);
    if a > 0.05 {
        assert!(off > 1e-4, "middle joint is not on the pole side ({off})");
    }
    miss
}

/// A pole point well off the line from the upper joint `sh` along `dir`: halfway out, then one metre the
/// way `off` points once its part along `dir` is taken away
fn pole_for(sh: V3, dir: V3, d: f64, off: V3) -> V3 {
    let mut o = sub(off, scale(dir, dot(off, dir)));
    if len(o) < 0.2 {
        o = cross(dir, if dir[0].abs() < 0.9 { X } else { Y });
    }
    add(add(sh, scale(dir, 0.5 * d)), unit(o))
}

#[test]
fn limb_hits_reachable_targets_with_the_bend_on_the_pole_side() {
    let s = body(1.0, false);
    let mut rng = Rng::new(5);
    let mut worst: f64 = 0.0;
    for (end, pole_off) in [("foot.L", [0.0, 0.0, 1.0]), ("foot.R", [0.3, 0.0, 1.0]), ("hand.L", [0.0, 0.0, -1.0]), ("hand.R", [-0.5, 0.2, -1.0])] {
        let e = id(&s, end);
        let m = s.links[e].parent.unwrap();
        let u = s.links[m].parent.unwrap();
        let (l1, l2) = (dist(s.links[m].anchor, s.links[u].anchor), dist(s.links[e].anchor, s.links[m].anchor));
        let hi = s.links[m].limit[0][1];
        let dmin = (l1 * l1 + l2 * l2 + 2.0 * l1 * l2 * hi.cos()).sqrt();
        for k in 0..200 {
            let mut p = Pose::rest(&s);
            // start from a random pose, so the solve does not lean on rest
            for r in p.rot.iter_mut().skip(1) {
                *r = qexp([rng.range(-0.4, 0.4), rng.range(-0.4, 0.4), rng.range(-0.4, 0.4)]);
            }
            let f = fk(&s, &p);
            let sh = f.pos[u];
            let dir = unit([rng.gauss(), rng.gauss(), rng.gauss()]);
            let d = rng.range(dmin + 0.02, (l1 + l2) * 0.98);
            let t = add(sh, scale(dir, d));
            let pole = pole_for(sh, dir, d, pole_off);
            let miss = check_limb(&s, &mut p, e, t, pole);
            worst = worst.max(miss);
            assert!(miss < 1e-3, "{end} try {k}: missed by {miss}");
        }
    }
    println!("limb: worst miss over 800 reachable targets = {worst:.3e} m");
}

#[test]
fn limb_out_of_reach_points_straight_and_degrades_gently() {
    let s = body(1.0, false);
    let e = id(&s, "foot.L");
    let reach = 0.45 + 0.47;
    let hip = s.links[id(&s, "thigh.L")].anchor;
    let pole = add(hip, [0.0, -0.5, 1.0]);
    let dir = unit([0.2, -1.0, 0.3]);
    let mut p = Pose::rest(&s);
    let miss = check_limb(&s, &mut p, e, add(hip, scale(dir, 2.0)), pole);
    assert!((miss - (2.0 - reach)).abs() < 1e-9, "miss {miss}");
    let f = fk(&s, &p);
    assert!(near(unit(sub(f.pos[e], hip)), dir, 1e-9), "the leg does not point at the target");
    // walking the target out through full reach: no jump between steps
    let mut prev: Option<Pose> = None;
    let mut biggest: f64 = 0.0;
    for i in 0..=1000 {
        let d = 0.85 + 0.15 * i as f64 / 1000.0;
        let mut p = Pose::rest(&s);
        let miss = check_limb(&s, &mut p, e, add(hip, scale(dir, d)), pole);
        assert!(miss <= (d - reach).max(0.0) + 1e-6);
        if let Some(q) = &prev {
            biggest = biggest.max(pose_dist(&s, q, &p));
        }
        prev = Some(p);
    }
    println!("limb: largest joint step while the target walks out through full reach = {biggest:.4} rad");
    assert!(biggest < 0.05, "a jump of {biggest} rad");
    // too close: as bent as allowed, never past the limit
    let mut p = Pose::rest(&s);
    check_limb(&s, &mut p, e, add(hip, scale(dir, 0.05)), pole);
    let a = hinge_angle(X, p.rot[id(&s, "shin.L")]);
    assert!((a - 2.4).abs() < 1e-9, "a target at the hip bends fully: {a}");
}

#[test]
fn limb_to_sets_a_flat_foot() {
    let s = body(1.0, false);
    let e = id(&s, "foot.L");
    let mut p = Pose::rest(&s);
    p.root = [0.0, 0.85, 0.1];
    let t = [0.15, 0.08, 0.35];
    let miss = limb_to(&s, &mut p, e, t, [0.15, 0.6, 1.5], Some(IDENT));
    assert!(miss < 1e-6);
    let f = fk(&s, &p);
    assert!(qangle(f.rot[e], IDENT) < 1e-9);
    for c in &s.links[e].contacts {
        assert!(f.point(&s, e, c.at)[1].abs() < 1e-9, "sole is not flat on the floor");
    }
    assert_eq!(limb(&s, &mut p, id(&s, "spine"), t, t), f64::INFINITY);
    assert_eq!(limb(&s, &mut p, 999, t, t), f64::INFINITY);
}

#[test]
fn set_world_then_fk_gives_that_orientation() {
    let s = body(1.0, false);
    let mut rng = Rng::new(9);
    let mut p = Pose::rest(&s);
    for r in p.rot.iter_mut() {
        *r = qexp([rng.range(-1.0, 1.0), rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)]);
    }
    for i in 0..s.links.len() {
        let q = qexp([rng.range(-2.0, 2.0), rng.range(-2.0, 2.0), rng.range(-2.0, 2.0)]);
        let f = fk(&s, &p);
        set_world(&s, &mut p, &f, i, q);
        assert!(qangle(fk(&s, &p).rot[i], q) < 1e-9, "link {i}");
    }
}

#[test]
fn aim_points_a_rest_direction() {
    let s = body(1.0, false);
    let mut p = Pose::rest(&s);
    let h = id(&s, "head");
    p.rot[id(&s, "chest")] = qaxis(Y, 0.7);
    let want = unit([1.0, 0.2, 0.5]);
    aim(&s, &mut p, h, Z, want);
    assert!(near(qrot(fk(&s, &p).rot[h], Z), want, 1e-9));
}

#[test]
fn hull_and_margin_on_hand_cases() {
    let sq = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    // margin of a hand-made square, made into a hull by `support`
    let hull = {
        let spec = one_point_body(&sq);
        support(&spec, &fk(&spec, &Pose::rest(&spec)), 0.0, 1e-6)
    };
    assert_eq!(hull.len(), 4);
    assert!((margin(&hull, [0.5, 0.5]) - 0.5).abs() < 1e-12);
    assert!((margin(&hull, [0.9, 0.5]) - 0.1).abs() < 1e-12);
    assert!((margin(&hull, [1.5, 0.5]) + 0.5).abs() < 1e-12);
    assert!((margin(&hull, [2.0, 2.0]) + 2f64.sqrt()).abs() < 1e-12);
    // a triangle, its inside point, and the extra point inside it is dropped
    let tri = [[0.0, 0.0], [4.0, 0.0], [0.0, 3.0], [1.0, 1.0]];
    let spec = one_point_body(&tri);
    let h = support(&spec, &fk(&spec, &Pose::rest(&spec)), 0.0, 1e-6);
    assert_eq!(h.len(), 3);
    // distance from (1,1) to the long edge 3x + 4z = 12 is (12 - 7) / 5 = 1; to the axes 1: so margin 1
    assert!((margin(&h, [1.0, 1.0]) - 1.0).abs() < 1e-12);
    assert!((margin(&h, [0.5, 0.25]) - 0.25).abs() < 1e-12);
    // degenerate hulls
    assert_eq!(margin(&[], [0.0, 0.0]), f64::NEG_INFINITY);
    assert!((margin(&[[1.0, 0.0]], [0.0, 0.0]) + 1.0).abs() < 1e-12);
    assert!((margin(&[[0.0, 0.0], [2.0, 0.0]], [1.0, 1.0]) + 1.0).abs() < 1e-12);
}

/// A one-link body with sole contacts at the given [x, z] points
fn one_point_body(pts: &[[f64; 2]]) -> BodySpec {
    let mut l = link("pelvis", None, Joint::Free, [0.0, 1.0, 0.0], [0.0, 1.2, 0.0], 1.0);
    l.contacts = pts.iter().map(|p| Contact { at: [p[0], 0.0, p[1]], r: 0.0, mu: 0.9 }).collect();
    BodySpec { name: "pts".into(), links: vec![l], stature: 1.2, mass: 1.0 }
}

#[test]
fn support_of_the_standing_body() {
    let s = body(1.0, false);
    let p = Pose::rest(&s);
    let f = fk(&s, &p);
    let hull = support(&s, &f, 0.0, 0.005);
    assert_eq!(hull.len(), 4, "{hull:?}");
    let c = com(&s, &f);
    let m = margin(&hull, [c[0], c[2]]);
    println!("support: rest body hull {} points, centre-of-mass margin {m:.4} m", hull.len());
    assert!(m > 0.04);
    // lift the left leg forward at the hip: only the right sole is left, the centre of mass is outside it
    let mut p2 = p.clone();
    p2.rot[id(&s, "thigh.L")] = qaxis(X, -0.5);
    let f2 = fk(&s, &p2);
    let hull2 = support(&s, &f2, 0.0, 0.005);
    assert_eq!(hull2.len(), 4);
    assert!(hull2.iter().all(|q| q[0] < 0.0));
    assert!(margin(&hull2, [c[0], c[2]]) < 0.0);
}

#[test]
fn retarget_of_rest_is_rest_and_bone_directions_match() {
    let a = body(1.0, false);
    let b = body(1.2, false);
    let r = Retarget::new(&a, &b);
    assert!((r.ratio() - 1.2).abs() < 1e-12);
    let out = r.apply(&Pose::rest(&a));
    assert!(pose_dist(&b, &out, &Pose::rest(&b)) < 1e-12);
    assert!(near(out.root, b.links[0].anchor, 1e-12));
    // another rest pose (arms out sideways): a random pose keeps every bone's world direction
    let t = body(0.9, true);
    let mut rng = Rng::new(3);
    let mut p = Pose::rest(&a);
    p.root = [0.3, 0.9, 1.0];
    for q in p.rot.iter_mut() {
        *q = qexp([rng.range(-0.8, 0.8), rng.range(-0.8, 0.8), rng.range(-0.8, 0.8)]);
    }
    for to in [&b, &t] {
        let r = Retarget::new(&a, to);
        let out = r.apply(&p);
        let (fa, fb) = (fk(&a, &p), fk(to, &out));
        let mut worst: f64 = 0.0;
        for (i, l) in to.links.iter().enumerate() {
            let j = a.find(&l.name).unwrap();
            let la = &a.links[j];
            let da = unit(qrot(fa.rot[j], sub(la.end, la.anchor)));
            let db = unit(qrot(fb.rot[i], sub(l.end, l.anchor)));
            worst = worst.max(dist(da, db));
        }
        assert!(worst < 1e-9, "bone directions differ by {worst}");
        let k = to.leg() / a.leg();
        assert!(near(out.root, add(to.links[0].anchor, scale(sub(p.root, a.links[0].anchor), k)), 1e-12));
    }
    // the hanging rest carried to the T-pose body hangs its arms
    let out = Retarget::new(&a, &t).apply(&Pose::rest(&a));
    let ft = fk(&t, &out);
    let ua = id(&t, "upperarm.L");
    let ul = &t.links[ua];
    assert!(near(unit(qrot(ft.rot[ua], sub(ul.end, ul.anchor))), [0.0, -1.0, 0.0], 1e-9));
}

#[test]
fn blend_vel_dist_and_chain() {
    let s = body(1.0, false);
    let a = Pose::rest(&s);
    let mut b = a.clone();
    b.root = add(a.root, [0.1, 0.0, 0.3]);
    let k = id(&s, "shin.R");
    b.rot[k] = qaxis(X, 1.0);
    let h = blend(&a, &b, 0.25);
    assert!((hinge_angle(X, h.rot[k]) - 0.25).abs() < 1e-12);
    assert!(near(h.root, add(a.root, [0.025, 0.0, 0.075]), 1e-12));
    assert!((pose_dist(&s, &a, &b) - 1.0).abs() < 1e-12);
    let v = vel(&s, &a, &b, 0.5);
    assert!(near(v.root, [0.2, 0.0, 0.6], 1e-12));
    assert!(near(v.turn[k], [2.0, 0.0, 0.0], 1e-12));
    // the foot's joint moves on the knee's arc: its speed points backward and up
    let pv = point_vel(&s, &a, &b, 0.5, id(&s, "foot.R"), s.links[id(&s, "foot.R")].anchor);
    assert!(pv[2] < 0.0 && pv[1] > 0.0);
    let names = |v: Vec<usize>| v.iter().map(|&i| s.links[i].name.clone()).collect::<Vec<_>>().join(" ");
    assert_eq!(names(chain(&s, id(&s, "hand.R"), id(&s, "foot.L"))), "hand.R forearm.R upperarm.R chest spine pelvis thigh.L shin.L foot.L");
    assert_eq!(names(chain(&s, id(&s, "pelvis"), id(&s, "hand.L"))), "pelvis spine chest upperarm.L forearm.L hand.L");
    assert_eq!(names(chain(&s, id(&s, "head"), id(&s, "head"))), "head");
    assert!(chain(&s, 0, 999).is_empty());
}

#[test]
fn bad_input_does_not_panic() {
    let s = body(1.0, false);
    let mut short = Pose { root: [0.0, 1.0, 0.0], rot: vec![IDENT; 3] };
    let f = fk(&s, &short);
    assert_eq!(f.pos.len(), s.links.len());
    let m = limb(&s, &mut short, id(&s, "hand.L"), [0.3, 1.2, 0.3], [0.3, 1.0, -1.0]);
    assert!(m < 1e-6);
    assert_eq!(short.rot.len(), s.links.len());
    set_world(&s, &mut short, &f, 999, IDENT);
    assert!(limb(&s, &mut short, id(&s, "hand.L"), [f64::NAN, 0.0, 0.0], ZERO).is_infinite());
    let _ = vel(&s, &short, &short, 0.0);
}

/// The same checks on the standard humanoid (written against DESIGN.md before `anat` existed)
#[cfg(feature = "anat")]
mod on_the_humanoid {
    use super::*;
    use ea_kata::anat::{humanoid, Anat, Sex};

    fn h() -> BodySpec {
        humanoid(&Anat::adult(1.75, 70.0, Sex::Male))
    }

    #[test]
    fn humanoid_fk_rest_and_support() {
        let s = h();
        let f = fk(&s, &Pose::rest(&s));
        for (i, l) in s.links.iter().enumerate() {
            assert!(near(f.pos[i], l.anchor, 1e-12));
        }
        let hull = support(&s, &f, 0.0, 0.005);
        let c = com(&s, &f);
        assert!(margin(&hull, [c[0], c[2]]) > 0.0);
    }

    #[test]
    fn humanoid_limbs_reach() {
        let s = h();
        let mut rng = Rng::new(17);
        for (end, pz) in [("foot.L", 1.0), ("foot.R", 1.0), ("hand.L", -1.0), ("hand.R", -1.0)] {
            let e = id(&s, end);
            let m = s.links[e].parent.unwrap();
            let u = s.links[m].parent.unwrap();
            let l = dist(s.links[m].anchor, s.links[u].anchor) + dist(s.links[e].anchor, s.links[m].anchor);
            for _ in 0..50 {
                let mut p = Pose::rest(&s);
                let sh = fk(&s, &p).pos[u];
                let dir = unit([rng.gauss(), rng.gauss(), rng.gauss()]);
                let d = rng.range(0.6 * l, 0.95 * l);
                let t = add(sh, scale(dir, d));
                let miss = check_limb(&s, &mut p, e, t, pole_for(sh, dir, d, [0.0, 0.0, pz]));
                assert!(miss < 1e-3, "{end}: missed by {miss}");
            }
        }
    }
}
