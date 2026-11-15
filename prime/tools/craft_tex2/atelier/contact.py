"""ATL2: review extras for an Atelier V2 import. Run after import.sh (same heavy job); reads <bench>/import.json.
- sheets/new_sets.jpg: each new stock (no decay_of, detail_of or strip): NEW sphere 0.3 | 1 | 5 m | NEW drape 1 m | albedo
- sheets/decay_sets.jpg: each decay set: clean (its decay_of, masters on disk now) 1 m | endpoint 1 m | decay mask |
  P = 1 (the README contract: M = D, mix(clean, endpoint, M), normals renormalised, opacity mix(1, endpoint, M)) 1 m
- contact_numbers.txt (review.py owns numbers.txt): OLD (master's masters) vs NEW per revised set: mean albedo Lab / C / hue, elevation and luma band std
  (fine < 0.5 mm, mid 2-20 mm, broad 2-8 cm), mid/fine ratio, height anisotropy sqrt(E dx^2 / E dy^2)
usage: python -E -P contact.py <worktree> <bench> [--revised a,b]"""
import io
import json
import os
import subprocess
import sys

import numpy as np
from PIL import Image, ImageDraw

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))  # tools/craft_tex2 (lib)
import lib  # noqa: E402

W, B = sys.argv[1], sys.argv[2]
A = sys.argv[3:]
REV = A[A.index("--revised") + 1].split(",") if "--revised" in A else \
    ["felt_wool", "felt_acrylic", "burlap", "denim", "kraft_liner", "tin_sheet", "corrugated_edge_strip"]
S = 224
BACK = np.array([0.16, 0.16, 0.165], np.float32)


def s2l(c):
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def img(rel, old=False):
    if old:
        return Image.open(io.BytesIO(subprocess.run(["git", "-C", W, "show", f"master:{rel}"], capture_output=True, check=True).stdout))
    return Image.open(os.path.join(W, rel))


def arrays(e, old=False):
    g = lambda k, m: np.asarray(img(e[k], old).convert(m), np.float32) / 255.0  # noqa: E731
    a = g("albedo", "RGBA")
    return {"alb": s2l(a[..., :3]), "alpha": a[..., 3] if e.get("alpha", "opaque") != "opaque" else None,
            "nrm": g("normal", "RGB"), "rough": g("rough", "L"), "ao": g("ao", "L"), "h": g("height", "L")}


def tex(a, metal):
    return lib.Tex(a["alb"], a["alpha"], a["nrm"], np.clip(a["rough"], 0.03, 1), a["ao"], metal)


def sphere(t, sc, tile):
    im = lib.render_sphere(t, sc, tile, 2 * S, BACK)
    return lib.tone(0.25 * (im[0::2, 0::2] + im[1::2, 0::2] + im[0::2, 1::2] + im[1::2, 1::2]))


def label(a, t):
    im = Image.fromarray(np.asarray(a, np.uint8)).convert("RGB").resize((S, S))
    ImageDraw.Draw(im).text((5, 4), t, fill=(255, 255, 255))
    return np.asarray(im)


def cell(sid, name):
    p = os.path.join(B, "cells", sid, f"{name}.png")
    return np.asarray(Image.open(p).convert("RGB")) if os.path.exists(p) else np.zeros((S, S, 3), np.uint8)


def gblur(a, s):  # periodic Gaussian, sigma s px (the masters tile)
    fy, fx = np.fft.fftfreq(a.shape[0])[:, None], np.fft.fftfreq(a.shape[1])[None, :]
    return np.real(np.fft.ifft2(np.fft.fft2(a) * np.exp(-2 * (np.pi * s) ** 2 * (fx ** 2 + fy ** 2))))


def labc(lin):
    xyz = np.array([[0.4124, 0.3576, 0.1805], [0.2126, 0.7152, 0.0722], [0.0193, 0.1192, 0.9505]]) @ lin
    f = lambda t: np.where(t > 0.008856, np.cbrt(t), 7.787 * t + 16 / 116)  # noqa: E731
    fx, fy, fz = f(xyz / np.array([0.9505, 1.0, 1.089]))
    L, a, b = 116 * fy - 16, 500 * (fx - fy), 200 * (fy - fz)
    return float(L), float(a), float(b), float(np.hypot(a, b)), float(np.degrees(np.arctan2(b, a)) % 360)


def numbers(e, a):
    ppm = e["res"][0] / e["tile_m"]
    el = (a["h"] - 0.5) * e["height_m"] * 1e6  # micrometres
    lu = a["alb"] @ np.array([0.2126, 0.7152, 0.0722], np.float32)
    bands = lambda x: [float((x - gblur(x, 0.0005 * ppm)).std()), float((gblur(x, 0.002 * ppm) - gblur(x, 0.02 * ppm)).std()),  # noqa: E731
                       float((gblur(x, 0.02 * ppm) - gblur(x, 0.08 * ppm)).std())]
    eb, lb = bands(el), bands(lu)
    dx, dy = np.diff(el, axis=1), np.diff(el, axis=0)
    return labc(a["alb"].reshape(-1, 3).mean(0)), eb, lb, float(np.sqrt((dx ** 2).mean() / max((dy ** 2).mean(), 1e-12)))


