# Animation Kit (AK): rigging and animation that is stupid simple for an AI, and not limited

User 2026-11-06: "make riging and animation stupid simple ok for ai, like easy to do amaziing character animations
... i dont care how you do it ... just make sure its not limited".

**Clarified by the user (2026-11-06):** "to be clear eaasy for you claude to build in the engine / no using ai
generation in the literal sense". So:
- **The user of this kit is Claude**, authoring by hand through JSON and wpctl. Every design choice is judged by how
  fast and how well Claude can author, check and fix a clip.
- **No generative AI anywhere in the pipeline:** no ML models, no neural motion synthesis, no text-to-motion
  services (Meshy, Higgsfield or any other), no learned auto-riggers. Everything is deterministic, readable code:
  IK, splines, springs, geometry (medial axis, heat diffusion) and Claude's own authored data.
- **The authoring loop is the product:**
  1. Claude edits a beats file.
  2. A hot reload re-bakes it in the studio.
  3. `anim.check` returns numbers with fix hints that name the beat, the role and the frames (for example
     "foot.L slides 3.2 cm, frames 12-18 (beat 'step'): plant it or lower pelvis.drop").
  4. `anim.sheet` returns the picture.

  One clip should take a handful of calls, not dozens.

## Principles
1. **Speak intent, not keyframes.** An AI says "right hand on the sword grip, left foot planted, lean into the
   swing, heavy timing". The engine solves the bones. Nobody types quaternions.
2. **Roles, not bone names.** Every rig maps its bones to semantic ROLES (`hand.R`, `foot.L`, `spine`, `tail`,
   `wing.L`, `leg.3.R`...), so one command works on a knight, a dog, a spider or a dragon.
3. **Any body.** Bipeds, quadrupeds, many legs, tails, wings, tentacles, rigid-part characters and props (a chest
   lid, a door) all use the same rig format. Nothing is humanoid-only.
4. **The engine checks its own work.** Every clip gets numbers (foot slide, pops, balance, penetration, grip) and
   pictures (contact sheets, GIFs, trails). An AI cannot watch a video the way a person does, so measurement is how
   it gets to "amazing".
5. **Open in, open out.** Import glTF (FBX through Blender 5.2), BVH and ASF/AMC. Retarget anything to anything.
   Export glTF. Clips never get locked inside the engine.
6. **Command-first.** Every feature is a JSON-RPC method (wpctl), deterministic, with data files in the repo.

## Data
### Rig: `assets/rigs/<name>.rig.json`
```json
{
  "name": "mannequin", "source": "assets/characters/mannequin.glb", "units": "m", "up": "+Y", "forward": "+Z",
  "bones": [ { "name": "pelvis", "parent": null, "role": "pelvis", "mass": 0.15,
               "limits": { "x": [-40, 40], "y": [-30, 30], "z": [-20, 20] } } ],
  "chains": { "arm.R": ["clavicle_r", "upperarm_r", "lowerarm_r", "hand_r"], "leg.L": ["thigh_l", "calf_l", "foot_l", "ball_l"],
              "spine": ["spine_01", "spine_02", "spine_03"], "tail": [] },
  "contacts": { "foot.L": { "bone": "foot_l", "sole": [[-0.05, 0, -0.1], [0.05, 0, 0.15]] } },
  "sockets": { "grip.R": { "bone": "hand_r", "offset": [0, 0, 0.08], "rot": [0, 0, 0] } },
  "springs": { "scarf": { "chain": ["scarf_01", "scarf_02", "scarf_03"], "stiffness": 0.4, "damping": 0.6, "gravity": 1.0 } },
  "rest": "bind"
}
```
- **Roles** (open list): pelvis, spine, chest, neck, head, jaw, eye.L/R, clavicle.L/R, arm.L/R, hand.L/R,
  finger.<n>.L/R, leg.L/R, foot.L/R, toe.L/R, leg.<i>.L/R (multi-leg), tail, wing.L/R, tentacle.<i>, ear.L/R,
  prop.<name>, root.
