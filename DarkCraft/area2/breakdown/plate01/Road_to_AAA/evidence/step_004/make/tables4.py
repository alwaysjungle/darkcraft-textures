#!/usr/bin/env python3
"""Markdown tables for the step 4 evidence, read from the evidence JSON files (no number is typed by hand).
    python3 tables4.py > tables.md
"""
import json, os
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); J = lambda f: json.load(open(os.path.join(E, f)))
w, w0, wd = J('watertight_lod0.json'), J('watertight_30k_kit_before_step3.json'), J('weld_then_decimate.json')
ORDER = ['P01-NW', 'P01-N', 'P01-NE', 'P01-W', 'P01-C', 'P01-E', 'P01-SW', 'P01-S', 'P01-SE', 'P01-ROOF', 'P01-FLOOR']

print('### T1 every piece, now (LOD0) and in the 30k kit before step 3\n')
print('| Piece | Triangles | Distinct positions | Open edges | Non-manifold edges | Winding flips | Near misses under 0.1 mm | Volume (m³) | Closed | 30k kit: open edges · non-manifold · flips · near misses |')
print('|---|---|---|---|---|---|---|---|---|---|')
for p in ORDER:
    r, o = w['pieces'][p], w0['pieces'][p]
    print(f"| {p} | {r['triangles']:,} | {r['positions']:,} | {r['open_edges']} | {r['non_manifold_edges']} | {r['winding_flips']} | {r['near_misses_under_0.1mm']} | {r['volume_m3']:.1f} | {'yes' if r['closed'] else 'NO'} | {o['open_edges']:,} · {o['non_manifold_edges']} · {o['winding_flips']} · {o['near_misses_under_0.1mm']} |")
for n, r in w['pieces']['P01-DRESSING'].items():
    if r['held_to_closed']: print(f"| P01-DRESSING: {n} | {r['triangles']:,} | {r['positions']:,} | {r['open_edges']} | {r['non_manifold_edges']} | {r['winding_flips']} | {r['near_misses_under_0.1mm']} | {r['volume_m3']:.2f} | {'yes' if r['closed'] else 'NO'} | |")
props = [r for r in w['pieces']['P01-DRESSING'].values() if not r['held_to_closed']]
print(f"\nThe other {len(props)} dressing meshes are props built in code, all double-sided: {sum(r['double_sided'] for r in props)} of {len(props)}. Duplicate vertices (identical in every attribute) per structural piece: "
      + ', '.join(f"{p} {w['pieces'][p]['duplicate_vertices']}" for p in ORDER) + '. Degenerate triangles: ' + str(sum(w['pieces'][p]['degenerate_triangles'] for p in ORDER)) + '.')
print(f"\nall_closed now: {w['all_closed']}; in the 30k kit: {w0['all_closed']} ({len(w0['failures'])} failures)")

print('\n### T2 weld, then decimate (P01-N\'s source to 30,000 triangles)\n')
print('| Path | Blender vertices imported | After the weld | Triangles | Open edges | Non-manifold | Winding flips | Closed |\n|---|---|---|---|---|---|---|---|')
for k, lab in (('as_before', 'as the builder did before (split along UV seams)'), ('welded_first', 'welded first (the builder now)')):
    r = wd[k]; print(f"| {lab} | {r['blender_vertices_imported']:,} | {r['blender_vertices_after_weld']:,} | {r['triangles']:,} | {r['open_edges']:,} | {r['non_manifold_edges']} | {r['winding_flips']} | {'yes' if r['closed'] else 'no'} |")

print('\n### T3 ray trace\n')
sh = J('trace_144_kit_only.json')['sky_hole']
print(f"Sky hole: seen from straight below, the roof's one opening is {sh['sky_hole_m2']} m² and reaches {sh['sky_hole_reach_from_kit_json_centre_m']} m from kit.json's centre (its circle: r = {sh['kit_json_circle']['r']} m). "
      f"Lid: the roof slice at {sh['lid_height_m']} m, where rock rings the hole at least {sh['lid_rock_ring_at_least_m']} m wide round an open region of {sh['lid_m2']} m²; "
      f"roof columns crossing its surface an odd number of times: {sh['roof_columns_crossing_its_surface_an_odd_number_of_times']}. A ray that hits nothing is sky when it crosses {sh['lid_height_m']} m inside the ring.\n")
for f, lab in (('trace_144_after_step3.json', '144 audit views, standard gap-test captures (sky meshes shown; the step 3 captures)'),
               ('trace_144_kit_only.json', '144 audit views, kit only (sky meshes and mini-map hidden: every pixel the GLBs do not cover is magenta)'),
               ('trace_200_more_views.json', '200 random views, kit only')):
    if not os.path.exists(os.path.join(E, f)): print(f'- {lab}: (not run)'); continue
    t = J(f)['total']
    print(f"- **{lab}** ({f}): {t['views']} views, {t['views_with_magenta']} with background; {t['magenta_px']:,} background px, all traced: {t['through']} through a piece, {t['back']} back faces only, "
          f"{t['edge']} on a surface's edge, {t['between']:,} between pieces ({t['between_through_sky_hole']:,} of them out through the sky hole). Pinhole-sized blobs: {t['pinholes']} ({t['pinhole_px']} px): "
          f"{t['pinholes_through_a_piece']} through a piece, {t['pinholes_at_a_surface_edge']} on a surface's edge, {t['pinholes_back_faces_only']} back faces only, {t['pinholes_between_pieces']} between pieces. "
          f"Camera check: {t['check_px_hitting_a_surface']:,} of {t['check_px']:,} sampled non-magenta px have a surface on their ray; the edge test finds {t['check_px_inside_a_surface']:,} of those inside a surface (all eight rays half a pixel out hit one too).")
    ex = [(k, e) for k, v in J(f)['views'].items() for e in v.get('edge_examples', [])]
    if ex: print('  - On a surface\'s edge: ' + '; '.join(f"{k} {tuple(e['px'])} {e['mesh']} at {e['hit_m']} m, {e['rays_half_a_pixel_out_hitting_nothing']} rays half a pixel out hit nothing" for k, e in ex) + '.')
