#!/usr/bin/env python3
"""Plate 01: the road to triple-A, 1% at a time.

0% is today's level, not AAA. 100% is full AAA quality. Each 1% is one real fix with an acceptance test. The road moves on
only when a blind critic passes the step: a fresh reviewer that sees the goal, the acceptance test and the evidence, never how
the work was done or what the builder thinks of it. If the critic fails a step, we stay at that percent and fix it.

    python3 plate01_road.py init                     # write road.json (keeps progress already recorded)
    python3 plate01_road.py scorecard [out.json]     # measure the level now (default Road_to_AAA/scorecard.json)
    python3 plate01_road.py record N verdict.json    # store the critic's verdict for step N; only a PASS moves the road on
    python3 plate01_road.py readme                   # Road_to_AAA/README.md from road.json
"""
import json, os, sys, glob, struct, io, datetime
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__)); AREA = os.path.dirname(os.path.dirname(HERE))
B = os.path.join(AREA, 'breakdown', 'plate01'); KIT = os.path.join(B, 'Map_Pieces', 'kit'); ROAD = os.path.join(B, 'Road_to_AAA')
NEW, HEREW, CALL = 'new model', 'here', 'your call'

# The steps come from the live plan (plan v3: Road_to_AAA/plan_v3.json, written by plate01_road_plan_v3.py).
# Plan v1's steps (the first road) are in git history; plan v2 was the audit version (PLAN_v2.md).
def _plan_steps():
    pj = os.path.join(ROAD, 'plan_v3.json')
    if not os.path.exists(pj):
        import subprocess; subprocess.run([sys.executable, os.path.join(HERE, 'plate01_road_plan_v3.py')], check=True)
    return [(st['phase'], st['title'], st['work'], st['accept'], st['needs']) for st in json.load(open(pj))['steps']]
STEPS = _plan_steps()
assert len(STEPS) == 100, len(STEPS)

def load():
    p = os.path.join(ROAD, 'road.json')
    return json.load(open(p)) if os.path.exists(p) else None

def save(r): json.dump(r, open(os.path.join(ROAD, 'road.json'), 'w'), indent=1)

def init():
    old = load() or {}; byid = {s['id']: s for s in old.get('steps', [])}
    steps = []
    for i, (ph, title, work, accept, needs) in enumerate(STEPS, 1):
        o = byid.get(i, {})
        steps.append({'id': i, 'phase': ph, 'title': title, 'work': work, 'accept': accept, 'needs': needs,
                      'status': o.get('status', 'pending'), 'attempts': o.get('attempts', [])})
    carried = old.get('carried', [])
    if old.get('plan') != 3:   # first init on plan v3: carried notes pointed at plan v1 step numbers
        remap = {8: 78, 57: 68, 100: 100}
        for c in carried:
            if c.get('for_step') in remap: c['for_step'] = remap[c['for_step']]
    r = {'name': 'Plate 01: the road to triple-A', 'plan': 3, 'carried': carried, 'rule': '0% is today\'s level, 100% is full AAA. Each step is 1%. A step counts only when a fresh, blind critic passes it; if it fails, we stay at that percent and fix it.',
         'percent': sum(1 for s in steps if s['status'] == 'passed'), 'steps': steps}
    save(r); return r

# ---------------------------------------------------------------- the scorecard: the level, measured
CT = {5120: np.int8, 5121: np.uint8, 5122: np.int16, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}; NC = {'SCALAR': 1, 'VEC2': 2, 'VEC3': 3, 'VEC4': 4}
def glb(p):
    b = open(p, 'rb').read(); off = 12; j = None; bin_ = b''
    while off < len(b):
        L, T = struct.unpack('<II', b[off:off + 8]); c = b[off + 8:off + 8 + L]; off += 8 + L
        if T == 0x4E4F534A: j = json.loads(c)
        elif T == 0x004E4942: bin_ = c
    return j, bin_
