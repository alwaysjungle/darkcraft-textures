;; Lesson 6: finger-middle-joints-are-hinges (anatomy)
(deflesson 6 finger-middle-joints-are-hinges
  "The middle joint of a finger is a hinge: it closes toward the palm and opens to straight, nothing else."
  :class "anatomy"
  :rule "hinge"
  :on ["digit.index.2" "digit.middle.2" "digit.ring.2" "digit.pinky.2"]
  :with {:axis "z" :dir -1 :mirror #t :back 5 :side 2 :max 110}
  :found {:in "seed library" :on "2026-11-11" :saw "a finger keyed by hand with a sideways number bends like a broken twig" :source "standard joint ranges of the hand (AAOS; Kapandji)"}
  :cure "only the first joint of a finger spreads; write the curl on z and nothing on x or y for the second and third bones")
