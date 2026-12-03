#!/usr/bin/env python3
"""Road step 7: picture evidence from the viewer captures (plate01_view_capture.js: 1280 x 720, Chromium with SwiftShader WebGL),
the kit before this step and after it, the same views in both:
  CAP/before_std, CAP/after_std     all 144 audit views (JPEG q92) and the four preset views (PNG), as players see them (before_std
                                    is step 6's after_std set: the kit before this step is step 6's kit)
  CAP/before_clay, CAP/after_clay   the 37 views that look at the south wall and its neighbours, and V_plate: every lit material
                                    plain grey under a raking light that travels with the camera (CLAY=1, PNG)
Writes into OUT:
  south_colour.jpg, south_clay.jpg   SHEET_VIEWS and V_plate, before | after, each frame at half size (at step 7: the 12 south views
                                    where P01-S fills the most of the frame, by strata_in_view.json, and W21S and W23S, where the
                                    fin's lowered top shows most)
  closeup_W12S.jpg, closeup_W16S.jpg, closeup_W17S.jpg   the plan's three views for this step at full size: colour before | after
                                    on top, clay before | after below
  closeup_C12.jpg   the same for C12, one of step 5's three close-ups for facets (C12, C18, C19): the one this step changes, as
                    it looks at P01-S
  frames_changed.json   for every view, colour and clay: the share of the frame whose largest channel difference between before
                        and after is above 8 and above 24 levels (of 255), and the box holding the pixels changed by more than 24;
                        the colour views are JPEG on both sides, so differences of a few levels are the encoder's
  changed_views_colour.jpg   the 12 colour views with the largest share changed by more than 24 levels: after, with those pixels
                        outlined in magenta (widened by 2 px to be seen)
    python3 sheets7.py CAP OUT SHEET_VIEWS   (SHEET_VIEWS: comma-separated view ids)
"""
import json, os, sys
import numpy as np
from PIL import Image, ImageDraw, ImageFilter
CAP, OUT = sys.argv[1], sys.argv[2]
SOUTH = sys.argv[3].split(',') + ['V_plate']


def path(tag, kind, v):
    return os.path.join(CAP, f'{tag}_{kind}', v + ('.jpg' if kind == 'std' and not v.startswith('V_') else '.png'))


def load(tag, kind, v): return Image.open(path(tag, kind, v)).convert('RGB')


def label(im, xy, text):
    d = ImageDraw.Draw(im); w = 7 * len(text) + 8; d.rectangle((xy[0], xy[1], xy[0] + w, xy[1] + 17), fill=(0, 0, 0)); d.text((xy[0] + 4, xy[1] + 3), text, fill=(255, 230, 0))


def diff(a, b): return np.abs(np.asarray(a, np.int16) - np.asarray(b, np.int16)).max(2)


def main():
    os.makedirs(OUT, exist_ok=True)
    for kind, name in (('std', 'colour'), ('clay', 'clay')):
        S = Image.new('RGB', (1286, len(SOUTH) * 366), (255, 255, 255))
        for r, v in enumerate(SOUTH):
            for c, tag in enumerate(('before', 'after')):
                S.paste(load(tag, kind, v).resize((640, 360), Image.LANCZOS), (c * 646, r * 366)); label(S, (c * 646, r * 366), f'{v} {name}, {tag}')
        S.save(os.path.join(OUT, f'south_{name}.jpg'), quality=85)
    for v in ('W12S', 'W16S', 'W17S', 'C12'):
        S = Image.new('RGB', (1280 * 2 + 6, 720 * 2 + 6), (255, 255, 255))
        for r, kind in enumerate(('std', 'clay')):
            for c, tag in enumerate(('before', 'after')):
                S.paste(load(tag, kind, v), (c * 1286, r * 726)); label(S, (c * 1286, r * 726), f'{v} {"colour" if kind == "std" else "clay"}, {tag}')
        S.save(os.path.join(OUT, f'closeup_{v}.jpg'), quality=92)
    rep = {'what': __doc__.split('\n    python3')[0].strip(), 'colour': {}, 'clay': {}}
    for kind, key in (('std', 'colour'), ('clay', 'clay')):
        vs = sorted(f.rsplit('.', 1)[0] for f in os.listdir(os.path.join(CAP, f'after_{kind}')) if f.endswith(('.jpg', '.png')))
        for v in vs:
            if not os.path.exists(path('before', kind, v)): continue
            d = diff(load('before', kind, v), load('after', kind, v)); m = d > 24; jj, ii = np.nonzero(m)
            rep[key][v] = {'over_8': round(float((d > 8).mean()), 4), 'over_24': round(float(m.mean()), 4), 'max': int(d.max()),
                           'box_over_24_x0_y0_x1_y1': [int(ii.min()), int(jj.min()), int(ii.max()) + 1, int(jj.max()) + 1] if m.any() else None}
    for key in ('colour', 'clay'):
        r = rep[key]; rep[key + '_summary'] = {'views': len(r), 'views_over_24_on_1_percent_or_more': sorted(v for v in r if r[v]['over_24'] >= 0.01),
                                               'views_over_24_on_under_0_1_percent': sum(1 for v in r if r[v]['over_24'] < 0.001)}
    json.dump(rep, open(os.path.join(OUT, 'frames_changed.json'), 'w'), indent=1)
    top = sorted(rep['colour'], key=lambda v: -rep['colour'][v]['over_24'])[:12]; S = Image.new('RGB', (1286, 6 * 366), (255, 255, 255))
    for k, v in enumerate(top):
        a = load('after', 'std', v); m = Image.fromarray(((diff(load('before', 'std', v), a) > 24) * 255).astype(np.uint8)).filter(ImageFilter.MaxFilter(5))
        edge = np.asarray(m.filter(ImageFilter.FIND_EDGES)) > 0; A = np.asarray(a).copy(); A[edge] = (255, 0, 255)
        S.paste(Image.fromarray(A).resize((640, 360), Image.LANCZOS), ((k % 2) * 646, (k // 2) * 366)); label(S, ((k % 2) * 646, (k // 2) * 366), f'{v} after: changed > 24 levels on {rep["colour"][v]["over_24"] * 100:.1f}% (magenta outline)')
    S.save(os.path.join(OUT, 'changed_views_colour.jpg'), quality=88)
    print(json.dumps({k: rep[k] for k in ('colour_summary', 'clay_summary')}))


if __name__ == '__main__':
    main()
