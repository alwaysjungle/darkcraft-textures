#!/usr/bin/env python3
"""Road step 9: the coded props, before and after this step.

1. props_contact.json: does every prop still touch what it stood or hung on? Step 5's measure (../step_005/make/props_contact.py,
   unchanged: exact triangle-to-triangle gaps to the rock and to the props each rests on), run on the kit before this step and on
   this kit; its own description is kept below this note, where "before (try 1's kit)" reads "before (the kit before step 9)".
2. props_moves.json: why each prop moved, from the builder's records in kit.json, against the move measured between the two GLBs
   (same_shape.json, which make/same_shape9.py writes). The builder (plate01_tripo_kit.py) places the dressing as before, then
   (a) moves each prop that stood on a wall at true proportions (P01-N since step 6, P01-S since step 7, P01-W since step 8, P01-NE at this step) back to the gap it had to that
   wall's rock before the rescale, when the rescale opened that gap by more than 0.5 mm (kit.json pieces.P01-DRESSING.props_kept_on_the_rock_of_true_walls), then (b) remakes each fungus cap
   with a rounded rim and moves it back toward the rock by what the remake added to its gap (kit.json
   shading_normals.props.kinds['amber fungus cap'].remade[].contact, as at step 5). (b) is along the line to the nearest rock point,
   so it differs between the two kits where the rock under a cap moved. Before both, (c) drops each group of props (C1, C2, C3, F1,
   F2, W1, each husk) onto the kit: its foot onto the floor or bench under its centre, then a settle that closes the gap where it bears
   on the kit (the 1st percentile of the clearance under its vertices, the roof left out), recorded per group in kit.json
   pieces.P01-DRESSING.groups[group] as moved_xy_m (to the cm) and dropped_m (the drop and the settle, to the mm). The settle reads
   the rock under the prop's vertices, so (c) differs between the two kits where that rock moved. The kit before already has steps 6,
   7 and 8's (a) moves (onto P01-N, P01-S and P01-W), so the move between the kits is (a, this kit) - (a, the kit before) +
   (b, this kit) - (b, the kit before) + (c, this kit) - (c, the kit before); each is a translation (no turn), so the vectors add.
   The records are rounded (c's drop to the mm in each kit), so they and the measured move can differ by up to about 1 mm.

    python3 props9.py KIT_BEFORE KIT_AFTER KIT_JSON_BEFORE OUT_DIR
(KIT_JSON_BEFORE: the kit.json of the kit before: step 8's kit, as committed with step 8's evidence.)
"""
import json, os, sys
import numpy as np
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(os.path.dirname(E), 'step_005', 'make')); import props_contact as PC
sys.path.insert(0, os.path.join(E, 'make')); import same_shape9 as SS


def rigid(kb, ka, names):
    """Per named primitive of the dressing GLB: the mean move of its vertices, the largest departure of any vertex's move from that
    mean, and the turn of the best-fitting rotation (Kabsch), in kit space."""
    B = {n: P for n, P, _ in SS.prims(os.path.join(kb, 'P01-DRESSING.glb'))}; A = {n: P for n, P, _ in SS.prims(os.path.join(ka, 'P01-DRESSING.glb'))}; out = {}
    for n in names:
        Pb, Pa = B[n], A[n]; d = Pa - Pb; m = d.mean(0); cb, ca = Pb - Pb.mean(0), Pa - Pa.mean(0); U, _, Vt = np.linalg.svd(cb.T @ ca)
        R = (U @ np.diag([1, 1, np.sign(np.linalg.det(U @ Vt))]) @ Vt).T; ang = np.degrees(np.arccos(np.clip((np.trace(R) - 1) / 2, -1, 1)))
        out[n] = {'mean_move_mm_xyz': np.round(m * 1000, 2).tolist(), 'mean_move_mm': round(float(np.linalg.norm(m)) * 1000, 2),
                  'largest_departure_from_the_mean_move_mm': round(float(np.linalg.norm(d - m, axis=1).max()) * 1000, 3), 'best_fit_turn_deg': round(float(ang), 4)}
    return out


