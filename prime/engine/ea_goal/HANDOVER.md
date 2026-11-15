# HANDOVER: GOAL (Lisp + live listener) for the World Planner engine, and what to salvage from KATA

Written 2026-11-10 by Claude (Cowork, cloud session) for the next Claude working on Michael's PC.
You have what I did not: a shell on his machine. You can build the engine, run its gate and talk to it live.

Read sections 1 to 4 before touching anything. Sections 5 to 8 are the work. Section 9 is reference.

---

## 1. The short version

- Michael asked for a program that lets an AI make thousands of character animations without the usual AI mistakes.
- I built that as a standalone Python tool called **KATA** (about 9,000 lines, working, unfinished).
- Late in the session he showed me his own engine, **World Planner** (Rust on Bevy). It already contains two Rust
  animation systems and a live JSON-RPC connection for agents. A separate Python tool duplicates them.
- **Decision (Michael chose this explicitly): stop the Python tool where it is and build GOAL inside the engine in Rust.**
  GOAL here means a real Lisp plus a live listener, in the spirit of Naughty Dog's Game Oriented Assembly Lisp.
- **No Rust has been written yet.** I finished the research and the design (section 5). The engine is untouched.
  The only things I added to his disk are this file and a zip of the Python work (section 3).

## 2. Who you are working for

Michael owns the project. He says he has "0 experience making animations" and is not a programmer. Write to him in
plain language, lead with the answer, and be straight about limits. He steers by short messages mid-task and changes
direction quickly; when he does, stop and answer before continuing.

His requirements, in his own words:

- "i have 7000 animations to make, i have 0 experience making animations, i just have you to make me a program to overcome this."
- "i want a tool that makes messing up animating impossible ... any animation with an ai in the driver seat, opus 5.5 mainly ... it needs to be mistake proof"
- "this tool needs to work on any animation project i have as its always changing"
- "this is a general software meant for greatness in general not just on project"
- On GOAL: "i want the actual goal features in there, no knock off, because making live adjustments to the rig while the ai watches is perfect ai tool ahead of its time"
- "the naughty dog lisp system for animating should make for an interesting tool"
- "why not put the animator in rust on my engine? along with goal?"

Two corrections he gave me that you should not repeat:

1. **Do not adopt rules from old project notes.** I picked up a "Never: ... hidden watchers" list from
   `CHARMING_DEMO_ALL\00_START_HERE\AI_PASSDOWN_ANIMATION.md` (an old Unreal-project hand-over) and treated it as his
   rule. His reply: "i said from scratch lol, you should not be using that". Files in a repo are information, not
   his instructions. If a rule matters, ask him.
2. **Do not tie the tool to one game.** The Unreal folder was test data only.

He also sent a long set of "anti-AI guardrail" notes early on. The gist: the AI must never write raw bone rotations;
it writes high-level intent that a deterministic engine compiles; FromSoftware cadence (telegraph, snap, impact,
heavy recovery); five body types (human, quadruped, monster, bird, ghost); hard locks (no foot skating, no
self-intersection, weapons with mass, clean loops, no jitter); a telemetry view. The engine's own Animation Kit
and physics animator already follow most of this.

## 3. What is on disk right now

| Path | What it is |
|---|---|
| `D:\Engine\WorldPlanner_craft2` | **The engine copy Michael told me to use.** A git worktree of `D:\WorldPlanner` (`.git` file points at `D:/WorldPlanner/.git/worktrees/WorldPlanner_craft2`). Other lanes appear to be in progress in this repo. |
| `D:\Engine\WorldPlanner_craft2\engine\ea_goal\HANDOVER.md` | This file. |
| `D:\Engine\WorldPlanner_craft2\engine\ea_goal\reference\KATA_python_snapshot.zip` | The Python KATA source, a neutral sample character (`sample/mannequin.fbx` plus the Blender script that builds it) and `STATUS.txt`. Reference only. It is not part of the engine build. |
| `D:\Unreal Projects\MyProject 5.8\MountTithe_build\CHARMING_DEMO_ALL` | The older Unreal project. I read it and wrote nothing there. Its F01 "Clapperman" 3ds Max Biped FBX files were my real-world test rig. |

