;; three_attacks.lisp: three attacks that are BUILT while the engine runs, from what the engine reports.
;;
;;     worldplanner --world maps/platform --serve 47800
;;     goal -e "(engine-load \"engine/ea_goal/examples/three_attacks.lisp\")"
;;
;; A fighter stands in front of the player's character and goes through three attacks, again and again:
;;   1. a light jab: the fist goes to the height of the target's chin, the next time to its chest;
;;      the feet stay planted
;;   2. a heavy overhead smash: the body coils back, pauses, drops into the hit, the shock runs up the
;;      arms, and the fighter stands spent before it recovers
;;   3. a lunge: the target is moved, the gap to it is read, and the leap is sized to land in range;
;;      the feet are placed in the world, so they do not slide
;; The jab and the lunge are built anew every time they are used, from numbers the engine gives: the
;; rig's shoulder height, arm length and leg length, (rig), and the place of the target, (player.state).
;;
;; What it is doing:  goal -e "(goal.eval :code \"(show-status)\")"
;; Stop it:           goal -e "(goal.eval :code \"(show-stop)\")"
;; It writes clip files named show_* into assets/anims (play saves what it shows).

(define show-pos [21.5 2.0 32.0])     ; where the fighter stands on maps/platform; a played figure faces +Z, toward the player's start
(define show-gaps [1.5 2.1 1.8])      ; the gaps the target is moved to before each lunge, in metres
(define show-near {:jab-chin 0.8 :jab-chest 0.8 :smash 1.35})   ; where the target stands for the other attacks
(define show-round ["jab-chin" "jab-chest" "smash" "lunge" "jab-chin" "lunge" "smash" "lunge"])
(define show-turn 0)
(define show-lunges 0)
(define show-said "starting")

;; the fighter's body, as the engine measures it
(define show-body (rig))
(define show-leg (get show-body :leg_m 0.93))
(define show-arm (get (get show-body :limb_len_m {}) "hand.R" 0.6))
(define show-shoulder (nth (get (get (get show-body :roles {}) "upperarm.R" {}) :rest [0 1.4 0]) 1))

(defun show-target ()
  ;; where the target is: the player's character, as the engine reports it now
  (get (player.state) :pos))

(defun show-gap ()
  ;; metres between the fighter and its target, along the line the fighter faces
  (- (nth (show-target) 2) (nth show-pos 2)))

;; ---- 1. the light jab: aimed at a height ---------------------------------------------------------------
(defun show-jab (height)
  ;; height: metres above the fighter's floor that the fist goes to. The direction and the reach of the arm
  ;; are worked out from the rig's shoulder height and arm length. Light class: no step, a short recovery
  (let* ((fwd 0.6)
         (dy (- height show-shoulder))
         (reach (min 0.98 (/ (sqrt (+ (* fwd fwd) (* dy dy))) show-arm)))
         (aim [0.1 (/ dy fwd) 1]))
    (action* "show_jab" {:class "light"}
      (lambda ()
        (phase ready)
        (phase windup auto (hands [-0.35 -0.45 0.25] 0.45) (torso -23) (weight "back") (sink 0.04))
        (phase strike auto (hands aim reach) (torso 18 :bend 6) (weight "front" 0.08) (sink 0.06))
        (phase follow auto (hands aim (* 0.9 reach)) (torso 20 :bend 8) (weight "center"))
        (phase recover auto)))))

;; ---- 2. the heavy overhead smash --------------------------------------------------------------------------
(defaction show_smash "a heavy overhead smash with two hands: a coil, a pause, the hit, the shock, a spent stance"
  (:class "heavy" :grip 2)
  (phase ready)
  (phase windup 24 (hands [0.35 0.7 0.6] 0.5 :grip [0.08 -0.2 -0.16])       ; the coil: the spine arches back, the
    (torso -15 :bend -12) (weight "back" 0.09) (sink 0.05) (stride 0.24))  ; weight goes to the rear foot, a step in
  (phase hold 9)                                                           ; the pause that makes it hard to time
  (phase strike 5 (hands [0.35 -0.15 0.9] 0.85 :grip [0.16 -0.12 -0.16])   ; the whole body drops into the hit
    (torso 13 :bend 26) (weight "front" 0.12) (sink 0.18))
  (phase follow 10 :off_balance #t (hands [0.35 -0.6 0.7] 0.8 :grip [0.16 0 -0.16])
    (torso 15 :bend 34) (sink 0.22) (weight "front" 0.13))                 ; the swing drags the body forward
  (phase shock 3 :ease "linear" (hands [0.35 -0.55 0.7] 0.78 :grip [0.16 0 -0.16]) (torso 15 :bend 31) (sink 0.21) (weight "front" 0.12))
  (phase shock 3 :ease "linear" (hands [0.35 -0.61 0.7] 0.8 :grip [0.16 0 -0.16]) (torso 15 :bend 34) (sink 0.22) (weight "front" 0.12))
  (phase shock 3 :ease "linear" (hands [0.35 -0.58 0.7] 0.79 :grip [0.16 0 -0.16]) (torso 15 :bend 33) (sink 0.22) (weight "front" 0.11))
  (phase spent 20 :ease "sine" (hands [0.35 -0.5 0.72] 0.72 :grip [0.16 0 -0.16])   ; bent over, getting its breath
    (torso 8 :bend 24) (sink 0.15) (weight "center"))
  (phase recover 30))

