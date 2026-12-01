"""Plate 01 Shard Fall, steps 1-2 completion: open paths, occlusion and uncertainty on every traced piece, an editable SVG
overlay, and review notes on unresolved and inferred edges. Run after plate01_stones.py, plate01_regions.py, plate01_scene_plan.py.

    python3 plate01_trace_review.py -> Stones/{stones.json (+open_edges, support, occlusion, uncertain), Overlay.svg, Review_Notes.json, Review_Notes.md}
"""
import os, json, cv2, numpy as np
HERE = os.path.dirname(os.path.abspath(__file__)); F = os.path.join(os.path.dirname(os.path.dirname(HERE)), 'breakdown', 'plate01', 'Foundation')
SJ = os.path.join(F, 'Stones', 'stones.json')

def main():
    st = json.load(open(SJ)); rg = json.load(open(os.path.join(F, 'Regions', 'regions.json')))['regions']
    lab = np.load(os.path.join(F, 'Regions', 'regions.npz'))['label'].astype(np.int32); H, W = lab.shape
    I = cv2.imread(os.path.join(F, 'Reference', 'Plate01_Shard_Fall.png')); L = cv2.GaussianBlur(cv2.cvtColor(I, cv2.COLOR_BGR2Lab)[..., 0].astype(np.float32) * 100 / 255, (0, 0), 1.2)
    G = np.hypot(cv2.Sobel(L, cv2.CV_32F, 1, 0), cv2.Sobel(L, cv2.CV_32F, 0, 1)); Gm = cv2.dilate(G, np.ones((7, 7), np.uint8))
    occ_ids = {int(r['id'][1:]): r['name'] for r in rg if r['class'] in ('prop', 'effect')}
    occ = np.isin(lab, list(occ_ids)); occd = cv2.dilate(occ.astype(np.uint8), np.ones((9, 9), np.uint8)).astype(bool)
    T = float(np.percentile(Gm[np.array([p for s in st['stones'] for p in s['outline']])[:, 1].clip(0, H - 1), np.array([p for s in st['stones'] for p in s['outline']])[:, 0].clip(0, W - 1)], 25))
    unresolved, inferred = [], []
    for s in st['stones']:
        o = np.array(s['outline'], int); x = o[:, 0].clip(0, W - 1); y = o[:, 1].clip(0, H - 1)
        frame = (x <= 2) | (y <= 2) | (x >= W - 3) | (y >= H - 3); oc = occd[y, x]; weak = Gm[y, x] < T
        bad = frame | oc | weak; reason = np.where(frame, 'frame', np.where(oc, 'occluded', np.where(weak, 'fades', '')))
        runs, cur = [], []
        for i in range(len(o) + 1):
            j = i % len(o)
            if i < len(o) and bad[j]: cur.append(j)
            else:
                if len(cur) >= 3: runs.append(cur)
                cur = []
        s['open_edges'] = [{'path': o[r_].tolist(), 'why': max(set(reason[r_].tolist()), key=reason[r_].tolist().count)} for r_ in runs]
        s['support'] = round(float(1 - bad.mean()), 3)
        by = sorted({occ_ids[int(v)] for v in np.unique(lab[y[oc], x[oc]]) if int(v) in occ_ids}) if oc.any() else []
        if oc.any() and not by:  # occluder lies just outside the outline: look in the 9 px ring
            ring = cv2.dilate((cv2.imread(os.path.join(F, 'Stones', 'stone_ids.png'), cv2.IMREAD_UNCHANGED)[max(0, s['bbox'][1] - 6):s['bbox'][3] + 6, max(0, s['bbox'][0] - 6):s['bbox'][2] + 6] == int(s['id'][1:])).astype(np.uint8), np.ones((9, 9), np.uint8))
            sub = lab[max(0, s['bbox'][1] - 6):s['bbox'][3] + 6, max(0, s['bbox'][0] - 6):s['bbox'][2] + 6][ring.astype(bool)]
            by = sorted({occ_ids[int(v)] for v in np.unique(sub) if int(v) in occ_ids})
        s['occlusion'] = {'occluded': bool(oc.any()), 'by': by, 'frame_cut': bool(frame.any()), 'occluded_frac': round(float(oc.mean()), 3)}
        s['uncertain'] = bool(s['support'] < 0.55 or s['area_px'] < 150)
        if s['uncertain']: unresolved.append({'id': s['id'], 'kind': s['kind'], 'support': s['support'], 'area_px': s['area_px'], 'why': 'weak or occluded outline' if s['support'] < 0.55 else 'very small'})
        if s['open_edges']: inferred.append({'id': s['id'], 'open_edges': len(s['open_edges']), 'whys': sorted({e['why'] for e in s['open_edges']})})
    flags = [{'id': j['id'], 'between': j['between'], 'kind': j['kind'], 'traced_px': j['median_px'], 'art_px': j['art_median_px']} for j in st['seams'] if j['flag']]
    st['counts']['open_edges'] = sum(len(s['open_edges']) for s in st['stones']); st['counts']['uncertain_stones'] = len(unresolved)
    st['counts']['occluded_stones'] = sum(s['occlusion']['occluded'] for s in st['stones'])
    json.dump(st, open(SJ, 'w'), separators=(',', ':'))
    notes = {'edge_support_threshold_gradient': round(T, 2), 'unresolved_stones': unresolved, 'flagged_seams_gap_too_wide': flags,
             'open_edges': inferred,
             'blind_spots': [
                 {'where': 'back wall behind the light shaft (haze)', 'handling': 'no cleaner reference of this view exists (the refart guide is grey-box geometry only); clay courses are traced where the haze leaves an edge, the albedo under the haze is inpainted from the neighbouring courses (Telea) before the material is made'},
                 {'where': 'heap shards under the two doll husks', 'handling': 'shards end in open edges at the husks; the heap surface continues the grit and shard pattern under them (inferred)'},
                 {'where': 'clay behind candles, fungus, brass wires and roots', 'handling': 'props are traced as regions; the surface behind them is inpainted for the material and rebuilt as plan geometry'},
                 {'where': 'everything outside the frame (west wall, behind the camera)', 'handling': 'inferred from the plan outline and the nearest observed material'}],
             'counts': st['counts']}
    json.dump(notes, open(os.path.join(F, 'Stones', 'Review_Notes.json'), 'w'), indent=1)
    md = ['# Plate 01 · trace review notes', '', f"Stones {st['counts']['stones']} · seams {st['counts']['seams']} · fissures {st['counts']['fissures']} · open edges {st['counts']['open_edges']} · occluded stones {st['counts']['occluded_stones']} · uncertain stones {len(unresolved)} · flagged seams {len(flags)}", '',
          'An outline vertex is *supported* when the art shows an edge within 3 px (gradient above the 25th percentile of all outlines); runs of 3+ unsupported vertices are open paths with a reason: `occluded` (a prop or effect lies across it), `fades` (the edge dissolves into shadow or haze) or `frame` (cut by the image border).', '',
          '## Unresolved (kept identifiable)', ''] + [f"- {u['id']} {u['kind']}: support {u['support']}, {u['area_px']} px ({u['why']})" for u in unresolved[:80]] + \
         ['', '## Seams still wider in the trace than in the art', ''] + [f"- {f_['id']} {f_['kind']} {' / '.join(f_['between'])}: traced {f_['traced_px']} px, art {f_['art_px']} px" for f_ in flags] + \
         ['', '## Blind spots', ''] + [f"- **{b['where']}**: {b['handling']}" for b in notes['blind_spots']]
    open(os.path.join(F, 'Stones', 'Review_Notes.md'), 'w').write('\n'.join(md) + '\n')
    svg(st, W, H)
    print(json.dumps({k: st['counts'][k] for k in ('stones', 'open_edges', 'occluded_stones', 'uncertain_stones', 'seams_flagged_too_wide')}))

