;; Lesson 15: no-dead-stops (stiff)
(deflesson 15 no-dead-stops
  "Nothing with weight stops dead. A body part that is moving runs on a little, comes back and settles; it never goes from speed to nothing in one frame."
  :class "stiff"
  :rule "cushion"
  :with {:gain 0.7 :settle 8 :spike 0.65 :min 0.8 :follow 0.12}
  :found {:in "seed library" :on "2026-11-11" :saw "a beat eased \"linear\" into a hold: the arm travels at full speed and is still on the next frame" :source "the numbers are a first setting, to be fitted to captured stops once real captures run through the Crucible"}
  :cure "ease out of the move (ease \"out\" or \"settle\"), or give the stop a frame or two more")
