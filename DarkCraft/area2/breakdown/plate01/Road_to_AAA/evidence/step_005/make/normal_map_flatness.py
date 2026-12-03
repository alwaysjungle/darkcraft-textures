#!/usr/bin/env python3
"""Road step 5: how far each structural piece's normal map tilts the normal (degrees from straight out of the surface, per texel),
read from the normal texture inside each kit GLB. A nearly flat normal map leaves the shading to the vertex normals.
    python3 normal_map_flatness.py [KIT_DIR] [OUT.json]
"""
import glob, io, json, os, sys
import numpy as np
from PIL import Image
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, os.path.abspath(os.path.join(HERE, *['..'] * 6, 'tools', 'breakdown')))
import plate01_kit_watertight as WT
kit = sys.argv[1] if len(sys.argv) > 1 else WT.KIT; out = {'what': __doc__.split('\n    python3')[0].strip(), 'pieces': {}}
for p in sorted(glob.glob(os.path.join(kit, 'P01-*.glb'))):
    pid = os.path.basename(p)[:-4]
    if pid == 'P01-DRESSING': continue
    J, BIN = WT._glb(p); m = J['materials'][J['meshes'][0]['primitives'][0]['material']]
    if 'normalTexture' not in m: out['pieces'][pid] = None; continue
    im = J['images'][J['textures'][m['normalTexture']['index']]['source']]; bv = J['bufferViews'][im['bufferView']]
    a = np.asarray(Image.open(io.BytesIO(BIN[bv.get('byteOffset', 0): bv.get('byteOffset', 0) + bv['byteLength']])).convert('RGB'), np.float32)
    n = a / 127.5 - 1.0; n /= np.maximum(np.linalg.norm(n, axis=2, keepdims=True), 1e-6); ang = np.degrees(np.arccos(np.clip(n[..., 2], -1, 1))).ravel()
    out['pieces'][pid] = {'texture_px': list(a.shape[1::-1]), 'normal_scale': m['normalTexture'].get('scale', 1.0), 'tilt_deg_p50_p90_p99': [round(float(np.percentile(ang, q)), 1) for q in (50, 90, 99)],
                          'texels_tilted_more_than_10_deg': round(float((ang > 10).mean()), 4)}
    print(pid, out['pieces'][pid])
if len(sys.argv) > 2: json.dump(out, open(sys.argv[2], 'w'), indent=1)
