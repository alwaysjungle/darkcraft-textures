"""A simple forward-kinematics human for the synthetic reference forms.  numpy only.

Everything works on whole clips at once: positions are (frames, 3) arrays, angles are
(frames,) arrays in radians.  Axes: +X left, +Y up, +Z forward.
    yaw   = turn about +Y, positive turns the front toward the LEFT
    pitch = turn about +X, positive tips the top FORWARD
    roll  = turn about +Z, positive tips the top to the RIGHT
"""
import numpy as np

G = 9.81


class Performer:
    """Segment lengths from standard body proportions (Drillis and Contini / Winter)."""

    def __init__(self, height=1.75):
        H = self.height = float(height)
        self.ankle_h = 0.039 * H      # ankle centre above the sole
        self.shank = 0.246 * H
        self.thigh = 0.245 * H
        self.leg_len = self.thigh + self.shank
        self.leg = self.ankle_h + self.leg_len          # hip joints above the floor, standing (0.530 H)
        self.hip_half = 0.0955 * H
        self.waist_up = 0.090 * H     # pelvis -> waist pivot (lumbar)
        self.neck_up = 0.225 * H      # waist pivot -> base of the neck (0.845 H)
        self.sh_half = 0.1295 * H
        self.sh_drop = 0.027 * H      # shoulder joint below the base of the neck (0.818 H)
        self.upper_arm = 0.186 * H
        self.forearm = 0.146 * H
        self.arm_len = self.upper_arm + self.forearm
        self.palm = 0.050 * H         # wrist -> third knuckle
        self.finger = 0.058 * H       # third knuckle -> tip of the middle finger
        self.head_c = 0.091 * H       # base of the neck -> centre of the head (0.936 H)
        self.head_t = 0.155 * H       # base of the neck -> top of the head (1.000 H)
        self.foot_ball = 0.068 * H    # ankle -> ball, along the sole
        self.foot_heel = 0.041 * H    # ankle -> heel, along the sole
        self.toe = 0.043 * H          # ball -> tip of the big toe


# ---------------------------------------------------------------- small maths
def unit(v):
    n = np.linalg.norm(v, axis=-1, keepdims=True)
    return v / np.maximum(n, 1e-12)


def dot(a, b):
    return np.sum(a * b, axis=-1, keepdims=True)


def perp(v, axis):
    """Unit part of v at right angles to the unit vector `axis`."""
    return unit(v - dot(v, axis) * axis)


def _rot(a, i, j):
    a = np.asarray(a, dtype=float)
    R = np.zeros(a.shape + (3, 3))
    R[..., 0, 0] = R[..., 1, 1] = R[..., 2, 2] = 1.0
    c, s = np.cos(a), np.sin(a)
    R[..., i, i] = c
    R[..., j, j] = c
    R[..., i, j] = -s
    R[..., j, i] = s
    return R


def rot_x(a):
    return _rot(a, 1, 2)


def rot_y(a):
    return _rot(a, 2, 0)


def rot_z(a):
    return _rot(a, 0, 1)


def euler(yaw, pitch, roll):
    return rot_y(yaw) @ rot_x(pitch) @ rot_z(roll)


def mv(R, v):
    """Rotate vectors: R (F,3,3), v (F,3) or (3,)."""
    return np.einsum("fij,fj->fi", R, np.broadcast_to(v, (R.shape[0], 3)))


def minjerk(u):
    u = np.clip(u, 0.0, 1.0)
    return u * u * u * (10.0 + u * (-15.0 + 6.0 * u))


