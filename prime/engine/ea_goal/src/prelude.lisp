;; prelude.lisp: the animation vocabulary, written in the Lisp itself so it can be read and extended.
;; GOAL.md Part 3 is the contract. Loaded after core.lisp into every interpreter made by Interp::new().
;;
;; Two families of words:
;;   defclip ... beat after target planted free pin layer mark   -> a beats clip for the Animation Kit (anim.*)
;;   defmove ... weapon windup hold strike follow recover stance -> a move spec for the physics animator (animator.*)
;; and the live words that send them to the engine and bring back numbers and a picture path:
;;   check sheet save play stop events pose watch solve describe rig roles
;;
;; Rules every word here follows:
;;   - It checks what it is given (names, kinds, ranges) and fails with the fix in the hint. The engine itself
;;     silently ignores most mistakes (a misspelt key, a role the rig lacks, 22.0 where it wants 22).
;;   - It emits exactly the keys the author wrote: no defaults filled in, never a null.
;;   - An option name may be written with - or _ (:root-motion is :root_motion); nil means "leave it out".
;;   - A word that writes a file says so in what it returns.
;; Names starting with % are the vocabulary's own working parts.

;; ---- settings you may change -------------------------------------------------------------------

(define *rig* "The rig used when a word is not told one. (set! *rig* \"hero\") for another project." "mannequin")
(define *strict* "When #t (the default) an option the engine would silently ignore is an error." #t)
(define *live* "The clips being played, clip name -> player name. Redefining one of them saves it again, so the engine shows the change." {})
(define *saved* "The clip files this session has written. save replaces these without asking." [])
(define *clip-notes* "What the definition of each clip warned about, clip name -> notes. Every report of that clip (check, sheet, watch, save, play) shows them again, in this run and, through the session, in later ones. A new definition of the clip replaces them." {})
(define *style* "The style defaction builds in: one of (styles). \"souls\" is weighty and committed: a windup long enough to read, a hit that lands fast, a recovery that costs. (defstyle ...) makes another." "souls")
(define *styles* "The styles made with defstyle, name -> data. The session keeps them." {})
(define *swap-first*"When #t (the default) play works round an engine fault that leaves the first character standing still: it swaps a character the engine has just spawned for a fresh one, about a second later. An engine that has the fault fixed says so in its reply (:rebind), and play does not swap there. Set it to #f to never swap." #t)

;; ---- working state -----------------------------------------------------------------------------

(define %clip nil)    ; the clip being defined
(define %beat nil)    ; the beat being defined
(define %sink nil)    ; where target words write: {:who :rig :targets :in-clip}
(define %move nil)    ; the move being defined
(define %rigs {})     ; rig name -> what rig.describe said
(define %notes [])    ; remarks about the definition being built
(define %no-engine #f) ; #t from the moment a rig question finds no engine, until the next definition starts
(define %wanted {})   ; player name -> the anim.play params that player is to show now
(define %swaps {})    ; player name -> the token of the swap that is waiting for it
(define %swap-count 0) ; the last swap token given out
(define %building nil) ; what is being built right now ("defclip my_wave"); (suspend) is refused meanwhile
(define %act nil)      ; the action being defined: its style, class, grip, hand, and how far its phases have come
(define %body nil)     ; inside a beat: role -> the values the body words gave it so far; nil outside a beat

(defun %on-limit ()
  ;; The host calls this after a step-limit error. Such an error runs no finally, so the definition that was
  ;; being built would stay open, and a stray (target ...) typed next would be written into it without a word.
  (set! %clip nil)
  (set! %beat nil)
  (set! %sink nil)
  (set! %move nil)
  (set! %notes [])
  (set! %no-engine #f)
  (set! %building nil)
  nil)

;; ---- small parts -------------------------------------------------------------------------------

(defun %fail (message &optional hint)
  (raise {:kind "value" :message message :hint (if hint hint "")}))

(defun %note (text)
  (unless (member? text %notes)
    (set! %notes (append %notes [text])))
  nil)

(defun %short (x)
  ;; a value as it prints (a string keeps its quotes), cut short for a message
  (let ((s (format #f "~A" x)))
    (if (> (string-length s) 70) (str (substring s 0 70) "...") s)))

(defun %key (k)
  ;; an option name as the engine spells it
  (string-replace (name k) "-" "_"))

(defun %opts (&rest kv)
  ;; :key value ... as the user wrote them -> a map with engine-spelt keys, in the order written
  (let ((m {}))
    (while (not (null? kv))
      (let ((k (car kv)))
        (unless (keyword? k)
          (%fail (format #f "expected an option name such as :name here, got ~S" (%short k))
                 "options are written :name value :other value"))
        (when (null? (cdr kv))
          (%fail (format #f "the option ~A has no value" k)))
        (let ((key (%key k)))
          (when (has-key? m key)
            (%fail (format #f "the option :~S is given twice" key)))
          (unless (nil? (cadr kv))
            (set! m (assoc m key (cadr kv))))))
      (set! kv (cddr kv)))
    m))

(defun %norm (who m)
  ;; a map given as data -> the same with engine-spelt keys and without nil values
  (unless (map? m)
    (%fail (format #f "~S needs a map {:key value ...}, got ~S" who (%short m))))
  (let ((out {}))
    (dolist (k (keys m))
      (let ((v (get m k)))
        (unless (nil? v)
          (set! out (assoc out (%key k) v)))))
    out))

(defun %choices (s allowed)
  (let ((d (did-you-mean s allowed)))
    (str d (if (= d "") "" " ") "Choose from: " (string-join allowed ", "))))

(defun %check-keys (who m allowed)
  (dolist (k (keys m))
    (let ((key (name k)))
      (unless (member? key allowed)
        (%fail (format #f "~S: there is no option :~S" who key) (%choices key allowed)))))
  m)

(defun %text (who key v)
  (cond ((string? v) v)
        ((or (symbol? v) (keyword? v)) (name v))
        (else (%fail (format #f "~S: ~S must be a name, got ~S" who key (%short v))))))

(defun %want-one (who key v allowed)
  (let ((s (%text who key v)))
    (unless (member? s allowed)
      (%fail (format #f "~S: ~S ~A is not known" who key s) (%choices s allowed)))
    s))

(defun %called (key)
  ;; how a message names a value: an option is :name; a value known by its place is described in words
  (let ((s (if (string? key) key (name key))))
    (if (string-contains? s " ") s (str ":" s))))

(defun %want-num (who key v)
  (unless (number? v)
    (%fail (format #f "~S: ~S must be a number, got ~S" who (%called key) (%short v))))
  v)

(defun %want-range (who key v lo hi)
  (%want-num who key v)
  (unless (and (>= v lo) (<= v hi))
    (%fail (format #f "~S: ~S must be between ~A and ~A, got ~A" who (%called key) lo hi v)
           "outside this range the engine would quietly use the nearest limit"))
  v)

(defun %want-int (who key v lo hi)
  (unless (and (number? v) (= v (round v)))
    (%fail (format #f "~S: ~S must be a whole number, got ~S" who (%called key) (%short v))
           "the engine reads this as an integer and would quietly use its default for anything else"))
  (let ((n (round v)))
    (unless (and (>= n lo) (<= n hi))
      (%fail (format #f "~S: ~S must be between ~A and ~A, got ~A" who (%called key) lo hi n)))
    n))

(defun %want-bool (who key v)
  (unless (boolean? v)
    (%fail (format #f "~S: ~S must be #t or #f, got ~S" who (%called key) (%short v))))
  v)

(defun %want-vec3 (who key v)
  (unless (and (seq? v) (= (length v) 3) (every? number? v))
    (%fail (format #f "~S: ~S must be three numbers [x y z], got ~S" who (%called key) (%short v))))
  (vec v))

(defun %goal-word? (sym)
  ;; is this name one of the system's own words, which define refuses to replace?
  (%system-word? sym))

(defun %free-name (word sym what)
  ;; define would refuse the name only after the whole clip or move has been built: say it first, with the fix
  (when (%goal-word? sym)
    (%fail (format #f "~S ~S: ~S is a word of GOAL, so it cannot be the name of a ~S" word sym sym what)
           (format #f "pick another name, for example my_~S. The name is the variable and the file name at once: there is no option that gives the file another name" sym)))
  nil)

(defun %safe-name (who nm)
  ;; a name that becomes a file name: letters, digits, _ and - only (the engine's own rule)
  (let ((ok (not (= nm ""))))
    (dolist (c (string-split nm ""))
      (let ((code (string-ref c 0)))
        (unless (or (and (>= code 48) (<= code 57)) (and (>= code 65) (<= code 90))
                    (and (>= code 97) (<= code 122)) (= code 95) (= code 45))
          (set! ok #f))))
    (unless ok
      (%fail (format #f "~S: the name ~A becomes a file name, so it may hold only letters, digits, _ and -" who nm)))
    nm))

;; ---- what the engine knows about a rig -----------------------------------------------------------

(defun %rig-info (rig-name)
  ;; rig.describe, asked once per rig; nil when there is no engine to ask. A missing engine costs the connect
  ;; timeout every time it is asked, so it is asked once per definition: %no-engine remembers the answer
  ;; until the next definition starts.
  (cond ((has-key? %rigs rig-name) (get %rigs rig-name))
        (%no-engine nil)
        (else
         (try
           (let ((info (engine "rig.describe" {:rig rig-name})))
             (set! %rigs (assoc %rigs rig-name info))
             info)
           (catch e
             (if (= (get e :kind) "engine")
                 (%fail (format #f "rig ~A: ~S" rig-name (get e :message)) (get e :hint ""))
                 (begin
                   (set! %no-engine #t)
                   (%note "roles, spaces and sockets were not checked against the rig: no engine is connected")
                   nil)))))))

(defun %rig-roles (info)
  (let ((known (map name (keys (get info :roles {})))))
    (when (and (has-key? (get info :chains {}) "spine") (not (member? "chest" known)))
      (set! known (append known (list "chest"))))
    known))

(defun %role (who rig-name r)
  ;; a role as a string, checked against the rig when the engine can be asked
  (let ((role (%text who "the role" r))
        (info (%rig-info rig-name)))
    (when info
      (let ((known (append (%rig-roles info) (list "root"))))
        (unless (member? role known)
          (%fail (format #f "~S: ~S is not a role of the rig ~S" who role rig-name)
                 (str (%choices role known)
                      ". A role written as a bare word is taken as written; to use a variable call target* instead")))))
    role))

(defun %space (who rig-name v)
  ;; body, world, camera, ahead, rig:<role>, bone:<role>, socket:<name>, target:<mark>
  (let ((sp (%text who "space" v)))
    (cond ((member? sp ["body" "world" "camera" "ahead"]) sp)
          ((or (string-starts-with? sp "rig:") (string-starts-with? sp "bone:"))
           (let ((role (substring sp (+ 1 (string-index sp ":"))))
                 (info (%rig-info rig-name)))
             (when info
               (let ((known (%rig-roles info)))
                 (unless (member? role known)
                   (%fail (format #f "~S: space ~A: ~S is not a role of the rig ~S" who sp role rig-name)
                          (%choices role known)))))
             sp))
          ((string-starts-with? sp "socket:")
           (let ((sock (substring sp 7))
                 (info (%rig-info rig-name)))
             (when info
               (let ((known (vector->list (get info :sockets []))))
                 (unless (member? sock known)
                   (%fail (format #f "~S: space ~A: the rig ~S has no socket ~S" who sp rig-name sock)
                          (%choices sock known)))))
             sp))
          ((or (string-starts-with? sp "target:") (string-starts-with? sp "mark:"))
           (let ((mk (substring sp (+ 1 (string-index sp ":")))))
             (if %clip
                 (set! (-> %clip uses) (append (get %clip :uses) [[mk who]]))
                 (%fail (format #f "~S: space ~A needs a clip with marks; a single pose has none" who sp)))
             sp))
          (else
           (%fail (format #f "~S: ~A is not a space" who sp)
                  "spaces: body, world, camera, ahead, rig:<role>, bone:<role>, socket:<name>, target:<mark>")))))

;; ---- eases, feels, layers ------------------------------------------------------------------------

(define %eases ["linear" "in" "out" "inout" "sine" "snap" "anticipate" "overshoot" "settle" "step"
                "slow_in" "slow_out" "smooth" "float" "fast" "back_in" "back_out" "spring" "cut"])
(define %feels ["natural" "heavy" "snap" "floaty" "bouncy" "stiff" "drunk" "default"])
(define %feel-keys ["preset" "ease" "lead" "lag" "overshoot" "anticipation" "anticip" "arc" "lift" "roll"
                    "spring" "stiffness" "damping" "drift" "flow"])

(defun %ease (who v)
  (let ((s (%text who "ease" v)))
    (when (and (member? s %feels) (not (member? s %eases)))
      (%fail (format #f "~S: ~A is a feel (a whole style of moving), not an ease" who s)
             (str "write :feel " s ", or pick an ease: " (string-join %eases ", "))))
    (%want-one who "ease" s %eases)))

(defun %feel (who v)
  (if (map? v)
      (let ((m (%norm (str who " :feel") v))
            (out {}))
        (%check-keys (str who " :feel") m %feel-keys)
        (dolist (k (keys m))
          (let* ((key (name k)) (x (get m k)))
            (set! out (assoc out key
                             (cond ((= key "preset") (%want-one who "feel preset" x %feels))
                                   ((= key "ease") (%ease who x))
                                   (else (%want-num (str who " :feel") key x)))))))
        out)
      (%want-one who "feel" v %feels)))

(defun %look-target (who rig-name v)
  (if (seq? v) (%want-vec3 who "target" v) (%space who rig-name v)))

(defun %layer-map (who rig-name kind m)
  (let ((k (%key (%text who "layer kind" kind)))
        (out {}))
    (cond ((= k "breathe")
           (%check-keys (str who ", layer breathe") m ["amount" "rate"])
           (dolist (key (keys m))
             (set! out (assoc out (name key) (%want-num (str who ", layer breathe") (name key) (get m key))))))
          ((= k "look_at")
           (%check-keys (str who ", layer look_at") m ["target" "space" "weight"])
           (dolist (key (keys m))
             (let ((kn (name key)) (x (get m key)))
               (set! out (assoc out kn
                                (cond ((= kn "target") (%look-target (str who ", layer look_at") rig-name x))
                                      ((= kn "space") (%space (str who ", layer look_at") rig-name x))
                                      (else (%want-num (str who ", layer look_at") kn x)))))))
           (when (and *strict* (has-key? out :space) (not (vector? (get out :target nil))))
             (%fail (format #f "~S, layer look_at: :space would do nothing here: it counts only when :target is a point [x y z]" who)
                    "leave :space out (a :target such as \"camera\" or \"rig:hand.R\" is a space already), or give :target [x y z]. (set! *strict* #f) turns this check off")))
          (else
           (%fail (format #f "~S: there is no layer kind ~A" who k)
                  "layer kinds: breathe (:amount :rate) and look_at (:target :space :weight)")))
    (merge {:kind k} out)))

;; ---- targets (shared by beats and by pose) -------------------------------------------------------

(define %target-keys ["pos" "dir" "reach" "space" "plant" "rot" "pole" "twist" "bend" "lean" "drop" "offset"
                      "offset_deg" "look" "weight" "ease" "curl" "spread"])

(defun %limb? (role info)
  ;; a limb to the engine: hand.*, foot.* and every contact of the rig. With no engine to ask, only the
  ;; body's own roles are known not to be limbs
  (cond ((or (string-starts-with? role "hand.") (string-starts-with? role "foot.")) #t)
        (info (member? role (get info :contacts [])))
        (else (not (member? role ["pelvis" "chest" "head" "root"])))))

(defun %contact? (role info)
  ;; a contact of the rig stands on the floor; with no engine to ask, the feet by their name
  (if info
      (member? role (get info :contacts []))
      (string-starts-with? role "foot.")))

(defun %fingers? (info)
  (any? (lambda (r) (string-starts-with? r "finger")) (map name (keys (get info :roles {})))))

(defun %target-fits (who rig-name role key)
  ;; the cases where the engine would accept the key and then do nothing with it
  (when *strict*
    (let* ((info (%rig-info rig-name))
           (why
            (cond ((and (member? key ["pos" "dir"]) (member? role ["pelvis" "chest"]))
                   (str "the engine ignores :" key " on the pelvis and chest; move them with :offset, :drop, :bend, :twist, :lean"))
                  ((and (= key "space") (= role "root"))
                   "the engine ignores :space on root: its :pos is used as it is written, in the world")
                  ((and (member? key ["drop" "offset"]) (!= role "pelvis"))
                   (str ":" key " acts on the pelvis only"))
                  ((and (member? key ["bend" "lean"]) (not (member? role ["pelvis" "chest" "head"])))
                   (str ":" key " acts on pelvis, chest and head only; turn another bone with :offset_deg"))
                  ((and (= key "twist") (not (member? role ["pelvis" "chest" "head" "root"])))
                   ":twist acts on pelvis, chest, head and root only; turn another bone with :offset_deg")
                  ((and (member? key ["look" "weight"]) (!= role "head"))
                   (str ":" key " acts on the head only"))
                  ((and (member? key ["curl" "spread"]) (not (string-starts-with? role "hand.")))
                   (str ":" key " acts on hand.L and hand.R only"))
                  ((and (member? key ["curl" "spread"]) info (not (%fingers? info)))
                   (str ":" key " turns the finger roles, and the rig " rig-name " has none"))
                  ((and (= key "rot") info (member? role (get info :contacts [])))
                   (str role " is a contact of the rig (it stands on the floor), and the engine ignores :rot on a contact; :rot turns a hand"))
                  ((and (= key "pole") (not (%limb? role info)))
                   ":pole says where an elbow or knee points, so it acts on limbs only (hand.*, foot.*)")
                  ((and (= key "plant") (not (%limb? role info)) (!= role "pelvis"))
                   "only limbs (hand.*, foot.*) and the pelvis can be planted")
                  (else nil))))
      (when why
        (%fail (format #f "~S: :~S would do nothing here: ~S" who key why)
               "(set! *strict* #f) turns this check off")))))

(defun %target-object (who rig-name role m)
  (%check-keys who m %target-keys)
  (let ((out {}))
    (dolist (k (keys m))
      (let* ((key (name k)) (v (get m k)))
        (%target-fits who rig-name role key)
        (set! out (assoc out key
                         (cond ((member? key ["pos" "dir" "rot" "pole" "offset" "offset_deg"]) (%want-vec3 who key v))
                               ((member? key ["reach" "twist" "bend" "lean" "drop" "weight" "curl" "spread"]) (%want-num who key v))
                               ((= key "plant") (%want-bool who key v))
                               ((= key "space") (%space who rig-name v))
                               ((= key "ease") (%ease who v))
                               ((= key "look")
                                (if (seq? v)
                                    (%want-vec3 who key v)
                                    (let ((s (%text who "look" v)))
                                      (if (member? s ["off" "none"]) s (%space who rig-name s)))))
                               (else v))))))
    (when (empty? out)
      (%fail (format #f "~S: the target is empty" who) "say what the role does: :pos, :dir, :bend ... or \"planted\", \"free\", \"hold\""))
    ;; :reach and :space are read only from the target they are written in, and only next to what they describe
    (when *strict*
      (when (and (has-key? out :reach) (not (has-key? out :dir)))
        (%fail (format #f "~S: :reach would do nothing here: it is the length of a :dir, and this target has no :dir" who)
               (str (if (has-key? out :pos)
                        "a :pos is a point already: leave :reach out, or give :dir [x y z] in place of :pos"
                        "write the direction next to it, :dir [x y z] :reach 0.5: a :reach alone changes nothing")
                    ". (set! *strict* #f) turns this check off")))
      (when (and (has-key? out :space) (not (has-key? out :pos)) (not (has-key? out :dir)) (not (vector? (get out :look nil))))
        (%fail (format #f "~S: :space would do nothing here: it belongs to the :pos, :dir or :look [x y z] written in the same target, and there is none" who)
               "write the position next to it: :space is read only from the target it is written in. (set! *strict* #f) turns this check off")))
    out))

(defun %target-value (who rig-name role args)
  ;; args: what followed the role, already evaluated
  (cond ((null? args)
         (%fail (format #f "~S: say what ~S does" who role)
                "(target role :pos [x y z] :plant #t), (target role :dir [x y z] :reach 0.9 :space \"rig:upperarm.R\"), (planted role), (free role), (pin role)"))
        ((and (null? (cdr args)) (map? (car args)))
         (%target-object who rig-name role (%norm who (car args))))
        ((and (null? (cdr args)) (not (keyword? (car args))))
         (let ((word (%want-one who "target" (car args) ["planted" "plant" "free" "off" "hold" "key"])))
           (when (member? word ["planted" "plant"])
             (%target-fits who rig-name role "plant"))
           word))
        (else (%target-object who rig-name role (apply %opts args)))))

(defun target* (role &rest args)
  "(target* role :key value ...) is target with every argument evaluated: use it when the role is in a variable, (target* (str \"hand.\" side) :dir d :reach 0.9)."
  (unless %sink
    (%fail "target: there is nothing to put a target in"
           "targets go inside a beat of a clip, (defclip name (...) (beat 0 (target hand.R ...))), or inside (pose (...) (target ...))"))
  (let* ((rig-name (get %sink :rig))
         (r (%role (get %sink :who) rig-name role))
         (who (str (get %sink :who) ", " r)))
    (when (has-key? (get %sink :targets) r)
      (%fail (format #f "~S already has a target here" who) "give all of a role's options in one (target ...)"))
    (set! (-> %sink targets) (assoc (get %sink :targets) r (%target-value who rig-name r args)))
    nil))

(defun %role-form (r)
  ;; a role written as a bare word is the role's name; any other form is evaluated
  (if (symbol? r) (list 'quote r) r))

(defmacro target (role &rest args)
  "(target role :key value ...) inside a beat or a pose: what one role does there. The role is written as a bare word (hand.R), a keyword or a string. Options: :pos [x y z] or :dir [x y z] with :reach and :space; :plant #t; :rot :pole (limbs); :bend :twist :lean (pelvis, chest, head); :drop :offset (pelvis); :offset_deg (any bone); :look :weight (head); :ease; :curl :spread (hands). (target role \"planted\"), \"free\" and \"hold\" are the three one-word targets. Values carry from beat to beat; :space and :reach do not."
  `(target* ,(%role-form role) ,@args))

(defun %each-role (word roles text)
  (when (null? roles)
    (error "~S needs at least one role: (~S foot.L foot.R)" word word))
  `(begin ,@(map (lambda (r) `(target* ,(%role-form r) ,text)) roles)))

(defmacro planted (&rest roles)
  "(planted role...) inside a beat: these roles stay locked where they are until this beat (the target \"planted\")."
  (%each-role 'planted roles "planted"))

(defmacro free (&rest roles)
  "(free role...) inside a beat: take these roles' targets away (the target \"free\"). A limb then leaves the pose as well, because a pose is itself a set of targets: the limb goes to the rig's rest position, and one that no later beat places again cuts there. To bring a limb BACK to a pose, use a pose beat: (after 16 \"down\" :pose \"idle\")."
  (%each-role 'free roles "free"))

(defmacro pin (&rest roles)
  "(pin role...) inside a beat: key these roles here with the values they carry, without changing them (the target \"hold\")."
  (%each-role 'pin roles "hold"))

;; ---- defclip: a beats clip for the Animation Kit --------------------------------------------------

(define %clip-keys ["rig" "fps" "loop" "length" "feel" "units" "balance" "secondary" "root_motion" "set" "marks"
                    "about" "layers"])
(define %beat-keys ["name" "pose" "ease" "hold" "events" "off_balance" "balance" "feel" "targets"])

(defun %marks (who v)
  ;; mark names are data and stay as written: front-door is not turned into front_door, since a space names
  ;; the mark as target:front-door
  (unless (map? v)
    (%fail (format #f "~S: :marks needs a map of name to position, {:door [0 1 2]}, got ~S" who (%short v))))
  (let ((out {}))
    (dolist (k (keys v))
      (unless (nil? (get v k))
        (set! out (assoc out (name k) (%want-vec3 (str who " :marks") (str "the mark " (name k)) (get v k))))))
    out))

(defun %set-boxes (who v)
  (unless (seq? v)
    (%fail (format #f "~S: :set must be a list of boxes [{:box [x y z] :size [x y z]}], got ~S" who (%short v))))
  (vec (map (lambda (entry)
              (let ((m (%norm (str who " :set") entry)))
                (%check-keys (str who " :set") m ["box" "size"])
                (unless (and (has-key? m :box) (has-key? m :size))
                  (%fail (format #f "~S: each :set entry needs :box (the centre) and :size" who)))
                {:box (%want-vec3 (str who " :set") "box" (get m :box))
                 :size (%want-vec3 (str who " :set") "size" (get m :size))}))
            v)))

(defun %clip-options (who rig-name m)
  (%check-keys who m %clip-keys)
  (let ((out {}))
    (dolist (k (keys m))
      (let* ((key (name k)) (v (get m k)))
        (set! out (assoc out key
                         (cond ((= key "rig") (%text who "rig" v))
                               ((= key "fps") (%want-range who key v 1 240))
                               ((= key "loop") (%want-bool who key v))
                               ((= key "length") (%want-range who key v 1 100000))
                               ((= key "feel") (%feel who v))
                               ((= key "units") (%want-one who "units" v ["m" "leg"]))
                               ((= key "balance") (%want-one who "balance" v ["static" "dynamic" "off"]))
                               ((= key "secondary")
                                ;; the engine turns the springs off for #f and "off" only; anything else is on
                                (let ((s (if (or (symbol? v) (keyword? v)) (name v) v)))
                                  (if (or (boolean? s) (member? s ["auto" "on" "off"]))
                                      s
                                      (%fail (format #f "~S: :secondary must be #t, #f, \"auto\", \"on\" or \"off\", got ~S" who (%short v))
                                             "#f and \"off\" turn the automatic head and hand springs off; the others leave them on"))))
                               ((= key "root_motion") (%want-vec3 who key v))
                               ((= key "set") (%set-boxes who v))
                               ((= key "marks") (%marks who v))
                               ((= key "layers")
                                (vec (map (lambda (l)
                                            (let ((lm (%norm (str who " :layers") l)))
                                              (unless (has-key? lm :kind)
                                                (%fail (format #f "~S: each layer needs a :kind (breathe or look_at)" who)))
                                              (%layer-map who rig-name (get lm :kind) (dissoc lm :kind))))
                                          v)))
                               (else v))))))
    (when (and *strict* (has-key? out :root_motion) (not (= (get out :loop #f) #t)))
      (%fail (format #f "~S: :root-motion would do nothing here: the engine uses it only in a clip that loops" who)
             "add :loop #t (and :length), or take :root-motion out. (set! *strict* #f) turns this check off"))
    out))

(defun %clip-build (sym about opts body &optional word)
  ;; word: the defining word the messages name; defclip unless another word (defaction) builds the clip
  (let* ((nm (name sym))
         (who (str (if word word "defclip") " " nm))
         (rig-name (if (has-key? opts :rig) (%text who "rig" (get opts :rig)) *rig*)))
    (%safe-name who nm)
    (set! %notes [])
    (set! %no-engine #f)
    (set! %beat nil)
    (set! %sink nil)
    (set! %clip {:name nm :who who :rig rig-name :about about :beats [] :layers [] :marks {} :uses [] :opts {}})
    (let ((value nil)
          (outer %building))
      (set! %building who)
      (try
        (set! (-> %clip opts) (%clip-options who rig-name opts))
        (body)
        (set! value (%clip-finish))
        (finally
          (set! %building outer)
          (set! %clip nil)
          (set! %beat nil)
          (set! %body nil)
          (set! %sink nil)))
      value)))

(defun %beat-label (nm at)
  (if nm (format #f "beat '~S' (t ~A)" nm at) (format #f "beat at t ~A" at)))

(defun %maybe-name (v)
  ;; the form right after the frame may be the beat's name, computed: (after 8 (str "s" i) ...)
  (when (and (string? v) %beat (not (get %beat :name nil)))
    (let ((label (%beat-label v (get %beat :t))))
      (set! %beat (assoc %beat :name v :label label))
      (set! %sink (assoc %sink :who (str (get %clip :who) ", " label)))))
  nil)

(defun %beat-run (word at nm opts body)
  (unless %clip
    (if %move
        (%fail (format #f "~S: ~S is a move, and a beat written with its frame first belongs to a clip" word (get %move :who))
               "inside defmove write (move-beat name frames ...), which also takes its name from a variable; (beat \"strike2\" 5 ...) is read as move-beat only when the name is written out as a string")
        (%fail (format #f "~S: there is no clip being defined" word)
               "beats go inside (defclip name (:rig \"mannequin\") (beat 0 :pose \"idle\") (after 20 ...))")))
  (when %beat
    (%fail (format #f "~S: a beat cannot sit inside ~S" word (get %beat :label))
           "close the earlier beat's bracket first"))
  (let* ((who (get %clip :who))
         (rig-name (get %clip :rig))
         (beats (get %clip :beats))
         (prev (if (empty? beats) nil (last beats)))
         (o (%check-keys (str who ", " word) opts %beat-keys))
         (given (if (has-key? o :name) (%text who "the beat's name" (get o :name)) nil))
         (named (if (nil? nm) nil (%text who "the beat's name" nm))))
    (%want-num (str who ", " word)
               (if (= word 'after)
                   "the number of frames (the first thing after the word after)"
                   "the frame t (the first thing after the word beat)")
               at)
    (when (and named given)
      (%fail (format #f "~S: the beat is named twice, ~A and :name ~A" who named given)))
    (let* ((label-name (if named named given))
           (t-abs (if (= word 'after)
                      (begin
                        (unless prev
                          (%fail (format #f "~S: (after ~A ...) has no beat before it" who at) "start the clip with (beat 0 ...)"))
                        (unless (> at 0)
                          (%fail (format #f "~S: (after ~A ...) must move forward by at least one frame" who at)))
                        (+ (get prev :t) at))
                      at))
           (label (%beat-label label-name t-abs))
           (bwho (str who ", " label))
           (bo {}))
      (if prev
          (unless (> t-abs (get prev :t))
            (%fail (format #f "~S must come after the beat before it (t ~A)" bwho (get prev :t))
                   "t is the frame the beat lands on, counted from the start of the clip; beats are written in time order"))
          (unless (= t-abs 0)
            (%fail (format #f "~S: the first beat is at t 0" bwho) "start with (beat 0 ...); later beats say when they land")))
      (set! %beat {:label label :t t-abs :name label-name})
      (set! %sink {:who bwho :rig rig-name :targets {} :in-clip #t})
      (dolist (k (keys o))
        (let* ((key (name k)) (v (get o k)))
          (cond ((= key "name") nil)
                ((= key "pose") (set! bo (assoc bo key (%text bwho "pose" v))))
                ((= key "ease") (set! bo (assoc bo key (%ease bwho v))))
                ((= key "hold") (set! bo (assoc bo key (%want-range bwho key v 0 100000))))
                ((= key "events")
                 (unless (and (seq? v) (every? string? v))
                   (%fail (format #f "~S: :events must be a list of strings, got ~S" bwho (%short v))))
                 (set! bo (assoc bo key (vec v))))
                ((= key "off_balance") (set! bo (assoc bo key (%want-bool bwho key v))))
                ((= key "balance") (set! bo (assoc bo key (%want-one bwho "balance" v ["static" "dynamic" "off"]))))
                ((= key "feel")
                 (let ((f (%feel bwho v)))
                   ;; the springs are set up once, from the clip's feel: in a beat these three change nothing
                   (when (and *strict* (map? f))
                     (dolist (sk ["spring" "stiffness" "damping"])
                       (when (has-key? f sk)
                         (%fail (format #f "~S: :~S in a beat's :feel would do nothing: the springs use the clip's feel only" bwho sk)
                                (format #f "put :~S in the clip's own :feel, (defclip name (:feel {:~S ...}) ...). (set! *strict* #f) turns this check off" sk sk)))))
                   (set! bo (assoc bo key f))))
                ((= key "targets")
                 (unless (map? v)
                   (%fail (format #f "~S: :targets must be a map of role to target, got ~S" bwho (%short v))))
                 (dolist (rk (keys v))
                   (target* (name rk) (get v rk)))))))
      ;; the body words (hands, torso, weight, sink, stride) gather what each role does in this beat and
      ;; are written out as one target per role when the beat closes
      (set! %body {})
      (body)
      (%body-flush)
      (let ((b {:t t-abs}))
        (when (get %beat :name nil)
          (set! b (assoc b :name (get %beat :name))))
        (set! b (merge b bo))
        (unless (empty? (get %sink :targets))
          (set! b (assoc b :targets (get %sink :targets))))
        ;; the list is read again here: a body word may have keyed a role on the beat before this one
        (set! (-> %clip beats) (append (get %clip :beats) [b]))
        (set! %beat nil)
        (set! %sink nil)
        nil))))

(defun %beat-expand (word args)
  (when (null? args)
    (error "~S needs the frame it lands on: (~S 12 :ease \"out\" (target hand.R ...))" word word))
  (let ((at (car args)) (more (cdr args)) (nm nil) (opts '()))
    (if (and (= word 'beat) (or (string? at) (and (pair? at) (= (car at) 'quote))))
        ;; (beat "strike2" 5 ...) is a beat of a move: name first, then how many frames it lasts
        `(move-beat ,@args)
        (begin
          ;; the optional name: a string, a variable, or a form. A form that is followed by options must
          ;; be the name; one that is not is decided when it runs (a string is the name, anything else
          ;; was the first form of the body)
          (when (pair? more)
            (let ((x (car more)))
              (cond ((or (string? x) (and (symbol? x) (not (keyword? x)))
                         (and (pair? x) (pair? (cdr more)) (keyword? (cadr more))))
                     (set! nm x)
                     (set! more (cdr more)))
                    ((pair? x)
                     (set! more (cons (list '%maybe-name x) (cdr more)))))))
          (while (and (pair? more) (keyword? (car more)))
            (when (null? (cdr more))
              (error "~S: the option ~A has no value" word (car more)))
            (set! opts (append opts (list (car more) (cadr more))))
            (set! more (cddr more)))
          `(%beat-run ',word ,at ,nm (%opts ,@opts) (lambda () ,@more))))))

(defmacro beat (&rest args)
  "(beat t \"name\" :option value ... (target ...) ...) inside defclip: a key pose at frame t (counted from the start; the first beat is at 0). The name is optional. Options: :pose \"idle\" (a pose file), :ease, :hold frames, :events [\"step\"], :off_balance #t, :balance, :feel. The forms after the options are the beat's targets. Inside defmove, (beat \"name\" frames ...) is move-beat."
  (%beat-expand 'beat args))

(defmacro after (&rest args)
  "(after n \"name\" :option value ... (target ...) ...) inside defclip: a beat n frames after the one before it. Otherwise the same as beat."
  (%beat-expand 'after args))

(defun layer* (kind &rest args)
  "(layer* kind :key value ...) is layer with the kind evaluated."
  (unless %clip
    (%fail "layer: there is no clip being defined" "layers go inside defclip, after the beats: (layer breathe :amount 0.5)"))
  (when %beat
    (%fail (format #f "~S: a layer belongs to the whole clip, not to ~S" (get %clip :who) (get %beat :label))
           "write (layer ...) after the beat's closing bracket"))
  (set! (-> %clip layers)
        (append (get %clip :layers) [(%layer-map (get %clip :who) (get %clip :rig) kind (apply %opts args))]))
  nil)

(defmacro layer (kind &rest args)
  "(layer breathe :amount 0.5 :rate 16) or (layer look_at :target \"camera\" :weight 0.35) inside defclip: motion added over the whole clip."
  `(layer* ,(%role-form kind) ,@args))

(defun mark* (nm pos)
  "(mark* name [x y z]) is mark with the name evaluated."
  (unless %clip
    (%fail "mark: there is no clip being defined" "marks go inside defclip: (mark door [0 1 2])"))
  (let ((mk (%text (get %clip :who) "the mark's name" nm)))
    (set! (-> %clip marks) (assoc (get %clip :marks) mk (%want-vec3 (str (get %clip :who) ", mark " mk) "the position (written after the mark's name)" pos)))
    nil))

(defmacro mark (nm pos)
  "(mark name [x y z]) inside defclip: a named world point; a target can then use :space \"target:name\"."
  `(mark* ,(%role-form nm) ,pos))

(defun %position-notes (label role tv st from-pose posed info)
  ;; a new :pos or :dir on a role: what it lets go of, and what it does not inherit
  (unless (has-key? tv :plant)
    (cond ((= (get st :planted nil) #t)
           (%note (format #f "~S, ~S: a new position without :plant #t lets go of the plant" label role)))
          ((and from-pose (not (has-key? st :planted)) (%contact? role info))
           (%note (format #f "~S, ~S: a new position without :plant #t lets go of the plant, if the pose ~A planted this role (a pose usually plants the feet); say :plant #t to keep it on the floor, or :plant #f to show you mean it" label role posed)))))
  (if from-pose
      (when (has-key? tv :dir)
        (let ((no-reach (not (has-key? tv :reach)))
              (no-space (not (has-key? tv :space))))
          (when (or no-reach no-space)
            (%note (format #f "~S, ~S: :dir without ~S: ~S, whatever the pose ~A gave this role; :reach and :space are read only from the target they are written in"
                           label role
                           (cond ((and no-reach no-space) ":reach and :space") (no-reach ":reach") (else ":space"))
                           (cond ((and no-reach no-space) "the limb is straight (reach 1) and the direction is in body space")
                                 (no-reach "the limb is straight (reach 1)")
                                 (else "the direction is in body space"))
                           posed)))))
      (begin
        (when (and (not (has-key? tv :space)) (!= (get st :space "body") "body"))
          (%note (format #f "~S, ~S: :space does not carry from the beat before; without it this position is in body space" label role)))
        (when (and (has-key? tv :dir) (not (has-key? tv :reach)) (!= (get st :reach 1) 1))
          (%note (format #f "~S, ~S: :reach does not carry from the beat before; without it the limb is straight (reach 1)" label role)))))
  nil)

(defun %carry-notes (rig-name beats n)
  ;; the places where a value does not carry the way people expect (the engine accepts all of them). Only the
  ;; first n beats count: the closing beat of a loop is thrown away by the engine. What is kept for a role:
  ;; :planted, :space and :reach of its position, :look-space of a :look point, :ease with the beat it came
  ;; from, and :set once the clip itself has placed the role. A pose beat wipes all of it, and what the pose
  ;; file then gives a role is not known here: until the clip places the role again, the notes say "if".
  (let ((state {}) (posed nil) (i 0) (info (get %rigs rig-name nil)))
    (dolist (b beats)
      (when (< i n)
        (when (has-key? b :pose)
          (set! state {})
          (set! posed (get b :pose)))
        (let ((ts (get b :targets {}))
              (label (%beat-label (get b :name nil) (get b :t))))
          (dolist (rk (keys ts))
            (let* ((role (name rk))
                   (tv (get ts rk))
                   (st (get state role {}))
                   (from-pose (and posed (not (get st :set #f)))))
              ;; an ease written on a role stays on it and overrides the ease of every later beat
              (when (and (has-key? st :ease) (has-key? b :ease) (!= (get st :ease) (get b :ease))
                         (not (and (map? tv) (has-key? tv :ease)))
                         ;; a role that is freed or held where it stands does not travel, so no ease applies
                         (not (and (string? tv) (member? tv ["free" "off" "planted" "plant"]))))
                (%note (format #f "~S, ~S: the role still carries :ease ~A from ~S, and that overrides this beat's :ease ~A; say :ease in this target too, or (free ~S) first"
                               label role (get st :ease) (get st :ease-at) (get b :ease) role)))
              (cond ((string? tv)
                     (cond ((member? tv ["planted" "plant"]) (set! st (assoc st :planted #t)))
                           ((member? tv ["free" "off"]) (set! st {:set #t :planted #f}))))
                    (else
                     (when (has-key? tv :ease)
                       (set! st (assoc st :ease (get tv :ease) :ease-at label)))
                     (when (has-key? tv :look)
                       (let ((point (vector? (get tv :look))))
                         (when (and point (not (has-key? tv :space)) (!= (get st :look-space "body") "body"))
                           (%note (format #f "~S, ~S: :space does not carry from the beat before; without it this :look point is in body space" label role)))
                         (set! st (assoc st :look-space (if point (get tv :space "body") "body")))))
                     (cond ((or (has-key? tv :pos) (has-key? tv :dir))
                            ;; root is the body's own travel: it has no plant, and the engine ignores its space
                            (unless (= role "root")
                              (%position-notes label role tv st from-pose posed info))
                            (set! st (assoc st :set #t
                                            :planted (get tv :plant #f)
                                            :space (get tv :space "body")
                                            :reach (if (has-key? tv :dir) (get tv :reach 1) 1))))
                           ((has-key? tv :plant)
                            (set! st (assoc st :planted (get tv :plant)))))))
              (set! state (assoc state role st))))))
      (set! i (+ i 1)))))

(defun %keyed-later? (beats n i role)
  ;; does a kept beat after beat i key this role: a pose beat, or a beat that names it
  (let ((j 0) (found #f))
    (dolist (b beats)
      (when (and (> j i) (< j n)
                 (or (has-key? b :pose)
                     (find (lambda (rk) (= (name rk) role)) (keys (get b :targets {})))))
        (set! found #t))
      (set! j (+ j 1)))
    found))

(defun %free-notes (rig-name beats n looped)
  ;; A limb (a hand, a foot, a contact of the rig) that is freed and never keyed again. A pose is a set of
  ;; targets, so (free hand.R) does not put the arm back into the pose: the engine slides the hand to where it
  ;; hangs with no target at all (the rig's rest position) and switches the limb's solver off on that beat,
  ;; and the limb cuts to its rest shape there. Measured on the mannequin: an arm 42 deg in one frame, which
  ;; the check fails as a pop; a leg 20 deg, with the foot 3.4 cm under the floor. A later key on the role (a
  ;; pose beat, or a beat that names it) keeps the solver on, and in a loop that key is beat 0.
  (unless looped
    (let ((held {}) (posed nil) (i 0) (info (get %rigs rig-name nil)))
      (dolist (b beats)
        (when (< i n)
          (when (has-key? b :pose)
            (set! held {})
            (set! posed (get b :pose)))
          (let ((ts (get b :targets {}))
                (label (%beat-label (get b :name nil) (get b :t))))
            (dolist (rk (keys ts))
              (let* ((role (name rk)) (tv (get ts rk)))
                (cond ((and (string? tv) (member? tv ["free" "off"]))
                       (when (and (or (string-starts-with? role "hand.") (string-starts-with? role "foot.") (%contact? role info))
                                  (get held role (if posed #t #f))
                                  (not (%keyed-later? beats n i role)))
                         (%note (format #f "~S, ~S: freed here and not placed again: a freed limb does not go back to the pose~S, it drops out of it to the rig's rest position and cuts there, which the check reports as a pop (a foot can also end up under the floor). To bring it back use a pose beat, as in (after 16 \"down\" :pose \"idle\"), or give it a target"
                                        label role (if posed (str " " posed) ""))))
                       (set! held (assoc held role #f)))
                      ((string? tv)
                       (when (member? tv ["planted" "plant"])
                         (set! held (assoc held role #t))))
                      ((or (has-key? tv :pos) (has-key? tv :dir) (= (get tv :plant #f) #t))
                       (set! held (assoc held role #t))))))))
        (set! i (+ i 1))))))

(defun %clip-finish ()
  (let* ((who (get %clip :who))
         (o (get %clip :opts))
         (beats (get %clip :beats))
         (marks (merge (get o :marks {}) (get %clip :marks)))
         (layers (append (get o :layers []) (get %clip :layers))))
    (when (empty? beats)
      (%fail (str who ": a clip needs at least one beat") "(beat 0 :pose \"idle\") is the smallest one"))
    (dolist (use (get %clip :uses))
      (unless (has-key? marks (first use))
        (%fail (format #f "~S: the space target:~S names a mark this clip does not have" (second use) (first use))
               (str "add (mark " (first use) " [x y z]) to the clip" (if (empty? marks) "" (str "; its marks are: " (string-join (map name (keys marks)) ", ")))))))
    (let ((kept (length beats)))
      (when (= (get o :loop #f) #t)
        (let* ((last-t (get (last beats) :t))
               (len (get o :length last-t))
               (closing (and (>= (length beats) 2) (< (abs (- last-t len)) 0.001)))
               (kept-t (if closing (get (nth beats (- (length beats) 2)) :t) last-t)))
          (when closing
            (set! kept (- (length beats) 1)))
          (when (and closing (> (length (last beats)) (if (has-key? (last beats) :name) 2 1)))
            (%note (format #f "~S only closes the loop: the engine throws away what it holds (pose, targets, events)"
                           (%beat-label (get (last beats) :name nil) last-t))))
          (unless (and (> len kept-t) (>= len 2))
            (%fail (format #f "~S: the loop's length ~A must be past its last beat (t ~A)" who len kept-t)
                   "give :length, the frame at which the loop is back at beat 0"))))
      ;; the closing beat of a loop is not kept, so it gets no notes
      (%carry-notes (get %clip :rig) beats kept)
      (%free-notes (get %clip :rig) beats kept (= (get o :loop #f) #t)))
    (let ((obj {}))
      (when (get %clip :about)
        (set! obj (assoc obj :about (get %clip :about))))
      (when (and (not (has-key? o :rig)) (!= (get %clip :rig) "mannequin"))
        (set! obj (assoc obj :rig (get %clip :rig))))
      (dolist (k (keys o))
        (unless (member? (name k) ["marks" "layers"])
          (set! obj (assoc obj k (get o k)))))
      (set! obj (assoc obj :beats beats))
      (when (or (has-key? o :marks) (not (empty? marks)))
        (set! obj (assoc obj :marks marks)))
      (when (or (has-key? o :layers) (not (empty? layers)))
        (set! obj (assoc obj :layers (vec layers))))
      {:name (get %clip :name) :beats obj})))

(defun %split-def (body)
  ;; the forms after the name: ["about" string] [(:option value ...)] form...  ->  (about options forms)
  (let ((about nil) (opts '()))
    (when (and (pair? body) (string? (car body)) (pair? (cdr body)))
      (set! about (car body))
      (set! body (cdr body)))
    (when (and (pair? body) (or (null? (car body)) (and (pair? (car body)) (keyword? (car (car body))))))
      (set! opts (car body))
      (set! body (cdr body)))
    (list about opts body)))

(defun %live-save (clip)
  ;; a clip that is being played is saved again, so the engine's hot reload shows the change
  (try
    (let ((r (engine "anim.clip.save" clip)))
      (if (has-key? r :check)
          (merge {:path (get r :path)} (%anim-report (get r :check)))
          {:path (get r :path)}))
    (catch e {:error (get e :message) :hint (get e :hint "")})))

(defun %clip-notes-of (nm)
  ;; what the definition of the clip of this name warned about. *clip-notes* is open to the user and comes back
  ;; from a session file that may have been edited by hand, so anything but a list of texts there counts as none
  (let ((v (if (map? *clip-notes*) (get *clip-notes* nm []) [])))
    (if (seq? v) (vec (filter string? v)) [])))

(defun %clip-defined (clip)
  (let* ((nm (get clip :name))
         (obj (get clip :beats))
         (kept (if (map? *clip-notes*) *clip-notes* {}))
         (out {:defined nm :kind "clip" :rig (get obj :rig "mannequin") :beats (length (get obj :beats))}))
    ;; the notes stay with the clip, and a definition without any clears the ones it had. *clip-notes* is a
    ;; variable the session keeps (a %name is not), so a check in a LATER run of goal still carries them; it is
    ;; set only when it changes, so a clip without notes writes nothing to the session
    (cond ((not (empty? %notes)) (set! *clip-notes* (assoc kept nm %notes)))
          ((has-key? kept nm) (set! *clip-notes* (dissoc kept nm))))
    (unless (empty? %notes)
      (set! out (assoc out :notes %notes)))
    (when (has-key? *live* nm)
      (set! out (assoc out :live (%live-save clip))))
    out))

(defmacro defclip (nm &rest body)
  "(defclip name \"about\" (:rig \"mannequin\" :units \"leg\" :loop #t :length 32 ...) (beat 0 ...) (after 20 ...) (layer breathe)) defines a beats clip for the Animation Kit and checks every name and number in it. The about text and the option list are optional. Options: :rig :fps :loop :length :feel :units (\"m\" or \"leg\") :balance :secondary :root_motion :set :marks. The clip is a value: (check name), (sheet name), (play name), (save name). Redefining a clip that is playing shows the change in the engine."
  (unless (symbol? nm)
    (error "defclip: the first word is the clip's name, as in (defclip my_wave ...); got ~A" nm))
  (let ((parts (%split-def body)))
    `(begin
       (%free-name 'defclip ',nm "clip")
       (define ,nm ,@(if (first parts) (list (first parts)) '())
         (%clip-build ',nm ,(first parts) (%opts ,@(second parts)) (lambda () ,@(third parts))))
       (%clip-defined ,nm))))

;; ---- the style layer: actions made of phases, held to a style -------------------------------------
;;
;; A style is data: how many frames a windup, a hit and a recovery take for each weight class, how each
;; phase eases, how the fighter stands, and the events the game needs. defaction builds an ordinary clip
;; out of phases and holds it to the style, so what it makes is in that style by construction. Everything
;; is written for a RIGHT-handed fighter; :hand "L" mirrors the finished action.

(define %style-souls
  {:about "weighty and committed: a windup long enough to read, a hit that lands fast, a recovery that costs"
   :enforce #t
   :base "idle"
   :ease {:windup "out" :strike "linear" :follow "out" :recover "settle" :end "inout"
          :dip "out" :burst "linear" :land "out" :impact "linear" :reel "out"}
   :events {:strike {:start "hit_on" :after "hit_off"} :follow {:chain "chain_ok"} :recover {:at "cancel_ok"}
            :burst {:start "iframes_on"} :land {:at "iframes_off"}}
   ;; a body that has just been hit is off its balance, and the check is told so
   :off-balance ["impact" "reel"]
   ;; a foot that moves relaxes in mid-step, so it needs air under it: the lift is a share of the step's length
   :lift 0.55
   :why {:windup "a shorter windup does not telegraph the hit, a longer one stalls"
         :hold "the pause at the top of the windup is what makes the hit hard to time"
         :strike "the hit itself is fast, which is what the long windup pays for"
         :follow "the weapon carries the body through after the hit"
         :recover "the recovery is the price of the hit: the fighter is open while it lasts"
         :end "a quiet tail to blend out of"
         :dip "a short crouch loads the legs"
         :burst "the travel itself is fast"
         :land "the feet catch the body"
         :impact "the blow moves the body at once"
         :reel "the body gives way before it gathers itself"}
   :kinds {:attack ["ready" "windup" "hold" "strike" "follow" "recover"]
           :dodge ["ready" "dip" "burst" "land" "recover"]
           :hit ["ready" "impact" "reel" "recover"]
           :free ["ready" "recover"]}
   :needs {:attack ["windup" "strike" "recover"] :dodge ["burst" "recover"] :hit ["impact" "recover"] :free []}
   :classes
   {:light    {:frames {:windup [6 10] :hold [0 4] :strike [3 4] :follow [4 7] :recover [10 16] :end [6 10]
                        :dip [2 4] :burst [11 13] :land [3 5] :impact [2 3] :reel [10 14]}
               :turn 26 :sink 0.05 :stride 0 :shift 0.05 :hop 0.9 :feel "snap"}
    :medium   {:frames {:windup [10 16] :hold [0 6] :strike [4 5] :follow [6 10] :recover [14 22] :end [8 12]
                        :dip [3 5] :burst [11 14] :land [4 6] :impact [2 3] :reel [12 18]}
               :turn 34 :sink 0.08 :stride 0.2 :shift 0.06 :hop 0.8 :feel "natural"}
    :heavy    {:frames {:windup [16 26] :hold [2 10] :strike [5 7] :follow [8 12] :recover [20 32] :end [10 14]
                        :dip [4 6] :burst [12 15] :land [5 8] :impact [2 4] :reel [16 24]}
               :turn 42 :sink 0.11 :stride 0.24 :shift 0.07 :hop 0.7 :feel "heavy"}
    :colossal {:frames {:windup [24 40] :hold [4 14] :strike [6 9] :follow [10 16] :recover [28 44] :end [12 16]
                        :dip [5 8] :burst [13 17] :land [6 9] :impact [3 4] :reel [20 30]}
               :turn 48 :sink 0.13 :stride 0.26 :shift 0.08 :hop 0.5 :feel "heavy"}}
   :stance
   {:one {:foot.L {:pos [0.15 0 0.17] :plant #t :ease "inout"}
          :foot.R {:pos [-0.16 0 -0.17] :plant #t :ease "inout"}
          :pelvis {:drop 0.07 :twist -8}
          :chest {:bend 8 :twist -12}
          :head {:bend 6}
          :hand.R {:dir [-0.35 -0.5 0.75] :reach 0.72 :space "rig:upperarm.R"}
          :hand.L {:dir [0.3 -0.05 0.9] :reach 0.58 :space "rig:upperarm.L"}}
    :two {:foot.L {:pos [0.15 0 0.17] :plant #t :ease "inout"}
          :foot.R {:pos [-0.16 0 -0.17] :plant #t :ease "inout"}
          :pelvis {:drop 0.07 :twist -8}
          :chest {:bend 8 :twist -12}
          :head {:bend 6}
          :hand.R {:dir [0.35 -0.5 0.75] :reach 0.6 :space "rig:upperarm.R"}
          :hand.L {:pos [0.24 -0.06 -0.05] :space "socket:grip.R"}}}})

(defun %style-named (who nm)
  (let ((s (%text who "style" nm)))
    (cond ((and (map? *styles*) (has-key? *styles* s)) (get *styles* s))
          ((= s "souls") %style-souls)
          (else
           (%fail (format #f "~S: there is no style named ~S" who s)
                  (format #f "the styles are: ~S. (defstyle \"name\" {:from \"souls\" ...}) makes one" (string-join (styles) ", ")))))))

(defun styles (&optional which)
  "(styles) lists the styles defaction can build in: \"souls\", and the ones made with defstyle. (styles :gait) lists the GAIT styles steer-phase can walk in, each with its eight numbers: {:dims [the eight names] :styles [{:name \"exhausted\" :dims {...}} ...]}; (defstyle weary :slump 0.7 :cadence -0.25) makes one of those."
  (cond ((nil? which) (vec (distinct (append ["souls"] (if (map? *styles*) (map name (keys *styles*)) [])))))
        ((= (%text 'styles "the kind of style" which) "gait") (select-keys (%gait-fetch) [:dims :styles]))
        ((= (%text 'styles "the kind of style" which) "action") (styles))
        (else (%fail (format #f "styles: there are two kinds of style, and ~S is neither" (%text 'styles "the kind of style" which))
                     "(styles) lists the styles of defaction; (styles :gait) lists the gait styles of steer-phase"))))

(defun style-data (&optional nm)
  "(style-data) or (style-data \"souls\") shows a style as data: for each weight class the frame band of every phase and the size of its turn, sink and stride; the eases; the events; the stance for one hand and for two."
  (%style-named 'style-data (if (nil? nm) *style* nm)))

(defun %deep-merge (a b)
  (if (and (map? a) (map? b))
      (let ((out a))
        (dolist (k (keys b))
          (set! out (assoc out k (%deep-merge (get a k nil) (get b k)))))
        out)
      b))

(defun %style-check (who style)
  ;; a style that a later action can trust: every band is two whole numbers, low then high
  (unless (and (map? (get style :classes nil)) (not (empty? (get style :classes))))
    (%fail (format #f "~S: a style needs :classes, a map of weight class to its numbers" who)
           "(style-data \"souls\") shows the shape"))
  (dolist (ck (keys (get style :classes)))
    (let ((frames (get (get (get style :classes) ck) :frames nil)))
      (unless (map? frames)
        (%fail (format #f "~S: the class ~S needs :frames, a map of phase to [low high]" who (name ck))))
      (dolist (pk (keys frames))
        (let ((band (get frames pk)))
          (unless (and (seq? band) (= (length band) 2) (every? number? band)
                       (= (first band) (round (first band))) (= (second band) (round (second band)))
                       (>= (first band) 0) (<= (first band) (second band)))
            (%fail (format #f "~S: class ~S, phase ~S: a band is two whole numbers [low high], got ~S" who (name ck) (name pk) (%short band))))))))
  style)

(defun %defstyle-action (nm data)
  "(defstyle \"brisk\" {:from \"souls\" :classes {:light {:frames {:windup [4 8]}}}}) makes a style. The data is laid over the style named by :from (\"souls\" when left out), so you write only what differs; (style-data \"souls\") shows everything a style holds. Use it with (set! *style* \"brisk\") or (defaction name (:style \"brisk\") ...). The session keeps it."
  (let ((s (%text 'defstyle "the style's name" nm)))
    (unless (map? data)
      (%fail (format #f "defstyle ~S: the second thing is the style's data, a map, got ~S" s (%short data))
             "(defstyle \"brisk\" {:from \"souls\" :classes {:light {:frames {:windup [4 8]}}}})"))
    (when (= s "souls")
      (%fail "defstyle: \"souls\" is the built-in style and stays as it is"
             "give your style its own name; it starts from souls unless :from names another"))
    (let ((made (%style-check (str "defstyle " s)
                              (%deep-merge (%style-named (str "defstyle " s) (get data :from "souls")) (dissoc data :from)))))
      (set! *styles* (assoc (if (map? *styles*) *styles* {}) s made))
      {:defined s :kind "style" :classes (vec (map name (keys (get made :classes))))})))

(defmacro defstyle (nm &rest more)
  "defstyle makes a style, and there are two kinds. An ACTION style, for defaction, is a name and a map: (defstyle \"brisk\" {:from \"souls\" :classes {:light {:frames {:windup [4 8]}}}}). The data is laid over the style named by :from (\"souls\" when left out), so you write only what differs; (style-data \"souls\") shows everything a style holds. Use it with (set! *style* \"brisk\") or (defaction name (:style \"brisk\") ...). The session keeps it. A GAIT style, for steer-phase, is a bare name and its numbers: (defstyle weary :slump 0.7 :cadence -0.25 :lift -0.5 :sway 0.4 :arms -0.6 :droop 0.6). The eight numbers are slump bounce sway arms width cadence lift droop, each -1..1; the ones left out are 0. Walk in it with (steer-phase :style-vector 'weary); (styles :gait) lists the gait styles."
  ;; the second thing tells the two apart: a gait style goes on with :name value, an action style with its map
  (if (or (and (not (null? more)) (keyword? (car more)))
          (and (null? more) (symbol? nm)))
      `(%gait-style-put ',nm (list ,@more))
      `(%defstyle-action ,nm ,@more)))

;; ---- body words: what the body does in a beat, in an animator's terms ------------------------------

(defun %r3 (x)
  ;; three decimals: what a product of two written numbers is meant to be
  (/ (round (* x 1000)) 1000.0))

(defun %in-beat (word)
  (unless (map? %body)
    (%fail (format #f "~S: there is no beat to put it in" word)
           (format #f "~S goes inside a beat or a phase: (phase strike auto (hands [0 0 1] 0.95) (torso 30)), or (after 4 \"hit\" (~S ...))" word word))))

(defun %body-put (word role key value)
  (%in-beat word)
  (set! %body (assoc %body role (assoc (get %body role {}) key value)))
  nil)

(defun %body-place (word role place)
  ;; where a limb goes: a new place replaces the whole place the stance or an earlier word gave it
  (%in-beat word)
  (let ((cur (get %body role {})))
    (dolist (k ["pos" "dir" "reach" "space" "plant"])
      (set! cur (dissoc cur k)))
    (set! %body (assoc %body role (merge cur place)))
    nil))

(defun %body-flush ()
  ;; the body words of this beat become one target per role
  (when (map? %body)
    (let ((todo %body))
      (set! %body nil)
      (dolist (rk (keys todo))
        (let ((role (name rk)))
          (when (has-key? (get %sink :targets) role)
            (%fail (format #f "~S: ~S is given twice in this beat, by (target ~S ...) and by a body word (hands, offhand, torso, weight, sink, stride, or the stance of a phase)" (get %sink :who) role role)
                   "say one role one way in a beat: take out the target, or take out the body word"))
          (target* role (get todo rk)))))))

(defun %act-style ()
  (if %act (get %act :style) (%style-named 'style *style*)))

(defun %stance-of ()
  ;; the stance of the action's grip (one hand when no action is being defined)
  (get (get (%act-style) :stance) (if (and %act (= (get %act :grip) 2)) :two :one)))

(defun %grip-fit (v)
  ;; where the other hand holds the weapon is written as an offset from the weapon hand's grip, in the body's
  ;; axes, for a fighter whose shoulders are half a metre apart (the mannequin). On narrower shoulders the same
  ;; offset would put that hand in front of its own shoulder and cramp the arm: the hands come closer sideways by
  ;; what the shoulders are narrower (never less than a fifth of the written gap), and the rest shrinks in the
  ;; shoulders' measure. Without an engine to ask for the rig the offset stays as written
  (let* ((info (if %clip (%rig-info (get %clip :rig)) nil))
         (roles (if info (get info :roles {}) {}))
         (l (get (get roles "upperarm.L" {}) :rest nil))
         (r (get (get roles "upperarm.R" {}) :rest nil))
         (span (if (and l r) (- (nth l 0) (nth r 0)) 0.5)))
    (if (or (>= span 0.499) (not (seq? v)))
        v
        (let* ((k (/ span 0.5))
               (narrower (/ (- 0.5 span) (get info :leg_m 0.9)))
               (x (nth v 0))
               (ax (abs x)))
          [(%r3 (* (if (< x 0) -1 1) (- ax (min (* 0.8 ax) narrower)))) (%r3 (* k (nth v 1))) (%r3 (* k (nth v 2)))]))))

(defun %stance-value (role key v)
  (if (and (= role "hand.L") (= (name key) "pos")) (%grip-fit v) v))

(defun %stance-put ()
  ;; the stance, as body values: a body word later in the same beat changes single values of it
  (let ((s (%stance-of)))
    (dolist (rk (keys s))
      (let ((tv (get s rk)))
        (dolist (k (keys tv))
          (%body-put 'stance (name rk) k (%stance-value (name rk) k (get tv k))))))))

(defun ready-pose (&keys more)
  "(ready-pose) in a beat: the stance of the style in force, the one every action starts from and returns to. Use it for an idle or a walk that actions must blend with, laid over the style's base pose: (beat 0 :pose \"idle\" (ready-pose)). Option :grip 2 gives the two-handed stance."
  (let* ((o (%check-keys "ready-pose" (%norm "ready-pose" more) ["grip"]))
         (grip (if (has-key? o :grip) (%want-int "ready-pose" "grip" (get o :grip) 1 2) (if %act (get %act :grip) 1)))
         (s (get (get (%act-style) :stance) (if (= grip 2) :two :one))))
    (%in-beat 'ready-pose)
    (dolist (rk (keys s))
      (let ((tv (get s rk)))
        (dolist (k (keys tv))
          (%body-put 'ready-pose (name rk) k (%stance-value (name rk) k (get tv k))))))
    nil))

(defun hands (dir reach &keys more)
  "(hands [x y z] 0.9) in a beat or a phase: where the weapon hand goes, as a direction from its shoulder and a reach (1 is a straight arm). +x is the fighter's left, +y up, +z forward; write it for a right-handed fighter. In a two-handed action the other hand rides the grip, a hand's width to the fighter's left of the weapon hand; :grip [x y z] says where it holds instead, measured from the weapon hand in leg lengths (and puts it on the grip in a one-handed action too). Option :pole [x y z] says where the elbow points."
  (let ((o (%check-keys "hands" (%norm "hands" more) ["pole" "grip"])))
    (%body-place 'hands "hand.R"
                 {:dir (%want-vec3 "hands" "the direction (the first thing after hands)" dir)
                  :reach (%want-range "hands" "the reach (the second thing after hands)" reach 0.05 1)
                  :space "rig:upperarm.R"})
    (when (has-key? o :pole)
      (%body-put 'hands "hand.R" :pole (%want-vec3 "hands" "pole" (get o :pole))))
    ;; the other hand holds the weapon too: in a two-handed action, or wherever :grip says where it holds
    (cond ((has-key? o :grip)
           (%body-place 'hands "hand.L" {:pos (%grip-fit (%want-vec3 "hands" "grip" (get o :grip))) :space "socket:grip.R"}))
          ((and %act (= (get %act :grip) 2))
           (let ((h (get (get (get (%act-style) :stance) :two) :hand.L)))
             (%body-place 'hands "hand.L" (assoc h :pos (%grip-fit (get h :pos)))))))
    nil))

(defun offhand (dir reach &keys more)
  "(offhand [x y z] 0.6) in a beat or a phase: where the other hand goes (the left hand of a right-handed fighter), as a direction from its shoulder and a reach. In a two-handed action this takes the hand off the grip. Option :pole [x y z]."
  (let ((o (%check-keys "offhand" (%norm "offhand" more) ["pole"])))
    (%body-place 'offhand "hand.L"
                 {:dir (%want-vec3 "offhand" "the direction (the first thing after offhand)" dir)
                  :reach (%want-range "offhand" "the reach (the second thing after offhand)" reach 0.05 1)
                  :space "rig:upperarm.L"})
    (when (has-key? o :pole)
      (%body-put 'offhand "hand.L" :pole (%want-vec3 "offhand" "pole" (get o :pole))))
    nil))

(defun torso (turn &keys more)
  "(torso 30) in a beat or a phase: turn the body by 30 degrees, hips first and chest further (two fifths in the hips, three fifths in the chest). Positive turns toward the fighter's left, which for a right-handed fighter is INTO a swing; negative coils away from it. Options :bend degrees (the chest folds forward; negative arches back) and :lean degrees (the chest leans to the left)."
  (let ((o (%check-keys "torso" (%norm "torso" more) ["bend" "lean"])))
    (%want-range "torso" "the turn in degrees (the first thing after torso)" turn -120 120)
    (%body-put 'torso "pelvis" :twist (%r3 (* 0.4 turn)))
    (%body-put 'torso "chest" :twist (%r3 (* 0.6 turn)))
    (when (has-key? o :bend)
      (%body-put 'torso "chest" :bend (%want-range "torso" "bend" (get o :bend) -60 90)))
    (when (has-key? o :lean)
      (%body-put 'torso "chest" :lean (%want-range "torso" "lean" (get o :lean) -45 45)))
    nil))

(defun sink (d)
  "(sink 0.1) in a beat or a phase: lower the hips by 0.1 leg lengths (the knees bend). 0 stands tall."
  (%body-put 'sink "pelvis" :drop (%r3 (%want-range "sink" "the drop (the first thing after sink)" d -0.2 0.6))))

(defun weight (where &optional amount)
  "(weight \"back\") in a beat or a phase: shift the hips over one foot: \"front\", \"back\", \"main\" (the weapon side), \"off\" (the other side) or \"center\". The amount is in leg lengths, (weight \"front\" 0.07); left out, the weight class of the action decides. (weight [x 0 z]) gives the shift itself."
  (let* ((a (if (nil? amount)
                (if %act (get (get %act :c) :shift 0.05) 0.05)
                (%r3 (%want-range "weight" "the amount (the second thing after weight)" amount 0 0.4))))
         (off (if (seq? where)
                  (%want-vec3 "weight" "the shift (the first thing after weight)" where)
                  (let ((w (%want-one "weight" "weight" where ["front" "back" "main" "off" "center"])))
                    (cond ((= w "front") [0 0 a])
                          ((= w "back") [0 0 (- 0 a)])
                          ((= w "main") [(- 0 a) 0 0])
                          ((= w "off") [a 0 0])
                          (else [0 0 0]))))))
    (%body-put 'weight "pelvis" :offset off)))

(defun %replace-last (beats b)
  (let ((out []) (i 0) (n (length beats)))
    (dolist (x beats)
      (set! out (append out [(if (= i (- n 1)) b x)]))
      (set! i (+ i 1)))
    (vec out)))

(defun %pin-prev (role tv)
  ;; a role that starts to move at this beat is keyed on the beat before it. Without that key it would set
  ;; off from wherever it was last keyed, which for a foot means sliding through the whole windup
  (let ((beats (get %clip :beats)))
    (unless (empty? beats)
      (let* ((b (last beats)) (ts (get b :targets {})))
        (unless (has-key? ts role)
          (set! (-> %clip beats) (%replace-last beats (assoc b :targets (assoc ts role tv)))))))))

(defun %step-start (word)
  ;; where a foot's move begins. It needs ten frames: moved faster, the foot snaps as it lands and the check
  ;; reports the pop. And it takes at most the last 14 frames of a long phase: a body that stands on one foot
  ;; for longer than that is off its balance for the check
  (let* ((beats (get %clip :beats))
         (t-now (get %beat :t))
         (span (- t-now (get (last beats) :t))))
    (when (< span 10)
      (let ((text (format #f "~S, ~S: ~S moves a foot in ~S frames. A foot moved that fast snaps as it lands, and the engine's check reports the pop" (get %act :who) (get %beat :label) word span)))
        (if *strict*
            (%fail text (format #f "give it ten frames or more: put (~S ...) in the windup, so that the fighter steps in and then hits from planted feet, or make this phase longer. (set! *strict* #f) turns this into a note" word))
            (%note text))))
    (when (> span 16)
      (set! (-> %clip beats) (vec (append beats [{:t (- t-now 14) :name "step"}]))))
    nil))

(defun %r3z (x)
  ;; three decimals, and a plain 0 for nothing
  (let ((r (%r3 x))) (if (= r 0) 0 r)))

(defun %foot-at (f travel)
  ;; a foot's stance spot under a body that has travelled [x z], as a place in the clip's world. Measured from
  ;; the body it would be measured from a body that is still moving: the foot would wait for it and then jump
  (let* ((tv (get (%stance-of) f)) (p (get tv :pos)))
    {:pos [(%r3z (+ (nth p 0) (nth travel 0))) (nth p 1) (%r3z (+ (nth p 2) (nth travel 1)))]
     :space "world" :plant #t :ease (get tv :ease "inout")}))

(defun stride (d &keys more)
  "(stride 0.25) in a phase: the body travels forward by 0.25 leg lengths during this phase and the leading foot steps with it and plants. (stride [0.5 0]) goes to the fighter's left instead: [x z], and the foot on that side leads. The foot left behind stays until the action recovers, or until a later phase says (gather). Negative steps back, with the rear foot first. A stride needs a phase of ten frames or more (a windup, not a strike): a foot moved faster snaps as it lands, so a shorter phase is an error that says so. In a long phase the step takes the last 14 frames. :feet \"both\" moves both feet now (a hop, a backstep). The feet and the body are keyed on the beat before, so nothing slides during the windup."
  (unless %act
    (%fail "stride: there is no action being defined"
           "stride goes inside a phase of (defaction ...): it steps from the action's stance. In a plain clip move the body with (target root :pos [0 0 z]) and place the feet with (target foot.L :pos [x 0 z] :plant #t)"))
  (%in-beat 'stride)
  (let* ((o (%check-keys "stride" (%norm "stride" more) ["feet"]))
         (feet (if (has-key? o :feet) (%want-one "stride" "feet" (get o :feet) ["lead" "both"]) "lead"))
         (v (cond ((number? d) [0 (%want-range "stride" "the distance (the first thing after stride)" d -3 3)])
                  ((and (seq? d) (= (length d) 2) (every? number? d))
                   [(%want-range "stride" "the distance to the left (the first of [x z])" (nth d 0) -3 3)
                    (%want-range "stride" "the distance forward (the second of [x z])" (nth d 1) -3 3)])
                  (else
                   (%fail (format #f "stride: the distance is a number, forward in leg lengths, or [x z] with x to the fighter's left; got ~S" (%short d))
                          "(stride 0.2) steps forward, (stride -0.2) back, (stride [0.5 0]) to the left"))))
         (before (get %act :travel [0 0]))
         (now [(%r3z (+ (nth before 0) (nth v 0))) (%r3z (+ (nth before 1) (nth v 1)))])
         ;; the foot on the side the body goes to leads; straight on it is the front foot, straight back the rear
         (stepping (cond ((= feet "both") ["foot.L" "foot.R"])
                         ((> (nth v 0) 0) ["foot.L"])
                         ((< (nth v 0) 0) ["foot.R"])
                         ((< (nth v 1) 0) ["foot.R"])
                         (else ["foot.L"]))))
    (when (empty? (get %clip :beats))
      (%fail (format #f "~S: stride in the first beat has nowhere to step from" (get %act :who))
             "the first phase is (phase ready), the stance; stride belongs to a later phase"))
    (%step-start 'stride)
    (%pin-prev "root" {:pos [(nth before 0) 0 (nth before 1)]})
    (%body-put 'stride "root" :pos [(nth now 0) 0 (nth now 1)])
    (dolist (f stepping)
      (%pin-prev f "planted")
      (%body-place 'stride f (%foot-at f now)))
    ;; the foot left behind comes up under the body when the action recovers, or where (gather) says
    (set! %act (assoc %act :travel now
                      :drag (cond ((= feet "both") nil) ((= (first stepping) "foot.L") "foot.R") (else "foot.L"))
                      ;; a forward step with the lead foot: the phase's sink is looked at when its body is written
                      :stepped (or (get %act :stepped #f) (and (= feet "lead") (> (nth v 1) 0)))))
    nil))

(defun %step-rise ()
  ;; a phase that steps forward and says no (sink ...) stands a little taller than the stance (a drop of 0.05
  ;; against the stance's 0.07): the leg that steps has room to swing. A sink the phase wrote itself is kept.
  ;; (The engine keeps a loose foot's toes off the floor by itself, so a deep sink in a striding phase is safe.)
  (when (and %act (get %act :stepped #f))
    (set! %act (assoc %act :stepped #f))
    (when (nil? (get (get %body "pelvis" {}) :drop nil))
      (%body-put 'stride "pelvis" :drop 0.05))))

(defun gather ()
  "(gather) in a phase after a stride: the foot the stride left behind comes up under the body in this phase. Without it that foot stays where it stands until the action recovers, and comes up then. It needs a phase of ten frames or more, like a stride."
  (unless %act
    (%fail "gather: there is no action being defined" "gather goes inside a phase of (defaction ...), after a (stride ...) in an earlier phase"))
  (%in-beat 'gather)
  (unless (get %act :drag nil)
    (%fail (format #f "~S: gather has no foot to bring up: no stride has left one behind" (get %act :who))
           "write (stride 0.2) in an earlier phase; :feet \"both\" leaves no foot behind"))
  (%drag-put))

(defun %drag-put ()
  ;; the foot a stride left behind: held where it stands until the beat before, then placed under the body
  (let ((f (get %act :drag nil)))
    (when f
      (set! %act (assoc %act :drag nil))
      (%step-start 'gather)
      (%pin-prev f "planted")
      (%body-place 'stride f (%foot-at f (get %act :travel [0 0]))))))

;; ---- defaction and its phases -----------------------------------------------------------------------

(define %action-keys ["class" "grip" "hand" "style" "kind"])

(defun %band-mid (band)
  (quotient (+ (first band) (second band)) 2))

(defun %phase-frames (who p frames)
  ;; the frame count of a phase, held to the band the style gives the action's weight class
  (let* ((style (get %act :style))
         (band (get (get (get %act :c) :frames {}) p nil))
         (n (if (= frames 'auto)
                (if band
                    (%band-mid band)
                    (%fail (format #f "~S: the style ~S has no frame band for a phase named ~S, so auto cannot choose its length" who (get %act :style-name) p)
                           (format #f "give the frames, (phase ~S 12 ...), or use one of the style's own phases: ~S" p (string-join (map name (keys (get (get %act :c) :frames {}))) " "))))
                (%want-int who (format #f "the frames of the phase ~S (the number after its name)" p) frames 0 600))))
    (when (and band (or (< n (first band)) (> n (second band))))
      (let ((text (format #f "~S, phase ~S: ~S frames is outside the style ~S, where a ~S ~S lasts ~S to ~S frames (~S)"
                          who p n (get %act :style-name) (get %act :class) p (first band) (second band)
                          (get (get style :why {}) p "the band keeps the action in the style"))))
        (if (and *strict* (get style :enforce #f))
            (%fail text (format #f "use ~S to ~S frames, or (phase ~S auto ...) for the middle of the band. A different :class has other bands (~S); (defstyle ...) makes a style of your own; (set! *strict* #f) turns the bands into notes"
                                (first band) (second band) p (string-join (map name (keys (get style :classes))) " ")))
            (%note text))))
    n))

(defun %phase-run (pname frames opts body)
  (unless %act
    (%fail "phase: there is no action being defined"
           "phases go inside (defaction name (:class \"heavy\") (phase ready) (phase windup auto ...) (phase strike auto ...) (phase recover auto))"))
  (when %beat
    (%fail (format #f "~S: a phase cannot sit inside ~S" (get %act :who) (get %beat :label))
           "close the earlier beat's bracket first"))
  (let* ((who (get %act :who))
         (p (%text who "the phase's name" pname))
         (style (get %act :style))
         (base (get style :base "idle"))
         (first? (empty? (get %clip :beats))))
    (cond ((= p "ready")
           (unless first?
             (%fail (format #f "~S: the phase ready is the stance the action starts from, so it comes first" who)))
           (unless (= frames 'auto)
             (%fail (format #f "~S: the phase ready is frame 0 and takes no frame count" who) "write (phase ready)"))
           (set! %act (assoc %act :phases (append (get %act :phases) [p])))
           (%beat-run 'beat 0 "ready" (merge {:pose base} opts) (lambda () (%stance-put) (body))))
          (first?
           (%fail (format #f "~S: an action starts from its stance, (phase ready); ~S came first" who p)
                  "write (phase ready) as the first phase"))
          ((= p "hold")
           ;; the pose before it stays for n frames (the engine's :hold on that beat); the next phase lands
           ;; that much later
           (let ((n (%phase-frames who p frames)))
             (set! %act (assoc %act :phases (append (get %act :phases) [p])))
             (when (> n 0)
               (set! (-> %clip beats) (%replace-last (get %clip :beats) (assoc (last (get %clip :beats)) :hold n)))
               (set! %act (assoc %act :pending (+ (get %act :pending 0) n))))))
          (else
           (let* ((n (%phase-frames who p frames))
                  (pending (get %act :pending 0))
                  (ev (get (get style :events {}) p {}))
                  (due (get %act :after nil))
                  (e (get (get style :ease {}) p nil))
                  (o (if (and e (not (has-key? opts :ease))) (assoc opts :ease e) opts))
                  ;; a phase that comes again (the second hit of a chain) numbers its beats: windup2, strike2
                  (seen (length (filter (lambda (x) (= x p)) (get %act :phases))))
                  (sfx (if (> seen 0) (str (+ seen 1)) ""))
                  (left n))
             (when (< n 1)
               (%fail (format #f "~S, phase ~S: a phase lasts at least one frame" who p)))
             (set! %act (assoc %act :pending 0 :after nil :phases (append (get %act :phases) [p])))
             ;; the event the phase before left behind fires two frames after that phase landed
             (when due
               (if (> left (first due))
                   (begin
                     (%beat-run 'after (+ pending (first due)) (nth due 2) {:events [(second due)]} (lambda () nil))
                     (set! left (- left (first due)))
                     (set! pending 0))
                   (set! o (assoc o :events (append (get o :events []) [(second due)])))))
             ;; an event at the START of the phase gets a beat of its own, one frame in. What starts to move
             ;; in this phase (a stride) is keyed there
             (when (has-key? ev :start)
               (if (> left 1)
                   (begin
                     (%beat-run 'after (+ pending 1) (str (get ev :start) sfx) {:events [(get ev :start)]} (lambda () nil))
                     (set! left (- left 1))
                     (set! pending 0))
                   (set! o (assoc o :events (append (get o :events []) [(get ev :start)])))))
             (when (has-key? ev :at)
               (set! o (assoc o :events (append (get o :events []) [(get ev :at)]))))
             ;; in a chain, a phase that the next hit follows says so: the game may ask for the next hit
             (when (and (has-key? ev :chain) (get %act :more #f))
               (set! o (assoc o :events (append (get o :events []) [(get ev :chain)]))))
             (when (has-key? ev :after)
               (set! %act (assoc %act :after [2 (get ev :after) (str (get ev :after) sfx)])))
             (when (= p "recover")
               (set! o (merge {:pose base} o)))
             (when (and (member? p (get style :off-balance [])) (not (has-key? o :off_balance)))
               (set! o (assoc o :off_balance #t)))
             (%beat-run 'after (+ left pending) (str p sfx) o
                        (lambda ()
                          (when (= p "recover")
                            ;; both feet come back under the body: they are held where they stand until
                            ;; the beat before, and the stance places them again
                            (%pin-prev "foot.L" "planted")
                            (%pin-prev "foot.R" "planted")
                            (%stance-put)
                            (%drag-put))
                          (body)
                          (%step-rise))))))
    nil))

(defmacro phase (nm &rest args)
  "(phase name frames ...) inside defaction: one phase of the action. An attack is (phase ready) (phase windup 18 ...) (phase hold 4) (phase strike 4 ...) (phase follow 9 ...) (phase recover 26); a dodge is ready dip burst land recover; a hit reaction is ready impact reel recover. The frames are a number, a variable, or the word auto for the middle of the style's band; a count outside the band is an error that names the band. After the frames come beat options (:ease :events ...) and then what the body does: (hands ...) (torso ...) (weight ...) (sink ...) (stride ...), or any (target ...). ready is frame 0, the stance. hold keeps the pose before it. recover returns to the stance. The style adds the eases and the events (hit_on, hit_off, cancel_ok, iframes_on, iframes_off)."
  (let ((frames (list 'quote 'auto)) (opts '()) (more args))
    ;; the frame count is a number, a variable or the word auto. A bracketed form in its place is the first
    ;; thing the body does, and the count is then auto
    (when (and (pair? more) (or (number? (car more)) (and (symbol? (car more)) (not (keyword? (car more))))))
      (set! frames (if (= (car more) 'auto) (list 'quote 'auto) (car more)))
      (set! more (cdr more)))
    (while (and (pair? more) (keyword? (car more)))
      (when (null? (cdr more))
        (error "phase: the option ~S has no value" (car more)))
      (set! opts (append opts (list (car more) (cadr more))))
      (set! more (cddr more)))
    `(%phase-run ,(%role-form nm) ,frames (%opts ,@opts) (lambda () ,@more))))

(defun %action-close ()
  ;; runs when the phases are written: what the style needs, the quiet tail, the layers
  (let* ((who (get %act :who))
         (style (get %act :style))
         (phases (get %act :phases))
         (kind (get %act :kind))
         (order (get (get style :kinds {}) kind []))
         (at -1))
    (when (empty? phases)
      (%fail (format #f "~S: an action is made of phases, and this one has none" who)
             "(phase ready) (phase windup auto ...) (phase strike auto ...) (phase recover auto), or one line: (archetype \"slash\")"))
    (dolist (need (get (get style :needs {}) kind []))
      (unless (member? need phases)
        (let ((text (format #f "~S: this ~S has no ~S phase (~S)" who kind need
                            (get (get style :why {}) need "the style asks for it"))))
          (if (and *strict* (get style :enforce #f))
              (%fail text (format #f "the phases of ~S ~S in the style ~S, in order: ~S. (set! *strict* #f) turns this into a note"
                                  (if (= kind "attack") "an" "a") kind (get %act :style-name) (string-join order " ")))
              (%note text)))))
    (dolist (p phases)
      (let ((i (index-of order p)))
        (when (and (number? i) (>= i 0))
          ;; the first phase after the stance may come again: it starts the next hit of a chain
          (when (and (< i at) (not (= i 1)))
            (%note (format #f "~S: the phase ~S comes after a later phase of the style's order (~S)" who p (string-join order " "))))
          (set! at i))))
    (when (get %act :after nil)
      (%note (format #f "~S: the event ~S had no later phase to fire in; end the action with (phase recover auto)" who (second (get %act :after)))))
    (when (= (last phases) "recover")
      (let ((band (get (get (get %act :c) :frames {}) :end nil)))
        (when band
          (%beat-run 'after (%band-mid band) "end" {:pose (get style :base "idle") :ease (get (get style :ease {}) :end "inout")}
                     (lambda () (%stance-put))))))
    (when (and (empty? (get %clip :layers)) (not (has-key? (get %clip :opts) :layers)))
      (layer* "breathe" :amount 0.4)
      (layer* "look_at" :target [0 1.65 3.5] :space "body" :weight 0.7))
    nil))

(defun %swap-side (s)
  ;; hand.R <-> hand.L, rig:upperarm.R <-> rig:upperarm.L, socket:grip.R <-> socket:grip.L
  (cond ((not (string? s)) s)
        ((string-ends-with? s ".R") (str (substring s 0 (- (string-length s) 2)) ".L"))
        ((string-ends-with? s ".L") (str (substring s 0 (- (string-length s) 2)) ".R"))
        (else s)))

(defun %flip-x (v)
  (if (and (seq? v) (= (length v) 3))
      [(- 0 (nth v 0)) (nth v 1) (nth v 2)]
      v))

(defun %flip-yz (v)
  (if (and (seq? v) (= (length v) 3))
      [(nth v 0) (- 0 (nth v 1)) (- 0 (nth v 2))]
      v))

(defun %mirror-target (tv)
  (if (map? tv)
      (let ((out {}))
        (dolist (k (keys tv))
          (let ((key (name k)) (v (get tv k)))
            (set! out (assoc out key
                             (cond ((member? key ["pos" "dir" "pole" "offset"]) (%flip-x v))
                                   ((= key "look") (if (seq? v) (%flip-x v) (%swap-side v)))
                                   ((= key "space") (%swap-side v))
                                   ((member? key ["twist" "lean"]) (if (number? v) (- 0 v) v))
                                   ((member? key ["rot" "offset_deg"]) (%flip-yz v))
                                   (else v))))))
        out)
      tv))

(defun %mirror-obj (obj)
  ;; the clip object, left for right: roles change sides, x changes sign, turns and leans change sign
  (let ((out obj) (beats []))
    (dolist (b (get obj :beats))
      (if (has-key? b :targets)
          (let ((ts {}))
            (dolist (rk (keys (get b :targets)))
              (set! ts (assoc ts (%swap-side (name rk)) (%mirror-target (get (get b :targets) rk)))))
            (set! beats (append beats [(assoc b :targets ts)])))
          (set! beats (append beats [b]))))
    (set! out (assoc out :beats (vec beats)))
    (when (has-key? obj :root_motion)
      (set! out (assoc out :root_motion (%flip-x (get obj :root_motion)))))
    (when (has-key? obj :marks)
      (let ((ms {}))
        (dolist (mk (keys (get obj :marks)))
          (set! ms (assoc ms mk (%flip-x (get (get obj :marks) mk)))))
        (set! out (assoc out :marks ms))))
    (when (has-key? obj :set)
      (set! out (assoc out :set (vec (map (lambda (bx) (assoc bx :box (%flip-x (get bx :box)))) (get obj :set))))))
    (when (has-key? obj :layers)
      (set! out (assoc out :layers
                       (vec (map (lambda (l)
                                   (let ((m l))
                                     (when (has-key? l :target)
                                       (set! m (assoc m :target (if (seq? (get l :target)) (%flip-x (get l :target)) (%swap-side (get l :target))))))
                                     (when (has-key? l :space)
                                       (set! m (assoc m :space (%swap-side (get l :space)))))
                                     m))
                                 (get obj :layers))))))
    out))

(defun %action-build (sym about opts body)
  (let* ((nm (name sym))
         (who (str "defaction " nm))
         (mine {})
         (rest {}))
    (dolist (k (keys opts))
      (if (member? (name k) %action-keys)
          (set! mine (assoc mine (name k) (get opts k)))
          (set! rest (assoc rest k (get opts k)))))
    (let* ((style-name (%text who "style" (get mine :style *style*)))
           (style (%style-named who style-name))
           (classes (get style :classes))
           (class (%want-one who "class" (get mine :class "medium") (map name (keys classes))))
           (kind (%want-one who "kind" (get mine :kind "attack") (map name (keys (get style :kinds)))))
           (grip (%want-int who "grip" (get mine :grip 1) 1 2))
           (hand (%want-one who "hand" (get mine :hand "R") ["R" "L"]))
           (c (get classes class))
           (value nil))
      (when (has-key? rest :units)
        (unless (= (%text who "units" (get rest :units)) "leg")
          (%fail (format #f "~S: an action is written in leg lengths, so it fits a short and a tall character alike" who)
                 "leave :units out; the stance, the strides and the sinks of a style are all in leg lengths")))
      (when (= (get rest :loop #f) #t)
        (%fail (format #f "~S: an action has a start and an end; it is not a loop" who)
               "a cycle (a walk, an idle) is a (defclip name (:loop #t :length n) ...)"))
      ;; an action lunges and steps, so its balance is judged the way a walk's is: against the feet that are
      ;; down within the next moments, not against a statue's footing
      (set! rest (merge {:units "leg" :feel {:preset (get c :feel "natural") :lift (get style :lift 0.55)} :secondary "auto" :balance "dynamic"} rest))
      (set! %act {:who who :style style :style-name style-name :class class :kind kind :grip grip :hand hand :c c
                  :phases [] :travel [0 0] :pending 0 :after nil :drag nil :stepped #f})
      (try
        (set! value (%clip-build sym about rest (lambda () (body) (%action-close)) "defaction"))
        (finally
          (set! %act nil)))
      (if (= hand "L")
          (assoc value :beats (%mirror-obj (get value :beats)))
          value))))

(defmacro defaction (nm &rest body)
  "(defaction name \"about\" (:class \"heavy\" :grip 2 :hand \"R\") (phase ready) (phase windup auto ...) (phase strike auto ...) (phase recover auto)) defines a clip out of phases, in the style in force (*style*, \"souls\" unless changed): the style gives every phase its length for the weight class, its ease and its events, and the stance to start from and return to. Options: :class (light medium heavy colossal: how heavy the weapon and the fighter are), :grip 1 or 2 hands, :hand \"R\" or \"L\" (write everything for the right hand; \"L\" mirrors the finished action), :kind \"attack\" (the default), \"dodge\", \"hit\" or \"free\" (phases of your own names), :style, and any clip option but :units and :loop. One line makes a whole action: (defaction my_cut (:class \"medium\") (archetype \"slash\")). The result is an ordinary clip: (check name), (sheet name), (play name), (save name)."
  (unless (symbol? nm)
    (error "defaction: the first word is the action's name, as in (defaction my_cut ...); got ~S" nm))
  (let ((parts (%split-def body)))
    `(begin
       (%free-name 'defaction ',nm "clip")
       (define ,nm ,@(if (first parts) (list (first parts)) '())
         (%action-build ',nm ,(first parts) (%opts ,@(second parts)) (lambda () ,@(third parts))))
       (%clip-defined ,nm))))

(defun %mirror-clip (sym source)
  (let* ((nm (name sym))
         (who (str "defmirror " nm))
         (r (%resolve who source))
         (poses []))
    (unless (and (= (first r) "clip") (has-key? (second r) :beats))
      (%fail (format #f "~S: the second thing is a clip made by defclip or defaction, got ~S" who (%short source))
             "(defmirror my_cut_left my_cut); a clip FILE is not mirrored here, because its beats are not in this session"))
    (%safe-name who nm)
    (set! %notes [])
    (dolist (b (get (get (second r) :beats) :beats))
      (when (and (has-key? b :pose) (not (member? (get b :pose) poses)))
        (set! poses (append poses [(get b :pose)]))))
    (unless (empty? poses)
      (%note (format #f "~S: a pose file is loaded as it is, not mirrored (~S). That is right for a pose that is the same left and right, such as idle; for one that is not, write its targets in the beat" who (string-join poses ", "))))
    {:name nm :beats (%mirror-obj (get (second r) :beats))}))

(defmacro defmirror (nm source)
  "(defmirror my_cut_left my_cut) defines a new clip that is another clip left for right: roles change sides, every x changes sign, turns and leans change sign. The source is a clip made by defclip or defaction. A pose file a beat loads is not mirrored, and the definition's notes say so."
  (unless (symbol? nm)
    (error "defmirror: the first word is the new clip's name, as in (defmirror my_cut_left my_cut); got ~S" nm))
  `(begin
     (%free-name 'defmirror ',nm "clip")
     (define ,nm (%mirror-clip ',nm ,source))
     (%clip-defined ,nm)))

;; ---- archetypes: a whole action from one word -------------------------------------------------------

(define %archetypes {:slash "attack" :overhead "attack" :thrust "attack" :rising "attack" :low "attack"
                     :backstep "dodge" :stagger "hit"})

(defun archetypes ()
  "(archetypes) lists the action shapes (archetype name) can write: slash, overhead, thrust, rising, low (attacks), backstep (a dodge), stagger (a hit reaction)."
  (vec (map name (keys %archetypes))))

(defun %hit-step (d)
  ;; the feet of one hit: the foot an earlier hit left behind comes up under the body; with none behind, the
  ;; fighter steps in. So a chain steps, gathers, steps
  (cond ((get %act :drag nil) (gather))
        ((> d 0) (stride d))))

(defun %later-windup ()
  ;; a hit that follows another winds up for the middle of the class's band, like the first, but never
  ;; under ten frames: the arm comes all the way back from the carry-through of the hit before, and a foot
  ;; may have to move. Faster than that, the engine's check marks the arm's speed
  (let ((band (get (get (get %act :c) :frames {}) :windup nil)))
    (if band
        (min (second band) (max (%band-mid band) 10))
        'auto)))

(defun %hit-phases (k i more?)
  ;; the windup, the hold, the strike and the carry-through of one attack shape. i is its place in a chain
  ;; (0 is the first hit), more? says that another hit follows
  (let* ((c (get %act :c))
         (tw (get c :turn 34))
         (sk (get c :sink 0.08))
         (st (get c :stride 0.2))
         (sh (get c :shift 0.05))
         (two (= (get %act :grip) 2))
         (hold? (and (= i 0) (> (first (get (get c :frames {}) :hold [0 0])) 0)))
         ;; a quick class strikes in three or four frames: in two hands its arc is shorter, or the arms
         ;; turn faster than the engine's check allows
         (quick? (< (%band-mid (get (get c :frames {}) :strike [5 7])) 5))
         (wf (if (= i 0) 'auto (%later-windup))))
    (set! %act (assoc %act :more more?))
    (cond ((= k "slash")
           (phase windup wf (if two (hands [0.15 0.2 0.7] 0.65 :grip [0.16 -0.12 -0.16]) (hands [-0.9 0.35 0.1] 0.8))
             (torso (- 0 tw)) (weight "back" sh) (sink (min 0.06 (* 0.7 sk))) (%hit-step st))
           (when hold? (phase hold auto))
           (phase strike auto (if two (hands [0.35 -0.05 0.9] 0.78 :grip [0.24 0 -0.16]) (hands [0.3 0.05 0.95] 0.95))
             ;; with two hands on the grip the body turns less: turned further, the other arm cannot reach it
             (torso (if two (min (* 0.8 tw) 30) (* 0.8 tw)) :bend 10) (weight "front" (* 1.6 sh)) (sink (* 1.2 sk)))
           (phase follow auto (if two (hands [0.45 -0.4 0.7] 0.7 :grip [0.16 0 -0.16]) (hands [0.7 -0.3 0.6] 0.85))
             (torso tw :bend 14) (weight "center")))
          ((= k "overhead")
           (phase windup wf (cond ((and two quick?) (hands [0.35 0.3 0.75] 0.5 :grip [0.08 -0.2 -0.16]))
                                  (two (hands [0.35 0.7 0.6] 0.5 :grip [0.08 -0.2 -0.16]))
                                  (else (hands [-0.2 0.95 0.15] 0.8)))
             (torso (* -0.35 tw) :bend -10) (weight "back" sh) (sink (* 0.4 sk)) (%hit-step st))
           (when hold? (phase hold auto))
           (phase strike auto (if two (hands [0.35 -0.15 0.9] 0.85 :grip [0.16 -0.12 -0.16]) (hands [0.05 -0.2 0.97] 0.95))
             (torso (* 0.3 tw) :bend 24) (weight "front" (* 1.6 sh)) (sink (* 1.5 sk)))
           (phase follow auto (if two (hands [0.35 -0.6 0.7] 0.8 :grip [0.16 0 -0.16]) (hands [0.1 -0.7 0.65] 0.9))
             (torso (* 0.35 tw) :bend 32) (sink (* 1.8 sk)) (weight "center")))
          ((= k "thrust")
           (phase windup wf (if two (hands [0.2 -0.35 0.4] 0.45 :grip [0.08 -0.12 -0.04]) (hands [-0.35 -0.45 0.25] 0.45))
             (torso (* -0.9 tw)) (weight "back" sh) (sink (min 0.06 (* 0.8 sk))) (%hit-step (* 1.2 st)))
           (when hold? (phase hold auto))
           (phase strike auto (if two (hands [0.35 0 0.93] 0.75 :grip [0.16 -0.12 -0.16]) (hands [0.12 0 1] 0.98))
             (torso (* 0.7 tw) :bend 12) (weight "front" (* 1.8 sh)) (sink (* 1.2 sk)))
           (phase follow auto (if two (hands [0.35 -0.05 0.93] 0.7 :grip [0.16 -0.12 -0.16]) (hands [0.12 -0.06 1] 0.9))
             (torso (* 0.75 tw) :bend 14) (weight "center")))
          ((= k "rising")
           (phase windup wf (cond ((and two quick?) (hands [0.3 -0.55 0.65] 0.7 :grip [0.16 -0.12 -0.16]))
                                  (two (hands [0.2 -0.7 0.55] 0.6 :grip [0.16 -0.12 -0.16]))
                                  (else (hands [-0.2 -0.7 0.55] 0.8)))
             (torso (- 0 tw)) (weight "back" sh) (sink (min 0.06 (* 0.7 sk))) (%hit-step st))
           (when hold? (phase hold auto))
           (phase strike auto (cond ((and two quick?) (hands [0.3 0.15 0.85] 0.7 :grip [0.16 -0.12 -0.16]))
                                    (two (hands [0.3 0.4 0.8] 0.7 :grip [0.16 -0.12 -0.16]))
                                    (else (hands [0.1 0.4 0.85] 0.9)))
             (torso (if two (min (* 0.7 tw) 30) (* 0.7 tw)) :bend -6) (weight "front" (* 1.6 sh)) (sink (* 0.5 sk)))
           (phase follow auto (cond ((and two quick?) (hands [0.3 0.3 0.8] 0.65 :grip [0.16 -0.12 -0.16]))
                                    (two (hands [0.35 0.7 0.6] 0.5 :grip [0.08 -0.2 -0.16]))
                                    (else (hands [-0.1 0.8 0.5] 0.8)))
             (torso (if two (min tw 30) tw) :bend -10) (sink (* 0.3 sk)) (weight "center")))
          ((= k "low")
           (phase windup wf (if two (hands [0.15 -0.35 0.7] 0.6 :grip [0.16 -0.12 -0.16]) (hands [-0.85 -0.35 0.15] 0.85))
             (torso (- 0 tw)) (weight "back" sh) (sink (min 0.06 (* 0.7 sk))) (%hit-step st))
           (when hold? (phase hold auto))
           (phase strike auto (if two (hands [0.35 -0.55 0.75] 0.8 :grip [0.24 0 -0.16]) (hands [0.3 -0.55 0.8] 0.95))
             (torso (if two (min (* 0.8 tw) 30) (* 0.8 tw)) :bend 22) (weight "front" (* 1.6 sh)) (sink (min 0.24 (* 2.2 sk))))
           (phase follow auto (if two (hands [0.45 -0.65 0.6] 0.7 :grip [0.16 0 -0.16]) (hands [0.75 -0.6 0.4] 0.85))
             (torso tw :bend 24) (sink (min 0.22 (* 2 sk))) (weight "center"))))
    nil))

(defun archetype (kind)
  "(archetype \"slash\") inside defaction: writes every phase of a known action shape, sized to the action's weight class: \"slash\" (a level cut across the body), \"overhead\" (a cut from above), \"thrust\" (a stab), \"rising\" (a cut from below), \"low\" (a level cut at the knees), \"backstep\" (a dodge backwards), \"stagger\" (the body taking a hit from the front). It is the fastest way to a new action: write the one line, look at it, then replace it with phases of your own (3.7 of GOAL.md prints what each one writes). (combo \"slash\" \"thrust\") chains attack shapes into one action."
  (unless %act
    (%fail "archetype: there is no action being defined"
           "(defaction my_cut (:class \"medium\") (archetype \"slash\"))"))
  (let* ((who (get %act :who))
         (k (%want-one who "archetype" kind (archetypes)))
         (c (get %act :c))
         (tw (get c :turn 34))
         (sk (get c :sink 0.08))
         (st (get c :stride 0.2))
         (sh (get c :shift 0.05))
         (two (= (get %act :grip) 2)))
    (unless (empty? (get %act :phases))
      (%fail (format #f "~S: (archetype ~S) writes the whole action, and this one already has phases" who k)
             "use the archetype alone, or write the phases yourself"))
    (set! %act (assoc %act :kind (get %archetypes k)))
    (phase ready)
    (cond ((= (get %archetypes k) "attack")
           (%hit-phases k 0 #f))
          ((= k "backstep")
           (phase dip auto (sink (* 2 sk)) (torso -20 :bend 16) (weight "front" sh))
           (phase burst auto (stride (- 0 (get c :hop 0.8)) :feet "both") (sink sk) (torso -20 :bend 4) (weight "center"))
           (phase land auto (sink (* 2.2 sk)) (torso -20 :bend 14)))
          (else
           (phase impact auto (if two (hands [0.35 -0.4 0.6] 0.55 :grip [0.24 -0.06 -0.05]) (hands [-0.6 -0.2 0.5] 0.7)) (torso -10 :bend -14) (weight "back" (* 1.5 sh)) (sink (* 0.6 sk)))
           (phase reel auto (stride (if (> st 0) (* -1.2 st) -0.16)) (torso -14 :bend -4) (sink (* 1.4 sk)) (weight "center"))))
    (phase recover auto)
    nil))

(defun combo (&rest kinds)
  "(combo \"slash\" \"thrust\" \"overhead\") inside defaction: a chain of attacks as ONE action, two to four of the attack shapes of (archetypes). Every hit has its windup, strike and carry-through with its own hit_on and hit_off; only the first hit holds, and a later hit winds up for ten frames or more, because the arm comes all the way back. The feet take turns: the first hit steps in, the next brings the rear foot up, the one after steps again, so the chain walks forward. The carry-through of every hit but the last fires chain_ok (the game may ask for the next hit there), and the one recovery at the end fires cancel_ok. A chain of your own is written the same way: after (phase follow ...) write (phase windup ...) again."
  (unless %act
    (%fail "combo: there is no action being defined"
           "(defaction my_chain (:class \"medium\") (combo \"slash\" \"thrust\"))"))
  (let* ((who (get %act :who))
         (ks (if (and (= (length kinds) 1) (seq? (first kinds))) (first kinds) kinds))
         (attacks (vec (filter (lambda (k) (= (get %archetypes k) "attack")) (archetypes))))
         (n (length ks))
         (i 0))
    (when (or (< n 2) (> n 4))
      (%fail (format #f "~S: a chain has two to four hits, got ~S" who n)
             "(combo \"slash\" \"thrust\"); one hit alone is (archetype \"slash\"). Every hit's snap costs points in the engine's check, so a longer chain does not pass as one clip: make two actions, and let the game play the second when the first fires chain_ok or cancel_ok"))
    (unless (empty? (get %act :phases))
      (%fail (format #f "~S: (combo ...) writes the whole action, and this one already has phases" who)
             "use combo alone, or write the phases yourself: after (phase follow ...) a new (phase windup ...) starts the next hit"))
    (set! %act (assoc %act :kind "attack"))
    (phase ready)
    (dolist (k ks)
      (%hit-phases (%want-one who "combo" k attacks) i (< (+ i 1) n))
      (set! i (+ i 1)))
    (phase recover auto)
    nil))

;; ---- actions made by program: action*, and sweep to find the numbers ------------------------------

(defun action* (nm opts body)
  "(action* \"cut_2\" {:class \"medium\"} (lambda () (phase ready) (phase windup auto ...) ...)) is defaction with the name and the options evaluated, for making actions in a loop or from a function of your own. It defines the clip under that name and returns the definition's summary."
  (let* ((label (%text 'action* "the action's name (the first thing after action*)" nm))
         (sym (string->symbol label))
         (who (str "action* " label)))
    (unless (map? opts)
      (%fail (format #f "~S: the options are a map, {:class \"medium\"} or {}, got ~S" who (%short opts))))
    (%free-name 'action* sym "clip")
    (let ((value (%action-build sym nil (%norm who opts) body)))
      (eval (list 'define sym (list 'quote value)))
      (%clip-defined value))))

(defun %grid (who grid)
  ;; every combination of a grid's values: {:a [1 2] :b [5]} -> [{:a 1 :b 5} {:a 2 :b 5}]
  (unless (map? grid)
    (%fail (format #f "~S: the grid is a map of a name to the values to try, {:stride [0.1 0.2 0.3]}, got ~S" who (%short grid))))
  (let ((rows [{}]))
    (dolist (k (keys grid))
      (let ((vals (get grid k)) (next []))
        (unless (and (seq? vals) (not (empty? vals)))
          (%fail (format #f "~S: ~S needs a list of values to try, {:~S [0.1 0.2 0.3]}, got ~S" who (name k) (name k) (%short vals))))
        (dolist (r rows)
          (dolist (v vals)
            (set! next (append next [(assoc r k v)]))))
        (set! rows next)))
    rows))

(defun %sweep-check (value rigs)
  ;; the engine's verdict on one candidate, on every rig asked for: pass on all, the lowest score, every fail
  (let ((pass #t) (score nil) (fails []))
    (dolist (rg (if (empty? rigs) [nil] rigs))
      (let ((r (engine "anim.check" (if rg (assoc value :rig rg) value))))
        (unless (= (get r :pass) #t)
          (set! pass #f))
        (set! score (if (nil? score) (get r :score 0) (min score (get r :score 0))))
        (dolist (f (get r :fails []))
          (set! fails (append fails [(if rg (str rg ": " f) f)])))))
    {:pass pass :score score :fails (vec fails)}))

(defun sweep (nm opts grid build &keys more)
  "(sweep \"my_cut\" {:class \"medium\"} {:stride [0.1 0.2 0.3] :sink [0.06 0.1]} (lambda (p) (phase ready) ... (stride (get p :stride)) ...)) finds numbers instead of guessing them: it builds the action once for every combination of the grid's values, asks the engine to check each, and DEFINES the action under the name with the best combination (the ones that pass first, then the highest score). It returns {:defined :tried :passed :kept (the numbers it kept) :pass :score :fails :rows [...]}, the rows best first. Option :rigs [\"mannequin\" \"mannequin_stocky\"] checks every candidate on each rig: it passes when it passes on all, and its score is the lowest. At most 48 combinations."
  (let* ((label (%text 'sweep "the action's name (the first thing after sweep)" nm))
         (sym (string->symbol label))
         (who (str "sweep " label))
         (o (%check-keys who (%norm who more) ["rigs"]))
         (rigs (get o :rigs []))
         (combos (%grid who grid))
         (rows [])
         (errors []))
    (unless (map? opts)
      (%fail (format #f "~S: the options are a map, {:class \"medium\"} or {}, got ~S" who (%short opts))))
    (unless (and (seq? rigs) (every? string? rigs))
      (%fail (format #f "~S: :rigs is a list of rig names, got ~S" who (%short rigs))))
    (%free-name 'sweep sym "clip")
    (when (> (length combos) 48)
      (%fail (format #f "~S: the grid has ~S combinations, and a sweep tries at most 48" who (length combos))
             "give fewer values, or sweep one or two numbers at a time and keep the best before the next"))
    (dolist (p combos)
      (try
        (let* ((value (%action-build sym nil (%norm who opts) (lambda () (build p))))
               (r (%sweep-check value rigs)))
          (set! rows (append rows [(assoc r :params p)])))
        (catch e
          ;; a mistake in the action is one failed row; anything else (the engine is gone) stops the sweep
          (if (= (get e :kind) "value")
              (begin
                (set! errors (append errors [(get e :message)]))
                (set! rows (append rows [{:params p :pass #f :score -1 :fails [(str "not built: " (get e :message))]}])))
              (raise e)))))
    (set! rows (sort-by (lambda (r) (- 0 (+ (if (get r :pass) 1000 0) (get r :score 0)))) rows))
    (let ((top (first rows)))
      (when (< (get top :score) 0)
        (%fail (format #f "~S: no combination could be built. The first one failed with: ~S" who (first errors))
               "fix the action itself first, with one set of numbers, then sweep"))
      ;; the best one is built once more, so that the notes of ITS definition are the ones kept
      (let ((value (%action-build sym nil (%norm who opts) (lambda () (build (get top :params))))))
        (eval (list 'define sym (list 'quote value)))
        (let ((summary (%clip-defined value)))
          (merge summary
                 {:tried (length rows) :passed (count (lambda (r) (get r :pass)) rows) :kept (get top :params)
                  :pass (get top :pass) :score (get top :score) :fails (get top :fails) :rows (vec rows)}))))))

;; ---- defmove: a move spec for the physics animator -----------------------------------------------

(define %move-keys ["body" "body_params" "hitstop" "victim" "chain" "persona" "class" "core" "onsets"])
(define %goal-keys ["weapon_tip" "weapon_dir" "pelvis" "foot_l" "foot_r" "hand_l" "weapon_via"])
(define %coil-beats ["windup" "hold" "delay" "cock" "anticipation" "coil"])

(defun %number-map (who m ranges)
  ;; ranges: a list of [key lo hi]; every key of m must be listed
  (%check-keys who m (map first ranges))
  (let ((out {}))
    (dolist (k (keys m))
      (let ((r (find (lambda (x) (= (first x) (name k))) ranges)))
        (set! out (assoc out (name k) (%want-range who (name k) (get m k) (second r) (third r))))))
    out))

(defun %body-params (who v)
  (%number-map (str who " :body_params") (%norm (str who " :body_params") v)
               '(["height_m" 0.5 8.0] ["mass_kg" 1 100000] ["strength" 0.2 5.0] ["shoulders" 0.6 1.6])))

(defun %persona (who v)
  (let ((m (%norm (str who " persona") v)) (out {}))
    (%check-keys (str who " persona") m ["aggression" "recklessness" "rot" "dead_arm" "limp" "tempo"])
    (dolist (k (keys m))
      (let ((key (name k)) (x (get m k)))
        (set! out (assoc out key
                         (cond ((= key "dead_arm") (%want-bool (str who " persona") key x))
                               ((= key "tempo") (%want-range (str who " persona") key x 0.5 2.0))
                               (else (%want-range (str who " persona") key x 0 1)))))))
    out))

(defun %body-height? (s)
  ;; the engine reads the height from the digits after the last _h, as in mannequin_h180
  (let ((parts (string-split s "_h")))
    (and (> (length parts) 1) (number? (string->number (last parts))))))

(defun %move-options (who m)
  (%check-keys who m %move-keys)
  (let ((out {}))
    (dolist (k (keys m))
      (let* ((key (name k)) (v (get m k)))
        (set! out (assoc out key
                         (cond ((= key "body") (%text who "body" v))
                               ((= key "body_params") (%body-params who v))
                               ((= key "hitstop") (%want-int who key v 0 8))
                               ((= key "victim") (%want-vec3 who key v))
                               ((= key "chain") (%want-range who key v 0 4))
                               ((= key "persona") (%persona who v))
                               ((= key "class") (%want-one who "class" v ["quick" "heavy" "delayed" "combo"]))
                               ((= key "core") (%want-one who "core" v ["kinematic" "physics"]))
                               ((= key "onsets")
                                (unless (and (seq? v) (every? number? v))
                                  (%fail (format #f "~S: :onsets must be a list of numbers, got ~S" who (%short v))))
                                (vec v))
                               (else v))))))
    out))

(defun %in-move (word)
  (unless %move
    (%fail (format #f "~S: there is no move being defined" word)
           "this word goes inside (defmove name (:body \"mannequin_h180\") (weapon ...) (windup 22) (strike 5) (recover 32))"))
  (get %move :who))

(defun weapon (&rest args)
  "(weapon :kind \"greatsword\" :mass_kg 30 :len_m 1.6 :hands 2) inside defmove: the weapon. Every move needs one. :hands is 1 or 2."
  (let* ((who (str (%in-move 'weapon) ", weapon"))
         (o (%check-keys who (apply %opts args) ["kind" "mass_kg" "len_m" "hands"]))
         (out {}))
    (when (get %move :weapon)
      (%fail (format #f "~S: a move has one weapon and it is already given" who)))
    (dolist (k (keys o))
      (let ((key (name k)) (v (get o k)))
        (set! out (assoc out key
                         (cond ((= key "kind") (%text who "kind" v))
                               ((= key "mass_kg") (%want-range who key v 0.2 200))
                               ((= key "len_m") (%want-range who key v 0.3 4.0))
                               (else (%want-int who key v 1 2)))))))
    (set! (-> %move weapon) out)
    nil))

(defun move-beat (nm frames &rest args)
  "(move-beat name frames :weapon_tip [x y z] ...) inside defmove: one beat, lasting a whole number of frames at 30 a second, with the goals its END must reach: :weapon_tip :weapon_dir :pelvis :foot_l :foot_r :hand_l :weapon_via. The engine reads meaning from the name: windup hold delay cock anticipation coil wind up; strike* flail* lunge active hit; follow carries through; anything else returns to guard. Two beats may have the same name; the goals are then written on ONE of them, and the engine uses them at the end of every beat of that name. The words windup, hold, strike, follow, recover and the rest are this with the name filled in."
  (unless %move
    (%fail "move-beat: there is no move being defined"
           "beats of a move go inside (defmove name (...) (weapon ...) (windup 22) ...). Inside defclip a beat starts with its frame: (beat 0 \"name\" ...)"))
  (let* ((label (%text (get %move :who) "the beat's name" nm))
         (who (str (get %move :who) ", beat " label))
         (n (%want-int who "the frame count (the number right after the beat's name)" frames 1 600))
         (goals (%check-keys who (apply %opts args) %goal-keys))
         (g {:beat label}))
    (dolist (k (keys goals))
      (set! g (assoc g (name k) (%want-vec3 who (name k) (get goals k)))))
    ;; the engine gives a beat the FIRST goal entry that carries its name, so one name has one set of goals
    (when (and (> (length g) 1) (any? (lambda (x) (= (get x :beat) label)) (get %move :goals)))
      (%fail (format #f "~S: goals are given to two beats named ~S, and the engine matches goals by the beat's name: it would use the first set for both beats and ignore this one" who label)
             (format #f "write the goals on one of the beats named ~S (every beat of that name gets them), or give this beat a name of its own, for example (move-beat \"~S2\" ~A ...)" label label n)))
    (set! (-> %move beats) (append (get %move :beats) [{:name label :frames n}]))
    (when (> (length g) 1)
      (set! (-> %move goals) (append (get %move :goals) [g])))
    nil))

(defun windup (frames &rest goals) "(windup frames goal...) inside defmove: the wind-up beat. See move-beat." (apply move-beat "windup" frames goals))
(defun hold (frames &rest goals) "(hold frames goal...) inside defmove: a still hold at the top of the wind-up. See move-beat. (In a clip, a role is held with (pin role) and a beat lingers with :hold frames.)" (apply move-beat "hold" frames goals))
(defun delay (frames &rest goals) "(delay frames goal...) inside defmove: a held delay before the strike; it makes the move's class delayed. See move-beat." (apply move-beat "delay" frames goals))
(defun cock (frames &rest goals) "(cock frames goal...) inside defmove: a wind-up beat. See move-beat." (apply move-beat "cock" frames goals))
(defun anticipation (frames &rest goals) "(anticipation frames goal...) inside defmove: a wind-up beat. See move-beat." (apply move-beat "anticipation" frames goals))
(defun coil (frames &rest goals) "(coil frames goal...) inside defmove: a wind-up beat. See move-beat." (apply move-beat "coil" frames goals))
(defun strike (frames &rest goals) "(strike frames goal...) inside defmove: the hit. See move-beat." (apply move-beat "strike" frames goals))
(defun flail (frames &rest goals) "(flail frames goal...) inside defmove: a wild hit; it makes the move's class combo. See move-beat." (apply move-beat "flail" frames goals))
(defun lunge (frames &rest goals) "(lunge frames goal...) inside defmove: a hit. See move-beat." (apply move-beat "lunge" frames goals))
(defun active (frames &rest goals) "(active frames goal...) inside defmove: a hit. See move-beat." (apply move-beat "active" frames goals))
(defun follow (frames &rest goals) "(follow frames goal...) inside defmove: the carry-through after the hit. See move-beat." (apply move-beat "follow" frames goals))
(defun recover (frames &rest goals) "(recover frames goal...) inside defmove: the return to guard. See move-beat." (apply move-beat "recover" frames goals))
(defun stumble (frames &rest goals) "(stumble frames goal...) inside defmove: a guard beat. See move-beat." (apply move-beat "stumble" frames goals))

(defun all-but (&rest names)
  "(all-but \"strike\" ...) as the :plant of a stance: every beat except these."
  {:all-but (map (lambda (n) (%text 'all-but "a beat name" n)) names)})

(defun stance* (&rest args)
  "(stance* :feet \"wide\" :plant :all) is stance with every argument evaluated."
  (let* ((who (str (%in-move 'stance) ", stance"))
         (o (%check-keys who (apply %opts args) ["feet" "plant"]))
         (out {}))
    (when (get %move :stance)
      (%fail (format #f "~S: the stance is already given" who)))
    (when (has-key? o :feet)
      (set! out (assoc out :feet (%want-one who "feet" (get o :feet) ["normal" "wide" "narrow"]))))
    (when (has-key? o :plant)
      (let ((p (get o :plant)))
        (unless (or (= p :all) (= p "all") (and (map? p) (has-key? p :all-but)) (seq? p))
          (%fail (format #f "~S: :plant must be all, (all-but \"strike\") or a list of beat names, got ~S" who (%short p))))
        (set! out (assoc out :plant p))))
    (set! (-> %move stance) out)
    nil))

(defun %stance-args (args)
  ;; the bare word all after :plant means every beat
  (let ((out '()) (prev nil))
    (dolist (a args)
      (set! out (cons (if (and (= prev :plant) (= a 'all)) :all a) out))
      (set! prev a))
    (reverse out)))

(defmacro stance (&rest args)
  "(stance :feet \"wide\" :plant all) inside defmove: how the feet stand (normal, wide, narrow) and in which beats they stay planted: all, (all-but \"strike\"), or a list of beat names."
  `(stance* ,@(%stance-args args)))

(defun style (&rest args)
  "(style :exaggeration 1.2 :commitment 0.9) inside defmove: how large (0..3) and how committed (0..1.5) the move reads."
  (let ((who (str (%in-move 'style) ", style")))
    (when (get %move :style)
      (%fail (format #f "~S: the style is already given" who)))
    (set! (-> %move style) (%number-map who (apply %opts args) '(["exaggeration" 0 3] ["commitment" 0 1.5])))
    nil))

(defun persona (&rest args)
  "(persona :aggression 0.8 :recklessness 0.3 :rot 0 :dead_arm #f :limp 0 :tempo 1.0) inside defmove: who is fighting. Numbers 0..1; tempo 0.5..2 (above 1 is slower)."
  (let ((who (%in-move 'persona)))
    (when (has-key? (get %move :opts) :persona)
      (%fail (format #f "~S: the persona is already given" who)))
    (set! (-> %move opts) (assoc (get %move :opts) :persona (%persona who (apply %opts args))))
    nil))

(defun body-params (&rest args)
  "(body-params :height_m 1.8 :mass_kg 75 :strength 1.0 :shoulders 1.0) inside defmove: the fighter's build."
  (let ((who (%in-move 'body-params)))
    (when (has-key? (get %move :opts) :body_params)
      (%fail (format #f "~S: the body params are already given" who)))
    (set! (-> %move opts) (assoc (get %move :opts) :body_params (%body-params who (apply %opts args))))
    nil))

(defun %strike-beat? (nm)
  (or (string-starts-with? nm "strike") (string-starts-with? nm "flail") (= nm "lunge") (= nm "active")))

(defun %move-finish (about)
  (let* ((who (get %move :who))
         (o (get %move :opts))
         (w (get %move :weapon))
         (beats (get %move :beats))
         (goals (get %move :goals))
         (names (map (lambda (b) (get b :name)) beats))
         (st (get %move :stance)))
    (unless w
      (%fail (str who ": a move needs a weapon") "(weapon :kind \"sword\" :mass_kg 4 :len_m 1.0)"))
    (when (empty? beats)
      (%fail (str who ": a move needs at least one beat") "(windup 16) (hold 5) (strike 5) (follow 8) (recover 24)"))
    ;; the free hand only exists with a one-handed weapon
    (let ((two-handed (if (has-key? w :hands)
                          (>= (get w :hands) 2)
                          (or (string-contains? (get w :kind "sword") "great") (>= (get w :len_m 1.0) 1.3)))))
      (when (and *strict* two-handed (any? (lambda (g) (has-key? g :hand_l)) goals))
        (%fail (str who ": :hand_l would do nothing: this weapon is held in both hands")
               "give the weapon :hands 1, or drop the :hand_l goal. (set! *strict* #f) turns this check off")))
    ;; which beats the feet stay planted in
    (when (and st (has-key? st :plant))
      (let* ((p (get st :plant))
             (plant (cond ((or (= p :all) (= p "all")) names)
                          ((map? p)
                           (dolist (n (get p :all-but))
                             (unless (member? n names)
                               (%fail (format #f "~S, stance: (all-but ~A) names a beat this move does not have" who n) (%choices n names))))
                           (filter (lambda (n) (not (member? n (get p :all-but)))) names))
                          (else
                           (map (lambda (n)
                                  (let ((s (%text (str who ", stance") "a beat name" n)))
                                    (unless (member? s names)
                                      (%fail (format #f "~S, stance: :plant names the beat ~A, which this move does not have" who s) (%choices s names)))
                                    s))
                                p)))))
        (set! st (assoc st :plant (vec plant)))))
    (when (and *strict* (has-key? o :body) (not (%body-height? (get o :body)))
               (not (has-key? (get o :body_params {}) :height_m)))
      (%fail (format #f "~S: the body ~A does not say its height" who (get o :body))
             "the engine reads the height in cm after _h, as in \"mannequin_h180\"; or give (body-params :height_m 1.8)"))
    (unless (any? %strike-beat? names)
      (%note (if (has-key? o :core)
                 "no strike beat (strike*, flail*, lunge, active): nothing counts as the hit"
                 "no strike beat (strike*, flail*, lunge, active): the engine then uses its physics core and nothing counts as the hit")))
    (dolist (g goals)
      (when (> (length (filter (lambda (n) (= n (get g :beat))) names)) 1)
        (%note (format #f "the beats named ~S share one set of goals: the engine uses the goals written on one of them at the end of every beat of that name; give a beat a name of its own (~S2) for goals of its own" (get g :beat) (get g :beat)))))
    (dolist (n names)
      (unless (or (%strike-beat? n) (member? n %coil-beats) (member? n ["follow" "recover" "stumble" "idle"]))
        (%note (format #f "the beat ~A has a name the engine gives no special meaning: it is treated as a return to guard" n))))
    (let ((spec {:name (get %move :name)}))
      (when about (set! spec (assoc spec :about about)))
      (dolist (k ["body" "body_params"])
        (when (has-key? o k) (set! spec (assoc spec k (get o k)))))
      (set! spec (assoc spec :weapon w :beats (vec beats)))
      (unless (empty? goals) (set! spec (assoc spec :targets (vec goals))))
      (when st (set! spec (assoc spec :stance st)))
      (when (get %move :style) (set! spec (assoc spec :style (get %move :style))))
      (dolist (k ["hitstop" "victim" "chain" "persona" "class" "core" "onsets"])
        (when (has-key? o k) (set! spec (assoc spec k (get o k)))))
      {:spec spec})))

(defun %move-build (sym about opts body)
  (let* ((nm (name sym))
         (who (str "defmove " nm)))
    (%safe-name who nm)
    (set! %notes [])
    (set! %no-engine #f)
    (set! %move {:name nm :who who :opts (%move-options who opts) :weapon nil :beats [] :goals [] :stance nil :style nil})
    (let ((value nil)
          (outer %building))
      (set! %building who)
      (try
        (body)
        (set! value (%move-finish about))
        (finally
          (set! %building outer)
          (set! %move nil)))
      value)))

(defun %move-defined (mv)
  (let* ((spec (get mv :spec))
         (beats (get spec :beats))
         (out {:defined (get spec :name) :kind "move" :beats (length beats)
               :frames (+ 1 (sum (map (lambda (b) (get b :frames)) beats)))}))
    (unless (empty? %notes)
      (set! out (assoc out :notes %notes)))
    out))

(defmacro defmove (nm &rest body)
  "(defmove name \"about\" (:body \"mannequin_h180\" :class \"heavy\" ...) (weapon ...) (windup 22) (hold 6 :weapon_tip [x y z]) (strike 5 ...) (follow 10) (recover 32) (stance :feet \"wide\" :plant all) (style ...)) defines a move for the physics animator and checks every name and number in it. Beats carry their own length, so the timing reads in order. Options: :body :body_params :hitstop (0..8) :victim [x y z] :chain :persona :class (quick heavy delayed combo) :core (kinematic physics) :onsets. The move is a value: (check name), (solve name), (sheet name)."
  (unless (symbol? nm)
    (error "defmove: the first word is the move's name, as in (defmove my_lunge ...); got ~A" nm))
  (let ((parts (%split-def body)))
    `(begin
       (%free-name 'defmove ',nm "move")
       (define ,nm ,@(if (first parts) (list (first parts)) '())
         (%move-build ',nm ,(first parts) (%opts ,@(second parts)) (lambda () ,@(third parts))))
       (%move-defined ,nm))))

;; ---- the live words: send it to the engine, get numbers and a picture path back --------------------

(defun clip-file (nm)
  "(clip-file \"walk\") names a beats file the engine already has (assets/anims/walk.beats.json), for check, sheet and play."
  {:clip (%text 'clip-file "the clip's name" nm)})

(defun move-file (nm)
  "(move-file \"gs_overhead_smash\") names a move file the engine already has (assets/animator/moves/<name>.move.json), for check, solve and sheet."
  {:move (%text 'move-file "the move's name" nm)})

(defun %resolve (who x)
  ;; -> (kind params): kind is clip or move
  (cond ((and (map? x) (has-key? x :defined) (has-key? x :kind))
         (%resolve who (eval (string->symbol (get x :defined)))))
        ((and (map? x) (has-key? x :beats) (has-key? x :name)) (list "clip" x))
        ((and (map? x) (has-key? x :spec)) (list "move" x))
        ((and (map? x) (has-key? x :clip)) (list "clip" x))
        ((and (map? x) (has-key? x :move)) (list "move" x))
        ((string? x) (list "clip" {:clip x}))
        (else
         (%fail (format #f "~S: expected a clip or a move, got ~S" who (%short x))
                "give what defclip or defmove made (write its name without quotes), a clip file's name as a string, (clip-file \"name\") or (move-file \"name\")"))))

(define %fail-cures
  ;; what cures each kind of fail, as the real engine taught it: [the start of the fail, the words that must be
  ;; in it (any of them; none means every such fail), the note]
  [["still " ["pelvis" "thigh." "shin." "foot."]
    "the hips and legs never move. A breathe layer, a look_at and secondary move the chest, the arms and the head only. A standing body shifts its weight: on the main beat (target pelvis :offset [0.035 0 0] :drop 0.03 :lean -2), or (weight \"main\" 0.035) with (sink 0.03); a pose beat later takes it back"]
   ["pop " ["foot." "shin." "thigh."]
    "a foot or a leg snaps. A foot that moves needs ten frames or more, an ease of inout, and a key of its own on the beat before it moves, (planted foot.L) there, or it sets off from wherever it was last keyed. In an action put (stride ...) in the windup, not in the strike"]
   ["speed " []
    "a bone turns too far in one frame (the check fails more than 60 degrees). Give the beat more frames; ease it linear, because snap spends most of its arc in the first frame; or make the arm's arc smaller and let the body carry the rest, (torso 30)"]
   ["socket " []
    "a hand cannot reach the place it is told to hold. Keep the weapon hand nearer the middle of the body, lower its reach, or move the grip toward the other hand's own shoulder, (hands [x y z] reach :grip [0.16 -0.12 -0.16]); (sweep ...) finds a place that works"]
   ["limit " ["upperarm."]
    "an upper arm is asked past its joint limit. The shoulder does not reach behind the body or far across it: keep the hand in front of the shoulder line (z at or above 0) and turn the body instead, (torso -40)"]
   ["floor " ["foot."]
    "a foot's sole is under the floor. The engine keeps a foot that hangs loose in a step off the floor by itself, so a place was asked for under it: a :pos with y below 0, or a foot held from a moment when it was not on the floor. Give the place y 0, (target foot.L :pos [x 0 z] :plant #t), or let the foot stand under the body, (planted foot.L)"]
   ["balance " []
    "the body is off its balance. Either a foot is in the air too long (keep a step under 16 frames, and judge a clip that steps with :balance \"dynamic\"), or the hips are not over the feet that stand: (weight ...) toward the standing foot. A beat where the body is MEANT to fall says :off-balance #t"]])

(defun %fail-notes (fails)
  ;; what GOAL knows about a fail that the engine's own hint does not say. One note for each kind of fail
  (let ((out []))
    (dolist (cure %fail-cures)
      (let ((start (nth cure 0)) (words (nth cure 1)))
        (when (find (lambda (f)
                      (and (string? f) (string-starts-with? f start)
                           (or (empty? words)
                               (find (lambda (w) (find (lambda (part) (or (= part w) (string-starts-with? part w))) (string-split f " "))) words))))
                    fails)
          (set! out (append out [(nth cure 2)])))))
    out))

(defun %anim-report (r &optional clip)
  ;; the Animation Kit's check report, without the parts nobody reads first. :notes is GOAL's own part: what
  ;; the definition of this clip warned about (so that (watch (defclip ...)) does not lose it), and what GOAL
  ;; knows about a fail
  (let* ((out {:pass (get r :pass) :score (get r :score) :fails (get r :fails []) :hints (get r :hints [])
               :frames (get r :frames) :numbers (get r :numbers {})})
         (notes (append (if (and (map? clip) (has-key? clip :beats)) (%clip-notes-of (get clip :name)) [])
                        (%fail-notes (get out :fails)))))
    (unless (empty? (get r :events []))
      (set! out (assoc out :events (get r :events))))
    ;; the lessons: what their locks held back, and the fails under the lesson that forbids them. Shown only when
    ;; there is something to show
    (let ((ls (get r :lessons {})))
      (unless (and (empty? (get ls :held [])) (empty? (get ls :broken [])))
        (set! out (assoc out :lessons
                         {:held (vec (map (lambda (h) (format #f "lesson ~A ~S held ~S back ~A deg" (get h :lesson) (get h :name) (get h :bone) (get h :deg))) (get ls :held [])))
                          :broken (vec (map (lambda (b) (format #f "lesson ~A ~S: ~S" (get b :lesson) (get b :name) (get b :fail))) (get ls :broken [])))}))))
    (if (empty? notes) out (assoc out :notes (vec notes)))))

(defun timeline (x)
  "(timeline clip) shows when things happen in a clip or an action: one row for each beat, {:frame :s :beat :hold :events}, the frame it lands on, that time in seconds, its name, and the events it fires. It asks the engine nothing."
  (let* ((r (%resolve 'timeline x)))
    (unless (and (= (first r) "clip") (has-key? (second r) :beats))
      (%fail (format #f "timeline: expected a clip made by defclip or defaction, got ~S" (%short x))
             "a clip FILE has its beats in the engine; (check \"name\") shows its events"))
    (let* ((obj (get (second r) :beats)) (fps (get obj :fps 30)) (out []))
      (dolist (b (get obj :beats))
        (let ((row {:frame (get b :t) :s (%r3 (/ (get b :t) (* 1.0 fps)))}))
          (when (has-key? b :name) (set! row (assoc row :beat (get b :name))))
          (when (has-key? b :hold) (set! row (assoc row :hold (get b :hold))))
          (when (has-key? b :events) (set! row (assoc row :events (get b :events))))
          (set! out (append out [row]))))
      (vec out))))

(defun %move-report (r)
  ;; the physics animator's checks: pass, the reasons, the numbers. Its score is 0..1.
  (let ((c (get r :checks {})))
    {:pass (get c :pass) :score (get (get c :numbers {}) :score nil) :fails (get c :fails []) :numbers (get c :numbers {})}))

(defun %live-opts (who m allowed)
  ;; the options of a live word. The engine ignores a param it does not know and reads one of the wrong kind
  ;; as absent, both in silence, so only the options the method really takes pass, each of the right kind.
  (%check-keys who m allowed)
  (let ((out {}))
    (dolist (k (keys m))
      (let* ((key (name k)) (v (get m k)))
        (set! out (assoc out key
                         (cond ((member? key ["gif" "sheet" "check" "overwrite"]) (%want-bool who key v))
                               ((member? key ["rig" "out" "clip_out" "name"]) (%text who (str ":" key) v))
                               ((= key "pos") (%want-vec3 who key v))
                               ((= key "blend")
                                (unless (and (number? v) (= v (round v)) (>= v 1))
                                  (%fail (format #f "~S: :blend must be a whole number of frames, 1 or more, got ~S" who (%short v))
                                         "it is how many frames the blend into the clip lasts, as in :blend 8"))
                                (round v))
                               ((= key "norms")
                                (unless (or (string? v) (map? v))
                                  (%fail (format #f "~S: :norms must be the name of a norms table or a map, got ~S" who (%short v))))
                                v)
                               (else v))))))
    out))

(defun check (x &keys more)
  "(check clip-or-move) asks the engine to check it and writes nothing. A clip gives {:pass :score (0..100) :fails :hints :frames :numbers}; each hint names the role, the frames, the beat and the knob to turn. A move gives {:pass :score (0..1) :fails :numbers}. Options: for a clip :rig, which checks it on another rig, (check walk :rig \"mannequin_stocky\"); for a move :norms. Any other option is an error, because the engine would ignore it."
  (let* ((r (%resolve 'check x)) (m (%norm 'check more)))
    (if (= (first r) "clip")
        (%anim-report (engine "anim.check" (merge (second r) (%live-opts 'check m ["rig"]))) (second r))
        (%move-report (engine "animator.check" (merge (second r) (%live-opts "check, for a move" m ["norms"])))))))

(defun %kv (m)
  ;; a map of options -> the argument list (:key value ...) that passes them on to another word
  (let ((out '()))
    (dolist (k (keys m))
      (set! out (cons (get m k) (cons k out))))
    (reverse out)))

(defun %label (r)
  ;; what to call a clip or move in a report: r is what %resolve gave
  (let ((v (second r)))
    (cond ((has-key? v :beats) (get v :name))
          ((has-key? v :spec) (get (get v :spec) :name "move"))
          ((has-key? v :clip) (get v :clip))
          (else (get v :move)))))

(defun check-all (xs &keys more)
  "(check-all [a b c]) checks each clip or move and answers with one short row each, the failing ones first and the lowest scores before the higher: {:checked 3 :passed 2 :failed [\"b\"] :rows [{:name :pass :score :fails} ...]}. One that cannot be checked at all counts as failed, with the reason in :fails. Made for working through many animations at once. Extra options go to check."
  (unless (seq? xs)
    (%fail (format #f "check-all: expected a list of clips and moves, got ~S" (%short xs)) "(check-all [walk idle smash])"))
  (let ((rows '()) (failed '()))
    (dolist (x xs)
      (let* ((r (%resolve 'check-all x))
             (report (try (apply check x (%kv more))
                       (catch e {:pass #f :score nil :fails [(get e :message)]}))))
        (set! rows (cons {:name (%label r) :pass (get report :pass) :score (get report :score nil) :fails (get report :fails [])} rows))))
    (set! rows (sort (reverse rows)
                     (lambda (a b)
                       (cond ((and (not (get a :pass)) (get b :pass)) #t)
                             ((and (get a :pass) (not (get b :pass))) #f)
                             (else (< (or (get a :score) 0) (or (get b :score) 0)))))))
    (dolist (row rows)
      (unless (get row :pass) (set! failed (cons (get row :name) failed))))
    {:checked (length rows) :passed (- (length rows) (length failed)) :failed (vec (reverse failed)) :rows (vec rows)}))

(defun sheet (x &keys more)
  "(sheet clip-or-move) renders pictures and gives their paths with the check numbers, in one reply. A clip: {:sheet \"...sheet.png\" :pass :score :fails :hints ...}; options :gif #t for an animated GIF as well (the reply then has :gif, the GIF's path, or the engine's text \"ffmpeg failed or missing; ...\" when it could not be made), :out \"folder\" to choose where, :rig for another rig. A move: {:sheet :mp4 :clip :pass :score :fails ...}; this WRITES the solved clip file under assets/animator/clips as well; options :out \"folder\", :clip_out \"path\", :norms. Any other option is an error, because the engine would ignore it."
  (let* ((r (%resolve 'sheet x)) (m (%norm 'sheet more)))
    (if (= (first r) "clip")
        (let* ((o (%live-opts 'sheet m ["gif" "out" "rig"]))
               (reply (engine "anim.sheet" (merge {:gif #f} (second r) o)))
               (out (merge {:sheet (get reply :sheet)} (%anim-report (get reply :check {}) (second r)) {:key_frame (get reply :key_frame)})))
          (if (get o :gif #f) (assoc out :gif (get reply :gif)) out))
        (let ((reply (engine "animator.preview" (merge (second r) (%live-opts "sheet, for a move" m ["out" "clip_out" "norms"])))))
          (merge {:sheet (get reply :sheet) :mp4 (get reply :mp4) :clip (get reply :clip) :frames (get reply :frames)}
                 (%move-report reply))))))

(defun watch (x)
  "(watch form) evaluates the form and answers with the numbers and a picture path in one reply: (watch (defclip hi ...)), (watch hi), (watch (pose ...)). This is how you see what you just changed."
  (if (and (map? x) (or (has-key? x :sheet) (has-key? x :png)))
      x
      (sheet x)))

(defun %may-write (who nm overwrite)
  ;; never replace a clip file this session did not write, unless told to
  (unless (or overwrite (member? nm *saved*))
    (let ((there (try
                   (begin (engine "anim.check" {:clip nm}) #t)
                   (catch e
                     (if (= (get e :kind) "engine")
                         ;; the file is absent only when the engine says it cannot find THIS file: a clip that
                         ;; is there but names a rig whose file is missing answers "os error 2" as well
                         (let ((msg (get e :message)))
                           (not (and (string-contains? msg (str nm ".beats.json"))
                                     (or (string-contains? msg "os error 2") (string-contains? msg "cannot find") (string-contains? msg "No such file")))))
                         (raise e))))))
      (when there
        (%fail (format #f "~S: assets/anims/~S.beats.json already exists and this session did not write it" who nm)
               (format #f "(~S ~S :overwrite #t) replaces the file; or give the clip another name" who nm)))))
  nil)

(defun %save-clip (who v m)
  ;; writes a clip made by defclip through the engine, for the word `who`. m: the options of save, checked
  (let ((nm (get v :name)))
    (%may-write who nm (get m :overwrite #f))
    ;; anim.clip.save builds a GIF with every sheet unless told not to, and nobody asked for one
    (let* ((quiet (if (and (get m :sheet #f) (not (has-key? m :gif))) {:gif #f} {}))
           (reply (engine "anim.clip.save" (merge v quiet (dissoc m :overwrite))))
           (out {:path (get reply :path)}))
      ;; only now, with the file written, is it this session's own
      (unless (member? nm *saved*)
        (set! *saved* (append *saved* [nm])))
      (when (has-key? reply :check)
        (set! out (merge out (%anim-report (get reply :check) v))))
      (when (has-key? reply :sheet)
        (set! out (assoc out :sheet (get (get reply :sheet) :sheet)))
        (when (get m :gif #f)
          (set! out (assoc out :gif (get (get reply :sheet) :gif)))))
      out)))

(defun save (x &keys more)
  "(save clip) WRITES assets/anims/<name>.beats.json through the engine and checks it: {:path ... :pass :score :fails :hints ...}. It will not replace a clip file this session did not write unless you add :overwrite #t. Options: :sheet #t renders the picture sheet as well (:sheet in the reply), and :gif #t with it a GIF (:gif in the reply; none is built unless asked); :out \"folder\" for the sheet; :rig to check on another rig; :check #f to skip the check. Any other option is an error, because the engine would ignore it."
  (let* ((r (%resolve 'save x))
         (m (%live-opts 'save (%norm 'save more) ["overwrite" "check" "sheet" "gif" "rig" "out"]))
         (v (second r)))
    (unless (and (= (first r) "clip") (has-key? v :beats))
      (%fail "save: only a clip made by defclip can be saved"
             "a move is not a file the engine writes; (solve move) writes its solved clip"))
    (when (and *strict* (not (get m :sheet #f)))
      (dolist (k ["gif" "out"])
        (when (get m k #f)
          (%fail (format #f "save: :~S would do nothing here: it belongs to the picture sheet, and no sheet was asked for" k)
                 (format #f "add :sheet #t, or leave :~S out. (set! *strict* #f) turns this check off" k)))))
    (%save-clip 'save v m)))

(defun %wait-frames (n)
  ;; lets the engine run about n frames (each status call is answered in a new frame). Gives how many passed.
  (try
    (let* ((start (get (engine "engine.status" {}) :frame 0))
           (now start)
           (tries 0))
      (while (and (< (- now start) n) (< tries (* 4 n)))
        (set! now (get (engine "engine.status" {}) :frame 0))
        (set! tries (+ tries 1)))
      (- now start))
    (catch e 0)))

;; anim.play had one fault that play works round. When an engine without the fix spawns the FIRST character
;; it loads the model again, the character is rebuilt, and anim/play.rs goes on driving bones that are gone:
;; that first character stands still for ever. A character spawned after the load has settled moves
;; properly, as long as some character keeps the model loaded. So a character such an engine has just
;; spawned is swapped, about a second later, for a fresh one of the same name, while a stand-in far below
;; the floor keeps the model.
;; The fix is in the engine now: bind in src/anim/play.rs looks for the bones again when one of them no
;; longer exists. An engine that has it says so in the reply of a spawn, :rebind #t, and there is nothing
;; to work round: no swap. An older engine does not say it, and is swapped as before.

(defun %swap-player (params)
  (let ((player (get params :name "anim"))
        (again nil))
    (engine "anim.play" (merge params {:name "%goal-stand-in" :pos [0 -500 0]}))
    (try
      (engine "anim.play" {:name player :stop #t})
      (set! again (engine "anim.play" params))
      (finally (engine "anim.play" {:name "%goal-stand-in" :stop #t})))
    again))

(defstate %swap-later (player)
  ;; inside the engine a form cannot wait for frames, so a process does the waiting. When it wakes it acts
  ;; only if it is still the swap its player waits for (a stop, or a later spawn, takes that away), and it
  ;; plays what the player is to show NOW, which a later play may have changed.
  :code (behavior (player token)
          (dotimes (i 60) (suspend))
          (when (= (get %swaps player nil) token)
            (set! %swaps (dissoc %swaps player))
            (when (has-key? %wanted player)
              (%swap-player (get %wanted player))))))

(defun %start-player (params)
  (let* ((player (get params :name "anim"))
         (reply (engine "anim.play" params)))
    ;; What a swap that is still waiting must play: the newest clip, at the place and on the rig the character
    ;; was SPAWNED with. The engine reads :pos and :rig only for a new character, so for one that is already
    ;; there the swap keeps the first ones, whatever this play was given (play says so in its :note).
    (set! %wanted (assoc %wanted player
                         (if (has-key? reply :switched)
                             (merge (dissoc (dissoc params :pos) :rig)
                                    (select-keys (get %wanted player {}) [:pos :rig]))
                             params)))
    (cond ((or (has-key? reply :switched) (not *swap-first*) (get reply :rebind #f)) reply)
          ((%host-ticks?)
           (set! %swap-count (+ %swap-count 1))
           (set! %swaps (assoc %swaps player %swap-count))
           (process-spawn %swap-later player %swap-count)
           reply)
          (else
           (%wait-frames 60)
           (%swap-player params)))))

(defun %live-forget (player)
  ;; a player shows one clip at a time: whatever was live on it is live no longer
  (let ((keep {}))
    (dolist (k (keys *live*))
      (unless (= (get *live* k) player)
        (set! keep (assoc keep k (get *live* k)))))
    (set! *live* keep)
    nil))

(defun play (x &keys more)
  "(play clip) shows a clip on a character in the running engine. A clip made by defclip is saved first (see save), and from then on it is live: define it again and the engine shows the change within half a second. Options: :pos [x y z] (where a NEW character stands), :blend frames (a whole number), :name \"anim\" (the player; one character per name), :rig (the rig of a NEW character), :overwrite #t, and :sheet #t, which renders the picture sheet as well, so one call shows the result both ways (:sheet in the reply; :gif #t with it for a GIF). Gives {:playing :player :frames :pass :score :fails :hints}, and a :note when an option could not do what it says: the engine ignores :rig and :pos for a player that is already there, and :pass and :score are those of the clip's own rig."
  (let* ((r (%resolve 'play x))
         (m (%live-opts 'play (%norm 'play more) ["name" "rig" "pos" "blend" "overwrite" "sheet" "gif"]))
         (v (second r)))
    (unless (= (first r) "clip")
      (%fail "play: only Animation Kit clips play in the engine" "a move is solved and looked at with (sheet move), which writes pictures and an mp4"))
    (when (and *strict* (get m :gif #f) (not (get m :sheet #f)))
      (%fail "play: :gif would do nothing here: it belongs to the picture sheet, and no sheet was asked for"
             "add :sheet #t, or leave :gif out. (set! *strict* #f) turns this check off"))
    (let* ((made (has-key? v :beats))
           (nm (if made (get v :name) (get v :clip)))
           (saved (if made (%save-clip 'play v {:overwrite (get m :overwrite #f)}) {}))
           (reply (%start-player (merge {:clip nm} (dissoc (dissoc (dissoc m :overwrite) :sheet) :gif))))
           (player (get reply :name (get m :name "anim")))
           (out {:playing nm :player player :frames (get reply :frames)})
           (notes '()))
      (%live-forget player)
      (when made
        (set! *live* (assoc *live* nm player))
        (set! out (merge out (select-keys saved [:pass :score :fails :hints :notes])))
        (let ((own (get (get v :beats) :rig "mannequin")))
          (when (and (has-key? m :rig) (!= (get m :rig) own))
            (set! notes (cons (format #f ":pass and :score are from the clip's own rig ~A, not from :rig ~A; (check ~S :rig ~A) checks it there" own (get m :rig) nm (get m :rig)) notes)))))
      (when (has-key? reply :switched)
        (dolist (k ["rig" "pos"])
          (when (has-key? m k)
            (set! notes (cons (format #f "the player ~A was already there, so the engine ignored :~S, which counts only for a new character; (stop ~A) first, then play again" player k player) notes)))))
      ;; the picture as well, when asked: the same sheet (sheet clip) gives, on the rig this play named
      (when (get m :sheet #f)
        (let ((s (engine "anim.sheet" (merge {:gif #f} (second r) (select-keys m ["gif" "rig"])))))
          (set! out (assoc out :sheet (get s :sheet)))
          (when (get m :gif #f)
            (set! out (assoc out :gif (get s :gif))))))
      (if (null? notes)
          out
          (assoc out :note (string-join (reverse notes) ". "))))))

(defun stop (&optional player)
  "(stop) (stop \"player\") removes a playing character (the player \"anim\" unless named) and ends the live link to its clips."
  (let ((p (if player (%text 'stop "the player" player) "anim")))
    ;; forget the player first: when the engine has gone it has no players left, and a swap that is still
    ;; waiting must not bring the character back
    (%live-forget p)
    (set! %wanted (dissoc %wanted p))
    (set! %swaps (dissoc %swaps p))
    (engine "anim.play" {:name p :stop #t})))

(defun events ()
  "(events) gives the clip events that fired in the engine since the last call: [{:clip :frame :event} ...]."
  (get (engine "anim.play" {:events #t}) :events []))

(defun %pose-run (opts body)
  (let* ((o (%check-keys 'pose opts ["rig" "pose" "units" "name" "png"]))
         (rig-name (if (has-key? o :rig) (%text 'pose "rig" (get o :rig)) *rig*))
         (nm (if (has-key? o :name) (%safe-name 'pose (%text 'pose "name" (get o :name))) "pose"))
         (png (get o :png (str "scripts/out/goal/" nm ".png")))
         (ts nil))
    (set! %notes [])
    (set! %no-engine #f)
    (set! %sink {:who "pose" :rig rig-name :targets {} :in-clip #f})
    (let ((outer %building))
      (set! %building "pose")
      (try
        (body)
        (set! ts (get %sink :targets))
        (finally
          (set! %building outer)
          (set! %sink nil))))
    (let ((params {:rig rig-name :name nm}))
      (when (has-key? o :pose) (set! params (assoc params :pose (%text 'pose "pose" (get o :pose)))))
      (when (has-key? o :units) (set! params (assoc params :units (%want-one 'pose "units" (get o :units) ["m" "leg"]))))
      (unless (empty? ts) (set! params (assoc params :targets ts)))
      (when png (set! params (assoc params :png (%text 'pose "png" png))))
      (let* ((reply (engine "anim.pose" params))
             (out (merge {:com (get reply :com) :balance_out_cm (get reply :balance_out_cm) :joints (get reply :joints)}
                         (%anim-report (get reply :check {})))))
        (if (has-key? reply :png) (merge {:png (get reply :png)} out) out)))))

(defmacro pose (&rest body)
  "(pose (:pose \"idle\" :rig \"mannequin\" :units \"leg\" :name \"try1\") (target hand.R :pos [0.35 1.7 -0.2]) ...) solves ONE frame and gives {:png :com :balance_out_cm :joints :pass :score :fails :hints}. It writes one picture, scripts/out/goal/<name>.png unless :png says where (:png #f for none). The option list is optional."
  (let ((parts (%split-def body)))
    `(%pose-run (%opts ,@(second parts)) (lambda () ,@(if (first parts) (cons (first parts) (third parts)) (third parts))))))

(defun solve (x &keys more)
  "(solve move) runs the physics animator on a move and WRITES the solved clip (assets/animator/clips/<name>.clip.json): {:clip :frames :hit :hitstop :ground_hit :beats :digest :pass :score :fails :numbers}. (solve \"name\") solves a move file by name. Options: :clip_out \"path\" (where the clip is written) and :norms. Any other option is an error, because the engine would ignore it."
  (let* ((r (if (string? x) (list "move" {:move x}) (%resolve 'solve x)))
         (m (%live-opts 'solve (%norm 'solve more) ["clip_out" "norms"])))
    (unless (= (first r) "move")
      (%fail "solve: only moves are solved" "a clip made by defclip is checked with (check clip) and shown with (sheet clip) or (play clip)"))
    (let ((reply (engine "animator.solve" (merge (second r) m))))
      (merge (select-keys reply [:clip :frames :hit :hitstop :ground_hit :beats :digest]) (%move-report reply)))))

(defun describe (x)
  "(describe move) gives the body the physics animator would build for a move: height, mass with the weapon, segments, joints, grammar. Writes nothing. (describe \"name\") takes a move file's name; the engine is then first asked to check that move (animator.check, which solves it once in memory and is the cheapest method that reports a missing or broken file), because animator.describe answers a name it cannot load with a default sword move and no error."
  (let ((r (if (string? x) (list "move" {:move x}) (%resolve 'describe x))))
    (unless (= (first r) "move")
      (%fail "describe: expected a move" "for a rig use (rig) or (rig \"name\")"))
    (when (has-key? (second r) :move)
      (try
        (engine "animator.check" (second r))
        (catch e
          (if (= (get e :kind) "engine")
              (%fail (format #f "describe: the move file ~S cannot be read: ~S" (get (second r) :move) (get e :message))
                     "a name stands for the file assets/animator/moves/<name>.move.json; a move made by defmove is given without quotes, (describe my_move)")
              (raise e)))))
    (engine "animator.describe" (second r))))

(defun rig (&optional rig-name)
  "(rig) (rig \"name\") asks the engine about a rig: its roles with rest positions, limb lengths, chains, contacts, sockets, and the feels, eases and spaces it knows. Asking again re-reads the rig file, so it shows an edit at once."
  (let* ((r (if rig-name (%text 'rig "the rig's name" rig-name) *rig*))
         (info (engine "rig.describe" {:rig r})))
    (set! %rigs (assoc %rigs r info))
    info))

(defun roles (&optional rig-name)
  "(roles) (roles \"name\") lists the role names a target may use on a rig (root included)."
  (append (%rig-roles (rig rig-name)) (list "root")))

;; ---- a screen face and fingers ----------------------------------------------------------------------------
;; A rig with a screen face (kata_m, kata_f) has twenty-nine small bones behind the screen: three along each
;; brow, three along each upper lid and each lower lid (inner end, middle, outer end), one for each eye, one
;; for each corner of the mouth, three along each lip, and the jaw. A face bone sits 9 cm behind its piece, so
;; one degree slides the piece 1.6 mm along the screen. The words below write those turns as offset_deg
;; targets: +x turns a piece down, +y toward the figure's left. The same rigs have a palm bone and three
;; bones in every finger; (fingers ...) turns the three.

(define %face-parts ["brows" "brow-in" "brow-out" "arch" "lids" "slant" "squint" "smile" "wide" "lip" "open" "pout"])
(define %face-sided ["brows" "brow-in" "brow-out" "arch" "lids" "slant" "squint" "smile" "wide" "lip"])

(define %faces
  {"neutral" {}
   "smile" {:smile 0.7 :squint 0.35 :brows 0.1}
   "grin" {:smile 1 :open 0.35 :squint 0.6 :brows 0.2}
   "sad" {:smile -0.8 :brow-in 0.9 :brow-out -0.3 :slant -0.6 :lids -0.2}
   "angry" {:brow-in -1 :brow-out 0.3 :slant 0.9 :squint 0.4 :smile -0.5 :wide -0.2 :lids -0.15}
   "surprised" {:brows 1 :lids 1 :open 0.6 :wide -0.3}
   "afraid" {:brows 0.6 :brow-in 0.8 :lids 1 :open 0.3 :wide 0.6 :smile -0.3}
   "disgust" {:brow-in -0.6 :squint 0.7 :lip 0.9 :smile -0.4 :slant 0.3}
   "smirk" {:smile-l 0.85 :wide-l 0.3 :squint-l 0.25 :brows-l 0.2}
   "skeptical" {:brows-l 0.9 :brow-in-r -0.6 :lids-r -0.25 :smile -0.2}
   "sleepy" {:lids -0.6 :brows -0.3 :smile -0.1}
   "focus" {:brow-in -0.6 :slant 0.5 :squint 0.3 :wide -0.1}
   "pain" {:brow-in -0.8 :squint 1 :lids -0.5 :smile -0.4 :wide 0.7 :open 0.2}
   "blink" {:lids -1}
   "wink" {:lids-l -1 :squint-l 0.6 :smile-l 0.4}
   "say-a" {:open 0.6}
   "say-o" {:open 0.45 :wide -0.8}
   "say-e" {:open 0.25 :wide 0.6}})

(defun faces ()
  "(faces) lists the faces (face \"name\") knows, each with its parts at full strength. A part goes from -1 to 1: brows (up, down), brow-in and brow-out (one end of each brow), lids (1 wide open, -1 closed), slant (1 the lids' inner ends down, an angry eye; -1 the outer ends down, a sad eye), squint (the lower lids rise), smile (-1 a frown), wide (-1 a pucker), lip (the upper lip rises), open (the jaw drops), pout (the lower lip rises), arch (the middle of each brow). A part with -l or -r at its end is for the figure's left or right side only; open and pout have no sides."
  %faces)

(defun %face-rig (who role)
  ;; a face or a hand's fingers need a rig that has them: say so when the engine can be asked
  (let ((info (if %clip (%rig-info (get %clip :rig)) nil)))
    (when (and info (not (has-key? (get info :roles {}) role)))
      (%fail (format #f "~S: the rig ~S has no ~S" who (get %clip :rig) (if (= role "brow.in.L") "face" "fingers"))
             "it takes a rig with those bones. kata_m and kata_f have them: give the clip (:rig \"kata_m\"), or (set! *rig* \"kata_m\") for everything that follows"))))

(defun %face-part? (part)
  (or (member? part %face-parts)
      (let ((n (length part)))
        (and (> n 2)
             (member? (substring part (- n 2)) ["-l" "-r"])
             (member? (substring part 0 (- n 2)) %face-sided)))))

(defun %face-part (parts part side)
  ;; a part's value for one side: the side's own entry (smile-l) wins over the entry for both sides
  (let ((own (if side (str part (if (= side "L") "-l" "-r")) nil)))
    (clamp (cond ((and own (has-key? parts own)) (get parts own))
                 ((has-key? parts part) (get parts part))
                 (else 0))
           -1 1)))

(defun %face-turns (parts)
  ;; {part value} -> {role [x y]}: how far every face bone turns, in degrees. 1 degree is 1.6 mm on the screen
  (let* ((acc {})
         (add (lambda (role dx dy)
                (let ((cur (get acc role [0 0])))
                  (set! acc (assoc acc role [(+ (nth cur 0) dx) (+ (nth cur 1) dy)])))))
         (pn (lambda (v up down) (if (>= v 0) (* v up) (* (- 0 v) down)))))
    (dolist (side ["L" "R"])
      (let* ((sy (if (= side "L") 1 -1))
             (b (%face-part parts "brows" side))
             (bi (%face-part parts "brow-in" side))
             (bo (%face-part parts "brow-out" side))
             (ar (%face-part parts "arch" side))
             (l (%face-part parts "lids" side))
             (s (%face-part parts "slant" side))
             (q (max 0 (%face-part parts "squint" side)))
             (sm (%face-part parts "smile" side))
             (w (%face-part parts "wide" side))
             (lp (%face-part parts "lip" side))
             (o (max 0 (%face-part parts "open" nil)))
             (up (pn sm -4.5 3.5))
             (out (+ (pn sm 1.6 -0.6) (pn w 3.2 -5.7))))
        ;; a brow: both ends, and the middle, which also carries the arch
        (add (str "brow.in." side) (+ (pn b -3.8 2.4) (pn bi -3.5 2.9)) 0)
        (add (str "brow.mid." side) (+ (pn b -3.8 2.4) (* 0.45 (pn bi -3.5 2.9)) (* 0.45 (pn bo -2.9 1.9)) (pn ar -2.2 1.6)) 0)
        (add (str "brow.out." side) (+ (pn b -3.8 2.4) (pn bo -2.9 1.9)) 0)
        ;; the upper lid: a slant brings one end down and the middle a little
        (add (str "lid.in." side) (+ (pn l -2.7 12.4) (if (> s 0) (* 3.2 s) 0)) 0)
        (add (str "lid.mid." side) (+ (pn l -2.7 12.4) (* 1.3 (abs s))) 0)
        (add (str "lid.out." side) (+ (pn l -2.7 12.4) (if (< s 0) (* -3.2 s) 0)) 0)
        ;; the lower lid rises most in its middle: the arch of a smiling eye
        (add (str "lid.low.in." side) (* -3.2 q) 0)
        (add (str "lid.low.mid." side) (* -5.2 q) 0)
        (add (str "lid.low.out." side) (* -3.6 q) 0)
        ;; the mouth: a corner (up is how far it rises, out how far it goes outward), and the lips half way to
        ;; it, which go part of the way with the corner
        (add (str "mouth." side) up (* sy out))
        (add (str "lip.up." side) (+ (* 0.4 up) (pn lp -1.9 1.0) (* -0.7 o)) (* sy 0.5 out))
        (add (str "lip.low." side) (* 0.3 up) (* sy 0.5 out))))
    ;; the middle of the lips and the jaw: not sided. The lower lip hangs on the jaw and goes down with it
    (let ((o (max 0 (%face-part parts "open" nil)))
          (lp (%face-part parts "lip" nil))
          (pt (%face-part parts "pout" nil)))
      (add "jaw" (* 8.3 o) 0)
      (add "lip.up" (+ (* -1.0 o) (pn lp -2.2 1.3)) 0)
      (add "lip.low" (pn pt -2.0 1.2) 0))
    acc))

(defun %gaze-want (who g)
  (unless (and (seq? g) (= (length g) 2) (number? (nth g 0)) (number? (nth g 1)))
    (%fail (format #f "~S: the gaze is two numbers, [x y], and this is ~A" who g)
           "x is toward the figure's left, y up, each from -1 to 1: [0 0] looks straight ahead, [0.5 -0.3] left and a little down"))
  [(%want-range who "the gaze's x" (nth g 0) -1 1) (%want-range who "the gaze's y" (nth g 1) -1 1)])

(defun %gaze-put (who g)
  (let ((turn [(%r3 (* -3.0 (nth g 1))) (%r3 (* 4.2 (nth g 0))) 0]))
    (%body-put who "eye.L" :offset_deg turn)
    (%body-put who "eye.R" :offset_deg turn)
    nil))

(defun %face-read (who args parts gaze)
  ;; reads what stands after face: names of faces, each with a strength or without, then parts by name.
  ;; Returns [parts gaze]. A part given by name replaces what the named faces said for it
  (cond ((empty? args) [parts gaze])
        ((string? (first args))
         (let* ((nm (first args))
                (more (rest args))
                (has-k (and (not (empty? more)) (number? (first more))))
                (k (if has-k (first more) 1)))
           (unless (has-key? %faces nm)
             (%fail (format #f "~S: there is no face named ~A" who nm)
                    (format #f "the faces: ~A. (faces) lists them with their parts; parts can also be given by name, (face :smile 0.5 :brows 0.3)" (map name (keys %faces)))))
           (%want-range who (format #f "the strength of ~S" nm) k 0 1.5)
           (dolist (pk (keys (get %faces nm)))
             (set! parts (assoc parts (name pk) (+ (get parts (name pk) 0) (* k (get (get %faces nm) pk))))))
           (%face-read who (if has-k (rest more) more) parts gaze)))
        ((keyword? (first args))
         (let ((part (name (first args)))
               (more (rest args)))
           (when (empty? more)
             (%fail (format #f "~S: :~S has no value after it" who part) "a part is followed by its amount, (face :smile 0.5)"))
           (cond ((= part "gaze") (%face-read who (rest more) parts (%gaze-want who (first more))))
                 ((%face-part? part)
                  (%face-read who (rest more) (assoc parts part (%want-range who (str ":" part) (first more) -1 1)) gaze))
                 (else
                  (%fail (format #f "~S: there is no part :~S" who part)
                         (format #f "the parts: ~A and gaze; all but open and pout also with -l or -r at the end, for one side (:smile-l 0.8)" %face-parts))))))
        (else
         (%fail (format #f "~S: ~A is neither a face's name nor a part" who (first args))
                "write (face \"smile\"), (face \"smile\" 0.5) for half of it, or parts by name: (face :smile 0.5 :brows 0.3)"))))

(defun face (&rest args)
  "(face \"smile\") (face \"smile\" 0.5) (face \"angry\" 0.4 \"smirk\" 0.6) (face :smile 0.5 :brows 0.3 :gaze [0.4 0]) in a beat or a phase, on a rig with a screen face (kata_m, kata_f): the whole face at this beat. A name is one of (faces), at full strength or at the strength that follows it; several names add up. A part by name (:smile 0.5) replaces what the names said for it: brows, brow-in, brow-out, arch, lids, slant, squint, smile, wide, lip, open, pout, each from -1 to 1, and all but open and pout with -l or -r at the end for one side only (:smile-l 0.8 is a smirk on the figure's left). What is left out is neutral: (face) alone clears the face. :gaze [x y] moves the eyes too; without it the eyes stay as they were. For small moves on top of a face use (lids ...), (gaze ...): they change only their own part."
  (%face-rig 'face "brow.in.L")
  (let* ((r (%face-read "face" args {} nil))
         (turns (%face-turns (nth r 0))))
    (dolist (rk (keys turns))
      (let ((t (get turns rk)))
        (%body-put 'face (name rk) :offset_deg [(%r3 (nth t 0)) (%r3 (nth t 1)) 0])))
    (when (nth r 1)
      (%gaze-put 'face (nth r 1)))
    nil))

(defun gaze (x &optional y)
  "(gaze 0.5 -0.2) in a beat or a phase, on a rig with a screen face: where the eyes look, each number from -1 to 1. +x is toward the figure's left, +y up; (gaze 0) or (gaze 0 0) looks straight ahead. Only the eyes move; turn the head with a target on it. Eyes dart: give the beat two or three frames."
  (%face-rig 'gaze "brow.in.L")
  (%gaze-put 'gaze (%gaze-want "gaze" [x (if (nil? y) 0 y)])))

(defun lids (v)
  "(lids -1) in a beat or a phase, on a rig with a screen face: the upper lids. -1 closed, 0 as they rest, 1 wide open. It sets the lids only, so the face given before stays: (after 2 \"shut\" (lids -1)) (after 3 \"open\" (lids 0)) is a blink in the middle of any face."
  (%face-rig 'lids "brow.in.L")
  (let* ((l (%want-range "lids" "the amount (the first thing after lids)" v -1 1))
         (x (%r3 (if (>= l 0) (* l -2.7) (* l -12.4)))))
    (dolist (r ["lid.in.L" "lid.mid.L" "lid.out.L" "lid.in.R" "lid.mid.R" "lid.out.R"])
      (%body-put 'lids r :offset_deg [x 0 0]))
    nil))

(define %finger-shapes
  ;; the curl of thumb, index, middle, ring and little finger (0 the resting finger, 1 fully closed), and the spread
  {"relax" [[0 0 0 0 0] 0]
   "open" [[-0.1 -0.12 -0.12 -0.12 -0.12] 0.9]
   "flat" [[-0.1 -0.12 -0.12 -0.12 -0.12] -0.4]
   "fist" [[0.8 1 1 1 1] -0.2]
   "grip" [[0.65 0.8 0.8 0.8 0.8] -0.1]
   "point" [[0.75 -0.1 1 1 1] 0]
   "pinch" [[0.55 0.55 0.1 0 0] 0.2]
   "claw" [[0.3 0.45 0.45 0.45 0.45] 0.8]})

(defun %finger-put (who side curls spread)
  ;; a finger closes about the hand's front-to-back axis (z), toward the palm: that is -z on the left hand and
  ;; +z on the right. The thumb folds across the fingers: mostly round the hand's long axis (y). The spread fans
  ;; the first joints about x
  (let ((sz (if (= side "L") -1 1))
        (names ["thumb" "index" "middle" "ring" "pinky"])
        (fan [0 -9 -2 5 11])
        (bend [75 95 60])
        (wrap [32 20 25]))
    (dolist (i [0 1 2 3 4])
      (let ((c (nth curls i)))
        (dolist (j [0 1 2])
          (%body-put who (str "digit." (nth names i) "." (+ j 1) "." side) :offset_deg
                     (if (= i 0)
                         [(%r3 (* c (nth [17 0 0] j))) (%r3 (* sz c (nth wrap j))) (%r3 (* sz c (nth [18 5 5] j)))]
                         [(if (= j 0) (%r3 (* spread (nth fan i))) 0) 0 (%r3 (* sz c (nth bend j)))])))))
    nil))

(defun fingers (side &rest args)
  "(fingers \"R\" \"fist\") (fingers \"both\" \"open\") (fingers \"L\" :curl [0.5 1 1 1 1] :spread 0.2) in a beat or a phase, on a rig with fingers (kata_m, kata_f): the shape of a hand. The side is \"L\", \"R\" or \"both\". The shapes: relax (as the hand rests), open, flat, fist, grip, point, pinch, claw. Or by numbers: :curl is one number for all or five, for the thumb, the index, the middle, the ring and the little finger: 0 is the resting finger, 1 fully closed, down to -0.2 straightens it; :spread goes from -1 (closed up) to 1 (fanned). A shape and numbers together: the numbers replace that part of the shape."
  (%face-rig 'fingers "digit.index.1.L")
  (let* ((sd (%want-one "fingers" "the side (the first thing after fingers)" side ["L" "R" "both"]))
         (shape (if (and (not (empty? args)) (string? (first args))) (first args) "relax"))
         (more (if (and (not (empty? args)) (string? (first args))) (rest args) args))
         (o (%check-keys "fingers" (apply %opts more) ["curl" "spread"])))
    (unless (has-key? %finger-shapes shape)
      (%fail (format #f "fingers: there is no shape named ~A" shape)
             (format #f "the shapes: ~A. Or give numbers: (fingers \"R\" :curl [0.5 1 1 1 1] :spread 0.2)" (map name (keys %finger-shapes)))))
    (let* ((base (get %finger-shapes shape))
           (cv (if (has-key? o :curl) (get o :curl) (nth base 0)))
           (curls (if (number? cv) [cv cv cv cv cv] cv))
           (spread (if (has-key? o :spread) (get o :spread) (nth base 1))))
      (unless (and (seq? curls) (= (length curls) 5))
        (%fail (format #f "fingers: :curl is one number or five, and this is ~A" cv)
               "five numbers stand for the thumb, the index, the middle, the ring and the little finger: [0.5 1 1 1 1]"))
      (dolist (c curls)
        (%want-range "fingers" "a curl" c -0.2 1))
      (%want-range "fingers" ":spread" spread -1 1)
      (dolist (s (if (= sd "both") ["L" "R"] [sd]))
        (%finger-put 'fingers s curls spread))
      nil)))

;; ---- lessons, the Crucible, joint-mods ------------------------------------------------------------------
;; A LESSON is one bad habit of made-up motion, written down once and locked out of the engine's solver for
;; good: an elbow that bends backward, a wrist that spins through the forearm, a planted foot that creeps, a
;; hand like a rake, a figure as still as a photograph. Each lesson is one small file in assets/lessons/; the
;; engine reads them itself and holds every clip and every live joint-mod to them. These words show the
;; lessons and add to them.
;; The CRUCIBLE makes a rig follow a reference motion (tai chi, kung fu, ballet) to see what breaks; what
;; breaks becomes the next lesson.
;; A JOINT-MOD turns a joint of a figure while it plays: a head that looks at someone, a hand that reaches.

(defun %name-of (x)
  (if (symbol? x) (name x) x))

(defun lessons (&optional class)
  "(lessons) lists the lessons the engine holds every motion to: {:count 19 :lessons [{:id :name :class :says} ...]}. (lessons \"hand\") lists one class: anatomy, flip, leak, balance, stiff or hand. (lesson 7) shows one lesson whole. A lesson is a file in assets/lessons/; (deflesson ...) adds one."
  (let* ((r (engine "anim.lesson.list" (if (nil? class) {} {:class (%name-of class)})))
         (rows (map (lambda (l) {:id (get l :id) :name (get l :name) :class (get l :class) :says (get l :says)}) (get r :lessons [])))
         (out {:count (get r :count) :lessons (vec rows)}))
    (if (empty? (get r :errors [])) out (assoc out :errors (get r :errors)))))

(defun lesson (which)
  "(lesson 7) or (lesson \"the-palm-cups\") shows one lesson: what it says, the kind of lockout it is (:rule) and what the engine does with it (:does), the bones it is about (:on), its numbers (:with), where it was found (:found), what to change in a clip that runs into it (:cure), and its file."
  (let ((r (engine "anim.lesson.get" (if (number? which) {:id which} {:name (%name-of which)}))))
    (select-keys r [:id :name :class :says :rule :does :on :with :found :cure :file])))

(defun lesson-rules ()
  "(lesson-rules) lists the kinds of lockout the engine knows, for the :rule of a lesson: each with the keys its :with takes and what the engine does with it."
  (get (engine "anim.lesson.rules" {}) :rules))

(defun %lesson-put (id nm says opts)
  (unless (and (number? id) (string? says))
    (%fail "deflesson: the lesson's number comes first, then its short name, then the sentence that says it"
           "(deflesson 21 no-chicken-wings \"An elbow does not point up past the shoulder when the hand is low.\" :class \"anatomy\" :rule \"range\" :on [\"upperarm\"] :with {:z [-60 150]} :cure \"lower the elbow: move the hand's pole down\")"))
  (let* ((o (%check-keys "deflesson" (apply %opts opts) ["class" "rule" "on" "with" "found" "cure"]))
         (r (engine "anim.lesson.put" {:id id :name (%name-of nm) :says says :class (get o :class "") :rule (get o :rule "")
                                      :on (get o :on []) :with (get o :with {}) :found (get o :found nil) :cure (get o :cure "")})))
    {:lesson id :name (%name-of nm) :file (get r :path) :replaced (get r :replaced) :in-force (get r :count)}))

(defmacro deflesson (id nm says &rest opts)
  "(deflesson 21 short-name \"what must never happen\" :class \"anatomy\" :rule \"range\" :on [\"hand\"] :with {:y [-85 85]} :found {:in \"crucible taichi_cloud_hands\" :saw \"...\"} :cure \"what to change in a clip\") writes a lesson: a file in assets/lessons/ that the engine holds every motion to from then on. :class is anatomy, flip, leak, balance, stiff or hand. :rule is the kind of lockout ((lesson-rules) lists them), :on the bones by role ([\"forearm\"], [\"digit.*.2\"], [\"*\"]), :with the rule's numbers. A lesson with a number that is taken replaces that lesson. The engine refuses a lesson it cannot act on and says why."
  `(%lesson-put ,id ',nm ,says (list ,@opts)))

(defun %crucible-report (r)
  (let ((raw (get r :raw {})) (lk (get r :locked {})))
    {:track (get r :track) :rig (get r :rig) :frames (get r :frames)
     :follow (get (get lk :follow {}) :score)
     :raw {:score (get raw :score) :fails (get raw :fails []) :follow (get (get raw :follow {}) :score)}
     :locked {:pass (get lk :pass) :score (get lk :score) :fails (get lk :fails [])}
     :caught (vec (map (lambda (c) (format #f "lesson ~A ~S (~A)" (get c :lesson) (get c :name) (get c :times))) (get r :caught [])))
     :uncovered (vec (map (lambda (u) (get u :fail)) (get r :uncovered [])))
     :gaps (vec (map (lambda (g) (format #f "~S frames ~A-~A: ~S" (get g :segment) (nth (get g :frames) 0) (nth (get g :frames) 1) (get g :why))) (get r :gaps [])))
     :file (get r :path)}))

(defun crucible (&optional track &rest opts)
  "(crucible) lists the reference tracks in assets/crucible/reference/ (tai chi, kung fu, ballet). (crucible \"kungfu_reverse_punch\") makes a rig follow one and harvests what goes wrong: {:follow (0..100, how closely the rig follows) :raw {...} (the solver with no lesson in force) :locked {...} (with all of them) :caught [lessons that held something] :uncovered [fails no lesson covers yet] :gaps [what the rig cannot do, and why] :file (the whole harvest)}. Options: :rig \"kata_f\" (kata_m when not given), :sheet #t (a picture sheet of the locked pass), :save #t (keeps the study as the clip crucible_<track>, to (play)). The reference is never kept as an asset: it is there to break the solver."
  (if (nil? track)
      (let ((r (engine "anim.crucible.list" {})))
        {:count (get r :count)
         :tracks (vec (map (lambda (t) (select-keys t [:track :discipline :seconds :source :about])) (get r :tracks [])))})
      (let ((o (%check-keys "crucible" (apply %opts opts) ["rig" "sheet" "save" "gif"])))
        (%crucible-report (engine "anim.crucible.run" (merge {:track (%name-of track)} o))))))

(defun harvest ()
  "(harvest) sums up every Crucible run so far: {:runs [one row a run] :caught [each lesson and how often it held something] :uncovered [fails no lesson covers yet, and in which runs] :gaps (how many things the rig could not do)}. An uncovered fail is the next lesson to write; the harvest file of its run holds a draft."
  (let ((r (engine "anim.crucible.harvest" {})))
    {:runs (vec (map (lambda (x) (select-keys x [:track :rig :raw_score :score :pass :follow :caught :uncovered :gaps])) (get r :runs [])))
     :caught (get r :caught []) :uncovered (get r :uncovered []) :gaps (get r :gaps 0)}))

(defun %span? (v)
  ;; [lo hi]: two numbers, the lower one first
  (and (seq? v) (= (length v) 2) (every? number? v) (<= (first v) (second v))))

(defun %want-span (who key v)
  ;; a joint's range: [lo hi] for a hinge, {:x [lo hi] :y [lo hi] :z [lo hi]} for a joint that turns three ways
  (cond ((%span? v) (vec v))
        ((and (map? v) (not (empty? v))
              (every? (lambda (k) (and (member? (name k) ["x" "y" "z"]) (%span? (get v k)))) (keys v)))
         v)
        (else
         (%fail (format #f "~S: ~S must be [lo hi] in degrees, the lower number first, or {:x [lo hi] :y [lo hi] :z [lo hi]} for a joint that turns three ways; got ~S" who (%called key) (%short v))
                "a knee: :range [0 140]"))))

(defun %mod-opts (who opts)
  ;; the options of a joint-mod, checked: their names, the kinds of a muscle's and a limit's numbers, and that
  ;; those numbers come with their mode. The engine itself checks the older modes and their options.
  (let* ((o (%check-keys who (apply %opts opts) ["role" "mode" "target" "deg" "weight" "blend" "max" "kp" "kd" "strength" "range"]))
         (mode (if (has-key? o :mode) (%text who "mode" (get o :mode)) nil)))
    ;; a role written as a keyword or a symbol may be a bone word (:r-knee -> "shin.R"); a name with a - in it
    ;; that is no bone word is a slip and fails; any other name is a kit role, as it always was (:jaw, 'eye.L)
    (when (and (has-key? o :role) (or (keyword? (get o :role)) (symbol? (get o :role))))
      (let ((r (name (get o :role))))
        (set! o (assoc o "role" (if (or (%bone-word r) (string-contains? r "-")) (%bone who (get o :role)) r)))))
    (dolist (k ["kp" "kd" "strength"])
      (when (has-key? o k)
        (unless (= mode "muscle")
          (%fail (format #f "~S: :~S is a muscle's number, so it needs :mode \"muscle\"" who k)
                 "(joint-mod \"fighter\" \"muscle.shin.R\" :role \"shin.R\" :mode \"muscle\" :kp 420 :kd 38)"))
        (%want-num who k (get o k))
        (unless (> (get o k) 0)
          (%fail (format #f "~S: :~S must be above 0, got ~A" who k (get o k))
                 ":kp is how stiff the muscle is, :kd how damped, :strength its greatest torque in newton-metres"))))
    (when (has-key? o :range)
      (unless (= mode "limit")
        (%fail (format #f "~S: :range is a joint's range, so it needs :mode \"limit\"" who)
               "(joint-mod \"fighter\" \"limit.shin.R\" :role \"shin.R\" :mode \"limit\" :range [0 140])"))
      (set! o (assoc o "range" (%want-span who "range" (get o :range)))))
    (when (and (= mode "muscle") (not (or (has-key? o :kp) (has-key? o :kd) (has-key? o :strength))))
      (%fail (format #f "~S: :mode \"muscle\" changes a muscle, so give :kp, :kd or :strength" who)
             "(joint-mod \"fighter\" \"muscle.shin.R\" :role \"shin.R\" :mode \"muscle\" :kp 420 :kd 38)"))
    (when (and (= mode "limit") (not (has-key? o :range)))
      (%fail (format #f "~S: :mode \"limit\" changes a joint's range, so give :range" who)
             "(joint-mod \"fighter\" \"limit.shin.R\" :role \"shin.R\" :mode \"limit\" :range [0 140])"))
    o))

(defun joint-mod (who id &rest opts)
  "(joint-mod \"fighter\" \"aim\" :role \"head\" :mode \"look-at\" :target {:name \"partner\" :role \"head\"}) turns a joint of a figure while it plays (the figure is one that (play ...) started, by its name). The modes: \"look-at\" (the bone's front turns toward :target, a head sharing the turn with its neck and chest; :max is the furthest it turns, 70 degrees when not given), \"reach\" (a hand or a foot goes to :target), \"rotate\" (:deg [x y z] added on top of the clip), \"set\" (the bone is put at :deg), \"spin\" (:deg is degrees a second). :target is [x y z] in the world, \"camera\", or {:name another-figure :role its-bone}. :weight 0..1, :blend seconds to fade in. Say it again with the same name to change it: (joint-mod \"fighter\" \"aim\" :target [22 3 34]). The lessons hold a joint-mod too: it cannot bend an elbow backward or turn a head past its range. Two more modes change the body itself and not the pose: \"muscle\" sets one muscle of the physics body, (joint-mod \"fighter\" \"muscle.shin.R\" :role \"shin.R\" :mode \"muscle\" :kp 420 :kd 38) (:kp how stiff, :kd how damped, :strength its greatest torque), and \"limit\" sets one joint's range in degrees, (joint-mod \"fighter\" \"limit.shin.R\" :role \"shin.R\" :mode \"limit\" :range [0 140]) ({:x [lo hi] :y [lo hi] :z [lo hi]} for a joint that turns three ways). With a RIG's name in place of the figure's, (joint-mod \"kata_m\" ...), a muscle or a limit is permanent, for every figure of that rig. :role also takes a bone keyword such as :r-knee. The reply carries :anat, what the anatomy made of it: {:ok :clamped :why}."
  (let* ((o (%mod-opts "joint-mod" opts))
         (r (engine "anim.mod" (merge {:name (%name-of who) :id (%name-of id)} o))))
    (if (and (has-key? r :anat) (map? (get r :mod nil)))
        (assoc (get r :mod) :anat (get r :anat))
        (get r :mod))))

(defun joint-mod-off (who id)
  "(joint-mod-off \"fighter\" \"aim\") fades a joint-mod out and drops it."
  (engine "anim.mod" {:name (%name-of who) :id (%name-of id) :off #t}))

(defun joint-mods (who)
  "(joint-mods \"fighter\") lists the joint-mods on a playing figure."
  (get (engine "anim.mod" {:name (%name-of who)}) :mods []))

;; ---- changing a rig while you watch ------------------------------------------------------------------
;; These words EDIT a rig file, assets/rigs/<rig>.rig.json. The engine has no method for that, so the goal
;; program reads and writes the file itself (the words %rig-read, %rig-write, %rig-restore exist only
;; there). Every edit: the file is read, one value is changed, the file is written back in the same layout,
;; and the engine is asked to load it. If the engine refuses the file, the old one is put back. The first
;; edit of a rig keeps a copy of the original under .goal/backup; (rig-restore!) brings it back.
;; The engine reads the rig file again on every check, sheet and pose, so the next one shows the change.

(defun %rig-file (who rig-name)
  (try
    (%rig-read rig-name)
    (catch e
      (if (= (get e :kind) "unbound")
          (%fail (format #f "~S: a rig file can only be changed from the goal program, which reads and writes it" who)
                 "run this at the goal prompt, not inside goal.eval")
          (raise e)))))

(defun %bone-index (who data role)
  ;; the position of a bone in the rig file, found by its role or by its own name
  (let* ((r (%text who "the role" role))
         (bones (get data :bones []))
         (by-role (index-of (map (lambda (b) (get b :role "")) bones) r))
         (by-name (index-of (map (lambda (b) (get b :name "")) bones) r)))
    (cond (by-role by-role)
          (by-name by-name)
          (else
           (let ((known (filter (lambda (x) (!= x "")) (vector->list (map (lambda (b) (get b :role "")) bones)))))
             (%fail (format #f "~S: the rig has no bone with the role ~S" who r) (%choices r known)))))))

(defun %rig-change (who rig-name change)
  (let* ((nm (if rig-name (%text who "the rig" rig-name) *rig*))
         (file (%rig-file who nm))
         (old (get file :data))
         (path (%rig-write nm (change old))))
    (set! %rigs (dissoc %rigs nm))
    (try
      (begin
        (engine "rig.load" {:rig nm})
        {:edited path :rig nm :checked #t})
      (catch e
        (if (= (get e :kind) "engine")
            (begin
              (%rig-write nm old)
              (%fail (format #f "~S: the engine refused the changed rig file, so the old one was put back: ~S" who (get e :message))
                     (get e :hint "")))
            {:edited path :rig nm :checked #f :note "no engine is connected, so the engine has not checked the changed file"})))))

(defun rig-bone (role &optional rig-name)
  "(rig-bone role) (rig-bone role \"rig\") reads one bone from the rig FILE: {:name :parent :role :mass :limits {:x [lo hi] :y [lo hi] :z [lo hi]} ...}. Limits are in degrees, on the rig's rest axes: x bends forward and back, y twists, z leans sideways. (The engine's rig.describe does not give limits or masses; this does.)"
  (let* ((nm (if rig-name (%text 'rig-bone "the rig" rig-name) *rig*))
         (data (get (%rig-file 'rig-bone nm) :data)))
    (nth (get data :bones) (%bone-index 'rig-bone data role))))

(defun set-limit! (role axis lo hi &optional rig-name)
  "(set-limit! role axis lo hi) EDITS the rig file: how far one bone may turn on one axis, in degrees (axis x bends forward and back, y twists, z leans sideways). (set-limit! 'forearm.L 'x -150 5). Gives {:edited \"path\" :rig :role :axis :limits :checked}. The next check or sheet uses it; (rig-restore!) undoes every edit."
  (let* ((who 'set-limit!)
         (ax (%want-one who "axis" axis ["x" "y" "z"])))
    (%want-range who "lo" lo -360 360)
    (%want-range who "hi" hi -360 360)
    (unless (<= lo hi)
      (%fail (format #f "~S: the lower limit ~A is above the upper limit ~A" who lo hi)))
    (merge (%rig-change who rig-name
                        (lambda (data)
                          (assoc-in data ["bones" (%bone-index who data role) "limits" ax] [(* 1.0 lo) (* 1.0 hi)])))
           {:role (%text who "the role" role) :axis ax :limits [lo hi]})))

(defun set-mass! (role mass &optional rig-name)
  "(set-mass! role mass) EDITS the rig file: one bone's share of the body's mass (the shares are scaled to add up to 1 when the rig loads). It moves the centre of mass, so it changes what balances."
  (let ((who 'set-mass!))
    (%want-range who "mass" mass 0 1000)
    (merge (%rig-change who rig-name
                        (lambda (data) (assoc-in data ["bones" (%bone-index who data role) "mass"] (* 1.0 mass))))
           {:role (%text who "the role" role) :mass mass})))

(defun set-proportion! (role &key length size rig)
  "(set-proportion! role :length 1.2 :size 1.4) EDITS the rig file: :length stretches the bone's offset from its parent (longer forearms, shorter shins), :size scales the bone's own skin (a big head). 1 is the model as it was made."
  (let ((who 'set-proportion!))
    (unless (or length size)
      (%fail (format #f "~S: give :length, :size or both" who)))
    (when length (%want-range who "length" length 0.05 20))
    (when size (%want-range who "size" size 0.05 20))
    (merge (%rig-change who rig
                        (lambda (data)
                          (let ((i (%bone-index who data role)) (out data))
                            (when length (set! out (assoc-in out ["bones" i "length"] (* 1.0 length))))
                            (when size (set! out (assoc-in out ["bones" i "size"] (* 1.0 size))))
                            out)))
           {:role (%text who "the role" role)})))

(defun set-socket! (sock &key bone offset rot rig)
  "(set-socket! \"grip.R\" :bone 'hand.R :offset [0 -0.035 -0.02]) EDITS the rig file: a named grip point on a bone, usable as the space \"socket:grip.R\". For a socket that exists, give only what changes."
  (let* ((who 'set-socket!)
         (nm (%text who "the socket's name" sock)))
    (when offset (%want-vec3 who "offset" offset))
    (when rot (%want-vec3 who "rot" rot))
    (merge (%rig-change who rig
                        (lambda (data)
                          (let* ((sockets (get data :sockets {}))
                                 (old (get sockets nm nil))
                                 (entry (if old old {})))
                            (when bone
                              (set! entry (assoc entry :bone (get (nth (get data :bones) (%bone-index who data bone)) :name))))
                            (when offset (set! entry (assoc entry :offset (vec (map (lambda (x) (* 1.0 x)) offset)))))
                            (when rot (set! entry (assoc entry :rot (vec (map (lambda (x) (* 1.0 x)) rot)))))
                            (unless (and (has-key? entry :bone) (has-key? entry :offset))
                              (%fail (format #f "~S: a new socket needs :bone and :offset" who)))
                            (assoc data :sockets (assoc sockets nm entry)))))
           {:socket nm})))

(defun set-spring! (spring &key chain stiffness damping gravity rig)
  "(set-spring! \"tail\" :chain ['tail.1 'tail.2] :stiffness 0.3 :damping 0.4 :gravity 0.2) EDITS the rig file: secondary motion on a chain of bones (a tail, hair, a cape). :stiffness 0..1, :damping 0.05..2. For a spring that exists, give only what changes."
  (let* ((who 'set-spring!)
         (nm (%text who "the spring's name" spring)))
    (when stiffness (%want-range who "stiffness" stiffness 0 1))
    (when damping (%want-range who "damping" damping 0.05 2))
    (when gravity (%want-num who "gravity" gravity))
    (merge (%rig-change who rig
                        (lambda (data)
                          (let* ((springs (get data :springs {}))
                                 (old (get springs nm nil))
                                 (entry (if old old {})))
                            (when chain
                              (set! entry (assoc entry :chain (vec (map (lambda (b) (get (nth (get data :bones) (%bone-index who data b)) :name)) chain)))))
                            (when stiffness (set! entry (assoc entry :stiffness (* 1.0 stiffness))))
                            (when damping (set! entry (assoc entry :damping (* 1.0 damping))))
                            (when gravity (set! entry (assoc entry :gravity (* 1.0 gravity))))
                            (unless (and (has-key? entry :chain) (has-key? entry :stiffness) (has-key? entry :damping))
                              (%fail (format #f "~S: a new spring needs :chain, :stiffness and :damping" who)))
                            (assoc data :springs (assoc springs nm entry)))))
           {:spring nm})))

(defun rig-restore! (&optional rig-name)
  "(rig-restore!) (rig-restore! \"rig\") puts back the rig file as it was before this session's first edit of it."
  (let ((nm (if rig-name (%text 'rig-restore! "the rig" rig-name) *rig*)))
    (try
      (let ((path (%rig-restore nm)))
        (set! %rigs (dissoc %rigs nm))
        {:restored path :rig nm})
      (catch e
        (if (= (get e :kind) "unbound")
            (%fail "rig-restore!: a rig file can only be changed from the goal program" "run this at the goal prompt, not inside goal.eval")
            (raise e))))))

;; ---- KATA: physics, inpainting, gradients, hands, phase, anatomy -------------------------------------
;; KATA gives a figure weight, targets, hands, a gait and an anatomy, and these words steer all of it while
;; the figure moves. engine/ea_kata/KATA.md is the contract: every command, its options, and the engine
;; method behind it. A word here is one small message: it sets a target, a number or an intent and comes
;; back at once with what the engine understood. Only physics-grad waits, and it waits by polling.
;;   Who a word acts on: a STRING in the first place is the figure's name, (physics "fighter" :on). Without
;; one it is the current figure, *figure*, which (figure ...) chooses.
;;   A bone is a keyword (:r-hand, :l-knee, :pelvis) or a kit role as a string ("hand.R"); %bone turns either
;; into the role. A place is made by (pos x y z), (world x y z), (bone-of "name" bone) or a prop; bare
;; numbers are refused where a place is wanted, because they do not say their unit.

(define *figure* "The figure the KATA words act on when they are not told one. (figure \"hero\" :rig \"kata_m\") puts a figure in the world and chooses it; (figure \"hero\") chooses one that is already there. A word can also name its figure itself, as a string in the first place: (physics \"fighter\" :on)." nil)
(define *grad-rate* "How far the built-in gradient rule descend moves a setting in one round of auto-tune. 0.35 changes a setting by at most 42 percent up or 30 percent down in a round. Smaller is slower and steadier: (set! *grad-rate* 0.2)." 0.35)
(define *grad-scale* "The slope that counts as steep, for a gradient rule to measure a slope against. auto-tune sets it at the start of every round to the loss of that round, so (/ slope *grad-scale*) is the share of the loss that one doubling of the setting would change." 1.0)

(define %figures {})      ; figure name -> its rig, for the figures (figure ...) put in the world
(define %grad-rules {})   ; rule name -> the function (role param value slope) -> new value
(define %gait-names nil)  ; the names of the gait styles the engine has; nil until they are asked for

;; -- the figure, a bone, a place

(define %bone-mids ["pelvis" "chest" "head" "spine" "neck"])
(define %bone-parts {"hand" "hand" "foot" "foot" "shoulder" "upperarm" "elbow" "forearm" "wrist" "hand"
                     "hip" "thigh" "knee" "shin" "ankle" "foot"})
(define %bone-names ["pelvis" "chest" "head" "spine" "neck" "r-hand" "l-hand" "r-foot" "l-foot"
                     "r-shoulder" "l-shoulder" "r-elbow" "l-elbow" "r-wrist" "l-wrist"
                     "r-hip" "l-hip" "r-knee" "l-knee" "r-ankle" "l-ankle"])

(defun %bone-side (x)
  (cond ((member? x ["r" "right"]) "R")
        ((member? x ["l" "left"]) "L")
        (else nil)))

(defun %bone-word (s)
  ;; "r-hand", "hand-r", "right-hand" -> "hand.R"; "r-elbow" -> "forearm.R"; "pelvis" -> "pelvis"; else nil
  (let ((parts (string-split (string-downcase s) "-")))
    (cond ((and (= (length parts) 1) (member? (first parts) %bone-mids)) (first parts))
          ((!= (length parts) 2) nil)
          ((and (%bone-side (first parts)) (has-key? %bone-parts (second parts)))
           (str (get %bone-parts (second parts)) "." (%bone-side (first parts))))
          ((and (%bone-side (second parts)) (has-key? %bone-parts (first parts)))
           (str (get %bone-parts (first parts)) "." (%bone-side (second parts))))
          (else nil))))

(defun %bone (who x)
  ;; any way of naming a bone -> its kit role. A keyword is one of the bone words; a string may also be a
  ;; kit role as the rig has it ("hand.R", "jaw"). What is neither fails and lists the bones there are.
  (let* ((s (if (or (string? x) (keyword? x) (symbol? x)) (name x) nil))
         (hit (if s (%bone-word s) nil)))
    (cond (hit hit)
          ((and s (!= s "") (or (string? x) (string-contains? s "."))
                (not (string-contains? s " ")) (not (string-contains? s "-")))
           s)
          (else
           (%fail (format #f "~S: ~S is not a bone" who (if s s (%short x)))
                  (str (if s (%choices s %bone-names) (str "Choose from: " (string-join %bone-names ", ")))
                       ". Write one as a keyword, :r-hand (:hand-r and :right-hand mean the same), or give the kit role as a string, \"hand.R\""))))))

(defun %figure-missing (word)
  (%fail (format #f "~S: no figure is chosen. Run (figure \"name\" :rig \"kata_m\") first, or name the figure in the first place: (~S \"name\" ...)" word word)
         "(figure \"hero\" :rig \"kata_m\" :at [21.5 2.0 32.5]) puts a figure in the world and makes it the current one; (figure \"hero\") chooses one that is already there"))

(defun %who (word args)
  ;; (word "name" more...) or (word more...) -> (name more): a string in the first place is the figure,
  ;; otherwise it is the current one. A string that is a bone is refused: it would be taken for a figure.
  (cond ((and (not (null? args)) (string? (car args)))
         (let ((s (car args)))
           (when (and (not (has-key? %figures s))
                      (or (%bone-word s) (string-ends-with? s ".L") (string-ends-with? s ".R")))
             (%fail (format #f "~S: a string in the first place is the figure's name, and ~A is a bone" word s)
                    (format #f "name the figure before the bone, (~S \"hero\" ~A ...), or leave the figure out and write the bone as a keyword such as :r-hand" word s)))
           (list s (cdr args))))
        ((string? *figure*) (list *figure* args))
        (else (%figure-missing word))))

(defun %no-more (who more shape)
  (unless (null? more)
    (%fail (format #f "~S takes nothing more here, got ~S" who (%short (car more))) shape)))

(defun %figure-row (s)
  (let ((rig (get %figures s nil)))
    (if rig {:figure s :rig rig} {:figure s})))

(defun %figure-at (v)
  ;; where a new figure stands: [x y z] or (world x y z), metres in the world
  (cond ((and (map? v) (= (get v :space nil) "world")) (%want-vec3 'figure "at" (get v :at nil)))
        ((map? v)
         (%fail "figure: a new figure is placed in the world, and this place is not in the world"
                ":at [21.5 2.0 32.5] or :at (world 21.5 2.0 32.5), in metres"))
        (else (%want-vec3 'figure "at" v))))

(defun %figure-rig (who nm)
  ;; the rig of a figure: remembered when (figure ...) made it, else asked from the engine
  (let ((rig (get %figures nm nil)))
    (if rig
        rig
        (let ((r (get (engine "anim.muscle" {:name nm}) :rig nil)))
          (unless (string? r)
            (%fail (format #f "~S: the engine did not say which rig the figure ~S has" who nm)))
          r))))

(defun figure (&optional nm &rest opts)
  "(figure \"hero\" :rig \"kata_m\" :at [21.5 2.0 32.5]) puts a standing figure in the world (it plays idle) and makes it the current figure, *figure*: the one every KATA word acts on when it is not told another. :at is metres in the world. (figure \"hero\") only chooses a figure that is already there, and fails when there is none of that name. (figure) says which one is current."
  (if (nil? nm)
      (if (string? *figure*) (%figure-row *figure*) (%figure-missing 'figure))
      (let* ((s (%text 'figure "the figure's name" nm))
             (o (%check-keys 'figure (apply %opts opts) ["rig" "at"])))
        (cond ((has-key? o :rig)
               (let* ((rig (%text 'figure "rig" (get o :rig)))
                      (at (if (has-key? o :at) (%figure-at (get o :at)) nil))
                      (reply (engine "anim.play" (merge {:name s :clip "idle" :rig rig} (if at {:pos at} {})))))
                 (set! *figure* s)
                 (if (has-key? reply :switched)
                     {:figure s :new #f
                      :note (format #f "a figure named ~S was already in the world, so :rig and :at were not used; it is the current figure now. (stop ~A) takes it away, and then this line makes a new one" s s)}
                     (begin
                       (set! %figures (assoc %figures s rig))
                       (merge {:figure s :rig rig :new #t} (if at {:at at} {}))))))
              ((has-key? o :at)
               (%fail "figure: :at says where a NEW figure stands, so it needs :rig too"
                      "(figure \"hero\" :rig \"kata_m\" :at [21.5 2.0 32.5]) puts a new figure there; (figure \"hero\") chooses one that is already in the world"))
              (else
               ;; only choosing: the engine is asked whether the figure is there, so a misspelt name fails here
               (try
                 (engine "anim.mod" {:name s})
                 (catch e
                   (if (= (get e :kind) "engine")
                       (%fail (format #f "figure: there is no figure named ~S in the world" s)
                              (format #f "(figure ~A :rig \"kata_m\" :at [21.5 2.0 32.5]) puts one there" s))
                       (raise e))))
               (set! *figure* s)
               (%figure-row s))))))

(defun pos (x y z)
  "(pos 120 80 40) is a place in CENTIMETRES in the figure's own space, as the figure stands when the command is given: the origin is on the floor under its pelvis, x is to its left, y is up, z is the way it faces. (inpaint-target :r-hand (pos 120 80 40)) sends the right hand 1.2 m to the left, 80 cm up and 40 cm ahead. For metres in the world write (world x y z)."
  (dolist (v (list x y z))
    (%want-num 'pos "a coordinate" v))
  {:space "figure" :unit "cm" :at [x y z]})

(defun world (x y z)
  "(world 22.0 3.0 33.0) is a place in METRES in the world, like every other position in the kit. (steer-phase :toward (world 30 2 40)) walks there. For centimetres in the figure's own space write (pos x y z)."
  (dolist (v (list x y z))
    (%want-num 'world "a coordinate" v))
  {:space "world" :unit "m" :at [x y z]})

(defun bone-of (who bone)
  "(bone-of \"partner\" :head) is the place of another figure's bone, followed as it moves. (inpaint-target :r-hand (bone-of \"partner\" :head)) keeps the right hand at the partner's head."
  {:name (%text 'bone-of "the figure's name" who) :role (%bone 'bone-of bone)})

(define %place-help "(pos 120 80 40) is centimetres in the figure's own space; (world 22.0 3.0 33.0) is metres in the world; (bone-of \"partner\" :head) is another figure's bone; a prop made with defprop is the place of its grip")

(defun %place (who what v)
  ;; a place as the engine takes it. Bare numbers are refused: they do not say their unit or their space.
  (cond ((and (seq? v) (every? number? v))
         (%fail (format #f "~S: ~S is given as the bare numbers ~S, which do not say their unit or their space" who what (%short v))
                %place-help))
        ((not (map? v))
         (%fail (format #f "~S: ~S must be a place, got ~S" who what (%short v)) %place-help))
        ((has-key? v :prop) {:prop (%text who "the prop" (get v :prop))})
        ((and (has-key? v :name) (has-key? v :role))
         {:name (%text who "the figure's name" (get v :name)) :role (%bone who (get v :role))})
        ((and (has-key? v :space) (has-key? v :unit) (has-key? v :at))
         (let ((sp (get v :space)) (un (get v :unit)))
           (unless (or (and (= sp "figure") (= un "cm")) (and (= sp "world") (= un "m")))
             (%fail (format #f "~S: ~S says the space ~A in the unit ~A; the figure's own space is in cm and the world is in m" who what sp un)
                    %place-help))
           {:space sp :unit un :at (%want-vec3 who what (get v :at))}))
        (else (%fail (format #f "~S: ~S must be a place, got ~S" who what (%short v)) %place-help))))

;; -- the physics body and target inpainting

(defun %phys-opts (who o)
  ;; the settings of the physics body, each checked for its kind and its range
  (let ((p {}))
    (dolist (k (keys o))
      (let ((key (name k)) (v (get o k)))
        (set! p (assoc p key
                       (cond ((member? key ["on" "show"]) (%want-bool who key v))
                             ((= key "assist") (%want-range who key v 0 1))
                             ((= key "friction") (%want-range who key v 0 4))
                             ((= key "gravity") (%want-range who key v 0 40))
                             ((= key "strength") (%want-range who key v 0.05 10))
                             (else (%want-int who key v 1 64)))))))
    p))

(defun physics (&rest args)
  "(physics :on) gives the current figure weight: muscles, floor forces, friction and gravity. (physics :off) takes it away again. Settings may follow or stand alone, (physics \"fighter\" :on :assist 0.15 :friction 0.9 :gravity 9.81 :strength 1.0 :show #t): :assist 0..1 is the helper, a spring on the pelvis toward where the body should be, capped at that share of the body's weight (0 = muscles only); :friction is the floor's; :gravity is in m/s2; :strength scales every muscle; :substeps is physics steps a frame; :show #t draws the centre of mass, the support under the feet, the floor forces and the targets. Gives the body's state, as (physics-state) does."
  (let* ((w (%who 'physics args))
         (more (second w))
         (flag nil))
    (when (and (not (null? more)) (member? (car more) [:on :off])
               (or (null? (cdr more)) (keyword? (cadr more))))
      (set! flag (car more))
      (set! more (cdr more)))
    (let ((o (%check-keys 'physics (apply %opts more) ["on" "assist" "friction" "gravity" "strength" "substeps" "show"])))
      (when flag
        (when (has-key? o :on)
          (%fail "physics: on or off is said twice" "write (physics :on) or (physics :off) once, then the settings: (physics :on :assist 0.15)"))
        (set! o (merge {:on (= flag :on)} o)))
      (get (engine "anim.phys" (merge {:name (first w)} (%phys-opts 'physics o))) :physics))))

(defun physics-state (&rest args)
  "(physics-state) reads the current figure's physics body: {:on :mass_kg :com [x y z] (the centre of mass, world metres) :com_vel :support {:margin_cm (how far inside the feet the weight is) :left {:down :force_n :cop} :right {...}} :assist_n :assist_pct (how much of the helper was used) :track_deg (how far the body is from its pose) :fallen :torque [[role newton-metres share] ...]}. (physics-state \"fighter\") reads another figure's."
  (let ((w (%who 'physics-state args)))
    (%no-more 'physics-state (second w) "(physics-state) or (physics-state \"fighter\")")
    (get (engine "anim.phys" {:name (first w)}) :physics)))

(defun physics-reset (&rest args)
  "(physics-reset) stands a fallen figure up again: its physics body goes back to its pose, at rest. (physics-reset \"fighter\") for another figure. Gives the body's state."
  (let ((w (%who 'physics-reset args)))
    (%no-more 'physics-reset (second w) "(physics-reset) or (physics-reset \"fighter\")")
    (get (engine "anim.phys" {:name (first w) :reset #t}) :physics)))

(defun push (&rest args)
  "(push :chest [0 0 -40]) gives the current figure a shove: 40 newton-seconds backward on the chest. The three numbers are in the figure's own space (x to its left, y up, z the way it faces); :space :world gives them in the world's axes. With physics on the muscles have to catch it. (push \"fighter\" :pelvis [25 0 0]) shoves another figure. Gives {:role :impulse_world}."
  (let* ((w (%who 'push args))
         (more (second w)))
    (when (or (null? more) (null? (cdr more)))
      (%fail "push: give the bone, then the shove as three numbers"
             "(push :chest [0 0 -40]) is 40 newton-seconds backward on the chest"))
    (let ((role (%bone 'push (car more)))
          (shove (cadr more))
          (o (%check-keys 'push (apply %opts (cddr more)) ["space"])))
      (when (map? shove)
        (%fail "push: the shove is three numbers [x y z] in newton-seconds, not a place"
               "(push :chest [0 0 -40]): x is to the figure's left, y is up, z is the way it faces. :space :world gives the numbers in the world's axes"))
      (get (engine "anim.phys.push"
                   {:name (first w) :role role :impulse (%want-vec3 'push "the shove" shove)
                    :space (if (has-key? o :space) (%want-one 'push "space" (get o :space) ["figure" "world"]) "figure")})
           :pushed))))

(defun %hold-frames (who v)
  ;; :hold as the engine counts it: -1 is until released, otherwise frames
  (cond ((= v #t) -1)
        ((= v #f) 0)
        (else (%want-int who "hold" v 0 360000))))

(defun %inpaint-reply (r)
  (if (has-key? r :target) (get r :target) (get r :targets [])))

(defun inpaint-target (&rest args)
  "(inpaint-target :r-hand (pos 120 80 40) :frame-window 15 :lead-bone :pelvis) says where one bone must be, and the engine fills in the rest of the body: it reaches, leans or steps so that the right hand is there in 15 frames, the motion starting in the pelvis. The place is (pos x y z), (world x y z), (bone-of \"partner\" :head) or a prop. Options: :frame-window n (frames until the bone is there, 30 when not given; a frame is 1/60 s), :lead-bone b (the bone that starts first, :pelvis when not given), :hold (#t until released, which is the default; n frames and then let go; 0 touch and let go), :weight 0..1, :id \"name\" (the bone when not given; a second target with the same id replaces the first). Gives the target: {:id :role :world [x y z] (the place in world metres, so a wrong unit shows at once) :window :lead :hold :state :error_cm :reach {:dist_m :needs_step :steps :eta_frames} :note}."
  (let* ((who 'inpaint-target)
         (w (%who who args))
         (more (second w)))
    (when (or (null? more) (null? (cdr more)))
      (%fail "inpaint-target: give the bone, then the place it is to reach"
             "(inpaint-target :r-hand (pos 120 80 40) :frame-window 15 :lead-bone :pelvis)"))
    (let* ((role (%bone who (car more)))
           (place (%place who "the place" (cadr more)))
           (o (%check-keys who (apply %opts (cddr more)) ["frame_window" "lead_bone" "hold" "weight" "id"]))
           (p {:name (first w) :role role :place place}))
      (when (has-key? o :frame_window)
        (set! p (assoc p :window (%want-int who "frame-window" (get o :frame_window) 1 36000))))
      (when (has-key? o :lead_bone)
        (set! p (assoc p :lead (%bone who (get o :lead_bone)))))
      (when (has-key? o :hold)
        (set! p (assoc p :hold (%hold-frames who (get o :hold)))))
      (when (has-key? o :weight)
        (set! p (assoc p :weight (%want-range who "weight" (get o :weight) 0 1))))
      (when (has-key? o :id)
        (set! p (assoc p :id (%text who "id" (get o :id)))))
      (get (engine "anim.inpaint" p) :target))))

(defun inpaint-lock (&rest args)
  "(inpaint-lock :l-hand) holds a bone where it is now, until it is released: the rest of the body moves round it. (inpaint-lock \"fighter\" :l-foot) for another figure. Gives the target, as inpaint-target does."
  (let* ((w (%who 'inpaint-lock args))
         (more (second w)))
    (when (null? more)
      (%fail "inpaint-lock: which bone is held where it is?"
             "(inpaint-lock :l-hand), or with the figure named first: (inpaint-lock \"fighter\" :l-hand)"))
    (%no-more 'inpaint-lock (cdr more) "(inpaint-lock :l-hand)")
    (get (engine "anim.inpaint" {:name (first w) :role (%bone 'inpaint-lock (car more)) :lock #t}) :target)))

(defun inpaint-release (&rest args)
  "(inpaint-release :r-hand) lets one bone's target go; (inpaint-release :id \"reach1\") lets go the target of that name; (inpaint-release) lets go every target of the current figure. Gives the target that was let go, or the targets that are left."
  (let* ((who 'inpaint-release)
         (w (%who who args))
         (more (second w))
         (p {:name (first w)}))
    (cond ((null? more) nil)
          ((= (car more) :id)
           (when (null? (cdr more))
             (%fail "inpaint-release: :id needs the target's name" "(inpaint-release :id \"reach1\")"))
           (%no-more who (cddr more) "(inpaint-release :id \"reach1\")")
           (set! p (assoc p :id (%text who "id" (cadr more)))))
          (else
           (%no-more who (cdr more) "(inpaint-release :r-hand) lets one go; (inpaint-release) lets all go")
           (set! p (assoc p :role (%bone who (car more))))))
    (%inpaint-reply (engine "anim.inpaint" (assoc p :off #t)))))

(defun inpaint-targets (&rest args)
  "(inpaint-targets) lists what is held or being reached on the current figure, each target with its live error: [{:id :role :world :state :error_cm :reach ...} ...]. (inpaint-targets \"fighter\") for another figure."
  (let ((w (%who 'inpaint-targets args)))
    (%no-more 'inpaint-targets (second w) "(inpaint-targets) or (inpaint-targets \"fighter\")")
    (get (engine "anim.inpaint" {:name (first w)}) :targets [])))

;; -- backward physics and gradient rules

(define %grad-settings ["kp" "kd" "strength" "limit"])

(defun %grad-joints (who v)
  ;; :joints as the engine takes it: "all", or the roles
  (cond ((nil? v) "all")
        ((and (or (keyword? v) (symbol? v) (string? v)) (= (name v) "all")) "all")
        ((and (seq? v) (not (empty? v))) (vec (map (lambda (b) (%bone who b)) v)))
        (else (%fail (format #f "~S: :joints is :all or a list of bones, got ~S" who (%short v))
                     "(physics-grad :joints [:r-knee :l-knee] :wrt [:kp :kd] :frames 60)"))))

(defun %grad-wrt (who v)
  ;; :wrt as the engine takes it: the settings the slopes are asked for
  (cond ((nil? v) ["kp" "kd"])
        ((and (seq? v) (not (empty? v))) (vec (map (lambda (x) (%want-one who "wrt" x %grad-settings)) v)))
        (else (%fail (format #f "~S: :wrt is a list of settings, got ~S" who (%short v))
                     "the settings are :kp (how stiff a muscle is), :kd (how damped), :strength (its greatest torque) and :limit (the joint's range): :wrt [:kp :kd]"))))

(defun %grad-pause ()
  ;; lets one frame pass where that is possible, which is inside the :code of a process
  (unless (nil? self)
    (try (suspend) (catch e nil))))

(defun %grad-wait (who r tries)
  ;; polls a gradient job until it is done. Inside the :code of a process a frame passes between two polls;
  ;; at the prompt every poll is answered in a new engine frame, so the polls themselves are the wait.
  (let ((n 0))
    (while (and (not (get r :done #f)) (< n tries))
      (%grad-pause)
      (set! r (engine "anim.grad" {:job (get r :job)}))
      (set! n (+ n 1)))
    (unless (get r :done #f)
      (%fail (format #f "~S: the engine was still working on job ~A after ~A polls" who (get r :job) tries)
             (format #f "(physics-grad :job ~A) asks for the same job again; :tries n waits longer; fewer :frames or :joints make it faster. Inside the engine, call it straight from the :code of a process, where it can wait for frames" (get r :job))))
    r))

(defun %grad-run (who nm o)
  ;; o: the checked options :joints :wrt :frames :tries :job
  (let ((tries (if (has-key? o :tries) (%want-int who "tries" (get o :tries) 1 100000) 600)))
    (if (has-key? o :job)
        (%grad-wait who (engine "anim.grad" {:job (get o :job)}) (- tries 1))
        (%grad-wait who
                    (engine "anim.grad" {:name nm
                                         :roles (%grad-joints who (get o :joints nil))
                                         :wrt (%grad-wrt who (get o :wrt nil))
                                         :frames (if (has-key? o :frames) (%want-int who "frames" (get o :frames) 1 3600) 60)})
                    tries))))

(defun physics-grad (&rest args)
  "(physics-grad :joints [:r-knee :l-knee] :wrt [:kp :kd] :frames 60) runs the figure's last 60 frames of physics backward, with the same targets and pushes, and gives the exact slope of the error for every setting asked for: {:loss 0.041 :parts {:track :effort :smooth} :grad {\"shin.R\" {:kp -0.012 :kd 0.003} ...} :values {\"shin.R\" {:kp 420 :kd 38 :strength 240 :range [0 140]} ...} :frames :ms}. A slope says how the loss changes when the setting is doubled; a negative slope says raise it. :joints is a list of bones or :all (all when not given); :wrt is any of :kp :kd :strength :limit ([:kp :kd] when not given); :frames is 60 when not given. The engine works on it beside its frames and this word asks until it is done: inside the :code of a process it waits a frame between two asks, anywhere else it asks up to :tries times (600). (physics-grad :job n) asks again for a job that was still running."
  (let* ((w (%who 'physics-grad args))
         (o (%check-keys 'physics-grad (apply %opts (second w)) ["joints" "wrt" "frames" "tries" "job"])))
    (%grad-run 'physics-grad (first w) o)))

(defun %grad-rule-put (nm f)
  (set! %grad-rules (assoc %grad-rules (name nm) f))
  {:defined (name nm) :kind "grad-rule"})

(defmacro defgrad-rule (nm params &rest body)
  "(defgrad-rule careful (role param value slope) (* value (exp (* -0.3 (max -1 (min 1 slope)))))) makes a gradient rule: a function that is given one setting of one joint and its slope, and gives the setting's new value. role is the joint (\"shin.R\"), param the setting (:kp :kd :strength, or :lo :hi for the two ends of a range), value what it is now, slope how the loss changes when it is doubled (negative: raise it). *grad-scale* holds the loss of the round, to measure a slope against. Use it with (auto-tune :rule 'careful). The rule is also an ordinary function of that name, so (careful \"shin.R\" :kp 420 -0.5) tries it by hand."
  (unless (symbol? nm)
    (%fail (format #f "defgrad-rule: the rule's name comes first, written bare, got ~S" (%short nm))
           "(defgrad-rule careful (role param value slope) (* value (exp (* -0.3 (max -1 (min 1 slope))))))"))
  (unless (and (list? params) (= (length params) 4) (every? symbol? params))
    (%fail (format #f "defgrad-rule ~S: a rule takes four things, (role param value slope), got ~S" nm (%short params))
           "(defgrad-rule careful (role param value slope) (* value (exp (* -0.3 (max -1 (min 1 slope))))))"))
  (when (null? body)
    (%fail (format #f "defgrad-rule ~S: the rule has no body; its last form is the setting's new value" nm)
           "(defgrad-rule careful (role param value slope) (* value (exp (* -0.3 (max -1 (min 1 slope))))))"))
  (%free-name 'defgrad-rule nm "gradient rule")
  `(begin
     (defun ,nm ,params ,@body)
     (%grad-rule-put ',nm ,nm)))

(defun descend (role param value slope)
  "The built-in gradient rule of auto-tune: new = value * exp(-rate * clamp(slope / scale, -1, 1)), with rate = *grad-rate* (0.35) and scale = *grad-scale* (the loss of the round). A setting whose doubling would take the whole loss away is raised by 42 percent; one whose doubling would double the loss is lowered by 30 percent; a setting with no slope stays. (descend \"shin.R\" :kp 420 -0.02) tries it by hand; (auto-tune :rule 'descend) uses it."
  (if (> *grad-scale* 0)
      (* value (exp (* (- *grad-rate*) (clamp (/ slope *grad-scale*) -1 1))))
      value))
(%grad-rule-put 'descend descend)

(defun %grad-rule (who v)
  ;; :rule -> (its name, its function): the name of a rule, or a function of (role param value slope)
  (cond ((nil? v) (list "descend" (get %grad-rules "descend")))
        ((function? v) (list "the function given" v))
        ((or (symbol? v) (keyword? v) (string? v))
         (let* ((s (name v))
                (f (if (has-key? %grad-rules s)
                       (get %grad-rules s)
                       ;; a rule made in an earlier run comes back from the session as a plain function
                       (try (eval (string->symbol s)) (catch e nil)))))
           (unless (function? f)
             (%fail (format #f "~S: there is no gradient rule named ~S" who s)
                    (str (%choices s (map name (keys %grad-rules)))
                         ". (defgrad-rule name (role param value slope) new-value) makes one")))
           (list s f)))
        (else (%fail (format #f "~S: :rule is the name of a gradient rule, such as 'descend, got ~S" who (%short v))
                     "(defgrad-rule name (role param value slope) new-value) makes one"))))

(defun %round1 (x)
  (/ (round (* x 10.0)) 10.0))

(defun %tune-next (rule-name rule role now slopes)
  ;; one joint's settings after the rule has seen their slopes. now: {:kp :kd :strength :range}
  (let ((out now))
    (dolist (k (keys slopes))
      (let* ((p (name k))
             (slope (get slopes k))
             (old (cond ((member? p ["kp" "kd" "strength"]) (get now k nil))
                        ((not (%span? (get now :range nil))) nil)
                        ((= p "lo") (first (get now :range)))
                        ((= p "hi") (second (get now :range)))
                        (else nil))))
        (when (and (number? old) (number? slope))
          (let ((new (rule role k old slope)))
            (unless (number? new)
              (%fail (format #f "auto-tune: the rule ~S gave ~S for ~S ~S; a rule gives the setting's new value, a number" rule-name (%short new) role k)
                     "(defgrad-rule careful (role param value slope) (* value (exp (* -0.3 (max -1 (min 1 slope))))))"))
            (cond ((= p "lo") (set! out (assoc-in out ["range" 0] (%round1 new))))
                  ((= p "hi") (set! out (assoc-in out ["range" 1] (%round1 new))))
                  ((> new 0) (set! out (assoc out p (%round1 new))))
                  (else
                   (%fail (format #f "auto-tune: the rule ~S gave ~A for ~S ~S; a muscle's setting stays above 0" rule-name new role k)
                          "multiply the value, as descend does, and it cannot change sign")))))))
    ;; a range whose ends have crossed is no range: that joint keeps the one it had
    (if (and (has-key? now :range) (%span? (get now :range)) (not (%span? (get out :range))))
        (assoc out "range" (get now :range))
        out)))

(defun %tune-forms (who from to)
  ;; the joint-mod forms that take every joint from the settings in `from` to those in `to`: code as data
  (let ((forms '()))
    (dolist (k (keys to))
      (let ((role (name k))
            (a (get from k {}))
            (b (get to k))
            (m '()))
        (dolist (p [:kp :kd :strength])
          (when (and (number? (get b p nil)) (!= (get b p) (get a p nil)))
            (set! m (append m (list p (get b p))))))
        (unless (null? m)
          (set! forms (cons (append (list 'joint-mod who (str "muscle." role) :role role :mode "muscle") m) forms)))
        (when (and (%span? (get b :range nil)) (!= (get b :range) (get a :range nil)))
          (set! forms (cons (list 'joint-mod who (str "limit." role) :role role :mode "limit" :range (vec (get b :range))) forms)))))
    (reverse forms)))

(defun %tune-loss (g)
  (let ((loss (get g :loss nil)))
    (unless (number? loss)
      (%fail "auto-tune: the engine's answer has no :loss, so there is nothing to tune against"
             "(physics-grad :joints :all) shows what the engine answers; the figure needs (physics :on) and some frames of motion first"))
    loss))

(defun auto-tune (&rest args)
  "(auto-tune :joints :all :wrt [:kp :kd] :rounds 8 :frames 60 :rule 'descend :save #t) tunes the figure's muscles by itself while it moves. Each round it asks for the slopes (physics-grad), runs the rule on every setting, writes each change as a joint-mod form (code that is also data) and evaluates it; then it goes round again. It ends on the best state it saw: when the last round is not the best, that round's settings are put back, and when no round was better than the start the muscles are left as they were. Gives {:before (the loss at the start) :after (the loss it ends on) :rounds :forms (the joint-mod forms from the start to the end state, one for each joint that changed) :file}. Options: :joints and :wrt and :frames as in physics-grad, :rounds (8), :rule (the name of a gradient rule, 'descend when not given; defgrad-rule makes one), :save #t (the forms are given to the figure's RIG, so they hold for every figure of that rig, and written to assets/muscles/<rig>.lisp; without it they are given to this figure only)."
  (let* ((who 'auto-tune)
         (w (%who who args))
         (nm (first w))
         (o (%check-keys who (apply %opts (second w)) ["joints" "wrt" "rounds" "frames" "rule" "save" "tries"]))
         (rounds (if (has-key? o :rounds) (%want-int who "rounds" (get o :rounds) 1 200) 8))
         (keep (if (has-key? o :save) (%want-bool who "save" (get o :save)) #f))
         (rule (%grad-rule who (get o :rule nil)))
         (tuned (if keep (%figure-rig who nm) nm))
         (ask (select-keys o ["joints" "wrt" "frames" "tries"]))
         (g (%grad-run who nm ask))
         (loss0 (%tune-loss g))
         (start (get g :values {}))
         (best start)
         (best-loss loss0)
         (best-round 0)
         (r 0)
         (note nil))
    (while (< r rounds)
      (set! *grad-scale* (get g :loss))
      (let ((now (get g :values {}))
            (slopes (get g :grad {}))
            (next (get g :values {})))
        (dolist (k (keys slopes))
          (when (has-key? now k)
            (set! next (assoc next (name k) (%tune-next (first rule) (second rule) (name k) (get now k) (get slopes k))))))
        (dolist (f (%tune-forms tuned now next))
          (eval f)))
      (set! r (+ r 1))
      (set! g (%grad-run who nm ask))
      (when (< (%tune-loss g) best-loss)
        (set! best-loss (get g :loss))
        (set! best (get g :values {}))
        (set! best-round r)))
    ;; never leave the muscles worse than the best state that was seen
    (when (< best-round rounds)
      (dolist (f (%tune-forms tuned (get g :values {}) best))
        (eval f))
      (set! note (if (= best-round 0)
                     "no round lowered the loss, so the muscles were put back as they were at the start"
                     (format #f "round ~A was the best, so its settings were put back" best-round))))
    (let ((out {:before loss0 :after best-loss :rounds rounds :forms (%tune-forms tuned start best)
                :file (if keep (get (muscles-save nm) :file nil) nil)}))
      (if note (assoc out :note note) out))))

(defun muscles (&rest args)
  "(muscles) gives the whole muscle table of the current figure: {:rig \"kata_m\" :muscles [{:role \"shin.R\" :kp 420 :kd 38 :strength 240 :range [0 140]} ...]}. :kp is how stiff a muscle is, :kd how damped, :strength its greatest torque in newton-metres, :range the joint's range in degrees. (muscles \"fighter\") for another figure."
  (let ((w (%who 'muscles args)))
    (%no-more 'muscles (second w) "(muscles) or (muscles \"fighter\")")
    (select-keys (engine "anim.muscle" {:name (first w)}) [:rig :muscles])))

(defun muscles-save (&rest args)
  "(muscles-save) writes the current figure's muscle table to assets/muscles/<rig>.lisp, as joint-mod forms; the engine reads that file for every figure of the rig from then on. Gives {:file :forms}. (muscles-save \"fighter\") for another figure."
  (let ((w (%who 'muscles-save args)))
    (%no-more 'muscles-save (second w) "(muscles-save) or (muscles-save \"fighter\")")
    (select-keys (engine "anim.muscle" {:name (first w) :save #t}) [:file :forms])))

(defun muscles-load (&rest args)
  "(muscles-load) reads assets/muscles/<rig>.lisp again and gives the current figure those muscles, dropping what was tuned since. Gives the table, as (muscles) does. (muscles-load \"fighter\") for another figure."
  (let ((w (%who 'muscles-load args)))
    (%no-more 'muscles-load (second w) "(muscles-load) or (muscles-load \"fighter\")")
    (select-keys (engine "anim.muscle" {:name (first w) :load #t}) [:rig :muscles])))

;; -- hands and props

(defun %metres (who key v hi)
  (%want-num who key v)
  (unless (and (> v 0) (<= v hi))
    (%fail (format #f "~S: ~S must be above 0 and at most ~A, in METRES, got ~A" who (%called key) hi v)
           "a prop's sizes are in metres: a handle 1.6 cm thick is :r 0.016, one 26 cm long is :len 0.26"))
  v)

(defun %make-shape (kind opts sizes)
  ;; sizes: [option, the largest value that is still a prop], for every option the shape must have
  (let ((o (%check-keys kind (apply %opts opts) (map first sizes)))
        (out {:kind kind}))
    (dolist (s sizes)
      (let ((k (first s)))
        (unless (has-key? o k)
          (%fail (format #f "~S: :~S is missing" kind k)
                 (format #f "a ~S needs ~S, in metres" kind (string-join (map (lambda (x) (str ":" (first x))) sizes) " and "))))
        (set! out (assoc out k
                         (if (= k "size")
                             (vec (map (lambda (x) (%metres kind "size" x (second s))) (%want-vec3 kind "size" (get o k))))
                             (%metres kind k (get o k) (second s)))))))
    out))

(defun cylinder (&rest opts)
  "(cylinder :r 0.016 :len 0.26) is the shape of a prop: a round bar with that radius and length, in METRES (a sword's handle, a rail, a staff). Use it in defprop: (defprop prop-sword (cylinder :r 0.016 :len 0.26) :in :r-hand)."
  (%make-shape "cylinder" opts [["r" 2] ["len" 20]]))

(defun capsule (&rest opts)
  "(capsule :r 0.02 :len 0.3) is the shape of a prop: a round bar with round ends, radius and length in METRES. Use it in defprop: (defprop baton (capsule :r 0.02 :len 0.3) :in :l-hand)."
  (%make-shape "capsule" opts [["r" 2] ["len" 20]]))

(defun box (&rest opts)
  "(box :size [0.3 0.2 0.1]) is the shape of a prop: a block, its three sides in METRES. Use it in defprop: (defprop crate (box :size [0.3 0.2 0.1]) :at (world 22.0 2.6 33.0) :along [0 1 0])."
  (%make-shape "box" opts [["size" 20]]))

(defun ball (&rest opts)
  "(ball :r 0.11) is the shape of a prop: a ball with that radius in METRES. Use it in defprop: (defprop melon (ball :r 0.11) :in :l-hand)."
  (%make-shape "ball" opts [["r" 5]]))

(defun %prop-id (who what v)
  ;; a prop as the engine names it: the value defprop made, or the prop's name as a string
  (cond ((and (map? v) (has-key? v :prop)) (%text who "the prop" (get v :prop)))
        ((string? v) v)
        (else (%fail (format #f "~S: ~S takes a prop made with defprop, such as prop-sword, or the prop's name as a string; got ~S" who what (%short v))
                     "(defprop prop-sword (cylinder :r 0.016 :len 0.26) :in :r-hand) makes one, and prop-sword is then its name"))))

(defun %prop-hand (who v)
  ;; :in as the engine takes it: whose hand, and which one
  (let* ((other (and (map? v) (has-key? v :name) (has-key? v :role)))
         (role (cond (other (get v :role))
                     ((map? v) nil)
                     (else (%bone who v)))))
    (unless (member? role ["hand.L" "hand.R"])
      (%fail (format #f "~S: a prop rides in a hand, and ~S is not one" who (%short v))
             ":in :r-hand or :in :l-hand puts it in the current figure's hand; :in (bone-of \"fighter\" :r-hand) in another figure's"))
    (unless (or other (string? *figure*))
      (%fail (format #f "~S: :in needs a figure to hold the prop, and no figure is chosen. Run (figure \"name\" :rig \"kata_m\") first, or say whose hand: :in (bone-of \"name\" :r-hand)" who)))
    {:name (if other (get v :name) *figure*) :hand (if (= role "hand.R") "R" "L")}))

(defun %prop-put (nm shape opts)
  (let* ((id (name nm))
         (who (str "defprop " id))
         (o (%check-keys who (apply %opts opts) ["in" "at" "along" "mass" "show"]))
         (p {:id id}))
    (unless (and (map? shape) (member? (get shape :kind nil) ["cylinder" "capsule" "box" "ball"]))
      (%fail (format #f "~S: the shape comes after the name, got ~S" who (%short shape))
             "a shape is (cylinder :r 0.016 :len 0.26), (capsule :r 0.02 :len 0.3), (box :size [0.3 0.2 0.1]) or (ball :r 0.11), in metres"))
    (set! p (assoc p :shape shape))
    (cond ((and (has-key? o :in) (has-key? o :at))
           (%fail (format #f "~S: :in and :at both say where the prop is; give one" who)
                  ":in :r-hand puts it in a hand; :at (world 22.0 3.0 33.0) :along [1 0 0] stands it in the world"))
          ((has-key? o :in)
           (when (has-key? o :along)
             (%fail (format #f "~S: :along goes with :at; a prop in a hand lies as the hand holds it" who)))
           (set! p (assoc p :in (%prop-hand who (get o :in)))))
          ((has-key? o :at)
           (set! p (assoc p :at (%place who ":at" (get o :at))))
           (when (has-key? o :along)
             (set! p (assoc p :along (%want-vec3 who "along" (get o :along))))))
          (else
           (%fail (format #f "~S: say where the prop is" who)
                  ":in :r-hand puts it in a hand; :at (world 22.0 3.0 33.0) :along [1 0 0] stands it in the world")))
    (when (has-key? o :mass)
      (set! p (assoc p :mass (%want-range who "mass" (get o :mass) 0.001 500))))
    (when (has-key? o :show)
      (set! p (assoc p :show (%want-bool who "show" (get o :show)))))
    (engine "anim.prop" p)
    {:prop id}))

(defmacro defprop (nm shape &rest opts)
  "(defprop prop-sword (cylinder :r 0.016 :len 0.26) :in :r-hand :mass 1.2) makes a prop, a simple surface a hand can close on, and defines prop-sword as its place, {:prop \"prop-sword\"}: give that to (hand-intent :right :grip-surface prop-sword), or to any word that takes a place (the place of a prop is its grip). The shape is (cylinder :r :len), (capsule :r :len), (box :size [x y z]) or (ball :r), in metres. :in :r-hand puts it in that hand of the current figure at the natural grip; :at place :along [x y z] stands it in the world instead, (defprop rail (cylinder :r 0.02 :len 1.2) :at (world 22.0 3.0 33.0) :along [1 0 0]). :mass is in kilograms; :show #f hides it. The engine draws it. (props) lists the props."
  (unless (symbol? nm)
    (%fail (format #f "defprop: the prop's name comes first, written bare, got ~S" (%short nm))
           "(defprop prop-sword (cylinder :r 0.016 :len 0.26) :in :r-hand :mass 1.2)"))
  (%free-name 'defprop nm "prop")
  `(define ,nm (%prop-put ',nm ,shape (list ,@opts))))

(defun props (&rest args)
  "(props) lists the props the engine has: [{:id :shape :in or :at ...} ...]. (props :off prop-sword) takes one away."
  (cond ((null? args) (get (engine "anim.prop" {}) :props []))
        ((and (= (car args) :off) (not (null? (cdr args))) (null? (cddr args)))
         (get (engine "anim.prop" {:id (%prop-id 'props ":off" (cadr args)) :off #t}) :prop))
        (else (%fail (format #f "props: this is not understood: ~S" (%short args))
                     "(props) lists the props; (props :off prop-sword) takes one away"))))

(define %hand-forms ["relaxed" "open" "spread" "fist" "point" "pinch" "hook" "knife" "cup"])

(defun %hand-side (who v sides)
  (let ((s (string-downcase (%text who "the side" v))))
    (cond ((and (member? s ["left" "l"]) (member? "left" sides)) "left")
          ((and (member? s ["right" "r"]) (member? "right" sides)) "right")
          ((and (= s "both") (member? "both" sides)) "both")
          (else (%fail (format #f "~S: the hand comes first, and ~S is not one" who s)
                       (str "Choose from: " (string-join (map (lambda (x) (str ":" x)) sides) ", ")))))))

(defun %hand-reply (r)
  (if (has-key? r :hands) (get r :hands) (get r :hand)))

(defun hand-intent (&rest args)
  "(hand-intent :left :grip-surface prop-sword :tension 0.85 :cascade-lag 3) tells a hand what to do, and the hand solver does it: here the left hand closes on the prop, the fingers stop where they meet it and the palm cups to it, at 85 percent of its strength, each finger 3 frames after the one before. The hand is :left, :right or :both. Options: :grip-surface prop (a prop made with defprop, or its name as a string), :form (one of relaxed open spread fist point pinch hook knife cup), :tension 0..1 (how hard: pad pressure, grip force, a stiffer wrist), :cascade-lag n (frames between one finger and the next), :order 'pinky-first or 'index-first, :frames n (how long the closing takes, 10 when not given), :release #t (let go). A grip on a prop that stands in the world, or that rides in the other hand, closes the fingers on its shape where the hand is: the arm is not sent to the prop yet (bring the hand there with inpaint-target first), and the reply's :note says so. The rig needs its finger bones. Gives the hand's state, as (hand-state) does."
  (let* ((who 'hand-intent)
         (w (%who who args))
         (more (second w)))
    (when (null? more)
      (%fail "hand-intent: the hand comes first: :left, :right or :both"
             "(hand-intent :left :grip-surface prop-sword :tension 0.85 :cascade-lag 3)"))
    (let* ((side (%hand-side who (car more) ["left" "right" "both"]))
           (o (%check-keys who (apply %opts (cdr more)) ["grip_surface" "form" "tension" "cascade_lag" "order" "frames" "release"]))
           (p {:name (first w) :side side}))
      (when (empty? o)
        (%fail "hand-intent: say what the hand is to do"
               "(hand-intent :left :grip-surface prop-sword), (hand-intent :right :form 'fist :tension 0.6) or (hand-intent :left :release #t); (hand-state :left) reads the hand"))
      (when (has-key? o :grip_surface)
        (set! p (assoc p :grip (%prop-id who ":grip-surface" (get o :grip_surface)))))
      (when (has-key? o :form)
        (set! p (assoc p :form (%want-one who "form" (get o :form) %hand-forms))))
      (when (has-key? o :tension)
        (set! p (assoc p :tension (%want-range who "tension" (get o :tension) 0 1))))
      (when (has-key? o :cascade_lag)
        (set! p (assoc p :lag (%want-int who "cascade-lag" (get o :cascade_lag) 0 120))))
      (when (has-key? o :order)
        (set! p (assoc p :order (%want-one who "order" (get o :order) ["pinky-first" "index-first"]))))
      (when (has-key? o :frames)
        (set! p (assoc p :frames (%want-int who "frames" (get o :frames) 1 3600))))
      (when (has-key? o :release)
        (set! p (assoc p :release (%want-bool who "release" (get o :release)))))
      (%hand-reply (engine "anim.hand" p)))))

(defun hand-state (&rest args)
  "(hand-state :left) reads a hand: {:side :intent \"grip\" :state (closing, holding, opening or free) :contacts 11 (finger pads on the surface) :arch_deg (how far the palm cups) :grip_n (the grip force) :holds #t (does the grip hold the prop's weight) :slip_margin :tendon {:index :middle :ring :pinky} (how far each finger is pulled along by its neighbours)}. (hand-state) reads both, {:left {...} :right {...}}; (hand-state \"fighter\" :right) another figure's."
  (let* ((w (%who 'hand-state args))
         (more (second w)))
    (unless (null? more)
      (%no-more 'hand-state (cdr more) "(hand-state :left), (hand-state :right) or (hand-state) for both"))
    (%hand-reply (engine "anim.hand" {:name (first w)
                                     :side (if (null? more) "both" (%hand-side 'hand-state (car more) ["left" "right" "both"]))}))))

;; -- the phase-steered gait

(define %gait-dims ["slump" "bounce" "sway" "arms" "width" "cadence" "lift" "droop"])

(defun %gait-fetch ()
  ;; asks the engine for its gait styles, and remembers their names
  (let ((r (engine "anim.phase.styles" {})))
    (set! %gait-names (vec (map (lambda (s) (get s :name)) (get r :styles []))))
    r))

(defun %gait-known (who names)
  ;; every name must be a gait style the engine has. The list is asked for once, and again when a name is
  ;; new to it (a style file may have been added since).
  (when (nil? %gait-names)
    (%gait-fetch))
  (dolist (n names)
    (unless (member? n %gait-names)
      (%gait-fetch)
      (unless (member? n %gait-names)
        (%fail (format #f "~S: there is no gait style named ~S" who n)
               (str (%choices n %gait-names) ". (styles :gait) shows their numbers; (defstyle name :slump 0.7 ...) makes one"))))))

(defun %gait-style (who v)
  ;; :style-vector as the engine takes it: a name, a mix {name weight ...}, or the eight numbers
  (cond ((or (string? v) (symbol? v) (keyword? v))
         (%gait-known who [(name v)])
         (name v))
        ((and (map? v) (not (empty? v)))
         (let ((out {}) (names []))
           (dolist (k (keys v))
             (set! out (assoc out (name k) (%want-range who (str "the weight of " (name k)) (get v k) 0 1)))
             (set! names (append names [(name k)])))
           (%gait-known who names)
           out))
        ((and (seq? v) (= (length v) 8) (every? number? v))
         (vec (map (lambda (x) (%want-range who "a style number" x -1 1)) v)))
        (else
         (%fail (format #f "~S: :style-vector is a style's name, a mix such as {\"exhausted\" 0.6 \"proud\" 0.4}, or eight numbers; got ~S" who (%short v))
                (str "the eight numbers are " (string-join %gait-dims " ") ", each -1..1; (styles :gait) lists the named styles")))))

(defun steer-phase (&rest args)
  "(steer-phase :pace 0.7 :style-vector 'exhausted :turn-arc 45.0) steers the figure's gait while it walks: a brisk walk, in the style exhausted, on a path that bends 45 degrees a second to its left. The stride morphs into the new gait; the phase is never reset. Options: :pace (0 stand, 0.5 an everyday walk, 0.7 a brisk walk, about 0.8 the change to a run, 1.0 a run, 1.5 a sprint) or :speed in metres a second; :turn-arc (degrees the path bends each second, positive to the figure's left); :toward place (walk to a point and stop there); :style-vector (a named style, a mix such as {\"exhausted\" 0.6 \"proud\" 0.4}, or eight numbers slump bounce sway arms width cadence lift droop, each -1..1); :blend n (frames over which the change comes in, 20 when not given); :brain 'net or 'model (the trained network, or the gait model it learned from); :off #t (back to its clip). (steer-phase :pace 0) comes to a stand. Gives the gait's state, as (phase-state) does."
  (let* ((who 'steer-phase)
         (w (%who who args))
         (o (%check-keys who (apply %opts (second w)) ["pace" "speed" "style_vector" "turn_arc" "toward" "blend" "brain" "off"]))
         (p {:name (first w)}))
    (when (empty? o)
      (%fail "steer-phase: say what to change"
             "(steer-phase :pace 0.7 :style-vector 'exhausted :turn-arc 45.0); (phase-state) reads the gait"))
    (when (and (has-key? o :pace) (has-key? o :speed))
      (%fail "steer-phase: :pace and :speed both say how fast; give one"
             ":pace is 0 stand, 0.5 a walk, 1.0 a run, scaled to the figure's legs; :speed is metres a second"))
    (when (has-key? o :pace)
      (set! p (assoc p :pace (%want-range who "pace" (get o :pace) 0 2))))
    (when (has-key? o :speed)
      (set! p (assoc p :speed (%want-range who "speed" (get o :speed) 0 12))))
    (when (has-key? o :style_vector)
      (set! p (assoc p :style (%gait-style who (get o :style_vector)))))
    (when (has-key? o :turn_arc)
      (set! p (assoc p :turn (%want-range who "turn-arc" (get o :turn_arc) -720 720))))
    (when (has-key? o :toward)
      (set! p (assoc p :toward (%place who ":toward" (get o :toward)))))
    (when (has-key? o :blend)
      (set! p (assoc p :blend (%want-int who "blend" (get o :blend) 0 3600))))
    (when (has-key? o :brain)
      (set! p (assoc p :brain (%want-one who "brain" (get o :brain) ["net" "model"]))))
    (when (has-key? o :off)
      (set! p (assoc p :off (%want-bool who "off" (get o :off)))))
    (get (engine "anim.phase" p) :phase)))

(defun phase-state (&rest args)
  "(phase-state) reads the current figure's gait: {:on :phase 0.37 (where in the stride, 0..1) :pace :speed_mps :cadence_hz :stride_m :heading_deg :turn_dps :style {\"exhausted\" 1.0} :brain (\"net\" or \"model\": which one is walking) :feet {:left #t :right #f} (which are down) :path [[x z] ...] (the path ahead)}. (phase-state \"fighter\") for another figure."
  (let ((w (%who 'phase-state args)))
    (%no-more 'phase-state (second w) "(phase-state) or (phase-state \"fighter\")")
    (get (engine "anim.phase" {:name (first w)}) :phase)))

(defun %gait-style-put (nm opts)
  (let* ((s (%safe-name "defstyle" (%text 'defstyle "the style's name" nm)))
         (who (str "defstyle " s))
         (o (%check-keys who (apply %opts opts) %gait-dims))
         (dims {}))
    (when (empty? o)
      (%fail (format #f "~S: a gait style needs at least one of its eight numbers" who)
             "(defstyle weary :slump 0.7 :cadence -0.25 :lift -0.5 :sway 0.4 :arms -0.6 :droop 0.6). An action style is a name and a map instead: (defstyle \"brisk\" {:from \"souls\"})"))
    (dolist (k (keys o))
      (set! dims (assoc dims (name k) (%want-range who (name k) (get o k) -1 1))))
    (let ((r (engine "anim.phase.style" {:id s :dims dims})))
      (set! %gait-names nil)
      (get r :style))))

;; -- anatomy

(defun %anat-who (word args)
  ;; whose anatomy a word is about: (word "figure" ...), (word :rig "kata_m" ...), else the current figure
  ;; -> (the engine's params so far, what is left of the arguments)
  (if (and (not (null? args)) (= (car args) :rig))
      (begin
        (when (null? (cdr args))
          (%fail (format #f "~S: :rig needs the rig's name" word) (format #f "(~S :rig \"kata_m\")" word)))
        (list {:rig (%text word "rig" (cadr args))} (cddr args)))
      (let ((w (%who word args)))
        (list {:name (first w)} (second w)))))

(defun %skel-value (key v)
  (cond ((= key "stature")
         (%want-num 'skel "stature" v)
         (unless (and (>= v 0.5) (<= v 2.6))
           (%fail (format #f "skel: :stature is in METRES, between 0.5 and 2.6, got ~A" v)
                  "a figure 175 cm tall is (skel :stature 1.75)"))
         v)
        ((= key "mass")
         (%want-num 'skel "mass" v)
         (unless (and (>= v 10) (<= v 400))
           (%fail (format #f "skel: :mass is in KILOGRAMS, between 10 and 400, got ~A" v)
                  "(skel :mass 78)"))
         v)
        (else (%text 'skel "sex" v))))

(defun skel (&rest args)
  "(skel) gives the body the figure is held to: {:stature_m :mass_kg :sex :segments {role {:length_m :radius_m :mass_kg}} :joints {role {:kind :axis :range :strength_nm}}}. (skel :stature) reads one number and (skel :stature 1.75) writes it (metres; the masses, the strengths and the physics body follow); :mass (kilograms) and :sex are the others. (skel :joint :r-elbow) reads one joint, {:role :kind \"hinge\" :axis [-1 0 0] :range [0 150] :strength_nm 72}, and (skel :joint :r-elbow :range [0 145]) narrows it for this rig (:strength changes its greatest torque). The figure is the current one, or named first, or a rig with no figure: (skel :rig \"kata_m\")."
  (let* ((b (%anat-who 'skel args))
         (p (first b))
         (more (second b)))
    (cond ((null? more) (get (engine "anim.anat" p) :anat))
          ((= (car more) :joint)
           (when (null? (cdr more))
             (%fail "skel: :joint needs the joint's bone"
                    "(skel :joint :r-elbow) reads it; (skel :joint :r-elbow :range [0 145]) narrows it"))
           (let ((o (%check-keys "skel :joint" (apply %opts (cddr more)) ["range" "strength"]))
                 (q (assoc p :role (%bone 'skel (cadr more)))))
             (when (has-key? o :range)
               (set! q (assoc q :range (%want-span "skel :joint" "range" (get o :range)))))
             (when (has-key? o :strength)
               (%want-num "skel :joint" "strength" (get o :strength))
               (unless (> (get o :strength) 0)
                 (%fail (format #f "skel :joint: :strength is the joint's greatest torque in newton-metres and must be above 0, got ~A" (get o :strength))))
               (set! q (assoc q :strength (get o :strength))))
             (get (engine "anim.anat.joint" q) :joint)))
          (else
           (let ((key (%want-one 'skel "the number" (car more) ["stature" "mass" "sex"])))
             (cond ((null? (cdr more)) (get (engine "anim.anat" (assoc p :key key)) :value))
                   ((null? (cddr more))
                    (select-keys (engine "anim.anat" (merge p {:key key :value (%skel-value key (cadr more))})) [:key :value]))
                   (else (%fail "skel: one number at a time" "(skel :stature 1.75), then (skel :mass 80)"))))))))

(defun skel-fit (&rest args)
  "(skel-fit) says how the rig's own proportions sit against a human of the same stature: {:score (0..100) :notes [...] :segments {role {:ratio :off_pct}}}. A forearm with :ratio 1.04 is 4 percent longer than a person's. (skel-fit \"fighter\") for another figure, (skel-fit :rig \"kata_f\") for a rig with no figure."
  (let ((b (%anat-who 'skel-fit args)))
    (%no-more 'skel-fit (second b) "(skel-fit), (skel-fit \"fighter\") or (skel-fit :rig \"kata_f\")")
    (get (engine "anim.anat.fit" (first b)) :fit)))

(defun mano (&rest args)
  "(mano :left) gives the hand the figure is held to: {:length_m :digits {...} (lengths, joints and ranges of every finger) :pose {...} (its pose now, as shares of the hand shapes) :synergies [the names of the hand shapes]}. (mano :left :pose {\"fist\" 0.6 \"spread\" 0.2}) poses it as a mix of those shapes, each share 0..1. The hand is :left or :right; the figure is the current one, or named first, or a rig: (mano :rig \"kata_m\" :left)."
  (let* ((b (%anat-who 'mano args))
         (more (second b)))
    (when (null? more)
      (%fail "mano: the hand comes first: :left or :right"
             "(mano :left) reads the hand; (mano :left :pose {\"fist\" 0.6 \"spread\" 0.2}) poses it"))
    (let ((p (assoc (first b) :side (%hand-side 'mano (car more) ["left" "right"])))
          (o (%check-keys 'mano (apply %opts (cdr more)) ["pose"])))
      (when (has-key? o :pose)
        (let ((shares (get o :pose)) (out {}))
          (unless (and (map? shares) (not (empty? shares)))
            (%fail (format #f "mano: :pose is a map of hand shapes and the share of each, got ~S" (%short shares))
                   "(mano :left :pose {\"fist\" 0.6 \"spread\" 0.2}); (mano :left) lists the shapes under :synergies"))
          (dolist (k (keys shares))
            (set! out (assoc out (name k) (%want-range 'mano (str "the share of " (name k)) (get shares k) 0 1))))
          (set! p (assoc p :pose out))))
      (get (engine "anim.anat.hand" p) :hand))))

(defun anat-check (form)
  "(anat-check '(joint-mod \"fighter\" \"bad\" :role \"forearm.R\" :mode \"rotate\" :deg [0 0 25])) asks the anatomy what it would make of a joint-mod, without giving it: {:ok #f :why \"forearm.R is a hinge: it bends about one axis only; this asks 25 degrees of side bend\" :hint \"bend it with :deg [x 0 0], or turn the hand instead\" :clamped [...]}. The form is written exactly as it would be run, with a quote in front so that it is looked at and not run."
  (unless (and (list? form) (>= (length form) 3) (= (car form) 'joint-mod))
    (%fail (format #f "anat-check: give a joint-mod form with a quote in front, so that it is looked at and not run; got ~S" (%short form))
           "(anat-check '(joint-mod \"fighter\" \"bad\" :role \"forearm.R\" :mode \"rotate\" :deg [0 0 25]))"))
  (let ((vals '()))
    (dolist (x (cdr form))
      (set! vals (cons (eval x) vals)))
    (set! vals (reverse vals))
    (select-keys (engine "anim.anat.check"
                         {:name (%name-of (first vals))
                          :mod (merge {:id (%name-of (second vals))} (%mod-opts "anat-check" (cddr vals)))})
                 [:ok :why :hint :clamped])))

(defun export-clip (x &rest opts)
  "(export-clip \"ks_smash\" :to \"exports/ks_smash.glb\") bakes a clip, holds every frame of it to the anatomy, and writes a .glb file with the skeleton and the animation (Unreal reads it). The clip is a clip file's name, or a clip made by defclip. Options: :to (the file, ending in .glb), :rig (the rig it is baked on), :fps. Gives {:path :frames :bones :gate {:ok :held :worst}}: :held is how many frames the anatomy had to hold back, :worst the largest of them."
  (let* ((who 'export-clip)
         (r (%resolve who x))
         (v (second r))
         (o (%check-keys who (apply %opts opts) ["to" "rig" "fps"]))
         (p (if (has-key? v :beats) {:beats (get v :beats) :name (get v :name)} {:clip (get v :clip)})))
    (unless (= (first r) "clip")
      (%fail "export-clip: only Animation Kit clips are written to a .glb"
             "give a clip made by defclip, or a clip file's name as a string: (export-clip \"walk\" :to \"exports/walk.glb\")"))
    (when (has-key? o :rig)
      (set! p (assoc p :rig (%text who "rig" (get o :rig)))))
    (when (has-key? o :to)
      (unless (and (string? (get o :to)) (string-ends-with? (get o :to) ".glb"))
        (%fail (format #f "export-clip: :to is the file to write, a path that ends in .glb, got ~S" (%short (get o :to)))
               "(export-clip \"walk\" :to \"exports/walk.glb\")"))
      (set! p (assoc p :out (get o :to))))
    (when (has-key? o :fps)
      (set! p (assoc p :fps (%want-int who "fps" (get o :fps) 1 240))))
    (select-keys (engine "anim.export" p) [:path :frames :bones :gate])))

;; -- the clock, for recording

(defun anim-clock (&rest opts)
  "(anim-clock :manual #t) stops every figure from following real time: from then on they move only when (anim-step ...) says so, which is how a recording gets exactly even frames. (anim-clock :manual #f) gives them back to real time. (anim-clock) reads it. Gives {:manual :time_s}."
  (let ((o (%check-keys 'anim-clock (apply %opts opts) ["manual"])))
    (get (engine "anim.clock" (if (has-key? o :manual) {:manual (%want-bool 'anim-clock "manual" (get o :manual))} {})) :clock)))

(defun %ratio (x)
  ;; 1/30 as it is written -> the number; anything else as it is
  (let* ((s (if (symbol? x) (name x) ""))
         (i (string-index s "/")))
    (if i
        (let ((a (string->number (substring s 0 i)))
              (b (string->number (substring s (+ i 1)))))
          (if (and a b (!= b 0)) (/ (* 1.0 a) b) x))
        x)))

(defun %anim-step (dt)
  (%want-num 'anim-step "the step" dt)
  (unless (and (> dt 0) (<= dt 1))
    (%fail (format #f "anim-step: the step is in SECONDS, above 0 and at most 1, got ~A" dt)
           "one frame of a recording at 30 frames a second is (anim-step 1/30)"))
  (get (engine "anim.clock" {:step dt}) :clock))

(defmacro anim-step (dt)
  "(anim-step 1/30) moves every figure on by exactly that much time, in seconds, on the next frame. It works while the clock is manual, (anim-clock :manual #t). The step may be written as a fraction, 1/30 or 1/60, or as a number, 0.05. Gives {:manual :time_s}."
  `(%anim-step ,(%ratio dt)))

;; -- takes and films: what a figure really does, as a clip

(defun %take-row (r)
  (select-keys r [:name :state :figure :rig :fps :frames :seconds :so_far_s :moved_m :path_m :turned_deg :path]))

(defun %take-name (who v)
  (let ((s (%text who ":as" v)))
    (when (= s "")
      (%fail (format #f "~S: the take's name is empty" who) "a take is named like a clip: \"tired_walk\""))
    s))

(defun take (&rest args)
  "(take \"hero\" :as \"tired_walk\" :seconds 2) records what the figure REALLY does for that long, frame by frame: its clip with the joint-mods, the steering, the physics body and the hands on top. When it is done the take is a clip of that name: (check \"tired_walk\"), (film \"tired_walk\"), (sheet \"tired_walk\"), (play \"tired_walk\"). Options: :fps (30); :place #t keeps where the figure stood and faced (otherwise the take starts at the origin, facing ahead); :wait #t answers only when the take is done. (take \"hero\" :stop #t) ends a take early and keeps what it has. A take may not have the name of a clip file, and it plays on the rig it was recorded on. Gives {:name :state :figure :fps :seconds}, the state \"recording\" or \"done\", and once it is done :frames :moved_m :turned_deg as well. For frames of exactly equal length record on the manual clock: (anim-clock :manual #t), then one (anim-step 1/30) for each frame."
  (let* ((w (%who 'take args))
         (o (%check-keys 'take (apply %opts (second w)) ["as" "seconds" "fps" "place" "stop" "wait"])))
    (if (and (has-key? o :stop) (%want-bool 'take "stop" (get o :stop)))
        (%take-row (get (engine "anim.take" {:name (first w) :stop #t}) :take))
        (begin
          (unless (has-key? o :as)
            (%fail "take: the take needs a name to be kept under, :as" "(take \"hero\" :as \"tired_walk\" :seconds 2)"))
          (unless (has-key? o :seconds)
            (%fail "take: say how long to record, :seconds" "(take \"hero\" :as \"tired_walk\" :seconds 2)"))
          (let* ((nm (%take-name 'take (get o :as)))
                 (p {:name (first w) :as nm :seconds (%want-range 'take "seconds" (get o :seconds) 0.01 60)})
                 (p (if (has-key? o :fps) (assoc p :fps (%want-range 'take "fps" (get o :fps) 1 120)) p))
                 (p (if (has-key? o :place) (assoc p :place (%want-bool 'take "place" (get o :place))) p))
                 (r (get (engine "anim.take" p) :take))
                 (tries 0))
            (when (and (has-key? o :wait) (%want-bool 'take "wait" (get o :wait)))
              ;; each question is answered on a frame of the engine, so this waits without spinning
              (while (and (= (get r :state) "recording") (< tries 20000))
                (set! r (get (engine "anim.take" {:as nm}) :take))
                (set! tries (+ tries 1))))
            (%take-row r))))))

(defun takes ()
  "(takes) lists the takes there are: the ones made since the engine started and the ones saved to files. Gives {:takes [{:name :state :figure :rig :frames :seconds :moved_m :turned_deg} ...] :recording [...]}."
  (let ((r (engine "anim.take" {})))
    {:takes (vec (map %take-row (get r :takes []))) :recording (vec (map %take-row (get r :recording [])))}))

(defun take-state (nm)
  "(take-state \"tired_walk\") says how far a take is: {:name :state \"recording\" :so_far_s} while it records, {:state \"done\" :frames :seconds :moved_m :turned_deg} after."
  (%take-row (get (engine "anim.take" {:as (%take-name 'take-state nm)}) :take)))

(defun save-take (nm)
  "(save-take \"tired_walk\") writes a finished take to assets/anims/takes/tired_walk.take.json, where it is found again after the engine is started anew. Gives the take's row with :path."
  (%take-row (get (engine "anim.take" {:as (%take-name 'save-take nm) :save #t}) :take)))

(defun drop-take (nm)
  "(drop-take \"tired_walk\") forgets a take, and removes its file if it was saved. Gives {:dropped #t or #f :name}."
  (select-keys (engine "anim.take" {:as (%take-name 'drop-take nm) :drop #t}) [:dropped :name]))

(defun film (x &keys more)
  "(film clip-or-take) draws a film strip for judging motion over time: 16 frames seen from the side and from the front by a camera that goes and turns with the figure, and under them curves over the same frames: the height of the pelvis, how far each sole is off the floor, the speed over the ground, the most any joint turns in a frame, and when each foot touches the floor. A hitch, a pop, a sliding foot or a run that never leaves the ground shows here and not in one picture. x is a clip made by defclip, a clip file's name, or a take's name. Options: :cells (16, up to 48), :from and :to (frames), :out \"folder\", :rig. Gives {:film \"...png\" :frames [from to] :numbers {:bob_cm :hitch_mm [mm frame] :speed_mps [low high mean] :turn_deg [deg frame bone] :flight_frames :one_foot_frames :both_feet_frames ...} :score :pass :fails :hints}."
  (let* ((r (%resolve 'film x)) (m (%norm 'film more)))
    (unless (= (first r) "clip")
      (%fail "film: only clips and takes are filmed" "(film \"walk\"), (film my-clip) or (film \"a_take\")"))
    (let ((o (%live-opts 'film m ["out" "rig" "cells" "from" "to"])))
      (dolist (k ["cells" "from" "to"])
        (when (has-key? o k)
          (%want-int 'film k (get o k) 0 100000)))
      (engine "anim.film" (merge (second r) o)))))

;; ---- the listener's own words (the ones that need only the engine) --------------------------------

(defun lt ()
  "(lt) listen to target, as in GOAL: asks the engine who it is and what it is doing: {:engine version :api :map :state :frame :ready :busy}. An error of kind no-server means nothing is listening on the port."
  (let ((p (engine "engine.ping" {}))
        (s (engine "engine.status" {})))
    {:engine (get p :version nil) :api (get p :api nil) :map (get s :map nil) :state (get s :state nil)
     :frame (get s :frame nil) :ready (get (get s :ready {}) :all nil) :busy (get s :busy nil)}))
