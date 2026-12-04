#!/usr/bin/env python3
"""Road step 9: what this step changed that later steps will meet, carried to them in road.json's 'carried' list (once; a note already
there is skipped). The figures are read from the step 9 evidence files (and step 8's 200-view trace, to compare with), and the facts
the notes state are asserted on them. One figure is not in an evidence file: the builder's own record of the roof's crease edges
(kit.json shading_normals['P01-ROOF'].creases.crease_edges), 7,068 in the kit before this step (git da057a6) and 6,972 in this
step's kit (git b3e3ff6); it is written in below.
    python3 carry_notes9.py          # add the notes to road.json and the road README
    python3 carry_notes9.py --dry    # print them, write nothing
"""
import json, math, os, re, sys
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown')); import plate01_road as R
J = lambda f: json.load(open(os.path.join(E, f)))
J8 = lambda f: json.load(open(os.path.join(E, '..', 'step_008', f)))
P = 'evidence/step_009/'
f1 = lambda v: f'{v:.1f}'; f2 = lambda v: f'{v:.2f}'; n_ = lambda v: f'{v:,}'
rng = lambda lo, hi, f=f2: f'{f(lo)}-{f(hi)}'

SB, SA = J('scorecard_before.json'), J('scorecard_after.json'); S0 = json.load(open(os.path.join(E, '..', '..', 'scorecard_baseline.json')))
LB, LA = J('leaks_before.json'), J('leaks_after.json')
dens = lambda S, p: S['pieces'][p]['texel_density_px_per_m']
up = lambda L, p: L['rays_out_by_piece']['pieces'].get(p, {}).get('upward_rays_out', 0)
seam = lambda S, k: S['structure']['seams_m'][k]

# 1. the sky hole's shell and the daylight hung from it
HS = J('hole_shell_moves.json')['by_radius']; THB, THA = J('trace_144_before.json')['sky_hole'], J('trace_144_after.json')['sky_hole']
assert THB['sky_hole_m2'] == THA['sky_hole_m2']
LO = J('lit_opening_traced.json'); lb, la = LO['lit_pixels_before_after']; LOB = LO['lit_only_before']
assert LOB['pixels'] - LOB['see_the_same_point_in_both_kits'] == LOB['hit_nearer_after_by_over_1_cm'] + LOB['hit_farther_after_by_over_1_cm']
AM = J('art_match_change.json')['by_surface']['sky hole']
NV = J('never_views_light.json'); NVv = NV['views']; NVpx = [w['changed_over_24_px'] for w in NVv.values()]
assert len(NVv) == NV['of_them_changed_over_24_levels'] and NV['changed_pixels_total']['in_a_beam_or_a_spot_cone'] == NV['changed_pixels_total']['pixels']
FLOOR5 = ['P_F1', 'W13S', 'W14S', 'W15S', 'W18S']
for v in FLOOR5:   # those five on the floor at x 7.9-10.2, y 7.9-10.2, round the shell's shadow from the sky spot
    X = NVv[v]['changed']['hit_points_extent_m']; assert X['x'][0] >= 7.9 and X['x'][1] <= 10.2 and X['y'][0] >= 7.85 and X['y'][1] <= 10.2 and X['z'][1] <= 0.22
GS = J('gone_sky_traced.json'); NS = J('new_sky_traced.json')
assert sorted(NS['views']) == ['U1', 'U6'] and NS['leave_after_by_piece_px'] == {'P01-ROOF': NS['new_px']}
SKY_A = J('sky_144_after.json')['views']; assert all(SKY_A[v]['outside_sky_hole_px'] == 0 for v in NS['views'])   # all sky through the hole
T9, T8 = J('trace_200_after.json')['views'], J8('trace_200_after.json')['views']
dh = {v: T9[v].get('between_through_sky_hole_px', 0) - T8.get(v, {}).get('between_through_sky_hole_px', 0) for v in T9}
hup, hdn = [x for x in dh.values() if x > 0], [x for x in dh.values() if x < 0]
x166 = (T8['X166'].get('between_through_sky_hole_px', 0), T9['X166'].get('between_through_sky_hole_px', 0))

