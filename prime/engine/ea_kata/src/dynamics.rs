//! How the body of `body.rs` answers to forces: joint forces from accelerations, the mass matrix,
//! accelerations from joint forces, and one step forward in time. Generic over `math::Scalar`, written in
//! Featherstone's spatial-vector form ("Rigid Body Dynamics Algorithms", 2008) with every link's numbers
//! kept in the link's own frame. All of it is handed on by `body.rs`: `use ea_kata::body::*`.
//!
//! Every vector of joint numbers here (`acc`, `tau`, what `rnea`, `forward` and `jt` return, the rows and
//! columns of the mass matrix) follows THE VELOCITY CONVENTION at the top of `body.rs`.
//!
//! PUBLIC ITEMS
//! - `Ext<S>` = `(link, world point, world force)`: a force from outside pushing on a link at a point.
//! - `rnea(model, state, acc, ext) -> Vec<S>`: the joint forces that give these accelerations, with gravity
//!   and the outside forces counted in (recursive Newton-Euler). `acc` empty means no acceleration, so
//!   `rnea(model, state, &[], ext)` is what gravity, the body's own motion and the outside forces ask of
//!   the joints.
//! - `crba(model, state) -> MatD<S>`: the mass matrix (composite rigid body algorithm), both halves filled
//!   and exactly equal; entries between links of separate limbs are left as constant zeros.
//!   `rnea(q, v, a) == crba(q) * a + rnea(q, v, 0)`.
//! - `forward(model, state, tau, ext) -> Result<Vec<S>, String>`: the accelerations that joint forces `tau`
//!   and the outside forces give: `solve_spd(crba, tau - rnea(no acceleration))`. The first six numbers of
//!   `tau` belong to the root, which nothing drives: leave them zero for a body that is not held.
//! - `jt(model, kin, link, world_point, world_force) -> Vec<S>`: the joint forces that do the same work as
//!   a force at a point of a link. `rnea` with no motion, no gravity and that one outside force gives
//!   exactly minus this. `jt_add(.., &mut tau)` adds it into a vector you already have.
//! - `integrate(model, state, acc, dt) -> State<S>`: one step of time (semi-implicit Euler): velocities
//!   first (`v + acc * dt`), then the pose with the NEW velocities (`State::advance` by `v * dt`: turns by
//!   the exponential, brought back to unit length; a hinge stays an exact turn about its axis).
//! - `rnea_kin`, `crba_kin`, `forward_kin`: the same with a `Kin` (from `fk` of the SAME state) passed in,
//!   for a caller that has one already: nothing is worked out twice.
//!
//! THINGS TO KNOW
//! - An outside force is cheapest given to `rnea` in `ext` (about 50 tape nodes each); `jt` walks up to
//!   the root for every force (about 30 nodes per link on the way).
//! - `integrate` is a first-order step: its error halves when the step halves. Measured on the 21-link
//!   body tumbling free for 2 s at 1 ms steps: energy changes by 7e-3 of itself, linear momentum by 1.6e-3,
//!   angular momentum by 7e-3; thrown with its joints moving, its centre of mass is 2.5 mm off its
//!   parabola after 1 s. The equations themselves are exact: stepped with a fourth-order rule the same
//!   runs keep all of these to better than 1e-7 (tests/body.rs prints both).
//! - A thin link between two ball joints can be spun about its own line by almost nothing. The humanoid's
//!   clavicle is one: the smallest pivot of its mass matrix is about 1e-4 kg·m². An explicit joint force
//!   about that line (even the reaction of a shoulder force) spins it up by thousands of rad/s² and a
//!   brake on it is stiff; such joints need a muscle worked out for the END of the step (the simulator's
//!   implicit one). Hands and toes are light too and whip round fast when nothing holds them.
//! - `State::delta(model, &target)` is the joint error in the units of the velocity vector: what a muscle
//!   spring multiplies.
//! - Nothing here stops the program: vectors that are too short count as zeros, an outside force on a link
//!   that does not exist is left out, and a `Kin` made for another body gives all zeros (`forward_kin`
//!   says so in its error).
//! - Work for the 21-link body (54 degrees of freedom), measured by tests/body.rs at opt-level 2: in f64
//!   `fk` 0.5 us, `crba` 4 to 8 us, `rnea` with 8 outside forces 1 us, a whole step (`fk`, `forward`,
//!   `integrate`) 13 to 21 us. On the tape one such step writes about 27 000 nodes (fk 2500, crba 7700,
//!   rnea 3800, the solve 12 200, integrate 1000), 0.65 MB.
use crate::body::{JointKind, Kin, Model, State, at, at3, fk, put, put3};
use crate::linalg::{MatD, solve_spd};
use crate::math::{Mat3, Scalar, Vec3};

