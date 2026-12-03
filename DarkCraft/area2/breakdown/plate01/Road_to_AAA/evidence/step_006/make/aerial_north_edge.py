#!/usr/bin/env python3
"""Road step 6: the roof's north edge seen from outside (the V_aerial preset of the viewer, from above the room's south side looking
north), before and after this step: the top band of the capture (x 228-1151, y 0-239 of 1280 x 720, where the roof's north edge
is), clay above and colour below, before on the left and after on the right, each at 1:1. The bend moves the rim's whole thickness
down behind P01-N, so the roof's outline there drops toward the wall tops. No walking view sees it (sky_144_*.json: the
kit-only masks of the 144 walking and close-up views are bit-identical).
    python3 aerial_north_edge.py CAP_DIR OUT.jpg
(CAP_DIR holds before_clay/, after_clay/, before_std/ and after_std/, each with V_aerial.png, from make/captures_step6.sh.)
"""
import os, sys
from PIL import Image, ImageDraw
BOX = (228, 0, 1151, 239)


def main():
    cap, dest = sys.argv[1:3]; rows = []
    for kind in ('clay', 'std'):
        ims = [Image.open(os.path.join(cap, f'{t}_{kind}', 'V_aerial.png')).convert('RGB') for t in ('before', 'after')]
        assert all(im.size == (1280, 720) for im in ims), [im.size for im in ims]
        rows.append([im.crop(BOX) for im in ims])
    w, h = BOX[2] - BOX[0], BOX[3] - BOX[1]; pad, top = 8, 22; out = Image.new('RGB', (2 * w + pad, len(rows) * (h + top)), (255, 255, 255)); d = ImageDraw.Draw(out)
    for r, (kind, row) in enumerate(zip(('clay', 'colour'), rows)):
        for c, (t, im) in enumerate(zip(('before step 6', 'after step 6'), row)):
            x, y = c * (w + pad), r * (h + top); out.paste(im, (x, y + top)); d.text((x + 4, y + 5), f'V_aerial, {kind}, {t}: x {BOX[0]}-{BOX[2]}, y {BOX[1]}-{BOX[3]}', fill=(0, 0, 0))
    out.save(dest, quality=92); print(dest, out.size)


if __name__ == '__main__':
    main()
