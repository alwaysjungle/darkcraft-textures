"""Craft target scenes (round C3): builds a scene in-engine with the craft tools only (wpctl calls),
saves the calls it made to maps/<map>/build_calls.json, then relaunches the map and runs
look.compare from the target-matched cameras, plus the sculpt-and-paint demo shots and a perf
sample. Run it under the heavy lock:
    bash D:/WorldPlanner/tools/heavy.sh python tools/target_match/scene.py A01|B13|all [--shots-only]
"""
import json
import os
import socket
import subprocess
import sys
import time

ROOT = 'D:/WorldPlanner_lane'
EXE = os.environ.get('WP_EXE', ROOT + '/target/release/worldplanner.exe')
OUT = 'D:/WorldPlanner_bench/craft3'
OUT = os.environ.get('CRAFT_OUT', OUT)
TARGETS = 'D:/WorldPlanner_bench/style/craft'
PORT = 47831


def rpc(method, params=None, timeout=900, quiet=False):
    t0 = time.time()
    while True:
        try:
            s = socket.create_connection(('127.0.0.1', PORT), timeout=5)
            break
        except OSError:
            if time.time() - t0 > 180:
                raise
            time.sleep(0.5)
    s.settimeout(timeout)
    s.sendall((json.dumps({"jsonrpc": "2.0", "id": 1, "method": method, "params": params or {}}) + "\n").encode())
    buf = b''
    while not buf.endswith(b'\n'):
        c = s.recv(1 << 16)
        if not c:
            break
        buf += c
    s.close()
    r = json.loads(buf.decode() or '{}')
    if 'error' in r:
        print('ERR', method, json.dumps(r['error'])[:400], flush=True)
        return None
    res = r.get('result')
    if not quiet:
        print(method, json.dumps(res)[:240], flush=True)
    return res


def vram():
    # GPU memory in use (MB, whole GPU): sampled before the shots boot and with the scene up
    try:
        out = subprocess.run(['nvidia-smi', '--query-gpu=memory.used', '--format=csv,noheader,nounits'], capture_output=True, text=True, timeout=20).stdout
        return float(out.strip().splitlines()[0])
    except Exception:
        return None


def launch(m):
    env = dict(os.environ, WP_MEDIUM='craft', WP_NO_DEMO='1')
    log = open(f'{OUT}/{m}_engine.log', 'a')
    p = subprocess.Popen([EXE, '--world', f'maps/{m}', '--craft', '--serve', str(PORT)], cwd=ROOT, env=env, stdout=log, stderr=subprocess.STDOUT)
    rpc('engine.wait_ready', {'timeout_s': 400}, timeout=500)
    return p


def quit_(p):
    rpc('engine.quit', {}, timeout=30)
    try:
        p.wait(60)
    except Exception:
        p.kill()


def cam(eye, tgt, wait=6):
    rpc('script.run', {'ops': 'cam (%.2f,%.2f,%.2f) (%.2f,%.2f,%.2f)\nwait %d' % (*eye, *tgt, wait)}, timeout=300)
    rpc('engine.wait_ready', {'timeout_s': 300}, timeout=400)


# ---- scenes: (dx, dz) offsets from the scene centre, heights from its base height H ----

