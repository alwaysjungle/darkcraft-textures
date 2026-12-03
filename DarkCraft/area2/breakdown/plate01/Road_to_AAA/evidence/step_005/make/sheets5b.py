#!/usr/bin/env python3
"""Road step 5, try 2: picture evidence for the dressing's coded props, from viewer captures (plate01_view_capture.js, 1280 x 720,
Chromium with SwiftShader WebGL) of try 1's kit (served from a copy of its files) and of this kit, the same views in both:
  CAP1/after_std, CAP1/after_clay      try 1's kit: the 30 close-ups and the four preset views (try 1's own captures)
  CAP2/after_std, CAP2/after_clay      this kit, the same 34 views
  CAP2/try1_props_std, CAP2/try1_props_clay     try 1's kit, the seven prop detail views (make/prop_detail_shots.json)
  CAP2/after_props_std, CAP2/after_props_clay   this kit, the same seven views
_std is the viewer as players see it (JPEG; the preset views PNG); _clay has every lit material plain grey under a raking light
that travels with the camera (CLAY=1, PNG).
Writes into the evidence folder:
  props_colour.jpg, props_clay.jpg   the seven prop detail views, try 1 | try 2, each frame at half size
  props_crops.jpg   for each detail view, the 400 x 300 window of the clay frame where try 1 and try 2 differ most (searched every
                    20 px), at full resolution, try 1 | try 2
  props_crops_colour.jpg   the same windows in colour
  changes_try1_try2_clay.jpg   every one of the 34 views that changed, this kit's clay frame with the pixels changed from try 1
                    by more than 8 levels (in colour or clay: the clay frame's) in magenta, widened by 2 px to be seen
  try1_vs_try2_frames.json   for every view (the 34 and the seven), colour and clay: the pixels whose largest channel difference
                    between try 1 and try 2 is above 0 and above 8 levels (of 255), the share above 8 and above 24, the largest
                    difference, and the box holding the pixels changed by more than 24
    python3 sheets5b.py CAP1 CAP2
"""
import json, os, sys
import numpy as np
from PIL import Image, ImageDraw

E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); CAP1, CAP2 = sys.argv[1], sys.argv[2]
VIEWS = [f'C{i:02d}' for i in range(1, 22)] + ['P_C1', 'P_C2', 'P_C3', 'P_doll_husk_H1', 'P_doll_husk_H2', 'P_F1', 'P_F2', 'P_R1', 'P_W1',
                                               'V_plate', 'V_in', 'V_out', 'V_aerial']
SHOTS = json.load(open(os.path.join(E, 'make', 'prop_detail_shots.json'))); DET = [s['id'] for s in SHOTS]; NOTE = {s['id']: s['note'] for s in SHOTS}

def path(cap, folder, v, kind):
    return os.path.join(cap, folder, v + ('.jpg' if kind == 'std' and not v.startswith('V_') else '.png'))
def load(which, kind, v):
    if v in DET: p = path(CAP2, f'{"try1" if which == "try1" else "after"}_props_{kind}', v, kind)
    else: p = path(CAP1 if which == 'try1' else CAP2, f'after_{kind}', v, kind)
    return Image.open(p).convert('RGB')
def label(im, xy, text):
    d = ImageDraw.Draw(im); w = 7 * len(text) + 8; d.rectangle((xy[0], xy[1], xy[0] + w, xy[1] + 17), fill=(0, 0, 0)); d.text((xy[0] + 4, xy[1] + 3), text, fill=(255, 230, 0))
def most_change(a, b, w, h, step):
    d = np.abs(np.asarray(a, np.float32) - np.asarray(b, np.float32)).sum(2); best, bx = -1, (0, 0)
    for y in range(0, 720 - h + 1, step):
        for x in range(0, 1280 - w + 1, step):
            s = d[y:y + h, x:x + w].sum()
            if s > best: best, bx = s, (x, y)
    return bx

