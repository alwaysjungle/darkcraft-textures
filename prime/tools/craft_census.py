#!/usr/bin/env python3
"""Craft GPU census of a map (craft C1d; docs/AGENT_API.md "craft.census"). Boots the exe on --map with
--serve, waits until the craft pieces settle (craft.census stops changing), then prints the asset counts,
the craft plans' image and mesh MB by kind and the process's dedicated GPU memory, and quits.
WP_CRAFT_SHARE passes through (0: every instance its own bake upload, the C1c behaviour). Run it under
tools/heavy.sh; use a copy of someone else's map (the boot may write its save files).
  python tools/craft_census.py --map D:/WorldPlanner_bench/craft1/b13a/maps/craft_B13 --tag after"""
import argparse, json, os, subprocess, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from keeper_drive import Rpc, vram_mb


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--map", required=True)
    ap.add_argument("--tag", default="run")
    ap.add_argument("--port", type=int, default=7793)
    ap.add_argument("--out", default="D:/WorldPlanner_bench/craft1")
    ap.add_argument("--settle", type=float, default=2400)
    a = ap.parse_args()
    root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    exe = os.path.join(root, "target", "release", "worldplanner.exe")
    env = dict(os.environ, WP_MEDIUM="craft", WP_NO_DEMO="1", BEVY_ASSET_ROOT=root)
    log = open(os.path.join(a.out, f"census_{a.tag}.log"), "w")
    p = subprocess.Popen([exe, "--world", a.map, "--craft", "--serve", str(a.port)], cwd=root, env=env, stdout=log, stderr=subprocess.STDOUT)
    out = {"tag": a.tag, "share": os.environ.get("WP_CRAFT_SHARE", "1")}
    t0 = time.time()
    try:
        r = Rpc(a.port, wait=300)
        r.call("engine.wait_ready", {"timeout_s": 900}, timeout=1000)
        last, same = None, 0
        while time.time() - t0 < a.settle:
            c = r.call("craft.census", {}, timeout=1500).get("result", {})
            n = sum(k.get("pieces", 0) for k in c.get("kinds", {}).values())
            key = (n, c.get("builds"), c.get("assets", {}).get("images"))
            same = same + 1 if key == last and n > 0 else 0
            last = key
            if same >= 3:
                break
            time.sleep(5)
        st = r.call("engine.status", {}).get("result", {})
        out["census"] = r.call("craft.census", {}).get("result")
        out["mem"] = st.get("mem")
        out["vram_mb"] = vram_mb(p.pid)
        r.call("engine.quit", {})
    except Exception as e:
        out["error"] = repr(e)
    finally:
        out["secs"] = round(time.time() - t0)
        try:
            p.wait(timeout=90)
        except Exception:
            p.kill()
    json.dump(out, open(os.path.join(a.out, f"census_{a.tag}.json"), "w"), indent=1)
    c = out.get("census") or {}
    mem = out.get("mem") or {}
    print(f"CENSUS {a.tag} share={out['share']} vram {out.get('vram_mb')} MB | images {c.get('assets', {}).get('images')} meshes {c.get('assets', {}).get('meshes')} "
          f"| plans {c.get('plans')} builds {c.get('builds')} hits {c.get('hits')} level meshes {c.get('level_meshes')} | craft img {c.get('craft_img_mb')} MB mesh {c.get('craft_mesh_mb')} MB "
          f"| private {mem.get('private_mb')} MB | {out['secs']} s {out.get('error', '')}", flush=True)
    for k, v in (c.get("kinds") or {}).items():
        print(f"   {k}: {json.dumps(v)}", flush=True)
    return 0 if "error" not in out else 1


if __name__ == "__main__":
    sys.exit(main())
