"""C2 craft texture library builder (deterministic: the same code and sources give the same bytes).
usage: python tools/craft_tex2/build.py [--only id,id] [--scale 0.125] [--jobs 2] [--no-sheets] [--out DIR]
Writes the PNG masters assets_src/textures/craft2/<id>/{albedo,normal,height,rough,ao}.png (masks: mask, albedo, height), the registry
assets/media/craft_textures.json (C1 loads it), and the proofs in D:/WorldPlanner_bench/craft2/ (balls/, tiles/,
masks/, contact_*.jpg, vram.csv). --scale runs a fast smoke test into --out (default bench craft2/smoke), no registry.
At most 2 worker processes (the PC cap is 6 render processes in total)."""
import json
import math
import os
import sys
import time
import traceback
from multiprocessing import Pool

import numpy as np
from PIL import Image

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import lib  # noqa: E402
from lib import F, rng, s2l, l2s, blur, normal_map, ao_map, to_u8, load_source, Tex, ball_sheet, tiling_sheet  # noqa
import sets_fabric as fab  # noqa: E402
import sets_paper as pap  # noqa: E402
import sets_solid as sol  # noqa: E402
import masks as msk  # noqa: E402

ROOT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
SRC = "D:/WorldPlanner_bench/craft2/src"
BENCH = "D:/WorldPlanner_bench/craft2"
REL = "assets_src/textures/craft2"  # PNG masters (ktxenc ships KTX2 to assets/textures/craft2)
REG = os.path.join(ROOT, "assets", "media", "craft_textures.json")


def src_model(name):
    """which Higgsfield model made a source (D:/WorldPlanner_bench/craft2/src/jobs.txt: name job [model])"""
    if not name:
        return "procedural (no source)"
    try:
        for ln in open(os.path.join(SRC, "jobs.txt")):
            f = ln.split()
            if f and f[0] == name:
                return (f[2] if len(f) > 2 else "nano_banana_2_1") + f" ({name})"
    except OSError:
        pass
    return "missing"

