# GOAL for World Planner

A Lisp with a live listener for the engine, in the spirit of Naughty Dog's Game Oriented Assembly Lisp.

Three words used all through this file. A **form** is one bracketed command, such as `(lt)`. To **evaluate**
a form is to type it and press Enter: the running engine does it, and the answer comes back as data. The
**listener** is the prompt you type forms into.

The animation tools of the engine (the Animation Kit and the physics animator) get a small vocabulary on top,
so a clip or a move is written the way it reads, checked before it is sent, and shown as numbers and a picture.

`GOAL.md` in this folder is the full manual, written for an AI at the prompt. This file is the short tour.

## What you get

- **`goal`**, a program that runs beside the engine. It connects to the running engine through the local
  connection that `worldplanner --serve` opens, and needs nothing else from the engine.
- **`goal.eval`**, the same Lisp running inside the engine: one new method on that same connection.
  Definitions stay alive as long as the engine runs.
- **A vocabulary for animation**: `defclip`, `defmove`, `check`, `sheet`, `watch`, `play`, `pose`, `save`,
  `solve`. Every word checks what you give it and tells you how to fix it.
- **Live editing**: after `(play my_wave)`, evaluate `(defclip my_wave ...)` again with a change and the
  character in the engine window changes within half a second.
- **Rig editing**: `(set-limit! 'forearm.L 'x -155 35)` changes one joint limit in the rig file, checks that
  the engine still accepts the rig, and keeps a copy of the original so `(rig-restore!)` can undo it.
- **Processes and states**, GOAL's `defstate`, `go` and `suspend`: behaviour that runs over many frames and
  reads from top to bottom. Inside the engine they run once per engine frame.

## Start

```bash
cd engine/ea_goal
cargo build --release
```

The program is then `engine/ea_goal/target/release/goal.exe`. It is not on the PATH: run it as
`.\target\release\goal.exe` from `engine\ea_goal`, or copy `goal.exe` next to `worldplanner.exe`. The examples
below write just `goal`.

Start the engine with its connection open, for example `worldplanner --world maps/platform --serve`, and in
another terminal:

```text
goal
g> (lt)
{:engine "0.1.0" :api 1 :map "maps/platform" :state "editor" :frame 5120 :ready #t :busy nil}
```

An agent uses the one-shot form. One line of JSON comes back; the exit code is 0 for a value, 1 for an
error, 2 when the engine cannot be reached:

```bash
goal -e "(rig.describe :rig :mannequin)"
```

Every method the engine offers on that connection is already a function: `(engine.ping)`,
`(anim.check :clip "walk")`, `(animator.solve :move "gs_overhead_smash")`. Nothing had to be wrapped by hand.

## A clip, from nothing to the engine window

Animations are made as clips. The engine has two animation systems, and this project leads with the Animation
Kit: `defclip` is the word for every kind of animation, attacks included.

```lisp
(defclip my_wave (:rig "mannequin" :units "leg")
  (beat 0 "rest" :pose "idle")
  (after 14 "up" :ease "out"
    (target hand.R :dir [-0.55 0.85 0.2] :reach 0.72 :space "rig:upperarm.R")
    (target pelvis :offset [0.035 0 0] :drop 0.03 :lean -2))   ; the weight shifts as the arm goes up
  (after 16 "down" :ease "inout" :pose "idle")                  ; and everything goes back to the pose
  (layer breathe :amount 0.5))

(check my_wave)   ; numbers, and advice from the engine on what to change; nothing is written
(sheet my_wave)   ; the same, plus the path of one picture with the key poses side by side
(play my_wave)    ; saved as assets/anims/my_wave.beats.json and shown on a character in the engine
```

A result is looked at both ways, in the engine window and as a picture. `(play my_wave :sheet #t)` does both
in one go: the character plays the clip, and the reply carries the path of the picture sheet.

Change a number, evaluate the `defclip` again, and look at the engine: the playing character blends into
the new version. That loop is the point of the tool.

The clip is called `my_wave` because `wave` is one of the engine's own six clips, and `play` will not replace
a clip file it did not write.

The physics animator is the second tool. Use it when the solver should find the body motion of a weapon
strike from where the weapon tip must be. Its result is a picture sheet and an mp4, not a character in the
engine window. A move reads in order, with no frame arithmetic:

