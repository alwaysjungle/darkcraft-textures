#!/usr/bin/env python3
"""Engine Keeper driver (docs/KEEPER.md): talks line JSON-RPC to a `--serve` exe.
  keeper_drive.py soak  --port P --minutes M --out DIR [--cap-mb 8192] [--warm-s 120] [--seed 1] [--play]
  keeper_drive.py fuzz  --port P --calls N --out DIR [--seed 1] [--game]
  keeper_drive.py game  --port P --minutes M --out DIR [--seed 1]
soak: random teleports across the map bounds (streaming churn), engine.status mem every step, VRAM
(GPU Process Memory counter) every 60 s; mem.csv + a SOAK line. K4 verdict (spot return): the first spot
after the warm-up (census_a) is visited again at the end; ws and private there, before vs after, must grow
under --max-growth (same streamed set, so the spot swing cancels). The peak of each half is printed too.
Over --cap-mb it quits the exe (PC safety).
fuzz: random valid and edge-case calls; after each, a ping must answer. FUZZ line + fuzz.log. map.load
relaunches (editor boots) are followed to the new server; --game adds the game menus, pause/resume and input.
game: a game boot from the title: new game, then runs, jumps, falls out of the world (below the y -20 kill
plane: a life, then the respawn) and a reload (pause > quit_title > new_game) every 45 s. FAIL on a step that
fails, a fall with no respawn, fewer than 3 loads, or the 1 GB RAM/VRAM game budget; ws/private at each
reload's ingame (same state) and the census diff of the first and last load (game_census.txt) are printed.
Exit 0 = ok, 1 = check failed, 2 = no server / died."""
import json, math, random, socket, subprocess, sys, time, argparse, os, statistics


class Rpc:
    def __init__(self, port, wait=120):
        t0 = time.time()
        while True:
            try:
                self.s = socket.create_connection(("127.0.0.1", port), timeout=5)
                break
            except OSError:
                if time.time() - t0 > wait:
                    raise
                time.sleep(1)
        self.f = self.s.makefile("rwb")
        self.id = 0

    def call(self, method, params=None, timeout=650):
        self.id += 1
        self.s.settimeout(timeout)
        self.f.write((json.dumps({"jsonrpc": "2.0", "id": self.id, "method": method, "params": params or {}}) + "\n").encode())
        self.f.flush()
        line = self.f.readline()
        if not line:
            raise ConnectionError("server closed")
        return json.loads(line)


def vram_mb(pid):
    """Dedicated GPU memory of the pid (Windows GPU Process Memory counter), MB or -1."""
    ps = f"(Get-Counter '\\GPU Process Memory(pid_{pid}_*)\\Dedicated Usage' -ErrorAction SilentlyContinue).CounterSamples | Measure-Object CookedValue -Sum | % Sum"
    try:
        o = subprocess.run(["powershell", "-NoProfile", "-Command", ps], capture_output=True, text=True, timeout=30).stdout.strip()
        return round(float(o) / 1048576, 1) if o else -1
    except Exception:
        return -1


def status(r):
    return r.call("engine.status").get("result", {})


def wait_streamed(r, limit):
    t0 = time.time()
    while time.time() - t0 < limit:
        st = status(r)
        if st.get("ready", {}).get("streaming") and st.get("ready", {}).get("far"):
            return time.time() - t0
        time.sleep(0.25)
    return -1


def census(r, path):
    c = r.call("engine.census", {"top": 60, "limit": 65536}).get("result") or {}
    with open(path, "w") as f:
        json.dump(c, f, indent=1)
    return c


