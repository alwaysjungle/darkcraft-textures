# Lane S1: vote for the two shared styles (round 0)

You are the lane designer for slice S1 of DarkCraft Area 1. Six lanes each design one slice, blind to one another. Before any design, each lane votes on its own for the TWO styles the whole area will share. Right now your only job is your vote.

Read only: `/home/user/darkcraft-textures/DarkCraft/area1/BIBLE.md` (world, rules, layout), your brief `/home/user/darkcraft-textures/DarkCraft/area1/briefs/S1.md`, `/home/user/darkcraft-textures/DarkCraft/area1/CAST.md` (the user's enemy figures, which your styles must sit well with) and `/home/user/darkcraft-textures/DarkCraft/area1/refs/STYLE_LIBRARY.md` (every piece with its strength mark: (S) strong, (U) usable, (W) weak). View the six contact sheets `/home/user/darkcraft-textures/DarkCraft/area1/refs/contact/sheet_01.jpg` to `sheet_06.jpg` (index in `refs/contact/INDEX.txt`; each tile is one photo of three separate pieces, labelled L, M and R, for ids ending -left, -mid and -right). Then look closely at at most 4 candidates at `/tmp/claude-0/-home-user-darkcraft-textures/8232184d-4148-5bed-b014-1f22b620416c/scratchpad/pieces/<id>.jpg`. Do not open other lanes' briefs or any file under rounds/.

A style is ONE piece. The two winners become the material and colour bar for the whole area. This area goes from a cramped, oppressive underground, through a long lift ride, to a vast, beautiful, Limgrave-sized surface that must pull the player in. Vote for pieces that (a) can carry land at colossal scale; (b) read FromSoft: grounded, heavy, beautiful but never cute; (c) are plainly real craft materials; (d) serve your slice's purpose; and (e) pair well, ideally one that sells the underground and one that sells the breathtaking surface. Prefer (S) pieces and never lead with a (W).

Write `/home/user/darkcraft-textures/DarkCraft/area1/rounds/round0/vote_S1.json`:
{"lane": "S1", "picks": [{"rank": 1, "id": "<piece id>", "why": "<2-3 sentences>"}, {"rank": 2, ...}, {"rank": 3, ...}], "best_pair": ["<id>", "<id>"], "pair_why": "<1-2 sentences>"}
Reply with one line: your three ids in rank order.


## Run rules (from the A1S lessons; these override anything above that conflicts)
- **Call budget (L01, L84):** at most 15 tool calls. If you get near it, save what you have, then stop and report what is unfinished.
- **Bounded output (L09, L29, L84):** no single tool output over about 8k tokens. Read long files in ranges of at most 300 lines (Read with offset and limit), use `grep -n` to find things, and pipe command output through `| head -40` or `| tail -40`.
- **No exploring (L11, L83):** read only the files named here, once each. Do not search the repo or reread a file you already have; edit in place.
- **Never ship a regression (L66):** if a change makes your slice worse or breaks a hard rule, revert it and record why. Leave the file no worse than you found it.
- **Model first (L85):** when fixing, change layout, geometry, scale and silhouette before any colour, material value or lighting note. A colour change never counts as a fix for a shape problem.
