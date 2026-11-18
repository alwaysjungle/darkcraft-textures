# Lane S6: apply the round 1 fixes

You are the lane designer for slice S6 of the first area of DarkCraft. The changes below were routed to your slice, either from judge verdicts upheld by an honesty judge or directly from the user (each fix says which). Each one is phrased for your slice only.

**Blindness (the point of the exercise).** You may read only: `/home/user/darkcraft-textures/DarkCraft/area1/BIBLE.md`, `/home/user/darkcraft-textures/DarkCraft/area1/STYLES.md`, `/home/user/darkcraft-textures/DarkCraft/area1/CAST.md`, the images in `/home/user/darkcraft-textures/DarkCraft/area1/refs/styles/`, CAST.md, your own brief `/home/user/darkcraft-textures/DarkCraft/area1/briefs/S6.md`, your own slice file `/home/user/darkcraft-textures/DarkCraft/area1/slices/S6.md`, and the files this instruction names. Do not open, list or search any other file under DarkCraft/ (no other briefs, no other slices, no PLAN.md, no rounds/ files except the ones named here). You know nothing about the other five slices beyond what your brief says, and you must not guess at them.

**Read first:** the bible, STYLES.md, CAST.md (the user's enemy and boss figures), your brief and your current slice file `/home/user/darkcraft-textures/DarkCraft/area1/slices/S6.md`.

**Your fixes** (apply every one, and nothing else beyond what each fix needs):

- **F1.01 (judge 2 Q2, upheld). The gate stair has 1.0 risers.** Spot: S6 D2 to D1 (S6.C04 "gate stair 5 steps", S6.K02, S6.R16 to S6.R17, port O1). The critical-path gate stair is 5 steps for a 5-unit rise. Rebuild it as 20-25 risers of 0.2-0.25 with treads of at least 0.35, or as a ramp. Check every other stair on the S6 critical path against the Scale table's rule of 0.15-0.25 risers.
- **F1.08, S6 part (judge 9 Q1, upheld; rule LR). The gate's only skyline break is a fourth needle.** The keep S6.A02 (S6.M11) at C1 loses its needle. Its crown becomes **the Cage Keep**: an empty colossal bell cage of rusted iron bars, with its top at 400 or more (keep `landmark_top_elev` of at least 400). This ties into the stolen bells and the Carrion Lord's wire crown. Rename "Needle Keep" to "Cage Keep" everywhere, because the user's castle 187 now owns that name (CAST.md). Update structures, materials, sightlines, the map legend, sketches, dressing and the render prompt.
- **F1.07, S6 part (judge 8 Q2, upheld; rule LR).** Add one dressing line at the gate that receives the Maker's-tools story: the Maker's bells were caged here.
- **F1.10 (judge 10 Q1, upheld). Ambushes with no tell.** Spot: S6.E03 at C5 (S6.R03, behind the 1.6-high fold wall S6.A10) and S6.E13 at F4 (the scarecrows). Give each group a tell readable from 6 or more: club heads showing over the wall or rags rustling with the wall creaking 1.5 s before they rise, and one tell for the fake scarecrows that the real one lacks. Keep the ambush surprise. Make the sheet's "in view 20+" line true, or reword it to "every group is in view or has a tell readable from 6+".
- **F1.17 (judge 13 Q2, upheld). "Vat fire" is undefined.** Spot: S6.E08 at E3 (S6.R10), sheet 7.S6 and S6.D03. Add the vat fire to sheet 7.S6 and the E3 map, with a tell readable from 6 or more, its damage and a counter. Alternatively, re-aim S6.E08 at a hazard that is defined.
- **F1.16, S6 part (judge 13 Q1, upheld; rule WT).** Make S6.ET03 Watchers and the Beacon-Keeper (9.S6) follow rule WT: the flare is the alarm only, and the crook sweep has its own physical wind-up.
- **Housekeeping:** the doll's eye height is 1.0.


**Rules for fixing.**
- Change one focused set of things: exactly what these fixes need. Do not redesign parts nobody flagged.
- Update every sheet each change touches, so the map, elevation, cross-sections, route table, sightlines, materials, structures, hazards, enemy, boss, NPC, item, secrets, dressing, sketches, ports and metrics all still agree. If two sheets disagree, that is a fail before the judges even look.
- Re-check every hard rule in the bible after your changes. If a fix would break a hard rule, do not apply it. Record it in the change log as "not applied: breaks H#" with the reason.
- Add one entry per fix to "## 16. Change log": the fix ID, what changed and which sheets you touched (keep older entries).

**Format.** Follow "The slice file: exact format" in the bible to the letter: the 16 headings in order, one `map` block of the exact size the bible gives for your slice (reserved characters only, plus at most 6 lowercase extras defined in a legend), one `elev` block (one integer per grid square, the bible's size), one `ports` block and one `metrics` block with every key your brief requires. Use slice-prefixed IDs everywhere (`S6.R01`, `S6.E03`, `S6.I02`, ...) and use each ID the same way in every sheet. Keep the file at or under your H12 word cap outside fenced blocks: tables and short entries, numbers over adjectives, no repeated explanations. Under Sketches keep one ```prompt block (90-130 words, plain visual words, no IDs) describing your key view exactly as planned: it is rendered with an image model before every judging round, so update it whenever a fix changes what that view shows. Cross-sections and sketches go in fenced blocks (any tag other than map, elev, ports or metrics, for example ```text).

**Check your own work.** When the file is written, run `cd /home/user/darkcraft-textures/DarkCraft/area1 && python3 tools/check.py --slice S6` and fix every FAIL in your file, then run it again, until it shows 0 FAIL. The checker also tests sheet agreement (IDs defined in their home sheet, squares that match across sheets, map characters with entries, route distances that add up). Then reread your file once to check that every sheet agrees with every other sheet: the map, elevation, cross-sections, route table, sightlines, materials, structures, hazards, enemies, bosses, NPC and pin cushion, items, secrets, dressing and sketches. Same IDs, squares, elevations and numbers everywhere.

When you are done, reply with one line: `S6 fixed: <fix ids applied> / <fix ids not applied>, check <N> FAIL`.


## Run rules (from the A1S lessons; these override anything above that conflicts)
- **Call budget (L01, L84):** at most 35 tool calls. If you get near it, save what you have, then stop and report what is unfinished.
- **Bounded output (L09, L29, L84):** no single tool output over about 8k tokens. Read long files in ranges of at most 300 lines (Read with offset and limit), use `grep -n` to find things, and pipe command output through `| head -40` or `| tail -40`.
- **No exploring (L11, L83):** read only the files named here, once each. Do not search the repo or reread a file you already have; edit in place.
- **Never ship a regression (L66):** if a change makes your slice worse or breaks a hard rule, revert it and record why. Leave the file no worse than you found it.
- **Model first (L85):** when fixing, change layout, geometry, scale and silhouette before any colour, material value or lighting note. A colour change never counts as a fix for a shape problem.
