"""Summarises WP_BENCH csv files per script segment; with two files, prints A vs B.
usage: python tools/bench.py a.csv [b.csv]"""
import sys, csv

def load(path):
    segs, cur, rows = [], None, []
    for line in open(path):
        if line.startswith("# mark"):
            if cur: segs.append((cur, rows))
            cur, rows = line.split()[3], []
        elif line[0].isdigit() and cur:
            rows.append([float(v) for v in line.split(",")])
    if cur: segs.append((cur, rows))
    return segs

def pct(v, q):
    v = sorted(v); return v[min(len(v) - 1, int(q * len(v)))] if v else 0.0

def stats(rows):
    if not rows: return {}
    ms = [r[1] for r in rows]
    # settle: first frame with gen_q, mesh_q and dirty all 0 for 10 frames in a row
    settle, run = -1, 0
    for i, r in enumerate(rows):
        run = run + 1 if (r[3] == 0 and r[5] == 0 and r[6] == 0) else 0
        if run == 10: settle = i - 9; break
    gn, gms = rows[-1][7] - rows[0][7], rows[-1][8] - rows[0][8]
    mn, mms = rows[-1][9] - rows[0][9], rows[-1][10] - rows[0][10]
    main = [r[11] for r in rows]
    snap = [r[15] for r in rows] if len(rows[0]) > 15 else [0.0]
    apply_ = [r[16] for r in rows] if len(rows[0]) > 16 else [0.0]
    water = [r[17] for r in rows] if len(rows[0]) > 17 else [0.0]
    wmesh = [r[18] for r in rows] if len(rows[0]) > 18 else [0.0]
    t = sum(ms)
    return {"frames": len(rows), "avg": t / len(ms), "p50": pct(ms, .5), "p99": pct(ms, .99), "max": max(ms),
            "hitch33": sum(m > 33.3 for m in ms), "settle": settle, "settle_s": sum(ms[:settle]) / 1000 if settle >= 0 else -1,
            "gens": gn, "gen_ms": gms / gn if gn else 0, "meshes": mn, "mesh_ms": mms / mn if mn else 0,
            "main_avg": sum(main) / len(main), "main_max": max(main), "chunks": rows[-1][2],
            "snap_avg": sum(snap) / len(snap), "apply_avg": sum(apply_) / len(apply_),
            "water": sum(water) / len(water), "wmesh": sum(wmesh) / len(wmesh)}

KEYS = ["frames", "avg", "p50", "p99", "max", "hitch33", "settle_s", "gens", "gen_ms", "meshes", "mesh_ms", "main_avg", "main_max", "snap_avg", "apply_avg", "water", "wmesh", "chunks"]
runs = [dict((n, stats(r)) for n, r in load(p)) for p in sys.argv[1:]]
print("%-12s" % "segment" + "".join("%10s" % k for k in KEYS))
for name in runs[0]:
    for i, run in enumerate(runs):
        s = run.get(name, {})
        print("%-12s" % (name if i == 0 else "  B") + "".join(("%10.2f" % s[k]) if k in s else "%10s" % "-" for k in KEYS))
