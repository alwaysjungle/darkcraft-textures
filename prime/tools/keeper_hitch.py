#!/usr/bin/env python3
"""keeper_hitch.py <frames.csv> [skip_s]: hitch attribution from a WP_BENCH csv (src/bench.rs).
One line: frames, p50/p99/max ms, hitches over 33.3 ms, and for the hitch frames the mean of the
main-thread timers (main_ms streaming, snap_ms, apply_ms uploads, water_ms, wmesh_ms) next to the
all-frame mean; `other` = frame ms not covered by them (render, egui, the rest of the schedule).
keeper_hitch.py --log <exe.log>: the HITCH lines of a WP_HITCH run: their count, mean and worst, and the
mean of every timer in them (K3 probe: main pre/upd/post, gap, extract, render assets/spec/queue/prep/graph)."""
import csv, re, sys

if sys.argv[1] == "--log":
    hs = []
    for l in open(sys.argv[2], errors="replace"):
        m = re.search(r"HITCH frame \d+ ([0-9.]+) ms \(real\): (.*)", l)
        if m:
            d = {"ms": float(m.group(1))}
            for k, v in re.findall(r"([a-z_]+) (-?[0-9.]+)", m.group(2)):
                d.setdefault(k, float(v))
            hs.append(d)
    if not hs:
        print("HITCHLOG: no HITCH lines")
        sys.exit(0)
    K = ["ms", "streaming", "apply", "snap", "other", "desp", "pre", "first", "track", "preu", "fixed", "upd", "post", "gap", "extract", "assets", "ecmd", "alloc", "rmesh", "pmesh", "passets", "collect", "pmrest", "spec", "queue", "prep", "graph", "chunks", "mesh_q"]
    mean = {k: sum(h.get(k, 0) for h in hs) / len(hs) for k in K}
    print(f"HITCHLOG {len(hs)} lines, worst {max(h['ms'] for h in hs):.0f} ms; mean " + " ".join(f"{k} {mean[k]:.1f}" for k in K))
    sys.exit(0)

rows = []
with open(sys.argv[1], newline="") as f:
    lines = [l for l in f if not l.startswith("#")]
for r in csv.DictReader(lines):
    try:
        rows.append({k: float(v) for k, v in r.items() if v not in (None, "")})
    except ValueError:
        pass
skip = float(sys.argv[2]) if len(sys.argv) > 2 else 0
t, keep = 0.0, []
for r in rows:
    t += r.get("ms", 0) / 1000
    if t >= skip:
        keep.append(r)
rows = keep
if not rows:
    print("HITCH: no frames")
    sys.exit(1)
ms = sorted(r["ms"] for r in rows)
pct = lambda p: ms[min(len(ms) - 1, int(p * len(ms)))]
T = ["main_ms", "snap_ms", "apply_ms", "water_ms", "wmesh_ms"]
def means(rs):
    out = {k: sum(r.get(k, 0) for r in rs) / len(rs) for k in T + ["gen_n", "mesh_n", "ms"]}
    out["other"] = out["ms"] - sum(out[k] for k in T)
    return out
h = [r for r in rows if r["ms"] > 33.3]
a = means(rows)
s = f"HITCH frames {len(rows)}, p50 {pct(.5):.1f} p99 {pct(.99):.1f} max {ms[-1]:.0f} ms, hitch33 {len(h)} ({100 * len(h) / len(rows):.2f}%)"
if h:
    m = means(h)
    top = sorted(T + ["other"], key=lambda k: -m[k])[:3]
    s += "; hitch mean " + ", ".join(f"{k} {m[k]:.1f} (all {a[k]:.1f})" for k in top) + f", gen_n {m['gen_n']:.1f} mesh_n {m['mesh_n']:.1f}"
print(s)
