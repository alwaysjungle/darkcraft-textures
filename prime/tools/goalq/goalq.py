"""goalq: a stand-in for the animation language, so a pasted script can be run and READ BACK in plain words.

It moves no figure. It records everything the script asks for, then prints the figure, the laws, a frame
timeline, each phase with its commands, and a few simple checks (overlaps, gaps, delays that do not fit).
Any command it does not know is still recorded and shown, so new words never stop a script.
"""
import fnmatch

CIRCUITS = []


def _fmt(v):
    if isinstance(v, float):
        return ("%+g" % v) if v < 0 else ("%g" % v)
    if isinstance(v, (list, tuple)):
        return "[" + ", ".join(_fmt(x) for x in v) + "]"
    if isinstance(v, dict):
        return "{" + ", ".join("%s: %s" % (k, _fmt(x)) for k, x in v.items()) + "}"
    return str(v)


def _args(a, k):
    return ", ".join([_fmt(x) for x in a] + ["%s=%s" % (n, _fmt(x)) for n, x in k.items()])


class Tok:
    """A name such as Ease.in_cubic or Physics.pendulum(length=0.22): kept as text."""

    def __init__(self, text):
        self.text = text

    def __getattr__(self, n):
        if n.startswith("__"):
            raise AttributeError(n)
        return Tok(self.text + "." + n)

    def __call__(self, *a, **k):
        return Tok("%s(%s)" % (self.text, _args(a, k)))

    def __repr__(self):
        return self.text


class Rec:
    def __init__(self, kind, a, k):
        self.kind, self.a, self.k = kind, a, k

    def __repr__(self):
        return "%s(%s)" % (self.kind, ", ".join(_fmt(x) for x in self.a))


class Sheet(Tok):
    """Style(...) and Taste(...): a sheet of named entries; Style.perlin(...) stays a name."""

    def __call__(self, *a, **k):
        return Rec(self.text, a, k)

    def __getattr__(self, n):
        if n.startswith("__"):
            raise AttributeError(n)
        return Tok(self.text + "." + n)


Ease, Physics, Report = Tok("Ease"), Tok("Physics"), Tok("Report")
Style, Taste = Sheet("Style"), Sheet("Taste")
Seg, Grip = Sheet("Seg"), Sheet("Grip")


class Skeleton:
    def __init__(self, name="figure", **k):
        self.name, self.opts, self.bones, self.chains = name, k, {}, {}

    def chain(self, name, bones, mass=None):
        mass = mass or [0] * len(bones)
        self.chains[name] = list(bones)
        for b, m in zip(bones, mass):
            self.bones[b] = m

    def bone(self, name, mass=0):
        self.bones[name] = mass

    def fingers(self, hand, digits=5, joints=3, mass=0):
        for d in range(digits):
            for j in range(joints):
                self.bones["%s_finger%d_%d" % (hand, d + 1, j + 1)] = mass

    def helper(self, *names, mass=0):
        for n in names:
            self.bones[n] = mass

    def has(self, name):
        return any(fnmatch.fnmatch(b, name) for b in self.bones)


class Prop:
    def __init__(self, name, mass=0, **k):
        self.name, self.mass, self.opts = name, k.get("total_mass", mass), k
        self.clapper = Tok(name + ".clapper")

    def __repr__(self):
        return self.name


class _Phase:
    def __init__(self, q, name, frames, ease, loop):
        self.q, self.name, self.a, self.b, self.ease, self.loop, self.actions = q, name, frames[0], frames[1], ease, loop, []

    def __enter__(self):
        self.q.current = self
        return self

    def __exit__(self, *e):
        self.q.current = None
        return False


class _Let:
    def __init__(self, q, what):
        self.q, self.what = q, what

    def __getattr__(self, verb):
        if verb.startswith("__"):
            raise AttributeError(verb)

        def call(*a, **k):
            self.q._act("let %s %s" % (_fmt(self.what), verb), a, k)
            return self

        return call


class _Best:
    def __init__(self, q):
        self.q = q

    def report(self, *a, **k):
        self.q.report_asked = (a, k)
        return self


class _Shots:
    def __init__(self, q):
        self.q = q

    def collapse(self, **k):
        self.q.collapse_asked = k
        return _Best(self.q)


BONE_VERBS = {"yaw", "drop", "lean", "step", "forced_step", "drag", "crunch", "arch", "rise", "regrip", "fingers"}


