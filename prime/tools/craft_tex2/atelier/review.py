"""I3 review of one import bench: per set a sheet with rows at 0.3, 1 and 5 m of OLD | NEW | NEW drape | TARGET crop
(OLD = the masters before the import, BASE <id> for a new set), the measure_gap numbers (beta, lc5, lc17, sat, p2, p50,
p98, darks < 0.12) of OLD and NEW at 0.3 m and 1 m and of the target crop, a mask strip per set with masks, a contact
sheet, numbers.txt / numbers.json and summary.txt (rows, VRAM, PSNR, ORM.B layout, picks, notes).
usage: python -E -P review.py <worktree> <bench>"""
import glob
import json
import os
import sys

import numpy as np
from PIL import Image, ImageDraw

W, B = sys.argv[1], sys.argv[2]
REG = os.path.join(W, "assets", "media", "craft_textures.json")
STYLE = "D:/WorldPlanner_bench/style/craft"
MG = "D:/WorldPlanner_bench/meetings/measure/measure_gap.py"
SCALES = (0.3, 1.0, 5.0)
# target crops (full-res pixel boxes on STYLE/<img>_*.png): measure_gap TB, measure_gap2's clean crops, Y1's knit crops
CROPS = {"A01 felt green": ("A01", (1211, 1250, 1480, 1480)), "A01 felt orange": ("A01", (230, 1060, 470, 1160)),
         "B01 felt pillar L": ("B01", (30, 780, 210, 1180)), "A01 card wall": ("A01", (300, 40, 500, 175)),
         "A01 card cliff": ("A01", (2064, 963, 2339, 1238)), "B13 card face L": ("B13", (826, 454, 1046, 770)),
         "A03 mustard": ("A03", (2050, 980, 2650, 1430)), "A03 olive": ("A03", (280, 1120, 520, 1260)),
         "A03 path": ("A03", (900, 1250, 1100, 1450)), "B04 tower": ("B04", (1650, 60, 2050, 400))}
TARGET_OF = {"felt_wool": "A01 felt green", "felt_acrylic": "A01 felt orange", "felt_needle": "B01 felt pillar L",
             "felt_moth_rot": "B01 felt pillar L", "kraft_liner": "A01 card wall", "chipboard": "A01 card cliff",
             "corrugated_edge": "A01 card cliff", "kraft_liner_weathered": "B13 card face L",
             "cardboard_water_rot": "B13 card face L", "yarn_knit": "A03 mustard", "yarn_wrap": "A03 olive",
             "thread_wound": "A03 path", "knit_laddered": "B04 tower"}


def metrics_fn():
    if not os.path.exists(MG):
        return None
    ns = {"__file__": MG, "__name__": "measure_gap"}
    exec(open(MG).read().split("# --- materials: target 2K crops")[0], ns)
    return ns["metrics"]


def crop(name):
    img, bx = CROPS[name]
    p = glob.glob(f"{STYLE}/{img}_*.png")
    return np.asarray(Image.open(p[0]).convert("RGB").crop(bx), np.float32) / 255.0 if p else None


def centre(img, f=0.5):
    h, w = img.shape[:2]
    a, b = int(h * (0.5 - f / 2)), int(w * (0.5 - f / 2))
    return img[a:a + int(h * f), b:b + int(w * f)]


def lab(a, t, S):
    im = Image.fromarray(a).resize((S, S)) if a.shape[0] != S or a.shape[1] != S else Image.fromarray(a)
    ImageDraw.Draw(im).text((5, 4), t, fill=(255, 255, 255))
    return np.asarray(im.convert("RGB"))


def cell(sid, name):
    p = os.path.join(B, "cells", sid, f"{name}.png")
    return np.asarray(Image.open(p).convert("RGB")) if os.path.exists(p) else None


def line(sid, what, sc, m):
    q = m["luma_p2_10_50_90_98"]
    return (f"{sid:24s} {what:16s} {sc:>4s} {m['beta']:5.2f} {m['lc5']:6.3f} {m['lc17']:6.3f} {m['sat_mean']:5.2f} "
            f"{q[0]:5.2f} {q[2]:5.2f} {q[4]:5.2f} {100 * m['dark_frac_lt0.12']:5.1f}%")


