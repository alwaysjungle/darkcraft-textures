"""Kung fu reference forms (synthetic; fast strokes that start and stop at rest).

Order in every strike: the hip turns first, then the chest, then the shoulder goes
forward, and only then does the elbow straighten."""
import math

import numpy as np

from performer import build, unit, perp
from formkit import (Form, arm, UP, knee_flex, elbow_flex, hip_yaw, chest_yaw, leg_lift,
                     trunk_lean, speed, peak)

FIST = 4.2          # finger curl of a closed fist, radians


def _head(yaw_deg):
    a = np.radians(yaw_deg)
    return np.stack([np.sin(a), np.zeros_like(a), np.cos(a)], axis=1)


def _reach(P, side, out, up, frac, prot_deg):
    """Wrist target (from the resting shoulder, chest frame) that leaves the arm at `frac` of
    its full length once the shoulder has gone forward by prot_deg."""
    r = P.sh_half
    fshift, oshift = r * math.sin(math.radians(prot_deg)), -r * (1 - math.cos(math.radians(prot_deg)))
    z = math.sqrt((frac * P.arm_len) ** 2 - out * out - up * up)
    return arm(side, out + oshift, up, z + fshift)


def kungfu_reverse_punch(P):
    fm = Form(P, "kungfu_reverse_punch", "kungfu",
              "From a horse stance the hips turn into a left bow stance and drive the right (rear) fist "
              "out; it stops dead at full reach and is then drawn back.", 2.8)
    H, F, T0 = P.height, fm.F, 1.00
    piv = fm.ease(T0, T0 + 0.32)                       # both feet pivot on the ball
    lift = np.radians(6) * np.sin(np.pi * piv) ** 2
    legs = {}
    for s, x, turn in (("L", 0.23 * H, 90.0), ("R", -0.23 * H, 50.0)):
        toe, up = fm.lifted(_head(turn * piv), lift)
        legs[s] = {"ball": fm.const(x, 0, 0), "toe": toe, "up": up}
    pelvis = np.stack([fm.k([(T0, 0.0), (T0 + 0.34, 0.07 * H)]),
                       fm.k([(T0, 0.375 * H), (T0 + 0.34, 0.395 * H)]), fm.zeros()], axis=1)
    pyaw = fm.deg([(T0, 0), (T0 + 0.30, 65)])
    cyaw = fm.deg([(T0 + 0.06, 0), (T0 + 0.36, 78), (1.85, 78), (2.45, 65)])
    prot = fm.deg([(T0 + 0.16, 0), (T0 + 0.38, 18), (1.85, 18), (2.40, 0)])
    go = fm.k([(T0 + 0.22, 0), (T0 + 0.37, 1), (1.85, 1), (2.45, 0)])[:, None]     # fist travel
    cork = fm.k([(T0 + 0.27, 0), (T0 + 0.37, 1), (1.85, 1), (2.45, 0)])
    habs = fm.deg([(0.25, 0), (0.55, 72), (T0, 72), (T0 + 0.30, 80)])
    cham = lambda s: arm(s, 0.02 * H, -0.19 * H, 0.01 * H)
    hit = _reach(P, "R", -0.075 * H, -0.03 * H, 0.992, 18)
    guard_side, guard_front = arm("L", 0.24 * H, -0.06 * H, 0.10 * H), arm("L", -0.05 * H, -0.06 * H, 0.24 * H)
    arms = {
        "R": {"wrist": cham("R") * (1 - go) + hit * go,
              "pole": arm("R", 0.1, -0.3, -1.0) * (1 - go) + arm("R", 0.4, -1.0, -0.1) * go,
              "pron": np.radians(-80 + 165 * cork), "curl": FIST},
        "L": {"wrist": fm.k([(0.50, cham("L")), (0.95, guard_side), (T0 + 0.18, guard_side), (T0 + 0.37, cham("L")),
                             (1.90, cham("L")), (2.45, guard_front)]),
              "pron": fm.deg([(0.50, -80), (0.95, 40), (T0 + 0.18, 40), (T0 + 0.37, -80), (1.90, -80), (2.45, 40)]),
              "curl": FIST}}
    z = fm.zeros()
    J, info = build(P, pelvis, (pyaw, z, z), legs, arms, spine=(cyaw - pyaw, z, z), head=(habs - cyaw, z, z),
                    clav={"L": (z, z), "R": (prot, z)}, stand={"L": fm.full(0.985), "R": fm.full(0.985)})
    v = speed(J, "knuckle.R", fm.fps)
    vmax, fv = peak(v)
    f_hit = fm.fa(T0 + 0.37)
    hy, cy = hip_yaw(J), chest_yaw(J)
    fm.note(0, "horse stance, fists at the hips; knees flexed %.0f deg" % knee_flex(J, "L")[0])
    fm.note(fm.fa(T0), "the hip starts to turn; both feet pivot on the ball")
    fm.note(fm.fa(T0 + 0.06), "the chest starts to follow the hip")
    fm.note(fm.fa(T0 + 0.16), "the right shoulder starts forward")
    fm.note(fm.fa(T0 + 0.22), "the hip has turned %.0f deg; the fist starts" % (hy[fm.fa(T0 + 0.22)] - hy[0]))
    fm.note(fv, "fist at top speed, %.1f m/s" % vmax)
    fm.note(f_hit, "full reach, the fist stops dead: pelvis turned %.0f deg, shoulder line %.0f deg (chest 78 deg "
            "plus the right shoulder 18 deg forward), elbow flexed %.0f deg; front knee flexed %.0f deg, rear knee %.0f deg"
            % (hy[f_hit] - hy[0], cy[f_hit] - cy[0], elbow_flex(J, "R")[f_hit], knee_flex(J, "L")[f_hit], knee_flex(J, "R")[f_hit]))
    fm.note(fm.fa(1.85), "the fist starts back to the hip; the left hand goes out as a guard")
    a, b = fm.fb(T0), fm.fa(T0 + 0.32)
    spans = [(0, a, "flat"), (a + 1, b - 1, "ball"), (b, F - 1, "flat")]
    return fm.finish(J, info, {"foot.L": list(spans), "foot.R": list(spans)})


