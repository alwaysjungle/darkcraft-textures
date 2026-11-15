"""Ballet reference forms (synthetic; turned-out legs, straight supporting knee, pointed feet)."""
import numpy as np

from performer import build, unit, perp
from formkit import Form, arm, UP, ang, knee_flex, leg_lift, trunk_lean, speed, peak

ARMS = {"bras_bas": (-0.057, -0.275, 0.08), "first": (-0.075, -0.155, 0.205),
        "second": (0.265, -0.055, 0.07), "fifth": (-0.07, 0.23, 0.08),
        "arab_front": (-0.03, 0.06, 0.31), "arab_side": (0.29, -0.04, -0.07)}


# Between these positions the hand goes round on an arc, not straight through the body.
VIA = {("first", "fifth"): (-0.07, 0.06, 0.24), ("fifth", "second"): (0.22, 0.17, 0.10),
       ("second", "bras_bas"): (0.20, -0.20, 0.08), ("first", "second"): (0.12, -0.11, 0.20)}


def _arms(fm, keys):
    """keys: {side: [(time, position name), ...]} -> rounded ballet arms.  A position named twice
    in a row is held; one named once is passed through without stopping."""
    H, out = fm.P.height, {}
    for s, ks in keys.items():
        pts = []
        for i, (tt, n) in enumerate(ks):
            via = VIA.get((ks[i - 1][1], n)) or VIA.get((n, ks[i - 1][1])) if i else None
            if via:
                pts.append((0.5 * (ks[i - 1][0] + tt), arm(s, *[c * H for c in via])))
            pts.append((tt, arm(s, *[c * H for c in ARMS[n]])))
        out[s] = {"wrist": fm.k(pts, flow=True),
                  "pole": np.tile(arm(s, 0.8, -0.1, -0.8), (fm.F, 1)),      # elbows lifted out and back
                  "pron": np.radians(20.0), "bend": np.radians(-10.0), "curl": 0.4}
    return out


def _pointed(P, d, up_hint, frac=0.998):
    """A straight leg with a pointed foot along d (unit, (F,3) or (3,)): ball position from the
    hip, the way the sole points, the way the top of the foot faces."""
    d = unit(np.asarray(d, dtype=float))
    u = perp(np.broadcast_to(np.asarray(up_hint, dtype=float), d.shape), d)
    return frac * P.leg_len * d + d * P.foot_ball - u * P.ankle_h, d, u


def _support(fm, turnout_deg, side="R"):
    """A flat, turned-out supporting foot with its heel near the centre line."""
    P = fm.P
    sx = 1.0 if side == "L" else -1.0
    fh = fm.heading(sx * turnout_deg)
    ball = np.array([sx * 0.017 * P.height, 0.0, 0.0]) + fh * (P.foot_ball + P.foot_heel)
    return ball, fh, ball - fh * 0.5 * (P.foot_ball + P.foot_heel)


