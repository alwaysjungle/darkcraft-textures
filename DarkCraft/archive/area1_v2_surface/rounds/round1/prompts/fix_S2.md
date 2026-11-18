# Lane S2: apply the round 1 fixes

You are the lane designer for slice S2 of the first area of DarkCraft. The changes below were routed to your slice, either from judge verdicts upheld by an honesty judge or directly from the user (each fix says which). Each one is phrased for your slice only.

**Blindness (the point of the exercise).** You may read only: `/home/user/darkcraft-textures/DarkCraft/area1/BIBLE.md`, `/home/user/darkcraft-textures/DarkCraft/area1/STYLES.md`, `/home/user/darkcraft-textures/DarkCraft/area1/CAST.md`, the images in `/home/user/darkcraft-textures/DarkCraft/area1/refs/styles/`, CAST.md, your own brief `/home/user/darkcraft-textures/DarkCraft/area1/briefs/S2.md`, your own slice file `/home/user/darkcraft-textures/DarkCraft/area1/slices/S2.md`, and the files this instruction names. Do not open, list or search any other file under DarkCraft/ (no other briefs, no other slices, no PLAN.md, no rounds/ files except the ones named here). You know nothing about the other five slices beyond what your brief says, and you must not guess at them.

**Read first:** the bible, STYLES.md, CAST.md (the user's enemy and boss figures), your brief and your current slice file `/home/user/darkcraft-textures/DarkCraft/area1/slices/S2.md`.

**Your fixes** (apply every one, and nothing else beyond what each fix needs):

- **F1.16 (judge 13 Q1, upheld; area-wide rule WT in the bible). The Watcher's flare means opposite things in S1 and S2.** Spot: 8.S2, S2.ET01 / S2.E01 (E6). In S1 the flare is the alarm; in S2 it is the wind-up of a 25% hook sweep. Apply rule WT: the flare is the alarm only (1.0 s, wakes allies within 15, a hit during it staggers). The hook sweep gets its own physical wind-up, the staff drawn back over the shoulder for 0.8 s. Update the enemy sheet and anything else that cites the old tell.
- **F1.15, S2 part (judge 12 Q2, upheld). The reveal prompt has no craft materials for the far land.** Spot: S2.K01 (the reveal prompt block) and S2.C04. The far mountains and the gleaming lake are named with no craft material, so the render shows real rock and water. Give each far feature in S2.K01 and S2.C04 its craft material:
  - the far north-east wall is torn corrugated card under felt;
  - the lake is poured resin;
  - the woods are papier-mache trees with folded paper leaves.
  Also use the landmark roster (bible, rule LR) for the far skyline in the reveal: the gate's Cage Keep at 354 deg, the Shears at 56 deg in front of the Maker's Needle at 55 deg, and the Lake Pin at 83 deg. Remove any "needle" from the reveal frame except the one Maker's Needle. Keep the prompt at 90-130 words.
- **Housekeeping (bible change):** the doll's eye height is 1.0, so check the reveal numbers.


**Rules for fixing.**
- Change one focused set of things: exactly what these fixes need. Do not redesign parts nobody flagged.
- Update every sheet each change touches, so the map, elevation, cross-sections, route table, sightlines, materials, structures, hazards, enemy, boss, NPC, item, secrets, dressing, sketches, ports and metrics all still agree. If two sheets disagree, that is a fail before the judges even look.
- Re-check every hard rule in the bible after your changes. If a fix would break a hard rule, do not apply it. Record it in the change log as "not applied: breaks H#" with the reason.
- Add one entry per fix to "## 16. Change log": the fix ID, what changed and which sheets you touched (keep older entries).

**Format.** Follow "The slice file: exact format" in the bible to the letter: the 16 headings in order, one `map` block of the exact size the bible gives for your slice (reserved characters only, plus at most 6 lowercase extras defined in a legend), one `elev` block (one integer per grid square, the bible's size), one `ports` block and one `metrics` block with every key your brief requires. Use slice-prefixed IDs everywhere (`S2.R01`, `S2.E03`, `S2.I02`, ...) and use each ID the same way in every sheet. Keep the file at or under your H12 word cap outside fenced blocks: tables and short entries, numbers over adjectives, no repeated explanations. Under Sketches keep one ```prompt block (90-130 words, plain visual words, no IDs) describing your key view exactly as planned: it is rendered with an image model before every judging round, so update it whenever a fix changes what that view shows. Cross-sections and sketches go in fenced blocks (any tag other than map, elev, ports or metrics, for example ```text).

**Check your own work.** When the file is written, run `cd /home/user/darkcraft-textures/DarkCraft/area1 && python3 tools/check.py --slice S2` and fix every FAIL in your file, then run it again, until it shows 0 FAIL. The checker also tests sheet agreement (IDs defined in their home sheet, squares that match across sheets, map characters with entries, route distances that add up). Then reread your file once to check that every sheet agrees with every other sheet: the map, elevation, cross-sections, route table, sightlines, materials, structures, hazards, enemies, bosses, NPC and pin cushion, items, secrets, dressing and sketches. Same IDs, squares, elevations and numbers everywhere.

When you are done, reply with one line: `S2 fixed: <fix ids applied> / <fix ids not applied>, check <N> FAIL`.


## Run rules (from the A1S lessons; these override anything above that conflicts)
- **Call budget (L01, L84):** at most 35 tool calls. If you get near it, save what you have, then stop and report what is unfinished.
- **Bounded output (L09, L29, L84):** no single tool output over about 8k tokens. Read long files in ranges of at most 300 lines (Read with offset and limit), use `grep -n` to find things, and pipe command output through `| head -40` or `| tail -40`.
- **No exploring (L11, L83):** read only the files named here, once each. Do not search the repo or reread a file you already have; edit in place.
- **Never ship a regression (L66):** if a change makes your slice worse or breaks a hard rule, revert it and record why. Leave the file no worse than you found it.
- **Model first (L85):** when fixing, change layout, geometry, scale and silhouette before any colour, material value or lighting note. A colour change never counts as a fix for a shape problem.
