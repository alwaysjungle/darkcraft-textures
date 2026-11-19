#!/usr/bin/env python3
"""Hard-rule, contract and sheet-agreement checker for DarkCraft Area 1 (v3: six underground slices, the lift and the reveal).
All contracts come from tools/layout.json.

  python3 tools/check.py                 # whole area
  python3 tools/check.py --slice S3      # one slice
  python3 tools/check.py --out FILE      # also write the report
Exit 0 = no FAIL lines.
"""
import json, os, re, sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
LAY = json.load(open(os.path.join(ROOT, 'tools', 'layout.json')))
SLICES = LAY['order']
COLS = 'ABCDEFGHIJKLMNOPQRSTUVWX'
HEADINGS = ['Map', 'Cross-sections', 'Route table', 'Sightlines and vistas', 'Materials',
            'Structures and support', 'Hazards and traps', 'Enemy sheet', 'Boss sheet',
            'NPC and pin cushion sheet', 'Item sheet', 'Secrets and side routes',
            'Dressing and story', 'Sketches', 'Ports and metrics', 'Change log']
RESERVED = set('.#_~=^HDoET$?>x@+NbBLO')
WALK = set('.^=DoE$?>+N@xbBTO')
HOME = {'R': 3, 'V': 4, 'C': 2, 'M': 5, 'A': 6, 'H': 7, 'E': 8, 'ET': 8, 'I': 11, 'Q': 12, 'D': 13, 'K': 14}
MAPSHEET = {'E': 8, 'T': 7, '$': 11, '?': 12}


def cfg(s):
    return LAY['slices'][s]


def dims(s):
    c = cfg(s)
    return c['rows'] * c['cps'], c['cols'] * c['cps']


def read(s):
    p = os.path.join(ROOT, 'slices', s + '.md')
    return open(p, encoding='utf-8').read() if os.path.exists(p) else None


def blocks(text, tag):
    return re.findall(r'^```' + tag + r'[ \t]*\n(.*?)^```', text, re.S | re.M)


def sq_index(s, lab):
    m = re.fullmatch(r'([A-X])(\d{1,2})', lab)
    if not m:
        return None
    c = cfg(s)
    ci, ri = COLS.index(m.group(1)) - COLS.index(c['col0']), int(m.group(2)) - c['row0']
    return (ci, ri) if 0 <= ci < c['cols'] and 0 <= ri < c['rows'] else None


def label(s, ci, ri):
    c = cfg(s)
    return f"{COLS[COLS.index(c['col0']) + ci]}{c['row0'] + ri}"


