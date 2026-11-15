"""I3: one Craft Atelier (GPT) batch -> craft2 PNG masters + merge-only registry rows + review cells. Run by import.sh.
usage: python -E -P import_atelier.py <batch dir> <worktree root> <bench> [--only a,b] [--existing] [--hero a,b] [--alpha-src]
- <batch dir> is searched (3 levels) for the folder holding <id>/<id>.json (GPT's textures/ folder).
- sets: 2048 px (2x box of the 4K source) by default; --hero ids keep 4096. Normals stay OpenGL +Y (a DirectX source
  is flipped to +Y). Masters go to assets_src/textures/craft2/<id>/ (albedo, normal, height, rough, ao).
- registry rows are merge-only (assets/media/craft_textures.json): an existing id keeps its row and only tile_m,
  phys_mm, height_m, res, px_per_m, metal and albedo_src are refreshed (round 1's fields, so a re-import is a no-op);
  a new id gets a class row from CLASS_OF (else a keyword guess, noted). --existing: only ids the registry has.
  --alpha-src: an existing opaque set that ships an opacity map becomes "cutout".
- <id>_detail: a 1K row (detail_of <id>); the base row gains "detail".
- strips (a non-square source, e.g. round 2's 4096x512 corrugated_edge): native shape up to 4096 on the long side;
  when the registry already holds a square set of that id the strip becomes <id>_strip, so the square set stays.
- masks: every extra map <id>_<name>.png beyond the PBR maps (wetness, exposure, mask, ...) becomes the masks row
  <id>_<name> (kind, set, the set's height for G), at the set's resolution.
- review cells (bench/cells/<id>/): OLD (the masters before this import; for a new id its BASE_OF set) and NEW
  spheres at 0.3, 1 and 5 m plus NEW drapes, rendered from the masters on disk; review.py builds the sheets.
- ATL2 (Atelier V2 layout): every folder at the shallowest level holding <id>/<id>.json is read (textures/ and micro/).
  micro/<base>_micro (JSON kind micro_detail) becomes the 1K <base>_detail row with the README micro contract. A JSON
  with endpoint_maps / clean_material is a decay set: class <clean's class>_decay, decay_of the clean set, the paint
  contract and its <id>_decay_mask row (kind decay). _nap_direction is a direction field (kind direction: field.png,
  RG linear, ktxenc dir.ktx2 BC5), never a 0-1 mask; other <x>_mask maps get kind <x>. tile_v_m is kept where it
  differs (strings: cylindrical UV note; the 4096x512 strip: repeat U, clamp V). The pick guard mirrors mat.rs
  pick_sets per engine class and exits before any master is written if a decay set would be loaded.
Writes bench/import.json (sets, masks, notes, picks) and bench/ktx_ids.txt (the ids for ktxenc --only)."""
import json
import os
import sys
from concurrent.futures import ProcessPoolExecutor

import numpy as np
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))  # tools/craft_tex2 (lib: Tex, renderers)
Image.MAX_IMAGE_PIXELS = 8192 * 8192 + 1  # 4K sources and strips; anything bigger is refused, not decoded
SRC, ROOT, OUT = (sys.argv[1:4] + [None] * 3)[:3]
REG = os.path.join(ROOT, "assets", "media", "craft_textures.json") if ROOT else None
REL = "assets_src/textures/craft2"
PBR = ("basecolor", "normal_gl", "height", "roughness", "ao")
STD = set(PBR) | {"orm", "opacity", "preview", "normal_dx", "normal"}
KIND_OF = {"mask": "decay", "decay_mask": "decay"}  # aux map name -> mask kind (else <x>_mask -> x, else the name)
DIR_MAPS = {"nap_direction"}  # direction fields: RG linear data (field.png, kind direction), never a 0-1 mask
MICRO_CONTRACT = ("Atelier V2 micro: colour is a neutral ratio field (divide the decoded linear colour by its per-channel "
                  "mean, then a restrained modulation); height is zero-centred ((h - 0.5) * height_m added to the macro "
                  "height, which stays); roughness is a small modulation; normal and height fade from full at fade_m[0] "
                  "(0.3 m) to zero at fade_m[1] (1 m)")