def ballet_releve_passe(P):
    fm = Form(P, "ballet_releve_passe", "ballet",
              "Releve and passe: rise on to the balls of both feet, stand on the right with the left foot "
              "drawn up to the knee, hold, come down.", 7.4)
    H, F, t = P.height, fm.F, fm.t
    t_up0, t_up1, t_off, t_pas, t_hold, t_on, t_dn0, t_dn1 = 0.8, 1.8, 2.6, 3.5, 4.7, 5.6, 6.2, 7.0
    bL, fhL, _ = _support(fm, 50, "L")
    bR, fhR, _ = _support(fm, 50, "R")
    phi = np.radians(55) * fm.k([(t_up0, 0), (t_up1, 1), (t_dn0, 1), (t_dn1, 0)])
    toeR, upR = fm.lifted(fhR, phi)
    toeL, upL = fm.lifted(fhL, phi)
    w = fm.k([(t_off, 0), (t_off + 0.4, 1), (t_on - 0.4, 1), (t_on, 0)])[:, None]     # 1 = foot free and pointed
    c0, c1, cR = np.array([0, 0.055]), np.array([0, bL[2]]), np.array([bR[0], bR[2]])
    com = fm.k([(0, c0), (t_up0, c0), (t_up1, c1), (t_off - 0.05, cR), (t_on + 0.05, cR), (6.4, c1), (t_dn1, c0)])
    stand = {"R": fm.full(0.999), "L": np.where((t < t_off + 0.05) | (t > t_on - 0.35), 0.999, np.nan)}
    arms = _arms(fm, {s: [(0.8, "bras_bas"), (1.8, "first"), (2.4, "first"), (3.6, "fifth"), (4.7, "fifth"),
                          (5.9, "second"), (6.1, "second"), (7.3, "bras_bas")] for s in ("L", "R")})
    z = fm.zeros()
    pelvis = np.stack([com[:, 0], fm.full(1.3 * H), com[:, 1]], axis=1)
    fh_ = fm.fa(0.5 * (t_pas + t_hold))
    p_pas = np.array([-0.11 * H, 0.36 * H, 0.10 * H])
    cou = np.array([-0.05 * H, 0.07 * H, 0.10 * H])
    for _ in range(3):                                   # put the toe at the standing knee
        lb = fm.k([(t_off, bL), (t_off + 0.4, cou), (t_pas, p_pas), (t_hold, p_pas), (t_on - 0.4, cou), (t_on, bL)], flow=True)
        legs = {"R": {"ball": np.tile(bR, (F, 1)), "toe": toeR, "up": upR},
                "L": {"ball": lb, "toe": toeL * (1 - w) + np.array([-0.25, -0.95, 0.10]) * w,
                      "up": upL * (1 - w) + np.array([0.4, 0.0, 1.0]) * w,
                      "pole": fhL * (1 - w) + np.array([1.0, 0.1, 0.25]) * w}}
        J, info = build(P, pelvis, (z, z, z), legs, arms, com_target=com, stand=stand)
        p_pas = p_pas + (J["knee.R"][fh_] + np.array([0.035, 0.0, 0.055]) - J["toe.L"][fh_])
    thigh = ang(J["knee.L"] - J["hip.L"], -UP)
    fm.note(fm.fb(t_up0), "the heels start to rise")
    fm.note(fm.fa(t_up1), "on the balls of both feet: heels %.0f mm off the floor, pelvis %.0f mm higher than standing"
            % (J["heel.R"][fm.fa(t_up1), 1] * 1000, (J["pelvis"][fm.fa(t_up1), 1] - J["pelvis"][0, 1]) * 1000))
    fm.note(fm.fb(t_off), "the weight is over the right foot; the left foot leaves the floor")
    fm.note(fm.fa(t_pas), "passe: left toe at the right knee (%.0f mm from the knee joint), left knee flexed %.0f deg, "
            "thigh lifted %.0f deg to the side; standing on the ball of the right foot"
            % (np.linalg.norm(J["toe.L"][fh_] - J["knee.R"][fh_]) * 1000, knee_flex(J, "L")[fh_], thigh[fh_]))
    fm.note(fm.fa(t_hold), "the hold ends; the left foot starts down")
    fm.note(fm.fa(t_on), "left foot back on its ball")
    fm.note(fm.fa(t_dn1), "heels down, feet flat")
    a, b = fm.fb(t_up0), fm.fa(t_dn1)
    return fm.finish(J, info, {
        "foot.R": [(0, a, "flat"), (a + 1, b - 1, "ball"), (b, F - 1, "flat")],
        "foot.L": [(0, a, "flat"), (a + 1, fm.fb(t_off), "ball"), (fm.fa(t_on), b - 1, "ball"), (b, F - 1, "flat")]})


