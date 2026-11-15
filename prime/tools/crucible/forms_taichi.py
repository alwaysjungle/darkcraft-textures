"""Tai chi reference forms (synthetic; slow, nothing ever stops)."""
import numpy as np

from performer import build
from formkit import (Form, arm, knee_flex, elbow_flex, hip_yaw, chest_yaw, forearm_turn,
                     speed, low)


def _planted(fm, ball, yaw_deg):
    return {"ball": np.tile(np.asarray(ball, dtype=float), (fm.F, 1)),
            "toe": np.tile(fm.heading(yaw_deg), (fm.F, 1))}


def _loc(side, out, up, fwd):
    return np.stack([out if side == "L" else -out, up, fwd], axis=1)


def taichi_weight_shift(P):
    fm = Form(P, "taichi_weight_shift", "taichi",
              "Bow stance: the weight goes slowly from the back leg to the front leg and back "
              "while both palms push forward and draw back.", 8.0)
    H, F = P.height, fm.F
    ph = 2 * np.pi * fm.t / 8.0
    lag = ph - 0.35                                   # the hands follow the body
    half = 0.5 * (P.foot_ball + P.foot_heel)
    bL, bR = np.array([0.07 * H, 0, 0.17 * H]), np.array([-0.07 * H, 0, -0.14 * H])
    cL, cR = bL - fm.heading(0) * half, bR - fm.heading(-45) * half
    w = 0.5 - 0.5 * np.cos(ph)                        # 0 = weight back, 1 = weight forward
    share = (0.28 + 0.44 * w)[:, None]                # share of the weight on the front foot
    com = cR * (1 - share) + cL * share
    pelvis = np.stack([com[:, 0], 0.45 * H - 0.004 * H * np.cos(2 * ph), com[:, 2]], axis=1)
    yaw = np.radians(-24 + 22 * w)
    twist = np.radians(5 * np.sin(lag))
    push = 0.5 - 0.5 * np.cos(lag)
    arms = {}
    for s in ("L", "R"):
        arms[s] = {
            "wrist": _loc(s, np.full(F, -0.02 * H), -0.075 * H + 0.04 * H * np.sin(lag),
                          0.215 * H - 0.095 * H * np.cos(lag)),
            "fingers": _loc(s, np.zeros(F), 0.25 + 0.60 * push, 1.0 - 0.5 * push),
            "palm": _loc(s, np.zeros(F), -1.0 + push, 0.3 + 0.7 * push), "curl": 0.3}
    legs = {"L": _planted(fm, bL, 0), "R": _planted(fm, bR, -45)}
    J, info = build(P, pelvis, (yaw, fm.zeros(), fm.zeros()), legs, arms,
                    spine=(twist, fm.zeros(), fm.zeros()), head=(-0.5 * (yaw + twist), fm.zeros(), fm.zeros()),
                    com_target=com[:, [0, 2]], stand={"L": fm.full(0.985), "R": fm.full(0.985)})
    fwd = int(np.argmax(w))
    reach = np.linalg.norm(J["wrist.L"] - J["shoulder.L"], axis=1)
    fp = int(np.argmax(reach))
    hy = hip_yaw(J)
    fm.note(0, "weight on the back (right) leg, about 28%% on the front foot; back knee flexed %.0f deg"
            % knee_flex(J, "R")[0])
    fm.note(fwd, "weight furthest forward, about 72%% on the front (left) foot; front knee flexed %.0f deg, "
            "back knee %.0f deg" % (knee_flex(J, "L")[fwd], knee_flex(J, "R")[fwd]))
    fm.note(fp, "palms at full push, elbows still flexed %.0f deg (never locked)" % elbow_flex(J, "L")[fp])
    fm.note(F - 1, "weight back again; hips turned through %.0f deg over the cycle; hand top speed %.2f m/s"
            % (hy.max() - hy.min(), speed(J, "wrist.L", fm.fps).max()))
    return fm.finish(J, info, {"foot.L": [(0, F - 1, "flat")], "foot.R": [(0, F - 1, "flat")]})


