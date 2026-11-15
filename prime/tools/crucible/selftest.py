"""Self-test for the Crucible reference-track tools.

    py -3 tools/crucible/selftest.py

Generates every synthetic form into a temporary folder, validates each one strictly
(bone drift and plant slide under 1 mm), checks that the validator rejects broken tracks,
and runs the BVH round trip (forms.py > track_to_bvh.py > bvh_to_track.py) on two forms
with the BVH deliberately written in other units, another up axis and another heading.
Prints PASS/FAIL lines and a final SELFTEST PASS or SELFTEST FAIL.
"""
import copy
import os
import shutil
import sys
import tempfile

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import track as T                      # noqa: E402
import forms                           # noqa: E402
import bvh_to_track as B               # noqa: E402
import track_to_bvh as W               # noqa: E402

ROUND_TRIPS = (("taichi_brush_knee", "cm", "z", 37.0), ("kungfu_side_kick", "inch", "y", -112.0))


def line(ok, text):
    print(("PASS  " if ok else "FAIL  ") + text)
    return ok


def main():
    all_ok = True
    tmp = tempfile.mkdtemp(prefix="crucible_selftest_")
    try:
        tracks = {}
        for name in forms.registry():
            tr, problems = forms.make(name)
            path = os.path.join(tmp, name + ".track.json")
            T.write_track(tr, path)
            back = T.read_track(path)
            tracks[name] = back
            res = T.validate(back, bone_tol=0.001)
            st = res["stats"] or {"bone_drift_mm": 999.0, "plant_slide_mm": 999.0, "fastest": {"joint": "?", "speed": 0.0}}
            ok = (res["ok"] and not problems and back == tr and st["bone_drift_mm"] < 1.0
                  and st["plant_slide_mm"] < 1.0 and "not a capture" in back["source"]["note"])
            all_ok &= line(ok, "form %-26s %4d frames, bone drift %.3f mm, plant slide %.3f mm, fastest %s %.2f m/s%s"
                           % (name, back["frames"], st["bone_drift_mm"], st["plant_slide_mm"], st["fastest"]["joint"],
                              st["fastest"]["speed"], "" if ok else "  <- " + "; ".join(problems + res["errors"])[:200]))

        # the validator must refuse broken tracks
        base = tracks["taichi_weight_shift"]
        stretched = copy.deepcopy(base)
        stretched["joints"]["knee.L"][50][1] += 0.004
        slid = copy.deepcopy(base)
        for j in ("ball.R", "ankle.R", "heel.R", "toe.R"):
            slid["joints"][j][100][0] += 0.003
        missing = copy.deepcopy(base)
        del missing["joints"]["wrist.R"]
        sunk = copy.deepcopy(base)
        for v in sunk["joints"].values():
            for p in v:
                p[1] -= 0.05
        for label, bad in (("a bone stretched 4 mm", stretched), ("a planted foot slid 3 mm", slid),
                           ("a missing joint", missing), ("a floor 50 mm too low", sunk)):
            all_ok &= line(not T.validate(bad, bone_tol=0.001)["ok"], "validator refuses a track with " + label)

        # BVH round trip
        for name, units, up, yaw in ROUND_TRIPS:
            src = tracks[name]
            bvh = os.path.join(tmp, name + ".bvh")
            W.track_to_bvh(src, bvh, units, up, yaw)
            got, say = B.convert(bvh, name=name + "_roundtrip", fps=src["fps"])
            a, b = T.joints_np(src), T.joints_np(got)
            common = [j for j in T.JOINT_ORDER if j in a and j in b]
            same_len = got["frames"] == src["frames"]
            err = max(float(np.linalg.norm(a[j] - b[j], axis=1).max()) for j in common) if same_len else 9.9
            res = T.validate(got)
            spans = lambda t: sorted((f, s["from"], s["to"], s["part"]) for f, v in t["plants"].items() for s in v)
            ok = same_len and err < 0.01 and res["ok"] and all(j in b for j in T.REQUIRED)
            all_ok &= line(ok, "BVH round trip %-20s (%s, %s-up, yaw %.0f): %d joints back within %.2f mm; %s"
                           % (name, units, up.upper(), yaw, len(common), err * 1000,
                              "plants found again exactly" if spans(got) == spans(src) else
                              "plants estimated %s vs written %s" % (spans(got), spans(src))))
            if not ok:
                print("      " + "\n      ".join(say + res["errors"])[:1500])
        # resampling: half the frame rate must give every second frame
        got, _ = B.convert(os.path.join(tmp, ROUND_TRIPS[0][0] + ".bvh"), fps=15)
        a, b = T.joints_np(tracks[ROUND_TRIPS[0][0]]), T.joints_np(got)
        err = max(float(np.linalg.norm(a[j][::2][:len(b[j])] - b[j], axis=1).max()) for j in T.REQUIRED)
        all_ok &= line(err < 0.01, "BVH resampled to 15 fps: %d frames, within %.2f mm of every second frame" % (got["frames"], err * 1000))
    finally:
        shutil.rmtree(tmp, ignore_errors=True)
    print("SELFTEST PASS" if all_ok else "SELFTEST FAIL")
    return 0 if all_ok else 1


if __name__ == "__main__":
    sys.exit(main())
