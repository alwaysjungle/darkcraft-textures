//! KATA's own tables of the human body, typed in from published measurements. `anat.rs` turns them into
//! bodies, joints and hands; nothing in this file computes anything.
//!
//! What is in here, in plain words:
//! - `REF_MASS`, `REF_STATURE`: the reference adult (75 kg, 1.78 m) the strength table is written for.
//! - `RATIOS`: lengths, widths and girths as shares of standing height, each under its `Anat::get/set` key.
//! - `CHAIN`: the eight keys that stack from the floor to the top of the head (rescaled to sum to 1).
//! - `CLAV_X`, `CLAV_UP`, `CLAV_R`: where the collar bone starts and how thick it is (shares of height).
//! - `MASS`: each link's share of the body's mass in percent, (role, men, women).
//! - `COM`: how far along its bone each link's centre of mass sits, (role, men, women);
//!   `HEAD_NECK_COM` and `FOOT_COM` for the two pieces KATA splits itself.
//! - `LIMITS`: joint ranges in DEGREES, in the angles of `geom::split`, for the left side and the middle.
//! - `STRENGTH`: the most torque each joint gives (N·m) for the reference man, and whether it is upper body;
//!   `FEMALE_UPPER`, `FEMALE_LOWER`: what a woman's is, as a share of a man's of the same mass and height.
//! - `FREQ_ARM`, `FREQ_BODY`, `STAND`, `KP_MIN`, `GRAVITY`: the numbers of the default muscle formula.
//! - The hand: `DIGITS`, `BONES`, `BASE`, `PALM_FAN`, `FINGER_FAN`, `THUMB_DIR`, `RADIUS`, `FLEX`, `SPREAD`,
//!   `KIND`, `FINGER_STRENGTH`, `PALM`.
//! - `Synergy`, `SYNERGIES`: nine whole-hand shapes as joint angles (radians).
//!
//! SOURCES
//! - Drillis R., Contini R. 1966, "Body segment parameters", New York University report 1166.03: segment
//!   lengths as shares of stature (the figure reprinted in Winter 2009, "Biomechanics and Motor Control of
//!   Human Movement", 4th ed.).
//! - de Leva P. 1996, "Adjustments to Zatsiorsky-Seluyanov's segment inertia parameters", J. Biomechanics
//!   29(9): segment masses and centres of mass, men and women (table 4).
//! - Bell A., Pedersen D., Brand R. 1990, J. Biomechanics 23(6): the hip joint centres sit well inside the
//!   width of the pelvis.
//! - American Academy of Orthopaedic Surgeons 1965, "Joint Motion: Method of Measuring and Recording":
//!   the normal range of every joint.
//! - Peak joint torques of adults: Anderson, Madigan, Nussbaum 2007 (hip, knee, ankle); Garner, Pandy 2001
//!   (shoulder, elbow, wrist); Kumar 1996 (trunk); Vasavada, Li, Delp 2001 (neck). Rounded mid-range values.
//! - Buchholz B., Armstrong T., Goldstein S. 1992, "Anthropometric data for describing the kinematics of
//!   the human hand", Ergonomics 35(3): the bones of the hand as shares of hand length.
//!
//! HONESTY: these numbers were typed from the published tables as remembered and rounded. Before a result
//! that hangs on their third digit is published, check them against the papers. Where KATA splits a piece
//! the sources measure as one (neck from head, toes from foot, collar bones from chest) the split is KATA's
//! own and says so.

pub const REF_MASS: f64 = 75.0;
pub const REF_STATURE: f64 = 1.78;
pub const GRAVITY: f64 = 9.81;

