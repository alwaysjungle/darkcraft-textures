;; kata_show.lisp: the two KATA figures act a scene that is BUILT inside the running engine, from its numbers.
;;
;;     worldplanner --world maps/platform --serve 47800
;;     goal -e "(engine-load \"engine/ea_goal/examples/kata_show.lisp\")"
;;
;; A fighter (kata_m) goes through three attacks, again and again:
;;   1. a light jab: the fist goes to the height of his partner's chin, the next time to her chest
;;   2. a heavy overhead smash: a coil, a pause, the hit, the shock up the arms, a spent stance
;;   3. a lunge: sized to the gap between the two, read when it starts
;; His face shows the effort: narrowed eyes in the wind-up, a shout in the strike, heavy lids when he is spent.
;; His partner (kata_f) stands facing him and acts with her face alone: wary when he winds up, a flinch when the
;; blow comes, relief after it. That is the practice these figures are for: small moves of brows, lids, eyes and
;; mouth, timed in frames.
;;
;; The jabs and the lunge are built when this file loads, from what the engine reports: the fighter's shoulder
;; height, arm and leg length, his partner's chin and chest height, the gap between them. Change one of those
;; (say (set! ks-gap 2.2) and move her) and call (ks-build): the clips are written again and the playing figures
;; take them over at once. Building an action takes more steps than one frame of a process may use, so the
;; scene's process only plays what is built.
;;
;; What it is doing:  goal -e "(goal.eval :code \"(ks-status)\")"
;; Stop it:           goal -e "(goal.eval :code \"(ks-stop)\")"
;; It writes clip files named ks_* and kp_* into assets/anims (play saves what it shows), and it sets *rig* to
;; kata_m inside the engine's Lisp until the engine quits.

(set! *rig* "kata_m")

(define ks-gap 1.75)                               ; metres between the two
(define ks-his [21.5 2.0 32.5])                    ; where the fighter stands on maps/platform; a played figure faces +Z
(define ks-hers [21.5 2.0 (+ 32.5 ks-gap)])        ; his partner; her clips turn her round to face him
(define ks-round ["jab-chin" "smash" "lunge" "jab-chest" "lunge" "smash"])
(define ks-turn 0)
(define ks-said "starting")

;; the engine's own hero starts where this scene plays: it steps well aside
(player.teleport :pos [(- (nth ks-his 0) 9.0) 2.1 (- (nth ks-his 2) 6.0)])

;; the two bodies, as the engine measures them
(define ks-body (rig "kata_m"))
(define ks-leg (get ks-body :leg_m 0.94))
(define ks-arm (get (get ks-body :limb_len_m {}) "hand.R" 0.56))
(define ks-shoulder (nth (get (get (get ks-body :roles {}) "upperarm.R" {}) :rest [0 1.44 0]) 1))
(define ks-her (rig "kata_f"))
(define ks-her-chin (- (nth (get (get (get ks-her :roles {}) "head" {}) :rest [0 1.54 0]) 1) 0.07))
(define ks-her-chest (- (nth (get (get (get ks-her :roles {}) "head" {}) :rest [0 1.54 0]) 1) 0.31))
(define ks-her-leg (get ks-her :leg_m 0.88))
;; where the other one's face is, seen from each of them: straight ahead, in the looker's own leg lengths
(define ks-look [0 (/ ks-her-chin ks-leg) (/ ks-gap ks-leg)])
(define kp-look [0 (/ 1.62 ks-her-leg) (/ ks-gap ks-her-leg)])

