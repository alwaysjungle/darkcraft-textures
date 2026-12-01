# Edit image color with triangles and a residual

[Open the illustrated board](Board.jpg)

Open the PLY to inspect the image as a flat triangular mesh. Interpolate RGB from each triangle’s three vertex colors. Add the signed RGB residual to recover the high-frequency difference. Edit a vertex color to change the nearby image while retaining the original fine-detail layer.

## Worked example

The mesh has 25,725 vertices and 51,087 triangles. At (951, 347), triangle 7301 interpolates (152, 157, 161) and the residual adds (5, 1, 1).

## How to read the result

This mesh represents a 2D image plane. Use the module data and Blender scene for metric 3D geometry.

## Included source files

- [Image-plane PLY](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Foundation/Full_Translation/Mesh/image_plane.ply)
- [Signed residual](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Foundation/Full_Translation/Mesh/mesh_residual.npz)
- [Renderer and edit controls](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Foundation/Full_Translation/Code/editable_mesh.py)
- [Verified replay](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Foundation/Full_Translation/Mesh/Replay.json)

## Reproduce the example

Run from the [Charcoal Kiln translation folder](../../Sources/Plate%201%20-%20The%20Charcoal%20Kiln/Foundation/Full_Translation/). Python 3 runs the command. Install NumPy, SciPy, OpenCV and Pillow for this renderer.

```powershell
python Code/editable_mesh.py Mesh --render restored-mesh.png --residual
```
