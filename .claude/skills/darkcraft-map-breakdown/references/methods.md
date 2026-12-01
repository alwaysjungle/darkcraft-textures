# The 14 methods, in the user's words

Verbatim from the Map Breakdown Methods bundle. Links into `../../Sources/...` point to the original E: drive project (not bundled); use the file names as the output names. Boards: `../assets/gallery/Methods/NN_*/Board.jpg`.

## 01. Review candidate traces

Board: `assets/gallery/Methods/01_review/Board.jpg`

Use the original pixel coordinates to compare proposed lines against the Bluefall. Keep a closed face where its perimeter is supported. Mark a visible fragment with an open edge and record what remains unresolved. Select a proposal in the review page to see its source crop and decision.

### Worked example

The review queue records 117 candidates. The saved result has 18 traced faces, 11 joints and 19 open edges.

### How to read the result

The candidate overlay is an earlier pass. Each outline in the reviewed layer has a saved decision or trace record.

### Included source files

- [Bluefall review](../../Sources/Plate%2027%20-%20The%20Bluefall/Foundation/Trace_Review.html)
- [Candidate decisions](../../Sources/Plate%2027%20-%20The%20Bluefall/Foundation/Reference/Trace/Candidate_Review.json)
- [Review totals](../../Sources/Plate%2027%20-%20The%20Bluefall/Foundation/Reference/Trace/Review_Readback.json)
- [Reference beside plan](../../Sources/_Area%201%20Reference%20Foundation/Bluefall_Artwork_and_Plan.jpg)

## 02. Read stone outlines and joint widths

Board: `assets/gallery/Methods/02_boundaries/Board.jpg`

Look up the foreground slate face S0130 in the pixel inspector or geometry JSON. Compare its native outline against the filled face ID raster. Read a joint’s path and sample widths from the same JSON. R0005 illustrates the graph of successive dark-band samples.

### Worked example

S0130 spans native x 376–1518 and y 1207–1534. The median of R0005’s widths is 10.19 image pixels.

### How to read the result

An observed dark-band width depends on lighting and perspective. Physical joint depth requires independent measurements.

### Included source files

- [Pixel inspector](../../Sources/Plate%2027%20-%20The%20Bluefall/Foundation/Inspect.html)
- [Stone and joint geometry](../../Sources/Plate%2027%20-%20The%20Bluefall/Foundation/Reference/Trace/geometry.json)
- [Face ID raster](../../Sources/Plate%2027%20-%20The%20Bluefall/Foundation/Reference/Trace/stone_ids.png)

## 03. Read and reconstruct exact pixels

Board: `assets/gallery/Methods/03_pixels/Board.jpg`

In the Charcoal Kiln source at (951, 347), read the exact RGB and byte offset from the decoded image. Use the worked record to connect that position to timber K0021 and tonal patch P64323. Use the standalone Python decoder to restore the original PNG file byte for byte.

### Worked example

The sample is RGB (157, 158, 162), hex #9D9EA2. With zero-based byte addressing, its RGB triplet starts at 2,867,685.

### How to read the result

The decoded raster offset and the compressed PNG file offset are distinct coordinates. The archived program supports inspecting both.

### Included source files

- [Worked record](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Foundation/Full_Translation/Worked_Pixel.json)
- [Standalone reconstruction code](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Foundation/Full_Translation/Signal/plate01_rgb.py)
- [Native pixel inspector](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Foundation/Full_Translation/Inspect.html)

### Reproduce the example

Run from the [Charcoal Kiln translation folder](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Foundation/Full_Translation/). Python 3 runs the command. The decoder uses the standard library.

```powershell
python Signal/plate01_rgb.py pixel 951 347
python Signal/plate01_rgb.py verify
python Signal/plate01_rgb.py restore restored.png
```

## 04. Separate scene regions and feature types

Board: `assets/gallery/Methods/04_layers/Board.jpg`