def parse(s, text, out):
    d = {'map': None, 'elev': None, 'metrics': {}, 'ports': []}
    names = [h[1] for h in re.findall(r'^## (\d+)\. (.+?)\s*$', text, re.M)]
    if names != HEADINGS:
        out.append(f'FAIL {s} format: headings differ from the template (missing: {[h for h in HEADINGS if h not in names] or "none"})')
    R, C = dims(s)
    mb = blocks(text, 'map')
    if len(mb) != 1:
        out.append(f'FAIL {s} map: expected 1 map block, found {len(mb)}')
    else:
        lines = mb[0].rstrip('\n').split('\n')
        bad = [i + 1 for i, l in enumerate(lines) if len(l) != C]
        if len(lines) != R or bad:
            out.append(f'FAIL {s} map: must be {R} lines x {C} chars (got {len(lines)} lines; bad lengths on lines {bad[:8]})')
        d['map'] = [l.ljust(C)[:C] for l in (lines + [''] * R)[:R]]
        extra = set(''.join(d['map'])) - RESERVED - {' '}
        if any(ch.isupper() for ch in extra) or len(extra) > 6 or extra & set('box'):
            out.append(f'FAIL {s} map: extra characters must be <= 6 lowercase (not b, o, x); found {sorted(extra)}')
    eb = blocks(text, 'elev')
    c = cfg(s)
    if len(eb) != 1:
        out.append(f'FAIL {s} elev: expected 1 elev block, found {len(eb)}')
    else:
        try:
            grid = [[int(float(v)) for v in r.split()] for r in eb[0].strip().split('\n')]
            if len(grid) != c['rows'] or any(len(r) != c['cols'] for r in grid):
                raise ValueError
            d['elev'] = grid
        except ValueError:
            out.append(f'FAIL {s} elev: must be {c["rows"]} lines of {c["cols"]} integers')
    for b in blocks(text, 'metrics'):
        for line in b.strip().split('\n'):
            m = re.match(r'\s*([A-Za-z0-9_]+)\s*:\s*(-?[0-9.]+)', line)
            if m:
                d['metrics'][m.group(1)] = float(m.group(2))
    for k in LAY['metrics'][s]:
        if k not in d['metrics']:
            out.append(f'FAIL {s} metrics: missing key {k}')
    for b in blocks(text, 'ports'):
        d['ports'] = [l.strip() for l in b.strip().split('\n') if l.strip()]
    if not blocks(text, 'prompt'):
        out.append(f'FAIL {s} render: no ```prompt block under Sketches')
    elif len(blocks(text, 'prompt')) != 3:
        out.append(f'FAIL {s} render: {len(blocks(text, "prompt"))} ```prompt blocks (need exactly 3: arrival, signature, exit or climax)')
    # v4 user rulings (H1, H2, H14): no towns, no backdrop houses, no open city-sized caverns, no tabletop words.
    # S6's last block is the reveal, the one open view, so it is exempt from the cavern and town words.
    BAN = r'\b(villages?|hamlets?|towns?|city|cities|cottages?|houses|tabletop|miniatures?|toys?|dollhouses?|(?:vast|colossal|huge|enormous|giant|immense) (?:underground )?(?:caverns?|caves?))\b'
    for i, b in enumerate(blocks(text, 'prompt'), start=1):
        if s == 'S6' and i == 3:
            continue
        hits = sorted({m.group(0).lower() for m in re.finditer(BAN, b, re.I)})
        if hits:
            out.append(f'FAIL {s} render: prompt {i} uses banned words {hits} (H1, H2, H14: tight tunnels, nothing unreachable, no tabletop)')
    prose = re.sub(r'^```.*?^```', '', text, flags=re.S | re.M)
    counted = re.split(r'^## 16\. ', prose, maxsplit=1, flags=re.M)[0]  # user ruling 10: the change log (sheet 16) is not counted
    d['words'] = len([w for w in counted.replace('|', ' ').split() if re.search(r'[A-Za-z0-9]', w)])  # table cells count, pipes and --- rows do not
    return d


def square_chars(s, mp, ci, ri, edge):
    k = cfg(s)['cps']
    r0, c0 = ri * k, ci * k
    if edge == 'north':
        return [mp[0][c0 + j] for j in range(k)]
    if edge == 'south':
        return [mp[-1][c0 + j] for j in range(k)]
    if edge == 'west':
        return [mp[r0 + i][0] for i in range(k)]
    if edge == 'east':
        return [mp[r0 + i][-1] for i in range(k)]
    return [mp[r0 + i][c0 + j] for i in range(k) for j in range(k)]