def acc(j, b, i):
    a = j['accessors'][i]; v = j['bufferViews'][a['bufferView']]; n = a['count'] * NC[a['type']]; o = v.get('byteOffset', 0) + a.get('byteOffset', 0)
    return np.frombuffer(b, CT[a['componentType']], n, o).reshape(a['count'], NC[a['type']])

def piece_stats(p):
    from PIL import Image
    j, b = glb(p); A = UVA = 0.0; uv2 = True; tris = 0; bad_uv = []
    for m in j['meshes']:
        for pr in m['primitives']:
            P = acc(j, b, pr['attributes']['POSITION']).astype(float); I = acc(j, b, pr['indices']).reshape(-1, 3).astype(int); tris += len(I)
            A += 0.5 * np.linalg.norm(np.cross(P[I[:, 1]] - P[I[:, 0]], P[I[:, 2]] - P[I[:, 0]]), axis=1).sum()
            if 'TEXCOORD_0' in pr['attributes']:
                U = acc(j, b, pr['attributes']['TEXCOORD_0']).astype(float); a_ = U[I[:, 1]] - U[I[:, 0]]; c_ = U[I[:, 2]] - U[I[:, 0]]
                UVA += 0.5 * np.abs(a_[:, 0] * c_[:, 1] - a_[:, 1] * c_[:, 0]).sum()
            uv2 = uv2 and 'TEXCOORD_1' in pr['attributes']
    sizes = {}; base = None
    for mi, mat in enumerate(j.get('materials', [])):
        refs = {'base': (mat.get('pbrMetallicRoughness') or {}).get('baseColorTexture'), 'normal': mat.get('normalTexture'),
                'rough_metal': (mat.get('pbrMetallicRoughness') or {}).get('metallicRoughnessTexture'), 'emissive': mat.get('emissiveTexture')}
        for k, ref in refs.items():
            if not ref: continue
            if ref.get('texCoord', 0) != 0: bad_uv.append(f"{mat.get('name')}:{k}:texCoord {ref.get('texCoord')}")
            im = j['images'][j['textures'][ref['index']]['source']]; v = j['bufferViews'][im['bufferView']]
            w, h = Image.open(io.BytesIO(b[v.get('byteOffset', 0):v.get('byteOffset', 0) + v['byteLength']])).size
            sizes.setdefault(k, []).append(w)
            if k == 'base' and base is None: base = (w, h)
    dens = float(np.sqrt(min(UVA, 1.0) * base[0] * base[1] / max(A, 1e-9))) if base else None
    return {'tris': tris, 'area_m2': round(A, 1), 'texture_px': {k: max(v) for k, v in sizes.items()}, 'texel_density_px_per_m': round(dens) if dens else None,
            'uv2': uv2, 'missing_uv_refs': bad_uv, 'mb': round(os.path.getsize(p) / 1e6, 2)}

def art_match(render):
    """Region colour difference against the art, by plan surface (Lab), from the plate-camera render."""
    from PIL import Image
    from collections import defaultdict
    L = np.load(os.path.join(B, 'Foundation', 'Regions', 'regions.npz'))['label'][::4, ::4]; R = json.load(open(os.path.join(B, 'Foundation', 'Regions', 'regions.json')))['regions']
    ref = np.asarray(Image.open(os.path.join(B, 'Foundation', 'Reference', 'Plate01_Shard_Fall.png')).convert('RGB').resize((L.shape[1], L.shape[0]), Image.BOX)).astype(float)
    ren = np.asarray(Image.open(render).convert('RGB').resize((L.shape[1], L.shape[0]), Image.BOX)).astype(float)
    def lab(a):
        a = a / 255.; a = np.where(a > 0.04045, ((a + 0.055) / 1.055) ** 2.4, a / 12.92); xyz = a @ np.array([[0.4124, 0.3576, 0.1805], [0.2126, 0.7152, 0.0722], [0.0193, 0.1192, 0.9505]]).T / np.array([0.9505, 1, 1.089])
        f = np.where(xyz > 0.008856, np.cbrt(xyz), 7.787 * xyz + 16 / 116); return np.stack([116 * f[..., 1] - 16, 500 * (f[..., 0] - f[..., 1]), 200 * (f[..., 1] - f[..., 2])], -1)
    grp = defaultdict(list)
    for i, it in enumerate(R): grp[(it.get('plan') or {}).get('surface') or it['class']].append(i + 1)
    out = {}; dE = dL = wt = 0.0
    for s, ids in grp.items():
        m = np.isin(L, ids)
        if m.sum() < 120: continue
        a, c = lab(ref[m].mean(0)), lab(ren[m].mean(0)); e = float(np.linalg.norm(c - a))
        out[s] = {'dL': round(float(c[0] - a[0]), 1), 'dE': round(e, 1)}; dE += e * m.sum(); dL += abs(c[0] - a[0]) * m.sum(); wt += m.sum()
    return {'weighted_dE': round(dE / wt, 2), 'weighted_abs_dL': round(dL / wt, 2), 'frame_dL': round(float(lab(ren.reshape(-1, 3).mean(0))[0] - lab(ref.reshape(-1, 3).mean(0))[0]), 1), 'by_surface': out}

