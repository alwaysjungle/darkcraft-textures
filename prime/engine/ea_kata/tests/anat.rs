#![cfg(feature = "anat")]
//! Tests of `anat`: the standard body is the 21 links of DESIGN.md, it holds for every height and both
//! sexes, it balances at rest, its limits read the right way round, every joint has a prior, every number
//! can be read and written by key, hands curl toward the palm, synergies stay in range, volumes find and
//! clear an arm pushed through the chest. `numbers` writes what was measured to
//! target/tmp/anat_numbers.txt.
use ea_kata::anat::*;
use ea_kata::geom::*;
use ea_kata::spec::*;
use std::f64::consts::PI;

fn man() -> Anat {
    Anat::adult(1.78, 75.0, Sex::Male)
}

/// Both sexes from 1.50 to 2.00 m at the reference build, and three people of other builds
fn people() -> Vec<Anat> {
    let mut v = Vec::new();
    for sex in [Sex::Male, Sex::Female] {
        for k in 0..=10 {
            let h = 1.50 + 0.05 * k as f64;
            v.push(Anat::adult(h, 75.0 / (1.78 * 1.78) * h * h, sex));
        }
    }
    v.push(Anat::adult(1.65, 95.0, Sex::Female));
    v.push(Anat::adult(1.90, 62.0, Sex::Male));
    v.push(Anat::adult(1.55, 48.0, Sex::Female));
    v
}

fn deg(d: f64) -> f64 {
    d.to_radians()
}

fn link<'a>(spec: &'a BodySpec, name: &str) -> &'a Link {
    &spec.links[spec.find(name).unwrap_or_else(|| panic!("no link {name}"))]
}

/// Lowest and highest point of a volume
fn low_high(s: &Shape) -> (f64, f64) {
    match s {
        Shape::Capsule { a, b, r } => (a[1].min(b[1]) - r, a[1].max(b[1]) + r),
        Shape::Box { lo, hi } => (lo[1], hi[1]),
        Shape::Ball { c, r } => (c[1] - r, c[1] + r),
    }
}

fn mirror(p: V3) -> V3 {
    [-p[0], p[1], p[2]]
}

#[test]
fn the_standard_body_is_the_21_links_of_the_design() {
    let spec = humanoid(&man());
    let want: [(&str, &str); 21] = [
        ("pelvis", ""),
        ("spine", "pelvis"),
        ("chest", "spine"),
        ("neck", "chest"),
        ("head", "neck"),
        ("clavicle.L", "chest"),
        ("upperarm.L", "clavicle.L"),
        ("forearm.L", "upperarm.L"),
        ("hand.L", "forearm.L"),
        ("clavicle.R", "chest"),
        ("upperarm.R", "clavicle.R"),
        ("forearm.R", "upperarm.R"),
        ("hand.R", "forearm.R"),
        ("thigh.L", "pelvis"),
        ("shin.L", "thigh.L"),
        ("foot.L", "shin.L"),
        ("toe.L", "foot.L"),
        ("thigh.R", "pelvis"),
        ("shin.R", "thigh.R"),
        ("foot.R", "shin.R"),
        ("toe.R", "foot.R"),
    ];
    assert_eq!(spec.links.len(), 21);
    assert_eq!(spec.name, "humanoid");
    assert_eq!(roles(), want.iter().map(|w| w.0.to_string()).collect::<Vec<_>>());
    for (i, (name, parent)) in want.iter().enumerate() {
        let l = &spec.links[i];
        assert_eq!(l.name, *name);
        let p = l.parent.map(|p| spec.links[p].name.as_str()).unwrap_or("");
        assert_eq!(p, *parent, "{name} hangs from {p}");
        let base = name.trim_end_matches(".L").trim_end_matches(".R");
        match base {
            "pelvis" => assert_eq!(l.joint, Joint::Free),
            "forearm" | "toe" => assert_eq!(l.joint, Joint::Hinge { axis: [-1.0, 0.0, 0.0] }),
            "shin" => assert_eq!(l.joint, Joint::Hinge { axis: [1.0, 0.0, 0.0] }),
            _ => assert_eq!(l.joint, Joint::Ball, "{name}"),
        }
    }
    assert_eq!(spec.dof(), 6 + 14 * 3 + 6);
    spec.check().unwrap();
    // arms hang, legs are straight down, feet point forward, the head is a ball, the feet are boxes
    for side in [".L", ".R"] {
        for (name, way) in [("upperarm", [0.0, -1.0, 0.0]), ("forearm", [0.0, -1.0, 0.0]), ("hand", [0.0, -1.0, 0.0]), ("thigh", [0.0, -1.0, 0.0]), ("shin", [0.0, -1.0, 0.0]), ("toe", [0.0, 0.0, 1.0])] {
            let l = link(&spec, &format!("{name}{side}"));
            assert!(dist(unit(sub(l.end, l.anchor)), way) < 1e-12, "{name}{side} points {:?}", sub(l.end, l.anchor));
        }
        let foot = link(&spec, &format!("foot{side}"));
        assert!(matches!(foot.shape, Shape::Box { .. }));
        assert_eq!(foot.contacts.len(), 4);
        assert!(foot.contacts.iter().all(|c| c.r == 0.0 && c.mu == 0.9 && c.at[1] == 0.0));
        let toe = link(&spec, &format!("toe{side}"));
        assert_eq!(toe.contacts.len(), 2);
        assert!(toe.contacts.iter().all(|c| c.r == 0.0 && c.mu == 0.9 && c.at[1] == 0.0 && (c.at[2] - toe.end[2]).abs() < 1e-12));
        let hand_link = link(&spec, &format!("hand{side}"));
        assert_eq!(hand_link.contacts.len(), 1);
        assert!(hand_link.contacts[0].r == 0.03 && hand_link.contacts[0].mu == 0.6);
        assert_eq!(hand_link.point, hand_link.contacts[0].at, "a hand's point is its palm");
        // the palm faces the thigh: it is nearer the body's middle than the wrist
        assert!(hand_link.point[0].abs() < hand_link.anchor[0].abs());
        for name in ["forearm", "shin"] {
            let l = link(&spec, &format!("{name}{side}"));
            assert_eq!(l.contacts.len(), 1);
            assert!(l.contacts[0].at == l.anchor && l.contacts[0].r > 0.0 && l.contacts[0].mu == 0.6);
        }
        assert_eq!(foot.point[1], 0.0);
    }
    assert!(matches!(link(&spec, "head").shape, Shape::Ball { .. }));
    for name in ["pelvis", "chest", "head"] {
        let l = link(&spec, name);
        assert!(l.contacts.len() == 1 && l.contacts[0].r > 0.0 && l.contacts[0].mu == 0.6, "{name}");
    }
    // the left hip is on +x, the pelvis joint is at the height of the hip joints and between them
    assert!(link(&spec, "thigh.L").anchor[0] > 0.0 && link(&spec, "thigh.R").anchor[0] < 0.0);
    let pelvis = link(&spec, "pelvis");
    assert_eq!(pelvis.anchor, [0.0, link(&spec, "thigh.L").anchor[1], 0.0]);
    assert!((spec.leg() - 0.530 * 1.78).abs() < 1e-9, "leg {}", spec.leg());
}

