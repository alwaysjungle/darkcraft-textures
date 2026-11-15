;; Lesson 7: finger-tip-joints-are-hinges (anatomy)
(deflesson 7 finger-tip-joints-are-hinges
  "The tip joint of a finger is a hinge: it closes toward the palm and opens to a little past straight, nothing else."
  :class "anatomy"
  :rule "hinge"
  :on ["digit.index.3" "digit.middle.3" "digit.ring.3" "digit.pinky.3"]
  :with {:axis "z" :dir -1 :mirror #t :back 8 :side 2 :max 85}
  :found {:in "seed library" :on "2026-11-11" :saw "the same as the middle joint" :source "standard joint ranges of the hand (AAOS; Kapandji)"}
  :cure "write the curl on z and nothing on x or y for the third bone of a finger")
