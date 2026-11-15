# KATA: how it is built

For whoever works on this crate. What KATA is and the Lisp commands are in KATA.md; this file is the build
contract: the rules, the conventions every module shares, and what each module must offer and prove.

## 0. Rules

- **No dependencies.** std only. No unsafe (`#![forbid(unsafe_code)]`). Edition 2024.
- **Deterministic.** No clock, no system randomness (`geom::Rng` with a seed), no thread-order effects on
  results. Same input, same output, bit for bit.
- **Units**: metres, kilograms, seconds, radians, newtons. Degrees and centimetres exist only at the Lisp
  boundary (the engine side converts).
- **Space**: +Y up, +Z forward, +X the figure's LEFT. Gravity is (0, -g, 0). The floor is the plane y = floor
  (0 unless told), normal +Y.
- **Conventions are in `src/spec.rs` and `src/geom.rs`** (read both first, they are short): body rest space,
  link frames that are world-aligned at rest, `Pose::rot[i]` = turn relative to the parent in the parent's
  frame (identity at rest), quaternions `[x, y, z, w]`, `qmul(a, b)` = b first then a, limits in the angles
  of `geom::split`. Do not change those two files; if one is wrong, say so in your report.
- **Public boundary is f64 and plain data.** Errors are `Result<_, String>` whose text says what is wrong
  and what to do instead. Bad input at a public function never panics.
- **One module, one feature, one owner.** A module `x` lives in `src/x.rs` (plus `src/x_*.rs` if it grows)
  with tests in `tests/x.rs` that begin with `#![cfg(feature = "x")]`. Build and test only your own:
  `cargo test --no-default-features --features x`. Never edit another module's files; if you need something
  from it, use what it offers, or write down what is missing in your report.
- **Every module starts with a `//!` header** that lists its public items in plain words (the "API card"):
  the next module's author reads that instead of the whole file.
- **Plain words in every doc comment and message.** No jargon where a plain phrase exists.
- **Speed**: one physics step of the 21-link body under 0.3 ms in f64 at opt-level 2; say what you measured.

## 1. The body all modules share

`anat::humanoid(&Anat) -> BodySpec` is the standard body (21 links) and the body every test uses:

| link | parent | joint | notes |
|---|---|---|---|
| pelvis | - | Free | anchor at the middle of the hip joints' height |
| spine | pelvis | Ball | the lower back (all the rig's lower spine bones as one piece) |
| chest | spine | Ball | ribcage and shoulders' base |
| neck | chest | Ball | |
| head | neck | Ball | shape Ball |
| clavicle.L / .R | chest | Ball | small range |
| upperarm.L / .R | clavicle | Ball | arms HANG at rest (along -Y) |
| forearm.L / .R | upperarm | Hinge, axis (-1,0,0) | elbow: bending is positive, 0..about 2.6 |
| hand.L / .R | forearm | Ball | carries the forearm's roll too; one contact ball at the palm |
| thigh.L / .R | pelvis | Ball | |
| shin.L / .R | thigh | Hinge, axis (1,0,0) | knee: bending is positive, 0..about 2.4 |
| foot.L / .R | shin | Ball | shape Box; contacts: the four corners of the sole (heel pair, ball pair) |
| toe.L / .R | foot | Hinge, axis (-1,0,0) | toes up is positive; contacts: two points at the toe tips |

A body made from a rig has the same names (those the rig has). Extra floor contacts (r > 0) sit on pelvis,
chest, head, forearms (elbow end) and shins (knee end) so a fallen body lies on the floor.

## 2. Modules

Each entry: what it is for, what it must offer (names may gain helpers, not lose these), what its tests prove.

### math (feature `math`): `src/math.rs`, `src/ad.rs`, `src/linalg.rs`
Numbers that can carry derivatives, and the vectors built on them.
- `trait Scalar`: Copy, the four operators and negation between Self and Self, `cst(f64)`, `val() -> f64`,
  `sqrt sin cos exp ln tanh abs atan2 powi`, comparisons by value. Implemented for `f64`, `Dual<N>` and `Var`.
- `Vec3<S>`, `Quat<S>`, `Mat3<S>` generic over `Scalar`: the usual operations, `Quat::exp` (rotation vector to
  quaternion) and `Quat::log`, both safe at zero angle AND with correct derivatives there, `rotate`, `to_mat`.
- `ad::Dual<const N>`: forward mode, N directions at once.
- `ad::Var` + a thread-local tape: reverse mode. `tape::reset()`, `Var::input(x)`, `tape::backward(&[(Var, f64)])
  -> Adjoints` then `adj.of(var)`. A constant costs no tape node. Say in the header how many bytes a node is.
- `linalg::MatD<S>` (dense, row-major) and `solve_spd(&MatD<S>, &[S]) -> Result<Vec<S>, String>` (LDLT or
  Cholesky), generic so derivatives pass through the solve.
- Tests: quaternion identities; exp/log round trip incl. tiny angles; for ten composite functions the
  derivative from Dual, from Var and from central differences agree to 1e-6 relative; solve residual < 1e-9
  for random SPD systems up to 60x60, and its derivative checked by differences.

### anat (feature `anat`): `src/anat.rs`, `src/anat_tables.rs`
What a human body is. KATA's own tables from published measurements (cite each source in a comment:
Drillis & Contini 1966 segment lengths, de Leva 1996 / Winter 2009 masses and centres, AAOS joint ranges,
published peak joint torques, Buchholz 1992 hand proportions). It is in the style of SKEL (body) and MANO
(hand); it does not contain or copy either model.
- `Anat { stature, mass, sex: Sex, tweak: BTreeMap<String, f64> }` with `Anat::adult(stature, mass, sex)`;
  `get(key) -> Option<f64>` / `set(key, value) -> Result<(), String>` for every number it holds (the Lisp
  listener reads and writes these by name; unknown key -> an error that lists the keys).
