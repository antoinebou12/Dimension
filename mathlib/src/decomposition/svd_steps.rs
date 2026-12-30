//! The steps of the singular value decomposition, for pages that explain it.
//!
//! [`Svd::decompose`](super::svd::Svd::decompose) works in place and shows only the result. The same
//! method of Golub and Reinsch runs here on a visible matrix B = UᵀAV, which starts as A and ends as
//! Σ. First, mirrors from the left and from the right clear everything except the diagonal and the
//! entries right above it. Then sweeps of small turns make those entries vanish.
//!
//! ```
//! use mathlib::decomposition::svd_steps::{SvdAction, svd_steps};
//! use mathlib::{Matrix, Storage};
//!
//! let a = Matrix::from_vec(&[3.0, 4.0, 0.0, 5.0], 2, 2, Storage::Column);
//! let steps = svd_steps(&a).unwrap();
//! let last = steps.last().unwrap();
//! assert_eq!(last.action, SvdAction::Finish);
//! assert!((last.b.get(0, 0) - 45.0_f64.sqrt()).abs() < 1e-12);
//! assert!((last.b.get(1, 1) - 5.0_f64.sqrt()).abs() < 1e-12);
//! ```

use super::svd::svd_econ;
use crate::matrix::Matrix;
use crate::types::Storage;

/// What a step does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SvdAction {
    /// B is A, and U and V are identity matrices.
    Start,
    /// A mirror from the left clears column `.0` below the diagonal.
    Left(usize),
    /// A mirror from the right clears row `.0` after the entry next to the diagonal.
    Right(usize),
    /// A chain of turns shrinks the entries above the diagonal.
    Sweep,
    /// The signs become positive and the values are put in order.
    Finish,
}

/// A turn of two columns: `p` becomes cos · p + sin · q, and `q` becomes cos · q − sin · p.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turn {
    /// From the right it turns the columns of B and V, from the left the rows of B and the columns
    /// of U.
    pub from_right: bool,
    /// The first of the two.
    pub p: usize,
    /// The second of the two.
    pub q: usize,
    /// The angle in radians.
    pub angle: f64,
}

/// The three matrices after a step. At every step, A = U B Vᵀ.
#[derive(Clone, Debug)]
pub struct SvdStep {
    /// What happened.
    pub action: SvdAction,
    /// UᵀAV (m × n), which becomes Σ.
    pub b: Matrix<f64>,
    /// The mirrors and turns from the left (m × m).
    pub u: Matrix<f64>,
    /// The mirrors and turns from the right (n × n).
    pub v: Matrix<f64>,
    /// For a mirror: the unit vector at a right angle to it. Otherwise empty.
    pub normal: Vec<f64>,
    /// For a sweep: its turns, in order. Otherwise empty.
    pub turns: Vec<Turn>,
}

/// The matrix has more columns than rows. Its transpose has the same singular values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooWide;

impl std::error::Error for TooWide {}

impl std::fmt::Display for TooWide {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "matrix has more columns than rows")
    }
}

/// Runs a singular value decomposition and keeps every step.
///
/// # Errors
///
/// [`TooWide`] if `a` has more columns than rows.
pub fn svd_steps(a: &Matrix<f64>) -> Result<Vec<SvdStep>, TooWide> {
    let (m, n) = (a.rows(), a.cols());
    if n > m {
        return Err(TooWide);
    }
    let mut b = Matrix::with_storage(m, n, Storage::Column);
    b.copy_from(a);
    let mut now = SvdStep {
        action: SvdAction::Start,
        b,
        u: identity(m),
        v: identity(n),
        normal: Vec::new(),
        turns: Vec::new(),
    };
    let mut steps = vec![now.clone()];
    for i in 0..n {
        if now.mirror_from_left(i) {
            steps.push(now.clone());
        }
        if i + 1 < n && now.mirror_from_right(i) {
            steps.push(now.clone());
        }
    }
    now.normal.clear();
    sweep_until_diagonal(&mut now, &mut steps);
    now.finish();
    steps.push(now);
    Ok(steps)
}

fn identity(n: usize) -> Matrix<f64> {
    let mut out = Matrix::with_storage(n, n, Storage::Column);
    out.set_identity();
    out
}

/// Unit vector of the mirror that puts `x` onto its entry `at`, where the entries before it are
/// zero, and the new value of that entry. `None` if `x` is zero.
fn mirror(x: &[f64], at: usize) -> Option<(Vec<f64>, f64)> {
    let length = x.iter().map(|v| v * v).sum::<f64>().sqrt();
    if length == 0.0 {
        return None;
    }
    let target = if x[at] > 0.0 { -length } else { length };
    let mut normal = x.to_vec();
    normal[at] -= target;
    let size = normal.iter().map(|v| v * v).sum::<f64>().sqrt();
    for v in &mut normal {
        *v /= size;
    }
    Some((normal, target))
}

