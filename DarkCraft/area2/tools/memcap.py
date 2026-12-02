#!/usr/bin/env python3
"""Run a command under a RAM cap, so a heavy job can't take the machine down.

The command's whole process tree is watched twice a second. If its total resident memory passes the cap, the tree is killed
and memcap exits 137 with a message. Otherwise it reports the peak and passes the command's exit code through.

    python3 memcap.py [CAP_MB] -- command args...     # default cap: the machine's RAM less 2 GB for the system
"""
import os, sys, time, signal, subprocess

def tree_rss_mb(root):
    children = {}
    for p in os.listdir('/proc'):
        if not p.isdigit(): continue
        try:
            with open(f'/proc/{p}/stat') as f: ppid = int(f.read().rsplit(')', 1)[1].split()[1])
            children.setdefault(ppid, []).append(int(p))
        except (OSError, IndexError, ValueError): pass
    total, stack, page = 0, [root], os.sysconf('SC_PAGE_SIZE')
    while stack:
        q = stack.pop()
        try:
            with open(f'/proc/{q}/statm') as f: total += int(f.read().split()[1]) * page
        except (OSError, IndexError, ValueError): pass
        stack += children.get(q, [])
    return total / 1e6

def default_cap_mb():
    with open('/proc/meminfo') as f:
        for line in f:
            if line.startswith('MemTotal:'): return int(line.split()[1]) / 1024 - 2048   # leave 2 GB for the system and the session
    return 14000

if __name__ == '__main__':
    args = sys.argv[1:]
    cap = float(args.pop(0)) if args and args[0] != '--' else default_cap_mb()
    if args and args[0] == '--': args.pop(0)
    if not args: sys.exit(__doc__)
    proc = subprocess.Popen(args, start_new_session=True); peak = 0.0
    try:
        while proc.poll() is None:
            r = tree_rss_mb(proc.pid); peak = max(peak, r)
            if r > cap:
                os.killpg(proc.pid, signal.SIGKILL); proc.wait()
                print(f'[memcap] stopped: {r:.0f} MB went past the {cap:.0f} MB cap', file=sys.stderr); sys.exit(137)
            time.sleep(0.5)
    except KeyboardInterrupt:
        os.killpg(proc.pid, signal.SIGKILL); raise
    print(f'[memcap] peak {peak:.0f} MB of {cap:.0f} MB', file=sys.stderr); sys.exit(proc.returncode)
