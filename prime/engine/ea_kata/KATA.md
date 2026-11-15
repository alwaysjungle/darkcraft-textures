# KATA: five solvers, steered live from the GOAL listener

KATA is the part of World Planner's Animation Kit that gives a figure weight, balance, hands, a gait and an
anatomy, and lets Lisp steer all of it while the figure moves. This file is the map: how the listener
reaches each solver, and the exact commands. How it is built is in DESIGN.md.

## 1. What is inside, said plainly

The request named five research systems. Each of them is a trained network or a licensed model that cannot
simply be put into an engine: they need large capture sets, days of training on big graphics cards, or
licences. KATA builds the same five jobs natively, in Rust, inside the engine, with no outside model:

| Asked for (in the style of) | The job | What KATA runs |
|---|---|---|
| MaskedMimic | one physics controller that fills in the whole body from a few targets | A physics body (rigid links, muscle torques, floor forces, friction, gravity), a planner that fills in the body from targets (reach, lean, step, lead bone), and balance feedback. No trained policy yet: the "fill in" is planned, the physics is real. |
| Warp (differentiable physics) | physics that can run backward to give exact error slopes | KATA's own simulator, written so every step can be run backward. The slopes are exact (checked three ways in the tests). |
| FürElise / OMOMO | hands with tendons that close on objects; the body follows the object | A hand solver: fingers curl until they meet the surface, tendons tie the joints, the palm cups, fingers lag, grip force and slip are computed. No trained network. |
| PFNN / learned motion matching | gait as one continuous function of phase, path and style | A real phase-functioned network, trained inside KATA. Today its teacher is KATA's own gait model; with motion capture it learns from people. |
| SKEL / MANO | what a human body and hand are | KATA's own tables from published measurements (lengths, masses, joint axes and ranges, strengths, volumes). Neither licensed model is used or copied. |

## 2. How the listener hooks in

```
 you / an AI director                        the engine (one frame, 60 a second)
 ---------------------                       -----------------------------------
 goal.exe  (the listener)                    for every figure:
   (steer-phase :pace 0.7 ...)   ---+          1. base pose      its clip, or the PHASE brain    <- steer-phase
   (inpaint-target :r-hand ...)     |          2. PLANNER        targets fill in the body        <- inpaint-target
   (hand-intent :left ...)          |          3. PHYSICS        muscles, floor, gravity         <- physics, push
   (joint-mod ... :mode "muscle")   |          4. HANDS          grip, tendons, lag              <- hand-intent
   (skel :stature 1.75)             |          5. joint-mods     live turns                      <- joint-mod
        |                           |          6. ANATOMY        every joint held to its range   <- skel, mano
        v                           |          7. helper bones, skin, draw
   one line of JSON over            |
   127.0.0.1:47800  ----------------+--> serve.rs -> anim::api -> the figure's solvers (crate ea_kata)
                                              ^
   the engine's own Lisp (processes that      |    the same words, with no socket in between
   run every frame: an AI director) ----------+
```

- A command is one small message. It sets a target, a number or an intent and returns at once; the solvers
  do the work inside the engine's frames. Nothing blocks the frame except `physics-grad`, which runs on a
  worker and is polled.
- Every reply is data: what the engine understood (the world position of a target, in metres), what it will
  do (needs a step, will arrive at frame 38) and what stops it (out of range, outside the anatomy).
- Permanent state lives in Lisp files the engine reads by itself and reloads when they change:
  `assets/lessons/*.lisp` (the never-do rules), `assets/muscles/<rig>.lisp` (tuned muscles, as joint-mod
  forms), `assets/kata/styles/*.lisp` (gait styles), `assets/kata/anat/<rig>.lisp` (anatomy overrides).

## 3. Words every command shares

- **The figure.** `(figure "hero" :rig "kata_m" :at [21.5 2.0 32.5])` puts a standing figure in the world
  (it plays `idle`) and makes it the current figure, `*figure*`. `(figure "hero")` only selects it. Every
  command below acts on the current figure, or on the one named by a leading string:
  `(physics "fighter" :on)`.
