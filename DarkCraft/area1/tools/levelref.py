#!/usr/bin/env python3
"""Level-development reference images: one image per part of the map, major and minor.

  python3 tools/levelref.py coverage Sx              # every map id (R A Q V E I H D) must be in some shot's covers
  python3 tools/levelref.py requests Sx --wave major|minor|redo [--from N] [--n 12]
                                                     # print generate_image_batch requests (index = shot position)
  python3 tools/levelref.py record Sx JOBS.json      # JOBS: [{"index": i, "job_id": "...", "url": "..."}]; saves job ids, downloads images
  python3 tools/levelref.py sheets Sx                # labelled 3x2 contact sheets levelref/Sx/sheet_N.jpg
  python3 tools/levelref.py index                    # levelref/INDEX.md: every shot, what it covers, its image
Shot lists live in levelref/shots_Sx.json:
  {"slice": "S1", "shots": [{"id": "S1-01", "tier": "major|minor", "title": "...", "square": "B10", "elev": -620,
    "covers": ["S1.R01", ...], "anchor": "<id of a major shot of the same landmark, or null>", "pre": "under|reveal",
    "prompt": "<scene text>", "redo": "<optional replacement scene text after a failed check>"}]}
"""
import json, os, re, sys, subprocess
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, 'tools'))
H = json.load(open(os.path.join(ROOT, 'tools', 'higgs.json')))
src = open(os.path.join(ROOT, 'tools', 'render.py'), encoding='utf-8').read()
ns = {}
exec(re.search(r"^PRE = \(.*?\)\n", src, re.S | re.M).group(0), ns)
exec(re.search(r"^PRE_REVEAL = \(.*?\)\n", src, re.S | re.M).group(0), ns)
PRE, PRE_REVEAL = ns['PRE'], ns['PRE_REVEAL']
# Level references: the scene text, not the photos, decides materials and colours (S3 check: tan photo rock replaced black slate).
_M = 'Match the materials, colours and glow of the reference photos, but never their tabletop. '
assert _M in PRE
PRE = PRE.replace(_M, 'The scene text decides every landform, material and colour; the reference photos only show how craft-material grain and glow look, never their colours where the scene names others, and never their tabletop. ')
D = os.path.join(ROOT, 'levelref')
COVER = ('R', 'A', 'Q', 'V', 'E', 'I', 'H', 'D')
# Level-reference guard (S1 pilot check: 10 of 12 majors copied objects from the reference photos).
GUARD = ('Never copy objects or features from the reference photos. '
         'Show only what this scene describes: no amber resin falls, no hanging roots, twine or cords, no rulers, printed numbers or markings, '
         'unless the scene names them. The camera is low behind the doll: we see its back and the back of its burlap head, never its face or button eyes. ')
# The shared scale photo (a resin fall wrapped in twine) is left out of level-reference renders: the S1 checks
# traced the invented resin falls and twine to it. Each slice keeps its own terrain photos.
LR_SKIP_REFS = {'user_yes_scale_resin_fall'}


def shots(s):
    return json.load(open(os.path.join(D, f'shots_{s}.json'), encoding='utf-8'))['shots']


def jobs(s):
    p = os.path.join(D, s, 'jobs.json')
    return json.load(open(p)) if os.path.exists(p) else {}


def plan_ids(s):
    t = open(os.path.join(ROOT, 'slices', f'{s}.md'), encoding='utf-8').read().split('## 16.')[0]
    ids = set(re.findall(rf'^\| \*?\*?({s}\.([A-Z]+)[0-9]+)', t, re.M))
    return sorted(i for i, p in ids if p in COVER)


def walkable(s):
    """Every map square with any non-# cell (columns A.., rows numbered from the top, as the plan names them)."""
    t = open(os.path.join(ROOT, 'slices', f'{s}.md'), encoding='utf-8').read()
    m = re.search(r'```map\n(.*?)```', t, re.S).group(1).rstrip('\n').split('\n')
    n = 12 if s == 'S1' else 8; cw, ch = len(m[0]) // n, len(m) // n; out = set()
    for r in range(n):
        for c in range(n):
            if any(m[r * ch + i][c * cw + j] != '#' for i in range(ch) for j in range(cw) if c * cw + j < len(m[r * ch + i])):
                out.add(f"{'ABCDEFGHIJKL'[c]}{r + 1}")
    return out


def refs(s):
    sr = H.get('slice_refs', {}).get(s, {})
    return [v for k, v in H['style_refs'].items() if k not in LR_SKIP_REFS] + list(sr.values() if isinstance(sr, dict) else sr)


