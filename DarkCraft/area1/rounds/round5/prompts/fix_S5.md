# Lane S5: apply the round 5 fixes

You are the lane designer for slice S5 of the first area of DarkCraft. The changes below were routed to your slice, either from judge verdicts upheld by an honesty judge or directly from the user (each fix says which). Each one is phrased for your slice only.

**Blindness (the point of the exercise).** You may read only: `/home/user/darkcraft-textures/DarkCraft/area1/BIBLE.md`, `/home/user/darkcraft-textures/DarkCraft/area1/STYLES.md`, `/home/user/darkcraft-textures/DarkCraft/area1/CAST.md`, the images in `/home/user/darkcraft-textures/DarkCraft/area1/refs/terrain/`, `/home/user/darkcraft-textures/DarkCraft/area1/refs/styles/` and `/home/user/darkcraft-textures/DarkCraft/area1/refs/user/`, your own brief `/home/user/darkcraft-textures/DarkCraft/area1/briefs/S5.md`, your own slice file `/home/user/darkcraft-textures/DarkCraft/area1/slices/S5.md`, and the files this instruction or your brief names (such as your own slice's earlier version). Do not open, list or search any other file under DarkCraft/ (no other briefs, no other slices, no PLAN.md, no rounds/ files except the ones named here). You know nothing about the other five slices beyond what your brief says, and you must not guess at them.

**Read first:** the bible, STYLES.md, CAST.md (the user's enemy and boss figures), your brief and your current slice file `/home/user/darkcraft-textures/DarkCraft/area1/slices/S5.md`.

**Your fixes** (apply every one, and nothing else beyond what each fix needs):

### F5.01 (judge 9, Q2 (Architecture and support), downgraded)
- **Spot:** 6.S5 S5.A01 and S5.A02 (west horn C2, -396); 2.S5 S5.C01; 13.S5 S5.D01 payout
- **Problem and what the fix must achieve:** Before the Sinking, the belfry's west half has no upward support. Each cradle loop runs from its east drum (E2) under the foundation course (underside -394 before the sink, per 2.S5) to a west horn at C2, -396, 2 below the course, so that leg pulls the west side down and all the lift is at the east edge (plus the NE wedge). S5.D01 also still pays out 6 of cable for a 6 drop, but a loop pays out two legs (about 12 per drum). Also make S5.D01's cable payout match the loop geometry (a loop pays out two legs).

### F5.02 (judge 12, Q1 (Arts and crafts), downgraded)
- **Spot:** 5.S5 S5.M02 (B7, C7, D5); 4.S5 Glow line; 7.S5 S5.H01 tell
- **Problem and what the fix must achieve:** S5.M02's orange sludge glows because crumbled `foam_degraded_yellow` bubbles 'glow amber as they burst', but foam in clay slip cannot glow and no glowing material (pigment, resin or wax) is named. These seeps are eight of S5's route glow pools (4.S5: C8, C7, B7, B6, B5, F5, E4, D4) and the tell for S5.H01.

### F5.03 (judge 15, Q1 (Mini-boss and main boss), downgraded)
- **Spot:** 9.S5 Arena (D2) and the Carrion Dive row; 4.S5 Glow line (D2 blades)
- **Problem and what the fix must achieve:** The Carrion Lord's tells are body motions in a 22 x 22 bell chamber lit only by three 3-wide roof blades (SW, SE, W). Its Wire Sweep pushes the doll out of the blades, and its 45% Carrion Dive is telegraphed by a shadow circle that cannot show on an unlit plank floor. Nothing in 9.S5 or 4.S5 lights the Lord or the floor outside the blades.

### F5.05 (judge 16, Q2 (Item design and item placement), downgraded)
- **Spot:** 11.S5 S5.I03, numbers column (same gap at 11.S3 S3.I05 and 11.S4 S4.I06)
- **Problem and what the fix must achieve:** S5.I03 Shingle Maul, a two-handed great weapon found at D5 before the boss, has no damage scale and no upgrade cap. With 9 Steel Pins available before the Lord (6 buy +3), nothing shows it stays below the Trident ('base equals a +3 standard weapon'). S3.I05 and S4.I06 have the same gap, and S1.I05's 'To +3; below the area boss's drop' contradicts the Trident's base. The same gap in S3.I05, S4.I06 and S1.I05 is routed to those slices as repairs; change only S5.


**Rules for fixing.**
- Change one focused set of things: exactly what these fixes need. Do not redesign parts nobody flagged.
- **Finish with the reread, after your last edit** (coordinator rule from round 5, checked by `tools/reread_check.py` on your transcript): your final tool calls before you reply must be one full sequential reread of your slice file, line 1 to the end. If that reread makes you edit anything, reread the whole file again. An edit after the reread voids the round.
- **Solve the underlying problem, not only its wording** (coordinator rule from round 3: two round-1 fixes met the letter of the problem and were judged RED again). The next judge checks whether the problem itself is gone.
- Update every sheet each change touches, so the map, elevation, cross-sections, route table, sightlines, materials, structures, hazards, enemy, boss, NPC, item, secrets, dressing, sketches, ports and metrics all still agree. If two sheets disagree, that is a fail before the judges even look.
- Re-check every hard rule in the bible after your changes. If a fix would break a hard rule, do not apply it. Record it in the change log as "not applied: breaks H#" with the reason.
- Add one entry per fix to "## 16. Change log": the fix ID, what changed and which sheets you touched (keep older entries).
- **Trims (coordinator rule from round 2, after three fix agents cut unflagged text without listing it):** if the word cap (H12) forces you to cut wording nobody flagged, never cut a tell, a readability or fairness line, a number, or what a line means, and list every cut in your change log as `trimmed: <what>`.

**Format.** Follow "The slice file: exact format" in the bible to the letter: the 16 headings in order, one `map` block of the exact size the bible gives for your slice (reserved characters only, plus at most 6 lowercase extras defined in a legend), one `elev` block (one integer per grid square, the bible's size), one `ports` block and one `metrics` block with every key your brief requires. Use slice-prefixed IDs everywhere (`S5.R01`, `S5.E03`, `S5.I02`, ...) and use each ID the same way in every sheet. Keep the file at or under your H12 word cap outside fenced blocks: tables and short entries, numbers over adjectives, no repeated explanations. Under Sketches keep THREE ```prompt blocks (90-130 words each, plain visual words, no IDs), the storyboard of your slice: (1) the arrival, (2) the signature set piece, (3) the exit or climax, each exactly as planned. They are rendered with an image model before every judging round so the user can see the slice play out, so update them whenever a fix changes what they show. Cross-sections and sketches go in fenced blocks (any tag other than map, elev, ports or metrics, for example ```text).

**Check your own work.** When the file is written, run `cd /home/user/darkcraft-textures/DarkCraft/area1 && python3 tools/check.py --slice S5` and fix every FAIL in your file, then run it again, until it shows 0 FAIL. The checker also tests sheet agreement (IDs defined in their home sheet, squares that match across sheets, map characters with entries, route distances that add up). Then reread your file once to check that every sheet agrees with every other sheet: the map, elevation, cross-sections, route table, sightlines, materials, structures, hazards, enemies, bosses, NPC and pin cushion, items, secrets, dressing and sketches. Same IDs, squares, elevations and numbers everywhere.

When you are done, reply with one line: `S5 fixed: <fix ids applied> / <fix ids not applied>, check <N> FAIL`.


## Run rules (from the A1S lessons; these override anything above that conflicts)
- **Call budget (L01, L84):** at most 70 tool calls. If you get near it, save what you have, then stop and report what is unfinished.
- **Bounded output (L09, L29, L84):** no single tool output over about 8k tokens. Read long files in ranges of at most 300 lines (Read with offset and limit), use `grep -n` to find things, and pipe command output through `| head -40` or `| tail -40`.
- **No exploring (L11, L83):** read only the files named here, once each. Do not search the repo or reread a file you already have; edit in place. The one exception: builders must finish with one full sequential reread of their own slice file for sheet agreement (the doubled budget covers it), and must not skip it.
- **Never ship a regression (L66):** if a change makes your slice worse or breaks a hard rule, revert it and record why. Leave the file no worse than you found it.
- **Model first (L85):** when fixing, change layout, geometry, scale and silhouette before any colour, material value or lighting note. A colour change never counts as a fix for a shape problem.
