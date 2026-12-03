#!/usr/bin/env python3
"""Road step 5: picture evidence from the viewer captures (plate01_view_capture.js, 1280 x 720, Chromium with SwiftShader WebGL).
CAP holds capture folders of the same 30 close-ups (C01-C21 wall close-ups, P_* prop close-ups) and the four preset views:
  before_std   the kit as step 4 left it, the viewer as players see it (JPEG)
  before_clay  the same with CLAY=1: every lit material plain grey, colour maps off, a raking light that travels with the camera (PNG)
  plain_clay   this step's first export, every normal averaged with all its neighbours (tried, replaced: it blurred the real creases)
  soft_std, soft_clay   this step's second export: the averaging stopped at the real creases, every crease soft, one normal per
               position (tried, replaced: across the sharpest creases the lit side's shading spilled into the side in shadow)
  hardlines_clay   a third export, not kept: the sharpest crease lines hard, whole (by the median dihedral along the line), the
               rest soft; it left the wedge under C18's boulder (a short crease, median 46 degrees, on 25 cm triangles) soft
  e8_clay      the eighth export, replaced: the hard edges of the kit now, but each side's normals also averaged along the crease
               with the one shared normal at a hard line's ends (both sides' mean), which turned the side in shadow back toward the
               light: the wedge under C18's boulder stayed bright (side_wedges.json)
  after_std, after_clay   the kit now: the averaging stops at the real creases (plate01_creases.py), hard edges are spent where
               one shared normal would shade worst (plate01_creases.pick_hard), and a side's normals take nothing from a shared one
  guard_clay   the plain averaging exported with the facing-away guard on (tried, left off)
Writes into the evidence folder:
  captures/{before,after}_{colour,clay}/VIEW.jpg   full frames of C12, C18, C19 (the acceptance's close-ups), P_C3, P_F1 and V_plate
  closeup_C12.jpg, closeup_C18.jpg, closeup_C19.jpg   colour before | after over clay before | after, each frame at half size
  crops_full_res.jpg   for C12, C18 and C19, the 560 x 400 window of the clay frame where the shading changed most between before and
                       after (searched every 40 px), at full resolution, before | after
  all_closeups_colour.jpg, all_closeups_clay.jpg   all 30 close-ups, before | after, at 384 x 216
  creases_kept.jpg     clay before | plain averaging | soft creases only | after for six views with real creases in them, each frame
                       at half size
  creases_kept_crops.jpg   for P_F1, C18 and V_in, the 420 x 300 window where plain averaging and after differ most (searched every
                       20 px), at full resolution, before | plain averaging | soft creases only | after
  hard_creases.jpg     what the hard creases changed: the six frames (of the 30 close-ups and the four preset views) where soft
                       creases only and after differ most (share of pixels changed by more than 24 grey levels), each at the
                       200 x 200 window of most change (searched every 20 px), soft creases only | after, at 2x; and the spot under
                       C18's boulder (x 120-280, y 320-480) at 2.5x, soft creases only | whole sharpest lines hard (not kept) |
                       export 8 (replaced) | after
  crevice_specks.jpg   four spots where the clay frames show dark specks in crevices (picked by eye), before | plain averaging |
                       soft creases only | after, at 2x
  guard_change.jpg     the four close-ups where the guard changed the clay frame most (share of pixels changed by more than 24 grey
                       levels), each at the 200 x 200 window of most change (searched every 20 px), plain averaging | guard, at 2x
    python3 sheets5.py CAP [before_after]
With before_after it writes only captures/, the three closeup_ sheets, crops_full_res.jpg and the all_closeups_ sheets: try 2 remade
those on its own kit (after = try 2's frames); the sheets that compare the method's exports (creases_kept, creases_kept_crops,
hard_creases, crevice_specks, guard_change) were made in try 1 against try 1's after frames, whose structural pieces are the same.
"""
import os, sys
import numpy as np
from PIL import Image, ImageDraw
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); CAP = sys.argv[1]; PART = sys.argv[2] if len(sys.argv) > 2 else 'all'
VIEWS = [f'C{i:02d}' for i in range(1, 22)] + ['P_C1', 'P_C2', 'P_C3', 'P_doll_husk_H1', 'P_doll_husk_H2', 'P_F1', 'P_F2', 'P_R1', 'P_W1']
NAME = {'before': 'before', 'plain': 'plain averaging (replaced)', 'soft': 'soft creases only (replaced)', 'after': 'after', 'guard': 'plain averaging + guard (left off)'}
SHORT = {'before': 'before', 'plain': 'plain averaging', 'soft': 'soft creases only', 'after': 'after'}
def load(when, kind, v):
    d = os.path.join(CAP, f'{when}_{kind}'); p = os.path.join(d, v + ('.jpg' if kind == 'std' and not v.startswith('V_') else '.png'))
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

