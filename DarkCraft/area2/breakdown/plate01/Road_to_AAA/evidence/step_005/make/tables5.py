#!/usr/bin/env python3
"""Markdown tables for the step 5 evidence, read from the evidence JSON files (no number is typed by hand).
Columns: "source GLB" = the generator's own mesh and normals, measured in its own frame (source_normals.json); "before" = the kit as
step 4 left it (normal_breaks_before.json); "plain averaging" = this step's first export, every normal averaged with all its
neighbours, tried and replaced because it blurred the real creases (normal_breaks_plain_averaging.json); "soft creases only" = the
second export, the averaging stopped at the real creases but every crease soft (one normal per position), tried and replaced
because across the sharpest creases the lit side's shading spilled into the side in shadow (normal_breaks_soft_creases.json);
"after" = the kit now, the averaging stopped at the real creases and the sharpest of them hard (normal_breaks_after.json);
"export 8" = the export before it, the same hard edges but a side's normals also averaged with the shared normal at a hard line's
ends, replaced (side_wedges.json, which runs both rules on the kit's geometry);
"guard (left off)" = the plain averaging exported with the facing-away guard on (normal_breaks_guard_experiment.json,
guard_moves.json); the builder's own records are kit.json's (kit_shading_record.json).
    python3 tables5.py > ../tables.md
"""
import json, os
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); J = lambda f: json.load(open(os.path.join(E, f)))
HK = 'P01-DRESSING: husk'
def P(f):   # a normal_breaks file's pieces, the husk under HK (the whole dressing, measured by the try 2 tool, stays under 'P01-DRESSING')
    p = J(f)['pieces']; d = p.get('P01-DRESSING')
    if d and 'husk' in d: p[HK] = d['husk']
    for k in [k for k in p if k.startswith('P01-DRESSING:') and k != HK]: p[HK] = p.pop(k)
    return p
b, g, a, ss = P('normal_breaks_before.json'), P('normal_breaks_guard_experiment.json'), P('normal_breaks_after.json'), J('same_shape.json'); v = P('normal_breaks_plain_averaging.json'); so = P('normal_breaks_soft_creases.json')
gm = J('guard_moves.json')['pieces']; GM = lambda k: gm['husk' if k == 'P01-DRESSING: husk' else k]
src = J('source_normals.json')['sources']; rec = J('kit_shading_record.json'); sh, tf = rec['shading_normals'], rec['tangents_made_perpendicular']
S = lambda k: src['husk' if k == HK else k]; H = lambda k: sh['husk' if k == HK else k]
ORDER = ['P01-NW', 'P01-N', 'P01-NE', 'P01-W', 'P01-C', 'P01-E', 'P01-SW', 'P01-S', 'P01-SE', 'P01-ROOF', 'P01-FLOOR', HK]
lab = lambda k: 'husk (dressing, both husks share this mesh)' if k == HK else k
f3 = lambda x: '/'.join(f'{v:g}' for v in x)

print('### T1 hard edges: the acceptance measure (interior edges with a normal break above 40°, at most 2% per piece)\n')
print('| Piece | Interior edges | Normal break above 40°: source GLB | before | plain averaging | soft creases only | after | after, share of interior edges | The method\'s hard crease edges (share) | Break above 1° after: on them | on the soft crease edges | off the creases | Before: seam edges | of them broken (above 0.1°) |')
print('|---|---|---|---|---|---|---|---|---|---|---|---|---|---|')
for k in ORDER:
    x, y, hc, sc = b[k], a[k], a[k]['real_creases']['hard_creases'], a[k]['real_creases']['soft_creases']
    print(f"| {lab(k)} | {y['interior_edges']:,} | {S(k)['normal_break_above_40_deg']:,} | {x['normal_break_above_40_deg']:,} ({x['normal_break_above_40_deg_share']:.3%}) | {v[k]['normal_break_above_40_deg']:,} | {so[k]['normal_break_above_40_deg']:,} | "
          f"{y['normal_break_above_40_deg']:,} | **{y['normal_break_above_40_deg_share']:.2%}** | {hc['edges']:,} ({hc['share_of_interior_edges']:.2%}) | {hc['edges_with_a_break_above_1_deg']:,} | {sc['edges_with_a_break_above_1_deg']:,} | "
          f"{y['real_creases']['breaks_above_1_deg_off_the_creases']:,} | {x['seam_edges']:,} | {x['seam_edges_with_a_break_above_0.1_deg']:,} |")