- `humanoid(&Anat) -> BodySpec`: the standard 21-link body of section 1 with lengths, masses, centres of
  mass, shapes (capsule radii from girths), limits, default muscle `kp kd strength` and floor contacts.
  `BodySpec::check()` passes; masses sum to `anat.mass`; soles at y = 0; stature matches.
- `JointPrior { kind: "hinge"|"ball"|"saddle"|"condyloid", axis, range (split angles, radians), strength }`
  and `prior(role, &Anat) -> Option<JointPrior>` for every body role AND every finger joint role
  ("digit.index.1.L"...).
- `envelope(spec: &BodySpec, anat: &Anat) -> Envelope`: the limits that apply to a body made from a rig (the
  rig's own where it has them, the prior's where it has none, never wider than the prior times 1.15) and
  `Envelope::fit` = how the rig's proportions sit against a human of that stature (per segment: ratio, percent
  off, a plain sentence when more than 12 % off).
- `Envelope::check_turn(role, q: Q4) -> Verdict { ok, clamped: Q4, over_deg, why, hint }`: is this joint turn
  inside the envelope (a hinge turns about its one axis only), and the nearest turn that is.
- `gains(spec) -> Vec<(kp, kd, strength)>`: default muscles per link, scaled by the body's mass and size.
- Volumes: `collide(spec, pose) -> Vec<Hit { a, b, depth, at }>` for links that are not neighbours, counting
  only depth beyond what the rest pose itself has; `clear(spec, pose) -> (Pose, Vec<Hit>)` moves the limb
  (shoulder or hip turn) the least that frees it.
- Hands: `hand(length, side) -> HandSpec` (a standard hand: five digits, palm bones for the four fingers,
  joints with flex and spread axes and ranges, radii); `SYNERGIES`: nine named whole-hand shapes (relaxed, open,
  spread, fist, point, pinch, hook, knife, cup) as joint angles; `hand_pose(spec, &[(name, weight)]) -> HandPose`.
- Tests: table sanity (sums, symmetry, monotone with stature), `check()` passes for statures 1.50..2.00 both
  sexes, every role has a prior, a hinge refuses an off-axis turn and gives the nearest allowed, rest pose
  has no hits, an arm pushed through the chest is found and cleared, every synergy stays inside the ranges.

