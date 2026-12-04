#!/usr/bin/env python3
"""Road step 9 (as step 8 made it): the leak test's rays from the same points in the kit before and after this step.

The leak test (plate01_kit_leaks.py) casts its rays from the walkable points of the kit it is run on: every point of a 1.5 m grid
inside the room outline whose ground (the first surface below 5.5 m) is under 0.7 m. Step 6 lowered P01-N's rock, so the ground on
its lip dropped under 0.7 m at a few grid points, and the after run cast from more points than the before run; step 7 lowered P01-S; step 8 lowered P01-W;
step 9 lowers P01-NE. This script casts the
leak test's rays exactly as it does (the same kit GLBs, the dressing left out; level rays at 1, 2.5 and 4.5 m over the ground every
2 degrees; upward rays from 1.6 m at 25, 45, 65 and 85 degrees every 5 degrees, those that leave through the sky hole not counted;
80 m of range; where each ray leaves the room outline) and counts the rays that hit nothing:
  - from the before kit's points, in the before kit (it must give the before run's counts) and in the after kit (the same points);
  - from the after kit's points, in the after kit (it must give the after run's counts);
  - from the points the after kit has and the before kit does not: their rays out, and where they leave the outline.

    python3 leaks_same_origins.py KIT_BEFORE KIT_AFTER OUT.json
"""
import glob, json, math, os, sys
import numpy as np, cv2
import bpy
from mathutils import Vector
from mathutils.bvhtree import BVHTree
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown'))
argv = sys.argv; sys.argv = sys.argv[:1]
try: import plate01_map_pieces as MP   # it reads sys.argv when imported
finally: sys.argv = argv
POLY = (np.array(MP.O) * 100).astype(np.float32)
inside = lambda x, y: cv2.pointPolygonTest(POLY, (float(x * 100), float(y * 100)), False) >= 0


def load(kit_dir):
    bpy.ops.wm.read_factory_settings(use_empty=True); VV, PP = [], []
    for p in sorted(glob.glob(os.path.join(kit_dir, 'P01-*.glb'))):
        if 'DRESSING' in p: continue
        before = set(bpy.data.objects); bpy.ops.import_scene.gltf(filepath=p)
        for o in [o for o in bpy.data.objects if o not in before and o.type == 'MESH']:
            M = np.array(o.matrix_world); n = len(o.data.vertices); V = np.zeros(n * 3, np.float32); o.data.vertices.foreach_get('co', V)
            V = V.reshape(-1, 3) @ M[:3, :3].T + M[:3, 3]; off = sum(len(v) for v in VV); VV.append(V); PP += [[off + i for i in pg.vertices] for pg in o.data.polygons]
    hole = json.load(open(os.path.join(kit_dir, 'kit.json'))).get('sky_hole') or {'x': 11.88, 'y': 11.42, 'r': 1.96, 'top': 11.0}
    return BVHTree.FromPolygons([tuple(v) for v in np.vstack(VV)], PP), hole


def origins_of(ALL):
    out = []
    for x in np.arange(3.0, 21.01, 1.5):
        for y in np.arange(3.0, 22.01, 1.5):
            hit = ALL.ray_cast(Vector((x, y, 5.5)), Vector((0, 0, -1)), 20.0); g = hit[0].z if hit[0] is not None else None
            if g is not None and g < 0.7 and inside(x, y): out.append((round(float(x), 2), round(float(y), 2), float(g)))
    return out