#[test]
fn check_passes_and_sizes_hold_for_every_person() {
    for a in people() {
        let spec = humanoid(&a);
        spec.check().unwrap();
        let who = format!("{:?} {:.2} m {:.0} kg", a.sex, a.stature, a.mass);
        let total: f64 = spec.links.iter().map(|l| l.mass).sum();
        assert!((total - a.mass).abs() < 1e-9 && (spec.mass - a.mass).abs() < 1e-9, "{who}: masses sum to {total}");
        assert_eq!(spec.stature, a.stature);
        let (mut low, mut high) = (f64::MAX, f64::MIN);
        for l in &spec.links {
            let (lo, hi) = low_high(&l.shape);
            low = low.min(lo);
            high = high.max(hi);
            assert!(l.mass > 0.0 && l.kp > 0.0 || l.name == "pelvis", "{who} {}", l.name);
            assert_eq!(l.twist, dominant(sub(l.end, l.anchor)), "{who} {}", l.name);
            for c in &l.contacts {
                assert!(c.at[1] - c.r >= -1e-12, "{who} {}: a contact is under the floor", l.name);
            }
            // the centre of mass is on the bone or near it
            let (lo, hi) = low_high(&l.shape);
            assert!(l.com[1] >= lo - 1e-9 && l.com[1] <= hi + 1e-9, "{who} {}: centre of mass outside its volume", l.name);
            for row in 0..3 {
                assert!(l.limit[row][0] <= l.limit[row][1], "{who} {}", l.name);
            }
        }
        assert!(low.abs() < 1e-12, "{who}: the soles are at {low}");
        assert!((high - a.stature).abs() < 1e-9, "{who}: the top of the head is at {high}");
        // left and right are mirror images
        for l in spec.links.iter().filter(|l| l.name.ends_with(".L")) {
            let r = link(&spec, &l.name.replace(".L", ".R"));
            assert!(dist(mirror(l.anchor), r.anchor) < 1e-12 && dist(mirror(l.end), r.end) < 1e-12);
            assert!(dist(mirror(l.com), r.com) < 1e-12 && dist(mirror(l.point), r.point) < 1e-12);
            assert!(l.mass == r.mass && l.kp == r.kp && l.kd == r.kd && l.strength == r.strength && l.twist == r.twist);
            assert_eq!(l.limit[0], r.limit[0], "{}", l.name);
            if l.joint == Joint::Ball {
                for row in 1..3 {
                    assert_eq!(l.limit[row], [-r.limit[row][1], -r.limit[row][0]], "{} row {row}", l.name);
                }
            }
        }
    }
}

#[test]
fn the_rest_pose_balances() {
    for a in people() {
        let spec = humanoid(&a);
        let c = com(&spec);
        let (fl, fr) = (link(&spec, "foot.L").point, link(&spec, "foot.R").point);
        let middle = 0.5 * (fl[2] + fr[2]);
        assert!((c[2] - middle).abs() < 0.02, "{:?} {:.2} m: centre of mass {:.4} against the soles' middle {:.4}", a.sex, a.stature, c[2], middle);
        assert!(c[0].abs() < 1e-9 && fr[0] < c[0] && c[0] < fl[0], "the centre of mass is between the feet");
        // and well inside the soles: at least 6 cm from the heels and from the balls of the feet
        let foot = link(&spec, "foot.L");
        let (heel, ball) = (foot.contacts[0].at[2], foot.contacts[2].at[2]);
        assert!(c[2] - heel > 0.06 && ball - c[2] > 0.06, "heel {heel:.3} com {:.3} ball {ball:.3}", c[2]);
        assert!(c[1] > 0.5 * a.stature && c[1] < 0.62 * a.stature, "centre of mass at {:.3} of the height", c[1] / a.stature);
    }
}

#[test]
fn tables_are_sane() {
    // lengths, masses and radii grow with the height (same build)
    let all = people();
    for pair in all[..11].windows(2).chain(all[11..22].windows(2)) {
        let (a, b) = (humanoid(&pair[0]), humanoid(&pair[1]));
        assert!(b.leg() > a.leg());
        for (la, lb) in a.links.iter().zip(&b.links) {
            assert!(dist(lb.anchor, lb.end) > dist(la.anchor, la.end), "{} does not grow with the height", la.name);
            assert!(lb.mass > la.mass && lb.strength >= la.strength && lb.kp >= la.kp, "{}", la.name);
        }
    }
    let spec = humanoid(&man());
    let len_of = |name: &str| dist(link(&spec, name).anchor, link(&spec, name).end);
    // Drillis and Contini's shares of the height
    for (name, share) in [("thigh.L", 0.245), ("shin.R", 0.246), ("upperarm.L", 0.186), ("forearm.R", 0.146), ("hand.L", 0.108)] {
        assert!((len_of(name) / 1.78 - share).abs() < 1e-9, "{name}: {}", len_of(name) / 1.78);
    }
    assert!((link(&spec, "upperarm.L").anchor[1] / 1.78 - 0.818).abs() < 1e-3, "shoulder height");
    assert!((link(&spec, "upperarm.L").anchor[0] / 1.78 - 0.129).abs() < 1e-9, "half shoulder width");
    assert!((link(&spec, "shin.L").end[1] / 1.78 - 0.039).abs() < 1e-9, "ankle height");
    // de Leva's shares of the mass: thigh 14.16 %, head and neck together 6.94 %, foot and toes 1.37 %
    let m = |name: &str| link(&spec, name).mass / 75.0 * 100.0;
    assert!((m("thigh.L") - 14.16).abs() < 0.01 && (m("head") + m("neck") - 6.94).abs() < 0.01);
    assert!((m("foot.L") + m("toe.L") - 1.37).abs() < 0.01 && (m("pelvis") + m("spine") + m("chest") + 2.0 * m("clavicle.L") - 43.46).abs() < 0.01);
    // de Leva's centres: thigh 40.95 % down from the hip; head and neck together 50.02 % down from the crown
    let t = link(&spec, "thigh.L");
    assert!(((t.anchor[1] - t.com[1]) / (t.anchor[1] - t.end[1]) - 0.4095).abs() < 1e-9);
    let (hd, nk) = (link(&spec, "head"), link(&spec, "neck"));
    let both = (hd.com[1] * hd.mass + nk.com[1] * nk.mass) / (hd.mass + nk.mass);
    assert!(((1.78 - both) / (1.78 - nk.anchor[1]) - 0.5002).abs() < 1e-9);
    // a woman of the same height and mass: heavier thighs, lighter arms, weaker
    let woman = humanoid(&Anat::adult(1.78, 75.0, Sex::Female));
    assert!(link(&woman, "thigh.L").mass > link(&spec, "thigh.L").mass);
    assert!(link(&woman, "upperarm.L").mass < link(&spec, "upperarm.L").mass);
    assert!((link(&woman, "forearm.L").strength / link(&spec, "forearm.L").strength - 0.6).abs() < 1e-12);
    assert!((link(&woman, "thigh.L").strength / link(&spec, "thigh.L").strength - 0.7).abs() < 1e-12);
    // a heavier build at the same height is thicker, not longer
    let heavy = humanoid(&Anat::adult(1.78, 100.0, Sex::Male));
    let radius = |s: &BodySpec, name: &str| match link(s, name).shape {
        Shape::Capsule { r, .. } => r,
        _ => 0.0,
    };
    assert!(radius(&heavy, "thigh.L") > radius(&spec, "thigh.L") && heavy.leg() == spec.leg());
}

