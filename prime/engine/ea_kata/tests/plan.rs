#![cfg(feature = "plan")]
//! The planner on the standard humanoid. Every test prints what it measured (run with --nocapture).
use ea_kata::anat::{self, Anat, Envelope, Sex};
use ea_kata::geom::*;
use ea_kata::kin;
use ea_kata::plan::*;
use ea_kata::spec::{hinge_angle, BodySpec, Joint, Pose};
use std::time::Instant;

fn body() -> (BodySpec, Envelope) {
    let a = Anat::adult(1.78, 75.0, Sex::Male);
    let spec = anat::humanoid(&a);
    let env = anat::envelope(&spec, &a);
    (spec, env)
}

/// The worst joint past its limit, degrees, and its name (limits as written in `Link::limit`)
fn over_deg(spec: &BodySpec, pose: &Pose) -> (f64, String) {
    let mut worst = (0.0, String::new());
    for (i, l) in spec.links.iter().enumerate().skip(1) {
        let q = pose.rot[i];
        let o = match &l.joint {
            Joint::Hinge { axis } => {
                let a = hinge_angle(*axis, q);
                // a hinge turns about its own axis only, and never backward
                (a - a.max(l.limit[0][0]).min(l.limit[0][1])).abs() + qangle(q, qaxis(*axis, a))
            }
            Joint::Ball => {
                let v = split(l.twist, q);
                (0..3).map(|r| (v[r] - v[r].max(l.limit[r][0]).min(l.limit[r][1])).abs()).fold(0.0, f64::max)
            }
            Joint::Free => 0.0,
        };
        if o > worst.0 {
            let v = split(l.twist, q);
            worst = (o, format!("{} at x {:.1} y {:.1} z {:.1} deg", l.name, v[0].to_degrees(), v[1].to_degrees(), v[2].to_degrees()));
        }
    }
    (worst.0.to_degrees(), worst.1)
}

/// The joint that turns most between two poses: degrees and its name
fn worst_step(spec: &BodySpec, a: &Pose, b: &Pose) -> (f64, String) {
    let mut worst = (0.0, String::new());
    for (i, l) in spec.links.iter().enumerate() {
        let j = qangle(a.rot[i], b.rot[i]).to_degrees();
        if j > worst.0 {
            worst = (j, l.name.clone());
        }
    }
    worst
}

/// What a run measured over all its frames
#[derive(Debug, Clone)]
struct Seen {
    frames: usize,
    /// Least distance of the centre of mass inside the feet, metres (negative = outside)
    margin: f64,
    /// Most a planted foot moved from one frame to the next, metres
    slide: f64,
    /// Largest joint step in one frame, degrees, and which joint
    jump: f64,
    jump_who: String,
    /// Worst joint past its limit, degrees, and which
    over: f64,
    who: String,
    /// Deepest a foot went under the floor, metres
    under: f64,
    /// Joints that anat's envelope would pull back, summed over the frames
    env_held: usize,
    /// Frames in which the planner slowed its clock
    slowed: usize,
    /// Most a leg fell short of its planted foot, metres
    foot_miss: f64,
}

impl Seen {
    fn new() -> Seen {
        Seen { frames: 0, margin: f64::INFINITY, slide: 0.0, jump: 0.0, jump_who: String::new(), over: 0.0, who: String::new(), under: 0.0, env_held: 0, slowed: 0, foot_miss: 0.0 }
    }

    fn add(&mut self, o: &Seen) {
        self.frames += o.frames;
        self.margin = self.margin.min(o.margin);
        self.slide = self.slide.max(o.slide);
        if o.jump > self.jump {
            self.jump = o.jump;
            self.jump_who = o.jump_who.clone();
        }
        if o.over > self.over {
            self.over = o.over;
            self.who = o.who.clone();
        }
        self.under = self.under.max(o.under);
        self.env_held += o.env_held;
        self.slowed += o.slowed;
        self.foot_miss = self.foot_miss.max(o.foot_miss);
    }

