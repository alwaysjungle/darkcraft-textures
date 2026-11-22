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
PRE = ('Elden Ring style in-game screenshot, AAA next-gen graphics, dark and oppressive, grand scale. Third-person camera low behind a small burlap doll knight, the player: '
       'we see its back, never its face. The land is made of craft materials the way our world is made of rock and soil, real geology at full size that shows its grain only up close. '
       'The scene text decides every landform, material and colour; the reference photos only show how craft-material grain and glow look. '
       'Never copy objects from the reference photos. Not a diorama, no tabletop, no miniature, no cutting mat, no text, no UI. ')
REVEAL = ('Elden Ring style in-game screenshot, AAA next-gen graphics, grand and breathtaking, epic cinematic shot over the shoulder of a small burlap doll knight standing in a dark doorway after a long climb. '
          'Real landforms at full scale, volumetric light, layered depth. Not a diorama, no tabletop, no miniature, no text, no UI. ')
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
        pr = (REVEAL + scene + '.') if t == 'The Reveal' else (PRE + f'Setting: {W[s]}. Scene: {scene}.')
        out.append({'index': i, 'params': {'model': 'nano_banana_2_1', 'aspect_ratio': '16:9', 'resolution': '2k', 'thinking_level': 'high',
                    'prompt': pr, 'medias': [{'value': v, 'role': 'image_references'} for v in refs]}})
    print(json.dumps(out[frm:frm + n])); print(f'# {len(out)} pending', file=sys.stderr)
elif cmd == 'record':
    for j in json.load(open(a[0])):
        i = j['index']; nm = name(i); out = os.path.join(D, nm + '.jpg'); tmp = out + '.src'
        if subprocess.run(['curl', '-sS', '-f', '-o', tmp, j['url']]).returncode: print(nm, 'FAILED'); continue
        label = f"{i + 1:02d}  {P[i][0]}  {P[i][1]}"
        subprocess.run(['convert', tmp, '-resize', '1920x', '-gravity', 'NorthWest', '-fill', '#000a', '-draw', 'rectangle 0,0 1920,64',
                        '-fill', 'white', '-pointsize', '40', '-annotate', '+20+10', label, out]); os.remove(tmp)
        jb[nm] = {'job_id': j['job_id'], 'url': j['url']}; print(nm, 'saved')
    json.dump(jb, open(JF, 'w'), indent=1)
elif cmd == 'sheets':
    fs = sorted(f for f in os.listdir(D) if re.match(r'\d\d_.*\.jpg$', f))
    for k in range(0, len(fs), 9):
        subprocess.run(['montage', *[os.path.join(D, f) for f in fs[k:k + 9]], '-tile', '3x', '-geometry', '800x450+6+6', '-background', '#111', os.path.join(D, f'sheet_{k // 9 + 1}.jpg')])
    print('sheets', (len(fs) + 8) // 9)