/// (key, share of standing height, what it is). Girths, depths and breadths also grow with the square root
/// of the body's mass for its height, so a heavy body is thicker.
pub const RATIOS: &[(&str, f64, &str)] = &[
    ("h.ankle", 0.039, "floor to the ankle joint (Drillis and Contini)"),
    ("len.shin", 0.246, "ankle to knee (Drillis and Contini)"),
    ("len.thigh", 0.245, "knee to hip joint (Drillis and Contini)"),
    ("len.pelvis", 0.082, "hip joints up to the joint of the lower back"),
    ("len.spine", 0.108, "lower back joint up to the chest joint (chest line at 0.720)"),
    ("len.chest", 0.130, "chest joint up to the base of the neck"),
    ("len.neck", 0.065, "base of the neck up to the joint under the skull"),
    ("len.head", 0.085, "joint under the skull up to the top of the head"),
    ("len.upperarm", 0.186, "shoulder to elbow (Drillis and Contini)"),
    ("len.forearm", 0.146, "elbow to wrist (Drillis and Contini)"),
    ("len.hand", 0.108, "wrist to the tip of the middle finger (Drillis and Contini)"),
    ("len.foot", 0.152, "heel to toe tip (Drillis and Contini)"),
    ("wid.foot", 0.055, "width of the foot (Drillis and Contini)"),
    ("wid.shoulder", 0.258, "between the two shoulder joints (Drillis and Contini: 0.129 each side)"),
    ("wid.hip", 0.100, "between the two hip joint centres (Bell 1990; the pelvis itself is 0.191 wide)"),
    ("h.shoulder", 0.754, "how far up the chest piece the shoulder joints sit (0 its base, 1 the neck's base)"),
    ("foot.heel", 0.32, "how far the heel is behind the ankle, as a share of the foot's length"),
    ("foot.ball", 0.70, "heel to the ball of the foot (the toe joint), as a share of the foot's length"),
    ("foot.toe_joint", 0.16, "how high the toe joint is over the floor, as a share of the ankle's height"),
    ("girth.thigh", 0.309, "round the middle of the thigh"),
    ("girth.shin", 0.185, "round the shin, averaged over its length"),
    ("girth.upperarm", 0.169, "round the upper arm, relaxed"),
    ("girth.forearm", 0.140, "round the forearm, averaged over its length"),
    ("girth.neck", 0.213, "round the neck"),
    ("girth.head", 0.356, "round the ball that holds the head's volume (a tape round the brow reads less)"),
    ("depth.pelvis", 0.118, "front to back at the hips"),
    ("breadth.pelvis", 0.191, "side to side at the hips (Drillis and Contini)"),
    ("depth.spine", 0.118, "front to back at the waist"),
    ("breadth.spine", 0.168, "side to side at the waist"),
    ("depth.chest", 0.129, "front to back at the chest"),
    ("breadth.chest", 0.180, "side to side at the chest, without the arms"),
];

/// From the floor up: these eight are rescaled together so the body always stands exactly `stature` tall.
pub const CHAIN: [&str; 8] =
    ["h.ankle", "len.shin", "len.thigh", "len.pelvis", "len.spine", "len.chest", "len.neck", "len.head"];

/// The collar bone starts this far from the middle, this far above the shoulder joint, and is this thick.
pub const CLAV_X: f64 = 0.012;
pub const CLAV_UP: f64 = 0.004;
pub const CLAV_R: f64 = 0.011;

/// Percent of body mass, (role, men, women): de Leva 1996. KATA's own splits: the neck is a fifth of
/// de Leva's head-and-neck (6.94 / 6.68), each collar bone with its shoulder blade is 0.9 taken from the
/// upper trunk (15.96 / 15.45), the toes are 0.146 of the foot (1.37 / 1.29).
pub const MASS: &[(&str, f64, f64)] = &[
    ("pelvis", 11.17, 12.47),
    ("spine", 16.33, 14.65),
    ("chest", 14.16, 13.65),
    ("neck", 1.388, 1.336),
    ("head", 5.552, 5.344),
    ("clavicle", 0.90, 0.90),
    ("upperarm", 2.71, 2.55),
    ("forearm", 1.62, 1.38),
    ("hand", 0.61, 0.56),
    ("thigh", 14.16, 14.78),
    ("shin", 4.33, 4.81),
    ("foot", 1.170, 1.102),
    ("toe", 0.200, 0.188),
];

