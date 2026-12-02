# Plate 01 · The Shard Fall · structural map pieces

This folder breaks the plate's 2D map into big structural chunks so you can generate it piece by piece. It covers structure only: floor, walls, the bench, the lip, the heap, the alcove, the outcrop, the R01 arch mouth, and the roof with its sky hole. There is no dressing (candles, fungus, dolls, roots, cobwebs, wire, loose shards) and no background.

![contact sheet](Plate01_Map_Pieces_Contact_Sheet.jpg)

**The assembled level** is in [`kit/`](kit/README.md). It's your 10 Tripo models of these pieces (`tripo_in/`), adjusted onto the map, with the one floor (`floor/`), the dressing (`dressing/`) and the light. Open issues are in [`kit/REVIEW_NOTES.md`](kit/REVIEW_NOTES.md).

## How the map is cut

The 2D map is redrawn from `paper/shapes.json`. It has the same geometry as `Foundation/Plan/Plan_Detail.png` and the paper map sheet S1, without the camera, rays and notes.

The map is cut on straight seams at x = 9.33 and 14.67 and at y = 9.33 and 15.0, in metres, north up. Every seam is a flat cut, so neighbouring pieces butt together. The seams avoid splitting the major features:
- The heap and sky hole stay whole in the centre piece.
- R01 and its lip stay in the east piece.
- The alcove stays in the south piece and the outcrop in the south-west piece.
- Only the bench crosses seams, between N, NE and E.

The roof is one extra piece, drawn as a roof plan with its heights.

| Piece | What it is | Footprint (m) | Seams to |
|---|---|---|---|
| P01-NW | north-west corner | 8.3 × 7.5 | W, N |
| P01-N | north wall where the bench begins | 5.3 × 7.5 | NW, C, NE |
| P01-NE | north-east corner with the wrapping bench (+0.5) | 8.3 × 7.5 | N, E |
| P01-W | west wall | 8.3 × 5.7 | SW, C, NW |
| P01-C | the arrival heap at N01 (terraces to +1.2) | 5.3 × 5.7 | S, W, E, N |
| P01-E | east wall with the R01 arch (3.7 w × 3.4 h), lip +0.3 | 8.3 × 5.7 | C, SE, NE |
| P01-SW | south-west corner with the outcrop boulder | 8.3 × 8.3 | S, W |
| P01-S | south wall with the blind alcove (3.4 × 2.6 × 1.6 deep) | 5.3 × 8.3 | SW, SE, C |
| P01-SE | south-east corner | 8.3 × 8.3 | S, E |
| P01-ROOF | the dome (6 m at the walls to 8 m) with the 4 × 4 sky hole and its 3.5 m crazed shaft | about 19 × 19 | sits on every wall top |

## What each piece has

- `pieces/P01-*_map.png` is that piece's crop of the 2D map. The seams are marked, it has a locator, and the scale is 1 grid square = 1 m.
- `prompts/P01-*.txt` is the written description, which doubles as the prompt.
- `Material_Reference.jpg` is a material board of eight crops from the plate art: clay strata with gold seams, clay ledges, mended porcelain floor, the shard heap, the bench, the roof underside, the crazed rim and the arched tunnel mouth.
- `generated/P01-*_fresh.png` is the fresh image, generated with Nano Banana 2.1 (Higgsfield `nano_banana_2_1`, 2K, thinking high). It takes two references, the material board and the map piece, plus the description.
- `pieces.json` holds bounds, seams, descriptions, file paths and each generation's job ID. `higgsfield_inputs.json` holds the uploaded media IDs.
- `Plate01_Map.png` is the clean map and `Plate01_Map_Pieces_Index.png` shows the seams.

### Notes on the generations

- **P01-E:** the first image put a full wall along the open north edge, so it was regenerated with the edges spelled out. The first try is kept as `generated/P01-E_fresh_v1_north_wall.png`.
- **Content-filter false positives:** two submits were refused, so their wording changed. P01-E calls the arch an archway and passage, and P01-N calls the bench a ledge. The saved prompts are the ones that ran.
- **Kit view:** each image shows the piece as a kit chunk from the room side, at about 35°, on a neutral grey background with even light. That's the view an image-to-3D tool reads best.

## Rebuild

```bash
python3 DarkCraft/area2/tools/breakdown/plate01_map_pieces.py   # map, pieces, material board, prompts, pieces.json
```

The generations are made on Higgsfield from the uploaded files (see `higgsfield_inputs.json`), one per piece.