- **A bone** is a kit role as a string (`"hand.R"`) or a keyword: `:r-hand :l-hand :r-foot :l-foot :pelvis
  :chest :head :spine :neck`, and by joint: `:r-shoulder` (upperarm.R), `:r-elbow` (forearm.R), `:r-wrist`
  (hand.R), `:r-hip` (thigh.R), `:r-knee` (shin.R), `:r-ankle` (foot.R). `:hand-r` and `:right-hand` mean
  the same as `:r-hand`.
- **A place**:
  - `(pos x y z)` is in CENTIMETRES in the figure's own space at the moment the command is given: the
    origin is on the floor under its pelvis, x is to its left, y is up, z is the way it faces.
  - `(world x y z)` is in metres in the world, like every other position in the kit.
  - `(bone-of "partner" :head)` is another figure's bone and is followed as it moves.
  - a prop (`prop-sword`) is the place of its grip.
- **A frame** in a live command is 1/60 of a second.
- Every reply repeats the place in world metres, so a wrong unit or axis shows at once.

## 4. The commands

### 4.1 Physics body and target inpainting

```lisp
(physics :on)                          ; the current figure gets weight: muscles, floor, friction, gravity
(physics "fighter" :on :assist 0.15 :friction 0.9 :gravity 9.81 :strength 1.0 :show #t)
(physics :off)
(physics-state)                        ; centre of mass, floor forces, helper force, torques, fallen?
(push :chest [0 0 -40])                ; a shove: 40 newton-seconds backward on the chest (figure space)
(physics-reset)                        ; stand a fallen figure up again

(inpaint-target :r-hand (pos 120 80 40) :frame-window 15 :lead-bone :pelvis)
(inpaint-target "fighter" :l-foot (pos 30 0 60) :frame-window 40 :hold 0)
(inpaint-lock :l-hand)                 ; mask it where it is now
(inpaint-release :r-hand)              ; unmask one; (inpaint-release) unmasks all
(inpaint-targets)                      ; what is masked now, each with its live error
```

- `:assist` is the helper: a spring on the pelvis toward where the body should be, capped at that share of
  the body's weight. 0 = muscles only. `physics-state` always says how much of it was used.
- `:show #t` draws the centre of mass, the support under the feet, the floor forces and the targets.
- `inpaint-target bone place`: `:frame-window n` (frames until the bone is there, default 30), `:lead-bone b`
  (the bone that starts first; the motion runs out from it to the target bone; default `:pelvis`), `:hold`
  (`#t` = until released, the default; `n` = frames, then let go; `0` = touch and let go), `:weight` 0..1,
  `:id "name"` (default: the bone; a second target with the same id replaces the first).
- With physics off the planner moves the figure directly; with physics on the muscles carry it there.
- The clip's own pose goes through as the animator made it: a solver that has nothing to do leaves the
  figure exactly its clip, and starting or ending a solver does not make it twitch (the anatomy's limits hold
  what the solvers add, not the clip; the planner's legs keep the knees where the clip points them).
- The body keeps its balance along ITS OWN front and side, so it stands, walks and rides out a shove the same
  whichever way it faces. The reference it follows is laid over where its feet really stand, so a body that
  has got a little ahead of or behind its reference is not dragged back by the helper.
- NOT WIRED YET: a `place` on a prop or on another figure's bone (the engine says so; give `(pos x y z)` or
  `(world x y z)`), and a step to catch a shove (a shove too big for the ankles and the helper fells it).

