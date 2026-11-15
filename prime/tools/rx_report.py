"""tools/rx_report.py: R1 render telemetry report and the G7 render gate (tools/gate.sh --g7).
  summ <dir> [run ...]             per run and view: frame mean/p99, GPU sum, top passes, threads, draws, VRAM
  g7 <dir> <base_dir> <baseline>   every run/view of <dir> against <base_dir>: one line, exit 0 PASS / 1 FAIL
                                   (baseline 1: summarise only); the full table goes to <dir>/g7.txt
Per run <n>: <n>.gpu.csv (WP_GPU_DIAG, src/bench.rs), <n>.csv (WP_BENCH frames), <n>.vram (tools/track.ps1
-Vram: unix_s,pid,MB). A view is a script `log v_*` segment; its first GPU window (it straddles the mark) is
dropped, then every metric is the median over the view's 60-frame windows (a pass missing from a window ran
0 times there). GPU sum = the top-level passes' elapsed_gpu per frame. Frame mean/p99 from the WP_BENCH rows.
Tolerances (from the r1 A/A runs; see D:/WorldPlanner_bench/r1): GPU sum +8 % + 0.15 ms; any pass over 0.1 ms
+25 % + 0.15 ms; frame mean +10 % + 0.5 ms; frame p99 +25 % + 2 ms. A missing run or view fails."""
import sys, os, re, glob, csv, statistics

T_SUM, T_PASS, T_MEAN, T_P99 = (1.08, 0.15), (1.25, 0.15), (1.10, 0.5), (1.25, 2.0)
ENV = ('lightprobe_', 'atmosphere_environment')


def load(d, n):
    """{view: {'gpu': {pass: ms}, 'sum', 'ms', 'p99', 'tris', 'x': {group/metric: v}}} and the run's VRAM max MB"""
    rows = {}
    with open(f'{d}/{n}.gpu.csv', newline='') as f:
        for r in csv.DictReader(f):
            if r['seg'].startswith('v_'):
                rows.setdefault(r['seg'], []).append(r)
    views = {}
    for seg, rs in rows.items():
        wins = sorted({int(r['frame']) for r in rs})[1:] or sorted({int(r['frame']) for r in rs})
        ws, acc = set(wins), {}
        for r in rs:
            if int(r['frame']) in ws:
                acc.setdefault((r['pass'], r['metric']), {})[int(r['frame'])] = float(r['per_frame'])
        val = lambda k: statistics.median([acc[k].get(w, 0.0) for w in wins]) if k in acc else 0.0
        gpu = {p: val((p, m)) for (p, m) in acc if m == 'elapsed_gpu'}
        v = {'gpu': gpu, 'sum': sum(x for p, x in gpu.items() if '/' not in p),
             'tris': sum(val(k) for k in acc if k[1] == 'clipper_invocations' and '/' not in k[0]) / 1e6,
             'x': {f'{k[0]}/{k[1]}': val(k) for k in acc if k[0] in ('frame', 'render', 'draws', 'instances', 'env', 'vram', 'quality')}}
        views[seg] = v
    fr, seg = {}, None
    try:
        for line in open(f'{d}/{n}.csv'):
            if line.startswith('# mark'):
                w = line.split()
                seg = w[3] if len(w) > 3 else None
            elif seg and line[:1].isdigit():
                fr.setdefault(seg, []).append(float(line.split(',')[1]))
    except OSError:
        pass
    for seg, ms in fr.items():
        if seg in views and ms:
            s = sorted(ms)
            views[seg]['ms'], views[seg]['p99'] = sum(ms) / len(ms), s[min(len(s) - 1, int(0.99 * len(s)))]
            views[seg]['frames'] = ms
    try:
        vr = [float(l.split(',')[2]) for l in open(f'{d}/{n}.vram') if l.count(',') == 2]
    except (OSError, ValueError):
        vr = []
    return views, (max(vr) if vr else -1.0)


def runs_in(d):
    return sorted(os.path.basename(p)[:-len('.gpu.csv')] for p in glob.glob(f'{d}/*.gpu.csv'))


