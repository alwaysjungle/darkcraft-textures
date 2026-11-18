# Lane S5: design your slice (round 0)

You are the lane designer for slice S5 of the first area of DarkCraft. Six lanes each design one slice of the area, blind to one another. Later, sixteen blind judges will review the merged plan and send you fixes.

**Blindness (the point of the exercise).** You may read only: `/home/user/darkcraft-textures/DarkCraft/area1/BIBLE.md`, `/home/user/darkcraft-textures/DarkCraft/area1/STYLES.md`, the images in `/home/user/darkcraft-textures/DarkCraft/area1/refs/styles/`, your own brief `/home/user/darkcraft-textures/DarkCraft/area1/briefs/S5.md`, your own slice file `/home/user/darkcraft-textures/DarkCraft/area1/slices/S5.md`, and the files this instruction names. Do not open, list or search any other file under DarkCraft/ (no other briefs, no other slices, no PLAN.md, no rounds/ files except the ones named here). You know nothing about the other five slices beyond what your brief says, and you must not guess at them.

**Read first:** the bible (world, core rules, scale table, hard rules H1-H12, material vocabulary, grid, file format), STYLES.md (the two styles the six lanes chose together; they are the material and colour bar for every surface you plan), the two style photos in `/home/user/darkcraft-textures/DarkCraft/area1/refs/styles/` (look at them with the Read tool), and your brief `/home/user/darkcraft-textures/DarkCraft/area1/briefs/S5.md` (your squares, purpose, edges, ports, elevation band and required metrics).

**Your job:** write `/home/user/darkcraft-textures/DarkCraft/area1/slices/S5.md`, a complete plan for your slice that someone could build in 3D from these sheets alone. Plan real numbers: widths, heights, distances, elevations, timings and health in hits. Every hard rule in the bible must hold. Every port must match its contract exactly.

**What the judges will check** (sixteen categories, two questions each). Plan so that each question can be answered GREEN by pointing at a specific entry in your sheets:
1. **Routing and shortcuts.** Is the main route clear without being a straight hallway? Does it loop back on itself? Does each shortcut give a "this is where I started" moment?
2. **Tone and scale.** Does it feel like FromSoft (grounded, heavy, dangerous, never cute)? Are doors, steps, ledges and rails sized for the 1.2-unit doll?
3. **Interesting paths and secrets.** Are there choices, side routes and risky detours? Is every hidden path worth finding, with a real reward?
4. **Landmarks and navigation.** Is there a big landmark the player can always place? Could they find their way without a map, by shapes and sightlines alone?
5. **Natural dangers and traps.** Are the hazards (drops, river, wind, collapsing ground) part of the world? Are the traps clever, fair, and readable before they kill you?
6. **Fun and pacing.** Would moving through it feel good? Does it have a rhythm of danger, then rest, then a reveal, with no stretch that drags?
7. **Pressure and the boss arena.** Would it make you nervous (blind corners, exposed crossings, ambush spots)? Is the boss arena built for a great fight, with room to move, a clear shape and an entrance that builds dread?
8. **Dressing and storytelling.** Does the planned set dressing tell you who lived here and what happened? Is detail placed with purpose, not scattered?
9. **Architecture and support.** Are the structures well designed and clear from far away? Could each one actually stand: footings, beams, bearings, brackets, and cloth held taut by a frame?
10. **Readability and boss runback.** Will the player be able to read the path, the hazards and the enemies? Is the run from the nearest pin cushion back to the boss fair, short and free of cheap deaths?
11. **Vistas and terrain.** Where will the player stop and stare? Are the big views revealed at the right moment, looking back at where they've been and ahead to where they'll go? Does the terrain have real shape (cliffs, ridges, valleys, erosion, layered depth from near to far)?
12. **Arts and crafts.** Is every surface a real craft material, planned true to how that material actually looks and behaves? Is the craft material the land itself everywhere, with no spot planned as realistic ground with a craft skin?
13. **Enemy design and enemy placement.** Is each enemy memorable, made from craft materials, FromSoft in feel, and readable with fair telegraphs? Is each one placed with purpose, teaching, then testing, then twisting, with no cheap offscreen hits or lazy filler?
14. **Friendly NPC and pin cushions.** Is the NPC memorable, useful, fitting in tone and worth coming back to? Are both pin cushions placed where a rest is earned, spaced well apart, and set up so that finding each one feels like real relief?
15. **Mini-boss and main boss.** Is each boss memorable, made from craft materials, fitting the area's story, and fair, with every move readable and punishable? Is the difficulty right for a starting area (the mini-boss in 1-4 tries, the main boss in about 3-8 tries for a new player, neither a pushover nor a wall), and does beating the main boss feel earned?
16. **Item design and item placement.** Does every item feel like it belongs in a FromSoft game while being clearly made from arts and crafts, with distinct weapon movesets, real armor trade-offs and descriptions that hint at the story? Is each item placed where finding it feels like a reward for exploring or risk, with the power level right for a starting area?

Judges never pass "looks good". They need an entry they can point to. Anything that can only be judged in 3D (exact light, real feel, combat timing) will be marked unverified, so plan what you can plan: telegraph wind-ups in seconds, sightline distances, sizes and materials.

**Format.** Follow "The slice file: exact format" in the bible to the letter: the 16 headings in order, one `map` block (16 lines x 16 characters, reserved characters only plus at most 6 lowercase extras defined in a legend), one `elev` block (8 x 8 integers), one `ports` block and one `metrics` block with every key your brief requires. Use slice-prefixed IDs everywhere (`S5.R01`, `S5.E03`, `S5.I02`, ...) and use each ID the same way in every sheet. Keep the file at or under 5,500 words outside fenced blocks. Cross-sections and sketches go in fenced blocks (any tag other than map, elev, ports or metrics, for example ```text).

**Check your own work.** When the file is written, run `cd /home/user/darkcraft-textures/DarkCraft/area1 && python3 tools/check.py --slice S5` and fix every FAIL in your file, then run it again, until it shows 0 FAIL. Then reread your file once to check that every sheet agrees with every other sheet: the map, elevation, cross-sections, route table, sightlines, materials, structures, hazards, enemies, bosses, NPC and pin cushion, items, secrets, dressing and sketches. Same IDs, squares, elevations and numbers everywhere.

When you are done, reply with one line: `S5 done: <words> words, check <N> FAIL`.
