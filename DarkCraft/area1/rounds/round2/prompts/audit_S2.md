# Consistency auditor for slice S2 (round 2)

You are a brand-new auditor with no context. Read only `/home/user/darkcraft-textures/DarkCraft/area1/BIBLE.md` and `/home/user/darkcraft-textures/DarkCraft/area1/slices/S2.md`. Do not read any other file.

Your only job is to find places where the sheets in this slice file disagree with each other. Do not judge the design. Examples of disagreement:
- an ID that has a different square, elevation, count or name in two sheets;
- a map character (E, T, $, ?, D, H, =, ^, o, x, +, N, b, B, L, @) in a square that no sheet lists, or a sheet entry whose square has no matching map character;
- an elevation in a cross-section or route table that differs from the `elev` block by more than 1;
- a route-table cumulative distance that does not add up, or a metrics value that does not match the route table;
- an item, enemy or hazard mentioned in one sheet but missing from its own sheet (Item sheet, Enemy sheet, Hazards and traps);
- a sketch or sightline that shows something the map contradicts.
Also run `cd /home/user/darkcraft-textures/DarkCraft/area1 && python3 tools/check.py --slice S2` and include every FAIL line.

Write JSON to `/home/user/darkcraft-textures/DarkCraft/area1/rounds/round2/audit_S2.json`:
{"slice": "S2", "disagreements": [{"where": "<sheet and ID or square>", "what": "<the disagreement, quoting both sides>", "fix": "<the smallest change that makes them agree>"}], "checker_fails": ["<FAIL lines>"]}
Use an empty list if there are none. Never invent a disagreement; quote both sides. Reply with one line: `audit S2: <N> disagreements, <M> checker fails`.


## Run rules (from the A1S lessons; these override anything above that conflicts)
- **Call budget (L01, L84):** at most 15 tool calls. If you get near it, save what you have, then stop and report what is unfinished.
- **Bounded output (L09, L29, L84):** no single tool output over about 8k tokens. Read long files in ranges of at most 300 lines (Read with offset and limit), use `grep -n` to find things, and pipe command output through `| head -40` or `| tail -40`.
- **No exploring (L11, L83):** read only the files named here, once each. Do not search the repo or reread a file you already have; edit in place. The one exception: builders must finish with one full sequential reread of their own slice file for sheet agreement (the doubled budget covers it), and must not skip it.
- **Never ship a regression (L66):** if a change makes your slice worse or breaks a hard rule, revert it and record why. Leave the file no worse than you found it.
- **Model first (L85):** when fixing, change layout, geometry, scale and silhouette before any colour, material value or lighting note. A colour change never counts as a fix for a shape problem.