    /// The rules every frame of every run must keep
    fn judge(&self, what: &str) {
        println!(
            "{what}: {} frames | least margin {:.1} mm | most foot slide {:.4} mm | largest joint step {:.2} deg ({}) | worst over limit {:.4} deg ({}) | deepest under floor {:.4} mm | envelope pulled back {} | slowed frames {} | leg short {:.4} mm",
            self.frames, self.margin * 1000.0, self.slide * 1000.0, self.jump, self.jump_who, self.over, self.who, self.under * 1000.0, self.env_held, self.slowed, self.foot_miss * 1000.0
        );
        assert!(self.margin >= -0.01, "{what}: the centre of mass left the feet by {:.1} mm", -self.margin * 1000.0);
        assert!(self.slide < 0.001, "{what}: a planted foot slid {:.3} mm", self.slide * 1000.0);
        assert!(self.jump < 12.0, "{what}: a joint jumped {:.2} degrees in one frame", self.jump);
        assert!(self.over < 0.01, "{what}: {} is {:.3} degrees past its limit", self.who, self.over);
        assert!(self.under < 0.0005, "{what}: a foot is {:.3} mm under the floor", self.under * 1000.0);
        assert_eq!(self.env_held, 0, "{what}: anat's envelope would pull joints back");
    }
}

struct Run {
    spec: BodySpec,
    env: Envelope,
    pl: Planner,
    last: Option<PlanOut>,
    seen: Seen,
}

impl Run {
    /// A planner on the humanoid, one idle frame already taken with `base`
    fn new(base: &Pose) -> Run {
        let (spec, env) = body();
        let pl = Planner::new(&spec);
        let mut r = Run { spec, env, pl, last: None, seen: Seen::new() };
        let out = r.step(base);
        assert_eq!(&out.pose, base, "with no targets the pose given back is base, unchanged");
        r
    }

    fn step(&mut self, base: &Pose) -> PlanOut {
        let out = self.pl.step(1.0 / 60.0, base, None);
        self.look(&out);
        out
    }

    fn look(&mut self, out: &PlanOut) {
        let sp = &self.spec;
        let f = kin::fk(sp, &out.pose);
        let c = kin::com(sp, &f);
        assert!(dist(c, out.com_ref) < 1e-9, "com_ref is the centre of mass of the pose given out");
        let hull = kin::support(sp, &f, 0.0, 0.003);
        self.seen.margin = self.seen.margin.min(kin::margin(&hull, [c[0], c[2]]));
        let before = self.last.as_ref().map(|p| (kin::fk(sp, &p.pose), p.feet_down));
        for (k, tag) in ["L", "R"].iter().enumerate() {
            let ft = sp.find(&format!("foot.{tag}")).unwrap();
            let toe = sp.find(&format!("toe.{tag}")).unwrap();
            for l in [ft, toe] {
                for ct in &sp.links[l].contacts {
                    self.seen.under = self.seen.under.max(ct.r - f.point(sp, l, ct.at)[1]);
                    if let Some((g, down)) = &before {
                        if down[k] && out.feet_down[k] {
                            self.seen.slide = self.seen.slide.max(dist(f.point(sp, l, ct.at), g.point(sp, l, ct.at)));
                        }
                    }
                }
            }
        }
        if let Some(p) = &self.last {
            let (j, who) = worst_step(sp, &p.pose, &out.pose);
            assert!((j - kin::pose_dist(sp, &p.pose, &out.pose).to_degrees()).abs() < 1e-9);
            if j > self.seen.jump {
                self.seen.jump = j;
                self.seen.jump_who = format!("{who}, frame {}", self.seen.frames);
            }
        }
        let (o, who) = over_deg(sp, &out.pose);
        if o > self.seen.over {
            self.seen.over = o;
            let st = self.pl.stats();
            self.seen.who = format!("{who}, frame {}, feet down {:?}, steps left {}", self.seen.frames, out.feet_down, st.steps_left);
        }
        self.seen.env_held += self.env.hold(&out.pose).1;
        let st = self.pl.stats();
        self.seen.slowed += st.slowed as usize;
        self.seen.foot_miss = self.seen.foot_miss.max(st.foot_miss);
        self.seen.frames += 1;
        self.last = Some(out.clone());
    }

    fn err(&self, id: &str) -> f64 {
        self.pl.targets().iter().find(|t| t.id == id).map(|t| t.error).unwrap_or(f64::NAN)
    }

    fn state(&self, id: &str) -> Option<State> {
        self.pl.targets().iter().find(|t| t.id == id).map(|t| t.state)
    }
}

