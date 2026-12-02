"""Plate 01 Shard Fall, process step 10 (step 12 of the level plan): archive the plate.

Writes  DarkCraft/complete levels/Area 2 - The Mended Deep/Plate 01 - The Shard Fall/
          Plate 01 - The Shard Fall.zip   (editable .blend + textures, source code, measurements, plan, reference, renders, inspector,
                                           and the level: the Tripo kit GLBs, its renders, the browser viewer and the review notes)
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
    readme = open(os.path.join(B, 'README.md')).read(); open(os.path.join(root, 'README.md'), 'w').write(readme)
    # 6. the level as it stands: the 10 Tripo pieces fitted to the map, the one floor, the dressing, renders, the browser viewer and the review notes
    MPD = os.path.join(B, 'Map_Pieces')
    for p in sorted(glob.glob(os.path.join(KIT, '*.glb')) + glob.glob(os.path.join(KIT, '*.json')) + glob.glob(os.path.join(KIT, '*.md')) + glob.glob(os.path.join(KIT, '*.jpg'))):
        put(p, os.path.join('Kit', os.path.basename(p)))
    for p in sorted(glob.glob(os.path.join(KIT, 'renders', '*.png')) + glob.glob(os.path.join(KIT, 'renders', 'variants', '*.png'))): put(p, os.path.join('Kit', os.path.relpath(p, KIT)))
    if os.path.exists(os.path.join(KIT, 'viewer', 'index.html')): put(os.path.join(KIT, 'viewer', 'index.html'), os.path.join('Kit', 'viewer', 'index.html'))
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
    # zip + full-resolution JPG beside it
    zp = os.path.join(DEST, NAME + '.zip')
    with zipfile.ZipFile(zp, 'w', zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        for d, _, fs in os.walk(root):
            for f_ in sorted(fs): p = os.path.join(d, f_); z.write(p, os.path.relpath(p, tmp))
    cv2.imwrite(os.path.join(DEST, NAME + '.jpg'), cv2.imread(final), [cv2.IMWRITE_JPEG_QUALITY, 95])
    # verify: CRC of every member, and each member's bytes against the staged file (sha256 manifest beside the ZIP)
    import hashlib; man = {}
    with zipfile.ZipFile(zp) as z:
        bad = z.testzip(); names = z.namelist()
        for n in names:
            h = hashlib.sha256(z.read(n)).hexdigest(); src = os.path.join(tmp, n)
            man[n] = {'sha256': h, 'matches_staged': h == hashlib.sha256(open(src, 'rb').read()).hexdigest()}
    ok = bad is None and all(v['matches_staged'] for v in man.values())
    json.dump({'zip': NAME + '.zip', 'zip_sha256': hashlib.sha256(open(zp, 'rb').read()).hexdigest(), 'members': len(names), 'crc_ok': bad is None,
               'all_members_match': ok, 'manifest': man}, open(os.path.join(DEST, NAME + ' - manifest.json'), 'w'), indent=1)
    shutil.rmtree(tmp)
    print(json.dumps({'zip': zp, 'zip_mb': round(os.path.getsize(zp) / 1e6, 1), 'members': len(names), 'verified': ok, 'jpg': os.path.join(DEST, NAME + '.jpg'),
                      'jpg_px': list(cv2.imread(os.path.join(DEST, NAME + '.jpg')).shape[1::-1])}))

if __name__ == '__main__':
    main()