# 2-3. the slide, the room height at P01-E, the hollows
CELLS = {tuple(map(int, re.findall(r'\d+', k)))[::2]: v['median_move_x_y_z_m'] for k, v in J('roof_moves_by_part.json')['ceiling_inside_the_outline_by_2_m_cell'].items()}
mx = lambda f: [v[0] for (x, y), v in CELLS.items() if f(x, y)]
NEq = mx(lambda x, y: 10 <= x < 22 and 16 <= y < 22); NWq = mx(lambda x, y: 4 <= x < 8 and 16 <= y < 22)
zbig = {k: v[2] for k, v in CELLS.items() if 2 <= k[0] < 18 and abs(v[2]) > 0.09}; assert list(zbig) == [(6, 20)]
CS = J('ceiling_slide_check.json')['1_5_m_or_more_in']['after_minus_before_at_the_cell_abs_m_p50_p90_max']
CF = J('ceiling_over_floor.json'); C15 = lambda t: CF[t]['1_5_m_or_more_inside_the_plan_line']['ceiling_m_min']
U6 = lambda t: CF[t]['inside_the_plan_outline']['under_6_m']['cells']
NL = CF['between_the_kits']['floor_cells_under_6_m_after_and_not_before']; NLi = NL['inside_the_plan_outline']
NLc = [c for c in NL['list_x_y_ceiling_after_before_top_after_in_from_the_line'] if c[5] > 0]; assert len(NLc) == NLi['cells']
NLslot = [c for c in NLc if c[3] is None]
sec = lambda f, cut: re.search(rf'^{re.escape(cut)}: plan line at ([\d.]+), underside ([^;]+);', open(os.path.join(E, f)).read(), re.M).groups()
y15a, y15b = sec('sections_profile_after.txt', 'y = 15.0'), sec('sections_profile_before.txt', 'y = 15.0'); assert y15b[1].startswith('none')

# 4. the rim drawn onto P01-E's face
DR = J('roof_draw_record.json')['P01-NE']; CR = DR['targets']['channel_rows_y']
RS = J('roof_seal_room.json'); RSe = [c for c in RS['inner_wall_cells_whose_roof_changed']['none_before_roof_after'] if c['piece']['after'] == 'P01-E']
assert RS['summary']['cells_that_lost_their_roof'] == 0 and RS['summary']['no_roof_by_rule_before_after']['floor_inside_the_room_outline'] == [0, 0]
Ec, Es = RS['after']['the_leak_test_gives']['by_piece_inner_cells_and_no_roof_share']['P01-E']; Enone = round(Ec * Es)
prof = open(os.path.join(E, 'sections_profile_after.txt')).read().split('== y = 15.0')[1].split('==')[0]
meet = [(float(m.group(1)), float(m.group(2)), float(m.group(3))) for m in re.finditer(r'^\s*([\d.]+) in\s+-?[\d.]+\s+roof ([\d.]+)[^\n]*E top ([\d.]+)$', prof, re.M) if float(m.group(3)) > 7]
mx_, mz, mt = meet[0]   # the first sample going east where P01-E's top stands: the rim's lowest surface there, and the top

# 5. the roof over and behind P01-NE's top
NEt = RS['after']['the_roof_over_each_true_proportion_walls_top']['P01-NE']; NEtb = RS['before']['the_roof_over_each_true_proportion_walls_top']['P01-NE']
RB = J('roof_behind_ne.json'); RBa, RBb = RB['after'], RB['before']
OAn = RBa['open_air_by_1_m_band_along_the_face']['open_air_no_piece_in_its_line']['behind_the_north_face']
UR = {k: w for k, w in RBa['open_air_by_1_m_band_along_the_face']['open_air_under_rock']['behind_the_east_face'].items() if int(k.split('_')[1]) >= 17}
URn = sum(w['cells'] for w in UR.values()); URx = [min(w['x_m'][0] for w in UR.values()), max(w['x_m'][1] for w in UR.values())]
URy = [min(w['y_m'][0] for w in UR.values()), max(w['y_m'][1] for w in UR.values())]; URz = [min(w['z_m'][0] for w in UR.values()), max(w['z_m'][1] for w in UR.values())]
SE, SEb = RBa['by_part']['behind_the_east_face']['open_air_no_piece_in_its_line'], RBb['by_part']['behind_the_east_face']['open_air_no_piece_in_its_line']
U5 = GS['views']['U5']; U5r = U5['hit_after_through_the_centre']['P01-ROOF']
FS = J('folds_seen.json'); FT = FS['turned_over_by_this_step']; FTc = FT['centroids_x_y_z_min_max']
assert FT['within_0_6_m_of_the_outline_or_inside'] == 0 and FS['seen_from_behind_from_any_view']['turned_over_by_this_step'] == 0
def cut166(f):   # x = 16.6: per sample y, the roof's highest surface and P01-NE's top
    t = open(os.path.join(E, f)).read().split('== x = 16.6')[1].split('==')[0]
    return {float(m.group(1)): (max(map(float, m.group(2).split(','))), float(m.group(3)))
            for m in re.finditer(r'^\s*([\d.]+) in\s+-?[\d.]+\s+roof ([\d.,]+)\s+NE top (-?[\d.]+)', t, re.M)}