| engine method | params | reply |
|---|---|---|
| `anim.phys` | `name`, and any of `on`, `assist`, `friction`, `gravity`, `strength`, `substeps`, `show`; `reset: true` | `{physics: {on, mass_kg, com:[x,y,z], com_vel, support: {margin_cm, left: {down, force_n, cop:[x,z]}, right: {..}}, assist_n, assist_pct, track_deg, fallen, torque: [[role, nm, share]..]}}` |
| `anim.phys.push` | `name`, `role`, `impulse: [x,y,z]` (N·s), `space: "figure"` or `"world"` | `{pushed: {role, impulse_world}}` |
| `anim.inpaint` | set: `name`, `role`, `place`, `window`, `lead`, `hold` (frames, -1 = until released), `weight`, `id`; lock: `name`, `role`, `lock: true`; release: `name`, `id` or `role`, `off: true` (no id = all); list: `name` | `{target: T}` or `{targets: [T..]}`; `T = {id, role, world:[x,y,z], window, window_s, lead, hold, state: "reaching"/"held"/"released"/"late", error_cm, reach: {dist_m, needs_step, steps, eta_frames}, note}` |

A `place` on the wire is `{space: "figure", unit: "cm", at: [x,y,z]}`, `{space: "world", unit: "m", at: [..]}`,
`{name: "partner", role: "head"}` or `{prop: "prop-sword"}`.

### 4.2 Backward physics and gradient rules

```lisp
(physics-grad :joints [:r-knee :l-knee] :wrt [:kp :kd] :frames 60)
;; -> {:loss 0.041 :parts {:track .. :effort .. :smooth ..}
;;     :grad {"shin.R" {:kp -0.012 :kd 0.003} ..} :values {"shin.R" {:kp 420 :kd 38 :strength 240 :range [0 140]} ..}}

(joint-mod "fighter" "muscle.shin.R" :role "shin.R" :mode "muscle" :kp 420 :kd 38)     ; hot-patch one muscle
(joint-mod "fighter" "limit.shin.R" :role "shin.R" :mode "limit" :range [0 140])       ; and one joint's range
(joint-mod "kata_m" "muscle.shin.R" :role "shin.R" :mode "muscle" :kp 420 :kd 38)      ; a RIG name: permanent, for every figure of that rig

(defgrad-rule careful (role param value slope) (* value (exp (* -0.3 (max -1 (min 1 slope))))))
(auto-tune :joints :all :wrt [:kp :kd] :rounds 8 :frames 60 :rule 'descend :save #t)
;; -> {:before 0.041 :after 0.006 :rounds 8 :file "assets/muscles/kata_m.lisp"
;;     :forms ((joint-mod "kata_m" "muscle.shin.R" :role "shin.R" :mode "muscle" :kp 431.0 :kd 36.2) ..)}

(muscles)          ; the whole table of the current figure
(muscles-save)     ; write it to assets/muscles/<rig>.lisp as joint-mod forms
(muscles-load)
```

- `physics-grad` replays the figure's last `:frames` frames of physics with the same targets and pushes and
  returns the exact slope of the error for every setting asked for. A slope says how the loss changes per
  doubling of the setting; negative = raise it.
- A gradient rule is a Lisp function: role, setting, value and slope in, the new value out. `auto-tune`
  asks for the slopes, runs the rule, writes each change as a `joint-mod` form (code that is also data),
  evaluates it (the muscles change while the figure moves), and repeats. `:save #t` writes the forms to the
  rig's file, which the engine loads for every figure of that rig from then on.
- The replay holds every frame's targets as they were. A slope is the slope of "the same commands, other
  muscles": it does not know how the balance feedback or the planner would have answered a changed muscle.
- `physics-grad` needs physics on and frames behind it; the body keeps its last 240 frames (4 seconds). The
  engine works the slopes out on a thread of its own, beside its frames.
- A range given with `:mode "limit"` is never wider than the body's own envelope: the reply's `:anat` says
  when it was held. Given a rig's name, a muscle joint-mod holds for every figure of that rig, those playing
  now and those made later.

| engine method | params | reply |
|---|---|---|
| `anim.grad` | start: `name`, `roles` (list or `"all"`), `wrt` (list of `"kp" "kd" "strength" "limit"`), `frames`; poll: `job` | `{job, done: false}` while it runs, then `{job, done: true, loss, parts: {track, effort, smooth}, grad: {role: {kp, kd, strength, lo, hi}}, values: {role: {kp, kd, strength, range}}, frames, ms}` |
| `anim.mod` (more modes) | `name` (figure or rig), `id`, `role`, `mode: "muscle"` with any of `kp`, `kd`, `strength`; or `mode: "limit"` with `range` (`[lo, hi]` degrees for a hinge, `{x:[..], y:[..], z:[..]}` otherwise) | `{mod: {..}, anat: {ok, clamped: [..], why}}` |
| `anim.muscle` | `name`; with `save: true` or `load: true` | `{rig, muscles: [{role, kp, kd, strength, range}]}`; save: `{file, forms}` |