def ballet_developpe_seconde(P):
    fm = Form(P, "ballet_developpe_seconde", "ballet",
              "Developpe a la seconde: standing on the turned-out right leg, the left leg draws up to the knee, "
              "unfolds to the side to about 110 degrees and lowers; arms through first to second.", 8.0)
    H, F = P.height, fm.F
    bR, fhR, cR = _support(fm, 50, "R")
    az = np.radians(10)                                  # a la seconde sits a little in front of the side line

    def d(theta_deg):                                    # leg line, theta from straight down
        th = np.radians(theta_deg)
        return np.stack([np.sin(th) * np.cos(az), -np.cos(th), np.sin(th) * np.sin(az)], axis=-1)

    t_cou, t_pas, t_att, t_ext, t_hold, t_low = 1.3, 2.6, 3.5, 4.4, 5.4, 7.4
    HINT = [0.1, 1, 0.25]                                # the top of the foot faces up: a turned-out leg
    tendu = _pointed(P, d(34), HINT)
    ext = _pointed(P, d(110), HINT)
    # from full extension on, the leg stays straight and is steered by its angle alone
    th2 = fm.k([(t_ext, 110.0), (t_hold, 108.0), (t_low, 34.0, 0.0), (8.8, 34.0)], flow=True)
    straight = _pointed(P, d(th2), HINT)
    late = (fm.t >= t_ext)[:, None]
    knee_att = P.thigh * d(100)
    shin = d(35)
    att = (knee_att + P.shank * shin + shin * P.foot_ball - perp(np.array([1.0, 0.3, 0.3]), shin) * P.ankle_h, shin,
           perp(np.array([1.0, 0.3, 0.3]), shin))
    cou = (np.array([-0.057 * H, -0.457 * H, 0.05 * H]), unit(np.array([-0.2, -0.95, 0.15])), np.array([0.5, 0.0, 1.0]))
    pas = [np.array([-0.115 * H, -0.20 * H, 0.045 * H]), unit(np.array([-0.25, -0.95, 0.10])), np.array([0.4, 0.0, 1.0])]
    stop = np.zeros(3)
    roll = fm.deg([(t_pas, 0), (t_ext, 18, 0.0), (t_hold, 17), (t_low, 0)], flow=True)
    side = fm.deg([(t_pas, 0), (t_ext, -10, 0.0), (t_hold, -9), (t_low, 0)], flow=True)
    hyaw = fm.deg([(t_pas, 0), (t_ext, 15), (t_hold, 15), (t_low, 0)])
    arms = _arms(fm, {s: [(0.6, "bras_bas"), (2.6, "first"), (4.4, "second"), (5.8, "second"), (7.6, "bras_bas")]
                      for s in ("L", "R")})
    com = np.tile(cR[[0, 2]], (F, 1))
    pelvis = np.stack([com[:, 0], fm.full(1.3 * H), com[:, 1]], axis=1)
    z = fm.zeros()
    fp = fm.fa(t_pas)
    for _ in range(3):                                   # put the toe at the standing knee for the passe
        K = lambda i: np.where(late, straight[i], fm.k(
            [(0.0, tendu[i]), (t_cou, cou[i]), (t_pas, pas[i]), (t_att, att[i]), (t_ext, ext[i], stop)], flow=True))
        legs = {"R": {"ball": np.tile(bR, (F, 1)), "toe": np.tile(fhR, (F, 1))},
                "L": {"ball": np.zeros((F, 3)), "rel": K(0), "relw": fm.full(1.0),
                      "toe": K(1), "up": K(2),
                      "pole": fm.k([(0.0, [1, 0, 0.3]), (t_pas, [1, 0.1, 0.25]), (t_ext, [0, 1, 0.3]), (t_hold, [0, 1, 0.3]),
                                    (t_low, [1, 0, 0.3])])}}
        J, info = build(P, pelvis, (z, z, roll), legs, arms, spine=(z, z, side), head=(hyaw, z, z), com_target=com,
                        stand={"R": fm.full(0.9995)})
        pas[0] = pas[0] + (J["knee.R"][fp] + np.array([0.035, 0.0, 0.055]) - J["toe.L"][fp])
    lift = leg_lift(J, "L")
    fe = fm.fa(t_ext)
    vmax, fv = peak(speed(J, "toe.L", fm.fps))
    fm.note(0, "standing on the right leg, left foot pointed to the side just off the floor (leg %.0f deg from vertical)" % lift[0])
    fm.note(fp, "passe: left toe at the right knee, left knee flexed %.0f deg" % knee_flex(J, "L")[fp])
    fm.note(fm.fa(t_att), "the thigh is up to the side, the lower leg starts to unfold: knee flexed %.0f deg" % knee_flex(J, "L")[fm.fa(t_att)])
    fm.note(fe, "full extension to the side: leg line %.0f deg from straight down (%.0f deg above level), knee flexed %.0f deg, "
            "pelvis tilted 18 deg toward the standing side so the hip joint itself is abducted about %.0f deg; "
            "toe %.2f m high; standing knee flexed %.0f deg"
            % (lift[fe], lift[fe] - 90, knee_flex(J, "L")[fe], lift[fe] - 18, J["toe.L"][fe, 1], knee_flex(J, "R")[fe]))
    fm.note(fm.fa(t_hold), "the leg starts to lower, still straight")
    fm.note(fm.fa(t_low), "leg lowered to the side, toe just off the floor; toe top speed over the whole form %.2f m/s (frame %d)" % (vmax, fv))
    return fm.finish(J, info, {"foot.R": [(0, F - 1, "flat")], "foot.L": []})