/// A force from outside: (the link it pushes on, where in the world, the force in world axes, newtons)
pub type Ext<S> = (usize, Vec3<S>, Vec3<S>);

fn add<S: Scalar>(out: &mut [S], k: usize, x: S) {
    if let Some(o) = out.get_mut(k) {
        *o += x;
    }
}

fn add3<S: Scalar>(out: &mut [S], k: usize, v: Vec3<S>) {
    add(out, k, v.x);
    add(out, k + 1, v.y);
    add(out, k + 2, v.z);
}

/// Sets an entry of a symmetric table and its mirror image
fn pair<S: Scalar>(h: &mut MatD<S>, r: usize, c: usize, x: S) {
    h.set(r, c, x);
    h.set(c, r, x);
}

/// The joint forces that give the accelerations `acc`, gravity and the outside forces `ext` counted in.
/// `acc` shorter than the body's degrees of freedom counts as zeros
pub fn rnea<S: Scalar>(model: &Model<S>, state: &State<S>, acc: &[S], ext: &[Ext<S>]) -> Vec<S> {
    rnea_kin(model, state, &fk(model, state), acc, ext)
}

/// `rnea` with the `Kin` of this same state passed in
pub fn rnea_kin<S: Scalar>(model: &Model<S>, state: &State<S>, kin: &Kin<S>, acc: &[S], ext: &[Ext<S>]) -> Vec<S> {
    let n = model.links.len();
    let mut tau = vec![S::zero(); model.nv];
    if !kin.fits(n) {
        return tau;
    }
    // outward: every link's acceleration (turning, and of its joint point), then the moment about its joint
    // and the force that this motion takes, all in the link's own frame
    let mut turn_acc: Vec<Vec3<S>> = Vec::with_capacity(n);
    let mut lin_acc: Vec<Vec3<S>> = Vec::with_capacity(n);
    let mut moment: Vec<Vec3<S>> = Vec::with_capacity(n);
    let mut force: Vec<Vec3<S>> = Vec::with_capacity(n);
    for (i, l) in model.links.iter().enumerate() {
        let f = l.first;
        let (w, v) = (kin.turn[i], kin.lin[i]);
        let (alpha, a) = match model.parent(i) {
            // The root. Gravity is put in as an upward acceleration of the whole body. The root's linear
            // numbers are in world axes, so the frame's own turning is taken off here.
            None => (at3(acc, f), kin.mat[i].tmul_vec(at3(acc, f + 3) - model.gravity) - w.cross(v)),
            Some(p) => {
                let j = kin.jmat[i];
                let (own, own_acc) = match l.kind {
                    JointKind::Hinge => (l.axis * at(&state.v, f), l.axis * at(acc, f)),
                    _ => (at3(&state.v, f), at3(acc, f)),
                };
                (
                    j.tmul_vec(turn_acc[p]) + own_acc + w.cross(own),
                    j.tmul_vec(lin_acc[p] + turn_acc[p].cross(l.offset)) + v.cross(own),
                )
            }
        };
        let swing = w.cross(l.mc);
        let about_joint = l.inertia * w + l.mc.cross(v);
        let carried = v * l.mass + swing;
        moment.push(l.inertia * alpha + l.mc.cross(a) + w.cross(about_joint) + v.cross(swing));
        force.push(a * l.mass + alpha.cross(l.mc) + w.cross(carried));
        turn_acc.push(alpha);
        lin_acc.push(a);
    }
    // what the outside gives, the joints need not
    for &(link, point, push) in ext {
        if link >= n {
            continue;
        }
        let in_link = kin.mat[link].tmul_vec(push);
        let arm = kin.mat[link].tmul_vec(point - kin.pos[link]);
        moment[link] -= arm.cross(in_link);
        force[link] -= in_link;
    }
    // inward: each joint takes its share and hands the rest to its parent
    for i in (0..n).rev() {
        let l = &model.links[i];
        let f = l.first;
        let (mo, fo) = (moment[i], force[i]);
        match model.parent(i) {
            None => {
                put3(&mut tau, f, mo);
                put3(&mut tau, f + 3, kin.mat[i] * fo);
            }
            Some(p) => {
                match l.kind {
                    JointKind::Hinge => put(&mut tau, f, l.axis.dot(mo)),
                    _ => put3(&mut tau, f, mo),
                }
                let j = kin.jmat[i];
                let fp = j * fo;
                force[p] += fp;
                moment[p] += j * mo + l.offset.cross(fp);
            }
        }
    }
    tau
}