def census_diff(a, b, k=10):
    """CENSUS lines: the archetypes and components that changed most between two censuses."""
    if not a or not b:
        print("CENSUS: missing a census")
        return
    print(f"CENSUS entities {a.get('entities')}->{b.get('entities')}, archetypes {a.get('archetypes')}->{b.get('archetypes')}")
    for key, lab in (("top", "sig"), ("comps", "comp")):
        sa = {s["k"]: s["n"] for s in a.get(key, [])}
        sb = {s["k"]: s["n"] for s in b.get(key, [])}
        d = sorted(((sb.get(s, 0) - sa.get(s, 0), s) for s in set(sa) | set(sb)), key=lambda t: (-abs(t[0]), t[1]))[:k]
        for dn, s in d:
            if dn:
                print(f"CENSUS {lab} {dn:+d} ({sa.get(s, 0)}->{sb.get(s, 0)}): {s[:180]}")
    def flat(m):
        o = {}
        for kk, v in (m or {}).items():
            if isinstance(v, dict):
                o.update({f"{kk}.{k2}": v2 for k2, v2 in v.items()})
            else:
                o[kk] = v
        return o
    ma, mb = flat(a.get("maps")), flat(b.get("maps"))
    print("CENSUS maps " + ", ".join(f"{kk} {ma.get(kk)}->{mb.get(kk)}" for kk in sorted(mb)))


def soak(a):
    r = Rpc(a.port)
    rnd = random.Random(a.seed)
    r.call("engine.wait_ready", {"timeout_s": 600})
    dg = r.call("scene.digest", {"limit": 0}).get("result", {})
    size = (dg.get("bounds") or {}).get("max", [512, 512])[0]
    if a.play:
        r.call("play.start")
        time.sleep(1)
    st = status(r)
    pid = st["mem"]["pid"]
    rows, t0, last_v, vr = [], time.time(), -1e9, -1
    cen_a = None
    out = open(os.path.join(a.out, "mem.csv"), "w")
    out.write("t,ws_mb,private_mb,meshes,images,std_mats,entities,fps,settle_s,vram_mb\n")
    n = 0
    while time.time() - t0 < a.minutes * 60:
        m = 24 if size > 64 else 2
        x, z = rnd.uniform(m, size - m), rnd.uniform(m, size - m)
        g = r.call("scene.ground", {"x": x, "z": z}).get("result", {})
        y = ((g.get("top") or {}).get("y") or g.get("height") or 40) + 2.5
        r.call("player.teleport", {"pos": [x, y, z], "walk": True})
        if not a.play:  # the editor camera follows the capture cam: point it at the spot
            r.call("capture", {"path": os.path.join(a.out, "soak_last.png").replace("\\", "/"), "w": 320, "h": 180, "now": True,
                               "cam": {"pos": [x, y + 18, z + 30], "target": [x, y, z]}})
        settle = wait_streamed(r, 20)
        time.sleep(a.dwell)
        st = status(r)
        mem = st.get("mem", {})
        if time.time() - last_v > 60:
            vr, last_v = vram_mb(pid), time.time()
        row = [round(time.time() - t0, 1), mem.get("ws_mb"), mem.get("private_mb"), mem.get("meshes"), mem.get("images"), mem.get("std_mats"), mem.get("entities"), st.get("fps"), round(settle, 2), vr]
        rows.append(row)
        if cen_a is None and row[0] >= a.warm_s:
            spot_a, row_a = [x, y, z], row
            cen_a = census(r, os.path.join(a.out, "census_a.json"))
        out.write(",".join(str(v) for v in row) + "\n")
        out.flush()
        n += 1
        if (mem.get("ws_mb") or 0) > a.cap_mb:
            print(f"SOAK ABORT: ws {mem.get('ws_mb')} MB > cap {a.cap_mb} MB at t={row[0]} s")
            r.call("engine.quit")
            return 1
    if cen_a is not None:  # back to the census_a spot: the same streamed set as row_a
        r.call("player.teleport", {"pos": spot_a, "walk": True})
        if not a.play:
            r.call("capture", {"path": os.path.join(a.out, "soak_last.png").replace("\\", "/"), "w": 320, "h": 180, "now": True,
                               "cam": {"pos": [spot_a[0], spot_a[1] + 18, spot_a[2] + 30], "target": spot_a}})
        settle = wait_streamed(r, 20)
        time.sleep(a.dwell)
        mem = status(r).get("mem", {})
        row_b = [round(time.time() - t0, 1), mem.get("ws_mb"), mem.get("private_mb"), mem.get("meshes"), mem.get("images"), mem.get("std_mats"), mem.get("entities")]
        out.write(",".join(str(v) for v in row_b) + f",0,{round(settle, 2)},-1\n")
    out.close()
    cen_b = census(r, os.path.join(a.out, "census_b.json"))
    census_diff(cen_a, cen_b)
    vr_end = vram_mb(pid)
    r.call("engine.quit")
    post = [w for w in rows if w[0] >= a.warm_s]
    if len(post) < 6:
        print(f"SOAK FAIL: only {len(post)} samples after warm-up")
        return 1
    # plateau = the running peak stops rising: the peak of the second half of the post-warm-up
    # samples against the first half's (single samples swing +-15 % with what each spot streams in)
    h = len(post) // 2
    def g(col):
        a0 = max(w[col] for w in post[:h])
        a1 = max(w[col] for w in post[h:])
        return a0, a1, (a1 / a0 - 1) * 100 if a0 else 0
    ws0, ws1, wsg = g(1)
    pr0, pr1, prg = g(2)
    me0, me1, _ = g(3)
    en0, en1, _ = g(6)
    peak = max(w[1] for w in rows)
    vrs = [w[9] for w in post if w[9] > 0]
    gr = lambda i: (row_b[i] / row_a[i] - 1) * 100 if row_a[i] else 0
    sw, sp = gr(1), gr(2)
    ok = sw < a.max_growth and sp < a.max_growth
    ba, bb = ((c or {}).get("maps", {}).get("bytes", {}) for c in (cen_a, cen_b))
    moved = [f"{k} {ba.get(k)}->{bb.get(k)}" for k in sorted(bb) if isinstance(bb.get(k), (int, float)) and abs(bb[k] - (ba.get(k) or 0)) > max(1, 0.01 * abs(ba.get(k) or 0))]
    print(f"SOAK BYTES a: {json.dumps(ba)}")
    print(f"SOAK BYTES b: {json.dumps(bb)}")
    print(f"SOAK {'PASS' if ok else 'FAIL'}: {n} teleports in {rows[-1][0]:.0f} s; spot return t={row_a[0]:.0f}->{row_b[0]:.0f} s: ws {row_a[1]:.0f}->{row_b[1]:.0f} MB ({sw:+.1f}%), "
          f"private {row_a[2]:.0f}->{row_b[2]:.0f} MB ({sp:+.1f}%), meshes {row_a[3]}->{row_b[3]}, entities {row_a[6]}->{row_b[6]}; half peaks ws {ws0:.0f}->{ws1:.0f} ({wsg:+.1f}%) "
          f"private {pr0:.0f}->{pr1:.0f} ({prg:+.1f}%), peak ws {peak:.0f} MB, vram {vrs[0] if vrs else -1}->{vr_end} MB, limit {a.max_growth}%; bytes moved (MB): {', '.join(moved) or 'none'}")
    return 0 if ok else 1