def kungfu_side_kick(P):
    fm = Form(P, "kungfu_side_kick", "kungfu",
              "Side kick with the left leg: lift the knee, kick to the left at head height, pull back, set the "
              "foot down; the right foot stays planted and the trunk leans away to keep the balance.", 3.4)
    H, F, t = P.height, fm.F, fm.t
    tl, tc, tk, th, tr, td = 0.70, 1.25, 1.47, 1.55, 1.90, 2.65
    half = 0.5 * (P.foot_ball + P.foot_heel)
    bR, a = np.array([-0.09 * H, 0, 0]), np.array([0.09 * H, 0, 0])
    d = unit(np.array([0.84, 0.53, 0.06]))             # the way the kick goes: left and up
    fwd = np.array([0.0, 0.0, 1.0])

    def ball_rel(ankle_rel, toe, up):                  # ball of the foot from the ankle and the foot's pose
        f = unit(np.asarray(toe, dtype=float))
        u = perp(np.asarray(up, dtype=float), f)
        return np.asarray(ankle_rel, dtype=float) + f * P.foot_ball - u * P.ankle_h, f, u

    low_r, f0, u0 = ball_rel([0, -0.42 * H, 0.03 * H], fwd, UP)
    cham_r, f1, u1 = ball_rel([-0.02 * H, -0.109 * H, 0.126 * H], [0, -0.25, 1], [-0.6, 0.8, 0])
    kick_r, f2, u2 = ball_rel(0.995 * P.leg_len * d, [0, -0.15, 1], -d)
    keys = lambda p0, p1, p2: [(tl, p0), (tc, p1), (tk, p2), (th, p2), (tr, p1), (td, p0)]
    up_lift = fm.k([(tl, 0.0), (tl + 0.3, 0.25 * H), (tr + 0.2, 0.25 * H), (td, 0.0)])
    legs = {"R": {"ball": np.tile(bR, (F, 1)), "toe": np.tile(fm.heading(-45), (F, 1))},
            "L": {"ball": a + UP * up_lift[:, None], "rel": fm.k(keys(low_r, cham_r, kick_r)),
                  "relw": fm.k([(tl, 0.0), (tl + 0.3, 1.0), (tr + 0.2, 1.0), (td, 0.0)]),
                  "toe": fm.k(keys(f0, f1, f2)), "up": fm.k(keys(u0, u1, u2)),
                  "pole": fm.k(keys(fwd, [0.4, 0.7, 0.6], [0, -0.2, 1]))}}
    cR = bR - fm.heading(-45) * half
    mid = np.array([0.0, 0.0, -0.8 * half])
    com = fm.k([(0.0, mid), (0.65, cR), (td + 0.05, cR), (3.3, mid)])[:, [0, 2]]
    roll = fm.deg([(tl, 0), (tc, 14), (tk, 40), (th, 40), (tr, 16), (td, 0)])
    side = fm.deg([(tl, 0), (tc, 4), (tk, 12), (th, 12), (tr, 5), (td, 0)])
    hyaw = fm.deg([(0.2, 0), (0.7, 55), (2.6, 55), (3.2, 0)])
    gL, gR, kL = arm("L", -0.02 * H, -0.10 * H, 0.20 * H), arm("R", -0.03 * H, -0.12 * H, 0.18 * H), arm("L", 0.06 * H, -0.30 * H, 0.02 * H)
    arms = {"L": {"wrist": fm.k([(tl, gL), (tk, kL), (th, kL), (tr + 0.1, gL)]), "curl": FIST},
            "R": {"wrist": fm.k([(tl, gR), (tk, arm("R", -0.04 * H, -0.10 * H, 0.16 * H)), (th + 0.3, gR)]), "curl": FIST}}
    z = fm.zeros()
    pelvis = np.stack([com[:, 0], fm.full(1.3 * H), com[:, 1]], axis=1)
    stand = {"R": fm.full(0.97), "L": np.where((t < tl + 0.05) | (t > td - 0.2), 0.985, np.nan)}
    J, info = build(P, pelvis, (z, z, roll), legs, arms, spine=(z, z, side), head=(hyaw, z, -0.6 * (roll + side)),
                    com_target=com, stand=stand)
    fk = fm.fa(tk)
    vmax, fv = peak(speed(J, "heel.L", fm.fps))
    off = np.linalg.norm((info["com"] - (cR + 0 * info["com"]))[:, [0, 2]], axis=1)[fm.fa(tl):fm.fb(td) + 1].max()
    fm.note(fm.fb(tl), "left foot leaves the floor; the weight is over the right foot")
    fm.note(fm.fa(tc), "knee lifted (chamber): left knee flexed %.0f deg, knee %.2f m high" % (knee_flex(J, "L")[fm.fa(tc)], J["knee.L"][fm.fa(tc), 1]))
    fm.note(fv, "the foot at top speed, %.1f m/s at the heel" % vmax)
    fm.note(fk, "full extension to the left: heel %.2f m high (head centre is at %.2f m), leg %.0f deg above "
            "level, trunk leaning %.0f deg away, pelvis tilted 40 deg, standing knee flexed %.0f deg"
            % (J["heel.L"][fk, 1], J["head"][fk, 1], leg_lift(J, "L")[fk] - 90, trunk_lean(J)[fk], knee_flex(J, "R")[fk]))
    fm.note(fm.fa(tr), "pulled back to the chamber")
    fm.note(fm.fa(td), "left foot set down where it started; centre of mass stayed within %.0f mm of the "
            "standing foot's centre while on one leg" % (off * 1000))
    return fm.finish(J, info, {"foot.R": [(0, F - 1, "flat")],
                               "foot.L": [(0, fm.fb(tl), "flat"), (fm.fa(td), F - 1, "flat")]})