```lisp
(defmove smash (:body "mannequin_h180")
  (weapon :kind "greatsword" :mass_kg 30 :len_m 1.6)
  (windup 12)
  (hold 4   :weapon_tip [0.2 2.4 -0.3])
  (strike 2 :weapon_tip [0.0 0.1 1.5])
  (follow 6)
  (recover 13)
  (stance :feet "wide" :plant all))

(check smash)  ; pass or fail, and every measure that is outside its allowed band, with its number
(sheet smash)  ; a picture sheet and an mp4
```

One thing to know before you rely on it: on the engine build this was checked against, no move passes that
check, the engine's own two sample moves included. The timing above is inside its bands; what still fails
is how the solver moves the body (an elbow that snaps at the hit, the left hand off the hilt). Read the report
as a list of measures and judge the motion on the sheet. An attack that passes its check today is written as
a clip.

Many at once: `(check-all [my_wave smash "walk"])` gives one short row each, the failing ones first. A name
in quotes, like `"walk"`, is a clip file the engine already has.

## A new animation in one line, in a weighty style

`defaction` is the fastest way to a new animation. You say what it is and how heavy it is, and the tool
supplies the timing of the style: a windup long enough to read, a hit that lands in a few frames, and a
recovery that costs. The style that ships is called `souls`, after the weighty, committed feel of
FromSoftware's action games.

```lisp
(defaction my_cut (:class "medium") (archetype "slash"))   ; a whole attack: stance, windup, hit, recovery
(play my_cut :sheet #t)                                    ; in the engine window, and as a picture
```

- **Weight:** `:class "light"`, `"medium"`, `"heavy"` or `"colossal"`. Heavier means a longer windup, a pause
  at its top, and a longer recovery.
- **Hands:** `:grip 2` for a two-handed weapon, `:hand "L"` for a left-handed fighter.
- **Shapes that come with it:** `slash`, `overhead`, `thrust`, `rising` (a cut from below), `low` (a cut at
  the knees), `backstep` (a dodge) and `stagger` (taking a hit). Each is one line.
- **Chains:** `(combo "slash" "thrust" "overhead")` makes two to four hits ONE action. The feet step, gather
  and step again by themselves, and the game is told where the next hit may be asked for.
- **Your own:** write the phases yourself and say what the body does in each, in plain words: `hands`,
  `torso`, `weight`, `sink`, `stride`.

```lisp
(defaction my_slam "a heavy cut from above, two hands" (:class "heavy" :grip 2)
  (phase ready)
  (phase windup 22 (hands [0.35 0.7 0.6] 0.5 :grip [0.08 -0.2 -0.16]) (torso -15 :bend -10) (weight "back") (stride 0.24))
  (phase hold 8)
  (phase strike 5 (hands [0.35 -0.15 0.9] 0.85 :grip [0.16 -0.12 -0.16]) (torso 13 :bend 24) (weight "front" 0.11) (sink 0.16))
  (phase follow 10 (hands [0.35 -0.6 0.7] 0.8 :grip [0.16 0 -0.16]) (torso 15 :bend 32) (sink 0.2) (weight "center"))
  (phase recover 28))
```

Four things keep the result in the style and passing the engine's check:

- **The style is enforced.** A windup of 5 frames on a heavy weapon is refused, with the allowed range (16 to
  26) and the reason. The numbers are data you can change: `defstyle` makes a style of your own.
- **What the engine dislikes is built in.** A foot needs ten frames to move, a strike must not turn a bone
  more than 60 degrees in one frame, the other hand must be able to reach the grip, and the hips must stay
  up while a foot steps forward. The words do these for you or refuse with the fix.
- **A failed check says what to type.** Each kind of failure the engine was seen to give comes back with one
  note that holds the cure as the form to write. `(timeline my_cut)` lists when each phase and event lands.
- **`sweep` finds numbers instead of guessing them.** You give the values to try; the engine judges every
  combination on every rig you name, and the action is defined with the best one.

The game gets its frames from the same definition: every attack carries `hit_on`, `hit_off` and `cancel_ok`
events, every dodge `iframes_on` and `iframes_off`, and a chain `chain_ok` between its hits.