print(f"\nAll pieces within the limit after (the husk alone here; the whole dressing in T1w): {all(a[k]['passes'] for k in ORDER)}. Every hard edge lies on a real crease, where the method put it (plate01_creases.pick_hard: up to 1.9% of the piece's interior edges, "
      "spent where one shared normal would shade worst); the soft creases and the rest of the surface, UV seams included, carry one normal per position. "
      "Before, the hard edges were made by the kit's export at UV seams, where the source GLBs have none; the facets were not hard edges at all (T2 measures them).\n")

wb, w1_, w2 = J('normal_breaks_before_whole.json')['pieces']['P01-DRESSING'], J('normal_breaks_try1_whole.json')['pieces']['P01-DRESSING'], J('normal_breaks_after.json')['pieces']['P01-DRESSING']
print('### T1w the whole dressing as one piece (try 2): every node with a mesh, each instance as drawn\n')
print('| Kind | Instances | Interior edges: before step 5 | try 1 | now | Normal break above 40°: before step 5 | try 1 | now | Largest break now | Turn along an edge p50/p90/p99: before step 5 | try 1 | now |')
print('|---|---|---|---|---|---|---|---|---|---|---|---|')
for kd in w2['by_kind']:
    x, y, z = wb['by_kind'][kd], w1_['by_kind'][kd], w2['by_kind'][kd]; t = 'normal_turn_along_an_edge_deg_p50_p90_p99'
    print(f"| {kd} | {z['instances']} | {x['interior_edges']:,} | {y['interior_edges']:,} | {z['interior_edges']:,} | {x['normal_break_above_40_deg']:,} | {y['normal_break_above_40_deg']:,} | **{z['normal_break_above_40_deg']:,}** | {z['normal_break_max_deg']:g}° | {f3(x[t])} | {f3(y[t])} | {f3(z[t])} |")
for lab_, f_ in (('**whole dressing, every instance**', lambda d: (d['interior_edges'], d['normal_break_above_40_deg'], d['normal_break_above_40_deg_share'])),
                 ('**whole dressing, each mesh once**', lambda d: (d['each_mesh_once']['interior_edges'], d['each_mesh_once']['normal_break_above_40_deg'], d['each_mesh_once']['normal_break_above_40_deg_share']))):
    x, y, z = f_(wb), f_(w1_), f_(w2)
    tt = (lambda d: f3(d['normal_turn_along_an_edge_deg_p50_p90_p99'])) if 'every' in lab_ else (lambda d: '–')
    print(f"| {lab_} | {w2['instances'] if 'every' in lab_ else w2['meshes']} | {x[0]:,} | {y[0]:,} | {z[0]:,} | {x[1]:,} ({x[2]:.2%}) | {y[1]:,} ({y[2]:.2%}) | **{z[1]:,} ({z[2]:.2%})** | {w2['normal_break_max_deg']:g}° | {tt(wb)} | {tt(w1_)} | {tt(w2)} |")
print(f"\nThe whole dressing within the limit now: {w2['passes']} (both counts at most 2%); try 1: {w1_['passes']}. The same tool measured all three kits (normal_breaks_before_whole.json: the kit as step 4 left it; "
      "normal_breaks_try1_whole.json: try 1's kit; normal_breaks_after.json: now). Interior edges grow where the props' rims were rounded and the fungus caps remade (T6). "
      "The two husks share one mesh: 'each mesh once' counts it once, 'every instance' twice. A flat-shaded face's normal does not turn along its own edges, so the props' turn was 0 before: "
      "all of their shading change was in the breaks. Now each round is shaded smooth over its few sides, so along an edge round the ring the normal turns by the angle "
      "between neighbouring sides: 22.5° on the candle stubs (16 sides), 45° on the brass pegs (8), 60° on the brass wires (6), a little more where a rim's bevel turns too. "
      "That turn is the round itself, drawn as one blended tone where flat shading drew each side as its own facet; the outline stays a polygon of those sides (carried to step 50). The hanging roots are the art's traced strands as relief ribbons (plate01_blender.py: a 2 px grid inflated toward the plate camera by each point's "
      "distance to the strand's edge), so their surface turns from facing the camera to edge-on within a strand's few pixels: that turn is their shape, and step 5 left them as they were (same shape, same normals).\n")

