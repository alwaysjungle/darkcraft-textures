# Area 1: detailed 2D level plans (round 5)

These plans are drawn by code (`tools/plan2d.py`) from the round-5 plan (`plans2d/PLAN_round5.md`), so nothing on them is invented.

**Sheets for each slice:**
- `Sx_plan.png`, sheet 1, the level plan:
  - a coordinate grid, with a spot elevation on each square;
  - walkable ground, solid rock, drops, liquids, bridges, stairs, ladders, doors and arenas;
  - the critical path, routed over walkable cells, with numbered route beats;
  - callout tags for every structure, secret, vista, enemy, item, hazard and dressing entry;
  - pin cushions, ports with their elevations, and the cuts for each cross-section;
  - a legend, a scale bar, a north arrow and a title block.
- `Sx_key.png`, sheet 2, the callout key: every plan id with its square, its elevation (or its sight distance, for vistas) and its full description. The plan's cross-sections follow, copied verbatim.

**One detail sheet per named place:** `places/NN_Sx_<name>.png`. Each is a close-up of the plan with the place's square ringed. Beside it are the full descriptions of everything in the view.

**Conventions:**
- 1 map cell is 5 units. North is up. The doll is 1.2 units tall.
- Columns are lettered from A and rows are numbered from the top, as in the plan.
- **S4 limitation:** the keep's squares stack several levels. A plan view shows only the main surface of each square, so use the cross-sections on S4's key sheet for the stacked levels.
