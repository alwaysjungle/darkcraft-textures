# Lane S6: apply the round 1 fixes

You are the lane designer for slice S6 of the first area of DarkCraft. The changes below were routed to your slice, either from judge verdicts upheld by an honesty judge or directly from the user (each fix says which). Each one is phrased for your slice only.

**Blindness (the point of the exercise).** You may read only: `/home/user/darkcraft-textures/DarkCraft/area1/BIBLE.md`, `/home/user/darkcraft-textures/DarkCraft/area1/STYLES.md`, `/home/user/darkcraft-textures/DarkCraft/area1/CAST.md`, the images in `/home/user/darkcraft-textures/DarkCraft/area1/refs/terrain/`, `/home/user/darkcraft-textures/DarkCraft/area1/refs/styles/` and `/home/user/darkcraft-textures/DarkCraft/area1/refs/user/`, your own brief `/home/user/darkcraft-textures/DarkCraft/area1/briefs/S6.md`, your own slice file `/home/user/darkcraft-textures/DarkCraft/area1/slices/S6.md`, and the files this instruction or your brief names (such as your own slice's earlier version). Do not open, list or search any other file under DarkCraft/ (no other briefs, no other slices, no PLAN.md, no rounds/ files except the ones named here). You know nothing about the other five slices beyond what your brief says, and you must not guess at them.

**Read first:** the bible, STYLES.md, CAST.md (the user's enemy and boss figures), your brief and your current slice file `/home/user/darkcraft-textures/DarkCraft/area1/slices/S6.md`.

**Your fixes** (apply every one, and nothing else beyond what each fix needs):

### F1.02 (judge 3, Q2 (Interesting paths and secrets), upheld)
- **Spot:** S6.Q02 (E3/D3, -93); S6.I02 row in sheet 11
- **Problem:** The hidden brake-catch landing S6.Q02 pays out S6.I02, a +10% thread talisman, after the last pin cushion, where thread can no longer be spent. The secret's reward is empty on arrival.
- **What the fix must achieve:** Change S6.I02's effect so the reward is worth having where it is found. Keep its identity as the Carrion Lord's fifth skull, carried up the bore by crows (S6.D07). You choose how.

### F1.11 (judge 13, Q1 (Enemy design and enemy placement), upheld)
- **Spot:** S6.ET01 in sheet 8
- **Problem:** Everywhere else in the area the Burrower's charge tell is 'scrapes 1.0 s'; 'rears' is the S4 mini-boss's tusk sweep. S6.ET01 gives the charge as 'rears 1.0 s, beads flash', so a tell the player has learned lies in the last slice.
- **What the fix must achieve:** Make S6.ET01's charge tell 'scrapes 1.0 s', the area's standard, in every sheet. You choose how.

### F1.12 (judge 13, Q2 (Enemy design and enemy placement), upheld)
- **Spot:** S6.E04 (C7) and S6.E01 (D7) in sheet 8
- **Problem:** After the area boss, S6 spends its Burrower placements re-running old lessons. S6.E04's 'one of three piles, only it has beads' repeats an ambush the player met one slice earlier, and S6.E01 re-teaches the bead tell.
- **What the fix must achieve:** Give S6.E04 and S6.E01 placements that test something new, built on S6's own twist, instead of repeating the bead-pile ambush or re-teaching the bead tell. You choose how.

### F1.13 (judge 16, Q1 (Item design and item placement), upheld)
- **Spot:** S6.I01 (B7) in sheet 11
- **Problem:** S6.I01, the Cordwood Maul, has the same heavy attack as a great club found one slice earlier: a 1.4 s slam that throws a cone of shards. The two great clubs are near-copies.
- **What the fix must achieve:** Give the Cordwood Maul a distinct heavy attack and role. The other club keeps the 1.4 s shard-cone slam. You choose how.


**Rules for fixing.**
- Change one focused set of things: exactly what these fixes need. Do not redesign parts nobody flagged.
- Update every sheet each change touches, so the map, elevation, cross-sections, route table, sightlines, materials, structures, hazards, enemy, boss, NPC, item, secrets, dressing, sketches, ports and metrics all still agree. If two sheets disagree, that is a fail before the judges even look.
- Re-check every hard rule in the bible after your changes. If a fix would break a hard rule, do not apply it. Record it in the change log as "not applied: breaks H#" with the reason.
- Add one entry per fix to "## 16. Change log": the fix ID, what changed and which sheets you touched (keep older entries).

**Format.** Follow "The slice file: exact format" in the bible to the letter: the 16 headings in order, one `map` block of the exact size the bible gives for your slice (reserved characters only, plus at most 6 lowercase extras defined in a legend), one `elev` block (one integer per grid square, the bible's size), one `ports` block and one `metrics` block with every key your brief requires. Use slice-prefixed IDs everywhere (`S6.R01`, `S6.E03`, `S6.I02`, ...) and use each ID the same way in every sheet. Keep the file at or under your H12 word cap outside fenced blocks: tables and short entries, numbers over adjectives, no repeated explanations. Under Sketches keep THREE ```prompt blocks (90-130 words each, plain visual words, no IDs), the storyboard of your slice: (1) the arrival, (2) the signature set piece, (3) the exit or climax, each exactly as planned. They are rendered with an image model before every judging round so the user can see the slice play out, so update them whenever a fix changes what they show. Cross-sections and sketches go in fenced blocks (any tag other than map, elev, ports or metrics, for example ```text).

**Check your own work.** When the file is written, run `cd /home/user/darkcraft-textures/DarkCraft/area1 && python3 tools/check.py --slice S6` and fix every FAIL in your file, then run it again, until it shows 0 FAIL. The checker also tests sheet agreement (IDs defined in their home sheet, squares that match across sheets, map characters with entries, route distances that add up). Then reread your file once to check that every sheet agrees with every other sheet: the map, elevation, cross-sections, route table, sightlines, materials, structures, hazards, enemies, bosses, NPC and pin cushion, items, secrets, dressing and sketches. Same IDs, squares, elevations and numbers everywhere.

When you are done, reply with one line: `S6 fixed: <fix ids applied> / <fix ids not applied>, check <N> FAIL`.


## Run rules (from the A1S lessons; these override anything above that conflicts)
- **Call budget (L01, L84):** at most 35 tool calls. If you get near it, save what you have, then stop and report what is unfinished.
- **Bounded output (L09, L29, L84):** no single tool output over about 8k tokens. Read long files in ranges of at most 300 lines (Read with offset and limit), use `grep -n` to find things, and pipe command output through `| head -40` or `| tail -40`.
- **No exploring (L11, L83):** read only the files named here, once each. Do not search the repo or reread a file you already have; edit in place.
- **Never ship a regression (L66):** if a change makes your slice worse or breaks a hard rule, revert it and record why. Leave the file no worse than you found it.
- **Model first (L85):** when fixing, change layout, geometry, scale and silhouette before any colour, material value or lighting note. A colour change never counts as a fix for a shape problem.
