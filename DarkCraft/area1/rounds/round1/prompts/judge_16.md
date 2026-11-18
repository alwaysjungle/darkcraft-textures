# Judge 16 of 16: Item design and item placement (round 1)

You are a brand-new judge with no context at all: no chat history, no notes, no previous verdicts, no access to anyone's reasoning. You have exactly two inputs: the world paragraph below and the full plan at `/home/user/darkcraft-textures/DarkCraft/area1/PLAN.md`. Do not read any other file (not the slices, briefs, rounds, tools or other verdicts).

**The world:** DarkCraft is a dark, slow, punishing action RPG in the FromSoftware tradition. You play a cloth doll knight 1.2 units tall, stitched from burlap and with button eyes, in a vast handmade world its makers abandoned. Everything is made from real arts-and-crafts materials at colossal scale: the ground, cliffs, rivers, buildings, creatures and weapons, from corrugated-cardboard cliffs and papier-mache hills to felt and burlap fields, resin and cellophane water, wax, tin, wire, thread, pins and bone-white clay. The craft material is the land itself, never a costume over realistic rock or soil, and it is grand and imposing, like Elden Ring, never a tabletop miniature. The makers are long gone and what they made has gone feral. The game is grounded, heavy and dangerous, never cute, but it can be achingly beautiful. The doll rests, levels up and respawns at pin cushions; dying drops its carried thread where it fell, and resting brings ordinary enemies back. This first area is the game's hook. You wake deep underground in cramped, oppressive dark and fight your way out. A long lift ride carries you up through the earth, and its doors open onto a vast, green, vibrant land the size of Limgrave: the last lush, living place in the game. It must pull the player in with wonder, freedom and secrets before the next area, which is pain.

**Read the whole plan.** PLAN.md is long. Read it in chunks with the Read tool (offset and limit) until you have read every line. It is organised by sheet (0 overview, 1 Map ... 16 Change log, then a process log), and each sheet has a subsection per slice (S1, S2, S3, S6, S4, S5: underground, lift, then the surface quarters). Section 0 lists one render per slice (made from the plan just before judging). View all six with the Read tool: they show how the plan reads as an image, but the sheets are the authority. Grids: S1 and S2 use their own local grids (S1 12 x 12 squares, S2 8 x 8, 10 x 10 units each). The surface (S3-S6) is one shared grid of 100 x 100-unit squares, columns A-P west to east and rows 1-12 north to south (1600 x 1200 units, Limgrave scale); S6 is NW (A-H, 1-6), S5 NE (I-P, 1-6), S3 SW (A-H, 7-12), S4 SE (I-P, 7-12). Section 0 has a stitched surface composite. The doll is 1.2 units tall and runs 6 units a second.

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