All of this was proved on the real engine. Every attack shape passes its check in every weight class, with
one hand and with two, on both mannequins. Sixteen worked examples pass on both as well (one-handed,
two-handed, left-handed, two chains, a dodge back and one to the side, a hit reaction, a gesture, an idle
loop). Open `scripts/out/goal_gallery/index.html` in the engine folder to see each one as a GIF and a
picture sheet, next to the few lines that made it. The manual's section 3.7 has the whole vocabulary.

To watch it live, start the engine with `--serve` and run
`goal -e "(engine-load \"engine/ea_goal/examples/duel.lisp\")"`: a fighter appears in the engine window on
`maps/platform`, a few steps in front of where the player starts. It stands in its stance and goes through
four of these actions by itself, until `goal -e "(goal.eval :code \"(duel-stop)\")"`. For another map, change
the place at the top of the file.

## Two figures made for acting: `kata_m` and `kata_f`

The engine's first mannequin is sixteen boxes. For acting practice there are now two figures with a human
build, a man (1.80 m) and a woman (1.68 m):

- **143 bones each**, about what a character in a large game carries: a spine of six joints, a neck of two,
  collar bones and shoulder blades, rings round the arms and legs that turn with a twist, a bone in the palm
  and three in every finger, real toes, a kneecap.
- **A screen for a face.** Eyes with lids, brows and a mouth are shapes on the screen, moved by 29 small bones.
  `(face "smile" 0.5)`, `(face "angry" 0.4 "smirk" 0.6)`, `(face :brow-in-l 1 :lids -0.3)`, `(gaze 0.5 -0.2)`,
  `(lids -1)` for a blink. Every picture sheet of these figures has a row of close pictures of the face.
- **Hands.** `(fingers "R" "fist")`, `"open"`, `"point"`, `"grip"`, or a curl for each finger.
- **They move by themselves where you wrote nothing.** You say where the hips, the chest, the head, the hands
  and the feet go, as on the mannequin. The engine spreads a turn of the chest up the six joints of the spine,
  one joint after the other; the neck follows the head; a shoulder rises when its hand goes up; the rings of a
  forearm turn with the hand; the toes stay flat when a heel lifts.
- **Every bone can still be set by hand**, down to one toe or the inner end of one brow:
  `(target "spine.3" :offset_deg [0 0 6])`. That is the range: one line makes a whole action, and the same
  action can be finished by hand as finely as you want.

Use one by naming it: `(defaction my_cut (:class "medium" :rig "kata_m") (archetype "slash"))`.

To see both act, with the engine running:

```
goal -e "(engine-load \"engine/ea_goal/examples/kata_show.lisp\")"
```

The man goes through a jab, a heavy overhead smash and a lunge, with the effort on his face. The woman faces
him and answers each blow: she grows wary when he winds up, flinches with her hands up when the blow comes, and
breathes out after. To look at a face up close, hold the window's camera on it:

```
wpctl anim.play "{\"name\":\"partner\",\"follow\":{\"dist\":0.5,\"height\":1.56,\"look\":1.55}}"
```

(`"fighter"` for him; `"follow": false` lets the camera go.)

The figures are made from numbers by `tools/kata/make_kata.py` (no modelling program): to change one, change
its table there and run `py -3 tools/kata/make_kata.py`. The manual's section 3.8 has every word and every
bone.

## Behaviour over time

A process is a small program that lives over many frames; `(suspend)` means "carry on next frame". This one
plays three clips in a row on one character and then removes it:

```lisp
(defstate greeting (npc)
  :code (behavior (clips)
          (dolist (c clips)
            (play c :name "npc" :blend 8)
            (dotimes (i 90) (suspend)))
          (stop "npc")))

(process-spawn greeting ["idle" "wave" "idle"])
```

At the `goal` prompt, `(tick 60)` runs sixty frames of it at once, one straight after the other. To have it
run in the engine's own time, a second and a half per clip, send it into the engine:

```text
g> (goal.eval :code (str '(defstate greeting (npc) :code (behavior (clips) ...))))
g> (goal.eval :code (str '(process-spawn greeting ["idle" "wave" "idle"])))
```