EDGE = [0, -1, 1e9, -1e9, 1e39, 1e300, 0.5, 3e7]


def fuzz(a):
    r = Rpc(a.port)
    rnd = random.Random(a.seed)
    r.call("engine.wait_ready", {"timeout_s": 600})
    # map.load churn: small maps only (each one is a relaunch and a boot)
    small = [m["dir"] for m in (r.call("map.list").get("result") or {}).get("maps", []) if (m.get("size") or 999) <= 128][:6] or ["maps/platform"]
    log = open(os.path.join(a.out, "fuzz.log"), "w")
    cap = os.path.join(a.out, "fuzz_cap.png").replace("\\", "/")
    def num():
        return rnd.choice(EDGE) if rnd.random() < 0.3 else rnd.uniform(-50, 600)
    def v3():
        if rnd.random() < 0.08:
            return rnd.choice([[1, 2], "x", None, [None, 1, 2], [1, 2, 3, 4]])
        return [num(), num(), num()]
    gens = [
        lambda: ("player.teleport", {"pos": v3(), "walk": rnd.random() < 0.6}),
        lambda: ("scene.ground", {"x": num(), "z": num()}),
        lambda: ("scene.ray", {"from": v3(), "dir": v3(), "max": num()}),
        lambda: ("play.start", {}), lambda: ("play.stop", {}), lambda: ("play.start", {}),
        lambda: ("player.state", {}), lambda: ("engine.status", {}),
        lambda: ("scene.digest", {"limit": rnd.choice([0, 5, 400, 10 ** 9, -3])}),
        lambda: ("edit.undo", {"n": rnd.choice([1, 0, 50, 10 ** 9, -1])}), lambda: ("edit.redo", {"n": rnd.choice([1, 10 ** 9])}),
        lambda: ("capture", {"path": cap, "w": rnd.choice([0, 1, 320, 99999]), "h": rnd.choice([0, 180, 99999]), "now": True,
                             "cam": rnd.choice([None, {"pos": v3(), "target": v3()}, {"pos": v3(), "yaw": num(), "pitch": num(), "fov": num()}])}),
        lambda: ("script.run", {"ops": rnd.choice(["wait 0.1", "press Escape\nwait 0.1\nrelease Escape", "garbage op 1 2", "", "view 9999", "cam 1e39 0 0"]), "timeout_s": 20}),
        lambda: ("map.list", {}), lambda: ("game.state", {}), lambda: ("game.menu", {"item": rnd.choice(["new_game", "", "nope", 5])}),
        lambda: ("no.such.method", {}), lambda: ("player.teleport", {"pos": "nan"}), lambda: ("capture.frames", {"prefix": cap[:-4], "n": rnd.choice([0, 1, 2, 9999]), "w": 64, "h": 64}),
        lambda: ("script.run", {"ops": "press Escape\nwait 0.2\nrelease Escape\nwait 0.2\npress Escape\nwait 0.1\nrelease Escape", "timeout_s": 20}),
    ]
    stick = lambda: [rnd.choice([0, 1, -1, 0.5, 1e9, -1e39]), rnd.choice([0, 1, -1, 0.3])]
    def seq():
        return [{"frames": rnd.choice([1, 10, 60, 0, 240]), "stick": stick(), "buttons": rnd.sample(["jump", "crouch", "attack", "recentre", "zoom", "fly"], rnd.randint(0, 2))} for _ in range(rnd.randint(0, 4))]
    if a.game:
        menu = ["new_game", "continue", "settings", "credits", "back", "resume", "pause", "quit_title", "nope", ""]
        gens += [lambda: ("game.menu", {"item": rnd.choice(menu)})] * 6 + [
            lambda: ("game.wait_state", {"state": rnd.choice(["title", "ingame", "playing", "paused", "nope"]), "timeout_s": rnd.choice([0.5, 3])}),
            lambda: ("player.input", {"seq": seq(), "timeout_s": 15}), lambda: ("player.input", {"seq": seq(), "release": True}),
            lambda: ("player.input", {"seq": rnd.choice([None, "x", [1, 2], [{}]])}),
        ]
        gens += [lambda: ("map.load", {"name": rnd.choice(small + ["nope", ""])})]
    gens_rare = [lambda: ("map.load", {"name": rnd.choice(small)})]
    errs, oks, t0 = {}, 0, time.time()
    relaunches = 0
    for i in range(a.calls):
        m, p = rnd.choice(gens_rare if not a.game and rnd.random() < 0.012 else gens)()
        p = {k: v for k, v in p.items() if v is not None}
        try:
            rep = r.call(m, p, timeout=120)
        except Exception as e:
            log.write(f"{i} {m} {json.dumps(p)[:200]} -> DIED {e}\n")
            print(f"FUZZ FAIL: call {i} {m} {json.dumps(p)[:160]} killed the server ({e})")
            return 2
        if "error" in rep:
            c = rep["error"].get("code")
            errs[c] = errs.get(c, 0) + 1
            if c == -32603:
                log.write(f"INTERNAL {i} {m} {json.dumps(p)[:200]} -> {json.dumps(rep)[:300]}\n")
        else:
            oks += 1
            if m == "map.load" and (rep.get("result") or {}).get("relaunch"):
                relaunches += 1
                time.sleep(1.5)  # the old server quits 5 frames on; the new one binds the port
                r = Rpc(a.port, wait=180)
                r.call("engine.wait_ready", {"timeout_s": 600})
        log.write(f"{i} {m} {json.dumps(p)[:160]} -> {json.dumps(rep)[:200]}\n")
        st = status(r)
        if not st:
            print(f"FUZZ FAIL: no status after call {i} {m}")
            return 2
    r.call("play.stop")
    r.call("engine.quit")
    print(f"FUZZ PASS: {a.calls} calls in {time.time() - t0:.0f} s, {oks} ok, errors by code {errs}, map.load relaunches {relaunches}{' (game boot)' if a.game else ''}")
    return 0


