# Lane S6: apply the round 1 fixes

You are the lane designer for slice S6 of the first area of DarkCraft. The changes below were routed to your slice, either from judge verdicts upheld by an honesty judge or directly from the user (each fix says which). Each one is phrased for your slice only.

**Blindness (the point of the exercise).** You may read only: `/home/user/darkcraft-textures/DarkCraft/area1/BIBLE.md`, `/home/user/darkcraft-textures/DarkCraft/area1/STYLES.md`, `/home/user/darkcraft-textures/DarkCraft/area1/CAST.md`, the images in `/home/user/darkcraft-textures/DarkCraft/area1/refs/styles/`, your own brief `/home/user/darkcraft-textures/DarkCraft/area1/briefs/S6.md`, your own slice file `/home/user/darkcraft-textures/DarkCraft/area1/slices/S6.md`, and the files this instruction names. Do not open, list or search any other file under DarkCraft/ (no other briefs, no other slices, no PLAN.md, no rounds/ files except the ones named here). You know nothing about the other five slices beyond what your brief says, and you must not guess at them.

**Read first:** the bible, STYLES.md, CAST.md (the user's enemy and boss figures), your brief and your current slice file `/home/user/darkcraft-textures/DarkCraft/area1/slices/S6.md`.

**Your fixes** (apply every one, and nothing else beyond what each fix needs):

**F1.CAST (from the user).** The user built the enemy and boss figures for this area: read `CAST.md` carefully. Ordinary enemies in your slice must now come only from those six figures. Replace each of your current enemy types with 2-3 cast figures (your choice of which), and keep what each placement does in your pacing (teach, then test, then twist). Plan each figure's moves, telegraphs (wind-up in seconds) and health in hits from its real materials and silhouette. Update every sheet that touches enemies: the map `E` characters, the route table, hazards, the Enemy sheet (types and placements), dressing and story, sightlines, sketches and your `prompt` block (which must now show cast figures). Keep your metrics true.

**F1.CAST-S6 (from the user).** Your mini-boss may stay your own design or become an elite variant of a cast figure. Either way it must now look like it belongs with the cast (materials and silhouette in the same family). Update the Boss sheet and every sheet it touches if it changes.


**Rules for fixing.**
- Change one focused set of things: exactly what these fixes need. Do not redesign parts nobody flagged.
- Update every sheet each change touches, so the map, elevation, cross-sections, route table, sightlines, materials, structures, hazards, enemy, boss, NPC, item, secrets, dressing, sketches, ports and metrics all still agree. If two sheets disagree, that is a fail before the judges even look.
- Re-check every hard rule in the bible after your changes. If a fix would break a hard rule, do not apply it. Record it in the change log as "not applied: breaks H#" with the reason.
- Add one entry per fix to "## 16. Change log": the fix ID, what changed and which sheets you touched (keep older entries).

**Format.** Follow "The slice file: exact format" in the bible to the letter: the 16 headings in order, one `map` block (16 lines x 16 characters, reserved characters only plus at most 6 lowercase extras defined in a legend), one `elev` block (8 x 8 integers), one `ports` block and one `metrics` block with every key your brief requires. Use slice-prefixed IDs everywhere (`S6.R01`, `S6.E03`, `S6.I02`, ...) and use each ID the same way in every sheet. Keep the file at or under 2,500 words outside fenced blocks: tables and short entries, numbers over adjectives, no repeated explanations. Under Sketches keep one ```prompt block (90-130 words, plain visual words, no IDs) describing your key view exactly as planned: it is rendered with an image model before every judging round, so update it whenever a fix changes what that view shows. Cross-sections and sketches go in fenced blocks (any tag other than map, elev, ports or metrics, for example ```text).

**Check your own work.** When the file is written, run `cd /home/user/darkcraft-textures/DarkCraft/area1 && python3 tools/check.py --slice S6` and fix every FAIL in your file, then run it again, until it shows 0 FAIL. The checker also tests sheet agreement (IDs defined in their home sheet, squares that match across sheets, map characters with entries, route distances that add up). Then reread your file once to check that every sheet agrees with every other sheet: the map, elevation, cross-sections, route table, sightlines, materials, structures, hazards, enemies, bosses, NPC and pin cushion, items, secrets, dressing and sketches. Same IDs, squares, elevations and numbers everywhere.

When you are done, reply with one line: `S6 fixed: <fix ids applied> / <fix ids not applied>, check <N> FAIL`.
