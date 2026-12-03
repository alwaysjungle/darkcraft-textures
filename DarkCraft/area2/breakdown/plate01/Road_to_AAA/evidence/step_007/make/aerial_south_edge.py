#!/usr/bin/env python3
"""Road step 7: the roof's south edge seen from outside, before and after this step, in the viewer's V_aerial preset (from above the
room's south side, looking north) and V_out. No walking view is outside the room; these two are the presets that see the roof from
outside. The bend moves the rim's whole thickness down behind P01-S and, past it, along P01-SE's south back rim, and the skirt droops
the roof's cut-back south-east corner, so the roof's outline there drops toward the wall tops.

For each preset: the box holding every pixel whose largest channel difference between the colour captures before and after is above
24 levels (of 255), widened by 24 px (clamped to the frame); clay above and colour below, before on the left and after on the right,
each at 1:1, the changed pixels outlined in magenta on a third copy of the after colour frame. The box and the count of changed
pixels are printed and written beside the sheet (OUT.json).
    python3 aerial_south_edge.py CAP_DIR OUT.jpg
(CAP_DIR holds before_clay/, after_clay/, before_std/ and after_std/, each with V_aerial.png and V_out.png, from
make/captures_step7.sh: the clay sets take the four presets with V_plate.)
"""
import json, os, sys
import numpy as np
from PIL import Image, ImageDraw, ImageFilter
PAD, LEVEL = 24, 24


def main():
    cap, dest = sys.argv[1:3]; rows, info = [], {}
    for view in ('V_aerial', 'V_out'):
        col = [Image.open(os.path.join(cap, f'{t}_std', view + '.png')).convert('RGB') for t in ('before', 'after')]
        cly = [Image.open(os.path.join(cap, f'{t}_clay', view + '.png')).convert('RGB') for t in ('before', 'after')]
        assert all(im.size == (1280, 720) for im in col + cly), [im.size for im in col + cly]
        d = np.abs(np.asarray(col[0], np.int16) - np.asarray(col[1], np.int16)).max(2) > LEVEL; ys, xs = np.nonzero(d)
        if not len(xs): info[view] = {'pixels_changed_over_24_levels': 0}; continue
        box = (max(int(xs.min()) - PAD, 0), max(int(ys.min()) - PAD, 0), min(int(xs.max()) + 1 + PAD, 1280), min(int(ys.max()) + 1 + PAD, 720))
        info[view] = {'pixels_changed_over_24_levels': int(d.sum()), 'box_x0_y0_x1_y1': list(box)}
        m = Image.fromarray((d * 255).astype(np.uint8)).filter(ImageFilter.MaxFilter(5)); edge = np.asarray(m.filter(ImageFilter.FIND_EDGES)) > 0
        mark = np.asarray(col[1]).copy(); mark[edge] = (255, 0, 255)
        rows.append((view, 'clay', [im.crop(box) for im in cly] + [None]))
        rows.append((view, 'colour', [im.crop(box) for im in col] + [Image.fromarray(mark).crop(box)]))
    print(json.dumps(info))
    if not rows: return
    w = max(r[2][0].size[0] for r in rows); top, pad = 22, 8; H = sum(r[2][0].size[1] + top for r in rows)
    out = Image.new('RGB', (3 * w + 2 * pad, H), (255, 255, 255)); dr = ImageDraw.Draw(out); y = 0
    for view, kind, ims in rows:
        b = info[view]['box_x0_y0_x1_y1']
        for c, (t, im) in enumerate(zip(('before step 7', 'after step 7', 'after, changed pixels outlined'), ims)):
            if im is None: continue
            x = c * (w + pad); out.paste(im, (x, y + top)); dr.text((x + 4, y + 5), f'{view}, {kind}, {t}: x {b[0]}-{b[2]}, y {b[1]}-{b[3]}', fill=(0, 0, 0))
        y += ims[0].size[1] + top
    out.save(dest, quality=92); json.dump({'what': __doc__.split('\n    python3')[0].strip(), 'views': info}, open(os.path.splitext(dest)[0] + '.json', 'w'), indent=1)
    print(dest, out.size)


if __name__ == '__main__':
    main()
