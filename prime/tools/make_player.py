"""Build WorldPlanner's original, self-contained skeletal locomotion fixture.

No external assets or packages. Rebuilding produces byte-identical glTF 2.0.
The rigid armor panels are skinned to 16 joints; motion remains in-place so the
controller owns world movement. Production characters use the same loader.
"""
import json
import math
import struct
from pathlib import Path


def build():
    blob = bytearray()
    views, accessors = [], []

    def accessor(values, kind, component=5126, bounds=False):
        while len(blob) % 4:
            blob.append(0)
        flat = [x for row in values for x in row] if kind != "SCALAR" else values
        fmt = {5126: "f", 5123: "H", 5125: "I"}[component]
        raw = struct.pack("<" + fmt * len(flat), *flat)
        view = len(views)
        views.append(dict(buffer=0, byteOffset=len(blob), byteLength=len(raw)))
        blob.extend(raw)
        a = dict(bufferView=view, componentType=component, count=len(values), type=kind)
        if bounds:
            cols = [values] if kind == "SCALAR" else list(zip(*values))
            a.update(min=[min(c) for c in cols], max=[max(c) for c in cols])
        accessors.append(a)
        return len(accessors) - 1

    # Parent, local bind translation. Mesh vertices are in the global bind pose.
    bones = [
        ("Hips", -1, (0, .94, 0)),
        ("Spine", 0, (0, .19, 0)),
        ("Chest", 1, (0, .20, 0)),
        ("Head", 2, (0, .29, 0)),
        ("LeftUpperArm", 2, (.25, .10, 0)),
        ("LeftForearm", 4, (.03, -.28, 0)),
        ("LeftHand", 5, (0, -.25, 0)),
        ("RightUpperArm", 2, (-.25, .10, 0)),
        ("RightForearm", 7, (-.03, -.28, 0)),
        ("RightHand", 8, (0, -.25, 0)),
        ("LeftThigh", 0, (.12, -.04, 0)),
        ("LeftShin", 10, (0, -.43, 0)),
        ("LeftFoot", 11, (0, -.40, 0)),
        ("RightThigh", 0, (-.12, -.04, 0)),
        ("RightShin", 13, (0, -.43, 0)),
        ("RightFoot", 14, (0, -.40, 0)),
    ]
    world = []
    for _, parent, p in bones:
        world.append(tuple(p[i] + (world[parent][i] if parent >= 0 else 0) for i in range(3)))
    # One primitive per material keeps the fixture small and easy to inspect.
    groups = [dict(p=[], n=[], j=[], w=[], i=[]) for _ in range(4)]

    def panel(bone, center, size, material, taper=1.0):
        # Beveled octagonal sections read as armor rather than a stack of cubes.
        g = groups[material]
        cx, cy, cz = [world[bone][i] + center[i] for i in range(3)]
        sx, sy, sz = size
        ring = [(-.7, -1), (.7, -1), (1, -.7), (1, .7), (.7, 1), (-.7, 1), (-1, .7), (-1, -.7)]
        ring.reverse()
        low = [(cx + x * sx / 2 * taper, cy - sy / 2, cz + z * sz / 2 * taper) for x, z in ring]
        high = [(cx + x * sx / 2, cy + sy / 2, cz + z * sz / 2) for x, z in ring]

        def face(points):
            a, b, c = points[:3]
            u, v = [b[i] - a[i] for i in range(3)], [c[i] - a[i] for i in range(3)]
            n = (u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0])
            length = math.sqrt(sum(k * k for k in n))
            n = tuple(k / length for k in n)
            start = len(g["p"])
            for p in points:
                g["p"].append(p)
                g["n"].append(n)
                g["j"].append((bone, 0, 0, 0))
                g["w"].append((1., 0., 0., 0.))
            for k in range(1, len(points) - 1):
                g["i"].extend((start, start + k, start + k + 1))

        face(list(reversed(low)))
        face(high)
        for k in range(8):
            m = (k + 1) % 8
            face([low[k], low[m], high[m], high[k]])

    panel(0, (0, .01, 0), (.32, .20, .23), 1)
    panel(1, (0, .03, 0), (.30, .22, .22), 2, .85)
    panel(2, (0, .015, 0), (.43, .31, .27), 0, .77)
    panel(2, (0, .07, -.143), (.12, .15, .018), 3)
    panel(3, (0, .03, 0), (.23, .27, .24), 0, .88)
    panel(3, (0, .055, -.125), (.19, .034, .018), 1)
    for upper, lower, hand, sign in [(4, 5, 6, 1), (7, 8, 9, -1)]:
        panel(upper, (sign * .01, -.02, 0), (.22, .16, .27), 0)
        panel(upper, (0, -.17, 0), (.13, .22, .15), 2, .85)
        panel(lower, (0, -.10, 0), (.15, .22, .18), 0, .70)
        panel(hand, (0, -.035, -.02), (.12, .12, .14), 1)
    for thigh, shin, foot in [(10, 11, 12), (13, 14, 15)]:
        panel(thigh, (0, -.19, 0), (.20, .35, .22), 2, .80)
        panel(shin, (0, -.025, -.035), (.19, .13, .23), 0)
        panel(shin, (0, -.22, 0), (.17, .34, .19), 0, .72)
        panel(foot, (0, -.025, -.055), (.18, .09, .32), 1)
    primitives = []
    for material, g in enumerate(groups):
        primitives.append(dict(attributes={"POSITION": accessor(g["p"], "VEC3", bounds=True),
            "NORMAL": accessor(g["n"], "VEC3"), "JOINTS_0": accessor(g["j"], "VEC4", 5123),
            "WEIGHTS_0": accessor(g["w"], "VEC4")}, indices=accessor(g["i"], "SCALAR", 5125), material=material))
    nodes = [dict(name="Character", children=[1, 2]), dict(name="Armor", mesh=0, skin=0)]
    for i, (name, parent, p) in enumerate(bones):
        node = dict(name=name, translation=p)
        children = [j + 2 for j, (_, par, _) in enumerate(bones) if par == i]
        if children:
            node["children"] = children
        nodes.append(node)
    inverse = []
    for x, y, z in world:
        inverse.append((1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., -x, -y, -z, 1.))
    skins = [dict(name="Humanoid", joints=list(range(2, 18)), skeleton=2, inverseBindMatrices=accessor(inverse, "MAT4"))]

    def pose(name, phase):
        s, c = math.sin(phase * math.tau), math.cos(phase * math.tau)
        r = [[0., 0., 0.] for _ in bones]
        lift = 0.
        if name in ("Walk", "Run"):
            running = name == "Run"
            swing = .80 if running else .48
            r[10][0], r[13][0] = swing * s, -swing * s
            r[11][0], r[14][0] = -.12 - max(0., -s) * .95, -.12 - max(0., s) * .95
            r[4][0], r[7][0] = -.7 * swing * s, .7 * swing * s
            r[5][0] = r[8][0] = -.85 if running else -.22
            r[2][0] = -.12 if running else -.025
            r[2][1] = s * .05
            lift = .018 * (1. - math.cos(phase * math.tau * 2))
        elif name == "Idle":
            r[2][0], r[3][1] = .014 * s, .025 * s
            r[4][2], r[7][2] = .04, -.04
            lift = .004 * (1. - c)
        elif name in ("Jump", "Fall", "Land"):
            k = math.sin(phase * math.pi) if name != "Fall" else 1.
            crouch = (.55 if name == "Land" else .35) * k
            r[10][0] = r[13][0] = crouch
            r[11][0] = r[14][0] = -crouch * 1.7
            r[4][2], r[7][2] = .24 * k, -.24 * k
            r[5][0] = r[8][0] = -.45 * k
            r[2][0] = -.12 * k
            lift = -.10 * k if name == "Land" else .015 * k
        elif name == "Swim":
            r[1][0] = -.35
            r[4][0], r[7][0] = 1.5 + .7 * s, 1.5 - .7 * s
            r[5][0] = r[8][0] = -.5
            r[10][0], r[13][0] = .25 * s, -.25 * s
            r[11][0], r[14][0] = -.2 - .15 * c, -.2 + .15 * c
        elif name == "Fly":
            r[4][2], r[7][2] = .3, -.3
            r[10][0], r[13][0] = .15, -.1
            r[11][0] = -.25
        return r, lift

    def quat(x, y, z):
        # XYZ Euler rotations; normalized to keep importer/animation blending sound.
        a, b, c = x / 2, y / 2, z / 2
        ca, sa, cb, sb, cc, sc = math.cos(a), math.sin(a), math.cos(b), math.sin(b), math.cos(c), math.sin(c)
        return (sa * cb * cc + ca * sb * sc, ca * sb * cc - sa * cb * sc,
                ca * cb * sc + sa * sb * cc, ca * cb * cc - sa * sb * sc)

    animations = []
    for name, duration in [("Idle", 3.), ("Walk", .62), ("Run", .48), ("Jump", .3), ("Fall", .6), ("Land", .18), ("Swim", 1.), ("Fly", 1.)]:
        count = 33
        samples = [pose(name, i / (count - 1)) for i in range(count)]
        times = accessor([duration * i / (count - 1) for i in range(count)], "SCALAR", bounds=True)
        samplers, channels = [], []
        for joint in range(len(bones)):
            samplers.append(dict(input=times, output=accessor([quat(*p[0][joint]) for p in samples], "VEC4"), interpolation="LINEAR"))
            channels.append(dict(sampler=len(samplers) - 1, target=dict(node=joint + 2, path="rotation")))
        samplers.append(dict(input=times, output=accessor([(0., .94 + p[1], 0.) for p in samples], "VEC3"), interpolation="LINEAR"))
        channels.append(dict(sampler=len(samplers) - 1, target=dict(node=2, path="translation")))
        animations.append(dict(name=name, samplers=samplers, channels=channels))
    materials = []
    for name, color, metallic, rough in [("Steel", [.31, .37, .43, 1], .75, .45), ("Leather", [.055, .045, .035, 1], 0, .85), ("Indigo", [.055, .10, .18, 1], 0, .9), ("Brass", [.65, .37, .10, 1], .8, .4)]:
        materials.append(dict(name=name, pbrMetallicRoughness=dict(baseColorFactor=color, metallicFactor=metallic, roughnessFactor=rough)))
    doc = dict(asset=dict(version="2.0", generator="WorldPlanner original locomotion fixture"),
        scene=0, scenes=[dict(name="Player", nodes=[0])], nodes=nodes, meshes=[dict(name="Mannequin", primitives=primitives)],
        skins=skins, animations=animations, materials=materials, buffers=[dict(byteLength=len(blob))], bufferViews=views, accessors=accessors)
    encoded = json.dumps(doc, separators=(",", ":")).encode()
    encoded += b" " * (-len(encoded) % 4)
    blob += b"\0" * (-len(blob) % 4)
    return struct.pack("<III", 0x46546C67, 2, 28 + len(encoded) + len(blob)) + struct.pack("<II", len(encoded), 0x4E4F534A) + encoded + struct.pack("<II", len(blob), 0x004E4942) + blob


if __name__ == "__main__":
    destination = Path(__file__).resolve().parents[1] / "assets/characters/mannequin.glb"
    destination.parent.mkdir(parents=True, exist_ok=True)
    destination.write_bytes(build())
    print(f"Wrote {destination} ({destination.stat().st_size} bytes)")
