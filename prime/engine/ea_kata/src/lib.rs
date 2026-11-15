//! KATA: the solvers behind World Planner's Animation Kit.
//!
//! A figure in the engine is a rig with a hundred or more bones. KATA sees it as a BODY: about twenty rigid
//! links with mass, joints with muscles, and points that touch the floor (`spec`). On that body it runs
//! five solvers, each steered live from the GOAL listener (KATA.md has the commands):
//!
//! 1. `sim` + `track` + `plan`: a physics body driven by muscle torques and ground forces, and a planner that
//!    fills in the whole body from a few targets ("put the right hand there in 15 frames, pelvis first").
//! 2. `grad`: the same physics run backward through time, so the exact effect of every muscle setting on the
//!    error is known and Lisp can rewrite the settings (the tuner is the Lisp word auto-tune).
//! 3. `hand`: a hand that closes on a surface with tendons, a palm that cups and fingers that lag.
//! 4. `gait` + `nn` + `phase`: walking and running as one continuous function of phase, path and style.
//! 5. `anat`: what a human body is (lengths, masses, joint axes and ranges, volumes), which bounds all of it.
//!
//! The engine ties them together (`src/anim/kata.rs` and its `kata_*.rs` files in World Planner: brain or
//! clip, then planner, then physics, then hands). Everything is metres, kilograms, seconds and radians; +Y is up,
//! +Z is forward and +X is the figure's left (the Animation Kit's space). No dependencies, no unsafe code, no
//! clock and no system randomness: the same input gives the same output, bit for bit.
#![forbid(unsafe_code)]

pub mod geom;
pub mod spec;

#[cfg(feature = "math")]
pub mod ad;
#[cfg(feature = "math")]
pub mod linalg;
#[cfg(feature = "math")]
pub mod math;

#[cfg(feature = "anat")]
pub mod anat;
#[cfg(feature = "kin")]
pub mod kin;
#[cfg(feature = "nn")]
pub mod nn;

#[cfg(feature = "body")]
pub mod body;
#[cfg(feature = "body")]
pub mod dynamics;
#[cfg(feature = "sim")]
pub mod sim;
#[cfg(feature = "grad")]
pub mod grad;

#[cfg(feature = "hand")]
pub mod hand;
#[cfg(feature = "gait")]
pub mod gait;
#[cfg(feature = "plan")]
pub mod plan;
#[cfg(feature = "phase")]
pub mod phase;
#[cfg(feature = "track")]
pub mod track;
