;; Lesson 4: wrist-never-spins-through-the-forearm (anatomy)
(deflesson 4 wrist-never-spins-through-the-forearm
  "A hand turns about a quarter turn each way about the forearm and no more. It never goes the long way round, and it never spins a full turn through the wrist."
  :class "anatomy"
  :rule "range"
  :on ["hand"]
  :with {:x [-80 80] :y [-85 85] :z [-80 80]}
  :found {:in "seed library" :on "2026-11-11" :saw "two hand rotations more than half a turn apart are joined the short way round: the hand spins through the forearm on the way" :source "forearm pronation and supination, about 80 to 90 degrees each (AAOS)"}
  :cure "the hand's :rot asks for more than a quarter turn: turn the forearm with the elbow (move the pole), or give the turn an extra beat in the middle")
