#!/usr/bin/env python3
"""Road step 8: U1's 7 new background pixels. U1 looks up through the sky hole, and 7 of its pixels are background only after this
step (magenta in the kit-only capture: R > 200, G < 70, B > 200, plate01_pinhole_trace.magenta). This reads U1's kit-only captures
before and after and the packed masks, and reports: whether each capture's magenta test gives its packed mask; each new pixel's
colour before and after, with the mean colour of those of its 8 neighbours that are magenta in neither capture (the surface whose
edge it is on), before and after; and how much the frame changed: the largest difference in any channel (of 255), the pixels that
differ by more than 8 and by more than 24 levels, and the box round those over 8.
    python3 u1_rim_px.py U1_BEFORE.png U1_AFTER.png MASKS_BEFORE.npz MASKS_AFTER.npz OUT.json"""
import json, sys
import numpy as np
from PIL import Image


def main():
    pb, pa, mb, ma, dest = sys.argv[1:6]
    A = {k: np.asarray(Image.open(p).convert('RGB')).astype(np.int16) for k, p in (('before', pb), ('after', pa))}
    test = {k: (a[..., 0] > 200) & (a[..., 1] < 70) & (a[..., 2] > 200) for k, a in A.items()}
    H, W = A['before'].shape[:2]
    M = {k: np.unpackbits(np.load(p)['U1'])[:H * W].reshape(H, W).astype(bool) for k, p in (('before', mb), ('after', ma))}
    new = M['after'] & ~M['before']; ys, xs = np.nonzero(new)
    d = np.abs(A['after'] - A['before']).max(2); ys8, xs8 = np.nonzero(d > 8)

    def nb(k, y, x):
        c = [A[k][j, i] for j in range(y - 1, y + 2) for i in range(x - 1, x + 2)
             if (j, i) != (y, x) and 0 <= j < H and 0 <= i < W and not M['before'][j, i] and not M['after'][j, i]]
        return [round(float(v), 1) for v in np.mean(c, 0)] if c else None
    rep = {'what': __doc__.split('\n    python3')[0].strip(),
           'capture_test_gives_the_packed_mask': {k: bool((test[k] == M[k]).all()) for k in M},
           'background_px_before_after': [int(M['before'].sum()), int(M['after'].sum())],
           'new_px': [{'x': int(x), 'y': int(y), 'rgb_before': A['before'][y, x].tolist(), 'rgb_after': A['after'][y, x].tolist(),
                       'neighbours_not_magenta_mean_rgb_before': nb('before', y, x), 'neighbours_not_magenta_mean_rgb_after': nb('after', y, x)}
                      for y, x in zip(ys, xs)],
           'gone_px': int((M['before'] & ~M['after']).sum()),
           'frame': {'largest_difference': int(d.max()), 'px_over_8': int((d > 8).sum()), 'px_over_24': int((d > 24).sum()),
                     'box_over_8_x0_y0_x1_y1': [int(xs8.min()), int(ys8.min()), int(xs8.max()), int(ys8.max())] if len(xs8) else None}}
    json.dump(rep, open(dest, 'w'), indent=1); print(json.dumps({k: v for k, v in rep.items() if k != 'what'}, indent=1))


if __name__ == '__main__':
    main()
