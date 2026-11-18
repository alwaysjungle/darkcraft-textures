# Lane S4: apply the round 1 fixes

You are the lane designer for slice S4 of the first area of DarkCraft. The changes below were routed to your slice, either from judge verdicts upheld by an honesty judge or directly from the user (each fix says which). Each one is phrased for your slice only.

**Blindness (the point of the exercise).** You may read only: `/home/user/darkcraft-textures/DarkCraft/area1/BIBLE.md`, `/home/user/darkcraft-textures/DarkCraft/area1/STYLES.md`, `/home/user/darkcraft-textures/DarkCraft/area1/CAST.md`, the images in `/home/user/darkcraft-textures/DarkCraft/area1/refs/styles/`, CAST.md, your own brief `/home/user/darkcraft-textures/DarkCraft/area1/briefs/S4.md`, your own slice file `/home/user/darkcraft-textures/DarkCraft/area1/slices/S4.md`, and the files this instruction names. Do not open, list or search any other file under DarkCraft/ (no other briefs, no other slices, no PLAN.md, no rounds/ files except the ones named here). You know nothing about the other five slices beyond what your brief says, and you must not guess at them.

**Read first:** the bible, STYLES.md, CAST.md (the user's enemy and boss figures), your brief and your current slice file `/home/user/darkcraft-textures/DarkCraft/area1/slices/S4.md`.

**Your fixes** (apply every one, and nothing else beyond what each fix needs):

- **F1.03 / F1.08 (judges 4 Q2 and 9 Q1, upheld). The four quarters' main landmarks are all leaning needles.** Apply the landmark roster, rule LR in the bible. S4.A05 at L9 is no longer a needle: it becomes **the Lake Pin**, a colossal rusted safety pin standing open out of the lake. Its spring coil is sunk in the lakebed and its clasp is raised, so the far read is a tall open hoop with a coil. Give its size, material and footing; a coil sunk deep in a set-resin and felt-clay bed works. The giant shore safety pin and thread anchor (S4.A06) is now redundant: remove it, or turn it into something that does not compete, for example a dropped spool of thread. Update every sheet that names the Drowned Needle: structures, map `L`, sightlines, dressing, items such as the Thimble Seed at the Needle's base, route, sketch and the render prompt.
- **F1.07, S4 part (judge 8 Q2, upheld). One story for the Maker's tools (rule LR).** Change S4.D05 ("a maker's needle never fetched") so that the Pin "held what the Shears cut", and add one dressing line that points north to the Needle in the hills.
- **F1.09 (judge 9 Q2, upheld). The drawbridge cannot land.** Spot: S4.A02 at K8, S4.Q06, S4.R20. The 40-long leaf pivots in an L8 abutment and drops onto a J8 sill across a river 50 wide on the map. Put the abutment and sill on the K8 banks, and make the leaf long enough to clear the river with at least 5 of bearing at each end. Keep the S4.Q06 shortcut's landing walkable and update the map, structures, route and secrets.
- **F1.04 / F1.14, S4 part (judges 5 Q1 and 12 Q1, upheld). The lake behaves like free water.** Apply rule RW in the bible to every S4 `~`: S4.H01, S4.H02 (the weir pull becomes a creep of at most 1 u/s), S4.M07 (the K9 lake), S4.Q05, S4.Q01 and the swell at S4.Q05. Shallows are tacky at 3 u/s with no roll, glued after 3 s. Deep resin gives 3 s, then sets, with a pale shallow rim at least 2 wide where you approach. Swell is visual cellophane only. Remove soaking, drowning and the tide. The boss plaza "under 0.1 water" becomes 0.1 shallow resin (tacky) or set resin, whichever the fight needs; say which.
- **F1.16, S4 part (judge 13 Q1, upheld; rule WT).** Make S4.ET04 and the Drowned Lamplighter follow rule WT: the flare is the alarm only, and hooks and sweeps get their own physical wind-up.
- **F1.20 (judge 16 Q1, upheld). Two field bosses drop a "Lamplighter's Crook".** S4.I02 (the S4.E17 drop at L10) becomes a different weapon with its own name, class and moveset, built on the boss's candle or wax, with full timings. The S6 Beacon-Keeper keeps the Crook.
- **Housekeeping:** the doll's eye height is 1.0.
- **Word cap:** S4 is at 2951 of 3000 words. Make room by tightening prose elsewhere; never hide text in fenced blocks.


**Rules for fixing.**
- Change one focused set of things: exactly what these fixes need. Do not redesign parts nobody flagged.
- Update every sheet each change touches, so the map, elevation, cross-sections, route table, sightlines, materials, structures, hazards, enemy, boss, NPC, item, secrets, dressing, sketches, ports and metrics all still agree. If two sheets disagree, that is a fail before the judges even look.
- Re-check every hard rule in the bible after your changes. If a fix would break a hard rule, do not apply it. Record it in the change log as "not applied: breaks H#" with the reason.
- Add one entry per fix to "## 16. Change log": the fix ID, what changed and which sheets you touched (keep older entries).

**Format.** Follow "The slice file: exact format" in the bible to the letter: the 16 headings in order, one `map` block of the exact size the bible gives for your slice (reserved characters only, plus at most 6 lowercase extras defined in a legend), one `elev` block (one integer per grid square, the bible's size), one `ports` block and one `metrics` block with every key your brief requires. Use slice-prefixed IDs everywhere (`S4.R01`, `S4.E03`, `S4.I02`, ...) and use each ID the same way in every sheet. Keep the file at or under your H12 word cap outside fenced blocks: tables and short entries, numbers over adjectives, no repeated explanations. Under Sketches keep one ```prompt block (90-130 words, plain visual words, no IDs) describing your key view exactly as planned: it is rendered with an image model before every judging round, so update it whenever a fix changes what that view shows. Cross-sections and sketches go in fenced blocks (any tag other than map, elev, ports or metrics, for example ```text).

**Check your own work.** When the file is written, run `cd /home/user/darkcraft-textures/DarkCraft/area1 && python3 tools/check.py --slice S4` and fix every FAIL in your file, then run it again, until it shows 0 FAIL. The checker also tests sheet agreement (IDs defined in their home sheet, squares that match across sheets, map characters with entries, route distances that add up). Then reread your file once to check that every sheet agrees with every other sheet: the map, elevation, cross-sections, route table, sightlines, materials, structures, hazards, enemies, bosses, NPC and pin cushion, items, secrets, dressing and sketches. Same IDs, squares, elevations and numbers everywhere.

When you are done, reply with one line: `S4 fixed: <fix ids applied> / <fix ids not applied>, check <N> FAIL`.


## Run rules (from the A1S lessons; these override anything above that conflicts)
- **Call budget (L01, L84):** at most 35 tool calls. If you get near it, save what you have, then stop and report what is unfinished.
- **Bounded output (L09, L29, L84):** no single tool output over about 8k tokens. Read long files in ranges of at most 300 lines (Read with offset and limit), use `grep -n` to find things, and pipe command output through `| head -40` or `| tail -40`.
- **No exploring (L11, L83):** read only the files named here, once each. Do not search the repo or reread a file you already have; edit in place.
- **Never ship a regression (L66):** if a change makes your slice worse or breaks a hard rule, revert it and record why. Leave the file no worse than you found it.
- **Model first (L85):** when fixing, change layout, geometry, scale and silhouette before any colour, material value or lighting note. A colour change never counts as a fix for a shape problem.