def moves(kj_before, kj_after, same_shape):
    rem = lambda k: {x['object']: x['contact'] for x in k['shading_normals']['props']['kinds']['amber fungus cap']['remade']}
    rb, ra = rem(kj_before), rem(kj_after); ride = kj_after['pieces']['P01-DRESSING'].get('props_kept_on_the_rock_of_true_walls', {}); ride_b = kj_before['pieces']['P01-DRESSING'].get('props_kept_on_the_rock_of_true_walls', {})
    meas = same_shape['pieces']['P01-DRESSING']['by_primitive']['moved']; out = {}
    gb, ga = kj_before['pieces']['P01-DRESSING'].get('groups', {}), kj_after['pieces']['P01-DRESSING'].get('groups', {})
    def group(n):   # the group a prop is dropped with (plate01_tripo_kit.py, DRESS_PREFIX; each husk on its own)
        if n.startswith('doll husk'): return n.split(' (')[0]
        return next((g for g in ('C1', 'C2', 'C3', 'F1', 'F2', 'W1', 'R1 hanging roots') if n.startswith(g)), None)
    def c_of(G, n):
        g = G.get(group(n)) or {}
        return np.array([g.get('moved_xy_m', [0.0, 0.0])[0], g.get('moved_xy_m', [0.0, 0.0])[1], g.get('dropped_m', 0.0)]) * 1000
    for n in sorted(set(ra) | set(ride) | set(ride_b) | set(meas)):
        v = lambda d: np.array(d['moved_m_xyz']) * 1000 if d else np.zeros(3)
        a_, a_b, b6, b5 = v(ride.get(n)), v(ride_b.get(n)), v(ra.get(n)), v(rb.get(n)); c_, c_b = c_of(ga, n), c_of(gb, n); tot = a_ - a_b + b6 - b5 + c_ - c_b
        r = {'group': group(n), 'c_dropped_onto_the_kit_mm_xyz': {'before': np.round(c_b, 1).tolist(), 'after': np.round(c_, 1).tolist()},
             'a_moved_back_onto_the_rock_of_a_true_wall_mm_xyz': {'before': np.round(a_b, 1).tolist(), 'after': np.round(a_, 1).tolist()}, 'b_moved_back_after_the_remake_mm_xyz': {'before': np.round(b5, 1).tolist(), 'after': np.round(b6, 1).tolist()},
             'gap_mm_before_the_remake': {'before': rb[n]['gap_mm_before'] if n in rb else None, 'after': ra[n]['gap_mm_before'] if n in ra else None},
             'the_remake_added_mm': {'before': round(rb[n]['gap_mm_after_the_change'] - rb[n]['gap_mm_before'], 2) if n in rb else None, 'after': round(ra[n]['gap_mm_after_the_change'] - ra[n]['gap_mm_before'], 2) if n in ra else None},
             'a_b_and_c_after_minus_before_mm_xyz': np.round(tot, 1).tolist(), 'its_length_mm': round(float(np.linalg.norm(tot)), 1)}
        if n in meas: r['measured_between_the_GLBs'] = {'moved_mm_max': meas[n]['moved_mm_max'], 'move_mm_xyz_at_the_largest': meas[n]['move_mm_xyz_at_the_largest'], 'vertices_moved': meas[n]['vertices_moved'], 'of': meas[n]['of']}
        if np.linalg.norm(tot) > 0.05 or n in meas: out[n] = r
    return out


def main():
    kb, ka, kjb, dest = sys.argv[1:5]; os.makedirs(dest, exist_ok=True); pc = os.path.join(dest, 'props_contact.json')
    PC.main(kb, ka, pc); r = json.load(open(pc)); orig = r['what']
    r['what'] = (__doc__.split('\n2.')[0].strip() + '\n\nStep 5\'s description of the measure:\n' + orig.replace("before (try 1's\nkit) and after (this kit)", "before (the kit before step 9) and\nafter (step 9's kit)"))
    json.dump(r, open(pc, 'w'), indent=1)
    kj_b, kj_a = json.load(open(kjb)), json.load(open(os.path.join(ka, 'kit.json'))); ss = json.load(open(os.path.join(E, 'same_shape.json')))
    mv = moves(kj_b, kj_a, ss); worst = max((float(np.max(np.abs(np.array(m['a_b_and_c_after_minus_before_mm_xyz']) - np.array(m['measured_between_the_GLBs']['move_mm_xyz_at_the_largest'])))) for m in mv.values() if 'measured_between_the_GLBs' in m), default=0.0)
    moved = sorted(n for n in mv if 'measured_between_the_GLBs' in mv[n]); rg = rigid(kb, ka, moved)
    for n in moved: mv[n]['measured_between_the_GLBs'].update(rg[n])
    rep = {'what': '2.' + __doc__.split('\n2.')[1].split('\n    python3')[0], 'props': mv, 'props_moved_between_the_GLBs': moved,
           'largest_difference_mm_between_the_records_and_the_measured_move_per_axis': round(worst, 2),
           'note': 'measured: the move of the vertex that moved most (same_shape.json), and the mean move of all its vertices, the largest departure of any vertex from that mean and the turn of the best-fitting rotation (a translation: departure about 0, turn 0)'}
    json.dump(rep, open(os.path.join(dest, 'props_moves.json'), 'w'), indent=1)
    print(json.dumps({k: r[k] for k in ('by_kind', 'came_loose')})); print(json.dumps(rep, indent=1)[:3000])


if __name__ == '__main__':
    main()
