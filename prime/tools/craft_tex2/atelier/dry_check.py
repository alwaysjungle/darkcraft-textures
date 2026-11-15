"""I3 dry-run check: after re-importing round 1 with import.sh, compare the worktree with HEAD.
- vs --rev (default HEAD; HEAD~1 re-checks a committed dry run). registry rows: every key of every set and mask row; allowed to change: psnr, psnr_all_mips, vram_mb, vram_mb_png,
  orm_layout (the KTX step rewrites them) and the about text; anything else is UNEXPECTED;
- files (git status): the PNG masters and albedo/normal KTX2 must be byte-identical; orm.ktx2 may change only for the
  non-metal sets: `ktxenc --cmp` must show level 0 byte-identical; on the smaller mips G (rough, no longer widened) and B
  (normal variance) change, and R (ao) and A (height) move only through BC7's joint 4-channel encode. With --old-summary
  (the ktx_summary.json of the encode HEAD shipped), each channel's all-mips PSNR against its source may drop at most
  5 dB and must stay >= 35 dB (2026-11-06 round 1: worst drop 4.4 dB, yarn_knit ao 37.3 dB; level 0 identical).
usage: python dry_check.py <worktree> <bench> [--rev REV (default HEAD)] [--old-summary FILE]  ->  per-set lines and 'DRY PASS' / 'DRY FAIL <reasons>'"""
import json
import os
import subprocess
import sys

W, B = sys.argv[1], sys.argv[2]
ALLOWED = {"psnr", "psnr_all_mips", "vram_mb", "vram_mb_png", "orm_layout"}
KTXENC = os.path.join(W, "tools", "craft_tex2", "ktxenc", "target", "release", "ktxenc.exe")


def git(*a, binary=False):
    return subprocess.run(["git", "-C", W, *a], capture_output=True, check=True).stdout if binary else \
        subprocess.run(["git", "-C", W, *a], capture_output=True, text=True, check=True).stdout


def main():
    a = sys.argv[3:]
    rev = a[a.index("--rev") + 1] if "--rev" in a else "HEAD"
    old = json.loads(git("show", f"{rev}:assets/media/craft_textures.json"))
    new = json.load(open(os.path.join(W, "assets", "media", "craft_textures.json")))
    fails, changed = [], {}
    for sec in ("sets", "masks"):
        for sid in sorted(set(old[sec]) | set(new[sec])):
            o, n = old[sec].get(sid), new[sec].get(sid)
            if o is None or n is None:
                fails.append(f"{sec} row {sid} {'added' if o is None else 'removed'}")
                continue
            for k in sorted(set(o) | set(n)):
                if o.get(k) != n.get(k):
                    changed[k] = changed.get(k, 0) + 1
                    if k not in ALLOWED:
                        fails.append(f"UNEXPECTED {sec}.{sid}.{k}: {json.dumps(o.get(k))[:80]} -> {json.dumps(n.get(k))[:80]}")
    for k in set(old) | set(new):
        if k not in ("sets", "masks", "about") and old.get(k) != new.get(k):
            fails.append(f"UNEXPECTED top-level {k}")
    print(f"ROWS {len(new['sets'])} sets, {len(new['masks'])} masks; changed keys (rows): {changed or 'none'}")
    st = [ln.strip() for ln in git("diff", "--name-only", rev, "--", "assets/textures/craft2", "assets_src/textures/craft2").splitlines()]
    orms = [p for p in st if p.endswith("/orm.ktx2")]
    other = [p for p in st if p not in orms]
    if other:
        fails.append(f"files other than orm.ktx2 changed: {other[:6]}{' ...' if len(other) > 6 else ''} ({len(other)})")
    print(f"FILES changed: {len(orms)} orm.ktx2, {len(other)} other (masters, albedo/normal KTX2 must stay identical)")
    osum = json.load(open(a[a.index("--old-summary") + 1]))["sets"] if "--old-summary" in a else None
    nsum = json.load(open(os.path.join(B, "ktx_summary.json")))["sets"]
    od = os.path.join(B, "dry_old")
    os.makedirs(od, exist_ok=True)
    for p in sorted(orms):
        sid = p.split("/")[-2]
        if new["sets"].get(sid, {}).get("metal"):
            fails.append(f"metal set {sid} orm.ktx2 changed")
        f0 = os.path.join(od, f"{sid}_orm.ktx2")
        open(f0, "wb").write(git("show", f"{rev}:{p}", binary=True))
        r = subprocess.run([KTXENC, "--cmp", f0, os.path.join(W, p)], capture_output=True, text=True)
        lv = [ln.split() for ln in r.stdout.splitlines() if ln.startswith("CMP L")]
        if r.returncode or not lv:
            fails.append(f"{sid}: ktxenc --cmp failed {r.stdout[-200:]} {r.stderr[-200:]}")
            continue
        # CMP L<k> <w>x<h> same <0|1> psnr <r> <g> <b> <a> meanA <r> <g> <b> <a> meanB <r> <g> <b> <a>
        same0 = lv[0][4] == "1"
        ps = [[float(x) for x in l_[6:10]] for l_ in lv]
        ra = min(min(p_[0], p_[3]) for p_ in ps)
        bm = [float(l_[18]) for l_ in lv]  # meanB (new file) channel B
        g1 = ps[1][1] if len(ps) > 1 else 99
        print(f"ORM {sid:22s} L0 bytes same {same0}; R/A min PSNR {ra:5.1f} dB over {len(lv)} mips; G PSNR L1 {g1:5.1f}; "
              f"B mean L0/L1/L4/L8 {bm[0]:.3f}/{bm[1]:.3f}/{bm[min(4, len(bm) - 1)]:.3f}/{bm[min(8, len(bm) - 1)]:.3f} "
              f"(HEAD L1 {float(lv[1][13]) if len(lv) > 1 else 0:.3f})")
        if not same0:
            fails.append(f"{sid}: orm level 0 differs")
        if osum and sid in osum and sid in nsum:
            for c in ("ao", "rough", "height"):
                a0, a1 = osum[sid]["psnr_all_mips"][c], nsum[sid]["psnr_all_mips"][c]
                if a0 - a1 > 5 or a1 < 35:
                    fails.append(f"{sid}: {c} all-mips PSNR vs source {a0} -> {a1} dB")
    print("DRY PASS" if not fails else "DRY FAIL " + " | ".join(fails[:12]))
    return 0 if not fails else 1


if __name__ == "__main__":
    sys.exit(main())
