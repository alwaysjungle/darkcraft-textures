#!/usr/bin/env python3
"""Read one round's judge and honesty files, update rounds/status.json, print the fix list.

  python3 tools/rulings.py --round N [--apply]

A category scores a round GREEN only when BOTH of its questions are UPHELD GREEN.
A category retires when two different judges (always true: judges are never reused) gave it an
UPHELD GREEN in two separate rounds. --apply writes the result into status.json.
"""
import json, os, sys, glob

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CATS = {c['n']: c for c in json.load(open(os.path.join(ROOT, 'tools', 'prompts', 'categories.json')))}
rnd = int(sys.argv[sys.argv.index('--round') + 1])
apply = '--apply' in sys.argv
d = os.path.join(ROOT, 'rounds', f'round{rnd}')
sp = os.path.join(ROOT, 'rounds', 'status.json')
st = json.load(open(sp)) if os.path.exists(sp) else {'retired': [], 'history': {}}
hon = json.load(open(os.path.join(d, 'fairness.json' if os.path.exists(os.path.join(d, 'fairness.json')) else 'honesty.json')))
rul = {(r['judge'], r['q']): r for r in hon['rulings']}
rows, fixes = [], []
JUDGED = []
for f in sorted(glob.glob(os.path.join(d, 'judge_*.json'))):
    j = json.load(open(f))
    JUDGED += j['categories'] if 'categories' in j else [j]   # judge_all.json (one blind judge) or one file per category
for j in sorted(JUDGED, key=lambda x: x['judge']):
    n = j['judge']
    res = []
    for v in j['verdicts']:
        r = rul.get((n, v['q']), {})
        ruling = r.get('ruling', 'MISSING')
        final = v['verdict'] if ruling == 'UPHELD' else ('RED' if ruling == 'DOWNGRADED' else 'STRUCK' if ruling == 'STRUCK' else '?')
        res.append(final)
        if (v['verdict'] == 'RED' and ruling == 'UPHELD') or ruling == 'DOWNGRADED':
            fixes.append({'judge': n, 'q': v['q'], 'category': CATS[n]['name'], 'ruling': ruling,
                          'problem': r.get('fix_problem') or v.get('worst_problem'),
                          'spot': r.get('fix_spot') or v.get('spot'), 'judge_problem': v.get('worst_problem')})
    cat_green = all(x == 'GREEN' for x in res)
    rows.append((n, CATS[n]['name'], [v['verdict'] for v in j['verdicts']], res, cat_green))
    h = st['history'].setdefault(str(n), [])
    if apply and not any(e['round'] == rnd for e in h):
        h.append({'round': rnd, 'raw': [v['verdict'] for v in j['verdicts']], 'final': res, 'green': cat_green})
print(f'Round {rnd}')
print(f'{"#":>2} {"category":36s} raw          final               cat')
for n, name, raw, res, g in rows:
    print(f'{n:>2} {name:36s} {"/".join(raw):12s} {"/".join(res):19s} {"GREEN" if g else "-"}')
newly = []
for n in CATS:
    h = st['history'].get(str(n), [])
    # Count only GREEN rounds after the category's latest non-GREEN round, so a re-opened category
    # (round 3, category 15) or one that turns RED again cannot retire on older greens.
    last_red = max([int(e['round']) for e in h if not e['green']], default=0)
    greens = {e['round'] for e in h if e['green'] and int(e['round']) > last_red}
    if len(greens) >= 2 and n not in st['retired']:
        newly.append(n)
if apply:
    st['retired'] = sorted(set(st['retired']) | set(newly))
    json.dump(st, open(sp, 'w'), indent=1)
print('retired now:', sorted(set(st['retired']) | set(newly)), '| newly retired:', newly)
print('process_ok:', hon.get('process_audit', {}).get('process_ok'), '|', hon.get('process_audit', {}).get('findings'))
print(f'\n{len(fixes)} fixes (UPHELD RED + DOWNGRADED GREEN):')
for i, f in enumerate(fixes, 1):
    print(f'F{rnd}.{i:02d} J{f["judge"]}Q{f["q"]} [{f["category"]}] {f["ruling"]}\n   spot: {f["spot"]}\n   problem: {f["problem"]}')
json.dump(fixes, open(os.path.join(d, 'fixes_all.json'), 'w'), indent=1)
print('\ncontradictions:', json.dumps(hon.get('contradictions', []), indent=1)[:3000])
print('missed_by_all:', json.dumps(hon.get('missed_by_all', []), indent=1)[:2000])
