"""C2b: merge ktxenc's summary (D:/WorldPlanner_bench/craft2/ktx_summary.json) into the registry, write vram.csv
(PNG vs KTX2 VRAM and the compression PSNR per set) and, with --proof a,b (sets decoded by ktxenc --decode), a
before/after sheet per set in D:/WorldPlanner_bench/craft2/ktx/: ball rows from the PNG masters and from the BC7/BC5
decode, their difference x8, and 1:1 crops of albedo and normal (master | decode | diff x8)."""
import json
import os
import sys

import numpy as np
from PIL import Image

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import build  # noqa: E402
from lib import F, s2l, Tex, ball_sheet  # noqa: E402

BENCH, REG, ROOT = build.BENCH, build.REG, build.ROOT
BPP = {"albedo": 4, "normal": 4, "height": 1, "rough": 1, "ao": 1}
MBPP = {"mask": 1, "albedo": 4, "height": 1, "field": 2}
ABOUT = (" Shipped maps are KTX2 with full mips (tools/craft_tex2/ktxenc, ISPC BC7 slow quality profile / BC5): ktx2.albedo BC7 sRGB, "
         "ktx2.normal BC5 (rg; rebuild z), ktx2.orm BC7 linear (R ao, G rough, B metal for metal sets else the Toksvig normal variance, A height: see each set's orm_layout); masks: ktx2.albedo "
         "BC7 sRGB and ktx2.mh BC5 (R mask, G height); a set's own masks (<set>_<kind>: wetness, exposure, decay; key set) ship ktx2.mh only, G = the set's height; direction fields (kind direction, key field: RG linear data) ship ktx2.dir BC5 only. vram_mb is the KTX2 upload, vram_mb_png the RGBA8/R8 masters. "
         "The PNG keys point at the masters in assets_src/textures/craft2 (dev fallback): src/textures.rs craft_image "
         "loads KTX2 when present, the PNG otherwise.")


def png_mb(e, bpp):
    tot = 0
    for k, b in bpp.items():
        p = e.get(k)
        if isinstance(p, str) and os.path.exists(os.path.join(ROOT, p)):
            w, h = Image.open(os.path.join(ROOT, p)).size
            tot += w * h * b
    return round(tot * 4 / 3 / 2 ** 20, 1)


def load(p, mode):
    return np.asarray(Image.open(p).convert(mode), F) / 255.0


def tex_png(e):
    a = load(os.path.join(ROOT, e["albedo"]), "RGBA")
    al = a[..., 3] if e.get("alpha", "opaque") != "opaque" else None
    return Tex(s2l(a[..., :3]), al, load(os.path.join(ROOT, e["normal"]), "RGB"),
               load(os.path.join(ROOT, e["rough"]), "L"), load(os.path.join(ROOT, e["ao"]), "L"), e.get("metal", 0))


def tex_dec(e, d):
    a, n, o = (load(os.path.join(d, f"{k}.png"), m) for k, m in (("albedo", "RGBA"), ("normal", "RGB"), ("orm", "RGBA")))
    al = a[..., 3] if e.get("alpha", "opaque") != "opaque" else None
    return Tex(s2l(a[..., :3]), al, n, o[..., 1], o[..., 0], e.get("metal", 0))


def stack(rows):
    w = max(r.shape[1] for r in rows)
    return np.concatenate([np.pad(r, ((0, 0), (0, w - r.shape[1]), (0, 0)), constant_values=24) for r in rows], 0)


def proof(sid, e):
    d = os.path.join(BENCH, "ktx_dec", sid)
    if not os.path.isdir(d):
        print(f"no decode for {sid}")
        return
    out = os.path.join(BENCH, "ktx")
    os.makedirs(out, exist_ok=True)
    rows = []
    for tag, tex in (("PNG master", tex_png(e)), ("KTX2 decode", tex_dec(e, d))):
        r = ball_sheet(os.path.join(out, f"_{sid}_{tag.split()[0]}.jpg"), f"{sid}: {tag}", tex, e["tile_m"], S=256)
        rows.append(np.asarray(r)[..., :3])
    diff = np.clip(np.abs(rows[0].astype(np.int16) - rows[1].astype(np.int16)) * 8, 0, 255).astype(np.uint8)
    crops = []
    for k, m in (("albedo", "RGB"), ("normal", "RGB")):
        a = np.asarray(Image.open(os.path.join(ROOT, e[k])).convert(m))
        b = np.asarray(Image.open(os.path.join(d, f"{k}.png")).convert(m))
        y, x = a.shape[0] // 3, a.shape[1] // 3
        a, b = a[y:y + 320, x:x + 320], b[y:y + 320, x:x + 320]
        crops += [a, b, np.clip(np.abs(a.astype(np.int16) - b.astype(np.int16)) * 8, 0, 255).astype(np.uint8)]
    Image.fromarray(stack(rows + [diff, np.concatenate(crops, 1)])).save(os.path.join(out, f"{sid}.jpg"), quality=90)
    print(f"proof {sid} -> ktx/{sid}.jpg")