for when in ('before', 'after'):
    for kind, name in (('std', 'colour'), ('clay', 'clay')):
        out = os.path.join(E, 'captures', f'{when}_{name}'); os.makedirs(out, exist_ok=True)
        for v in ('C12', 'C18', 'C19', 'P_C3', 'P_F1', 'V_plate'): load(when, kind, v).save(os.path.join(out, v + '.jpg'), quality=92)

for v in ('C12', 'C18', 'C19'):
    S = Image.new('RGB', (1286, 726), (255, 255, 255))
    for r, (kind, name) in enumerate((('std', 'colour'), ('clay', 'clay'))):
        for c, when in enumerate(('before', 'after')):
            S.paste(load(when, kind, v).resize((640, 360), Image.LANCZOS), (c * 646, r * 366)); label(S, (c * 646, r * 366), f'{v} {name} {when} step 5')
    S.save(os.path.join(E, f'closeup_{v}.jpg'), quality=92)

rows = []
for v in ('C12', 'C18', 'C19'):
    x, y = most_change(load('before', 'clay', v), load('after', 'clay', v), 560, 400, 40); row = Image.new('RGB', (1126, 400), (255, 255, 255))
    for c, when in enumerate(('before', 'after')):
        row.paste(load(when, 'clay', v).crop((x, y, x + 560, y + 400)), (c * 566, 0)); label(row, (c * 566, 0), f'{v} clay {when}, x {x}-{x + 560}, y {y}-{y + 400}')
    rows.append(row)
S = Image.new('RGB', (1126, 3 * 406), (255, 255, 255)); [S.paste(r, (0, i * 406)) for i, r in enumerate(rows)]; S.save(os.path.join(E, 'crops_full_res.jpg'), quality=92)

