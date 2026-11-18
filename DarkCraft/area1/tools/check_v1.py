#!/usr/bin/env python3
"""Hard-rule and format checker for DarkCraft Area 1.

Usage:
  python3 tools/check.py                 # whole area, prints the report
  python3 tools/check.py --slice S3      # one slice (format and local rules only)
  python3 tools/check.py --out FILE      # also write the report to FILE
Exit code 0 = no FAIL lines, 1 = at least one FAIL.
"""
import os, re, sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SLICES = ['S1', 'S2', 'S3', 'S4', 'S5', 'S6']
HEADINGS = ['Map', 'Cross-sections', 'Route table', 'Sightlines and vistas', 'Materials',
            'Structures and support', 'Hazards and traps', 'Enemy sheet', 'Boss sheet',
            'NPC and pin cushion sheet', 'Item sheet', 'Secrets and side routes',
            'Dressing and story', 'Sketches', 'Ports and metrics', 'Change log']
# slice -> (first column letter index, first row)
ORIGIN = {'S1': (0, 9), 'S2': (8, 9), 'S3': (16, 9), 'S4': (0, 1), 'S5': (8, 1), 'S6': (16, 1)}
COLS = 'ABCDEFGHIJKLMNOPQRSTUVWX'
RESERVED = set('.#_~=^HDoETT$?>x@+NbBL')
# (port, slice, square, edge, elev, char)
PORTS = [
    ('P1', 'S1', 'H13', 'east', 6, '>'), ('P1', 'S2', 'I13', 'west', 6, '>'),
    ('P2', 'S2', 'P11', 'east', 10, '>'), ('P2', 'S3', 'Q11', 'west', 10, '>'),
    ('P3', 'S3', 'T9', 'north', 24, '>'), ('P3', 'S6', 'T8', 'south', 24, '>'),
    ('P4', 'S6', 'Q4', 'west', 36, '>'), ('P4', 'S5', 'P4', 'east', 36, '>'),
    ('P5', 'S5', 'I3', 'west', 40, '>'), ('P5', 'S4', 'H3', 'east', 40, '>'),
    ('X1', 'S2', 'M9', 'inside', 10, 'x'), ('X1', 'S5', 'M8', 'inside', 36, 'x'),
    ('O1', 'S4', 'D1', 'north', None, '>'),
]
# exact counts of special map characters per slice
SPECIAL = {'@': {'S1': 1}, '+': {'S2': 1, 'S5': 1}, 'N': {'S2': 1}, 'b': {'S6': 1}, 'B': {'S4': 1}}
REQ_METRICS = {
    'S1': ['wake_to_P1', 'route_length', 'main_route_max_drop', 'items', 'enemy_types', 'enemy_placements'],
    'S2': ['P1_to_PC1', 'PC1_to_X1', 'PC1_to_P2', 'route_length', 'main_route_max_drop', 'items', 'enemy_types', 'enemy_placements'],
    'S3': ['P2_to_P3', 'P2_to_P3_via_shortcut', 'route_length', 'main_route_max_drop', 'items', 'enemy_types', 'enemy_placements'],
    'S6': ['P3_to_veil', 'veil_to_P4', 'route_length', 'arena_clear_width', 'arena_clear_depth', 'main_route_max_drop', 'items', 'enemy_types', 'enemy_placements'],
    'S5': ['P4_to_PC2', 'PC2_to_P5', 'PC2_to_X1', 'route_length', 'main_route_max_drop', 'items', 'enemy_types', 'enemy_placements'],
    'S4': ['P5_to_veil', 'runback_forced_enemies', 'runback_max_drop', 'runback_traps', 'landmark_top_elev', 'arena_clear_width', 'arena_clear_depth', 'route_length', 'items', 'enemy_types', 'enemy_placements'],
}
# (slice, key, lo, hi) brief ranges
RANGES = [
    ('S1', 'wake_to_P1', 120, 220), ('S2', 'P1_to_PC1', 0, 40), ('S2', 'PC1_to_X1', 0, 25),
    ('S2', 'PC1_to_P2', 0, 50), ('S3', 'P2_to_P3', 120, 220), ('S3', 'P2_to_P3_via_shortcut', 0, 40),
    ('S6', 'P3_to_veil', 0, 40), ('S5', 'P4_to_PC2', 60, 150), ('S5', 'PC2_to_P5', 0, 12),
    ('S4', 'P5_to_veil', 0, 30), ('S4', 'runback_forced_enemies', 0, 0), ('S4', 'runback_max_drop', 0, 3),
    ('S4', 'runback_traps', 0, 0), ('S4', 'landmark_top_elev', 120, 10000),
]