DECAY_CONTRACT = ("Atelier V2 decay: endpoint maps are NOT pre-multiplied. M = clamp(P,0,1) * D (P = the painted location "
                  "amount, D = the decay_mask row, graded); result = mix(clean, endpoint, M) applied once: albedo in linear, "
                  "roughness and metal by their fields, normals renormalised; opacity = mix(clean opacity (1 if opaque), "
                  "endpoint opacity, M); elevation in metres = mix((h_clean - 0.5) * decay_of height_m, (h - 0.5) * height_m, M)")
# new ids -> (class, material). Round 2 ids from share/gpt_texture_refs_v2/GPT_REQUEST.md; decay sets get
# "<class>_decay" so mat.rs pick_sets (first set of a class in id order) never swaps a class's set for a decayed one.
CLASS_OF = {
    "kraft_liner_weathered": ("cardboard", "weathered kraft liner (wetness + exposure masks)"),
    "felt_moth_rot": ("felt_decay", "moth-rotted wool felt"), "cardboard_water_rot": ("cardboard_decay", "water-rotted cardboard"),
    "paper_burnt": ("paper_decay", "burnt paper"), "quilt_mildew": ("cotton_decay", "mildewed quilt cotton"),
    "tin_rust_tarnish": ("metal_decay", "rusted, tarnished tinplate"), "knit_laddered": ("yarn_decay", "laddered knit"),
    "wax_soot": ("wax_decay", "sooted candle wax"), "stuffing": ("cotton", "stuffing and wadding"),
    "wadding": ("cotton", "wadding"), "twine": ("yarn", "twine and jute string"), "jute_string": ("yarn", "jute string"),
    "embroidery_thread": ("yarn", "embroidery thread"), "moss_dried": ("moss", "dried moss tufts"),
    "moss": ("moss", "dried moss tufts"), "cardboard_painted": ("cardboard", "poster-painted cardboard, chipped"),
    "painted_cardboard": ("cardboard", "poster-painted cardboard, chipped"),
    # Atelier V2 new stocks: the nearest existing registry class (no moss class: dried moss is a fibre mat, felt)
    "cotton_stuffing": ("cotton", "loose cotton stuffing (airy puffs, curling filaments)"),
    "cotton_wadding": ("cotton", "pressed cotton wadding"), "twine_string": ("yarn", "twisted twine string"),
    "dried_moss_tufts": ("felt", "dried craft moss tufts (plant fibre mat, alpha gaps)"),
}
KEYWORDS = [("felt", "felt"), ("kraft", "cardboard"), ("cardboard", "cardboard"), ("chipboard", "cardboard"),
            ("corrugated", "cardboard"), ("boxboard", "print"), ("paper", "paper"), ("washi", "paper"),
            ("mache", "paper"), ("quilt", "cotton"), ("burlap", "cotton"), ("denim", "cotton"), ("linen", "cotton"),
            ("lace", "cotton"), ("stuffing", "cotton"), ("wadding", "cotton"), ("knit", "yarn"), ("yarn", "yarn"),
            ("thread", "yarn"), ("twine", "yarn"), ("jute", "yarn"), ("string", "yarn"), ("tin", "metal"),
            ("foil", "metal"), ("wood", "wood"), ("cork", "wood"), ("balsa", "wood"), ("clay", "clay"),
            ("wax", "wax"), ("moss", "moss")]
DECAY_WORDS = ("rot", "burnt", "mildew", "rust", "tarnish", "ladder", "soot", "decay", "moth")
BASE_OF = {"kraft_liner_weathered": "kraft_liner", "felt_moth_rot": "felt_wool", "cardboard_water_rot": "kraft_liner",
           "paper_burnt": "paper_cartridge", "quilt_mildew": "quilt_calico", "tin_rust_tarnish": "tin_sheet",
           "knit_laddered": "yarn_knit", "wax_soot": "wax_candle", "cardboard_painted": "kraft_liner",
           "painted_cardboard": "kraft_liner"}