# id: (class, material, phys_mm along u, res (int or (H, W)), generator, source, source opts, extra)
P = dict(delight=0.25, band=0.12)
SETS = {
    "felt_wool": ("felt", "wool felt", 50, 2048, lambda c: fab.felt(c, "wool"), "felt_wool", {}, {}),
    "felt_acrylic": ("felt", "acrylic craft felt", 50, 2048, lambda c: fab.felt(c, "acrylic"), "felt_acrylic", {}, {}),
    "felt_needle": ("felt", "needle felt", 50, 2048, lambda c: fab.felt(c, "needle"), "felt_needle", {}, {}),
    "quilt_calico": ("cotton", "quilt cotton calico", 100, 2048, lambda c: fab.woven(c, "quilt", "print"), "quilt_calico", P, {}),
    "quilt_gingham": ("cotton", "quilt cotton gingham (yarn dyed)", 100, 2048, lambda c: fab.woven(c, "quilt", "gingham"), "quilt_gingham", {}, {}),
    "quilt_paisley": ("cotton", "quilt cotton paisley", 100, 2048, lambda c: fab.woven(c, "quilt", "print"), "quilt_paisley", P, {}),
    "quilt_polka": ("cotton", "quilt cotton polka dot", 100, 2048, lambda c: fab.woven(c, "quilt", "print"), "quilt_polka", P, {}),
    "quilt_star": ("cotton", "quilt cotton star print", 100, 2048, lambda c: fab.woven(c, "quilt", "print"), "quilt_star", P, {}),
    "quilt_repro": ("cotton", "quilt cotton 1860s repro", 100, 2048, lambda c: fab.woven(c, "quilt", "print"), "quilt_repro", P, {}),
    "linen": ("cotton", "linen", 50, 1024, lambda c: fab.woven(c, "linen"), "linen", {}, {}),
    "burlap": ("cotton", "burlap / jute", 100, 2048, lambda c: fab.woven(c, "burlap"), "burlap", {}, {}),
    "denim": ("cotton", "denim 3/1 twill", 50, 2048, lambda c: fab.woven(c, "denim"), "denim", {}, {}),
    "lace": ("cotton", "cotton bobbin lace", 100, 2048, fab.lace, "lace", {}, {}),
    "yarn_knit": ("yarn", "4-ply wool stockinette", 100, 2048, fab.knit, "yarn", {}, {}),
    "yarn_wrap": ("yarn", "4-ply wool wound", 100, 1024, lambda c: fab.wound(c, 22, 4, 35, rough=0.93), "yarn", {}, {}),
    "thread_wound": ("yarn", "2-ply cotton thread wound", 50, 2048,
                     lambda c: fab.wound(c, 160, 2, 40, cover=1.02, rough=0.58, cross=6, ply_mod=0.28), "thread", {}, {}),
    "kraft_liner": ("cardboard", "kraft liner (flute ridges along v)", 50, 2048, lambda c: pap.paper(c, "kraft"), "kraft", {}, {}),
    "chipboard": ("cardboard", "grey chipboard", 50, 2048, lambda c: pap.paper(c, "chip"), "chipboard", {}, {}),
    "corrugated_edge": ("cardboard", "C-flute cut edge strip", 50, (164, 2048), pap.corrugated_edge, "kraft", {},
                        {"strip": True, "tile_v_m": 0.04}),
    "boxboard_print": ("print", "printed box board (print-only)", 100, 2048, pap.boxboard, "boxboard", dict(delight=0.2, band=0.12, crop=0.04), {}),
    "paper_cartridge": ("paper", "cartridge paper", 50, 2048, lambda c: pap.paper(c, "cartridge"), "cartridge", {}, {}),
    "paper_watercolour": ("paper", "cold-press watercolour", 50, 1024, lambda c: pap.paper(c, "watercolour"), "watercolour", {}, {}),
    "paper_newsprint": ("paper", "newsprint", 50, 2048, lambda c: pap.paper(c, "newsprint"), "newsprint", {}, {}),
    "paper_tissue": ("paper", "tissue (translucent)", 50, 2048, lambda c: pap.paper(c, "tissue"), "tissue", {}, {}),
    "paper_washi": ("paper", "washi (kozo)", 100, 2048, lambda c: pap.paper(c, "washi"), "washi", {}, {}),
    "papier_mache": ("paper", "papier-mache strips", 100, 2048, pap.papier_mache, "papier_mache", {}, {}),
    "clay_plasticine": ("clay", "plasticine with thumbprints", 50, 2048, sol.clay, "clay", {}, {}),
    "wood_balsa": ("wood", "balsa", 50, 1024, lambda c: sol.wood(c, "balsa"), "balsa", {}, {}),
    "wood_craftstick": ("wood", "birch craft stick", 50, 1024, lambda c: sol.wood(c, "craftstick"), "craftstick", {}, {}),
    "wood_toy_paint": ("wood", "painted toy wood (enamel)", 50, 1024, sol.toy_paint, "toy", {}, {}),
    "cork": ("wood", "agglomerated cork", 50, 2048, sol.cork, "cork", {}, {}),
    "wood_matchstick": ("wood", "aspen matchstick splint", 50, 2048, lambda c: sol.wood(c, "matchstick"), "matchstick", {}, {}),
    "foil_crumpled": ("metal", "crumpled aluminium foil", 100, 2048, sol.foil, "foil", {}, {}),
    "tin_sheet": ("metal", "tinplate sheet", 100, 2048, sol.tin, "tin", {}, {}),
    "wax_candle": ("wax", "candle wax", 50, 2048, sol.wax, "wax", {}, {}),
}
MASKS = {
    "mould": ("mould", 200, 2048, msk.mould, "mould", "felt_wool"),
    "stain": ("stain", 200, 2048, msk.stain, None, "kraft_liner"),
    "soot": ("soot", 200, 2048, msk.soot, None, "paper_cartridge"),
    "dust": ("dust", 200, 2048, msk.dust, None, "felt_acrylic"),
    "rust": ("rust", 200, 2048, msk.rust, "rust", "tin_sheet"),
    "moth": ("moth", 100, 2048, msk.moth, None, "felt_wool"),
    "fray": ("fray", 100, (512, 2048), msk.fray, None, "burlap"),
}