class Circuit:
    def __init__(self, sk, *props, fps=30):
        self.sk, self.props, self.fps = sk, list(props), fps
        self.phases, self.setup, self.laws, self.chains, self.links, self.sheets, self.marks = [], [], [], [], [], [], []
        self.current, self.run_asked, self.collapse_asked, self.report_asked, self.windows = None, None, None, None, []
        self.track = []
        CIRCUITS.append(self)

    # --- things with a meaning here
    def sum_masses(self):
        return round(sum(self.sk.bones.values()) + sum(p.mass for p in self.props), 2)

    def law(self, x):
        self.laws.append(_fmt(x))

    def axis(self, **k):
        self.laws.append("axis: " + _args((), k))

    def strict(self, **k):
        self.laws.append("strict: " + _args((), k))

    def chain(self, path, delay=None, loss=None):
        self.chains.append((path, delay or [], loss or []))

    def entangle(self, *a, **k):
        self.links.append("link " + _args(a, k))

    def twist_distribute(self, *a, **k):
        self.links.append("twist " + _args(a, k))

    def apply(self, *sheets):
        self.sheets += list(sheets)

    def phase(self, name, frames=(0, 0), ease=None, loop=False):
        p = _Phase(self, name, frames, ease, loop)
        self.phases.append(p)
        return p

    def commit(self, at):
        self.marks.append((at, "COMMIT (no way back after this frame)"))

    def read_frame(self, frame, as_=""):
        self.marks.append((frame, "the player should be able to read: " + as_))

    def punish_window(self, frames, reason=""):
        self.marks.append((frames[0], "PUNISH window opens, until frame %d: %s" % (frames[1], reason)))
        self.windows.append(tuple(frames))

    def after(self, **k):
        self.marks.append((10 ** 6, "afterwards: " + _args((), k)))

    def let(self, what):
        return _Let(self, what)

    def ceiling(self):
        return Tok("the most force the losses allow")

    def run(self, **k):
        self.run_asked = k
        return _Shots(self)

    def mace_track(self, keys, **k):
        self.track = [tuple(key) for key in keys]
        self.setup.append(("mace_track", ("%d keys" % len(keys),), k))

    # --- every other word is recorded as a command
    def _act(self, verb, a, k):
        (self.current.actions if self.current else self.setup).append((verb, a, k))

    def __getattr__(self, verb):
        if verb.startswith("__"):
            raise AttributeError(verb)

        def call(*a, **k):
            self._act(verb, a, k)
            return Tok(verb)

        return call


def _known(q, name):
    return q.sk.has(name) or any(p.name == name for p in q.props) or name in ("mace", "bell")