def read(s):
    p = os.path.join(ROOT, 'slices', s + '.md')
    return open(p, encoding='utf-8').read() if os.path.exists(p) else None


def blocks(text, tag):
    return re.findall(r'^```' + tag + r'[ \t]*\n(.*?)^```', text, re.S | re.M)


def parse(s, text, out):
    d = {'map': None, 'elev': None, 'metrics': {}, 'ports': [], 'legend_extra': set()}
    # headings
    hs = re.findall(r'^## (\d+)\. (.+?)\s*$', text, re.M)
    names = [h[1] for h in hs]
    if names != HEADINGS:
        missing = [h for h in HEADINGS if h not in names]
        out.append(f'FAIL {s} format: headings differ from the template (missing: {missing or "none"}; found {len(names)})')
    # map
    mb = blocks(text, 'map')
    if len(mb) != 1:
        out.append(f'FAIL {s} map: expected 1 map block, found {len(mb)}')
    else:
        lines = mb[0].rstrip('\n').split('\n')
        bad = [i + 1 for i, l in enumerate(lines) if len(l) != 16]
        if len(lines) != 16 or bad:
            out.append(f'FAIL {s} map: must be 16 lines x 16 chars (got {len(lines)} lines; bad lengths on lines {bad[:8]})')
        d['map'] = [l.ljust(16)[:16] for l in (lines + [''] * 16)[:16]]
        extra = set(''.join(d['map'])) - RESERVED - {' '}
        d['legend_extra'] = extra
        if any(c.upper() == c and c.isalpha() for c in extra) or len(extra) > 6 or extra & set('box'):
            out.append(f'FAIL {s} map: extra characters must be <= 6 lowercase (not b/o/x); found {sorted(extra)}')
    # elev
    eb = blocks(text, 'elev')
    if len(eb) != 1:
        out.append(f'FAIL {s} elev: expected 1 elev block, found {len(eb)}')
    else:
        rows = [r.split() for r in eb[0].strip().split('\n')]
        try:
            grid = [[int(float(v)) for v in r] for r in rows]
            if len(grid) != 8 or any(len(r) != 8 for r in grid):
                raise ValueError
            d['elev'] = grid
        except ValueError:
            out.append(f'FAIL {s} elev: must be 8 lines of 8 integers')
    # metrics
    for b in blocks(text, 'metrics'):
        for line in b.strip().split('\n'):
            m = re.match(r'\s*([A-Za-z0-9_]+)\s*:\s*(-?[0-9.]+)', line)
            if m:
                d['metrics'][m.group(1)] = float(m.group(2))
    for k in REQ_METRICS[s]:
        if k not in d['metrics']:
            out.append(f'FAIL {s} metrics: missing key {k}')
    for b in blocks(text, 'ports'):
        d['ports'] = [l.strip() for l in b.strip().split('\n') if l.strip()]
    # words outside fenced blocks
    prose = re.sub(r'^```.*?^```', '', text, flags=re.S | re.M)
    d['words'] = len(re.findall(r"\S+", prose))
    return d


def sq(square):
    m = re.match(r'([A-X])(\d+)', square)
    return COLS.index(m.group(1)), int(m.group(2))