def a01(c, H):
    # C3c layout, re-sculpted to the target's edge map from the matched camera: it stands at
    # (X, Z + 6), 1.25 m over the knight's ground, looking -z 9.6 deg down (fov 42); W(x, d) is a
    # point x m right of the view axis and d m ahead of the camera
    X, Z = c
    S = 0.2  # strata step: terraces are multiples of it

    def W(x, d):
        return [X + x, Z + 6 - d]

    calls = [
        ('craft.step', {'step': S}),
        # auto faces: a face rising 0.75 m within a column (drums, back walls) is one vertical
        # corrugated wrap; banks and terraces stay strata
        ('craft.region', {'tear': 0.45, 'overhang': 0.02, 'stagger': 0.012, 'boards': 3, 'board': 'kraft', 'felt_inset': 0.03, 'sag': 0.06,
                          'face': 'auto', 'auto_h': 0.75, 'pitch': 0.11, 'panel_w': 1.2, 'peel': 0.15}),
        ('craft.sculpt', {'mode': 'flat', 'h': H, 'rect': [X - 45, Z - 70, X + 45, Z + 20], 'soft': 4.0}),
    ]
    # back left: tall straight board walls stepping down to the right (the frame's top left)
    backs = []
    for (x0, d0, x1, d1, h) in [(-17, 19, -4.5, 27, 5.4), (-4.5, 21, -0.8, 28, 4.6), (-0.8, 25, 2.0, 31, 3.6), (2.0, 29, 9.0, 36, 2.6)]:
        a, b = W(x0, d1), W(x1, d0)
        backs.append([a[0], a[1], b[0], b[1]])
        calls.append(('craft.sculpt', {'mode': 'cliff', 'h': H + h, 'rect': backs[-1], 'soft': 0.1}))
    # left: curved terraces stepping up away from the river round a centre back-left of the knight
    L = W(-6.0, 7.5)
    rings = [6.0, 5.4, 4.8, 4.2, 3.6, 3.0, 2.4]
    for i, r in enumerate(rings):
        calls.append(('craft.sculpt', {'mode': 'cliff', 'h': H + S * (i + 1), 'x': L[0], 'z': L[1], 'r': r, 'soft': 0.12}))
    # the river: a channel winding away, cut before the drums so they stand in its water
    river = [W(x, d) for (x, d) in [(1.0, -2.0), (0.95, 1.0), (0.8, 2.6), (0.45, 4.2), (0.45, 5.6), (0.9, 7.0), (1.5, 8.2), (1.6, 9.6), (1.2, 11.2),
                                     (1.0, 12.8), (1.5, 14.6), (2.3, 16.5), (2.4, 19.0), (2.0, 22.0), (2.6, 26.0), (3.5, 31.0), (4.5, 36.0)]]
    calls.append(('craft.sculpt', {'mode': 'cliff', 'h': H - 0.55, 'points': river, 'w': 1.15, 'soft': 0.12}))
    # right: round drum mesas (x, d, radius, rim height over the knight's ground), two felt layers
    # stacked on each top
    drums = [(2.31, 1.73, 1.6, 1.1), (3.3, 10.2, 1.3, 0.8), (5.2, 14.5, 2.2, 1.2), (6.5, 21.0, 2.8, 1.8)]
    tops = []
    for (x, d, r, h) in drums:
        p = W(x, d)
        layers = [(p, r, h), ([p[0] + 0.15, p[1] + 0.1], r * 0.7, h + S), ([p[0] + 0.25, p[1] + 0.2], r * 0.42, h + 2 * S)]
        tops.append(layers)
        for (q, rr, hh) in layers:
            calls.append(('craft.sculpt', {'mode': 'cliff', 'h': H + hh, 'x': q[0], 'z': q[1], 'r': rr, 'soft': 0.1}))
    # felt: bands along the terraces, a tan felt path on the knight's bank, kraft paper in the
    # channel, kraft board on the back walls, felt layers on the drum tops
    felts = ['felt_olive', 'felt_orange', 'felt_ochre', 'felt_moss', 'felt_orange', 'felt_olive', 'felt_ochre']
    calls.append(('craft.paint', {'mat': 'felt_moss', 'rect': [X - 45, Z - 40, X + 45, Z + 20]}))
    for i, r in enumerate(rings):
        calls.append(('craft.paint', {'mat': felts[i], 'x': L[0], 'z': L[1], 'r': r}))
        calls.append(('craft.paint', {'mat': felts[(i + 3) % 7], 'x': L[0], 'z': L[1], 'r': r - 0.45}))
    calls.append(('craft.paint', {'mat': 'felt_path', 'points': [W(x, d) for (x, d) in [(-0.4, -1.0), (-0.45, 2.5), (-0.35, 5.0), (0.0, 7.5)]], 'w': 1.1}))
    calls.append(('craft.paint', {'mat': 'paper_kraft', 'points': river, 'w': 1.25}))
    for rc in backs:
        calls.append(('craft.paint', {'mat': 'kraft', 'rect': rc}))
    for layers in tops:
        for (q, rr, hh), m in zip(layers, ['felt_orange', 'felt_olive', 'felt_ochre']):
            calls.append(('craft.paint', {'mat': m, 'x': q[0], 'z': q[1], 'r': rr - 0.2}))
    # resin water in the channel
    calls.append(('craft.water', {'level': H - 0.3, 'points': river, 'w': 1.3}))
    # the doll knight (0.9 m scale cue) on the bank, back to the camera
    k = W(-0.46, 2.53)
    calls.append(('craft.place', {'kind': 'knight', 'x': k[0], 'z': k[1], 'yaw': 0, 'params': {'h': 0.9}}))
    # pom-pom trees: the terraces (not on the path or the river), the drum tops, the far banks
    a, b = W(-14, 14), W(-0.8, 2.0)
    calls.append(('craft.scatter', {'kind': 'pompom_tree', 'n': 40, 'area': [a[0], a[1], b[0], b[1]], 'seed': 7, 'max_slope': 0.25, 'spacing': 1.2, 'min_y': H + 0.15, 'not_on': ['felt_path', 'paper_kraft'], 's': 0.36}))
    for i, ((x, d, r, h), layers) in enumerate(zip(drums, tops)):
        p = layers[0][0]
        calls.append(('craft.scatter', {'kind': 'pompom_tree', 'n': 2 if r < 2 else 4, 'area': [p[0] - r * 0.6, p[1] - r * 0.6, p[0] + r * 0.6, p[1] + r * 0.6], 'seed': 40 + i,
                                        'max_slope': 0.3, 'spacing': 0.7, 'min_y': H + h + 0.1, 's': 0.34}))
    a, b = W(-6, 30), W(12, 16)
    calls.append(('craft.scatter', {'kind': 'pompom_tree', 'n': 16, 'area': [a[0], a[1], b[0], b[1]], 'seed': 9, 'max_slope': 0.25, 'spacing': 1.6, 'not_on': ['paper_kraft'], 's': 0.42}))
    # cotton clouds on threads, upper right of the frame
    for i, (x, d, lift) in enumerate([(4.0, 24, 3.6), (7.5, 27, 4.2), (10.5, 30, 4.6), (2.5, 30, 4.8)]):
        p = W(x, d)
        calls.append(('craft.place', {'kind': 'cloud', 'x': p[0], 'z': p[1], 'lift': lift, 's': 0.2, 'seed': 30 + i}))
    return calls


