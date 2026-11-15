"""Checks World Planner map.glb exports (src/export.rs) against the glTF 2.0 essentials:
GLB header and chunk lengths, bufferView / accessor ranges, POSITION min/max, UNSIGNED_INT
indices in range, referenced textures on disk. Prints mesh / material counts.

usage: python -I tools/glb_check.py <map.glb> [...]
"""
import json
import os
import struct
import sys

CSIZE = {5120: 1, 5121: 1, 5122: 2, 5123: 2, 5125: 4, 5126: 4}
NCOMP = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}


def check(path):
    b = open(path, "rb").read()
    magic, ver, total = struct.unpack_from("<III", b, 0)
    assert magic == 0x46546C67 and ver == 2 and total == len(b), ("header", hex(magic), ver, total, len(b))
    jl, jt = struct.unpack_from("<II", b, 12)
    assert jt == 0x4E4F534A and jl % 4 == 0, "JSON chunk"
    j = json.loads(b[20:20 + jl])
    bo = 20 + jl
    bl, bt = struct.unpack_from("<II", b, bo)
    assert bt == 0x004E4942 and bo + 8 + bl == len(b), "BIN chunk"
    assert j["asset"]["version"] == "2.0"
    blen = j["buffers"][0]["byteLength"]
    assert blen <= bl < blen + 4, "buffer length"
    views, accs = j["bufferViews"], j["accessors"]
    for v in views:
        assert v.get("byteOffset", 0) % 4 == 0 and v.get("byteOffset", 0) + v["byteLength"] <= blen, "bufferView range"
    for a in accs:
        v = views[a["bufferView"]]
        need = a.get("byteOffset", 0) + a["count"] * CSIZE[a["componentType"]] * NCOMP[a["type"]]
        assert need <= v["byteLength"], "accessor range"
    tris = verts = prims = 0
    for m in j["meshes"]:
        for p in m["primitives"]:
            pa = accs[p["attributes"]["POSITION"]]
            assert pa["componentType"] == 5126 and pa["type"] == "VEC3" and len(pa["min"]) == 3 and len(pa["max"]) == 3, "POSITION"
            n = pa["count"]
            for k in ("NORMAL", "TEXCOORD_0", "COLOR_0"):
                assert accs[p["attributes"][k]]["count"] == n, k
            v = views[pa["bufferView"]]
            pos = struct.unpack_from("<%df" % (n * 3), b, bo + 8 + v.get("byteOffset", 0) + pa.get("byteOffset", 0))
            for ax in range(3):
                col = pos[ax::3]
                lo, hi = struct.unpack("<2f", struct.pack("<2f", pa["min"][ax], pa["max"][ax]))
                assert lo == min(col) and hi == max(col), ("POSITION min/max", ax)
            ia = accs[p["indices"]]
            assert ia["componentType"] == 5125 and ia["type"] == "SCALAR" and ia["count"] % 3 == 0, "indices"
            v = views[ia["bufferView"]]
            idx = struct.unpack_from("<%dI" % ia["count"], b, bo + 8 + v.get("byteOffset", 0) + ia.get("byteOffset", 0))
            assert max(idx) < n, "index out of range"
            assert p["material"] < len(j["materials"])
            tris += ia["count"] // 3
            verts += n
            prims += 1
    d = os.path.dirname(os.path.abspath(path))
    images = j.get("images", [])
    missing = [im["uri"] for im in images if not os.path.exists(os.path.join(d, im["uri"]))]
    groups = {}
    for m in j["meshes"]:
        g = m["name"].split("_")[0]
        groups[g] = groups.get(g, 0) + 1
    glow = sum(1 for m in j["materials"] if "emissiveFactor" in m)
    print("%s: OK  %.1f MB  meshes %d %s  primitives %d  materials %d (%d emissive)  images %d (missing %d)  tris %d  verts %d  nodes %d"
          % (path, len(b) / 1e6, len(j["meshes"]), groups, prims, len(j["materials"]), glow, len(images), len(missing), tris, verts, len(j["nodes"])))


for p in sys.argv[1:]:
    check(p)