/// H M: mirrors every column of `m`.
fn mirror_columns(m: &mut Matrix<f64>, normal: &[f64]) {
    for j in 0..m.cols() {
        let twice: f64 = 2.0 * (0..m.rows()).map(|i| normal[i] * m.get(i, j)).sum::<f64>();
        for (i, v) in normal.iter().enumerate() {
            m.set(i, j, m.get(i, j) - twice * v);
        }
    }
}

/// M H: mirrors every row of `m`.
fn mirror_rows(m: &mut Matrix<f64>, normal: &[f64]) {
    for i in 0..m.rows() {
        let twice: f64 = 2.0 * (0..m.cols()).map(|j| normal[j] * m.get(i, j)).sum::<f64>();
        for (j, v) in normal.iter().enumerate() {
            m.set(i, j, m.get(i, j) - twice * v);
        }
    }
}

fn turn_columns(m: &mut Matrix<f64>, turn: Turn) {
    let (s, c) = turn.angle.sin_cos();
    for row in 0..m.rows() {
        let (x, y) = (m.get(row, turn.p), m.get(row, turn.q));
        m.set(row, turn.p, x * c + y * s);
        m.set(row, turn.q, y * c - x * s);
    }
}

impl SvdStep {
    fn mirror_from_left(&mut self, i: usize) -> bool {
        let m = self.b.rows();
        let column: Vec<f64> = (0..m)
            .map(|k| if k < i { 0.0 } else { self.b.get(k, i) })
            .collect();
        let Some((normal, target)) = mirror(&column, i) else {
            return false;
        };
        mirror_columns(&mut self.b, &normal);
        // The mirror puts zeros here. Rounding would leave tiny numbers.
        self.b.set(i, i, target);
        for k in i + 1..m {
            self.b.set(k, i, 0.0);
        }
        mirror_rows(&mut self.u, &normal);
        self.action = SvdAction::Left(i);
        self.normal = normal;
        true
    }

    fn mirror_from_right(&mut self, i: usize) -> bool {
        let n = self.b.cols();
        let row: Vec<f64> = (0..n)
            .map(|k| if k <= i { 0.0 } else { self.b.get(i, k) })
            .collect();
        let Some((normal, target)) = mirror(&row, i + 1) else {
            return false;
        };
        mirror_rows(&mut self.b, &normal);
        self.b.set(i, i + 1, target);
        for k in i + 2..n {
            self.b.set(i, k, 0.0);
        }
        mirror_rows(&mut self.v, &normal);
        self.action = SvdAction::Right(i);
        self.normal = normal;
        true
    }

    fn turn(&mut self, from_right: bool, p: usize, q: usize, (c, s): (f64, f64)) {
        let angle = s.atan2(c);
        let turn = Turn {
            from_right,
            p,
            q,
            angle,
        };
        turn_columns(if from_right { &mut self.v } else { &mut self.u }, turn);
        self.turns.push(turn);
    }

    /// Writes the diagonal and the entries above it back into B.
    fn show(&mut self, diagonal: &[f64], above: &[f64]) {
        self.b.set_zero();
        for (i, &d) in diagonal.iter().enumerate() {
            self.b.set(i, i, d);
            if i > 0 {
                self.b.set(i - 1, i, above[i]);
            }
        }
    }

    /// Makes the values positive and puts the largest one first.
    fn finish(&mut self) {
        let (m, n) = (self.b.rows(), self.b.cols());
        self.action = SvdAction::Finish;
        self.turns.clear();
        let mut order: Vec<usize> = (0..n).collect();
        order.sort_by(|&i, &j| {
            let size = |k| self.b.get(k, k).abs();
            size(j).total_cmp(&size(i))
        });
        let (b, u, v) = (self.b.clone(), self.u.clone(), self.v.clone());
        self.b.set_zero();
        for (to, &from) in order.iter().enumerate() {
            let value = b.get(from, from);
            self.b.set(to, to, value.abs());
            for k in 0..m {
                self.u.set(k, to, u.get(k, from));
            }
            for k in 0..n {
                let sign = if value < 0.0 { -1.0 } else { 1.0 };
                self.v.set(k, to, sign * v.get(k, from));
            }
        }
    }
}