A process can tidy up after itself: `(try ... (finally ...))` in its code runs the cleanup whenever the code
is left, also when the process is ended from outside.

## How it stops mistakes

The engine accepts most mistakes in silence: a misspelt key is ignored, a body part the rig does not have is
skipped, `22.0` where it wants `22` becomes its default. The vocabulary turns each of those into an error at
the moment you type the form, with the fix:

```text
g> (defclip a () (beat 0 (target hnad.R :pos [0 1 0])))
error [value] line 1, col 24: defclip a, beat at t 0: hnad.R is not a role of the rig mannequin
  hint: did you mean hand.R, hand.L or head? Choose from: chest, foot.L, ...
```

It also warns about what the engine accepts and then animates badly. Free a hand at the end of a wave,
where you meant to lower the arm, and the definition says at once that the arm will cut, and what to write
instead. The warning comes back with every check of that clip, in later runs of `goal` as well, until the
clip is fixed.

It also cannot hang: a loop that never ends stops with `step budget exceeded`, and the prompt carries on.

## Your definitions stay

`goal` keeps what you define in `.goal/session.lisp`, in the folder you run it from, as plain Lisp you can
read and edit. `goal --reset` clears it. The `.goal` folder holds its own `.gitignore`, so git never commits
it.

Two `goal` runs at once share the file safely (a prompt you left open, and an agent running `goal -e`): each
save keeps what the other wrote. If a definition cannot be written to the file, `goal` says so; it never
drops one in silence.

## What is in this folder

| File | What it is |
|---|---|
| `GOAL.md` | the manual: the language, the bridge, the vocabulary, the program, how it differs from GOAL |
| `src/prelude.lisp` | the animation vocabulary, written in the Lisp itself; read it, extend it |
| `src/core.lisp` | the part of the language written in the language (`map`, `sort`, `case`, `push!`, ...) |
| `src/*.rs` | the interpreter, the JSON reader, the wire client, the `goal` program |
| `examples/duel.lisp` | a fighter that lives in the engine window: actions made with `defaction`, driven by a process with two states |
| `examples/kata_show.lisp` | the two acting figures play a scene: attacks with a face, and a partner who reacts |
| `examples/three_attacks.lisp` | three attacks built from what the engine reports (the target's height, the gap to it) |
| `tests/` | about 1300 tests; `tests/docs.rs` runs every example of the manual, and holds a tool that checks the results the manual prints against a running engine |
| `HANDOVER.md` | the brief this was built from |

This Rust package uses no outside libraries and builds in seconds. The engine's own build includes it, for
`goal.eval`; that is the one place where the engine depends on it.

```bash
cargo test        # in engine/ea_goal; about half a minute
```

The scores and passes printed in the manual's worked examples are the real engine's. When the engine has
changed, this checks them again against it (start the engine with `--serve` first):

```bash
cargo test --test docs zz_live_manual_tool -- --ignored --exact --nocapture
```

## Limits to know about

- The Lisp touches no files except the ones you `load`, its own session file and, with the rig-editing
  words, a rig file under `assets/rigs`. It cannot start programs or use the network. The engine is its only
  way out.
- Older builds of the engine have a fault that `play` works round: a character that `anim.play` spawns while
  no other character holds the model never moves its limbs (the engine reloads the model and then drives
  bones that no longer exist). Against such a build `play` swaps each newly spawned character for a fresh
  one, about a second after it appears. The fault is fixed in `src/anim/play.rs` on this branch. An engine
  with the fix says so in its reply, and `play` does not swap there.
- Inside the engine (`goal.eval`) a form runs within one frame, so methods that take several frames
  (`capture`, `script.run`, `engine.wait_ready`, ...) are refused there with a message that says so. Call
  those through `goal` or `wpctl`.
- A character that `play` puts into the engine stands facing the world's +Z direction, so put the camera on
  the +Z side of it to see its face. (Until 2026-11-11 the mannequin was animated back to front: its model
  faces -Z and the kit took +Z for its front. The rig files now say which way a model faces.) On the platform map the floor is at the `top.y` that `scene.ground`
  reports (2.0 there), not at its `height`: `(play my_wave :pos [24.5 2.0 34.0])`.
