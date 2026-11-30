# DarkCraft Area 2: The Mended Deep (paper map, r1)

A fresh two-slice concept: a buried world of broken plates mended with gold seams. S1 is the Shard Galleries; S2 is the Geode Throat, with the Reliquary Lift to the surface.

It is drawn with the user's `paper-level-design` skill set: registered plans and sections, a directed route graph, the route and state ledger, threat and hazard overlays, walkthrough traces and blockout checks.

| File | What it is |
|---|---|
| `paper/THE_MENDED_DEEP.md` | The design document: brief, story, assumptions, geometry contract, vertical travel, sections, threats, bosses, refuges, shortcuts, secrets, traces and tests. |
| `paper/sheet_1_S1.png`, `sheet_2_S2.png`, `sheet_3_graph.png` | The drawing sheets. |
| `paper/MendedDeep_paper_map.pdf` | The three sheets, for printing. |
| `paper/tables.md` | Every node and link, measured. |
| `paper/ledger.json` | The state ledger. |
| `game/index.html`, `game/game.js`, `game/level.js` | The playable blockout (three.js in the browser), coded from the paper map. |
| `tools/build_level.py` | Turns the paper map into the game's level data and checks it (every node on a floor, every link walkable). |
| `tools/paper_map.py` | One data set that draws the sheets and writes the tables and ledger. |
| `tools/skill/verify_routes.py` | The skill's route-state verifier. |

```
python3 DarkCraft/area2/tools/paper_map.py
python3 DarkCraft/area2/tools/skill/verify_routes.py DarkCraft/area2/paper/ledger.json
```

The earlier solo attempt, the moth mine, is archived in `../archive/area2_v1_moth_mine/`.
