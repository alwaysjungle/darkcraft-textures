;; Lesson 8: knuckles-stay-in-range (anatomy)
(deflesson 8 knuckles-stay-in-range
  "A knuckle closes to a right angle, opens a little past straight, and spreads a little to each side. It does not twist."
  :class "anatomy"
  :rule "range"
  :on ["digit.index.1" "digit.middle.1" "digit.ring.1" "digit.pinky.1"]
  :with {:x [-25 25] :y [-10 10] :z [-95 30] :mirror #t}
  :found {:in "seed library" :on "2026-11-11" :saw "a spread of 40 degrees on a closed fist looks like a rake" :source "standard joint ranges of the hand (AAOS; Kapandji)"}
  :cure "keep a finger's spread small, and smaller still when the finger is closed")