def b13(c, H):
    X, Z = c

    def P(pts):
        return [[X + a, Z + b] for (a, b) in pts]

    panel = {'board': 0.05, 'bend': 0.03, 'tear': 0.2, 'breaches': 1, 'tape': True}
    cren = [0.42, 0.5, 0.95]
    calls = [
        ('craft.step', {'step': 0.2}),
        ('craft.region', {'tear': 0.85, 'overhang': 0.03, 'stagger': 0.02, 'boards': 3, 'board': 'chipboard', 'felt_inset': 0.05, 'sag': 0.12}),
        ('craft.sculpt', {'mode': 'flat', 'h': H, 'rect': [X - 40, Z - 50, X + 40, Z + 20], 'soft': 4.0}),
        # the mound under the wall line: the strata carry only this, the wall itself is cardboard panels
        ('craft.sculpt', {'mode': 'raise', 'h': 0.5, 'points': P([(-14, -8.2), (-4, -10.2), (2, -10.7), (8, -10.4), (14, -11.8)]), 'w': 3.6, 'soft': 1.4}),
    ]
    # rubble mounds and slumped heaps in front of the breach
    # C3c: rubble heaps in front of the breaches (the big one mid-frame), on the old wall-foot mounds
    for (dx, dz, r, h) in [(1.0, -8.0, 2.0, 0.45), (-2.6, -7.4, 1.4, 0.3), (3.6, -7.0, 1.6, 0.35), (-6, -6, 2.2, 0.2), (-0.4, -6.6, 2.6, 0.85), (-2.9, -7.9, 1.5, 0.55), (4.4, -8.0, 1.6, 0.5)]:
        calls.append(('craft.sculpt', {'mode': 'raise', 'h': h, 'x': X + dx, 'z': Z + dz, 'r': r, 'soft': r * 0.6}))
    calls += [
        ('craft.paint', {'mat': 'chipboard', 'rect': [X - 40, Z - 50, X + 40, Z + 20]}),
        ('craft.paint', {'mat': 'burlap', 'points': P([(-3, 4), (-1.5, -1), (0.5, -6)]), 'w': 1.6}),
        ('craft.paint', {'mat': 'felt_mildew', 'x': X - 3.5, 'z': Z - 6.5, 'r': 2.2}),
        ('craft.paint', {'mat': 'burlap', 'x': X - 6, 'z': Z - 4, 'r': 3.0}),
        ('craft.paint', {'mat': 'felt_mildew', 'x': X + 4, 'z': Z - 3, 'r': 2.5}),
        # decay: the whole siege ground worn, the wall line and the breach ruined
        ('craft.paint', {'mat': 'chipboard', 'x': X - 0.4, 'z': Z - 6.6, 'r': 2.7}),
        ('craft.region', {'rect': [X - 3.4, Z - 9.4, X + 2.6, Z - 3.8], 'tear': 1.0, 'overhang': 0.05, 'stagger': 0.03, 'boards': 2, 'board': 'chipboard', 'felt_inset': 0.05, 'sag': 0.28}),
        ('craft.region', {'rect': [X + 2.6, Z - 9.8, X + 6.2, Z - 6.2], 'tear': 1.0, 'overhang': 0.05, 'stagger': 0.03, 'boards': 2, 'board': 'chipboard', 'felt_inset': 0.05, 'sag': 0.28}),
        ('craft.decay', {'amount': 0.55, 'rect': [X - 40, Z - 50, X + 40, Z + 20], 'soft': 0}),
        ('craft.decay', {'amount': 0.95, 'rect': [X - 15, Z - 13, X + 15, Z - 7.5], 'soft': 2.0}),
        ('craft.decay', {'amount': 0.85, 'x': X - 5, 'z': Z - 4, 'r': 4.0, 'soft': 2.0}),
    ]

    def wall(pts, h, seed, **kw):
        prm = dict(panel, **kw.pop('params', {}))
        calls.append(('craft.place', dict({'kind': 'cardboard_slab', 'line': P(pts), 'panel_w': 2.3, 'h': h, 'crenels': cren, 'params': prm, 'seed': seed}, **kw)))

    # the siege wall: C2's designed masses (craft-rigid-2): cardboard_wall (a hollow laminated mass with
    # crenels, breaches, peel zones; a 4.2 m path, 3 m tall) and cardboard_tower (1.6 m square, 3.6 m),
    # scaled to the target's 0.9 m knight, seeded, carved by the decay field under them
    for (dx, dz, yaw, s, seed) in [(-14.6, -8.3, 15, 1.0, 41), (-9.8, -9.6, 8, 1.3, 42), (-2.9, -9.7, -3, 1.3, 43), (4.6, -9.7, -6, 1.3, 44)]:
        calls.append(('craft.place', {'kind': 'cardboard_wall', 'x': X + dx, 'z': Z + dz, 'yaw': yaw, 's': s, 'seed': seed, 'sink': 0.15}))
    for (dx, dz, yaw, s, seed) in [(-5.0, -9.4, 0, 1.3, 51), (2.4, -9.3, 4, 1.4, 52)]:
        calls.append(('craft.place', {'kind': 'cardboard_tower', 'x': X + dx, 'z': Z + dz, 'yaw': yaw, 's': s, 'seed': seed, 'sink': 0.15}))
    # debris on real ground: C2 cardboard_shard (torn boards lying flat), small ones everywhere, big ones at the wall foot
    # shards stand, lean and heap (tilt 35-89 deg, any yaw; on the heaps aligned to the slope),
    # never flat; 6 seeds per call so the bakes repeat
    calls.append(('craft.scatter', {'kind': 'cardboard_shard', 'n': 70, 'area': [X - 6.5, Z - 9.0, X + 6.5, Z - 1.4], 'seed': 21, 'max_slope': 0.9, 'spacing': 0.4, 'sink': 0.06, 'lift': 0.0,
                                    'yaw': [-180, 180], 'tilt': [35, 88], 'variants': 6, 'params': {'size': 0.45}}))
    calls.append(('craft.scatter', {'kind': 'cardboard_shard', 'n': 150, 'area': [X - 3.2, Z - 9.2, X + 2.4, Z - 4.2], 'seed': 24, 'max_slope': 1.2, 'spacing': 0.17, 'sink': 0.12, 'lift': 0.0,
                                    'yaw': [-180, 180], 'tilt': [40, 89], 'variants': 6, 'params': {'size': 0.75, 'align': True}}))
    calls.append(('craft.scatter', {'kind': 'cardboard_slab', 'n': 8, 'area': [X - 3.0, Z - 8.6, X + 2.2, Z - 4.8], 'seed': 25, 'max_slope': 1.2, 'spacing': 0.9, 'sink': 0.15,
                                    'yaw': [-180, 180], 'tilt': [30, 65], 'variants': 4, 'params': {'width': 0.7, 'height': 1.4, 'board': 0.04, 'breaches': 0, 'tape': False, 'tear': 0.8}}))
    calls.append(('craft.scatter', {'kind': 'cardboard_shard', 'n': 12, 'area': [X - 7, Z - 9.4, X + 7, Z - 6.5], 'seed': 22, 'max_slope': 0.9, 'spacing': 0.9, 'sink': 0.2, 'lift': 0.0,
                                    'yaw': [-180, 180], 'tilt': [50, 85], 'variants': 6, 'params': {'size': 1.1}}))
    # boards leaning on the wall foot, and a dark ruined board framing the right edge close to the camera
    calls.append(('craft.scatter', {'kind': 'cardboard_slab', 'n': 6, 'area': [X - 8, Z - 9.7, X + 8, Z - 8.9], 'seed': 23, 'max_slope': 0.9, 'spacing': 1.6, 'yaw': [-12, 12], 'tilt': [12, 22],
                  'params': {'width': 0.9, 'height': 2.2, 'board': 0.04, 'breaches': 1, 'tape': False, 'tear': 0.7}}))
    calls.append(('craft.place', {'kind': 'cardboard_slab', 'x': X - 0.1, 'z': Z + 0.5, 'yaw': 70, 'decay': 1.0, 'seed': 31, 'params': {'width': 1.4, 'height': 0.9, 'board': 0.06, 'breaches': 0, 'tape': False, 'tear': 0.9}}))
    # the doll knight (0.9 m scale cue), back to the camera, facing the breach
    calls.append(('craft.place', {'kind': 'knight', 'x': X - 1.5, 'z': Z - 0.4, 'yaw': 0, 'params': {'h': 0.9}}))
    return calls


