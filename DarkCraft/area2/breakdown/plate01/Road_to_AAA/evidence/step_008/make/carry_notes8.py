#!/usr/bin/env python3
"""Road step 8: what this step changed that later steps will meet, carried to them in road.json's 'carried' list (once; a note already
there is skipped). The figures are read from the step 8 evidence files.
    python3 carry_notes8.py          # add the notes to road.json and the road README
    python3 carry_notes8.py --dry    # print them, write nothing
"""
import json, os, sys
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown')); import plate01_road as R
J = lambda f: json.load(open(os.path.join(E, f)))
SB, SA = J('scorecard_before.json'), J('scorecard_after.json'); S0 = json.load(open(os.path.join(E, '..', '..', 'scorecard_baseline.json')))
RW = J('roof_bend_record.json')['P01-W']; FL, RD, M = RW['face_line'], RW['reach_droop'], RW['measure']
LB, LA = J('leaks_before.json'), J('leaks_after.json'); SL = J('west_slot.json'); WS = J('west_seal_cells.json'); RS = J('roof_seal_room.json')
HR = J('headroom.json'); HC = HR['changed_and_reachable_after']; RT = J('route.json'); NL, NR = RT['no_longer_reachable_on_the_render_grid'], RT['newly_reachable_on_the_render_grid']
TX = J('roof_texels.json')['classes']; WT = J('wall_top_cover.json'); FS = J('folds_seen.json'); T2 = J('trace_200_compare.json')
SWR = J('sw_top_over_roof.json'); SWA, SWB = SWR['after']['P01-SW'], SWR['before']['P01-SW']; HE = J('roof_hard_edges.json')
FSS = J('folds_seen_P01-S.json')['turned_over']
f1 = lambda v: f'{v:.1f}'; f2 = lambda v: f'{v:.2f}'
lv = lambda L, p: L['rays_out_by_piece']['pieces'].get(p, {}).get('level_rays_out', 0)
seam = lambda S, k: S['structure']['seams_m'][k]
dens = lambda S, p: S['pieces'][p]['texel_density_px_per_m']
# the leak test's rim measure along P01-W (plate01_kit_leaks.py: a gap where the roof starts more than 0.15 m above the wall top)
rimW = lambda L: [s for s in L['rim']['samples'] if s['piece'] == 'P01-W']
gap = lambda s: s['roof_under'] is not None and s['roof_under'] - s['wall_top'] > 0.15
RA_ = rimW(LA); RB_ = rimW(LB); bulge = [s for s in RA_ if gap(s) and (s['y'] < 11.05 or 14.9 < s['y'] < 15.5)]; mid = [s for s in RA_ if 11.1 < s['y'] < 14.8]
gm = [s['roof_under'] - s['wall_top'] for s in mid if s['roof_under'] is not None]
# the west slot after this step: the open rows west of x 2.75
op = [r for r in SL['rows_after'] if r['open_band_m'] > 0]; opb = [r for r in SL['rows_before'] if r['open_band_m'] > 0]
wg = LA['wall_gaps']; wgx = [g['at_m'][0] for g in wg]; wgy = [g['at_m'][1] for g in wg]; wgz = [z for g in wg for z in g['heights_m']]
# the roof seal's cells outside the room (make/roof_seal_room.py)
fw = RS['summary']['floor_without_roof']; nrW = RS['after']['the_roof_over_each_true_proportion_walls_top']['P01-W']; nrWb = RS['before']['the_roof_over_each_true_proportion_walls_top']['P01-W']
lt = RS['after']['made_again_here']['the_leak_test']; inside = RS['after']['made_again_here']['floor_inside_the_room_outline']
by_nr = sorted(((v[1], p) for p, v in lt['by_piece_inner_cells_and_with_no_roof'].items() if v[1]), reverse=True)
ft, lg = WS['after']['face top'], WS['after']['ledge']
TW = lambda S, p: S['P01-W']['all_top_cells'][p]
FT = FS['turned_over']; AG = FS['turned_against_their_neighbours']; AGB = AG['seen_from_behind_each']
assert FS['folded_triangles_seen_from_any_view'] == 0 and FT['seen_from_behind_from_any_view'] == 0 and AG['seen_from_behind_from_any_view'] == 1
assert sum(e['pixels_whose_first_surface_is_it'] + e['pixels_whose_first_surface_is_a_roof_triangle_seen_from_behind'] for e in AGB) == 0
HH = HE['hard_edges']; HN = HE['normals']['turned_over_0.1_deg']; H5 = HE['normals']['turned_over_5.0_deg']
assert HN['not_moved_east_of_x_6_5_edges_from_an_edge_hard_in_one_kit_only_0_1_2_3plus'][3] == 0
FW, FC = J('frames_why.json')['views'], J('frames_changed.json')['colour']
unseen_max = max(FC[v]['max'] for v, w in FW.items() if w['share_on_P01-W_or_the_moved_roof'] == 0)   # views whose rays never meet the bend
FSB = [e for e in FSS['seen_from_behind_each'] if e['pixels_in_its_screen_box'] is not None]
assert sum(e['pixels_whose_first_surface_is_it'] + e['pixels_whose_first_surface_is_a_roof_triangle_seen_from_behind'] for e in FSB) == 0
notes = [
    (8, 10, f"Since step 8 the roof's rim bend over P01-W (plate01_roof_bend.py) fades out over y {RW['span_along_m'][1]:.1f}-{RW['span_along_m'][1] + RW['fade_m']:.1f}, "
            f"over P01-NW, and its face line runs onto P01-NW's top for {(FL['onto_the_neighbours_top'][0][1] - FL['onto_the_neighbours_top'][0][0]) * 100:.0f} cm at "
            f"y {FL['onto_the_neighbours_top'][0][0]}-{FL['onto_the_neighbours_top'][0][1]} ({f1(FL['neighbours_top_m_min_max'][0])}-{f1(FL['neighbours_top_m_min_max'][1])} m high; "
            f"kit.json rim_bent_onto['P01-W'].face_line). Next to P01-NW, at y {RD['edge_points_plan_y_m'][0]}-{RD['edge_points_plan_y_m'][1]}, the roof's notched west edge "
            f"runs short of P01-W's face, and the bend's reach droop (rule 5) lowers the roof there by up to {f2(RD['droop_at_vertices_m_max'])} m. The west slot that the "
            f"level leak rays leave through is over P01-NW's top: after step 8, {len(op)} rows of 0.25 m at y {op[0]['y']}-{op[-1]['y']} are open west of x 2.75, where "
            f"P01-NW's top ({f2(min(r['wall_top_max_m'] for r in op))}-{f2(max(r['wall_top_max_m'] for r in op))} m) is {f2(min(r['open_band_m'] for r in op))}-"
            f"{f2(max(r['open_band_m'] for r in op))} m below the roof's lowest underside (evidence/step_008/west_slot.json). When P01-NW comes down to true "
            "proportions its own bend takes over the north fade and the slot: export again, then run make/sections.py at y 15.5-18, make/west_slot.py and the "
            f"leak test (level rays given to P01-NW after step 8: {lv(LA, 'P01-NW')}; step 30)."),
    (8, 12, f"Since step 8 the roof's rim bend over P01-W fades out over y {RW['span_along_m'][0] - RW['fade_m']:.1f}-{RW['span_along_m'][0]:.1f}, over P01-SW. "
            f"Where the fade starts, P01-W's face-top cell at x {WS['cells_after'][0]['x']}, y {WS['cells_after'][0]['y']} has the roof's underside "
            f"{f2(WS['cells_after'][0]['gap_m'])} m above its top (evidence/step_008/west_seal_cells.json). With the roof lowered over P01-SW by the fade, the share of "
            f"P01-SW's inner wall cells that the roof meets within 0.25 m rose from {LB['roof_seal']['by_piece']['P01-SW']['meets_within_0_25m']} to "
            f"{LA['roof_seal']['by_piece']['P01-SW']['meets_within_0_25m']} (leaks.json roof_seal.by_piece). Seen from outside (V_aerial; "
            "evidence/step_008/aerial_west_edge.jpg), P01-SW's stretched top now stands above the roof's top where the bend lowered it (its south fade, and the span's south end north of it): on a 0.1 m grid, in "
            f"{SWA['cells_under_the_roof_whose_wall_top_stands_above_the_roofs_top']} cells at x {SWA['x_m'][0]}-{SWA['x_m'][1]}, y {SWA['y_m'][0]}-{SWA['y_m'][1]}, "
            f"by up to {SWA['wall_top_over_the_roofs_top_m_max']} m (before: {SWB['cells_under_the_roof_whose_wall_top_stands_above_the_roofs_top']} cells, up to "
            f"{SWB['wall_top_over_the_roofs_top_m_max']} m; sw_top_over_roof.json), all 0.59 m or more outside the room's plan outline. When P01-SW comes down to true proportions, its own bend "
            "takes over this stretch, as it will at P01-S's west fade (the step 7 note): export again, then check the sections at y 8-9 (make/sections.py), "
            "P01-W's cells there (make/west_seal_cells.py) and P01-SW's top against the roof's (make/sw_top_over_roof.py)."),
    (8, 21, "The scorecard's seam figure is a plan measure: plate01_tripo_kit.seams counts the metres of the tile line where one side's fitted footprint is wall "
            "and the other side's is open floor, on the grids the builder fits before it brings a wall to true proportions. So step 8 did not move it: "
            f"P01-W|P01-NW reads {seam(SB, 'P01-W|P01-NW')} m before and {seam(SA, 'P01-W|P01-NW')} after (scorecard_*.json structure.seams_m). What step 8 did "
            "change at that seam is the height: P01-W's top came down from 7.59 to 5.41 m, while P01-NW keeps its height until step 10, and the roof's bend over "
            f"P01-W fades out over P01-NW (y {RW['span_along_m'][1]:.1f}-{RW['span_along_m'][1] + RW['fade_m']:.1f}). Read the seam, and the wall tops on both sides of "
            "it, after step 10."),
    (8, 25, f"As for the W|NW seam (step 21): the scorecard's seam measure is made on the plan footprints before the rescale, so P01-SW|P01-W reads "
            f"{seam(SB, 'P01-SW|P01-W')} m before step 8 and {seam(SA, 'P01-SW|P01-W')} after. At that seam P01-W's top is now 5.41 m (7.59 before), P01-SW keeps "
            f"its height until step 12, and the roof's bend over P01-W fades out over P01-SW (y {RW['span_along_m'][0] - RW['fade_m']:.1f}-{RW['span_along_m'][0]:.1f}). "
            "Read the seam, and the wall tops on both sides of it, after step 12."),
    (8, 30, f"Level leak rays went from {SB['structure']['level_leak_rays']} to {SA['structure']['level_leak_rays']} at step 8 (given to P01-NW {lv(LB, 'P01-NW')} -> "
            f"{lv(LA, 'P01-NW')}, to P01-W {lv(LB, 'P01-W')} -> {lv(LA, 'P01-W')}). All of them leave through the west slot: they cross the room's outline at x "
            f"{min(wgx)}-{max(wgx)}, y {min(wgy)}-{max(wgy)}, {min(wgz)}-{max(wgz)} m up (evidence/step_008/leaks_after.json wall_gaps). make/west_slot.py reads the "
            f"slot row by row west of x 2.75 (west_slot.json): after step 8, {len(op)} rows of 0.25 m at y {op[0]['y']}-{op[-1]['y']} are open ({len(opb)} at y "
            f"{opb[0]['y']}-{opb[-1]['y']} before), all over P01-NW's top ({f2(min(r['wall_top_max_m'] for r in op))}-{f2(max(r['wall_top_max_m'] for r in op))} m), "
            f"under the roof's lowest underside ({f2(min(r['roof_underside_min_m'] for r in op))}-{f2(max(r['roof_underside_min_m'] for r in op))} m), open by "
            f"{f2(min(r['open_band_m'] for r in op))}-{f2(max(r['open_band_m'] for r in op))} m. Step 10 lowers P01-NW's top and bends the roof onto it: run "
            "make/west_slot.py and the leak test again then."),
    (8, 32, "The leak test's roof seal (plate01_kit_leaks.py) takes every cell whose top is under 1.6 m for floor, outside the room as well as in it. So it counts "
            "two cells of P01-W's top at x 0.625, y 14.875 and 15.125 (2 m behind the plan line, beside the foot of the wall's back face) as inner wall cells with "
            f"no roof over them, before step 8 and after; and since step 8 it counts {fw['cells_only_after']} cells at x {fw['only_after_x_y_m'][0][0]}, y "
            f"{fw['only_after_x_y_m'][1][0]}-{fw['only_after_x_y_m'][1][1]}, {fw['only_after_distance_from_the_room_outline_m_min_max'][0]} m outside the room at the "
            f"foot of that back face, as floor without roof ({fw['the_leak_test_gives_m2_before_after'][0]} -> {fw['the_leak_test_gives_m2_before_after'][1]} m2): the "
            "roof's rim now stops inside P01-W's back face. With the floor taken only inside the plan outline, no inner wall cell has no roof over it "
            f"({inside['with_no_roof_over_them']} of {inside['inner_wall_cells']}; evidence/step_008/roof_seal_room.json, make/roof_seal_room.py). With the leak "
            f"test's own rule, {lt['with_no_roof_over_them']} of {lt['inner_wall_cells']} inner wall cells ({LA['roof_seal']['no_roof_over_the_wall']:.3f}) have none "
            "after step 8: " + ', '.join(f'{p} {n}' for n, p in by_nr) + ". When the seal is the target (at most 5%), say which floor rule it is measured with."),
    (8, 33, "Since step 8 the roof's west side is bent down behind P01-W's face: the rim goes down the S into the wall's body and is let back out toward the "
            "wall's back edge, stopping more than 0.1 m inside its back face (rules 6 and 7 of plate01_roof_bend.py). From outside (V_aerial; "
            f"evidence/step_008/aerial_west_edge.jpg) the roof's top dips along its west edge. Of P01-W's {TW(WT['after'], 'cells')} top cells above 3 m (0.25 m "
            f"grid), {nrW['no_roof_surface']} have no roof surface over or under them, under the roof's notch at x {f1(nrW['no_roof_surface_x_m'][0])}-"
            f"{f1(nrW['no_roof_surface_x_m'][1])}, y {f1(nrW['no_roof_surface_y_m'][0])}-{f1(nrW['no_roof_surface_y_m'][1])} ({nrWb['no_roof_surface']} before), and "
            f"{TW(WT['after'], 'roof_under_the_wall_top')} have the roof only below their top, inside the wall's body ({TW(WT['before'], 'roof_under_the_wall_top')} "
            f"before; wall_top_cover.json). The bend turns {M['triangles_turned_over']} roof triangles over ({M['triangles_turned_over_in_the_room']} in the room) and "
            f"folds {M['triangles_folded']}, none in the room. No view sees a folded one, and none of the turned-over ones is seen from behind; of the "
            f"{AG['triangles']} triangles that turn against their neighbours, the one the point test sees from behind is the first surface at none of the "
            f"{sum(e['pixels_in_its_screen_box'] for e in AGB)} pixels round it in the {len(AGB)} views that see it (folds_seen.json). When the roof is made whole, "
            "give it a clean edge over P01-W's top, and close the notch."),
    (8, 35, f"The scorecard's median wall-top gap went from {SB['structure']['median_wall_top_gap_m']} to {SA['structure']['median_wall_top_gap_m']} m at step 8. "
            f"Along P01-W the leak test's rim measure reads a gap under the roof on {sum(map(gap, RA_))} of its {len(RA_)} samples ({sum(map(gap, RB_))} before; "
            f"rim.by_piece 'P01-W' gap_under_roof_m {LB['rim']['by_piece']['P01-W']['gap_under_roof_m']} -> {LA['rim']['by_piece']['P01-W']['gap_under_roof_m']}). "
            f"Where the plan line bulges round P01-W's ledges (y 7.98-11.0 and 14.95-15.44), the highest top within 0.6 m of the line is a ledge, "
            f"{f2(min(s['wall_top'] for s in bulge))}-{f2(max(s['wall_top'] for s in bulge))} m high, under the room's ceiling; at y 11.16-14.75 the roof's "
            f"underside on the line, or 0.5 m inside it, is {f2(min(gm))}-{f2(max(gm))} m above the face's top, where the S is still coming down. The bend's own "
            f"measure finds the underside below the wall's top within 25 cm behind the face in all {M['face_columns']} columns. Of P01-W's inner wall cells, "
            f"{ft['meet']} of the {ft['cells']} on the face's top meet the roof within 0.25 m, and {lg['meet']} of its {lg['cells']} ledge cells do (their gaps "
            f"{lg['gap_m_p10_p50_p90'][0]}-{lg['gap_m_p10_p50_p90'][2]} m, p10-p90; evidence/step_008/west_seal_cells.json). The ledges are rock steps that stand in "
            "the plan's room in front of the face, not the wall's top: when the wall tops are made to meet the roof, decide whether they count."),
    (8, 37, f"The 200 random views (step 4's extra_shots.json) have {T2['now']['pinholes']} pinholes after step 8 ({T2['step_7']['pinholes']} at step 7, "
            f"{T2['step_4']['pinholes']} at step 4): {T2['now']['pinholes_through_a_piece']} through a piece, {T2['now']['pinholes_between_pieces']} between pieces, "
            f"{T2['now']['pinholes_at_a_surface_edge']} at a surface edge (evidence/step_008/trace_200_compare.json, make/trace200_compare.py). When the ceiling is "
            "closed at the edges, trace these views again and compare."),
    (8, 51, f"P01-ROOF's texel density reads {dens(SA, 'P01-ROOF')} px/m after step 8 ({dens(SB, 'P01-ROOF')} before, "
            f"{dens(SA, 'P01-ROOF') / dens(S0, 'P01-ROOF'):.2f}x its 0% value): the bend over P01-W adds "
            f"{TX['whole_roof']['area_m2_before_after'][1] - TX['whole_roof']['area_m2_before_after'][0]:.1f} m2 of surface "
            f"({TX['whole_roof']['area_m2_before_after'][0]:,.1f} -> {TX['whole_roof']['area_m2_before_after'][1]:,.1f} m2) under the same map. Over the ceiling "
            f"players see (the room, facing down) the density is {TX['in_the_room_facing_down']['texel_density_px_per_m_before_after'][0]} px/m before and "
            f"{TX['in_the_room_facing_down']['texel_density_px_per_m_before_after'][1]} after; the added surface is on the roof's top and on its underside outside "
            f"the room (evidence/step_008/roof_texels.json, make/roof_texels.py). P01-W reads {dens(SA, 'P01-W')} px/m ({dens(SB, 'P01-W')} before, "
            f"{dens(SA, 'P01-W') / dens(S0, 'P01-W'):.2f}x its 0% value): its surface shrank from {SB['pieces']['P01-W']['area_m2']} to "
            f"{SA['pieces']['P01-W']['area_m2']} m2 with its height."),
    (8, 96, f"Headroom since step 8 (evidence/step_008/headroom.json, make/headroom.py): reachable cells under 2.1 m {HC['reachable_cells_under_2_1_m_before']} -> "
            f"{HC['reachable_cells_under_2_1_m_after']}. Over the {HC['cells']} reachable cells whose headroom changed ({HC['lower_after']} lower), the lowest is "
            f"{HC['headroom_after_m_min']} m at x {HC['lowest_at_x_y_before_after_m'][0]}, y {HC['lowest_at_x_y_before_after_m'][1]}, under the roof's bent rim "
            f"({HC['lowest_at_x_y_before_after_m'][2]} m before). On the render walk grid {NL['cells']} cells (x {NL['x'][0]}-{NL['x'][1]}, y {NL['y'][0]}-{NL['y'][1]}) "
            "are no longer reachable: they lie under an overhang of P01-W's ledge in the south bulge, which came down with the wall to under the walk grid's 1.8 m "
            f"of headroom, so the grid reads the ledge's top ({NL['ground_m_min_p50_max'][0]}-{NL['ground_m_min_p50_max'][2]} m) as their ground (route.json). "
            f"{NR['cells']} cells (x {NR['x'][0]}-{NR['x'][1]}, y {NR['y'][0]}-{NR['y'][1]}) became reachable: P01-W's lowest ledges, "
            f"{NR['ground_m_min_p50_max'][0]}-{NR['ground_m_min_p50_max'][2]} m high. Re-measure at each wall step."),
    (8, 10, f"The roof's hard-edge budget (evidence/step_008/roof_hard_edges.json, make/roof_hard_edges.py). The builder shades each piece with a "
            f"budget of hard edges, plate01_creases.HARD_SHARE of its interior edges ({HH['budget']:,} of P01-ROOF's {HH['interior_edges']:,}), spent "
            "over the whole piece where splitting a crease removes the most shading error. The bend over P01-W made new sharp creases on the roof's west "
            f"side, and took {HH['east_of_x_6_5_hard_only_before']['edges']} hard edges from its east part (west of x 6.5: {HH['hard_west_of_x_6_5_before_after'][0]} -> "
            f"{HH['hard_west_of_x_6_5_before_after'][1]}; east: {HH['hard_east_of_x_6_5_before_after'][0]:,} -> {HH['hard_east_of_x_6_5_before_after'][1]:,}). So "
            f"{HN['not_moved_east_of_x_6_5']:,} roof corners east of x 6.5 that did not move turned by more than 0.1 degrees ({H5['not_moved_east_of_x_6_5']:,} by "
            f"more than 5), all within two edges of an edge hard in one kit only; the frames of the views whose rays never meet the bend changed by at most "
            f"{unseen_max} levels at a pixel (frames_changed.json, frames_why.json). Every bend to come moves the budget again. When P01-NW is bent, run make/roof_hard_edges.py on its kit, and decide whether to keep "
            "the budget by part of the roof (the bent rim and the rest), so that a bend changes the shading only where it bends."),
    (8, 27, f"Step 7's note on the {FSS['seen_from_behind_from_any_view']} turned-over roof triangles over P01-SE's south back rim that are seen from behind: "
            "since step 8, make/folds_seen.py also casts a ray through every pixel round each triangle the point test sees from behind (its screen box with "
            f"a 1 px margin). In the {len(set(e['view'] for e in FSB))} views that see one, none of them is the first surface at any of the "
            f"{sum(e['pixels_in_its_screen_box'] for e in FSB):,} pixels round them, and no roof triangle is met from behind at any "
            "(evidence/step_008/folds_seen_P01-S.json): the viewer shows no hole there. Run it again when P01-S and P01-SE are bent to meet."),
]
r = R.load(); have = {(c['from_step'], c['for_step'], c['note']) for c in r['carried']}; n = 0
for f, t, note in notes:
    if (f, t, note) not in have: r['carried'].append({'from_step': f, 'for_step': t, 'note': note}); n += 1
    print(t, ':', note, '\n')
if '--dry' in sys.argv: print('dry run: nothing written'); sys.exit(0)
R.save(r); R.readme(r); print('added', n, 'notes')
