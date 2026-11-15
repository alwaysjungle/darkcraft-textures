# Mountain kit: the parts the mountain is built from

The user builds the mountain; the engine supplies the parts. The direction comes from the user's
MT reference sheets: D:/WorldPlanner_refs/kit_examples (the first 20) and kit_gapfill
(README + MT70-77). The rock is built the way Crimson Desert builds it: big, simple, flat-faced
chunks, with the fine relief left to the limestone texture's parallax. That texture was made from
the user's reference (Higgsfield banana 2.1) and is installed as the engine's rock: assets/textures/src/L02.png,
4 m tile, 12 cm relief. No smooth or wavy mounds.

## How a part is made (`src/rockkit.rs`)

- **Chunks:** every part is a union of convex flat-faced chunks: jointed blocks, faceted boulders,
  slabs and hexagonal basalt columns. Some parts also have cut-away chunks (channels, caves) and
  "wet" regions (dark streaks).
- **Wall builder:** pillars of jointed blocks side by side. Each pillar stands out or sits back as
  one, crossed by beds that run on across the pillars. Some blocks run through two beds. Some
  fronts are sliced by angled fractures, and big fracture planes cut facets across several
  pillars.
- **Baking:** the part is baked to a 0.5 m voxel blueprint and placed like a kit: R turns, M mirrors.
  It is pasted as a union (the denser voxel wins), so parts grow out of the ground and into each
  other. Each part reaches 2 m below its base (`ROOT_M`).
- **B: environment.** The same part weathers differently on each stretch of the mountain:
  - *limestone*: pale, tall jointed blocks;
  - *drowned*: swamp and flooded ground. Softened edges, an undercut waterline notch, mud, a dark
    wet band, an algae line and heavy moss;
  - *frost*: ice and snow. Prised-loose tilted blocks, wide joints, many fractures, snow on every
    ledge;
  - *basalt*: the lava ground. Black hexagonal columns, ash grit at the foot;
  - *kingdom-cut*: the fallen kingdom's mark. Quarried flat faces and square steps.
- **T: another variation** (new seed).
- **The tool shed** (`rockkit::CATS`, `rockkit::cat`): BASE, FACES, CORNERS, EDGES, TOPS, CUTS,
  WATER, SNOW & ICE, KINGDOM, SETS. The picker (`thumbs::rock_grid`) shows shelf tabs, a big
  preview, a scrolling grid of thumbnails (assets/thumbs/<slug>.png, cut from the review shots),
  and environment chips.
- **Drag build:** press, drag, release over 3 m and ONE part is built scaled to the rectangle
  (`module_scaled`, planes rescaled so faces stay flat; 0.4-6x, height = the geometric mean).
  The test is scripts/kit_drag2.wps (in regress.sh).
- Tests check that every part bakes, stands on its base, and is not a full box.
- Review shots: `tools/kit_rock_shots.py [codes]` on maps/kit_rock, and `scripts/kit_env.wps`
  for the environments.

## The roster

Status: **B** = built (first pass), blank = to build. Codes up to MT77 are the user's; MT78 and
up and the MD sets fill the gaps.

| Code | Part | Status | Notes |
|---|---|---|---|
| MT01 | Limestone cliff panel | B | 16x20x7 |
| MT02 | Cliff outer corner | B | |
| MT03 | Cliff inner corner | B | |
| MT04 | Overhang brow band | B | three variants on the sheets: slab, bar, icicled |
| MT05 | Buttress prow | B | pointed prow, roots |
| MT06 | Arete ridge segment | B | |
| MT07 | Couloir gully | B | two fins, snow chute |
| MT09 | Boulder cluster | B | |
| MT10 | Ledge shelf | B | mossy cantilever on a pillar |
| MT12 | Pinnacle tower | B | four tapering faces |
| MT15 | Snow cornice cap | B | snow overhang on rock |
| MT16 | Snow ledge patch | B | |
| MT17 | Waterfall lip | B | channel, wet streak, dark landing boulders (water to come) |
| MT28 | Grass-ledge cliff | B | stepped, grass on every bench |
| MT29 | Dry karst stream | B | flat bed, runnels, potholes |
| MT31 | Rest seat shelf | B | |
| MT37 | Ice cliff band | | needs an ice material |
| MT63 | Pinnacle ridge | B | spires with snow |
| MT64 | Twin waterfall cliff | B | |
| MT70 | Talus apron | B | feathers into MT72 |
| MT71 | Snow-rock transition band | B | |
| MT72 | Glacial valley floor | B | |
| MT73 | Cave mouth recess | B | |
| MT74 | Natural rock arch | B | |
| MT75 | Switchback trace | | straight runs and turns cut into a face (no winding stairs) |
| MT76 | Icefall tongue | | |
| MT77 | Collapsed shaft | B | |
| MT78 | Tall cliff panel | | 16x36 |
| MT79 | Cliff end cap | | ends a run of panels |
| MT80 | Chimney | | climbable cleft |
| MT81 | Notch gap | | V gap through a ridge |
| MT82 | Summit crown | | |
| MT83 | Saddle col | | |
| MT84 | Scree fan | | |
| MT85 | Moraine ridge | | |
| MT86 | Erratic boulder | | one huge boulder |
| MT87 | Rockfall debris | | |
| MT88 | Plateau mesa segment | | flat top, cliff sides, talus |
| MT89 | Rock bridge slab | | the leaning slab on the sheets |
| MT90 | Plunge pool | | |
| MT91 | Cascade steps | | the user's karst image |
| MT92 | Spring seep face | | |
| MT93 | Tarn basin | | |
| MT94 | Serac field | | ice |
| MT95 | Frost-shattered blockfield | | |
| MT96 | Tafoni wall | | honeycomb holes (the user's karst image) |
| MT97 | Karst pavement | | clints and grikes |
| MT98 | Sinkhole rim | | |
| MT99 | Karst spring alcove | | the user's karst image |
| ML01 | Basalt column cliff | | lava ground |
| ML02 | Lava tube mouth | | |
| ML03 | Cooled flow lobe | | ropy pahoehoe |
| ML04 | Scoria cone rim | | |
| ML05 | Obsidian shard field | | |
| ML06 | Fissure vent | | |
| MS01 | Drowned ledge | | swamp and flooded ground |
| MS02 | Root-bound outcrop | | |
| MS03 | Sinking slab causeway | | |
| MS04 | Flooded terrace wall | | |
| MS05 | Mossy boulder pool | | |
| MK01 | Quarry face | | the kingdom's mark: sawn steps |
| MK02 | Carved cliff stair | | straight flights |
| MK03 | Rock-cut dwelling front | | doors and windows in rock (MD04) |
| MK04 | Terrace retaining walls | | dry stone |
| MK05 | Aqueduct cut | | channel along a cliff |
| MK06 | Collapsed mine adit | | |
| MK07 | Toppled colossus rock | | carved fragments in the rock |
| MK08 | Hewn bridge abutment | | |
| MK09 | Shrine niche face | | |
| MD01 | Waterfall grotto | | set piece |
| MD02 | Cliff hermitage | | set piece |
| MD03 | Karst spring | | the user's karst image |
| MD04 | Terraced marsh | | the user's sheet |
| MD05 | Lava tube hall entrance | | set piece |
| MD06 | Frozen overlook | | set piece |
| MD07 | Quarry terraces | | set piece |
| MD08 | Flooded gate | | set piece |

## Shelved

The heightfield landform pieces (`src/landforms.rs`: masses, horns, valleys, tiled erosion) read
as smooth mounds and are not the direction. The code stays (a kit map is a flat plain built by
it), but there is no landform UI.
