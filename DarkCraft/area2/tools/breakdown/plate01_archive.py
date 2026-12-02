"""Plate 01 Shard Fall, process step 10 (step 12 of the level plan): archive the plate.

Writes  DarkCraft/complete levels/Area 2 - The Mended Deep/Plate 01 - The Shard Fall/
          Plate 01 - The Shard Fall.zip             (editable .blend + textures, source code, measurements, plan, reference, renders, inspector)
          Plate 01 - The Shard Fall - Level Kit.zip (the level: the Tripo kit GLBs, its renders, the browser viewer, the review notes, the map pieces)
          Plate 01 - The Shard Fall - manifest.json (sha256 of every member of both, checked against the staged files)
          Plate 01 - The Shard Fall.jpg   (the plate-camera render, beside the ZIP: the final plate render if it exists, else the kit's)
Mirror of  E:\\Dark Craft\\complete levels\\Area 2 - The Mended Deep\\Plate 01 - The Shard Fall\\  on the studio PC.
The library textures are 39-47 MB masters; the archive carries 2048 px copies and the .blend inside the ZIP points at them.
"""
import os, sys, json, shutil, zipfile, tempfile, glob, cv2
HERE = os.path.dirname(os.path.abspath(__file__)); AREA = os.path.dirname(os.path.dirname(HERE)); REPO = os.path.dirname(os.path.dirname(AREA))
B = os.path.join(AREA, 'breakdown', 'plate01'); F = os.path.join(B, 'Foundation')
DEST = os.path.join(REPO, 'DarkCraft', 'complete levels', 'Area 2 - The Mended Deep', 'Plate 01 - The Shard Fall'); NAME = 'Plate 01 - The Shard Fall'