# mat.rs pick_sets mirrored per engine class (mod.rs class::NAMES): prefer(), then sets of alias(class), then of the
# class itself, in id order (serde_json Map is sorted), only sets of the common shape (the most common first-pick res)
NAMES = ("neutral", "felt", "cardboard", "paper", "wood", "cotton", "pompom", "yarn", "thread", "stuffing", "clay", "tin",
         "wax", "flute", "fabric", "impostor")
ALIAS = {"pompom": "yarn", "thread": "yarn", "stuffing": "cotton", "fabric": "cotton", "tin": "metal", "flute": "cardboard"}
PREFER = {"felt": "felt_wool", "cardboard": "kraft_liner", "flute": "kraft_liner", "yarn": "yarn_wrap", "pompom": "yarn_wrap",
          "thread": "thread_wound", "stuffing": "felt_needle", "cotton": "felt_needle", "fabric": "linen", "tin": "tin_sheet"}
SCALES = (0.3, 1.0, 5.0)
BACK = np.array([0.16, 0.16, 0.165], np.float32)


def box2(a):
    return 0.25 * (a[0::2, 0::2] + a[1::2, 0::2] + a[0::2, 1::2] + a[1::2, 1::2])


def down(a, k):
    for _ in range(k):
        a = box2(a)
    return a


def s2l(c):
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def l2s(c):
    c = np.clip(c, 0, 1)
    return np.where(c <= 0.0031308, c * 12.92, 1.055 * c ** (1 / 2.4) - 0.055)


def u8(a):
    return (np.clip(a, 0, 1) * 255 + 0.5).astype(np.uint8)


def gray(p):
    im = Image.open(p)
    a = np.asarray(im)
    return a.astype(np.float32) / (65535.0 if a.dtype == np.uint16 or im.mode.startswith("I") else 255.0)


def arg_list(a, flag):
    return [x for x in a[a.index(flag) + 1].split(",") if x] if flag in a else []


def find_textures(path, depth=3):
    """Every folder at the shallowest level whose children hold <name>/<name>.json (V2: textures/ and micro/)."""
    level = [path]
    for _ in range(depth + 1):
        hit = [d for d in level if any(os.path.isfile(os.path.join(d, k, f"{k}.json")) for k in os.listdir(d))]
        if hit:
            return hit
        level = [os.path.join(d, k) for d in level for k in sorted(os.listdir(d)) if os.path.isdir(os.path.join(d, k))]
    return None


def class_of(src_id):
    if src_id in CLASS_OF:
        return CLASS_OF[src_id] + (None,)
    cls = next((c for w, c in KEYWORDS if w in src_id), "misc")
    if any(w in src_id for w in DECAY_WORDS):
        cls += "_decay"
    return cls, src_id.replace("_", " "), f"class {cls} guessed from the id (add {src_id} to CLASS_OF)"


def tex_of(root, e):
    from lib import Tex  # noqa: E402
    g = lambda p, m: np.asarray(Image.open(os.path.join(root, p)).convert(m), np.float32) / 255.0  # noqa: E731
    a = g(e["albedo"], "RGBA")
    al = a[..., 3] if e.get("alpha", "opaque") != "opaque" else None
    return Tex(s2l(a[..., :3]), al, g(e["normal"], "RGB"), np.clip(g(e["rough"], "L"), 0.03, 1), g(e["ao"], "L"),
               e.get("metal", 0))


def has_masters(root, e):
    return e is not None and all(isinstance(e.get(k), str) and os.path.exists(os.path.join(root, e[k]))
                                 for k in ("albedo", "normal", "rough", "ao"))


def cells(tex, tile_m, strip, S=int(os.environ.get("ATELIER_CELL_S", 224))):
    import lib  # noqa: E402
    out = {}
    for sc in SCALES:
        if strip:
            out[f"sphere_{sc}"] = lib.tone(lib.render_flat(tex, S, grazing=sc < 1))
            continue
        for nm, fn in (("sphere", lib.render_sphere), ("drape", lib.render_drape)):
            im = fn(tex, sc, tile_m, 2 * S, BACK)
            out[f"{nm}_{sc}"] = lib.tone(0.25 * (im[0::2, 0::2] + im[1::2, 0::2] + im[0::2, 1::2] + im[1::2, 1::2]))
    return out