def shading(kit_dir=KIT):
    """Road step 5's measures (plate01_normal_breaks.py), on the scorecard so that every later step re-checks them: per piece (the
    structural pieces, and the dressing as one piece: every instance as drawn, and again each mesh once), the share of interior
    edges with a normal break above 40 degrees (the limit is 2%), and how far the shading normal turns along the edges off the
    real creases (p90, in degrees: the facet measure; for the dressing pooled over the husk off its creases and every edge of
    the props and roots)."""
    sys.path.insert(0, HERE); import plate01_normal_breaks as NB
    rep = NB.check(kit_dir); out = {}
    for k, r in rep['pieces'].items():
        out[k] = {'normal_break_above_40_deg_share': r['normal_break_above_40_deg_share'],
                  'normal_turn_off_the_creases_deg_p90': r['real_creases']['normal_turn_off_the_creases_deg_p50_p90_p99'][1]}
        if k == 'P01-DRESSING': out[k]['each_mesh_once_normal_break_above_40_deg_share'] = r['each_mesh_once']['normal_break_above_40_deg_share']
    return {'all_within_the_limit': rep['all_pass'], 'pieces': out}

def scorecard(out=None):
    kit = json.load(open(os.path.join(KIT, 'kit.json'))); leaks = json.load(open(os.path.join(KIT, 'leaks.json'))) if os.path.exists(os.path.join(KIT, 'leaks.json')) else {}
    g = json.load(open(os.path.join(KIT, 'walk_grid.json'))); H = np.array([np.nan if v is None else v for v in g['h']]).reshape(g['ny'], g['nx']); c = g['cell']
    def zone(x0, x1, y0, y1):
        a = H[int(y0 / c):int(y1 / c), int(x0 / c):int(x1 / c)]; a = a[(a < 2.0) & ~np.isnan(a)]; return round(float(np.median(a)), 2) if a.size else None
    walk = (H < 1.6) & ~np.isnan(H)
    from collections import deque
    sy, sx = int(12.0 / c), int(12.0 / c); seen = np.zeros_like(walk); q = deque([(sy, sx)]); seen[sy, sx] = True
    while q:
        j_, i_ = q.popleft()
        for dj, di in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            a_, b_ = j_ + dj, i_ + di
            if 0 <= a_ < H.shape[0] and 0 <= b_ < H.shape[1] and walk[a_, b_] and not seen[a_, b_] and H[a_, b_] - H[j_, i_] < 0.55: seen[a_, b_] = True; q.append((a_, b_))
    pieces = {os.path.basename(p)[:-4]: piece_stats(p) for p in sorted(glob.glob(os.path.join(KIT, 'P01-*.glb')))}
    for pid, v in pieces.items():
        s = kit['pieces'].get(pid, {}).get('scale_xyz')
        if s and pid not in ('P01-FLOOR', 'P01-ROOF', 'P01-C', 'P01-DRESSING'): v['height_to_width_scale'] = round(s[2] / float(np.sqrt(s[0] * s[1])), 2)
    rs = leaks.get('roof_seal', {}); fl = [k for k, v in (leaks.get('contacts') or {}).items() if v.get('note') == 'floating']
    sc = {'when': datetime.datetime.now(datetime.timezone.utc).strftime('%Y-%m-%d %H:%M UTC'),
          'structure': {'wall_faces_without_roof': rs.get('no_roof_over_the_wall'), 'median_wall_top_gap_m': (rs.get('gap_m_p10_p50_p90') or [None] * 3)[1],
                        'plate_camera_void_share': kit.get('plate_camera_void_share'), 'level_leak_rays': sum(x['rays'] for x in leaks.get('wall_gaps', [])),
                        'upward_leak_rays': sum(x['rays'] for x in leaks.get('roof_gaps', [])), 'seams_m': kit.get('seam_disagreement_m')},
          'plan_heights_m': {'bench_NE (plan 0.5)': zone(15, 19.5, 19.5, 21.5), 'R01_lip (plan 0.3)': zone(18.5, 20, 10.5, 12), 'heap_top (plan 1.2)': zone(11, 13, 11, 13)},
          'route': {'walkable_m2': round(float(walk.sum() * c * c), 1), 'reachable_from_heap_m2': round(float(seen.sum() * c * c), 1),
                    'exit_passage_reachable': bool(seen[int(10.8 / c):int(11.6 / c), int(22 / c):int(22.8 / c)].any())},
          'pieces': pieces, 'shading': shading(), 'floating_props': fl,
          'engine': {'collision': bool(glob.glob(os.path.join(KIT, 'collision', '*.glb'))), 'lods': bool(glob.glob(os.path.join(KIT, 'lod', '*.glb'))),
                     'uv2_on_every_piece': all(v['uv2'] for k, v in pieces.items() if k != 'P01-DRESSING'), 'navmesh': os.path.exists(os.path.join(KIT, 'navmesh.glb')),
                     'missing_uv_refs': {k: v['missing_uv_refs'] for k, v in pieces.items() if v['missing_uv_refs']}},
          'art_match': art_match(os.path.join(KIT, 'renders', 'plate_camera.png'))}
    out = out or os.path.join(ROAD, 'scorecard.json'); json.dump(sc, open(out, 'w'), indent=1); return sc

