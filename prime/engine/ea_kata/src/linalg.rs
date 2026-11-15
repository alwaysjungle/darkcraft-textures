//! Tables of numbers of any size and the one solve the physics needs, generic over `math::Scalar` so
//! derivatives pass straight through.
//!
//! PUBLIC ITEMS
//! - `MatD<S>`: a dense table, stored row after row. `new(rows, cols)` (all zero), `ident(n)`,
//!   `from_fn(rows, cols, |r, c| ..)`, `from_rows(&[Vec<S>]) -> Result`, `cst(&MatD<f64>)`, `val() -> MatD<f64>`,
//!   `rows() cols()`, `get(r, c)`, `set(r, c, v)`, `add_at(r, c, v)` (adds to an entry), `row(r) -> &[S]`,
//!   `row_mut(r)`, `as_slice()`, `mul_vec(&[S]) -> Vec<S>`, `mul(&MatD) -> Result<MatD>`, `transpose()`,
//!   `sym_gap() -> f64` (the largest difference between the two halves: 0 for a symmetric table).
//! - `solve_spd(&MatD<S>, &[S]) -> Result<Vec<S>, String>`: solves `A x = b` for a symmetric, positive
//!   definite A (a mass matrix, a mass matrix plus stiffness).
//! - `solve_spd_many(&MatD<S>, &[Vec<S>]) -> Result<Vec<Vec<S>>, String>`: the same for several right-hand
//!   sides, working the matrix out once.
//! - `Ldlt<S>`: the worked-out matrix, to keep and reuse: `Ldlt::new(&MatD<S>) -> Result`, `solve(&[S]) ->
//!   Result<Vec<S>>`, `n()`, `pivots() -> &[S]` (all positive; a tiny one means a nearly weightless direction).
//!
//! HOW THE SOLVE WORKS, AND WHAT TO KNOW
//! - LDLT without pivoting (A = L^T D L, L with ones on its diagonal, D a diagonal), about n^3 / 6
//!   multiply-subtracts. It is worked from the LAST row up. For the mass matrix of a body numbered parents
//!   before children that order keeps the zeros between separate limbs zero (Featherstone's observation), and
//!   entries that are exactly zero with no slope are skipped: less work in f64, far fewer tape nodes with `Var`.
//! - Every step is plain `Scalar` arithmetic chosen by position, never by value (except the zero skip), so
//!   the slope of the answer toward every entry of A and b is exact.
//! - Errors (never a stop): not square, right-hand side of the wrong length, not symmetric (both halves are
//!   compared, relative 1e-8), not positive definite (a pivot that is not clearly above zero: under 1e-14 of
//!   its diagonal entry, or not a number). The text says which row and what to do.
//! - `get`, `set`, `add_at`, `row`, `row_mut`, `mul_vec` with an index outside the table or a column of the
//!   wrong length: that is a bug in the caller. A debug build (tests are debug builds) stops with a message.
//!   A release build never stops: `get` gives 0, `set` and `add_at` do nothing, `row` gives an empty row,
//!   `mul_vec` counts missing numbers as 0 and ignores extra ones. Check sizes with `rows()` / `cols()` when
//!   they come from outside.
//! - Speed, measured on the build PC at opt-level 2 for 54 unknowns (the 21-link body): 10 microseconds for
//!   a dense matrix, 6 with a body's zero pattern; on the tape about 60 000 nodes dense, 10 000 with the
//!   zero pattern (tests/math.rs prints these).

use crate::math::Scalar;

/// A dense table of scalars, `rows` by `cols`, stored row after row
#[derive(Clone, Debug, PartialEq)]
pub struct MatD<S> {
    rows: usize,
    cols: usize,
    a: Vec<S>,
}

impl<S: Scalar> MatD<S> {
    /// A table of zeros
    pub fn new(rows: usize, cols: usize) -> Self {
        MatD { rows, cols, a: vec![S::zero(); rows * cols] }
    }

    /// Ones on the diagonal, zeros elsewhere
    pub fn ident(n: usize) -> Self {
        Self::from_fn(n, n, |r, c| if r == c { S::one() } else { S::zero() })
    }

    /// Each entry from a function of (row, column)
    pub fn from_fn(rows: usize, cols: usize, mut f: impl FnMut(usize, usize) -> S) -> Self {
        let mut a = Vec::with_capacity(rows * cols);
        for r in 0..rows {
            for c in 0..cols {
                a.push(f(r, c));
            }
        }
        MatD { rows, cols, a }
    }

    /// From a list of rows, which must all have the same length
    pub fn from_rows(rows: &[Vec<S>]) -> Result<Self, String> {
        let cols = rows.first().map(|r| r.len()).unwrap_or(0);
        if let Some(bad) = rows.iter().position(|r| r.len() != cols) {
            return Err(format!(
                "a table needs rows of one length: row 0 has {cols} entries, row {bad} has {}",
                rows[bad].len()
            ));
        }
        Ok(MatD { rows: rows.len(), cols, a: rows.iter().flatten().copied().collect() })
    }