/// Share of the bone's length from its joint toward its end where the centre of mass sits, (role, men,
/// women): de Leva 1996 (trunk pieces re-read from their upper end to the joint below them).
pub const COM: &[(&str, f64, f64)] = &[
    ("pelvis", 0.3885, 0.5080),
    ("spine", 0.5498, 0.5488),
    ("chest", 0.4934, 0.4950),
    ("neck", 0.5, 0.5),
    ("clavicle", 0.5, 0.5),
    ("upperarm", 0.5772, 0.5754),
    ("forearm", 0.4574, 0.4559),
    ("hand", 0.3624, 0.3427),
    ("thigh", 0.4095, 0.3612),
    ("shin", 0.4395, 0.4352),
    ("toe", 0.5, 0.5),
];
/// Head and neck as one piece: share of the way from the top of the head down to the base of the neck.
pub const HEAD_NECK_COM: (f64, f64) = (0.5002, 0.4841);
/// Foot and toes as one piece: share of the foot's length from the heel.
pub const FOOT_COM: (f64, f64) = (0.4415, 0.4014);

/// Joint ranges in DEGREES (AAOS norms), as [lowest, highest] for the three angles of `geom::split`: turn
/// about x, about y, about z. Left side and middle; the right side is the mirror image. For a hinge only
/// the first row counts. Read with +x = left, +y = up, +z = forward:
/// trunk and neck (bone up): x = bend forward (+) or back, y = turn left (+), z = lean right (+);
/// arm and thigh (bone down): x = swing back (+) or forward (-), y = roll outward (+), z = out to the side (+);
/// hand: x = toward the little finger (+), y = palm forward (+), z = back of the hand (+) or palm (-);
/// foot (bone forward): x = toes down (+), y = toes out (+), z = outer edge up (+).
/// The whole spine's AAOS range is shared between "spine" and "chest", the whole neck's between "neck" and
/// "head". The shoulder's 180 degrees is given to the upper arm alone (175, to stay clear of the half turn).
pub const LIMITS: &[(&str, [[f64; 2]; 3])] = &[
    ("spine", [[-15.0, 50.0], [-10.0, 10.0], [-20.0, 20.0]]),
    ("chest", [[-10.0, 30.0], [-35.0, 35.0], [-15.0, 15.0]]),
    ("neck", [[-22.5, 22.5], [-30.0, 30.0], [-22.5, 22.5]]),
    ("head", [[-22.5, 22.5], [-30.0, 30.0], [-22.5, 22.5]]),
    ("clavicle", [[-40.0, 10.0], [-25.0, 25.0], [-10.0, 40.0]]),
    ("upperarm", [[-175.0, 60.0], [-70.0, 90.0], [-40.0, 175.0]]),
    ("forearm", [[0.0, 150.0], [0.0, 0.0], [0.0, 0.0]]),
    ("hand", [[-20.0, 30.0], [-80.0, 80.0], [-80.0, 70.0]]),
    ("thigh", [[-120.0, 30.0], [-45.0, 45.0], [-30.0, 45.0]]),
    ("shin", [[0.0, 135.0], [0.0, 0.0], [0.0, 0.0]]),
    ("foot", [[-20.0, 50.0], [-20.0, 10.0], [-35.0, 15.0]]),
    ("toe", [[-45.0, 70.0], [0.0, 0.0], [0.0, 0.0]]),
];

/// The most torque a joint's muscles give, N·m, for a 75 kg, 1.78 m man, and true for the upper body.
/// Scaled by mass times stature for other bodies.
pub const STRENGTH: &[(&str, f64, bool)] = &[
    ("spine", 280.0, false),
    ("chest", 200.0, true),
    ("neck", 45.0, true),
    ("head", 25.0, true),
    ("clavicle", 80.0, true),
    ("upperarm", 90.0, true),
    ("forearm", 72.0, true),
    ("hand", 14.0, true),
    ("thigh", 200.0, false),
    ("shin", 220.0, false),
    ("foot", 150.0, false),
    ("toe", 15.0, false),
];
pub const FEMALE_UPPER: f64 = 0.6;
pub const FEMALE_LOWER: f64 = 0.7;

/// Default muscles: a joint swings what hangs from it at about this many cycles a second (arms, the rest).
pub const FREQ_ARM: f64 = 4.0;
pub const FREQ_BODY: f64 = 3.0;
/// A leg joint is at least this many times stiffer than the weight above it needs to stay upright on it.
pub const STAND: f64 = 1.5;
/// No joint of the reference man is softer than this, N·m per radian (toes, wrists).
pub const KP_MIN: f64 = 20.0;

// ---- the hand (Buchholz 1992), everything as a share of hand length ----

