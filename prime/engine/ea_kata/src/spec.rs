//! The neutral description of a body, a pose and a hand: plain data that every solver reads.
//!
//! BODY REST SPACE. A body is described standing in its rest pose on a floor at y = 0, facing +Z, with +X to
//! its left. Every position in a `BodySpec` is in that space, in metres.
//!
//! LINK FRAMES. A link is one rigid piece (pelvis, thigh, forearm...). Its frame has its origin at the link's
//! joint (`anchor`) and, in the rest pose, axes parallel to the world's. So in the rest pose every link's
//! orientation is the identity, whatever way its bone points.
//!
//! POSE. `Pose::rot[i]` is link i's turn relative to its parent, written in the parent's frame (for link 0:
//! relative to the world). All are the identity at rest. A link's world orientation is its parent's world
//! orientation times `rot[i]`; its joint sits at the parent's joint plus the parent's orientation applied to
//! `anchor[i] - anchor[parent]`. `Pose::root` is the world position of link 0's joint. This is exactly the
//! Animation Kit's `Pose::rot` for the bone a link stands for, so poses pass between the two without a change
//! of axes.
//!
//! NAMES. A link is named by the kit's role for its bone: "pelvis", "spine", "chest", "neck", "head",
//! "clavicle.L", "upperarm.L", "forearm.L", "hand.L", "thigh.L", "shin.L", "foot.L", "toe.L" and the same
//! with ".R". A body may leave some out (no clavicles, no toes); solvers look links up by name.
use crate::geom::{IDENT, Q4, V3};

/// How a link is joined to its parent
#[derive(Clone, Debug, PartialEq)]
pub enum Joint {
    /// Link 0 only: free in space (three ways to move, three to turn)
    Free,
    /// Turns any way (three degrees of freedom): hip, shoulder, spine, neck, wrist, ankle
    Ball,
    /// Turns about one axis only (unit vector, parent frame = rest space axes): elbow, knee, toe.
    /// The axis is signed so that the natural bend (flexion) is a positive angle about it.
    Hinge { axis: V3 },
}

impl Joint {
    /// How many ways the joint moves
    pub fn dof(&self) -> usize {
        match self {
            Joint::Free => 6,
            Joint::Ball => 3,
            Joint::Hinge { .. } => 1,
        }
    }
}

/// A link's volume in body rest space: for its inertia and for telling when two parts of the body meet
#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    /// A rod with round ends from `a` to `b`, radius `r` (limbs, trunk pieces)
    Capsule { a: V3, b: V3, r: f64 },
    /// A box from corner `lo` to corner `hi` (feet)
    Box { lo: V3, hi: V3 },
    /// A ball (head)
    Ball { c: V3, r: f64 },
}

/// A point of a link that can press on the floor
#[derive(Clone, Debug, PartialEq)]
pub struct Contact {
    /// Where it is, body rest space
    pub at: V3,
    /// Its radius (0 for a corner of a sole)
    pub r: f64,
    /// Friction against the floor (about 0.9 for a sole)
    pub mu: f64,
}

/// One rigid piece of the body
#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    /// The kit's role for this piece ("thigh.L")
    pub name: String,
    /// The link it hangs from. Parents come before children; link 0 has none
    pub parent: Option<usize>,
    pub joint: Joint,
    /// Where its joint is at rest (body rest space)
    pub anchor: V3,
    /// Where its bone ends at rest: the next main link's joint, or its tip (fingertips for a hand, toe tip)
    pub end: V3,
    /// The point a target on this link means: the palm's centre for a hand, the middle of the sole for a
    /// foot, the middle of the head, and the joint itself for the rest
    pub point: V3,
    /// Kilograms
    pub mass: f64,
    /// Centre of mass at rest (body rest space)
    pub com: V3,
    pub shape: Shape,
    /// Which axis (0 x, 1 y, 2 z) the bone mostly lies along: the twist axis for `limit` (see geom::split)
    pub twist: usize,
    /// How far the joint may turn, radians, as [lowest, highest] for each of the three angles of
    /// `geom::split(twist, rot)`. For a hinge only `limit[0]` counts: the angle about its axis.
    pub limit: [[f64; 2]; 3],
    /// Muscle spring, N·m per radian of error (every axis of the joint)
    pub kp: f64,
    /// Muscle damping, N·m per radian per second
    pub kd: f64,
    /// The most torque the muscles of this joint give, N·m
    pub strength: f64,
    /// Points that can press on the floor
    pub contacts: Vec<Contact>,
}

/// A whole body
#[derive(Clone, Debug, PartialEq)]
pub struct BodySpec {
    /// The rig it was made from ("kata_m"), or "humanoid" for the anatomical standard
    pub name: String,
    pub links: Vec<Link>,
    /// Standing height, metres
    pub stature: f64,
    /// Kilograms: the sum of the links' masses
    pub mass: f64,
}

impl BodySpec {
    /// The index of the link with this name
    pub fn find(&self, name: &str) -> Option<usize> {
        self.links.iter().position(|l| l.name == name)
    }

    pub fn children(&self, i: usize) -> Vec<usize> {
        (0..self.links.len()).filter(|&k| self.links[k].parent == Some(i)).collect()
    }

    /// The number of ways the whole body moves (6 for the root, 3 a ball, 1 a hinge)
    pub fn dof(&self) -> usize {
        self.links.iter().map(|l| l.joint.dof()).sum()
    }

    /// Length of the leg at rest: hip joint to the floor (0.0 without a "thigh.L")
    pub fn leg(&self) -> f64 {
        self.find("thigh.L").map(|i| self.links[i].anchor[1]).unwrap_or(0.0)
    }

