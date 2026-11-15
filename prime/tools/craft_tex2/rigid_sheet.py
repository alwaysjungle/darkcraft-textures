"""C2b: C1's craft.sheet close-ups (tools/craft_sheet.py: 0.3, 1 and 5 m from each focus, beside a crop of the
target) for the rigid hero pieces: the torn cardboard cliff against A01 (terraced cardboard cliffs) and B13 (the
siege-breached cardboard wall), each at decay 0 and 1. Usage: rigid_sheet.py <out dir>"""
import os
import sys

ROOT = "D:/WorldPlanner_craft2"
sys.path.insert(0, os.path.join(ROOT, "tools"))
import craft_sheet as cs  # noqa: E402

cs.JOBS["cliff_a01"] = ("cardboard_cliff", {}, cs.T + "A01_felt_cardboard.png", [1300, 420, 700, 700])
cs.JOBS["cliff_b13"] = ("cardboard_cliff", {}, cs.T + "B13_siege_cardboard_wall.png", [1290, 60, 740, 740])
cs.JOBS["wall_b13"] = ("cardboard_wall", {}, cs.T + "B13_siege_cardboard_wall.png", [1290, 60, 740, 740])
cs.JOBS["tower_b13"] = ("cardboard_tower", {}, cs.T + "B13_siege_cardboard_wall.png", [790, 120, 860, 860])
sys.argv = ["craft_sheet.py", "--out", sys.argv[1], "--jobs", os.environ.get("RIGID_JOBS", "cliff_a01,cliff_b13,wall_b13,tower_b13"), "--decays", "0,1"]
cs.main()
