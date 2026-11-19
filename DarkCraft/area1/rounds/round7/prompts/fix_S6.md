# Lane S6: apply the round 7 fixes

You are the lane designer for slice S6 of the first area of DarkCraft. The changes below were routed to your slice, either from judge verdicts upheld by an honesty judge or directly from the user (each fix says which). Each one is phrased for your slice only.

**Blindness (the point of the exercise).** You may read only: `/home/user/darkcraft-textures/DarkCraft/area1/BIBLE.md`, `/home/user/darkcraft-textures/DarkCraft/area1/STYLES.md`, `/home/user/darkcraft-textures/DarkCraft/area1/CAST.md`, the images in `/home/user/darkcraft-textures/DarkCraft/area1/refs/terrain/`, `/home/user/darkcraft-textures/DarkCraft/area1/refs/styles/` and `/home/user/darkcraft-textures/DarkCraft/area1/refs/user/`, your own brief `/home/user/darkcraft-textures/DarkCraft/area1/briefs/S6.md`, your own slice file `/home/user/darkcraft-textures/DarkCraft/area1/slices/S6.md`, and the files this instruction or your brief names (such as your own slice's earlier version). Do not open, list or search any other file under DarkCraft/ (no other briefs, no other slices, no PLAN.md, no rounds/ files except the ones named here). You know nothing about the other five slices beyond what your brief says, and you must not guess at them.

**Read first:** the bible, your brief and your current slice file `/home/user/darkcraft-textures/DarkCraft/area1/slices/S6.md`. Read STYLES.md only if a fix changes how something looks, and CAST.md (the user's enemy and boss figures) only if a fix changes an enemy or boss (lean brief, lessons L11/L83). Each fix lists the line numbers of its spots: start there, and do not search the repo.

**Your fixes** (apply every one, and nothing else beyond what each fix needs):

### F7.01 (judge 3, Q2 (Interesting paths and secrets), upheld)
- **Spot:** S6.Q02 (line 225), S6.I02 (line 217), the twist paragraph (line 185), S6.H03 and S6.H04 (lines 182-183), S6.A01 (line 169), S6.C04 niche section (lines 106-109), S6.C02 ride rows (lines 62-73), S6.R07 and S6.R11 (lines 127, 131); change log entries for S6.I02 (lines 284-295).
- **Problem and what the fix must achieve:** The brake-catch secret S6.Q02 pays S6.I02, a talisman whose only effect cancels ride debris that cannot kill, in the last ~35 s before the demo ends, at a cost of 5% max health. The hidden path has no real reward. **This is the fourth round on this reward** (thread, shard damage, crow's sight, crow's catch all failed for one reason: after the boss, S6 has nothing left to spend or survive). So **change what the secret pays; do not reword the effect again.** The pay must be something the player uses or sees before the demo ends at S6.R11, for example:
  - a key or lore item that opens something at the top (the winding room S6.A02 or the door line), giving an extra view, room or story beat on the way out;
  - or a reward that carries weight in the demo (thread with a use, a Steel Pin with a use).
- **Pass test (the judge's words):** "A niche reward that carries weight in the demo (thread, a Steel Pin, a lore key), or a place after -93 where the skull's parry prevents real harm."
- **Must hold:** the ride stays non-lethal and its route safe (route safety outranks everything); the brake-catch stop and its niche stay; every sheet that names S6.I02 or S6.Q02 agrees (route table, items, secrets, sections, dressing, metrics). If S6.I02 changes, give it a name and a description that fit the new pay.
- **Word cap:** S6 is at 2,615 of 2,750 words.


**Rules for fixing.**
- Change one focused set of things: exactly what these fixes need. Do not redesign parts nobody flagged.
- **Finish with the reread, after your last edit** (coordinator rule from round 5, checked by `tools/reread_check.py` on your transcript): your final tool calls before you reply must be one full sequential reread of your slice file, line 1 to the end. If that reread makes you edit anything, reread the whole file again. An edit after the reread voids the round.
- **Solve the underlying problem, not only its wording** (coordinator rule from round 3: two round-1 fixes met the letter of the problem and were judged RED again). The next judge checks whether the problem itself is gone.
- Update every sheet each change touches, so the map, elevation, cross-sections, route table, sightlines, materials, structures, hazards, enemy, boss, NPC, item, secrets, dressing, sketches, ports and metrics all still agree. If two sheets disagree, that is a fail before the judges even look.
- Re-check every hard rule in the bible after your changes. If a fix would break a hard rule, do not apply it. Record it in the change log as "not applied: breaks H#" with the reason.
- Add one entry per fix to "## 16. Change log": the fix ID, what changed and which sheets you touched (keep older entries).
- **Trims (coordinator rule from round 2, after three fix agents cut unflagged text without listing it):** if the word cap (H12) forces you to cut wording nobody flagged, never cut a tell, a readability or fairness line, a number, or what a line means, and list every cut in your change log as `trimmed: <what>`.

**Format.** Follow "The slice file: exact format" in the bible to the letter: the 16 headings in order, one `map` block of the exact size the bible gives for your slice (reserved characters only, plus at most 6 lowercase extras defined in a legend), one `elev` block (one integer per grid square, the bible's size), one `ports` block and one `metrics` block with every key your brief requires. Use slice-prefixed IDs everywhere (`S6.R01`, `S6.E03`, `S6.I02`, ...) and use each ID the same way in every sheet. Keep the file at or under your H12 word cap outside fenced blocks: tables and short entries, numbers over adjectives, no repeated explanations. Under Sketches keep THREE ```prompt blocks (90-130 words each, plain visual words, no IDs), the storyboard of your slice: (1) the arrival, (2) the signature set piece, (3) the exit or climax, each exactly as planned. They are rendered with an image model before every judging round so the user can see the slice play out, so update them whenever a fix changes what they show. Cross-sections and sketches go in fenced blocks (any tag other than map, elev, ports or metrics, for example ```text).

**Check your own work.** When the file is written, run `cd /home/user/darkcraft-textures/DarkCraft/area1 && python3 tools/check.py --slice S6` and fix every FAIL in your file, then run it again, until it shows 0 FAIL. The checker also tests sheet agreement (IDs defined in their home sheet, squares that match across sheets, map characters with entries, route distances that add up). Then reread your file once to check that every sheet agrees with every other sheet: the map, elevation, cross-sections, route table, sightlines, materials, structures, hazards, enemies, bosses, NPC and pin cushion, items, secrets, dressing and sketches. Same IDs, squares, elevations and numbers everywhere.

When you are done, reply with one line: `S6 fixed: <fix ids applied> / <fix ids not applied>, check <N> FAIL`.


## Run rules (from the A1S lessons; these override anything above that conflicts)
- **Call budget (L01, L84):** at most 70 tool calls. If you get near it, save what you have, then stop and report what is unfinished.
- **Bounded output (L09, L29, L84):** no single tool output over about 8k tokens. Read long files in ranges of at most 300 lines (Read with offset and limit), use `grep -n` to find things, and pipe command output through `| head -40` or `| tail -40`.
- **No exploring (L11, L83):** read only the files named here, once each. Do not search the repo or reread a file you already have; edit in place. The one exception: builders must finish with one full sequential reread of their own slice file for sheet agreement (the doubled budget covers it), and must not skip it.
- **Never ship a regression (L66):** if a change makes your slice worse or breaks a hard rule, revert it and record why. Leave the file no worse than you found it.
- **Model first (L85):** when fixing, change layout, geometry, scale and silhouette before any colour, material value or lighting note. A colour change never counts as a fix for a shape problem.