Inspect the four independent ownership rasters at the same source coordinate. The parent layer records broad scene context. The visible-shape layer records filled physical parts. The open-path and optical layers record traces and lighting features. Use the SVG or feature JSON to recover individual outlines and overlaps.

### Worked example

The full Kiln translation has 506 physical parts or paths and 639 optical records, alongside nine broad context regions.

### How to read the result

A point can lie within overlapping parts. Individual outline files retain the overlaps even when an ID raster stores one value at a given location.

### Included source files

- [Four ownership rasters](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Foundation/Full_Translation/Geometry/labels.npz)
- [Feature IDs and outlines](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Foundation/Full_Translation/Geometry/features.json)
- [Editable SVG](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Foundation/Full_Translation/Geometry/features.svg)
- [Layer toggles in inspector](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Foundation/Full_Translation/Inspect.html)

## 05. Measure texture, brightness and seam appearance

Board: `assets/gallery/Methods/05_optics/Board.jpg`

Read the source-derived luminance, contrast, directional texture and slopes. To examine one seam, sample its brightness along the across-seam direction. The recorded profile samples are taken at quarter-pixel intervals. Use the optical renderings to see where local appearance changes.

### Worked example

The kiln contact analysis records 897 profiles. The board shows one profile with a measurable dark band.

### How to read the result

The relief, normals and warm signal in this pass are image measurements or visualization proxies. Physical position, normals and emissive power need additional inputs.

### Included source files

- [Field definitions and units](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Foundation/Full_Translation/Signal/fields.json)
- [Numeric appearance arrays](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Foundation/Full_Translation/Signal/appearance.npz)
- [Kiln contact samples](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Foundation/Full_Translation/Edits/kiln_contact_measurements.json)
- [Warm signal image](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Foundation/Full_Translation/Signal/warm_signal.png)

## 06. Group tones and retain details across scales

Board: `assets/gallery/Methods/06_color/Board.jpg`

Read the connected tonal patch IDs, bounds, area and mean RGB. Separately, the reversible image pyramid stores horizontal, vertical and diagonal detail coefficients at 12 scales. Decode those coefficients in reverse order to recover the raster.

### Worked example

590,571 connected tonal patches cover the scene pixels. The detail illustration shows one crop at the first pyramid level.

### How to read the result

Tonal patches identify related colors. A timber or stone may contain many patches.

### Included source files

- [Tonal patch array](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Foundation/Full_Translation/Geometry/tonal_patches.npz)
- [Patch definitions](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Foundation/Full_Translation/Geometry/tonal_patches.json)
- [Pyramid archive](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Foundation/Full_Translation/Signal/pyramid.npz)
- [Decoder](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Foundation/Full_Translation/Code/pyramid.py)

### Reproduce the example

Run from the [Charcoal Kiln translation folder](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Foundation/Full_Translation/). Python 3 runs the command. Install NumPy and Pillow for this decoder.

```powershell
python Code/pyramid.py Signal/pyramid.npz --pixel 951 347
python Code/pyramid.py Signal/pyramid.npz --restore restored-pyramid.png
```

## 07. Edit image color with triangles and a residual

Board: `assets/gallery/Methods/07_mesh/Board.jpg`

Open the PLY to inspect the image as a flat triangular mesh. Interpolate RGB from each triangle’s three vertex colors. Add the signed RGB residual to recover the high-frequency difference. Edit a vertex color to change the nearby image while retaining the original fine-detail layer.

### Worked example

The mesh has 25,725 vertices and 51,087 triangles. At (951, 347), triangle 7301 interpolates (152, 157, 161) and the residual adds (5, 1, 1).

### How to read the result

This mesh represents a 2D image plane. Use the module data and Blender scene for metric 3D geometry.

### Included source files

