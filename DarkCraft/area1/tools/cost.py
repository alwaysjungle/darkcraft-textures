#!/usr/bin/env python3
"""Price-weighted cost audit (lessons L22, L30, L84). Prints a bounded summary, writes COST_LOG.tsv.
Weights (L84): input 1x, cache write 5 min 1.25x / 1 h 2x, cache read 0.1x, output 5x.
Each assistant message is counted once (deduplicated by message id)."""
import json, glob, os, re, sys
TASKS = '/tmp/claude-0/-home-user-darkcraft-textures/8232184d-4148-5bed-b014-1f22b620416c/tasks'
MAIN = glob.glob('/root/.claude/projects/-home-user-darkcraft-textures/*.jsonl')
OUT = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), 'COST_LOG.tsv')

def audit(path):
    seen, t = set(), dict(inp=0, cw5=0, cw1h=0, cr=0, out=0, calls=0)
    label = ''
    for line in open(path, errors='ignore'):
        try: d = json.loads(line)
        except Exception: continue
        m = d.get('message') or {}
        if not label and d.get('type') == 'user':
            c = m.get('content'); c = c if isinstance(c, str) else ' '.join(x.get('text', '') for x in c if isinstance(x, dict)) if isinstance(c, list) else ''
            mm = re.search(r'(lane designer for slice S\d|Judge \d+|honesty judge|S\d)', c); label = (mm.group(1) if mm else c[:40]).replace('\n', ' ')
        u = m.get('usage'); mid = m.get('id')
        if not u or not mid or mid in seen: continue
        seen.add(mid); t['calls'] += 1
        cc = u.get('cache_creation') or {}
        h1 = cc.get('ephemeral_1h_input_tokens', 0); m5 = cc.get('ephemeral_5m_input_tokens', 0)
        if not cc: m5 = u.get('cache_creation_input_tokens', 0)
        t['inp'] += u.get('input_tokens', 0); t['cw5'] += m5; t['cw1h'] += h1
        t['cr'] += u.get('cache_read_input_tokens', 0); t['out'] += u.get('output_tokens', 0)
    t['processed'] = t['inp'] + t['cw5'] + t['cw1h'] + t['cr'] + t['out']
    t['price'] = t['inp'] + 1.25 * t['cw5'] + 2 * t['cw1h'] + 0.1 * t['cr'] + 5 * t['out']
    return label, t

rows = [('ORCH main session', *audit(p)[1:]) for p in MAIN]
for p in sorted(glob.glob(os.path.join(TASKS, '*.output')), key=os.path.getmtime):
    if os.path.getsize(p) == 0: continue
    lab, t = audit(p)
    if t['calls']: rows.append((f'{os.path.basename(p)[:9]} {lab}', t))
with open(OUT, 'w') as f:
    f.write('agent\tcalls\tprocessed\tprice_equiv\toutput\tcache_read\tcache_write\n')
    for lab, t in rows:
        f.write(f"{lab}\t{t['calls']}\t{t['processed']}\t{t['price']:.0f}\t{t['out']}\t{t['cr']}\t{t['cw5'] + t['cw1h']}\n")
tot = sum(t['price'] for _, t in rows); orch = sum(t['price'] for l, t in rows if l.startswith('ORCH'))
print(f'{len(rows)} transcripts; price-equivalent total {tot/1e6:.2f}M (orchestrator {orch/1e6:.2f}M = {100*orch/max(tot,1):.0f}%); processed {sum(t["processed"] for _, t in rows)/1e6:.1f}M')
for lab, t in sorted(rows, key=lambda r: -r[1]['price'])[:int(sys.argv[1]) if len(sys.argv) > 1 else 8]:
    print(f"  {t['price']/1e6:6.2f}M price  {t['calls']:3d} calls  {lab[:50]}")