;; ---- 3. the lunge: sized to the gap --------------------------------------------------------------------
(defun show-lunge (gap)
  ;; gap: metres to the target. The arm and the lean cover about 0.95 m; the leap covers the rest, in leg
  ;; lengths, so the same code fits a short and a tall fighter. The fighter hops back out afterwards, so the
  ;; action ends where it began and can be followed by any other
  (let ((leap (max 0.3 (min 1.3 (/ (- gap 0.95) show-leg)))))
    (action* "show_lunge" {:class "medium"}
      (lambda ()
        (phase ready)
        (phase windup auto (hands [-0.9 0.35 0.1] 0.8) (torso -34) (weight "back") (sink 0.13))   ; crouch and coil
        (phase leap 12 :ease "linear" :off_balance #t (stride leap :feet "both")                  ; both feet leave the floor
          (hands [-0.8 0.3 0.25] 0.8) (torso -24 :bend 6) (sink 0.05) (weight "center"))
        (phase strike auto (hands [0.3 0.05 0.95] 0.95) (torso 27 :bend 10) (weight "front" 0.09) (sink 0.13))
        (phase follow auto (hands [0.7 -0.3 0.6] 0.85) (torso 34 :bend 14) (weight "center"))
        (phase back 13 :ease "linear" :off_balance #t (stride (- 0 leap) :feet "both")           ; and hops back out
          (hands [0.3 -0.35 0.7] 0.7) (torso 0 :bend 6) (sink 0.06) (weight "center"))
        (phase recover auto)))
    leap))

;; ---- the stance between the attacks -----------------------------------------------------------------------
(defclip show_idle "the stance between the attacks; its one event a cycle says that a breath has passed"
  (:loop #t :length 40 :units "leg" :balance "dynamic")
  (beat 0 :pose "idle" (ready-pose))
  (after 20 "drift" :ease "sine" :events ["breath"] (weight "main" 0.03) (sink 0.09) (torso -24))
  (layer breathe :amount 0.6))

;; built once here, so that every name exists and the first check can be asked for
(show-jab 1.5)
(show-lunge 2.5)
(dolist (c [show_idle show_smash])
  (save c :overwrite #t))

;; ---- the fighter: a process with two states ---------------------------------------------------------------
(defun show-heard? (name)
  (if (find (lambda (e) (= (get e :event) name)) (events)) #t #f))

(defun show-next ()
  (nth show-round (mod show-turn (length show-round))))

(defun show-do (what)
  ;; builds what the moment needs, and plays it
  (let* ((tp (show-target))
         (up (- (nth tp 1) (nth show-pos 1))))     ; how much higher the target stands than the fighter
    (cond ((= what "jab-chin")
           (show-jab (+ up 1.45))
           (set! show-said (format #f "light jab at the target's chin: fist to ~S m above the floor" (+ up 1.45)))
           (play show_jab :name "fighter" :pos show-pos :blend 5 :overwrite #t))
          ((= what "jab-chest")
           (show-jab (+ up 1.15))
           (set! show-said (format #f "light jab at the target's chest: fist to ~S m above the floor" (+ up 1.15)))
           (play show_jab :name "fighter" :pos show-pos :blend 5 :overwrite #t))
          ((= what "smash")
           (set! show-said "heavy overhead smash: coil, pause, hit, shock, spent")
           (play "show_smash" :name "fighter" :pos show-pos :blend 6))
          (else
           (let* ((gap (show-gap))
                  (leap (show-lunge gap)))
             (set! show-said (format #f "lunge: the target is ~S m away, so the leap is ~S leg lengths" gap leap))
             (play show_lunge :name "fighter" :pos show-pos :blend 6 :overwrite #t))))))

(defstate show-wait (fighter)
  :enter (behavior ()
           (play "show_idle" :name "fighter" :pos show-pos :blend 8)
           ;; the target moves before every attack: into jab range, into smash range, or to a new gap that
           ;; the lunge has to read
           (let* ((what (show-next))
                  (tp (show-target))
                  (gap (if (= what "lunge")
                           (nth show-gaps (mod show-lunges (length show-gaps)))
                           (get show-near what 1.0))))
             (when (= what "lunge")
               (set! show-lunges (+ show-lunges 1)))
             (player.teleport :pos [(nth show-pos 0) (nth tp 1) (+ (nth show-pos 2) gap)])))
  :code (behavior ()
          (until (show-heard? "breath") (suspend))
          (go show-act)))

(defstate show-act (fighter)
  :enter (behavior ()
           (let ((what (show-next)))
             (set! show-turn (+ show-turn 1))
             (show-do what)))
  :code (behavior ()
          (until (show-heard? "cancel_ok") (suspend))
          (go show-wait)))

(defun show-status ()
  "what the fighter of three_attacks.lisp is doing"
  {:turn show-turn :doing show-said :gap_m (show-gap)})

(defun show-stop ()
  "ends the fighter's process and takes the character out of the window"
  (when (process-alive? showman) (deactivate showman))
  (stop "fighter"))

;; loading the file again starts afresh
(try
  (when (process-alive? showman) (deactivate showman))
  (catch e nil))
(define showman (process-spawn show-wait))
{:fighter "fighter" :round show-round :status "(show-status)" :stop "(show-stop)"}
