# Data contracts

These are the shapes this skill writes. When the original E: drive files are at hand, copy their field names instead. Coordinates follow the ground rules in SKILL.md: image values are native pixels with origin top-left, and plan values are east, north and elevation in plan units.

## Method 1: trace review
`Candidate_Review.json`
```json
[{"id": "C0042", "kind": "face|joint|edge", "points": [[x, y], ...], "decision": "keep_face|keep_joint|open_edge|reject",
  "face_id": "S0130", "unresolved": "lower lip hidden by spray", "crop": [x0, y0, x1, y1]}]
```
`Review_Readback.json`: `{"candidates": 117, "faces": 18, "joints": 11, "open_edges": 19, "rejected": n}`

## Method 2: geometry
`geometry.json`
```json
{"faces":  [{"id": "S0130", "outline": [[x, y], ...], "bbox": [376, 1207, 1518, 1534], "material": "slate"}],
 "joints": [{"id": "R0005", "between": ["S0130", "S0131"], "path": [[x, y], ...],
             "widths_px": [9.75, 10.25, ...], "median_px": 10.19, "step_px": 0.25}],
 "raster": "stone_ids.png"}
```
`stone_ids.png` is a 16-bit or RGB-encoded face index. Its legend sits in `geometry.json`.

## Method 3: `Worked_Pixel.json`
This is the output of `breakdown.py pixel`, plus `"feature": "K0021"`, `"patch": "P64323"` and `"surface": "<plan surface id>"`.

## Method 4: layers
- `labels.npz` holds the `context`, `part`, `path` and `optical` int32 rasters, plus an `index` JSON mapping raster values to IDs.
- `features.json` uses one record per feature: `{"id", "layer", "name", "poly" | "path" + "width", "notes"}`. It keeps overlaps.
- `features.svg` is editable vectors with `id` and `data-layer` attributes.

## Method 5: optics
- `fields.json` gives the name, units and limit of each field.
- `appearance.npz` stores the arrays.
- `*_contact_measurements.json` is the output of `breakdown.py profile --out` and holds one row per across-seam sample.

## Method 6: tonal patches and pyramid
- `tonal_patches.npz` holds `ids`, `area`, `mean_rgb` and `bounds` (x0, y0, x1, y1).
- `tonal_patches.json` holds `{"quantum", "patches", "largest_area", ...}`.
- `pyramid.npz` holds `ll`, then `h{k}`, `v{k}`, `d{k}` and `s{k}` for k = 0..levels-1, plus `raster_sha256`.

## Method 7: mesh
`image_plane.ply` is ASCII, with x, y as pixel coordinates (y negated), z = 0, and RGB vertex colours. Alongside it: `mesh_residual.npz` holds int16 RGB, and `Replay.json` holds `{"vertices", "triangles", "exact_replay"}`.

## Method 8: `plan.json`
```json
{"plate": 27, "feature": "S3.A01", "name": "The Bluefall", "slice": 3, "grid": "F5", "datum_FL": -556,
 "footprints": [{"id": "basin", "poly": [[e, n], ...], "floor": -569}],
 "levels": [{"id": "stair", "from": -556, "to": -569}],
 "connections": [{"from": "N12", "to": "N13", "via": "R07"}],
 "schedule": [{"id": "S3.A01", "text": "13-unit fall into a deep basin"}]}
```
In Area 2, generate this from `paper_map.py` NODES, LINKS, ROOMS and SECTIONS, keeping their IDs.

## Method 9: `Plan_Wire.json`
```json
{"segments": [{"a": [e, n, z], "b": [e, n, z], "kind": "floor|datum|guide|liquid|route"}],
 "camera_seed": {"schematic": true, "control_points": 0}}
```
Once method 13 has run, replace `camera_seed` with the `clean_camera_fit.json` values.

## Method 10: material recipes (`Art_to_Plan.md` plus the `Material_Plan.html` data)
```json
[{"id": "M04", "name": "Gorge walls", "donor_crop": [x0, y0, x1, y1], "donor_rgb": [r, g, b],
  "targets": [{"kind": "wall_segment", "plan": [[e, n], [e, n]], "z": [z0, z1]}, ...],
  "bind": "coordinates|feature:basin", "scan": {"colour": "...", "normal": "...", "roughness": "...", "displacement": "..."},
  "corrections": "remove baked light, keep hue"}]
```

## Method 11: `Modules.json`
```json
{"modules": [{"id": "door_south", "kind": "door", "size": [2.6, 3.2], "origin": [e, n, z], "yaw": 180,
              "faces": [{"id": "door_south.front", "chart": "physical|normalized", "outlines_from": ["K0021", ...]}]}],
 "placements": [{"ref_id": "K0021", "module": "door_south", "face": "front", "uv_poly": [[u, v], ...]}],
 "totals": {"modules": 69, "faces": 77, "placements": 1480, "reference_ids": 863}}
```

## Method 12: `Surface_Transfer.json`
```json
[{"surface": "wall_W_return", "axis": [1, 0, 0], "from": "M04", "status": "observed|inferred", "stops_at": ["opening_P1"]}]
```

## Method 13: second view and camera
- `clean_detail.json` holds `[{"id", "kind": "timber|hoop|tar|ember|crown_joint", "outline", "mapped_to": "module.face"}]`.
- `clean_camera_fit.json` is the output of `breakdown.py camfit`. Each landmark carries a name, its `plan` [e, n, z] and its `image` [u, v].

## Method 14: `Plan_checks.json`
```json
{"route_samples": 300, "passed": 300,
 "probes": [{"id": "door_south_open", "at": [e, n, z], "test": "clear 1.4 x 2.2", "pass": true}],
 "render": {"camera": "clean_camera_fit", "size": [2752, 1536], "comparison": "Views/Clean_Comparison.png"}}
```
