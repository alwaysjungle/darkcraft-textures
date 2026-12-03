#!/usr/bin/env python3
"""Road step 7: what this step changed that later steps will meet, carried to them in road.json's 'carried' list (once; a note already
there is skipped). The figures are read from the step 7 evidence files.
    python3 carry_notes7.py
"""
import json, os, sys
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown')); import plate01_road as R
J = lambda f: json.load(open(os.path.join(E, f)))
SB = J('scorecard_before.json'); SA = J('scorecard_after.json'); RS = J('roof_bend_record.json')['P01-S']
FIN = J('fin_under_roof.json'); FI, FB = FIN['after']['inside_the_plan_outline'], FIN['before']['inside_the_plan_outline']
FO, FOB = FIN['after']['outside_it'], FIN['before']['outside_it']
SC = J('roof_seal_cells.json'); SCA, SCB = SC['after'], SC['before']
HR = J('headroom.json'); HC = HR['changed_and_reachable_after']; RT = J('route.json'); NL = RT['no_longer_reachable_on_the_render_grid']
new_low = HC['reachable_and_under_2_1_m_after_not_before']
not_reach = [c for c in HR['after']['under_2_1_m_at_xy'] if c not in HR['before']['under_2_1_m_at_xy'] and not any(abs(c[0] - n['x']) < 0.01 and abs(c[1] - n['y']) < 0.01 for n in new_low)]
FL = RS['face_line']; SK = RS['skirt']; TB = J('trace_144_before.json')['sky_hole']; TA = J('trace_144_after.json')['sky_hole']
rim = [s for s in J('leaks_after.json')['rim']['samples'] if s['piece'] == 'P01-S' and s['roof_under'] is not None and s['roof_under'] - s['wall_top'] > 0.15]
rim.sort(key=lambda s: s['x']); mouth = [s for s in rim if s['x'] < 13.0]; finrim = [s for s in rim if s['x'] >= 13.0]
fmt = lambda v: f'{v:g}'
NS = J('new_sky_traced.json'); PV = J('plate_void_traced.json'); T2 = J('trace_200_compare.json'); FS = J('folds_seen.json')['turned_over']
def leave_ext(piece):   # the extent of the crossing points of the new background pixels that leave past a piece, over all views
    ex = [v['leave_after_by_sky_by_piece_rule'][piece] for v in NS['views'].values() if piece in v['leave_after_by_sky_by_piece_rule']]
    return {k: [min(e[k][0] for e in ex), max(e[k][1] for e in ex)] for k in 'xy'}
