# DarkCraft, Area 2: The Gnawed Deep

A compact area in two slices, an abandoned stuffing mine that moths have eaten hollow. It has no elemental places.

| File | What it holds |
|---|---|
| `BIBLE.md` | Premise, the story in order, the rules for this area and the area-wide mechanics (loose ends, light-hunger, Gnaw, finishing the larva, the kick-flip, cedar), the layout and the port. |
| `CAST.md` | Four ordinary enemies, the Tallyman (mini-boss), the Encased Warden (optional elite), the Mothmother (area boss) and two NPCs: their looks, materials, habits and story. |
| `slices/S1.md` | The Filling Seams: the full 16-sheet plan (map, sections, route, sightlines, materials, mechanisms, hazards and traps, enemies, the Tallyman fight, NPC, items, secrets, 20 story beats, render prompts, metrics). |
| `slices/S2.md` | The Moth Hollow: the same sheets, with the Wardens' Line, the Larder, the Undercroft, the Mothmother fight, the Moth Road and the ending view (21 story beats). |
| `tools/layout.json` | The port contract and metric ranges the checker enforces. |
| `tools/check.py` | Runs Area 1's checker against this folder. |
| `viewer/index.html` | Interactive 3D map (three.js, no Blender): first person, 3D cutaway, top and side views, with the route, stations, markers and each plan entry. It is built by `tools/viewer_build.py` from the slice files, using `viewer/template.html`. |
| `tools/carve_maps.py` | The source of both maps; `legs` in the route tables were measured on these grids (5 units per character). |

Check it:

```
python3 DarkCraft/area2/tools/check.py
```