#[test]
fn limits_read_the_right_way() {
    let a = man();
    let spec = humanoid(&a);
    let env = envelope(&spec, &a);
    let ok = |role: &str, q: Q4| env.check_turn(role, q).ok;
    // straight from the body's own limit rows, in the angles of geom::split
    let within = |role: &str, q: Q4| {
        let l = link(&spec, role);
        let v = split(l.twist, q);
        (0..3).all(|row| v[row] >= l.limit[row][0] - 1e-9 && v[row] <= l.limit[row][1] + 1e-9)
    };
    // a thigh lifts forward by a NEGATIVE turn about x (+x is the figure's left)
    let lift = |d: f64| qaxis(X, -deg(d));
    assert!(qrot(lift(90.0), [0.0, -1.0, 0.0])[2] > 0.99, "a forward lift takes the leg to +z");
    for side in ["thigh.L", "thigh.R"] {
        assert!(ok(side, lift(100.0)) && within(side, lift(100.0)), "{side}: a forward lift of 100 degrees is inside");
        assert!(!ok(side, lift(150.0)) && !within(side, lift(150.0)), "{side}: 150 degrees is not");
        assert!(ok(side, lift(-20.0)) && !ok(side, lift(-45.0)), "{side}: back 20 yes, back 45 no");
        let v = env.check_turn(side, lift(150.0));
        assert!(qangle(v.clamped, lift(120.0)) < 1e-9 && (v.over_deg - 30.0).abs() < 1e-6, "{side}: {v:?}");
        assert!(v.why.contains(side) && v.why.contains("forward") && !v.hint.is_empty(), "{}", v.why);
    }
    // out to the side: the left leg by a positive turn about z, the right leg by a negative one
    assert!(qrot(qaxis(Z, deg(40.0)), [0.0, -1.0, 0.0])[0] > 0.0);
    assert!(ok("thigh.L", qaxis(Z, deg(40.0))) && !ok("thigh.R", qaxis(Z, deg(40.0))));
    assert!(ok("thigh.R", qaxis(Z, -deg(40.0))) && !ok("thigh.L", qaxis(Z, -deg(40.0))));
    // the elbow: 0 to 150 degrees about (-1, 0, 0), bending brings the forearm forward
    let elbow = |d: f64| qaxis([-1.0, 0.0, 0.0], deg(d));
    assert!(qrot(elbow(90.0), [0.0, -1.0, 0.0])[2] > 0.99);
    for side in ["forearm.L", "forearm.R"] {
        assert!(!ok(side, elbow(-10.0)), "{side}: an elbow of -10 degrees is not allowed");
        assert!(ok(side, elbow(0.0)) && ok(side, elbow(90.0)) && ok(side, elbow(149.0)) && !ok(side, elbow(160.0)));
        assert!(qangle(env.check_turn(side, elbow(-10.0)).clamped, IDENT) < 1e-9);
        assert_eq!(link(&spec, side).limit[0], [0.0, deg(150.0)]);
    }
    // the knee bends one way only: positive about (1, 0, 0), which takes the shin backward
    let knee = |d: f64| qaxis(X, deg(d));
    assert!(qrot(knee(90.0), [0.0, -1.0, 0.0])[2] < -0.99);
    for side in ["shin.L", "shin.R"] {
        assert!(ok(side, knee(90.0)) && ok(side, knee(134.0)) && !ok(side, knee(-10.0)) && !ok(side, knee(140.0)));
        assert_eq!(link(&spec, side).limit[0][0], 0.0);
    }
    // toes up is positive about (-1, 0, 0)
    assert!(qrot(qaxis([-1.0, 0.0, 0.0], 0.5), Z)[1] > 0.0);
    assert!(ok("toe.L", qaxis([-1.0, 0.0, 0.0], deg(60.0))) && !ok("toe.L", qaxis([-1.0, 0.0, 0.0], deg(80.0))));
    // arms: overhead forward is fine, behind the back is not; out to the side is + for the left, - for the right
    assert!(ok("upperarm.L", lift(170.0)) && ok("upperarm.L", lift(-50.0)) && !ok("upperarm.L", lift(-90.0)));
    assert!(ok("upperarm.L", qaxis(Z, deg(170.0))) && !ok("upperarm.R", qaxis(Z, deg(170.0))));
    assert!(ok("upperarm.R", qaxis(Z, -deg(170.0))) && !ok("upperarm.L", qaxis(Z, -deg(170.0))));
    // the trunk bends forward by a POSITIVE turn about x, and further forward than back
    assert!(qrot(qaxis(X, 0.5), Y)[2] > 0.0);
    assert!(ok("spine", qaxis(X, deg(45.0))) && !ok("spine", qaxis(X, -deg(45.0))));
    assert!(ok("head", qaxis(Y, deg(25.0))) && !ok("head", qaxis(Y, deg(40.0))));
    // the foot: toes down 45 yes, toes up 45 no
    assert!(qrot(qaxis(X, 0.5), Z)[1] < 0.0);
    assert!(ok("foot.L", qaxis(X, deg(45.0))) && !ok("foot.L", qaxis(X, -deg(45.0))));
    // the root is free
    assert!(ok("pelvis", qaxis([0.3, 0.5, 0.1], 3.0)));
}

#[test]
fn a_hinge_refuses_an_off_axis_turn_and_gives_the_nearest_allowed() {
    let a = man();
    let env = envelope(&humanoid(&a), &a);
    let axis = [-1.0, 0.0, 0.0];
    // the example of KATA.md: 25 degrees of side bend on the right forearm
    let v = env.check_turn("forearm.R", qaxis(Z, deg(25.0)));
    assert!(!v.ok && (v.over_deg - 25.0).abs() < 1e-6, "{v:?}");
    assert!(v.why.contains("forearm.R is a hinge") && v.why.contains("25 degrees") && v.hint.contains("hand"), "{} / {}", v.why, v.hint);
    assert!(qangle(v.clamped, IDENT) < 1e-9, "with no bend about its axis the nearest allowed turn is none");
    // a bend of 1 radian with 0.3 radians of side bend on top: the nearest allowed is the bend alone
    let v = env.check_turn("forearm.L", qmul(qaxis(Z, 0.3), qaxis(axis, 1.0)));
    assert!(!v.ok && qangle(v.clamped, qaxis(axis, 1.0)) < 1e-9, "{v:?}");
    assert!(env.check_turn("forearm.L", v.clamped).ok);
    // too far and off axis at once: back on the axis and back in range
    let v = env.check_turn("shin.L", qmul(qaxis(Y, 0.2), qaxis(X, 3.0)));
    assert!(!v.ok && qangle(v.clamped, qaxis(X, deg(135.0))) < 1e-9, "{v:?}");
    // a twist along the forearm is refused too (the hand carries the forearm's roll)
    assert!(!env.check_turn("forearm.L", qaxis(Y, 0.4)).ok);
    assert!(env.check_turn("hand.L", qaxis(Y, 0.4)).ok);
    // the same turn written with the other sign of the quaternion is the same turn
    let q = qaxis(axis, 1.2);
    assert!(env.check_turn("forearm.L", [-q[0], -q[1], -q[2], -q[3]]).ok);
    // bad input is answered, not panicked on
    let v = env.check_turn("forearm.L", [0.0; 4]);
    assert!(!v.ok && v.why.contains("not a turn"));
    assert!(!env.check_turn("forearm.L", [f64::NAN, 0.0, 0.0, 1.0]).ok);
    let v = env.check_turn("tail", IDENT);
    assert!(!v.ok && v.why.contains("tail") && v.hint.contains("thigh.L"), "{} / {}", v.why, v.hint);
}

#[test]
fn every_role_has_a_prior() {
    let a = man();
    let spec = humanoid(&a);
    let mut names = roles();
    for side in [Side::Left, Side::Right] {
        for d in &hand(0.19, side).digits {
            names.extend(d.joints.iter().map(|j| j.name.clone()));
        }
    }
    assert_eq!(names.len(), 21 + 2 * 19);
    for role in &names {
        let p = prior(role, &a).unwrap_or_else(|| panic!("no prior for {role}"));
        assert!(["hinge", "ball", "saddle", "condyloid"].contains(&p.kind), "{role}: kind {}", p.kind);
        assert!((len(p.axis) - 1.0).abs() < 1e-9, "{role}: axis {:?}", p.axis);
        for row in 0..3 {
            assert!(p.range[row][0] <= p.range[row][1] && p.range[row][0] >= -PI && p.range[row][1] <= PI, "{role} row {row}");
        }
        assert!(p.strength > 0.0 || role == "pelvis", "{role}: strength {}", p.strength);
    }
    // the body's links carry exactly their priors
    for l in &spec.links {
        let p = prior(&l.name, &a).unwrap();
        assert_eq!(l.limit, p.range, "{}", l.name);
        assert_eq!(l.strength, p.strength, "{}", l.name);
    }
    for (role, axis) in [("forearm.L", [-1.0, 0.0, 0.0]), ("shin.R", [1.0, 0.0, 0.0]), ("toe.L", [-1.0, 0.0, 0.0])] {
        let p = prior(role, &a).unwrap();
        assert!(p.kind == "hinge" && p.axis == axis && p.range[0][1] > 1.0 && p.range[1] == [0.0, 0.0], "{role}: {p:?}");
    }
    // the example of KATA.md: the right elbow is a hinge about (-1, 0, 0), 0 to 150 degrees, 72 N·m
    let p = prior("forearm.R", &a).unwrap();
    assert!(p.range[0][0] == 0.0 && (p.range[0][1].to_degrees() - 150.0).abs() < 1e-9 && p.strength == 72.0, "{p:?}");
    for (role, kind) in [("digit.index.3.L", "hinge"), ("digit.ring.2.R", "hinge"), ("digit.index.1.L", "condyloid"), ("digit.thumb.1.R", "saddle"), ("digit.pinky.0.L", "saddle"), ("digit.thumb.3.L", "hinge"), ("thigh.L", "ball")] {
        assert_eq!(prior(role, &a).unwrap().kind, kind, "{role}");
    }
    for role in ["tail", "thigh", "spine.L", "digit.index.7.L", "digit.thumb.0.L", "digit.index.1", "digit.toe.1.L", ""] {
        assert!(prior(role, &a).is_none(), "\"{role}\" is not a joint");
    }
}