def ballet_arabesque_penchee(P):
    fm = Form(P, "ballet_arabesque_penchee", "ballet",
              "Arabesque penchee: standing on the right leg, the left leg lifts behind to 90 degrees and beyond "
              "while the trunk tips forward with it as one line, then returns.", 10.0)
    H, F = P.height, fm.F
    bR, fhR, cR = _support(fm, 45, "R")
    T = [0.0, 1.0, 3.2, 3.8, 5.8, 6.4, 8.2, 9.6, 10.6]
    th = np.radians(fm.k(list(zip(T, [34, 35, 90, 90, 138, 138, 90, 36, 34])), flow=True))
    pitch = fm.deg(list(zip(T, [3, 4, 35, 35, 83, 83, 35, 5, 3])), flow=True)
    bend = fm.deg(list(zip(T, [0, 0, -14, -14, -14, -14, -14, 0, 0])), flow=True)
    hpitch = fm.deg(list(zip(T, [0, 0, -8, -8, -22, -22, -8, 0, 0])), flow=True)
    d = np.stack([0.05 * np.sin(th), -np.cos(th), -np.sin(th)], axis=1)
    rel, toe, up = _pointed(P, d, [0.5, 1.0, 0.0])
    legs = {"R": {"ball": np.tile(bR, (F, 1)), "toe": np.tile(fhR, (F, 1))},
            "L": {"ball": np.zeros((F, 3)), "rel": rel, "relw": fm.full(1.0), "toe": toe, "up": up,
                  "pole": np.tile(np.array([1.0, 0.3, 0.0]), (F, 1))}}
    arms = _arms(fm, {"R": [(0.3, "bras_bas"), (1.6, "first"), (3.2, "arab_front"), (8.2, "arab_front"), (9.6, "bras_bas")],
                      "L": [(0.3, "bras_bas"), (1.6, "first"), (3.2, "arab_side"), (8.2, "arab_side"), (9.6, "bras_bas")]})
    arms["R"]["pole"] = np.tile(arm("R", 0.5, -1.0, -0.2), (F, 1))
    com = np.tile(cR[[0, 2]], (F, 1))
    pelvis = np.stack([com[:, 0], fm.full(1.3 * H), com[:, 1]], axis=1)
    z = fm.zeros()
    J, info = build(P, pelvis, (z, pitch, z), legs, arms, spine=(z, bend, z), head=(z, hpitch, z), com_target=com,
                    stand={"R": fm.full(0.9995)})
    lift, lean = leg_lift(J, "L"), trunk_lean(J)
    line = ang(J["neck"] - J["pelvis"], J["ankle.L"] - J["hip.L"])
    fa_, fp = fm.fa(3.2), fm.fa(5.8)
    fm.note(0, "standing on the right leg, left foot pointed behind just off the floor")
    fm.note(fa_, "arabesque: leg %.0f deg from straight down (level), trunk line %.0f deg forward of upright "
            "(pelvis tipped 35 deg, back arched 14 deg); trunk-to-leg angle %.0f deg" % (lift[fa_], lean[fa_], line[fa_]))
    fm.note(fm.fa(3.8), "the penchee starts: leg and trunk tip together about the standing hip")
    fm.note(fp, "penchee: leg %.0f deg from straight down (%.0f deg above level), trunk line %.0f deg forward of upright "
            "(pelvis tipped 83 deg); trunk-to-leg angle %.0f deg, the same line as in the arabesque; head %.2f m high, "
            "toe %.2f m high; standing knee flexed %.0f deg"
            % (lift[fp], lift[fp] - 90, lean[fp], line[fp], J["head"][fp, 1], J["toe.L"][fp, 1], knee_flex(J, "R")[fp]))
    fm.note(fm.fa(6.4), "the return starts")
    fm.note(fm.fa(8.2), "back through the arabesque at 90 deg")
    fm.note(fm.fa(9.6), "leg lowered behind, toe just off the floor")
    return fm.finish(J, info, {"foot.R": [(0, F - 1, "flat")], "foot.L": []})


FORMS = [ballet_releve_passe, ballet_developpe_seconde, ballet_arabesque_penchee]