    /// A plain table as constants (no slope)
    pub fn cst(m: &MatD<f64>) -> Self {
        MatD { rows: m.rows, cols: m.cols, a: m.a.iter().map(|&x| S::cst(x)).collect() }
    }

    /// The plain values
    pub fn val(&self) -> MatD<f64> {
        MatD { rows: self.rows, cols: self.cols, a: self.a.iter().map(|x| x.val()).collect() }
    }

    pub fn rows(&self) -> usize {
        self.rows
    }

    pub fn cols(&self) -> usize {
        self.cols
    }

    /// Where entry (r, c) is stored, or None when there is no such entry
    #[inline]
    fn at(&self, r: usize, c: usize) -> Option<usize> {
        if r < self.rows && c < self.cols { Some(r * self.cols + c) } else { self.outside(r, c) }
    }

    #[cold]
    #[inline(never)]
    fn outside(&self, r: usize, c: usize) -> Option<usize> {
        debug_assert!(false, "entry ({r}, {c}) asked of a table of {} rows and {} columns", self.rows, self.cols);
        None
    }

    /// The entry at row `r`, column `c` (outside the table: see the top of this file)
    #[inline]
    pub fn get(&self, r: usize, c: usize) -> S {
        match self.at(r, c) {
            Some(i) => self.a[i],
            None => S::zero(),
        }
    }

    #[inline]
    pub fn set(&mut self, r: usize, c: usize, v: S) {
        if let Some(i) = self.at(r, c) {
            self.a[i] = v;
        }
    }

    /// Adds `v` to the entry at row `r`, column `c`
    #[inline]
    pub fn add_at(&mut self, r: usize, c: usize, v: S) {
        if let Some(i) = self.at(r, c) {
            self.a[i] += v;
        }
    }

    /// One whole row
    pub fn row(&self, r: usize) -> &[S] {
        if r < self.rows {
            &self.a[r * self.cols..(r + 1) * self.cols]
        } else {
            debug_assert!(false, "row {r} asked of a table of {} rows", self.rows);
            &[]
        }
    }

    pub fn row_mut(&mut self, r: usize) -> &mut [S] {
        if r < self.rows {
            &mut self.a[r * self.cols..(r + 1) * self.cols]
        } else {
            debug_assert!(false, "row {r} asked of a table of {} rows", self.rows);
            &mut []
        }
    }

    /// All entries, row after row
    pub fn as_slice(&self) -> &[S] {
        &self.a
    }

    /// The table times a column of numbers (which must have `cols` entries)
    pub fn mul_vec(&self, x: &[S]) -> Vec<S> {
        debug_assert!(x.len() == self.cols, "a table of {} columns was multiplied with {} numbers", self.cols, x.len());
        (0..self.rows)
            .map(|r| {
                let mut s = S::zero();
                for (a, b) in self.a[r * self.cols..(r + 1) * self.cols].iter().zip(x) {
                    s += *a * *b;
                }
                s
            })
            .collect()
    }

    /// Table times table
    pub fn mul(&self, o: &MatD<S>) -> Result<MatD<S>, String> {
        if self.cols != o.rows {
            return Err(format!(
                "cannot multiply a {}x{} table with a {}x{} one: the first needs as many columns as the second has rows",
                self.rows, self.cols, o.rows, o.cols
            ));
        }
        let mut out = MatD::new(self.rows, o.cols);
        for r in 0..self.rows {
            for k in 0..self.cols {
                let a = self.a[r * self.cols + k];
                if a.is_zero() {
                    continue;
                }
                for c in 0..o.cols {
                    out.a[r * o.cols + c] += a * o.a[k * o.cols + c];
                }
            }
        }
        Ok(out)
    }

    /// Rows and columns swapped
    pub fn transpose(&self) -> MatD<S> {
        MatD::from_fn(self.cols, self.rows, |r, c| self.a[c * self.cols + r])
    }

    /// The largest difference between an entry and its mirror across the diagonal (values only): 0 for a
    /// symmetric table, infinite for one that is not square
    pub fn sym_gap(&self) -> f64 {
        if self.rows != self.cols {
            return f64::INFINITY;
        }
        let n = self.rows;
        let mut gap = 0.0f64;
        for i in 0..n {
            for j in 0..i {
                gap = gap.max((self.a[i * n + j].val() - self.a[j * n + i].val()).abs());
            }
        }
        gap
    }
}

/// A symmetric positive definite matrix worked out as `L^T D L`, ready to solve with (see the top of this file)
#[derive(Clone, Debug)]
pub struct Ldlt<S> {
    n: usize,
    /// Row after row; only the part left of the diagonal is used: L[i][j], j < i (ones on the diagonal)
    l: Vec<S>,
    d: Vec<S>,
    dinv: Vec<S>,
}