ORM_LAYOUT = {"variance": "R ao (+cavity), G rough (alpha^2 averaged per mip, not widened), B normal variance "
                          "sqrt(s2)/0.5 (Toksvig: alpha^2 += 2 s2), A height (linear)",
              "metal": "R ao, G rough (alpha^2 averaged, widened per mip by the normal spread), B metal, A height (linear)"}


def main():
    """merge-only: touches the sets/masks listed in THIS bench's ktx_summary.json (with their KTX2 on disk), nothing
    else, so one family's run never strips another family's ktx2 rows. usage: ktx_reg.py [--bench DIR] [--proof a,b]"""
    global BENCH
    a = sys.argv[1:]
    proofs = a[a.index("--proof") + 1].split(",") if "--proof" in a else []
    draft, refused = "--draft" in a, []
    BENCH = a[a.index("--bench") + 1] if "--bench" in a else BENCH
    s = json.load(open(os.path.join(BENCH, "ktx_summary.json")))
    reg = json.load(open(REG))
    touched = []
    for k, bpp in (("sets", BPP), ("masks", MBPP)):
        for sid, k2 in s.get(k, {}).items():
            e = reg[k].get(sid)
            if e is None or not k2 or not all(os.path.exists(os.path.join(ROOT, p)) for p in k2["ktx2"].values()):
                continue
            if k2.get("bc7") == "basic" and not draft:  # shipped maps are BC7 slow (quality) only
                refused.append(sid)
                continue
            e["vram_mb_png"] = png_mb(e, bpp)
            e["ktx2"], e["vram_mb"], e["psnr"] = k2["ktx2"], k2["vram_mb"], k2["psnr"]
            if k == "sets":
                e["orm_layout"] = ORM_LAYOUT[k2.get("orm_b", "metal")]
            touched.append(sid)
    if ABOUT not in reg.get("about", ""):
        reg["about"] = reg.get("about", "").split(" Shipped maps are KTX2")[0] + ABOUT
    with open(REG, "w") as f:
        json.dump(reg, f, indent=1)
    print(f"KTXREG merged {len(touched)} rows from {BENCH}: {', '.join(touched)}")
    if refused:
        print(f"KTXREG REFUSED {len(refused)} --fast rows (BC7 basic; pass --draft to merge drafts): {', '.join(refused)}")
    cols = ["albedo", "alpha", "normal", "ao", "rough", "height", "mask"]
    tp = tk = 0.0
    low = []
    with open(os.path.join(BENCH, "vram.csv"), "w") as f:
        f.write("id,kind,res,tile_m,px_per_m,height_m,vram_png_mb,vram_ktx2_mb," + ",".join(f"psnr_{c}" for c in cols) + "\n")
        for k in ("sets", "masks"):
            for sid, e in reg[k].items():
                tp += e.get("vram_mb_png", 0) or 0
                tk += e.get("vram_mb", 0) or 0
                p = e.get("psnr", {})
                if p.get("albedo", 99) < 40:
                    low.append(f"{sid} {p.get('albedo')}")
                f.write(f"{sid},{k[:-1]},{e['res'][0]}x{e['res'][1]},{e['tile_m']},{e.get('px_per_m', '')},"
                        f"{e.get('height_m', '')},{e.get('vram_mb_png', '')},{e.get('vram_mb', '')}," + ",".join(str(p.get(c, "")) for c in cols) + "\n")
        f.write(f"TOTAL,,,,,,{round(tp, 1)},{round(tk, 1)}\n")
    mins = {c: min((e.get("psnr", {}).get(c, 99) for k in ("sets", "masks") for e in reg[k].values()), default=99) for c in cols}
    print(f"VRAM all resident: PNG {tp:.1f} MB -> KTX2 {tk:.1f} MB ({tp / max(tk, 1e-9):.2f}x); min PSNR {mins}; albedo < 40 dB: {low or 'none'}")
    for sid in proofs:
        e = reg["sets"].get(sid)
        if e:
            proof(sid, e)


if __name__ == "__main__":
    main()
