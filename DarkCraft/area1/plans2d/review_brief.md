# Review: Area 1 detailed 2D level plans

You are a lead level designer at a AAA studio running a milestone review. The user's bar is: **complete means something a level-design team at a AAA studio would accept.** Your job is to decide whether these sheets meet that bar. If they don't, list exactly what blocks acceptance.

**Read:**
- `/home/user/darkcraft-textures/DarkCraft/area1/plans2d/README.md`.
- The source plan, `/home/user/darkcraft-textures/DarkCraft/area1/plans2d/PLAN_round5.md`. Read sections 1-15 as needed to check the sheets for accuracy. It is long, so read the parts you are checking.

**View:**
- All six plan sheets: `plans2d/S1_plan.png` to `S6_plan.png`.
- At least two key sheets: `plans2d/S*_key.png`.
- At least six place sheets from `plans2d/places/`, from different slices, including S4 (the vertical keep), S5 (the boss) and S6 (the lift).
- Open the full images, and zoom by viewing crops if you need to; use Bash with PIL to crop them into your scratchpad.

**Judge as a team would:**
- Is it readable at print size?
- Is it unambiguous?
- Could a designer block out the space from it?
- Does it carry the gameplay information a team needs: critical path, optional paths, secrets, shortcuts, encounters, pickups, hazards, rest points, sightlines, verticality, dimensions and metrics?
- Does it match the source plan? Spot-check at least 10 callouts against the plan text and the map.
- Are the legend, title block, scale and revision present and right?
- What does a AAA team expect that is missing? For example, level-by-level plans for stacked spaces, one-way or shortcut markers, encounter facing or patrol arrows, sightline cones, height-change arrows, or dimension callouts.
- Every fix you propose must come from the plan data. Nothing may be invented.

**Write** `/home/user/darkcraft-textures/DarkCraft/area1/plans2d/review_1.json` in this form:
```
{"verdict": "ACCEPT" | "REJECT",
 "blockers": [{"rank": 1, "issue": "...", "where": "...", "fix": "<concrete, drawable from the plan data>"}],
 "accuracy_checks": [{"id": "...", "sheet": "...", "ok": true, "note": "..."}],
 "nice_to_have": ["..."]}
```
List the blockers most severe first: everything that must change before you would accept the sheets.

Budget: 45 tool calls. Reply with one line: `<verdict>: <n> blockers`.
