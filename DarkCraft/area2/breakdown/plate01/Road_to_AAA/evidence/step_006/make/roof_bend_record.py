#!/usr/bin/env python3
"""Road step 6: the builder's own record of this step, copied from the kit's kit.json into roof_bend_record.json.
- P01-N_true_proportions, P01-N_scale_xyz: P01-N's rescale (kit.json pieces.P01-N.true_proportions and scale_xyz);
- P01-N: the roof's bend onto it (pieces.P01-ROOF.rim_bent_onto['P01-N'], plate01_roof_bend.py: the S-bend, the wall top, the drop at
  the face, the roof vertices moved, and the builder's measures of the roof before and after the bend);
- roof_seated_on_walls_after_true_walls: the roof's seat on all the walls once the bend is made (pieces.P01-ROOF.seated_on_walls);
- props_kept_on_the_rock_of_true_walls: the props moved back onto P01-N's rock after its rescale (pieces.P01-DRESSING; see
  props_moves.json for every move of the props between the kits).
    python3 roof_bend_record.py KIT_DIR OUT.json
"""
import json, sys
kd, dest = sys.argv[1:3]; k = json.load(open(kd + '/kit.json')); p = k['pieces']
rec = {'what': __doc__.split('\n    python3')[0].strip(), 'true_walls': k['true_walls'],
       'P01-N_true_proportions': p['P01-N']['true_proportions'], 'P01-N_scale_xyz': p['P01-N']['scale_xyz'],
       'P01-N': p['P01-ROOF']['rim_bent_onto']['P01-N'],
       'roof_seated_on_walls_after_true_walls': p['P01-ROOF']['seated_on_walls']['after_true_walls'],
       'props_kept_on_the_rock_of_true_walls': p['P01-DRESSING']['props_kept_on_the_rock_of_true_walls']}
assert all(v is not None for v in rec.values()), [x for x, v in rec.items() if v is None]
json.dump(rec, open(dest, 'w'), indent=1); print(json.dumps(rec)[:1500])