pub const DIGITS: [&str; 5] = ["thumb", "index", "middle", "ring", "pinky"];
/// Length of the bone that follows joint n (n = 0 the palm bone, 1, 2, 3 outward). The thumb has no joint 0.
pub const BONES: [[f64; 4]; 5] = [
    [0.0, 0.251, 0.196, 0.158],
    [0.374, 0.245, 0.143, 0.097],
    [0.373, 0.266, 0.170, 0.108],
    [0.336, 0.244, 0.165, 0.107],
    [0.295, 0.204, 0.117, 0.093],
];
/// Where a digit's first joint sits: (down the hand from the wrist, across toward the index side, out of
/// the palm). The middle finger runs straight down from the wrist: 0.083 + its bones = 1.
pub const BASE: [[f64; 3]; 5] =
    [[0.10, 0.11, 0.03], [0.083, 0.06, 0.0], [0.083, 0.0, 0.0], [0.085, -0.055, 0.0], [0.087, -0.105, 0.0]];
/// Degrees the palm bone, and then the finger, leans toward the index side (KATA's own flat rest hand).
pub const PALM_FAN: [f64; 5] = [0.0, 7.0, 0.0, -7.0, -15.0];
pub const FINGER_FAN: [f64; 5] = [0.0, 3.0, 0.0, -3.0, -8.0];
/// The way the resting thumb points: (down the hand, toward the index side, out of the palm).
pub const THUMB_DIR: [f64; 3] = [0.75, 0.60, 0.25];
/// Half the thickness of the piece that follows joint n (typical finger breadths).
pub const RADIUS: [[f64; 4]; 5] = [
    [0.0, 0.060, 0.052, 0.046],
    [0.060, 0.047, 0.042, 0.037],
    [0.060, 0.048, 0.043, 0.038],
    [0.060, 0.045, 0.040, 0.035],
    [0.055, 0.040, 0.035, 0.031],
];
/// Bend range in DEGREES [most open, most closed] per digit and joint (AAOS hand norms; the palm bones of
/// the ring and little finger cup the palm, those of the index and middle finger hardly move).
pub const FLEX: [[[f64; 2]; 4]; 5] = [
    [[0.0, 0.0], [-20.0, 50.0], [-10.0, 55.0], [-20.0, 80.0]],
    [[0.0, 2.0], [-20.0, 90.0], [0.0, 100.0], [-10.0, 80.0]],
    [[0.0, 2.0], [-20.0, 90.0], [0.0, 100.0], [-10.0, 80.0]],
    [[0.0, 10.0], [-20.0, 90.0], [0.0, 100.0], [-10.0, 80.0]],
    [[0.0, 20.0], [-20.0, 90.0], [0.0, 100.0], [-10.0, 80.0]],
];
/// Sideways range in DEGREES [toward the middle finger, away from it]; all zero = the joint is a hinge.
pub const SPREAD: [[[f64; 2]; 4]; 5] = [
    [[0.0, 0.0], [-20.0, 30.0], [-6.0, 6.0], [0.0, 0.0]],
    [[0.0, 0.0], [-15.0, 20.0], [0.0, 0.0], [0.0, 0.0]],
    [[0.0, 0.0], [-15.0, 20.0], [0.0, 0.0], [0.0, 0.0]],
    [[0.0, 0.0], [-15.0, 20.0], [0.0, 0.0], [0.0, 0.0]],
    [[0.0, 0.0], [-15.0, 20.0], [0.0, 0.0], [0.0, 0.0]],
];
/// What kind of joint each is.
pub const KIND: [[&str; 4]; 5] = [
    ["hinge", "saddle", "condyloid", "hinge"],
    ["saddle", "condyloid", "hinge", "hinge"],
    ["saddle", "condyloid", "hinge", "hinge"],
    ["saddle", "condyloid", "hinge", "hinge"],
    ["saddle", "condyloid", "hinge", "hinge"],
];
/// The most torque each finger joint gives, N·m, reference man.
pub const FINGER_STRENGTH: [[f64; 4]; 5] =
    [[0.0, 6.0, 4.0, 2.0], [3.0, 4.0, 2.5, 1.2], [3.0, 4.0, 2.5, 1.2], [3.0, 4.0, 2.5, 1.2], [3.0, 3.5, 2.0, 1.0]];
/// The middle of the palm: (down the hand, toward the index side, out of the palm).
pub const PALM: [f64; 3] = [0.30, -0.02, 0.04];

