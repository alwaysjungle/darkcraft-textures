"""Numbers for tools/gate.sh (a file, never stdin python).
  perf  <out> <base> <baseline 0/1>   (old) gate 3 against a recorded baseline bench
  perfab <out> <base sha> <baseline 0/1> gate 3: interleaved A/B (base1 lane1 .. base3 lane3 in <out>), medians
  look  <out> <base> <baseline 0/1>   gate 4: PSNR of every baseline shot vs this run (baseline: the noise
                                      floor, min over the pairs of shots/shots_b/shots_c) and BADCAM
  start <dir> <run>                   seconds from launch to the script start (world streamed + 60 calm frames)
Exit code 0 = pass."""
import sys, os, re, glob, subprocess

TOL_PERF, TOL_RAM = 1.03, 1.05
# a shot passes at or above its noise floor (two identical baseline runs) less LOOK_TOL dB;
# floors are capped at LOOK_CAP dB (bit-identical baseline runs give inf)
LOOK_TOL, LOOK_CAP = 0.5, 60.0
# a shot whose two baseline runs differ by more than this (floor under LOOK_MIN dB, or -1 = missing
# in one run) can never fail: it is left out of the gate and listed as UNGATED in gate.txt
# (g0: hamlet_throne 12.3 dB, the camera sits in the animated flood water, timed by the wall clock)
# Since round 2 the capture is deterministic (shots.rs): floors are inf and this is a fallback only
LOOK_MIN = 30.0

def start_s(d, n):
    try:
        t0 = float(open(f"{d}/{n}.t0").read()) % 86400
        for l in open(f"{d}/{n}.log", errors="ignore"):
            if "script: start at frame" in l:
                m = re.search(r"(\d\d):(\d\d):(\d\d\.\d+)Z", l)
                t = int(m.group(1)) * 3600 + int(m.group(2)) * 60 + float(m.group(3))
                return (t - t0) % 86400
    except (OSError, AttributeError, ValueError):
        pass
    return float("nan")

def first_frame(d, n):
    try:
        m = re.search(r"first frame ([\d.]+)s", open(f"{d}/{n}.log", errors="ignore").read())
        return float(m.group(1)) if m else float("nan")
    except OSError:
        return float("nan")

def perf_of(d, n="bench"):
    ms, on = [], False
    for line in open(f"{d}/{n}.csv"):
        if line.startswith("# mark"):
            on = True
        elif on and line[:1].isdigit():
            ms.append(float(line.split(",")[1]))
    s = sorted(ms)
    m = re.search(r"([\d.,]+) MB", open(f"{d}/{n}.mem").read())
    ram = float(m.group(1).replace(",", "")) if m else float("nan")
    return sum(ms) / len(ms), s[min(len(s) - 1, int(0.99 * len(s)))], ram, len(ms)

def perf(out, base, baseline):
    mean, p99, ram, n = perf_of(out)
    st = "cold %.1fs warm %.1fs" % (start_s(out, "start_cold"), start_s(out, "start_warm"))
    if baseline:
        print("mean %.2f ms p99 %.2f ms ram %.0f MB (%d frames); start %s" % (mean, p99, ram, n, st))
        return 0
    bm, bp, br, _ = perf_of(base)
    ok = mean <= bm * TOL_PERF and p99 <= bp * TOL_PERF and ram <= br * TOL_RAM
    pc = lambda a, b: 100.0 * (a / b - 1.0)
    print("mean %.2f ms (%+.1f%%) p99 %.2f ms (%+.1f%%) ram %.0f MB (%+.1f%%); start %s (base cold %.1fs warm %.1fs)"
          % (mean, pc(mean, bm), p99, pc(p99, bp), ram, pc(ram, br), st, start_s(base, "start_cold"), start_s(base, "start_warm")))
    return 0 if ok else 1