/// An inertia turned into another frame: `j * i * j^T` for a symmetric `i`, kept exactly symmetric
fn turned<S: Scalar>(j: Mat3<S>, i: Mat3<S>) -> Mat3<S> {
    let a = j * i;
    let e = |r: usize, c: usize| a.m[r][0] * j.m[c][0] + a.m[r][1] * j.m[c][1] + a.m[r][2] * j.m[c][2];
    let (xx, yy, zz, xy, xz, yz) = (e(0, 0), e(1, 1), e(2, 2), e(0, 1), e(0, 2), e(1, 2));
    Mat3 { m: [[xx, xy, xz], [xy, yy, yz], [xz, yz, zz]] }
}

/// What must be added to an inertia about a point to have it about another point that lies `r` before
/// it, for a body of mass `m` whose mass-times-centre measured from the first point is `h`:
/// `(m r·r + 2 r·h) 1 - (m r r^T + r h^T + h r^T)`
fn moved<S: Scalar>(r: Vec3<S>, h: Vec3<S>, m: S) -> Mat3<S> {
    let k = r.dot(r) * m + r.dot(h) * 2.0;
    let e = |a: usize, b: usize| r[a] * r[b] * m + r[a] * h[b] + h[a] * r[b];
    let (xx, yy, zz, xy, xz, yz) = (k - e(0, 0), k - e(1, 1), k - e(2, 2), -e(0, 1), -e(0, 2), -e(1, 2));
    Mat3 { m: [[xx, xy, xz], [xy, yy, yz], [xz, yz, zz]] }
}

/// The mass matrix of the body in this pose: `nv` by `nv`, symmetric, positive. Velocities play no part
pub fn crba<S: Scalar>(model: &Model<S>, state: &State<S>) -> MatD<S> {
    crba_kin(model, &fk(model, state))
}

/// `crba` with the `Kin` of the state passed in
pub fn crba_kin<S: Scalar>(model: &Model<S>, kin: &Kin<S>) -> MatD<S> {
    let n = model.links.len();
    let mut h = MatD::new(model.nv, model.nv);
    if n == 0 || !kin.fits(n) || !model.sound() {
        return h;
    }
    // every link together with all that hangs from it, as one rigid piece in the link's own frame:
    // its mass, mass times centre, and inertia about the link's joint
    let mut c_mass: Vec<S> = model.links.iter().map(|l| l.mass).collect();
    let mut c_mc: Vec<Vec3<S>> = model.links.iter().map(|l| l.mc).collect();
    let mut c_inertia: Vec<Mat3<S>> = model.links.iter().map(|l| l.inertia).collect();
    for i in (1..n).rev() {
        let Some(p) = model.parent(i) else { continue };
        let (j, r, m) = (kin.jmat[i], model.links[i].offset, c_mass[i]);
        let mc = j * c_mc[i];
        let added = turned(j, c_inertia[i]) + moved(r, mc, m);
        c_mass[p] += m;
        c_mc[p] += mc + r * m;
        c_inertia[p] = c_inertia[p] + added;
    }
    // the root's own block: turning, turning against moving (world axes), and plain mass on the diagonal
    let root = kin.mat[0];
    let f0 = model.links[0].first;
    for a in 0..3 {
        for b in 0..3 {
            h.set(f0 + a, f0 + b, c_inertia[0].m[a][b]);
        }
        // world axis `a` as the root sees it, crossed into the mass-times-centre
        let cross = c_mc[0].cross(root.row(a));
        for b in 0..3 {
            pair(&mut h, f0 + b, f0 + 3 + a, cross[b]);
        }
        h.set(f0 + 3 + a, f0 + 3 + a, c_mass[0]);
    }
    // every other joint: the moment and force that moving it alone would take, carried up to the root;
    // each joint on the way reads off its own part
    for i in 1..n {
        let l = &model.links[i];
        if model.parent(i).is_none() {
            continue;
        }
        for c in 0..if l.kind == JointKind::Hinge { 1 } else { 3 } {
            let col = l.first + c;
            let (mut mo, mut fo) = match l.kind {
                JointKind::Hinge => (c_inertia[i] * l.axis, l.axis.cross(c_mc[i])),
                _ => (c_inertia[i].col(c), Vec3::axis(c).cross(c_mc[i])),
            };
            match l.kind {
                JointKind::Hinge => h.set(col, col, l.axis.dot(mo)),
                _ => {
                    for a in 0..3 {
                        h.set(l.first + a, col, mo[a]);
                    }
                }
            }
            let mut k = i;
            while let Some(p) = model.parent(k) {
                let j = kin.jmat[k];
                fo = j * fo;
                mo = j * mo + model.links[k].offset.cross(fo);
                k = p;
                let lp = &model.links[p];
                match (model.parent(p), lp.kind) {
                    (None, _) => {
                        let world = root * fo;
                        for a in 0..3 {
                            pair(&mut h, lp.first + a, col, mo[a]);
                            pair(&mut h, lp.first + 3 + a, col, world[a]);
                        }
                    }
                    (_, JointKind::Hinge) => pair(&mut h, lp.first, col, lp.axis.dot(mo)),
                    _ => {
                        for a in 0..3 {
                            pair(&mut h, lp.first + a, col, mo[a]);
                        }
                    }
                }
            }
        }
    }
    h
}

