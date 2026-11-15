"""Write a track out as a BVH file: a simple skeleton with rotations.

This exists ONLY to test bvh_to_track.py (forms.py > track_to_bvh.py > bvh_to_track.py must
give the joint positions back).  It is not an exporter for animation packages: the twist
of every bone is arbitrary, and the heel, finger tip, nose and chest points are dropped.

    py -3 tools/crucible/track_to_bvh.py IN.track.json OUT.bvh [--units m|cm|inch|mm]
        [--up y|z] [--yaw DEG]     (units, up axis and yaw scramble the file on purpose)

The skeleton uses CMU-style names, mixed rotation orders, and position channels on the
root and on the Neck, so the converter's parser and forward kinematics are exercised.
"""
import argparse
import math
import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import track as T                      # noqa: E402

UNIT = {"m": 1.0, "cm": 100.0, "inch": 1.0 / 0.0254, "mm": 1000.0}


def _unit(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-12)


def _basis(d):
    """Right-handed frames whose first axis is d: (N,3) -> (N,3,3)."""
    hint = np.where(np.abs(d[:, 1:2]) < 0.9, np.array([0.0, 1.0, 0.0]), np.array([1.0, 0.0, 0.0]))
    e = _unit(hint - np.sum(hint * d, axis=1, keepdims=True) * d)
    return np.stack([d, e, np.cross(d, e)], axis=2)


def aim(rest, world):
    """Rotations that take the direction `rest` (3,) onto the directions `world` (F,3)."""
    return _basis(_unit(world)) @ np.swapaxes(_basis(_unit(np.asarray(rest, dtype=float))[None, :]), 1, 2)


def euler_from_matrix(R, order):
    """Angles (degrees) a, b, c with R = R_order[0](a) R_order[1](b) R_order[2](c)."""
    i, j, k = ["XYZ".index(c) for c in order]
    s = 1.0 if (j - i) % 3 == 1 else -1.0
    b = np.arcsin(np.clip(s * R[:, i, k], -1.0, 1.0))
    a = np.arctan2(-s * R[:, j, k], R[:, k, k])
    c = np.arctan2(-s * R[:, i, j], R[:, i, i])
    return np.degrees(np.stack([a, b, c], axis=1))


def _skeleton(J):
    """Nodes in file order: name -> dict(parent, world, rest, order, pos, end)."""
    top = J["head_top"] if "head_top" in J else J["head"] + 0.7 * (J["head"] - J["neck"])
    N = {}

    def add(name, parent, world, rest, order="ZXY", pos=False, end=False):
        N[name] = {"parent": parent, "world": world, "rest": np.asarray(rest, dtype=float), "order": order,
                   "pos": pos, "end": end, "kids": []}
        if parent:
            N[parent]["kids"].append(name)

    add("Hips", None, J["pelvis"], [0, 0, 0], "ZXY", pos=True)
    for S, s, sx in (("Left", "L", 1.0), ("Right", "R", -1.0)):
        add(S + "UpLeg", "Hips", J["hip." + s], [sx, 0, 0], "ZXY")
        add(S + "Leg", S + "UpLeg", J["knee." + s], [0, -1, 0], "ZXY")
        add(S + "Foot", S + "Leg", J["ankle." + s], [0, -1, 0], "YXZ")
        add(S + "ToeBase", S + "Foot", J["ball." + s], [0, -0.5, 0.866], "XYZ")
        toe = J.get("toe." + s)
        add(S + "ToeBase_End", S + "ToeBase", toe if toe is not None else J["ball." + s], [0, 0, 1], end=True)
    add("Neck", "Hips", J["neck"], [0, 1, 0], "YXZ", pos=True)
    add("Head", "Neck", 2.0 * J["head"] - top, [0, 1, 0], "ZXY")
    add("Head_End", "Head", top, [0, 1, 0], end=True)
    for S, s, sx in (("Left", "L", 1.0), ("Right", "R", -1.0)):
        add(S + "Shoulder", "Neck", J["neck"], [0, 0, 0], "ZXY")          # collar bone, pivots at the neck
        add(S + "Arm", S + "Shoulder", J["shoulder." + s], [sx, 0, 0], "ZXY")
        add(S + "ForeArm", S + "Arm", J["elbow." + s], [sx, 0, 0], "YXZ")
        add(S + "Hand", S + "ForeArm", J["wrist." + s], [sx, 0, 0], "XYZ")
        kn = J.get("knuckle." + s)
        add(S + "Hand_End", S + "Hand", kn if kn is not None else J["wrist." + s], [sx, 0, 0], end=True)
    return N