class Ctx:
    def __init__(self, sid, shape, px, src, raw):
        self.sid, self.shape, self.px, self.src, self.raw = sid, shape, px, src, raw
        self.r = rng(sid)


def _shape(res, scale):
    H, W = (res, res) if isinstance(res, int) else res
    return max(16, int(round(H * scale))), max(16, int(round(W * scale)))


def _sources(name, shape, opts):
    path = os.path.join(SRC, f"{name}.png") if name else None
    if not path or not os.path.exists(path):
        c = np.full(shape + (3,), 0.3, F)
        return c, c
    src = load_source(path, shape, **opts)
    raw = s2l(np.asarray(Image.open(path).convert("RGB").resize((shape[1], shape[0]), Image.LANCZOS), F) / 255.0)
    return src, raw


def _vram(files):
    tot = 0
    for path, bpp in files:
        w, h = Image.open(path).size
        tot += w * h * bpp
    return tot * 4 / 3 / 2 ** 20


def build_set(sid, scale, outdir, sheets):
    cls, material, phys, res, gen, sname, sopt, extra = SETS[sid]
    shape = _shape(res, scale)
    px = phys / shape[1]
    t0 = time.time()
    src, raw = _sources(sname, shape, sopt)
    o = gen(Ctx(sid, shape, px, src, raw))
    h = o["h"].astype(np.float64)
    lo, hi = np.percentile(h, 0.02), np.percentile(h, 99.98)
    h = np.clip(h, lo, hi).astype(F)
    nrm = normal_map(h, px)
    ao = ao_map(h, px, o.get("ao_mm", 0.5))
    hn = (h - lo) / max(hi - lo, 1e-9)
    d = os.path.join(outdir, sid)
    os.makedirs(d, exist_ok=True)
    alb8 = to_u8(l2s(o["alb"]))
    if o.get("alpha") is not None:
        alb8 = np.concatenate([alb8, to_u8(o["alpha"])[..., None]], -1)
    n8 = to_u8(nrm * 0.5 + 0.5)
    h8 = to_u8(hn)
    rough = np.clip(o["rough"], 0.03, 1.0)
    files = {"albedo": (alb8, 4), "normal": (n8, 4), "height": (h8, 1), "rough": (to_u8(rough), 1), "ao": (to_u8(ao), 1)}
    paths = []
    for k, (a, bpp) in files.items():
        p = os.path.join(d, f"{k}.png")
        Image.fromarray(a).save(p, optimize=False, compress_level=6)
        paths.append((p, bpp))
    tile_m = phys * lib.CRAFT_SCALE / 1000.0
    meta = {"class": cls, "material": material, "tile_m": tile_m, "phys_mm": phys, "res": [shape[0], shape[1]],
            "px_per_m": round(shape[1] / tile_m), "height_m": round(float(hi - lo) * lib.CRAFT_SCALE / 1000.0, 6),
            "metal": int(o.get("metal", 0)), "alpha": o.get("alpha_mode", "opaque") if o.get("alpha") is not None else "opaque",
            "vram_mb": round(_vram(paths), 1)}
    for k in files:
        meta[k] = f"{REL}/{sid}/{k}.png"
    meta.update({k: v for k, v in extra.items() if k != "strip"})
    meta["albedo_src"] = src_model(sname)
    if sheets:
        os.makedirs(os.path.join(outdir if scale != 1 else BENCH, "balls"), exist_ok=True)
        os.makedirs(os.path.join(outdir if scale != 1 else BENCH, "tiles"), exist_ok=True)
        base = outdir if scale != 1 else BENCH
        tex = Tex(o["alb"], o.get("alpha"), nrm * 0.5 + 0.5, rough, ao, o.get("metal", 0))
        row = ball_sheet(os.path.join(base, "balls", f"{sid}.jpg"), f"{sid}: {material}", tex, tile_m,
                         S=max(64, int(288 * min(1.0, scale * 4))), strip=extra.get("strip", False))
        Image.fromarray(row).save(os.path.join(base, "balls", f"_row_{sid}.png"))
        tiling_sheet(os.path.join(base, "tiles", f"{sid}.jpg"), alb8, n8, h8)
    meta["seconds"] = round(time.time() - t0, 1)
    return meta


