# Area 1 drawing set: tunnels drawn the way an architect documents them (round 5)

These drawings are made by code (`tools/archplan.py`) from the round-5 plan (`plans2d/PLAN_round5.md`). Geometry comes from the map (1 cell = 5 u) and the elevation grid. Names, widths and heights are quoted from the plan's own text. Where the plan gives no figure, the drawing says so.

**Three sheets for each area (S1 to S6):**
- `Sx-01_GA_plan.png`: the general arrangement plan. It shows:
  - tunnel walls as heavy cut lines over hatched rock;
  - a structural grid with bubbles, and floor levels (FL) per square;
  - the critical-path centreline with chainage (CH), and route stations (Rnn);
  - clear-width dimensions across the path at each station;
  - named spaces with their place number, square and FL;
  - symbols for stairs, drops, ladders and shafts, bridges, doors, liquids and built structures;
  - section cuts, portals with their levels, a legend, a scale bar, a north point and a title block.
- `Sx-02_profile.png`: the longitudinal profile, plotting floor level against chainage. It gives gradients between stations and roof heights where the plan states them. A station schedule follows (station, CH, square, FL, map width, beat and description).
- `Sx-03_sections.png`: typical cross-sections at the stations. Each uses the tunnel size the plan states for that station, or the room size, or else the width measured on the map. All are at one scale, with the doll drawn for scale. The plan's own section notes follow, quoted verbatim.

**One detail plan for each named place:** `places/NN_Sx_<name>.png`. Each is an enlarged plan with the place outlined, its dimensions and levels, and a schedule of every plan item in view.

**Known limits:**
- Levels come one per square (20 u, or 10 u in S1 and S6), so grades between squares are drawn as steps.
- S4's keep stacks several levels inside the same squares, but the plan's elevation grid gives only the main surface. Those levels appear in the plan's section notes on sheet S4-03, not as separate level plans.
