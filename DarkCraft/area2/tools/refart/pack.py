import sys, os, json, glob, shutil, subprocess
sys.path.insert(0, '/home/user/darkcraft-textures/DarkCraft/area2/tools/refart')
import refart
S = sys.argv[1]; out = os.path.join(S, 'refart_pack', 'MendedDeep_RefArt')
shutil.rmtree(os.path.dirname(out), ignore_errors=True); os.makedirs(out + '/plates'); os.makedirs(out + '/blockout_pairs')
arts = sorted(glob.glob(S + '/refart/art/*.jpg'))
for a in arts: shutil.copy(a, out + '/plates/')
# side-by-side blockout | art
for a in arts:
    n = int(os.path.basename(a)[:2]); b = f'{S}/refart/blockout/{n:02d}.jpg'
    if os.path.exists(b):
        subprocess.run(['montage', b, a, '-tile', '2x1', '-geometry', '960x540+4+4', '-background', '#111', f'{out}/blockout_pairs/{os.path.basename(a)}'], check=True)
# contact sheets
s1 = [a for a in arts if '_S1_' in a]; s2 = [a for a in arts if '_S1_' not in a]
for name, lst in (('contact_S1_Shard_Galleries.jpg', s1), ('contact_S2_Geode_Throat_and_Surface.jpg', s2)):
    subprocess.run(['montage', *lst, '-tile', '4x', '-geometry', '640x360+4+4', '-background', '#111', f'{out}/{name}'], check=True)
L = ['# The Mended Deep: reference art plates', '',
     'DarkCraft Area 2. Made with Higgsfield, Nano Banana 2.1, 2k, thinking high, 16:9.', '',
     'Each plate starts from a clean grey-box render of that exact spot in the playable level (camera position and look-at below,',
     'paper-map coordinates: x east, y north, z up; the doll is 1.2 tall). The art keeps the blockout layout and replaces surfaces',
     'with the area materials. `blockout_pairs/` shows each blockout next to its plate.', '',
     'Per the house rules: no hero and no enemies appear in any plate, and every plate carries a small label (number, slice, place).',
     'The 7 cast sheets (Gilt Mender, Shard Crab, Lacquer Tender, Brass Hound, the Gilded Twins, the Saint of Seams, Old Kint)',
     'are written in `tools/refart/refart.py` but were not generated because of the no-enemies rule.', '',
     '| # | Slice | Place | Camera (x, y, z) | Looks at | Scene |', '|---|---|---|---|---|---|']
for i, sl, t, c, a, st, x in refart.P:
    scene = x.split('glow in the walls. ')[-1].split('only glow. ')[-1]
    L.append(f'| {i:02d} | {sl} | {t} | {c} | {a} | {scene} |')
L += ['', '## Full prompts', '']
for i, sl, t, c, a, st, x in refart.P:
    L += [f'**{i:02d} {t}**', '', refart.ENV_PRE + x, '']
open(out + '/INDEX.md', 'w').write('\n'.join(L))
print(len(arts), 'plates')
