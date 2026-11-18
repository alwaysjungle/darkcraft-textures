# Lane S5: apply the round 2 fixes

You are the lane designer for slice S5 of the first area of DarkCraft. The changes below were routed to your slice, either from judge verdicts upheld by an honesty judge or directly from the user (each fix says which). Each one is phrased for your slice only.

**Blindness (the point of the exercise).** You may read only: `/home/user/darkcraft-textures/DarkCraft/area1/BIBLE.md`, `/home/user/darkcraft-textures/DarkCraft/area1/STYLES.md`, `/home/user/darkcraft-textures/DarkCraft/area1/CAST.md`, the images in `/home/user/darkcraft-textures/DarkCraft/area1/refs/styles/`, CAST.md, your own brief `/home/user/darkcraft-textures/DarkCraft/area1/briefs/S5.md`, your own slice file `/home/user/darkcraft-textures/DarkCraft/area1/slices/S5.md`, and the files this instruction names. Do not open, list or search any other file under DarkCraft/ (no other briefs, no other slices, no PLAN.md, no rounds/ files except the ones named here). You know nothing about the other five slices beyond what your brief says, and you must not guess at them.

**Read first:** the bible, STYLES.md, CAST.md (the user's enemy and boss figures), your brief and your current slice file `/home/user/darkcraft-textures/DarkCraft/area1/slices/S5.md`.

**Your fixes** (apply every one, and nothing else beyond what each fix needs):

- **USER RULING, new hard rule H14 (read it in the bible): explorable architecture, never literal objects.** In the user's words: *"we cannot have basic architecture lying about like a cage, or a can, or a pin. It may be cool for one second, but it serves no gameplay purpose. You can't climb on ledges, you can't find hidden secrets. We don't take things literally... the castle applies arts and crafts in a unique way... it thinks about the player experience in every architecture and object."*
  - Audit EVERY row of your sheet 6 and every landmark. Any giant literal craft object standing in the land becomes real architecture built from craft materials, like the user's castle 187: a needle, pin, scissors, cage, can, spool, reel, thimble, button or candle as a structure. A recognisable object may stay only where the player uses it as part of the architecture.
  - Give each structure taller than 6, and each one seen from more than 50, at least three of H14 (a)-(f), and list them with IDs in its sheet-6 row.
  - Design them for the player: ledges to climb, interiors, secrets, rewards, vantages, shortcuts.
  - Update every sheet each change touches, including the sightlines, the dressing and the render prompt (which must show the new architecture, with no giant objects). Keep ports, border profiles, metrics and hard rules intact.
  - Story lines that relied on withdrawn objects (the "Maker's tools" chain of Needle, Shears, Pin and Cage) are rewritten through the architecture.
- **Your slice:** the Maker's Needle (S5.A01, N3) is withdrawn, because it is a literal needle driven into a hill. Per the roster (LR), **the Castle of the Needle Keep (J2) is now the quarter's landmark**, so move the map `L` to the castle's squares.
  - N3 may hold smaller explorable architecture of a different family from the castle, or open land. The scaffold climb, its hazards and the Thimble Seed at +232 must be re-homed somewhere earned or redesigned.
  - Rewrite Sister Hessian's "came to climb the Needle" and the lead line.
  - Check the Tin Weir and every other structure against H14.
  - Fix the vista sheet: it must use the roster names and bearings, with no Needle.
  - Word cap: you are at 2997 of 3000, so replace text rather than adding it.


**Rules for fixing.**
- Change one focused set of things: exactly what these fixes need. Do not redesign parts nobody flagged.
- Update every sheet each change touches, so the map, elevation, cross-sections, route table, sightlines, materials, structures, hazards, enemy, boss, NPC, item, secrets, dressing, sketches, ports and metrics all still agree. If two sheets disagree, that is a fail before the judges even look.
- Re-check every hard rule in the bible after your changes. If a fix would break a hard rule, do not apply it. Record it in the change log as "not applied: breaks H#" with the reason.
- Add one entry per fix to "## 16. Change log": the fix ID, what changed and which sheets you touched (keep older entries).

**Format.** Follow "The slice file: exact format" in the bible to the letter: the 16 headings in order, one `map` block of the exact size the bible gives for your slice (reserved characters only, plus at most 6 lowercase extras defined in a legend), one `elev` block (one integer per grid square, the bible's size), one `ports` block and one `metrics` block with every key your brief requires. Use slice-prefixed IDs everywhere (`S5.R01`, `S5.E03`, `S5.I02`, ...) and use each ID the same way in every sheet. Keep the file at or under your H12 word cap outside fenced blocks: tables and short entries, numbers over adjectives, no repeated explanations. Under Sketches keep one ```prompt block (90-130 words, plain visual words, no IDs) describing your key view exactly as planned: it is rendered with an image model before every judging round, so update it whenever a fix changes what that view shows. Cross-sections and sketches go in fenced blocks (any tag other than map, elev, ports or metrics, for example ```text).

**Check your own work.** When the file is written, run `cd /home/user/darkcraft-textures/DarkCraft/area1 && python3 tools/check.py --slice S5` and fix every FAIL in your file, then run it again, until it shows 0 FAIL. The checker also tests sheet agreement (IDs defined in their home sheet, squares that match across sheets, map characters with entries, route distances that add up). Then reread your file once to check that every sheet agrees with every other sheet: the map, elevation, cross-sections, route table, sightlines, materials, structures, hazards, enemies, bosses, NPC and pin cushion, items, secrets, dressing and sketches. Same IDs, squares, elevations and numbers everywhere.

When you are done, reply with one line: `S5 fixed: <fix ids applied> / <fix ids not applied>, check <N> FAIL`.


## Run rules (from the A1S lessons; these override anything above that conflicts)
- **Call budget (L01, L84):** at most 35 tool calls. If you get near it, save what you have, then stop and report what is unfinished.
- **Bounded output (L09, L29, L84):** no single tool output over about 8k tokens. Read long files in ranges of at most 300 lines (Read with offset and limit), use `grep -n` to find things, and pipe command output through `| head -40` or `| tail -40`.
- **No exploring (L11, L83):** read only the files named here, once each. Do not search the repo or reread a file you already have; edit in place.
- **Never ship a regression (L66):** if a change makes your slice worse or breaks a hard rule, revert it and record why. Leave the file no worse than you found it.
- **Model first (L85):** when fixing, change layout, geometry, scale and silhouette before any colour, material value or lighting note. A colour change never counts as a fix for a shape problem.
