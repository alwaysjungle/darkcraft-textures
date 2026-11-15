"""Platformer Controller proof (round A1): drives a running game boot of games/gym/game.json
through the agent API (player.input / player.state / capture), one GIF per move, a hero
turnaround sheet and a JSON line of numbers per move. Usage (tools/platformer_proof.sh runs it):
  python tools/platformer_proof.py <port> [out_dir] [move,move,...]"""
import json, math, os, subprocess, sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PORT = sys.argv[1] if len(sys.argv) > 1 else "52631"
OUT = sys.argv[2] if len(sys.argv) > 2 else "D:/WorldPlanner_bench/a1"
ONLY = sys.argv[3].split(",") if len(sys.argv) > 3 else None
W = os.path.join(ROOT, "target", "release", "wpctl.exe")
G = 2.0  # the gym's floor height


def rpc(m, p=None, wait=5, tmo=900):
    r = subprocess.run([W, "--port", PORT, "--wait", str(wait), m, json.dumps(p or {})], capture_output=True, text=True, timeout=tmo)
    lines = r.stdout.strip().splitlines()
    try:
        j = json.loads(lines[-1])
    except Exception:
        raise RuntimeError(f"{m}: no reply ({r.stdout[-200:]} {r.stderr[-200:]})")
    if isinstance(j, dict) and j.get("error"):
        raise RuntimeError(f"{m}: {json.dumps(j['error'])[:300]}")
    return j.get("result", j) if isinstance(j, dict) else j


def inp(frames, buttons=(), stick=(0, 0)):
    return rpc("player.input", {"frames": frames, "buttons": list(buttons), "stick": list(stick), "space": "world"})


def place(pos, face):
    """Teleports to `pos` facing `face` (world dx, dz) and settles there."""
    rpc("player.teleport", {"pos": pos})
    inp(20)
    inp(12, stick=(face[0] * 0.3, -face[1] * 0.3))
    rpc("player.teleport", {"pos": pos})
    return inp(40)


def cam(pos, target, fov=45):
    return {"pos": pos, "target": target, "fov": fov}


def cam_for(c, st, mem):
    """A fixed camera, or a side camera tracking the hero across the ground (heights fixed)."""
    if not isinstance(c, tuple):
        return c
    _, ox, oz, ycam, ytgt, fov = c
    x, z = st["pos"][0], st["pos"][2]
    sx, sz = mem.get("cx", x), mem.get("cz", z)
    sx, sz = sx + (x - sx) * 0.35, sz + (z - sz) * 0.35
    mem["cx"], mem["cz"] = sx, sz
    return cam([sx + ox, ycam, sz + oz], [sx, ytgt, sz], fov)