def game(a):
    r = Rpc(a.port, wait=180)
    rnd = random.Random(a.seed)
    log = open(os.path.join(a.out, "game_drive.log"), "w")
    t0 = time.time()
    def call(m, p=None, timeout=650):
        rep = r.call(m, p, timeout)
        log.write(f"{time.time() - t0:7.1f} {m} {json.dumps(p)[:120]} -> {json.dumps(rep)[:220]}\n")
        if "error" in rep:
            raise RuntimeError(f"{m}: {rep['error'].get('message')}")
        return rep.get("result") or {}
    def pstate():
        return call("player.state").get("platformer") or {}
    def mem():
        return status(r).get("mem", {})
    def ground(x, z):
        g = call("scene.ground", {"x": x, "z": z})
        return ((g.get("top") or {}).get("y") or g.get("height") or 40) + 2.5
    call("game.wait_state", {"state": "title", "timeout_s": 180})
    pid = mem()["pid"]
    m0, v0 = mem(), vram_mb(pid)
    def load():
        t = time.time()
        call("game.menu", {"item": "new_game"})
        call("game.wait_state", {"state": "ingame", "timeout_s": 180})
        return time.time() - t
    loads, falls, reload_mem, runs, bad, since = [load()], [], [], 0, [], 0
    spawn = pstate().get("pos") or [0, 0, 0]
    reload_mem.append(mem())
    cen0 = census(r, os.path.join(a.out, "census_game0.json"))
    t_play, last_reload = time.time(), time.time()
    while time.time() - t_play < a.minutes * 60:
        k = rnd.random()
        if time.time() - last_reload > 45:  # a map reload: pause > quit to title > new game
            if a.far:  # K5: leave the spawn area first, so the load re-streams it
                call("player.input", {"release": True})
                call("player.teleport", {"pos": [spawn[0] + a.far, ground(spawn[0] + a.far, spawn[2]), spawn[2]], "walk": True})
                wait_streamed(r, 30)
            call("game.menu", {"item": "pause"})
            call("game.wait_state", {"state": "paused", "timeout_s": 30})
            call("game.menu", {"item": "quit_title"})
            call("game.wait_state", {"state": "title", "timeout_s": 60})
            loads.append(load())
            reload_mem.append(mem())
            last_reload, since = time.time(), 0
        elif k < 0.25 and since < 3:  # out of the world: a life lost, then the respawn (4 lives a load)
            lives, since = pstate().get("lives"), since + 1
            call("player.input", {"release": True})  # player.input lockstep: the body ticks only on queued frames
            if a.far:  # K5: die far away, so the respawn re-streams the spawn area
                ang = rnd.uniform(0, 6.283)
                fx, fz = spawn[0] + a.far * math.cos(ang), spawn[2] + a.far * math.sin(ang)
                call("player.teleport", {"pos": [fx, ground(fx, fz), fz], "walk": True})
                wait_streamed(r, 30)
                call("player.teleport", {"pos": [fx, -25.0, fz], "walk": True})
            else:
                call("player.teleport", {"pos": [spawn[0], -25.0, spawn[2]], "walk": True})
            t, dead, back = time.time(), None, None
            while time.time() - t < 20 and back is None:
                st = pstate()
                if st.get("move") == "Dead":
                    dead = dead or time.time() - t
                elif dead is not None:
                    back = time.time() - t
                time.sleep(0.05)
            falls.append((dead, back, lives, pstate().get("lives")))
            if back is None:
                bad.append(f"fall {len(falls)}: no respawn (dead at {dead})")
        else:  # run and jump
            d = [rnd.uniform(-1, 1), rnd.uniform(-1, 1)]
            try:
                call("player.input", {"seq": [{"frames": 90, "stick": d}, {"frames": 14, "stick": d, "buttons": ["jump"]}, {"frames": 40, "stick": d},
                                              {"frames": 10, "stick": [-d[0], -d[1]], "buttons": ["jump"]}, {"frames": 30, "stick": [0, 0]}], "timeout_s": 30})
                runs += 1
            except RuntimeError as e:
                gs = r.call("game.state").get("result") or {}
                ps = r.call("player.state").get("result") or {}
                bad.append(f"run {runs + 1}: {e} (game {gs.get('state')}, player {ps.get('state')} {(ps.get('platformer') or {}).get('move')} ticks {(ps.get('platformer') or {}).get('ticks')})")
                r.call("player.input", {"release": True})
                if len(bad) > 3:
                    break
    m1, v1 = mem(), vram_mb(pid)
    gs = call("game.state")
    import contextlib
    with open(os.path.join(a.out, "game_census.txt"), "w") as f, contextlib.redirect_stdout(f):
        census_diff(cen0, census(r, os.path.join(a.out, "census_game1.json")))
    r.call("engine.quit")
    rw = [x.get("ws_mb", 0) for x in reload_mem]
    rp = [x.get("private_mb", 0) for x in reload_mem]
    g = lambda v: (v[-1] / v[0] - 1) * 100 if len(v) > 1 and v[0] else 0
    resp = [f[1] - f[0] for f in falls if f[0] is not None and f[1] is not None]
    over = (m1.get("ws_mb") or 0) > a.budget_mb or v1 > a.budget_mb
    ok = not bad and len(loads) >= 3 and not over  # reload growth: printed, not judged yet (K4: see KEEPER.md)
    print(f"GAME {'PASS' if ok else 'FAIL'}: {time.time() - t0:.0f} s, {runs} runs, {len(falls)} falls (respawn after death {statistics.mean(resp) if resp else -1:.2f} s mean, "
          f"{max(resp) if resp else -1:.2f} max, fall to death {statistics.mean([f[0] for f in falls if f[0]]) if any(f[0] for f in falls) else -1:.2f} s), {len(loads)} loads "
          f"(first {loads[0]:.2f} s, reloads {statistics.mean(loads[1:]) if len(loads) > 1 else -1:.2f} s mean, {max(loads[1:]) if len(loads) > 1 else -1:.2f} max); "
          f"ws {m0.get('ws_mb')}->{m1.get('ws_mb')} MB, private {m0.get('private_mb')}->{m1.get('private_mb')} MB, at each reload ws {rw[0]:.0f}->{rw[-1]:.0f} ({g(rw):+.1f}%) "
          f"private {rp[0]:.0f}->{rp[-1]:.0f} ({g(rp):+.1f}%), vram {v0}->{v1} MB, entities {m0.get('entities')}->{m1.get('entities')}, state {gs.get('state')}"
          f"{'; ' + '; '.join(bad) if bad else ''}{f'; over the {a.budget_mb:.0f} MB budget' if over else ''}")
    return 0 if ok else 1


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("mode", choices=["soak", "fuzz", "game"])
    ap.add_argument("--port", type=int, required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--minutes", type=float, default=15)
    ap.add_argument("--calls", type=int, default=300)
    ap.add_argument("--cap-mb", type=float, default=8192)
    ap.add_argument("--warm-s", type=float, default=120)
    ap.add_argument("--dwell", type=float, default=0.5)
    ap.add_argument("--max-growth", type=float, default=3.0)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--play", action="store_true")
    ap.add_argument("--game", action="store_true")
    ap.add_argument("--budget-mb", type=float, default=1024)
    ap.add_argument("--far", type=float, default=0)
    a = ap.parse_args()
    os.makedirs(a.out, exist_ok=True)
    try:
        sys.exit({"soak": soak, "fuzz": fuzz, "game": game}[a.mode](a))
    except RuntimeError as e:
        print(f"{a.mode.upper()} FAIL: {e}")
        try:
            Rpc(a.port, wait=5).call("engine.quit")
        except Exception:
            pass
        sys.exit(1)
    except (ConnectionError, OSError) as e:
        print(f"{a.mode.upper()} FAIL: server gone ({e})")
        sys.exit(2)


if __name__ == "__main__":
    main()