#[test]
fn sixty_hand_targets_around_the_body() {
    let (spec, _) = body();
    let base = Pose::rest(&spec);
    let hand = spec.find("hand.R").unwrap();
    let window = 30u32;
    let mut all = Seen::new();
    let (mut in_time, mut more_time, mut worst_err, mut most_steps, mut longest, mut evals) = (0, 0, 0.0f64, 0usize, 0u32, 0usize);
    let mut bad: Vec<String> = Vec::new();
    let mut odd: Vec<String> = Vec::new();
    for a in [-135.0f64, -90.0, -45.0, 0.0, 45.0] {
        for r in [0.35, 0.65, 1.1, 1.9] {
            for y in [0.6, 1.1, 1.5] {
                let pos = [r * a.to_radians().sin(), y, r * a.to_radians().cos()];
                let mut run = Run::new(&base);
                let info = run.pl.set(Target::new("r", hand, pos, window), &base);
                evals = evals.max(run.pl.stats().goal_evals);
                most_steps = most_steps.max(info.steps);
                longest = longest.max(info.eta_frames);
                let due = info.eta_frames.max(window);
                if info.eta_frames <= window {
                    in_time += 1;
                } else {
                    more_time += 1;
                    assert!(info.note.contains("too short"), "a longer time must be said in the note: {info:?}");
                }
                let tag = format!("angle {a} radius {r} height {y} (steps {}, eta {})", info.steps, info.eta_frames);
                for fr in 1..=due + 10 {
                    run.step(&base);
                    let e = run.err("r");
                    if fr >= due {
                        worst_err = worst_err.max(e);
                        if !(e <= 0.01) && bad.len() < 12 {
                            bad.push(format!("{tag}: {:.1} cm off at frame {fr}: {}", e * 100.0, info.note));
                        }
                    }
                }
                if run.state("r") != Some(State::Held) && bad.len() < 12 {
                    bad.push(format!("{tag}: ends {:?}", run.state("r")));
                }
                if (run.seen.over > 0.01 || run.seen.slowed > 0 || run.seen.jump >= 12.0) && odd.len() < 14 {
                    odd.push(format!(
                        "{tag}: over {:.2} deg ({}), largest step {:.2} deg ({}), slowed {} frames",
                        run.seen.over, run.seen.who, run.seen.jump, run.seen.jump_who, run.seen.slowed
                    ));
                }
                all.add(&run.seen);
            }
        }
    }
    println!(
        "60 targets, window {window}: {in_time} met inside the window, {more_time} said to need more time (most steps {most_steps}, longest {longest} frames); worst error once due {:.2} mm; most poses tried by one goal search {evals}",
        worst_err * 1000.0
    );
    println!("worth a look:\n{}\nnot met when due:\n{}", odd.join("\n"), bad.join("\n"));
    all.judge("60 hand targets");
    assert!(bad.is_empty(), "targets not met when due:\n{}", bad.join("\n"));
    assert!(all.margin >= 0.01, "the planner keeps the centre of mass at least 1 cm inside the feet; it got to {:.1} mm", all.margin * 1000.0);
}

/// The frame at which a list of speeds is greatest (between frames: a parabola through the top three)
fn peak(v: &[f64]) -> f64 {
    let i = (0..v.len()).fold(0, |a, k| if v[k] > v[a] { k } else { a });
    if i == 0 || i + 1 >= v.len() {
        return i as f64;
    }
    let d = v[i - 1] - 2.0 * v[i] + v[i + 1];
    i as f64 + if d.abs() < 1e-15 { 0.0 } else { 0.5 * (v[i - 1] - v[i + 1]) / d }
}