SCENES = {
    'A01': {
        'map': 'craft_A01', 'target': 'A01_felt_cardboard.png', 'build': a01,
        # behind and above the (missing) doll knight, looking down the river valley
        'cams': [('A01', (0.0, 1.25, 6.0), (0.0, -0.44, -4.0), 42)],
        'shots': [('A01_drum_1m', (-0.05, 0.5, 5.35), (0.9, 0.25, 4.7), 55), ('A01_drum_rim', (0.2, 1.4, 6.2), (1.0, 0.9, 4.6), 45),
                  ('A01_back_walls', (0.0, 1.25, 6.0), (-8.0, 2.5, -16.0), 30)],
        'demo': True,
    },
    'B13': {
        'map': 'craft_B13', 'target': 'B13_siege_cardboard_wall.png', 'build': b13,
        'cams': [('B13', (-0.75, 0.6, 1.68), (0.01, 1.33, -12.3), 40)],
        'shots': [('B13_heap', (-1.4, 0.9, -1.2), (-0.4, 0.4, -6.6), 50), ('B13_heap_low', (0.6, 0.45, -3.2), (-0.6, 0.6, -7.2), 55),
                  ('B13_felt_1m', (3.0, 0.75, -2.0), (4.0, 0.0, -3.0), 50), ('B13_felt_0.3m', (3.7, 0.28, -2.75), (4.0, 0.0, -3.05), 50)],
        'demo': False,
    },
}


