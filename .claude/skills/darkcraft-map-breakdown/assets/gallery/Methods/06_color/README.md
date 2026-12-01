# Group tones and retain details across scales

[Open the illustrated board](Board.jpg)

Read the connected tonal patch IDs, bounds, area and mean RGB. Separately, the reversible image pyramid stores horizontal, vertical and diagonal detail coefficients at 12 scales. Decode those coefficients in reverse order to recover the raster.

## Worked example

590,571 connected tonal patches cover the scene pixels. The detail illustration shows one crop at the first pyramid level.

## How to read the result

Tonal patches identify related colors. A timber or stone may contain many patches.

## Included source files

- [Tonal patch array](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Foundation/Full_Translation/Geometry/tonal_patches.npz)
- [Patch definitions](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Foundation/Full_Translation/Geometry/tonal_patches.json)
- [Pyramid archive](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Foundation/Full_Translation/Signal/pyramid.npz)
- [Decoder](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Foundation/Full_Translation/Code/pyramid.py)

## Reproduce the example

Run from the [Charcoal Kiln translation folder](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Foundation/Full_Translation/). Python 3 runs the command. Install NumPy and Pillow for this decoder.

```powershell
python Code/pyramid.py Signal/pyramid.npz --pixel 951 347
python Code/pyramid.py Signal/pyramid.npz --restore restored-pyramid.png
```