ca, cb = cut166('sections_profile_after.txt'), cut166('sections_profile_before.txt')
ov = sorted(y for y in ca if y in cb and ca[y][1] > 3 and ca[y][0] > ca[y][1] and cb[y][0] < cb[y][1])   # above P01-NE's top now, inside its rock before
assert ov and ov[-1] == max(ca) and all(y in ov for y in ca if ov[0] <= y <= ov[-1])   # one band, out to the roof's last sample on the cut
ovd = [ca[y][0] - ca[y][1] for y in ov]; ovt = [ca[y][1] for y in ov]; ovb = [cb[y][1] for y in ov]

# 6. the NE bench
BX = J('bench_reach.json')['boxes']; BT, BS, BZ = BX["step 6's note: the bench top"], BX["step 6's note: the bench's south step"], BX["the scorecard's bench_NE zone"]
NF = J('ne_faces_ledges.json'); LDa, LDb = NF['after']['ledges_inside_the_plan_outline'], NF['before']['ledges_inside_the_plan_outline']
RT = J('route.json')['newly_reachable_on_the_render_grid']
bench = lambda S: S['plan_heights_m']['bench_NE (plan 0.5)']
assert BT['before']['reachable'] == 1 and BT['before']['ground_of_reachable_m_p10_p50_p90'][2] < 0.1 and BT['before']['ground_of_walkable_m_p10_p50_p90'][0] > 1.3
both = lambda a, b, u=' m': f'{a}{u} in both kits' if a == b else f'{a}{u} before and {b}{u} after'

# 7. the hard-edge budget
HE = J('roof_hard_edges.json'); HH = HE['hard_edges']; HN = HE['normals']['turned_over_0.1_deg']; H5 = HE['normals']['turned_over_5.0_deg']
odd = HN['none_of_these_each_x_y_z_turn_deg_and_edges_from_a_hard_edge_change_a_move_a_crease_change_a_small_move']
assert len(odd) == HN['not_moved_none_of_these'] and len({tuple(o) for o in odd}) == 1
CREASES_RECORDED = (7068, 6972)   # kit.json shading_normals['P01-ROOF'].creases.crease_edges, kits da057a6 and b3e3ff6

# 8. P01-NW
SM = J('seal_meets_changed.json')['by_piece']['P01-NW']['meet_before_after']
rimgap = lambda L, p: L['rim']['by_piece'][p]['gap_under_roof_m']

# 9. texel density
TX = J('roof_texels.json')['classes']; TS = J('texel_stretch_P01-NE.json')['after']
ST = J('roof_moves_by_part.json'); SE13 = ST['ceiling_edges_inside_the_outline']['over_1_3']
T15 = ST['ceiling_triangles_inside_the_outline_by_their_most_stretched_edge']['over_1.5']

# 10. the walking match
WM = J('walk_match_cells.json'); WA = WM['off_only_after']; WL = WA['list']
wnew = [c for c in WL if not c['reachable_before']]; wold = [c for c in WL if c['reachable_before']]
wfoot = [c for c in wold if c['render_ground_moved']]; wfloor = [c for c in wold if not c['render_ground_moved']]
assert len(wnew) == WA['of_them_newly_reachable'] and len(wnew) + len(wfoot) + len(wfloor) == WA['cells']
assert all(-0.12 < c['render_ground_before_after_m'][0] < c['render_ground_before_after_m'][1] < 0 for c in wfoot)   # rock just under the floor, come up
assert all(c['render_ground_before_after_m'][1] < 0.05 and c['collision_ground_before_after_m'][1] > c['render_ground_before_after_m'][1] + 0.3 for c in wfloor)
woff = lambda c: abs(c['collision_ground_before_after_m'][1] - c['render_ground_before_after_m'][1])
wover = [c for c in wnew if c['collision_ground_before_after_m'][1] > c['render_ground_before_after_m'][1] + 3]; assert len(wover) == 1; wo = wover[0]
wrest = [woff(c) for c in wnew if c is not wo]

# 11. pinholes
TA, TB = J('trace_144_after.json'), J('trace_144_before.json'); TC = J('trace_200_compare.json'); P2 = J('pinholes_200_sky.json')
left = {v: w['pinhole_list'] for v, w in TA['views'].items() if w.get('pinholes')}
assert P2['new']['px'] == P2['new']['px_through_the_sky_hole'] and TC['now']['pinholes_through_a_piece'] == 0
newv = {}
for p in P2['new']['pinholes']: newv.setdefault(p['view'], 0); newv[p['view']] += 1