def main():
    os.makedirs(DEST, exist_ok=True); tmp = tempfile.mkdtemp(); root = os.path.join(tmp, NAME); os.makedirs(root)
    def put(src, rel):
        d = os.path.join(root, rel); os.makedirs(os.path.dirname(d), exist_ok=True); shutil.copy2(src, d)
    final = os.path.join(B, 'Views', 'Blender_Plate_Camera_final.png')
    KIT = os.path.join(B, 'Map_Pieces', 'kit')
    if not os.path.exists(final): final = os.path.join(KIT, 'renders', 'plate_camera.png')   # the level is the Tripo kit: its plate-camera render is the ID image
    # 1. editable .blend with every image copied beside it (library masters resized to 2048 px)
    import bpy
    bpy.ops.wm.open_mainfile(filepath=os.path.join(B, 'Build', 'Plate01_Shard_Fall.blend')); tex = os.path.join(root, 'Blender', 'textures'); os.makedirs(tex, exist_ok=True)
    for im in bpy.data.images:
        if not im.filepath: continue
        src = bpy.path.abspath(im.filepath); name = os.path.basename(src)
        if not os.path.exists(src): continue
        if os.path.getsize(src) > 12e6:
            a = cv2.imread(src, cv2.IMREAD_UNCHANGED); s = 2048 / max(a.shape[:2]); a = cv2.resize(a, None, fx=s, fy=s, interpolation=cv2.INTER_AREA)
            name = os.path.splitext(name)[0] + '_2k.jpg'; cv2.imwrite(os.path.join(tex, name), a, [cv2.IMWRITE_JPEG_QUALITY, 92])
        else: shutil.copy2(src, os.path.join(tex, name))
        im.filepath = '//textures/' + name
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(root, 'Blender', 'Plate01_Shard_Fall.blend'), relative_remap=False, copy=True)
    # 2. source code
    for p in sorted(glob.glob(os.path.join(HERE, '*.py')) + glob.glob(os.path.join(HERE, '*.js'))): put(p, os.path.join('Source', 'tools', 'breakdown', os.path.basename(p)))
    for p in ('build_level.py', 'paper_map.py'): put(os.path.join(AREA, 'tools', p), os.path.join('Source', 'tools', p))
    put(os.path.join(REPO, '.claude', 'skills', 'darkcraft-map-breakdown', 'scripts', 'breakdown.py'), os.path.join('Source', 'skill', 'breakdown.py'))
    # 3. measurements
    for rel in ('Stones/stones.json', 'Stones/stone_ids.png', 'Stones/Overlay.jpg', 'Stones/Overlay.svg', 'Stones/Review_Notes.json', 'Stones/Review_Notes.md',
                'Regions/regions.json', 'Regions/regions.npz', 'Regions/Reconstruct_check.json', 'Regions/Regions_overlay.jpg', 'Plan/Scene_to_Plan.json',
                'Full_Translation/Mesh/image_plane.ply', 'Full_Translation/Mesh/mesh_residual.npz', 'Full_Translation/Mesh/Replay.json',
                'Full_Translation/Signal/fields.json', 'Full_Translation/Signal/relief.png', 'Full_Translation/Signal/normal_proxy.png', 'Full_Translation/Signal/warm_signal.png',
                'Pixel_Proof/Pixel_Proof.png', 'Pixel_Proof/pixel_proof.json', 'Modules/Modules.json', 'Modules/Shape_Changes.json', 'Modules/Shape_Change.png'):
        if os.path.exists(os.path.join(F, rel)): put(os.path.join(F, rel), os.path.join('Measurements', rel))
    for p in glob.glob(os.path.join(F, 'Modules', 'Face_Maps', '*.svg')): put(p, os.path.join('Measurements', 'Modules', 'Face_Maps', os.path.basename(p)))
    for rel in ('Source_to_Face.json', 'Asset_Dependencies.json', 'Material_List.json'): put(os.path.join(B, 'Build', rel), os.path.join('Blender', rel))
    for p in glob.glob(os.path.join(B, 'Build', 'Checks', '*.json')) + glob.glob(os.path.join(B, 'Build', 'Source', 'data', '*.json')): put(p, os.path.join('Measurements', 'Checks', os.path.basename(p)))
    # 4. plan
    shapes = json.load(open(os.path.join(AREA, 'paper', 'shapes.json')))
    os.makedirs(os.path.join(root, 'Plan'), exist_ok=True); json.dump({'Shard Fall': shapes['Shard Fall']}, open(os.path.join(root, 'Plan', 'shapes_Shard_Fall.json'), 'w'), indent=1)
    for rel in ('Plan/plan.json', 'Plan/Plan_Detail.png', 'Plan/Scene_on_Plan.png', 'Plan/shapes_rev1_previous.json'): put(os.path.join(F, rel), os.path.join('Plan', os.path.basename(rel)))
    put(os.path.join(AREA, 'paper', 'sheet_1_S1.png'), os.path.join('Plan', 'sheet_1_S1.png'))
    # 5. reference, renders, inspector (opens from the folder: it reads Reference/ next to it)
    put(os.path.join(F, 'Reference', 'Plate01_Shard_Fall.png'), os.path.join('Reference', 'Plate01_Shard_Fall.png'))
    put(os.path.join(F, 'Inspect.html'), 'Inspect.html')
    for p in glob.glob(os.path.join(B, 'Views', 'Blender_*.png')) + glob.glob(os.path.join(B, 'Views', 'Compare_*.jpg')): put(p, os.path.join('Renders', os.path.basename(p)))
    for p in glob.glob(os.path.join(B, 'Views', 'Review', '*')): put(p, os.path.join('Renders', 'Review', os.path.basename(p)))
    readme = open(os.path.join(B, 'README.md')).read()
    readme += ('\n\n## The level in this archive (Kit/)\n\n'
               'The playable level is your 10 Tripo pieces adjusted onto the map, with the one floor, the dressing and the light: `Kit/*.glb`, '
               'placed in plan metres and ready to import together. `Kit/README.md` explains each adjustment, `Kit/REVIEW_NOTES.md` lists the open issues, '
               'and `Kit/viewer/index.html` is the browser walk-through (serve this folder and open `/Kit/viewer/`; it reads the GLBs one folder up). '
               'The structural map pieces, their prompts and generated images are in `Map_Pieces/`.\n')
    open(os.path.join(root, 'README.md'), 'w').write(readme)
    # 6. the level as it stands: the 10 Tripo pieces fitted to the map, the one floor, the dressing, renders, the browser viewer and the review notes
    MPD = os.path.join(B, 'Map_Pieces')
    for p in sorted(glob.glob(os.path.join(KIT, '*.glb')) + glob.glob(os.path.join(KIT, '*.json')) + glob.glob(os.path.join(KIT, '*.md')) + glob.glob(os.path.join(KIT, '*.jpg'))):
        put(p, os.path.join('Kit', os.path.basename(p)))
    for p in sorted(glob.glob(os.path.join(KIT, 'renders', '*.png')) + glob.glob(os.path.join(KIT, 'renders', 'variants', '*.png'))): put(p, os.path.join('Kit', os.path.relpath(p, KIT)))
    for p in sorted(glob.glob(os.path.join(KIT, 'viewer', '*'))): put(p, os.path.join('Kit', 'viewer', os.path.basename(p)))   # the page and its mini-map
    for sub in ('pieces', 'prompts', 'generated', 'floor', 'dressing'):   # images as JPEG copies; the source GLBs stay in the repository (see the note)
        for p in sorted(glob.glob(os.path.join(MPD, sub, '*'))):
            if not os.path.isfile(p) or p.endswith('.glb'): continue
            if sub in ('generated', 'floor', 'dressing') and p.endswith('.png'):
                d = os.path.join(root, 'Map_Pieces', sub, os.path.splitext(os.path.basename(p))[0] + '.jpg'); os.makedirs(os.path.dirname(d), exist_ok=True)
                cv2.imwrite(d, cv2.imread(p), [cv2.IMWRITE_JPEG_QUALITY, 92])
            else: put(p, os.path.join('Map_Pieces', sub, os.path.basename(p)))
    for p in sorted(glob.glob(os.path.join(MPD, '*.*'))): put(p, os.path.join('Map_Pieces', os.path.basename(p)))
    open(os.path.join(root, 'Map_Pieces', 'tripo_in - where.txt'), 'w').write('The 10 source Tripo GLBs (112 MB) are not in this ZIP. They are in the repository at '
        'DarkCraft/area2/breakdown/plate01/Map_Pieces/tripo_in/, beside floor/P01-FLOOR_tripo.glb and dressing/husk_tripo.glb. Kit/*.glb are the same models placed on the map '
        '(decimated, 2K textures); the PNGs here are JPEG copies.\n')
    # two ZIPs, so each stays under GitHub's 100 MB file limit: the plate breakdown, and the level kit with its map pieces; the README goes in both
    KIT_DIRS = ('Kit', 'Map_Pieces'); NAME_KIT = NAME + ' - Level Kit'
    zips = {NAME: os.path.join(DEST, NAME + '.zip'), NAME_KIT: os.path.join(DEST, NAME_KIT + '.zip')}
    staged = {}   # member name in its ZIP -> staged file
    for d, _, fs in os.walk(root):
        for f_ in sorted(fs):
            p = os.path.join(d, f_); rel = os.path.relpath(p, root); top = rel.split(os.sep)[0]
            targets = [NAME, NAME_KIT] if rel == 'README.md' else [NAME_KIT if top in KIT_DIRS else NAME]
            for t in targets:
                if top == 'Kit' and rel.startswith(os.path.join('Kit', 'renders')) and p.endswith('.png'):   # renders as JPEG copies in the archive (PNGs stay in the repository)
                    jp = os.path.splitext(p)[0] + '.jpg'
                    if not os.path.exists(jp): cv2.imwrite(jp, cv2.imread(p), [cv2.IMWRITE_JPEG_QUALITY, 92])
                    staged[(t, os.path.join(NAME, os.path.splitext(rel)[0] + '.jpg'))] = jp
                else: staged[(t, os.path.join(NAME, rel))] = p
    for t, zp in zips.items():
        with zipfile.ZipFile(zp, 'w', zipfile.ZIP_DEFLATED, compresslevel=9) as z:
            for (t_, n), p in sorted(staged.items()):
                if t_ == t: z.write(p, n)
    cv2.imwrite(os.path.join(DEST, NAME + '.jpg'), cv2.imread(final), [cv2.IMWRITE_JPEG_QUALITY, 95])
    # verify: CRC of every member, and each member's bytes against the staged file (sha256 manifest beside the ZIPs)
    import hashlib; out = {'zips': {}, 'note': 'Split in two so each ZIP stays under GitHub\'s 100 MB file limit. Unzip both into the same folder.'}; ok_all = True
    for t, zp in zips.items():
        man = {}
        with zipfile.ZipFile(zp) as z:
            bad = z.testzip(); names = z.namelist()
            for n in names:
                h = hashlib.sha256(z.read(n)).hexdigest(); man[n] = {'sha256': h, 'matches_staged': h == hashlib.sha256(open(staged[(t, n)], 'rb').read()).hexdigest()}
        ok = bad is None and all(v['matches_staged'] for v in man.values()); ok_all = ok_all and ok
        out['zips'][os.path.basename(zp)] = {'zip_sha256': hashlib.sha256(open(zp, 'rb').read()).hexdigest(), 'mb': round(os.path.getsize(zp) / 1e6, 1), 'members': len(names),
                                             'crc_ok': bad is None, 'all_members_match': ok, 'manifest': man}
    out['all_verified'] = ok_all
    json.dump(out, open(os.path.join(DEST, NAME + ' - manifest.json'), 'w'), indent=1)
    shutil.rmtree(tmp)
    print(json.dumps({'zips': {k: (v['mb'], v['members']) for k, v in out['zips'].items()}, 'verified': ok_all, 'jpg': os.path.join(DEST, NAME + '.jpg'),
                      'jpg_px': list(cv2.imread(os.path.join(DEST, NAME + '.jpg')).shape[1::-1])}))

if __name__ == '__main__':
    main()