def check_slice(s, d, out):
    if d["words"] > 2500:
        out.append(f'FAIL {s} H12: {d["words"]} words outside fenced blocks (cap 2500)')
    else:
        out.append(f'ok   {s} H12: {d["words"]} words outside fenced blocks (cap 2500)')
    mp, ev = d['map'], d['elev']
    c0, r0 = ORIGIN[s]
    if mp:
        allc = ''.join(mp)
        for ch, want in SPECIAL.items():
            n = allc.count(ch)
            w = want.get(s, 0)
            tag = 'ok  ' if n == w else 'FAIL'
            rule = 'H5' if ch == '+' else ('H6' if ch in 'NbB' else 'H4')
            if n != w or w:
                out.append(f'{tag} {s} {rule}: map has {n} x "{ch}" (required {w})')
        if s == 'S4':
            n = allc.count('L')
            out.append(f'{"ok  " if n >= 1 else "FAIL"} {s} landmark: {n} "L" characters on the map')
            # landmark must cover one of D4 D5 E4 E5
            hit = False
            for (cc, rr) in [(3, 4), (3, 5), (4, 4), (4, 5)]:
                lr, lc = (rr - r0) * 2, (cc - c0) * 2
                if any(mp[lr + a][lc + b] == 'L' for a in (0, 1) for b in (0, 1)):
                    hit = True
            out.append(f'{"ok  " if hit else "FAIL"} {s} landmark: footprint {"covers" if hit else "does not cover"} D4/D5/E4/E5')
    for pid, ps, square, edge, elev, ch in PORTS:
        if ps != s:
            continue
        c, r = sq(square)
        lc, lr = (c - c0) * 2, (r - r0) * 2
        if mp:
            if edge == 'east':
                cells = [mp[lr][15], mp[lr + 1][15]]
            elif edge == 'west':
                cells = [mp[lr][0], mp[lr + 1][0]]
            elif edge == 'north':
                cells = [mp[0][lc], mp[0][lc + 1]]
            elif edge == 'south':
                cells = [mp[15][lc], mp[15][lc + 1]]
            else:
                cells = [mp[lr + a][lc + b] for a in (0, 1) for b in (0, 1)]
            ok = ch in cells
            out.append(f'{"ok  " if ok else "FAIL"} {s} H4 port {pid} at {square} {edge}: map chars {cells} (need "{ch}")')
        if ev and elev is not None:
            e = ev[r - r0][c - c0]
            ok = abs(e - elev) <= 1
            out.append(f'{"ok  " if ok else "FAIL"} {s} H4 port {pid} elevation at {square}: {e} (contract {elev} +-1)')
    # ranges
    for rs, k, lo, hi in RANGES:
        if rs != s or k not in d['metrics']:
            continue
        v = d['metrics'][k]
        ok = lo <= v <= hi
        rule = 'H7' if s == 'S4' and k.startswith('runback') or k in ('P5_to_veil', 'PC2_to_P5') else 'brief'
        out.append(f'{"ok  " if ok else "FAIL"} {s} {rule} {k} = {v:g} (allowed {lo}-{hi if hi < 10000 else "up"})')
    if 'main_route_max_drop' in d['metrics']:
        v = d['metrics']['main_route_max_drop']
        out.append(f'{"ok  " if v <= 3 else "FAIL"} {s} H4/H1 main_route_max_drop = {v:g} (a forced drop over 3.0 hurts the doll on the main route)')


HOME = {'R': 3, 'V': 4, 'C': 2, 'M': 5, 'A': 6, 'H': 7, 'E': 8, 'ET': 8, 'I': 11, 'Q': 12, 'D': 13, 'K': 14}
MAPSHEET = {'E': 8, 'T': 7, '$': 11, '?': 12}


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


def in_slice(s, tok):
    c0, r0 = ORIGIN[s]
    m = re.fullmatch(r'([A-X])(\d{1,2})', tok)
    if not m:
        return False
    c, r = COLS.index(m.group(1)), int(m.group(2))
    return c0 <= c < c0 + 8 and r0 <= r < r0 + 8