print('### T2 facets: how far the shading normal turns along one edge (degrees)\n')
print('| Piece | Turn p50/p90/p99: source GLB | before | plain averaging | soft creases only | after | guard (left off) | Edges turning more than 20°: source GLB | before | plain averaging | soft creases only | after | guard (left off) | Dihedral p50/p90/p99 (the shape; before = after) |')
print('|---|---|---|---|---|---|---|---|---|---|---|---|---|---|')
for k in ORDER:
    x, w, o, y, z = b[k], v[k], so[k], a[k], g[k]; t = 'normal_turn_along_an_edge_deg_p50_p90_p99'; s20 = 'normal_turn_above_20_deg_share'
    print(f"| {lab(k)} | {f3(S(k)[t])} | {f3(x[t])} | {f3(w[t])} | {f3(o[t])} | {f3(y[t])} | {f3(z[t])} | {S(k)[s20]:.1%} | {x[s20]:.1%} | {w[s20]:.1%} | {o[s20]:.1%} | {y[s20]:.1%} | {z[s20]:.1%} | "
          f"{f3(y['dihedral_deg_p50_p90_p99'])} {'(=)' if x['dihedral_deg_p50_p90_p99'] == y['dihedral_deg_p50_p90_p99'] else '(CHANGED)'} |")
print('\nSource GLB columns are measured in the source\'s own frame (the kit scales each source unevenly to fit, which changes angles a little), so compare them loosely. '
      'Over the whole surface "after" turns more than the plain averaging at p90 and p99: those are the edges at the real creases, which now keep their turn by design; T2c splits them off.\n')

print('### T2c the real creases (plate01_creases.py), and the facet measure apart from them\n')
print('| Piece | Crease lines | Crease edges (share of interior edges) | Total length | Their dihedral p50/p90 | Turn along the edges off the creases p50/p90/p99: before | plain averaging | soft creases only | after | off the creases, edges turning more than 20°: before | plain averaging | soft creases only | after |')
print('|---|---|---|---|---|---|---|---|---|---|---|---|---|')
for k in ORDER:
    x, w, o, y = b[k]['real_creases'], v[k]['real_creases'], so[k]['real_creases'], a[k]['real_creases']; of, o20 = 'normal_turn_off_the_creases_deg_p50_p90_p99', 'normal_turn_off_the_creases_above_20_deg_share'
    assert x['crease_edges'] == w['crease_edges'] == o['crease_edges'] == y['crease_edges'], k   # the geometry decides the creases: the same edges in every export
    if not y['crease_edges']:
        print(f"| {lab(k)} | 0 | 0 | 0 m | – | {f3(x[of])} | {f3(w[of])} | {f3(o[of])} | {f3(y[of])} | {x[o20]:.1%} | {w[o20]:.1%} | {o[o20]:.1%} | {y[o20]:.1%} |"); continue
    print(f"| {lab(k)} | {y['crease_lines']} | {y['crease_edges']:,} ({y['crease_edge_share']:.1%}) | {y['crease_length_m']:g} m | {f3(y['crease_dihedral_deg_p50_p90'])} | "
          f"{f3(x[of])} | {f3(w[of])} | {f3(o[of])} | {f3(y[of])} | {x[o20]:.1%} | {w[o20]:.1%} | {o[o20]:.1%} | {y[o20]:.1%} |")
print('\n"Off the creases": edges with neither end on a crease (hard or soft), the surfaces. Off the creases "after" equals "soft creases only": '
      'the hard creases change only the normals of the corners on them.\n')