AS BUILT (2026-11-12): `hand_on(side, joints)` lays the standard hand on a rig's own finger bones (sized by
the middle finger, turned to how the rig's hand lies at rest, every joint where the rig has it, its axes
along the rig's bones), so the hand solver's turns go straight onto the rig. `tests/hand_fit.rs`: the
standard hand's own joints give it back; a hand that lies as in a T-pose closes with the same bends; a rig
with other finger lengths or no palm bones still grips; a rig that lacks a joint is refused in words.

### kin (feature `kin`): `src/kin.rs`
Positions from poses and poses from positions, f64, on a `BodySpec`. No physics.
- `fk(spec, pose) -> Frame { pos: Vec<V3> (each link's joint), rot: Vec<Q4> (each link's world orientation) }`;
  `Frame::point(spec, link, rest_point) -> V3` (where a rest-space point of a link is now); `com(spec, &Frame)`.
- `set_world(spec, pose, &Frame, link, q)`: set a link's world orientation (the kit's `Rig::set_world`).
- `limb(spec, pose, end_link, target: V3, pole: V3) -> f64`: two-bone reach for an arm (hand) or a leg (foot):
  turns the upper and lower link so the end link's JOINT lands on `target`, the middle joint (elbow, knee)
  on the `pole` side, the hinge bending about its own axis only and never backward; returns the miss in metres.
- `aim(spec, pose, link, dir_rest: V3, dir_world: V3)`: turn a link so a rest direction points a world way.
- `support(spec, &Frame, floor, tol) -> Vec<[f64; 2]>` (the hull, in x and z, of the floor contacts within
  `tol` of the floor) and `margin(hull, p: [f64; 2]) -> f64` (metres inside, negative outside).
- `blend(a, b, t) -> Pose`, `Retarget::new(from: &BodySpec, to: &BodySpec)` with `apply(&Pose) -> Pose`: carry
  a pose from one body to another with other proportions and another rest pose (per link: the shortest turn
  between the two rest bone directions; root height by leg length), so the world directions of the bones match.
- `vel(spec, a: &Pose, b: &Pose, dt) -> PoseVel` (root velocity, per-link turn rate) for references.
- Tests: fk of the rest pose gives the spec's anchors; a known turn gives the hand-computed position;
  `limb` hits reachable targets to 1 mm with the knee/elbow on the pole side and inside limits, and
  degrades gently when out of reach; hull and margin on hand cases; retarget of rest is rest and keeps
  bone directions; `set_world` then fk gives that orientation.