/// The second half: from the last value to the first, sweeps until the entry above it vanishes.
fn sweep_until_diagonal(now: &mut SvdStep, steps: &mut Vec<SvdStep>) {
    const MAX_SWEEPS: usize = 60;
    let n = now.b.cols();
    let mut d: Vec<f64> = (0..n).map(|i| now.b.get(i, i)).collect();
    let mut above: Vec<f64> = (0..n)
        .map(|i| if i > 0 { now.b.get(i - 1, i) } else { 0.0 })
        .collect();
    let size = (0..n)
        .map(|i| d[i].abs() + above[i].abs())
        .fold(0.0, f64::max);
    let tiny = f64::EPSILON * size;
    for k in (0..n).rev() {
        for _ in 0..MAX_SWEEPS {
            now.turns.clear();
            // The start `l` of the block that ends at `k` and is not diagonal yet.
            let mut l = k;
            while l > 0 && above[l].abs() > tiny {
                if d[l - 1].abs() <= tiny {
                    split(now, &mut d, &mut above, l, k, tiny);
                    break;
                }
                l -= 1;
            }
            if l < k {
                sweep(now, &mut d, &mut above, l, k);
            }
            if !now.turns.is_empty() {
                now.action = SvdAction::Sweep;
                now.show(&d, &above);
                steps.push(now.clone());
            }
            if l == k {
                break;
            }
        }
    }
    now.show(&d, &above);
}

/// Clears the entry above value `l` with turns from the left, if the value before it is zero.
fn split(now: &mut SvdStep, d: &mut [f64], above: &mut [f64], l: usize, k: usize, tiny: f64) {
    let (mut c, mut s) = (0.0, 1.0);
    for i in l..=k {
        let f = s * above[i];
        above[i] *= c;
        if f.abs() <= tiny {
            break;
        }
        let g = d[i];
        d[i] = f.hypot(g);
        (c, s) = (g / d[i], -f / d[i]);
        now.turn(false, l - 1, i, (c, s));
    }
}

/// One sweep over the values `l` to `k`. The first turn aims at a guess of the smallest value, the
/// shift. It makes a new entry below the diagonal, and the other turns push that one down and out.
fn sweep(now: &mut SvdStep, d: &mut [f64], above: &mut [f64], l: usize, k: usize) {
    let (y, z) = (d[k - 1], d[k]);
    let (g, h) = (above[k - 1], above[k]);
    let mut x = d[l];
    let f = ((y - z) * (y + z) + (g - h) * (g + h)) / (2.0 * h * y);
    let g = f.hypot(1.0).copysign(f);
    let mut f = ((x - z) * (x + z) + h * (y / (f + g) - h)) / x;
    let (mut c, mut s) = (1.0, 1.0);
    for j in l..k {
        let i = j + 1;
        let (mut g, mut h) = (c * above[i], s * above[i]);
        above[j] = f.hypot(h);
        (c, s) = (f / above[j], h / above[j]);
        f = x * c + g * s;
        g = g * c - x * s;
        h = d[i] * s;
        let y = d[i] * c;
        now.turn(true, j, i, (c, s));
        d[j] = f.hypot(h);
        if d[j] != 0.0 {
            (c, s) = (f / d[j], h / d[j]);
        }
        f = c * g + s * y;
        x = c * y - s * g;
        now.turn(false, j, i, (c, s));
    }
    above[l] = 0.0;
    above[k] = f;
    d[k] = x;
}

/// A 2 × 2 matrix as a turn, a stretch along the axes, and another turn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TurnStretchTurn {
    /// First, turn by minus this angle. Column 1 of V points this way.
    pub angle_in: f64,
    /// Then, stretch x and y by the singular values.
    pub stretch: [f64; 2],
    /// Flip y if the matrix also mirrors.
    pub mirrored: bool,
    /// Last, turn by this angle. Column 1 of U points this way.
    pub angle_out: f64,
}

/// Splits a 2 × 2 matrix into a turn, a stretch and a turn with [`svd_econ`].
///
/// # Panics
///
/// Panics if `a` is not a 2 × 2 matrix.
pub fn turn_stretch_turn(a: &Matrix<f64>) -> TurnStretchTurn {
    assert_eq!((a.rows(), a.cols()), (2, 2), "A must be a 2 × 2 matrix");
    let svd = svd_econ(a);
    let (u, v) = (svd.u(), svd.v());
    // The sign of a pair (u, v) is free. Take the first v that points to the right, so that the
    // first turn is at most a quarter turn.
    let sign = if v.get(0, 0) < 0.0 { -1.0 } else { 1.0 };
    let determinant = a.get(0, 0) * a.get(1, 1) - a.get(0, 1) * a.get(1, 0);
    TurnStretchTurn {
        angle_in: (sign * v.get(1, 0)).atan2(sign * v.get(0, 0)),
        stretch: [svd.sigma().get(0), svd.sigma().get(1)],
        mirrored: determinant < 0.0,
        angle_out: (sign * u.get(1, 0)).atan2(sign * u.get(0, 0)),
    }
}