#[test]
fn get_and_set_reach_every_number() {
    let mut a = man();
    let keys = Anat::keys();
    assert!(keys.len() > 100 && keys.iter().any(|k| k == "len.thigh") && keys.iter().any(|k| k == "range.thigh.L.x.lo"));
    let before = humanoid(&a);
    for k in &keys {
        let v = a.get(k).unwrap_or_else(|| panic!("get {k}"));
        assert!(v.is_finite(), "{k}");
        // writing back what was read changes nothing
        a.set(k, v).unwrap_or_else(|e| panic!("set {k}: {e}"));
    }
    assert_eq!(humanoid(&a), before);
    assert_eq!((a.get("stature"), a.get("mass"), a.get("sex")), (Some(1.78), Some(75.0), Some(0.0)));
    assert_eq!(a.get("len.thigh"), Some(0.245));
    assert_eq!(a.get("range.forearm.R.x.hi"), Some(deg(150.0)));
    assert_eq!(a.get("strength.forearm.R"), Some(72.0));

    let mut a = man();
    a.set("stature", 1.90).unwrap();
    assert_eq!(humanoid(&a).stature, 1.90);
    a.set("len.thigh", 0.30).unwrap();
    let b = humanoid(&a);
    let thigh = link(&b, "thigh.L");
    assert!(dist(thigh.anchor, thigh.end) / 1.90 > 0.28, "a longer thigh");
    assert!((low_high(&link(&b, "head").shape).1 - 1.90).abs() < 1e-9, "and still 1.90 tall");
    a.set("range.forearm.R.x.hi", 2.0).unwrap();
    a.set("strength.thigh.L", 123.0).unwrap();
    a.set("foot.heel", 0.25).unwrap();
    let b = humanoid(&a);
    assert_eq!(link(&b, "forearm.R").limit[0], [0.0, 2.0]);
    assert_eq!(link(&b, "forearm.L").limit[0], [0.0, deg(150.0)]);
    assert_eq!((link(&b, "thigh.L").strength, a.get("strength.thigh.L")), (123.0, Some(123.0)));
    assert!(link(&b, "thigh.R").strength != 123.0);
    let foot = link(&b, "foot.L");
    assert!((foot.contacts[0].at[2] + 0.25 * 0.152 * 1.90).abs() < 1e-9, "the heel is a quarter of the foot behind the ankle");
    assert_eq!(a.get("range.forearm.R.x.hi"), Some(2.0));
    assert!(a.tweak.contains_key("foot.heel"));
    a.set("sex", 1.0).unwrap();
    assert!(a.sex == Sex::Female && a.get("sex") == Some(1.0));
    // bounds given the wrong way round are put in order
    a.set("range.neck.x.lo", 0.3).unwrap();
    a.set("range.neck.x.hi", 0.1).unwrap();
    assert_eq!(prior("neck", &a).unwrap().range[0], [0.1, 0.3]);

    // what is refused, and that a refusal changes nothing
    let kept = a.clone();
    let e = a.set("nonsense", 1.0).unwrap_err();
    assert!(e.contains("nonsense") && e.contains("len.thigh") && e.contains("range.<role>") && e.contains("thigh.L"), "{e}");
    for (k, v) in [("stature", 5.0), ("stature", f64::NAN), ("mass", 2.0), ("sex", 0.5), ("len.thigh", -1.0), ("range.thigh.L.x.lo", 9.0), ("range.forearm.L.y.lo", 0.1), ("range.pelvis.x.lo", 0.0), ("strength.pelvis", 1.0), ("strength.thigh.L", -5.0), ("strength.tail", 5.0), ("range.thigh.L.w.lo", 0.0)] {
        let e = a.set(k, v).unwrap_err();
        assert!(e.contains(k), "{k}: {e}");
    }
    assert_eq!(a, kept);
    for k in ["nonsense", "range.forearm.L.y.lo", "strength.pelvis", "range.thigh.x.lo", ""] {
        assert!(a.get(k).is_none(), "{k}");
    }
    // numbers put straight into the public fields are made safe, not panicked on
    let odd = Anat { stature: f64::NAN, mass: -5.0, sex: Sex::Male, tweak: Default::default() };
    humanoid(&odd).check().unwrap();
    let odd = Anat::adult(f64::INFINITY, 1e9, Sex::Female);
    assert!(odd.stature.is_finite() && odd.mass <= 300.0);
}

#[test]
fn default_muscles_carry_the_body() {
    let a = man();
    let spec = humanoid(&a);
    let g = gains(&spec);
    assert_eq!(g.len(), 21);
    assert_eq!(g[0], (0.0, 0.0, 0.0), "the root has no muscle");
    for (l, m) in spec.links.iter().zip(&g).skip(1) {
        assert!(m.0 > 0.0 && m.1 > 0.0 && m.2 > 0.0, "{}: {m:?}", l.name);
        assert!(l.kp == m.0 && l.kd == m.1 && (l.strength - m.2).abs() < 1e-9 * m.2, "{}: a man's body carries the defaults", l.name);
        let f = if ["clavicle", "upperarm", "forearm", "hand"].iter().any(|b| l.name.starts_with(b)) { 4.0 } else { 3.0 };
        assert!((m.1 - m.0 / (PI * f)).abs() < 1e-9 * m.0, "{}: kd is kp / (pi f)", l.name);
        assert!(m.0 > 19.999, "{}: no joint is softer than 20 N·m per radian", l.name);
    }
    // an ankle is stiff enough to stand on: two of them give 3 times what the weight above needs
    let c = com(&spec);
    let ankle = link(&spec, "foot.L");
    let topple = spec.mass * 9.81 * (c[1] - ankle.anchor[1]);
    assert!(2.0 * ankle.kp > 2.9 * topple, "ankle kp {} against {topple}", ankle.kp);
    assert!(link(&spec, "shin.L").kp > 300.0 && link(&spec, "thigh.L").kp > 500.0 && link(&spec, "spine").kp > 500.0);
    // the hip swings the leg at 3 cycles a second: kp = (2 pi 3)^2 times the leg's inertia about the hip
    let hip = link(&spec, "thigh.L");
    let inertia = hip.kp / (2.0 * PI * 3.0).powi(2);
    assert!(inertia > 1.5 && inertia < 4.5, "leg inertia about the hip {inertia}");
    // a bigger body has stronger and stiffer joints
    let small = humanoid(&Anat::adult(1.60, 55.0, Sex::Male));
    let big = humanoid(&Anat::adult(1.90, 95.0, Sex::Male));
    for i in 1..21 {
        assert!(big.links[i].kp > small.links[i].kp && big.links[i].strength > small.links[i].strength, "{}", big.links[i].name);
    }
    let ratio = big.links[13].strength / small.links[13].strength;
    assert!((ratio - (95.0 * 1.90) / (55.0 * 1.60)).abs() < 1e-9, "strength goes with mass times height");
    // gains know only the body: a woman's body gets a man's strength there, her own in the body itself
    let w = humanoid(&Anat::adult(1.70, 62.0, Sex::Female));
    let gw = gains(&w);
    assert!((w.links[13].strength / gw[13].2 - 0.7).abs() < 1e-12 && (w.links[7].strength / gw[7].2 - 0.6).abs() < 1e-12);
    assert!(gains(&BodySpec { name: "none".into(), links: vec![], stature: 0.0, mass: 0.0 }).is_empty());
}