def track_to_bvh(track, path, units="cm", up="y", yaw_deg=0.0):
    J = T.joints_np(track)
    a = math.radians(yaw_deg)
    Ry = np.array([[math.cos(a), 0, math.sin(a)], [0, 1, 0], [-math.sin(a), 0, math.cos(a)]])
    J = {k: (v @ Ry.T + np.array([0.37, 0.0, -0.21])) * UNIT[units] for k, v in J.items()}
    if up == "z":                                        # Y-up (x, y, z) -> Z-up (x, -z, y)
        J = {k: np.stack([v[:, 0], -v[:, 2], v[:, 1]], axis=1) for k, v in J.items()}
    N = _skeleton(J)
    F = len(J["pelvis"])
    eye = np.tile(np.eye(3), (F, 1, 1))
    for name, n in N.items():                            # offsets and world rotations
        p = N[n["parent"]] if n["parent"] else None
        n["len"] = float(np.linalg.norm(n["world"] - p["world"], axis=1).mean()) if p else 0.0
        n["offset"] = _unit(n["rest"]) * n["len"] if np.any(n["rest"]) else np.zeros(3)
    for name, n in N.items():
        lead = [k for k in n["kids"] if N[k]["len"] > 1e-9 and not N[k]["pos"]]
        if lead:
            n["R"] = aim(N[lead[0]]["rest"], N[lead[0]]["world"] - n["world"])
        else:
            n["R"] = N[n["parent"]]["R"] if n["parent"] else eye
    cols, lines = [], ["HIERARCHY"]

    def emit(name, depth):
        n, pad = N[name], "  " * depth
        if n["end"]:
            lines.extend([pad + "End Site", pad + "{", pad + "  OFFSET %.6f %.6f %.6f" % tuple(n["offset"]), pad + "}"])
            return
        pr = N[n["parent"]]["R"] if n["parent"] else eye
        local = np.swapaxes(pr, 1, 2) @ n["R"]
        chans = ["%srotation" % c for c in n["order"]]
        if n["pos"]:
            lp = np.einsum("fji,fj->fi", pr, n["world"] - N[n["parent"]]["world"]) if n["parent"] else n["world"]
            n["offset"] = lp.mean(axis=0) if n["parent"] else np.zeros(3)
            cols.append(lp)
            chans = ["Xposition", "Yposition", "Zposition"] + chans
        cols.append(euler_from_matrix(local, n["order"]))
        lines.append(pad + ("ROOT " if not n["parent"] else "JOINT ") + name)
        lines.append(pad + "{")
        lines.append(pad + "  OFFSET %.6f %.6f %.6f" % tuple(n["offset"]))
        lines.append(pad + "  CHANNELS %d %s" % (len(chans), " ".join(chans)))
        for k in n["kids"]:
            emit(k, depth + 1)
        lines.append(pad + "}")

    emit("Hips", 0)
    data = np.concatenate(cols, axis=1)
    lines += ["MOTION", "Frames: %d" % F, "Frame Time: %.8f" % (1.0 / float(track["fps"]))]
    lines += [" ".join("%.6f" % x for x in row) for row in data]
    with open(path, "w", encoding="ascii", newline="\n") as fh:
        fh.write("\n".join(lines) + "\n")


def main(argv=None):
    ap = argparse.ArgumentParser(description="Write a track as a BVH file (test helper for bvh_to_track.py).")
    ap.add_argument("track")
    ap.add_argument("bvh")
    ap.add_argument("--units", default="cm", choices=sorted(UNIT))
    ap.add_argument("--up", default="y", choices=["y", "z"])
    ap.add_argument("--yaw", type=float, default=0.0)
    a = ap.parse_args(argv)
    track_to_bvh(T.read_track(a.track), a.bvh, a.units, a.up, a.yaw)
    print("wrote " + a.bvh)
    return 0


if __name__ == "__main__":
    sys.exit(main())