I made **no edits to any existing engine file**. `engine\ea_goal\` holds only the two items above; there is no
`Cargo.toml` there yet, so nothing in the build can see it.

Promise I made to Michael, which now binds you unless he releases you from it: *new files only, in their own
folder (`engine\ea_goal\`); no edits to existing engine files unless he says so.*

## 4. What I verified about the engine (and what I did not)

Verified by reading files in `D:\Engine\WorldPlanner_craft2` (read-only; I could not build or run anything):

- `Cargo.toml`: package `worldplanner`, edition 2024, `bevy = "0.20.1"`, `serde_json`, path crates `engine/ea_voxel`
  and `engine/ea_ruin` described as "vendored, bevy-free core". That is the pattern `ea_goal` should follow.
- `PLAN.md`: "our own game engine in Rust (on Bevy) ... No Unreal. This engine *is* the game's engine."
- **Agent API** (`docs/AGENT_API.md`, `src/serve.rs`, `src/bin/wpctl.rs`):
  - `worldplanner --serve [port]`, default port **47800**, bound to 127.0.0.1.
  - Line-delimited JSON-RPC 2.0. Request: `{"jsonrpc":"2.0","id":1,"method":"engine.ping","params":{}}`.
    Reply: `{"jsonrpc":"2.0","id":1,"result":{...}}` or `{"jsonrpc":"2.0","id":1,"error":{"code":N,"message":"...","data":{"hint":"..."}}}`.
  - `wpctl` opens one TCP connection per call: connect, write one line, read one line.
  - A reply is capped at 4096 bytes; a `limit` param raises it (up to 65536). Over the cap is error -32001.
  - One request runs at a time at a fixed point each frame. Serve mode runs on a deterministic capture clock.
  - `map.load` relaunches the server; `wpctl` reconnects and calls `engine.wait_ready`.
  - Dispatch is in `fn start(world, sv, req) -> Result<Start, Fail>` (`serve.rs` about line 363).
    `enum Start { Done(Value), Job(Job) }`: `Done` answers in the same frame, `Job` spans frames (captures, waits).
    Lines about 549-550: `animator.*` goes to `crate::animator::call(m, p)`; `rig.*` and `anim.*` go to
    `crate::anim::api::serve(world, m, p)`.
- **Animation Kit** (`src/anim/`, `docs/ANIMATION_KIT.md`, "AN1 as built 2026-11-06"): rigs by roles
  (`assets/rigs/<name>.rig.json`), clips as beats (`assets/anims/<name>.beats.json`), full-body IK, feel presets,
  springs, checks with fix hints (score 0-100), software-rendered sheets and GIFs, `anim.play` with hot reload.
  Methods: `rig.map`, `rig.load`, `rig.describe`, `anim.pose`, `anim.clip.save`, `anim.check`, `anim.sheet`, `anim.play`.
  Everything except `anim.play` is pure and also runs headless: `worldplanner --anim <method> '{json}'`.
  Its doc lists as **not yet built**: retarget, generated locomotion, the state graph, glTF export, autorig.
- **Physics animator** (`src/animator/`, rounds AN-A and AN-A2): move specs
  (`assets/animator/moves/<name>.move.json`), physics IK into key poses, an XPBD body chasing them, baked 30 fps
  clips, checks against a norms table, an intent engine with enemy files, personas and verbs (`overhead_smash`,
  `flail_combo`, `lunge_grab`, `delayed_swing`). Methods: `animator.solve`, `.check`, `.preview`, `.describe`,
  `.moveset`, `.verb`, `.selftest`, `.norms`. Pure and headless: `worldplanner --animator <method> '{json}'`.
  There are also `gait/`, `see/`, `read/`, `synth/` and `tune.rs` submodules that I did **not** read.
- `src/script.rs` is a `.wps` line script for replaying input sessions. It is not a general language.
- `tools/gate.sh` exists (17 KB). I did not read it.

Not verified, so check before relying on it:

- Whether one TCP connection may carry several requests (the doc says "one request object per line ... in order";
  `wpctl` uses one connection per call, which is the safe choice).
- The exact reply shapes of `anim.*` beyond the table in `docs/AGENT_API.md`.
- Whether the engine builds cleanly today in this worktree, and what `tools/gate.sh` requires.
- Anything inside `src/animator/solve.rs` (85 KB), `intent.rs`, `kine.rs`, `anim/beats.rs`, `anim/solve.rs`.

## 5. The job: `engine/ea_goal`, GOAL for World Planner

### 5.1 What "the actual GOAL features" means here

What GOAL was, as far as I know: a Lisp dialect written by Andy Gavin at Naughty Dog for the Jak and Daxter games.
Its defining features were (a) Lisp syntax with macros, so the team grew its own vocabulary; (b) a **listener**:
code compiled on the dev PC and sent into the *running game*, so functions could be redefined without restarting;
(c) compilation to native machine code with inline assembly; (d) state machines with coroutine-style code
(`defstate`, `go`, `suspend`) so behaviour over many frames reads top to bottom.

What I told Michael would go in, and what would not:

| Goes in | Does not go in (and I said so) |
|---|---|
| A real Lisp interpreter: variables, functions, loops, **macros** | Compiling to native machine code |
| The **listener**: a line typed into it changes the running engine; definitions persist | In-game runtime state machines deciding which clip plays (that is engine-side logic) |
| **Live rig adjustments while the AI watches**: every line returns data (joints, check numbers) and a picture path | |
| **Sequential timing**: "coil 26 frames, hold 8, strike in 10, recover" in order, no hand-computed frame numbers | |

Everything written through GOAL must still pass the engine's existing checks. Lisp adds power, not a way round the checks.

If you can deliver `defstate` / `suspend` properly once the in-process hook exists (5.6), do it and tell him; it is
the piece of real GOAL I had to leave out.

### 5.2 Shape of the crate

`engine/ea_goal/`, a Bevy-free crate like `ea_voxel` and `ea_ruin`. I recommend **zero dependencies** (write the
small JSON reader/writer yourself) so it builds offline in seconds and can never disturb the engine's `Cargo.lock`.
Add an optional `serde` feature later for the in-process adapter if you want one.

```
engine/ea_goal/
  Cargo.toml            # no [dependencies]; lib + bin "goal"
  .gitignore            # target/   (the root .gitignore only ignores /target at the repo root)
  src/lib.rs            # pub Interp, Value, Host trait, Error
  src/read.rs           # reader (S-expressions)
  src/eval.rs           # evaluator, special forms, limits
  src/builtins.rs       # numbers, lists, strings, maps
  src/json.rs           # Json enum, parse, write, Value <-> Json
  src/rpc.rs            # TcpHost: the engine's JSON-RPC client (same wire format as wpctl)
  src/prelude.lisp      # the animation vocabulary, written in the Lisp itself (include_str!)
  src/bin/goal.rs       # the listener program
  tests/                # see 5.7
  README.md  GOAL.md    # plain README for Michael; language + vocabulary guide for an AI