#[test]
fn volumes_find_and_clear_an_arm_pushed_through_the_chest() {
    for a in people() {
        let spec = humanoid(&a);
        assert!(collide(&spec, &Pose::rest(&spec)).is_empty(), "the rest pose has no hits");
    }
    let spec = humanoid(&man());
    let rest = Pose::rest(&spec);
    let (ua, chest) = (spec.find("upperarm.L").unwrap(), spec.find("chest").unwrap());
    // the left arm swung 52 degrees across, into the body
    let mut pose = rest.clone();
    pose.rot[ua] = qaxis(Z, -0.9);
    let hits = collide(&spec, &pose);
    assert!(hits.iter().any(|h| h.a == chest && h.b == ua && h.depth > 0.03), "the upper arm is in the chest: {hits:?}");
    assert!(hits.windows(2).all(|w| w[0].depth >= w[1].depth), "deepest first");
    for h in &hits {
        assert!(h.a < h.b && h.depth > 0.0 && spec.links[h.b].parent != Some(h.a));
        assert!(!spec.links[h.a].name.starts_with("clavicle") && !spec.links[h.b].name.starts_with("clavicle"));
    }
    let (free, left) = clear(&spec, &pose);
    assert!(left.is_empty(), "still hitting: {left:?}");
    assert!(collide(&spec, &free).is_empty());
    for i in 0..spec.links.len() {
        if i != ua {
            assert_eq!(free.rot[i], pose.rot[i], "only the shoulder gives way");
        }
    }
    let (was, now) = (qangle(IDENT, pose.rot[ua]), qangle(IDENT, free.rot[ua]));
    assert!(now < was && now > 0.005, "the arm comes out only as far as it must: {now} rad from rest, was {was}");
    // the arm came back the way it went in: still in the plane of the body
    assert!(qrot(free.rot[ua], [0.0, -1.0, 0.0])[2].abs() < 1e-6);
    // a free pose is left alone
    let mut wave = rest.clone();
    wave.rot[ua] = qaxis(Z, 2.0);
    wave.rot[spec.find("thigh.R").unwrap()] = qaxis(X, -0.6);
    assert!(collide(&spec, &wave).is_empty());
    assert_eq!(clear(&spec, &wave), (wave.clone(), vec![]));
    // crossed legs are found, and the leg that moved is the one that gives way
    let th = spec.find("thigh.R").unwrap();
    let mut cross_legs = rest.clone();
    cross_legs.rot[th] = qaxis(Z, 0.5);
    assert!(collide(&spec, &cross_legs).iter().any(|h| spec.links[h.a].name.ends_with(".L") && spec.links[h.b].name.ends_with(".R")));
    let (uncrossed, left) = clear(&spec, &cross_legs);
    assert!(left.is_empty() && uncrossed.rot[spec.find("thigh.L").unwrap()] == IDENT && qangle(IDENT, uncrossed.rot[th]) < 0.5);
    // a pose with too few turns, or none, is answered and not panicked on
    let short = Pose { root: rest.root, rot: vec![] };
    assert!(collide(&spec, &short).is_empty());
    assert_eq!(clear(&spec, &short).0.rot.len(), 21);
}

#[test]
fn the_standard_hand_is_a_hand() {
    for (side, tag, nx) in [(Side::Left, ".L", -1.0), (Side::Right, ".R", 1.0)] {
        for length in [0.16, 0.192, 0.21] {
            let h = hand(length, side);
            assert_eq!(h.digits.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(), ["thumb", "index", "middle", "ring", "pinky"]);
            assert_eq!(h.digits.iter().map(|d| d.joints.len()).collect::<Vec<_>>(), [3, 4, 4, 4, 4]);
            assert!(h.normal == [nx, 0.0, 0.0] && h.across == Z && h.length == length && h.side == side);
            assert!((len(h.digits[2].tip) - length).abs() < 1e-12, "wrist to the middle fingertip is the hand's length");
            assert!(dot(h.palm, h.normal) > 0.0 && h.palm[1] < 0.0);
            let rest = HandPose::rest(&h);
            for (d, dg) in h.digits.iter().enumerate() {
                assert_eq!(dg.palm_bone, d > 0);
                for (k, j) in dg.joints.iter().enumerate() {
                    assert_eq!(j.name, format!("digit.{}.{}{tag}", dg.name, k + if d == 0 { 1 } else { 0 }));
                    assert!((len(j.flex) - 1.0).abs() < 1e-12 && j.r > 0.0);
                    assert!(j.flex_range[0] <= 0.0 && j.flex_range[1] > 0.0, "{}", j.name);
                    if len(j.spread) > 0.5 {
                        assert!((len(j.spread) - 1.0).abs() < 1e-12 && dot(j.flex, j.spread).abs() < 1e-12, "{}: bend and spread axes are square", j.name);
                        assert!(j.spread_range[0] < 0.0 && j.spread_range[1] > 0.0);
                    } else {
                        assert!(j.spread == ZERO && j.spread_range == [0.0, 0.0], "{} is a hinge", j.name);
                    }
                }
                let pts = finger_points(&h, &rest, d);
                assert_eq!(pts.len(), dg.joints.len() + 1);
                assert!(dist(*pts.last().unwrap(), dg.tip) < 1e-12 && pts[0] == dg.joints[0].at);
                assert!(pts.windows(2).all(|w| w[1][1] < w[0][1]), "{} runs down the hand", dg.name);
                // a positive bend at any joint moves the fingertip toward the palm side
                for k in 0..dg.joints.len() {
                    let mut p = rest.clone();
                    p.rot[d][k] = qaxis(dg.joints[k].flex, 0.3);
                    let moved = sub(*finger_points(&h, &p, d).last().unwrap(), dg.tip);
                    assert!(len(moved) > 1e-4 && dot(moved, h.normal) > 0.5 * len(moved), "{} bends away from the palm: {moved:?}", dg.joints[k].name);
                    // a positive spread moves a finger away from the middle finger, the thumb away from the palm
                    if len(dg.joints[k].spread) > 0.5 {
                        p.rot[d][k] = qaxis(dg.joints[k].spread, 0.2);
                        let moved = sub(*finger_points(&h, &p, d).last().unwrap(), dg.tip);
                        let away = match d {
                            0 => unit(add(scale(h.normal, 0.8), scale(h.across, 0.6))),
                            1 | 2 => h.across,
                            _ => scale(h.across, -1.0),
                        };
                        assert!(dot(moved, away) > 0.5 * len(moved), "{} spreads the wrong way: {moved:?}", dg.joints[k].name);
                    }
                }
            }
            // the fingers curl about roughly -z on a left hand and +z on a right hand (the kit's axes)
            for dg in &h.digits[1..] {
                assert!(dg.joints.iter().all(|j| j.flex[2] * nx > 0.9), "{}: {:?}", dg.name, dg.joints[1].flex);
            }
            // Buchholz's shares: the index finger's first bone 0.245, the thumb's last 0.158 of the hand
            let (thumb, index, pinky) = (&h.digits[0], &h.digits[1], &h.digits[4]);
            assert!((dist(index.joints[1].at, index.joints[2].at) / length - 0.245).abs() < 1e-12);
            assert!((dist(thumb.joints[2].at, thumb.tip) / length - 0.158).abs() < 1e-12);
            // the index side is forward (the thumb leads), the little finger is shortest
            assert!(index.joints[1].at[2] > pinky.joints[1].at[2] && thumb.tip[2] > index.joints[1].at[2]);
            assert!(len(pinky.tip) < len(index.tip) && len(index.tip) < length);
        }
    }
    // the right hand is the left hand in a mirror; an axis mirrors as a turn does (x stays, y and z flip)
    let (l, r) = (hand(0.19, Side::Left), hand(0.19, Side::Right));
    let flip = |v: V3| [v[0], -v[1], -v[2]];
    assert!(dist(mirror(l.palm), r.palm) < 1e-12);
    for (dl, dr) in l.digits.iter().zip(&r.digits) {
        assert!(dist(mirror(dl.tip), dr.tip) < 1e-12);
        for (jl, jr) in dl.joints.iter().zip(&dr.joints) {
            assert!(dist(mirror(jl.at), jr.at) < 1e-12 && dist(flip(jl.flex), jr.flex) < 1e-12 && dist(flip(jl.spread), jr.spread) < 1e-12, "{}", jl.name);
            assert!(jl.flex_range == jr.flex_range && jl.spread_range == jr.spread_range && jl.r == jr.r);
        }
    }
    assert_eq!(hand(f64::NAN, Side::Left), hand(-1.0, Side::Left));
    assert!(finger_points(&l, &HandPose::rest(&l), 9).is_empty());
}