### nn (feature `nn`): `src/nn.rs`
A small network library in f32 for the phase network.
- Dense layers with ELU; `PfNet`: a three-layer network whose weights are a smooth cyclic blend of four
  weight sets by a phase in 0..1 (Catmull-Rom over the four, as in Holden et al. 2017 "Phase-Functioned
  Neural Networks"); forward, backward, Adam; dropout optional.
- `train(net, data: &Dataset, cfg: TrainCfg { epochs, batch, lr, threads, seed }) -> TrainLog`, mini-batches
  split over `std::thread::scope` threads with results summed in a fixed order (deterministic).
- Input and output normalisation (mean, spread) stored with the net. Save and load: one little-endian binary
  file with a header; a net of a different shape is refused with a plain message.
- Tests: gradient of the loss against differences (1e-3 relative in f32, on a tiny net); learns
  y = sin(2 pi phase) * x to under 1e-3 mean square; save, load, same output bit for bit; same seed and
  threads count 1 or 4 give the same weights.

### body (feature `body`): `src/body.rs`, `src/dynamics.rs`
The body as a tree of rigid links, generic over `Scalar` (Featherstone's spatial algebra).
- `Model<S>` from a `BodySpec` (`Model::new(&BodySpec) -> Result`): per link its parent, joint, where its
  joint sits in the parent, mass, centre, inertia about its joint from its `Shape`; `nv` (degrees of freedom)
  and each link's first index in the velocity vector.
- `State<S> { root_pos, root_rot, rot: Vec<Quat<S>> (per link, the Pose convention; hinges hold a pure turn
  about their axis), v: Vec<S> }`. State the velocity convention in the header in one place: root linear
  velocity and turn rate in which frame, a ball joint's turn rate in which frame. `State::from_pose`, `to_pose`.
- `fk(&Model, &State) -> Kin<S>` (world position and orientation of every link), `com`, `momentum`
  (linear and angular about the centre of mass), `energy` (kinetic, potential).
- `rnea(model, state, acc, ext) -> Vec<S>` (the joint forces that give these accelerations, gravity and outside
  forces included), `crba(model, state) -> MatD<S>` (the mass matrix), `forward(model, state, tau, ext) ->
  Vec<S>` (accelerations from joint forces). `ext`: a list of (link, world point, world force).
- `jt(model, kin, link, world_point, world_force) -> Vec<S>`: the joint forces equal to a force at a point.
- `integrate(model, state, acc, dt) -> State<S>` (semi-implicit Euler; quaternions by the exponential).
- Tests (on `anat::humanoid` and on small hand-made trees): `rnea(q, v, a) == crba(q) * a + rnea(q, v, 0)`
  to 1e-8 for random states; the mass matrix is symmetric and positive; a body thrown in the air has its
  centre of mass on the exact parabola and keeps its angular momentum to 1e-6 while its joints are driven;
  with no gravity and no torques energy and both momenta stay to 1e-6 over 2 s at 1 ms; a one-link
  pendulum's period matches 2 pi sqrt(I / m g l) within 0.5 %; `jt` matches differences of fk.

### sim (feature `sim`): `src/sim.rs`
The world the body lives in: floor, friction, muscles, time. Generic over `Scalar` so it can run backward.
- `Params<S>`: per link `kp kd strength`, limits and limit stiffness; contact (`kn dn kt dt_ mu`), gravity,
  step length; `Params::from_spec(&BodySpec)`.
- Muscles: each joint is pulled toward a target turn by `kp` and slowed by `kd`, computed for the END of the
  step (implicit: solve `(H + dt*Kd + dt*dt*Kp) a = ...`, "stable PD", Tan et al. 2011), so stiff muscles are
  stable at 480 steps a second. Torque beyond `strength` is cut off (smoothly). A joint past its limit is
  pushed back by a spring.
- Floor: every contact point is a spring-damper against the floor (smooth onset), with friction that HOLDS:
  a point that is down remembers where it landed and is pulled back there by a spring, up to `mu` times its
  load; beyond that it slides and the remembered point follows. A standing foot does not creep.
- `Control<S>`: target turn per link (and optional target turn rate), extra joint torques, outside forces
  (pushes), and the helper: a spring that pulls the root toward a given place and orientation with a cap in
  newtons (0 = off).
- `step(model, params, state, contacts, control) -> (State<S>, Contacts<S>, StepOut<S> { torque per link,
  floor force per contact point, helper force })`.
- `Sim` (f64): owns model, params, state; `frame(&Control, dt, substeps) -> FrameOut`; readers for the floor
  force and centre of pressure under each foot, centre of mass, energy.
- Tests: the humanoid standing in its rest pose with its muscles holding that pose stays up 10 s (pelvis
  within 2 cm, upright within 3 degrees, soles slide under 2 mm, no helper); dropped from 20 cm it lands
  and comes to rest; a block on a slope holds below atan(mu) and slides above; a pushed standing body's
  momentum changes by the impulse given; two runs are bit-identical; speed measured and printed.

### grad (feature `grad`): `src/grad.rs`
Physics run backward: the exact slope of an error with respect to muscle settings.
- `Rollout { start state, per-frame Control, substeps }`, `Loss { w_track, w_root, w_effort, w_smooth }`,
  `Wrt` (which of kp, kd, strength, limit lo/hi, for which links).
- `grad(model spec, params, &Rollout, reference poses, &Loss, &Wrt) -> GradOut { loss, parts, grad: Vec<f64>
  (one per chosen setting, in a documented order), names }`: the forward pass in f64 keeps every state;
  the backward pass rebuilds one step at a time on the tape and carries the adjoint back (memory = one
  step's tape). Kp, kd and strength are differentiated in log space (the slope of loss per doubling).
- `grad_forward` (the same by `Dual`) and `grad_diff` (central differences) for checking.
- Tests: on a 0.25 s rollout of the standing, reaching humanoid with floor contact the three agree to 1e-4
  relative for kp, kd of six joints; a gradient-descent loop on a body whose knee and hip muscles were
  made three times too soft cuts the loss by more than half in ten rounds; time per gradient for 60
  frames printed (aim: under 2 s).

### hand (feature `hand`): `src/hand.rs`
A hand that closes on things. Works on a `HandSpec`; never on single bones by hand.
- `Surface`: `Cylinder { a, b, r }`, `Capsule`, `Box`, `Ball`, placed in hand rest space, with
  `distance(p) -> f64` (negative inside) and `normal(p)`.
- `Intent { grip: Option<Surface>, form: Option<String>, tension: 0..1, lag: frames between fingers,
  order: PinkyFirst|IndexFirst, close_frames, release }`; `HandSolver::new(HandSpec)`, `set(Intent)`,
  `step(dt) -> HandPose`, `report() -> HandReport { state, contacts (digit, joint, depth), arch, tendon pull
  per finger, grip force N, holds (bool), slip margin }`.
- Closing: each finger curls (knuckle, middle, end joint tied as tendons tie them: the end joint follows
  the middle joint) until a segment meets the surface; that joint stops and the joints beyond it go on
  until they meet it too. The thumb comes across to oppose. Palm bones cup toward the surface, more on the
  pinky side. Neighbouring fingers cannot differ by more than the tendons allow EXCEPT where the surface
  holds one back. `tension` presses the pads in (up to 2 mm) and sets the grip force; `lag` staggers the
  fingers in time. Fingers never pass through the surface or through each other.
- Without a grip: `form` blends the named synergy from `anat`, with the same lag and tendon rules; no form
  and no grip = the relaxed cascade (never a flat hand).
- `holds`: with friction 0.6..0.9 on the pads, can this grip carry a prop of this mass at this
  acceleration (force balance over the contacts)?
- Tests: wraps a 16 mm, a 30 mm and a 60 mm cylinder (every finger has two or more segments within 1 mm
  of the surface, none deeper than 2.5 mm), a ball, a box edge; the arch is larger on thin handles; with
  lag 3 the fingers start 3 frames apart; release opens to the relaxed cascade; ring finger alone cannot
  curl 60 degrees with its neighbours straight; all joints stay in range; determinism.

### gait (feature `gait`): `src/gait.rs`
Walking and running from first principles: the teacher of the phase network, and a brain of its own.
- `Style([f64; 8])` with named parts `slump bounce sway arms width cadence lift droop` (each -1..1, 0 =
  neutral), `Style::named(name)` for at least: neutral, exhausted, proud, sneaky, angry, old, injured,
  drunk, heavy, light; `Style::mix(&[(name, weight)])`.
- `Steer { speed (m/s), turn (radians a second, + = to the left), style }`; `pace_to_speed(pace, leg)` and
  back: pace 0 stand, 0.5 an everyday walk, 0.7 a brisk walk, about 0.8 the change to a run, 1.0 a run,
  1.5 a sprint, scaled by sqrt(g * leg) so a small body and a tall body both look right.
- `Walker::new(&BodySpec)`, `steer(Steer, blend_frames)`, `step(dt) -> GaitOut { pose, phase (0..1, left
  heel strike at 0), feet down [bool; 2], root velocity, path ahead }`. The supporting foot is FIXED on the
  floor (legs by `kin::limb`), heel strike to toe-off rolls over the foot, the swing foot clears the floor,
  the pelvis bobs, sways, lists and turns with the legs, the chest counter-turns, the arms swing against the
  legs (more with speed, bent for a run), the head stays level. A run has a flight phase. Turning bends the
  path, leans into the turn and turns the feet with the path. Stopping and starting pass through a stand.
- Tests (humanoid, several statures): the stance foot slides under 1 mm; no foot under the floor; speed
  achieved within 3 % of asked, 0.6..4.5 m/s; cadence and stride inside human ranges at each speed; knees
  never bend backward and every joint stays in its limit; the centre of mass stays within 2 cm of the
  feet's line in a walk; turn 45 degrees a second holds a circle of the right radius; every named style
  changes the motion measurably and keeps all of the above; determinism.

AS BUILT (2026-11-12), where it differs from the plan above:
- The body's weight is PLANNED as a falling mass (the linear inverted pendulum): the point the floor pushes
  from follows the feet (heel to toe under a foot, over from the foot behind to the foot in front while
  both are down), the walker looks 1.6 s ahead at where that point will be, and moves it, never beyond the
  soles, to bring the body's falling point back onto its plan. The pelvis is then placed so that the whole
  body's centre of mass is where that plan has it. Before this the centre of mass went at one steady speed
  and the push point lay up to 6 cm outside the feet: a physics body could not follow it.
- A change of speed is never faster than a body can make it: `pick_up(v)` (0.8 m/s2 in a walk, up to 2 in a
  run) and `slow_down(v)`; `steer(.., 0)` still sets the speed at once, for samples only. `asked()` is the
  goal, `steering()` what the body is doing now. A standing body leaves its feet where they are; leaving a
  stand starts with the weight going over to one foot. `swing()` says how far each foot is through its time
  in the air.
- KNOWN LIMITS (measured by the tests): the push point at 2 m/s is still 12 cm ahead of the toes; while the
  body picks up speed the leg behind is at full stretch, holds the pelvis down by 2 or 3 cm, and lets it up
  within a frame when the foot leaves (`a_start_and_a_stop_are_measured`); the run has no tests of its own
  beyond the shared ones; statures other than 1.78 m and `write_bvh` are not tested.

### plan (feature `plan`): `src/plan.rs`
Target inpainting, the kinematic half: a few targets in, a whole balanced body out, every frame.
- `Target { id, link, pos: V3 (world), window: frames, lead: Option<link>, hold: Hold (Frames(n) | Forever |
  Touch), weight }`; `Planner::new(&BodySpec)`, `set(Target, now: &Pose) -> TargetInfo { reach, needs_step,
  steps, eta_frames, note }`, `lock(link, now)`, `clear(id)`, `targets() -> Vec<TargetState { id, state,
  error }>`, `step(dt, base: &Pose, feedback: Option<&Feedback>) -> PlanOut { pose, feet_down, com_ref }`.
  `base` is what the figure would do with no targets (its clip, its idle); the planner changes as little
  of it as the targets need.
- Reach order: arm, then shoulder and chest turn, then pelvis shift and turn, then a lean, then a STEP (or
  several) when the target is still out of reach or the centre of mass would leave the feet: pick the foot,
  shift the weight off it, swing it, land it, shift back. The centre of mass stays over the supporting
  feet (`kin::support`, `margin`) at every frame; a planted foot never slides.
- Timing: the target is met at the end of its window. `lead`: the lead link starts first and each link
  outward toward the target starts a little later, so the pelvis and chest are already turning when the
  arm goes (the motion runs out through the chain like a whip). A window too short for the steps it
  needs is reported (`eta_frames`), not faked.
- Several targets at once (two hands, a hand and a foot, a locked hand while the other reaches).
- `Feedback` (from the physics body, when it is on): centre of mass, its velocity, which feet press.
- Tests (humanoid): a grid of 60 hand targets around the body, in reach and up to 1.2 m beyond: each is
  met within 1 cm at the end of the window or reported as needing more time, the centre of mass never
  leaves the support by more than 1 cm, planted feet move less than 1 mm, joints stay in limits, no frame
  jumps (largest joint step under 12 degrees a frame); with `lead` pelvis the pelvis's speed peaks before
  the chest's and the chest's before the hand's; a locked left hand stays within 5 mm while the right
  reaches; releasing a target blends back to `base` with no jump.

AS BUILT (2026-11-12), two things found in the engine with a real clip as `base`:
- A clip's knees point a little out or in. The leg solver had its own rule for where a knee points, so the
  legs twitched by a few degrees when a target was set and again when the last one had gone. It now keeps
  each knee as far to the side of its rule as `base` has it (`knee_of`, `kin::bend_side`).
- A clip may have a joint a degree outside its range. Such a joint used to be pulled wholly back into its
  range as soon as the planner added anything to it, and let out again when it stopped: a jump. It is now
  held to no further out than `base` has it (`hold_free`).

### track (feature `track`): `src/track.rs`
The physics body follows a reference pose with its own muscles and keeps its balance.
- `Tracker::new(&BodySpec, start: &Pose)`, `options(PhysOpt { assist: 0..1, gravity, friction, substeps,
  strength })`, `step(dt, reference: &Pose, hint: Option<&RefHint { feet_down, com_ref }>) -> Pose` (the
  simulated pose), `push(link, impulse: V3)`, `state() -> PhysState { com, com_vel, feet: [Foot { down, force,
  cop }; 2], margin, assist_n, assist_pct, track_deg, fallen, torques: Vec<(link, N·m, share of strength)> }`,
  `muscle(link) / set_muscle(link, kp, kd, strength, limit)`, `history(frames) -> Rollout + reference` (the
  last frames, for `tune`).
- Balance without cheating first: the reference is followed joint by joint; on top, feedback moves the
  ankles, hips and trunk to keep the centre of mass over the feet (where it is and how fast it moves against
  the reference), and the stance leg carries the body's weight. Then the HELPER: a spring on the pelvis
  toward the reference, capped at `assist` times the body's weight. It is reported every frame
  (`assist_pct`): 0 means the muscles did everything.
- Falls are real: past the cap the body goes down, `fallen` says so, `reset` stands it up.
- Tests (humanoid, assist 0.15 unless said): stands 20 s; follows a slow squat and a two-arm raise within 6
  degrees rms; a 30 N·s shove at the chest is ridden out, a 150 N·s one knocks it down; follows the
  `gait` walker at 1.3 m/s for 8 s with assist under 20 % of body weight on average and the pelvis within
  12 cm of the reference; with assist 0 it still stands 20 s and squats; all numbers printed.

AS BUILT (2026-11-12), where it differs from the plan above:
- The reference is laid over the body: `anchor()` is how far the body's standing feet are from the
  reference's, and the helper's target and the balance feedback are measured from there, so a body that has
  got ahead of or behind its reference is not dragged. The helper's dampers work against the reference's
  own velocity (`sim::Control::root_rate`), not against the world: before that the helper braked every walk.
- The balance feedback keeps its error along the world's axes and answers along the BODY's own front and
  side. (It used to answer along the world's, which was right only for a figure facing +z: one that had
  turned round fell to a light shove. Found live in the engine, 2026-11-12; `tests/walk.rs` now shoves and
  walks the body facing four ways.)
- `lead` (how much of the reference's accelerations the muscles are told ahead) is 0: telling them all of
  it made walking worse (measured).
- Walking on the gait model, measured in `tests/walk.rs` with the helper at 15 %: no fall in 8 s at 0.5, 1.0
  and 1.4 m/s, joints within 2 degrees of the model's. KNOWN LIMITS, printed by the tests: with no helper it
  falls within three seconds; from about 1.5 m/s up it falls; it does not step to catch a shove.

### tune (feature `tune`): `src/tune.rs`
NOT BUILT. The tuner is the Lisp word `auto-tune` (GOAL's prelude): it asks the engine for the slopes
(`anim.grad`, which is `grad::grad` over the tracker's `history`), runs a gradient rule written in Lisp and
gives every change back as a `joint-mod` form; the engine side of the forms (set, list, save, load, a rig's
file) is `src/anim/kata_grad.rs` in the engine. What follows was the plan for a tuner inside this crate.
Gradients in, muscle settings out, as Lisp text.
- `grad(&Tracker, &Wrt, frames) -> TuneGrad { loss, parts, per link: value and slope for kp, kd, strength,
  limit }` over the tracker's last frames (replayed with the same targets, pushes and helper).
- `Rule`: `descend { rate, max_step }` (move each setting against its slope, at most `max_step` doublings)
  as the default; rules are data so the Lisp side can bring its own.
- `forms(who: &str, table) -> Vec<String>`: one `(joint-mod "who" "muscle.<role>" :role "<role>" :mode
  "muscle" :kp .. :kd .. :strength ..)` per changed link and `(joint-mod ... :mode "limit" :range [lo hi])`
  for limits; `parse(text) -> table` reads them back (the file `assets/muscles/<rig>.lisp`).
- `auto(&mut Tracker, reference source, rounds, &Rule) -> TuneLog` for tests and the command line.
- Tests: forms parse back to the same table; on a tracker with detuned legs `auto` cuts the tracking loss
  by more than half within ten rounds and the written forms, loaded into a fresh tracker, reproduce the
  tuned loss.

### phase (feature `phase`): `src/phase.rs`
Walking as one continuous learned function (in the style of PFNN / learned motion matching).
- Features in, pose out, per frame: in = the path (12 samples, past and ahead, positions and directions in
  the root's frame), the style vector, the pace, the last pose and turn rates; out = the next pose, the
  root's motion, the phase step, the feet-down flags and the path ahead as the network expects it.
  Poses are on the standard humanoid, lengths divided by leg length; `kin::Retarget` carries them to a rig.
- `dataset(cfg) -> Dataset` from the `gait` walker over paces, turns and styles (and from track files of
  real captures when there are any: `add_track`), `train(cfg) -> PhaseNet`, save and load.
- `Brain::new(&BodySpec, net: Option<PhaseNet>)`: with a net it runs the net (then locks the stance foot
  with `kin::limb`); without one, or when asked, it runs the walker. `steer(SteerCmd { pace, speed, style,
  turn, toward, blend })`, `step(dt) -> (Pose, PhaseState { phase, pace, speed, cadence, stride, heading,
  turn, style, brain, feet, path })`. A steer change never resets the phase: path and style blend over
  `blend` frames.
- Tests: a small net trained in the test (seconds) reproduces the walker within 4 degrees mean on held-out
  steering; steering changes (pace 0.4 to 1.0, style neutral to exhausted, turn 0 to 45) give no jump
  (largest joint step under 10 degrees a frame) and no phase reset; stance foot slide under 5 mm after the
  foot lock; the brain without a net equals the walker.

AS BUILT (2026-11-12): `phase.rs` is there and trained (`assets/kata/phase.pfn`: two layers of 128, 38 000
frames of the walker from a shuffle to a run, a minute to train; 0.5 degrees a joint from the walker on
steerings it was not shown). It differs from the plan in what the network decides: its input is the pace,
the turn rate and the style (no path samples, no last pose), its phase is the walker's, and its output is
the pose of the steady cycle. So the walker keeps the clock, the path, the pelvis and the standing leg, and
the network gives the body above the pelvis and the leg in the air (`Brain`). There is no foot lock by
`kin::limb`: bending the network's legs to the planted feet jumped by 25 degrees a frame where a leg was
near full stretch (measured), so a standing leg is taken whole from the walker. `add_track` (learning from
captured motion) is not built.

### figure (feature `figure`): `src/figure.rs`
NOT BUILT in this crate. The one object per live figure is `Figure` in the engine (`src/anim/kata.rs`, with
`kata_hand.rs`, `kata_anat.rs`, `kata_grad.rs`): it runs brain or clip, then planner, then physics, then
hands, in that order. The bin `kata` below is not built either. What follows was the plan.
One object per live figure for the engine: `Figure::new(BodySpec, HandSpecs, start)`; every Lisp command
has one method here; `update(dt, base: &Pose) -> FigureOut { pose, hands: [Option<HandPose>; 2], state }`
runs brain or base, then planner, then physics, then hands, in that order. Plain data in and out.

### bin `kata`: `src/bin/kata.rs`
`kata selftest`, `kata bench`, `kata train-phase --out <file> ...`, `kata demo <name> --bvh <file>` (writes
a run as a BVH file so it can be looked at in any 3D program).
