### T1 hard edges: the acceptance measure (interior edges with a normal break above 40°, at most 2% per piece)

| Piece | Interior edges | Normal break above 40°: source GLB | before | plain averaging | soft creases only | after | after, share of interior edges | The method's hard crease edges (share) | Break above 1° after: on them | on the soft crease edges | off the creases | Before: seam edges | of them broken (above 0.1°) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| P01-NW | 143,451 | 0 | 11 (0.008%) | 0 | 0 | 2,686 | **1.87%** | 2,725 (1.90%) | 2,725 | 0 | 0 | 8,858 | 7,780 |
| P01-N | 142,173 | 0 | 44 (0.031%) | 0 | 0 | 2,673 | **1.88%** | 2,701 (1.90%) | 2,701 | 0 | 0 | 10,530 | 10,221 |
| P01-NE | 142,089 | 0 | 34 (0.024%) | 0 | 0 | 2,652 | **1.87%** | 2,699 (1.90%) | 2,699 | 0 | 0 | 8,791 | 8,348 |
| P01-W | 143,922 | 0 | 47 (0.033%) | 0 | 0 | 2,716 | **1.89%** | 2,734 (1.90%) | 2,734 | 0 | 0 | 11,855 | 11,372 |
| P01-C | 145,494 | 0 | 4 (0.003%) | 0 | 0 | 924 | **0.64%** | 934 (0.64%) | 934 | 0 | 0 | 9,307 | 8,078 |
| P01-E | 147,276 | 0 | 18 (0.012%) | 0 | 0 | 2,772 | **1.88%** | 2,798 (1.90%) | 2,798 | 0 | 0 | 7,418 | 6,703 |
| P01-SW | 148,152 | 0 | 22 (0.015%) | 0 | 0 | 2,772 | **1.87%** | 2,814 (1.90%) | 2,814 | 0 | 0 | 7,464 | 6,861 |
| P01-S | 146,178 | 0 | 65 (0.044%) | 0 | 0 | 2,734 | **1.87%** | 2,777 (1.90%) | 2,777 | 0 | 0 | 13,249 | 11,190 |
| P01-SE | 145,035 | 0 | 0 (0.000%) | 0 | 0 | 2,720 | **1.88%** | 2,755 (1.90%) | 2,755 | 0 | 0 | 8,264 | 5,719 |
| P01-ROOF | 141,993 | 0 | 136 (0.096%) | 0 | 0 | 2,673 | **1.88%** | 2,697 (1.90%) | 2,697 | 0 | 0 | 5,396 | 5,362 |
| P01-FLOOR | 147,777 | 0 | 665 (0.450%) | 0 | 0 | 2,773 | **1.88%** | 2,807 (1.90%) | 2,807 | 0 | 0 | 3,904 | 3,387 |
| husk (dressing, both husks share this mesh) | 42,762 | 0 | 0 (0.000%) | 0 | 0 | 0 | **0.00%** | 0 (0.00%) | 0 | 0 | 0 | 3,274 | 14 |

