# Lane S4: apply the round 7 fixes

You are the lane designer for slice S4 of the first area of DarkCraft. The changes below were routed to your slice, either from judge verdicts upheld by an honesty judge or directly from the user (each fix says which). Each one is phrased for your slice only.

**Blindness (the point of the exercise).** You may read only: `/home/user/darkcraft-textures/DarkCraft/area1/BIBLE.md`, `/home/user/darkcraft-textures/DarkCraft/area1/STYLES.md`, `/home/user/darkcraft-textures/DarkCraft/area1/CAST.md`, the images in `/home/user/darkcraft-textures/DarkCraft/area1/refs/terrain/`, `/home/user/darkcraft-textures/DarkCraft/area1/refs/styles/` and `/home/user/darkcraft-textures/DarkCraft/area1/refs/user/`, your own brief `/home/user/darkcraft-textures/DarkCraft/area1/briefs/S4.md`, your own slice file `/home/user/darkcraft-textures/DarkCraft/area1/slices/S4.md`, and the files this instruction or your brief names (such as your own slice's earlier version). Do not open, list or search any other file under DarkCraft/ (no other briefs, no other slices, no PLAN.md, no rounds/ files except the ones named here). You know nothing about the other five slices beyond what your brief says, and you must not guess at them.

**Read first:** the bible, your brief and your current slice file `/home/user/darkcraft-textures/DarkCraft/area1/slices/S4.md`. Read STYLES.md only if a fix changes how something looks, and CAST.md (the user's enemy and boss figures) only if a fix changes an enemy or boss (lean brief, lessons L11/L83). Each fix lists the line numbers of its spots: start there, and do not search the repo.

**Your fixes** (apply every one, and nothing else beyond what each fix needs):

### F7.04 (judge 16, Q1 (Item design and item placement), upheld)
- **Spot:** S4.I06 row (line 261). Compare, but do not edit, S2.I03 in `slices/S2.md` line 262 (read that one line only).
- **Problem and what the fix must achieve:** The Mason's Gear Maul is the one unfinished weapon. Its light ("slow overheads", no timing) copies the Spine-Knuckle Maul's 1.1 s overhead (S2.I03), and its description tells no story. Give it a **distinct, timed light string built on the gear** (for example a rolling tooth chop, with the timing of each hit) and a description that says **whose maul it was and why it hangs in the guard hall**.
- **Pass test (the judge's words):** "A distinct, timed light string for S4.I06 and a description that tells a story (whose maul, why it is in the guard hall)."
- **Must hold:** its heavy, damage scale and +0 to +2 cap stay; its story fits the Needle Keep (S4.A01, line 168) and the bible.
- **Word cap:** S4 is at 3,069 of 3,300 words.


**Rules for fixing.**
- Change one focused set of things: exactly what these fixes need. Do not redesign parts nobody flagged.
- **Finish with the reread, after your last edit** (coordinator rule from round 5, checked by `tools/reread_check.py` on your transcript): your final tool calls before you reply must be one full sequential reread of your slice file, line 1 to the end. If that reread makes you edit anything, reread the whole file again. An edit after the reread voids the round.
- **Solve the underlying problem, not only its wording** (coordinator rule from round 3: two round-1 fixes met the letter of the problem and were judged RED again). The next judge checks whether the problem itself is gone.
- Update every sheet each change touches, so the map, elevation, cross-sections, route table, sightlines, materials, structures, hazards, enemy, boss, NPC, item, secrets, dressing, sketches, ports and metrics all still agree. If two sheets disagree, that is a fail before the judges even look.
- Re-check every hard rule in the bible after your changes. If a fix would break a hard rule, do not apply it. Record it in the change log as "not applied: breaks H#" with the reason.
- Add one entry per fix to "## 16. Change log": the fix ID, what changed and which sheets you touched (keep older entries).
- **Trims (coordinator rule from round 2, after three fix agents cut unflagged text without listing it):** if the word cap (H12) forces you to cut wording nobody flagged, never cut a tell, a readability or fairness line, a number, or what a line means, and list every cut in your change log as `trimmed: <what>`.

**Format.** Follow "The slice file: exact format" in the bible to the letter: the 16 headings in order, one `map` block of the exact size the bible gives for your slice (reserved characters only, plus at most 6 lowercase extras defined in a legend), one `elev` block (one integer per grid square, the bible's size), one `ports` block and one `metrics` block with every key your brief requires. Use slice-prefixed IDs everywhere (`S4.R01`, `S4.E03`, `S4.I02`, ...) and use each ID the same way in every sheet. Keep the file at or under your H12 word cap outside fenced blocks: tables and short entries, numbers over adjectives, no repeated explanations. Under Sketches keep THREE ```prompt blocks (90-130 words each, plain visual words, no IDs), the storyboard of your slice: (1) the arrival, (2) the signature set piece, (3) the exit or climax, each exactly as planned. They are rendered with an image model before every judging round so the user can see the slice play out, so update them whenever a fix changes what they show. Cross-sections and sketches go in fenced blocks (any tag other than map, elev, ports or metrics, for example ```text).

**Check your own work.** When the file is written, run `cd /home/user/darkcraft-textures/DarkCraft/area1 && python3 tools/check.py --slice S4` and fix every FAIL in your file, then run it again, until it shows 0 FAIL. The checker also tests sheet agreement (IDs defined in their home sheet, squares that match across sheets, map characters with entries, route distances that add up). Then reread your file once to check that every sheet agrees with every other sheet: the map, elevation, cross-sections, route table, sightlines, materials, structures, hazards, enemies, bosses, NPC and pin cushion, items, secrets, dressing and sketches. Same IDs, squares, elevations and numbers everywhere.

When you are done, reply with one line: `S4 fixed: <fix ids applied> / <fix ids not applied>, check <N> FAIL`.


## Run rules (from the A1S lessons; these override anything above that conflicts)
- **Call budget (L01, L84):** at most 70 tool calls. If you get near it, save what you have, then stop and report what is unfinished.
- **Bounded output (L09, L29, L84):** no single tool output over about 8k tokens. Read long files in ranges of at most 300 lines (Read with offset and limit), use `grep -n` to find things, and pipe command output through `| head -40` or `| tail -40`.
- **No exploring (L11, L83):** read only the files named here, once each. Do not search the repo or reread a file you already have; edit in place. The one exception: builders must finish with one full sequential reread of their own slice file for sheet agreement (the doubled budget covers it), and must not skip it.
- **Never ship a regression (L66):** if a change makes your slice worse or breaks a hard rule, revert it and record why. Leave the file no worse than you found it.
- **Model first (L85):** when fixing, change layout, geometry, scale and silhouette before any colour, material value or lighting note. A colour change never counts as a fix for a shape problem.