def kungfu_palm_strikes(P):
    fm = Form(P, "kungfu_palm_strikes", "kungfu",
              "Three fast alternating palm strikes while stepping forward: right palm to the chest, left palm "
              "to the face, right palm to the belly.", 2.9)
    H, F = P.height, fm.F
    xs = 0.06 * H
    sL = [(0.30, 0.60, [xs, 0, 0.20 * H], 0.03 * H), (1.60, 2.10, [xs, 0, 0.715 * H], 0.05 * H)]
    sR = [(0.85, 1.30, [-xs, 0, 0.43 * H], 0.05 * H)]
    legs = {"L": {"ball": fm.steps([xs, 0, 0.11 * H], sL), "toe": np.tile(fm.heading(0), (F, 1))},
            "R": {"ball": fm.steps([-xs, 0, -0.09 * H], sR), "toe": _head(-30 + 15 * fm.ease(0.85, 1.30))}}
    pz = fm.k([(0, 0.01 * H), (0.72, 0.05 * H), (1.48, 0.30 * H), (2.25, 0.56 * H), (2.9, 0.575 * H)], flow=True)
    py = fm.k([(0, 0.44 * H), (0.45, 0.43 * H), (0.72, 0.435 * H), (1.08, 0.44 * H), (1.48, 0.43 * H),
               (1.85, 0.44 * H), (2.25, 0.425 * H), (2.9, 0.435 * H)], flow=True)
    pelvis = np.stack([fm.zeros(), py, pz], axis=1)
    pyaw = fm.deg([(0.40, -10), (0.66, 22), (1.14, 22), (1.42, -22), (1.90, -22), (2.18, 24), (2.45, 24), (2.9, 12)])
    cyaw = fm.deg([(0.44, -14), (0.72, 38), (1.18, 34), (1.48, -38), (1.94, -34), (2.25, 40), (2.45, 40), (2.9, 20)])
    protR = fm.deg([(0.52, 0), (0.72, 16), (0.82, 16), (1.08, 0), (2.05, 0), (2.25, 16), (2.45, 16), (2.8, 4)])
    protL = fm.deg([(1.28, 0), (1.48, 16), (1.58, 16), (1.84, 0)])
    G = lambda s: arm(s, -0.04 * H, -0.11 * H, 0.16 * H)          # guard in front of the chest
    C = lambda s: arm(s, 0.01 * H, -0.17 * H, 0.03 * H)           # drawn back beside the ribs
    midp = _reach(P, "R", -0.07 * H, -0.07 * H, 0.985, 16)
    high = _reach(P, "L", -0.07 * H, 0.085 * H, 0.985, 16)
    lowp = _reach(P, "R", -0.07 * H, -0.21 * H, 0.985, 16)
    def strike_arm(s, seq):
        """seq of (time, pose): "G" guard, "C" drawn back, or a wrist target = the palm on the target.
        Each pose sets the wrist, the forearm turn, the wrist bend and the way the elbow points."""
        W, PR, BD, PL = [], [], [], []
        for tt, pose in seq:
            if isinstance(pose, str) and pose == "G":
                w, pr, bd, pl = G(s), 20, 20, (0.35, -1.0, -0.35)
            elif isinstance(pose, str):
                w, pr, bd, pl = C(s), -30, 30, (0.1, -0.3, -1.0)          # elbow behind
            else:
                w, pr, bd, pl = pose, 80, 65, (0.4, -1.0, -0.1)           # palm forward, fingers up
            W.append((tt, w))
            PR.append((tt, pr))
            BD.append((tt, bd))
            PL.append((tt, arm(s, *pl)))
        return {"wrist": fm.k(W), "pron": fm.deg(PR), "bend": fm.deg(BD), "pole": fm.k(PL), "curl": 0.3}

    arms = {"R": strike_arm("R", [(0.28, "G"), (0.53, "C"), (0.72, midp), (0.82, midp), (1.12, "G"),
                                  (1.75, "G"), (2.06, "C"), (2.25, lowp), (2.45, lowp), (2.85, "G")]),
            "L": strike_arm("L", [(1.00, "G"), (1.29, "C"), (1.48, high), (1.58, high), (1.88, "G")])}
    z = fm.zeros()
    J, info = build(P, pelvis, (pyaw, z, z), legs, arms, spine=(cyaw - pyaw, z, z), head=(-0.8 * cyaw, z, z),
                    clav={"L": (protL, z), "R": (protR, z)}, stand={"L": fm.full(0.985), "R": fm.full(0.985)})
    for n, (s, t_hip, t_go, t_hit, where) in enumerate((("R", 0.40, 0.53, 0.72, "chest"), ("L", 1.14, 1.29, 1.48, "face"),
                                                        ("R", 1.90, 2.06, 2.25, "belly")), 1):
        v = speed(J, "wrist." + s, fm.fps)
        a, b = fm.fa(t_go), fm.fa(t_hit)
        fm.note(fm.fa(t_hip), "strike %d: the hip starts to turn" % n)
        fm.note(a, "strike %d: the %s palm starts out" % (n, "right" if s == "R" else "left"))
        fm.note(b, "strike %d lands at %s height: wrist %.2f m high, elbow flexed %.0f deg, top speed on the way %.1f m/s"
                % (n, where, J["wrist." + s][b, 1], elbow_flex(J, s)[b], v[a - 1:b + 1].max()))
    fm.note(fm.fa(0.60), "left foot set down after a short step")
    fm.note(fm.fa(1.30), "right foot set down in front after stepping through")
    fm.note(fm.fa(2.10), "left foot set down in front after stepping through")
    return fm.finish(J, info, {
        "foot.L": [(0, fm.fb(0.30), "flat"), (fm.fa(0.60), fm.fb(1.60), "flat"), (fm.fa(2.10), F - 1, "flat")],
        "foot.R": [(0, fm.fb(0.85), "flat"), (fm.fa(1.30), F - 1, "flat")]})


FORMS = [kungfu_reverse_punch, kungfu_side_kick, kungfu_palm_strikes]