;; ---- 1. the light jab: aimed at a height -----------------------------------------------------------------
(defun ks-jab (name height)
  ;; height: metres above the floor that the fist goes to. The direction and the reach of the arm are worked out
  ;; from the fighter's shoulder height and arm length
  (let* ((fwd 0.6)
         (dy (- height ks-shoulder))
         (reach (min 0.98 (/ (sqrt (+ (* fwd fwd) (* dy dy))) ks-arm)))
         (aim [0.1 (/ dy fwd) 1]))
    (action* name {:class "light"}
      (lambda ()
        (phase ready)
        (phase windup auto (hands [-0.35 -0.45 0.25] 0.45) (torso -23) (weight "back") (sink 0.04)
          (face "focus" 1) (fingers "both" "fist"))
        (phase strike auto (hands aim reach) (torso 18 :bend 6) (weight "front" 0.08) (sink 0.06)
          (face "angry" 0.7 :open 0.3))
        (phase follow auto (hands aim (* 0.9 reach)) (torso 20 :bend 8) (weight "center") (face "focus" 0.8))
        (phase recover auto (face "focus" 0.4))))))

;; ---- 2. the heavy overhead smash --------------------------------------------------------------------------
(defaction ks_smash "a heavy overhead smash with both hands: a coil, a pause, the hit, the shock, a spent stance"
  (:class "heavy")
  ;; each hand is placed from its own shoulder, toward the body's middle, so the two meet on the handle whatever
  ;; the width of the shoulders
  (phase ready)
  (phase windup 24 (hands [0.55 0.75 0.6] 0.55) (offhand [-0.55 0.75 0.6] 0.55)
    (torso -15 :bend -12) (weight "back" 0.09) (sink 0.05) (stride 0.24)
    (face "angry" 0.6 :lids -0.2) (fingers "both" "grip"))
  (phase hold 9 (face "angry" 1 :lids -0.3))                               ; the pause that makes it hard to time
  (phase strike 5 :off_balance #t (hands [0.3 -0.15 0.9] 0.85) (offhand [-0.3 -0.15 0.9] 0.85)
    (torso 13 :bend 26) (weight "front" 0.12) (sink 0.18)
    (face "angry" 0.8 :open 0.9 :wide 0.4))                                ; the shout
  (phase follow 10 :off_balance #t (hands [0.33 -0.6 0.7] 0.8) (offhand [-0.33 -0.6 0.7] 0.8)
    (torso 15 :bend 34) (sink 0.22) (weight "front" 0.13) (face "pain" 0.6 :open 0.5))
  (phase shock 3 :ease "linear" :off_balance #t (hands [0.33 -0.55 0.7] 0.78) (offhand [-0.33 -0.55 0.7] 0.78) (torso 15 :bend 31) (sink 0.21) (weight "front" 0.12))
  (phase shock 3 :ease "linear" :off_balance #t (hands [0.33 -0.61 0.7] 0.8) (offhand [-0.33 -0.61 0.7] 0.8) (torso 15 :bend 34) (sink 0.22) (weight "front" 0.12))
  (phase shock 3 :ease "linear" :off_balance #t (hands [0.33 -0.58 0.7] 0.79) (offhand [-0.33 -0.58 0.7] 0.79) (torso 15 :bend 33) (sink 0.22) (weight "front" 0.11))
  (phase spent 20 :ease "sine" :off_balance #t (hands [0.38 -0.5 0.72] 0.72) (offhand [-0.38 -0.5 0.72] 0.72)
    (torso 8 :bend 24) (sink 0.15) (weight "center") (face "sleepy" 0.9 :open 0.35))   ; bent over, getting his breath
  (phase recover 30 (face "focus" 0.4)))

;; ---- 3. the lunge: sized to the gap ------------------------------------------------------------------------
(defun ks-lunge (gap)
  ;; gap: metres to the partner. The arm and the lean cover about 0.95 m; the leap covers the rest, in leg
  ;; lengths, so the same code fits a short and a tall fighter. He hops back out afterwards
  (let ((leap (max 0.3 (min 1.3 (/ (- gap 0.95) ks-leg)))))
    (action* "ks_lunge" {:class "medium"}
      (lambda ()
        (phase ready)
        (phase windup auto (hands [-0.9 0.35 0.1] 0.8) (torso -34) (weight "back") (sink 0.13)
          (face "focus" 1 :lids -0.2) (fingers "both" "fist"))
        (phase leap 12 :ease "linear" :off_balance #t (stride leap :feet "both")
          (hands [-0.8 0.3 0.25] 0.8) (torso -24 :bend 6) (sink 0.05) (weight "center") (face "angry" 0.6 :open 0.4))
        (phase strike auto (hands [0.3 0.05 0.95] 0.95) (torso 27 :bend 10) (weight "front" 0.09) (sink 0.13)
          (face "angry" 0.9 :open 0.7))
        (phase follow auto (hands [0.7 -0.3 0.6] 0.85) (torso 34 :bend 14) (weight "center") (face "focus" 0.8))
        (phase back 13 :ease "linear" :off_balance #t (stride (- 0 leap) :feet "both")
          (hands [0.3 -0.35 0.7] 0.7) (torso 0 :bend 6) (sink 0.06) (weight "center") (face "focus" 0.6))
        (phase recover auto (face "focus" 0.4))))
    leap))

;; ---- the fighter between his attacks ------------------------------------------------------------------------
(defclip ks_idle "the fighter's stance between attacks: a slow drift, one blink, and an event that says a breath has passed"
  (:loop #t :length 44 :units "leg" :balance "dynamic")
  (beat 0 "idle" (ready-pose) (face "focus" 0.4) (gaze 0 0) (fingers "both" "fist"))
  (after 12 "pre" (lids 0))
  (after 2 "shut" (lids -1))
  (after 3 "open" (lids 0))
  (after 5 "drift" :ease "sine" :events ["breath"] (weight "main" 0.03) (sink 0.09) (torso -24))
  (layer breathe :amount 0.6)
  (layer look_at :target ks-look :space "body" :weight 0.5))

;; ---- the partner: she stands her ground, and her face and her body answer him ---------------------------------
;; Every clip of hers turns her round (the root's twist) so that she faces him and keeps her feet planted. She is
;; never still: the weight goes from foot to foot, the breath moves the chest and the shoulders, the head and the
;; eyes stay on him, the hands come up when the blow comes.
(defclip kp_idle "the partner at ease: a soft face, slow weight from foot to foot, a blink"
  (:rig "kata_f" :loop #t :length 72 :units "leg" :balance "dynamic")
  (beat 0 "ease" (planted foot.L foot.R) (target "root" :twist 180) (face :smile 0.15) (gaze 0 0) (fingers "both" "relax")
    (weight "off" 0.02) (sink 0.01) (torso -3))
  (after 22 "sway" :ease "sine" (planted foot.L foot.R) (weight "main" 0.035) (sink 0.025) (torso 5 :lean 2))
  (after 10 "pre" (planted foot.L foot.R) (lids 0))
  (after 2 "shut" (planted foot.L foot.R) (lids -1))
  (after 3 "open" (planted foot.L foot.R) (lids 0))
  (layer breathe :amount 0.8)
  (layer look_at :target kp-look :space "body" :weight 0.5))

(defclip kp_wary "the partner sees the wind-up: the eyes widen, then the brows draw in, the weight goes back, the hands half rise"
  (:rig "kata_f" :length 30 :units "leg" :balance "dynamic")
  (beat 0 "see" (planted foot.L foot.R) (target "root" :twist 180) (face :smile 0.15) (gaze 0 0) (weight "off" 0.02) (sink 0.01))
  (after 4 "widen" :ease "out" (planted foot.L foot.R) (face :lids 0.6 :brows 0.5) (gaze 0 0.15))
  (after 7 "wary" (planted foot.L foot.R) (face "focus" 0.7 :brow-in -0.5 :lids -0.25 :smile -0.2) (gaze 0 0.1)
    (weight "back" 0.05) (sink 0.04) (torso -8 :bend -5)
    (hands [-0.2 -0.7 0.55] 0.7) (offhand [0.25 -0.6 0.6] 0.65) (fingers "both" "claw"))
  (after 19 "hold" (planted foot.L foot.R) (face "focus" 0.8 :brow-in -0.5 :lids -0.3 :smile -0.25) (weight "back" 0.06) (sink 0.045))
  (layer breathe :amount 0.8)
  (layer look_at :target kp-look :space "body" :weight 0.6))

(defclip kp_flinch "the blow comes: the eyes shut, the head turns away, the hands fly up, the body gives; then she looks again"
  (:rig "kata_f" :length 36 :units "leg" :balance "dynamic")
  (beat 0 "tense" (planted foot.L foot.R) (target "root" :twist 180) (face "focus" 0.8 :brow-in -0.5 :lids -0.3 :smile -0.25) (gaze 0 0.1)
    (weight "back" 0.06) (sink 0.045) (torso -8 :bend -5)
    (hands [-0.2 -0.7 0.55] 0.7) (offhand [0.25 -0.6 0.6] 0.65) (fingers "both" "claw"))
  (after 3 "flinch" :ease "out" (planted foot.L foot.R) (face "afraid" 1 :lids -0.9 :squint 0.8 :open 0.25) (gaze 0.6 -0.3)
    (target "head" :twist 24 :bend -8 :lean 6) (torso 14 :bend -12) (sink 0.07) (weight "back" 0.08)
    (hands [-0.3 0.15 0.75] 0.5) (offhand [0.35 0.25 0.7] 0.5) (fingers "both" "open"))
  (after 8 "hold" (planted foot.L foot.R) (face "afraid" 0.9 :lids -0.8 :squint 0.7 :open 0.2) (sink 0.075))
  (after 7 "peek" (planted foot.L foot.R) (face "afraid" 0.6 :lids 0.4 :open 0.1) (gaze 0 0) (target "head" :twist 8 :bend -2 :lean 2)
    (hands [-0.25 -0.25 0.7] 0.6) (offhand [0.3 -0.2 0.7] 0.6) (torso 6 :bend -7))
  (after 18 "there" (planted foot.L foot.R) (face :brows 0.3 :lids 0.2) (gaze 0 0) (target "head" :twist 0 :bend 0 :lean 0)
    (torso 2 :bend -3) (sink 0.03) (hands [-0.2 -0.7 0.55] 0.7) (offhand [0.25 -0.6 0.6] 0.65) (fingers "both" "relax"))
  (layer breathe :amount 0.8))

(defclip kp_relief "it is over: the breath goes out, the hands sink, the face lets go, a small smile"
  (:rig "kata_f" :length 52 :units "leg" :balance "dynamic")
  (beat 0 "after" (planted foot.L foot.R) (target "root" :twist 180) (face :brows 0.3 :lids 0.2) (gaze 0 0) (torso 2 :bend -3) (sink 0.03)
    (weight "back" 0.05) (hands [-0.2 -0.7 0.55] 0.7) (offhand [0.25 -0.6 0.6] 0.65))
  (after 10 "out" :ease "sine" (planted foot.L foot.R) (face :lids -0.45 :open 0.3 :brows -0.2) (gaze 0 -0.4) (torso 0 :bend 6) (sink 0.045)
    (weight "center") (hands [-0.05 -1 0.12] 0.93) (offhand [0.05 -1 0.12] 0.93) (fingers "both" "relax"))
  (after 14 "smile" (planted foot.L foot.R) (face "smile" 0.6 :lids -0.15) (gaze 0 0) (torso -2 :bend 0) (sink 0.015) (weight "off" 0.02))
  (after 26 "ease" (planted foot.L foot.R) (face :smile 0.15) (gaze 0 0) (sink 0.01) (torso -3))
  (layer breathe :amount 0.9)
  (layer look_at :target kp-look :space "body" :weight 0.5))

;; ---- building what depends on the two bodies and on the gap -------------------------------------------------
(define ks-leap 0)
(defun ks-build ()
  "builds the scene's jabs and its lunge again from the numbers as they are now, and writes their clip files"
  (ks-jab "ks_jab_chin" ks-her-chin)
  (ks-jab "ks_jab_chest" ks-her-chest)
  (set! ks-leap (ks-lunge ks-gap))
  (dolist (c [ks_jab_chin ks_jab_chest ks_lunge])
    (save c :overwrite #t))
  {:chin_m ks-her-chin :chest_m ks-her-chest :gap_m ks-gap :leap_legs ks-leap})

(ks-build)
(dolist (c [ks_idle ks_smash kp_idle kp_wary kp_flinch kp_relief])
  (save c :overwrite #t))

;; ---- the scene: one process with two states drives both figures ---------------------------------------------
(defun ks-heard? (name)
  (if (find (lambda (e) (= (get e :event) name)) (events)) #t #f))

(defun ks-next ()
  (nth ks-round (mod ks-turn (length ks-round))))

(defun ks-do (what)
  ;; plays what the moment needs
  (cond ((= what "jab-chin")
         (set! ks-said (format #f "light jab at her chin: fist to ~S m above the floor" ks-her-chin))
         (play "ks_jab_chin" :name "fighter" :pos ks-his :blend 5))
        ((= what "jab-chest")
         (set! ks-said (format #f "light jab at her chest: fist to ~S m above the floor" ks-her-chest))
         (play "ks_jab_chest" :name "fighter" :pos ks-his :blend 5))
        ((= what "smash")
         (set! ks-said "heavy overhead smash: coil, pause, hit, shock, spent")
         (play "ks_smash" :name "fighter" :pos ks-his :blend 6))
        (else
         (set! ks-said (format #f "lunge: she is ~S m away, so the leap is ~S leg lengths" ks-gap ks-leap))
         (play "ks_lunge" :name "fighter" :pos ks-his :blend 6))))

;; ---- live joint-mods: each keeps the other's face in view, whatever clip is playing ---------------------
;; The looks inside the clips are baked toward a fixed point. A joint-mod turns a head toward the other's head
;; as it moves, on top of the clip, and the engine's lessons hold it inside the neck's range.
(define ks-watching #f)

(defun ks-watch ()
  (joint-mod "fighter" "watch" :role "head" :mode "look-at" :target {:name "partner" :role "head"} :weight 0.6 :max 45 :blend 0.8)
  (joint-mod "partner" "watch" :role "head" :mode "look-at" :target {:name "fighter" :role "head"} :weight 0.6 :max 45 :blend 0.8)
  (set! ks-watching #t))

(defstate ks-wait (scene)
  :enter (behavior ()
           (play "ks_idle" :name "fighter" :pos ks-his :blend 8)
           (unless ks-watching (ks-watch)))
  :code (behavior ()
          (until (ks-heard? "breath") (suspend))
          (play "kp_idle" :name "partner" :pos ks-hers :blend 10)
          (until (ks-heard? "breath") (suspend))
          (go ks-act)))

(defstate ks-act (scene)
  :enter (behavior ()
           (let ((what (ks-next)))
             (set! ks-turn (+ ks-turn 1))
             (ks-do what)
             (play "kp_wary" :name "partner" :pos ks-hers :blend 6)))
  :code (behavior ()
          (until (ks-heard? "hit_on") (suspend))
          ;; she turns her face away from the blow: her look lets go, and comes back when it is over
          (joint-mod "partner" "watch" :weight 0.1 :blend 0.15)
          (play "kp_flinch" :name "partner" :pos ks-hers :blend 3)
          (until (ks-heard? "cancel_ok") (suspend))
          (joint-mod "partner" "watch" :weight 0.6 :blend 0.8)
          (play "kp_relief" :name "partner" :pos ks-hers :blend 8)
          (go ks-wait)))

(defun ks-status ()
  "what the scene of kata_show.lisp is doing"
  {:turn ks-turn :doing ks-said :gap_m ks-gap})

(defun ks-stop ()
  "ends the scene's process and takes both figures out of the window"
  (when (process-alive? ks-scene) (deactivate ks-scene))
  (stop "fighter")
  (stop "partner"))

;; loading the file again starts afresh
(try
  (when (process-alive? ks-scene) (deactivate ks-scene))
  (catch e nil))
(play "kp_idle" :name "partner" :pos ks-hers)
(define ks-scene (process-spawn ks-wait))
{:fighter "fighter" :partner "partner" :round ks-round :status "(ks-status)" :stop "(ks-stop)"}