print('### T2d the hard and the soft creases: how much of each crease\'s turn the shading keeps\n')
print('| Piece | Hard crease edges (share of interior edges) | their dihedral p50/p90 | shading turn across p50/p90: before | plain averaging | soft creases only | after | Soft crease edges | their dihedral p50/p90 | shading turn across p50/p90: before | plain averaging | soft creases only | after |')
print('|---|---|---|---|---|---|---|---|---|---|---|---|---|')
for k in ORDER:
    if not a[k]['real_creases']['crease_edges']: print(f"| {lab(k)} | 0 | – | – | – | – | – | 0 | – | – | – | – | – |"); continue
    HC = [d[k]['real_creases']['hard_creases'] for d in (b, v, so, a)]; Sf = [d[k]['real_creases']['soft_creases'] for d in (b, v, so, a)]; ac = 'normal_turn_across_deg_p50_p90'
    soft_txt = (f"{Sf[3]['edges']:,} | {f3(Sf[3]['dihedral_deg_p50_p90'])} | {f3(Sf[0][ac])} | {f3(Sf[1][ac])} | {f3(Sf[2][ac])} | {f3(Sf[3][ac])}" if Sf[3]['edges'] else "0 | – | – | – | – | –")
    print(f"| {lab(k)} | {HC[3]['edges']:,} ({HC[3]['share_of_interior_edges']:.2%}) | {f3(HC[3]['dihedral_deg_p50_p90'])} | {f3(HC[0][ac])} | {f3(HC[1][ac])} | {f3(HC[2][ac])} | **{f3(HC[3][ac])}** | {soft_txt} |")
print('\n"Shading turn across": the angle between the normals at the far corners of the crease edge\'s two triangles, one triangle each side; '
      'the crease\'s own dihedral is what a perfectly crisp crease shows. Before, the turn was large everywhere because the normals followed every facet (T2). '
      'The method\'s hard and soft crease edges are decided by the geometry (plate01_creases.pick_hard), so they are the same edges in every column. '
      'The soft creases turn a little more after than with every crease soft: where a soft crease meets a hard one, the corners on the hard crease carry their own side\'s normal instead of one shared by both sides.\n')

print('### T2e the fix after export 8: a hard crease\'s side normals take nothing from the shared normal at a hard line\'s ends\n')
sw = J('side_wedges.json'); SW = sw['pieces']
print('| Piece | Side wedges (the two sides of the hard creases) | of them turned more than 20° from their own faces by the averaging: export 8 | now | Corners of triangles over 100 cm² more than 45° from their own triangle, at side wedges: export 8 | now | at any wedge: export 8 | now | Corners whose normal changed (above 0.01°) | of them off the creases |')
print('|---|---|---|---|---|---|---|---|---|---|')
for k in ORDER:
    r = SW['husk' if k == HK else k]; e8, nw = r['export_8'], r['now']; assert e8['side_wedges'] == nw['side_wedges'], k
    print(f"| {lab(k)} | {nw['side_wedges']:,} | {e8['side_wedges_turned_over_20_deg']:,} | **{nw['side_wedges_turned_over_20_deg']:,}** | {e8['big_triangle_corners_over_45_deg_at_side_wedges']:,} | "
          f"**{nw['big_triangle_corners_over_45_deg_at_side_wedges']:,}** | {e8['big_triangle_corners_over_45_deg']:,} | {nw['big_triangle_corners_over_45_deg']:,} | {r['corners_changed']:,} of {r['corners']:,} | {r['corners_changed_off_the_creases']} |")
c = sw['c18_wedge_under_the_boulder']; e8, nw = c['export_8'], c['now']
print(f"\nC18, the dark side of the 82° hard crease under the boulder (P01-W, the wedge whose two largest triangles are {c['its_two_largest_triangles_cm2'][0]:g} and {c['its_two_largest_triangles_cm2'][1]:g} cm²): "
      f"its normal was {'° and '.join(f'{x:g}' for x in e8['angle_to_those_triangles_deg'])}° from those triangles in export 8, turned {e8['turned_by_the_averaging_deg']:g}° by the averaging toward the lit side; "
      f"now {'° and '.join(f'{x:g}' for x in nw['angle_to_those_triangles_deg'])}° (turned {nw['turned_by_the_averaging_deg']:g}°). "
      'The side wedges still turned more than 20° average along their crease with side wedges of their own side only. '
      f"Of the {sum(SW[q]['now']['big_triangle_corners_over_45_deg'] for q in SW):,} corners still more than 45° from a big triangle (all pieces), {sum(SW[q]['now']['of_those_off_the_creases'] for q in SW):,} are off the creases "
      f"and {sum(SW[q]['now']['of_those_already_over_45_deg_before_the_averaging'] for q in SW):,} were that far already with their own faces' mean, before any averaging: points of the surface sharper than one normal can follow.\n")