def svg(st, W, H):
    col = {'floor plate': '#5ae6ff', 'heap shard': '#ffd25a', 'loose shard': '#7dffa0', 'clay': '#ff9f78', 'pebble': '#d27cff'}
    pts = lambda a: ' '.join(f'{p[0]},{p[1]}' for p in a)
    out = [f'<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 {W} {H}" width="{W}" height="{H}">',
           f'<image xlink:href="../Reference/Plate01_Shard_Fall.png" href="../Reference/Plate01_Shard_Fall.png" width="{W}" height="{H}"/>', '<g id="stones" fill="none" stroke-width="2">']
    for s in st['stones']:
        out.append(f'<polygon id="{s["id"]}" data-kind="{s["kind"]}" data-support="{s["support"]}" stroke="{col.get(s["kind"], "#fff")}" points="{pts(s["outline"])}"/>')
    out.append('</g><g id="open_edges" fill="none" stroke="#ff3b2f" stroke-width="3" stroke-dasharray="8 6">')
    for s in st['stones']:
        for k, e in enumerate(s['open_edges']): out.append(f'<polyline id="{s["id"]}-open{k + 1}" data-why="{e["why"]}" points="{pts(e["path"])}"/>')
    out.append('</g><g id="seams" fill="none" stroke-width="2">')
    for j in st['seams']:
        out.append(f'<polyline id="{j["id"]}" data-kind="{j["kind"]}" data-median-px="{j["median_px"]}" data-art-px="{j["art_median_px"]}" stroke="{"#ffc400" if j["kind"] == "gold seam" else "#cfcfcf"}" points="{pts(j["path"])}"/>')
    out.append('</g><g id="fissures" fill="none" stroke="#ff4040" stroke-width="4">')
    for f_ in st['fissures']: out.append(f'<polyline id="{f_["id"]}" points="{pts(f_["path"])}"/>')
    out.append('</g></svg>')
    open(os.path.join(F, 'Stones', 'Overlay.svg'), 'w').write('\n'.join(out))

if __name__ == '__main__':
    main()