def ensure_map(m, fresh):
    d = f'{ROOT}/maps/{m}'
    if fresh and os.path.isdir(d):
        for f in os.listdir(d):
            if f != 'map.txt':
                p = os.path.join(d, f)
                if os.path.isfile(p):
                    os.remove(p)
    os.makedirs(d, exist_ok=True)
    if not os.path.exists(d + '/map.txt'):
        # the kit biome: a flat test field to sculpt on
        src = open(f'{ROOT}/maps/kit_field/map.txt').read().splitlines()
        open(d + '/map.txt', 'w').write(chr(10).join([f'name {m}'] + [ln for ln in src if not ln.startswith('name ')]) + chr(10))
    size = [float(ln.split()[1]) for ln in open(d + '/map.txt').read().splitlines() if ln.startswith('size ')]
    return size[0] if size else 256.0


def run(key, shots_only):
    sc = SCENES[key]
    m = sc['map']
    size = ensure_map(m, not shots_only)
    C = (size * 0.5, size * 0.5)
    info = {'scene': key}
    if not shots_only:
        p = launch(m)
        cam((C[0], 60, C[1] + 30), (C[0], 20, C[1] - 10))
        g = rpc('scene.ground', {'x': C[0], 'z': C[1]}) or {}
        h0 = (g.get('top') or {}).get('y') or g.get('height') or 20.0
        H = round(round(h0 / 0.2) * 0.2, 2)
        info['H'] = H
        calls = sc['build'](C, H)
        done = []
        demo_cam = {'pos': [C[0] - 4, H + 6.5, C[1] + 10], 'target': [C[0] - 10, H + 0.5, C[1] - 12], 'fov': 60}
        for i, (meth, prm) in enumerate(calls):
            r = rpc(meth, prm)
            done.append({'method': meth, 'params': prm, 'ok': r is not None})
            if sc['demo'] and i in (2, 8, 22):
                rpc('capture', {'path': f'{OUT}/demo/{key}_step{i:02d}.png', 'cam': demo_cam})
        json.dump({'scene': key, 'center': C, 'H': H, 'calls': done}, open(f'{ROOT}/maps/{m}/build_calls.json', 'w'), indent=1)
        if sc['demo']:
            rpc('capture', {'path': f'{OUT}/demo/{key}_final_before_decay.png', 'cam': demo_cam})
            r = rpc('craft.decay', {'amount': 0.9, 'x': C[0] - 12, 'z': C[1] - 10, 'r': 6, 'soft': 3})
            rpc('capture', {'path': f'{OUT}/demo/{key}_decay_painted.png', 'cam': demo_cam})
            rpc('edit.undo', {'n': 1})
            rpc('capture', {'path': f'{OUT}/demo/{key}_decay_undone.png', 'cam': demo_cam})
        rpc('map.save', {})
        time.sleep(2)
        quit_(p)
        json.dump(info, open(f'{OUT}/{key}_build_info.json', 'w'))
    else:
        info = json.load(open(f'{OUT}/{key}_build_info.json'))
    H = info['H']
    v0 = vram()
    p = launch(m)
    res = {'scene': key, 'H': H, 'compare': [], 'perf': []}
    # the medium's depth of field is graded with the light (last); forms and materials are judged sharp
    rpc('look.medium', {'dof': False})
    rpc('craft.save', {})
    for (name, e, t, fov) in sc['cams']:
        eye = [C[0] + e[0], H + e[1], C[1] + e[2]]
        tgt = [C[0] + t[0], H + t[1], C[1] + t[2]]
        cam(eye, tgt)
        r = rpc('look.compare', {'target': f'{TARGETS}/{sc["target"]}', 'cam': {'pos': eye, 'target': tgt, 'fov': fov}, 'name': name, 'out': f'{OUT}/compare'}, timeout=600)
        res['compare'].append(r)
        fps = []
        for _ in range(6):
            s = rpc('engine.status', {}, quiet=True) or {}
            fps.append(s.get('fps'))
            time.sleep(1.0)
        res['perf'].append({'cam': name, 'fps': fps, 'mem': (rpc('engine.status', {}, quiet=True) or {}).get('mem')})
        rpc('craft.perf', {'start': True}, quiet=True)
        time.sleep(8.0)
        res['perf'][-1]['frames'] = rpc('craft.perf', {}, quiet=True)
        res['perf'][-1]['vram_mb'] = vram()
        res['perf'][-1]['vram_idle_mb'] = v0
        res['perf'][-1]['census'] = rpc('engine.census', {'top': 8}, quiet=True)
        # close-ups of a strata edge in front of the camera: 5, 1 and 0.3 m
        d = [tgt[0] - eye[0], tgt[2] - eye[2]]
        n = (d[0] ** 2 + d[1] ** 2) ** 0.5
        d = [d[0] / n, d[1] / n]
        for dist in (5.0, 1.0, 0.3):
            ce = [eye[0] + d[0] * (8.0 - dist), H + 0.35 + dist * 0.25, eye[2] + d[1] * (8.0 - dist)]
            ct = [eye[0] + d[0] * 8.0, H + 0.1, eye[2] + d[1] * 8.0]
            rpc('capture', {'path': f'{OUT}/closeup/{name}_{dist:g}m.png', 'cam': {'pos': ce, 'target': ct, 'fov': 50}})
    for (name, e, t, fov) in sc.get('shots', []):
        rpc('capture', {'path': f'{OUT}/closeup/{name}.png', 'cam': {'pos': [C[0] + e[0], H + e[1], C[1] + e[2]], 'target': [C[0] + t[0], H + t[1], C[1] + t[2]], 'fov': fov}})
    res['info'] = rpc('craft.info', {})
    quit_(p)
    json.dump(res, open(f'{OUT}/{key}_result.json', 'w'), indent=1)


if __name__ == '__main__':
    os.makedirs(OUT + '/demo', exist_ok=True)
    os.makedirs(OUT + '/closeup', exist_ok=True)
    keys = ['A01', 'B13'] if sys.argv[1] == 'all' else [sys.argv[1]]
    for k in keys:
        run(k, '--shots-only' in sys.argv)