def scenes_in(d):
    """PERF-1: runs <scene>_r<k> are rounds of one scene; a run without the suffix is its own scene"""
    return sorted({re.sub(r'_r\d+$', '', n) for n in runs_in(d)})


def pooled(d, scene):
    """PERF-1 wind tunnel: a scene's rounds merged per view: frame mean/p99 over the pooled frames, GPU passes,
    tris and counters the median round, VRAM the median round max; (views, vram, rounds)"""
    ns = [n for n in runs_in(d) if re.sub(r'_r\d+$', '', n) == scene]
    ls = [load(d, n) for n in ns]
    med = statistics.median
    views = {}
    for seg in sorted({s for v, _ in ls for s in v}):
        vs = [v[seg] for v, _ in ls if seg in v]
        gk = {p for v in vs for p in v['gpu']}
        xk = {k for v in vs for k in v['x']}
        V = {'gpu': {p: med([v['gpu'].get(p, 0.0) for v in vs]) for p in gk}, 'tris': med([v['tris'] for v in vs]),
             'x': {k: med([v['x'].get(k, 0.0) for v in vs]) for k in xk}, 'rounds': len(vs)}
        V['sum'] = med([v['sum'] for v in vs])
        fr = sorted(x for v in vs for x in v.get('frames', []))
        if fr:
            V['ms'], V['p99'], V['n'] = sum(fr) / len(fr), fr[min(len(fr) - 1, int(0.99 * len(fr)))], len(fr)
        views[seg] = V
    vr = [x for _, x in ls if x > 0]
    return views, (med(vr) if vr else -1.0), len(ns)


def counters(v, vr):
    """PERF-1 counters of a view: VRAM (OS per-process sampler; wgpu allocator; our images, est), draws, tris, passes"""
    x = v['x'].get
    dr = sum(x(f'draws/{p}', 0) for p in ('opaque', 'alpha_mask', 'prepass', 'shadow', 'transparent'))
    np = sum(1 for p, t in v['gpu'].items() if '/' not in p and t > 0)
    wg = x('vram/wgpu_allocated_mb', -1)
    return (f"VRAM os {vr:.0f} wgpu {'%.0f' % wg if wg >= 0 else 'n/a'} images est {x('vram/images_est_mb', 0):.0f} MB | draws {dr:.0f}"
            f" | tris {v['tris']:.2f} M | passes {np} | scale {x('quality/scale', 1):.2f}")


def envms(v):
    return sum(x for p, x in v['gpu'].items() if '/' not in p and p.startswith(ENV))


def summ(d, only=None):
    out = []
    for n in scenes_in(d):
        if only and n not in only:
            continue
        views, vr, k = pooled(d, n)
        out.append(f'## {n} ({k} rounds, VRAM max {vr:.0f} MB)')
        for seg, v in views.items():
            x = v['x'].get
            out.append(f"  {seg}: frame {v.get('ms', -1):.2f} p99 {v.get('p99', -1):.2f} ms | GPU sum {v['sum']:.3f} (env {envms(v):.3f}) | main {x('frame/main_ms', 0):.2f} render {x('render/busy_ms', 0):.2f} (prepare {x('render/prepare_ms', 0):.2f} graph {x('render/graph_ms', 0):.2f}) ms"
                       f" | {counters(v, vr)} | draws op/pre/sh/tr {x('draws/opaque', 0):.0f}/{x('draws/prepass', 0):.0f}/{x('draws/shadow', 0):.0f}/{x('draws/transparent', 0):.0f} visible {x('frame/visible_meshes', 0):.0f} | env regen {x('env/regen_frames', 0):.0f} skip {x('env/skip_frames', 0):.0f} per 60")
            top = sorted(((x, p) for p, x in v['gpu'].items() if '/' not in p), reverse=True)[:8]
            out.append('    ' + '  '.join(f'{p} {x:.3f}' for x, p in top))
    return out


