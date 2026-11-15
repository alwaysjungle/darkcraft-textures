//! Automatic derivatives: numbers that carry their slopes, two ways. Both are `math::Scalar`s, so any
//! generic physics code runs with them unchanged.
//!
//! PUBLIC ITEMS
//! - `Dual<N>` { v, d: [f64; N] }: FORWARD mode. A value and its slope toward N chosen inputs, carried
//!   through every operation. `Dual::input(x, i)` (value x, input number i), `Dual::cst(x)`, `Dual::new(v, d)`,
//!   then read `.v` and `.d[i]`. No tape, no shared state. Cost grows with N: use it for checks and when
//!   there are only a few inputs.
//! - `Var`: REVERSE mode. A Copy handle (16 bytes: one u64 holding the tape generation and the place on the
//!   tape, and the value; it travels in two registers) to an entry on this thread's tape. `Var::input(x)`
//!   makes an input, `Var::cst(x)` a constant, `.val()` reads the value, `.is_cst()`, `.id()` (its place on
//!   the tape from 1, 0 for a constant).
//! - `tape::reset()` empties the tape and keeps its memory; `tape::len()` nodes on it; `tape::capacity()`
//!   nodes it has room for; `tape::reserve(n)` makes room ahead; `tape::release()` gives the memory back;
//!   `tape::stale()` counts misuse (below); `tape::NODE_BYTES`.
//! - `tape::backward(&[(Var, f64)]) -> Adjoints`: ONE sweep backward from several outputs at once, each
//!   with its weight: the slope of `sum(weight * output)` toward everything. Then `adj.of(var) -> f64`
//!   (any Var: an input or something in between; 0 for a constant) and `adj.of_all(&[Var]) -> Vec<f64>`.
//!   The tape is not changed by a sweep: more outputs can be swept later, and `Adjoints` stays valid
//!   after a `reset`.
//! - `gradient(&[f64], |&[Var]| -> Var) -> (value, slopes)` and `gradient_dual::<N>(&[f64; N], |&[Dual<N>; N]|
//!   -> Dual<N>) -> (value, slopes)`: the whole recipe in one call, for tests and small jobs. `gradient`
//!   resets the tape first.
//!
//! THE TAPE
//! - One node is 24 bytes (`tape::NODE_BYTES`): two parent positions (u32 each) and the slope toward each
//!   (f64 each). Every operation with at least one non-constant operand writes exactly one node; pushing one
//!   is one call into this file: a thread-local lookup, a borrow check and a 24-byte write. Measured on the
//!   build PC at opt-level 2 (tests/math.rs prints these): 5.2 ns to write a node and 1.5 ns to sweep one
//!   back on a 24 MB tape; a chain of 3000 quaternion products (156 000 nodes) takes 1.4 ms forward and
//!   back, 8.8 ns per node all told. A sweep needs 8 more bytes per node; that buffer is kept and reused
//!   too. A sweep starts at the highest output given, so sweeping an early output of a long tape is cheap.
//! - With few inputs `Dual` is far cheaper than the tape (the same chain with 3 inputs: 0.18 ms). The tape
//!   pays off when there are many inputs and few outputs.
//! - A constant costs NO node, and work on constants costs nothing: constant with constant gives a constant.
//!   Adding a constant 0, or multiplying or dividing by a constant 1, writes no node either; multiplying
//!   by a constant 0 gives a constant. So a model built from `S::cst(..)` numbers (axes like (1, 0, 0),
//!   zeros of a matrix) thins its own tape.
//! - `min`, `max` and `clamp_val` write no node: they hand back one of their operands.
//! - The tape belongs to the thread. Each thread has its own; a worker thread can run its own gradients.
//!
//! TRAPS
//! - `tape::reset()` forgets every Var made before it. Constants live on; inputs must be made again
//!   (`Var::input`) after each reset. Using an old Var (or one from another thread) after a reset is a bug in
//!   the caller: a debug build (tests are debug builds) stops with a message; a release build counts it in
//!   `tape::stale()`, treats the old Var as a constant and goes on, so check `tape::stale() == 0` after a
//!   gradient when in doubt.
//! - Comparisons and `==` look at values only: two different Vars with the same value are "equal".
//! - Slopes that do not exist are given as 0 (sqrt at 0, abs at 0, atan2(0, 0)); see `math`.

