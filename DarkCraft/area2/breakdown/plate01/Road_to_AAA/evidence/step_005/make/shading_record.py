#!/usr/bin/env python3
"""Road step 5: kit.json's shading records, copied as the builder wrote them for the kit as shipped (kit_shading_record.json).
    python3 shading_record.py [KIT_JSON] [OUT.json]
"""
import json, os, sys
HERE = os.path.dirname(os.path.abspath(__file__)); E = os.path.dirname(HERE)
kj = sys.argv[1] if len(sys.argv) > 1 else os.path.abspath(os.path.join(HERE, *['..'] * 4, 'Map_Pieces', 'kit', 'kit.json'))
out = sys.argv[2] if len(sys.argv) > 2 else os.path.join(E, 'kit_shading_record.json'); k = json.load(open(kj))
json.dump({'what': "kit.json's road step 5 records, as the builder (plate01_tripo_kit.py) wrote them for the kit as shipped: per piece, shading_normals() "
                   "(positions, mesh vertices, wedges (corner groups that share one normal), passes of averaging, the real creases it found (plate01_creases.py), "
                   "how many of their edges it made hard (plate01_creases.pick_hard: within 1.9% of the interior edges, at the crease positions where one shared "
                   "normal would shade worst) and soft, the positions the hard edges split, the share of the creases' shading error the split removes, corners "
                   "facing away unsmoothed / smoothed / exported, the guard: off), and plate01_glb_tangents.fix() per GLB (tangents not perpendicular to their "
                   "normals as MikkTSpace wrote them, how many of those sit on triangles that all have zero UV area, the largest |t . n| before and after the fix). "
                   "Since try 2 also shading_normals['props']: the dressing's coded props (plate01_prop_shading.py), the method in words and per kind the objects, "
                   "hard edges, triangles before and after, the bevel's width and segments, the rims bevelled and caps poked, the fungus caps remade (rim "
                   "points, thickness, shortest reach, the wave before and after), and how far a normal leans from its own triangle and turns along a side.",
           'shading_normals': k['shading_normals'], 'tangents_made_perpendicular': k['tangents_made_perpendicular']}, open(out, 'w'), indent=1)
print('ok', len(k['shading_normals']), 'records')
