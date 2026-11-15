"""C2b: old vs new ball rows for the re-made weak sets (D:/WorldPlanner_bench/craft2/c2b_weak/<id>.jpg), plus one
1:1 close-up per set (a 512 px crop of the new albedo shaded by its normal under a low raking light, as a 0.3 m look)
and a combined review sheet c2b_weak/_all.jpg. Usage: weak_sheet.py id,id,..."""
import json
import os
import sys

import numpy as np
from PIL import Image, ImageDraw

B = "D:/WorldPlanner_bench/craft2"
ROOT = "D:/WorldPlanner_craft2"


def rake(e):
    a = np.asarray(Image.open(os.path.join(ROOT, e["albedo"])).convert("RGB"), np.float32) / 255.0
    n = np.asarray(Image.open(os.path.join(ROOT, e["normal"])).convert("RGB"), np.float32) / 127.5 - 1.0
    ao = np.asarray(Image.open(os.path.join(ROOT, e["ao"])).convert("L"), np.float32) / 255.0
    y, x = a.shape[0] // 4, a.shape[1] // 4
    a, n, ao = a[y:y + 512, x:x + 512], n[y:y + 512, x:x + 512], ao[y:y + 512, x:x + 512]
    L = np.array([-0.55, 0.45, 0.70], np.float32)
    L /= np.linalg.norm(L)
    d = np.clip((n * L).sum(-1), 0, 1)
    lin = (a ** 2.2) * (0.25 * ao + 0.95 * d)[..., None]
    return (np.clip(lin, 0, 1) ** (1 / 2.2) * 255).astype(np.uint8)


def main():
    ids = sys.argv[1].split(",")
    reg = json.load(open(os.path.join(ROOT, "assets/media/craft_textures.json")))["sets"]
    tiles = []
    for sid in ids:
        rows = []
        for tag, p in (("before (C2)", os.path.join(B, "c2b_old", f"_row_{sid}.png")),
                       ("after (C2b)", os.path.join(B, "balls", f"_row_{sid}.png"))):
            if os.path.exists(p):
                im = Image.open(p).convert("RGB")
                ImageDraw.Draw(im).text((8, im.height - 16), tag, fill=(255, 220, 120))
                rows.append(np.asarray(im))
        w = max(r.shape[1] for r in rows)
        rows = [np.pad(r, ((0, 0), (0, w - r.shape[1]), (0, 0)), constant_values=24) for r in rows]
        sheet = np.concatenate(rows, 0)
        Image.fromarray(sheet).save(os.path.join(B, "c2b_weak", f"{sid}.jpg"), quality=90)
        cl = rake(reg[sid])
        Image.fromarray(cl).save(os.path.join(B, "c2b_weak", f"{sid}_closeup.jpg"), quality=92)
        t = Image.fromarray(sheet)
        t = t.resize((640, int(t.height * 640 / t.width)))
        c = Image.fromarray(cl).resize((t.height, t.height))
        tile = Image.new("RGB", (640 + c.width, t.height), (24, 24, 24))
        tile.paste(t, (0, 0))
        tile.paste(c, (640, 0))
        tiles.append(tile)
        print(f"weak {sid}: res {reg[sid]['res']} tile_m {reg[sid]['tile_m']} vram {reg[sid]['vram_mb']} MB "
              f"(png {reg[sid].get('vram_mb_png')}) psnr {reg[sid].get('psnr')}")
    W = max(t.width for t in tiles)
    allim = Image.new("RGB", (W, sum(t.height for t in tiles)), (24, 24, 24))
    y = 0
    for t in tiles:
        allim.paste(t, (0, y))
        y += t.height
    allim.save(os.path.join(B, "c2b_weak", "_all.jpg"), quality=85)
    print("sheet c2b_weak/_all.jpg")


if __name__ == "__main__":
    main()
