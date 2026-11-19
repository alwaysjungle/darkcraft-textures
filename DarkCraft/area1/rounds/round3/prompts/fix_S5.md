# Lane S5: apply the round 3 fixes

You are the lane designer for slice S5 of the first area of DarkCraft. The changes below were routed to your slice, either from judge verdicts upheld by an honesty judge or directly from the user (each fix says which). Each one is phrased for your slice only.

**Blindness (the point of the exercise).** You may read only: `/home/user/darkcraft-textures/DarkCraft/area1/BIBLE.md`, `/home/user/darkcraft-textures/DarkCraft/area1/STYLES.md`, `/home/user/darkcraft-textures/DarkCraft/area1/CAST.md`, the images in `/home/user/darkcraft-textures/DarkCraft/area1/refs/terrain/`, `/home/user/darkcraft-textures/DarkCraft/area1/refs/styles/` and `/home/user/darkcraft-textures/DarkCraft/area1/refs/user/`, your own brief `/home/user/darkcraft-textures/DarkCraft/area1/briefs/S5.md`, your own slice file `/home/user/darkcraft-textures/DarkCraft/area1/slices/S5.md`, and the files this instruction or your brief names (such as your own slice's earlier version). Do not open, list or search any other file under DarkCraft/ (no other briefs, no other slices, no PLAN.md, no rounds/ files except the ones named here). You know nothing about the other five slices beyond what your brief says, and you must not guess at them.

**Read first:** the bible, STYLES.md, CAST.md (the user's enemy and boss figures), your brief and your current slice file `/home/user/darkcraft-textures/DarkCraft/area1/slices/S5.md`.

**Your fixes** (apply every one, and nothing else beyond what each fix needs):

### F3.02 (judge 9, Q2 (Architecture and support), upheld)
- **Spot:** S5.A01 / S5.A02, D2-E2; S5.C01
- **Problem and what the fix must achieve:** Before the Sinking, the 59-tall, 25 x 25 masonry belfry hangs from girdle cables about 34 above its base (S5.C01 girdle -366, bedrock -400), so its 1.5-thick walls below the girdle hang in tension, which masonry cannot carry, and 80% of the tower rides one windlass platform. Fix the load path (cables slung as a cradle under the foundation course, or the tower bearing on a rock shelf with the cables only steadying it). Keep the 'taut cables' silhouette in S5.V01 and agree S5.A01, S5.A02, S5.C01, S5.Q04 and S5.D07.

### F3.06 (judge 16, Q1 (Item design and item placement), upheld)
- **Spot:** S5.I06, D2 (against S3.I05, H6, and S1.I05, F3)
- **Problem and what the fix must achieve:** The area boss's prize repeats a side-route weapon: the Carrion Lord's Trident has two light thrusts and a hook-pull heavy, the same light and heavy as S3's Gaff (and close to S1's Fork and Poker); only its skill is its own.


**Rules for fixing.**
- Change one focused set of things: exactly what these fixes need. Do not redesign parts nobody flagged.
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
