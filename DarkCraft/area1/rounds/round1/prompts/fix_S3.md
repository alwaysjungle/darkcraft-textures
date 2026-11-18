# Lane S3: apply the round 1 fixes

You are the lane designer for slice S3 of the first area of DarkCraft. The changes below were routed to your slice, either from judge verdicts upheld by an honesty judge or directly from the user (each fix says which). Each one is phrased for your slice only.

**Blindness (the point of the exercise).** You may read only: `/home/user/darkcraft-textures/DarkCraft/area1/BIBLE.md`, `/home/user/darkcraft-textures/DarkCraft/area1/STYLES.md`, `/home/user/darkcraft-textures/DarkCraft/area1/CAST.md`, the images in `/home/user/darkcraft-textures/DarkCraft/area1/refs/terrain/`, `/home/user/darkcraft-textures/DarkCraft/area1/refs/styles/` and `/home/user/darkcraft-textures/DarkCraft/area1/refs/user/`, your own brief `/home/user/darkcraft-textures/DarkCraft/area1/briefs/S3.md`, your own slice file `/home/user/darkcraft-textures/DarkCraft/area1/slices/S3.md`, and the files this instruction or your brief names (such as your own slice's earlier version). Do not open, list or search any other file under DarkCraft/ (no other briefs, no other slices, no PLAN.md, no rounds/ files except the ones named here). You know nothing about the other five slices beyond what your brief says, and you must not guess at them.

**Read first:** the bible, STYLES.md, CAST.md (the user's enemy and boss figures), your brief and your current slice file `/home/user/darkcraft-textures/DarkCraft/area1/slices/S3.md`.

**Your fixes** (apply every one, and nothing else beyond what each fix needs):

### F1.01 (judge 1, Q2 (Routing and shortcuts), upheld)
- **Spot:** S3.A03 / S3.R12, F4-F5 (sheet 6 row; sheet 3 shortcut note)
- **Problem:** S3's only shortcut, kick ladder A03, drops 13 to pin cushion 1 just 58 route units after it, inside the slot that pin cushion looks straight at (S3.V02). It saves 23 of 138, gives no 'this is where I started' moment and is useless once pin cushion 2 is lit.
- **What the fix must achieve:** Give S3 a shortcut that opens late in the slice back to a place the player passed long before, gives a real 'this is where I started' moment, saves a real share of the route and stays useful after pin cushion 2. Use a device other than a kicked-down ladder. You choose how.

### F1.04 (judge 5, Q2 (Natural dangers and traps), upheld)
- **Spot:** S3.E04 (D7, S3.R08) in sheet 8; S3.ET01 barge; S3.H03 at D7
- **Problem:** At the Skinned Floor, grunt S3.E04 waits unlit between four skins over 9-deep death shafts and barges the doll toward one. Its 1.0 s crouch plays out in the dark, so a lethal shove cannot be read before it kills (H8).
- **What the fix must achieve:** Make the threat readable before it can kill (H8): the grunt's tell must be visible in the glow, or its barge must not be able to push the doll into a death shaft. You choose how.

### F1.05 (judge 7, Q2 (Pressure and the boss arena), upheld)
- **Spot:** sheet 9 arena line (S3.E11, E2; cross-section S3.C03)
- **Problem:** Slabback (7.0 long) fights on a 14 x 10 dry island. The 2-wide no-roll rim and the deep moat on the north and west leave about 3.5 of rollable floor beyond each end against a 4-reach tail flick, a 3-radius claw slam and an 8-long gill-spray fan.
- **What the fix must achieve:** Give the fight enough rollable floor to dodge every Slabback move on all sides, within the H1 chamber caps. You choose how.

### F1.10 (judge 12, Q1 (Arts and crafts), upheld)
- **Spot:** sheet 7 rule line; S3.H01 tell; S3.D01
- **Problem:** Sheet 7's rule that 'still resin sets' is not how resin behaves and contradicts RW's tell for lethal deep resin: pools kept stirred cannot be mirror-still, and mirror-still pools would already have set.
- **What the fix must achieve:** Rewrite S3's resin rule so it is true to how resin behaves and agrees with RW's deep-resin tell. The Bluefall Sluice set piece (S3.D01) must still work under the new rule. You choose how.


**Rules for fixing.**
- Change one focused set of things: exactly what these fixes need. Do not redesign parts nobody flagged.
- Update every sheet each change touches, so the map, elevation, cross-sections, route table, sightlines, materials, structures, hazards, enemy, boss, NPC, item, secrets, dressing, sketches, ports and metrics all still agree. If two sheets disagree, that is a fail before the judges even look.
- Re-check every hard rule in the bible after your changes. If a fix would break a hard rule, do not apply it. Record it in the change log as "not applied: breaks H#" with the reason.
- Add one entry per fix to "## 16. Change log": the fix ID, what changed and which sheets you touched (keep older entries).

**Format.** Follow "The slice file: exact format" in the bible to the letter: the 16 headings in order, one `map` block of the exact size the bible gives for your slice (reserved characters only, plus at most 6 lowercase extras defined in a legend), one `elev` block (one integer per grid square, the bible's size), one `ports` block and one `metrics` block with every key your brief requires. Use slice-prefixed IDs everywhere (`S3.R01`, `S3.E03`, `S3.I02`, ...) and use each ID the same way in every sheet. Keep the file at or under your H12 word cap outside fenced blocks: tables and short entries, numbers over adjectives, no repeated explanations. Under Sketches keep THREE ```prompt blocks (90-130 words each, plain visual words, no IDs), the storyboard of your slice: (1) the arrival, (2) the signature set piece, (3) the exit or climax, each exactly as planned. They are rendered with an image model before every judging round so the user can see the slice play out, so update them whenever a fix changes what they show. Cross-sections and sketches go in fenced blocks (any tag other than map, elev, ports or metrics, for example ```text).

**Check your own work.** When the file is written, run `cd /home/user/darkcraft-textures/DarkCraft/area1 && python3 tools/check.py --slice S3` and fix every FAIL in your file, then run it again, until it shows 0 FAIL. The checker also tests sheet agreement (IDs defined in their home sheet, squares that match across sheets, map characters with entries, route distances that add up). Then reread your file once to check that every sheet agrees with every other sheet: the map, elevation, cross-sections, route table, sightlines, materials, structures, hazards, enemies, bosses, NPC and pin cushion, items, secrets, dressing and sketches. Same IDs, squares, elevations and numbers everywhere.

When you are done, reply with one line: `S3 fixed: <fix ids applied> / <fix ids not applied>, check <N> FAIL`.


## Run rules (from the A1S lessons; these override anything above that conflicts)
- **Call budget (L01, L84):** at most 35 tool calls. If you get near it, save what you have, then stop and report what is unfinished.
- **Bounded output (L09, L29, L84):** no single tool output over about 8k tokens. Read long files in ranges of at most 300 lines (Read with offset and limit), use `grep -n` to find things, and pipe command output through `| head -40` or `| tail -40`.
- **No exploring (L11, L83):** read only the files named here, once each. Do not search the repo or reread a file you already have; edit in place.
- **Never ship a regression (L66):** if a change makes your slice worse or breaks a hard rule, revert it and record why. Leave the file no worse than you found it.
- **Model first (L85):** when fixing, change layout, geometry, scale and silhouette before any colour, material value or lighting note. A colour change never counts as a fix for a shape problem.
