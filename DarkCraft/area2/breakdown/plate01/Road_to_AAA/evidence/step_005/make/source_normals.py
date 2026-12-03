#!/usr/bin/env python3
"""Road step 5, the note carried from step 3 ("the exported normals are not the sources' own"): how the source GLBs' own normals
are shaded, by the same measures as plate01_normal_breaks.py (normal break, normal turn along an edge, corners facing away),
measured on each source mesh as the generator wrote it, in its own frame (before the kit's fit scales it to metres).
The pieces' sources are the ones kit.json names (pieces[...]['source_glb']); the husk's is dressing/husk_tripo.glb.
    python3 source_normals.py OUT.json
"""
import json, os, sys
HERE = os.path.dirname(os.path.abspath(__file__)); AREA = os.path.abspath(os.path.join(HERE, *['..'] * 6))
sys.path.insert(0, os.path.join(AREA, 'tools', 'breakdown'))
import plate01_kit_watertight as WT, plate01_normal_breaks as NB
MPD = os.path.join(AREA, 'breakdown', 'plate01', 'Map_Pieces'); kit = json.load(open(os.path.join(MPD, 'kit', 'kit.json')))
src = {pid: v['source_glb'] for pid, v in kit['pieces'].items() if 'source_glb' in v}; src['husk'] = 'dressing/husk_tripo.glb'
out = {'what': __doc__.split('\n    python3')[0].strip(), 'sources': {}}
for pid, rel in src.items():
    J, BIN = WT._glb(os.path.join(MPD, rel)); prims = [p for m in J['meshes'] for p in m['primitives']]
    r = NB.report(J, BIN, prims[0]); r.pop('passes', None); r['source_glb'] = rel; r['primitives_in_file'] = len(prims)
    out['sources'][pid] = r
    print(f"{pid}: {rel} prims {len(prims)} tris {r['triangles']:,}; break >40 {r['normal_break_above_40_deg']} ({r['normal_break_above_40_deg_share']:.3%}), >1 {r['normal_break_above_1_deg']}, "
          f"seam {r['seam_edges']} (broken {r['seam_edges_with_a_break_above_0.1_deg']}); turn {r['normal_turn_along_an_edge_deg_p50_p90_p99']} >20 {r['normal_turn_above_20_deg_share']:.1%}; away {r['corners_shaded_as_facing_away_share']:.2%}")
json.dump(out, open(sys.argv[1], 'w'), indent=1)
