# Separate scene regions and feature types

[Open the illustrated board](Board.jpg)

Inspect the four independent ownership rasters at the same source coordinate. The parent layer records broad scene context. The visible-shape layer records filled physical parts. The open-path and optical layers record traces and lighting features. Use the SVG or feature JSON to recover individual outlines and overlaps.

## Worked example

The full Kiln translation has 506 physical parts or paths and 639 optical records, alongside nine broad context regions.

## How to read the result

A point can lie within overlapping parts. Individual outline files retain the overlaps even when an ID raster stores one value at a given location.

## Included source files

- [Four ownership rasters](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Foundation/Full_Translation/Geometry/labels.npz)
- [Feature IDs and outlines](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Foundation/Full_Translation/Geometry/features.json)
- [Editable SVG](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Foundation/Full_Translation/Geometry/features.svg)
- [Layer toggles in inspector](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Foundation/Full_Translation/Inspect.html)
