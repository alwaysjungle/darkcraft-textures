;; duel.lisp: a fighter that lives in the engine window and goes through its moves by itself.
;;
;; It shows the two halves of this crate working together: actions made in a style (GOAL.md 3.7) and a
;; process with states that lives over many frames (5.2). It runs INSIDE the engine, where processes are
;; stepped every frame:
;;
;;     worldplanner --world maps/platform --serve 47800
;;     goal -e "(engine-load \"engine/ea_goal/examples/duel.lisp\")"
;;
;; The fighter stands in its stance, waits for one breath, makes its next move, and returns to the stance.
;; While it runs, change a move and load the file again, or send one new definition:
;;     goal -e "(goal.eval :code (str '(defaction duel_cut (:class \"heavy\") (archetype \"slash\"))))"
;; and the fighter uses it from its next turn. Stop it with:
;;     goal -e "(goal.eval :code \"(duel-stop)\")"
;;
;; It writes five clip files named duel_* into assets/anims (play saves what it shows).

;; Where the fighter stands. On maps/platform this is on the floor a few steps in front of where the player
;; starts, facing the player. For another map, put a place on its floor here.
(define duel-pos [23.0 2.0 31.5])

;; A style of its own, laid over souls: the fighter stays on its spot, so every move ends where it began.
(defstyle "duel" {:from "souls" :classes {:medium {:stride 0} :heavy {:stride 0} :colossal {:stride 0}}})

(defaction duel_cut  "a level cut" (:style "duel" :class "medium") (archetype "slash"))
(defaction duel_stab "a quick stab" (:style "duel" :class "light") (archetype "thrust"))
(defaction duel_slam "a heavy cut from above, two hands" (:style "duel" :class "heavy" :grip 2) (archetype "overhead"))
(defmirror duel_cut_left duel_cut)

(defclip duel_idle "the stance between the moves; its one event a cycle tells the fighter that time has passed"
  (:loop #t :length 48 :units "leg" :balance "dynamic")
  (beat 0 :pose "idle" (ready-pose))
  (after 24 "drift" :ease "sine" :events ["breath"] (weight "main" 0.03) (sink 0.09) (torso -24))
  (layer breathe :amount 0.6))

;; play saves a clip before it shows it; saved once here, the fighter plays the files by name afterwards
(dolist (c [duel_idle duel_cut duel_stab duel_slam duel_cut_left])
  (save c :overwrite #t))

(define duel-moves ["duel_cut" "duel_stab" "duel_slam" "duel_cut_left"])
(define duel-turn 0)

(defun duel-heard? (name)
  ;; has the engine fired this clip event since the last look?
  (if (find (lambda (e) (= (get e :event) name)) (events)) #t #f))

(defstate duel-wait (fighter)
  :enter (behavior () (play "duel_idle" :name "duelist" :pos duel-pos :blend 8))
  :code (behavior ()
          (until (duel-heard? "breath") (suspend))
          (go duel-act)))

(defstate duel-act (fighter)
  :enter (behavior ()
           (play (nth duel-moves (mod duel-turn (length duel-moves))) :name "duelist" :pos duel-pos :blend 6)
           (set! duel-turn (+ duel-turn 1)))
  :code (behavior ()
          (until (duel-heard? "cancel_ok") (suspend))
          (go duel-wait)))

(defun duel-stop ()
  "ends the fighter's process and takes the character out of the window"
  (when (process-alive? duelist) (deactivate duelist))
  (stop "duelist"))

;; loading the file again starts afresh
(try
  (when (process-alive? duelist) (deactivate duelist))
  (catch e nil))
(define duelist (process-spawn duel-wait))
{:fighter "duelist" :moves duel-moves :stop "(duel-stop)"}
