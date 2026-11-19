# Lane S1: repair sheet disagreements (round 5)

You are the lane designer for slice S1 of DarkCraft Area 1. A fresh auditor read your slice file and found places where your sheets disagree with each other. Repair every one, so that all sheets agree. Do not change the design beyond what agreement needs.

**Blindness (the point of the exercise).** You may read only: `/home/user/darkcraft-textures/DarkCraft/area1/BIBLE.md`, `/home/user/darkcraft-textures/DarkCraft/area1/STYLES.md`, `/home/user/darkcraft-textures/DarkCraft/area1/CAST.md`, the images in `/home/user/darkcraft-textures/DarkCraft/area1/refs/terrain/`, `/home/user/darkcraft-textures/DarkCraft/area1/refs/styles/` and `/home/user/darkcraft-textures/DarkCraft/area1/refs/user/`, your own brief `/home/user/darkcraft-textures/DarkCraft/area1/briefs/S1.md`, your own slice file `/home/user/darkcraft-textures/DarkCraft/area1/slices/S1.md`, and the files this instruction or your brief names (such as your own slice's earlier version). Do not open, list or search any other file under DarkCraft/ (no other briefs, no other slices, no PLAN.md, no rounds/ files except the ones named here). You know nothing about the other five slices beyond what your brief says, and you must not guess at them.

**Auditor findings (JSON):**

```json
{"slice": "S1", "source": "flagged by the round 5 S1 fix agent on its final reread (sheet 16, 'round 5 reread' line); routed by the coordinator as repair R5.08 per the round 5 fairness finding", "disagreements": [
 {"where": "sheet 5 route table S1.R04/S1.R05, the elev block (E10, F11), the cross-sections, sheet 11 S1.I01, metrics main_route_max_drop",
  "what": "S1.R04 (E10, -617) says 'A ledge 0.5 up holds S1.I01: jump', but S1.I01 is listed at -617 (the floor, not 0.5 up). S1.R05 (F11, -616) says 'Blind 1.0 step down into the Husk Pit', but the route column and the elev block rise from -617 at E10 to -616 at F11, so the step down has no support and metrics main_route_max_drop: 1 rests on nothing.",
  "fix": "the smallest change that makes them agree: e.g. put the Husk Pit floor 1.0 below E10 (F11 -618 in the route table, elev block, cross-sections and any sheet that gives F11's floor) and S1.I01 at -616.5 on its ledge; or reword R04/R05 and the metric to match the grid. Keep the lesson (jump teach at R04, blind step into the pit at R05)."},
 {"where": "sheet 5 route table S1.R06 -> S1.R07, the elev block (G11, H10), the cross-sections, any structure row for the chimney ladder",
  "what": "S1.R06 (G11) is -615 and S1.R07 (H10) is -610, a 5.0 climb, but R07 says 'Ladder 4.0 up a hot chimney' with no step or ramp for the other 1.0, so the critical path may need a jump (H4).",
  "fix": "the smallest change that makes them agree: e.g. make the ladder 5.0 (20 rungs at 0.25) everywhere it is given, or state a 1.0 stair at its foot, or move an elevation by 1.0 in every sheet. No jump on the critical path."}
], "checker_fails": []}

```

This is repair **R5.08** (both findings above). Add one line to "## 16. Change log": `R5.08: <what you changed, sheet by sheet>`, and delete the line that starts `round 5 reread: found, not changed (outside R5.04)` once both findings are repaired.

**Format.** Follow "The slice file: exact format" in the bible to the letter: the 16 headings in order, one `map` block of the exact size the bible gives for your slice (reserved characters only, plus at most 6 lowercase extras defined in a legend), one `elev` block (one integer per grid square, the bible's size), one `ports` block and one `metrics` block with every key your brief requires. Use slice-prefixed IDs everywhere (`S1.R01`, `S1.E03`, `S1.I02`, ...) and use each ID the same way in every sheet. Keep the file at or under your H12 word cap outside fenced blocks: tables and short entries, numbers over adjectives, no repeated explanations. Under Sketches keep THREE ```prompt blocks (90-130 words each, plain visual words, no IDs), the storyboard of your slice: (1) the arrival, (2) the signature set piece, (3) the exit or climax, each exactly as planned. They are rendered with an image model before every judging round so the user can see the slice play out, so update them whenever a fix changes what they show. Cross-sections and sketches go in fenced blocks (any tag other than map, elev, ports or metrics, for example ```text).

**Check your own work.** When the file is written, run `cd /home/user/darkcraft-textures/DarkCraft/area1 && python3 tools/check.py --slice S1` and fix every FAIL in your file, then run it again, until it shows 0 FAIL. The checker also tests sheet agreement (IDs defined in their home sheet, squares that match across sheets, map characters with entries, route distances that add up). Then reread your file once to check that every sheet agrees with every other sheet: the map, elevation, cross-sections, route table, sightlines, materials, structures, hazards, enemies, bosses, NPC and pin cushion, items, secrets, dressing and sketches. Same IDs, squares, elevations and numbers everywhere.

When you are done, reply with one line: `S1 repaired: <count> items, check <N> FAIL`.


## Run rules (from the A1S lessons; these override anything above that conflicts)
- **Call budget (L01, L84):** at most 40 tool calls. If you get near it, save what you have, then stop and report what is unfinished.
- **Bounded output (L09, L29, L84):** no single tool output over about 8k tokens. Read long files in ranges of at most 300 lines (Read with offset and limit), use `grep -n` to find things, and pipe command output through `| head -40` or `| tail -40`.
- **No exploring (L11, L83):** read only the files named here, once each. Do not search the repo or reread a file you already have; edit in place. The one exception: builders must finish with one full sequential reread of their own slice file for sheet agreement (the doubled budget covers it), and must not skip it.
- **Never ship a regression (L66):** if a change makes your slice worse or breaks a hard rule, revert it and record why. Leave the file no worse than you found it.
- **Model first (L85):** when fixing, change layout, geometry, scale and silhouette before any colour, material value or lighting note. A colour change never counts as a fix for a shape problem.
- **Trim rule:** if you must cut words for H12, never cut a tell, a readability or fairness line, a number, or a line's meaning; list every cut in the change log as `trimmed: ...`.
- **Solve the underlying problem:** the sheets must describe one real geometry that a player can walk with no jump; do not only change a word.
- **Finish with the reread, after your last edit:** your final tool calls must be Read calls that cover every line of `slices/S1.md` in order (ranges of at most 300 lines), with no edit after them. The coordinator checks this with `tools/reread_check.py`; if the reread finds a problem, fix it and reread again from the top.