def chan(t, keys, flow=False):
    """A chain of minimum-jerk (quintic) segments through keys (time, value[, velocity]).

    flow=False: every key is a full stop, so each segment is the classic minimum-jerk
    stroke 10u^3 - 15u^4 + 6u^5.  flow=True: inner keys carry a through-velocity
    (Catmull-Rom), so the motion never stops there; a key that repeats its neighbour's
    value is still a hold.  Acceleration is zero at every key, so the chain is smooth.
    """
    ts = np.array([k[0] for k in keys], dtype=float)
    scalar = np.ndim(keys[0][1]) == 0
    vs = np.array([np.atleast_1d(np.asarray(k[1], dtype=float)) for k in keys])
    n = len(keys)
    vel = np.zeros_like(vs)
    for i, k in enumerate(keys):
        if len(k) > 2 and k[2] is not None:
            vel[i] = np.atleast_1d(np.asarray(k[2], dtype=float))
        elif flow and 0 < i < n - 1:
            if not (np.allclose(vs[i], vs[i - 1]) or np.allclose(vs[i], vs[i + 1])):
                vel[i] = (vs[i + 1] - vs[i - 1]) / (ts[i + 1] - ts[i - 1])
    t = np.asarray(t, dtype=float)
    i = np.clip(np.searchsorted(ts, t, side="right") - 1, 0, n - 2)
    T = (ts[i + 1] - ts[i])[:, None]
    u = np.clip((t - ts[i])[:, None] / T, 0.0, 1.0)
    u3, u4, u5 = u ** 3, u ** 4, u ** 5
    out = (vs[i] * (1 - 10 * u3 + 15 * u4 - 6 * u5) + vel[i] * T * (u - 6 * u3 + 8 * u4 - 3 * u5)
           + vel[i + 1] * T * (-4 * u3 + 7 * u4 - 3 * u5) + vs[i + 1] * (10 * u3 - 15 * u4 + 6 * u5))
    return out[:, 0] if scalar else out


def two_bone(a, c, l1, l2, pole):
    """Middle joint of a two-bone chain a -> mid -> c, bending toward `pole`.
    If c is out of reach it is pulled in.  Returns (mid, c_used, overreach in metres)."""
    d = c - a
    dist = np.linalg.norm(d, axis=-1, keepdims=True)
    dh = d / np.maximum(dist, 1e-12)
    use = np.clip(dist, abs(l1 - l2) + 1e-6, l1 + l2)
    x = (l1 * l1 - l2 * l2 + use * use) / (2.0 * use)
    h = np.sqrt(np.maximum(l1 * l1 - x * x, 0.0))
    return a + dh * x + perp(pole, dh) * h, a + dh * use, np.maximum(dist - (l1 + l2), 0.0)[:, 0]


# ---------------------------------------------------------------- the body
def centre_of_mass(J):
    """Whole-body centre of mass from segment mass fractions (Winter)."""
    com = 0.497 * 0.5 * (J["pelvis"] + J["neck"]) + 0.081 * J["head"]
    for s in ("L", "R"):
        sh, el, wr = J["shoulder." + s], J["elbow." + s], J["wrist." + s]
        hp, kn, an, bl = J["hip." + s], J["knee." + s], J["ankle." + s], J["ball." + s]
        com = com + 0.028 * (sh + 0.436 * (el - sh)) + 0.016 * (el + 0.430 * (wr - el)) + 0.006 * wr
        com = com + 0.100 * (hp + 0.433 * (kn - hp)) + 0.0465 * (kn + 0.433 * (an - kn)) + 0.0145 * 0.5 * (an + bl)
    return com