#[test]
fn with_lead_pelvis_the_motion_runs_out_to_the_hand() {
    let (spec, _) = body();
    let base = Pose::rest(&spec);
    let (chest, hand) = (spec.find("chest").unwrap(), spec.find("hand.R").unwrap());
    let mut run = Run::new(&base);
    let mut t = Target::new("r", hand, [-0.25, 0.9, 0.85], 60);
    t.lead = Some(0);
    let info = run.pl.set(t, &base);
    assert!(!info.needs_step && info.eta_frames <= 60, "{info:?}");
    // the top of the pelvis, the top of the chest, the palm
    let pts = [(0, spec.links[0].end), (chest, spec.links[chest].end), (hand, spec.links[hand].point)];
    let mut speed: [Vec<f64>; 3] = [vec![], vec![], vec![]];
    let mut at = pts.map(|(l, p)| kin::fk(&spec, &base).point(&spec, l, p));
    let start = at;
    for _ in 0..60 {
        let f = kin::fk(&spec, &run.step(&base).pose);
        for k in 0..3 {
            let p = f.point(&spec, pts[k].0, pts[k].1);
            speed[k].push(dist(p, at[k]));
            at[k] = p;
        }
    }
    let pk = [peak(&speed[0]), peak(&speed[1]), peak(&speed[2])];
    println!(
        "lead pelvis, window 60: speed peaks at frame {:.1} (pelvis), {:.1} (chest), {:.1} (hand); they travelled {:.1}, {:.1}, {:.1} cm; error {:.2} mm",
        pk[0] + 1.0, pk[1] + 1.0, pk[2] + 1.0, dist(at[0], start[0]) * 100.0, dist(at[1], start[1]) * 100.0, dist(at[2], start[2]) * 100.0, run.err("r") * 1000.0
    );
    assert!(dist(at[0], start[0]) > 0.01, "the test needs a target that moves the pelvis");
    assert!(pk[0] < pk[1] && pk[1] < pk[2], "pelvis, chest, hand must peak in that order: {pk:?}");
    assert!(run.err("r") <= 0.01);
    run.seen.judge("lead pelvis");
}

#[test]
fn a_locked_left_hand_stays_while_the_right_reaches() {
    let (spec, _) = body();
    let base = Pose::rest(&spec);
    let (lh, rh, chest) = (spec.find("hand.L").unwrap(), spec.find("hand.R").unwrap(), spec.find("chest").unwrap());
    let f0 = kin::fk(&spec, &base);
    let p0 = f0.point(&spec, lh, spec.links[lh].point);
    let mut run = Run::new(&base);
    let li = run.pl.lock(lh, &base);
    assert!(li.reach < 1e-9 && !li.needs_step, "{li:?}");
    let info = run.pl.set(Target::new("r", rh, [-0.3, 1.1, 0.75], 30), &base);
    let (mut worst, mut moved) = (0.0f64, 0.0f64);
    for _ in 0..info.eta_frames.max(30) + 20 {
        let f = kin::fk(&spec, &run.step(&base).pose);
        worst = worst.max(dist(f.point(&spec, lh, spec.links[lh].point), p0));
        moved = moved.max(dist(f.pos[chest], f0.pos[chest]));
    }
    println!(
        "locked left hand: worst {:.2} mm off while the right hand reached (right error {:.2} mm, chest moved {:.1} cm, {:?})",
        worst * 1000.0, run.err("r") * 1000.0, moved * 100.0, info
    );
    assert!(moved > 0.02, "the test needs a reach that moves the trunk");
    assert!(worst <= 0.005, "the locked hand moved {:.2} mm", worst * 1000.0);
    assert!(run.err("r") <= 0.01 && run.state("hand.L") == Some(State::Held));
    run.seen.judge("locked left hand");
}

#[test]
fn releasing_blends_back_to_base_with_no_jump() {
    let (spec, _) = body();
    let base = Pose::rest(&spec);
    let hand = spec.find("hand.R").unwrap();
    // one in reach, one that takes steps
    for (pos, name) in [([-0.3, 1.2, 0.7], "in reach"), ([-0.2, 1.1, 1.5], "with steps")] {
        let mut run = Run::new(&base);
        let info = run.pl.set(Target::new("r", hand, pos, 20), &base);
        for _ in 0..info.eta_frames.max(20) + 5 {
            run.step(&base);
        }
        assert!(run.err("r") <= 0.01, "{name}: {:.1} cm off before the release", run.err("r") * 100.0);
        let before = run.last.clone().unwrap().pose;
        run.pl.clear("r");
        let (first, who) = worst_step(&spec, &before, &run.step(&base).pose);
        println!("release {name}: the joint that turns most in the first frame is {who}");
        let mut frames = 1;
        while run.last.as_ref().unwrap().pose != base && frames < 600 {
            run.step(&base);
            frames += 1;
        }
        println!("release {name}: first frame after the release turns {first:.2} deg; back on base, exactly, after {frames} frames (steps taken: {})", info.steps);
        assert!(first < 6.0, "{name}: the release starts with a jump of {first:.2} degrees");
        assert!(frames < 600, "{name}: never came back to base");
        assert!(run.pl.targets().iter().all(|t| t.state == State::Released));
        run.seen.judge(&format!("release {name}"));
    }
}

