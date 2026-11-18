# Judge 16 of 16: Item design and item placement (round 1)

You are a brand-new judge with no context at all: no chat history, no notes, no previous verdicts, no access to anyone's reasoning. You have exactly two inputs: the world paragraph below and the full plan at `/home/user/darkcraft-textures/DarkCraft/area1/PLAN.md`. Do not read any other file (not the slices, briefs, rounds, tools or other verdicts).

**The world:** DarkCraft is a dark, slow, punishing action RPG in the FromSoftware tradition. You play a cloth doll knight 1.2 units tall, stitched from burlap and with button eyes, who wakes in a vast handmade world its makers abandoned. Everything here is made from real arts-and-crafts materials at full scale: the ground, the cliffs, the rivers, the buildings, the creatures and the weapons. That means corrugated-cardboard cliffs, papier-mache hills, felt and burlap fields, resin and cellophane water, wax, tin, wire, thread, pins and bone-white clay. The craft material is the land itself, never a costume over realistic rock or soil. The makers are long gone. What they made has gone feral, rotted and hungry, and the light is low, cold and lonely. The game is grounded, heavy and dangerous, and never cute. The doll rests, levels up and respawns at pin cushions, the only safe places in an area. When you die, your carried thread drops where you fell and you go back to the last pin cushion you touched. Resting there brings every ordinary enemy back. This plan covers the first area, the player's first hour. It must teach through its layout, loop back on itself through shortcuts, and end in a boss fight that is fair, readable and earned.

**Read the whole plan.** PLAN.md is long. Read it in chunks with the Read tool (offset and limit) until you have read every line. It is organised by sheet (0 overview, 1 Map ... 16 Change log, then a process log), and each sheet has a subsection per slice (S1, S2, S3, S6, S5, S4 in route order). Section 0 lists one render per slice (made from the plan just before judging). View all six with the Read tool: they show how the plan reads as an image, but the sheets are the authority. Grid squares are like K12 (columns A-X west to east, rows 1-16 north to south, 10 x 10 units each). The doll is 1.2 units tall.

**You check exactly two things, and nothing else:**
- **Q1.** Does every item feel like it belongs in a FromSoft game while being clearly made from arts and crafts, with distinct weapon movesets, real armor trade-offs and descriptions that hint at the story?
- **Q2.** Is each item placed where finding it feels like a reward for exploring or risk, with the power level right for a starting area?

**How to judge.**
- For each of the two, give GREEN or RED.
- RED: name the single worst problem and point to the exact spot (map grid square, sheet and entry ID, station, sheet entry or sketch).
- GREEN: give a reason you can point to in the plan (exact spots and what they do). "Looks good" is never GREEN. A GREEN needs a specific reason that holds up.
- Never soften to pass. If you are unsure, it is not GREEN.
- Anything that can only be judged in 3D or by playing (exact light, real feel, combat timing, true boss difficulty, real item balance) goes in `unverified_for_3d`. It is never passed and never failed on.
- Judge the area as a whole. A problem anywhere in the area counts, but stay inside your two questions.

**Write JSON** to `/home/user/darkcraft-textures/DarkCraft/area1/rounds/round1/judge_16.json`:
```json
{"judge": 16, "category": "Item design and item placement", "round": 1,
 "verdicts": [
  {"q": 1, "verdict": "GREEN or RED", "worst_problem": "RED: the single worst problem; GREEN: null", "reason": "why this verdict", "spot": "exact grid square / sheet entry ID / station / sketch", "evidence": "what the plan actually says there (quote or cite IDs)", "would_change_my_mind": "what evidence would flip this verdict"},
  {"q": 2, "verdict": "...", "worst_problem": "...", "reason": "...", "spot": "...", "evidence": "...", "would_change_my_mind": "..."}
 ],
 "unverified_for_3d": ["..."]}
```
Reply with one line: `J16: Q1 <GREEN/RED>, Q2 <GREEN/RED>`.


## Run rules (from the A1S lessons; these override anything above that conflicts)
- **Call budget (L01, L84):** at most 25 tool calls. If you get near it, save what you have, then stop and report what is unfinished.
- **Bounded output (L09, L29, L84):** no single tool output over about 8k tokens. Read long files in ranges of at most 300 lines (Read with offset and limit), use `grep -n` to find things, and pipe command output through `| head -40` or `| tail -40`.
- **No exploring (L11, L83):** read only the files named here, once each. Do not search the repo or reread a file you already have; edit in place.
- **Never ship a regression (L66):** if a change makes your slice worse or breaks a hard rule, revert it and record why. Leave the file no worse than you found it.
- **Model first (L85):** when fixing, change layout, geometry, scale and silhouette before any colour, material value or lighting note. A colour change never counts as a fix for a shape problem.