def perfab(out, bsha, baseline):
    # PERF-1 wind tunnel: run 0 of each side is a discarded warm-up; runs 1..N are interleaved pairs. Per side
    # the run with the worst p99 is dropped when there are 4 or more (one disturbed run), and the frames of the
    # rest are pooled: pooled mean and pooled p99 (thousands of frames, not one run's 57 worst); RAM = median run
    med = lambda xs: sorted(xs)[len(xs) // 2] if len(xs) % 2 else sum(sorted(xs)[len(xs) // 2 - 1:len(xs) // 2 + 1]) / 2
    q99 = lambda s: s[min(len(s) - 1, int(0.99 * len(s)))]
    runs, pooled, kept = {}, {}, {}
    for side in ("base", "lane"):
        rs = []
        for i in range(1, 10):
            try:
                ms = frames_of(out, f"{side}{i}")
                rs.append((sum(ms) / len(ms), q99(sorted(ms)), perf_of(out, f"{side}{i}")[2], ms))
            except (OSError, ZeroDivisionError):
                pass
        if not rs:
            print("no %s bench" % side); return 1
        keep = sorted(rs, key=lambda r: r[1])[:-1] if len(rs) >= 4 else rs
        pool = sorted(x for r in keep for x in r[3])
        runs[side], kept[side] = rs, len(keep)
        pooled[side] = (sum(pool) / len(pool), q99(pool), med([r[2] for r in rs]), len(pool))
    b, l = pooled["base"], pooled["lane"]
    ok = l[0] <= b[0] * TOL_PERF and l[1] <= b[1] * TOL_PERF and l[2] <= b[2] * TOL_RAM
    pc = lambda a, c: 100.0 * (a / c - 1.0)
    each = lambda side: " ".join("%.2f/%.2f/%.0f" % r[:3] for r in runs[side])
    st = "cold %.1fs warm %.1fs" % (start_s(out, "start_cold"), start_s(out, "start_warm"))
    print("A/B vs base %s: lane mean %.2f ms (%+.1f%%) p99 %.2f ms (%+.1f%%) ram %.0f MB (%+.1f%%); base mean %.2f p99 %.2f ram %.0f; pooled %d+%d frames of %d+%d runs (worst p99 run dropped at 4+); runs mean/p99/ram base %s lane %s; start %s"
          % (bsha, l[0], pc(l[0], b[0]), l[1], pc(l[1], b[1]), l[2], pc(l[2], b[2]), b[0], b[1], b[2], b[3], l[3], kept["base"], kept["lane"], each("base"), each("lane"), st))
    return 0 if ok or baseline else 1

def frames_of(d, n):
    ms, on = [], False
    for line in open(f"{d}/{n}.csv"):
        if line.startswith("# mark"):
            on = True
        elif on and line[:1].isdigit():
            ms.append(float(line.split(",")[1]))
    return ms

def badcam(out):
    # SHOTCAM lines (shots.rs) of the last shot runs: the shots whose camera sanity failed
    bad = []
    for log in ("shots_fixed.log", "shots_mtn.log"):
        try:
            for l in open(f"{out}/{log}", errors="ignore"):
                m = re.search(r'SHOTCAM .*"name":"([^"]*)".*"bad":"([^"]*)"', l)
                if m and m.group(2):
                    bad.append("%s (%s)" % (m.group(1), m.group(2)))
        except OSError:
            pass
    return bad
def psnr(a, b):
    r = subprocess.run(["ffmpeg", "-hide_banner", "-nostats", "-i", a, "-i", b, "-lavfi", "psnr", "-f", "null", "-"], capture_output=True, text=True)
    m = re.search(r"average:(inf|[\d.]+)", r.stderr)
    return float("inf") if m and m.group(1) == "inf" else (float(m.group(1)) if m else -1.0)

def look(out, base, baseline):
    names = sorted(os.path.basename(p) for p in glob.glob(f"{base}/shots/*.png"))
    if not names:
        print("no baseline shots"); return 1
    if baseline:
        runs = [r for r in ("shots", "shots_b", "shots_c") if os.path.isdir(f"{base}/{r}")]
        pair = lambda n: [psnr(f"{base}/{a}/{n}", f"{base}/{b}/{n}") for i, a in enumerate(runs) for b in runs[i + 1:]]
        with open(f"{base}/noise.txt", "w") as f:
            fl = [(n, min(pair(n))) for n in names]
            for n, p in fl:
                f.write("%s %s\n" % (n, p))
        miss = [n[:-4] for n, p in fl if p < 0]
        nondet = ["%s=%.1f" % (n[:-4], p) for n, p in fl if p != float("inf")]
        bc = badcam(base)
        print("%d shots over %d runs, %d deterministic (inf)%s%s%s" % (len(fl), len(runs), len(fl) - len(nondet), ("; NONDET floors: " + " ".join(nondet)) if nondet else "",
              ("; MISSING in a run: " + " ".join(miss)) if miss else "", ("; BADCAM " + ", ".join(bc)) if bc else ""))
        return 1 if miss else 0
    floor = dict(l.split() for l in open(f"{base}/noise.txt"))
    bad, low, ungated = [], [], []
    for n in names:
        f = min(float(floor.get(n, "inf")), LOOK_CAP)
        p = psnr(f"{out}/shots/{n}", f"{base}/shots/{n}") if os.path.exists(f"{out}/shots/{n}") else -1.0
        if f < LOOK_MIN:
            ungated.append("%s %.1f (floor %.1f)" % (n[:-4], p, f))
            continue
        low.append((p, n))
        if p < f - LOOK_TOL:
            bad.append("%s %.1f<%.1f" % (n[:-4], p, f))
    p, n = min(low)
    nd = sum(1 for _, n in low if float(floor.get(n, "inf")) != float("inf"))
    bc = badcam(out)
    print("%d shots gated (%d with a non-deterministic floor), lowest %s %.2f dB%s%s%s" % (len(low), nd, n[:-4], p, ("; below floor: " + ", ".join(bad)) if bad else "",
          ("; UNGATED (baseline floor < %.0f dB, never fails): %s" % (LOOK_MIN, ", ".join(ungated))) if ungated else "", ("; BADCAM " + ", ".join(bc)) if bc else ""))
    return 1 if bad else 0

if __name__ == "__main__":
    c = sys.argv[1]
    if c == "start":
        print("%.2f s (first frame %.2f s)" % (start_s(sys.argv[2], sys.argv[3]), first_frame(sys.argv[2], sys.argv[3]))); sys.exit(0)
    sys.exit({"perf": perf, "perfab": perfab, "look": look}[c](sys.argv[2], sys.argv[3], sys.argv[4] == "1"))
