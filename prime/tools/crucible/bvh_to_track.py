"""Convert a BVH motion-capture file to a wp-track-1 track.

    py -3 tools/crucible/bvh_to_track.py FILE.bvh --out assets/crucible/reference/NAME.track.json
        [--name NAME] [--discipline taichi|kungfu|ballet|other] [--licence TEXT] [--fps 30]
        [--start S] [--end S]      seconds into the clip, or source frames with an f: --start 120f
        [--scale M_PER_UNIT] [--up y|z] [--map joint=BvhJoint ...] [--list-joints]
        [--plant-height M] [--plant-speed M_PER_S]

The data is brought into track space (metres, +Y up, floor y = 0, frame 0 facing +Z with +X on
the performer's left, pelvis over the origin) and resampled with linear interpolation.
Plants are ESTIMATED from foot height and speed; the slide inside each is reported and the
data is left exactly as captured.
"""
import argparse
import os
import re
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import track as T                      # noqa: E402

# Track joint -> BVH names to try, in order ({S} = left/right, {s} = l/r; names are compared
# lower-case with prefixes such as "mixamorig:" and punctuation removed).
SIDED = {
    "hip": ["{S}upleg", "{S}thigh", "{s}thigh", "{S}upperleg", "{s}upleg", "{S}hip", "{s}hip", "{S}femur",
            "{s}femur", "thigh{s}", "upperleg{s}", "upleg{s}", "{s}hipjoint", "{S}hipjoint"],
    "knee": ["{S}leg", "{S}shin", "{s}shin", "{S}knee", "{s}knee", "{S}lowerleg", "{S}lowleg", "{s}lowleg",
             "{S}calf", "{s}calf", "{S}tibia", "{s}tibia", "shin{s}", "calf{s}", "lowerleg{s}", "leg{s}"],
    "ankle": ["{S}foot", "{s}foot", "{S}ankle", "{s}ankle", "foot{s}", "ankle{s}"],
    "ball": ["{S}toebase", "{s}toebase", "{S}toe", "{s}toe", "{S}toes", "{s}toes", "{S}ball", "{s}ball",
             "toe{s}", "toes{s}", "ball{s}", "toebase{s}"],
    "toe": ["{S}toebaseend", "{S}toeend", "{s}toebaseend", "{s}toeend", "{S}toesend", "{s}toesend",
            "{S}toetip", "toe{s}end", "toes{s}end"],
    "heel": ["{S}heel", "{s}heel", "heel{s}"],
    "shoulder": ["{S}arm", "{S}upperarm", "{S}uparm", "{s}shldr", "{s}uparm", "{s}upperarm", "{S}humerus",
                 "{s}humerus", "upperarm{s}", "uparm{s}", "{S}shoulder", "{s}shoulder", "shoulder{s}"],
    "elbow": ["{S}forearm", "{s}forearm", "{S}elbow", "{s}elbow", "{S}lowerarm", "{S}lowarm", "{s}lowarm",
              "{S}radius", "{s}radius", "forearm{s}", "lowerarm{s}", "elbow{s}"],
    "wrist": ["{S}hand", "{s}hand", "{S}wrist", "{s}wrist", "hand{s}", "wrist{s}"],
    "knuckle": ["{S}handmiddle1", "{S}middle1", "{s}mid1", "{S}fingerbase", "middle1{s}", "middle01{s}"],
    "tip": ["{S}handmiddle4", "{S}handmiddle3end", "{S}handmiddle4end", "{S}middle3end", "{s}mid3end",
            "{S}middle4", "middle3{s}end", "middle03{s}end"],
}
CENTRE = {"neck": ["neck", "neck1", "lowerneck", "neckbase", "neck01", "cervical"],
          "head": ["head", "skull"], "head_top": ["headend", "headtop", "headtopend", "skullend"],
          "chest": [], "nose": []}
UNITS = [("metres", 1.0), ("centimetres", 0.01), ("inches", 0.0254), ("millimetres", 0.001),
         ("CMU units (inches / 0.45)", 0.0254 / 0.45)]
LEG_FRACTION = 0.491            # thigh + shank as a fraction of standing height


def norm(name):
    return re.sub(r"[^a-z0-9]", "", name.split(":")[-1].lower())