def taichi_cloud_hands(P):
    fm = Form(P, "taichi_cloud_hands", "taichi",
              "Cloud hands: the waist turns side to side while the hands circle in front of the body, "
              "forearms turning over, with one slow side step to the left.", 12.0)
    H, F = P.height, fm.F
    ph = 2 * np.pi * fm.t / 6.0
    half = 0.5 * (P.foot_ball + P.foot_heel)
    xR, x0, x1 = -0.085 * H, 0.085 * H, 0.26 * H
    t_off, t_on = 4.0, 5.6
    legs = {"R": _planted(fm, [xR, 0, 0], 0),
            "L": {"ball": fm.step([x0, 0, 0], [x1, 0, 0], t_off, t_on, 0.035 * H),
                  "toe": np.tile(fm.heading(0), (F, 1))}}
    mid = 0.5 * (xR + x1)
    cx = fm.k([(0, 0.0), (2.3, 0.0), (3.9, 0.95 * xR), (5.65, 0.95 * xR), (8.0, mid), (12, mid)])
    com = np.stack([cx, np.full(F, 0.01 - half)], axis=1)
    pelvis = np.stack([cx, 0.455 * H - 0.004 * H * np.cos(ph), np.zeros(F)], axis=1)
    yaw = np.radians(18) * np.sin(ph)
    twist = np.radians(24) * np.sin(ph - 0.25)
    arms = {}
    for s, th in (("L", ph), ("R", ph - np.pi)):      # each hand: over the top going outward
        arms[s] = {
            "wrist": _loc(s, -0.073 * H + 0.125 * H * np.sin(th), -0.125 * H + 0.137 * H * np.cos(th),
                          0.19 * H + 0.017 * H * np.cos(th)),
            "pron": np.radians(2.5 - 72.5 * np.cos(th)),          # palm to the face on top, down at the bottom
            "bend": np.radians(8.0), "curl": 0.3}
    J, info = build(P, pelvis, (yaw, fm.zeros(), fm.zeros()), legs, arms,
                    spine=(twist, fm.zeros(), fm.zeros()), head=(np.radians(8) * np.sin(ph), fm.zeros(), fm.zeros()),
                    com_target=com, stand={"L": fm.full(0.985), "R": fm.full(0.985)})
    cy, hy = chest_yaw(J), hip_yaw(J)
    fl, fr_ = int(np.argmax(cy)), int(np.argmin(cy))
    ft = forearm_turn(J, "L")
    fm.note(fl, "chest turned furthest left: %.0f deg (pelvis %.0f deg); the left hand has come over the top "
            "and starts down on the left" % (cy[fl], hy[fl]))
    fm.note(fr_, "chest turned furthest right: %.0f deg (pelvis %.0f deg)" % (cy[fr_], hy[fr_]))
    fm.note(fm.fr(t_off), "left foot leaves the floor for the side step; weight is over the right foot")
    fm.note(fm.fr(t_on), "left foot set down %.2f m further left" % (x1 - x0))
    fm.note(int(np.argmax(ft)), "left forearm fully turned over (pronated %.0f deg, palm down) at the bottom of "
            "its circle; it sweeps %.0f deg in all, from %.0f deg" % (ft.max(), ft.max() - ft.min(), ft.min()))
    fm.note(F - 1, "hand top speed %.2f m/s" % speed(J, "wrist.L", fm.fps).max())
    return fm.finish(J, info, {"foot.R": [(0, F - 1, "flat")],
                               "foot.L": [(0, fm.fr(t_off), "flat"), (fm.fr(t_on), F - 1, "flat")]})


