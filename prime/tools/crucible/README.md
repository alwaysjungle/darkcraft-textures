# Crucible reference tracks

These tools make REFERENCE MOTION TRACKS for the Crucible. The engine tries to reproduce
each track on its own rig and logs where it fails. Nothing here touches the engine.
Python 3 and numpy only.

**The forms shipped in `assets/crucible/reference/` are SYNTHETIC.** They were written from
a description of how the movements work. They are not captures, and every file says so in
`source.note`. Real captures (BVH files, or tracks written by a video-to-rig tool) go
through the same door: the same file format and the same validator.

## What a track is

One JSON file per motion, `<name>.track.json`, format `wp-track-1`: where each joint of a
performer is in the world on every frame, when each foot is planted, and a few notes.

- Space: metres, +Y up, the floor is y = 0, +Z is the way the performer faces at frame 0,
  +X is the performer's LEFT, the pelvis starts above the origin.
- `fps`, `frames`, `performer.height`, `performer.leg` (hip joints above the floor, standing).
- `joints`: one `[x, y, z]` per frame for each joint, rounded to 4 decimals.
  Required: `pelvis` (midpoint of the hips), `hip`, `knee`, `ankle`, `ball`, `shoulder`,
  `elbow`, `wrist` (each `.L` and `.R`), `neck`, `head`.
  Optional: `toe`, `heel`, `knuckle`, `tip` (each `.L`/`.R`), `head_top`, `nose`, `chest`.
- `plants`: per foot, the spans of frames (inclusive) in which it does not move on the
  floor, and the part that carries it: `flat`, `ball` (heel lifted), `heel`, `tip`.
- `notes`: `{frame, text}` at the key moments, with the peak angles the form intends.
- `source`: `kind` is `synthetic` or `bvh`, plus `file`, `note`, `licence`.

Foot points (`heel`, `ball`, `toe`) are on the sole: y = 0 when that part is on the floor.

## The three commands

Run them from the repository root.

```
py -3 tools/crucible/forms.py --out assets/crucible/reference        # write all synthetic forms
py -3 tools/crucible/forms.py --out DIR --only kungfu_side_kick --height 1.75 --notes

py -3 tools/crucible/bvh_to_track.py CLIP.bvh --out assets/crucible/reference/NAME.track.json
        --discipline ballet --licence "CC0" [--start 2.0 --end 9.5] [--fps 30]
        [--scale 0.01] [--up y|z] [--map shoulder.L=LeftArm ...] [--list-joints]

py -3 tools/crucible/track.py check assets/crucible/reference/*.track.json   # add --joints for per-joint numbers
```

`py -3 tools/crucible/selftest.py` runs everything and ends with `SELFTEST PASS` or
`SELFTEST FAIL`.

## What the checker checks

Required joints present, equal lengths, finite numbers; the pelvis is the midpoint of the
hips; nothing under the floor and planted parts on it (20 mm); rigid bones keep their
length (5 mm by default, `--bone-tol MM`; the tolerance is printed); planted parts are
still inside their spans (1 mm, `--plant-tol MM`); nothing teleports. It exits non-zero
when a track is invalid. The table shows frames, seconds, number of plants, worst bone
drift, worst plant slide, lowest foot point, the fastest joint, and the speed of the
stillest frame.

For a `bvh` track a plant that slides more than 1 mm is a warning, not an error: plants in
a capture are estimated, and the data is left as recorded.

## The synthetic forms

`forms.py` builds a simple human (`performer.py`: segment lengths from standard body
proportions for the given height) and moves it with chains of minimum-jerk segments. Legs
and arms are solved by two-bone inverse kinematics, so a planted foot stays exactly where
it is. In slow forms and one-legged stands the pelvis is moved until the body's centre of
mass is over the supporting foot or feet. In strikes the hip turns first, then the chest,
then the shoulder, and then the elbow straightens.

taichi: `taichi_weight_shift`, `taichi_cloud_hands`, `taichi_brush_knee`.
kungfu: `kungfu_reverse_punch`, `kungfu_side_kick`, `kungfu_palm_strikes`.
ballet: `ballet_releve_passe`, `ballet_developpe_seconde`, `ballet_arabesque_penchee`,
`ballet_grand_jete`.

## BVH in

`bvh_to_track.py` reads the hierarchy and the motion (any channel order, position channels
on any joint, end sites), works out joint positions, and maps BVH names to track joints
(CMU, Mixamo and `lThigh`-style names; override with `--map`). It finds the up axis, turns
the figure so frame 0 faces +Z, puts the floor at y = 0, and scales to metres. If you do
not give `--scale` it guesses the unit from the leg bones (a person is 1.4 to 2.1 m tall)
and prints the guess. `--start` and `--end` are seconds into the clip; add `f` for source
frames (`--start 120f`). Plants are estimated from foot height and speed; the slide inside
each one is printed and the data is not changed.

`track_to_bvh.py` writes a track as a BVH only so the converter can be tested end to end.
It is not an exporter.

## Files

`track.py` format, validator, stats, `check`. `performer.py` the body and its solver.
`formkit.py` shared helpers for forms. `forms_taichi.py`, `forms_kungfu.py`,
`forms_ballet.py`, `forms_jete.py` the forms. `forms.py`, `bvh_to_track.py`,
`track_to_bvh.py`, `selftest.py` the commands.