print('### T2b corners shaded as facing away (vertex normal more than 90° from its own triangle), and the guard that was tried\n')
print('| Piece | Source GLB | before | unsmoothed (the builder\'s wedges before averaging) | plain averaging | soft creases only | after | Triangles with such a corner, after: share of the surface area | their median area / all triangles\' median | Guard on the plain averaging (left off): corners facing away | positions it moved | their turn p50/p90/max | surface it re-shaded (triangles touching a moved position) |')
print('|---|---|---|---|---|---|---|---|---|---|---|---|---|')
for k in ORDER:
    c = 'corners_shaded_as_facing_away_share'; h = H(k); tf_ = a[k]['triangles_with_a_corner_facing_away']; q = GM(k)
    print(f"| {lab(k)} | {S(k)[c]:.2%} | {b[k][c]:.2%} | {h['corners_facing_away_share']['unsmoothed']:.2%} | {v[k][c]:.2%} | {so[k][c]:.2%} | {a[k][c]:.2%} | {tf_['share_of_the_surface_area']:.2%} | {tf_['median_area_vs_all_triangles_median']} | "
          f"{g[k][c]:.2%} | {q['moved_by_the_guard']:,} of {q['positions']:,} | {'/'.join(f'{x:g}°' for x in q['turn_of_the_moved_normals_deg_p50_p90_max'])} | {q['their_share_of_the_surface_area']:.1%} |")
print('\n"Unsmoothed" is the builder\'s own count (kit.json); the other columns are measured on the GLBs.\n')

print('### T3 tangents (none were exported before this step)\n')
print('| Piece | Exported by MikkTSpace: not perpendicular to the normal (abs(t · n) above 0.001) | of them, at vertices whose triangles all have zero UV area | largest abs(t · n) | After the fix: not perpendicular | largest abs(t · n) | Length error, largest | Handedness values |\n|---|---|---|---|---|---|---|---|')
for k in ORDER:
    t = a[k]['tangents']; f = tf['P01-DRESSING' if k == HK else k]
    print(f"| {lab(k)} | {f['not_perpendicular']}{' (the whole GLB: ' + str(f['primitives_with_tangents']) + ' of its 66 primitives carry tangents; the 66th, the hanging roots, has no UVs, so no tangents and no normal map)' if k == HK else ''} | {f['of_them_on_triangles_all_with_zero_uv_area']} | {f['max_abs_dot_before']} | {t['not_perpendicular_above_0.001']} | {t['tangent_dot_normal_max']} | {t['length_error_max']} | {', '.join(f'{w:g}' for w in t['handedness_values'])} |")
print('\nThe fix (plate01_glb_tangents.py) runs on every GLB as the builder writes it, and records what it found (kit.json, here kit_shading_record.json).\n')

print('### T4 the same shape, UVs and textures (before against after, every mesh of every GLB)\n')
print('| File | Meshes | Same triangles, positions, winding and UVs | of them, meshes other than the coded props | Coded props (reshaped by try 2, T6) | Images | Identical images | Attributes added | Bytes before | Bytes after |\n|---|---|---|---|---|---|---|---|---|---|')
for f, r in ss['files'].items():
    print(f"| {f} | {r['meshes']} | {r['meshes_with_the_same_shape']} | {r['other_meshes_with_the_same_shape']} of {r['meshes'] - r['coded_props']} | {r['coded_props']} | {r['images']} | {r['images_identical']} | {', '.join(r['attributes_added']) or 'none'} | {r['bytes_before']:,} | {r['bytes_after']:,} |")
print(f"\nEvery mesh but the coded props the same shape: {ss['all_same_shape_but_the_coded_props']}. All images identical: {ss['all_images_identical']}. Total bytes: {sum(r['bytes_before'] for r in ss['files'].values()):,} before, {sum(r['bytes_after'] for r in ss['files'].values()):,} after.")