#[test]
fn a_window_too_short_for_the_steps_is_said_not_faked() {
    let (spec, _) = body();
    let base = Pose::rest(&spec);
    let hand = spec.find("hand.R").unwrap();
    let mut run = Run::new(&base);
    let info = run.pl.set(Target::new("r", hand, [-0.2, 1.1, 1.5], 15), &base);
    println!("far target, window 15: {info:?}");
    assert!(info.needs_step && info.steps >= 1 && info.eta_frames > 15 && info.note.contains("too short"));
    let mut lifted = 0;
    for fr in 1..=info.eta_frames {
        let out = run.step(&base);
        lifted += (!out.feet_down[0] || !out.feet_down[1]) as u32;
        if fr % 6 == 0 {
            let st = run.pl.stats();
            println!("  frame {fr}: {:.1} cm off, steps left {}, feet down {:?}, slowed {}", run.err("r") * 100.0, st.steps_left, out.feet_down, st.slowed);
        }
        if fr == 17 {
            assert_eq!(run.state("r"), Some(State::Late), "past its window and not there: late");
        }
    }
    assert!(lifted >= 14 * info.steps as u32, "each step swings at least 14 frames: {lifted} frames with a foot up for {} steps", info.steps);
    assert!(run.err("r") <= 0.01 && run.state("r") == Some(State::Held), "{:.1} cm off at eta, {:?}", run.err("r") * 100.0, run.state("r"));
    run.seen.judge("window too short");
}

#[test]
fn two_hands_and_a_hand_with_a_foot() {
    let (spec, _) = body();
    let base = Pose::rest(&spec);
    let (lh, rh, lf) = (spec.find("hand.L").unwrap(), spec.find("hand.R").unwrap(), spec.find("foot.L").unwrap());
    let mut run = Run::new(&base);
    let a = run.pl.set(Target::new("l", lh, [0.3, 1.2, 0.5], 30), &base);
    let b = run.pl.set(Target::new("r", rh, [-0.3, 1.0, 0.55], 30), &base);
    for _ in 0..a.eta_frames.max(b.eta_frames).max(30) + 5 {
        run.step(&base);
    }
    println!("two hands: left {:.2} mm, right {:.2} mm off", run.err("l") * 1000.0, run.err("r") * 1000.0);
    assert!(run.err("l") <= 0.01 && run.err("r") <= 0.01);
    run.seen.judge("two hands");

    // a hand, and the left foot put down a step ahead and out
    let mut run = Run::new(&base);
    run.pl.set(Target::new("r", rh, [-0.3, 1.2, 0.5], 40), &base);
    let fi = run.pl.set(Target::new("foot", lf, [0.16, 0.0, 0.2], 40), &base);
    assert!(fi.needs_step && fi.steps == 1 && fi.eta_frames <= 40 && !fi.note.contains("stops about"), "{fi:?}");
    // a place further than one step reaches is said, not faked
    let far = Run::new(&base).pl.set(Target::new("foot", lf, [0.3, 0.0, 0.45], 40), &base);
    println!("a foot target too far for one step: {}", far.note);
    assert!(far.note.contains("stops about"), "{far:?}");
    let mut out = run.step(&base);
    for _ in 0..fi.eta_frames.max(40) + 5 {
        out = run.step(&base);
    }
    println!("hand and foot: hand {:.2} mm, foot {:.2} mm off, feet down {:?}", run.err("r") * 1000.0, run.err("foot") * 1000.0, out.feet_down);
    assert!(run.err("r") <= 0.01 && run.err("foot") <= 0.01 && out.feet_down == [true, true]);
    run.seen.judge("hand and foot");

    // the left foot held in the air: the body stands on the right foot alone
    let mut run = Run::new(&base);
    let fi = run.pl.set(Target::new("foot", lf, [0.12, 0.25, 0.2], 40), &base);
    for _ in 0..fi.eta_frames.max(40) + 5 {
        out = run.step(&base);
    }
    println!("foot in the air: {:.2} mm off, feet down {:?}, margin {:.1} mm", run.err("foot") * 1000.0, out.feet_down, run.pl.stats().margin * 1000.0);
    assert!(run.err("foot") <= 0.01 && out.feet_down == [false, true]);
    run.pl.clear_all();
    let mut frames = 0;
    while run.last.as_ref().unwrap().pose != base && frames < 300 {
        run.step(&base);
        frames += 1;
    }
    assert!(frames < 300, "the foot never came back down to base");
    run.seen.judge("foot in the air and back");
}