def _pose(P, pel, Rp, Rc, Rh, legs, arms, clav):
    F = pel.shape[0]
    up = np.array([0.0, 1.0, 0.0])
    J = {"pelvis": pel}
    info = {}
    waist = pel + mv(Rp, [0, P.waist_up, 0])
    J["neck"] = neck = waist + mv(Rc, [0, P.neck_up, 0])
    J["chest"] = waist + mv(Rc, [0, 0.130 * P.height, 0.060 * P.height])
    J["head"] = neck + mv(Rh, [0, P.head_c, 0])
    J["head_top"] = neck + mv(Rh, [0, P.head_t, 0])
    J["nose"] = J["head"] + mv(Rh, [0, -0.010 * P.height, 0.055 * P.height])
    for s, sx in (("L", 1.0), ("R", -1.0)):
        # ---- leg: the ball of the foot is the control point
        lg = legs[s]
        hip = J["hip." + s] = pel + mv(Rp, [sx * P.hip_half, 0, 0])
        ball = lg["ball"]
        if lg.get("rel") is not None:                 # blend toward a hip-relative path
            w = lg["relw"][:, None]
            ball = ball * (1.0 - w) + (hip + lg["rel"]) * w
        f = unit(lg["toe"])
        u = perp(lg["up"] if lg.get("up") is not None else np.broadcast_to(up, (F, 3)), f)
        ankle = ball - f * P.foot_ball + u * P.ankle_h
        fh = unit(f * np.array([1.0, 0.0, 1.0]))
        pole = lg["pole"] if lg.get("pole") is not None else fh
        knee, ank2, over = two_bone(hip, ankle, P.thigh, P.shank, pole)
        shift = ank2 - ankle
        ball = ball + shift
        sin_a = np.clip(-ball[:, 1:2] / P.toe, -1.0, 1.0)      # toes bend so the tip stays on the floor
        flat = fh * np.sqrt(1.0 - sin_a ** 2) + up * sin_a
        tdir = np.where(ball[:, 1:2] + P.toe * f[:, 1:2] < 0.0, flat, f)
        J["knee." + s], J["ankle." + s], J["ball." + s] = knee, ank2, ball
        J["heel." + s] = ball - f * (P.foot_ball + P.foot_heel)
        J["toe." + s] = ball + tdir * P.toe
        info["over." + s] = over
        info["leg_shift." + s] = np.linalg.norm(shift, axis=1)
        # ---- arm: the wrist is the control point
        am = arms[s]
        pr, el = clav[s]
        col = np.array([sx * P.sh_half, -P.sh_drop, 0.0])
        sh0 = neck + mv(Rc, col)
        sh = J["shoulder." + s] = neck + mv(Rc @ rot_y(-sx * pr) @ rot_z(sx * el), col)
        loc = am.get("frame", "chest") == "chest"
        tw = (lambda v: mv(Rc, v)) if loc else (lambda v: np.broadcast_to(v, (F, 3)))
        wrist = sh0 + tw(am["wrist"]) if loc else am["wrist"]
        apole = tw(am["pole"]) if am.get("pole") is not None else mv(Rc, [sx * 0.35, -1.0, -0.35])
        reach_dir = unit(wrist - sh)
        hinge = np.cross(reach_dir, perp(apole, reach_dir))      # elbow hinge axis, sound even when straight
        elbow, wrist, _ = two_bone(sh, wrist, P.upper_arm, P.forearm, apole)
        if am.get("pron") is not None:
            # hand set by forearm turn (positive = pronation, 0 = thumb up) and wrist bend back
            ax = unit(wrist - elbow)
            n0 = -sx * perp(hinge, ax)
            a = sx * np.broadcast_to(am["pron"], (F,))[:, None]
            pn0 = n0 * np.cos(a) + np.cross(ax, n0) * np.sin(a)
            b = np.broadcast_to(np.asarray(am.get("bend", 0.0), dtype=float), (F,))[:, None]
            fg = ax * np.cos(b) - pn0 * np.sin(b)
            pn = pn0 * np.cos(b) + ax * np.sin(b)
        else:
            fg = unit(tw(am["fingers"])) if am.get("fingers") is not None else unit(wrist - elbow)
            pn = perp(tw(am["palm"]) if am.get("palm") is not None else mv(Rc, [-sx, 0.0, 0.0]), fg)
        curl = np.broadcast_to(np.asarray(am.get("curl", 0.35), dtype=float), (F,))[:, None]
        kn = wrist + fg * P.palm
        tip = kn.copy()
        for k in (1, 2, 3):
            tip = tip + (P.finger / 3.0) * (np.cos(k * curl / 3.0) * fg + np.sin(k * curl / 3.0) * pn)
        J["elbow." + s], J["wrist." + s], J["knuckle." + s], J["tip." + s] = elbow, wrist, kn, tip
    return J, info