- [Image-plane PLY](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Foundation/Full_Translation/Mesh/image_plane.ply)
- [Signed residual](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Foundation/Full_Translation/Mesh/mesh_residual.npz)
- [Renderer and edit controls](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Foundation/Full_Translation/Code/editable_mesh.py)
- [Verified replay](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Foundation/Full_Translation/Mesh/Replay.json)

### Reproduce the example

Run from the [Charcoal Kiln translation folder](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Foundation/Full_Translation/). Python 3 runs the command. Install NumPy, SciPy, OpenCV and Pillow for this renderer.

```powershell
python Code/editable_mesh.py Mesh --render restored-mesh.png --residual
```

## 08. Resolve layout from plan, profile and section

Board: `assets/gallery/Methods/08_plan/Board.jpg`

Find the Bluefall in Slice 3, square F5. Read the general arrangement for route connections, the detail drawing for the basin and stair footprint, and the profile and section sheets for floor heights and vertical clearance. Follow the written schedule for named features and dimensions.

### Worked example

The written schedule identifies the Bluefall as S3.A01, a 13-unit fall into a deep basin. The registered F5 grid datum is FL −556.

### How to read the result

Use the dimensioned drawings and written plan for geometry. The perspective artwork supplies the intended appearance.

### Included source files

- [Slice 3 arrangement](../../Sources/_Area%201%20Reference%20Foundation/Written%20Plan/drawings/S3-01_GA_plan.png)
- [Slice 3 profile](../../Sources/_Area%201%20Reference%20Foundation/Written%20Plan/drawings/S3-02_profile.png)
- [Slice 3 sections](../../Sources/_Area%201%20Reference%20Foundation/Written%20Plan/drawings/S3-03_sections.png)
- [Bluefall detail](../../Sources/Plate%2027%20-%20The%20Bluefall/Foundation/Plan/Plan_Detail.png)
- [Registered plan data](../../Sources/Plate%2027%20-%20The%20Bluefall/Foundation/Plan/plan.json)

## 09. Inspect spatial wireframe and artwork alignment

Board: `assets/gallery/Methods/09_wire/Board.jpg`

Open the plan comparison and rotate the wireframe. The lines use east, north and elevation coordinates. Identify floor edges, changes of datum, guide heights, the liquid boundary and the route. Compare those lines with the reference to see where the drawing and image compositions diverge.

### Worked example

The Bluefall export contains 264 line segments. Its camera seed is schematic. The JSON records zero fitted control points for this view.

### How to read the result

The Bluefall wire over the image is a schematic perspective comparison. For numerical camera fitting, use Method 13.

### Included source files

- [Rotating plan comparison](../../Sources/Plate%2027%20-%20The%20Bluefall/Foundation/Plan_Compare.html)
- [Plan wire and camera seed](../../Sources/Plate%2027%20-%20The%20Bluefall/Foundation/Plan_Wire.json)
- [Reference and plan notes](../../Sources/Plate%2027%20-%20The%20Bluefall/Foundation/Plan_and_Artwork.md)

## 10. Assign sampled appearance to plan surfaces

Board: `assets/gallery/Methods/10_materials/Board.jpg`

Open the material plan, choose a recipe and inspect its donor pixel and target. Individual wall and floor patches have registered plan coordinates. The fall, basin and stair bind by named feature. Use the bundled scan channels for the relevant lighting, surface and material work.

### Worked example

Five Bluefall recipes cover the resin fall, basin, slab stair, gorge walls and floor slabs. The wall recipe has 11 target segments and the floor recipe has two target patches.

### How to read the result

Sampled RGB includes the light in the reference. The scan colors and roughness channels provide separate material inputs.

### Included source files

- [Material plan](../../Sources/Plate%2027%20-%20The%20Bluefall/Foundation/Material_Plan.html)
- [Recipe bindings and corrections](../../Sources/Plate%2027%20-%20The%20Bluefall/Foundation/Art_to_Plan.md)
- [Poly Haven scan inventory](../../Sources/Plate%2027%20-%20The%20Bluefall/PolyHaven/manifest.json)

