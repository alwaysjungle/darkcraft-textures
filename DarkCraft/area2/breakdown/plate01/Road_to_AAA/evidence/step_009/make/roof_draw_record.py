#!/usr/bin/env python3
"""Road step 9: the builder's own record of this step, copied from the kit's kit.json into roof_draw_record.json.
- P01-NE_true_proportions, P01-NE_scale_xyz: P01-NE's rescale (kit.json pieces.P01-NE.true_proportions and scale_xyz);
- P01-NE: the roof's rim drawn out over P01-NE and down onto its top (pieces.P01-ROOF.rim_bent_onto['P01-NE'], plate01_roof_draw.py,
  rule 8: the per-row targets, the handles and the held, the solve's history, the seen underside's edge lengths and the turned-over
  triangles after the solve and after the unfold, the roof vertices written);
- P01-N, P01-S, P01-W: the roof's S-bends onto them, made after the draw, as steps 6, 7 and 8 made them (plate01_roof_bend.py);
- roof_seated_on_walls_after_true_walls: the roof's seat on all the walls once the draw and the three bends are made
  (pieces.P01-ROOF.seated_on_walls);
- props_kept_on_the_rock_of_true_walls: the props moved back onto the rock of the walls at true proportions (pieces.P01-DRESSING).
    python3 roof_draw_record.py KIT_DIR OUT.json
"""
import json, sys
kd, dest = sys.argv[1:3]; k = json.load(open(kd + '/kit.json')); p = k['pieces']; R = p['P01-ROOF']['rim_bent_onto']
rec = {'what': __doc__.split('\n    python3')[0].strip(), 'true_walls': k['true_walls'], 'order_the_builder_ran_them': list(R),
       'P01-NE_true_proportions': p['P01-NE']['true_proportions'], 'P01-NE_scale_xyz': p['P01-NE']['scale_xyz'],
       'P01-NE': R['P01-NE'], 'P01-N': R['P01-N'], 'P01-S': R['P01-S'], 'P01-W': R['P01-W'],
       'roof_seated_on_walls_after_true_walls': p['P01-ROOF']['seated_on_walls']['after_true_walls'],
       'props_kept_on_the_rock_of_true_walls': p['P01-DRESSING'].get('props_kept_on_the_rock_of_true_walls')}
assert all(v is not None for x, v in rec.items() if x != 'props_kept_on_the_rock_of_true_walls'), [x for x, v in rec.items() if v is None]
json.dump(rec, open(dest, 'w'), indent=1); print(json.dumps(rec)[:1500])