# 12-15. the rim measure, the floor rule, headroom, the joints
FW = RS['summary']['floor_without_roof']
HR = J('headroom.json')['changed_and_reachable_after']; HRn = HR['reachable_and_under_2_1_m_after_not_before']
assert all(c['under_after'] == 'P01-NE' and c['reachable_before'] is False for c in HRn)
SV = J('strata_in_view.json')['views']; SS = J('same_shape.json')['pieces']['P01-NE']['rescaled_about_the_floor']; ft = lambda k: sum(w['rays_that_see_another_piece']['from_to'].get(k, 0) for w in SV.values())

notes = [
    (9, 38, f"Since step 9 the roof's shell round the sky hole has moved. Rule 8 (plate01_roof_draw.py) holds the roof within 0.45 m of the hole's "
            f"opening, so the opening is the same ({THA['sky_hole_m2']} m2), but not the shell that flares out above it: within 2.8 m of the hole's centre it "
            f"moved by at most {f1(HS['within_2.8_m']['largest_move_mm'])} mm, within 3.5 m by up to {f2(HS['within_3.5_m']['largest_move_mm'] / 1000)} m and "
            f"within 4.5 m by up to {f2(HS['within_4.5_m']['largest_move_mm'] / 1000)} m ({P}hole_shell_moves.json); the trace's lid came down from "
            f"{THB['lid_height_m']} to {THA['lid_height_m']} m. From the plate camera, the lit opening seen through the hole lost {100 * (1 - la / lb):.1f}% of "
            f"its pixels: {n_(LOB['pixels'] - LOB['see_the_same_point_in_both_kits'])} of the {n_(LOB['pixels'])} lit only before see another point after the "
            f"step, {n_(LOB['hit_nearer_after_by_over_1_cm'])} of them a nearer one, on the shell's near side, where they saw the shaft's lit far wall "
            f"({P}lit_opening_traced.json). The art match went from {SB['art_match']['weighted_dE']} to {SA['art_match']['weighted_dE']}, its sky-hole surface "
            f"from {AM['art_match_dL_dE_before'][1]} to {AM['art_match_dL_dE_after'][1]} ({P}art_match_change.json). kit.json sky_hole.top, which the builder "
            f"takes from the roof's highest vertex near the hole, came down from {NV['sky_hole_top_m_before_after'][0]} to {NV['sky_hole_top_m_before_after'][1]} m, "
            f"and the viewer's daylight hangs from it: {len(NVv)} audit views that never see P01-NE or the moved roof changed by up to "
            f"{max(w['largest_change_levels'] for w in NVv.values())} levels on {n_(min(NVpx))}-{n_(max(NVpx))} pixels, all in a spot's cone or through a beam; "
            f"in {len(FLOOR5)} of them on the floor at x 7.9-10.2, y 7.9-10.2, round the edge of the shell's shadow from the sky spot ({P}never_views_light.json). "
            f"In the up views, the {GS['views']['U2']['gone_px']} background pixels U2 lost now see the shell ({P}gone_sky_traced.json), and U1 and U6 have "
            f"{NS['new_px']} new ones, sky through the hole at the shell's edge ({P}new_sky_traced.json). In step 4's 200 random views, sky through the hole "
            f"rose by {n_(sum(hup))} px in {len(hup)} views (X166 {x166[0]} -> {x166[1]}) and fell by {n_(-sum(hdn))} in {len(hdn)} ({P}trace_200_after.json "
            "against evidence/step_008/trace_200_after.json, between_through_sky_hole_px). When the sky hole is reshaped from the plate camera: rebuild the "
            "shell with the opening, and decide whether the daylight should hang from a fixed sky position rather than from the roof's highest vertex."),
    (9, 34, f"Since step 9 the ceiling over the room's north-east has slid east: rule 8 (plate01_roof_draw.py) draws the roof's rim out over P01-NE and, "
            "where nothing holds the roof in plan, moves it as a whole rather than stretching it. The median eastward move of the ceiling's triangles per 2 m "
            f"cell is {rng(min(NEq), max(NEq))} m over x 10-22, y 16-22 ({P}roof_moves_by_part.json), and its height held within 9 cm per cell over x 2-18, "
            f"except at x 6-8, y 20-22 ({f2(zbig[(6, 20)])} m). Over a fixed floor cell 1.5 m or more in from the plan wall line, the ceiling's height changed by "
            f"{CS[0]:.3f}/{CS[1]:.3f}/{CS[2]:.3f} m (p50/p90/max) as its hollows slid past ({P}ceiling_slide_check.json); the lowest there is {C15('after')} m "
            f"({C15('before')} before; {P}ceiling_over_floor.json). Inside the outline, {NLi['cells']} more floor cells have a ceiling under 6 m "
            f"({U6('after')} against {U6('before')}), at x {rng(*NLi['x_m'], f=lambda v: f'{v:.3f}')}, y {rng(*NLi['y_m'], f=lambda v: f'{v:.3f}')}, "
            f"{rng(*NLi['in_from_the_plan_wall_line_m_min_max'])} m in from the line, {rng(min(c[2] for c in NLc), max(c[2] for c in NLc))} m: the rim brought "
            f"down onto P01-E's face ({len(NLslot)} of them had no roof over them before). The cut at y 15 reads {y15a[1]} m at the plan line (x {y15a[0]}), "
            f"where there was no roof before ({P}sections_profile_after.txt, _before.txt). When the ceiling is brought to plan height, measure it on this "
            "kit and over fixed floor cells (make/ceiling_slide_check.py)."),
    (9, 39, f"Since step 9 the ceiling's hollows and lobes over the room's north-east stand up to {f1(max(NEq))} m further east than before: the draw "
            f"(plate01_roof_draw.py) moved the ceiling there as a whole, keeping its shapes (median eastward move per 2 m cell {rng(min(NEq), max(NEq))} m "
            f"over x 10-22, y 16-22; {P}roof_moves_by_part.json). Count the hollows on this kit, and compare them with the painting from the plate camera "
            "where they are now."),
    (9, 11, f"Since step 9 the roof's rim is drawn onto P01-E's face. On the rows where P01-E's face is the first wall the draw meets going east "
            f"(y {CR[0]}-{CR[1]}: the draw's record of its rows, {P}roof_draw_record.json, P01-NE.targets, copied from kit.json pieces.P01-ROOF.rim_bent_onto), rule 8 moves the rim to 0.15 m past the "
            "face and does not drop it, because P01-E's top stands above the roof there: at y 15 the rim meets the face at "
            f"{mz} m under a {mt} m top (x {mx_}; {P}sections_profile_after.txt). The slot that was open between the roof's old edge and P01-E's face is "
            f"closed: its {len(RSe)} inner wall cells (x {rng(min(c['x'] for c in RSe), max(c['x'] for c in RSe), f=lambda v: f'{v:.3f}')}, "
            f"y {rng(min(c['y'] for c in RSe), max(c['y'] for c in RSe), f=lambda v: f'{v:.3f}')}, tops {rng(min(c['top_m']['after'] for c in RSe), max(c['top_m']['after'] for c in RSe))} m) "
            f"have the roof over them now, {rng(min(c['roof_m']['after'] for c in RSe), max(c['roof_m']['after'] for c in RSe))} m up, and {Enone} of P01-E's "
            f"{Ec} inner wall cells, all behind the plan line, have none ({P}roof_seal_room.json). P01-E's upward leak rays went {up(LB, 'P01-E')} -> "
            f"{up(LA, 'P01-E')}. P01-E's height-to-width stretch is {SA['pieces']['P01-E']['height_to_width_scale']}: at true proportions its top comes down by "
            "about a sixth, and some of it will be below the rim drawn onto its face. Put P01-E into the draw's walls (plate01_roof_draw.WALLS) so the rim drops "
            "onto its lowered top, and cut sections at y 11-16.5 (make/sections.py, make/sec_profile.py)."),
    (9, 33, f"Since step 9 the roof's rim is drawn only to 0.15 m past P01-NE's faces, so the back of P01-NE's top has no roof surface over it: "
            f"{NEt['no_roof_surface']} cells of 0.25 m ({NEtb['no_roof_surface']} before), {rng(*NEt['no_roof_surface_distance_from_the_room_outline_m_min_max'])} m "
            f"behind the plan line, out of sight from the room ({P}roof_seal_room.json). Behind the north face, "
            f"{RBa['by_part']['behind_the_north_face']['open_air_no_piece_in_its_line']['cells']} cells of 5 cm of roof are in open air "
            f"({OAn['x_14_to_15']['cells']} at x {rng(*OAn['x_14_to_15']['x_m'])}, between P01-N's and P01-NE's tops; "
            f"{OAn['x_21_to_22']['cells'] + OAn['x_22_to_23']['cells']} just past P01-NE's back face at x {rng(OAn['x_21_to_22']['x_m'][0], OAn['x_22_to_23']['x_m'][1])}); "
            f"the drawn rim's end lies in the hollows under the east face's top edge on {URn} cells (x {rng(*URx)}, y {rng(*URy)}, {rng(*URz)} m up), with rock "
            f"above it; the roof's south-east corner past P01-E's back (x {rng(*SE['x_m'])}, y {rng(*SE['y_m'])}) is in open air on {SE['cells']} cells "
            f"({SEb['cells']} before; {P}roof_behind_ne.json); and at x 16.6, from y {f2(ov[0])} to the roof's edge at y {f2(ov[-1])}, the roof's "
            f"top surface now stands {rng(min(ovd), max(ovd))} m above P01-NE's top ({rng(min(ovt), max(ovt))} m), where before it was inside the rock "
            f"(P01-NE's top {rng(min(ovb), max(ovb))} m; {P}sections_profile_after.txt, _before.txt). U5's {U5['gone_px']} background pixels that are gone now end on that corner further south (x "
            f"{rng(*U5r['x'])}, y {rng(*U5r['y'])}, {f1(U5r['z'][0])} m up; {P}gone_sky_traced.json). {FT['triangles']} roof triangles are turned over by this step, "
            f"all behind the north wall line (centroids x {rng(FTc[0][0], FTc[1][0], f=f1)}, y {rng(FTc[0][1], FTc[1][1], f=f1)}), none within 0.6 m of the room, "
            f"none seen from behind from any view ({P}folds_seen.json). When the roof is made whole: close it over P01-NE's top and its corners."),
    (9, 18, f"Since step 9 the NE bench is reachable again ({P}bench_reach.json, plate01_collision_check.reachable on each kit's walk grid). Its top, "
            f"P01-NE's ledge along the north line (x 16.5-22.25, y 20.75-21.75), unreachable since step 6, is reachable on all its {BT['after']['cells']} cells "
            f"(before, only {BT['before']['reachable']} of them, a floor cell at {BT['before']['ground_of_reachable_m_p10_p50_p90'][1]} m), at {'/'.join(map(f2, BT['after']['ground_of_reachable_m_p10_p50_p90']))} m (p10/p50/p90; "
            f"{'/'.join(map(f2, BT['before']['ground_of_walkable_m_p10_p50_p90']))} m before); its south step (x 20.25-20.75, y 14-16) on all its "
            f"{BS['after']['walkable']} walkable cells (0 before), at {f2(BS['after']['ground_of_reachable_m_p10_p50_p90'][1])} m. P01-NE's ledges inside the "
            f"outline are {f2(LDa['top_m_p10_p50_p90'][1])} m at the median ({f2(LDb['top_m_p10_p50_p90'][1])} before; {P}ne_faces_ledges.json), and "
            f"{RT['cells']} cells at its foot and on its ledges became reachable ({P}route.json). The plan's bench is 0.5 m; the scorecard's bench_NE reads "
            f"{both(bench(SB), bench(SA))}, the median of its zone (x 15-19.5, y 19.5-21.5) with the floor in it, which is now reachable on all "
            f"{BZ['after']['reachable']} of its cells ({BZ['before']['reachable']} before)."),
    (9, 10, f"The roof's hard-edge budget moved again at step 9 ({P}roof_hard_edges.json): {HH['hard_in_one_kit_only']} edges are hard in one kit only (the "
            f"budget is {n_(HH['budget'])} in each), and "
            f"{HH['east_of_x_6_5_hard_only_after']['within_3_5_m_of_the_sky_hole_centre'] - HH['east_of_x_6_5_hard_only_before']['within_3_5_m_of_the_sky_hole_centre']} "
            f"more of the budget's edges than before lie within 3.5 m of the sky hole's centre, on the shell that moved. {n_(HN['of_them_not_moved'])} roof corners "
            f"that did not move turned by more than 0.1 degrees ({n_(H5['of_them_not_moved'])} by more than 5). All but {len(odd)} are within reach of a hard-edge "
            f"change, a crease change or a moved position; the {len(odd)} are at one position, ({odd[0][0]:.2f}, {odd[0][1]:.2f}, {odd[0][2]:.2f} m), on the shell, "
            f"turned {odd[0][3]} degrees, {odd[0][4]} edges from the nearest hard-edge change, where the creases found again from the files do not match the "
            f"builder's record (kit.json shading_normals: {n_(CREASES_RECORDED[0])} -> {n_(CREASES_RECORDED[1])} crease edges recorded; "
            f"{n_(HE['found_again']['crease_edges_before_after'][0])} -> {n_(HE['found_again']['crease_edges_before_after'][1])} found). With step 8's note on the "
            "budget: decide whether to keep it by part of the roof, and record the creases the builder used so that they can be checked."),
    (9, 10, f"Step 9's draw also moved the roof over P01-NW's east part: east by {rng(min(NWq), max(NWq))} m over x 4-8, y 16-22, and down "
            f"{f2(-zbig[(6, 20)])} m at x 6-8, y 20-22 (median per 2 m cell; {P}roof_moves_by_part.json). {SM[1] - SM[0]} more of P01-NW's inner wall cells meet "
            f"the roof ({SM[0]} -> {SM[1]}; {P}seal_meets_changed.json), and the leak test's rim measure along it reads {rimgap(LA, 'P01-NW')} m "
            f"({rimgap(LB, 'P01-NW')} before). Step 6's note on P01-N's bend fading out over x 7-10 m inside P01-NW's rock, and step 8's notes on P01-W's north "
            "fade and the west slot, stand: cut the sections on step 9's kit, not step 8's."),
    (9, 51, f"P01-ROOF's texel density reads {dens(SA, 'P01-ROOF')} px/m after step 9 ({dens(SB, 'P01-ROOF')} before, "
            f"{dens(SA, 'P01-ROOF') / dens(S0, 'P01-ROOF'):.2f}x its 0% value): the draw adds "
            f"{TX['whole_roof']['area_m2_before_after'][1] - TX['whole_roof']['area_m2_before_after'][0]:.1f} m2 under the same map. The ceiling players see is "
            f"at {TX['in_the_room_facing_down']['texel_density_px_per_m_before_after'][1]} px/m ({TX['in_the_room_facing_down']['texel_density_px_per_m_before_after'][0]} "
            f"before; {P}roof_texels.json). Where the rim was drawn onto P01-E's and P01-NE's faces, {SE13} of the ceiling's edges are stretched over 1.3x, and "
            f"{T15['triangles']} triangles have an edge over 1.5x, within {T15['in_from_the_plan_wall_line_m_min_max'][1]} m of the east line at x "
            f"{rng(*T15['centroids_before_extent_m']['x'], f=f1)}, y {rng(*T15['centroids_before_extent_m']['y'], f=f1)} ({P}roof_moves_by_part.json). P01-NE's "
            f"vertical texture stretch is {'/'.join(f'{v:.3f}' for v in TS['kit']['vertical_stretch_area_weighted_p25_p50_p75'])} (p25/p50/p75) on its wall faces, against its "
            f"source's {'/'.join(f'{v:.3f}' for v in TS['source']['vertical_stretch_area_weighted_p25_p50_p75'])} ({P}texel_stretch_P01-NE.json): at true proportions its "
            f"texels are still drawn about {TS['kit']['vertical_stretch_area_weighted_p25_p50_p75'][1] / TS['source']['vertical_stretch_area_weighted_p25_p50_p75'][1]:.2f} "
            "times as tall as in the source."),
    (9, 92, f"Step 2's walking match after step 9: {WM['after']['off']} of the {n_(WM['after']['reachable_cells'])} reachable cells are off by more than 5 cm, "
            f"where {WM['after']['allowed_off_at_98_percent']} are allowed ({WM['before']['off']} of {n_(WM['before']['reachable_cells'])} at step 8). The "
            f"{WA['cells']} new ones are all round P01-NE's foot and ledges ({P}walk_match_cells.json, make/walk_match_cells.py): {len(wnew)} "
            f"became reachable at this step (on {len(wrest)} the rebuilt collision reads the ground {rng(min(wrest), max(wrest))} m off the render's; at "
            f"({wo['x']}, {wo['y']}) it closes the space under an overhang that the render walks under, {f2(wo['collision_ground_before_after_m'][1])} m against "
            f"{f2(wo['render_ground_before_after_m'][1])} m), {len(wfoot)} are at P01-NE's foot, where the rock just under the floor came up with the rescale, and "
            f"{len(wfloor)} are floor cells that the rebuilt collision's ledge reaches over. "
            "With step 2's note on the thin margin: look at P01-NE's collision when the margin is the target."),
    (9, 37, f"Pinholes after step 9: in the 144 views {TA['total']['pinholes']} are left ({TB['total']['pinholes']} at step 8): "
            + '; '.join(f"{v}'s {p['px']} px {p['kind']} ({' | '.join(q[0] for q in p['nearest_pieces_mm_at_m'][:2])})" for v, L in left.items() for p in L)
            + f" ({P}trace_144_after.json). In step 4's 200 random views {TC['now']['pinholes']} ({TC['step_8']['pinholes']} at step 8): {P2['new']['count']} are "
            f"new, all sky through the sky hole by the trace's rule, its lid at {P2['new']['sky_hole_lid_z_m']} m (" + ', '.join(f'{n} in {v}' for v, n in newv.items())
            + f"), not gaps between pieces, and {len(P2['gone']['pinholes'])} are gone ({P}pinholes_200_sky.json, trace_200_compare.json)."),
    (9, 35, f"The leak test's rim measure along P01-NE reads {LA['rim']['by_piece']['P01-NE']['gap_under_roof_m']} m in both kits (rim.by_piece 'P01-NE' "
            "gap_under_roof_m): P01-NE's faces stand "
            f"{rng(NF['after']['north_arm_face_behind_the_plan_line_m_min_max'][0], NF['after']['east_arm_face_behind_the_plan_line_m_min_max'][1])} m behind the "
            f"plan line ({P}ne_faces_ledges.json), past the 0.8 m the measure looks, so it measures the room's height over the ledges. The scorecard's median "
            f"wall-top gap went from {SB['structure']['median_wall_top_gap_m']} to {SA['structure']['median_wall_top_gap_m']} m. Decide whether the measure follows "
            "a face set back from the line."),
    (9, 32, f"The leak test's roof seal after step 9 reads {LA['roof_seal']['no_roof_over_the_wall']} "
            f"({RS['after']['made_again_here']['the_leak_test']['with_no_roof_over_them']} of {RS['after']['made_again_here']['the_leak_test']['inner_wall_cells']} "
            "inner wall cells with no roof over them), every one of them behind the plan line; with the floor taken only inside the outline, "
            f"{RS['after']['made_again_here']['floor_inside_the_room_outline']['with_no_roof_over_them']} of "
            f"{RS['after']['made_again_here']['floor_inside_the_room_outline']['inner_wall_cells']}. One floor cell without roof is new, "
            f"({FW['only_after_x_y_m'][0][0]}, {FW['only_after_x_y_m'][1][0]}), {FW['only_after_distance_from_the_room_outline_m_min_max'][0]} m behind the line, at "
            f"the back of P01-NE's north arm ({P}roof_seal_room.json). With step 8's note: say which floor rule the seal is measured with."),
    (9, 96, f"Headroom after step 9 ({P}headroom.json): reachable cells under 2.1 m {HR['reachable_cells_under_2_1_m_before']} -> "
            f"{HR['reachable_cells_under_2_1_m_after']}. The new ones, " + ' and '.join(f"({c['x']}, {c['y']}) at {c['headroom_after_m']} m ({c['headroom_before_m']} before)" for c in HRn)
            + ", are on P01-NE's ledge under its own overhang, which came down with it, and were not reachable before. Re-measure at each wall step."),
    (9, 23, f"At step 9 the scorecard's E | NE seam reads {both(seam(SB, 'P01-E|P01-NE'), seam(SA, 'P01-E|P01-NE'))}: it measures the plan "
            f"footprints, which the step does not move. Where P01-NE came down (its top {f2(SS['height_before_m_max'])} -> {f2(SS['height_after_m_max'])} m; "
            f"{P}same_shape.json), P01-E keeps its height until step 11, and its face now "
            f"shows beside P01-NE: in the {len(SV)} views that see P01-NE, {n_(ft('P01-NE -> P01-E'))} rays that met P01-NE before now meet P01-E "
            f"({P}strata_in_view.json, pieces_changed.jpg). Read the seam, and the wall tops on both sides of it, after step 11."),
    (9, 28, f"Since step 9 P01-N's face shows above P01-NE's lowered ledge: in the {len(SV)} views that see P01-NE, {n_(ft('P01-NE -> P01-N'))} rays that "
            f"met P01-NE before meet P01-N now ({P}strata_in_view.json); in C04 and W27N it is a band at P01-N's east end ({P}pieces_changed.jpg). The scorecard's "
            f"N | NE seam reads {both(seam(SB, 'P01-N|P01-NE'), seam(SA, 'P01-N|P01-NE'))} (plan footprints). Check the step in the wall face at this seam, and at E | NE."),
]
r = R.load(); have = {(c['from_step'], c['for_step'], c['note']) for c in r['carried']}; n = 0
for f, t, note in notes:
    if (f, t, note) not in have: r['carried'].append({'from_step': f, 'for_step': t, 'note': note}); n += 1
    print(t, ':', note, '\n')
if '--dry' in sys.argv: print('dry run: nothing written'); sys.exit(0)
R.save(r); R.readme(r); print('added', n, 'notes')