impl<S: Scalar> Ldlt<S> {
    /// Works the matrix out, or says why it cannot be
    pub fn new(a: &MatD<S>) -> Result<Ldlt<S>, String> {
        if a.rows != a.cols {
            return Err(format!(
                "solve_spd needs a square matrix, this one is {} rows by {} columns: build it with one row and one \
                 column per degree of freedom",
                a.rows, a.cols
            ));
        }
        let n = a.rows;
        let diag: Vec<f64> = (0..n).map(|i| a.a[i * n + i].val()).collect();
        for i in 0..n {
            for j in 0..i {
                let (x, y) = (a.a[i * n + j].val(), a.a[j * n + i].val());
                if (x - y).abs() > 1e-8 * 0.5 * (diag[i].abs() + diag[j].abs()) + 1e-300 {
                    return Err(format!(
                        "solve_spd needs a symmetric matrix, but entry ({i}, {j}) is {x:e} and entry ({j}, {i}) is \
                         {y:e}: fill both halves the same"
                    ));
                }
            }
        }
        let mut l = a.a.clone();
        let mut d = vec![S::zero(); n];
        let mut dinv = vec![S::zero(); n];
        for k in (0..n).rev() {
            let (above, from_k) = l.split_at_mut(k * n);
            let row_k = &mut from_k[..n];
            let dk = row_k[k];
            let dv = dk.val();
            if !dv.is_finite() || !(dv > 1e-14 * diag[k].abs()) {
                return Err(format!(
                    "solve_spd: the matrix is not positive definite: working row {k} left {dv:.3e} on the diagonal \
                     (the entry there was {:.3e}) where a clearly positive number is needed. Every direction must \
                     have mass or stiffness: look for a link with no mass or inertia, a NaN, or two rows that say \
                     the same thing; a small number added to the diagonal makes it solvable",
                    diag[k]
                ));
            }
            let inv = dk.recip();
            d[k] = dk;
            dinv[k] = inv;
            // Take row k out of the rows above it. Going from i = k-1 down, the entries of row k left of i
            // are still the untouched ones the update needs; entry i then becomes L[k][i]
            for i in (0..k).rev() {
                let hki = row_k[i];
                if hki.is_zero() {
                    continue;
                }
                let f = hki * inv;
                let row_i = &mut above[i * n..i * n + i + 1];
                for (x, y) in row_i.iter_mut().zip(row_k[..=i].iter()) {
                    *x -= f * *y;
                }
                row_k[i] = f;
            }
        }
        Ok(Ldlt { n, l, d, dinv })
    }

    /// How many unknowns
    pub fn n(&self) -> usize {
        self.n
    }

    /// The diagonal D: all positive. A very small one beside large ones means a nearly weightless direction
    pub fn pivots(&self) -> &[S] {
        &self.d
    }

    /// The `x` with `A x = b`
    pub fn solve(&self, b: &[S]) -> Result<Vec<S>, String> {
        let n = self.n;
        if b.len() != n {
            return Err(format!(
                "solve_spd: the matrix is {n}x{n} but the right-hand side has {} numbers: it needs one per row",
                b.len()
            ));
        }
        let mut x = b.to_vec();
        // L^T y = b, from the last unknown up: once y[k] is known, take it out of the ones above
        for k in (0..n).rev() {
            let yk = x[k];
            if yk.is_zero() {
                continue;
            }
            for (xi, l) in x[..k].iter_mut().zip(&self.l[k * n..k * n + k]) {
                *xi -= *l * yk;
            }
        }
        // D z = y
        for (xi, inv) in x.iter_mut().zip(&self.dinv) {
            *xi = *xi * *inv;
        }
        // L x = z, from the first unknown down
        for i in 0..n {
            let (done, rest) = x.split_at_mut(i);
            let mut s = rest[0];
            for (l, xk) in self.l[i * n..i * n + i].iter().zip(done.iter()) {
                s -= *l * *xk;
            }
            rest[0] = s;
        }
        Ok(x)
    }
}

/// Solves `A x = b` for a symmetric, positive definite `A` (LDLT, no pivoting). Generic, so with `Dual` or
/// `Var` the slope of `x` toward every entry of `A` and `b` comes out too. An error (never a stop) when the
/// sizes do not fit or `A` is not symmetric and positive definite
pub fn solve_spd<S: Scalar>(a: &MatD<S>, b: &[S]) -> Result<Vec<S>, String> {
    if a.rows == a.cols && b.len() != a.rows {
        return Err(format!(
            "solve_spd: the matrix is {0}x{0} but the right-hand side has {1} numbers: it needs one per row",
            a.rows,
            b.len()
        ));
    }
    Ldlt::new(a)?.solve(b)
}

/// `solve_spd` for several right-hand sides at once: the matrix is worked out once
pub fn solve_spd_many<S: Scalar>(a: &MatD<S>, bs: &[Vec<S>]) -> Result<Vec<Vec<S>>, String> {
    if a.rows == a.cols {
        if let Some(bad) = bs.iter().position(|b| b.len() != a.rows) {
            return Err(format!(
                "solve_spd_many: the matrix is {0}x{0} but right-hand side {bad} has {1} numbers: each needs one per row",
                a.rows,
                bs[bad].len()
            ));
        }
    }
    let f = Ldlt::new(a)?;
    bs.iter().map(|b| f.solve(b)).collect()
}