def build(P, pelvis, pelvis_rot, legs, arms, spine=None, head=None, clav=None,
          com_target=None, stand=None, iters=8):
    """Pose the whole clip.

    pelvis      (F,3) wished pelvis path.
    pelvis_rot  (yaw, pitch, roll); spine = (twist, bend, side) of the chest on the pelvis;
                head = (yaw, pitch, roll) of the head on the chest.
    legs[s]     ball (F,3) world path of the ball of the foot, toe (F,3) the way the sole points,
                up (F,3) the way the top of the foot faces (default +Y), pole (F,3) the way the
                knee points (default: over the toes); optional rel (F,3) + relw (F,): a
                hip-relative path and how far to blend to it (0 = world, 1 = hip-relative).
    arms[s]     wrist (F,3) in the chest frame measured from the shoulder (frame "chest") or in
                the world (frame "world"); optional pole, fingers, palm, curl.
    clav[s]     (forward, up) turn of the collar bone about the base of the neck.
    com_target  (F,2) x,z: the pelvis is moved until the centre of mass is over it.
    stand[s]    (F,) largest allowed hip-ankle distance as a fraction of the leg (NaN = this
                leg does not limit the pelvis); the pelvis is lowered until every listed leg fits.
    Returns (joints, info).
    """
    F = pelvis.shape[0]
    z = np.zeros(F)
    spine = spine or (z, z, z)
    head = head or (z, z, z)
    clav = clav or {"L": (z, z), "R": (z, z)}
    Rp = euler(*pelvis_rot)
    Rc = Rp @ euler(*spine)
    Rh = Rc @ euler(*head)
    pel = np.array(pelvis, dtype=float)

    def settle(pel):
        if stand is None:
            return pel
        J, _ = _pose(P, pel, Rp, Rc, Rh, legs, arms, clav)
        best = np.full(F, np.inf)
        for s in ("L", "R"):
            fr = stand.get(s)
            if fr is None:
                continue
            hip, an = J["hip." + s], J["ankle." + s] - 0.0
            # the foot of a listed leg is where it was asked to be: undo any pull-in
            an = an - (J["ball." + s] - _asked_ball(J, legs[s], s))
            dxz2 = (hip[:, 0] - an[:, 0]) ** 2 + (hip[:, 2] - an[:, 2]) ** 2
            top = an[:, 1] + np.sqrt(np.maximum((fr * P.leg_len) ** 2 - dxz2, 1e-6)) - (hip[:, 1] - pel[:, 1])
            best = np.fmin(best, np.where(np.isnan(fr), np.inf, top))
        out = pel.copy()
        out[:, 1] = np.minimum(pel[:, 1], best)
        return out

    def _asked_ball(J, lg, s):
        ball = lg["ball"]
        if lg.get("rel") is not None:
            w = lg["relw"][:, None]
            ball = ball * (1.0 - w) + (J["hip." + s] + lg["rel"]) * w
        return ball

    want_y = pel[:, 1].copy()
    pel = settle(pel)
    J, info = _pose(P, pel, Rp, Rc, Rh, legs, arms, clav)
    if com_target is not None:
        for _ in range(iters):
            com = centre_of_mass(J)
            pel[:, 0] += com_target[:, 0] - com[:, 0]
            pel[:, 2] += com_target[:, 1] - com[:, 2]
            pel[:, 1] = want_y
            pel = settle(pel)
            J, info = _pose(P, pel, Rp, Rc, Rh, legs, arms, clav)
    info["com"] = centre_of_mass(J)
    return J, info
