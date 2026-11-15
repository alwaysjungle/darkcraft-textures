;; Lesson 1: elbow-is-a-hinge (anatomy)
(deflesson 1 elbow-is-a-hinge
  "An elbow is a hinge: it bends one way only, never backward and never sideways."
  :class "anatomy"
  :rule "hinge"
  :on ["forearm"]
  :with {:axis "x" :dir -1 :back 0 :side 3 :max 155}
  :found {:in "seed library" :on "2026-11-11" :saw "the limb solver bends an elbow as a hinge, but an offset written on a forearm, a spring or a blend can push it backward or off its axis" :source "standard joint ranges (AAOS; Kapandji, The Physiology of the Joints)"}
  :cure "take the offset off the forearm, or move the hand's target so the elbow bends the way it can")