def _checks(q, last):
    out = []
    ph = q.phases
    for i, p in enumerate(ph):
        for o in ph[i + 1:]:
            if p.a < o.b and o.a < p.b:
                out.append("%s (frames %d-%d) and %s (frames %d-%d) overlap%s" % (
                    p.name, p.a, p.b, o.name, o.a, o.b, " (the first one is marked as a loop)" if p.loop else ""))
    covered = [False] * last
    for p in ph:
        for f in range(p.a, min(p.b, last)):
            covered[f] = True
    f = 0
    while f < last:
        if not covered[f]:
            g = f
            while g < last and not covered[g]:
                g += 1
            out.append("frames %d-%d are not described by any phase" % (f, g))
            f = g
        f += 1
    edges = {p.a for p in ph} | {p.b for p in ph}
    for fr, text in q.marks:
        if text.startswith("COMMIT") and fr not in edges:
            out.append("commit at frame %d is not at the start or end of a phase" % fr)
    strikes = [p for p in ph if "strike" in p.name]
    total = sum(sum(d) for _, d, _ in q.chains)
    for p in strikes:
        if q.chains and total >= p.b - p.a:
            out.append("the force chain needs %d frames from ground to weapon, but %s is only %d frames long" % (total, p.name, p.b - p.a))
    for p in ph:
        for verb, a, k in p.actions:
            if verb == "hitstop" and a and isinstance(a[0], (int, float)) and a[0] > p.b - p.a:
                out.append("%s: freeze of %g frames is longer than the phase (%d frames)" % (p.name, a[0], p.b - p.a))
            d = k.get("delay", k.get("lag"))
            ds = d if isinstance(d, (list, tuple)) else [d]
            if d is not None and max(ds) >= p.b - p.a:
                out.append("%s: %s has a delay of %s frames in a phase of %d frames" % (p.name, verb, _fmt(d), p.b - p.a))
            if verb in BONE_VERBS:
                for x in a:
                    if isinstance(x, str) and not _known(q, x):
                        out.append("%s: %s names '%s', which is not a bone or prop of this figure" % (p.name, verb, x))
    for path, _, _ in q.chains:
        for x in path.replace("->", "→").split("→"):
            if not _known(q, x.strip()):
                out.append("force chain names '%s', which is not a bone or prop of this figure" % x.strip())
    for a, b in q.windows:
        for p in ph:
            if "contact" in p.name and p.a <= a < p.b:
                out.append("punish window %d-%d opens during %s (frames %d-%d), while the hit is still landing" % (a, b, p.name, p.a, p.b))
    mace = next((p for p in q.props if p.name == "mace"), None)
    segs = (mace.opts.get("segments") if mace else None) or []
    reach = 0.8
    if segs:
        total = sum(s.k["mass"] for s in segs)
        com = sum(s.k["mass"] * (s.k["start"] + s.k["end"]) / 2 for s in segs) / total
        if abs(total - mace.mass) > 0.01:
            out.append("mace: the parts weigh %.2f kg together, but the total says %.2f kg" % (total, mace.mass))
        said = mace.opts.get("com_from_butt")
        if said is not None and abs(com - said) > 0.02:
            out.append("mace: the balance point works out at %.2f m from the butt, the script says %.2f m" % (com, said))
        grips = mace.opts.get("grips") or []
        if grips and hasattr(grips[0], "k"):
            reach = (segs[-1].k["start"] + segs[-1].k["end"]) / 2 - grips[0].k.get("at", 0.15)
    if q.track:
        dist = lambda a, b: sum((x - y) ** 2 for x, y in zip(a, b)) ** 0.5
        ds = [(dist(k[2], k[4]), k[0]) for k in q.track]
        lo, hi = min(ds), max(ds)
        if hi[0] - lo[0] > 0.1:
            out.append("mace track: the mace is rigid, so hand to head should always be %.2f m; the keys give %.2f m (frame %d) to %.2f m (frame %d)" % (
                reach, lo[0], lo[1], hi[0], hi[1]))
        for k0, k1 in zip(q.track, q.track[1:]):
            dt = (k1[0] - k0[0]) / q.fps
            if dt > 0:
                v, said = dist(k0[2], k1[2]) / dt, max(k0[8], k1[8])
                if v > 1.5 * said + 2:
                    out.append("mace track: frames %d-%d move the head at %.1f m/s, but the keys say at most %.1f m/s there" % (k0[0], k1[0], v, said))
    w = (q.collapse_asked or {}).get("score")
    if isinstance(w, dict) and abs(sum(w.values()) - 1) > 0.001:
        out.append("the score weights add up to %.2f, not 1" % sum(w.values()))
    return out


