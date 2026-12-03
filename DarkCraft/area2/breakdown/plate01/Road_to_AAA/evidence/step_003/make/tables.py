#!/usr/bin/env python3
"""Markdown tables for the step 3 evidence, read from the evidence JSON files (so no number is copied by hand).
    python3 tables.py EVIDENCE_DIR > tables.md
"""
import json, os, sys
E = sys.argv[1]; J = lambda f: json.load(open(os.path.join(E, f)))
km = J('kit_compare.json'); vr = J('views_report.json'); k0 = J('kit_compare_vs_0pct.json'); cb = J('collision_report_builder.json'); ci = J('collision_check_independent.json')
s2b = json.load(open(os.path.join(E, '..', 'step_002', 'collision_report_builder.json')))
s2i = json.load(open(os.path.join(E, '..', 'step_002', 'collision_check_independent.json')))
ORDER = ['P01-NW', 'P01-N', 'P01-NE', 'P01-W', 'P01-C', 'P01-E', 'P01-SW', 'P01-S', 'P01-SE', 'P01-ROOF', 'P01-FLOOR', 'P01-DRESSING']
pct = lambda x: f'{100 * x:.2f}%'
cm = lambda v: ' · '.join(f'{100 * x:.1f}' for x in v)

print('### T1 criterion 1\n\n| Piece | Source GLB | Source triangles | LOD0 triangles (now) | Share of the source | Before this step |\n|---|---|---|---|---|---|')
for p in ORDER:
    r = km['pieces'][p]
    if 'source_tris' in r: print(f"| {p} | `{os.path.basename(r['source'])[-17:]}` | {r['source_tris']:,} | {r['tris_before_after'][1]:,} | **{pct(r['after_share_of_source'])}** | {r['tris_before_after'][0]:,} ({pct(r['before_share_of_source'])}) |")
    else:
        print(f"| {p} | no single source: 67 objects (below) | | {r['tris_before_after'][1]:,} | | {r['tris_before_after'][0]:,} ({'identical file' if r['bytes_identical'] else 'changed'}) |")
        for g, m in r.get('models_in_piece', {}).items():
            print(f"| ↳ {g} | `{m['model']}` | {m['source_tris']:,} | {m['tris_in_piece']:,} | **{pct(m['share_of_source'])}** | the same file |")

print('\n### T2 views\n')
for k, v in vr['overview_views'].items():
    print(f"- {k}: mean {v['delta_e_mean']}, p50/p95/p99 {v['delta_e_p50_p95_p99']}, share over 2/5/10 {v['share_above_2_5_10']}, fine detail RMS before/after {v['fine_detail_rms_before_after']}" + (f", gaps {v.get('gaps_before')} -> {v.get('gaps_after')}" if 'gaps_before' in v else ''))
print('- audit:', json.dumps(vr.get('audit_views_delta_e_mean')), '\n- gap test:', json.dumps(vr.get('gap_test')), '\n- repeat:', json.dumps(vr.get('repeat_capture_same_kit')))

print('\n### T3 shape change (cm)\n\n| Piece | LOD0 to the 30k mesh: p50 · p95 · p99 · max | 30k mesh to LOD0: p50 · p95 · p99 · max | LOD0 samples within 1 · 2 · 5 cm of the 30k mesh |\n|---|---|---|---|')
for p in ORDER:
    r = km['pieces'][p]
    if r['bytes_identical']: print(f'| {p} | identical file | identical file | |'); continue
    print(f"| {p} | {cm(r['after_to_before']['p50_p95_p99_max_m'])} | {cm(r['before_to_after']['p50_p95_p99_max_m'])} | {' · '.join(pct(x) for x in r['after_to_before']['within_1_2_5_cm'])} |")
print('\nimages identical all:', all(r['images_identical'] for r in km['pieces'].values()), '| nodes identical all:', all(r['nodes_identical'] for r in km['pieces'].values()),
      '| self-test candidate minus exact (min, max) over all:', min(min(r[d]['self_test_candidate_minus_exact_m'][0] for d in ('after_to_before', 'before_to_after')) for r in km['pieces'].values() if not r['bytes_identical']),
      max(max(r[d]['self_test_candidate_minus_exact_m'][1] for d in ('after_to_before', 'before_to_after')) for r in km['pieces'].values() if not r['bytes_identical']))

print('\n### T4 texel density (px/m, as the scorecard measures it)\n\n| Piece | 0% | Step 2 | Now | Now ÷ 0% | Base-colour side, now ÷ 0% | Surface area, now ÷ 0% | UV area, now ÷ 0% |\n|---|---|---|---|---|---|---|---|')
for p in ORDER:
    a, b = k0['pieces'][p]['texel_density'], km['pieces'][p]['texel_density']
    print(f"| {p} | {a['before']['density_px_per_m']:.2f} | {b['before']['density_px_per_m']:.2f} | {a['after']['density_px_per_m']:.2f} | {a['after_over_before']:.4f} | {a['after_mesh_after_maps_over_before_maps']:.1f} | {a['surface_area_after_over_before']:.4f} | {a['after']['uv_area'] / a['before']['uv_area']:.4f} |")

print('\n### T5 collision fit\n\n| Piece | Builder, against LOD0 | Independent, against LOD0 | At step 2 (builder · independent), against the 30k pieces |\n|---|---|---|---|')
for p in ORDER:
    print(f"| {p} | {pct(cb['pieces'][p]['within_0_10_m'])} | {pct(ci['pieces'][p]['within_0_10_m'])} | {pct(s2b['pieces'][p]['within_0_10_m'])} · {pct(s2i['pieces'][p]['within_0_10_m'])} |")
w, wi, w2 = cb['walking'], ci['walking_collision_vs_walk_grid_json'], s2b['walking']
print(f"\nwalking builder: {w['reachable_within_5_cm']} ({w['reachable_cells_off']} of {w['reachable_cells']} off); independent: {wi['reachable_within_5_cm']} ({wi['reachable_cells_off']} off); step 2 builder: {w2['reachable_within_5_cm']} ({w2['reachable_cells_off']} off)")
print('walk_grid_json_vs_render_now:', json.dumps(ci['walk_grid_json_vs_render_now']), '| step 2:', json.dumps(s2i['walk_grid_json_vs_render_now']))
print('walking_collision_vs_render_now:', json.dumps(ci['walking_collision_vs_render_now']))
print('sealing now:', {k: ci['sealing'][k] for k in ci['sealing'] if not isinstance(ci['sealing'][k], list)}, '\nsealing step 2:', {k: s2i['sealing'][k] for k in s2i['sealing'] if not isinstance(s2i['sealing'][k], list)})
print('topology all closed:', all(v.get('closed_and_coherently_oriented') for v in ci['pieces'].values()), '| fit_pass', ci['fit_pass'], '| walking_pass', ci['walking_pass'], '| within 2500', ci['all_within_2500'])