```

Building it standalone (`cd engine/ea_goal && cargo build --release`) gives `target/release/goal.exe` without
touching the engine build. The root `Cargo.toml` has no `[workspace]`, so a nested crate is independent, the same
way `ea_voxel` is.

### 5.3 The language

Reader: integers, floats, strings with escapes, symbols, keywords (`:name`), `#t` / `#f`, `nil`, lists `( )`,
vectors `[ ]` (become JSON arrays), maps `{ :k v }` (become JSON objects), `'` quote, `` ` `` quasiquote, `,` unquote,
`,@` splice, `;` line comments, `#| |#` block comments. Report errors with line and column.

Special forms, using GOAL's names where GOAL had one: `define`, `defun`, `defmacro`, `lambda`, `let`, `let*`, `set!`,
`if`, `cond`, `when`, `unless`, `and`, `or`, `not`, `begin`, `while`, `until`, `dotimes`, `dolist`, `quote`,
`quasiquote`, plus the in-place forms `+!` `-!` `*!` `/!`, `1+` `1-`, `seek` / `seek!` (move a value toward a target
by at most a step), `lerp`, and `->` for field access into maps and engine replies: `(-> reply check score)`.
`(format #t "x = ~A~%" x)` prints; `(format #f ...)` returns the string.

Builtins: arithmetic and comparison, `min max abs floor round sqrt sin cos`, list operations (`list cons car cdr nth
length append reverse map filter reduce range apply`), string operations, map operations (`get assoc keys`),
predicates, `gensym`, `macroexpand`, `(help)` and `(doc name)`.