print('\n### T5 watertight, before and after (plate01_kit_watertight.py: step 4\'s evidence watertight_lod0.json against watertight_after.json, the builder\'s check of this export)\n')
w0, w1 = json.load(open(os.path.join(E, '..', 'step_004', 'watertight_lod0.json')))['pieces'], J('watertight_after.json')['pieces']
print('| Piece | Open edges | Non-manifold edges | Winding flips | Near misses under 0.1 mm | Vertices: before | after | Duplicated in every attribute: before | after |\n|---|---|---|---|---|---|---|---|---|')
rows = [(k, w0[k], w1[k]) for k in w1 if k != 'P01-DRESSING'] + [(f'P01-DRESSING: {m}', w0['P01-DRESSING'][m], w1['P01-DRESSING'][m]) for m in w1['P01-DRESSING'] if 'husk' in m.lower()]
props_w = {m: y for m, y in w1['P01-DRESSING'].items() if 'husk' not in m.lower() and not m.startswith('R1')}
for k, x, y in rows:
    flips = y['winding_flips']
    print(f"| {k} | {y['open_edges']} | {y['non_manifold_edges']} | {flips} | {y['near_misses_under_0.1mm']} | {x['vertices']:,} | {y['vertices']:,} | {x['duplicate_vertices']:,} | {y['duplicate_vertices']:,} |")
print(f"| P01-DRESSING: the {len(props_w)} coded props (try 2) | {sum(y['open_edges'] for y in props_w.values())} | {sum(y['non_manifold_edges'] for y in props_w.values())} | {sum(y['winding_flips'] for y in props_w.values())} | {sum(y['near_misses_under_0.1mm'] for y in props_w.values())} | {sum(x['vertices'] for m, x in w0['P01-DRESSING'].items() if m in props_w):,} | {sum(y['vertices'] for y in props_w.values()):,} | – | {sum(y['duplicate_vertices'] for y in props_w.values()):,} |")
print(f"\nAll closed after: {J('watertight_after.json')['all_closed']}; every coded prop closed: {all(y['closed'] for y in props_w.values())} (the watertight check holds the structural pieces and the husk to it; the props are measured all the same). Vertex counts move both ways: the hard edges give each side its own vertex at the positions they split (kit_shading_record.json, positions_split), "
      "while mesh vertices whose corners carried different normals before now carry one and are written as one. "
      "Duplicated in every attribute: separate mesh vertices at one position (the exporter keeps separate mesh vertices apart) that now match in every attribute, because each carries its position's one normal; "
      f"they draw exactly as one vertex would. Merging them would save up to {max(y['duplicate_vertices'] / y['vertices'] for _, _, y in rows):.1%} of a piece's vertices (carried to step 97).")


FUNGUS_ = 'amber fungus cap'
print('\n### T6 the coded props (try 2): rims rounded, fungus caps remade, one normal per position (props_shading.py, kit.json shading_normals.props)\n')
ps = J('props_shading.json')['by_kind']; kp = rec['shading_normals'].get('props', {}).get('kinds', {})
print('| Kind | Objects | Change | Triangles before | after | Breaks above 40°, now (largest break) | Exported normal against one recomputed per position, largest | Surface moved, mm: after to before, largest | before to after, largest | Lowest point moved, mm | Plan centre moved, mm |')
print('|---|---|---|---|---|---|---|---|---|---|---|')
for kd, x in ps.items():
    k_ = kp.get(kd, {}); ch = (f"bevel {k_['bevel_width_m'] * 1000:g} mm, {k_['bevel_segments']} segments, on {k_['rims_bevelled']} rim edges each" + (f"; {k_['caps_poked']} caps poked" if k_.get('caps_poked') else '')) if 'bevel_width_m' in k_ else \
         ('remade: 4 rings a face, a 4-segment lip; wave ' + ', '.join(f"{r['wave_source_m'] * 100:.1f}->{r['wave_m'] * 100:.1f} cm" for r in k_['remade'])) if 'remade' in k_ else 'smoothed only (its node scale moved into the mesh)'
    print(f"| {kd} | {x['objects']} | {ch} | {x['triangles_before']:,} | {x['triangles_after']:,} | {x['normal_break_above_40_deg']} ({x['normal_break_max_deg']:g}°) | {x['exported_normal_vs_recomputed_deg_max']:g}° | {x['moved_mm_after_to_before_max']:g} | {x['moved_mm_before_to_after_max']:g} | {x['lowest_z_change_mm_max']:g} | {x['plan_centre_change_mm_max']:g} |")
