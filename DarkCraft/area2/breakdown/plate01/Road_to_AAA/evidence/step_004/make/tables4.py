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
for f, lab in (('trace_144_after_step3.json', '144 audit views, standard gap-test captures (sky meshes shown; the step 3 captures)'),
               ('trace_144_kit_only.json', '144 audit views, kit only (sky meshes and mini-map hidden: every pixel the GLBs do not cover is magenta)'),
               ('trace_200_more_views.json', '200 random views, kit only')):
    if not os.path.exists(os.path.join(E, f)): print(f'- {lab}: (not run)'); continue
    t = J(f)['total']
    print(f"- **{lab}** ({f}): {t['views']} views, {t['views_with_magenta']} with background; {t['magenta_px']:,} background px, all traced: {t['through']} through a piece, {t['back']} back faces only, "
          f"{t['between']:,} between pieces ({t['between_through_sky_hole']:,} of them out through the sky hole). Pinhole-sized blobs: {t['pinholes']} ({t['pinhole_px']} px): "
          f"{t['pinholes_through_a_piece']} through a piece, {t['pinholes_back_faces_only']} back faces only, {t['pinholes_between_pieces']} between pieces. Camera check: {t['check_px_hitting_a_surface']:,} of {t['check_px']:,} sampled non-magenta px have a surface on their ray.")
for f in ('trace_144_after_step3.json', 'trace_144_kit_only.json', 'trace_200_more_views.json'):
    if not os.path.exists(os.path.join(E, f)): continue
    print(f'\n#### Pinhole-sized blobs in {f}\n\n| View | px | At | On the frame edge | Kind | Nearest pieces: clearance at distance along the ray |\n|---|---|---|---|---|---|')
    for vid, v in sorted(J(f)['views'].items()):
        for b in v.get('pinhole_list', []):
            print(f"| {vid} | {b['px']} | {tuple(b['at'])} | {'yes' if b['touches_frame_edge'] else 'no'} | {b['kind']} | " + '; '.join(f'{p} {mm} mm at {m} m' for p, mm, m in (b['nearest_pieces_mm_at_m'] or [])) + ' |')
    miss = {k: v['check_px'] - v['check_px_hitting_a_surface'] for k, v in J(f)['views'].items() if v.get('check_px')}
    print('\ncamera check: views with sampled px that have no surface on their ray:', sorted(((m, k) for k, m in miss.items() if m), reverse=True)[:12])

b, a = [l.split() for l in open(os.path.join(E, 'kit_sha1_before_reexport.txt'))], [l.split() for l in open(os.path.join(E, 'kit_sha1_after_reexport.txt'))]
print('\n### T4 the re-export\n\nfiles compared:', len(b), '| identical:', sum(1 for x, y in zip(sorted(b, key=lambda r: os.path.basename(r[1])), sorted(a, key=lambda r: os.path.basename(r[1]))) if x[0] == y[0]))
