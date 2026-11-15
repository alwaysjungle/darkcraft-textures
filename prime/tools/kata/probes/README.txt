KATA live probes (engine/ea_kata/KATA.md): each one starts a hidden engine, drives one solver with the Lisp
words through goal.exe, takes pictures and prints every reply. They need a release build of the engine and of
goal.exe (engine/ea_goal). Run ONE at a time, through the heavy lock:

    bash tools/heavy.sh bash tools/kata/probes/walk_live_probe.sh my_run

Pictures and calls.log go to target/kata_probes/<name> (or $KATA_PROBE_OUT/<name>). LOOK at the pictures: a
probe that ends with "0 failed" has only shown that the engine answered.

  phys_live_probe.sh     physics on, state, shoves, reset
  inpaint_live_probe.sh  inpaint-target, lock, release, the owner's example line
  walk_live_probe.sh     steer-phase: walk, styles, turn, run, stand; then the same on the physics body
  hand_live_probe.sh     defprop, hand-intent (grip, release, forms), props
  anat_live_probe.sh     joint-mod judged and held by the anatomy, anat-check, skel, skel-fit
  grad_live_probe.sh     physics-grad, muscle and range joint-mods, auto-tune, a rule written on the spot
  phase_live_probe.sh    the phase network (:brain 'net) against the gait model