#[test]
fn every_synergy_stays_inside_the_ranges() {
    let names: Vec<&str> = SYNERGIES.iter().map(|s| s.name).collect();
    assert_eq!(names, ["relaxed", "open", "spread", "fist", "point", "pinch", "hook", "knife", "cup"]);
    let a = man();
    let env = envelope(&humanoid(&a), &a);
    for (i, side) in [Side::Left, Side::Right].into_iter().enumerate() {
        let h = &env.hands[i];
        assert_eq!(h.side, side);
        for s in SYNERGIES.iter() {
            assert_eq!(synergy(s.name), Some(s));
            assert_eq!(s.angles[0][0], [0.0, 0.0], "the thumb has no joint 0");
            let pose = hand_pose(h, &[(s.name, 1.0)]);
            for (d, dg) in h.digits.iter().enumerate() {
                for (k, j) in dg.joints.iter().enumerate() {
                    let [bend, spread] = s.angles[d][k + if d == 0 { 1 } else { 0 }];
                    assert!(bend >= j.flex_range[0] - 1e-9 && bend <= j.flex_range[1] + 1e-9, "{} {}: bend {bend} outside {:?}", s.name, j.name, j.flex_range);
                    assert!(spread >= j.spread_range[0] - 1e-9 && spread <= j.spread_range[1] + 1e-9, "{} {}: spread {spread} outside {:?}", s.name, j.name, j.spread_range);
                    // so the pose is exactly the table's angles (bend, then spread), and the envelope agrees
                    let want = if len(j.spread) > 0.5 { qmul(qaxis(j.spread, spread), qaxis(j.flex, bend)) } else { qaxis(j.flex, bend) };
                    assert!(qangle(pose.rot[d][k], want) < 1e-9, "{} {}", s.name, j.name);
                    let v = env.check_turn(&j.name, pose.rot[d][k]);
                    assert!(v.ok, "{} {}: {}", s.name, j.name, v.why);
                }
            }
        }
    }
    let h = &env.hands[0];
    assert!(synergy("claw").is_none());
    // relaxed is the resting hand: a curl that grows from the index to the little finger, never flat
    let relaxed = synergy("relaxed").unwrap();
    let curl = |d: usize| relaxed.angles[d][1][0] + relaxed.angles[d][2][0] + relaxed.angles[d][3][0];
    assert!(curl(1) > 0.5 && curl(1) < curl(2) && curl(2) < curl(3) && curl(3) < curl(4));
    assert!(relaxed.angles[0][1][0] > 0.1 && relaxed.angles[0][1][1] < 0.0, "the thumb is a little across");
    // no weights = relaxed; unknown names and bad weights are left out; what is missing up to 1 is relaxed
    assert_eq!(hand_pose(h, &[]), hand_pose(h, &[("relaxed", 1.0)]));
    assert_eq!(hand_pose(h, &[("no such shape", 1.0), ("fist", f64::NAN), ("open", -2.0)]), hand_pose(h, &[]));
    assert_ne!(hand_pose(h, &[]), HandPose::rest(h));
    let half = hand_pose(h, &[("fist", 0.5)]);
    let knuckle = &h.digits[1].joints[1];
    assert!(qangle(half.rot[1][1], qaxis(knuckle.flex, 0.5 * 1.50 + 0.5 * 0.30)) < 1e-9);
    // a fist brings the fingertips to the palm
    let tip_to_palm = |pose: &HandPose, d: usize| dist(*finger_points(h, pose, d).last().unwrap(), h.palm);
    let (open, fist) = (hand_pose(h, &[("open", 1.0)]), hand_pose(h, &[("fist", 1.0)]));
    for d in 1..5 {
        assert!(tip_to_palm(&fist, d) < 0.5 * tip_to_palm(&open, d), "{}", h.digits[d].name);
    }
    // a pinch brings the pads of the thumb and the index finger together (not through each other, not
    // more than a centimetre apart); in a fist the thumb lies outside the fingers
    let tip = |pose: &HandPose, d: usize| *finger_points(h, pose, d).last().unwrap();
    let pinch = hand_pose(h, &[("pinch", 1.0)]);
    let pads = h.digits[0].joints[2].r + h.digits[1].joints[3].r;
    let apart = dist(tip(&pinch, 0), tip(&pinch, 1));
    assert!(apart > 0.25 * pads && apart < pads + 0.012, "pinch: the two tips are {apart} m apart, their pads take {pads}");
    assert!(tip_to_palm(&fist, 0) > tip_to_palm(&fist, 1), "in a fist the thumb lies outside the fingers");
    // weights beyond 1 are held inside the ranges
    let big = hand_pose(h, &[("fist", 3.0), ("spread", 2.0)]);
    for (d, dg) in h.digits.iter().enumerate() {
        for (k, j) in dg.joints.iter().enumerate() {
            let v = env.check_turn(&j.name, big.rot[d][k]);
            assert!(v.ok, "{}: {}", j.name, v.why);
        }
    }
    // finger joints through the envelope: an end joint is a hinge, a knuckle bends and spreads, none twists
    let end = &h.digits[1].joints[3];
    let v = env.check_turn("digit.index.3.L", qaxis(h.normal, 0.3));
    assert!(!v.ok && v.why.contains("hinge") && qangle(v.clamped, IDENT) < 1e-9, "{v:?}");
    assert!(env.check_turn("digit.index.3.L", qaxis(end.flex, 0.5)).ok);
    let v = env.check_turn("digit.index.3.L", qaxis(end.flex, 2.0));
    assert!(!v.ok && qangle(v.clamped, qaxis(end.flex, deg(80.0))) < 1e-9, "{v:?}");
    assert!(env.check_turn("digit.index.1.L", qmul(qaxis(knuckle.spread, 0.2), qaxis(knuckle.flex, 1.0))).ok);
    let v = env.check_turn("digit.index.1.L", qaxis([0.0, -1.0, 0.0], 0.4));
    assert!(!v.ok && v.why.contains("does not twist"), "{v:?}");
    let v = env.check_turn("digit.index.1.L", qaxis(knuckle.spread, 0.6));
    assert!(!v.ok && v.why.contains("spread") && qangle(v.clamped, qaxis(knuckle.spread, deg(20.0))) < 1e-9, "{v:?}");
}

