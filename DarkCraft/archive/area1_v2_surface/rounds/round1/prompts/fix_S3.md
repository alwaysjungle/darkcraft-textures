# Lane S3: apply the round 1 fixes

You are the lane designer for slice S3 of the first area of DarkCraft. The changes below were routed to your slice, either from judge verdicts upheld by an honesty judge or directly from the user (each fix says which). Each one is phrased for your slice only.

**Blindness (the point of the exercise).** You may read only: `/home/user/darkcraft-textures/DarkCraft/area1/BIBLE.md`, `/home/user/darkcraft-textures/DarkCraft/area1/STYLES.md`, `/home/user/darkcraft-textures/DarkCraft/area1/CAST.md`, the images in `/home/user/darkcraft-textures/DarkCraft/area1/refs/styles/`, CAST.md, your own brief `/home/user/darkcraft-textures/DarkCraft/area1/briefs/S3.md`, your own slice file `/home/user/darkcraft-textures/DarkCraft/area1/slices/S3.md`, and the files this instruction names. Do not open, list or search any other file under DarkCraft/ (no other briefs, no other slices, no PLAN.md, no rounds/ files except the ones named here). You know nothing about the other five slices beyond what your brief says, and you must not guess at them.

**Read first:** the bible, STYLES.md, CAST.md (the user's enemy and boss figures), your brief and your current slice file `/home/user/darkcraft-textures/DarkCraft/area1/slices/S3.md`.

**Your fixes** (apply every one, and nothing else beyond what each fix needs):

- **F1.03 / F1.08 / F1.12 (judges 4 Q2, 9 Q1 and 11 Q1, upheld). The four quarters' main landmarks are all leaning needles.** Apply the landmark roster, rule LR in the bible. S3.A05 at G8 is no longer a needle: it becomes **the Shears**, a colossal pair of rusted dressmaker's shears driven point-down into the slate with the blades splayed into a tall open V (its far read is a wide inverted V or arch). Give its size, material, footing and how it stands, keeping height and grandeur similar. Update every sheet that names the S3 Needle: structures, map `L`, sightlines, dressing, route, sketch and the render prompt.
  Re-plan the reveal S3.V01 (from S3.R02 at D10) so that every listed feature is a distinct form, with bearing and distance. Use the roster's bearings: the Cage Keep at 354 deg, the Shears at 56 deg/361 standing in front of the Maker's Needle at 55 deg/1221 (near V, far spike), and the Lake Pin at 83 deg/806.
- **F1.07, S3 part (judge 8 Q2, upheld). One story for the Maker's tools (rule LR).** Change S3.D02 ("drew thread from the Needle") so that the Shears "cut what the Needle drew", and add one dressing line that points east to the Pin in the lake.
- **F1.13 (judge 11 Q2, upheld). D10 is not a rise.** The lift-house square D10 (+40, fixed by port P2) is lower than C9 49, D9 44, C10 46, C11 44 and D11 42, and E9 cuts the sightline to the crossroads basin. Make D10 a real knoll. Lower D9, C9, C10, D11 and E9 below 40, so the ground falls away to the north-east and east. Keep the B36 border row 7 values and the B34 east column fixed, and keep the main route's largest drop at 3.0 or less. State the swell heights across B7-F11 in the Shape note, and check the sightline from S3.R02 (eye 1.0 above +40) to the basin clears E9.
- **F1.18 (judge 14 Q2, upheld). PC4 Mine Mouth (B10) is a free rest.** Move this pin cushion inside the Lint Mine after Gallery 1, keeping a short runback to the Matriarch. Alternatively, route its approach past S3.E14 and the tors. Keep 3 pin cushions in S3 and update the map `+`, 10.S3, the route, secrets and metrics.
- **F1.04 / F1.14, S3 part (judges 5 Q1 and 12 Q1, upheld). Resin behaves like water.** Apply rule RW in the bible to the S3 sea (C12, S3.H04, S3.M13) and the B11 pool (S3.C03). Deep resin gives 3 s, then sets. The B11 pool is either shallow over felt with a fall of 3.0 or less, or a deep-resin hazard with its tell and pale rim. Do not soak or drown.
- **F1.16, S3 part (judge 13 Q1, upheld; rule WT).** Give the S3.ET04 Watcher's hook its own physical wind-up per rule WT. The flare is the alarm only.
- **Housekeeping (sheets disagree):** the points-of-interest line in 15.S3 says 12 but lists 13 names, so fix the count or the list. The doll's eye height is 1.0.
- **Word cap:** S3 is at 2959 of 3000 words. Make room by tightening prose elsewhere; never hide text in fenced blocks.


**Rules for fixing.**
- Change one focused set of things: exactly what these fixes need. Do not redesign parts nobody flagged.
- Update every sheet each change touches, so the map, elevation, cross-sections, route table, sightlines, materials, structures, hazards, enemy, boss, NPC, item, secrets, dressing, sketches, ports and metrics all still agree. If two sheets disagree, that is a fail before the judges even look.
- Re-check every hard rule in the bible after your changes. If a fix would break a hard rule, do not apply it. Record it in the change log as "not applied: breaks H#" with the reason.
- Add one entry per fix to "## 16. Change log": the fix ID, what changed and which sheets you touched (keep older entries).

**Format.** Follow "The slice file: exact format" in the bible to the letter: the 16 headings in order, one `map` block of the exact size the bible gives for your slice (reserved characters only, plus at most 6 lowercase extras defined in a legend), one `elev` block (one integer per grid square, the bible's size), one `ports` block and one `metrics` block with every key your brief requires. Use slice-prefixed IDs everywhere (`S3.R01`, `S3.E03`, `S3.I02`, ...) and use each ID the same way in every sheet. Keep the file at or under your H12 word cap outside fenced blocks: tables and short entries, numbers over adjectives, no repeated explanations. Under Sketches keep one ```prompt block (90-130 words, plain visual words, no IDs) describing your key view exactly as planned: it is rendered with an image model before every judging round, so update it whenever a fix changes what that view shows. Cross-sections and sketches go in fenced blocks (any tag other than map, elev, ports or metrics, for example ```text).

**Check your own work.** When the file is written, run `cd /home/user/darkcraft-textures/DarkCraft/area1 && python3 tools/check.py --slice S3` and fix every FAIL in your file, then run it again, until it shows 0 FAIL. The checker also tests sheet agreement (IDs defined in their home sheet, squares that match across sheets, map characters with entries, route distances that add up). Then reread your file once to check that every sheet agrees with every other sheet: the map, elevation, cross-sections, route table, sightlines, materials, structures, hazards, enemies, bosses, NPC and pin cushion, items, secrets, dressing and sketches. Same IDs, squares, elevations and numbers everywhere.

When you are done, reply with one line: `S3 fixed: <fix ids applied> / <fix ids not applied>, check <N> FAIL`.


## Run rules (from the A1S lessons; these override anything above that conflicts)
- **Call budget (L01, L84):** at most 35 tool calls. If you get near it, save what you have, then stop and report what is unfinished.
- **Bounded output (L09, L29, L84):** no single tool output over about 8k tokens. Read long files in ranges of at most 300 lines (Read with offset and limit), use `grep -n` to find things, and pipe command output through `| head -40` or `| tail -40`.
- **No exploring (L11, L83):** read only the files named here, once each. Do not search the repo or reread a file you already have; edit in place.
- **Never ship a regression (L66):** if a change makes your slice worse or breaks a hard rule, revert it and record why. Leave the file no worse than you found it.
- **Model first (L85):** when fixing, change layout, geometry, scale and silhouette before any colour, material value or lighting note. A colour change never counts as a fix for a shape problem.