def save_cells(d, tag, cs, keep=("sphere",)):
    os.makedirs(d, exist_ok=True)
    for k, a in cs.items():
        if k.split("_")[0] in keep:
            Image.fromarray(a).save(os.path.join(d, f"{tag}_{k}.png"))


def one(job):
    """Masters (+ aux masks) for one set; OLD cells first (before anything is overwritten), NEW cells from disk."""
    sid, src_id, entry, plan = job
    d = plan["dir"]
    cd = os.path.join(OUT, "cells", sid)
    strip = plan["kind"] == "strip"
    if plan.get("old"):
        oe = plan["old"][0]  # this id's masters before the import, or its BASE_OF set for a new id (import.json "old")
        save_cells(cd, "OLD", cells(tex_of(ROOT, oe), oe["tile_m"], oe["res"][0] != oe["res"][1]))
    k = plan["steps"]
    dst = os.path.join(ROOT, REL, sid)
    os.makedirs(dst, exist_ok=True)
    alb = down(s2l(np.asarray(Image.open(os.path.join(d, f"{src_id}_basecolor.png")).convert("RGB")).astype(np.float32) / 255), k)
    op = os.path.join(d, f"{src_id}_opacity.png")
    alpha = down(gray(op), k) if os.path.exists(op) and entry.get("alpha", "opaque") != "opaque" else None
    a8 = u8(l2s(alb))
    Image.fromarray(np.concatenate([a8, u8(alpha)[..., None]], -1) if alpha is not None else a8).save(os.path.join(dst, "albedo.png"))
    n = down(np.asarray(Image.open(os.path.join(d, f"{src_id}_normal_gl.png")).convert("RGB")).astype(np.float32) / 255 * 2 - 1, k)
    if plan["flip_y"]:
        n[..., 1] = -n[..., 1]
    n /= np.maximum(np.linalg.norm(n, axis=-1, keepdims=True), 1e-6)
    Image.fromarray(u8(n * 0.5 + 0.5)).save(os.path.join(dst, "normal.png"))
    for key, name in (("height", "height"), ("rough", "roughness"), ("ao", "ao")):
        Image.fromarray(u8(down(gray(os.path.join(d, f"{src_id}_{name}.png")), k))).save(os.path.join(dst, f"{key}.png"))
    stats = {}
    for name, mid in plan["aux"]:
        m = down(gray(os.path.join(d, f"{src_id}_{name}.png")), k)
        md = os.path.join(ROOT, REL, "_masks", mid)
        os.makedirs(md, exist_ok=True)
        if name in DIR_MAPS:  # RG direction, linear: box-averaged vectors (not renormalised); B is not carried
            rg = np.zeros(m.shape[:2] + (3,), np.float32)
            rg[..., :2] = m[..., :2]
            Image.fromarray(u8(rg)).save(os.path.join(md, "field.png"))
            stats[mid] = {"mean_rg": [round(float(m[..., c].mean()), 3) for c in (0, 1)],
                          "len_mean": round(float(np.hypot(m[..., 0] * 2 - 1, m[..., 1] * 2 - 1).mean()), 3),
                          "src_b_mean": round(float(m[..., 2].mean()), 3), "src_b_std": round(float(m[..., 2].std()), 3)}
            continue
        m = m[..., 0] if m.ndim == 3 else m
        Image.fromarray(u8(m)).save(os.path.join(md, "mask.png"))
        stats[mid] = {"mean": round(float(m.mean()), 3), "cover_gt_0.5": round(float((m > 0.5).mean()), 3)}
    save_cells(cd, "NEW", cells(tex_of(ROOT, entry), entry["tile_m"], strip), keep=("sphere", "drape"))
    return sid, stats


def picks(sets):
    """mat.rs pick_sets per engine class: prefer(), then alias(class) sets, then the class's own, in id order; only sets
    of the common shape (the most common res among the classes' first candidates) are taken."""
    def cands(n):
        v = [PREFER[n]] if PREFER.get(n) in sets else []
        return list(dict.fromkeys(v + [s for w in (ALIAS.get(n, n), n) for s in sorted(sets) if sets[s].get("class") == w]))
    firsts = [tuple(sets[c[0]].get("res", ())) for c in map(cands, NAMES) if c]
    shape = max(set(firsts), key=lambda r: (firsts.count(r), r[:1])) if firsts else None
    return {n: next((s for s in cands(n) if tuple(sets[s].get("res", ())) == shape), None) for n in NAMES if cands(n)}


