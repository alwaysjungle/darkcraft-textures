#!/usr/bin/env python3
"""Plate 01: every captured view of two kits compared, before against after (numpy, scipy, Pillow; no browser).

Colour: plate01_view_compare.compare (CIE76 delta-E, region = the whole 1280 x 720 frame minus the mini-map box x 1040-1280, y 360-720).
Gap test (magenta passes): magenta pixels (R > 200, G < 70, B > 200) are empty background seen through the room; 8-connected blobs
under 30 px are pinholes, 30 px and up gaps (the audit's rule, whole frame).

    python3 plate01_views_report.py BEFORE AFTER BEFORE_MAG AFTER_MAG OUT.json [--repeat-before DIR] [--repeat-after DIR]
(folders written by plate01_view_capture.js: normal and MAGENTA=1 captures of each kit. --repeat-before / --repeat-after: a second
capture of that kit's preset views (SKIP_AUDIT=1), compared with the first to show the capture's own noise.)
"""
import glob, json, os, sys
import numpy as np
from PIL import Image
from scipy import ndimage
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import plate01_view_compare as VC

def gaps(p):
    a = np.asarray(Image.open(p).convert('RGB')).astype(np.int16); m = (a[..., 0] > 200) & (a[..., 1] < 70) & (a[..., 2] > 200)
    lab, n = ndimage.label(m, structure=np.ones((3, 3))); s = np.bincount(lab.ravel())[1:] if n else np.array([], int)
    return {'pinholes': int((s < 30).sum()), 'gap_px': int(s[s >= 30].sum()), 'magenta_px': int(m.sum())}

def main():
    import argparse; ap = argparse.ArgumentParser(); [ap.add_argument(k) for k in ('before', 'after', 'before_mag', 'after_mag', 'out')]
    ap.add_argument('--repeat-before'); ap.add_argument('--repeat-after'); g = ap.parse_args(); b, a, bm, am, out = g.before, g.after, g.before_mag, g.after_mag, g.out
    ids = sorted(os.path.splitext(os.path.basename(p))[0] for p in glob.glob(os.path.join(b, '*.*')))
    views = {}
    for i in ids:
        pb = next(iter(glob.glob(os.path.join(b, i + '.*')))); pa = next(iter(glob.glob(os.path.join(a, i + '.*'))), None)
        if not pa: views[i] = {'missing_after': True}; continue
        r, A_, B_, _, m_ = VC.compare(pb, pa); v = {'delta_e_mean': r['delta_e_mean'], 'delta_e_p50_p95_p99': r['delta_e_p50_p95_p99'], 'share_above_2_5_10': r['share_above_2_5_10'],
                                         'fine_detail_rms_before_after': r['fine_detail_rms_before_after']}
        if i.startswith('V_'): v['by_scale'] = VC.by_scale(A_, B_, m_)   # the preset views: at what size on screen the difference lives
        gb, ga = os.path.join(bm, i + '.png'), os.path.join(am, i + '.png')
        if os.path.exists(gb) and os.path.exists(ga): v['gaps_before'] = gaps(gb); v['gaps_after'] = gaps(ga)
        views[i] = v
    rep = {'region': 'whole 1280 x 720 frame minus the mini-map box (x 1040-1280, y 360-720) for colour; whole frame for the gap test',
           'views': len(views), 'views_compared': sum('delta_e_mean' in v for v in views.values())}
    for tag, first, again in (('before', b, g.repeat_before), ('after', a, g.repeat_after)):   # capture noise: the same kit captured twice
        if again: rep.setdefault('repeat_capture_same_kit', {})[tag] = {os.path.splitext(os.path.basename(p))[0]: VC.compare(os.path.join(first, os.path.basename(p)), p)[0]['delta_e_mean'] for p in sorted(glob.glob(os.path.join(again, '*.png')))}
    audit = [k for k in views if not k.startswith('V_')]
    de = np.array([views[k]['delta_e_mean'] for k in audit if 'delta_e_mean' in views[k]])
    if len(de): rep['audit_views_delta_e_mean'] = {'mean': round(float(de.mean()), 3), 'p50': round(float(np.median(de)), 3), 'max': round(float(de.max()), 3),
                                                  'worst_5': sorted(((views[k]['delta_e_mean'], k) for k in audit), reverse=True)[:5], 'views_over_1': int((de > 1).sum())}
    g = [k for k in audit if 'gaps_before' in views[k]]
    if g:
        rep['gap_test'] = {'views': len(g), 'pinholes_before_after': [sum(views[k]['gaps_before']['pinholes'] for k in g), sum(views[k]['gaps_after']['pinholes'] for k in g)],
                           'views_with_pinholes_before_after': [sum(views[k]['gaps_before']['pinholes'] > 0 for k in g), sum(views[k]['gaps_after']['pinholes'] > 0 for k in g)],
                           'gap_px_before_after': [sum(views[k]['gaps_before']['gap_px'] for k in g), sum(views[k]['gaps_after']['gap_px'] for k in g)],
                           'views_with_gaps_before_after': [sum(views[k]['gaps_before']['gap_px'] > 0 for k in g), sum(views[k]['gaps_after']['gap_px'] > 0 for k in g)]}
    rep['overview_views'] = {k: views[k] for k in views if k.startswith('V_')}; rep['per_view'] = views
    json.dump(rep, open(out, 'w'), indent=1)
    print(json.dumps({k: v for k, v in rep.items() if k not in ('per_view',)}, indent=1)[:4000])

if __name__ == '__main__': main()