#[test]
fn holds_run_out_and_a_moving_base_is_followed() {
    let (spec, _) = body();
    let base = Pose::rest(&spec);
    let hand = spec.find("hand.R").unwrap();
    for (hold, name) in [(Hold::Frames(10), "ten frames"), (Hold::Touch, "touch")] {
        let mut run = Run::new(&base);
        let mut t = Target::new("r", hand, [-0.3, 1.2, 0.6], 20);
        t.hold = hold;
        let info = run.pl.set(t, &base);
        let (mut held, mut near, mut back) = (0, 0, 0);
        for fr in 1..=120 {
            let out = run.step(&base);
            held += (run.state("r") == Some(State::Held)) as u32;
            near += (run.err("r") <= 0.01) as u32;
            if out.pose == base && back == 0 {
                back = fr;
            }
        }
        println!("hold {name}: within 1 cm for {near} frames, held for {held}, back on base at frame {back} ({info:?})");
        assert!(back > 0 && near >= 1, "hold {name}: within 1 cm for {near} frames, back at {back}");
        if hold == Hold::Frames(10) {
            assert!((9..=11).contains(&held), "held ten frames, not {held}");
        }
        run.seen.judge(&format!("hold {name}"));
    }
    // a base that moves (trunk sways, arms swing): a held target stays met
    let (spine, chest, ua) = (spec.find("spine").unwrap(), spec.find("chest").unwrap(), spec.find("upperarm.R").unwrap());
    let sway = |fr: usize| {
        let mut b = base.clone();
        let s = (fr as f64 * 0.12).sin();
        b.rot[spine] = qaxis(Y, 0.06 * s);
        b.rot[chest] = qaxis(X, 0.05 * s);
        b.rot[ua] = qaxis(X, -0.15 - 0.1 * s);
        b
    };
    let mut run = Run::new(&sway(0));
    let info = run.pl.set(Target::new("r", hand, [-0.35, 1.25, 0.6], 30), &sway(0));
    let mut worst = 0.0f64;
    for fr in 1..=200 {
        run.step(&sway(fr));
        if fr as u32 >= info.eta_frames.max(30) {
            worst = worst.max(run.err("r"));
        }
    }
    println!("moving base: a held hand stays within {:.3} mm of its place", worst * 1000.0);
    assert!(worst <= 0.005, "{:.2} mm", worst * 1000.0);
    run.seen.judge("moving base");
}

#[test]
fn the_same_calls_give_the_same_poses_bit_for_bit() {
    let (spec, _) = body();
    let base = Pose::rest(&spec);
    let (lh, rh) = (spec.find("hand.L").unwrap(), spec.find("hand.R").unwrap());
    let play = || {
        let mut pl = Planner::new(&spec);
        let mut out = Vec::new();
        pl.step(1.0 / 60.0, &base, None);
        pl.lock(lh, &base);
        pl.set(Target::new("r", rh, [-0.5, 0.8, 1.3], 25), &base);
        for fr in 0..150 {
            if fr == 110 {
                pl.clear("r");
            }
            out.push(pl.step(1.0 / 60.0, &base, None));
        }
        out
    };
    assert!(play() == play(), "two runs of the same calls differ");
}

