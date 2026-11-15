"""wp-track-1 reference motion tracks: read, write, validate, stats.

Python 3 + numpy only.  Command line:
    py -3 tools/crucible/track.py check [--joints] [--bone-tol MM] [--plant-tol MM] FILE...

Space: metres, +Y up, floor y = 0, +Z = the way the performer faces at frame 0,
+X = the performer's LEFT, pelvis above the origin at frame 0.
"""
import json
import math
import sys

import numpy as np

FORMAT = "wp-track-1"
REQUIRED = ["pelvis", "hip.L", "hip.R", "knee.L", "knee.R", "ankle.L", "ankle.R", "ball.L", "ball.R",
            "neck", "head", "shoulder.L", "shoulder.R", "elbow.L", "elbow.R", "wrist.L", "wrist.R"]
OPTIONAL = ["toe.L", "toe.R", "heel.L", "heel.R", "knuckle.L", "knuckle.R", "tip.L", "tip.R",
            "head_top", "nose", "chest"]
JOINT_ORDER = REQUIRED + OPTIONAL
DISCIPLINES = ("taichi", "kungfu", "ballet", "other")
PARTS = ("flat", "ball", "heel", "tip")
FOOT_POINTS = ("ankle", "ball", "toe", "heel")


def _sides(pairs):
    out = []
    for a, b in pairs:
        for s in ("L", "R"):
            out.append((a.replace("#", s), b.replace("#", s)))
    return out


# Bones that must keep their length (checked against bone_tol).
RIGID = [("hip.L", "hip.R")] + _sides([
    ("hip.#", "knee.#"), ("knee.#", "ankle.#"), ("ankle.#", "ball.#"),
    ("shoulder.#", "elbow.#"), ("elbow.#", "wrist.#"),
    ("ankle.#", "heel.#"), ("heel.#", "ball.#"), ("ball.#", "toe.#"), ("wrist.#", "knuckle.#"),
]) + [("head", "head_top"), ("head", "nose")]
# Spans that may flex in a real body (spine, shoulder girdle, neck): reported, never an error.
SOFT = [("pelvis", "neck"), ("neck", "head"), ("neck", "shoulder.L"), ("neck", "shoulder.R"),
        ("shoulder.L", "shoulder.R"), ("neck", "chest")]

# Default tolerances (metres).
BONE_TOL = 0.005
PLANT_TOL = 0.001
FLOOR_TOL = 0.02


# ---------------------------------------------------------------- read / write
def read_track(path):
    with open(path, "r", encoding="utf-8") as fh:
        return json.load(fh)


def joints_np(track):
    """Joint name -> float array (frames, 3)."""
    return {k: np.asarray(v, dtype=float).reshape(-1, 3) for k, v in track["joints"].items()}


def _rounded(arr):
    return (np.round(np.asarray(arr, dtype=float), 4) + 0.0).tolist()


def make_track(name, discipline, about, source, fps, performer, joints, plants, notes):
    """Build a track dict from numpy joint arrays (rounded to 4 decimals)."""
    names = [j for j in JOINT_ORDER if j in joints] + [j for j in joints if j not in JOINT_ORDER]
    frames = len(next(iter(joints.values())))
    return {
        "format": FORMAT, "name": name, "discipline": discipline, "about": about,
        "source": source, "fps": fps, "frames": int(frames),
        "performer": {k: round(float(v), 4) for k, v in performer.items()},
        "joints": {j: _rounded(joints[j]) for j in names},
        "plants": plants,
        "notes": sorted(notes, key=lambda n: n["frame"]),
    }


def write_track(track, path):
    """Compact JSON: header keys one per line, one line per joint."""
    c = dict(separators=(",", ":"), ensure_ascii=False)
    lines = ["{"]
    for k in ("format", "name", "discipline", "about", "source", "fps", "frames", "performer"):
        lines.append('"%s":%s,' % (k, json.dumps(track[k], **c)))
    lines.append('"joints":{')
    js = list(track["joints"].items())
    for i, (k, v) in enumerate(js):
        lines.append('"%s":%s%s' % (k, json.dumps(v, **c), "," if i < len(js) - 1 else ""))
    lines.append("},")
    lines.append('"plants":%s,' % json.dumps(track.get("plants", {}), **c))
    lines.append('"notes":%s' % json.dumps(track.get("notes", []), **c))
    lines.append("}")
    with open(path, "w", encoding="utf-8", newline="\n") as fh:
        fh.write("\n".join(lines) + "\n")