### 4.3 Hands

```lisp
(defprop prop-sword (cylinder :r 0.016 :len 0.26) :in :r-hand :mass 1.2)       ; a handle that rides in the right hand
(defprop rail (cylinder :r 0.02 :len 1.2) :at (world 22.0 3.0 33.0) :along [1 0 0])
(hand-intent :left :grip-surface prop-sword :tension 0.85 :cascade-lag 3)
(hand-intent :right :form 'fist :tension 0.6)
(hand-intent :left :release #t)
(hand-state :left)
;; -> {:intent "grip" :state "holding" :contacts 11 :arch_deg 14.0 :grip_n 290 :holds #t :slip_margin 2.4
;;     :tendon {:index 0.0 :middle 0.2 :ring 0.5 :pinky 0.7}}
(props)
```

- A prop is a simple surface: `(cylinder :r :len)`, `(capsule :r :len)`, `(box :size [x y z])`, `(ball :r)`,
  in metres. `:in :r-hand` puts it in that hand at the natural grip; `:at place :along [x y z]` stands it in
  the world. The engine draws it.
- `hand-intent side`: `:grip-surface prop` closes the hand on it (fingers stop where they meet it, the palm
  cups to it); `:form` one of `relaxed open spread fist point pinch hook knife cup`; `:tension` 0..1 (how
  hard: pad pressure, grip force, a stiffer wrist); `:cascade-lag n` (frames between one finger and the
  next); `:order 'pinky-first` or `'index-first`; `:frames n` (how long the closing takes, default 10);
  `:release #t`. `side` is `:left`, `:right` or `:both`.
- The hand solver works on the rig's own finger bones (`anat::hand_on` lays the standard hand on them), so a
  rig needs its finger bones: the three joints of every finger and of the thumb, from the knuckle on. A rig
  without them (the mannequin) says so. While a hand has an intent its fingers replace the clip's; a hand
  that has let go and come to rest hands its fingers back to the clip. Nothing else of the figure is touched.
- NOT WIRED YET: a grip on a prop that stands in the world, or that rides in another hand, closes the fingers
  on the prop's shape where the hand is, and the reply's `note` says so. The arm is not sent to the prop: the
  planner places a hand, it does not turn the wrist to a handle yet. Bring the hand there with
  `inpaint-target` for now.

| engine method | params | reply |
|---|---|---|
| `anim.prop` | `id`, `shape: {kind: "cylinder"/"capsule"/"box"/"ball", r, len, size}`, `in: {name, hand: "L"/"R"}` or `at: place` and `along: [x,y,z]`, `mass`, `show`; `id` + `off: true`; none = list | `{prop: {..}}` or `{props: [..]}` |
| `anim.hand` | `name`, `side: "left"/"right"/"both"`, any of `grip` (prop id), `form`, `tension`, `lag`, `order`, `frames`, `release`; `name` + `side` only = state | `{hand: {side, intent, state: "closing"/"holding"/"opening"/"free", contacts, arch_deg, grip_n, holds, slip_margin, tendon: {index, middle, ring, pinky}}}` (both: `{hands: {left: {..}, right: {..}}}`) |

### 4.4 Phase-steered gait