use crate::math::Scalar;
use std::cell::RefCell;
use std::cmp::Ordering;
use std::iter::Sum;
use std::ops::{Add, AddAssign, Div, DivAssign, Mul, MulAssign, Neg, Sub, SubAssign};
use std::sync::atomic::{AtomicU32, Ordering as AtomicOrdering};

/// One recorded operation: where its (up to two) operands sit on the tape and the slope toward each.
/// Position 0 means "no operand here" (a constant, or the second operand of a one-operand function).
#[derive(Clone, Copy, Debug)]
struct Node {
    p: [u32; 2],
    w: [f64; 2],
}

struct Tape {
    nodes: Vec<Node>,
    /// The buffer of the last sweep, kept for the next one
    spare: Vec<f64>,
    /// Which generation of the tape this is: a new number after every reset, never shared by two threads
    epoch: u32,
    stale: u64,
}

/// The most nodes a tape can hold (positions are u32, 0 is taken)
const MAX_NODES: usize = u32::MAX as usize - 1;

static NEXT_EPOCH: AtomicU32 = AtomicU32::new(1);

fn fresh_epoch() -> u32 {
    loop {
        let e = NEXT_EPOCH.fetch_add(1, AtomicOrdering::Relaxed);
        if e != 0 {
            return e;
        }
    }
}

thread_local! {
    static TAPE: RefCell<Tape> = RefCell::new(Tape { nodes: Vec::new(), spare: Vec::new(), epoch: fresh_epoch(), stale: 0 });
}

impl Tape {
    /// The tape position of an operand given its tag: 0 for a constant, and for a Var this tape no longer
    /// knows
    #[inline]
    fn slot(&mut self, tag: u64) -> u32 {
        if tag == 0 || (tag >> 32) as u32 == self.epoch { tag as u32 } else { self.stale_use() }
    }

    #[cold]
    #[inline(never)]
    fn stale_use(&mut self) -> u32 {
        self.stale += 1;
        debug_assert!(
            false,
            "a Var made before ad::tape::reset() (or on another thread) was used on this tape: make the inputs \
             again with Var::input after every reset"
        );
        0
    }

    /// Writes one node (operands by tag, 0 = none) and gives the new node's tag
    #[inline]
    fn push(&mut self, a: u64, da: f64, b: u64, db: f64) -> u64 {
        let p = [self.slot(a), self.slot(b)];
        if self.nodes.len() >= MAX_NODES {
            tape_full();
        }
        self.nodes.push(Node { p, w: [da, db] });
        ((self.epoch as u64) << 32) | self.nodes.len() as u64
    }
}

#[cold]
#[inline(never)]
fn tape_full() -> ! {
    panic!("the derivative tape is full (4 billion operations): call ad::tape::reset() between steps")
}

// The two routines every Var operation ends in. They are deliberately NOT inlined: they live once, in this
// crate, take and give everything in registers (two tags, two slopes; the new tag back), and reach the
// thread's tape directly. Inlined into another crate they would have to fetch the tape through a helper
// call on Windows (a thread-local cannot be reached directly from another crate there), which measured
// about twice as slow (19.5 against 8.8 ns per node on the quaternion chain of tests/math.rs).

/// Writes a node with one operand; gives its tag
#[inline(never)]
fn push1(a: u64, da: f64) -> u64 {
    TAPE.with(|t| t.borrow_mut().push(a, da, 0, 0.0))
}

/// Writes a node with two operands; gives its tag
#[inline(never)]
fn push2(a: u64, b: u64, da: f64, db: f64) -> u64 {
    TAPE.with(|t| t.borrow_mut().push(a, da, b, db))
}

/// A node with one operand on the tape
#[inline(always)]
fn one(a: Var, value: f64, da: f64) -> Var {
    Var { tag: push1(a.tag, da), value }
}

/// A node with two operands on the tape
#[inline(always)]
fn two(a: Var, b: Var, value: f64, da: f64, db: f64) -> Var {
    Var { tag: push2(a.tag, b.tag, da, db), value }
}