# ---------------------------------------------------------------- space
def left_vector(J, frame=0):
    """Unit horizontal vector pointing to the performer's left (hip line + shoulder line)."""
    v = (J["hip.L"][frame] - J["hip.R"][frame]) + (J["shoulder.L"][frame] - J["shoulder.R"][frame])
    v = np.array([v[0], 0.0, v[2]])
    n = np.linalg.norm(v)
    return v / n if n > 1e-9 else np.array([1.0, 0.0, 0.0])


def normalise_space(J):
    """Turn about Y so frame 0 faces +Z with +X on the left; pelvis over the origin at frame 0.
    Heights are not touched.  Returns (new joints, yaw applied in degrees)."""
    lv = left_vector(J, 0)
    ang = math.atan2(lv[2], lv[0])           # rotate about +Y by `ang` takes lv to +X
    c, s = math.cos(ang), math.sin(ang)
    R = np.array([[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]])
    out = {k: v @ R.T for k, v in J.items()}
    off = np.array([out["pelvis"][0][0], 0.0, out["pelvis"][0][2]])
    return {k: v - off for k, v in out.items()}, math.degrees(ang)


# ---------------------------------------------------------------- stats
def _span_extent(p):
    """Largest distance a point strays inside a span (bounding-box diagonal), metres."""
    return float(np.linalg.norm(p.max(axis=0) - p.min(axis=0)))


def plant_parts(J, foot, part):
    """Joints that must be still for this kind of plant; None when it cannot be checked."""
    s = foot[-1]
    if part == "flat":
        return [n for n in ("ball." + s, "ankle." + s, "heel." + s) if n in J]
    if part == "ball":
        return ["ball." + s]
    if part == "heel":
        return ["heel." + s] if "heel." + s in J else None
    return ["toe." + s] if "toe." + s in J else None


def stats(track):
    """Per joint: top speed and range; per plant: slide; per bone: drift."""
    J = joints_np(track)
    fps = float(track["fps"])
    out = {"joints": {}, "bones": {}, "plants": []}
    speeds = {}
    for k, p in J.items():
        v = np.linalg.norm(np.diff(p, axis=0), axis=1) * fps if len(p) > 1 else np.zeros(1)
        speeds[k] = v
        f = int(np.argmax(v))
        ext = p.max(axis=0) - p.min(axis=0)
        out["joints"][k] = {"top_speed": float(v[f]), "top_speed_frame": f,
                            "range": [float(x) for x in ext], "min_y": float(p[:, 1].min())}
    allv = np.stack([speeds[k] for k in J])
    peak = allv.max(axis=0)
    fj = max(J, key=lambda k: out["joints"][k]["top_speed"])
    out["fastest"] = {"joint": fj, "speed": out["joints"][fj]["top_speed"],
                      "frame": out["joints"][fj]["top_speed_frame"]}
    out["stillest"] = {"frame": int(np.argmin(peak)), "speed": float(peak.min())}
    for kind, bones in (("rigid", RIGID), ("soft", SOFT)):
        for a, b in bones:
            if a in J and b in J:
                d = np.linalg.norm(J[a] - J[b], axis=1)
                out["bones"][a + "~" + b] = {"kind": kind, "mean": float(d.mean()),
                                             "drift_mm": float((d.max() - d.min()) * 1000.0)}
    rig = [v["drift_mm"] for v in out["bones"].values() if v["kind"] == "rigid"]
    out["bone_drift_mm"] = max(rig) if rig else 0.0
    feet = [k for k in J if k.split(".")[0] in FOOT_POINTS]
    out["floor_min"] = float(min(J[k][:, 1].min() for k in feet)) if feet else 0.0
    worst = 0.0
    for foot, spans in (track.get("plants") or {}).items():
        for sp in spans:
            try:
                a, b, part = int(sp["from"]), int(sp["to"]), sp["part"]
                names = plant_parts(J, foot, part)
                seg = {n: J[n][a:b + 1] for n in (names or [])}
            except (KeyError, TypeError, ValueError):
                continue
            if not seg or any(len(p) == 0 for p in seg.values()):
                out["plants"].append({"foot": foot, "from": a, "to": b, "part": part,
                                      "slide_mm": None, "height_mm": None})
                continue
            slide = max(_span_extent(p) for p in seg.values()) * 1000.0
            height = float(seg[names[0]][:, 1].mean()) * 1000.0
            worst = max(worst, slide)
            out["plants"].append({"foot": foot, "from": a, "to": b, "part": part,
                                  "slide_mm": slide, "height_mm": height})
    out["plant_slide_mm"] = worst
    return out


