#!/usr/bin/env python3
"""Render step (runs every loop before judging): a three-frame storyboard per slice.

  python3 tools/render.py requests [--part 1|2] [--slice S2,S3]   # print generate_image_batch requests (max 12 per call)
  python3 tools/render.py fetch N JOBS.json       # download finished renders to renders/roundN/Sx_k.jpg
Each slice's Sketches sheet holds up to three ```prompt blocks: (1) arrival, (2) signature set piece, (3) exit or climax.
Request index = slice_index * 3 + (k - 1).
"""
import json, os, re, sys, subprocess
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ORDER = ['S1', 'S2', 'S3', 'S4', 'S5', 'S6']
H = json.load(open(os.path.join(ROOT, 'tools', 'higgs.json')))
PRE = ('Elden Ring style in-game screenshot, AAA next-gen graphics, dark, claustrophobic and oppressive. '
       'Third-person camera close behind a small burlap doll knight with button eyes, the player, in a tight underground tunnel that dwarfs it and presses in on every side. '
       'The land itself is made of craft materials the way our world is made of rock and soil: every wall, floor and roof reads first as real cave geology at full size and shows its material grain only up close. '
       'The only light is the glow of the land itself, in pools, with deep darkness, blind corners and hidden recesses between. Match the materials, colours and glow of the reference photos, but never their tabletop. '
       'No open cavern, no distant buildings, not a diorama, no tabletop, no miniature, no model houses, no cutting mat, no text, no UI. ')

# The S6 reveal is the one open view in the demo (H13a): the doors open from the dark onto the vast green world.
PRE_REVEAL = ('Elden Ring style in-game screenshot, AAA next-gen graphics, grand and breathtaking, epic cinematic third-person shot over the shoulder of a small burlap doll knight with button eyes, the player, '
              'standing in a dark doorway after a long claustrophobic climb. The land itself is made of craft materials the way our world is made of rock and soil, real landforms at full scale showing their material grain only up close. '
              'Volumetric light, layered depth from near to far. Not a diorama, no tabletop, no miniature, no model houses, no cutting mat, no text, no UI. ')

def reqs():
    out = []
    for i, s in enumerate(ORDER):
        p = os.path.join(ROOT, 'slices', s + '.md')
        if not os.path.exists(p): continue
        t = open(p, encoding='utf-8').read()
        prompts = [m.strip().replace('\n', ' ') for m in re.findall(r'^```prompt[ \t]*\n(.*?)^```', t, re.S | re.M)][:3]
        refs = list(H['style_refs'].values()) + list(H.get('slice_refs', {}).get(s, {}).values())
        for k, pr in enumerate(prompts, 1):
            pre = (PRE_REVEAL + H.get('reveal_note', '') + ' ') if s == 'S6' and k == len(prompts) else PRE
            out.append({'index': i * 3 + k - 1, 'params': {'model': H['model'], 'aspect_ratio': H['aspect_ratio'], 'resolution': H['resolution'],
                        'prompt': pre + pr, 'medias': [{'value': v, 'role': 'image_references'} for v in refs]}})
    return out

if sys.argv[1] == 'requests':
    r = reqs()
    part = sys.argv[sys.argv.index('--part') + 1] if '--part' in sys.argv else None
    if '--slice' in sys.argv:
        keep = sys.argv[sys.argv.index('--slice') + 1].split(',')
        r = [x for x in r if ORDER[x['index'] // 3] in keep]
    print(json.dumps(r[:12] if part == '1' else r[12:] if part == '2' else r))
elif sys.argv[1] == 'fetch':
    rnd, jobs = sys.argv[2], json.load(open(sys.argv[3]))
    d = os.path.join(ROOT, 'renders', f'round{rnd}'); os.makedirs(d, exist_ok=True)
    for j in jobs:
        s, k = ORDER[j['index'] // 3], j['index'] % 3 + 1
        tmp = os.path.join(d, f'{s}_{k}.src')
        r = subprocess.run(['curl', '-sS', '-f', '-o', tmp, j['url']], capture_output=True, text=True)
        if r.returncode:
            print(s, k, 'FAILED', r.stderr.strip()); continue
        subprocess.run(['convert', tmp, '-resize', '1600x', os.path.join(d, f'{s}_{k}.jpg')]); os.remove(tmp)
        print(s, k, 'saved')