#[test]
fn the_envelope_holds_a_rig_to_the_human_range() {
    let a = man();
    let std = humanoid(&a);
    let env = envelope(&std, &a);
    assert_eq!(env.joints.len(), 21);
    for (j, l) in env.joints.iter().zip(&std.links) {
        let p = prior(&l.name, &a).unwrap();
        assert!(j.role == l.name && j.offset == IDENT);
        match &l.joint {
            Joint::Free => assert_eq!(j.kind, "free"),
            Joint::Hinge { axis } => assert!(j.kind == "hinge" && j.axis == *axis && j.range[0] == p.range[0], "{j:?}"),
            Joint::Ball => assert!(j.kind == "ball" && j.range == p.range && j.twist == l.twist, "{j:?}"),
        }
    }
    assert!(env.fit.score == 1.0 && env.fit.notes.is_empty() && env.fit.rows.len() == 21);
    assert!(env.fit.rows.iter().all(|r| (r.ratio - 1.0).abs() < 1e-12 && r.note.is_none()));
    let at = |n: &str| std.find(n).unwrap();

    // a rig: wider than a human at the hip and the elbow, narrower at the knee, no limits on the right arm
    let mut rig = std.clone();
    rig.name = "rig".into();
    rig.links[at("thigh.L")].limit[0] = [-3.0, 1.0];
    rig.links[at("forearm.L")].limit[0] = [-0.3, 3.0];
    rig.links[at("shin.L")].limit[0] = [0.0, 1.5];
    rig.links[at("upperarm.R")].limit = [[0.0, 0.0]; 3];
    let e = envelope(&rig, &a);
    let r = |n: &str| e.joint(n).unwrap().range;
    assert!((r("thigh.L")[0][0] + 1.15 * deg(120.0)).abs() < 1e-12 && (r("thigh.L")[0][1] - 1.15 * deg(30.0)).abs() < 1e-12, "never wider than a human times 1.15");
    assert_eq!(r("thigh.L")[1], std.links[at("thigh.L")].limit[1]);
    assert!(r("forearm.L")[0][0] == 0.0 && (r("forearm.L")[0][1] - 3.0).abs() < 1e-12, "{:?}", r("forearm.L"));
    assert_eq!(r("shin.L")[0], [0.0, 1.5], "the rig's own narrower range stands");
    assert_eq!(r("upperarm.R"), prior("upperarm.R", &a).unwrap().range, "no limit of its own: the human range");
    assert!(e.check_turn("thigh.L", qaxis(X, -deg(135.0))).ok && !e.check_turn("thigh.L", qaxis(X, -deg(140.0))).ok);
    assert!(!e.check_turn("shin.L", qaxis(X, 1.6)).ok);

    // a rig with forearms 30 % too long: the fit says so in a plain sentence
    let mut long = std.clone();
    let fa = at("forearm.L");
    long.links[fa].end = add(long.links[fa].end, scale(sub(long.links[fa].end, long.links[fa].anchor), 0.3));
    let fit = envelope(&long, &a).fit;
    let row = fit.rows.iter().find(|r| r.role == "forearm.L").unwrap();
    assert!((row.ratio - 1.3).abs() < 1e-9 && (row.off_pct - 30.0).abs() < 1e-6);
    let note = row.note.as_ref().unwrap();
    assert!(note.contains("forearm.L") && note.contains("30 % longer"), "{note}");
    assert!(fit.notes == vec![note.clone()] && fit.score < 1.0 && fit.score > 0.8, "{fit:?}");

    // a rig that rests with its left arm straight out to the side: held to the human range all the same
    let mut tpose = std.clone();
    let ua = at("upperarm.L");
    let l = dist(tpose.links[ua].anchor, tpose.links[ua].end);
    tpose.links[ua].end = add(tpose.links[ua].anchor, [l, 0.0, 0.0]);
    tpose.links[ua].twist = 0;
    let e = envelope(&tpose, &a);
    let j = e.joint("upperarm.L").unwrap();
    assert!(j.twist == 1 && qangle(j.offset, qaxis(Z, deg(90.0))) < 1e-9, "{j:?}");
    assert!(e.check_turn("upperarm.L", IDENT).ok, "resting straight out is 90 degrees to the side for a human");
    assert!(e.check_turn("upperarm.L", qaxis(Z, deg(80.0))).ok && !e.check_turn("upperarm.L", qaxis(Z, deg(100.0))).ok);
    assert!(e.check_turn("upperarm.L", qaxis(Z, -deg(90.0))).ok, "down at the side is where a human's arm rests");
    let v = e.check_turn("upperarm.L", qaxis(Z, -deg(150.0)));
    assert!(!v.ok && qangle(v.clamped, qaxis(Z, -deg(130.0))) < 1e-9 && (v.over_deg - 20.0).abs() < 1e-6, "{v:?}");
    // the same rig has a ball where a human has a hinge (the elbow), resting straight out too: it is held
    // as the human hinge, with the axis carried over to the way the rig's forearm rests (bending forward)
    let fa = at("forearm.L");
    let fl = dist(tpose.links[fa].anchor, tpose.links[fa].end);
    tpose.links[fa].joint = Joint::Ball;
    tpose.links[fa].end = add(tpose.links[fa].anchor, [fl, 0.0, 0.0]);
    tpose.links[fa].twist = 0;
    let e = envelope(&tpose, &a);
    let j = e.joint("forearm.L").unwrap();
    assert!(j.kind == "hinge" && dist(j.axis, [0.0, -1.0, 0.0]) < 1e-9 && j.range[0] == [0.0, deg(150.0)], "{j:?}");
    assert!(qrot(qaxis(j.axis, 1.0), X)[2] > 0.8, "a positive bend brings the forearm forward");
    assert!(e.check_turn("forearm.L", qaxis(j.axis, 1.0)).ok && !e.check_turn("forearm.L", qaxis([-1.0, 0.0, 0.0], 1.0)).ok);

    // a whole pose held to the envelope
    let mut pose = Pose::rest(&std);
    pose.rot[at("shin.R")] = qaxis(X, -0.4);
    pose.rot[at("forearm.L")] = qaxis(Z, 0.5);
    pose.rot[at("thigh.L")] = qaxis(X, -1.0);
    let (held, pulled, worst) = env.hold(&pose);
    assert!(pulled == 2 && (worst - 0.5f64.to_degrees()).abs() < 1e-6, "{pulled} joints, worst {worst}");
    assert_eq!(held.rot[at("thigh.L")], pose.rot[at("thigh.L")]);
    assert!(qangle(held.rot[at("shin.R")], IDENT) < 1e-9 && qangle(held.rot[at("forearm.L")], IDENT) < 1e-9);
    for (i, l) in std.links.iter().enumerate() {
        assert!(env.check_turn(&l.name, held.rot[i]).ok, "{}", l.name);
    }
    assert_eq!(env.hold(&held), (held.clone(), 0, 0.0));
}

#[test]
fn the_same_input_gives_the_same_output() {
    for a in people() {
        let (x, y) = (humanoid(&a), humanoid(&a.clone()));
        assert_eq!(x, y);
        assert_eq!(gains(&x), gains(&y));
        assert_eq!(envelope(&x, &a), envelope(&y, &a));
    }
    assert_eq!(hand(0.19, Side::Right), hand(0.19, Side::Right));
    assert_eq!(Anat::keys(), Anat::keys());
}

/// A random pose of the arms and legs with the trunk at rest: each shoulder and hip angle anywhere up to
/// 70 % of the way to either end of its range, elbows and knees anywhere in theirs
fn random_limb_pose(spec: &BodySpec, rng: &mut Rng) -> Pose {
    let mut pose = Pose::rest(spec);
    for name in ["upperarm.L", "upperarm.R", "thigh.L", "thigh.R"] {
        let i = spec.find(name).unwrap();
        let l = &spec.links[i];
        let v = [0, 1, 2].map(|row| {
            let t = rng.unit();
            0.7 * (l.limit[row][0] * (1.0 - t) + l.limit[row][1] * t)
        });
        pose.rot[i] = join(l.twist, v);
    }
    for name in ["forearm.L", "forearm.R", "shin.L", "shin.R"] {
        let i = spec.find(name).unwrap();
        let l = &spec.links[i];
        if let Joint::Hinge { axis } = &l.joint {
            pose.rot[i] = qaxis(*axis, rng.range(l.limit[0][0], l.limit[0][1]));
        }
    }
    pose
}

