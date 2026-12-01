# Read stone outlines and joint widths

[Open the illustrated board](Board.jpg)

Look up the foreground slate face S0130 in the pixel inspector or geometry JSON. Compare its native outline against the filled face ID raster. Read a joint’s path and sample widths from the same JSON. R0005 illustrates the graph of successive dark-band samples.

## Worked example

S0130 spans native x 376–1518 and y 1207–1534. The median of R0005’s widths is 10.19 image pixels.

## How to read the result

An observed dark-band width depends on lighting and perspective. Physical joint depth requires independent measurements.

## Included source files

- [Pixel inspector](../../Sources/Plate%2027%20-%20The%20Bluefall/Foundation/Inspect.html)
- [Stone and joint geometry](../../Sources/Plate%2027%20-%20The%20Bluefall/Foundation/Reference/Trace/geometry.json)
- [Face ID raster](../../Sources/Plate%2027%20-%20The%20Bluefall/Foundation/Reference/Trace/stone_ids.png)
