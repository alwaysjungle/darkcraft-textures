;; Lesson 3: no-joint-leaves-its-range (anatomy)
(deflesson 3 no-joint-leaves-its-range
  "No joint turns further than a human joint can. A bone the solver poses stops at its limit; a limb that reaches for a target may strain 20 degrees past it and no further, and then falls short of the target."
  :class "anatomy"
  :rule "range"
  :on ["*"]
  :with {:slack 20}
  :found {:in "seed library" :on "2026-11-11" :saw "a target far behind the back made a shoulder turn 60 degrees past its range and the check only counted it; now the arm stops and the hand falls short" :source "the limits in each rig file; standard joint ranges (AAOS)"}
  :cure "the target asks too much of the joint: move it nearer, turn the body toward it, or take a step")