for f in ('trace_144_after_step3.json', 'trace_144_kit_only.json', 'trace_200_more_views.json'):
    if not os.path.exists(os.path.join(E, f)): continue
    print(f'\n#### Pinhole-sized blobs in {f}\n\n| View | px | Centre (mean x, y) | On the frame edge | Kind | Nearest pieces to the ray through the middle pixel of the blob: clearance, at distance along the ray |\n|---|---|---|---|---|---|')
    for vid, v in sorted(J(f)['views'].items()):
        for b in v.get('pinhole_list', []):
            print(f"| {vid} | {b['px']} | {tuple(b['at'])} | {'yes' if b['touches_frame_edge'] else 'no'} | {b['kind']} | " + '; '.join(f'{p} {mm} mm at {m} m' for p, mm, m in (b['nearest_pieces_mm_at_m'] or [])) + ' |')
    miss = {k: v['check_px'] - v['check_px_hitting_a_surface'] for k, v in J(f)['views'].items() if v.get('check_px')}
    print('\nCamera check: views with sampled px that have no surface on their ray (count, view):', sorted(((m, k) for k, m in miss.items() if m), reverse=True)[:12] or 'none')
    L = [(k, c) for k, v in J(f)['views'].items() for c in v.get('check_misses', [])]
    if L:
        near = lambda c: min([d for _, d in c['nearest_edges_px']] or [None], key=lambda d: 1e9 if d is None else d)
        a = [x for x in L if near(x[1]) is not None and near(x[1]) < 1]; b = [x for x in L if near(x[1]) is not None and near(x[1]) >= 1]; c_ = [x for x in L if near(x[1]) is None]
        print(f"Of the {len(L)} listed misses: {len(a)} pass within 1 px of a triangle edge (a silhouette); {len(b)} pass 1 px or more from the nearest edge listed; {len(c_)} have no kit triangle within 4 px on screen (in the standard captures, the viewer's own sky card or light shaft)."
              + (' The 1 px or more ones: ' + '; '.join(f"{k} {tuple(x['px'])} {x['nearest_edges_px'][0][0]} {near(x)} px" for k, x in b) + '.' if b else ''))

if os.path.exists(os.path.join(E, 'blind_spots.json')):
    B = J('blind_spots.json'); t = B['total']
    print('\n### T5 what the standard gap test cannot see (the same 144 views, standard captures against kit-only captures)\n')
    print(f"- Standard captures: {t['standard_px']:,} magenta px. Kit-only captures: {t['kit_only_px']:,} magenta px. Of those, {t['kit_only_through_sky_hole_px']:,} have a ray that hits nothing and leaves through the sky hole; "
          f"**{t['kit_only_outside_sky_hole_px']:,} have a ray that hits nothing and does not, in {t['views_with_background_outside_sky_hole']} views** (gaps: step 37's count); {t['kit_only_on_a_surface_edge_px']} lie on a surface's edge.")
    print(f"- Magenta in a standard capture but not in its kit-only capture: {t['standard_not_kit_only_px']} px. All {t['standard_not_kit_only_on_a_surface_edge']} lie on a surface's edge (of the nine rays through the centre and half a pixel out, some hit a surface and some do not; "
          f"{t['standard_not_kit_only_inside_a_surface']} inside a surface, {t['standard_not_kit_only_no_surface_within_half_a_pixel']} with no surface within half a pixel). The viewer renders with multisampling, so such a pixel blends surface and background, and in the standard capture the light-shaft cones' added light lifted these over the magenta threshold.")
    print(f"- Empty background the standard captures hide: {t['hidden_under_minimap_px']:,} px under the mini-map box and {t['hidden_elsewhere_px']:,} px elsewhere (under the sky card or a light-shaft cone).")
    print(f"- Views with background outside the sky hole that the standard test shows none of: {', '.join(t['views_whose_background_the_standard_test_misses_entirely']) or 'none'}.\n")
    print('| View | Standard px | Kit-only px | Through the sky hole | Outside it (gaps) | On a surface edge | Hidden under the mini-map | Hidden elsewhere |\n|---|---|---|---|---|---|---|---|')
    for v, r in sorted(B['views'].items(), key=lambda kv: -kv[1]['kit_only_outside_sky_hole_px']):
        if r['kit_only_px']: print(f"| {v} | {r['standard_px']:,} | {r['kit_only_px']:,} | {r['kit_only_through_sky_hole_px']:,} | {r['kit_only_outside_sky_hole_px']:,} | {r['kit_only_on_a_surface_edge_px']} | {r['hidden_under_minimap_px']:,} | {r['hidden_elsewhere_px']:,} |")

b, a = [l.split() for l in open(os.path.join(E, 'kit_sha1_before_reexport.txt'))], [l.split() for l in open(os.path.join(E, 'kit_sha1_after_reexport.txt'))]
print('\n### T4 the re-export\n\nfiles compared:', len(b), '| identical:', sum(1 for x, y in zip(sorted(b, key=lambda r: os.path.basename(r[1])), sorted(a, key=lambda r: os.path.basename(r[1]))) if x[0] == y[0]))