LF, LS = leave_ext('P01-FLOOR'), leave_ext('P01-SE')
span = lambda r: f'{r[0]}' if r[0] == r[1] else f'{r[0]}-{r[1]}'
and_join = lambda xs: ', '.join(xs[:-1]) + ' and ' + xs[-1] if len(xs) > 1 else ''.join(xs)
PVx = [o['leaves_the_roof_cover_at_x_y_z_and_roof_underside_there'] for o in PV['only_after']]
X174 = (json.load(open(os.path.join(E, '..', 'step_006', 'trace_200_after.json')))['views']['X174']['magenta_px'], J('trace_200_after.json')['views']['X174'])
BC = [e['centroid_x_y_z'] for e in FS['seen_from_behind_each']]
rng = lambda i: f"{min(c[i] for c in BC):.2f}-{max(c[i] for c in BC):.2f}"
notes = [
    (7, 14, f"Since step 7 P01-S's east side wall (the fin, x 13.71-15.21, from the south wall north to y 9.5) stops "
            f"{FI['gap_m_p5_p50_p95'][0]}-{FI['gap_m_p5_p50_p95'][2]} m under the roof over the open floor: its {FI['cells']} cells inside the plan outline "
            f"(0.1 m grid, y {FI['y_m_min_max'][0]}-{FI['y_m_min_max'][1]}) top out at {FI['fin_top_m_p5_p50_p95'][1]} m (median), under the roof's underside at "
            f"{FI['roof_underside_m_p5_p50_p95'][1]} m, which covers every one of them (evidence/step_007/fin_under_roof.json; before step 7 the stretched fin met the "
            f"roof, gap {FB['gap_m_p5_p50_p95'][1]} m at the median). The roof bend does not come down over it: its face line has no face of its own over "
            f"x {FL['no_face_of_its_own'][0][0]}-{FL['no_face_of_its_own'][0][1]} (the first part of P01-S met there stands more than {FL['no_face_past_m']:g} m in from the plan line), "
            "so it runs across the fin from the faces on either side. The fin's top shows from the plate camera, right of the light shaft "
            "(evidence/step_007/plate_render_compare.jpg). Once the fin is folded into the south wall line or trimmed, re-export: the bend should then find P01-S's "
            "own face there and bring the rim down onto it (check that kit.json's record no longer lists x 13.71-15.21 under face_line.no_face_of_its_own), and "
            "re-run make/fin_under_roof.py and make/roof_seal_cells.py."),
    (7, 35, f"The scorecard's median wall-top gap reads {SA['structure']['median_wall_top_gap_m']} m since step 7 ({SB['structure']['median_wall_top_gap_m']} before) "
            f"because of the fin (step 14): its {SCA['P01-S_the_fin']['inner_wall_cells']} inner wall cells on the leak test's 0.25 m grid have a median gap of "
            f"{SCA['P01-S_the_fin']['gap_m_p10_p50_p90'][1]} m (evidence/step_007/roof_seal_cells.json, which makes the seal's grid again cell by cell and matches "
            f"leaks.json). Without them the median is {SCA['all_but_the_fin']['gap_m_p10_p50_p90'][1]} m ({SCB['all_but_the_fin']['gap_m_p10_p50_p90'][1]} before). "
            f"The fin also makes {len(finrim) * 0.25:.1f} m of the {len(rim) * 0.25:.1f} m of 'gap under the roof' that the leak test's rim measure reads along P01-S. "
            "Read both again after step 14."),
    (7, 15, f"Since step 7 P01-S's alcove is lower with the rest of the wall (height scale 0.666). Over the reachable cells whose headroom changed, the lowest is "
            f"{HC['headroom_after_m_min']} m at x {HC['lowest_at_x_y_before_after_m'][0]}, y {HC['lowest_at_x_y_before_after_m'][1]} in the alcove "
            f"({HC['lowest_at_x_y_before_after_m'][2]} m before; evidence/step_007/headroom.json), under the plan's 2.6 m. Its back "
            f"({NL['cells']} cells, {NL['area_m2']} m2, x {NL['x'][0]}-{NL['x'][1]}, y {NL['y'][0]}-{NL['y'][1]}) is no longer reachable on the render walk grid: "
            f"the ceiling there is now under the grid's 1.8 m of headroom, so the grid reads P01-S's top ({NL['ground_m_min_p50_max'][1]} m) as the ground "
            f"(route.json). Over the alcove's lip the roof bend holds its face line {FL['held_at_most_m']:g} m in from the plan line "
            f"(x {FL['held_in_from_the_plan_wall_line'][0][0]}-{FL['held_in_from_the_plan_wall_line'][0][1]}), and the leak test's rim measure reads "
            f"{min(s['roof_under'] - s['wall_top'] for s in mouth):.2f}-{max(s['roof_under'] - s['wall_top'] for s in mouth):.2f} m of gap at the alcove's mouth "
            f"(x {mouth[0]['x']:g}-{mouth[-1]['x']:g}). Fitting the alcove to the plan should bring its back onto the walk grid again; re-export after, so the bend's "
            "face line follows the new lip, and check 2.1 m of headroom where step 95 puts the spawn."),
    (7, 96, f"Headroom since step 7 (evidence/step_007/headroom.json, make/headroom.py): reachable cells under 2.1 m "
            f"{HC['reachable_cells_under_2_1_m_before']} -> {HC['reachable_cells_under_2_1_m_after']}. The new one is the fin's foot ledge at x {new_low[0]['x']}, "
            f"y {new_low[0]['y']} ({new_low[0]['headroom_after_m']} m, under the fin's own overhang), walkable since the fin came down. "
            + (f"One more walkable cell under 2.1 m is not reachable: x {not_reach[0][0]}, y {not_reach[0][1]} ({not_reach[0][2]} m), a pocket in P01-S's top west of "
               "the fin. " if not_reach else "")
            + f"Where P01-S is the lowest surface over a changed reachable cell, headroom after over before is "
            f"{HC['where_P01-S_is_the_lowest_surface_before_and_after_headroom_after_over_before_p5_p50_p95'][1]}, its height scale; the lowest over those cells is "
            f"{HC['headroom_after_m_min']} m, in the alcove (step 15). Re-measure after steps 14 and 15, and at each wall step."),
    (7, 12, f"The roof's rim bend over P01-S (plate01_roof_bend.py) fades out over {RS['fade_m']:g} m past P01-S's west end, x "
            f"{RS['span_plan_x_m'][0] - RS['fade_m']:.2f}-{RS['span_plan_x_m'][0]:.2f} m, over P01-SW; there the face line also ran onto a neighbour's top for "
            f"{(FL['onto_the_neighbours_top'][0][1] - FL['onto_the_neighbours_top'][0][0]) * 100:.0f} cm (x {FL['onto_the_neighbours_top'][0][0]}-{FL['onto_the_neighbours_top'][0][1]}). "
            "When P01-SW comes to true proportions, its own bend takes over that stretch of the rim: check the section at x 8.2 (make/sections.py) and which piece "
            "each ray sees (make/strata_in_view.py)."),
    (7, 27, f"Past P01-S's east end the roof bend stays full along P01-SE's south back rim (x {FL['onto_the_neighbours_top'][1][0]}-{FL['onto_the_neighbours_top'][1][1]}, "
            f"its top {FL['neighbours_top_m_min_max'][0]:.1f}-{FL['neighbours_top_m_min_max'][1]:.1f} m: rule 1 of plate01_roof_bend.py), holds its face line at plan "
            f"y {FL['face_line_held_past_the_run_onto_the_neighbours_top_at_plan_y_m'][0]} past it (rule 2), fades over x {RS['full_plan_x_m'][1]:.2f}-"
            f"{RS['full_plan_x_m'][1] + RS['fade_m']:.2f}, and droops the roof's cut-back south-east corner by up to {SK['droop_at_vertices_m_max']} m (the skirt, "
            f"x {SK['edge_points_plan_x_m'][0]}-{SK['edge_points_plan_x_m'][1]}, {SK['roof_vertices_drooped']:,} vertices). When the meeting ends of P01-S and P01-SE "
            "are bent to meet, re-export and check these against the new ends (make/sections.py at x 15.8-22.0; evidence/step_007/sections.png)."),
    (7, 33, "Seen from outside (V_aerial), since step 7 the roof's top also dips along its south edge: the bend moves the rim's whole thickness down behind P01-S "
            "and along P01-SE's south back rim, and the skirt droops its cut-back south-east corner (evidence/step_007/aerial_south_edge.jpg). Behind P01-S's face "
            f"the roof no longer covers the wall's top: {FO['cells_with_no_roof_over_them']} of the {FO['cells']} cells of P01-S's east part outside the plan outline "
            f"have no roof over them ({FOB['cells_with_no_roof_over_them']} before; fin_under_roof.json). No walking view sees it. When the roof is made whole, give "
            "its top a clean edge there."),
    (7, 51, f"P01-ROOF's texel density reads {SA['pieces']['P01-ROOF']['texel_density_px_per_m']} px/m after step 7 "
            f"({SB['pieces']['P01-ROOF']['texel_density_px_per_m']} before): the bend over P01-S adds "
            f"{SA['pieces']['P01-ROOF']['area_m2'] - SB['pieces']['P01-ROOF']['area_m2']:.1f} m2 of surface ({SB['pieces']['P01-ROOF']['area_m2']} to "
            f"{SA['pieces']['P01-ROOF']['area_m2']} m2) under the same 4096 px map, so it is 1.96x its 0% value, as P01-W has been since step 3. Each wall step bends "
            "more of the rim."),
    (7, 38, f"The builder's sky-hole circle (kit.json sky_hole, find_hole in plate01_tripo_kit.py) is found on a 0.2 m raster of the roof's vertices that starts "
            f"at the roof's lowest x and y, so a bend that moves the roof's extremes moves the circle: at step 7 it moved from y {TB['kit_json_circle']['y']} to "
            f"{TA['kit_json_circle']['y']} while the opening stayed the same ({TA['sky_hole_m2']} m2 in both kits by the trace's own count). The viewer places its "
            "sky light, its card and the beam from that circle, so their shadows moved with it in every view. When the opening is warped to the painting's, find "
            "it on a fixed grid (or from the trace's lid), so the lights follow the opening and not the raster."),
    (7, 35, f"Since step 7 the fin's lower top lets the camera see past it onto gaps that were already open. {NS['new_px']} background pixels are new in "
            f"{NS['views_with_new_px']} audit views (new_sky_traced.json): they leave the room at its east corner, past P01-FLOOR's rim at x "
            f"{span(LF['x'])}, y {span(LF['y'])}, and past P01-SE's at x {span(LS['x'])}, y {span(LS['y'])}, with a "
            f"few over the roof (U5) and past P01-E (W06N). The plate camera has {PV['void_only_after']} new void pixels, leaving the roof's cover under its "
            f"cut-back south-east corner at x {min(o[0] for o in PVx)}-{max(o[0] for o in PVx)}, y {min(o[1] for o in PVx)}-{max(o[1] for o in PVx)} "
            f"(plate_void_traced.json). With P01-S taken out of the kit before, all of these rays get out too "
            f"({NS['rays_that_hit_nothing_in_the_kit_before_with_P01-S_taken_out']} and {PV['only_after_void_in_the_kit_before_with_P01-S_taken_out']}). "
            "The one-pixel pinholes in W06N and in X043 of the 200 views are of the same kind. When the wall tops meet the roof, close these gaps and check "
            "them again with make/new_sky_traced.py and make/plate_void_traced.py."),
    (7, 37, f"The 200 random views (step 4's extra_shots.json) have {T2['now']['pinholes']} pinholes after step 7 ({T2['step_6']['pinholes']} at step 6, "
            f"{T2['step_4']['pinholes']} at step 4): {T2['now']['pinholes_through_a_piece']} through a piece, {T2['now']['pinholes_between_pieces']} between "
            f"pieces, {T2['now']['pinholes_at_a_surface_edge']} at a surface edge (trace_200_compare.json). In X174 the bend's west fade lowered the roof over "
            f"P01-SW: the view's background shrank from {X174[0]:,} to {X174[1]['magenta_px']:,} px, and what is left of the gap between P01-ROOF and P01-SW "
            f"is now {X174[1]['pinholes']} pinholes, of " + and_join([str(q['px']) for q in X174[1]['pinhole_list']]) + " px. When the ceiling is closed at "
            "the edges, trace these views again and compare with make/trace200_compare.py."),
    (7, 27, f"Of the {FS['triangles']:,} roof triangles the bend over P01-S turns over, {FS['seen_from_behind_from_any_view']} are seen from behind from some "
            f"view (folds_seen.json). They lie where the roof comes down onto P01-SE's south back rim (x {rng(0)}, y {rng(1)}, z {rng(2)}), and the viewer, "
            f"which draws the roof single-sided, does not draw them. Each covers at most {FS['seen_from_behind_area_on_screen_px_max']} px of a 1280 x 720 "
            "frame (W12S), and a ray through every 2nd pixel of every view meets none of them (backfaces_in_view.json). When P01-S and P01-SE are bent to "
            "meet, run make/folds_seen.py and make/backfaces_in_view.py there again."),
]
r = R.load(); have = {(c['from_step'], c['for_step'], c['note']) for c in r['carried']}; n = 0
for f, t, note in notes:
    if (f, t, note) not in have: r['carried'].append({'from_step': f, 'for_step': t, 'note': note}); n += 1
    print(t, ':', note, '\n')
if '--dry' in sys.argv: print('dry run: nothing written'); sys.exit(0)
R.save(r); R.readme(r); print('added', n, 'notes')