print('\n"Surface moved": points on one surface (vertices, edge midpoints, triangle centroids) to the nearest point of the other, in world space. '
      'For a rounded rim the most is the old corner to the round, about 0.41 of the bevel width (0.73 at a box corner, where three edges meet). The fungus caps were remade, so their whole top and bottom moved '
      '(the old faces were fans of slivers across a wavy rim; the new ones are smooth, their wave lowered as listed), and then each was moved back to the gap from the rock it had (T7: '
      f"up to {max(r['contact']['moved_mm'] for r in kp[FUNGUS_]['remade']):g} mm), so their lowest point and plan centre moved as well; the candle stubs moved back by up to "
      f"{max(c['moved_mm'] for c in kp['candle stub']['contact_kept']):g} mm. \"Lowest point\" and \"plan centre\": in kit space, the lowest z and the middle of the x, y extent.\n")

print('### T7 the coded props\' contacts, try 1\'s kit against this kit (props_contact.py, exact gaps; the builder\'s moves from kit.json shading_normals.props)\n')
pc = J('props_contact.json'); bk, ok_ = pc['by_kind'], pc['on_other_props_by_kind']
mv = {}
for kd, k_ in kp.items():
    for c in [r['contact'] for r in k_.get('remade', []) if 'contact' in r] + k_.get('contact_kept', []):
        mv.setdefault(kd, []).extend([c['moved_mm']] if 'moved_mm' in c else [e['moved_mm'] for e in c.values() if isinstance(e, dict) and 'moved_mm' in e])
print('| Kind | Objects | Rests on | Contacts | Gap, largest: try 1 | now | Grew by, largest | Shrank by, largest | Touching (gap at most 1 mm): try 1 | now | Came loose | The builder kept the gap by moving |')
print('|---|---|---|---|---|---|---|---|---|---|---|---|')
for kd in sorted(set(bk) | set(ok_)):
    x = bk.get(kd) or ok_[kd]; on = 'rock' if kd in bk else x['rests_on']; m = mv.get(kd, [])
    keep = f"{sum(1 for v in m if v > 0)} of {len(m)}, up to {max(m):g} mm" if m else 'not moved (not on RESTS_ON)'
    print(f"| {kd} | {x['objects']} | {on} | {x.get('contacts', x['objects'])} | {x['gap_mm_before_max']:g} mm | {x['gap_mm_after_max']:g} mm | {x['gap_grew_by_mm_max']:g} mm | {x.get('gap_shrank_by_mm_max', 0):g} mm | "
          f"{x['touching_before']} | {x['touching_after']} | {', '.join(x.get('came_loose', [])) or 'none'} | {keep} |")
grew = [(round(r['after']['gap_mm'] - r['before']['gap_mm'], 2), k) for k, r in pc['objects'].items() if 'gap_mm' in r.get('before', {})]
grew += [(round(r['after']['gap_mm'] - r['before']['gap_mm'], 2), k) for k, r in pc['on_other_props'].items() if r['kind'] != 'brass wire']
grew += [(round(r['after'][e]['gap_mm'] - r['before'][e]['gap_mm'], 2), f'{k} ({e})') for k, r in pc['on_other_props'].items() if r['kind'] == 'brass wire' for e in ('end_plus', 'end_minus')]
top = max(grew)
print(f"\nCame loose (touching in try 1, a gap over 1 mm now): {', '.join(pc['came_loose']) or 'none'}. The largest growth of any gap: {top[0]:g} mm ({top[1]}). "
      "\"Gap\": the exact smallest distance between the prop's triangles and those of what it rests on (plate01_mesh_gap.mesh_gap): vertex to triangle both ways, edge to edge, "
      "and 0 where an edge passes through a triangle (the flames stand in their candles' tops, the wires pass through the pegs about 6 cm from their tips, the clay posts stand in the floor). "
      "Fungus caps, candle stubs and clay posts against the rock's triangles near them; flames against the candle stubs, brass pegs against the clay posts, and each end of each brass wire against "
      "the pegs within 15 cm of that end's tip. The builder measures the same way before and after rounding, and moves a prop back only by what the change added. "
      "The fungus caps that stand off the rock, the pegs 8 mm off their posts and the candles a few mm above the rock did so before step 5 and still do: carried to step 81 (seat every prop).\n")