    /// Says what is wrong with a body description, or Ok
    pub fn check(&self) -> Result<(), String> {
        if self.links.is_empty() {
            return Err("a body needs at least one link".into());
        }
        for (i, l) in self.links.iter().enumerate() {
            match (&l.joint, l.parent) {
                (Joint::Free, None) if i == 0 => {}
                (Joint::Free, _) => return Err(format!("link {i} \"{}\": only link 0 is free, and it has no parent", l.name)),
                (_, None) => return Err(format!("link {i} \"{}\" has no parent: only link 0 is the root", l.name)),
                (_, Some(p)) if p >= i => return Err(format!("link {i} \"{}\": its parent {p} must come before it", l.name)),
                _ => {}
            }
            if let Joint::Hinge { axis } = &l.joint {
                let n = (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2]).sqrt();
                if (n - 1.0).abs() > 1e-6 {
                    return Err(format!("link \"{}\": its hinge axis must have length 1, it has {n:.4}", l.name));
                }
            }
            if !(l.mass > 0.0) {
                return Err(format!("link \"{}\" must have mass (it has {})", l.name, l.mass));
            }
            if l.twist > 2 {
                return Err(format!("link \"{}\": twist is 0, 1 or 2", l.name));
            }
            if self.links.iter().filter(|o| o.name == l.name).count() != 1 {
                return Err(format!("two links are named \"{}\"", l.name));
            }
        }
        Ok(())
    }
}

/// Where a body is: see POSE at the top of this file
#[derive(Clone, Debug, PartialEq)]
pub struct Pose {
    /// World position of link 0's joint, metres
    pub root: V3,
    /// One turn per link, relative to its parent, identity at rest
    pub rot: Vec<Q4>,
}

impl Pose {
    /// The rest pose of a body, standing where it was described
    pub fn rest(spec: &BodySpec) -> Pose {
        Pose { root: spec.links[0].anchor, rot: vec![IDENT; spec.links.len()] }
    }
}

/// The angle a hinge is bent by, radians (-pi..pi): the part of `q` about `axis`
pub fn hinge_angle(axis: V3, q: Q4) -> f64 {
    let q = if q[3] < 0.0 { [-q[0], -q[1], -q[2], -q[3]] } else { q };
    2.0 * (q[0] * axis[0] + q[1] * axis[1] + q[2] * axis[2]).atan2(q[3])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

impl Side {
    /// ".L" or ".R", the ending of the kit's role names
    pub fn tag(self) -> &'static str {
        match self {
            Side::Left => ".L",
            Side::Right => ".R",
        }
    }
}

/// HAND REST SPACE: origin at the wrist (the hand bone's joint), axes parallel to body rest space, the hand as
/// it is in the body's rest pose. Positions in metres.
///
/// One joint of a finger or of the thumb
#[derive(Clone, Debug, PartialEq)]
pub struct HandJoint {
    /// The kit's role of the bone this joint turns ("digit.index.1.L")
    pub name: String,
    /// Where the joint is (hand rest space)
    pub at: V3,
    /// The axis it closes about (unit, hand rest space): a positive turn about it curls the finger shut
    pub flex: V3,
    /// The axis it spreads about (unit), or zero for a pure hinge (the two end joints of a finger)
    pub spread: V3,
    /// [most open, most closed], radians about `flex` (most open is usually a little negative)
    pub flex_range: [f64; 2],
    /// [one way, the other], radians about `spread`
    pub spread_range: [f64; 2],
    /// Half the thickness of the finger segment that follows this joint
    pub r: f64,
}

/// A thumb or a finger: its joints from the palm outward and its tip. A finger whose rig has a palm bone
/// (metacarpal) has that joint first; the rest are knuckle, middle joint, end joint.
#[derive(Clone, Debug, PartialEq)]
pub struct Digit {
    /// "thumb", "index", "middle", "ring" or "pinky"
    pub name: String,
    pub joints: Vec<HandJoint>,
    /// The fingertip at rest (hand rest space)
    pub tip: V3,
    /// True when `joints[0]` is a palm bone (it cups the palm; it is not a knuckle)
    pub palm_bone: bool,
}

/// A hand, as the hand solver sees it
#[derive(Clone, Debug, PartialEq)]
pub struct HandSpec {
    pub side: Side,
    /// Thumb, index, middle, ring, pinky (a rig may have fewer)
    pub digits: Vec<Digit>,
    /// The middle of the palm (hand rest space)
    pub palm: V3,
    /// Out of the palm, the way it faces (unit)
    pub normal: V3,
    /// Across the palm from the pinky side to the index side (unit)
    pub across: V3,
    /// Wrist to the tip of the middle finger, metres
    pub length: f64,
}

/// A hand's pose: for each digit and joint, the joint's turn from rest relative to the joint before it,
/// in hand rest axes (the kit's convention, so it goes straight into the kit's `Pose::rot` of that bone)
#[derive(Clone, Debug, PartialEq)]
pub struct HandPose {
    pub rot: Vec<Vec<Q4>>,
}

impl HandPose {
    pub fn rest(spec: &HandSpec) -> HandPose {
        HandPose { rot: spec.digits.iter().map(|d| vec![IDENT; d.joints.len()]).collect() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{qaxis, X};

    #[test]
    fn a_hinge_reads_its_own_angle() {
        for a in [-2.5, -0.3, 0.0, 0.7, 2.9] {
            assert!((hinge_angle(X, qaxis(X, a)) - a).abs() < 1e-12);
        }
    }
}
