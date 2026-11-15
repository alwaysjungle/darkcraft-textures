;; core.lisp: the part of the language that is written in the language itself.
;; Loaded into every interpreter before anything else. GOAL.md Part 1 is the contract.
;; Functions that take a function argument live here (not in Rust) so that they are counted by the
;; step budget and can pause like any other code.

;; ---- sequences -------------------------------------------------------------------------------

(defun map (f s &rest more)
  "(map f s...) calls f on each element, or on the matching elements of several sequences (stopping at the shortest). The result has the kind of the first sequence."
  (let ((out '()))
    (if (null? more)
        (dolist (x s) (set! out (cons (f x) out)))
        (dolist (row (apply zip s more)) (set! out (cons (apply f row) out))))
    (%like s (reverse out))))

(defun filter (f s)
  "(filter f s) keeps the elements for which (f x) is true."
  (let ((out '()))
    (dolist (x s) (when (f x) (set! out (cons x out))))
    (%like s (reverse out))))

(defun remove (f s)
  "(remove f s) drops the elements for which (f x) is true."
  (let ((out '()))
    (dolist (x s) (unless (f x) (set! out (cons x out))))
    (%like s (reverse out))))

(defun for-each (f s &rest more)
  "(for-each f s...) calls f on each element for its effect. Returns nil."
  (if (null? more)
      (dolist (x s) (f x))
      (dolist (row (apply zip s more)) (apply f row)))
  nil)

(defun reduce (f &rest args)
  "(reduce f init s) folds s from the left starting at init: (f (f init a) b)... (reduce f s) starts at the first element."
  (let ((n (length args)))
    (cond ((= n 2)
           (let ((acc (first args)))
             (dolist (x (second args)) (set! acc (f acc x)))
             acc))
          ((= n 1)
           (let ((s (first args)))
             (when (empty? s)
               (raise {:kind "value" :message "reduce: an empty sequence needs a starting value" :hint "(reduce f init s)"}))
             (let ((acc (first s)))
               (dolist (x (rest s)) (set! acc (f acc x)))
               acc)))
          (else (raise {:kind "arity" :message "reduce takes (reduce f init s) or (reduce f s)"})))))

(defun find (f s)
  "(find f s) is the first element for which (f x) is true, or #f."
  (dolist (x s #f) (when (f x) (return x))))

(defun any? (f s)
  "(any? f s) is #t when (f x) is true for some element."
  (dolist (x s #f) (when (f x) (return #t))))

(defun every? (f s)
  "(every? f s) is #t when (f x) is true for every element."
  (dolist (x s #t) (unless (f x) (return #f))))

(defun count (f s)
  "(count f s) is how many elements make (f x) true."
  (let ((n 0))
    (dolist (x s) (when (f x) (set! n (+ n 1))))
    n))

(defun %merge (a b less?)
  ;; a and b are lists already in order. Stable: an element of b goes first only when it is strictly less.
  (let ((out '()))
    (while (and (pair? a) (pair? b))
      (if (less? (car b) (car a))
          (begin (set! out (cons (car b) out)) (set! b (cdr b)))
          (begin (set! out (cons (car a) out)) (set! a (cdr a)))))
    (append (reverse out) a b)))

(defun %merge-sort (lst less?)
  (let ((n (length lst)))
    (if (< n 2)
        lst
        (let ((half (quotient n 2)))
          (%merge (%merge-sort (take lst half) less?)
                  (%merge-sort (drop lst half) less?)
                  less?)))))

(defun sort (s &optional less?)
  "(sort s) orders numbers or strings. (sort s less?) orders with your test: (less? a b) is true when a must come before b. Stable."
  (if less?
      (%like s (%merge-sort (vector->list s) less?))
      (%sort s)))

(defun sort-by (f s)
  "(sort-by f s) orders the elements by (f x), which must give numbers or strings. Stable."
  (%sort-keys (map f s) s))

(defun identity (x)
  "(identity x) is x."
  x)

;; ---- maps ------------------------------------------------------------------------------------

(defun update (m k f &rest args)
  "(update m k f arg...) is m with the value at k replaced by (f old arg...)."
  (assoc m k (apply f (get m k) args)))

(defun update-in (m path f &rest args)
  "(update-in m [k1 k2] f arg...) is m with the value at the path replaced by (f old arg...)."
  (assoc-in m path (apply f (get-in m path) args)))

;; ---- macros ----------------------------------------------------------------------------------

(defmacro with-gensyms (names &rest body)
  "(with-gensyms (a b) body...) binds each name to a fresh symbol while the body builds a macro expansion."
  `(let ,(map (lambda (n) (list n '(gensym))) names) ,@body))

(defun %case-clause (v clause)
  (unless (pair? clause)
    (raise {:kind "syntax" :message (format #f "case: a clause must be a list ((key...) body...), got ~A" clause)}))
  (let ((head (car clause))
        (body (cdr clause)))
    (cond ((= head 'else) `(else ,@body))
          ((and (pair? head) (= (car head) 'quote)) `((= ,v ,head) ,@body))
          ((seq? head) `((or ,@(map (lambda (k) `(= ,v ,k)) head)) ,@body))
          (else `((= ,v ,head) ,@body)))))

(defmacro case (subject &rest clauses)
  "(case x ((k1 k2) body...) ((k3) body...) (else body...)) compares x with = to each key. Keys are evaluated: quote symbols."
  (let ((n (length clauses)) (i 0))
    (dolist (clause clauses)
      (set! i (+ i 1))
      (when (and (pair? clause) (= (car clause) 'else) (< i n))
        (raise {:kind "syntax" :message "case: the else clause must be the last clause"}))))
  (with-gensyms (v)
    `(let ((,v ,subject))
       (cond ,@(map (lambda (clause) (%case-clause v clause)) clauses)))))

(defmacro +! (place &rest amounts)
  "(+! place n...) adds to a variable or a (-> name key...) place."
  `(set! ,place (+ ,place ,@amounts)))

(defmacro -! (place amount &rest more)
  "(-! place n...) subtracts from a place."
  `(set! ,place (- ,place ,amount ,@more)))

(defmacro *! (place &rest amounts)
  "(*! place n...) multiplies a place."
  `(set! ,place (* ,place ,@amounts)))

(defmacro /! (place amount &rest more)
  "(/! place n...) divides a place."
  `(set! ,place (/ ,place ,amount ,@more)))

(defmacro 1+! (place)
  "(1+! place) adds one to a place."
  `(set! ,place (+ ,place 1)))

(defmacro 1-! (place)
  "(1-! place) subtracts one from a place."
  `(set! ,place (- ,place 1)))

(defmacro seek! (place target step)
  "(seek! place target step) moves the value in a place toward target by at most step."
  `(set! ,place (seek ,place ,target ,step)))

(defmacro push! (place x)
  "(push! place x) appends x to the end of the vector or list held by a place. On a vector this is one step; a list is copied each time, so collect into a vector, or use cons! and reverse at the end."
  (if (and (pair? place) (= (car place) '->))
      `(set! (,@place (%end)) ,x)
      `(set! (-> ,place (%end)) ,x)))

(defmacro cons! (place x)
  "(cons! place x) puts x on the front of the list held by a place."
  `(set! ,place (cons ,x ,place)))

;; ---- processes and states (GOAL.md Part 5) -----------------------------------------------------

(define self "Inside a handler of a process: the process itself, a map of its fields. (set! (-> self timer) 0) keeps a value there for later frames. Outside a process it is nil." nil)

(defmacro behavior (params &rest body)
  "(behavior (arg...) body...) inside defstate: one handler of a state. It is a function in which self is the process."
  `(lambda ,params ,@body))

(defmacro defstate (state-name parents &rest handlers)
  "(defstate name (type) :event f :enter f :exit f :trans f :code f :post f) defines a state for processes. Each handler is a (behavior (args...) body...) or a function; any subset, in any order. :enter and :code receive the arguments of (go name arg...) or (process-spawn name arg...); :code is a coroutine and may (suspend); :trans runs at the start of every frame, :post at its end, :exit when the state is left; :event is (behavior (proc argc message block) ...) and answers send-event."
  (unless (symbol? state-name)
    (raise {:kind "syntax" :message (format #f "defstate: the first word is the state's name, got ~A" state-name)}))
  `(define ,state-name (%make-state ',state-name ',parents ,@handlers)))