/// A node for a function of two operands of which either may be a constant
#[inline]
fn two_any(a: Var, b: Var, value: f64, da: f64, db: f64) -> Var {
    match (a.tag == 0, b.tag == 0) {
        (true, true) => Var::cst(value),
        (true, false) => one(b, value, db),
        (false, true) => one(a, value, da),
        (false, false) => two(a, b, value, da, db),
    }
}

/// A number on this thread's tape (reverse mode). See the top of this file
#[derive(Clone, Copy, Debug, Default)]
pub struct Var {
    /// Where it lives: the tape generation in the upper 32 bits, the place on the tape (from 1) in the
    /// lower 32. 0 = a constant (not on the tape). One u64, so that a Var is passed in two registers
    tag: u64,
    value: f64,
}

impl Var {
    /// A constant: no slope, no tape node
    #[inline]
    pub const fn cst(x: f64) -> Var {
        Var { tag: 0, value: x }
    }

    /// A new input: a number the slopes are asked toward. Writes one node
    #[inline]
    pub fn input(x: f64) -> Var {
        Var { tag: push1(0, 0.0), value: x }
    }

    /// The plain value
    #[inline]
    pub const fn val(self) -> f64 {
        self.value
    }

    /// True for a constant (nothing on the tape)
    #[inline]
    pub const fn is_cst(self) -> bool {
        self.tag == 0
    }

    /// Its place on the tape, counted from 1 (0 for a constant)
    #[inline]
    pub const fn id(self) -> u32 {
        self.tag as u32
    }

    /// The same tape entry with another value: for results that have the very same slopes as `self`
    #[inline]
    fn with(self, value: f64) -> Var {
        Var { tag: self.tag, value }
    }
}

impl Add for Var {
    type Output = Var;
    #[inline]
    fn add(self, o: Var) -> Var {
        let v = self.value + o.value;
        if self.tag == 0 {
            if o.tag == 0 {
                Var::cst(v)
            } else if self.value == 0.0 {
                o.with(v)
            } else {
                one(o, v, 1.0)
            }
        } else if o.tag == 0 {
            if o.value == 0.0 { self.with(v) } else { one(self, v, 1.0) }
        } else {
            two(self, o, v, 1.0, 1.0)
        }
    }
}

impl Sub for Var {
    type Output = Var;
    #[inline]
    fn sub(self, o: Var) -> Var {
        let v = self.value - o.value;
        if self.tag == 0 {
            if o.tag == 0 { Var::cst(v) } else { one(o, v, -1.0) }
        } else if o.tag == 0 {
            if o.value == 0.0 { self.with(v) } else { one(self, v, 1.0) }
        } else {
            two(self, o, v, 1.0, -1.0)
        }
    }
}

impl Mul for Var {
    type Output = Var;
    #[inline]
    fn mul(self, o: Var) -> Var {
        let v = self.value * o.value;
        if self.tag == 0 {
            if o.tag == 0 || self.value == 0.0 {
                Var::cst(v)
            } else if self.value == 1.0 {
                o.with(v)
            } else {
                one(o, v, self.value)
            }
        } else if o.tag == 0 {
            if o.value == 0.0 {
                Var::cst(v)
            } else if o.value == 1.0 {
                self.with(v)
            } else {
                one(self, v, o.value)
            }
        } else {
            two(self, o, v, o.value, self.value)
        }
    }
}

impl Div for Var {
    type Output = Var;
    #[inline]
    fn div(self, o: Var) -> Var {
        let v = self.value / o.value;
        if self.tag == 0 {
            if o.tag == 0 || self.value == 0.0 { Var::cst(v) } else { one(o, v, -v / o.value) }
        } else if o.tag == 0 {
            if o.value == 1.0 { self.with(v) } else { one(self, v, 1.0 / o.value) }
        } else {
            let inv = 1.0 / o.value;
            two(self, o, v, inv, -v * inv)
        }
    }
}

impl Neg for Var {
    type Output = Var;
    #[inline]
    fn neg(self) -> Var {
        if self.tag == 0 { Var::cst(-self.value) } else { one(self, -self.value, -1.0) }
    }
}

