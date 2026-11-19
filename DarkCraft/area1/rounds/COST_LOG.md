# Cost log (price-equivalent tokens, within-model weights; tools/spend_audit.py)

| block | coordinator | session-model agents | Haiku agents | note |
|---|---|---|---|---|
| session start to round 6 | 27.8M (797 calls) | 78.9M (103 agents) | 38.4M (37 agents) | first audit; early design lanes were session-model, before ruling 5 |
| 2026-11-19 03:00Z to round 6 | 5.7M (172 calls) | 9.0M (9 judges) | 18.9M (20 builders) | rounds 5-6; Haiku output 53% of its cost |
| 2026-11-19 17:00Z to round 8 setup | 2.4M (75 calls) | 2.0M (round-7 judges; round-8 judge just started) | 8.6M (8 builders: round-6 fixes that ran after 17:00Z, and the round-7 fixes) | Haiku output 51% of its cost; the round-7 S5 builder alone processed 403k tokens |