/// A named shape of the whole hand: for each digit (thumb, index, middle, ring, pinky) and each joint
/// number n (0..3; the thumb's 0 is unused) the pair [bend, sideways spread] in radians. Bend is positive
/// toward the palm; spread is positive away from the middle finger (for the thumb: away from the palm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Synergy {
    pub name: &'static str,
    pub angles: [[[f64; 2]; 4]; 5],
}

const O: [f64; 2] = [0.0, 0.0];
const fn b(x: f64) -> [f64; 2] {
    [x, 0.0]
}
const FIST: [[f64; 2]; 4] = [b(0.02), b(1.50), b(1.70), b(1.15)];
const HOOK: [[f64; 2]; 4] = [O, O, b(1.60), b(1.20)];
const FLAT: [[f64; 2]; 4] = [O, b(-0.05), O, O];

/// Nine whole-hand shapes. `relaxed` is the hand at rest: a curl that grows from the index to the little
/// finger with the thumb a little across, never flat. The thumbs of `fist`, `point` and `pinch` were fitted
/// on the standard hand: in a fist the thumb lies on the back of the index finger's middle bone, in `point`
/// on the middle finger's, in `pinch` its pad meets the index finger's pad (each within a centimetre).
pub static SYNERGIES: [Synergy; 9] = [
    Synergy {
        name: "relaxed",
        angles: [
            [O, [0.25, -0.10], b(0.20), b(0.25)],
            [O, b(0.30), b(0.45), b(0.20)],
            [O, b(0.42), b(0.58), b(0.26)],
            [b(0.03), b(0.52), b(0.70), b(0.32)],
            [b(0.07), b(0.62), b(0.80), b(0.38)],
        ],
    },
    Synergy { name: "open", angles: [[O, [-0.10, 0.20], O, O], FLAT, FLAT, FLAT, FLAT] },
    Synergy {
        name: "spread",
        angles: [
            [O, [-0.25, 0.50], b(-0.05), O],
            [O, [-0.10, 0.30], O, O],
            [O, [-0.10, 0.0], O, O],
            [O, [-0.10, 0.25], O, O],
            [O, [-0.10, 0.34], O, O],
        ],
    },
    Synergy {
        name: "fist",
        angles: [
            [O, [0.20, -0.01], [0.72, 0.08], b(1.10)],
            FIST,
            FIST,
            [b(0.12), b(1.50), b(1.70), b(1.15)],
            [b(0.25), b(1.50), b(1.70), b(1.15)],
        ],
    },
    Synergy {
        name: "point",
        angles: [
            [O, [0.41, -0.09], [0.75, 0.04], b(0.93)],
            [O, O, O, O],
            FIST,
            [b(0.12), b(1.50), b(1.70), b(1.15)],
            [b(0.25), b(1.50), b(1.70), b(1.15)],
        ],
    },
    Synergy {
        name: "pinch",
        angles: [
            [O, [0.38, 0.05], [0.42, -0.10], b(0.51)],
            [O, b(0.85), b(0.75), b(0.45)],
            [O, b(0.70), b(0.85), b(0.40)],
            [b(0.05), b(0.80), b(0.95), b(0.45)],
            [b(0.10), b(0.90), b(1.00), b(0.50)],
        ],
    },
    Synergy { name: "hook", angles: [[O, b(0.10), b(0.10), b(0.20)], HOOK, HOOK, HOOK, HOOK] },
    Synergy {
        name: "knife",
        angles: [
            [O, [0.45, -0.30], b(0.60), b(0.60)],
            [O, [0.05, -0.08], b(0.05), O],
            [O, b(0.05), b(0.05), O],
            [O, [0.05, -0.08], b(0.05), O],
            [O, [0.05, -0.15], b(0.05), O],
        ],
    },
    Synergy {
        name: "cup",
        angles: [
            [O, [0.30, -0.15], b(0.25), b(0.20)],
            [b(0.02), [0.55, -0.05], b(0.45), b(0.30)],
            [b(0.02), b(0.55), b(0.45), b(0.30)],
            [b(0.15), [0.55, -0.05], b(0.45), b(0.30)],
            [b(0.30), [0.55, -0.05], b(0.45), b(0.30)],
        ],
    },
];