impl Scalar for Var {
    #[inline]
    fn cst(x: f64) -> Var {
        Var::cst(x)
    }
    #[inline]
    fn val(self) -> f64 {
        self.value
    }
    #[inline]
    fn sqrt(self) -> Var {
        let v = self.value.sqrt();
        if self.tag == 0 { Var::cst(v) } else { one(self, v, if v == 0.0 { 0.0 } else { 0.5 / v }) }
    }
    #[inline]
    fn sin(self) -> Var {
        let v = self.value.sin();
        if self.tag == 0 { Var::cst(v) } else { one(self, v, self.value.cos()) }
    }
    #[inline]
    fn cos(self) -> Var {
        let v = self.value.cos();
        if self.tag == 0 { Var::cst(v) } else { one(self, v, -self.value.sin()) }
    }
    #[inline]
    fn exp(self) -> Var {
        let v = self.value.exp();
        if self.tag == 0 { Var::cst(v) } else { one(self, v, v) }
    }
    #[inline]
    fn ln(self) -> Var {
        let v = self.value.ln();
        if self.tag == 0 { Var::cst(v) } else { one(self, v, 1.0 / self.value) }
    }
    #[inline]
    fn tanh(self) -> Var {
        let v = self.value.tanh();
        if self.tag == 0 { Var::cst(v) } else { one(self, v, 1.0 - v * v) }
    }
    #[inline]
    fn abs(self) -> Var {
        let v = self.value.abs();
        if self.tag == 0 { Var::cst(v) } else { one(self, v, sign0(self.value)) }
    }
    #[inline]
    fn atan2(self, x: Var) -> Var {
        let v = self.value.atan2(x.value);
        let (dy, dx) = atan2_slopes(self.value, x.value);
        two_any(self, x, v, dy, dx)
    }
    #[inline]
    fn powi(self, n: i32) -> Var {
        let v = self.value.powi(n);
        if self.tag == 0 || n == 0 { Var::cst(v) } else { one(self, v, n as f64 * self.value.powi(n.wrapping_sub(1))) }
    }
    #[inline]
    fn is_zero(self) -> bool {
        self.tag == 0 && self.value == 0.0
    }
}

/// +1 above zero, -1 below, 0 at zero (the slope of `abs`)
#[inline]
fn sign0(x: f64) -> f64 {
    if x > 0.0 {
        1.0
    } else if x < 0.0 {
        -1.0
    } else {
        0.0
    }
}

/// The slopes of `y.atan2(x)` toward y and toward x; both 0 at (0, 0)
#[inline]
fn atan2_slopes(y: f64, x: f64) -> (f64, f64) {
    let r2 = x * x + y * y;
    if r2 == 0.0 { (0.0, 0.0) } else { (x / r2, -y / r2) }
}