def tables(lines):
    """Yield (header_cells, [row_cells]) for each markdown table outside fences."""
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
    if undefined:
        out.append(f'FAIL {s} H10 IDs used but never defined in their home sheet: {undefined[:12]}')
    else:
        out.append(f'ok   {s} H10 all {len(found)} IDs are defined in their home sheets')
    # squares per ID across tables (only the column whose header says "square")
    where = {}
    for n, lines in secs.items():
        for head, rows in tables(lines):
            cols = [i for i, h in enumerate(head) if 'square' in h.lower()]
            if not cols:
                continue
            for r in rows:
                ids = idre.findall(r[0] if r else '')
                if len(ids) != 1:
                    continue
                iid = f'{s}.{ids[0][0]}{ids[0][1]}'
                sqs = {t for ci in cols if ci < len(r) for t in re.findall(r'[A-X]\d{1,2}', r[ci]) if in_slice(s, t)}
                if sqs:
                    where.setdefault(iid, []).append((n, sqs))
    bad = [f'{i}: ' + ' vs '.join(f'sheet {n} {sorted(q)}' for n, q in v) for i, v in where.items()
           if len(v) > 1 and not set.intersection(*[q for _, q in v])]
    for b in bad[:10]:
        out.append(f'FAIL {s} H10 square disagrees between sheets: {b}')
    if not bad:
        out.append(f'ok   {s} H10 squares agree for {len(where)} IDs listed in square columns')
    # map characters must have an entry in their sheet's square column
    mp = d.get('map')
    if mp:
        c0, r0 = ORIGIN[s]
        listed = {n: set() for n in MAPSHEET.values()}
        for n in listed:
            for head, rows in tables(secs.get(n, [])):
                cols = [i for i, h in enumerate(head) if 'square' in h.lower()]
                for r in rows:
                    for ci in cols:
                        if ci < len(r):
                            listed[n] |= {t for t in re.findall(r'[A-X]\d{1,2}', r[ci]) if in_slice(s, t)}
        for ch, n in MAPSHEET.items():
            missing = sorted({f'{COLS[c0 + j // 2]}{r0 + i // 2}' for i, line in enumerate(mp) for j, x in enumerate(line) if x == ch} - listed[n])
            if missing:
                out.append(f'FAIL {s} H10 map "{ch}" in {missing} has no entry with that square in sheet {n}')
    # route table: cumulative distance adds up and matches route_length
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
                errs.append(f'{r[0]} cumulative {cum:g} but legs sum to {run:g}')
                run = cum
        for e in errs[:5]:
            out.append(f'FAIL {s} H10 route table: {e}')
        rl = d['metrics'].get('route_length')
        if last is not None and rl is not None and abs(last - rl) > 2:
            out.append(f'FAIL {s} H10 route table ends at {last:g} but metrics route_length = {rl:g}')
        elif last is not None:
            out.append(f'ok   {s} H10 route table cumulative distances add up (end {last:g})')
        break


def area(ds, out):
    m = lambda s, k: ds.get(s, {}).get('metrics', {}).get(k)
    parts = [m('S2', 'PC1_to_P2'), m('S3', 'P2_to_P3'), m('S6', 'P3_to_veil'), m('S6', 'veil_to_P4'), m('S5', 'P4_to_PC2')]
    if None not in parts:
        t = sum(parts)
        out.append(f'{"ok  " if t >= 150 else "FAIL"} AREA H5 PC1 -> PC2 walk = {t:g} (>= 150): ' + ' + '.join(f'{p:g}' for p in parts))
    rb = [m('S5', 'PC2_to_P5'), m('S4', 'P5_to_veil')]
    if None not in rb:
        t = sum(rb)
        out.append(f'{"ok  " if t <= 45 else "FAIL"} AREA H7 PC2 -> boss veil walk = {t:g} (<= 45): {rb[0]:g} + {rb[1]:g}')
    mb = [m('S2', 'PC1_to_P2'), m('S3', 'P2_to_P3_via_shortcut'), m('S6', 'P3_to_veil')]
    if None not in mb:
        t = sum(mb)
        out.append(f'{"ok  " if t <= 130 else "FAIL"} AREA brief PC1 -> mini-boss veil walk with shortcuts = {t:g} (<= 130)')
    sc = [m('S2', 'PC1_to_X1')]
    if None not in sc:
        out.append(f'info AREA shortcut X1: PC1 -> lift bottom {sc[0]:g}; PC2 -> lift top {m("S5", "PC2_to_X1")}')
    tot = sum((ds[s]['metrics'].get('route_length') or 0) for s in ds)
    out.append(f'info AREA main route length (sum of slice route_length) = {tot:g}')
    for k in ('items', 'enemy_types', 'enemy_placements'):
        out.append(f'info AREA {k}: ' + ', '.join(f'{s}={ds[s]["metrics"].get(k, "?"):g}' if isinstance(ds[s]["metrics"].get(k), float) else f'{s}=?' for s in SLICES if s in ds))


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
    if not only and len(ds) == 6:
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