def main():
    imp = json.load(open(os.path.join(B, "import.json")))
    reg = json.load(open(os.path.join(W, "assets", "media", "craft_textures.json")))
    old_reg = json.loads(subprocess.run(["git", "-C", W, "show", "master:assets/media/craft_textures.json"], capture_output=True, check=True).stdout)
    sets, masks = reg["sets"], reg["masks"]
    os.makedirs(os.path.join(B, "sheets"), exist_ok=True)
    out = ["id                     ver  L*    a*    b*    C*   hue | elev um fine  mid broad mid/fine | luma fine  mid  broad | aniso"]
    for sid in REV:
        e = sets.get(sid)
        if not e:
            continue
        oid = sid if sid in old_reg["sets"] else sid.replace("_strip", "")
        for ver, row, arr in (("OLD", old_reg["sets"].get(oid), lambda r: arrays(r, True)), ("NEW", e, arrays)):
            if row is None:
                continue
            (L, a_, b_, C, hue), eb, lb, an = numbers(row, arr(row))
            out.append(f"{sid:22s} {ver}  {L:5.1f} {a_:5.1f} {b_:5.1f} {C:5.1f} {hue:5.0f} | {eb[0]:12.1f} {eb[1]:5.1f} {eb[2]:5.1f} "
                       f"{eb[1] / max(eb[0], 1e-9):7.2f}  | {lb[0]:.4f} {lb[1]:.4f} {lb[2]:.4f} | {an:5.2f}"
                       + (f"  ({oid}, h {row['height_m']} m)" if ver == "OLD" else f"  (h {row['height_m']} m)"))
        for m, me in masks.items():
            if me.get("set") == sid:
                out.append(f"{'':22s} mask {me['kind']}: mean {me.get('mean')} cover>0.5 {me.get('cover_gt_0.5')} {me.get('mean_rg', '')}")
    new = [s for s in imp["new"] if not any(k in sets[s] for k in ("decay_of", "detail_of")) and sets[s].get("shape") != "strip"]
    rows = []
    for s in new:
        e = sets[s]
        t = f"{s} {e['tile_m']}" + (f"x{e['tile_v_m']}" if "tile_v_m" in e else "") + " m"
        al = np.asarray(Image.open(os.path.join(W, e["albedo"])).convert("RGB"))
        h, w = al.shape[:2]
        rows.append(np.concatenate([label(cell(s, "NEW_sphere_0.3"), t + " 0.3m"), label(cell(s, "NEW_sphere_1.0"), "1 m"),
                                    label(cell(s, "NEW_sphere_5.0"), "5 m"), label(cell(s, "NEW_drape_1.0"), "drape 1 m"),
                                    label(al[: h // 4, : w // 4], "albedo 1/4 tile")], 1))
    if rows:
        Image.fromarray(np.concatenate(rows, 0)).save(os.path.join(B, "sheets", "new_sets.jpg"), quality=90)
    rows = []
    for s in [s for s in imp["new"] if "decay_of" in sets[s]]:
        e, ce = sets[s], sets[sets[s]["decay_of"]]
        mk = masks.get(e.get("decay_mask", ""), {})
        D = np.asarray(Image.open(os.path.join(W, mk["mask"])).convert("L"), np.float32) / 255.0 if mk.get("mask") else None
        ca, ea = arrays(ce), arrays(e)
        cr = sphere(tex(ca, ce.get("metal", 0)), 1.0, ce["tile_m"])
        aligned = D is not None and ca["alb"].shape == ea["alb"].shape == D.shape + (3,) and abs(ce["tile_m"] - e["tile_m"]) < 1e-9
        if aligned:
            m = D[..., None]
            n = (ca["nrm"] * 2 - 1) * (1 - m) + (ea["nrm"] * 2 - 1) * m
            n = n / np.maximum(np.linalg.norm(n, axis=-1, keepdims=True), 1e-6) * 0.5 + 0.5
            ba = {"alb": ca["alb"] * (1 - m) + ea["alb"] * m, "nrm": n, "rough": ca["rough"] * (1 - D) + ea["rough"] * D,
                  "ao": ca["ao"] * (1 - D) + ea["ao"] * D,
                  "alpha": None if ca["alpha"] is None and ea["alpha"] is None else
                  (1 if ca["alpha"] is None else ca["alpha"]) * (1 - D) + (1 if ea["alpha"] is None else ea["alpha"]) * D}
            br = label(sphere(tex(ba, ce.get("metal", 0) if D.mean() < 0.5 else e.get("metal", 0)), 1.0, e["tile_m"]), "P=1: mix(clean, end, D)")
        else:
            br = label(np.zeros((S, S, 3)), "not pixel-aligned: no blend")
        dm = label((np.stack([D] * 3, -1) * 255) if D is not None else np.zeros((S, S, 3)), f"decay mask mean {mk.get('mean')}")
        rows.append(np.concatenate([label(cr, f"clean {e['decay_of']} 1 m"), label(cell(s, "NEW_sphere_1.0"), f"{s} endpoint 1 m"), dm, br], 1))
        out.append(f"DECAY {s:20s} clean {e['decay_of']:16s} tile {ce['tile_m']}/{e['tile_m']} res {ce['res']}/{e['res']} aligned {aligned} "
                   f"mask mean {mk.get('mean')} cover>0.5 {mk.get('cover_gt_0.5')} alpha {e.get('alpha')}")
    if rows:
        Image.fromarray(np.concatenate(rows, 0)).save(os.path.join(B, "sheets", "decay_sets.jpg"), quality=90)
    open(os.path.join(B, "contact_numbers.txt"), "w").write("\n".join(out) + "\n")
    print("\n".join(out))
    print(f"CONTACT_DONE new {len(new)} decay {len(rows)} -> {B}/sheets/new_sets.jpg, decay_sets.jpg, contact_numbers.txt")


if __name__ == "__main__":
    main()
