#!/usr/bin/env python3
"""Price-equivalent spend per agent and for the coordinator (lessons L22, L30, L84).

  python3 tools/spend_audit.py [--since 2026-11-19T00:00]

Weights (L84): fresh input 1x, cache write 1.25x (5 min) or 2x (1 h), cache read 0.1x, output 5x.
They are price-equivalent tokens WITHIN one model; Haiku costs less per token than the session model,
so compare models by their own rows. Reads every usage record once (deduplicated by message id).
"""
import json, glob, os, sys, collections
SESSION = '8232184d-4148-5bed-b014-1f22b620416c'
TASKS = f'/tmp/claude-0/-home-user-darkcraft-textures/{SESSION}/tasks'
MAIN = f'/root/.claude/projects/-home-user-darkcraft-textures/{SESSION}.jsonl'
since = sys.argv[sys.argv.index('--since') + 1] if '--since' in sys.argv else ''

def scan(p):
    t = collections.Counter(); model = None; seen = set(); first = None
    for line in open(p, encoding='utf-8', errors='ignore'):
        try: o = json.loads(line)
        except ValueError: continue
        m = o.get('message') or {}
        if m.get('role') != 'assistant' or not m.get('usage') or m.get('id') in seen: continue
        if since and (o.get('timestamp') or '') < since: continue
        seen.add(m.get('id')); u = m['usage']; model = m.get('model', model)
        first = first or o.get('timestamp', '')[:16]
        cc = u.get('cache_creation') or {}
        w1h = cc.get('ephemeral_1h_input_tokens', 0) or 0
        w = u.get('cache_creation_input_tokens', 0) or 0
        t['calls'] += 1; t['in'] += u.get('input_tokens', 0) or 0; t['wr'] += w
        t['rd'] += u.get('cache_read_input_tokens', 0) or 0; t['out'] += u.get('output_tokens', 0) or 0
        t['price'] += (u.get('input_tokens', 0) or 0) + 2.0 * w1h + 1.25 * (w - w1h) \
            + 0.1 * (u.get('cache_read_input_tokens', 0) or 0) + 5 * (u.get('output_tokens', 0) or 0)
    return model, first, t

rows = []
for p in glob.glob(os.path.join(TASKS, '*.output')):
    model, first, t = scan(p)
    if t['calls']: rows.append((first, os.path.basename(p)[:9], model, t))
model, first, t = scan(MAIN)
rows.append((first, 'COORD', model, t))
tot = collections.defaultdict(collections.Counter)
print(f"{'start':17}{'agent':10}{'model':18}{'calls':>6}{'processed':>11}{'price-eq':>10}{'out':>8}")
for first, a, m, t in sorted(rows, key=lambda r: r[0] or ''):
    proc = t['in'] + t['wr'] + t['rd'] + t['out']
    print(f"{first or '':17}{a:10}{(m or '')[7:24]:18}{t['calls']:6}{proc/1e6:10.2f}M{t['price']/1e6:9.2f}M{t['out']/1e3:7.0f}k")
    key = 'coordinator' if a == 'COORD' else (m or '?')
    tot[key].update(t); tot[key]['agents'] += 1
print('\nTotals (price-eq is within-model):')
for k, t in tot.items():
    print(f"  {k:20} agents {t['agents']:3}  calls {t['calls']:5}  processed {(t['in']+t['wr']+t['rd']+t['out'])/1e6:7.1f}M  price-eq {t['price']/1e6:6.1f}M  (reads {0.1*t['rd']/max(t['price'],1):.0%}, writes {(t['price']-t['in']-0.1*t['rd']-5*t['out'])/max(t['price'],1):.0%}, output {5*t['out']/max(t['price'],1):.0%})")