def g7(d, b, baseline):
    runs = runs_in(d)
    if not runs:
        print(f'no G7 runs in {d}')
        return 1
    if baseline == '1':
        lines = summ(d)
        open(f'{d}/g7.txt', 'w').write('\n'.join(lines) + '\n')
        nv = sum(1 for l in lines if l.startswith('  v_'))
        print(f'{len(runs)} runs {nv} views recorded in {d} (table g7.txt)')
        return 0
    fails, table, worst, dsum, nv, cnt = [], [], {}, [], 0, []
    scenes = scenes_in(d)
    for n in scenes_in(b):
        if n not in scenes:
            fails.append(f'{n} missing')
            continue
        (lv, lvr, _), (bv, bvr, _) = pooled(d, n), pooled(b, n)
        table.append(f'## {n}: VRAM max base {bvr:.0f} lane {lvr:.0f} MB')
        for seg, B in bv.items():
            L = lv.get(seg)
            if not L:
                fails.append(f'{n} {seg} missing')
                continue
            nv += 1
            chk = [('gpu', L['sum'], B['sum'], T_SUM)]
            if 'ms' in B and 'ms' in L:
                chk += [('mean', L['ms'], B['ms'], T_MEAN), ('p99', L['p99'], B['p99'], T_P99)]
            for p in sorted(set(B['gpu']) | set(L['gpu'])):
                x, y = L['gpu'].get(p, 0.0), B['gpu'].get(p, 0.0)
                if '/' not in p and max(x, y) >= 0.1:
                    chk.append((p, x, y, T_PASS))
            for k, x, y, (m, a) in chk:
                key = k if k in ('gpu', 'mean', 'p99') else 'pass'
                rel = 100.0 * (x / y - 1.0) if y > 0 else 0.0
                if key not in worst or x - (y * m + a) > worst[key][0]:
                    worst[key] = (x - (y * m + a), f"{n}/{seg}{'/' + k if key == 'pass' else ''} {y:.2f}>{x:.2f} ({rel:+.0f}%)")
                if x > y * m + a:
                    fails.append(f'{n}/{seg} {k} {y:.2f}>{x:.2f} ms')
            dsum.append(L['sum'] - B['sum'])
            cnt.append(f"{n}/{seg}: {counters(L, lvr)}")
            table.append(f"  {seg}: GPU sum {B['sum']:.3f} -> {L['sum']:.3f} ms (env passes {envms(B):.3f} -> {envms(L):.3f}); frame {B.get('ms', -1):.2f} -> {L.get('ms', -1):.2f}, p99 {B.get('p99', -1):.2f} -> {L.get('p99', -1):.2f}")
            moved = sorted(((L['gpu'].get(p, 0.0) - B['gpu'].get(p, 0.0), p) for p in set(B['gpu']) | set(L['gpu']) if '/' not in p), key=lambda t: -abs(t[0]))[:6]
            table.append('    ' + '  '.join(f'{p} {B["gpu"].get(p, 0.0):.3f}->{L["gpu"].get(p, 0.0):.3f}' for _, p in moved))
    open(f'{d}/g7.txt', 'w').write('\n'.join(table + ['## counters (lane)'] + cnt) + '\n')
    md = statistics.median(dsum) if dsum else 0.0
    w = '; '.join(f'{k} {worst[k][1]}' for k in ('gpu', 'mean', 'p99', 'pass') if k in worst)
    print(f"{len(runs)} runs {nv} views vs {os.path.dirname(b) if b.endswith('/g7') else b}: GPU sum median {md:+.3f} ms; closest to limit: {w}"
          + (f"; FAIL {len(fails)}: " + ', '.join(fails[:5]) if fails else ''))
    return 1 if fails else 0


if __name__ == '__main__':
    if sys.argv[1] == 'summ':
        print('\n'.join(summ(sys.argv[2], sys.argv[3:] or None)))
    elif sys.argv[1] == 'g7':
        sys.exit(g7(sys.argv[2], sys.argv[3], sys.argv[4] if len(sys.argv) > 4 else '0'))
