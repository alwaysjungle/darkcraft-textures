"""Write the synthetic reference forms as wp-track-1 files.

    py -3 tools/crucible/forms.py --out assets/crucible/reference
    py -3 tools/crucible/forms.py --out DIR --only taichi_cloud_hands --height 1.75
    py -3 tools/crucible/forms.py --list

The forms are test fixtures written from general knowledge of how the movements work.
They are NOT captures; every file says so in source.note.
"""
import argparse
import importlib
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import track as T                      # noqa: E402
from performer import Performer        # noqa: E402

MODULES = ("forms_taichi", "forms_kungfu", "forms_ballet", "forms_jete")
STRICT_BONE_TOL = 0.001                # the forms must hold bone lengths to 1 mm


def registry():
    out = {}
    for name in MODULES:
        for fn in importlib.import_module(name).FORMS:
            out[fn.__name__] = fn
    return out


def make(name, height=1.75):
    """Returns (track, problems).  problems lists anything the builder had to bend."""
    tr = registry()[name](Performer(height))
    problems = tr.pop("_problems", [])
    return tr, problems


def main(argv=None):
    ap = argparse.ArgumentParser(description="Write the synthetic reference forms.")
    ap.add_argument("--out", help="folder for the .track.json files")
    ap.add_argument("--only", action="append", help="write only this form (may be repeated)")
    ap.add_argument("--height", type=float, default=1.75, help="performer height in metres")
    ap.add_argument("--list", action="store_true", help="list the form names and stop")
    ap.add_argument("--notes", action="store_true", help="print each form's notes")
    args = ap.parse_args(argv)
    names = list(registry())
    if args.list:
        print("\n".join(names))
        return 0
    if not args.out:
        ap.error("--out is required")
    if args.only:
        missing = [n for n in args.only if n not in names]
        if missing:
            ap.error("unknown form: %s (try --list)" % ", ".join(missing))
        names = args.only
    os.makedirs(args.out, exist_ok=True)
    print(T.HEADER)
    bad = 0
    for name in names:
        tr, problems = make(name, args.height)
        T.write_track(tr, os.path.join(args.out, name + ".track.json"))
        res = T.validate(T.read_track(os.path.join(args.out, name + ".track.json")), bone_tol=STRICT_BONE_TOL)
        print(T._row(tr, res))
        for p in problems:
            print("    BUILD  " + p)
        for e in res["errors"]:
            print("    ERROR  " + e)
        for w in res["warnings"]:
            print("    warn   " + w)
        if args.notes:
            for n in tr["notes"]:
                print("    %4d  %s" % (n["frame"], n["text"]))
        bad += 1 if (problems or not res["ok"]) else 0
    print("%d form(s) written to %s, %d with problems" % (len(names), args.out, bad))
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