def record(n, verdict_path):
    r = load() or init(); v = json.load(open(verdict_path)); s = r['steps'][n - 1]
    first_open = next((x['id'] for x in r['steps'] if x['status'] != 'passed'), None)
    assert n == first_open, f'one percent at a time: the next step is {first_open}, not {n}'
    ok = str(v.get('verdict', '')).upper() == 'PASS'
    s['attempts'].append({'when': datetime.datetime.now(datetime.timezone.utc).strftime('%Y-%m-%d %H:%M UTC'), 'verdict': 'PASS' if ok else 'FAIL',
                          'file': os.path.relpath(verdict_path, ROAD), 'summary': v.get('summary') or v.get('notes', '')})
    s['status'] = 'passed' if ok else 'failed'; r['percent'] = sum(1 for x in r['steps'] if x['status'] == 'passed'); save(r); readme(r)
    print(f"step {n}: {'PASS' if ok else 'FAIL'} -> road at {r['percent']}%")

def readme(r=None):
    r = r or load(); pct = r['percent']; nxt = next((s for s in r['steps'] if s['status'] != 'passed'), None)
    bar = '█' * (pct // 2) + '░' * (50 - pct // 2)
    L = ['# Plate 01 · the road to triple-A', '', f'**{pct}%** `{bar}`', '',
         '0% is the level as it stood at the audit, not AAA. 100% is full AAA quality. Each step is 1%: one real fix with an acceptance test.',
         '',
         'A step counts only when a **blind critic** passes it. The critic is a fresh reviewer for every step: it sees the goal, the acceptance test and the evidence, but never how the work was done or what the builder thinks of it. If it fails the step, the road stays at that percent until the fix is real. See `CRITIC.md`.', '',
         f"**Next:** step {nxt['id']}, {nxt['title']}." if nxt else '**Done: AAA.**', '',
         'The plan is plan v3 (`PLAN_v3.md`): every step is done here with the assets you gave, and the decisions are recorded there.', '']
    bp = os.path.join(ROAD, 'scorecard_baseline.json')
    if os.path.exists(bp):   # where the road started: the numbers each step is measured against
        b0 = json.load(open(bp)); st0 = b0['structure']; ph0 = b0['plan_heights_m']; am0 = b0['art_match']
        walls0 = [v['texel_density_px_per_m'] for k, v in b0['pieces'].items() if v.get('height_to_width_scale')]
        L += ['## Where the road starts (0%)', '', '| Measure | At 0% | AAA target |', '|---|---|---|',
              f"| Wall faces with no roof over them | {st0['wall_faces_without_roof']:.0%} | 0% |",
              f"| Leak rays (level / upward, other than the sky hole) | {st0['level_leak_rays']} / {st0['upward_leak_rays']} | 0 / 0 |",
              f"| Worst seam disagreement | {max(st0['seams_m'].values())} m | at most 0.5 m |",
              f"| Bench, R01 lip, heap top (plan 0.5, 0.3, 1.2 m) | {', '.join(str(v) for v in ph0.values())} m | plan heights |",
              f"| Wall texel density | {min(walls0)}-{max(walls0)} px/m | at least 512 px/m |",
              f"| Wall height-to-width scale | up to {max(v['height_to_width_scale'] for v in b0['pieces'].values() if v.get('height_to_width_scale'))} | at most 1.2 |",
              f"| Plate camera against the art (region-weighted delta-E) | {am0['weighted_dE']} | at most 6 |",
              f"| Collision, LODs, lightmap UVs, navmesh | {'none' if not any(b0['engine'][k] for k in ('collision', 'lods', 'uv2_on_every_piece', 'navmesh')) else 'partial'} | all |", '']
    if r.get('carried'):   # notes a critic left for later steps
        L += ['## Carried forward from critics', ''] + [f"- **For step {c['for_step']}** (from step {c['from_step']}): {c['note']}" if c['for_step'] else f"- (from step {c['from_step']}) {c['note']}" for c in r['carried']] + ['']
    revs = [(s, rv) for s in r['steps'] for rv in s.get('revisions', [])]
    if revs:   # acceptance tests changed after the plan was written: the old text stays on record, with the reason
        L += ['## Plan revisions', '', 'Steps whose work or acceptance changed after plan v3 was written. The old text is kept here, and the evidence for the step that made the change shows it to that step\'s critic.', '']
        for s, rv in revs:
            L += [f"- **Step {s['id']}, {s['title']}** (changed at step {rv['at_step']}, {rv['when']}). {rv['why']}",
                  f"  - Work was: {rv['was']['work']}", f"  - Acceptance was: {rv['was']['accept']}"]
        L.append('')
    for ph in dict.fromkeys(s['phase'] for s in r['steps']):
        L += [f'## {ph}', '', '| % | Step | Acceptance | Needs | Status |', '|---|---|---|---|---|']
        for s in [x for x in r['steps'] if x['phase'] == ph]:
            st = {'passed': 'passed', 'failed': f"failed ({len(s['attempts'])} tries)", 'pending': ''}[s['status']]
            esc = lambda t: t.replace('|', '\\|')
            L.append(f"| {s['id']} | **{esc(s['title'])}**: {esc(s['work'])} | {esc(s['accept'])} | {s['needs']} | {st} |")
        L.append('')
    open(os.path.join(ROAD, 'README.md'), 'w').write('\n'.join(L))

if __name__ == '__main__':
    os.makedirs(ROAD, exist_ok=True); cmd = sys.argv[1] if len(sys.argv) > 1 else 'readme'
    if cmd == 'init': r = init(); readme(r); print('road:', len(r['steps']), 'steps, at', r['percent'], '%')
    elif cmd == 'scorecard': print(json.dumps(scorecard(sys.argv[2] if len(sys.argv) > 2 else None), indent=1)[:3000])
    elif cmd == 'record': record(int(sys.argv[2]), sys.argv[3])
    else: readme()