def main():
    a = sys.argv[4:]
    only, hero = set(arg_list(a, "--only")), set(arg_list(a, "--hero"))
    reg = json.load(open(REG))
    sets, masks = reg["sets"], reg.setdefault("masks", {})
    pick0 = picks(sets)
    notes, plans = [], []
    ids = sorted((s, os.path.join(t, s)) for t in SRC_T for s in os.listdir(t) if os.path.isfile(os.path.join(t, s, f"{s}.json")))
    for src_id, d in ids:
        if only and src_id not in only and not (src_id.endswith("_micro") and f"{src_id[:-6]}_detail" in only):
            continue
        try:
            meta = json.load(open(os.path.join(d, f"{src_id}.json")))
            tile_m, relief = float(meta["tile_m"]), float(meta.get("relief_m", meta.get("height_m", 0.0)))
        except Exception as ex:  # noqa: BLE001
            notes.append(f"SKIP {src_id}: bad json ({ex})")
            continue
        tv = float(meta.get("tile_v_m", tile_m))
        clean = meta.get("clean_material") or meta.get("decay_base_material")
        decay = bool(meta.get("endpoint_maps") or meta.get("kind") == "decay") and clean in sets
        miss = [m for m in PBR if not os.path.exists(os.path.join(d, f"{src_id}_{m}.png"))]
        if miss or not 0.005 <= min(tile_m, tv) <= max(tile_m, tv) <= 50 or not 0 <= relief <= 0.2:
            notes.append(f"SKIP {src_id}: missing {miss} or tile_m {tile_m} / relief_m {relief} out of range")
            continue
        sizes = {m: Image.open(os.path.join(d, f"{src_id}_{m}.png")).size for m in PBR}
        w, h = sizes["basecolor"]
        if len(set(sizes.values())) != 1 or w & (w - 1) or h & (h - 1):
            notes.append(f"SKIP {src_id}: map sizes {sizes} (all equal, powers of two)")
            continue
        micro = src_id.endswith("_micro") or meta.get("kind") == "micro_detail"
        kind = "detail" if src_id.endswith("_detail") or micro else ("strip" if w != h else "set")
        base = (meta.get("intended_material") or (src_id[:-6] if src_id.endswith("_micro") else src_id[:-7])) if kind == "detail" else src_id
        sid = f"{base}_detail" if kind == "detail" else src_id
        if kind == "strip" and sid in sets and sets[sid]["res"][0] == sets[sid]["res"][1]:
            sid = f"{src_id}_strip"
            notes.append(f"STRIP {src_id} {w}x{h} -> {sid} (the square {src_id} set stays), tile {tile_m} x {tv} m: "
                         "repeat U along the cut edge, clamp V")
        if "--existing" in a and sid not in sets:
            continue
        cap = 1024 if kind == "detail" else (4096 if sid in hero or kind == "strip" else 2048)
        steps = 0
        while max(w, h) >> steps > cap:
            steps += 1
        ow, oh = w >> steps, h >> steps
        conv = str(meta.get("normal_convention", "OpenGL"))
        flip = "directx" in conv.lower() or "-y" in conv.lower()
        if flip:
            notes.append(f"NORMAL {src_id}: '{conv}' -> flipped to OpenGL +Y")
        metal = int(round(float(meta.get("metallic", 0))))
        how = f"{1 << steps}x box to {ow}" if steps else f"native {ow}" + (f"x{oh}" if ow != oh else "")
        old = sets.get(sid)
        if old is not None:
            e = json.loads(json.dumps(old))
            if "--alpha-src" in a and e.get("alpha", "opaque") == "opaque" and os.path.exists(os.path.join(d, f"{src_id}_opacity.png")):
                e["alpha"] = "cutout"
                notes.append(f"ALPHA {sid}: opaque -> cutout (ships an opacity map)")
        else:
            if kind in ("detail", "strip") and base in sets:
                cls, mat, note = sets[base].get("class"), sets[base].get("material", base) + (" (micro detail)" if kind == "detail" else ("" if "strip" in sets[base].get("material", "") else " (strip)")), None
            elif decay:  # the JSON names its clean set: <clean's class>_decay keeps it out of every class's pick
                cls, note = f"{sets[clean].get('class')}_decay", None
                mat = CLASS_OF.get(src_id, ("", f"{meta.get('decay_type', 'decayed')} {sets[clean].get('material', clean)}"))[1]
            else:
                cls, mat, note = class_of(src_id)
            if note:
                notes.append(f"CLASS {sid}: {note}")
            p = f"{REL}/{sid}"
            e = {"class": cls, "material": mat, "alpha": "cutout" if meta.get("opacity") and kind != "detail" else "opaque",
                 "albedo": f"{p}/albedo.png", "normal": f"{p}/normal.png", "height": f"{p}/height.png",
                 "rough": f"{p}/rough.png", "ao": f"{p}/ao.png"}
            if kind == "detail":
                e["detail_of"] = base
                if micro:
                    e["detail_contract"], e["fade_m"] = MICRO_CONTRACT, [0.3, float(meta.get("near_distance_m", 1.0))]
            if decay:
                e["decay_of"], e["endpoint_maps"], e["decay_mask"] = clean, True, f"{sid}_decay_mask"
                e["decay_contract"] = DECAY_CONTRACT
            elif str(cls).endswith("_decay") and BASE_OF.get(src_id) in sets:
                e["decay_of"] = BASE_OF[src_id]
            if kind == "strip":
                e["shape"] = "strip"
        e["tile_m"] = meta["tile_m"]; e["phys_mm"] = round(meta["tile_m"] * 100)
        e["height_m"] = meta.get("relief_m", relief); e["res"] = [ow, oh]; e["px_per_m"] = round(ow / meta["tile_m"])
        e["metal"] = metal; e["albedo_src"] = f"Craft Atelier {w // 1024}K (Codex), {how}"
        if abs(tv - tile_m) > 1e-9:  # V2: tile_v_m is the V span where it differs (strings, the cut-edge strip)
            e["tile_v_m"], e["px_per_m_v"] = tv, round(oh / tv)
        if kind == "strip":
            e["wrap"] = "repeat U along the cut edge, clamp V (tile_v_m spans the board thickness)"
        if meta.get("cylindrical_uv"):
            e["uv"] = f"cylindrical: {meta.get('mapping', 'U = one circumference, V = axial length.')} Diameter = tile_m / pi = {tile_m / np.pi:.4f} m."
        aux = []
        for f in sorted(os.listdir(d)):
            nm = f[len(src_id) + 1:-4] if f.startswith(src_id + "_") and f.endswith(".png") else None
            if nm and nm not in STD:
                if Image.open(os.path.join(d, f)).size != (w, h):
                    notes.append(f"SKIP mask {src_id}_{nm}: size differs from the set")
                    continue
                aux.append((nm, f"{sid}_{nm}"))
        if decay and not any(nm == "decay_mask" for nm, _ in aux):
            notes.append(f"DECAY {sid}: no decay_mask map")
        bo = clean if decay else BASE_OF.get(src_id, base if kind == "detail" else (src_id if kind == "strip" else None))
        oe = (old, sid) if has_masters(ROOT, old) else ((sets[bo], bo) if bo in sets and has_masters(ROOT, sets[bo]) else None)
        plans.append((sid, src_id, e, {"kind": kind, "steps": steps, "flip_y": flip, "aux": aux, "old": oe, "meta": meta, "dir": d}))
    # the pick guard, before any master is written: mat.rs pick_sets on the registry as this import would leave it
    sim = dict(sets)
    sim.update({p[0]: p[2] for p in plans})
    pick1 = picks(sim)
    changed = {c: [pick0.get(c), p] for c, p in pick1.items() if pick0.get(c) != p}
    for c, (p0, p1) in changed.items():
        notes.append(f"PICK class {c}: {p0} -> {p1} (mat.rs pick_sets would load a different set)")
    bad = {c: p for c, p in pick1.items() if p and (sim[p].get("decay_of") or str(sim[p].get("class")).endswith("_decay"))}
    if bad:
        sys.exit(f"PICK GUARD FAIL: decay sets would be loaded {bad}; nothing written")
    loaded = sorted(set(p for p in pick1.values() if p))
    notes.append(f"PICK guard ok ({len(changed)} changed); loaded: {', '.join(loaded)}; micro: "
                 f"{', '.join(p + '_detail' for p in loaded if p + '_detail' in sim) or '-'}")
    print("sets", len(plans), "of", len(ids), "in", SRC_T)
    with ProcessPoolExecutor(3) as ex:
        stats = dict(ex.map(one, plans))
    out = {"src": SRC_T, "sets": [], "masks": [], "new": [], "notes": notes, "picks": pick1}
    for sid, src_id, e, plan in plans:
        meta = plan["meta"]
        if sid in sets:
            for k in ("tile_m", "phys_mm", "height_m", "res", "px_per_m", "metal", "albedo_src", "alpha"):
                sets[sid][k] = e[k]
            for k in ("tile_v_m", "px_per_m_v", "wrap", "uv"):
                if k in e:
                    sets[sid][k] = e[k]
        else:
            sets[sid] = e
            out["new"].append(sid)
        if plan["kind"] == "detail" and e.get("detail_of") in sets and sets[e["detail_of"]].get("detail") != sid:
            sets[e["detail_of"]]["detail"] = sid
        out["sets"].append({"id": sid, "src": src_id, "kind": plan["kind"], "res": e["res"], "tile_m": e["tile_m"],
                            "class": sets[sid].get("class"), "old": plan["old"][1] if plan["old"] else None})
        for nm, mid in plan["aux"]:
            ax = meta.get("auxiliary_maps")  # round 2: {name: {meaning}}; V2: a list of names (+ <name>_semantics)
            info = ax.get(nm, {}) if isinstance(ax, dict) else {}
            row = {"kind": KIND_OF.get(nm, nm[:-5] if nm.endswith("_mask") else nm), "set": sid, "tile_m": e["tile_m"], "phys_mm": e["phys_mm"],
                          "res": e["res"], "mask": f"{REL}/_masks/{mid}/mask.png", "height": e["height"],
                          "height_m": e["height_m"], "albedo_src": f"Craft Atelier {nm} map (Codex), {e['albedo_src'].split(', ')[-1]}",
                   "meaning": info.get("meaning") or meta.get(f"{nm}_semantics", ""), **stats[sid].get(mid, {})}
            if nm in DIR_MAPS:
                for k in ("mask", "height", "height_m"):
                    row.pop(k)
                row.update(kind="direction", field=f"{REL}/_masks/{mid}/field.png", meaning=row["meaning"] or
                           "fibre nap direction in tangent space: dir = 2 * RG - 1 (linear data, not a 0-1 mask; B unused)")
            if "tile_v_m" in e:
                row["tile_v_m"] = e["tile_v_m"]
            masks[mid] = row
            out["masks"].append(mid)
    out["picks_changed"] = changed
    if picks(sets) != pick1:
        sys.exit("PICK GUARD FAIL: the merged registry picks differ from the simulated ones; registry not written")
    with open(REG, "w") as f:
        json.dump(reg, f, indent=1)
    json.dump(out, open(os.path.join(OUT, "import.json"), "w"), indent=1)
    open(os.path.join(OUT, "ktx_ids.txt"), "w").write(",".join([s["id"] for s in out["sets"]] + out["masks"]))
    for n in notes:
        print("NOTE", n)
    print(f"PREP_DONE {len(out['sets'])} sets ({len(out['new'])} new: {', '.join(out['new']) or '-'}), {len(out['masks'])} masks")


if __name__ == "__main__" or __name__ == "__mp_main__":
    SRC_T = find_textures(SRC) if SRC else None
if __name__ == "__main__":
    if not SRC_T:
        sys.exit(f"no <id>/<id>.json folders under {SRC}")
    main()