def show(q):
    P = print
    fps = q.fps
    last = max([p.b for p in q.phases] + [1])
    body = sum(q.sk.bones.values())
    P("=" * 78)
    P("FIGURE   %s: %d bones, body %.1f kg" % (q.sk.name, len(q.sk.bones), body))
    for p in q.props:
        P("PROP     %s: %g kg" % (p.name, p.mass))
    P("TOTAL    %.1f kg, %d frames at %d per second = %.1f seconds" % (q.sum_masses(), last, fps, last / fps))
    if q.laws:
        P("\nLAWS (rules the motion must obey)")
        for x in q.laws:
            P("  - " + x)
    if q.chains:
        P("\nFORCE CHAINS")
        for path, d, loss in q.chains:
            keep = 1.0
            for x in loss:
                keep *= 1 - x
            P("  - %s   (%d frames end to end, %.0f %% of the force arrives)" % (path, sum(d), 100 * keep))
    for x in q.links:
        P("  - " + x)
    for s in q.sheets:
        P("\n%s SHEET %s" % (s.kind.upper(), " ".join(_fmt(x) for x in s.a)))
        for n, v in s.k.items():
            P("  %-14s %s" % (n, _fmt(v)))
    if q.setup:
        P("\nSETUP COMMANDS")
        for verb, a, k in q.setup:
            P("  - %s %s" % (verb, _args(a, k)))

    step = 2 if last > 60 else 1
    width = (last + step - 1) // step
    P("\nTIMELINE (one character = %d frame%s)" % (step, "s" if step > 1 else ""))
    ruler = [" "] * (width + 4)
    for f in range(0, last + 1, 10):
        for i, ch in enumerate(str(f)):
            if f // step + i < len(ruler):
                ruler[f // step + i] = ch
    P("%-13s%s" % ("frame", "".join(ruler)))
    for p in q.phases:
        row = [" "] * width
        for f in range(p.a, min(p.b, last)):
            row[f // step] = "#"
        P("%-13s%s" % (p.name[:12], "".join(row)))
    for a, b in q.windows:
        row = [" "] * width
        for f in range(a, min(b, last)):
            row[f // step] = "~"
        P("%-13s%s" % ("punish", "".join(row)))
    row = [" "] * width
    for fr, text in q.marks:
        if fr < last:
            row[fr // step] = "C" if text.startswith("COMMIT") else ("R" if text.startswith("the player") else row[fr // step])
    P("%-13s%s   (C = commit, R = readable)" % ("moments", "".join(row)))

    P("\nPHASE BY PHASE")
    for p in q.phases:
        n = p.b - p.a
        P("\n%s   frames %d-%d   (%d frames, %.2f s)%s%s" % (
            p.name, p.a, p.b, n, n / fps, "   ease " + _fmt(p.ease).replace("Ease.", "") if p.ease is not None else "", "   loops" if p.loop else ""))
        for verb, a, k in p.actions:
            P("   - %s %s" % (verb, _args(a, k)))
        for fr, text in sorted(q.marks, key=lambda m: m[0]):
            if p.a <= fr < p.b or (fr == p.b and text.startswith("COMMIT") and not any(o.a == fr for o in q.phases)):
                P("   * frame %d: %s" % (fr, text))
    for fr, text in q.marks:
        if fr >= last and fr != 10 ** 6 and text.startswith("COMMIT"):
            P("   * frame %d: %s" % (fr, text))
        if fr == 10 ** 6:
            P("\n" + text)

    P("\nCHECKS")
    found = _checks(q, last)
    for x in found:
        P("  ! " + x)
    if not found:
        P("  no problems found by these simple checks")

    P("\nASKED FOR BUT NOT DONE HERE (this viewer has no engine behind it)")
    if q.run_asked is not None:
        P("  - run: " + _args((), q.run_asked))
    if q.collapse_asked is not None:
        P("  - keep the best by: " + _args((), q.collapse_asked))
    if q.report_asked is not None:
        P("  - report: " + _args(q.report_asked[0][1:], q.report_asked[1]))
    P("  Nothing was animated. This is the script read back, with its timing checked.")
    P("=" * 78)


def print_all():
    if not CIRCUITS:
        print("The script made no Circuit, so there is nothing to show.")
    for q in CIRCUITS:
        show(q)


def _plain(v):
    if isinstance(v, (int, float, str, bool)) or v is None:
        return v
    if isinstance(v, (list, tuple)):
        return [_plain(x) for x in v]
    if isinstance(v, dict):
        return {str(k): _plain(x) for k, x in v.items()}
    return str(v)


def export(q):
    """What the stick-figure viewer needs: phases with their commands, and the marked moments."""
    last = max([p.b for p in q.phases] + [1])
    return {
        "fps": q.fps, "last": last,
        "phases": [{"name": p.name, "a": p.a, "b": p.b, "loop": bool(p.loop),
                    "ease": _fmt(p.ease).replace("Ease.", "") if p.ease is not None else None,
                    "actions": [[verb, _plain(a), _plain(k)] for verb, a, k in p.actions]} for p in q.phases],
        "commits": [fr for fr, t in q.marks if t.startswith("COMMIT")],
        "reads": [[fr, t.split(": ", 1)[1]] for fr, t in q.marks if t.startswith("the player")],
        "windows": [list(w) for w in q.windows],
        "track": [[k[0], list(k[2]), list(k[4]), k[8], k[9], k[10], str(k[11])] for k in q.track] or None,
        "mace": _mace(q), "react": _react(q), "limit": _limit(q),
    }


def _mace(q):
    mace = next((p for p in q.props if p.name == "mace"), None)
    segs = (mace.opts.get("segments") if mace else None) or []
    if not segs or not hasattr(segs[0], "k"):
        return None
    grips = [g for g in (mace.opts.get("grips") or []) if hasattr(g, "k")]
    at = {g.a[0]: g.k.get("at") for g in grips}
    head = segs[-1].k
    return {"segs": [[s.a[0], s.k["start"], s.k["end"], s.k.get("radius", 0.02)] for s in segs],
            "gripR": at.get("hand_R", 0.15), "gripL": at.get("hand_L", 0.42), "headC": (head["start"] + head["end"]) / 2,
            "flanges": head.get("flanges", 0)}


def _react(q):
    out = {}
    for verb, a, k in q.setup:
        if verb == "react":
            if "gain" in k:
                out["gain"] = k["gain"]
            if "counter" in k:
                out["counter"] = k["counter"]
    return out or None


def _limit(q):
    import re
    for law in q.laws:
        m = re.search(r"grip_torque_limit\(hand_R, max_nm=([\d.]+)", law)
        if m:
            return float(m.group(1))
    return None