# ---------------------------------------------------------------- validate
def validate(track, bone_tol=BONE_TOL, plant_tol=PLANT_TOL, floor_tol=FLOOR_TOL):
    """Returns {"ok", "errors", "warnings", "stats"}.  ok is False when any error is found."""
    E, W = [], []
    res = {"ok": False, "errors": E, "warnings": W, "stats": None}
    if not isinstance(track, dict):
        E.append("not a JSON object")
        return res
    if track.get("format") != FORMAT:
        E.append("format is %r, expected %r" % (track.get("format"), FORMAT))
    for key in ("name", "about"):
        if not isinstance(track.get(key), str) or not track.get(key):
            E.append("missing text field %r" % key)
    if track.get("discipline") not in DISCIPLINES:
        E.append("discipline %r not one of %s" % (track.get("discipline"), "/".join(DISCIPLINES)))
    src = track.get("source")
    kind = src.get("kind") if isinstance(src, dict) else None
    if kind not in ("synthetic", "bvh"):
        E.append("source.kind must be 'synthetic' or 'bvh'")
    fps, frames = track.get("fps"), track.get("frames")
    if not isinstance(fps, (int, float)) or isinstance(fps, bool) or not fps > 0:
        E.append("fps must be a positive number")
    if not isinstance(frames, int) or isinstance(frames, bool) or frames < 1:
        E.append("frames must be a positive whole number")
    perf = track.get("performer")
    if not isinstance(perf, dict) or not all(
            isinstance(perf.get(k), (int, float)) and perf.get(k) > 0 for k in ("height", "leg")):
        E.append("performer.height and performer.leg must be positive numbers")
    joints = track.get("joints")
    if not isinstance(joints, dict):
        E.append("joints missing")
        return res
    for j in REQUIRED:
        if j not in joints:
            E.append("required joint %r missing" % j)
    for j in joints:
        if j not in JOINT_ORDER:
            W.append("unknown joint %r (ignored by the format)" % j)
    bad = False
    for j, v in joints.items():
        try:
            a = np.asarray(v, dtype=float)
        except (TypeError, ValueError):
            a = None
        if a is None or a.ndim != 2 or a.shape[1] != 3:
            E.append("joint %r is not a list of [x, y, z]" % j)
            bad = True
        elif isinstance(frames, int) and a.shape[0] != frames:
            E.append("joint %r has %d frames, header says %d" % (j, a.shape[0], frames))
            bad = True
        elif not np.all(np.isfinite(a)):
            E.append("joint %r has non-finite numbers" % j)
            bad = True
    if E or bad:
        return res

    J = joints_np(track)
    st = stats(track)
    res["stats"] = st
    mid = 0.5 * (J["hip.L"] + J["hip.R"])
    off = float(np.linalg.norm(J["pelvis"] - mid, axis=1).max())
    if off > 0.002:
        E.append("pelvis is not the midpoint of the hips (off by %.1f mm)" % (off * 1000))
    for k in J:
        lo = st["joints"][k]["min_y"]
        if lo < -floor_tol:
            E.append("%s goes %.1f mm under the floor" % (k, -lo * 1000))
    for name, b in st["bones"].items():
        if b["kind"] == "rigid" and b["drift_mm"] > bone_tol * 1000:
            E.append("bone %s changes length by %.2f mm (tolerance %.2f mm)"
                     % (name, b["drift_mm"], bone_tol * 1000))
    for k, s in st["joints"].items():
        if s["top_speed"] > 60.0:
            E.append("%s teleports: %.1f m/s at frame %d" % (k, s["top_speed"], s["top_speed_frame"]))
        elif s["top_speed"] > 25.0:
            W.append("%s is very fast: %.1f m/s at frame %d" % (k, s["top_speed"], s["top_speed_frame"]))

    plants = track.get("plants")
    if not isinstance(plants, dict):
        E.append("plants must be an object (it may be empty)")
        plants = {}
    for foot, spans in plants.items():
        if foot not in ("foot.L", "foot.R") or not isinstance(spans, list):
            E.append("plants key %r must be foot.L or foot.R with a list of spans" % foot)
            continue
        last = -1
        for sp in spans:
            ok = (isinstance(sp, dict) and isinstance(sp.get("from"), int) and isinstance(sp.get("to"), int)
                  and sp.get("part") in PARTS and 0 <= sp["from"] <= sp["to"] < frames)
            if not ok:
                E.append("%s: bad span %r" % (foot, sp))
                continue
            if sp["from"] <= last:
                E.append("%s: spans overlap or are out of order at frame %d" % (foot, sp["from"]))
            last = sp["to"]
    for p in st["plants"]:
        tag = "%s %d-%d (%s)" % (p["foot"], p["from"], p["to"], p["part"])
        if p["slide_mm"] is None:
            W.append("%s cannot be checked: the track has no %s joint"
                     % (tag, "heel" if p["part"] == "heel" else "toe"))
            continue
        if p["slide_mm"] > plant_tol * 1000:
            msg = "%s slides %.2f mm (limit %.2f mm)" % (tag, p["slide_mm"], plant_tol * 1000)
            (E if kind == "synthetic" else W).append(msg + ("" if kind == "synthetic" else "; capture left as recorded"))
        if abs(p["height_mm"]) > floor_tol * 1000:
            E.append("%s sits %.1f mm off the floor" % (tag, p["height_mm"]))
    if st["plants"] and st["floor_min"] > floor_tol:
        E.append("lowest foot point is %.1f mm above y = 0: the floor is not at 0" % (st["floor_min"] * 1000))

    notes = track.get("notes")
    if not isinstance(notes, list):
        E.append("notes must be a list (it may be empty)")
    else:
        for n in notes:
            if not (isinstance(n, dict) and isinstance(n.get("frame"), int) and 0 <= n["frame"] < frames
                    and isinstance(n.get("text"), str)):
                E.append("bad note %r" % (n,))
    if float(np.hypot(J["pelvis"][0][0], J["pelvis"][0][2])) > 0.01:
        W.append("pelvis does not start above the origin")
    lv = left_vector(J, 0)
    turn = math.degrees(math.atan2(lv[2], lv[0]))
    if abs(turn) > 5.0:
        W.append("frame 0 does not face +Z (hip/shoulder line is turned %.1f deg)" % turn)
    res["ok"] = not E
    return res