/// The operators both kinds of number share: with a plain number on either side, the `+=` family, sums,
/// and comparisons by value
macro_rules! shared_ops {
    ([$($g:tt)*] $t:ty) => {
        impl<$($g)*> Add<$t> for f64 { type Output = $t; #[inline] fn add(self, o: $t) -> $t { <$t>::cst(self) + o } }
        impl<$($g)*> Sub<$t> for f64 { type Output = $t; #[inline] fn sub(self, o: $t) -> $t { <$t>::cst(self) - o } }
        impl<$($g)*> Mul<$t> for f64 { type Output = $t; #[inline] fn mul(self, o: $t) -> $t { <$t>::cst(self) * o } }
        impl<$($g)*> Div<$t> for f64 { type Output = $t; #[inline] fn div(self, o: $t) -> $t { <$t>::cst(self) / o } }
        impl<$($g)*> AddAssign for $t { #[inline] fn add_assign(&mut self, o: Self) { *self = *self + o; } }
        impl<$($g)*> SubAssign for $t { #[inline] fn sub_assign(&mut self, o: Self) { *self = *self - o; } }
        impl<$($g)*> MulAssign for $t { #[inline] fn mul_assign(&mut self, o: Self) { *self = *self * o; } }
        impl<$($g)*> DivAssign for $t { #[inline] fn div_assign(&mut self, o: Self) { *self = *self / o; } }
        impl<$($g)*> AddAssign<f64> for $t { #[inline] fn add_assign(&mut self, o: f64) { *self = *self + o; } }
        impl<$($g)*> SubAssign<f64> for $t { #[inline] fn sub_assign(&mut self, o: f64) { *self = *self - o; } }
        impl<$($g)*> MulAssign<f64> for $t { #[inline] fn mul_assign(&mut self, o: f64) { *self = *self * o; } }
        impl<$($g)*> DivAssign<f64> for $t { #[inline] fn div_assign(&mut self, o: f64) { *self = *self / o; } }
        impl<$($g)*> Sum for $t {
            fn sum<I: Iterator<Item = Self>>(iter: I) -> Self { iter.fold(<$t>::cst(0.0), |a, b| a + b) }
        }
        impl<$($g)*> PartialEq for $t { #[inline] fn eq(&self, o: &Self) -> bool { self.val() == o.val() } }
        impl<$($g)*> PartialOrd for $t {
            #[inline] fn partial_cmp(&self, o: &Self) -> Option<Ordering> { self.val().partial_cmp(&o.val()) }
        }
        impl<$($g)*> PartialEq<f64> for $t { #[inline] fn eq(&self, o: &f64) -> bool { self.val() == *o } }
        impl<$($g)*> PartialOrd<f64> for $t {
            #[inline] fn partial_cmp(&self, o: &f64) -> Option<Ordering> { self.val().partial_cmp(o) }
        }
    };
}

shared_ops!([] Var);
shared_ops!([const N: usize] Dual<N>);

impl Add<f64> for Var {
    type Output = Var;
    #[inline]
    fn add(self, o: f64) -> Var {
        self + Var::cst(o)
    }
}

impl Sub<f64> for Var {
    type Output = Var;
    #[inline]
    fn sub(self, o: f64) -> Var {
        self - Var::cst(o)
    }
}

impl Mul<f64> for Var {
    type Output = Var;
    #[inline]
    fn mul(self, o: f64) -> Var {
        self * Var::cst(o)
    }
}

impl Div<f64> for Var {
    type Output = Var;
    #[inline]
    fn div(self, o: f64) -> Var {
        self / Var::cst(o)
    }
}

/// The slopes a backward sweep found: `of(var)` is the slope of the swept outputs toward that Var
#[derive(Debug)]
pub struct Adjoints {
    adj: Vec<f64>,
    epoch: u32,
}

impl Adjoints {
    /// The slope of the swept outputs (each times its weight, summed) toward `v`. 0 for a constant and
    /// for anything the outputs do not depend on
    pub fn of(&self, v: Var) -> f64 {
        if v.tag == 0 {
            return 0.0;
        }
        if (v.tag >> 32) as u32 != self.epoch {
            debug_assert!(false, "Adjoints::of was asked about a Var from another tape generation (made after a reset)");
            return 0.0;
        }
        self.adj.get(v.tag as u32 as usize).copied().unwrap_or(0.0)
    }

    /// `of` for each of a list
    pub fn of_all(&self, vs: &[Var]) -> Vec<f64> {
        vs.iter().map(|&v| self.of(v)).collect()
    }
}

/// Hands the buffer back to the tape, so the next sweep needs no new memory
impl Drop for Adjoints {
    fn drop(&mut self) {
        let buf = std::mem::take(&mut self.adj);
        let _ = TAPE.try_with(|t| {
            if let Ok(mut t) = t.try_borrow_mut() {
                if t.spare.capacity() < buf.capacity() {
                    t.spare = buf;
                }
            }
        });
    }
}

/// This thread's tape: what `Var` operations write on
pub mod tape {
    pub use super::Adjoints;
    use super::{Node, TAPE, Var, fresh_epoch};

    /// How many bytes one recorded operation takes
    pub const NODE_BYTES: usize = std::mem::size_of::<Node>();

    /// Empties the tape and keeps its memory for the next run. Every Var made before is forgotten
    /// (constants are not on the tape and live on)
    pub fn reset() {
        TAPE.with(|t| {
            let mut t = t.borrow_mut();
            t.nodes.clear();
            t.epoch = fresh_epoch();
            t.stale = 0;
        })
    }

    /// Empties the tape and gives its memory back to the system
    pub fn release() {
        TAPE.with(|t| {
            let mut t = t.borrow_mut();
            t.nodes = Vec::new();
            t.spare = Vec::new();
            t.epoch = fresh_epoch();
            t.stale = 0;
        })
    }

    /// Makes room for at least `nodes` more nodes now, so a first run does not stop to grow the tape
    pub fn reserve(nodes: usize) {
        TAPE.with(|t| t.borrow_mut().nodes.reserve(nodes.min(super::MAX_NODES)))
    }

    /// How many nodes are on the tape
    pub fn len() -> usize {
        TAPE.with(|t| t.borrow().nodes.len())
    }

    /// How many nodes the tape has room for before it must grow
    pub fn capacity() -> usize {
        TAPE.with(|t| t.borrow().nodes.capacity())
    }

    /// How many times, since the last reset, a Var from before a reset (or from another thread) was used.
    /// Anything but 0 means the slopes are missing a part: a bug in the caller (see TRAPS at the top)
    pub fn stale() -> u64 {
        TAPE.with(|t| t.borrow().stale)
    }

    /// One sweep backward through the tape from several outputs at once. `outs` gives each output and its
    /// weight; the result holds, for every Var, the slope of `sum(weight * output)` toward it. The tape is
    /// left as it was
    pub fn backward(outs: &[(Var, f64)]) -> Adjoints {
        TAPE.with(|t| {
            let mut guard = t.borrow_mut();
            let t = &mut *guard;
            let n = t.nodes.len();
            let mut adj = std::mem::take(&mut t.spare);
            adj.clear();
            adj.resize(n + 1, 0.0);
            // nothing above the highest output can matter, so the sweep starts there
            let mut top = 0;
            for &(v, w) in outs {
                let i = t.slot(v.tag) as usize;
                adj[i] += w;
                top = top.max(i);
            }
            // slot 0 soaks up what flows to "no operand"; it is never read
            for k in (0..top).rev() {
                let a = adj[k + 1];
                if a != 0.0 {
                    let nd = t.nodes[k];
                    adj[nd.p[0] as usize] += nd.w[0] * a;
                    adj[nd.p[1] as usize] += nd.w[1] * a;
                }
            }
            Adjoints { adj, epoch: t.epoch }
        })
    }
}

/// The value and all slopes of `f` at `x`, by the tape. Resets this thread's tape first (so every Var
/// made earlier is forgotten) and leaves the run on it
pub fn gradient<F: FnOnce(&[Var]) -> Var>(x: &[f64], f: F) -> (f64, Vec<f64>) {
    tape::reset();
    let xs: Vec<Var> = x.iter().map(|&v| Var::input(v)).collect();
    let y = f(&xs);
    let adj = tape::backward(&[(y, 1.0)]);
    (y.val(), adj.of_all(&xs))
}

/// The value and all slopes of `f` at `x`, by `Dual` (no tape)
pub fn gradient_dual<const N: usize, F: FnOnce(&[Dual<N>; N]) -> Dual<N>>(x: &[f64; N], f: F) -> (f64, [f64; N]) {
    let xs: [Dual<N>; N] = std::array::from_fn(|i| Dual::input(x[i], i));
    let y = f(&xs);
    (y.v, y.d)
}

/// A value and its slope toward N inputs, carried through every operation (forward mode)
#[derive(Clone, Copy, Debug)]
pub struct Dual<const N: usize> {
    /// The value
    pub v: f64,
    /// The slope toward each of the N inputs
    pub d: [f64; N],
}

/// Zero, with no slope
impl<const N: usize> Default for Dual<N> {
    fn default() -> Self {
        Dual::cst(0.0)
    }
}

impl<const N: usize> Dual<N> {
    #[inline]
    pub const fn new(v: f64, d: [f64; N]) -> Self {
        Dual { v, d }
    }

    /// A constant: no slope
    #[inline]
    pub const fn cst(v: f64) -> Self {
        Dual { v, d: [0.0; N] }
    }

    /// Input number `i` (0..N) with value `v`: slope 1 toward itself. With `i` out of range it is a constant
    #[inline]
    pub fn input(v: f64, i: usize) -> Self {
        let mut d = [0.0; N];
        if i < N {
            d[i] = 1.0;
        }
        Dual { v, d }
    }

    /// The plain value
    #[inline]
    pub const fn val(self) -> f64 {
        self.v
    }

    /// A function of this one number: its value there and its slope there
    #[inline]
    fn chain(self, v: f64, k: f64) -> Self {
        Dual { v, d: std::array::from_fn(|i| self.d[i] * k) }
    }
}

impl<const N: usize> Add for Dual<N> {
    type Output = Self;
    #[inline]
    fn add(self, o: Self) -> Self {
        Dual { v: self.v + o.v, d: std::array::from_fn(|i| self.d[i] + o.d[i]) }
    }
}

impl<const N: usize> Sub for Dual<N> {
    type Output = Self;
    #[inline]
    fn sub(self, o: Self) -> Self {
        Dual { v: self.v - o.v, d: std::array::from_fn(|i| self.d[i] - o.d[i]) }
    }
}

impl<const N: usize> Mul for Dual<N> {
    type Output = Self;
    #[inline]
    fn mul(self, o: Self) -> Self {
        Dual { v: self.v * o.v, d: std::array::from_fn(|i| self.d[i] * o.v + o.d[i] * self.v) }
    }
}

impl<const N: usize> Div for Dual<N> {
    type Output = Self;
    #[inline]
    fn div(self, o: Self) -> Self {
        let v = self.v / o.v;
        let inv = 1.0 / o.v;
        Dual { v, d: std::array::from_fn(|i| (self.d[i] - v * o.d[i]) * inv) }
    }
}

impl<const N: usize> Neg for Dual<N> {
    type Output = Self;
    #[inline]
    fn neg(self) -> Self {
        Dual { v: -self.v, d: std::array::from_fn(|i| -self.d[i]) }
    }
}

impl<const N: usize> Add<f64> for Dual<N> {
    type Output = Self;
    #[inline]
    fn add(self, o: f64) -> Self {
        Dual { v: self.v + o, d: self.d }
    }
}

impl<const N: usize> Sub<f64> for Dual<N> {
    type Output = Self;
    #[inline]
    fn sub(self, o: f64) -> Self {
        Dual { v: self.v - o, d: self.d }
    }
}

impl<const N: usize> Mul<f64> for Dual<N> {
    type Output = Self;
    #[inline]
    fn mul(self, o: f64) -> Self {
        self.chain(self.v * o, o)
    }
}

impl<const N: usize> Div<f64> for Dual<N> {
    type Output = Self;
    #[inline]
    fn div(self, o: f64) -> Self {
        self.chain(self.v / o, 1.0 / o)
    }
}

impl<const N: usize> Scalar for Dual<N> {
    #[inline]
    fn cst(x: f64) -> Self {
        Dual::cst(x)
    }
    #[inline]
    fn val(self) -> f64 {
        self.v
    }
    #[inline]
    fn sqrt(self) -> Self {
        let v = self.v.sqrt();
        self.chain(v, if v == 0.0 { 0.0 } else { 0.5 / v })
    }
    #[inline]
    fn sin(self) -> Self {
        self.chain(self.v.sin(), self.v.cos())
    }
    #[inline]
    fn cos(self) -> Self {
        self.chain(self.v.cos(), -self.v.sin())
    }
    #[inline]
    fn exp(self) -> Self {
        let v = self.v.exp();
        self.chain(v, v)
    }
    #[inline]
    fn ln(self) -> Self {
        self.chain(self.v.ln(), 1.0 / self.v)
    }
    #[inline]
    fn tanh(self) -> Self {
        let v = self.v.tanh();
        self.chain(v, 1.0 - v * v)
    }
    #[inline]
    fn abs(self) -> Self {
        self.chain(self.v.abs(), sign0(self.v))
    }
    #[inline]
    fn atan2(self, x: Self) -> Self {
        let (dy, dx) = atan2_slopes(self.v, x.v);
        Dual { v: self.v.atan2(x.v), d: std::array::from_fn(|i| self.d[i] * dy + x.d[i] * dx) }
    }
    #[inline]
    fn powi(self, n: i32) -> Self {
        let v = self.v.powi(n);
        if n == 0 { Dual::cst(v) } else { self.chain(v, n as f64 * self.v.powi(n.wrapping_sub(1))) }
    }
    #[inline]
    fn is_zero(self) -> bool {
        self.v == 0.0 && self.d.iter().all(|x| *x == 0.0)
    }
}