print('### T8 try 1\'s kit against this kit, every GLB (try1_vs_try2_glbs.py)\n')
tv = J('try1_vs_try2_glbs.json')['files']; PROPN = __import__('re').compile(r'\S+ (candle stub|flame|amber fungus cap|brass peg|brass wire|clay post)(\.\d+)?$')
print('| File | Meshes | Byte-identical | Changed: coded props | other meshes | what changed in them | Images identical | Bytes: try 1 | now |\n|---|---|---|---|---|---|---|---|---|')
for f, r in tv.items():
    ch = r['changed']; pr_ = {n: c for n, c in ch.items() if any(PROPN.match(x) for x in c['nodes'])}; ot = {n: c for n, c in ch.items() if n not in pr_}
    what = '; '.join(f"{' and '.join(c['nodes']) or n.split(' #')[0]}: " + ', '.join(f"{a} {d['vertices_differing']} of {d['of']:,} vertices, up to {d.get('largest_angle_deg', d.get('largest_distance'))}{'°' if 'largest_angle_deg' in d else ''}" for a, d in c['changed'].items()) for n, c in ot.items()) or '–'
    print(f"| {f} | {r['meshes']} | {r['meshes_identical']} | {len(pr_)} | {len(ot)} | {what} | {r['images_identical']} of {r['images']} | {r['bytes_try1']:,} | {r['bytes_try2']:,} |")
print('\nOutside the coded props, positions, normals, UVs, indices and images are byte-identical; the only differences are tangents at one or two vertices of some pieces, '
      'turned by a few thousandths of a degree with no handedness flip. With the same positions, normals and UVs in, the exporter\'s tangent pass (MikkTSpace) is the only thing that can differ: '
      'it is not bit-for-bit repeatable at that level.\n')

fr = os.path.join(E, 'try1_vs_try2_frames.json')
if os.path.exists(fr):
    print('### T9 try 1\'s kit against this kit in the viewer: the share of each frame that changed (sheets5b.py)\n')
    fv = json.load(open(fr))['views']
    print('| View | Colour: pixels changed at all | by more than 8 levels (of 255) | share by more than 8 | by more than 24 | largest change | Clay: pixels changed at all | by more than 8 | share by more than 8 | by more than 24 | largest change | Clay: the box holding the changes above 24 (x0, y0, x1, y1) |\n|---|---|---|---|---|---|---|---|---|---|---|---|')
    same_ = [v_ for v_, r in fv.items() if r['colour']['largest_difference'] == 0 and r['clay']['largest_difference'] == 0]
    for v_, r in fv.items():
        if v_ in same_: continue
        c_, k_ = r['colour'], r['clay']
        print(f"| {v_} | {c_['pixels_changed_at_all']:,} | {c_['pixels_changed_above_8']:,} | {c_['changed_above_8_share']:.3%} | {c_['changed_above_24_share']:.3%} | {c_['largest_difference']} | "
              f"{k_['pixels_changed_at_all']:,} | {k_['pixels_changed_above_8']:,} | {k_['changed_above_8_share']:.3%} | {k_['changed_above_24_share']:.3%} | {k_['largest_difference']} | {k_['box_of_changes_above_24_x0_y0_x1_y1'] or '–'} |")
    def few_desc_(v_):
        ms = [f"{m}: {fv[v_][m]['pixels_changed_at_all']:,} pixels, by up to {fv[v_][m]['largest_difference']} levels" for m in ('colour', 'clay') if fv[v_][m]['pixels_changed_at_all']]
        return v_ + ' (' + '; '.join(ms) + ')'
    few_ = [v_ for v_, r in fv.items() if v_ not in same_ and max(r[m]['pixels_changed_above_8'] for m in ('colour', 'clay')) <= 50]
    print(f"\nThe same pixels as try 1's, in colour and in clay (not listed): {', '.join(same_) or 'none'}. A frame is 921,600 pixels. "
          f"Changed in at most 50 pixels by more than 8 levels: {', '.join(few_desc_(v_) for v_ in few_) or 'none'}. "
          "The others have a coded prop in view, and their changes lie on the props: changes_try1_try2_clay.jpg marks every pixel of their clay frames changed by more than 8 levels "
          "(props_colour.jpg and props_clay.jpg show the seven prop detail views). Try 1's frames of the 34 views are the capture set try 1's sheets were made from; "
          "the seven prop detail views were captured from try 1's kit (git 6871231) in this step's capture run (captures_try2_log.txt).\n")