def cast(ALL, hole, origins):
    level, up = [], []
    for (x, y, g) in origins:
        for h in (1.0, 2.5, 4.5):
            o = Vector((x, y, g + h))
            for a in range(0, 360, 2):
                d = Vector((math.cos(math.radians(a)), math.sin(math.radians(a)), 0.0))
                if ALL.ray_cast(o, d, 80.0)[0] is None:
                    t = 0.0
                    while t < 40 and inside(o.x + d.x * t, o.y + d.y * t): t += 0.05
                    level.append({'from': [x, y, round(o.z, 2)], 'leaves_at': [round(o.x + d.x * t, 2), round(o.y + d.y * t, 2)]})
        o = Vector((x, y, g + 1.6))
        for el in (25, 45, 65, 85):
            for a in range(0, 360, 5):
                d = Vector((math.cos(math.radians(el)) * math.cos(math.radians(a)), math.cos(math.radians(el)) * math.sin(math.radians(a)), math.sin(math.radians(el))))
                if ALL.ray_cast(o, d, 80.0)[0] is not None: continue
                t_h = (hole['top'] - o.z) / d.z
                if math.hypot(o.x + d.x * t_h - hole['x'], o.y + d.y * t_h - hole['y']) < hole['r'] + 0.6: continue
                t = 0.0
                while t < 80 and inside(o.x + d.x * t, o.y + d.y * t): t += 0.05
                up.append({'from': [x, y, round(o.z, 2)], 'leaves_at': [round(o.x + d.x * t, 2), round(o.y + d.y * t, 2), round(o.z + d.z * t, 2)]})
    return level, up


def main():
    kb, ka, dest = sys.argv[1:4]
    ALLb, hb = load(kb); Ob = origins_of(ALLb); Lbb, Ubb = cast(ALLb, hb, Ob)
    ALLa, ha = load(ka); Oa = origins_of(ALLa); Lab, Uab = cast(ALLa, ha, Ob); Laa, Uaa = cast(ALLa, ha, Oa)
    kb_xy = {(x, y) for x, y, _ in Ob}; new = [o for o in Oa if (o[0], o[1]) not in kb_xy]; gone = [o for o in Ob if (o[0], o[1]) not in {(x, y) for x, y, _ in Oa}]
    Ln, Un = cast(ALLa, ha, new)
    cnt = lambda L, U, O: {'points': len(O), 'level_rays': len(O) * 3 * 180, 'level_rays_out': len(L), 'upward_rays': len(O) * 4 * 72, 'upward_rays_out': len(U)}
    groundb = {(x, y): g for x, y, g in Ob}
    rep = {'what': __doc__.split('\n    python3')[0].strip(),
           'before_points_in_the_before_kit': cnt(Lbb, Ubb, Ob), 'before_points_in_the_after_kit': cnt(Lab, Uab, Ob), 'after_points_in_the_after_kit': cnt(Laa, Uaa, Oa),
           'points_only_in_the_after_kit': [{'x': x, 'y': y, 'ground_m_after': round(g, 3)} for x, y, g in new],
           'points_only_in_the_before_kit': [{'x': x, 'y': y, 'ground_m_before': round(g, 3)} for x, y, g in gone],
           'rays_out_from_the_new_points': {'level': Ln, 'upward': Un},
           'ground_moved_at_the_before_points_m_max': round(max(abs(groundb[(x, y)] - g) for x, y, g in Oa if (x, y) in groundb), 4)}
    # the same before points: which rays out differ between the kits, as multisets (two rays from one point can leave at the same
    # rounded place, so a set would count them once): a ray is its point and where it leaves the outline (x, y; and z for upward rays)
    from collections import Counter
    key = lambda r: (tuple(r['from']), tuple(r['leaves_at']))
    diff = lambda A, B: [list(k) for k in sorted((Counter(map(key, A)) - Counter(map(key, B))).elements())]
    rep['before_points_level_rays_out_only_before'] = diff(Lbb, Lab); rep['before_points_level_rays_out_only_after'] = diff(Lab, Lbb)
    rep['before_points_upward_rays_out_only_before'] = diff(Ubb, Uab); rep['before_points_upward_rays_out_only_after'] = diff(Uab, Ubb)
    json.dump(rep, open(dest, 'w'), indent=1)
    for k in ('before_points_in_the_before_kit', 'before_points_in_the_after_kit', 'after_points_in_the_after_kit'): print(k, rep[k])
    print('new points', rep['points_only_in_the_after_kit'], 'gone', rep['points_only_in_the_before_kit'])
    print('new points: level out', len(Ln), 'upward out', len(Un), sorted({tuple(r['leaves_at']) for r in Ln})[:20])
    for k in ('before_points_level_rays_out_only_before', 'before_points_level_rays_out_only_after', 'before_points_upward_rays_out_only_before', 'before_points_upward_rays_out_only_after'): print(k, len(rep[k]), rep[k][:10])


if __name__ == '__main__':
    main()
