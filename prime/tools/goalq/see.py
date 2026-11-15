"""see.py: show what a pasted animation script does.

  py -3 see.py            reads the script from the clipboard (copy the code first)
  py -3 see.py FILE       reads it from a file
"""
import subprocess
import sys
import traceback
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import goalq  # noqa: E402

sys.stdout.reconfigure(encoding="utf-8", errors="replace")

if len(sys.argv) > 1:
    text = Path(sys.argv[1]).read_text(encoding="utf-8")
else:
    raw = subprocess.run(["powershell", "-NoProfile", "-Command",
                          "[Console]::OutputEncoding=[Text.Encoding]::UTF8; Get-Clipboard -Raw"], capture_output=True).stdout
    text = raw.decode("utf-8", errors="replace")
text = text.replace("\r\n", "\n").lstrip("﻿")
if not text.strip():
    sys.exit("Nothing to read: the clipboard is empty. Copy the code first.")
if text.lstrip().startswith("OPENQASM"):
    sys.exit("This is the quantum-circuit version. This viewer reads the 'from goalq import ...' version only.")

lines = text.split("\n")
code = None
for _ in range(6):
    try:
        code = compile("\n".join(lines), "pasted script", "exec")
        break
    except SyntaxError as e:
        if e.lineno and e.lineno <= 5:
            print("(line %d is not code, treated as a title: %s)" % (e.lineno, lines[e.lineno - 1].strip()[:60]))
            lines[e.lineno - 1] = "# " + lines[e.lineno - 1]
        else:
            sys.exit("The script has a writing error at line %s: %s\n   %s" % (e.lineno, e.msg, (e.text or "").strip()))
if code is None:
    sys.exit("Could not read the script.")

try:
    exec(code, {"__name__": "__main__"})
except Exception as e:  # show what was read up to the failure
    line = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename == "pasted script"]
    print("\nThe script stopped at line %s: %s: %s\nWhat it said up to there:\n" % (line[-1] if line else "?", type(e).__name__, e))
goalq.print_all()

if goalq.CIRCUITS:
    import json
    here = Path(__file__).resolve().parent
    page = (here / "viewer_template.html").read_text(encoding="utf-8").replace("/*DATA*/", json.dumps(goalq.export(goalq.CIRCUITS[-1])))
    (here / "viewer.html").write_text(page, encoding="utf-8")
    print("\nStick-figure viewer written: " + str(here / "viewer.html"))