# ---------------------------------------------------------------- command line
def _row(track, res):
    st = res["stats"]
    if st is None:
        return "%-26s %s" % (str(track.get("name", "?"))[:26] if isinstance(track, dict) else "?", "INVALID")
    n = sum(len(v) for v in (track.get("plants") or {}).values())
    return "%-26s %5d %6.2f %3d %8.3f %8.3f %7.1f  %-10s %6.2f %7.3f  %s" % (
        track["name"][:26], track["frames"], track["frames"] / float(track["fps"]), n,
        st["bone_drift_mm"], st["plant_slide_mm"], st["floor_min"] * 1000,
        st["fastest"]["joint"], st["fastest"]["speed"], st["stillest"]["speed"],
        "OK" if res["ok"] else "INVALID")


HEADER = "%-26s %5s %6s %3s %8s %8s %7s  %-10s %6s %7s  %s" % (
    "name", "frm", "sec", "pl", "drift_mm", "slide_mm", "low_mm", "fastest", "m/s", "still", "result")


def joint_table(track):
    st = stats(track)
    rows = ["  %-11s %7s %5s  %6s %6s %6s  %6s" % ("joint", "top m/s", "at", "dx", "dy", "dz", "min_y")]
    for k in [j for j in JOINT_ORDER if j in st["joints"]]:
        s = st["joints"][k]
        rows.append("  %-11s %7.2f %5d  %6.3f %6.3f %6.3f  %6.3f" % (
            k, s["top_speed"], s["top_speed_frame"], s["range"][0], s["range"][1], s["range"][2], s["min_y"]))
    soft = ", ".join("%s %.1f" % (k, v["drift_mm"]) for k, v in st["bones"].items() if v["kind"] == "soft")
    rows.append("  soft spans, change in mm: " + soft)
    for p in st["plants"]:
        rows.append("  plant %s %d-%d %s: slide %s mm" % (
            p["foot"], p["from"], p["to"], p["part"],
            "n/a" if p["slide_mm"] is None else "%.3f" % p["slide_mm"]))
    return "\n".join(rows)


def main(argv):
    if len(argv) < 2 or argv[0] != "check":
        print(__doc__)
        return 2
    args, files, show = argv[1:], [], False
    bone_tol, plant_tol = BONE_TOL, PLANT_TOL
    i = 0
    while i < len(args):
        a = args[i]
        if a == "--joints":
            show = True
        elif a == "--bone-tol":
            i += 1
            bone_tol = float(args[i]) / 1000.0
        elif a == "--plant-tol":
            i += 1
            plant_tol = float(args[i]) / 1000.0
        else:
            files.append(a)
        i += 1
    print("tolerances: bone %.2f mm, plant %.2f mm, floor %.0f mm" % (bone_tol * 1000, plant_tol * 1000, FLOOR_TOL * 1000))
    print(HEADER)
    bad = 0
    for path in files:
        try:
            track = read_track(path)
        except (OSError, ValueError) as exc:
            print("%-26s cannot read: %s" % (path[-26:], exc))
            bad += 1
            continue
        res = validate(track, bone_tol, plant_tol)
        print(_row(track, res))
        for e in res["errors"]:
            print("    ERROR  " + e)
        for w in res["warnings"]:
            print("    warn   " + w)
        if show and res["stats"] is not None:
            print(joint_table(track))
        bad += 0 if res["ok"] else 1
    print("%d track(s), %d invalid" % (len(files), bad))
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