#[test]
fn bad_input_is_answered_not_panicked_on() {
    let (spec, _) = body();
    let base = Pose::rest(&spec);
    let hand = spec.find("hand.R").unwrap();
    let mut pl = Planner::new(&spec);
    let i = pl.set(Target::new("x", 999, [0.0, 1.0, 0.5], 10), &base);
    assert!(i.note.contains("not set") && pl.targets().is_empty(), "{i:?}");
    let i = pl.set(Target::new("x", hand, [f64::NAN, 1.0, 0.5], 10), &base);
    assert!(i.note.contains("not set") && pl.targets().is_empty(), "{i:?}");
    assert!(pl.lock(999, &base).note.contains("not locked"));
    pl.clear("nobody");
    pl.clear_all();
    // a pose with too few turns counts the rest as rest; one with a NaN comes back as it came
    let short = Pose { root: base.root, rot: vec![] };
    let mut t = Target::new("x", hand, [-0.3, 1.2, 0.5], 0);
    t.weight = f64::NAN;
    t.lead = Some(999);
    pl.set(t, &short);
    for _ in 0..30 {
        let out = pl.step(0.0, &short, None);
        assert!(out.pose.rot.len() == spec.links.len() && out.pose.rot.iter().all(|q| q.iter().all(|v| v.is_finite())));
    }
    assert!(pl.targets()[0].error <= 0.01, "a window of 0 still arrives: {:?}", pl.targets());
    let mut nan = base.clone();
    nan.root[1] = f64::NAN;
    pl.step(1.0 / 60.0, &nan, None);
    let fb = Feedback { com: [f64::NAN; 3], com_vel: [f64::INFINITY; 3], feet_down: [false; 2] };
    assert!(pl.step(f64::NAN, &base, Some(&fb)).pose.root.iter().all(|v| v.is_finite()));
    // a body with nothing in it
    let none = BodySpec { name: "none".into(), links: vec![], stature: 0.0, mass: 0.0 };
    let mut pl = Planner::new(&none);
    pl.set(Target::new("x", 0, [0.0; 3], 5), &short);
    pl.step(1.0 / 60.0, &short, None);
}

#[test]
fn feedback_from_the_physics_body_is_planned_from() {
    let (spec, _) = body();
    let base = Pose::rest(&spec);
    let hand = spec.find("hand.R").unwrap();
    // the frame the first foot lifts, without feedback and with a physics body whose weight stays between the feet
    let lift = |stuck: bool| {
        let mut pl = Planner::new(&spec);
        pl.step(1.0 / 60.0, &base, None);
        pl.set(Target::new("r", hand, [-0.2, 1.1, 1.5], 60), &base);
        let mid = kin::com(&spec, &kin::fk(&spec, &base));
        let mut first = 0;
        let mut last = pl.step(1.0 / 60.0, &base, None);
        for fr in 2..400 {
            let fb = Feedback { com: if stuck { mid } else { last.com_ref }, com_vel: ZERO, feet_down: last.feet_down };
            last = pl.step(1.0 / 60.0, &base, Some(&fb));
            if first == 0 && last.feet_down != [true, true] {
                first = fr;
            }
        }
        (first, pl.targets()[0].error)
    };
    let (free, e0) = lift(false);
    let (held, e1) = lift(true);
    println!("first foot lifts at frame {free} when the real weight follows the plan, at frame {held} when it stays between the feet (waits at most 30 frames); errors {:.2} and {:.2} mm", e0 * 1000.0, e1 * 1000.0);
    assert!(free > 0 && held >= free + 25, "the lift must wait for the real weight: {free} against {held}");
    assert!(e0 <= 0.01 && e1 <= 0.01);
}

#[test]
fn how_long_a_goal_and_a_frame_take() {
    let (spec, _) = body();
    let base = Pose::rest(&spec);
    let hand = spec.find("hand.R").unwrap();
    let mut rows = Vec::new();
    for (pos, name) in [([-0.3, 1.2, 0.5], "arm only"), ([-0.25, 0.9, 0.85], "whole body, no step"), ([-0.2, 1.1, 1.5], "with steps"), ([-0.5, 0.8, 1.9], "far, many steps")] {
        let mut pl = Planner::new(&spec);
        pl.step(1.0 / 60.0, &base, None);
        let t0 = Instant::now();
        let info = pl.set(Target::new("r", hand, pos, 30), &base);
        let set_ms = t0.elapsed().as_secs_f64() * 1000.0;
        let evals = pl.stats().goal_evals;
        let n = info.eta_frames.max(30) + 30;
        let t1 = Instant::now();
        for _ in 0..n {
            pl.step(1.0 / 60.0, &base, None);
        }
        let frame_us = t1.elapsed().as_secs_f64() * 1e6 / n as f64;
        rows.push(format!("{name}: set() {set_ms:.2} ms for {evals} poses tried ({:.1} us a pose), {} steps; a frame {frame_us:.1} us on average over {n}", set_ms * 1000.0 / evals.max(1) as f64, info.steps));
        assert!(set_ms < 500.0 && frame_us < 5000.0, "far too slow: {}", rows.last().unwrap());
    }
    println!("{}", rows.join("\n"));
}

