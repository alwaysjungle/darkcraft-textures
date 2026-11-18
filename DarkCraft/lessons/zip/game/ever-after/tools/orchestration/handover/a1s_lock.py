#!/usr/bin/env python3
"""Pipeline lock for the concurrent A1S builders. Shared phase = edits to custom_arch_places.py, register_all.py,
kit_index.py, NOTES/CHUNKS/HANDOFF, export, gates, proofs, commit, push. Kit-only work needs no lock.
  a1s_lock.py acquire <owner> [max_wait_s=540]   exit 0 = held, 2 = still busy (call again)
  a1s_lock.py release <owner>                    a1s_lock.py status
Heartbeat: the owner calls acquire again before any long step (export, renders); that refreshes the lock age.
Stale after 75 min without a heartbeat.
FIFO (L79): a waiter leaves a ticket (first-wait time; refreshed every poll). A free lock goes to the waiter with the
oldest fresh ticket, so a lane that just released cannot re-take it ahead of a lane that was already waiting.
A ticket is fresh while its owner keeps polling (or calls acquire again within TICKET_FRESH s)."""
import os, sys, time
L = os.environ.get("A1S_LOCK_PATH", "/tmp/a1s_pipeline.lock"); W = L + ".wait"; STALE = 75 * 60; TICKET_FRESH = 90; POLL = 5
def owner():
    try: return open(L + "/owner").read().strip()
    except OSError: return "?"
def age():
    try: return time.time() - os.path.getmtime(L)
    except OSError: return 0
def tickets():
    out = {}
    try: names = os.listdir(W)
    except OSError: return out
    for n in names:
        p = os.path.join(W, n)
        try:
            if time.time() - os.path.getmtime(p) > TICKET_FRESH: os.remove(p); continue
            out[n] = float(open(p).read().strip() or 0)
        except (OSError, ValueError): pass
    return out
def ticket(who):
    os.makedirs(W, exist_ok=True); p = os.path.join(W, who)
    if os.path.exists(p) and time.time() - os.path.getmtime(p) <= TICKET_FRESH: os.utime(p)
    else: open(p, "w").write(str(time.time()))
    return float(open(p).read().strip() or time.time())
def drop(who):
    try: os.remove(os.path.join(W, who))
    except OSError: pass
cmd, who = sys.argv[1], (sys.argv[2] if len(sys.argv) > 2 else "?")
if cmd == "status":
    t = tickets(); q = " waiting: " + ",".join(sorted(t, key=t.get)) if t else ""
    print((f"HELD by {owner()} {int(age())}s" if os.path.isdir(L) else "FREE") + q); sys.exit(0)
if cmd == "release":
    if os.path.isdir(L) and owner() in (who, "?"):
        try: os.remove(L + "/owner")
        except OSError: pass
        os.rmdir(L)
    print("released"); sys.exit(0)
end = time.time() + float(sys.argv[3] if len(sys.argv) > 3 else 540)
while True:
    if os.path.isdir(L) and owner() == who: os.utime(L); drop(who); print(f"HELD by {who} (already; refreshed)"); sys.exit(0)
    mine = ticket(who); t = tickets()
    ahead = [o for o, ts in t.items() if o != who and ts < mine]
    if not ahead:
        try:
            os.mkdir(L); open(L + "/owner", "w").write(who); drop(who); print(f"HELD by {who}"); sys.exit(0)
        except FileExistsError:
            if age() > STALE: print(f"breaking stale lock of {owner()}"); os.remove(L + "/owner"); os.rmdir(L); continue
    if time.time() > end:
        who_has = owner() if os.path.isdir(L) else "FREE"
        print(f"BUSY: {who_has} {int(age())}s" + (f"; queued behind {','.join(sorted(ahead, key=t.get))}" if ahead else "") + "; call again"); sys.exit(2)
    time.sleep(POLL)