```lisp
(steer-phase :pace 0.7 :style-vector 'exhausted :turn-arc 45.0)
(steer-phase "fighter" :pace 0.35 :style-vector {"exhausted" 0.6 "proud" 0.4} :toward (world 30 2 40) :blend 30)
(steer-phase :pace 0)                  ; come to a stand
(steer-phase :off #t)                  ; back to its clip
(phase-state)
;; -> {:on #t :phase 0.37 :pace 0.7 :speed_mps 1.9 :cadence_hz 1.05 :stride_m 1.8 :heading_deg 12.0 :turn_dps 45.0
;;     :style {"exhausted" 1.0} :brain "net" :feet {:left #t :right #f} :path [[x z] ..]}
(styles)                               ; the named styles and their numbers
(defstyle weary :slump 0.7 :cadence -0.25 :lift -0.5 :sway 0.4 :arms -0.6 :droop 0.6)
```

- `:pace`: 0 stand, 0.5 an everyday walk, 0.7 a brisk walk, about 0.8 the change to a run, 1.0 a run, 1.5 a
  sprint; scaled to the figure's leg length. `:speed` gives metres a second instead.
- `:turn-arc`: degrees the path ahead bends each second, positive to the figure's left. `:toward place`
  steers to a point and stops there.
- `:style-vector`: a named style, a mix of named styles with weights, or eight numbers
  (`slump bounce sway arms width cadence lift droop`, each -1..1). Styles are points in one space, so any
  mix is a style and a new style needs no retraining.
- `:blend n`: frames over which the change comes in (default 20). The phase is never reset: the stride
  morphs. A change of SPEED is never faster than a body can make it: the gait model picks speed up at 0.8
  m/s2 in a walk (up to 2 m/s2 in a run) and loses it at 1 m/s2 (up to 2.5), whatever `:blend` says.
- What is not said stays as it was last asked. One exception: told to stand (`:pace 0`) with nothing said
  about turning, the turn is dropped too. A turn on the spot is asked for in words: `:pace 0 :turn-arc 40`.
- The reply gives what was ASKED (`pace`, `speed_mps`, `turn_dps`, the cadence and stride that go with them)
  and, under `now`, what the body is doing at this moment on its way there.
- WITH PHYSICS ON the gait model is only the reference: the physics body walks it on its own muscles, and the
  figure's root goes where the body really is. Measured (ea_kata `tests/walk.rs`, helper at its usual 15 %
  of body weight): it walks, turns and stops at 0.5 to 1.8 m/s (a brisk walk), joints within 2 degrees of
  the model's, and rides out a light shove while standing, whichever way it faces; at 1.4 m/s it walks with
  the helper at 10 % as well. KNOWN LIMITS: with no helper it falls within three seconds; a run has not been
  shown to stay up, and the reply's `note` says so; it walks 5 to 10 % faster than asked (nothing closes
  the loop on speed yet); a body that has fallen stops the gait model where it is (`physics-reset` stands it
  up).
- HOW THE GAIT MODEL KEEPS ITS MOTION EVEN (measured frame by frame, `tests/gait.rs` and the films of
  `anim.film`): a foot is planted for where the body WILL be when it is over that foot, with the speed
  changing as it is changing (planted for the speed of the moment, a body that picked up speed outran the
  foot behind it, sank 9 cm and sprang back up in one frame); a foot that leaves the floor goes on at the
  speed its roll gave the ankle; the pelvis looks a quarter of a second ahead and starts down in time for
  the reach of a foot that is about to land, comes up again no faster than a body does, and brakes as it
  arrives. The pelvis's acceleration up and down now stays under 6 m/s2 in a steady walk and under 12
  through a start and a stop (the old pops were 20 to 70). A walk that starts takes over on the feet the
  figure stands on. A stand under the gait brain breathes, shifts its weight a few millimetres and looks
  about. In a walk the forearm folds as the arm comes forward and the hand trails it.
- KNOWN LIMITS of the gait model: coming to a stand it may shuffle a foot a few centimetres to square its
  feet; a stop from a run sinks deep (16 cm) on its way down; the pelvis runs ahead and falls behind the
  body's weight by about a quarter of its speed within each step (it gives way to the legs' swing).
- NOT WIRED YET: `:toward` (the engine says so). The network has only the gait model as its teacher: no
  captured motion has been learned.
