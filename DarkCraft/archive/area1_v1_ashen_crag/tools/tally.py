#!/usr/bin/env python3
"""Borda tally of the round 0 style votes: rank 1 = 3 points, rank 2 = 2, rank 3 = 1.
Ties: more first-place votes, then more appearances in lanes' best_pair, then the (S) mark."""
import json, glob, os, collections
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
pts, firsts, pairs, seen = collections.Counter(), collections.Counter(), collections.Counter(), {}
for f in sorted(glob.glob(os.path.join(ROOT, 'rounds', 'round0', 'vote_S*.json'))):
    v = json.load(open(f))
    for p in v['picks']:
        pts[p['id']] += 4 - p['rank']; firsts[p['id']] += p['rank'] == 1
    for i in v.get('best_pair', []):
        pairs[i] += 1
    seen[v['lane']] = [p['id'] for p in sorted(v['picks'], key=lambda p: p['rank'])] + ['| pair: ' + ' + '.join(v.get('best_pair', []))]
for l, ids in sorted(seen.items()):
    print(l, ' > '.join(ids[:3]), ids[3])
rank = sorted(pts, key=lambda i: (-pts[i], -firsts[i], -pairs[i]))
print()
for i in rank:
    print(f'{i:28s} points {pts[i]:2d}  firsts {firsts[i]}  in best_pair {pairs[i]}')
print('\nWINNERS:', rank[:2])