def record(name, c, policy, ticks, every=3):
    prefix = f"{OUT}/{name}"
    st = rpc("player.state")["platformer"]
    t0 = st["ticks"]
    mem, moves, events, cm = {}, [], [], {}
    p0 = st["pos"]
    top, far = p0[1], 0.0
    for i in range(ticks // every):
        b, s = policy(i * every, st, mem)
        st = inp(every, b, s)
        top = max(top, st["pos"][1])
        far = max(far, math.hypot(st["pos"][0] - p0[0], st["pos"][2] - p0[2]))
        if not moves or moves[-1] != st["move"]:
            moves.append(st["move"])
        for e in st["events"]:
            if e not in events and int(e.split("@")[1]) > t0:
                events.append(e)
        shot = {"path": f"{prefix}_{i:03d}.png", "w": 640, "h": 360}
        if c:
            shot["cam"] = cam_for(c, st, cm)
        rpc("capture", shot)
    subprocess.run(["bash", os.path.join(ROOT, "tools", "gif.sh"), prefix, str(60 // every), "480"], check=False)
    row = {"move": name, "rise_m": round(top - p0[1], 2), "travel_m": round(far, 2), "end": st["pos"], "health": st["health"], "states": moves, "events": [e.split("@")[0] for e in events if "footstep" not in e][-12:], "footsteps": sum("footstep" in e for e in events), "ticks": st["ticks"] - t0}
    print(json.dumps(row), flush=True)
    return row


def stick_of(st):
    f = math.radians(st["facing_deg"])
    return (-math.sin(f), math.cos(f))


def p_run(t, st, m):
    return (), ((1, 0) if t < 48 else (-1, 0))


def p_triple(t, st, m):
    if t < 21:
        return (), (1, 0)
    g, vy, y = st["grounded"], st["vel"][1], st["pos"][1]
    if st["jump_n"] == 3:
        m["third"] = True
    if m.get("third") and g:
        m["done"] = True
    if m.get("done"):
        return (), (1, 0)
    # a player's thumb: press on the ground, hold while rising, let go at the top, press again
    # (buffered) on the way down and keep holding through the landing into the next jump
    if g:
        want = not m.get("held")
    elif vy > 0:
        want = m.get("held", False)
    else:
        want = y < G + 0.9
    m["held"] = want
    return (("jump",) if want else ()), (1, 0)


def p_long(t, st, m):
    if m.get("j"):
        return (), (0, -0.4)
    if st["pos"][2] > 10.4 and st["grounded"]:
        m["j"] = 1
        return ("crouch", "jump"), (0, -1)
    return (), (0, -1)


def p_back(t, st, m):
    if t < 9:
        return (), (0, 0)
    if t < 15:
        return ("crouch",), (0, 0)
    if t < 33:
        return ("crouch", "jump"), (0, 0)
    return (), (0, 0)


def p_wall(t, st, m):
    s = stick_of(st)
    if t < 6:
        return (), s
    sp = math.hypot(st["vel"][0], st["vel"][2])
    last = m.get("last", -99)
    if st["grounded"] and not m.get("j"):
        m["j"], m["last"] = 1, t
        return ("jump",), s
    if not st["grounded"] and sp < 0.8 and t - last > 9 and st["vel"][1] < 8:
        m["last"] = t
        return ("jump",), s
    return (("jump",) if t - last < 9 else ()), s


def p_pound(t, st, m):
    if t < 6:
        return (), (0, 0)
    if t < 21:
        return ("jump",), (0, 0)
    if t < 24:
        return (), (0, 0)
    if t < 27:
        return ("crouch",), (0, 0)
    return (), (0, 0)


def p_ledge(t, st, m):
    if st["move"] == "LedgeHang":
        m.setdefault("hang", t)
        return (), ((0, 0) if t - m["hang"] < 27 else (0, 1))
    if "hang" in m:
        return (), (0, 0)
    if t < 9:
        return (), (0, 1)
    if t < 30:
        return ("jump",), (0, 1)
    return (), (0, 1)


def p_slide(t, st, m):
    if st["move"] == "Slide":
        m["slid"] = True
    if not m.get("slid"):
        return (), (0, -0.6)
    if st["move"] == "Slide" and st["pos"][2] > 31.6 and not m.get("j"):
        m["j"] = 1
        return ("jump",), (0, 0)
    return (), (0, 0)


def p_follow(t, st, m):
    if t < 45:
        return (), (0, 1)
    if t < 90:
        return (), (1, 0.4)
    return (("jump",) if t < 102 else ()), (1, 0)


MOVES = [
    ("run_skid", (8.0, G, 56.0), (1, 0), ("track", 0.0, 6.0, 3.3, 2.65, 42), p_run, 96),
    ("triple_jump", (5.0, G, 56.0), (1, 0), ("track", 0.0, 7.2, 4.0, 3.5, 46), p_triple, 156),
    ("long_jump", (47.0, 6.0, 7.5), (0, 1), ("track", 7.0, 0.0, 7.6, 6.7, 46), p_long, 78),
    ("backflip", (32.0, G, 47.0), (0, -1), ("track", 6.0, 0.0, 3.5, 3.3, 46), p_back, 84),
    ("wall_kick", (10.5, G, 26.0), (1, 0), cam([10.5, 6.5, 37.5], [10.5, 6.2, 24.0], 50), p_wall, 132),
    ("ground_pound", (32.0, G, 47.0), (1, 0), ("track", 5.5, 0.0, 3.3, 3.0, 46), p_pound, 84),
    ("ledge_grab", (28.0, G, 37.0), (0, -1), cam([34.5, 3.9, 34.8], [28.0, 3.3, 34.8], 46), p_ledge, 108),
    ("slope_slide", (43.0, 8.0, 27.2), (0, 1), cam([51.5, 6.6, 31.5], [43.0, 4.8, 31.5], 50), p_slide, 90),
]


def main():
    os.makedirs(OUT, exist_ok=True)
    print(json.dumps(rpc("game.wait_state", {"state": "title", "timeout_s": 600}, wait=180)), flush=True)
    rpc("game.menu", {"item": "new_game"})
    print(json.dumps(rpc("game.wait_state", {"state": "ingame", "timeout_s": 600}, wait=30))[:300], flush=True)
    rows = []
    for name, pos, face, c, pol, ticks in MOVES:
        if ONLY and name not in ONLY:
            continue
        try:
            place(list(pos), face)
            rows.append(record(name, c, pol, ticks))
        except Exception as e:
            print(json.dumps({"move": name, "error": str(e)[:400]}), flush=True)
    if not ONLY or "follow_cam" in ONLY:
        try:
            rpc("script.run", {"ops": "camoff"})
            place([32.0, G, 54.0], (0, -1))
            inp(30)
            rows.append(record("follow_cam", None, p_follow, 120))
        except Exception as e:
            print(json.dumps({"move": "follow_cam", "error": str(e)[:400]}), flush=True)
    if not ONLY or "turnaround" in ONLY:
        try:
            place([32.0, G, 54.0], (0, -1))
            inp(60)
            c, r = [32.0, 2.56, 54.0], 2.6
            shots = []
            for nm, a in (("front", 0), ("three_quarter", -40), ("back", 180), ("back_three_quarter", 140)):
                a = math.radians(a)
                shots.append({"name": nm, "cam": cam([c[0] + r * math.sin(a), 2.62, c[2] - r * math.cos(a)], c, 34)})
            sheet = f"{OUT}/hero_turnaround_ingame.png"
            print(json.dumps(rpc("capture.sheet", {"path": sheet, "cols": 4, "cell_w": 300, "w": 480, "h": 640, "shots": shots}))[:300], flush=True)
            tgt = os.path.join(ROOT, "docs", "targets", "course1", "craft", "hero_small.jpg")
            subprocess.run(["ffmpeg", "-loglevel", "error", "-y", "-i", sheet, "-i", tgt, "-filter_complex", "[1]scale=1200:-2[b];[0][b]vstack", f"{OUT}/hero_turnaround_vs_target.png"], check=False)
        except Exception as e:
            print(json.dumps({"move": "turnaround", "error": str(e)[:400]}), flush=True)
    print("PROOF DONE", len(rows), flush=True)


main()
