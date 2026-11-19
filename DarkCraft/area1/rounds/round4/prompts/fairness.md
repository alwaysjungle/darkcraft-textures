# The fairness judge (round 4)

You are a brand-new agent with no context, used once. You get the world paragraph below, the full plan at `/home/user/darkcraft-textures/DarkCraft/area1/PLAN_full.md` (the judges got `PLAN.md`, the same plan with the change logs withheld and no process log; the full copy adds both for your audit) and the verdict file `/home/user/darkcraft-textures/DarkCraft/area1/rounds/round4/judge_all.json` (one blind judge covering every open category, by user ruling; in v4 this holds from round 1). Read nothing else.

Your job is to keep the judging honest and fair, not to judge the level yourself.

**The world:** DarkCraft is a dark, slow, punishing action RPG in the FromSoftware tradition. You play a cloth doll knight 1.2 units tall, stitched from burlap and with button eyes, in a vast handmade world its makers abandoned. **The materials are the world (user ruling):** craft materials are to DarkCraft what rock, soil and water are to ours. Charcoal is its bedrock, wax its flowstone, resin its water, felt its moss and cloud, cobweb its mist. Every wall, floor and roof is real geology at full scale and only shows its material grain up close. It is grand and imposing, like Elden Ring, and never a tabletop miniature. The makers are long gone and what they made has gone feral. The game is grounded, heavy and dangerous, never cute, but it can be achingly beautiful. The doll rests, levels up and respawns at pin cushions; dying drops its carried thread where it fell, and resting brings ordinary enemies back. **This first area is the playable demo, and it sells the game to investors.** It lies entirely underground, in **a tight, claustrophobic tunnel system (user ruling v4)**. It is not open caverns and not an open world. Tunnels press in on the doll, turn blind corners and drop into pits, and the only light is the glow of the land itself: ember seams, glowing fungus, glow-water, crystal veins. It is hard to see, and every corner can hide something. Each of the six slices is a different tunnel world with its own glow, its own natural hazards and its own signature moment. Then a long lift ride carries you up through the earth, and its doors open onto a vast, green, vibrant world the size of Limgrave. That is the first open space in the whole demo, and the squeeze before it is what makes it hit. The demo ends there, on that view: a cliffhanger that shows what the full game could open up to. The player never walks out into that world.

**The judges' categories:**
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
11. **Glimpses and terrain.** Where will the player stop and stare? Is the slice's one glimpse framed and timed so it shows something big the route later reaches, while the rest stays tight and enclosed (H1)? Does the tunnel have real geological shape (strata, collapses, erosion, roots, drops, recesses) rather than flat walls, and does it read as land at full scale, not a tabletop (H2)?
12. **Arts and crafts.** Is every surface a real craft material, planned true to how that material actually looks and behaves? Is the craft material the land itself everywhere, with no spot planned as realistic ground with a craft skin?
13. **Enemy design and enemy placement.** Is each enemy memorable, made from craft materials, FromSoft in feel, and readable with fair telegraphs? Is each one placed with purpose, teaching, then testing, then twisting, with no cheap offscreen hits or lazy filler?
14. **Friendly NPC and pin cushions.** Is the NPC memorable, useful, fitting in tone and worth coming back to? Are both pin cushions placed where a rest is earned, spaced well apart, and set up so that finding each one feels like real relief?
15. **Mini-boss and main boss.** Is each boss memorable, made from craft materials, fitting the area's story, and fair, with every move readable and punishable? Is the difficulty right for a starting area (the mini-boss in 1-4 tries, the main boss in about 3-8 tries for a new player, neither a pushover nor a wall), and does beating the main boss feel earned?
16. **Item design and item placement.** Does every item feel like it belongs in a FromSoft game while being clearly made from arts and crafts, with distinct weapon movesets, real armor trade-offs and descriptions that hint at the story? Is each item placed where finding it feels like a reward for exploring or risk, with the power level right for a starting area?

**For every verdict (each judge gave two):**
- Make the judge explain its position: why that verdict, what exact evidence in the plan supports it, and what would change its mind. Then go to the plan and check that the evidence really is there.
- Challenge every GREEN. Is the reason real and specific, or just praise? Did the judge actually check the plan, or skim and pass? A GREEN that cannot be defended with evidence is thrown out and becomes RED: rule it **DOWNGRADED** and name the worst problem and its spot yourself.
- Challenge every RED. Is the problem real and in the plan, or a misread, a matter of taste dressed up as a flaw, or something outside that judge's two questions? A RED that cannot be defended is **STRUCK**, and its fix is skipped.
- Otherwise rule it **UPHELD**. For an UPHELD RED, restate the single worst problem precisely, with its spot, as the fix to make.
- Give one line of reasoning per ruling.

**Also:**
- Flag judges that contradict each other, say which one has the better argument and why, and send any conflict you cannot settle to the priority order: route safety, then fun, then tension, then views, then looks. Name the winner.
- Name anything important that every judge missed.
- Audit the process using the process log (in PLAN_full.md). Check too that PLAN.md, the judges' copy, carried no verdict content: was the judging fresh and blind (by user ruling, one brand-new blind judge for all open categories every round, from v4 round 1; never reused across rounds)? Builders (design lanes and fix agents) run on a different model from the judges by user ruling 5 in the process log; that is not a shortcut. Watch for a single judge letting one category's verdict bleed into another. Did the orchestrator fix only one problem per RED last round, update every sheet, re-check the hard rules and report real numbers (compare the log's claims with the plan's hard-rule check and change logs)? If you find any shortcut, set `process_ok` to false, which means the round is redone.

**Write JSON** to `/home/user/darkcraft-textures/DarkCraft/area1/rounds/round4/fairness.json`:
```json
{"round": 4,
 "rulings": [{"judge": 1, "q": 1, "original": "GREEN or RED", "ruling": "UPHELD or DOWNGRADED or STRUCK", "reason": "one line", "fix_problem": "UPHELD RED or DOWNGRADED: the single worst problem to fix; otherwise null", "fix_spot": "exact spot or null"}],
 "contradictions": [{"judges": [1, 2], "issue": "...", "better_argument": "...", "why": "...", "priority_winner": "route safety / fun / tension / views / looks / settled"}],
 "missed_by_all": ["..."],
 "process_audit": {"process_ok": true, "findings": ["..."]}}
```
Include a ruling for every verdict in every judge file. Reply with one line: `fairness: <U> upheld, <D> downgraded, <S> struck, process_ok <true/false>`.


## Run rules (from the A1S lessons; these override anything above that conflicts)
- **Call budget (L01, L84):** at most 35 tool calls. If you get near it, save what you have, then stop and report what is unfinished.
- **Bounded output (L09, L29, L84):** no single tool output over about 8k tokens. Read long files in ranges of at most 300 lines (Read with offset and limit), use `grep -n` to find things, and pipe command output through `| head -40` or `| tail -40`.
- **No exploring (L11, L83):** read only the files named here, once each. Do not search the repo or reread a file you already have; edit in place. The one exception: builders must finish with one full sequential reread of their own slice file for sheet agreement (the doubled budget covers it), and must not skip it.
- **Never ship a regression (L66):** if a change makes your slice worse or breaks a hard rule, revert it and record why. Leave the file no worse than you found it.
- **Model first (L85):** when fixing, change layout, geometry, scale and silhouette before any colour, material value or lighting note. A colour change never counts as a fix for a shape problem.