def check_slice(s, d, out):
    cap = cfg(s)['words']
    out.append(f'{"ok  " if d["words"] <= cap else "FAIL"} {s} H12: {d["words"]} words outside fenced blocks (cap {cap})')
    mp, ev = d['map'], d['elev']
    if mp:
        allc = ''.join(mp)
        for ch, want in LAY['special'].items():
            lo, hi = want.get(s, [0, 0])
            n = allc.count(ch)
            if n or hi:
                out.append(f'{"ok  " if lo <= n <= hi else "FAIL"} {s} cast/rest: map has {n} x "{ch}" (allowed {lo}-{hi})')
        lsq = LAY.get('landmark_squares', {}).get(s)
        if lsq:
            hit = any('L' in square_chars(s, mp, *sq_index(s, q), 'inside') for q in lsq)
            out.append(f'{"ok  " if hit else "FAIL"} {s} landmark: footprint {"covers" if hit else "does not cover"} one of {lsq}')
    for p in LAY['ports']:
        if p['slice'] != s:
            continue
        idx = sq_index(s, p['square'])
        if mp:
            cells = square_chars(s, mp, *idx, p['edge'])
            out.append(f'{"ok  " if p["char"] in cells else "FAIL"} {s} H4 port {p["id"]} at {p["square"]} {p["edge"]}: map chars {"".join(cells)} (need "{p["char"]}")')
        if ev and p['elev'] is not None:
            e = ev[idx[1]][idx[0]]
            out.append(f'{"ok  " if abs(e - p["elev"]) <= 3 else "FAIL"} {s} H4 port {p["id"]} elevation at {p["square"]}: {e} (contract {p["elev"]} +-3)')
    for b in LAY['borders']:
        for side in ('a', 'b'):
            if b[side] != s:
                continue
            edge, c = b[side + '_edge'], cfg(s)
            for key, typ, ea, eb_ in b['squares']:
                if edge in ('north', 'south'):
                    lab = key + str(c['row0'] + (0 if edge == 'north' else c['rows'] - 1))
                else:
                    lab = COLS[COLS.index(c['col0']) + (0 if edge == 'west' else c['cols'] - 1)] + key
                idx = sq_index(s, lab)
                want = ea if side == 'a' else eb_
                msg = []
                if ev:
                    e = ev[idx[1]][idx[0]]
                    if abs(e - want) > 3:
                        msg.append(f'elevation {e} (profile {want} +-3)')
                if mp:
                    cells = square_chars(s, mp, *idx, edge)
                    if typ == 'open' and sum(ch in WALK for ch in cells) < 2:
                        msg.append(f'edge chars {"".join(cells)} not open (need 2+ walkable)')
                    if typ == 'water' and '~' not in cells and '=' not in cells:
                        msg.append(f'edge chars {"".join(cells)} show no water or bridge')
                    if typ == 'cliff' and ea == eb_ and sum(ch in WALK for ch in cells) > 1:
                        msg.append(f'edge chars {"".join(cells)} should be impassable')
                out.append(f'{"FAIL" if msg else "ok  "} {s} border {b["id"]} {lab} {typ}' + (': ' + '; '.join(msg) if msg else ''))
    for k, rng in LAY['metrics'][s].items():
        if rng is None or k not in d['metrics']:
            continue
        v = d['metrics'][k]
        out.append(f'{"ok  " if rng[0] <= v <= rng[1] else "FAIL"} {s} metric {k} = {v:g} (allowed {rng[0]}-{rng[1] if rng[1] < 9999 else "up"})')
    if mp and 'pin_cushions' in d['metrics'] and d['metrics']['pin_cushions'] != ''.join(mp).count('+'):
        out.append(f'FAIL {s} H10 metrics pin_cushions = {d["metrics"]["pin_cushions"]:g} but the map has {"".join(mp).count("+")} "+"')


def split_sections(text):
    out, cur, fence = {}, None, False
    for line in text.split('\n'):
        if line.startswith('```'):
            fence = not fence
        m = None if fence else re.match(r'^## (\d+)\. ', line)
        if m:
            cur = int(m.group(1)); out[cur] = []
        elif cur is not None:
            out[cur].append(line)
    return out


def tables(lines):
    t, fence = [], False
    for line in lines + ['']:
        if line.startswith('```'):
            fence = not fence
        if not fence and line.strip().startswith('|'):
            t.append([c.strip() for c in line.strip().strip('|').split('|')])
        else:
            if len(t) >= 2:
                yield t[0], [r for r in t[1:] if not all(re.fullmatch(r':?-+:?', c or '-') for c in r)]
            t = []