**Safety limits are part of the design, not an extra.** An AI will write an endless loop sooner or later. Count
evaluation steps and recursion depth, and fail with a clear error ("step budget exceeded after N steps, last form at
line L") instead of hanging. No file, process or network access from Lisp except through the host bridge.

### 5.4 The bridge: every engine method is already a Lisp function

```rust
pub trait Host { fn call(&mut self, method: &str, params: Json) -> Result<Json, HostError>; }
```

Rule: **a call whose head symbol contains a dot and is not bound in the environment is an engine call.**
Keyword arguments become the params object; vectors become arrays; maps become objects.

```lisp
(engine.ping)
(rig.describe :rig "mannequin")
(anim.pose :rig "mannequin" :targets {:hand.R {:pos [0.35 1.7 -0.2] :space "body"}} :png "scripts/out/pose.png")
(animator.solve :move "gs_overhead_smash")
```

No per-method glue, so anything the engine gains later is callable at once. Engine errors become Lisp errors that
carry the engine's `code`, `message` and `hint` unchanged. The hints are good; do not swallow them.
Pass `:limit` through for large replies (the 4096-byte cap).

### 5.5 The listener (stage A, needs no change to the engine)

`goal` is a program that runs beside the engine and drives it through the port it already has:

- `goal` with no arguments: interactive prompt.
- `goal -e "(form)"`: evaluate one line, print the value as JSON on one line, exit 0, or 1 on error (same contract
  as `wpctl`, so an agent can use it the same way).
- `goal file.lisp`: run a file.
- `--port N`, `--wait S` as in `wpctl`.
- **Session persistence without a daemon:** keep a session file (for example `.goal/session.lisp`). Every successful
  top-level `define` / `defun` / `defmacro` is appended to it, and every start loads the prelude and then the
  session file. Definitions survive between one-shot calls, and the session is a readable file Michael can inspect
  or delete. `goal --reset` clears it.
- A second host, `ProcHost`, that runs `worldplanner --anim <method> '{json}'` or `--animator ...` per call, would
  let the pure methods work with no server running. Optional but cheap.

This stage already gives the real thing: type a line, the running engine changes, the result comes back as data.

### 5.6 Stage B: `goal.eval` inside the engine (needs Michael's OK, it edits `serve.rs`)

One new arm in `start()`: `"goal.eval" => ...` holding a persistent `Interp` in the `Serve` resource, with a `Host`
that re-enters the same dispatch for nested calls. The catch is `Start::Job`: methods that span frames cannot
return inside one eval. Either reject them from inside Lisp with a clear message ("this method takes more than one
frame; call it directly"), or make eval itself a `Job` that suspends on them. The second is the foundation for real
`defstate` / `suspend`. Do not do stage B blind: build the engine and run `tools/gate.sh` before and after.

### 5.7 The animation vocabulary (the prelude)

Written in the Lisp itself so Michael and the AI can read and extend it. It must emit **exactly** the JSON the
engine documents. Use the engine's own files as test oracles; I read these and they are the acceptance tests:

- `assets/animator/moves/gs_overhead_smash.move.json` and `enemy_lunge.move.json`
- `assets/anims/idle.beats.json` and `walk.beats.json`
- the `anim.clip.save` example in `docs/AGENT_API.md` (section "anim")

Sketch (names are suggestions, the oracle files are not):

```lisp
;; physics animator: beats carry their own length, so timing reads in order
(defmove gs_overhead_smash (:body "mannequin_h180")
  (weapon :kind "greatsword" :mass_kg 30 :len_m 1.6)
  (windup 22)
  (hold 6    :weapon_tip [0.2 2.4 -0.3])
  (strike 5  :weapon_tip [0.0 0.1 1.5])
  (follow 10)
  (recover 32)
  (stance :feet "wide" :plant all)
  (style :exaggeration 1.2 :commitment 0.9))
;; -> must equal gs_overhead_smash.move.json, then (animator.solve :spec <it>)

;; Animation Kit: beats at running time
(defclip hi (:rig "mannequin" :units "leg")
  (beat 0 :pose "idle")
  (after 20 :ease "overshoot"
    (target hand.R :dir [-0.55 0.85 0.2] :reach 0.72 :space "rig:upperarm.R"))
  (layer breathe :amount 0.5))
;; -> must equal the beats object in the AGENT_API.md example, then (anim.clip.save ...)
```

Live words: `(pose ...)` wraps `anim.pose` and returns `{com, balance_out_cm, check, png}`; `(play clip)`;
`(check clip)`; `(sheet clip)`; `(watch form)` evaluates a form and returns the check numbers plus the picture path
in one reply. That last one is "the AI watches". Keep replies small and name the picture file, since an agent reads
numbers first and opens the picture only when the numbers are not enough.

"Live adjustments to the rig" map onto things that exist: edit `assets/rigs/<name>.rig.json` (limits, sockets,
masses, springs) then `rig.load` / `rig.describe`; `animator.norms`; `animator.describe`. Provide small words for
the common ones (`(set-limit ...)`, `(set-socket ...)`) that rewrite the rig file through the engine's own methods
where they exist, and say plainly when a word edits a file.

### 5.8 Tests and done-when

1. Language: reader round trips, every special form, macro hygiene basics (`gensym`), quasiquote with splice,
   error positions.
2. Limits: an endless `while` and unbounded recursion both fail with the budget error within a second.
3. JSON: parse/write round trip including escapes and numbers; `Value <-> Json` both ways.
4. Bridge with a mock `Host`: dotted calls produce the exact method name and params; engine errors surface with hint.
5. Wire format: a test that starts a throwaway TCP server on an ephemeral port, speaks the engine's line protocol,
   and checks `TcpHost` end to end, including an error reply and a reply over the cap.
6. Oracles: the Lisp forms in 5.7 reproduce the engine's example JSON (compare as parsed JSON, not as text).
7. **Against the real engine** (I could not do this; you can): `worldplanner --demo --serve`, then
   `goal -e "(engine.ping)"`, `(rig.describe :rig "mannequin")`, `(animator.solve :move "gs_overhead_smash")`, the
   `defmove` oracle through `animator.check`, and one `defclip` through `anim.clip.save` with `:sheet #t`.
   Open the sheet and look at it.

Done when all seven pass and the engine's own gate is unchanged (stage A cannot change it; prove it anyway).

## 6. What to carry over from KATA, and what not to

The engine already has rigs by role, IK, plants, balance, checks and sheets. **Compare before porting**; I did not
read the engine's solvers, so I cannot tell you which side is better at what. These are the KATA pieces I would
check the engine against, with where to find them in the zip (`KATA_python/kata/`):

| Idea | Where | Why it may be worth porting |
|---|---|---|
| Weapon as master: grip point + shaft direction decide the hand; one fixed solve order, no dependence on the previous frame | `solve.py` `_hold`, `_grip_q`, `_wrist_band`, `_guard_aim` | Deterministic; two-handed grip is a lock, not a blend |
| Elbow chosen for the **whole clip** by dynamic programming over a per-frame cost (wrist deviation, forearm twist, deviation from the asked aim) | `solve.py` `_elbow_for_grip`; `compile.py` `_elbow_tracks` | Removed elbow flips that every per-frame rule produced |
| Anatomical forearm-twist measure: angle about the forearm between "the way the arm folds" and the thumb side of the hand; a forearm turns about 90 degrees each way | `gate.py` `check_hinges` (forearm twist block) | Rig-independent; on a real Biped it read 1 degree for a relaxed arm and -84 for a fully pronated one |
| One-frame glitch test that does not punish a strike stopping dead: a *spike* (out and straight back) or an *isolated step*, with recoil allowed at a declared impact frame | `gate.py` `check_speed` | A plain acceleration test fails every good impact |
| Balance against smoothed momentum (0.3 s window, half weight), same measure used by the auto counter-lean | `mathx.py` `smooth_velocity`; `gate.py` `check_balance`; `compile.py` `_auto_balance` | The raw capture point failed every snappy strike |
| Weapon shaft axis found from the rig (the node's own axis that passes through the palm) | `character.py` `_build_props` | I animated a mace sideways for hours because I assumed +X. Draw props on the rig card and look at it |
| Notes in every report listing what the engine changed on the author's behalf | `gate.py` `report()` notes | The AI must know its aim was altered |
| Export only on pass, append-only hash-chained ledger, approve / reject, audit | `project.py`, `cli.py` | Provenance; the engine plan mentions an asset ledger (A6) |
| Binary FBX read/write that rewrites only the animation in a copy of the source file | `fbxio.py`, `fbxscene.py`, `clip.py` | Only if FBX for Max / Unreal still matters to him. Ask |

Lessons that cost me time:

- Any per-frame rule with two equally good answers will flip. Decide such things over the whole clip, or from
  quantities the solve itself cannot change.
- Never blend two orientations to aim something; blend the *direction*, then set the roll by a rule.
- A fixed pole vector is singular when the limb points at it. A "bend direction field" (swing a reference triangle
  onto the limb's line) has its blind spot where the limb cannot go.
- Feedback loops between hand orientation and wrist position converge only if the "which way to escape" choice is
  fixed outside the loop.

Known weak spot in KATA, unsolved: carrying a weapon between two very different poses can take it round the far
side of the forearm (twist through 180 degrees). The gate rejects it and asks for an in-between key; the solver does
not find the feasible route by itself. Most of the trouble came from an odd stance (a trailing, fully pronated grip).

## 7. State of the Python KATA (for reference, not for extending)

Works, tested on the F01 3ds Max Biped export and on the from-scratch sample character:

- Skeleton import from binary FBX with role detection; byte-identical FBX round trip on three real files; exported
  animation verified by Blender 5.2.3 and by `ufbx`.
- Stance-relative controls; zero controls reproduce the stance to 1e-13.
- Planted feet with exact locks, heel lift, pelvis yield; overlap, breathing, cascade delays; weapon lag.
- Gate with 16 checks and plain-language fixes; contact sheets and GIFs; project folder, plan import, ledger.
- About 2 seconds to compile a 110-frame clip after replacing numpy calls on single vectors with plain floats.

Not built: the AI manual, self-test and explain texts (`directives.py`, `viewer.py`, `explain.py`, `selftest.py`
are empty stubs), any Lisp, any live view, non-human body types, repair of other tools' clips.

Known gaps: a weapon socket that is a bone rather than a null is not auto-detected; the forearm-twist issue above.

Run: Python 3.9+ with `numpy` and `pillow`; `python kata.py doctor`; `STATUS.txt` in the zip has the rest.

## 8. Suggested order

1. Read `docs/AGENT_API.md` and `docs/ANIMATION_KIT.md` in full, then `src/serve.rs` `start()`.
2. Build the engine as it is and run `tools/gate.sh` once, so you know the baseline before adding anything.
3. Write `engine/ea_goal` stage A (5.2 to 5.5) with tests 1 to 6.
4. Start `worldplanner --demo --serve` and run test 7 against the real engine. Show Michael one clip made from Lisp.
5. Write `README.md` (plain, for him) and `GOAL.md` (for an AI: every form, every vocabulary word, three worked moves).
6. Ask him before stage B, and before porting anything from section 6.

## 9. Open questions for Michael

- Is FBX output for Unreal / 3ds Max still needed, or is everything going into World Planner now? This decides
  whether the Python tool's FBX side is worth keeping at all.
- Which of the engine's two animation systems should the 7,000 animations be made with: the Animation Kit (beats)
  or the physics animator (move specs and verbs)? GOAL can drive both; the vocabulary should lead with one.
- May `serve.rs` be edited for stage B, and in which lane or branch?
- Where does he want to *see* the result: the engine window, or sheets and videos?

### Answers (added on 2026-11-11 by the session that built GOAL; do not ask him these again)

- **FBX: not needed.** Michael's answer: engine only. Everything goes into World Planner. The Python tool's FBX
  side (`fbxio.py`, `fbxscene.py`, `clip.py` in the snapshot zip) is not to be ported or extended. The other
  KATA ideas in section 6 are untouched by this answer.
- **Which system leads: the Animation Kit.** Animations of every kind, attacks included, are made as clips
  (`defclip`); the physics animator (`defmove`) is the second tool. `README.md` and `GOAL.md` Part 3 say so.
- **`serve.rs`: yes**, on branch `goal` in the worktree `D:\Engine\WorldPlannerGoal`, together with `Cargo.toml`
  and `Cargo.lock`. Later he also approved, one by one, the first-character fix in `src/anim/play.rs` and the
  `goal` section of `docs/AGENT_API.md`. Any other existing engine file still needs asking first.
- **Where to see the result: both.** In the engine window and as picture sheets (and videos).
  `(play clip :sheet #t)` does both in one call; `GOAL.md` 3.4 says how.

### What the real engine taught on 2026-11-11 (read this before writing examples or trusting a score)

- **A number the manual prints must come from the real engine.** The first wave example and the smash example
  once printed results (a score of 93.5; a pass) that the engine never gave: they had come from the tests'
  stand-in engine, whose replies only have the right shape. `tests/docs.rs` now holds a tool,
  `zz_live_manual_tool`, that evaluates every example which prints `:pass` or `:score` against a running engine
  and compares. Run it after any change to an example, and after the engine changes (`GOAL.md` 3.5 gives the
  command). On 2026-11-11 it said 6 OK, 0 wrong.
- **A pose is a set of targets.** `(free hand.R)` does not put the arm back into the pose; the hand drops out of
  it to the rig's rest position and the arm cuts on that beat (42 degrees in one frame). A freed foot does the
  same and can go under the floor. A clip returns through a pose beat: none of the engine's own six clips
  frees a limb, and its wave and its sit-and-stand both end that way. `defclip` notes a limb that is freed and
  never placed again, and every report of that clip repeats the note.
- **A standing clip must shift its weight.** The check fails hips and legs that never move, and the engine's own
  hint for it (a breathe layer, a `look_at`, secondary) does not move them, not even a breathe layer four times
  as strong. `(target pelvis :offset [0.035 0 0] :drop 0.03 :lean -2)` does; the lean is needed, without it the
  pelvis itself still counts as still. The reports add this as a note when that fail comes up.
- **The physics animator's check cannot be passed on this engine build.** The engine's own two move files fail
  it (`gs_overhead_smash` 0.639 with seven fails, `enemy_lunge` 0.624 with eight). Timing inside the bands clears
  the three timing fails (0.772); the rest (an elbow turning 100 degrees in one frame at the hit, the left hand
  15 to 23 cm off the hilt, the wrist's torque) did not clear with a lighter sword or a plainer style. The
  manual and the README say so. This is the engine's side; nothing in GOAL can change it.
- **A warning must outlive the run that gave it.** An agent works with one `goal -e` per step, and the last
  engine job showed the freed-limb note missing from a check made in the next run: the notes were kept in a
  `%name`, which the session does not save. They are now in the setting `*clip-notes*`, which it does save, so
  a check in a later run carries them (`tests/listener.rs`, `the_notes_of_a_clip_live_on_between_runs`). State
  that a later run needs belongs in a `*name*`, never in a `%name`.

### The style layer (2026-11-11 afternoon, under Michael's four-hour grant)

What Michael said, word for word: "ok from this point for the next 4 hours you decide what to for my engine, do
not come to me for questions or approval i trust your judgement. run continously for 4 hours your in charge."
and then: "make sure its all fromsoft style animations / ill be back in 4 hours / also make sure the tool is
the priority not the animations meaning i want a tool that can easily make new animations, not animations that
are readily available". So the product of that session is tool capability, not a clip library.

**What was built** (`src/prelude.lisp`, the section "the style layer"; `GOAL.md` 3.7 is its manual):

- `defaction`: a clip made of phases (`ready windup hold strike follow recover`; a dodge and a hit reaction have
  their own), held to a STYLE. The style `souls` is data: for each weight class (`light medium heavy colossal`)
  the frame band of every phase, the eases, the stance, the events (`hit_on hit_off cancel_ok iframes_on
  iframes_off`). A count outside a band is an error that names the band and the reason.
- Body words that work in any beat: `hands offhand torso sink weight stride gather ready-pose`. They gather what
  each role does in a beat and are written out as one target per role.
- `archetype`: a whole action from one word (`slash overhead thrust backstep stagger`), sized to class and grip.
- `sweep`: builds the action for every combination of a grid, has the engine check each on every rig named,
  and defines the action with the best. `action*` is `defaction` for programs. `defmirror` mirrors any clip;
  `:hand "L"` mirrors an action. `defstyle` makes a style by laying data over another.
- Tests: `tests/style.rs` (15). Eleven worked examples pass the engine's check on both rigs; the manual prints
  their real results, and `zz_live_manual_tool` checks them.

**Two engine faults were fixed on the way** (existing files, both small, both with a unit test in
`src/anim/api.rs`; the engine's six proof clips still pass on both rigs):

- `src/anim/beats.rs`, stage 2 of the frame solve: both hands were resolved against the same pose, so a hand
  whose target is measured from the other hand (`socket:grip.R`, a two-handed grip) aimed at where that hand had
  been BEFORE its own solve and missed by 20 to 30 cm. Such a hand is now solved after the hand it holds on to
  (`rides_on`). Test: `a_hand_reaches_the_other_hands_grip`.
- `src/anim/beats.rs`, `limb()`: a foot that had swung to a new plant kept its OLD spot as "where it stands",
  so a beat that placed it again (on the same place or a new one) made it swing a second time from the old
  spot: a pop, and a foot in the air (off balance) for that whole beat. Test:
  `a_foot_placed_twice_on_one_place_does_not_swing_again`.

**What the engine taught about feet, arms and grips** (all of it is now inside the words or their errors):

- A foot needs ten frames to move, or it snaps as it lands (the check's pop). A step that lasts a whole long
  phase leaves the body on one foot too long for the balance check, so it takes the last 14 frames.
- A foot that moves must be keyed on the beat before, ease with `inout`, be placed in the clip's world when the
  body is travelling too, and have lift (0.55 of the step), or its relaxed toes dip through the floor.
- The pattern that passes for an attack: step in during the windup, hit from planted feet, bring the rear foot
  up during the recovery.
- A strike must ease `linear`: `snap` puts 2.5 times the average speed into the first frame, and the check
  fails a bone that turns more than 60 degrees in a frame.
- The mannequins' shoulders do not reach behind the body, and the upper arms hardly cross the middle of the
  body. Two-handed poses keep the weapon hand near the middle and the other hand toward its own shoulder.

**How the numbers were found, and how to find more:** `sweep` on the real engine. The probes of that session
are in `D:\WorldPlanner_bench\goal_style_probe1..9` and `goal_examples1..2`; the gallery page made from the last
one is `scripts/out/goal_gallery/index.html` in the engine folder (ignored by git).

**Ideas that were not built** (none promised to Michael): hints of `src/anim/check.rs` that tell the truth about
hips and legs that never move; a roll (the body turning over the ground); a stagger from a named direction;
strides to the side; the same notes-in-every-report for moves as for clips.

### The second half of the grant (2026-11-11, 17:07 to the evening)

Built after the first gate of the style layer passed, still under the same two messages of Michael's.

**New in the tool** (`src/prelude.lisp`, `src/bin/goal.rs`; `GOAL.md` 3.4, 3.7, 4.3, 5.1):

- `(combo "slash" "thrust" "overhead")`: two to four attack shapes as ONE action. A phase that comes again in an
  action numbers its beats (`windup2`, `strike2`); the order check accepts a new windup after a hit; the style
  event `:follow {:chain "chain_ok"}` fires at the carry-through of every hit but the last. The feet take turns
  (step, gather, step). A later hit does not hold, and winds up for the middle of the band but never under ten
  frames. More than four hits is refused: every strike's snap is a "spike" in the engine's check (4 points
  each), so a long chain cannot pass as one clip.
- Shapes `rising` and `low`; `(stride [x z])` goes sideways, the foot on that side leads.
- `(timeline clip)`: when each beat and event lands, in frames and seconds, without the engine.
- One cure note per kind of fail (`%fail-cures`): pop of a foot or leg, speed, socket, limit of an upper arm,
  floor, balance, still hips and legs. The note is the form to type. It rides in `:notes` of every report.
- `(engine-load "file.lisp")` in the `goal` program: the engine evaluates a file. `examples/duel.lisp` is one: a
  fighter that lives in the engine window (a process with two states that listens for the clips' own events
  `breath` and `cancel_ok`). It stands at `duel-pos`; on `maps/platform` that is in front of the player's start.
  Without a `:pos` a played character stands at the world's origin, under the platform, where nobody sees it.
- The ease note no longer fires for a role that is only held (`"planted"`): every action carried two such notes
  from the feet its own recovery pins.

**The step rule, found by measuring** (`goal_style_probe11..13`): a lead foot that steps forward while the hips
are lower than about 0.06 leg lengths dips its toes through the floor (`floor foot.L 1.1 to 3 cm`, the stocky
rig first). The stance itself stands at 0.07, and a target's values carry from the beat before
(`prev.cloned()` in `src/anim/beats.rs`), so a windup that said nothing about `sink` kept 0.07 and failed on
the stocky rig. Neither the lift nor the roll of the feel changes this (the lift is capped at 8 cm). So:
`%step-rise` lets a phase that strides forward and says no `sink` rise to 0.05; a deeper sink there gets a
note; the shapes cap their windup sink at 0.06 and sink in the strike; a stride under 0.15 leg lengths gets a
note (the lift is proportional to the step, so a short step hardly leaves the floor).

**Quick weapons in two hands** (light and medium: a strike of three or four frames): from a windup above the
head the arms turn more than 60 degrees in a frame, and a low grip offset pushes the left upper arm past its
limit. `sweep` found the poses that pass on both rigs: the overhead windup `[0.35 0.3 0.75] 0.5 :grip [0.08
-0.2 -0.16]`; the rising cut `[0.3 -0.55 0.65] 0.7`, `[0.3 0.15 0.85] 0.7`, `[0.3 0.3 0.8] 0.65`. A two-handed
stagger keeps both hands on the weapon (`(hands [0.35 -0.4 0.6] 0.55 :grip [0.24 -0.06 -0.05])`): letting
the other hand go made its arm flip in the first frames.

**One more existing engine file changed:** `src/anim/check.rs`, the hint for bones that never move. It named a
breathe layer, a look_at and secondary for every case; measured, those move the chest, arms and head only. For
hips and legs it now names the weight shift. One `format!`, no logic.

**Proof:** `goal_style_probe16` and `17`: the five attack shapes in four weight classes with one hand and two
(40 actions), backsteps, staggers and thirteen chains pass the check on both rigs. `goal_examples3`: sixteen
worked examples pass on both rigs; the gallery page was rebuilt from it. The crate has 1333 tests.

**Still not built** (none promised): a roll; a stagger from a named direction; pairs of shapes that do not flow
on one rig are left to the hints (a two-handed chain should be checked on every rig it is for); the engine's
step makes a small pop of the shin when the foot starts to flatten (13 degrees at 60% of the swing, in
`limb()`), which costs every stepping action four points.

### The evening of 2026-11-11: the figure faced the wrong way, two acting rigs, more bones

Michael came back, asked to see the system in the engine window, and steered three times by what he saw.

**1. "your character is the wrong direction lol ... thats why legs look like raptor legs".** He was right, and
every score had missed it. The mannequin's model is built facing -Z; the Animation Kit took +Z for its front
and never read the rig file's `forward`. So every punch, step and knee bend went out of the figure's back.
Now: `src/anim/rig.rs` turns a model into the kit's space at load (that part came from another tool he ran in
this worktree, commit `2bfbd94`, which also holds all the GOAL work up to 18:36; it left the sides wrong), and
the two mannequin rig files say `"forward": "-Z"` with the roles, limits, chains, contacts and sockets of the
two sides changed over, so `hand.L` is the bone the model calls RightHand. A figure that `play` spawns faces
world +Z. Lesson: look at a sheet's SIDE cell before saying a motion works.

**2. "rebuild me a top tier manaquin rig like manny but better, give it a lcd screen face so we can practice
micro acting ... real human look, male and female ... anatomically correct".** Built: `kata_m` and `kata_f`,
made from numbers by `tools/kata/make_kata.py` (pure Python and numpy; no modelling program). A dark under-suit
(lofted tubes with muscle bumps, skinned softly at the joints), rigid shell plates that each ride one bone, a
screen face whose pieces are moved by bones 9 cm behind the screen. Words: `face faces gaze lids fingers`
(GOAL.md 3.8, `tests/face.rs`).

**3. "you need more bones you are very stiff, we should have as many bones as triple a games ... the option
to animate at the same level as pixar ... the option should be there".** Two causes, both addressed: too few
joints, and a kit that moved only sixteen roles by itself. The rigs now have 143 bones (GOAL.md 3.8 lists
them), and the kit moves the extra ones: `drivers` and `shares` in the rig file, `flow` up the spine and the
neck, collar bones that follow the hand's goal, toes that lie flat when the heel lifts. Every bone stays
keyable through `(target "role" :offset_deg [x y z])`.

**Kit changes of that evening** (all in `src/anim/`, all uncommitted when this was written; `docs/ANIMATION_KIT.md`
"After AN1" explains each): `rig.rs` (drivers, shares, toe_reach), `beats.rs` (a relaxed foot needs room; a
plant without a place stands on the floor; toes; collar bones; flow; drivers run on every frame), `solve.rs`
(a look turns the neck), `check.rs` (detail and helper kinds exempt from the still check, helpers not judged
for pops, the limit hint names the axis and the angle), `glb.rs` and `sheet.rs` (unlit materials keep their
colour in sheets; FACE cells in sheets, in `anim.pose` and in the GIF).

**Things found the hard way that evening.**
- The kit takes a bone's direction from its FIRST child: in a rig file a main bone's next main bone must come
  before its helper bones. Arms must hang at rest; a T-pose breaks the limb solver.
- Two-handed grips are written as an offset from the weapon hand's grip in the body's axes, sized for the
  mannequin's half-metre shoulders. On narrower shoulders the other arm is cramped. `%grip-fit` in the prelude
  brings the hands closer by what the shoulders are narrower; heavy two-handed cuts on the kata rigs can
  still hit a joint limit and want a `sweep` over the grip.
- A forearm that reads as far past its limit "about z, its sideways swing" is an almost fully folded elbow:
  the swing-twist split turns a 170 degree bend into a sideways number. Move the target away from the shoulder.
- A process frame has 200,000 steps; building an action with `face` and `fingers` costs more. Build at load,
  play in the process (`examples/kata_show.lisp` does).
- Three ways to keep toes off the floor were tried. Turning or lifting the foot after the solve snaps the leg on
  hops; re-baking with smoothed lifts slides planted feet. What stayed: a relaxed foot may hang only as far as
  its height over the floor allows (one line where `rot_w` is set in `beats.rs`).
- `tests/docs.rs` evaluates every lisp block of GOAL.md: an example must be whole Lisp, and the stand-in engine
  must know the rigs it names (`tests/common/mod.rs`, `kata()`).

**Open when this was written** (see the session's final report for what was closed after): a six-gate run on
this state; the kit's proof clip `punch_combo` on the corrected mannequin (the unit test
`anim_proof_clips_pass_on_both_rigs`); the manual's `my_dive` example, which shows a fail the engine no longer
gives; the manual tool against a live engine after all of the above.