def main():
    imp = json.load(open(os.path.join(B, "import.json")))
    reg = json.load(open(REG))
    met = metrics_fn()
    S = 224
    os.makedirs(os.path.join(B, "sheets"), exist_ok=True)
    hdr = f"{'set':24s} {'what':16s} {'m':>4s} {'beta':>5s} {'lc5':>6s} {'lc17':>6s} {'sat':>5s} {'p2':>5s} {'p50':>5s} {'p98':>5s} {'<0.12':>6s}"
    txt, js, contact = [hdr], {}, []
    for s in imp["sets"]:
        sid = s["id"]
        oname = "OLD" if s.get("old") in (None, sid) else f"BASE {s['old']}"
        tname = TARGET_OF.get(sid) or TARGET_OF.get(s.get("old") or "")
        tgt = crop(tname) if tname else None
        js[sid] = {}
        if met and tgt is not None:
            js[sid]["TARGET"] = met(tgt)
            txt.append(line(sid, f"TARGET {tname}"[:16], "-", js[sid]["TARGET"]))
        rows = []
        for sc in SCALES:
            c = []
            for tag, nm in ((oname, "OLD_sphere"), ("NEW", "NEW_sphere"), ("NEW drape", "NEW_drape")):
                a = cell(sid, f"{nm}_{sc}")
                if a is None:
                    c.append(np.full((S, S, 3), 24, np.uint8))
                    continue
                c.append(lab(a, f"{tag} {sc} m", S))
                if met and nm.endswith("sphere") and sc < 2:
                    m = met(centre(a.astype(np.float32) / 255.0))
                    js[sid][f"{nm.split('_')[0]}_{sc}"] = m
                    txt.append(line(sid, oname if nm.startswith("OLD") else "NEW", f"{sc}", m))
            c.append(lab((tgt * 255).astype(np.uint8), f"TARGET {tname}", S) if tgt is not None else np.full((S, S, 3), 24, np.uint8))
            rows.append(np.concatenate(c, 1))
        e = reg["sets"].get(sid, {})
        info = (f"{sid}  {s['kind']}  {e.get('res')}  tile {e.get('tile_m')} m  class {e.get('class')}  "
                f"vram {e.get('vram_mb')} MB  psnr {e.get('psnr')}  ORM.B {'variance' if 'B normal variance' in e.get('orm_layout', '') else 'metal'}")
        sheet = np.concatenate(rows, 0)
        nums = [l_ for l_ in txt if l_.startswith(f"{sid:24s}")]
        pad = np.full((16 * (len(nums) + 3), sheet.shape[1], 3), 20, np.uint8)
        im = Image.fromarray(np.concatenate([sheet, pad], 0))
        d = ImageDraw.Draw(im)
        d.text((6, sheet.shape[0] + 4), info[:200], fill=(230, 230, 230))
        d.text((6, sheet.shape[0] + 20), hdr[25:], fill=(200, 200, 120))
        for i, l_ in enumerate(nums):
            d.text((6, sheet.shape[0] + 36 + 16 * i), l_[25:], fill=(230, 230, 230))
        im.save(os.path.join(B, "sheets", f"{sid}.jpg"), quality=90)
        n1 = cell(sid, "NEW_sphere_1.0")
        if n1 is not None:
            contact.append(lab(n1, sid[:28], 160))
        mids = [m for m in imp["masks"] if reg["masks"].get(m, {}).get("set") == sid]
        if mids:
            mc = [lab(np.asarray(Image.open(os.path.join(W, reg["masks"][m].get("mask") or reg["masks"][m]["field"])).convert("RGB").resize((S, S), Image.LANCZOS)),
                      f"{reg['masks'][m]['kind']} mean {reg['masks'][m].get('mean')}", S) for m in mids]
            Image.fromarray(np.concatenate(mc, 1)).save(os.path.join(B, "sheets", f"{sid}_masks.jpg"), quality=90)
    if contact:
        k = 8
        while len(contact) % k:
            contact.append(np.full((160, 160, 3), 24, np.uint8))
        Image.fromarray(np.concatenate([np.concatenate(contact[i:i + k], 1) for i in range(0, len(contact), k)], 0)).save(
            os.path.join(B, "sheets", "_contact_new_1m.jpg"), quality=88)
    open(os.path.join(B, "numbers.txt"), "w").write("\n".join(txt) + "\n")
    json.dump(js, open(os.path.join(B, "numbers.json"), "w"), indent=1)
    # summary
    lines = [f"IMPORT {imp['src']} -> {W}", f"sets {len(imp['sets'])} (new: {', '.join(imp['new']) or '-'}), masks {len(imp['masks'])}"]
    vr = 0.0
    for s in imp["sets"]:
        e = reg["sets"][s["id"]]
        vr += e.get("vram_mb", 0) or 0
        p = e.get("psnr", {})
        lines.append(f"  {s['id']:24s} {s['kind']:6s} {e['res'][0]}x{e['res'][1]} tile {e['tile_m']} m class {e.get('class')} "
                     f"alpha {e.get('alpha')} metal {e.get('metal')} vram {e.get('vram_mb')} MB psnr min "
                     f"{min(p.values()) if p else '-'} ktx2 {'yes' if e.get('ktx2') else 'NO'}")
    for m in imp["masks"]:
        e = reg["masks"][m]
        vr += e.get("vram_mb", 0) or 0
        lines.append(f"  mask {m:24s} kind {e['kind']} set {e['set']} {e['res'][0]}x{e['res'][1]} mean {e.get('mean')} "
                     f"cover>0.5 {e.get('cover_gt_0.5')} vram {e.get('vram_mb')} MB ktx2 {'yes' if e.get('ktx2') else 'NO'}")
    allv = sum((e.get("vram_mb", 0) or 0) for k in ("sets", "masks") for e in reg[k].values())
    lines.append(f"VRAM this batch {vr:.1f} MB; registry all resident {allv:.1f} MB")
    lines += [f"NOTE {n}" for n in imp["notes"]] or ["NOTE none"]
    lines.append(f"numbers: {B}/numbers.txt; sheets: {B}/sheets/<id>.jpg")
    open(os.path.join(B, "summary.txt"), "w").write("\n".join(lines) + "\n")
    print("\n".join(lines[:2] + lines[-3:]))
    print(f"REVIEW_DONE {len(imp['sets'])} sheets")


if __name__ == "__main__":
    main()