for kind, name in (('std', 'colour'), ('clay', 'clay')):
    W, H, G = 384, 216, 8; pw = 2 * W + 4; S = Image.new('RGB', (3 * pw + 2 * 16, 10 * (H + G)), (255, 255, 255))
    for i, v in enumerate(VIEWS):
        x0, y0 = (i % 3) * (pw + 16), (i // 3) * (H + G)
        for c, when in enumerate(('before', 'after')):
            S.paste(load(when, kind, v).resize((W, H), Image.LANCZOS), (x0 + c * (W + 4), y0)); label(S, (x0 + c * (W + 4), y0), f'{v} {when}')
    S.save(os.path.join(E, f'all_closeups_{name}.jpg'), quality=88)

if PART == 'before_after': print('ok (before | after sheets only)'); sys.exit(0)
FOUR = ('before', 'plain', 'soft', 'after')
CV = ['P_F1', 'C18', 'C12', 'V_in', 'P_F2', 'C19']
S = Image.new('RGB', (4 * 646, len(CV) * 366), (255, 255, 255))
for r, v in enumerate(CV):
    for c, when in enumerate(FOUR):
        S.paste(load(when, 'clay', v).resize((640, 360), Image.LANCZOS), (c * 646, r * 366)); label(S, (c * 646, r * 366), f'{v} clay, {NAME[when]}')
S.save(os.path.join(E, 'creases_kept.jpg'), quality=90)
S = Image.new('RGB', (4 * 426, 3 * 306), (255, 255, 255))
for r, v in enumerate(('P_F1', 'C18', 'V_in')):
    x, y = most_change(load('plain', 'clay', v), load('after', 'clay', v), 420, 300, 20)
    for c, when in enumerate(FOUR):
        S.paste(load(when, 'clay', v).crop((x, y, x + 420, y + 300)), (c * 426, r * 306)); label(S, (c * 426, r * 306), f'{v} {NAME[when]}, x {x}, y {y}')
S.save(os.path.join(E, 'creases_kept_crops.jpg'), quality=92)

grey = lambda when, v: np.asarray(load(when, 'clay', v).convert('L'), np.float32)
ALL = VIEWS + ['V_in', 'V_out', 'V_aerial', 'V_plate']; hc = {v: np.abs(grey('soft', v) - grey('after', v)) for v in ALL}
top = sorted(ALL, key=lambda v: -(hc[v] > 24).mean())[:6]
S = Image.new('RGB', (4 * 406, 6 * 406 + 486), (255, 255, 255))
for r, v in enumerate(top):
    d = hc[v]; best, bx = -1, (0, 0)
    for y in range(0, 720 - 200 + 1, 20):
        for x in range(0, 1280 - 200 + 1, 20):
            t = d[y:y + 200, x:x + 200].sum()
            if t > best: best, bx = t, (x, y)
    x, y = bx
    for c, when in enumerate(('soft', 'after')):
        S.paste(load(when, 'clay', v).crop((x, y, x + 200, y + 200)).resize((400, 400), Image.NEAREST), (c * 406, r * 406))
        label(S, (c * 406, r * 406), f'{v} {"soft creases only" if when == "soft" else "after (hard creases)"}, x {x}-{x + 200}, y {y}-{y + 200}, {(d > 24).mean():.2%} changed')
HL = {'soft': 'soft creases only', 'hardlines': 'whole lines hard (not kept)', 'e8': 'export 8 (replaced)', 'after': 'after'}
for c, when in enumerate(('soft', 'hardlines', 'e8', 'after')):
    S.paste(load(when, 'clay', 'C18').crop((120, 320, 280, 480)).resize((400, 400), Image.NEAREST), (c * 406, 6 * 406 + 80))
    label(S, (c * 406, 6 * 406 + 80), f'C18 under the boulder: {HL[when]}')
S.save(os.path.join(E, 'hard_creases.jpg'), quality=92)
print('hard creases changed most in:', ', '.join(f'{v} {(hc[v] > 24).mean():.2%}' for v in top))

spots = [('C19', (760, 140, 920, 300)), ('C19', (1120, 340, 1280, 500)), ('C18', (330, 380, 570, 620)), ('C18', (840, 150, 1080, 390))]
S = Image.new('RGB', (4 * 326, len(spots) * 326), (255, 255, 255))
for r, (v, box) in enumerate(spots):
    for c, when in enumerate(FOUR):
        S.paste(load(when, 'clay', v).crop(box).resize((320, 320), Image.NEAREST), (c * 326, r * 326)); label(S, (c * 326, r * 326), f'{v} {SHORT[when]} {box}')
S.save(os.path.join(E, 'crevice_specks.jpg'), quality=92)

if os.path.isdir(os.path.join(CAP, 'guard_clay')):
    ch = {v: np.abs(grey('plain', v) - grey('guard', v)) for v in VIEWS}; top = sorted(VIEWS, key=lambda v: -(ch[v] > 24).mean())[:4]
    S = Image.new('RGB', (2 * 406, 4 * 406), (255, 255, 255))
    for r, v in enumerate(top):
        d = ch[v]; best, bx = -1, (0, 0)
        for y in range(0, 720 - 200 + 1, 20):
            for x in range(0, 1280 - 200 + 1, 20):
                t = d[y:y + 200, x:x + 200].sum()
                if t > best: best, bx = t, (x, y)
        x, y = bx
        for c, when in enumerate(('plain', 'guard')):
            S.paste(load(when, 'clay', v).crop((x, y, x + 200, y + 200)).resize((400, 400), Image.NEAREST), (c * 406, r * 406))
            label(S, (c * 406, r * 406), f'{v} {"plain averaging" if when == "plain" else "guard, left off"}, x {x}-{x + 200}, y {y}-{y + 200}, {(d > 24).mean():.2%} changed')
    S.save(os.path.join(E, 'guard_change.jpg'), quality=92)
print('ok')
