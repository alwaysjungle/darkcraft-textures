#!/usr/bin/env python3
"""80 plates, one per named place in the round-5 plan (plates/plates_src.py).
  python3 tools/plates.py requests [--from N] [--n 8]   # pending generate_image_batch requests (index = plate number - 1)
  python3 tools/plates.py record JOBS.json              # [{"index", "job_id", "url"}]: download, stamp the number and name
  python3 tools/plates.py sheets                        # labelled contact sheets plates/sheet_N.jpg
"""
import json, os, re, sys, subprocess
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
D = os.path.join(ROOT, 'plates'); ns = {}
exec(open(os.path.join(D, 'plates_src.py')).read(), ns); W, P = ns['W'], ns['P']
H = json.load(open(os.path.join(ROOT, 'tools', 'higgs.json')))
PRE = ('Elden Ring style environment concept render for level building, AAA next-gen graphics, dark and oppressive, grand scale. '
       'An empty place: no characters, no people, no dolls, no creatures, no enemies anywhere. '
       'Raised three-quarter view looking into the space so its whole layout reads: passages, walls, drops, ledges and structures. '
       'The top-down map reference shows the layout around this place, which is the square ringed in cyan: follow where its passages, walls, drops and structures sit, '
       'but never draw the map itself, its grid, colours, red line, markers, ring or text. '
       'The land is made of craft materials the way our world is made of rock and soil, real geology at full size that shows its grain only up close. '
       'The scene text decides every landform, material and colour; the terrain photos only show how craft-material grain and glow look. '
       'Never copy objects from the photos. Not a diorama, no tabletop, no miniature, no cutting mat, no text, no UI. ')
REVEAL = ('Elden Ring style environment concept render, grand and breathtaking, epic cinematic view out of a dark doorway on a crag after a long climb, no characters anywhere. '
          'Real landforms at full scale, volumetric light, layered depth. Not a diorama, no tabletop, no miniature, no text, no UI. ')
MAPS = json.load(open(os.path.join(D, 'maps', 'ids.json'))) if os.path.exists(os.path.join(D, 'maps', 'ids.json')) else {}
JF = os.path.join(D, 'jobs.json')
jb = json.load(open(JF)) if os.path.exists(JF) else {}
def name(i): return f"{i + 1:02d}_{P[i][0]}_{re.sub(r'[^A-Za-z0-9]+', '_', P[i][1]).strip('_')}"
cmd, a = sys.argv[1], sys.argv[2:]
if cmd == 'requests':
    frm = int(a[a.index('--from') + 1]) if '--from' in a else 0; n = int(a[a.index('--n') + 1]) if '--n' in a else 8
    out = []
    for i, (s, t, scene) in enumerate(P):
        if name(i) in jb: continue
        sr = H['slice_refs'][s]; refs = list(sr.values() if isinstance(sr, dict) else sr)
        mk = f'{i + 1:02d}'
        if t != 'The Reveal':
            if mk not in MAPS: continue  # map crop not uploaded yet
            refs = [MAPS[mk]] + refs
        pr = (REVEAL + scene + '.') if t == 'The Reveal' else (PRE + f'Setting: {W[s]}. Scene: {scene}.')
        out.append({'index': i, 'params': {'model': 'nano_banana_2_1', 'aspect_ratio': '16:9', 'resolution': '2k', 'thinking_level': 'high',
                    'prompt': pr, 'medias': [{'value': v, 'role': 'image_references'} for v in refs]}})
    print(json.dumps(out[frm:frm + n])); print(f'# {len(out)} pending', file=sys.stderr)
elif cmd == 'record':
    for j in json.load(open(a[0])):
        i = j['index']; nm = name(i); out = os.path.join(D, nm + '.jpg'); tmp = out + '.src'
        if subprocess.run(['curl', '-sS', '-f', '-o', tmp, j['url']]).returncode: print(nm, 'FAILED'); continue
        label = f"{i + 1:02d}  {P[i][0]}  {P[i][1]}"
        subprocess.run(['convert', tmp, '-resize', '1920x', '-gravity', 'SouthWest', '-fill', '#000b', '-draw', 'rectangle 0,1046 620,1080',
                        '-fill', 'white', '-pointsize', '22', '-annotate', '+10+6', label, out]); os.remove(tmp)
        jb[nm] = {'job_id': j['job_id'], 'url': j['url']}; print(nm, 'saved')
    json.dump(jb, open(JF, 'w'), indent=1)
elif cmd == 'sheets':
    fs = sorted(f for f in os.listdir(D) if re.match(r'\d\d_.*\.jpg$', f))
    for k in range(0, len(fs), 9):
        subprocess.run(['montage', *[os.path.join(D, f) for f in fs[k:k + 9]], '-tile', '3x', '-geometry', '800x450+6+6', '-background', '#111', os.path.join(D, f'sheet_{k // 9 + 1}.jpg')])
    print('sheets', (len(fs) + 8) // 9)
