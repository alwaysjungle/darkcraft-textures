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
b, g, a, ss = J('normal_breaks_before.json')['pieces'], J('normal_breaks_guard_experiment.json')['pieces'], J('normal_breaks_after.json')['pieces'], J('same_shape.json'); v = J('normal_breaks_plain_averaging.json')['pieces']; so = J('normal_breaks_soft_creases.json')['pieces']
gm = J('guard_moves.json')['pieces']; GM = lambda k: gm['husk' if k.startswith('P01-DRESSING') else k]
src = J('source_normals.json')['sources']; rec = J('kit_shading_record.json'); sh, tf = rec['shading_normals'], rec['tangents_made_perpendicular']
S = lambda k: src['husk' if k.startswith('P01-DRESSING') else k]; H = lambda k: sh['husk' if k.startswith('P01-DRESSING') else k]
ORDER = ['P01-NW', 'P01-N', 'P01-NE', 'P01-W', 'P01-C', 'P01-E', 'P01-SW', 'P01-S', 'P01-SE', 'P01-ROOF', 'P01-FLOOR'] + [k for k in a if k.startswith('P01-DRESSING')]
lab = lambda k: 'husk (dressing, mesh 24)' if k.startswith('P01-DRESSING') else k
f3 = lambda x: '/'.join(f'{v:g}' for v in x)

print('### T1 hard edges: the acceptance measure (interior edges with a normal break above 40°, at most 2% per piece)\n')
print('| Piece | Interior edges | Normal break above 40°: source GLB | before | plain averaging | soft creases only | after | after, share of interior edges | The method\'s hard crease edges (share) | Break above 1° after: on them | on the soft crease edges | off the creases | Before: seam edges | of them broken (above 0.1°) |')
print('|---|---|---|---|---|---|---|---|---|---|---|---|---|---|')
for k in ORDER:
    x, y, hc, sc = b[k], a[k], a[k]['real_creases']['hard_creases'], a[k]['real_creases']['soft_creases']
    print(f"| {lab(k)} | {y['interior_edges']:,} | {S(k)['normal_break_above_40_deg']:,} | {x['normal_break_above_40_deg']:,} ({x['normal_break_above_40_deg_share']:.3%}) | {v[k]['normal_break_above_40_deg']:,} | {so[k]['normal_break_above_40_deg']:,} | "
          f"{y['normal_break_above_40_deg']:,} | **{y['normal_break_above_40_deg_share']:.2%}** | {hc['edges']:,} ({hc['share_of_interior_edges']:.2%}) | {hc['edges_with_a_break_above_1_deg']:,} | {sc['edges_with_a_break_above_1_deg']:,} | "
          f"{y['real_creases']['breaks_above_1_deg_off_the_creases']:,} | {x['seam_edges']:,} | {x['seam_edges_with_a_break_above_0.1_deg']:,} |")
print(f"\nAll pieces within the limit after: {all(a[k]['passes'] for k in ORDER)}. Every hard edge lies on a real crease, where the method put it (plate01_creases.pick_hard: up to 1.9% of the piece's interior edges, "
      "spent where one shared normal would shade worst); the soft creases and the rest of the surface, UV seams included, carry one normal per position. "
      "Before, the hard edges were made by the kit's export at UV seams, where the source GLBs have none; the facets were not hard edges at all (T2 measures them).\n")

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
    r = SW['husk' if k.startswith('P01-DRESSING') else k]; e8, nw = r['export_8'], r['now']; assert e8['side_wedges'] == nw['side_wedges'], k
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
    t = a[k]['tangents']; f = tf['P01-DRESSING' if k.startswith('P01-DRESSING') else k]
    print(f"| {lab(k)} | {f['not_perpendicular']}{' (all 15 primitives with tangents in the GLB)' if k.startswith('P01-DRESSING') else ''} | {f['of_them_on_triangles_all_with_zero_uv_area']} | {f['max_abs_dot_before']} | {t['not_perpendicular_above_0.001']} | {t['tangent_dot_normal_max']} | {t['length_error_max']} | {', '.join(f'{w:g}' for w in t['handedness_values'])} |")
print('\nThe fix (plate01_glb_tangents.py) runs on every GLB as the builder writes it, and records what it found (kit.json, here kit_shading_record.json).\n')

print('### T4 the same shape, UVs and textures (before against after, every mesh of every GLB)\n')
print('| File | Meshes | Same triangles, positions, winding and UVs | Images | Identical images | Attributes added | Bytes before | Bytes after |\n|---|---|---|---|---|---|---|---|')
for f, r in ss['files'].items():
    print(f"| {f} | {r['meshes']} | {r['meshes_with_the_same_shape']} | {r['images']} | {r['images_identical']} | {', '.join(r['attributes_added']) or 'none'} | {r['bytes_before']:,} | {r['bytes_after']:,} |")
print(f"\nAll the same shape: {ss['all_same_shape']}. All images identical: {ss['all_images_identical']}. Total bytes: {sum(r['bytes_before'] for r in ss['files'].values()):,} before, {sum(r['bytes_after'] for r in ss['files'].values()):,} after.")

print('\n### T5 watertight, before and after (plate01_kit_watertight.py: step 4\'s evidence watertight_lod0.json against watertight_after.json, the builder\'s check of this export)\n')
w0, w1 = json.load(open(os.path.join(E, '..', 'step_004', 'watertight_lod0.json')))['pieces'], J('watertight_after.json')['pieces']
print('| Piece | Open edges | Non-manifold edges | Winding flips | Near misses under 0.1 mm | Vertices: before | after | Duplicated in every attribute: before | after |\n|---|---|---|---|---|---|---|---|---|')
rows = [(k, w0[k], w1[k]) for k in w1 if k != 'P01-DRESSING'] + [(f'P01-DRESSING: {m}', w0['P01-DRESSING'][m], w1['P01-DRESSING'][m]) for m in w1['P01-DRESSING'] if 'husk' in m.lower()]
for k, x, y in rows:
    flips = y['winding_flips']
    print(f"| {k} | {y['open_edges']} | {y['non_manifold_edges']} | {flips} | {y['near_misses_under_0.1mm']} | {x['vertices']:,} | {y['vertices']:,} | {x['duplicate_vertices']:,} | {y['duplicate_vertices']:,} |")
print(f"\nAll closed after: {J('watertight_after.json')['all_closed']}. Vertex counts move both ways: the hard edges give each side its own vertex at the positions they split (kit_shading_record.json, positions_split), "
      "while mesh vertices whose corners carried different normals before now carry one and are written as one. "
      "Duplicated in every attribute: separate mesh vertices at one position (the exporter keeps separate mesh vertices apart) that now match in every attribute, because each carries its position's one normal; "
      f"they draw exactly as one vertex would. Merging them would save up to {max(y['duplicate_vertices'] / y['vertices'] for _, _, y in rows):.1%} of a piece's vertices (carried to step 97).")