#[test]
fn clear_frees_random_poses_of_the_arms_and_legs() {
    let a = man();
    let spec = humanoid(&a);
    let env = envelope(&spec, &a);
    let mut rng = Rng::new(11);
    let mut with_hits = 0;
    for k in 0..400 {
        let pose = random_limb_pose(&spec, &mut rng);
        assert_eq!(env.hold(&pose).1, 0, "pose {k} is inside every joint's range");
        if collide(&spec, &pose).is_empty() {
            continue;
        }
        with_hits += 1;
        let (free, left) = clear(&spec, &pose);
        assert!(left.is_empty() && collide(&spec, &free).is_empty(), "pose {k}: still hitting {left:?}");
        for (i, l) in spec.links.iter().enumerate() {
            if !l.name.starts_with("upperarm") && !l.name.starts_with("thigh") {
                assert_eq!(free.rot[i], pose.rot[i], "pose {k}: {} was turned, only shoulders and hips may be", l.name);
            }
        }
        assert_eq!(clear(&spec, &pose).0, free, "pose {k}: the same pose gives the same answer");
        // what is free already is not touched again
        assert_eq!(clear(&spec, &free), (free.clone(), vec![]));
    }
    assert!(with_hits > 100, "only {with_hits} of the 400 poses had hits");
}

/// Writes what was measured to target/tmp/anat_numbers.txt (the numbers of the builder's report)
#[test]
fn numbers() {
    use std::fmt::Write as _;
    let a = man();
    let spec = humanoid(&a);
    let mut s = String::new();
    let c = com(&spec);
    let (foot, toe) = (link(&spec, "foot.L"), link(&spec, "toe.L"));
    let (heel, ball, tip) = (foot.contacts[0].at[2], foot.contacts[2].at[2], toe.end[2]);
    writeln!(s, "ANAT numbers (a man of 1.78 m and 75 kg unless said)").unwrap();
    writeln!(s, "links {}, ways to move {}, keys {}", spec.links.len(), spec.dof(), Anat::keys().len()).unwrap();
    writeln!(s, "leg {:.4} m; centre of mass x {:.5} y {:.4} ({:.3} of the height) z {:.5}", spec.leg(), c[0], c[1], c[1] / 1.78, c[2]).unwrap();
    writeln!(s, "sole: heel z {heel:.4}, ball z {ball:.4}, toe tip z {tip:.4}; middle of the sole (heel to ball) z {:.4}", foot.point[2]).unwrap();
    writeln!(s, "balance: centre of mass is {:+.2} cm from the middle of the soles (heel to ball), {:+.2} cm from the middle heel to toe tip, {:.1} cm in front of the heels", (c[2] - foot.point[2]) * 100.0, (c[2] - 0.5 * (heel + tip)) * 100.0, (c[2] - heel) * 100.0).unwrap();
    let (mut worst, mut count) = (0.0f64, 0);
    for p in people() {
        let b = humanoid(&p);
        worst = worst.max((com(&b)[2] - link(&b, "foot.L").point[2]).abs());
        count += 1;
    }
    writeln!(s, "largest |centre of mass - middle of the soles| over {count} people (1.50..2.00 m, both sexes): {:.2} cm", worst * 100.0).unwrap();
    writeln!(s, "link            len_m   r_m  mass_kg      kp      kd strength  limits_deg(x y z)").unwrap();
    for l in &spec.links {
        let lim: Vec<String> = l.limit.iter().map(|r| format!("[{:.0} {:.0}]", r[0].to_degrees(), r[1].to_degrees())).collect();
        let r = match &l.shape {
            Shape::Capsule { r, .. } | Shape::Ball { r, .. } => *r,
            Shape::Box { lo, hi } => 0.5 * (hi[0] - lo[0]),
        };
        writeln!(s, "{:<14} {:.4} {:.3} {:8.3} {:7.1} {:7.2} {:8.1}  {}", l.name, dist(l.anchor, l.end), r, l.mass, l.kp, l.kd, l.strength, lim.join(" ")).unwrap();
    }
    let w = humanoid(&Anat::adult(1.65, 60.0, Sex::Female));
    writeln!(s, "a woman of 1.65 m and 60 kg: hip kp {:.0} strength {:.0}, elbow kp {:.1} strength {:.1}, ankle kp {:.0}", w.links[13].kp, w.links[13].strength, w.links[7].kp, w.links[7].strength, w.links[15].kp).unwrap();
    // volumes
    let ua = spec.find("upperarm.L").unwrap();
    let mut pose = Pose::rest(&spec);
    pose.rot[ua] = qaxis(Z, -0.9);
    let hits = collide(&spec, &pose);
    let (free, left) = clear(&spec, &pose);
    writeln!(s, "arm swung 0.9 rad into the body: {} hits, deepest {:.1} cm ({} with {}); cleared to {:.4} rad from rest, {} hits left", hits.len(), hits[0].depth * 100.0, spec.links[hits[0].a].name, spec.links[hits[0].b].name, qangle(IDENT, free.rot[ua]), left.len()).unwrap();
    // volumes over many random poses of the arms and legs (the trunk at rest), every joint inside its range
    let mut rng = Rng::new(11);
    let roots = ["upperarm.L", "upperarm.R", "thigh.L", "thigh.R"].map(|n| spec.find(n).unwrap());
    let (mut with_hits, mut cleared, mut worst_left, mut turned, mut most) = (0, 0, 0.0f64, 0.0f64, 0.0f64);
    for _ in 0..400 {
        let pose = random_limb_pose(&spec, &mut rng);
        if collide(&spec, &pose).is_empty() {
            continue;
        }
        with_hits += 1;
        let (free, left) = clear(&spec, &pose);
        if left.is_empty() {
            cleared += 1;
        } else {
            worst_left = worst_left.max(left[0].depth);
        }
        let big = roots.iter().map(|i| qangle(pose.rot[*i], free.rot[*i])).fold(0.0, f64::max);
        turned += big;
        most = most.max(big);
    }
    writeln!(s, "400 random arm and leg poses: {with_hits} have hits; {cleared} of those are cleared in full; deepest hit left {:.1} cm; largest shoulder or hip turn used: mean {:.3} rad, most {:.3} rad", worst_left * 100.0, turned / with_hits.max(1) as f64, most).unwrap();
    let t0 = std::time::Instant::now();
    let mut n_hits = 0;
    for _ in 0..2000 {
        n_hits += collide(&spec, &pose).len();
    }
    let per_collide = t0.elapsed().as_secs_f64() / 2000.0;
    let t0 = std::time::Instant::now();
    for _ in 0..200 {
        n_hits += clear(&spec, &pose).1.len();
    }
    writeln!(s, "time: collide {:.1} microseconds, clear of the arm-through-chest pose {:.1} microseconds ({n_hits})", per_collide * 1e6, t0.elapsed().as_secs_f64() / 200.0 * 1e6).unwrap();
    // hands
    let h = hand(0.108 * 1.78, Side::Left);
    writeln!(s, "hand {:.4} m; fingertip distance from the wrist: thumb {:.3} index {:.3} middle {:.3} ring {:.3} pinky {:.3}", h.length, len(h.digits[0].tip), len(h.digits[1].tip), len(h.digits[2].tip), len(h.digits[3].tip), len(h.digits[4].tip)).unwrap();
    let tip = |pose: &HandPose, d: usize| *finger_points(&h, pose, d).last().unwrap();
    for sy in SYNERGIES.iter() {
        let p = hand_pose(&h, &[(sy.name, 1.0)]);
        let to_palm: Vec<String> = (0..5).map(|d| format!("{:.1}", dist(tip(&p, d), h.palm) * 100.0)).collect();
        writeln!(s, "synergy {:<8} fingertip to palm centre cm (thumb..pinky): {}; thumb tip to index tip {:.1} cm", sy.name, to_palm.join(" "), dist(tip(&p, 0), tip(&p, 1)) * 100.0).unwrap();
    }
    let path = concat!(env!("CARGO_TARGET_TMPDIR"), "/anat_numbers.txt");
    std::fs::write(path, &s).unwrap_or_else(|e| panic!("cannot write {path}: {e}"));
}

