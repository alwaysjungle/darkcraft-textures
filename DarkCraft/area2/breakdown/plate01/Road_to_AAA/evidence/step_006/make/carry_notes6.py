#!/usr/bin/env python3
"""Road step 6: what this step changed that later steps will meet, carried to them in road.json's 'carried' list (once; a note already
there is skipped). The figures are read from the step 6 evidence files.
    python3 carry_notes6.py
"""
import json, os, sys
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown')); import plate01_road as R
J = lambda f: json.load(open(os.path.join(E, f)))
RT = J('route.json'); LS = J('leaks_same_origins.json'); SB = J('scorecard_before.json'); SA = J('scorecard_after.json'); RN = J('roof_bend_record.json')['P01-N']
HR = J('headroom.json')['changed_and_reachable_after']; HS = HR['where_the_lowest_surface_is_a_structural_piece']
new_pts = ', '.join(f"y {p['y']:g}" for p in LS['points_only_in_the_after_kit'])
lv = LS['rays_out_from_the_new_points']['level']; xs = [r['leaves_at'][0] for r in lv]; ys = [r['leaves_at'][1] for r in lv]; zs = [r['from'][2] for r in lv]
notes = [
    (6, 18, f"The NE bench is not reachable on the render walk grid since step 6. Its top (1.4-1.6 m, x 16.5-22.25, y 20.75-21.75) and its 0.83-0.97 m south "
            f"step (x 20.25-20.75, y 14-16) were reached only from P01-N's lip, which the stretch had lifted to 1.0-1.2 m; at true proportions the lip is "
            f"0.58-0.76 m, a 0.8 m step below the bench (evidence/step_006/route_change.png, route.json). The scorecard's reachable area fell from "
            f"{SB['route']['reachable_from_heap_m2']} to {SA['route']['reachable_from_heap_m2']} m2. On the collision grid the bench is still reachable, up a ramp "
            f"that P01-NE's simplified collision (step 2's) makes at the bench's front edge (x 17.1-17.6, y 20.6: collision 0.59 and 0.99 m where the render reads "
            f"0.97 and 1.23 m). With the bench at the plan's 0.5 m it should be reachable from the floor again: check reachable_from_heap_m2, and the cells reachable "
            f"on the collision grid after P01-NE's collision is rebuilt."),
    (6, 18, f"Since step 6 the scorecard's 'bench_NE (plan 0.5)' reads {SA['plan_heights_m']['bench_NE (plan 0.5)']} m ({SB['plan_heights_m']['bench_NE (plan 0.5)']} before), "
            "but the bench did not move: the zone (x 15-19.5, y 19.5-21.5) is a median over the floor, P01-N's lip (lowered from about 1.0 to 0.6 m) and the bench "
            "top (1.4-1.6 m). Measure the bench top itself along its run, not the zone's median."),
    (6, 9, f"The roof's rim bend over P01-N (plate01_roof_bend.py) fades out over {RN['fade_m']:g} m past P01-N's ends: x {RN['span_along_m'][1]:g}-{RN['span_along_m'][1] + RN['fade_m']:g} m over "
           "P01-NE, where the bent rim reaches down to about 3.8 m at or inside P01-NE's upper face (evidence/step_006/sections.png, x 15.0 and 16.6), and "
           f"x {RN['span_along_m'][0] - RN['fade_m']:g}-{RN['span_along_m'][0]:g} m inside P01-NW's rock. When P01-NE (and at step 10 P01-NW) comes to true proportions, "
           "the bend onto it takes over its stretch of the rim: check the sections there and which piece each pixel of its views sees (make/strata_in_view.py "
           "reports every change of piece between the kits)."),
    (6, 30, f"The leak test casts from the kit's own walkable points (ground under 0.7 m on a 1.5 m grid). After step 6 there are {LS['after_points_in_the_after_kit']['points']} "
            f"({LS['before_points_in_the_before_kit']['points']} before): three are on P01-N's lowered lip (x 15, {new_pts}). Their {len(lv)} level rays leave through the "
            f"west slot (x {min(xs):.2f}-{max(xs):.2f}, y {min(ys):.2f}-{max(ys):.2f}, cast at {min(zs):.2f}-{max(zs):.2f} m), so level leak rays read "
            f"{LS['after_points_in_the_after_kit']['level_rays_out']}; from the same {LS['before_points_in_the_before_kit']['points']} points the kit lets out the same "
            f"{LS['before_points_in_the_after_kit']['level_rays_out']} rays, ray for ray (evidence/step_006/leaks_same_origins.json)."),
    (6, 33, "Seen from outside (V_aerial), the roof's top dips along its north edge since step 6: the bend moves the rim's whole thickness down behind P01-N, "
            "so the roof's outline there drops to the wall tops (evidence/step_006/aerial_north_edge.jpg). No walking view sees it. When the roof is made "
            "whole, give its top a clean edge there (and over each wall the later steps bend the rim onto)."),
    (6, 51, f"P01-ROOF's texel density reads {SA['pieces']['P01-ROOF']['texel_density_px_per_m']} px/m after step 6 ({SB['pieces']['P01-ROOF']['texel_density_px_per_m']} before): "
            f"the bend adds {SA['pieces']['P01-ROOF']['area_m2'] - SB['pieces']['P01-ROOF']['area_m2']:.1f} m2 of surface ({SB['pieces']['P01-ROOF']['area_m2']} to "
            f"{SA['pieces']['P01-ROOF']['area_m2']} m2) under the same 4096 px map, so it is 1.98x its 0% value. Each wall step bends more of the rim."),
    (6, 13, "The kit's doc renders renders/top_raw.png, aerial_no_roof.png, exploded_roof_lifted.png, walk_N01_to_R01.png, walk_R01_to_N01.png and "
            "before_after_roof_seat.jpg (four of them on the kit's sheet, Plate01_Tripo_Kit_Sheet.jpg) were last rendered at commit c29ff89, before road step 1: they "
            "show every wall raised to the roof, the pieces before their full density and the shading before step 5. The builder re-renders only the plate camera "
            "on an --export-only build; the others need a full build (about 25 min of Cycles). Once every wall is at true proportions, re-render them and run "
            "plate01_kit_report.py (the kit README lists the commit each render was made at)."),
    (6, 96, f"Headroom since step 6 (evidence/step_006/headroom.json, make/headroom.py: the lowest surface of any GLB over each walkable cell): over the "
            f"{HR['cells']} reachable cells whose headroom changed, the lowest structural surface is {HS['headroom_after_m_min']} m above the floor at x "
            f"{HS['at_x_y_before_after_m'][0]}, y {HS['at_x_y_before_after_m'][1]} ({HS['at_x_y_before_after_m'][2]} m before), under {HS['under']}'s own overhang, "
            f"which came down with the wall (headroom after over before {HR['where_P01-N_is_the_lowest_surface_before_and_after_headroom_after_over_before_p5_p50_p95'][1]} "
            "where P01-N is the lowest surface, its height scale's ratio). Each wall the later steps take to true proportions brings its overhangs down the same "
            "way: re-run make/headroom.py at each, and check 2.1 m under the overhangs here."),
    (6, 57, "From step 6 the builder re-renders renders/plate_camera.png (and its void render) on every export, so the scorecard's art_match reads the kit as it is "
            f"(weighted delta-E {SA['art_match']['weighted_dE']}; the kit before step 6, rendered by the same builder, {J('plate_render_compare.json')['art_match_before']['weighted_dE']}; "
            f"the old c29ff89 render read {SB['art_match']['weighted_dE']})."),
]
r = R.load(); have = {(c['from_step'], c['for_step'], c['note']) for c in r['carried']}; n = 0
for f, t, note in notes:
    if (f, t, note) not in have: r['carried'].append({'from_step': f, 'for_step': t, 'note': note}); n += 1
    print(t, ':', note, '\n')
R.save(r); R.readme(r); print('added', n, 'notes')
