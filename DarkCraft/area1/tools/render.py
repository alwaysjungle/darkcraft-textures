#!/usr/bin/env python3
"""Render step (runs every loop before judging).

  python3 tools/render.py requests            # print the generate_image_batch requests JSON (one per slice)
  python3 tools/render.py fetch N JOBS.json   # download finished renders to renders/roundN/Sx.png
JOBS.json = [{"index": i, "url": "..."}]; index i maps to ORDER[i].
"""
import json, os, re, sys, subprocess
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ORDER = ['S1', 'S2', 'S3', 'S6', 'S4', 'S5']
H = json.load(open(os.path.join(ROOT, 'tools', 'higgs.json')))
PRE = ('Elden Ring style in-game screenshot, AAA next-gen graphics, grand and imposing, epic cinematic third-person wide shot. '
       'The world itself is made of real craft materials at colossal scale: the craft IS the land, not a miniature, every material showing its true texture at enormous size. '
       'A lone small burlap doll knight with button eyes, the player, stands tiny against it all for scale. Volumetric fog, layered depth from near to far. '
       'Match the materials and colours of the reference photos. Not a diorama, no tabletop, no tilt-shift, no cutting mat, no text, no UI. ')

if sys.argv[1] == 'requests':
    reqs = []
    for i, s in enumerate(ORDER):
        t = open(os.path.join(ROOT, 'slices', s + '.md'), encoding='utf-8').read()
        m = re.search(r'^```prompt[ \t]*\n(.*?)^```', t, re.S | re.M)
        p = (m.group(1).strip() if m else 'MISSING PROMPT').replace('\n', ' ')
        pre = PRE + (H.get('surface_note', '') + ' ' if s in ('S3', 'S4', 'S5', 'S6') else '')
        reqs.append({'index': i, 'params': {'model': H['model'], 'aspect_ratio': H['aspect_ratio'], 'resolution': H['resolution'],
                     'prompt': pre + p, 'medias': [{'value': v, 'role': 'image_references'} for v in list((H['surface_refs'] if s in ('S3', 'S4', 'S5', 'S6') else H['style_refs']).values()) + list(H.get('slice_refs', {}).get(s, {}).values())]}})
    print(json.dumps(reqs))
elif sys.argv[1] == 'fetch':
    rnd, jobs = sys.argv[2], json.load(open(sys.argv[3]))
    d = os.path.join(ROOT, 'renders', f'round{rnd}'); os.makedirs(d, exist_ok=True)
    for j in jobs:
        s = ORDER[j['index']]; tmp = os.path.join(d, s + '.src')
        r = subprocess.run(['curl', '-sS', '-f', '-o', tmp, j['url']], capture_output=True, text=True)
        if r.returncode:
            print(s, 'FAILED', r.stderr.strip()); continue
        subprocess.run(['convert', tmp, '-resize', '1600x', os.path.join(d, s + '.jpg')]); os.remove(tmp)
        print(s, 'saved', os.path.join(d, s + '.jpg'))