/// The accelerations that the joint forces `tau` (one number per degree of freedom; the root's six are
/// zero for a body nothing holds) and the outside forces `ext` give. Fails with a message when `tau` has
/// the wrong length or the state is not a real one
pub fn forward<S: Scalar>(model: &Model<S>, state: &State<S>, tau: &[S], ext: &[Ext<S>]) -> Result<Vec<S>, String> {
    forward_kin(model, state, &fk(model, state), tau, ext)
}

/// `forward` with the `Kin` of this same state passed in
pub fn forward_kin<S: Scalar>(
    model: &Model<S>,
    state: &State<S>,
    kin: &Kin<S>,
    tau: &[S],
    ext: &[Ext<S>],
) -> Result<Vec<S>, String> {
    if tau.len() != model.nv {
        return Err(format!(
            "the body has {} degrees of freedom and {} joint forces were given: pass one number per degree of \
             freedom (zeros for what is not driven; the first six are the root's)",
            model.nv,
            tau.len()
        ));
    }
    if !kin.fits(model.links.len()) {
        return Err(format!(
            "the Kin passed in is for a body of {} links and this body has {}: make it with fk(model, state) of \
             this model and this state",
            kin.n(),
            model.links.len()
        ));
    }
    let h = crba_kin(model, kin);
    let bias = rnea_kin(model, state, kin, &[], ext);
    let rhs: Vec<S> = tau.iter().zip(&bias).map(|(&t, &b)| t - b).collect();
    solve_spd(&h, &rhs).map_err(|e| {
        format!(
            "the body's accelerations could not be worked out because its mass matrix could not be solved. That \
             happens when the state holds numbers that are not real (the simulation has blown up) or a link has \
             no mass: check the state with State::check. The solver says: {e}"
        )
    })
}

/// The joint forces that do the same work as `world_force` pushing on `link` at `world_point`
pub fn jt<S: Scalar>(model: &Model<S>, kin: &Kin<S>, link: usize, world_point: Vec3<S>, world_force: Vec3<S>) -> Vec<S> {
    let mut tau = vec![S::zero(); model.nv];
    jt_add(model, kin, link, world_point, world_force, &mut tau);
    tau
}

/// Adds to `tau` the joint forces that do the same work as `world_force` pushing on `link` at
/// `world_point`. A link that does not exist adds nothing
pub fn jt_add<S: Scalar>(
    model: &Model<S>,
    kin: &Kin<S>,
    link: usize,
    world_point: Vec3<S>,
    world_force: Vec3<S>,
    tau: &mut [S],
) {
    if link >= model.links.len() || !kin.fits(model.links.len()) {
        return;
    }
    // every joint from the link up to the root feels the force's moment about itself
    let mut k = link;
    loop {
        let l = &model.links[k];
        let about = kin.mat[k].tmul_vec((world_point - kin.pos[k]).cross(world_force));
        match model.parent(k) {
            None => {
                add3(tau, l.first, about);
                add3(tau, l.first + 3, world_force);
                break;
            }
            Some(p) => {
                match l.kind {
                    JointKind::Hinge => add(tau, l.first, l.axis.dot(about)),
                    _ => add3(tau, l.first, about),
                }
                k = p;
            }
        }
    }
}

/// One step of `dt` seconds: the velocities take up `acc * dt`, then the pose moves on with the NEW
/// velocities (semi-implicit Euler). `acc` shorter than the body's degrees of freedom counts as zeros
pub fn integrate<S: Scalar>(model: &Model<S>, state: &State<S>, acc: &[S], dt: f64) -> State<S> {
    let mut v = Vec::with_capacity(model.nv);
    let mut d = Vec::with_capacity(model.nv);
    for k in 0..model.nv {
        let vk = at(&state.v, k) + at(acc, k) * dt;
        v.push(vk);
        d.push(vk * dt);
    }
    let mut out = state.advance(model, &d);
    out.v = v;
    out
}
