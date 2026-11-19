# Lane S2: apply the round 2 fixes

You are the lane designer for slice S2 of the first area of DarkCraft. The changes below were routed to your slice, either from judge verdicts upheld by an honesty judge or directly from the user (each fix says which). Each one is phrased for your slice only.

**Blindness (the point of the exercise).** You may read only: `/home/user/darkcraft-textures/DarkCraft/area1/BIBLE.md`, `/home/user/darkcraft-textures/DarkCraft/area1/STYLES.md`, `/home/user/darkcraft-textures/DarkCraft/area1/CAST.md`, the images in `/home/user/darkcraft-textures/DarkCraft/area1/refs/terrain/`, `/home/user/darkcraft-textures/DarkCraft/area1/refs/styles/` and `/home/user/darkcraft-textures/DarkCraft/area1/refs/user/`, your own brief `/home/user/darkcraft-textures/DarkCraft/area1/briefs/S2.md`, your own slice file `/home/user/darkcraft-textures/DarkCraft/area1/slices/S2.md`, and the files this instruction or your brief names (such as your own slice's earlier version). Do not open, list or search any other file under DarkCraft/ (no other briefs, no other slices, no PLAN.md, no rounds/ files except the ones named here). You know nothing about the other five slices beyond what your brief says, and you must not guess at them.

**Read first:** the bible, STYLES.md, CAST.md (the user's enemy and boss figures), your brief and your current slice file `/home/user/darkcraft-textures/DarkCraft/area1/slices/S2.md`.

**Your fixes** (apply every one, and nothing else beyond what each fix needs):

### F2.01 (judge 4, Q1 (Landmarks and navigation), upheld)
- **Spot:** S2.A01 ribs and knuckles (S2.M01) along S2.R17-S2.R25, E4-H4, and S2.R01-S2.R09
- **Problem and what the fix must achieve:** S2's landmark, the Buried Spine and Shroud (S2.A01/S2.A02, C4), has no warren-wide direction cue: from S2.R17 to S2.R25 (E4-H4), and before the S2.R10 glimpse, nothing in the land points back to the hall. Fix it with shape first (for example the roof's vertebral knuckles and ribs angled toward C4), not with a glow note.

### F2.02 (judge 9, Q2 (Architecture and support), upheld)
- **Spot:** S2.A02 and S2.C01, Spine Hall C4 (cable path, spine S2.A01, knot shelf S2.A03)
- **Problem and what the fix must achieve:** The Shroud cannot stand: it is hinged on the north lip and leans 7 degrees south over the Marrow Pit, but its only restraint is two 0.3 cables running south over the spine (2 in from the south lip) to the knot, on the same side as the lean. The restraint must run behind the hinge (north, over a rib or knuckle) and still let the cut knot topple it south.

### F2.03 (judge 10, Q1 (Readability and boss runback), downgraded)
- **Spot:** S2.E06, D6, S2.R09 (S2.ET03, S2.C02)
- **Problem and what the fix must achieve:** S2.E06's tell cannot be read: its only tell is a dark unlit patch 2 wide, set under web inside S2's darkest stretch (the 14-unit dark gap S2.R09-S2.R10), where there is no lit web for the patch to stand out against. Move or reshape the placement first (for example at the rim of a glow pool or the S2.R10 violet spill) so the patch or its heave reads; route it to the same S2 fix agent as judge 13 Q2. Apply it together with F2.06; both concern S2.E06.

### F2.06 (judge 13, Q2 (Enemy design and enemy placement), upheld)
- **Spot:** S2.E06, D6, S2.R09 (teach placement before D6, for example near the S2.H02 teach bowl at E7)
- **Problem and what the fix must achieve:** The area's first Sap-Mite, S2.E06, is a twist with no teach before it: it lies under web in S2's darkest stretch with only a dark unlit patch as a tell, no Sap-Mite appears in S1, and the reading test S2.E13 comes 240 units later. Add a lit teaching meeting before D6 and keep S2.E06 as the later twist (coordinate with the judge 10 Q1 fix). Apply it together with F2.03.

### F2.08 (judge 16, Q2 (Item design and item placement), upheld)
- **Spot:** S2.I05, G7 (with S1.I04, H7, and a pin-cost rule in sheet 11)
- **Problem and what the fix must achieve:** The +3 cap is reachable at S2.R05: S1.I04 (one pin) and S2.I05 (two pins) give three pins with no stated cost per level, so the seven later pins and the Lord's trident (base equal to +3) add nothing to the main weapon, and the S3-S5 bosses' +1/+2 tuning is undercut. Fairness note: the S3-S5 bosses are tuned to a weapon at +1 or +2, so the fix must keep that tuning true. Change only S2.

### Repairs (not design fixes: undo of unflagged trims and an H10 disagreement, both named by the round 2 fairness audit)
- **R2.01, restore meaning cut by earlier trims:** the twist line must again say "Walking on web is silent" (it now reads "Walking is silent"); S2.H03 regains "its patch dark, not ringed" (or the same tell in other words); the twist regains "The player always sees what they woke." (or the same guarantee in other words).
- **R2.02, C4 elevation (H10):** the `elev` block gives C4 -559, which matches no surface in C4 (the ledges are -560, the knot shelf -558). Make the `elev` value, the route table and the cross-sections agree on one real surface.


**Rules for fixing.**
- Change one focused set of things: exactly what these fixes need. Do not redesign parts nobody flagged.
- Update every sheet each change touches, so the map, elevation, cross-sections, route table, sightlines, materials, structures, hazards, enemy, boss, NPC, item, secrets, dressing, sketches, ports and metrics all still agree. If two sheets disagree, that is a fail before the judges even look.
- Re-check every hard rule in the bible after your changes. If a fix would break a hard rule, do not apply it. Record it in the change log as "not applied: breaks H#" with the reason.
- Add one entry per fix to "## 16. Change log": the fix ID, what changed and which sheets you touched (keep older entries).
- **Trims (coordinator rule from round 2, after three fix agents cut unflagged text without listing it):** if the word cap (H12) forces you to cut wording nobody flagged, never cut a tell, a readability or fairness line, a number, or what a line means, and list every cut in your change log as `trimmed: <what>`.

**Format.** Follow "The slice file: exact format" in the bible to the letter: the 16 headings in order, one `map` block of the exact size the bible gives for your slice (reserved characters only, plus at most 6 lowercase extras defined in a legend), one `elev` block (one integer per grid square, the bible's size), one `ports` block and one `metrics` block with every key your brief requires. Use slice-prefixed IDs everywhere (`S2.R01`, `S2.E03`, `S2.I02`, ...) and use each ID the same way in every sheet. Keep the file at or under your H12 word cap outside fenced blocks: tables and short entries, numbers over adjectives, no repeated explanations. Under Sketches keep THREE ```prompt blocks (90-130 words each, plain visual words, no IDs), the storyboard of your slice: (1) the arrival, (2) the signature set piece, (3) the exit or climax, each exactly as planned. They are rendered with an image model before every judging round so the user can see the slice play out, so update them whenever a fix changes what they show. Cross-sections and sketches go in fenced blocks (any tag other than map, elev, ports or metrics, for example ```text).

**Check your own work.** When the file is written, run `cd /home/user/darkcraft-textures/DarkCraft/area1 && python3 tools/check.py --slice S2` and fix every FAIL in your file, then run it again, until it shows 0 FAIL. The checker also tests sheet agreement (IDs defined in their home sheet, squares that match across sheets, map characters with entries, route distances that add up). Then reread your file once to check that every sheet agrees with every other sheet: the map, elevation, cross-sections, route table, sightlines, materials, structures, hazards, enemies, bosses, NPC and pin cushion, items, secrets, dressing and sketches. Same IDs, squares, elevations and numbers everywhere.

When you are done, reply with one line: `S2 fixed: <fix ids applied> / <fix ids not applied>, check <N> FAIL`.


## Run rules (from the A1S lessons; these override anything above that conflicts)
- **Call budget (L01, L84):** at most 70 tool calls. If you get near it, save what you have, then stop and report what is unfinished.
- **Bounded output (L09, L29, L84):** no single tool output over about 8k tokens. Read long files in ranges of at most 300 lines (Read with offset and limit), use `grep -n` to find things, and pipe command output through `| head -40` or `| tail -40`.
- **No exploring (L11, L83):** read only the files named here, once each. Do not search the repo or reread a file you already have; edit in place. The one exception: builders must finish with one full sequential reread of their own slice file for sheet agreement (the doubled budget covers it), and must not skip it.
- **Never ship a regression (L66):** if a change makes your slice worse or breaks a hard rule, revert it and record why. Leave the file no worse than you found it.
- **Model first (L85):** when fixing, change layout, geometry, scale and silhouette before any colour, material value or lighting note. A colour change never counts as a fix for a shape problem.