# ---------------------------------------------------------------- BVH reading
def parse_bvh(text):
    """Returns (joints, frame_time, motion).  joints: list of dicts name/parent/offset/channels/end."""
    tok = text.split()
    up = [t.upper() for t in tok]
    joints, stack, pending, i = [], [], None, 0
    if "MOTION" not in up:
        raise ValueError("no MOTION section")
    while up[i] != "MOTION":
        t = up[i]
        if t in ("ROOT", "JOINT"):
            joints.append({"name": tok[i + 1], "parent": stack[-1] if stack else -1,
                           "offset": np.zeros(3), "channels": [], "end": False})
            pending = len(joints) - 1
            i += 2
        elif t == "END" and up[i + 1] == "SITE":
            joints.append({"name": joints[stack[-1]]["name"] + "_End", "parent": stack[-1],
                           "offset": np.zeros(3), "channels": [], "end": True})
            pending = len(joints) - 1
            i += 2
        elif t == "{":
            stack.append(pending)
            i += 1
        elif t == "}":
            stack.pop()
            i += 1
        elif t == "OFFSET":
            joints[stack[-1]]["offset"] = np.array([float(x) for x in tok[i + 1:i + 4]])
            i += 4
        elif t == "CHANNELS":
            n = int(tok[i + 1])
            joints[stack[-1]]["channels"] = [c.lower() for c in tok[i + 2:i + 2 + n]]
            i += 2 + n
        else:
            i += 1
    i += 1
    frames, dt = None, None
    while frames is None or dt is None:
        if up[i].startswith("FRAMES"):
            frames = int(tok[i + 1])
            i += 2
        elif up[i] == "FRAME" and up[i + 1].startswith("TIME"):
            dt = float(tok[i + 2])
            i += 3
        else:
            i += 1
    nch = sum(len(j["channels"]) for j in joints)
    data = np.array(tok[i:], dtype=float)
    frames = min(frames, len(data) // nch)
    if frames < 1:
        raise ValueError("no motion frames")
    return joints, dt, data[:frames * nch].reshape(frames, nch)


def _axis_rot(axis, a):
    i, j = {"x": (1, 2), "y": (2, 0), "z": (0, 1)}[axis]
    R = np.zeros(a.shape + (3, 3))
    R[:, 0, 0] = R[:, 1, 1] = R[:, 2, 2] = 1.0
    c, s = np.cos(a), np.sin(a)
    R[:, i, i], R[:, j, j], R[:, i, j], R[:, j, i] = c, c, -s, s
    return R


def forward_kinematics(joints, motion):
    """World position of every joint and end site: list of (frames, 3) arrays.
    Rotation channels are applied in the order they are listed; a position channel replaces
    that axis of the joint's OFFSET (on the root and on any other joint)."""
    F = motion.shape[0]
    pos, rot, col = [], [], 0
    for j in joints:
        vals = motion[:, col:col + len(j["channels"])]
        col += len(j["channels"])
        loc = np.tile(j["offset"], (F, 1))
        R = np.tile(np.eye(3), (F, 1, 1))
        for k, c in enumerate(j["channels"]):
            if c.endswith("position"):
                loc[:, "xyz".index(c[0])] = vals[:, k]
            elif c.endswith("rotation"):
                R = R @ _axis_rot(c[0], np.radians(vals[:, k]))
        if j["parent"] < 0:
            pos.append(loc)
            rot.append(R)
        else:
            pr = rot[j["parent"]]
            pos.append(pos[j["parent"]] + np.einsum("fij,fj->fi", pr, loc))
            rot.append(pr @ R)
    return pos


# ---------------------------------------------------------------- joint mapping
def map_joints(joints, overrides):
    """Track joint -> index into joints.  Returns (mapping, head_is_midpoint, notes)."""
    index, kids, notes = {}, {}, []
    for i, j in enumerate(joints):
        index.setdefault(norm(j["name"]), i)
        kids.setdefault(j["parent"], []).append(i)
    out = {}
    for base, cands in SIDED.items():
        for side, S, s in (("L", "left", "l"), ("R", "right", "r")):
            for c in cands:
                key = c.format(S=S, s=s)
                if key in index:
                    out[base + "." + side] = index[key]
                    break
    for name, cands in CENTRE.items():
        for c in cands:
            if c in index:
                out[name] = index[c]
                break
    for side in ("L", "R"):                                  # fall back on the skeleton's shape
        if "ball." + side not in out and "ankle." + side in out and kids.get(out["ankle." + side]):
            out["ball." + side] = kids[out["ankle." + side]][0]
            notes.append("ball.%s taken from %s (first child of the ankle)" % (side, joints[out["ball." + side]]["name"]))
        if "toe." + side not in out and "ball." + side in out:
            ends = [k for k in kids.get(out["ball." + side], []) if joints[k]["end"]]
            if ends:
                out["toe." + side] = ends[0]
    head_mid = None
    if "head" in out:
        ends = [k for k in kids.get(out["head"], []) if joints[k]["end"]]
        if ends:
            head_mid = ends[0]
            out.setdefault("head_top", ends[0])
    for name, target in overrides.items():
        if name not in T.JOINT_ORDER:
            raise ValueError("--map: %r is not a track joint" % name)
        if norm(target) not in index:
            raise ValueError("--map: the BVH has no joint called %r" % target)
        out[name] = index[norm(target)]
        if name == "head":
            head_mid = None
    return out, head_mid, notes


def _span_time(text, dt, default):
    if text is None:
        return default
    return float(text[:-1]) * dt if text.lower().endswith("f") else float(text)


def estimate_plants(J, fps, height=0.035, slow=0.20, min_frames=4, drift=0.008):
    """Spans where a foot is low and slow for at least min_frames; "ball" when the heel is up,
    "heel" when only the heel is down.  Each span is trimmed at both ends to the frames in
    which the foot is within `drift` of its resting place.  Nothing in J is changed."""
    plants = {}
    for s in ("L", "R"):
        ball, ankle = J["ball." + s], J["ankle." + s]
        heel = J.get("heel." + s)
        spd = lambda p: np.linalg.norm(np.gradient(p, axis=0), axis=1) * fps
        ball_down = (ball[:, 1] < height) & (spd(ball) < slow)
        if heel is not None:
            rise, back = heel[:, 1], heel
        else:
            rise, back = ankle[:, 1] - np.percentile(ankle[:, 1], 10), ankle
        heel_down = (rise < height) & (spd(back) < slow)
        label = np.where(ball_down & heel_down, 1, np.where(ball_down, 2, np.where(heel_down & (ball[:, 1] > height + 0.015), 3, 0)))
        spans, a = [], 0
        for f in range(1, len(label) + 1):
            if f == len(label) or label[f] != label[a]:
                lo, hi = a, f - 1
                if label[a]:
                    # trim the ends where the foot is still creeping off or on to its resting place
                    part = back if label[a] == 3 else ball
                    rest = np.median(part[lo:hi + 1], axis=0)
                    far = np.linalg.norm(part - rest, axis=1) > drift
                    while lo < hi and far[lo]:
                        lo += 1
                    while hi > lo and far[hi]:
                        hi -= 1
                if label[a] and hi - lo + 1 >= min_frames:
                    spans.append({"from": int(lo), "to": int(hi), "part": ("flat", "ball", "heel")[label[a] - 1]})
                a = f
        plants["foot." + s] = spans
    return plants


# ---------------------------------------------------------------- conversion
def convert(path, name=None, discipline="other", licence="unknown", fps=30.0, start=None, end=None,
            scale=None, up=None, overrides=None, plant_height=0.035, plant_speed=0.20):
    """Returns (track, report lines)."""
    with open(path, "r", encoding="utf-8", errors="replace") as fh:
        joints, dt, motion = parse_bvh(fh.read())
    say = ["%s: %d joints and end sites, %d frames at %.2f fps" % (os.path.basename(path), len(joints), len(motion), 1.0 / dt)]
    mapping, head_mid, notes = map_joints(joints, overrides or {})
    say += notes
    need = [j for j in T.REQUIRED if j != "pelvis" and j not in mapping]
    if need:
        raise ValueError("cannot find BVH joints for: %s.  Use --map joint=BvhJoint.  The file has: %s"
                         % (", ".join(need), ", ".join(j["name"] for j in joints if not j["end"])))
    pos = forward_kinematics(joints, motion)
    J = {k: pos[i].copy() for k, i in mapping.items() if k in T.JOINT_ORDER}
    if head_mid is not None:
        J["head"] = 0.5 * (pos[mapping["head"]] + pos[head_mid])
        say.append("head = midpoint of %s and its end site" % joints[mapping["head"]]["name"])
    say.append("mapping: " + ", ".join("%s=%s" % (k, joints[i]["name"]) for k, i in sorted(mapping.items())))
    # up axis
    body = (J["head"] - 0.5 * (J["ankle.L"] + J["ankle.R"])).mean(axis=0)
    if up is None:
        up = "z" if abs(body[2]) > abs(body[1]) else "y"
        say.append("up axis guessed: %s" % up.upper())
    if up.lower() == "z":
        J = {k: np.stack([v[:, 0], v[:, 2], -v[:, 1]], axis=1) for k, v in J.items()}
    # scale
    legs = np.mean([np.linalg.norm(J["hip." + s] - J["knee." + s], axis=1).mean()
                    + np.linalg.norm(J["knee." + s] - J["ankle." + s], axis=1).mean() for s in ("L", "R")])
    tall = legs / LEG_FRACTION
    if scale is None:
        fit = [(n, k) for n, k in UNITS if 1.40 <= tall * k <= 2.10]
        if fit:
            scale = fit[0][1]
            say.append("units guessed: %s (standing height %.2f m from the leg bones)" % (fit[0][0], tall * scale))
        else:
            scale = 1.75 / tall
            say.append("units unknown (leg bones give a height of %.3f units): scaled to a 1.75 m performer" % tall)
    J = {k: v * scale for k, v in J.items()}
    # time: crop and resample (linear)
    src_t = np.arange(len(motion)) * dt
    t0 = max(0.0, _span_time(start, dt, 0.0))
    t1 = min(src_t[-1], _span_time(end, dt, src_t[-1]))
    if t1 < t0:
        raise ValueError("--end is before --start")
    fps = int(fps) if float(fps).is_integer() else float(fps)
    new_t = t0 + np.arange(int(np.floor((t1 - t0) * fps + 1e-3)) + 1) / fps
    J = {k: np.stack([np.interp(new_t, src_t, v[:, a]) for a in range(3)], axis=1) for k, v in J.items()}
    J["pelvis"] = 0.5 * (J["hip.L"] + J["hip.R"])
    # facing, origin, handedness, floor
    J, turned = T.normalise_space(J)
    toes = sum((J["ball." + s][0] - J["ankle." + s][0])[2] for s in ("L", "R"))
    if toes < 0:
        J = {k: v * np.array([1.0, 1.0, -1.0]) for k, v in J.items()}
        say.append("the toes pointed backward once left was on +X: the file is mirrored (left-handed); Z was flipped")
    feet = [k for k in J if k.split(".")[0] in ("ball", "toe", "heel")]
    lowest = np.sort(np.min([J[k][:, 1] for k in feet], axis=0))
    floor = float(np.median(lowest[:max(1, len(lowest) // 20)]))
    J = {k: v - np.array([0.0, floor, 0.0]) for k, v in J.items()}
    say.append("turned %.1f deg about the vertical; floor found %.3f m from the file's zero" % (turned, floor))
    ankle_h = float(np.percentile(np.minimum(J["ankle.L"][:, 1], J["ankle.R"][:, 1]), 10))
    plants = estimate_plants(J, fps, plant_height, plant_speed)
    name = name or os.path.splitext(os.path.basename(path))[0]
    source = {"kind": "bvh", "file": os.path.basename(path), "licence": licence,
              "note": "converted by tools/crucible/bvh_to_track.py; plants estimated from foot height and speed, data not altered"}
    tr = T.make_track(name, discipline, "Motion capture converted from %s." % os.path.basename(path), source,
                      fps, {"height": tall * scale, "leg": legs * scale + ankle_h}, J, plants, [])
    st = T.stats(tr)
    for p in st["plants"]:
        say.append("plant %s %d-%d %s: slide %.1f mm" % (p["foot"], p["from"], p["to"], p["part"], p["slide_mm"]))
    tr["source"]["note"] += "; largest slide inside a plant %.1f mm" % st["plant_slide_mm"]
    return tr, say


def main(argv=None):
    ap = argparse.ArgumentParser(description="Convert a BVH file to a wp-track-1 track.")
    ap.add_argument("bvh")
    ap.add_argument("--out")
    ap.add_argument("--name")
    ap.add_argument("--discipline", default="other", choices=T.DISCIPLINES)
    ap.add_argument("--licence", default="unknown")
    ap.add_argument("--fps", type=float, default=30.0)
    ap.add_argument("--start")
    ap.add_argument("--end")
    ap.add_argument("--scale", type=float, help="metres per BVH unit")
    ap.add_argument("--up", choices=["y", "z"])
    ap.add_argument("--map", action="append", default=[], metavar="joint=BvhJoint")
    ap.add_argument("--list-joints", action="store_true")
    ap.add_argument("--plant-height", type=float, default=0.035)
    ap.add_argument("--plant-speed", type=float, default=0.20)
    a = ap.parse_args(argv)
    if a.list_joints:
        with open(a.bvh, "r", encoding="utf-8", errors="replace") as fh:
            for j in parse_bvh(fh.read())[0]:
                print(("  (end) " if j["end"] else "") + j["name"])
        return 0
    try:
        over = dict(m.split("=", 1) for m in a.map)
        tr, say = convert(a.bvh, a.name, a.discipline, a.licence, a.fps, a.start, a.end, a.scale, a.up, over,
                          a.plant_height, a.plant_speed)
    except (OSError, ValueError) as exc:
        print("bvh_to_track: " + str(exc))
        return 2
    out = a.out or tr["name"] + ".track.json"
    if os.path.dirname(out):
        os.makedirs(os.path.dirname(out), exist_ok=True)
    fps = tr["fps"]
    tr["fps"] = int(fps) if float(fps).is_integer() else fps
    T.write_track(tr, out)
    print("\n".join(say))
    res = T.validate(T.read_track(out))
    print(T.HEADER)
    print(T._row(tr, res))
    for e in res["errors"]:
        print("    ERROR  " + e)
    for w in res["warnings"]:
        print("    warn   " + w)
    print("wrote " + out)
    return 0 if res["ok"] else 1


if __name__ == "__main__":
    sys.exit(main())