All pieces within the limit after (the husk alone here; the whole dressing in T1w): True. Every hard edge lies on a real crease, where the method put it (plate01_creases.pick_hard: up to 1.9% of the piece's interior edges, spent where one shared normal would shade worst); the soft creases and the rest of the surface, UV seams included, carry one normal per position. Before, the hard edges were made by the kit's export at UV seams, where the source GLBs have none; the facets were not hard edges at all (T2 measures them).

### T1w the whole dressing as one piece (try 2): every node with a mesh, each instance as drawn

| Kind | Instances | Interior edges: before step 5 | try 1 | now | Normal break above 40°: before step 5 | try 1 | now | Largest break now | Turn along an edge p50/p90/p99: before step 5 | try 1 | now |
|---|---|---|---|---|---|---|---|---|---|---|---|
| amber fungus cap | 10 | 2,340 | 2,340 | 13,200 | 826 | 826 | **0** | 0° | 0/0/0 | 0/0/0 | 9.5/39.06/53.84 |
| brass peg | 14 | 588 | 588 | 2,016 | 336 | 336 | **0** | 0° | 0/0/0 | 0/0/0 | 43.55/57.98/58.41 |
| brass wire | 14 | 420 | 420 | 1,512 | 252 | 252 | **0** | 0° | 0/0/0 | 0/0/0 | 43.29/66.96/67.67 |
| candle stub | 12 | 1,080 | 1,080 | 4,608 | 384 | 384 | **0** | 0° | 0/0/0 | 0/0/0 | 25.72/33.19/36.31 |
| clay post | 2 | 36 | 36 | 564 | 24 | 24 | **0** | 0° | 0/0/0 | 0/0/0 | 29.66/39.53/41.15 |
| flame | 12 | 2,520 | 2,520 | 2,520 | 0 | 0 | **0** | 0° | 0/0/0 | 0/0/0 | 35.27/37.17/51.26 |
| hanging roots | 1 | 12,708 | 12,708 | 12,708 | 0 | 0 | **0** | 0° | 26.84/56.06/70.78 | 26.84/56.06/70.78 | 26.84/56.06/70.78 |
| husk | 2 | 85,524 | 85,524 | 85,524 | 0 | 0 | **0** | 0° | 12.5/50.82/117.17 | 9.13/27.9/67.47 | 9.13/27.9/67.47 |
| **whole dressing, every instance** | 67 | 105,216 | 105,216 | 122,652 | 1,822 (1.73%) | 1,822 (1.73%) | **0 (0.00%)** | 0° | 12.42/51.01/110.75 | 9.24/33.79/67.59 | 10.75/38.47/66.96 |
| **whole dressing, each mesh once** | 66 | 62,454 | 62,454 | 79,890 | 1,822 (2.92%) | 1,822 (2.92%) | **0 (0.00%)** | 0° | – | – | – |

The whole dressing within the limit now: True (both counts at most 2%); try 1: False. The same tool measured all three kits (normal_breaks_before_whole.json: the kit as step 4 left it; normal_breaks_try1_whole.json: try 1's kit; normal_breaks_after.json: now). Interior edges grow where the props' rims were rounded and the fungus caps remade (T6). The two husks share one mesh: 'each mesh once' counts it once, 'every instance' twice. A flat-shaded face's normal does not turn along its own edges, so the props' turn was 0 before: all of their shading change was in the breaks. Now each round is shaded smooth over its few sides, so along an edge round the ring the normal turns by the angle between neighbouring sides: 22.5° on the candle stubs (16 sides), 45° on the brass pegs (8), 60° on the brass wires (6), a little more where a rim's bevel turns too. That turn is the round itself, drawn as one blended tone where flat shading drew each side as its own facet; the outline stays a polygon of those sides (carried to step 50). The hanging roots are the art's traced strands as relief ribbons (plate01_blender.py: a 2 px grid inflated toward the plate camera by each point's distance to the strand's edge), so their surface turns from facing the camera to edge-on within a strand's few pixels: that turn is their shape, and step 5 left them as they were (same shape, same normals).

### T2 facets: how far the shading normal turns along one edge (degrees)

| Piece | Turn p50/p90/p99: source GLB | before | plain averaging | soft creases only | after | guard (left off) | Edges turning more than 20°: source GLB | before | plain averaging | soft creases only | after | guard (left off) | Dihedral p50/p90/p99 (the shape; before = after) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| P01-NW | 9.61/40.88/91.23 | 10.05/41/90.81 | 4.94/17.01/30.53 | 4.32/22.81/57.18 | 4.22/20.49/56.24 | 5.11/18.89/48.03 | 27.8% | 28.1% | 6.5% | 11.7% | 10.3% | 8.8% | 10.06/59.18/116.7 (=) |
| P01-N | 7.03/37.4/84.1 | 8.41/37.43/84.1 | 4.35/16.45/30.29 | 3.63/22.68/62.44 | 3.53/20.01/62.67 | 4.4/17.29/37.08 | 22.8% | 24.3% | 6.0% | 11.4% | 10.0% | 7.1% | 7.83/47.09/106.54 (=) |
| P01-NE | 9.81/46.22/114.27 | 9.94/47.01/114.87 | 4.9/18.2/35.4 | 4.46/26.32/58.03 | 4.31/24.27/59.71 | 4.98/20.36/75.89 | 28.7% | 29.2% | 8.1% | 14.1% | 13.0% | 10.3% | 9.88/59.47/125.02 (=) |
| P01-W | 10.39/42.78/111.38 | 10.4/43.67/112.01 | 4.48/18.26/37.09 | 4.01/24.28/66.13 | 3.88/20.19/55.69 | 4.7/21.47/68.49 | 28.8% | 28.9% | 8.1% | 12.5% | 10.1% | 11.3% | 10.15/64.32/127.28 (=) |
| P01-C | 15.47/56.9/114.21 | 15.48/56.95/114.25 | 7.41/25.17/48.85 | 7.36/26.06/55.38 | 7.34/25.69/51.82 | 7.78/31.78/89.98 | 40.6% | 40.6% | 16.5% | 17.2% | 16.9% | 21.1% | 15.82/68.54/123.93 (=) |
| P01-E | 10.09/42.04/101.62 | 9.98/42.32/100.68 | 5.24/18.64/35.46 | 4.92/23.73/70.5 | 4.79/22.24/66.34 | 5.3/19.58/48.93 | 28.3% | 28.1% | 8.4% | 12.8% | 11.8% | 9.5% | 9.53/52.85/108.99 (=) |
| P01-SW | 9.23/41.47/90.98 | 9.29/40.61/90.86 | 4.45/16.43/31.18 | 4.04/23.3/58.29 | 3.99/22.1/60.25 | 4.58/17.8/43.03 | 27.2% | 26.6% | 6.1% | 12.0% | 11.3% | 7.8% | 11.36/60.64/121.43 (=) |
| P01-S | 8.52/39.38/86.01 | 8.74/39.03/86.1 | 3.39/14.42/29.93 | 3.02/18.66/54.17 | 2.94/15.18/49.83 | 3.66/18.71/70.42 | 26.3% | 25.7% | 4.7% | 9.3% | 6.7% | 9.0% | 10.1/66.66/125.75 (=) |
| P01-SE | 8/41.09/95.64 | 8.05/40.95/95.37 | 3.7/16.33/31.35 | 3.18/24.37/60.82 | 3.1/22.31/62.55 | 3.92/18.55/50.67 | 25.5% | 25.5% | 6.0% | 12.1% | 11.2% | 8.6% | 9.78/66.97/124.67 (=) |
| P01-ROOF | 8.13/33.81/87 | 6.88/36.43/91.71 | 4.55/15.56/30.75 | 4.13/24.84/64.78 | 4.07/21.95/63.02 | 4.57/16.07/33.17 | 20.8% | 22.1% | 5.3% | 12.2% | 11.0% | 6.0% | 4.07/34.44/112.81 (=) |
| P01-FLOOR | 9.54/55.18/102.55 | 8.07/46.7/99.94 | 3.63/16.27/31.41 | 2.99/19.9/65.79 | 2.94/17.08/61.09 | 3.61/17.99/43.96 | 32.8% | 27.9% | 6.1% | 10.0% | 8.2% | 8.2% | 2.66/30.97/110.59 (=) |
| husk (dressing, both husks share this mesh) | 12.5/50.82/117.1 | 12.5/50.82/117.1 | 9.13/27.9/67.44 | 9.13/27.9/67.44 | 9.13/27.9/67.44 | 9.19/30.87/87.02 | 34.6% | 34.6% | 18.2% | 18.2% | 18.2% | 19.5% | 9.64/47.29/99.51 (=) |

Source GLB columns are measured in the source's own frame (the kit scales each source unevenly to fit, which changes angles a little), so compare them loosely. Over the whole surface "after" turns more than the plain averaging at p90 and p99: those are the edges at the real creases, which now keep their turn by design; T2c splits them off.

### T2c the real creases (plate01_creases.py), and the facet measure apart from them

| Piece | Crease lines | Crease edges (share of interior edges) | Total length | Their dihedral p50/p90 | Turn along the edges off the creases p50/p90/p99: before | plain averaging | soft creases only | after | off the creases, edges turning more than 20°: before | plain averaging | soft creases only | after |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| P01-NW | 621 | 4,411 (3.1%) | 480.1 m | 72.29/106.64 | 8.23/33.44/77.58 | 4.08/14.42/26.43 | 3.42/13.4/26.81 | 3.42/13.4/26.81 | 22.2% | 3.7% | 3.3% | 3.3% |
| P01-N | 447 | 5,145 (3.6%) | 353.8 m | 77.29/105.1 | 6.74/29.73/73.64 | 3.41/13.92/27.1 | 2.78/12.61/26.26 | 2.78/12.61/26.26 | 18.2% | 3.5% | 3.0% | 3.0% |
| P01-NE | 715 | 5,218 (3.7%) | 549 m | 66.41/101.15 | 8.11/40.34/116.01 | 4.08/15.83/34.02 | 3.38/14.94/34.22 | 3.38/14.94/34.22 | 24.0% | 5.8% | 5.4% | 5.4% |
| P01-W | 489 | 3,852 (2.7%) | 386.2 m | 75.39/115.74 | 8.76/35.92/92.87 | 3.75/14.87/30.92 | 3.3/14.17/31.94 | 3.3/14.17/31.94 | 23.7% | 4.9% | 4.8% | 4.8% |
| P01-C | 97 | 934 (0.6%) | 52.4 m | 61.03/91.34 | 15.27/56.47/114.24 | 7.28/24.85/48.53 | 7.15/24.73/48.4 | 7.15/24.73/48.4 | 40.1% | 16.1% | 15.9% | 15.9% |
| P01-E | 552 | 4,644 (3.1%) | 397.2 m | 74.91/106.29 | 8.49/35/84.15 | 4.5/16.55/31.14 | 4.07/15.99/30.54 | 4.07/15.99/30.54 | 23.2% | 6.0% | 5.6% | 5.6% |
| P01-SW | 848 | 5,539 (3.7%) | 633.5 m | 68.57/115.69 | 7.53/31.57/76.49 | 3.63/13.19/26.25 | 3.15/11.97/26.3 | 3.15/11.97/26.3 | 20.1% | 3.2% | 2.8% | 2.8% |
| P01-S | 502 | 3,636 (2.5%) | 413.8 m | 74.93/114.4 | 7.33/32.53/78.14 | 2.86/11.8/24.53 | 2.49/10.62/24.29 | 2.49/10.62/24.29 | 21.0% | 2.4% | 2.1% | 2.1% |
| P01-SE | 829 | 5,268 (3.6%) | 640.9 m | 74.2/112.66 | 5.93/30.02/80.48 | 2.77/12.69/25.83 | 2.3/10.97/25.65 | 2.3/10.97/25.65 | 17.8% | 2.8% | 2.4% | 2.4% |
| P01-ROOF | 781 | 6,754 (4.8%) | 949.9 m | 70.9/120.88 | 5.02/23.22/61.37 | 3.74/12.43/24.95 | 3.24/10.51/22.96 | 3.24/10.51/22.96 | 12.6% | 2.6% | 1.7% | 1.7% |
| P01-FLOOR | 465 | 3,746 (2.5%) | 401.2 m | 73.5/119.55 | 6.45/38.08/90.03 | 2.93/13.62/27.35 | 2.38/11.04/25.21 | 2.38/11.04/25.21 | 22.2% | 3.6% | 2.4% | 2.4% |
| husk (dressing, both husks share this mesh) | 0 | 0 | 0 m | – | 12.5/50.82/117.1 | 9.13/27.9/67.44 | 9.13/27.9/67.44 | 9.13/27.9/67.44 | 34.6% | 18.2% | 18.2% | 18.2% |

"Off the creases": edges with neither end on a crease (hard or soft), the surfaces. Off the creases "after" equals "soft creases only": the hard creases change only the normals of the corners on them.

### T2d the hard and the soft creases: how much of each crease's turn the shading keeps

| Piece | Hard crease edges (share of interior edges) | their dihedral p50/p90 | shading turn across p50/p90: before | plain averaging | soft creases only | after | Soft crease edges | their dihedral p50/p90 | shading turn across p50/p90: before | plain averaging | soft creases only | after |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| P01-NW | 2,725 (1.90%) | 77.85/110.67 | 70.62/104.45 | 26.41/50.72 | 56.48/92.26 | **67.49/103.93** | 1,686 | 62.36/96.83 | 60.71/94.03 | 23.07/45.45 | 45.81/85.81 | 51.29/87.5 |
| P01-N | 2,701 (1.90%) | 79.29/108.78 | 56.05/92.01 | 20.33/46.71 | 48.25/86.6 | **65.88/97.52** | 2,444 | 74.43/101.51 | 42.02/87.67 | 22.45/42.12 | 48.22/82.84 | 53.62/94.34 |
| P01-NE | 2,699 (1.90%) | 66.44/97.54 | 63.04/93.25 | 21.77/49.57 | 47.02/89.87 | **54.81/91.29** | 2,519 | 66.39/104.7 | 42.46/98.22 | 14.51/42.39 | 33.91/86.6 | 38.79/89.49 |
| P01-W | 2,734 (1.90%) | 81.59/121.3 | 83.77/156.14 | 33.27/68.6 | 72.03/124.72 | **75.55/116.34** | 1,118 | 60.39/96.74 | 55.56/121.36 | 23.21/50.41 | 46.32/91.01 | 50.09/91.71 |
| P01-C | 934 (0.64%) | 61.03/91.34 | 65.61/109.98 | 28.75/60.6 | 55.71/100.74 | **59.65/96.36** | 0 | – | – | – | – | – |
| P01-E | 2,798 (1.90%) | 78.65/110.15 | 62.59/113.46 | 21.68/48.28 | 54.84/95.96 | **65.14/109.53** | 1,846 | 67.87/99.04 | 54.98/116.57 | 24.09/50.91 | 54.29/103.22 | 59.98/114.5 |
| P01-SW | 2,814 (1.90%) | 74.89/124.36 | 66.03/107.34 | 22.42/50.24 | 49.02/90.93 | **63.84/101.25** | 2,725 | 64.17/101.01 | 47.57/98.21 | 18.8/46.87 | 38.8/84.41 | 45.6/88.94 |
| P01-S | 2,777 (1.90%) | 77.75/116.51 | 62.38/95.58 | 21.09/51.38 | 55.72/91.3 | **69.52/107.3** | 859 | 66.28/102.59 | 42.11/88.71 | 12.53/38.78 | 30.67/75.12 | 32.86/88.64 |
| P01-SE | 2,755 (1.90%) | 85.13/119.24 | 71.98/110.23 | 24.34/51.22 | 56.14/95.22 | **69.72/105.7** | 2,513 | 64.35/99.78 | 54.52/93.53 | 18.79/44.59 | 41.09/85.84 | 45.71/88.36 |
| P01-ROOF | 2,697 (1.90%) | 87.2/132.46 | 68.9/127.88 | 22.4/52.34 | 55.93/113.77 | **71.28/122.4** | 4,057 | 63.11/103.87 | 49.12/103.78 | 17.53/42.45 | 40.74/85.44 | 44.98/97.11 |
| P01-FLOOR | 2,807 (1.90%) | 78.34/124.37 | 71.98/115.79 | 23.46/49.98 | 57.31/96.23 | **74.9/123.73** | 939 | 60.84/96.66 | 64.36/105.88 | 17.28/39.86 | 44.65/79.75 | 51.02/100.9 |
| husk (dressing, both husks share this mesh) | 0 | – | – | – | – | – | 0 | – | – | – | – | – |

"Shading turn across": the angle between the normals at the far corners of the crease edge's two triangles, one triangle each side; the crease's own dihedral is what a perfectly crisp crease shows. Before, the turn was large everywhere because the normals followed every facet (T2). The method's hard and soft crease edges are decided by the geometry (plate01_creases.pick_hard), so they are the same edges in every column. The soft creases turn a little more after than with every crease soft: where a soft crease meets a hard one, the corners on the hard crease carry their own side's normal instead of one shared by both sides.

### T2e the fix after export 8: a hard crease's side normals take nothing from the shared normal at a hard line's ends

| Piece | Side wedges (the two sides of the hard creases) | of them turned more than 20° from their own faces by the averaging: export 8 | now | Corners of triangles over 100 cm² more than 45° from their own triangle, at side wedges: export 8 | now | at any wedge: export 8 | now | Corners whose normal changed (above 0.01°) | of them off the creases |
|---|---|---|---|---|---|---|---|---|---|
| P01-NW | 4,422 | 1,030 | **183** | 14 | **7** | 370 | 374 | 14,612 of 286,902 | 0 |
| P01-N | 4,403 | 972 | **139** | 1 | **0** | 21 | 20 | 13,667 of 284,346 | 0 |
| P01-NE | 4,185 | 989 | **136** | 15 | **13** | 213 | 219 | 16,546 of 284,178 | 0 |
| P01-W | 4,623 | 852 | **130** | 15 | **10** | 316 | 312 | 12,701 of 287,844 | 0 |
| P01-C | 1,675 | 118 | **61** | 0 | **0** | 0 | 0 | 3,543 of 290,988 | 0 |
| P01-E | 4,533 | 1,027 | **145** | 4 | **0** | 97 | 96 | 15,364 of 294,552 | 0 |
| P01-SW | 4,281 | 1,301 | **137** | 28 | **7** | 502 | 498 | 18,057 of 296,304 | 0 |
| P01-S | 4,839 | 769 | **255** | 21 | **22** | 233 | 239 | 11,398 of 292,356 | 0 |
| P01-SE | 4,283 | 1,364 | **172** | 31 | **9** | 675 | 669 | 16,882 of 290,070 | 0 |
| P01-ROOF | 4,207 | 1,215 | **103** | 46 | **2** | 418 | 382 | 14,515 of 283,986 | 0 |
| P01-FLOOR | 4,641 | 915 | **207** | 7 | **0** | 62 | 55 | 14,154 of 295,554 | 0 |
| husk (dressing, both husks share this mesh) | 0 | 0 | **0** | 0 | **0** | 0 | 0 | 0 of 85,524 | 0 |

C18, the dark side of the 82° hard crease under the boulder (P01-W, the wedge whose two largest triangles are 255.7 and 128.5 cm²): its normal was 42.9° and 42.8° from those triangles in export 8, turned 35.9° by the averaging toward the lit side; now 7.1° and 6.9° (turned 0°). The side wedges still turned more than 20° average along their crease with side wedges of their own side only. Of the 2,864 corners still more than 45° from a big triangle (all pieces), 2,133 are off the creases and 1,208 were that far already with their own faces' mean, before any averaging: points of the surface sharper than one normal can follow.

### T2b corners shaded as facing away (vertex normal more than 90° from its own triangle), and the guard that was tried

| Piece | Source GLB | before | unsmoothed (the builder's wedges before averaging) | plain averaging | soft creases only | after | Triangles with such a corner, after: share of the surface area | their median area / all triangles' median | Guard on the plain averaging (left off): corners facing away | positions it moved | their turn p50/p90/max | surface it re-shaded (triangles touching a moved position) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| P01-NW | 1.00% | 0.97% | 0.41% | 0.90% | 0.83% | 0.80% | 0.41% | 0.503 | 0.17% | 1,822 of 47,737 | 13.2°/49.5°/162° | 4.0% |
| P01-N | 0.69% | 0.66% | 0.23% | 0.41% | 0.42% | 0.41% | 0.29% | 0.503 | 0.14% | 709 of 47,317 | 15.2°/70.1°/168.2° | 2.0% |
| P01-NE | 1.32% | 1.34% | 0.68% | 1.11% | 1.16% | 1.16% | 0.47% | 0.349 | 0.40% | 1,802 of 47,145 | 17.8°/74.7°/171.6° | 2.6% |
| P01-W | 1.48% | 1.48% | 0.64% | 1.27% | 1.21% | 1.19% | 0.64% | 0.442 | 0.28% | 2,412 of 47,810 | 15.6°/62.2°/172.6° | 5.2% |
| P01-C | 1.81% | 1.81% | 0.94% | 2.29% | 2.30% | 2.30% | 1.42% | 0.668 | 0.36% | 4,096 of 48,154 | 17.7°/61.1°/165.8° | 9.3% |
| P01-E | 1.01% | 0.91% | 0.26% | 0.56% | 0.51% | 0.51% | 0.30% | 0.448 | 0.08% | 1,116 of 49,024 | 14.2°/59.1°/144.8° | 2.6% |
| P01-SW | 1.16% | 1.09% | 0.36% | 0.61% | 0.61% | 0.60% | 0.25% | 0.389 | 0.11% | 1,368 of 49,330 | 12.9°/55.8°/162.3° | 2.9% |
| P01-S | 1.28% | 1.26% | 0.65% | 1.36% | 1.27% | 1.25% | 0.57% | 0.554 | 0.26% | 2,844 of 48,602 | 16.8°/60.7°/170° | 6.8% |
| P01-SE | 1.42% | 1.40% | 0.55% | 1.11% | 0.99% | 0.99% | 0.67% | 0.584 | 0.15% | 2,361 of 48,283 | 12°/44.7°/167.5° | 6.4% |
| P01-ROOF | 0.30% | 0.51% | 0.11% | 0.36% | 0.25% | 0.24% | 0.11% | 0.29 | 0.00% | 725 of 47,331 | 9.1°/27.7°/88.1° | 1.4% |
| P01-FLOOR | 0.39% | 0.56% | 0.16% | 1.17% | 0.78% | 0.77% | 0.16% | 0.315 | 0.01% | 2,209 of 49,257 | 12.3°/31.4°/124.3° | 2.1% |
| husk (dressing, both husks share this mesh) | 0.84% | 0.84% | 0.40% | 0.92% | 0.92% | 0.92% | 0.43% | 0.306 | 0.10% | 483 of 14,162 | 21.5°/73.8°/142.2° | 3.2% |

"Unsmoothed" is the builder's own count (kit.json); the other columns are measured on the GLBs.

### T3 tangents (none were exported before this step)

| Piece | Exported by MikkTSpace: not perpendicular to the normal (abs(t · n) above 0.001) | of them, at vertices whose triangles all have zero UV area | largest abs(t · n) | After the fix: not perpendicular | largest abs(t · n) | Length error, largest | Handedness values |
|---|---|---|---|---|---|---|---|
| P01-NW | 5 | 5 | 0.66579 | 0 | 0.00014 | 8e-05 | -1, 1 |
| P01-N | 15 | 15 | 0.6246 | 0 | 0.00013 | 8e-05 | -1, 1 |
| P01-NE | 35 | 35 | 0.92326 | 0 | 0.00013 | 8e-05 | -1, 1 |
| P01-W | 20 | 20 | 0.99417 | 0 | 0.00014 | 8e-05 | -1, 1 |
| P01-C | 7 | 7 | 0.50639 | 0 | 0.00014 | 8e-05 | -1, 1 |
| P01-E | 17 | 17 | 0.92478 | 0 | 0.00014 | 8e-05 | -1, 1 |
| P01-SW | 19 | 19 | 0.73119 | 0 | 0.00014 | 8e-05 | -1, 1 |
| P01-S | 11 | 11 | 0.99923 | 0 | 0.00014 | 8e-05 | -1, 1 |
| P01-SE | 14 | 14 | 0.99294 | 0 | 0.00013 | 8e-05 | -1, 1 |
| P01-ROOF | 1 | 1 | 0.2485 | 0 | 0.00013 | 8e-05 | -1, 1 |
| P01-FLOOR | 2 | 2 | 0.50152 | 0 | 0.00013 | 8e-05 | -1, 1 |
| husk (dressing, both husks share this mesh) | 0 (the whole GLB: 65 of its 66 primitives carry tangents; the 66th, the hanging roots, has no UVs, so no tangents and no normal map) | 0 | 0.00014 | 0 | 0.00014 | 8e-05 | 1 |

The fix (plate01_glb_tangents.py) runs on every GLB as the builder writes it, and records what it found (kit.json, here kit_shading_record.json).

### T4 the same shape, UVs and textures (before against after, every mesh of every GLB)

| File | Meshes | Same triangles, positions, winding and UVs | of them, meshes other than the coded props | Coded props (reshaped by try 2, T6) | Images | Identical images | Attributes added | Bytes before | Bytes after |
|---|---|---|---|---|---|---|---|---|---|
| P01-C.glb | 1 | 1 | 1 of 1 | 0 | 3 | 3 | TANGENT | 4,180,732 | 5,137,068 |
| P01-DRESSING.glb | 66 | 2 | 2 of 2 | 64 | 8 | 8 | TANGENT | 15,588,652 | 16,177,684 |
| P01-E.glb | 1 | 1 | 1 of 1 | 0 | 3 | 3 | TANGENT | 3,379,764 | 4,350,968 |
| P01-FLOOR.glb | 1 | 1 | 1 of 1 | 0 | 3 | 3 | TANGENT | 12,588,456 | 13,557,148 |
| P01-N.glb | 1 | 1 | 1 of 1 | 0 | 3 | 3 | TANGENT | 3,351,932 | 4,258,176 |
| P01-NE.glb | 1 | 1 | 1 of 1 | 0 | 3 | 3 | TANGENT | 3,500,988 | 4,465,772 |
| P01-NW.glb | 1 | 1 | 1 of 1 | 0 | 3 | 3 | TANGENT | 3,425,420 | 4,356,012 |
| P01-ROOF.glb | 1 | 1 | 1 of 1 | 0 | 3 | 3 | TANGENT | 3,192,124 | 4,110,048 |
| P01-S.glb | 1 | 1 | 1 of 1 | 0 | 3 | 3 | TANGENT | 3,750,804 | 4,681,192 |
| P01-SE.glb | 1 | 1 | 1 of 1 | 0 | 3 | 3 | TANGENT | 3,366,956 | 4,318,224 |
| P01-SW.glb | 1 | 1 | 1 of 1 | 0 | 3 | 3 | TANGENT | 3,515,080 | 4,494,808 |
| P01-W.glb | 1 | 1 | 1 of 1 | 0 | 3 | 3 | TANGENT | 3,788,348 | 4,720,400 |

Every mesh but the coded props the same shape: True. All images identical: True. Total bytes: 63,629,256 before, 74,627,500 after.

### T5 watertight, before and after (plate01_kit_watertight.py: step 4's evidence watertight_lod0.json against watertight_after.json, the builder's check of this export)

| Piece | Open edges | Non-manifold edges | Winding flips | Near misses under 0.1 mm | Vertices: before | after | Duplicated in every attribute: before | after |
|---|---|---|---|---|---|---|---|---|
| P01-C | 0 | 0 | 0 | 0 | 58,244 | 58,750 | 6 | 573 |
| P01-E | 0 | 0 | 0 | 0 | 56,788 | 58,089 | 2 | 1,567 |
| P01-FLOOR | 0 | 0 | 0 | 0 | 53,235 | 55,668 | 0 | 0 |
| P01-N | 0 | 0 | 0 | 0 | 59,124 | 58,293 | 6 | 3,612 |
| P01-NE | 0 | 0 | 0 | 0 | 56,591 | 57,824 | 3 | 1,479 |
| P01-NW | 0 | 0 | 0 | 0 | 57,403 | 57,653 | 8 | 2,422 |
| P01-ROOF | 0 | 0 | 0 | 0 | 52,804 | 54,323 | 0 | 999 |
| P01-S | 0 | 0 | 0 | 0 | 64,284 | 62,236 | 33 | 5,295 |
| P01-SE | 0 | 0 | 0 | 0 | 57,111 | 57,889 | 49 | 2,144 |
| P01-SW | 0 | 0 | 0 | 0 | 57,129 | 58,494 | 2 | 1,375 |
| P01-W | 0 | 0 | 0 | 0 | 61,418 | 60,360 | 7 | 3,785 |
| P01-DRESSING: doll husk H1 (Tripo husk) | 0 | 0 | 0 | 0 | 17,720 | 17,720 | 0 | 0 |
| P01-DRESSING: the 64 coded props (try 2) | 0 | 0 | 0 | 0 | 8,376 | 10,432 | – | 0 |

All closed after: True; every coded prop closed: True (the watertight check holds the structural pieces and the husk to it; the props are measured all the same). Vertex counts move both ways: the hard edges give each side its own vertex at the positions they split (kit_shading_record.json, positions_split), while mesh vertices whose corners carried different normals before now carry one and are written as one. Duplicated in every attribute: separate mesh vertices at one position (the exporter keeps separate mesh vertices apart) that now match in every attribute, because each carries its position's one normal; they draw exactly as one vertex would. Merging them would save up to 8.5% of a piece's vertices (carried to step 97).

### T6 the coded props (try 2): rims rounded, fungus caps remade, one normal per position (props_shading.py, kit.json shading_normals.props)

| Kind | Objects | Change | Triangles before | after | Breaks above 40°, now (largest break) | Exported normal against one recomputed per position, largest | Surface moved, mm: after to before, largest | before to after, largest | Lowest point moved, mm | Plan centre moved, mm |
|---|---|---|---|---|---|---|---|---|---|---|
| amber fungus cap | 10 | remade: 4 rings a face, a 4-segment lip; wave 1.9->0.3 cm, 2.0->0.5 cm, 1.9->0.6 cm, 1.9->0.8 cm, 1.9->1.5 cm, 2.0->0.8 cm, 1.9->0.8 cm, 1.9->0.8 cm, 2.0->1.2 cm, 2.0->1.9 cm | 1,560 | 8,800 | 0 (0°) | 0.0044° | 33.12 | 40.74 | 25.1 | 11.61 |
| brass peg | 14 | bevel 2 mm, 2 segments, on 16 rim edges each; 2 caps poked | 392 | 1,344 | 0 (0°) | 0.0035° | 0.59 | 0.86 | 0 | 0 |
| brass wire | 14 | bevel 1.5 mm, 2 segments, on 12 rim edges each; 2 caps poked | 280 | 1,008 | 0 (0°) | 0.0032° | 0.44 | 0.67 | 0.5 | 0 |
| candle stub | 12 | bevel 4 mm, 3 segments, on 32 rim edges each; 2 caps poked | 720 | 3,072 | 0 (0°) | 0.004° | 1.27 | 1.91 | 0.2 | 0 |
| clay post | 2 | bevel 15 mm, 3 segments, on 12 rim edges each | 24 | 376 | 0 (0°) | 0.0037° | 6.53 | 11.32 | 0 | 0 |
| flame | 12 | smoothed only (its node scale moved into the mesh) | 1,680 | 1,680 | 0 (0°) | 0.0041° | 0 | 0 | 0 | 0 |

"Surface moved": points on one surface (vertices, edge midpoints, triangle centroids) to the nearest point of the other, in world space. For a rounded rim the most is the old corner to the round, about 0.41 of the bevel width (0.73 at a box corner, where three edges meet). The fungus caps were remade, so their whole top and bottom moved (the old faces were fans of slivers across a wavy rim; the new ones are smooth, their wave lowered as listed), and then each was moved back to the gap from the rock it had (T7: up to 17.1 mm), so their lowest point and plan centre moved as well; the candle stubs moved back by up to 0.14 mm. "Lowest point" and "plan centre": in kit space, the lowest z and the middle of the x, y extent.

### T7 the coded props' contacts, try 1's kit against this kit (props_contact.py, exact gaps; the builder's moves from kit.json shading_normals.props)

| Kind | Objects | Rests on | Contacts | Gap, largest: try 1 | now | Grew by, largest | Shrank by, largest | Touching (gap at most 1 mm): try 1 | now | Came loose | The builder kept the gap by moving |
|---|---|---|---|---|---|---|---|---|---|---|---|
| amber fungus cap | 10 | rock | 10 | 358.11 mm | 358.11 mm | 0 mm | 0 mm | 3 | 3 | none | 8 of 10, up to 17.1 mm |
| brass peg | 14 | clay post | 14 | 8 mm | 8 mm | 0 mm | 0 mm | 0 | 0 | none | not moved (not on RESTS_ON) |
| brass wire | 14 | brass peg | 28 | 0 mm | 0 mm | 0 mm | 0 mm | 28 | 28 | none | 0 of 28, up to 0 mm |
| candle stub | 12 | rock | 12 | 5.72 mm | 5.8 mm | 0.08 mm | 0 mm | 0 | 0 | none | 3 of 12, up to 0.14 mm |
| clay post | 2 | rock | 2 | 0 mm | 0 mm | 0 mm | 0 mm | 2 | 2 | none | not moved (not on RESTS_ON) |
| flame | 12 | candle stub | 12 | 0 mm | 0 mm | 0 mm | 0 mm | 12 | 12 | none | 0 of 12, up to 0 mm |

Came loose (touching in try 1, a gap over 1 mm now): none. The largest growth of any gap: 0.08 mm (C2 candle stub.002). "Gap": the exact smallest distance between the prop's triangles and those of what it rests on (plate01_mesh_gap.mesh_gap): vertex to triangle both ways, edge to edge, and 0 where an edge passes through a triangle (the flames stand in their candles' tops, the wires pass through the pegs about 6 cm from their tips, the clay posts stand in the floor). Fungus caps, candle stubs and clay posts against the rock's triangles near them; flames against the candle stubs, brass pegs against the clay posts, and each end of each brass wire against the pegs within 15 cm of that end's tip. The builder measures the same way before and after rounding, and moves a prop back only by what the change added. The fungus caps that stand off the rock, the pegs 8 mm off their posts and the candles a few mm above the rock did so before step 5 and still do: carried to step 81 (seat every prop).

### T8 try 1's kit against this kit, every GLB (try1_vs_try2_glbs.py)

| File | Meshes | Byte-identical | Changed: coded props | other meshes | what changed in them | Images identical | Bytes: try 1 | now |
|---|---|---|---|---|---|---|---|---|
| P01-C.glb | 1 | 1 | 0 | 0 | – | 3 of 3 | 5,137,068 | 5,137,068 |
| P01-DRESSING.glb | 66 | 1 | 64 | 1 | doll husk H1 (Tripo husk) and doll husk H2 (Tripo husk): TANGENT 2 of 17,720 vertices, up to 0.0053° | 8 of 8 | 15,932,748 | 16,177,684 |
| P01-E.glb | 1 | 1 | 0 | 0 | – | 3 of 3 | 4,350,968 | 4,350,968 |
| P01-FLOOR.glb | 1 | 1 | 0 | 0 | – | 3 of 3 | 13,557,148 | 13,557,148 |
| P01-N.glb | 1 | 1 | 0 | 0 | – | 3 of 3 | 4,258,176 | 4,258,176 |
| P01-NE.glb | 1 | 1 | 0 | 0 | – | 3 of 3 | 4,465,772 | 4,465,772 |
| P01-NW.glb | 1 | 1 | 0 | 0 | – | 3 of 3 | 4,356,012 | 4,356,012 |
| P01-ROOF.glb | 1 | 0 | 0 | 1 | P01-ROOF: TANGENT 1 of 54,323 vertices, up to 0.0034° | 3 of 3 | 4,110,048 | 4,110,048 |
| P01-S.glb | 1 | 1 | 0 | 0 | – | 3 of 3 | 4,681,192 | 4,681,192 |
| P01-SE.glb | 1 | 0 | 0 | 1 | P01-SE: TANGENT 1 of 57,889 vertices, up to 0.0049° | 3 of 3 | 4,318,224 | 4,318,224 |
| P01-SW.glb | 1 | 1 | 0 | 0 | – | 3 of 3 | 4,494,808 | 4,494,808 |
| P01-W.glb | 1 | 1 | 0 | 0 | – | 3 of 3 | 4,720,400 | 4,720,400 |

Outside the coded props, positions, normals, UVs, indices and images are byte-identical; the only differences are tangents at one or two vertices of some pieces, turned by a few thousandths of a degree with no handedness flip. With the same positions, normals and UVs in, the exporter's tangent pass (MikkTSpace) is the only thing that can differ: it is not bit-for-bit repeatable at that level.

### T9 try 1's kit against this kit in the viewer: the share of each frame that changed (sheets5b.py)

| View | Colour: pixels changed at all | by more than 8 levels (of 255) | share by more than 8 | by more than 24 | largest change | Clay: pixels changed at all | by more than 8 | share by more than 8 | by more than 24 | largest change | Clay: the box holding the changes above 24 (x0, y0, x1, y1) |
|---|---|---|---|---|---|---|---|---|---|---|---|
| C02 | 12,748 | 1,888 | 0.205% | 0.025% | 134 | 5,328 | 2,855 | 0.310% | 0.107% | 140 | [1138, 407, 1280, 601] |
| C04 | 0 | 0 | 0.000% | 0.000% | 0 | 2 | 2 | 0.000% | 0.000% | 24 | – |
| C05 | 76,040 | 8,353 | 0.906% | 0.260% | 97 | 66,639 | 13,598 | 1.475% | 0.590% | 142 | [849, 351, 1280, 720] |
| C06 | 132,534 | 22,154 | 2.404% | 0.584% | 159 | 77,004 | 19,497 | 2.116% | 0.460% | 115 | [0, 361, 1279, 720] |
| C13 | 180 | 0 | 0.000% | 0.000% | 2 | 0 | 0 | 0.000% | 0.000% | 0 | – |
| P_C1 | 59,780 | 10,690 | 1.160% | 0.147% | 134 | 24,208 | 9,110 | 0.988% | 0.217% | 155 | [615, 0, 1280, 408] |
| P_C2 | 11,572 | 1,257 | 0.136% | 0.028% | 117 | 5,886 | 1,497 | 0.162% | 0.043% | 156 | [0, 277, 679, 428] |
| P_doll_husk_H1 | 19,845 | 3,360 | 0.365% | 0.056% | 172 | 6,658 | 2,666 | 0.289% | 0.129% | 150 | [207, 37, 931, 224] |
| P_doll_husk_H2 | 9,196 | 1,671 | 0.181% | 0.063% | 140 | 3,743 | 1,658 | 0.180% | 0.060% | 90 | [35, 205, 188, 285] |
| P_F1 | 39,248 | 8,755 | 0.950% | 0.380% | 204 | 28,775 | 10,554 | 1.145% | 0.437% | 114 | [517, 225, 814, 501] |
| P_F2 | 16,863 | 3,653 | 0.396% | 0.224% | 170 | 13,383 | 4,494 | 0.488% | 0.107% | 86 | [609, 290, 726, 480] |
| P_R1 | 1,943 | 229 | 0.025% | 0.005% | 88 | 270 | 98 | 0.011% | 0.001% | 34 | [613, 495, 636, 526] |
| P_W1 | 192,382 | 39,896 | 4.329% | 1.026% | 151 | 116,190 | 33,273 | 3.610% | 0.839% | 169 | [507, 69, 1280, 720] |
| V_plate | 8,523 | 2,605 | 0.283% | 0.091% | 179 | 10,081 | 4,480 | 0.486% | 0.139% | 137 | [192, 331, 1228, 610] |
| V_in | 4,235 | 1,399 | 0.152% | 0.031% | 139 | 4,045 | 1,659 | 0.180% | 0.064% | 129 | [0, 346, 536, 496] |
| V_out | 994 | 374 | 0.041% | 0.025% | 223 | 1,021 | 571 | 0.062% | 0.020% | 62 | [176, 417, 260, 460] |
| V_aerial | 401 | 160 | 0.017% | 0.001% | 40 | 357 | 214 | 0.023% | 0.003% | 50 | [655, 155, 669, 190] |
| D_C1 | 40,708 | 5,540 | 0.601% | 0.168% | 212 | 29,438 | 9,449 | 1.025% | 0.207% | 146 | [579, 0, 1280, 475] |
| D_C2 | 53,247 | 5,596 | 0.607% | 0.179% | 212 | 40,019 | 10,806 | 1.173% | 0.205% | 139 | [538, 161, 767, 525] |
| D_C3 | 34,971 | 3,536 | 0.384% | 0.128% | 208 | 26,817 | 5,706 | 0.619% | 0.101% | 134 | [561, 231, 710, 495] |
| D_F1 | 95,554 | 23,025 | 2.498% | 1.145% | 244 | 77,748 | 31,416 | 3.409% | 1.264% | 144 | [430, 184, 954, 641] |
| D_F2 | 62,104 | 13,739 | 1.491% | 1.003% | 190 | 55,376 | 22,080 | 2.396% | 0.525% | 111 | [554, 244, 795, 607] |
| D_W1_post | 261,922 | 39,353 | 4.270% | 1.132% | 170 | 142,214 | 32,165 | 3.490% | 1.751% | 222 | [334, 0, 942, 720] |
| D_W1 | 191,607 | 48,745 | 5.289% | 1.399% | 145 | 76,594 | 33,777 | 3.665% | 0.746% | 156 | [511, 30, 1280, 720] |

The same pixels as try 1's, in colour and in clay (not listed): C01, C03, C07, C08, C09, C10, C11, C12, C14, C15, C16, C17, C18, C19, C20, C21, P_C3. A frame is 921,600 pixels. Changed in at most 50 pixels by more than 8 levels: C04 (clay: 2 pixels, by up to 24 levels), C13 (colour: 180 pixels, by up to 2 levels). The others have a coded prop in view, and their changes lie on the props: changes_try1_try2_clay.jpg marks every pixel of their clay frames changed by more than 8 levels (props_colour.jpg and props_clay.jpg show the seven prop detail views). Try 1's frames of the 34 views are the capture set try 1's sheets were made from; the seven prop detail views were captured from try 1's kit (git 6871231) in this step's capture run (captures_try2_log.txt).