def taichi_brush_knee(P):
    fm = Form(P, "taichi_brush_knee", "taichi",
              "Brush knee: a slow step forward into a bow stance while the left hand brushes down past "
              "the left knee and the right palm pushes forward.", 7.0)
    H, F = P.height, fm.F
    half = 0.5 * (P.foot_ball + P.foot_heel)
    t_off, t_on = 1.6, 3.4
    t0, t1 = -0.6, 7.6                                # the clip is cut from a longer flow: no dead start or end
    bR = np.array([-0.06 * H, 0, -0.03 * H])
    lb = fm.step([0.06 * H, 0, 0.03 * H], [0.08 * H, 0, 0.30 * H], t_off, t_on, 0.03 * H)
    legs = {"R": _planted(fm, bR, -40), "L": {"ball": lb, "toe": np.tile(fm.heading(0), (F, 1))}}
    cR = bR - fm.heading(-40) * half
    cL = lb * np.array([1.0, 0.0, 1.0]) - fm.heading(0) * half
    share = fm.k([(t0, 0.5), (1.5, 0.04), (3.45, 0.04), (5.6, 0.70), (t1, 0.66)])[:, None]
    com = cR * (1 - share) + cL * share
    py = fm.k([(t0, 0.47 * H), (1.6, 0.445 * H), (3.4, 0.43 * H), (5.6, 0.44 * H), (t1, 0.445 * H)], flow=True)
    pelvis = np.stack([com[:, 0], py, com[:, 2]], axis=1)
    yaw = fm.deg([(t0, 0), (1.7, -30), (3.3, -26), (5.4, 2), (t1, 0)], flow=True)
    twist = fm.deg([(t0, 0), (1.9, -10), (3.4, -8), (5.5, 4), (t1, 2)], flow=True)
    A = lambda s, o, u, f: arm(s, o * H, u * H, f * H)
    stop = np.zeros(3)
    arms = {
        "L": {"wrist": fm.k([(t0, A("L", 0.03, -0.30, 0.06)), (1.8, A("L", -0.17, -0.07, 0.17)),
                             (3.4, A("L", -0.10, -0.12, 0.19)), (4.3, A("L", 0.03, -0.29, 0.12)),
                             (5.4, A("L", 0.05, -0.29, 0.07)), (t1, A("L", 0.05, -0.30, 0.05))], flow=True),
              # palm turns down as the hand rises, stays down for the brush, presses beside the hip
              "pron": fm.deg([(t0, 0), (1.8, 80), (t1, 85)], flow=True),
              "bend": fm.deg([(t0, 0), (1.8, 15), (4.3, 25), (5.4, 55), (t1, 55)], flow=True), "curl": 0.3},
        "R": {"wrist": fm.k([(t0, A("R", 0.03, -0.30, 0.06)), (0.7, A("R", 0.20, -0.22, -0.10)),
                             (1.6, A("R", 0.22, -0.02, -0.06)), (2.6, A("R", 0.08, 0.10, 0.02)),
                             (3.4, A("R", 0.06, 0.09, 0.07)),
                             (5.4, A("R", -0.05, -0.03, 0.31), stop), (t1, A("R", -0.05, -0.045, 0.30))], flow=True),
              "pole": np.tile(arm("R", 0.1, -0.7, -0.7), (F, 1)),
              # palm turns up on the back swing, forward beside the ear, pushes with the wrist bent back
              "pron": fm.deg([(t0, 0), (0.7, -60), (2.6, 30), (3.4, 50), (5.4, 80), (t1, 80)], flow=True),
              "bend": fm.deg([(t0, 0), (2.6, 20), (5.4, 60), (t1, 58)], flow=True), "curl": 0.3}}
    J, info = build(P, pelvis, (yaw, fm.zeros(), fm.zeros()), legs, arms,
                    spine=(twist, fm.zeros(), fm.zeros()), head=(-0.7 * (yaw + twist), fm.zeros(), fm.zeros()),
                    com_target=com[:, [0, 2]], stand={"L": fm.full(0.985), "R": fm.full(0.985)})
    fp = fm.fa(5.4)                                   # the push key: the palm arrives and stops here
    fb = fm.fr(4.3)
    hy = hip_yaw(J)
    turn, ft = low(hy)
    fm.note(ft, "waist turned furthest to the right: %.0f deg; weight on the right leg, right knee flexed %.0f deg"
            % (turn, knee_flex(J, "R")[ft]))
    fm.note(fm.fr(t_off), "left foot leaves the floor to step forward")
    fm.note(fm.fr(t_on), "left foot set down %.2f m ahead; the weight starts forward" % (0.27 * H))
    fm.note(fb, "left hand brushes across above the left knee, wrist %.2f m above the knee joint"
            % (J["wrist.L"][fb, 1] - J["knee.L"][fb, 1]))
    fm.note(fp, "right palm at full push, elbow flexed %.0f deg; about 70%% of the weight on the front foot, "
            "front knee flexed %.0f deg" % (elbow_flex(J, "R")[fp], knee_flex(J, "L")[fp]))
    fm.note(F - 1, "hand top speed %.2f m/s" % max(speed(J, "wrist.L", fm.fps).max(), speed(J, "wrist.R", fm.fps).max()))
    return fm.finish(J, info, {"foot.R": [(0, F - 1, "flat")],
                               "foot.L": [(0, fm.fr(t_off), "flat"), (fm.fr(t_on), F - 1, "flat")]})


FORMS = [taichi_weight_shift, taichi_cloud_hands, taichi_brush_knee]
