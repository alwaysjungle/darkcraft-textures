"""Craft medium texture prep (round B2): the 2k Higgsfield sources in D:/WorldPlanner_bench/craft_tex
-> seam-fixed 1024 px tiles in assets/textures/craft/ (CNN.png) and a horizontally wrapping sky (SKY.png).
Per tile: Lanczos down to 1024, a mild de-band (row and column mean luminance pulled toward the global
mean over a 1/16-tile window, which takes out C00's light edge band), then offset-and-crossfade: the
tile is blended with its half-period-rolled copy under a window that is 1 in the middle and 0 at the
edges, so the wrap edges come from the roll's seamless interior. The sky wraps in x only.
usage: python tools/craft_tex.py [src_dir] [out_dir]"""
import sys, os, glob
import numpy as np
from PIL import Image

SRC = sys.argv[1] if len(sys.argv) > 1 else "D:/WorldPlanner_bench/craft_tex"
OUT = sys.argv[2] if len(sys.argv) > 2 else os.path.join(os.path.dirname(__file__), "..", "assets", "textures", "craft")
N = 1024

def smooth1(v, r):
    k = np.ones(2 * r + 1) / (2 * r + 1)
    return np.convolve(np.concatenate([v[-r:], v, v[:r]]), k, mode="valid")

def deband(a, strength=0.7, axes=(0, 1)):
    lum = a @ np.array([0.2126, 0.7152, 0.0722])
    g = lum.mean()
    for ax in axes:
        prof = lum.mean(axis=1 - ax)
        prof = smooth1(prof, max(2, prof.size // 64))
        gain = (g / np.maximum(prof, 1e-3)) ** strength
        gain = np.clip(gain, 0.8, 1.25)
        a = a * (gain[:, None, None] if ax == 0 else gain[None, :, None])
        lum = a @ np.array([0.2126, 0.7152, 0.0722])
    return a

def window(n, margin):
    x = np.arange(n) / (n - 1)
    d = np.minimum(x, 1 - x) / margin
    d = np.clip(d, 0, 1)
    return d * d * (3 - 2 * d)

def crossfade(a, margin=0.22, axes=(0, 1)):
    h, w, _ = a.shape
    r = a.copy()
    wy = window(h, margin) if 0 in axes else np.ones(h)
    wx = window(w, margin) if 1 in axes else np.ones(w)
    if 0 in axes: r = np.roll(r, h // 2, axis=0)
    if 1 in axes: r = np.roll(r, w // 2, axis=1)
    m = (wy[:, None] * wx[None, :])[..., None]
    # a second pass with the window's complement keeps contrast from dipping where both are mixed
    out = a * m + r * (1 - m)
    mix = 2 * m * (1 - m)
    sd_a, sd_o = a.std(axis=(0, 1)), out.std(axis=(0, 1))
    mean = out.mean(axis=(0, 1))
    boost = 1 + mix * (np.sqrt(1 / np.maximum(1 - 2 * mix * 0.5 + 1e-3, 0.5)) - 1) * 0.6
    return mean + (out - mean) * boost

os.makedirs(OUT, exist_ok=True)
for p in sorted(glob.glob(os.path.join(SRC, "C[0-9][0-9]_*.png"))):
    tag = os.path.basename(p)[:3]
    im = Image.open(p).convert("RGB").resize((N, N), Image.LANCZOS)
    a = np.asarray(im, dtype=np.float32) / 255.0
    a = deband(a)
    a = crossfade(a)
    Image.fromarray((np.clip(a, 0, 1) * 255 + 0.5).astype(np.uint8)).save(os.path.join(OUT, tag + ".png"), optimize=True)
    print(tag, os.path.getsize(os.path.join(OUT, tag + ".png")))
sky = os.path.join(SRC, "SKY_painted_paper.png")
if os.path.exists(sky):
    im = Image.open(sky).convert("RGB").resize((2048, 1024), Image.LANCZOS)
    a = np.asarray(im, dtype=np.float32) / 255.0
    a = deband(a, 0.5, axes=(1,))
    a = crossfade(a, 0.18, axes=(1,))
    Image.fromarray((np.clip(a, 0, 1) * 255 + 0.5).astype(np.uint8)).save(os.path.join(OUT, "SKY.png"), optimize=True)
    print("SKY", os.path.getsize(os.path.join(OUT, "SKY.png")))