- **Joint limits** are degrees per local axis; the solver respects them. Mass per bone feeds balance and springs.

### Clip: `assets/anims/<name>.beats.json` (the authoring format; baked to a cache at load)
```json
{
  "rig": "mannequin", "fps": 30, "loop": false, "feel": "heavy",
  "beats": [
    { "t": 0,  "pose": "guard" },
    { "t": 10, "name": "windup", "targets": { "hand.R": { "pos": [0.35, 1.7, -0.2], "space": "body" }, "chest": { "twist": -35 },
                                               "foot.L": "planted", "foot.R": "planted", "pelvis": { "drop": 0.06 } }, "ease": "anticipate" },
    { "t": 14, "name": "strike", "targets": { "hand.R": { "pos": [0.2, 1.0, 0.7], "space": "body" }, "chest": { "twist": 25 } },
      "ease": "snap", "events": ["hit_on"] },
    { "t": 20, "name": "recover", "pose": "guard", "ease": "settle", "events": ["hit_off", "cancel_ok"] }
  ],
  "layers": [ { "kind": "breathe", "amount": 0.3 }, { "kind": "look_at", "target": "camera", "weight": 0.5 } ],
  "secondary": "auto"
}
```
- **Targets** per role: `pos` / `rot` / `aim` / `look` in a `space` (`body`, `world`, `rig:<role>`, `target:<name>`,
  `socket:<name>`); a foot or hand `planted` (locked in the world for as long as it stays planted); `pelvis.drop`;
  `chest.twist/bend/lean`; `head.look`; fingers `curl` and `spread`; any role's `offset_deg`.
- **Poses:** named poses in `assets/anims/poses/*.json` (guard, idle, crouch, sit, ...), relative to the rig's rest
  pose and its roles, so a pose works on every rig that has those roles.
- **Feel and ease presets** carry the animation principles: anticipation, overshoot, follow-through, settle,
  holds, the spine cascade (hips lead and the chest follows by N frames), arcs on the hands and feet, and smears.
  Presets: `snap`, `heavy`, `floaty`, `bouncy`, `stiff`, `drunk`... A beat can override a single preset value.
- **Events** are frame-exact markers for any game system (hit windows, footstep sounds, VFX, i-frames).
- **Secondary motion `auto`:** spring chains (tails, hair, scarves, ears, antennae, cloth strips) and the spine
  lag are added automatically from the rig's `springs` and masses.

### State machine: `assets/anims/<rig>.graph.json`
States (a clip, a generator or a blend space), transitions (conditions on parameters plus events), inertialized
blends (no pops), and additive layers. It is data only.

## Engine pieces (src/anim/)
| Piece | Does |
|---|---|
| rig | Loads `.rig.json`; maps glTF skeletons to roles (`rig.map`: name patterns for Mixamo, UE, Blender Rigify, CMU, plus geometry: symmetry, height, ground contact) |
| solve | Full-body IK with joint limits, planted contacts, balance (centre of mass over the support polygon), aim, look and reach |
| beats | Turns beats plus feel into a baked pose track: solve each beat, interpolate with the principles, enforce plants, add secondary |
| spring | Verlet or damped-spring chains for secondary motion, deterministic at a fixed step |
| play | Playback, the state machine, inertialization, additive layers, root motion, events |
| gen | Procedural generators that are not clips: locomotion for any leg count (gait from speed and leg length, foot placement on terrain, body bob and bank), reach, look, idle life |
| autorig | A mesh with no skeleton gets one: voxelize, take the medial axis, find the chains, classify roles (symmetry, extremities, ground), and generate skin weights by voxel heat diffusion; rigid-part characters bind parts to bones instead |
| retarget | Any clip to any rig through role space: limb-length scaling, then contacts re-solved by IK so feet don't slide |
| import/export | glTF, BVH, ASF/AMC and FBX (through Blender 5.2 headless) in; glTF out |
| check | Scores: foot slide (cm), floor penetration, pops (deg/frame), joint-limit hits, balance, grip distance, arc smoothness, loop seam, "every bone moves" twitch, symmetry for cycles |
| sheet | Contact sheet plus GIF from fixed cameras (front, side, 3/4, close-up on hands and feet), onion skin and trails, with numbers in the corner |

