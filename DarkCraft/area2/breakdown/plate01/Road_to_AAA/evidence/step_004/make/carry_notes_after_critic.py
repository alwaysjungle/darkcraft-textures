#!/usr/bin/env python3
"""Road step 4, after the critic passed it: the critic's suggestions, carried to the steps that will meet them (once; a note already there is skipped).
    python3 carry_notes_after_critic.py
"""
import json, os, sys
E = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); REPO = os.path.abspath(os.path.join(E, *(['..'] * 7)))
sys.path.insert(0, os.path.join(REPO, 'DarkCraft', 'area2', 'tools', 'breakdown')); import plate01_road as R
P = json.load(open(os.path.join(E, 'after_critic_pinholes_outside_sky_hole_200_views.json'))); L = json.load(open(os.path.join(E, 'trace_144_kit_only.json')))['sky_hole']
views = sorted({b['view'] for b in P['list']})
notes = [
    (4, 37, f"Count step 4's 200 random views too (evidence/step_004: extra_shots.json, kit-only masks masks_200_more_views.npz), not only the 144 audit views: after step 4 they show "
            f"{P['blobs_outside_sky_hole']} pinhole-sized blobs ({P['px']} px) of empty background outside the sky hole in {len(views)} views ({', '.join(views)}), "
            "e.g. X086 and X098, which the step 4 critic placed at the W|NW joint (after_critic_pinholes_outside_sky_hole_200_views.json)."),
    (4, 34, f"The sky-hole test finds the lid as the horizontal slice where the roof's rock rings the hole most thickly ({L['lid_height_m']} m after step 3, ring at least {L['lid_rock_ring_at_least_m']} m wide). "
            "Reshaping the dome round the hole (this step, and steps 33 to 38) can remove every such slice; plate01_pinhole_trace.py then finds no lid and counts all sky as gaps. "
            "After each roof change, check that sky_hole.lid_height_m in its report is set and the ring is still closed."),
    (4, 50, "P01-E, NE, S, SW and W each carry one or two extra closed micro-shells from their sources (4 to 8 triangles, a few mm to 6.5 cm across, nearly zero volume), "
            "so they are not strictly one surface (step 4 critic). Remove them."),
]
r = R.load(); have = {(c['from_step'], c['for_step'], c['note']) for c in r['carried']}; n = 0
for f, t, note in notes:
    if (f, t, note) not in have: r['carried'].append({'from_step': f, 'for_step': t, 'note': note}); n += 1
R.save(r); R.readme(r); print('added', n, 'notes')
