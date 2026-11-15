"""apply_patch.py: f01.txt + the mace patch -> f01_patched.txt (the old mace line and mace_path / mace_arc calls go)."""
from pathlib import Path

here = Path(__file__).resolve().parent
src = (here / "f01.txt").read_text(encoding="utf-8").split("\n")
prop = (here / "patch_mace_prop.txt").read_text(encoding="utf-8").rstrip("\n").split("\n")
track = (here / "patch_mace_track.txt").read_text(encoding="utf-8").rstrip("\n").split("\n")
out, skip, dropped = [], 0, 0
for i, line in enumerate(src):
    if skip:
        skip -= 1
        continue
    if line.startswith("from goalq import"):
        line = line.replace("Report", "Report, Seg, Grip")
    if line.startswith("mace = Prop("):
        out += prop
        skip = 1  # the old definition ran over two lines
        continue
    if "q.mace_path(" in line or "q.mace_arc(" in line:
        dropped += 1
        continue
    if line.startswith("# ── FORCE CHAIN"):
        out += track
    out.append(line)
(here / "f01_patched.txt").write_text("\n".join(out), encoding="utf-8")
print("written f01_patched.txt: %d lines, %d old mace path lines removed" % (len(out), dropped))
