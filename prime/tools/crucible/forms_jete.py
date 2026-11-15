"""Ballet grand jete (synthetic): a run of two steps and a split leap with a true flight phase."""
import numpy as np

from performer import build, G
from formkit import Form, arm, ang, knee_flex, leg_lift
from forms_ballet import _arms, _pointed


def ballet_grand_jete(P):
    fm = Form(P, "ballet_grand_jete", "ballet",
              "Grand jete: a run of two steps (right, left) and a split leap off the left foot on to the right, "
              "then a step through to finish on the left.", 2.8)
    H, F, t = P.height, fm.F, fm.t
    xs, k = 0.05 * H, H / 1.75                           # k scales the travel with the performer
    t_to, t_ld = 1.08, 1.48                              # take-off and landing: 0.4 s in the air
    t_step, t_close = 2.00, 2.46                         # the left foot steps through; the right closes behind
    air = (t > t_to) & (t < t_ld)
    vz, vy = 1.9 * k, 0.5 * G * (t_ld - t_to)
    z_to, y_to = 1.40 * k, 0.53 * H
    z_ld = z_to + vz * (t_ld - t_to)
    pz = fm.k([(0, 0.0, 0.0), (0.40, 0.24 * k, 1.3 * k), (0.72, 0.74 * k, 1.75 * k), (t_to, z_to, vz), (t_ld, z_ld, vz),
               (t_step, z_ld + 0.62 * k, 0.55 * k), (2.45, z_ld + 0.76 * k, 0.0), (2.8, z_ld + 0.76 * k)], flow=True)
    py = fm.k([(0, 0.514 * H), (0.24, 0.497 * H), (0.40, 0.50 * H), (0.56, 0.509 * H), (0.72, 0.491 * H), (0.92, 0.469 * H),
               (t_to, y_to, vy), (t_ld, y_to, -vy), (1.64, 0.457 * H), (t_step, 0.474 * H, 0.0), (2.45, 0.503 * H),
               (2.8, 0.508 * H)], flow=True)
    tau = t - t_to
    pz = np.where(air, z_to + vz * tau, pz)
    py = np.where(air, y_to + vy * tau - 0.5 * G * tau * tau, py)           # a true parabola in flight
    pelvis = np.stack([fm.zeros(), py, pz], axis=1)
    fwd, stop = fm.heading(0), np.zeros(3)
    ahead = np.array([0.0, 0.3, 1.0])                    # the way a standing knee points
    front = lambda th: np.array([0.0, -np.cos(np.radians(th)), np.sin(np.radians(th))])
    back = lambda th: np.array([0.0, -np.cos(np.radians(th)), -np.sin(np.radians(th))])
    V = lambda v: np.asarray(v, dtype=float)

    # right leg: first step, push off, front leg of the split (knee up), landing leg, closes behind
    zR1, zR2, zR3 = 0.52 * k, z_ld + 0.24 * k, z_ld + 0.56 * k
    phiR = fm.deg([(0.62, 0), (0.78, 55), (1.30, 40), (t_ld, 30), (1.56, 0), (1.86, 0), (2.06, 50), (t_close, 35)])
    toeR, upR = fm.lifted(fwd, phiR)
    aR = np.where(t >= t_ld, 0.0, fm.k([(0.78, 0), (0.94, 1)]))[:, None]
    bR = fm.k([(0.98, 0), (1.16, 1), (1.30, 1), (t_ld, 0)])[:, None]
    splitF = _pointed(P, front(84), [0, 1, 0])
    landR = np.array([P.hip_half - xs, -y_to, 0.24 * k])
    KR = lambda a, b, c, e, ve=stop: fm.k([(0.78, V(a), stop), (0.96, V(b)), (1.22, V(c), stop), (t_ld, V(e), ve)], flow=True)
    legR = {"ball": fm.steps([-xs, 0, -0.20 * k], [(0.08, 0.40, [-xs, 0, zR1], 0.06 * k), (0.78, t_ld, [-xs, 0, zR2], 0.3 * k),
                                                    (2.06, t_close, [-xs, 0, zR3], 0.05 * k)]),
            # in the air the foot is steered from the hip; it reaches the floor almost at rest
            "rel": KR([0, -0.45 * H, -0.19 * H], [0, -0.36 * H, 0.06 * H], splitF[0], landR, np.array([0.0, 0.7 * vy, -vz])),
            "relw": np.where(t >= t_ld, 0.0, fm.k([(0.78, 0), (0.96, 1)])),
            "toe": toeR * (1 - aR) + KR([0, -0.82, 0.57], [0, -0.9, -0.3], splitF[1], [0, -0.5, 0.866]) * aR,
            "up": upR * (1 - aR) + KR([0, 0.57, 0.82], [0, -0.3, 0.9], splitF[2], [0, 0.866, 0.5]) * aR,
            "pole": ahead * (1 - bR) + np.array([0.0, 1.0, 0.2]) * bR}

    # left leg: push off, second step, take-off leg, back leg of the split (knee down), steps through to land
    zL1, zL2 = 1.06 * k, z_ld + 0.86 * k
    phiL = fm.deg([(0.30, 0), (0.46, 55), (0.60, 20), (0.72, 0), (0.96, 0), (t_to, 60), (1.84, 20), (t_step, 0)])
    toeL, upL = fm.lifted(fwd, phiL)
    aL = np.where(t >= t_step, 0.0, fm.k([(t_to, 0), (1.24, 1)]))[:, None]
    bL = fm.k([(t_to, 0), (1.26, 1), (1.70, 1), (1.88, 0)])[:, None]
    splitB, splitB2 = _pointed(P, back(80), [0.3, 1, 0]), _pointed(P, back(70), [0.3, 1, 0], 0.97)
    landL = np.array([xs - P.hip_half, -0.474 * H, 0.24 * k])
    KL = lambda a, b, c, d, e, ve=stop: fm.k([(t_to, V(a), stop), (1.34, V(b), stop), (1.60, V(c), stop), (1.84, V(d)),
                                              (t_step, V(e), ve)], flow=True)
    legL = {"ball": fm.steps([xs, 0, 0.05 * k], [(0.46, 0.72, [xs, 0, zL1], 0.07 * k), (t_to, t_step, [xs, 0, zL2], 0.25 * k)]),
            "rel": KL([0, -0.44 * H, -0.17 * H], splitB[0], splitB2[0], [0, -0.38 * H, 0.0], landL, np.array([0.0, 0.0, -0.55 * k])),
            "relw": np.where(t >= t_step, 0.0, fm.k([(t_to, 0), (1.16, 1)])),      # the leg lets go of the floor at once
            "toe": toeL * (1 - aL) + KL([0, -0.87, 0.5], splitB[1], splitB2[1], [0, -0.8, 0.6], [0, 0, 1]) * aL,
            "up": upL * (1 - aL) + KL([0, 0.5, 0.87], splitB[2], splitB2[2], [0, 0.6, 0.8], [0, 1, 0]) * aL,
            "pole": ahead * (1 - bL) + np.array([0.0, -1.0, 0.2]) * bL}

    arms = _arms(fm, {"L": [(0.2, "bras_bas"), (0.8, "first"), (1.26, "arab_front"), (1.7, "arab_front"), (2.6, "second")],
                      "R": [(0.2, "bras_bas"), (0.8, "first"), (1.26, "arab_side"), (1.7, "arab_side"), (2.6, "second")]})
    arms["L"]["pole"] = np.tile(arm("L", 0.5, -1.0, -0.2), (F, 1))
    pitch = fm.deg([(0, 2), (0.5, 8), (1.0, 6), (1.28, -2), (1.6, 12), (2.45, 4), (2.8, 3)], flow=True)
    bend = fm.deg([(0, 0), (1.0, 0), (1.28, -12), (1.6, -3), (2.45, 0), (2.8, 0)], flow=True)
    z = fm.zeros()
    # a leg limits the pelvis height only while its foot is on the floor
    swingR = ((t > 0.08) & (t < 0.40)) | ((t > 0.78) & (t < t_ld)) | ((t > 2.06) & (t < t_close))
    swingL = ((t > 0.46) & (t < 0.72)) | ((t > t_to) & (t < t_step))
    stand = {"R": np.where(swingR, np.nan, 0.992), "L": np.where(swingL, np.nan, 0.992)}
    J, info = build(P, pelvis, (z, pitch, z), {"L": legL, "R": legR}, arms, spine=(z, bend, z), stand=stand)

    A, B = fm.fa, fm.fb
    f_to, f_ld = B(t_to), A(t_ld)
    top = int(np.argmax(J["pelvis"][:, 1]))
    flight = np.arange(f_to + 1, f_ld)
    ideal = y_to + vy * (t[flight] - t_to) - 0.5 * G * (t[flight] - t_to) ** 2
    off = np.abs(J["pelvis"][flight, 1] - ideal).max()
    clear = np.minimum(J["ball.L"][flight, 1], J["ball.R"][flight, 1])
    fm.note(A(0.40), "first step: right foot down")
    fm.note(A(0.72), "second step: left foot down; this is the take-off leg, knee flexed %.0f deg at its deepest"
            % knee_flex(J, "L")[A(0.72):f_to + 1].max())
    fm.note(f_to, "last frame on the floor (take-off at %.2f s): pelvis %.2f m high, rising at %.2f m/s, travelling at %.2f m/s; "
            "take-off knee flexed %.0f deg" % (t_to, J["pelvis"][f_to, 1], vy, vz, knee_flex(J, "L")[f_to]))
    fm.note(top, "top of the leap: pelvis %.2f m high (%.0f mm above take-off); front leg %.0f deg and back leg %.0f deg from "
            "straight down, a split of %.0f deg" % (J["pelvis"][top, 1], (J["pelvis"][top, 1] - y_to) * 1000, leg_lift(J, "R")[top],
                                                   leg_lift(J, "L")[top], ang(J["ankle.R"] - J["hip.R"], J["ankle.L"] - J["hip.L"])[top]))
    fm.note(f_ld, "first frame back on the floor (landing at %.2f s) on the ball of the right foot: %d frames (%.2f s) with both feet "
            "off the floor (balls of the feet %.0f mm up one frame after take-off, %.0f mm one frame before landing); the pelvis "
            "kept to the parabola within %.2f mm and flew %.2f m"
            % (t_ld, len(flight), t_ld - t_to, clear[0] * 1000, clear[-1] * 1000, off * 1000, z_ld - z_to))
    fm.note(int(np.argmin(J["pelvis"][f_ld:, 1])) + f_ld, "deepest point of the landing: right knee flexed %.0f deg"
            % knee_flex(J, "R")[f_ld:A(2.06)].max())
    fm.note(A(t_step), "left foot steps through and takes the weight")
    fm.note(A(t_close), "right foot closes behind on its ball; the run is over")
    return fm.finish(J, info, {
        "foot.R": [(0, B(0.08), "flat"), (A(0.40), B(0.62), "flat"), (B(0.62) + 1, B(0.78), "ball"), (A(t_ld), A(1.56) - 1, "ball"),
                   (A(1.56), B(1.86), "flat"), (B(1.86) + 1, B(2.06), "ball"), (A(t_close), F - 1, "ball")],
        "foot.L": [(0, B(0.30), "flat"), (B(0.30) + 1, B(0.46), "ball"), (A(0.72), B(0.96), "flat"), (B(0.96) + 1, B(t_to), "ball"),
                   (A(t_step), F - 1, "flat")]})


FORMS = [ballet_grand_jete]
