#!/usr/bin/env python3
"""Road step 7: the builder's own record of this step, copied from the kit's kit.json into roof_bend_record.json.
- P01-S_true_proportions, P01-S_scale_xyz: P01-S's rescale (kit.json pieces.P01-S.true_proportions and scale_xyz);
- P01-S: the roof's bend onto it (pieces.P01-ROOF.rim_bent_onto['P01-S'], plate01_roof_bend.py: the S-bend, the wall top, the drop at
  the face, the face line's rules where they applied (held in from the plan's wall line, no face of its own, onto the neighbour's top),
  the roof vertices moved, and the builder's measures of the roof before and after the bend);
- P01-N: the roof's bend onto P01-N, made first, as step 6 made it (the same S, its measures now with the folded-triangle count);
- roof_seated_on_walls_after_true_walls: the roof's seat on all the walls once both bends are made (pieces.P01-ROOF.seated_on_walls);
- props_kept_on_the_rock_of_true_walls: the props moved back onto the rock of the walls at true proportions (pieces.P01-DRESSING; see
  props_moves.json for every move of the props between the kits).
    python3 roof_bend_record.py KIT_DIR OUT.json
"""
import json, sys
kd, dest = sys.argv[1:3]; k = json.load(open(kd + '/kit.json')); p = k['pieces']
rec = {'what': __doc__.split('\n    python3')[0].strip(), 'true_walls': k['true_walls'],
       'P01-S_true_proportions': p['P01-S']['true_proportions'], 'P01-S_scale_xyz': p['P01-S']['scale_xyz'],
       'P01-S': p['P01-ROOF']['rim_bent_onto']['P01-S'], 'P01-N': p['P01-ROOF']['rim_bent_onto']['P01-N'],
       'roof_seated_on_walls_after_true_walls': p['P01-ROOF']['seated_on_walls']['after_true_walls'],
       'props_kept_on_the_rock_of_true_walls': p['P01-DRESSING'].get('props_kept_on_the_rock_of_true_walls')}
assert all(v is not None for x, v in rec.items() if x != 'props_kept_on_the_rock_of_true_walls'), [x for x, v in rec.items() if v is None]
json.dump(rec, open(dest, 'w'), indent=1); print(json.dumps(rec)[:1500])
