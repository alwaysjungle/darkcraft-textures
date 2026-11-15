#!/usr/bin/env python3
"""Craft close-up sheets (craft C1; docs/AGENT_API.md "craft"). Boots the exe on maps/craft_studio with
--serve, runs craft.sheet per job at each decay (beside a crop of its target), optionally a small vignette
shot from walk height with craft.perf (fps, p99) and the VRAM, then quits. Everything goes to --out
(summary.json too); one short line per result is printed. Run it under tools/heavy.sh.
  python tools/craft_sheet.py --out D:/WorldPlanner_bench/craft1 [--jobs felt,stitch] [--decays 0,1] [--vignette]"""
import argparse, json, os, subprocess, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from keeper_drive import Rpc, vram_mb

T = "D:/WorldPlanner_bench/style/craft/"
# name: (kind, params, target png, crop [x, y, w, h] in the target's pixels)
JOBS = {
    "felt": ("felt_sheet", {}, T + "B01_ruined_felt_cathedral.png", [120, 400, 760, 760]),
    "stitch": ("seam_stitch", {}, T + "A04_patchwork_quilt.png", [560, 640, 900, 560]),
    "pompom": ("pompom_tree", {}, T + "A01_felt_cardboard.png", [60, 160, 420, 500]),
    "cloud": ("cotton_cloud", {}, T + "A01_felt_cardboard.png", [1740, 0, 660, 300]),
    "run": ("running_stitch", {}, T + "A01_felt_cardboard.png", [0, 760, 620, 260]),
    "sprig": ("sprig", {}, T + "A01_felt_cardboard.png", [560, 730, 260, 260]),
    "knight": ("doll_knight", {}, T + "A01_felt_cardboard.png", [60, 160, 420, 500]),
    "wall": ("cardboard_wall", {}, T + "B13_siege_cardboard_wall.png", [1290, 60, 740, 740]),
    "feltdbg": ("felt_sheet", {"fuzz_debug": True}, T + "B01_ruined_felt_cathedral.png", [120, 400, 760, 760]),
}
O = [14.0, 2.012, 14.0]
VIGNETTE = [
    {"kind": "felt_sheet", "params": {"w": 2.4, "h": 3.2}, "decay": 1.0, "seed": 3, "pos": [O[0] - 1.3, O[1], O[2] - 1.2], "rot": 8},
    {"kind": "felt_sheet", "params": {"w": 2.0, "h": 2.8, "seam": 0.66}, "decay": 0.6, "seed": 5, "pos": [O[0] + 1.6, O[1], O[2] - 0.7], "rot": -38},
    {"kind": "seam_stitch", "params": {"len": 0.9}, "decay": 0.4, "seed": 7, "pos": [O[0] + 0.1, O[1] + 0.03, O[2] + 0.9], "rot": [-90, 12, 0]},
]


def short(res):
    r = res.get("result") or {}
    if "error" in res:
        return "ERROR " + json.dumps(res["error"])[:300]
    lods = " ".join(f"{l.get('lod')}:{l.get('tris')}@{l.get('from_m')}m/{l.get('err_mm')}mm" for l in r.get("lods", []))
    return f"tris {r.get('tris')} [{lods}] build {r.get('build_ms')} ms cached {r.get('cached')}"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    ap.add_argument("--jobs", default="felt")
    ap.add_argument("--decays", default="0,1")
    ap.add_argument("--port", type=int, default=7791)
    ap.add_argument("--vignette", action="store_true")
    a = ap.parse_args()
    root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    os.makedirs(a.out, exist_ok=True)
    exe = os.path.join(root, "target", "release", "worldplanner.exe")
    env = dict(os.environ, WP_HIDDEN="1", BEVY_ASSET_ROOT=root)
    if a.vignette and os.environ.get("WP_NOVSYNC"):
        env.pop("WP_HIDDEN")  # an off-screen window is throttled to 60 Hz: the uncapped perf run shows it
    log = open(os.path.join(a.out, "exe.log"), "w")
    p = subprocess.Popen([exe, "--world", "maps/craft_studio", "--craft", "--serve", str(a.port)], cwd=root, env=env, stdout=log, stderr=subprocess.STDOUT)
    summary = {"sheets": [], "pieces": []}
    rc = 0
    try:
        r = Rpc(a.port, wait=300)
        r.call("engine.wait_ready", {"timeout_s": 500}, timeout=600)
        for name in [j for j in a.jobs.split(",") if j]:
            kind, params, target, crop = JOBS[name]
            for d in [float(x) for x in a.decays.split(",")]:
                path = f"{a.out}/{name}_d{int(round(d * 100)):03d}.png"
                t0 = time.time()
                piece = r.call("craft.piece", {"kind": kind, "params": params, "decay": d, "seed": 3, "pos": [O[0], -50.0, O[2]]}, timeout=900)
                r.call("craft.piece.clear", {})
                res = r.call("craft.sheet", {"kind": kind, "params": params, "decay": d, "seed": 3, "path": path, "target": target, "crop": crop}, timeout=900)
                ok = "error" not in res
                rc |= 0 if ok else 1
                print(f"SHEET {name} d{d:g}: {'ok' if ok else 'FAIL'} {time.time() - t0:.0f}s {short(piece)}" + ("" if ok else " " + json.dumps(res.get("error"))[:300]), flush=True)
                summary["sheets"].append({"name": name, "decay": d, "path": path, "piece": piece.get("result") or piece.get("error"), "sheet": res.get("result") or res.get("error")})
        if a.vignette:
            r.call("craft.piece.clear", {})
            for pc in VIGNETTE:
                res = r.call("craft.piece", pc, timeout=900)
                summary["pieces"].append(res.get("result") or res.get("error"))
                print(f"PIECE {pc['kind']} d{pc['decay']}: {short(res)}", flush=True)
            cam = {"pos": [O[0] + 0.5, O[1] + 1.6, O[2] + 4.4], "target": [O[0] - 0.2, O[1] + 1.25, O[2] - 0.9]}
            shot = r.call("capture", {"path": f"{a.out}/vignette.png", "cam": cam, "w": 1920, "h": 1080}, timeout=300)
            r.call("craft.perf", {"start": True})
            time.sleep(12)
            perf = r.call("craft.perf", {}).get("result")
            vram = vram_mb(p.pid)
            summary["vignette"] = {"shot": shot.get("result") or shot.get("error"), "perf": perf, "vram_mb": vram}
            print(f"VIGNETTE {json.dumps(perf)} vram {vram} MB", flush=True)
        try:
            r.call("engine.quit", timeout=30)
        except Exception:
            pass
    except Exception as e:
        print("DRIVER ERROR", repr(e)[:400], flush=True)
        rc = 2
    finally:
        try:
            p.wait(timeout=60)
        except Exception:
            p.kill()
        with open(os.path.join(a.out, "summary.json"), "w") as f:
            json.dump(summary, f, indent=1)
    sys.exit(rc)


if __name__ == "__main__":
    main()