cmd, args = sys.argv[1], sys.argv[2:]
if cmd == 'coverage':
    s = args[0]; sh = shots(s); have = {c for x in sh for c in x['covers']}
    need = plan_ids(s); miss = [i for i in need if i not in have]
    ids = [x['id'] for x in sh]; dup = {i for i in ids if ids.count(i) > 1}
    bad_anchor = [x['id'] for x in sh if x.get('anchor') and x['anchor'] not in ids]
    words = [len(x['prompt'].split()) for x in sh]
    prim = {re.findall(r'[A-L][0-9]+', x['square'])[0] for x in sh if re.findall(r'[A-L][0-9]+', x['square'])}
    sq_miss = sorted(walkable(s) - prim, key=lambda q: (int(q[1:]), q[0]))
    print(f"{s}: {len(sh)} shots ({sum(x['tier'] == 'major' for x in sh)} major), {len(need)} map ids, missing {len(miss)}: {' '.join(miss)}")
    print(f"  prompt words {min(words)}-{max(words)}; duplicate ids {sorted(dup) or 'none'}; bad anchors {bad_anchor or 'none'}")
    print(f"  walkable squares {len(walkable(s))}; without a shot of their own {len(sq_miss)}: {' '.join(sq_miss)}")
    sys.exit(1 if miss or dup or bad_anchor or sq_miss else 0)
elif cmd == 'requests':
    s = args[0]; wave = args[args.index('--wave') + 1]
    frm = int(args[args.index('--from') + 1]) if '--from' in args else 0
    n = int(args[args.index('--n') + 1]) if '--n' in args else 12
    sh, jb = shots(s), jobs(s); out = []
    for i, x in enumerate(sh):
        if wave == 'redo':
            if not x.get('redo'): continue
        elif x['tier'] != wave or x['id'] in jb:
            continue
        med = refs(s)
        if x.get('anchor') and x['anchor'] in jb:
            med = med + [jb[x['anchor']]['job_id']]
        pre = PRE_REVEAL + H.get('reveal_note', '') + ' ' if x.get('pre') == 'reveal' else PRE
        out.append({'index': i, 'params': {'model': H['model'], 'aspect_ratio': H['aspect_ratio'], 'resolution': H['resolution'],
                    'prompt': pre + GUARD + (x.get('redo') if wave == 'redo' else x['prompt']),
                    'medias': [{'value': v, 'role': 'image_references'} for v in med]}})
    print(json.dumps(out[frm:frm + n]))
    print(f'# {len(out)} pending in wave {wave}; this batch {frm}-{min(frm + n, len(out)) - 1}', file=sys.stderr)
elif cmd == 'record':
    s, jf = args[0], json.load(open(args[1])); sh = shots(s); jb = jobs(s)
    os.makedirs(os.path.join(D, s), exist_ok=True)
    for j in jf:
        sid = sh[j['index']]['id']; out = os.path.join(D, s, f'{sid}.jpg'); tmp = out + '.src'
        r = subprocess.run(['curl', '-sS', '-f', '-o', tmp, j['url']], capture_output=True, text=True)
        if r.returncode:
            print(sid, 'FAILED', r.stderr.strip()); continue
        subprocess.run(['convert', tmp, '-resize', '1600x', out]); os.remove(tmp)
        x = sh[j['index']]
        if x.get('redo'):  # a redo render: its corrected text becomes the prompt of record
            x.setdefault('prompt_v1', x['prompt']); x['prompt'] = x.pop('redo')
        jb[sid] = {'job_id': j['job_id'], 'url': j['url']}; print(sid, 'saved')
    json.dump(jb, open(os.path.join(D, s, 'jobs.json'), 'w'), indent=1)
    fp = os.path.join(D, f'shots_{s}.json'); doc = json.load(open(fp, encoding='utf-8')); doc['shots'] = sh
    json.dump(doc, open(fp, 'w', encoding='utf-8'), indent=1, ensure_ascii=False)
elif cmd == 'sheets':
    s = args[0]; sh = [x for x in shots(s) if os.path.exists(os.path.join(D, s, f"{x['id']}.jpg"))]
    for k in range(0, len(sh), 6):
        tiles = []
        for x in sh[k:k + 6]:
            tiles += ['-label', f"{x['id']} {x['title'][:60]}", os.path.join(D, s, f"{x['id']}.jpg")]
        subprocess.run(['montage', *tiles, '-tile', '3x', '-geometry', '800x450+6+6', '-pointsize', '22',
                        '-fill', '#eee', '-background', '#111', os.path.join(D, s, f'sheet_{k // 6 + 1}.jpg')])
    print(s, 'sheets', (len(sh) + 5) // 6)
elif cmd == 'index':
    L = ['# Area 1 level reference images', '',
         'One image per part of the map, drawn from the current slice plans. Major = landmarks, bosses, secrets, side areas and set pieces; minor = every other route step. `covers` lists the plan ids each image shows.', '']
    for s in ['S1', 'S2', 'S3', 'S4', 'S5', 'S6']:
        if not os.path.exists(os.path.join(D, f'shots_{s}.json')): continue
        L += [f'## {s}', '', '| image | tier | title | square | elev | covers |', '|---|---|---|---|---|---|']
        for x in shots(s):
            img = f"{s}/{x['id']}.jpg"
            cell = f"[{x['id']}]({img})" if os.path.exists(os.path.join(D, img)) else f"{x['id']} (not rendered)"
            L.append(f"| {cell} | {x['tier']} | {x['title']} | {x['square']} | {x['elev']} | {' '.join(x['covers'])} |")
        L.append('')
    open(os.path.join(D, 'INDEX.md'), 'w').write('\n'.join(L)); print('INDEX.md written')