/// The one target of the grid whose goal stands in a long stance with both legs straight and the back ankle
/// on the edge of its range: on the way there that ankle used to fold 1.37 degrees too far
#[test]
fn the_back_ankle_of_a_long_stance_stays_in_its_range() {
    let (spec, _) = body();
    let base = Pose::rest(&spec);
    let (hand, foot) = (spec.find("hand.R").unwrap(), spec.find("foot.R").unwrap());
    let (a, r) = (45.0f64.to_radians(), 1.9);
    let mut run = Run::new(&base);
    let info = run.pl.set(Target::new("r", hand, [r * a.sin(), 0.6, r * a.cos()], 30), &base);
    let (mut least, mut counted) = (f64::INFINITY, 0.0f64);
    for _ in 0..info.eta_frames.max(30) + 10 {
        let out = run.step(&base);
        // the ankle's forward fold: degrees left before the end of its range
        let v = split(spec.links[foot].twist, out.pose.rot[foot]);
        least = least.min((v[0] - spec.links[foot].limit[0][0]).to_degrees());
        counted = counted.max(run.pl.stats().leg_over_deg);
    }
    println!(
        "long stance ({} steps, {} frames): the back ankle comes within {least:.4} deg of the end of its range; the planner's own count of a leg joint past its range: {counted:.6} deg at most; hand {:.2} mm off",
        info.steps, info.eta_frames, run.err("r") * 1000.0
    );
    assert!(least <= 0.5, "the test needs a stance that takes the ankle to the end of its range");
    assert!(counted < 0.01, "a leg joint is {counted:.3} degrees past its range");
    assert!(run.err("r") <= 0.01 && run.state("r") == Some(State::Held));
    run.seen.judge("long stance");
}

/// Found in the engine on 2026-11-12: a clip's knees point a little out or in, the planner's leg solver had
/// its own idea of where a knee points, and the legs twitched by a few degrees when a target was set and
/// again when the last one had gone. The solver now keeps the knees as far to the side as `base` has them.
#[test]
fn knees_that_point_out_do_not_twitch_when_the_planner_starts_or_stops() {
    let (spec, _) = body();
    // a stance as a clip has it: the pelvis a little low, the knees bent, the right leg turned out 14
    // degrees and the left one 5
    let mut base = Pose::rest(&spec);
    base.root[1] -= 0.03;
    let mut legs = Vec::new();
    for (tag, turn) in [("L", 0.09f64), ("R", -0.25)] {
        let ft = spec.find(&format!("foot.{tag}")).unwrap();
        let ankle = spec.links[ft].anchor;
        let way = qrot(qaxis(Y, turn), Z);
        let miss = kin::limb_to(&spec, &mut base, ft, ankle, [ankle[0] + way[0], ankle[1] + 0.3, ankle[2] + way[2]], Some(qaxis(Y, turn)));
        assert!(miss < 1e-6);
        legs.extend([spec.links[spec.links[ft].parent.unwrap()].parent.unwrap(), spec.links[ft].parent.unwrap(), ft]);
    }
    let leg_step = |a: &Pose, b: &Pose| legs.iter().map(|&i| qangle(a.rot[i], b.rot[i]).to_degrees()).fold(0.0f64, f64::max);
    let hand = spec.find("hand.R").unwrap();
    let mut run = Run::new(&base);
    run.pl.set(Target::new("r", hand, [-0.3, 1.2, 0.7], 20), &base);
    let first = run.step(&base).pose;
    let start = leg_step(&base, &first);
    for _ in 0..40 {
        run.step(&base);
    }
    assert!(run.err("r") <= 0.01, "{:.1} cm off before the release", run.err("r") * 100.0);
    run.pl.clear("r");
    let (mut prev, mut frames, mut end) = (run.step(&base).pose, 1, f64::INFINITY);
    while frames < 600 {
        let p = run.step(&base).pose;
        frames += 1;
        if p == base {
            end = leg_step(&prev, &p);
            break;
        }
        prev = p;
    }
    println!("knees out: the legs turn {start:.3} deg in the first planned frame and {end:.3} deg in the last step back onto base (after {frames} frames)");
    assert!(start < 0.3, "the legs twitch {start:.2} degrees when the planner starts");
    assert!(end < 0.3, "the legs twitch {end:.2} degrees when the planner has finished");
    run.seen.judge("knees out");
}