WHO = {'try1': 'try 1', 'try2': 'try 2'}
for kind, name in (('std', 'colour'), ('clay', 'clay')):
    S = Image.new('RGB', (1286, len(DET) * 366), (255, 255, 255))
    for r, v in enumerate(DET):
        for c, which in enumerate(('try1', 'try2')):
            S.paste(load(which, kind, v).resize((640, 360), Image.LANCZOS), (c * 646, r * 366)); label(S, (c * 646, r * 366), f'{v} {name}, {WHO[which]}: {NOTE[v]}')
    S.save(os.path.join(E, f'props_{name}.jpg'), quality=90)

for kind, name in (('clay', ''), ('std', '_colour')):
    S = Image.new('RGB', (806, len(DET) * 306), (255, 255, 255))
    for r, v in enumerate(DET):
        x, y = most_change(load('try1', 'clay', v), load('try2', 'clay', v), 400, 300, 20)
        for c, which in enumerate(('try1', 'try2')):
            S.paste(load(which, kind, v).crop((x, y, x + 400, y + 300)), (c * 406, r * 306)); label(S, (c * 406, r * 306), f'{v} {WHO[which]}, x {x}-{x + 400}, y {y}-{y + 300}')
    S.save(os.path.join(E, f'props_crops{name}.jpg'), quality=92)

rep = {'what': __doc__.split('try1_vs_try2_frames.json')[1].split('\n    python3')[0].strip().replace('\n                    ', ' '), 'views': {}}
for v in VIEWS + DET:
    rep['views'][v] = {}
    for kind, name in (('std', 'colour'), ('clay', 'clay')):
        d = np.abs(np.asarray(load('try1', kind, v), np.int16) - np.asarray(load('try2', kind, v), np.int16)).max(2); ys, xs = np.nonzero(d > 24)
        rep['views'][v][name] = {'pixels_changed_at_all': int((d > 0).sum()), 'pixels_changed_above_8': int((d > 8).sum()),
                                 'changed_above_8_share': round(float((d > 8).mean()), 5), 'changed_above_24_share': round(float((d > 24).mean()), 5),
                                 'largest_difference': int(d.max()), 'box_of_changes_above_24_x0_y0_x1_y1': [int(xs.min()), int(ys.min()), int(xs.max()) + 1, int(ys.max()) + 1] if len(xs) else None}
json.dump(rep, open(os.path.join(E, 'try1_vs_try2_frames.json'), 'w'), indent=1)

# where the frames of the 34 views changed: this kit's clay frame, its pixels changed by more than 8 levels in magenta (widened by 2 px)
from PIL import ImageFilter
ch = [v for v in VIEWS if rep['views'][v]['clay']['pixels_changed_above_8'] or rep['views'][v]['colour']['pixels_changed_above_8']]
tw, th = 480, 270; S = Image.new('RGB', (3 * (tw + 4), ((len(ch) + 2) // 3) * (th + 4)), (255, 255, 255))
for i, v in enumerate(ch):
    a, b = np.asarray(load('try1', 'clay', v), np.int16), np.asarray(load('try2', 'clay', v), np.uint8)
    m = np.asarray(Image.fromarray(((np.abs(a - b.astype(np.int16)).max(2) > 8) * 255).astype(np.uint8)).filter(ImageFilter.MaxFilter(5))) > 0
    im = b.copy(); im[m] = (255, 0, 255); t = Image.fromarray(im).resize((tw, th), Image.LANCZOS); label(t, (0, 0), f'{v} clay, try 2: changed from try 1 in magenta')
    S.paste(t, ((i % 3) * (tw + 4), (i // 3) * (th + 4)))
S.save(os.path.join(E, 'changes_try1_try2_clay.jpg'), quality=88)
for v in VIEWS + DET:
    r = rep['views'][v]; print(f"{v:16s} colour >8 {r['colour']['changed_above_8_share']:.3%} >24 {r['colour']['changed_above_24_share']:.3%} max {r['colour']['largest_difference']:3d} | "
                               f"clay >8 {r['clay']['changed_above_8_share']:.3%} >24 {r['clay']['changed_above_24_share']:.3%} max {r['clay']['largest_difference']:3d} box {r['clay']['box_of_changes_above_24_x0_y0_x1_y1']}")
print('ok')
