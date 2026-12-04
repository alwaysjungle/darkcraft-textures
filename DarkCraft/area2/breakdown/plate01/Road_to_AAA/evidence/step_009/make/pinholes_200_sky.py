#!/usr/bin/env python3
"""Road step 9: the pinholes of the 200 more random views (step 4's extra_shots.json) that are new or gone between step 8's kit and this
one: are their pixels sky seen through the sky hole?

The traces (step 8's trace_200_after.json, this step's trace_200_after.json: plate01_pinhole_trace.py --all-pixels --check 200
--kit-only) list each view's pinholes (background blobs under 30 px) by their first pixel. A pinhole is new when no pinhole of the same
view starts at the same pixel in step 8's trace, and gone the other way round. For each, its blob is found again in its kit's mask
(masks_200_after.npz of step 8 or of this step; plate01_pinhole_trace.blobs, 8-connected), and each of its pixels is tested with the
trace's own sky-hole rule (plate01_pinhole_trace.roof_openings and .sky_share, on that kit: the ray crosses the lid's height inside the
lid). Reported per pinhole: view, first pixel, size, nearest pieces (from the trace), and how many of its pixels leave through the sky
hole.
    python3 pinholes_200_sky.py KIT_BEFORE KIT_AFTER TRACE_BEFORE.json TRACE_AFTER.json MASKS_BEFORE.npz MASKS_AFTER.npz SHOTS.json OUT.json"""
import json, os, sys
import numpy as np
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown'))
import plate01_pinhole_trace as T


def main():
    kb, ka, tb, ta, mb, ma, shots_path, dest = sys.argv[1:9]
    shots = {s['id']: s for s in json.load(open(shots_path))}; TB, TA = json.load(open(tb)), json.load(open(ta)); out = {}
    for lab, kd, Tm, To, mp in (('new', ka, TA, TB, ma), ('gone', kb, TB, TA, mb)):
        K = T.load_kit(kd); hole = json.load(open(os.path.join(kd, 'kit.json')))['sky_hole']; S = T.roof_openings(K, hole); rows = []
        for v, d in sorted(Tm['views'].items()):
            other = {tuple(p['at']) for p in To['views'][v].get('pinhole_list', [])}
            for p in d.get('pinhole_list', []):
                if tuple(p['at']) in other: continue
                M = T.masks(mp, [v])[v]; _, lb, _ = T.blobs(M); x, y = p['at']; k = lb[y, x]
                qy, qx = np.nonzero(lb == k) if k else (np.array([y]), np.array([x]))
                sky = T.sky_share(T.camera(shots[v]['pos'], shots[v]['at']), qx, qy, S)
                rows.append({'view': v, 'at': p['at'], 'px': p['px'], 'blob_px_found_again': int(len(qx)), 'through_the_sky_hole_px': int(sky.sum()),
                             'touches_frame_edge': p.get('touches_frame_edge'), 'nearest_pieces_mm_at_m': p['nearest_pieces_mm_at_m']})
        out[lab] = {'kit': kd, 'sky_hole_lid_z_m': S.get('lid_z'), 'pinholes': rows, 'count': len(rows), 'px': sum(r['px'] for r in rows),
                    'px_through_the_sky_hole': sum(r['through_the_sky_hole_px'] for r in rows)}
    rep = {'what': __doc__.split('\n    python3')[0].strip(), **out}
    json.dump(rep, open(dest, 'w'), indent=1)
    for lab in ('new', 'gone'):
        print(lab, out[lab]['count'], out[lab]['px'], 'through the hole', out[lab]['px_through_the_sky_hole'], 'lid', out[lab]['sky_hole_lid_z_m'])
        for r in out[lab]['pinholes']: print('   ', r)


if __name__ == '__main__':
    main()