- `:brain 'net` or `'model`: the phase network or the gait model it learned from; `phase-state` says which
  one is walking. The default is the gait model: the network is used when it is asked for. The network
  (ea_kata `phase`, a phase-functioned network of two layers of 128, read from `assets/kata/phase.pfn`) has
  learned the gait model's steady walk and run as a function of the stride's phase, the pace, the turn and
  the eight style numbers. Measured against the gait model on walks it was never shown: 0.5 degrees a joint
  on average. With the network on it gives the body above the pelvis and the leg in the air; the gait model
  keeps the clock, the path, the pelvis and the standing leg, so a planted foot never slides. A network is
  used on a figure only after it has passed its check on that figure's body (4 degrees a joint at most);
  without the weights file the reply's `note` says so and the gait model walks. `cargo test --test phase --
  --ignored train_the_net_the_engine_uses` in `engine/ea_kata` trains it again (about a minute).

| engine method | params | reply |
|---|---|---|
| `anim.phase` | `name`, any of `pace`, `speed`, `style` (name, `{name: weight}` or 8 numbers), `turn` (degrees a second), `toward: place`, `blend`, `brain`; `off: true`; `name` only = state | `{phase: {on, phase, pace, speed_mps, cadence_hz, stride_m, heading_deg, turn_dps, style, brain, feet: {left, right}, at: [x, z], now: {speed_mps, cadence_hz, stride_m, turn_dps}, path: [[x,z]..], note?}}` |
| `anim.phase.styles` | - | `{dims: [8 names], styles: [{name, dims: {..}}]}` |
| `anim.phase.style` | `id`, `dims: {slump: 0.7, ..}` | `{style: {name, dims}}` |

### 4.5 Anatomy

```lisp
(skel)                                 ; the body: stature, mass, segments, joints
(skel :stature)                        ; read one number
(skel :stature 1.75)                   ; write one: masses, strengths and the physics body follow
(skel :joint :r-elbow)                 ; -> {:kind "hinge" :axis [-1 0 0] :range [0 150] :strength_nm 72}
(skel :joint :r-elbow :range [0 145])  ; narrow one joint for this rig
(skel-fit)                             ; how the rig's own proportions sit against a human of that stature
(mano :left)                           ; the hand: lengths, joints, ranges, and its pose as synergy weights
(mano :left :pose {"fist" 0.6 "spread" 0.2})
(anat-check '(joint-mod "fighter" "bad" :role "forearm.R" :mode "rotate" :deg [0 0 25]))
;; -> {:ok #f :why "forearm.R is a hinge: it bends about one axis only; this asks 25 degrees of side bend"
;;     :hint "bend it with :deg [x 0 0], or turn the hand instead"}
(export-clip "ks_smash" :to "exports/ks_smash.glb")     ; bake, hold every frame to the envelope, write it out
```

- Every `joint-mod` is checked against the body's envelope when it is given (the reply's `:anat`:
  `{:ok :why :hint :clamped}`), and what joint-mods ADD is held to the envelope every frame before the bones
  are drawn: an elbow or knee turns about its one axis, no joint leaves its range. A link that joint-mods
  turned to outside is put back on the envelope's edge; a joint-mod that stays inside is not touched.
- The CLIP is the animator's and is never changed by the anatomy: a clip may have a joint a degree or two
  outside the envelope (the idle clip of kata_m has four, the worst by 3.6 degrees), and that much stays,
  also under a joint-mod on that joint.
- A joint-mod that aims at something (`look-at`, `reach`) depends on where its target is, so it is not
  judged when it is given; it is held every frame like the rest.
- NOT WIRED YET (the engine says so): writing a body number (`(skel :stature 1.75)`), narrowing a joint
  through `skel :joint` (use a `joint-mod` with `:mode "limit"`), `mano` (`anim.anat.hand`) and `export-clip`
  (`anim.export`). Finger bones are not in the body's envelope: a joint-mod on a finger is not judged here
  (the hand solver keeps its own ranges). "No limb passes through the body" is checked by ea_kata
  (`anat::collide`) but not applied in the engine yet.

| engine method | params | reply |
|---|---|---|
| `anim.anat` | `rig` or `name`; with `key` = read one; with `key` and `value` = write one | `{anat: {stature_m, mass_kg, sex, segments: {role: {length_m, radius_m, mass_kg}}, joints: {role: {kind, axis, range, strength_nm}}}}` or `{key, value}` |
| `anim.anat.joint` | `rig` or `name`, `role`, optional `range`, `strength` | `{joint: {role, kind, axis, range, strength_nm}}` |
| `anim.anat.fit` | `rig` or `name` | `{fit: {score, notes: [..], segments: {role: {ratio, off_pct}}}}` |
| `anim.anat.hand` | `rig` or `name`, `side`, optional `pose: {synergy: weight}` | `{hand: {length_m, digits: {..}, pose: {..}, synergies: [names]}}` |
| `anim.anat.check` | `name` or `rig`, `mod: {role, mode, deg, ..}` | `{ok, why, hint, clamped}` |
| `anim.export` | `clip` or `beats`, `rig`, `out`, `fps` | `{path, frames, bones, gate: {ok, held, worst}}` |

### 4.6 The clock (for recording)

```lisp
(anim-clock :manual #t)    ; figures stop following real time
(anim-step 1/30)           ; every figure advances by exactly that much on the next frame
(anim-clock :manual #f)
```

| engine method | params | reply |
|---|---|---|
| `anim.clock` | `manual: bool`; or `step: seconds` | `{clock: {manual, time_s}}` |

### 4.7 Takes and films: seeing what the solvers really do

A picture shows a pose; it does not show a hitch, a pop or a sliding foot. A TAKE records what a figure really
does, frame by frame (its clip with the joint-mods, the steering, the physics body and the hands on top), and
is then a clip like any other: the kit checks it, draws its sheet, plays it. A FILM draws a clip or a take
for judging motion over time: frames from the side and from the front, by a camera that goes and turns with
the figure, and under them curves over the same frames (the pelvis's height, how far each sole is off the
floor, the speed of the pelvis and of the body's whole weight, the most any joint turns in a frame, and when
each foot touches the floor).

```lisp
(take "hero" :as "tired_walk" :seconds 2)        ; -> {:name "tired_walk" :state "recording" ...}
(take "hero" :as "tired_walk" :seconds 2 :wait #t) ; answers when it is done
(take-state "tired_walk")                        ; -> {:state "done" :frames 61 :seconds 2.0 :moved_m 2.5 ...}
(film "tired_walk")                              ; -> {:film "...png" :numbers {:bob_cm :hitch_mm ..} :score :fails :hints}
(check "tired_walk")  (sheet "tired_walk")  (play "tired_walk")
(takes)  (save-take "tired_walk")  (drop-take "tired_walk")
```

- A take starts at the origin facing ahead, wherever the figure stood (`:place #t` keeps place and facing).
  It plays on the rig it was recorded on. It may not have the name of a clip file.
- For frames of exactly equal length record on the manual clock (4.6): on real time the frames are as even
  as the window's.
- What the check makes of a take: a foot counts as planted while its whole sole lies on the floor, so a
  planted foot that creeps is a slide; frames in which the body travels are not held to the standing
  balance rule (a walk keeps its balance by where it steps next).
- `hitch_mm` in a film's numbers is the largest change of the pelvis's rise from one frame to the next, with
  its frame: a pop. `flight_frames` counts frames with no foot on the floor: a run has some, a walk none.
- This is how the gait model's faults were found and are kept away: `tools/kata/probes/film_probe.sh` films
  every solver's motion in one run.

| engine method | params | reply |
|---|---|---|
| `anim.take` | `name, as, seconds, fps?, place?`; `{as}`; `{name, stop}`; `{}`; `{as, drop}`; `{as, save}` | `{take: {name, state, figure, rig, fps, frames, seconds, moved_m, path_m, turned_deg}}`; `{takes, recording}` |
| `anim.film` | `clip` (a clip or a take), `cells?`, `from?`, `to?`, `out?`, `rig?` | `{film, frames, cells, numbers, score, pass, fails, hints}` |