def build_mask(mid, scale, outdir, sheets):
    kind, phys, res, gen, sname, preview = MASKS[mid]
    shape = _shape(res, scale)
    px = phys / shape[1]
    t0 = time.time()
    src, raw = _sources(sname, shape, {})
    o = gen(Ctx(mid, shape, px, src, raw))
    d = os.path.join(outdir, mid)
    os.makedirs(d, exist_ok=True)
    m8 = to_u8(o["mask"])
    a8 = to_u8(l2s(o["alb"]))
    if shape[1] >= 2048:
        a8 = np.asarray(Image.fromarray(a8).resize((shape[1] // 2, shape[0] // 2), Image.LANCZOS))
    paths = [(os.path.join(d, "mask.png"), 1), (os.path.join(d, "albedo.png"), 4)]
    Image.fromarray(m8).save(paths[0][0])
    Image.fromarray(a8).save(paths[1][0])
    tile_m = phys * lib.CRAFT_SCALE / 1000.0
    meta = {"kind": kind, "tile_m": tile_m, "phys_mm": phys, "res": [shape[0], shape[1]],
            "mask": f"{REL}/_masks/{mid}/mask.png", "albedo": f"{REL}/_masks/{mid}/albedo.png",
            "albedo_src": src_model(sname)}
    if o.get("h") is not None:
        h = o["h"].astype(np.float64)
        lo, hi = np.percentile(h, 0.02), np.percentile(h, 99.98)
        p = os.path.join(d, "height.png")
        Image.fromarray(to_u8((np.clip(h, lo, hi) - lo) / max(hi - lo, 1e-9))).save(p)
        paths.append((p, 1))
        meta["height"] = f"{REL}/_masks/{mid}/height.png"
        meta["height_m"] = round(float(hi - lo) * lib.CRAFT_SCALE / 1000.0, 6)
    if mid == "fray":
        meta["tile_v_m"] = round(shape[0] * px * lib.CRAFT_SCALE / 1000.0, 4)
        meta["note"] = "edge strip: u along the cut edge, v from the cloth body (v=0) out through the loose threads"
    if mid == "moth":
        meta["note"] = "mask 1 = hole (cut, show the backing), ~0.3-0.6 = grazed/thinned rim and loose strands"
    meta["vram_mb"] = round(_vram(paths), 1)
    if sheets:
        base = outdir if scale != 1 else BENCH
        os.makedirs(os.path.join(base, "masks"), exist_ok=True)
        bp = os.path.join(os.path.dirname(outdir), preview, "albedo.png")
        b = np.asarray(Image.open(bp).convert("RGB").resize((shape[1], shape[0])), F) / 255.0 if os.path.exists(bp) \
            else np.full(shape + (3,), 0.5, F)
        m = o["mask"][..., None]
        bl = s2l(b)
        if mid == "moth" or mid == "fray":
            comp = bl * (1 - m) * 0 + bl * m if mid == "fray" else bl * (1 - m) + 0.02 * m
        else:
            comp = bl * (1 - m) + o["alb"] * m
        a8f = np.asarray(Image.fromarray(a8).resize((shape[1], shape[0])))
        panels = [np.repeat(m8[..., None], 3, -1), a8f, to_u8(l2s(comp))]
        Image.fromarray(np.concatenate(panels, 1)).resize((3 * 640, int(640 * shape[0] / shape[1]))).save(
            os.path.join(base, "masks", f"{mid}.jpg"), quality=88)
    meta["seconds"] = round(time.time() - t0, 1)
    return meta


def work(args):
    kind, sid, scale, outdir, sheets = args
    try:
        if kind == "set":
            return kind, sid, build_set(sid, scale, outdir, sheets), None
        return kind, sid, build_mask(sid, scale, os.path.join(outdir, "_masks"), sheets), None
    except Exception:
        return kind, sid, None, traceback.format_exc()


def contact(base, ids, name, cols=3):
    rows = [np.asarray(Image.open(os.path.join(base, "balls", f"_row_{i}.png"))) for i in ids
            if os.path.exists(os.path.join(base, "balls", f"_row_{i}.png"))]
    if not rows:
        return
    h, w = rows[0].shape[:2]
    while len(rows) % cols:
        rows.append(np.zeros_like(rows[0]))
    grid_ = [np.concatenate(rows[i:i + cols], 1) for i in range(0, len(rows), cols)]
    im = Image.fromarray(np.concatenate(grid_, 0))
    im = im.resize((im.width // 2, im.height // 2), Image.LANCZOS)
    im.save(os.path.join(base, name), quality=88)


def main():
    a = sys.argv[1:]
    only = a[a.index("--only") + 1].split(",") if "--only" in a else None
    scale = float(a[a.index("--scale") + 1]) if "--scale" in a else 1.0
    jobs = min(2, int(a[a.index("--jobs") + 1])) if "--jobs" in a else 2
    sheets = "--no-sheets" not in a
    outdir = a[a.index("--out") + 1] if "--out" in a else (os.path.join(ROOT, REL) if scale == 1 else
                                                          os.path.join(BENCH, "smoke"))
    sids = [s for s in SETS if not only or s in only]
    mids = [m for m in MASKS if not only or m in only]
    groups = [[("set", s, scale, outdir, sheets) for s in sids], [("mask", m, scale, outdir, sheets) for m in mids]]
    res = []
    with Pool(jobs) as pool:
        for tasks in groups:
            for kind, sid, meta, err in pool.imap_unordered(work, tasks):
                if err:
                    print(f"FAIL {sid}\n{err}", flush=True)
                else:
                    print(f"OK {sid} {meta.get('res')} {meta['seconds']}s vram {meta['vram_mb']} MB"
                          f" height_m {meta.get('height_m')}", flush=True)
                res.append((kind, sid, meta, err))
    fails = [r for r in res if r[3]]
    base = BENCH if scale == 1 else outdir
    if sheets:
        contact(base, list(SETS), "contact_balls.jpg")
    if scale == 1:
        reg = {"sets": {}, "masks": {}}
        if os.path.exists(REG):
            reg = json.load(open(REG))
        reg["about"] = ("C2 craft texture library (tools/craft_tex2): tileable PBR sets baked from real micro-geometry "
                        "(fibres, threads, plies, flutes, strips, thumbprints) with Higgsfield nano_banana_2_1 albedo "
                        "sources for colour. tile_m is game metres at the craft scale (1 real mm = 1 game cm); "
                        "normal maps OpenGL +Y (glTF/Bevy); height 0..1 spans height_m; rough/ao linear L8; "
                        "albedo sRGB (alpha: cutout/blend where noted); metal 1 = metallic. Masks: 0..1 coverage plus "
                        "the decay albedo (and height where useful), tile_m in game metres.")
        reg["craft_scale"] = lib.CRAFT_SCALE
        for kind, sid, meta, err in res:
            if meta:
                reg["sets" if kind == "set" else "masks"][sid] = meta
        reg["sets"] = dict(sorted(reg["sets"].items()))
        reg["masks"] = dict(sorted(reg["masks"].items()))
        os.makedirs(os.path.dirname(REG), exist_ok=True)
        with open(REG, "w") as f:
            json.dump(reg, f, indent=1)
        with open(os.path.join(BENCH, "vram.csv"), "w") as f:
            f.write("id,kind,res,tile_m,px_per_m,height_m,vram_mb,seconds\n")
            tot = 0.0
            for k in ("sets", "masks"):
                for sid, m in reg[k].items():
                    tot += m["vram_mb"]
                    f.write(f"{sid},{k[:-1]},{m['res'][0]}x{m['res'][1]},{m['tile_m']},{m.get('px_per_m', '')},"
                            f"{m.get('height_m', '')},{m['vram_mb']},{m.get('seconds', '')}\n")
            f.write(f"TOTAL,,,,,,{round(tot, 1)},\n")
        print(f"registry {REG}: {len(reg['sets'])} sets, {len(reg['masks'])} masks, all-resident VRAM {tot:.0f} MB")
    print(f"DONE {len(res) - len(fails)} ok, {len(fails)} failed")
    sys.exit(1 if fails else 0)


if __name__ == "__main__":
    main()