def consistency(s, text, d, out):
    secs = split_sections(text)
    idre = re.compile(r'\b' + s + r'\.(ET|[RVCMAHEIQDK])(\d{1,3})\b')
    found = {}
    for n, lines in secs.items():
        for m in idre.finditer('\n'.join(lines)):
            found.setdefault(m.group(0), set()).add(n)
    undefined = sorted(i for i, ns in found.items() if HOME[idre.match(i).group(1)] not in ns)
    out.append(f'FAIL {s} H10 IDs used but never defined in their home sheet: {undefined[:12]}' if undefined
               else f'ok   {s} H10 all {len(found)} IDs are defined in their home sheets')
    where = {}
    for n, lines in secs.items():
        for head, rows in tables(lines):
            cols = [i for i, h in enumerate(head) if 'square' in h.lower()]
            for r in rows:
                ids = idre.findall(r[0] if r else '')
                if not cols or len(ids) != 1:
                    continue
                sqs = {t for ci in cols if ci < len(r) for t in re.findall(r'[A-X]\d{1,2}', r[ci]) if sq_index(s, t)}
                if sqs:
                    where.setdefault(f'{s}.{ids[0][0]}{ids[0][1]}', []).append((n, sqs))
    bad = [f'{i}: ' + ' vs '.join(f'sheet {n} {sorted(q)}' for n, q in v) for i, v in where.items()
           if len(v) > 1 and not set.intersection(*[q for _, q in v])]
    for b in bad[:10]:
        out.append(f'FAIL {s} H10 square disagrees between sheets: {b}')
    if not bad:
        out.append(f'ok   {s} H10 squares agree for {len(where)} IDs listed in square columns')
    mp = d.get('map')
    if mp:
        k = cfg(s)['cps']
        listed = {n: set() for n in MAPSHEET.values()}
        for n in listed:
            for head, rows in tables(secs.get(n, [])):
                cols = [i for i, h in enumerate(head) if 'square' in h.lower()]
                for r in rows:
                    for ci in cols:
                        if ci < len(r):
                            listed[n] |= {t for t in re.findall(r'[A-X]\d{1,2}', r[ci]) if sq_index(s, t)}
        for ch, n in MAPSHEET.items():
            missing = sorted({label(s, j // k, i // k) for i, line in enumerate(mp) for j, x in enumerate(line) if x == ch} - listed[n])
            if missing:
                out.append(f'FAIL {s} H10 map "{ch}" in {missing[:10]} has no entry with that square in sheet {n}')
    for head, rows in tables(secs.get(3, [])):
        hl = [h.lower() for h in head]
        li = next((i for i, h in enumerate(hl) if 'leg' in h), None)
        ci = next((i for i, h in enumerate(hl) if 'cumul' in h), None)
        if li is None or ci is None:
            continue
        run, errs, last = 0.0, [], None
        for r in rows:
            try:
                leg = float(re.findall(r'-?[0-9.]+', r[li])[0]); cum = float(re.findall(r'-?[0-9.]+', r[ci])[0])
            except (IndexError, ValueError):
                continue
            run += leg; last = cum
            if abs(run - cum) > 1.5:
                errs.append(f'{r[0]} cumulative {cum:g} but legs sum to {run:g}'); run = cum
        for e in errs[:5]:
            out.append(f'FAIL {s} H10 route table: {e}')
        rl = d['metrics'].get('route_length')
        if last is not None and rl is not None and abs(last - rl) > 2:
            out.append(f'FAIL {s} H10 route table ends at {last:g} but metrics route_length = {rl:g}')
        elif last is not None:
            out.append(f'ok   {s} H10 route table cumulative distances add up (end {last:g})')
        break


def area(ds, out):
    pcs = sum(''.join(d['map']).count('+') for d in ds.values() if d.get('map'))
    lo, hi = LAY['area']['pin_cushions']
    out.append(f'{"ok  " if lo <= pcs <= hi else "FAIL"} AREA H5 pin cushions = {pcs} (allowed {lo}-{hi})')
    npc = sum(''.join(d['map']).count('N') for d in ds.values() if d.get('map'))
    lo, hi = LAY['area']['npc']
    out.append(f'{"ok  " if lo <= npc <= hi else "FAIL"} AREA H6 friendly NPCs = {npc} (allowed {lo}-{hi})')
    for k in ('pois', 'items', 'enemy_types', 'enemy_placements', 'route_length'):
        vals = {s: d['metrics'].get(k) for s, d in ds.items() if d['metrics'].get(k) is not None}
        out.append(f'info AREA {k}: ' + ', '.join(f'{s}={v:g}' for s, v in vals.items()) + f' (total {sum(vals.values()):g})')


def main():
    args = sys.argv[1:]
    only = args[args.index('--slice') + 1] if '--slice' in args else None
    outp = args[args.index('--out') + 1] if '--out' in args else None
    out, ds = [], {}
    for s in ([only] if only else SLICES):
        t = read(s)
        if t is None:
            out.append(f'FAIL {s}: slices/{s}.md is missing')
            continue
        ds[s] = parse(s, t, out)
        check_slice(s, ds[s], out)
        consistency(s, t, ds[s], out)
    if not only and len(ds) == len(SLICES):
        area(ds, out)
    fails = [l for l in out if l.startswith('FAIL')]
    out.append(f'== {len(fails)} FAIL, {sum(1 for l in out if l.startswith("ok"))} ok')
    rep = '\n'.join(out)
    print(rep)
    if outp:
        open(outp, 'w', encoding='utf-8').write(rep + '\n')
    sys.exit(1 if fails else 0)


if __name__ == '__main__':
    main()
