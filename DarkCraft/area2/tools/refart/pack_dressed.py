"""Pack the dressed plates (round 2): python3 pack_dressed.py <scratch> <media.json>"""
import sys, os, json, glob, shutil, subprocess
import redress
from refart import P
S, M = sys.argv[1], json.load(open(sys.argv[2]))
out = os.path.join(S, 'redress_pack', 'MendedDeep_RefArt_Dressed')
shutil.rmtree(os.path.dirname(out), ignore_errors=True); os.makedirs(out + '/plates'); os.makedirs(out + '/guide_pairs')
arts = sorted(glob.glob(S + '/redress/art/*.jpg'))
for a in arts:
    shutil.copy(a, out + '/plates/'); n = int(os.path.basename(a)[:2])
    subprocess.run(['montage', f'{S}/redress/blur/{n:02d}.jpg', a, '-tile', '2x1', '-geometry', '960x540+4+4', '-background', '#111', f'{out}/guide_pairs/{os.path.basename(a)}'], check=True)
for name, lst in (('contact_S1_Shard_Galleries.jpg', [a for a in arts if '_S1_' in a]), ('contact_S2_Geode_Throat_and_Surface.jpg', [a for a in arts if '_S1_' not in a])):
    subprocess.run(['montage', *lst, '-tile', '4x', '-geometry', '640x360+4+4', '-background', '#111', f'{out}/{name}'], check=True)
req = {r['index']: r for r in redress.requests(M, set())}
L = ['# The Mended Deep: dressed reference plates (round 2)', '',
     'Higgsfield, Nano Banana 2.1, 2k, thinking high, 16:9. Bluepoint-grade decay, fully dressed, natural cave shapes.', '',
     'Each plate starts from a blurred grey-box guide of that spot in the playable level (camera and route only; the box shapes are',
     'deliberately thrown away). Materials and dressing come from the Dark Craft library pieces listed per plate.',
     '`guide_pairs/` shows each blurred guide next to its plate. No hero and no enemies; every plate is labelled.', '',
     '| # | Slice | Place | Library pieces | Dressing |', '|---|---|---|---|---|']
for i, sl, t, *_ in P:
    piece, dress = redress.D[i]
    if i == 32: dress = 'Final reveal in three shots (32a doors open, 32b the First Stitch, 32c the world beyond): beauty near (meadows, pools, waterfall, chapel, rope bridge), unease mid-valley (wire forests, red-thread orchard, the Needle Keep), terror far (the Unravelling: fraying horizon, stitched sky tear, mountain-sized pins and shears). Earlier takes in reveal_takes/ and vista_variants/.'
    L.append(f'| {i:02d} | {sl} | {t} | {", ".join(dict.fromkeys(redress.BASE[sl] + [piece]))} | {dress} |')
L += ['', '## Full prompts', '']
for i, sl, t, *_ in P:
    if i == 32:
        for k, v in redress.REVEAL.items(): L += [f'**{k}** (refs: {", ".join(redress.REVEAL_REFS[k])})', '', v, '']
        continue
    L += [f'**{i:02d} {t}**', '', req[i]['params']['prompt'], '']
open(out + '/INDEX.md', 'w').write('\n'.join(L))
print(len(arts), 'plates')