## 11. Divide the space into buildable modules

Board: `assets/gallery/Methods/11_modules/Board.jpg`

Open the module viewer and select the south door. Compare its location in the plan, the traced fasteners and straps in the reference, and the same outlines fitted onto the dimensioned door face. Repeat this for a shell sector, course, hoop, floor patch or shaft component.

### Worked example

The plan divides into 69 modules, 77 faces and 1,480 placements from 863 reference IDs. The south door is 2.6 × 3.2 plan units.

### How to read the result

Some faces use a normalized local chart. The compiler records physical dimensions where the plan supplies them and documents donor reuse on other faces.

### Included source files

- [Module viewer](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Foundation/Full_Translation/Modular_Plan/Index.html)
- [Plan-to-face proof](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Foundation/Full_Translation/Modular_Plan/Plan_to_Module.jpg)
- [Module and placement JSON](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Foundation/Full_Translation/Modular_Plan/Modules.json)
- [Editable face coordinates](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Foundation/Full_Translation/Modular_Plan/Module_Faces.svg)

## 12. Carry surfaces around the space

Board: `assets/gallery/Methods/12_continuity/Board.jpg`

Use the transfer specification to orient material and detail along local axes. Carry compatible finishes through adjoining floor patches and corners, stop at actual openings, and mark the unseen returns as inferred. Check the result on the cutaway and north-up route drawing.

### Worked example

The Kiln case includes the main stair into the arena, the chimney toward P1, the Hot Flank tier branch and the shaft down to F5.

### How to read the result

Obscured backs, crowns and undersides use compatible donor material. The dimensioned plan still determines where those surfaces belong.

### Included source files

- [Surface transfer specification](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Foundation/Full_Translation/Surface_Transfer.json)
- [Cutaway render](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Views/Renders/Cutaway.png)
- [North-up route map](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Views/North_Up_Route.png)
- [Standard angle sheet](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Views/Standard_Views.jpg)

## 13. Trace a second reference and fit the camera

Board: `assets/gallery/Methods/13_camera/Board.jpg`

Compare the clean kiln reference with the original view. Trace newly exposed timber faces, hoop strips, tar and embers in native coordinates. Map them onto the curved shell, then fit a perspective camera using the crown, doorway and yard shaft as landmarks.

### Worked example

The clean trace adds 52 measured regions and 11 separately traced crown joints. The horizontal separation between the crown and door fits within roughly nine native-image pixels.

### How to read the result

The fitted camera prioritizes the kiln. Different shaft proportions and threshold height account for visible residuals in the comparison.

### Included source files

- [Clean reference](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Build/Source/data/Clean_Reference.png)
- [Clean detail overlay](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Views/Clean_Detail_Overlay.png)
- [Trace data](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Build/Source/data/clean_detail.json)
- [Landmark overlay](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Build/Source/data/clean_camera_landmarks.png)
- [Camera fit and residuals](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Build/Source/data/clean_camera_fit.json)

## 14. Check the editable build and its route

Board: `assets/gallery/Methods/14_validation/Board.jpg`

Open the saved Blender scene and compare its 3090 render with the clean art. Use the standard camera views to inspect the interior and connections. Read the saved mesh probes for the open door, kiln ports, shaft landing, ladder and walkable spans.

### Worked example

All 300 recorded route samples passed. The clean render is 2752 × 1536. The packed Blender scene and full-size PNGs are included.

### How to read the result

The checks sample the saved static environment. They establish geometry and surveyed clearance at the listed positions.

### Included source files

- [Lossless side-by-side](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Views/Clean_Comparison.png)
- [Saved scene](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Plate%201%20-%20The%20Charcoal%20Kiln.blend)
- [Physical verification](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Build/Checks/Plan_checks.json)
- [Regeneration instructions](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Build/README.md)
