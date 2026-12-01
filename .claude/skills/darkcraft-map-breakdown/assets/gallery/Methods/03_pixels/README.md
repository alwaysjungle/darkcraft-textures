# Read and reconstruct exact pixels

[Open the illustrated board](Board.jpg)

In the Charcoal Kiln source at (951, 347), read the exact RGB and byte offset from the decoded image. Use the worked record to connect that position to timber K0021 and tonal patch P64323. Use the standalone Python decoder to restore the original PNG file byte for byte.

## Worked example

The sample is RGB (157, 158, 162), hex #9D9EA2. With zero-based byte addressing, its RGB triplet starts at 2,867,685.

## How to read the result

The decoded raster offset and the compressed PNG file offset are distinct coordinates. The archived program supports inspecting both.

## Included source files

- [Worked record](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Foundation/Full_Translation/Worked_Pixel.json)
- [Standalone reconstruction code](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Foundation/Full_Translation/Signal/plate01_rgb.py)
- [Native pixel inspector](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Foundation/Full_Translation/Inspect.html)

## Reproduce the example

Run from the [Charcoal Kiln translation folder](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Foundation/Full_Translation/). Python 3 runs the command. The decoder uses the standard library.

```powershell
python Signal/plate01_rgb.py pixel 951 347
python Signal/plate01_rgb.py verify
python Signal/plate01_rgb.py restore restored.png
```
