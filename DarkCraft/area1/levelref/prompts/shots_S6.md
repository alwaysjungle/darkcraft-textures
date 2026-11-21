# Level reference shot list for slice S6

You write the shot list for one slice of DarkCraft Area 1. Each shot becomes one image (Nano Banana 2.1, 16:9). The images are the **level-development reference**: the level counts as finished when the built level looks just like these images. So every image must show exactly what the plan says, and nothing it doesn't.

**Read, in this order:**
1. `/home/user/darkcraft-textures/DarkCraft/area1/BIBLE.md`: the world, the scale (the doll is 1.2 tall) and the look.
2. `/home/user/darkcraft-textures/DarkCraft/area1/CAST.md`: the user's enemy and boss figures. Every enemy you describe must match its figure.
3. `/home/user/darkcraft-textures/DarkCraft/area1/slices/S6.md`, sheets 1-15. Skip sheet 16, the change log.
4. View the slice's three approved storyboard frames, `/home/user/darkcraft-textures/DarkCraft/area1/renders/round8/S6_1.jpg`, `S6_2.jpg` and `S6_3.jpg`. Sheet 14 holds their prompts. Your shots must read as the same place, in the same look.

Do not open other slices or anything under `rounds/`.

**Write** `/home/user/darkcraft-textures/DarkCraft/area1/levelref/shots_S6.json`:
```
{"slice": "S6", "shots": [
  {"id": "S6-01", "tier": "major", "title": "<short English name, at most 60 characters>", "square": "<grid square>", "elev": <number>,
   "covers": ["S6.R01", "S6.E02", ...], "anchor": null, "pre": "under", "prompt": "<scene text>"}
]}
```
Number the ids in route order: S6-01, S6-02, and so on.

**Which shots:**
- **Minor:** one shot per route row (S6.Rxx), taken from where the player stands on that row and facing the way on.
- **Major:** one shot for each of these:
  - every landmark or structure (S6.Axx), as an establishing view from where the player first sees it;
  - every boss, elite or field boss fight (sheets 8 and 9), with the doll facing the boss in its arena;
  - every secret or side area (S6.Qxx);
  - every pin cushion and NPC (sheet 10);
  - the SIGNATURE set piece;
  - every GLIMPSE or REVEAL vista (S6.Vxx). Plain vistas can go into the route shot they are seen from.
- **Covers:** list every plan id the image shows. Every R, A, Q, V, E, I, H and D id in sheets 1-15 must appear in at least one shot's covers:
  - put each enemy in the shot of the spot where it stands;
  - put each item in the shot where it lies (as a small glint);
  - put each hazard and its tell in the shot where it fires;
  - put each dressing row in the shot that shows it.
  - Merge two ids into one shot only when they are the same spot.
- **Anchor:** when a minor shot shows a landmark that a major shot already shows, set its `anchor` to that major shot's id. Only major shots can be anchors.

**The prompt text (scene only).** A fixed preamble is added in front of every prompt automatically: a third-person camera close behind the small burlap doll knight, craft-material land at full geological scale, light only from the land's own glow, no tabletop. Do not repeat it, and never contradict it.
- 70-130 words of plain visual English. No plan ids, grid squares, unit numbers or game terms.
- Give sizes against the doll, for example "a passage twice the doll's height" or "a tower fifty times its height".
- Show only what the plan puts at that spot, and leave out nothing a player standing there would see:
  - the floor, wall and roof materials, described by how they look, as sheet 5 and the sheet-14 prompts describe them;
  - the light, from the plan's own glow sources only (sheet 4);
  - structures, hazards with their visible tells, and enemies in their place and pose;
  - items as small glints;
  - the way on.
- Never invent a feature, enemy, colour or light source.
- Write each prompt so that a level artist could build that spot from the image alone.

**The reveal:** set `"pre": "reveal"` on any shot that looks out through the opened doors at the surface world (the reveal vista and its dressing). That preamble is the grand open-view one. Every other S6 shot, including the lift ride under daylight blades, uses `"under"`.

**Check, then finish:**
- Run `python3 /home/user/darkcraft-textures/DarkCraft/area1/tools/levelref.py coverage S6` and fix the file until it reports 0 missing, no duplicate ids and no bad anchors.
- Budget: 90 tool calls.
- Your final tool calls must be one full reread of your JSON file. An edit after the reread means you must reread it again.
- Reply with one line: `S6 shots: <N> (<M> major), coverage 0 missing`.