## API (wpctl)
`rig.load`, `rig.auto {mesh}`, `rig.map {glb}`, `rig.describe` (roles, chains, limits, sockets: a compact JSON an AI can
read), `rig.check` (deformation test poses with a sheet), `anim.pose {targets}` (solve one pose, return its numbers
and a picture), `anim.clip.save {beats}`, `anim.play {clip, rig}`, `anim.check {clip}`, `anim.sheet {clip, views}`,
`anim.retarget {clip, from, to}`, `anim.gen {kind: locomotion, rig, speed, gait}`, `anim.graph.set`, `anim.export {clip, glb}`.

## Rounds
| Round | Lane | Work | Done when |
|---|---|---|---|
| AN1 | A | rig (format plus `rig.map` on mannequin.glb), solve, beats, spring, play (clips plus inertialization), check, sheet, API | 6 clips written as beats JSON only (idle with breathing, walk cycle, jump, punch combo, wave, sit down and up) pass check, with sheets and GIFs; plus the same beats played on a second, differently proportioned rig |
| AN2 | B (after E2) | autorig (skeleton plus weights) and rig.check deformation tests; rigid-part binding | 3 boneless meshes (a humanoid, a quadruped, a many-legged creature, made by the engine's own SDF/mesh code) auto-rigged; the deformation sheet is clean; an AN1 clip plays on the humanoid |
| AN3 | A | gen locomotion for any leg count on terrain; the state machine; retarget plus BVH/glTF import | the biped, quadruped and many-legged rigs walk, run and turn on slopes with foot slide under 1 cm; an imported clip retargets onto 2 rigs |
| AN4 | B | physics: powered ragdoll, hit reactions blended in, look and aim layers in play; motion matching on a library (the library needs the user's download OK) | hit reacts and falls are physical and recover; motion matching runs on whatever library is approved |

## Rules for every AK round
- First-party only: test meshes and clips come from the engine's own code or the user's files. No downloads
  without the user's OK.
- K1 is a known issue: near-camera shading depends on early entity ids. AK is inert unless a rig or clip is
  loaded. G2 golden and G4 floors hold.
- Every clip in a proof has numbers (check) and pictures (sheet). "Looks fine" is never the evidence.

## AN1 as built (2026-11-06)
Additions to the contract above (AN2 writes rig files to it):
- **Rig file:** bone `length` (the rest offset from the parent times this: a second rig on the same skeleton) and
  `size` (the scale of that bone's own skin; its children keep theirs); the loader puts the feet back on the floor.
  `rig.map` writes bone-level roles (`upperarm.L`, `forearm.L`, `thigh.L`, `shin.L`, `hand.L`, `foot.L`, ...; `arm.L`
  and `leg.L` are chains), contacts (the sole box from the skin), sockets (`grip.L/R` at the hand's skin centre),
  limits and masses (fractions summing to 1). Limits are degrees per rest-world axis, measured swing-twist about the
  bone's own axis (no Euler flips); IK-pinned limbs are measured, never clamped (plants and grips stay exact).
- **Clip:** `length` (a loop's last beat at t = length closes it), `units` (`m` or `leg` = the rest hip height, so one
  file fits short and tall rigs), `balance` (`static`: the solver keeps the centre of mass over the plants;
  `dynamic`: checked against the plants within 0.3 s, for walks; `off`), `root_motion` (per loop), `set` (boxes the
  studio draws, a chair), `marks` (named points for `target:<name>`).
- **Keys per role:** a role is keyed only at the beats that name it (plus beat 0 and pose beats), so a beat says only
  what changes. `"hold"` keys a role where it is, `"planted"` / `"free"`, `look: "off"`.
- **Targets:** `dir` + `reach` (a direction and a fraction of the limb's length from a `rig:<role>` space; two of them
  swing on a sphere round the limb's root, a natural arc); spaces `rig:<role>` (that joint, body axes),
  `bone:<role>` (that joint, its axes), `camera`, `ahead`. A beat: `hold` (frames), `off_balance`, `feel` overrides.
- **Feel keys:** ease, lead (frames the hips lead; the chest leads by half), lag (the head drags), overshoot,
  anticipation, arc, lift, roll (heel-to-toe), spring, stiffness, damping, drift (moving holds). Built in for every
  clip: a hip hinge (35% of a chest bend), hand arcs, foot lift and roll, relaxed feet in the air, a reach drop (the
  pelvis lowers until the plants hold), static balance, breathing that reaches the forearms, head and hand springs.
- **Check:** slide (cm while planted), floor (cm under), pops (a one-frame spike over 20 deg fails) and speed (over 60
  deg/frame fails), joint limits (over 20 deg fails), balance (more than 2 frames off fails), loop seam, twitch (every
  bone moves 0.5 deg), sockets (2 cm) and reach; score 100 minus penalties; pass = score 85+ and no FAIL.
- **Studio:** `anim.sheet` and `anim.pose` render with the deterministic software renderer src/anim/sheet.rs, styled
  by the data map maps/anim_studio/studio.json (windowless, K1-proof, pixel-stable); `anim.play` is the in-engine path.
- **Not yet:** retarget, gen locomotion, the graph, glTF export, autorig (AN2-AN4); finger `curl`/`spread` act only on
  rigs with finger roles.

## After AN1: what changed on 2026-11-11

- **Which way a model faces.** The kit works in a space where +Z is forward and +X the figure's left. A rig file's
  `"forward"` (`+Z`, `-Z`, `+X`, `-X`) says which way its model was built; the loader turns the model into the
  kit's space (the root's rest, the sole boxes, the sockets, the skin centres). The mannequin's model faces -Z, and
  until this day the kit animated it back to front: every punch, step and knee bend went out of its back.
  **Roles name the kit's sides, not the model's bone names:** in mannequin.rig.json and mannequin_stocky.rig.json
  `hand.L` is the bone the model calls RightHand, because after the turn that hand is on the left. Limits,
  chains, contacts and sockets follow the roles. A figure that `anim.play` spawns faces the world's +Z.
- **A relaxed foot needs room.** A foot in the air relaxes with its shin. It may now hang only as far as its
  height over the floor allows, measured against the foot's own length (beats.rs, where `rot_w` is set), so a
  long forefoot no longer dips its toes through the floor in a low step or at the start of a hop.
- **The still check is for the body.** Bones whose role kind is finger, digit, toe, eye, lid, brow, mouth, lip,
  jaw, neck or clavicle may rest for a whole clip. Every other bone must still move 0.5 degrees.
- **A limit hint says which way.** "forearm.L is 48 deg past its limit about z, its sideways swing (it is at -68
  deg, allowed -20 to 20), frames 0-8 (beat 'ready')". A big sideways swing of a forearm or a shin is how an
  almost fully folded joint reads: move the target away from the limb's root.
- **Own colours in the studio.** A material that is unlit (KHR_materials_unlit) keeps its colour in sheets and is
  not shaded: a screen's picture, a light. A material with `"extras": {"studio": "own"}` keeps its colour and is
  shaded. Everything else gets the side tint as before.
- **FACE cells.** A rig with the roles `eye.L`, `eye.R` and `head` gets a row of close pictures of the face in
  `anim.sheet` (one for each frame of the strip), a fourth picture in `anim.pose`, and a fourth panel in the GIF.
  The camera sits 0.66 m in front of the head and turns with it.
- **Two rigs for acting: kata_m and kata_f.** `py -3 tools/kata/make_kata.py` builds both model files and both
  rig files from numbers (no modelling program). 143 bones each: a spine of six joints (`spine`, `spine.2` to
  `spine.5`, `chest`), a neck of two (`neck`, `neck.2`), collar bones, shoulder blades, twist rings on the upper
  arm (2), the forearm (3), the thigh (2) and the shin (2), helper bones (`deltoid`, `pec`, `glute`, `patella`),
  a bone in the palm and three in every finger (`digit.<finger>.<0-3>.<side>`), the ball of the foot (`toe`) and
  five toes of two bones (`toes.<name>.<1-2>.<side>`), ears, and 29 face bones behind a screen face (`eye`;
  `lid.in/mid/out`; `lid.low.in/mid/out`; `brow.in/mid/out`; `mouth`; `lip.up`, `lip.low` with sides and a middle;
  `jaw`). A face bone sits 9 cm behind its piece, so one degree of `offset_deg` slides the piece 1.6 mm along the
  screen: +x down, +y toward the figure's left. Fingers close about z (toward the palm: -z on the left hand, +z on
  the right); the kit's own `curl` and `spread` keys do not act on these rigs (their roles are not `finger.*`).
  The words for all of it are in engine/ea_goal/GOAL.md 3.8.
- **Drivers: helper bones move by themselves.** A rig file may carry
  `"drivers": [{"bone", "from", "part", "share"}]`. On every baked frame `bone` follows `from`: `part` "twist"
  (the turn of `from` about the limb `bone` sits on, its parent's axis: a forearm ring follows the hand, a ring
  near the shoulder turns back against the upper arm), "swing" (the turn of `from` without its twist: the cap
  over a shoulder, a kneecap) or "all". What a clip writes on the helper itself (`offset_deg`) is added on top.
  A twist fades out where it cannot be told from a swing (a turn near 180 degrees). The check does not judge a
  driven bone for pops on its own, and helper kinds may rest.
- **Shares: a chain shares out a turn.** `"shares": {"spine": {"x": [...], "y": [...], "z": [...]}, "neck": {...}}`
  says, per axis, how much of the chest's (or the head's) turn each bone of the chain takes; each list sums to 1.
  On the kata rigs the waist takes most of a bend and the ribs most of a twist, and the neck a little under half
  of what the head is asked. Without shares a chain works as before. A look turns the neck's joints too.
- **Flow.** The feel key `flow` (frames a joint; natural 1, heavy 1.5, snap 0.6, floaty 2, stiff 0, drunk 2.5): on
  a rig with shares the chest's turn reaches each joint up the spine a little later than the one below, and the
  head arrives last up the neck. The joints break one after another instead of all at once.
- **Collar bones go with the arms.** On a rig with `clavicle.L/R` a shoulder rises (up to 26 degrees) as its hand's
  goal rises and comes forward (12 degrees) as it reaches. It is set from where the hand is going, before the
  arm is solved. A clip that turns a collar bone itself keeps what it wrote for that side.
- **Toes.** On a rig with `toe.L/R` under its feet, the contact's sole box runs from the heel to the ball, the
  foot rolls about the box's front edge, and the toes lie flat on the floor while the heel is up. The support
  for balance reaches as far forward as the toes do.
- **A plant without a place stands on the floor.** `"planted"` on a foot that has no position of its own now
  locks it on the floor under the foot, however low the hips are at that moment (before, a foot first planted
  more than 5 cm off the floor stayed there).
- **What a rig must keep for the solver** (the generator's header says the same): arms hanging at rest, never a
  T-pose (the elbow bends about -X, the knee about +X); the hand's parent is the forearm and the forearm's the
  upper arm, the same down the leg, and a main bone's next main bone is its FIRST child (helpers come after:
  the kit takes a bone's direction from its first child); a joint without a rest rotation is the simplest to
  reason about.
