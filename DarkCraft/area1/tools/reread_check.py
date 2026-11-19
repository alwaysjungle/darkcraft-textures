#!/usr/bin/env python3
"""Did a builder finish with a full sequential reread of its slice AFTER its last edit?

  python3 tools/reread_check.py S2 /path/to/agent_transcript.jsonl [more transcripts ...]

Reads the agent's JSONL transcript, finds the last tool call that could change slices/Sx.md
(Edit/Write on it, or a Bash command that names it and writes: sed -i, open(...'w'), write(, >, tee),
then checks that the Read calls on the slice after that point cover every line of the current file.
Prints PASS or FAIL with the uncovered line ranges. Coordinator tool (round 5, after the S2 lapse).
"""
import json, os, re, sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
WRITE_HINTS = ("sed -i", "'w'", '"w"', ".write(", " > ", " >> ", "tee ", "write_text(")


def calls(path):
    out = []
    for line in open(path, encoding='utf-8'):
        try:
            o = json.loads(line)
        except ValueError:
            continue
        m = o.get('message') or {}
        if m.get('role') != 'assistant':
            continue
        for c in m.get('content') or []:
            if isinstance(c, dict) and c.get('type') == 'tool_use':
                out.append((c.get('name'), c.get('input') or {}))
    return out


def check(s, path):
    target = f'slices/{s}.md'
    n = sum(1 for _ in open(os.path.join(ROOT, target), encoding='utf-8'))
    cs = calls(path)
    last_edit = -1
    for i, (name, inp) in enumerate(cs):
        fp = inp.get('file_path', '')
        cmd = inp.get('command', '')
        if name in ('Edit', 'Write', 'MultiEdit') and fp.endswith(target):
            last_edit = i
        elif name == 'Bash' and target.split('/')[-1] in cmd and any(h in cmd for h in WRITE_HINTS):
            last_edit = i
    covered = set()
    for name, inp in cs[last_edit + 1:]:
        if name == 'Read' and inp.get('file_path', '').endswith(target):
            off = int(inp.get('offset') or 1)
            off = max(off, 1)
            lim = int(inp.get('limit') or 2000)
            covered.update(range(off, off + lim))
    missing = [i for i in range(1, n + 1) if i not in covered]
    gaps, start = [], None
    for i in range(1, n + 2):
        if i in missing and start is None:
            start = i
        if i not in missing and start is not None:
            gaps.append(f'{start}-{i - 1}')
            start = None
    ok = last_edit >= 0 and not missing
    note = 'no edit found' if last_edit < 0 else f'last edit = call {last_edit + 1} of {len(cs)}'
    print(f"{'PASS' if ok else 'FAIL'} {s} {os.path.basename(path)}: {note}; file {n} lines; "
          f"unread after last edit: {', '.join(gaps) if gaps else 'none'}")
    return ok


if __name__ == '__main__':
    s = sys.argv[1]
    res = [check(s, p) for p in sys.argv[2:]]
    sys.exit(0 if all(res) else 1)
