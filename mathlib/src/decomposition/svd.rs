//! Singular Value Decomposition (SVD).
//!
//! SVD decomposes a matrix A (m×n) into: **A = U Σ V^T** where:
//! - **U** (m×m or m×k): Left singular vectors (orthonormal columns)
//! - **Σ** (diagonal): Singular values in descending order
//! - **V** (n×n or n×k): Right singular vectors (orthonormal columns)
//!
//! # Types
//!
//! - [`Svd`]: Full SVD with mutable decomposition via `decompose()`
//! - [`SvdEcon`]: Economical SVD via [`svd_econ`] (k = min(m, n) components)
//!
//! # Algorithm
//!
//! Uses the Golub-Reinsch algorithm with Householder bidiagonalization
//! followed by implicit QR iteration.
//!
//! # Example
//!
//! ```
//! use mathlib::{Matrix, svd_econ, Storage};
//!
//! let mut a = Matrix::<f64>::with_storage(3, 2, Storage::Column);
//! a.data_mut().copy_from_slice(&[1.0, 0.0, 0.0, 0.0, 2.0, 0.0]);
//! let svd = svd_econ(&a);
//! let u = svd.u();       // 3×2 matrix
//! let sigma = svd.sigma(); // 2-element vector
//! let v = svd.v();       // 2×2 matrix
//! ```
//!
//! # Applications
//!
//! - **Pseudoinverse**: Compute Moore-Penrose inverse
//! - **Low-rank approximation**: Truncate to k largest singular values
//! - **PCA**: Principal components are columns of V
//! - **Least squares**: Solve overdetermined systems

use crate::events::{debug, info, warn};
use crate::matrix::Matrix;
use crate::types::Storage;
use crate::vector::Vector;
use std::fmt;

fn sign_svd(a: f64, b: f64) -> f64 {
    if b > 0.0 { a.abs() } else { -a.abs() }
}

/// Applies a Givens rotation to columns `p` and `q` of `m`.
fn rotate_columns(m: &mut Matrix<f64>, p: usize, q: usize, c: f64, s: f64) {
    for row in 0..m.rows() {
        let (x, y) = (m.get(row, p), m.get(row, q));
        m.set(row, p, x * c + y * s);
        m.set(row, q, y * c - x * s);
    }
}

#[derive(Clone, Debug)]
pub struct Svd {
    u: Matrix<f64>,
    v: Matrix<f64>,
    sigma: Vector<f64>,
}

impl Svd {
    pub fn new(a: &Matrix<f64>) -> Self {
        let (nrows, ncols) = (a.rows(), a.cols());
        let mut u = Matrix::with_storage(nrows, ncols, Storage::Column);
        for i in 0..nrows {
            for j in 0..ncols {
                u.set(i, j, a.get(i, j));
            }
        }
        let mut v = Matrix::with_storage(ncols, ncols, Storage::Column);
        v.set_zero();
        for i in 0..ncols {
            v.set(i, i, 1.0);
        }
        let mut sigma = Vector::with_capacity(ncols);
        sigma.set_zero();
        for i in 0..ncols {
            sigma.set(i, 1.0);
        }
        Self { u, v, sigma }
    }

    /// Left singular vectors U.
    pub fn u(&self) -> &Matrix<f64> {
        &self.u
    }

    /// Right singular vectors V.
    pub fn v(&self) -> &Matrix<f64> {
        &self.v
    }

    /// Singular values sigma.
    pub fn sigma(&self) -> &Vector<f64> {
        &self.sigma
    }

    #[deprecated(since = "0.1.0", note = "use `u()` instead")]
    pub fn get_u(&self) -> &Matrix<f64> {
        self.u()
    }

    #[deprecated(since = "0.1.0", note = "use `v()` instead")]
    pub fn get_v(&self) -> &Matrix<f64> {
        self.v()
    }

    #[deprecated(since = "0.1.0", note = "use `sigma()` instead")]
    pub fn get_sigma(&self) -> &Vector<f64> {
        self.sigma()
    }

    #[allow(clippy::too_many_lines)]
    pub fn decompose(&mut self) {
        let ncols = self.u.cols();
        let nrows = self.u.rows();
        debug!(nrows, ncols, "svd decompose");
        let mut rv1 = Vector::with_capacity(ncols);
        rv1.set_zero();

        let mut g = 0.0f64;
        let mut scale = 0.0f64;
        let mut anorm = 0.0f64;

        for i in 0..ncols {
            let l = i + 1;
            rv1.set(i, scale * g);
            g = 0.0;
            scale = 0.0;
            if i < nrows {
                for k in i..nrows {
                    scale += self.u.get(k, i).abs();
                }
                if scale != 0.0 {
                    let mut s = 0.0;
                    for k in i..nrows {
                        let t = self.u.get(k, i) / scale;
                        self.u.set(k, i, t);
                        s += t * t;
                    }
                    let f = self.u.get(i, i);
                    g = -sign_svd(s.sqrt(), f);
                    let h = f * g - s;
                    self.u.set(i, i, f - g);
                    for j in l..ncols {
                        s = 0.0;
                        for k in i..nrows {
                            s += self.u.get(k, i) * self.u.get(k, j);
                        }
                        let f = s / h;
                        for k in i..nrows {
                            self.u.set(k, j, self.u.get(k, j) + f * self.u.get(k, i));
                        }
                    }
                    for k in i..nrows {
                        self.u.set(k, i, self.u.get(k, i) * scale);
                    }
                }
            }
            self.sigma.set(i, scale * g);
            g = 0.0;
            scale = 0.0;
            if i < nrows && i != ncols.saturating_sub(1) {
                for k in l..ncols {
                    scale += self.u.get(i, k).abs();
                }
                if scale != 0.0 {
                    let mut s = 0.0;
                    for k in l..ncols {
                        let t = self.u.get(i, k) / scale;
                        self.u.set(i, k, t);
                        s += t * t;
                    }
                    let f = self.u.get(i, l);
                    g = -sign_svd(s.sqrt(), f);
                    let h = f * g - s;
                    self.u.set(i, l, f - g);
                    for k in l..ncols {
                        rv1.set(k, self.u.get(i, k) / h);
                    }
                    for j in l..nrows {
                        s = 0.0;
                        for k in l..ncols {
                            s += self.u.get(j, k) * self.u.get(i, k);
                        }
                        for k in l..ncols {
                            self.u.set(j, k, self.u.get(j, k) + s * rv1.get(k));
                        }
                    }
                    for k in l..ncols {
                        self.u.set(i, k, self.u.get(i, k) * scale);
                    }
                }
            }
            let tmp = self.sigma.get(i).abs() + rv1.get(i).abs();
            anorm = anorm.max(tmp);
        }

        for i in (0..ncols).rev() {
            let l = i + 1;
            if i < ncols - 1 {
                if g != 0.0 {
                    for j in l..ncols {
                        self.v.set(j, i, (self.u.get(i, j) / self.u.get(i, l)) / g);
                    }
                    for j in l..ncols {
                        let mut s = 0.0;
                        for k in l..ncols {
                            s += self.u.get(i, k) * self.v.get(k, j);
                        }
                        for k in l..ncols {
                            self.v.set(k, j, self.v.get(k, j) + s * self.v.get(k, i));
                        }
                    }
                }
                for j in l..ncols {
                    self.v.set(i, j, 0.0);
                    self.v.set(j, i, 0.0);
                }
            }
            self.v.set(i, i, 1.0);
            g = rv1.get(i);
        }

        let min_rc = nrows.min(ncols);
        for i in (0..min_rc).rev() {
            let l = i + 1;
            g = self.sigma.get(i);
            for j in l..ncols {
                self.u.set(i, j, 0.0);
            }
            if g == 0.0 {
                for j in i..nrows {
                    self.u.set(j, i, 0.0);
                }
            } else {
                let g_inv = 1.0 / g;
                for j in l..ncols {
                    let mut s = 0.0;
                    for k in l..nrows {
                        s += self.u.get(k, i) * self.u.get(k, j);
                    }
                    let f = (s / self.u.get(i, i)) * g_inv;
                    for k in i..nrows {
                        self.u.set(k, j, self.u.get(k, j) + f * self.u.get(k, i));
                    }
                }
                for j in i..nrows {
                    self.u.set(j, i, self.u.get(j, i) * g_inv);
                }
            }
            self.u.set(i, i, self.u.get(i, i) + 1.0);
        }

        self.diagonalize(&mut rv1, anorm);
        self.reorder();
        info!("svd decompose ok");
    }

    /// Second phase of Golub–Reinsch: drives the superdiagonal `rv1` of the bidiagonal matrix to
    /// zero with implicitly shifted QR sweeps, which leaves the singular values in `sigma`.
    fn diagonalize(&mut self, rv1: &mut Vector<f64>, anorm: f64) {
        const MAX_SWEEPS: usize = 60;
        let tiny = f64::EPSILON * anorm;
        for k in (0..self.u.cols()).rev() {
            for sweep in 0..=MAX_SWEEPS {
                // Find the start `l` of the unreduced block that ends at `k`.
                let mut l = k;
                let mut cancel = false;
                while l > 0 && rv1.get(l).abs() > tiny {
                    if self.sigma.get(l - 1).abs() <= tiny {
                        cancel = true;
                        break;
                    }
                    l -= 1;
                }
                if cancel {
                    self.cancel_superdiagonal(rv1, l, k, tiny);
                }
                if l == k {
                    if self.sigma.get(k) < 0.0 {
                        self.sigma.set(k, -self.sigma.get(k));
                        for j in 0..self.v.rows() {
                            self.v.set(j, k, -self.v.get(j, k));
                        }
                    }
                    break;
                }
                if sweep == MAX_SWEEPS {
                    warn!(k, "svd: singular value did not converge");
                    break;
                }
                self.qr_sweep(rv1, l, k);
            }
        }
    }

    /// Zeroes `rv1[l]` when `sigma[l - 1]` vanished, so the problem splits into two blocks.
    fn cancel_superdiagonal(&mut self, rv1: &mut Vector<f64>, l: usize, k: usize, tiny: f64) {
        let (mut c, mut s) = (0.0, 1.0);
        for i in l..=k {
            let f = s * rv1.get(i);
            rv1.set(i, c * rv1.get(i));
            if f.abs() <= tiny {
                break;
            }
            let g = self.sigma.get(i);
            let h = f.hypot(g);
            self.sigma.set(i, h);
            c = g / h;
            s = -f / h;
            rotate_columns(&mut self.u, l - 1, i, c, s);
        }
    }

    /// One implicitly shifted QR sweep over the block `l..=k`.
    fn qr_sweep(&mut self, rv1: &mut Vector<f64>, l: usize, k: usize) {
        // Wilkinson-style shift from the bottom 2×2 minor.
        let z = self.sigma.get(k);
        let mut x = self.sigma.get(l);
        let y = self.sigma.get(k - 1);
        let (g, h) = (rv1.get(k - 1), rv1.get(k));
        let f = ((y - z) * (y + z) + (g - h) * (g + h)) / (2.0 * h * y);
        let g = f.hypot(1.0).copysign(f);
        let mut f = ((x - z) * (x + z) + h * (y / (f + g) - h)) / x;

        // Chase the bulge down the diagonal with alternating right and left rotations.
        let (mut c, mut s) = (1.0, 1.0);
        for j in l..k {
            let i = j + 1;
            let mut g = rv1.get(i);
            let mut y = self.sigma.get(i);
            let mut h = s * g;
            g *= c;
            let mut z = f.hypot(h);
            rv1.set(j, z);
            c = f / z;
            s = h / z;
            f = x * c + g * s;
            g = g * c - x * s;
            h = y * s;
            y *= c;
            rotate_columns(&mut self.v, j, i, c, s);
            z = f.hypot(h);
            self.sigma.set(j, z);
            if z != 0.0 {
                c = f / z;
                s = h / z;
            }
            f = c * g + s * y;
            x = c * y - s * g;
            rotate_columns(&mut self.u, j, i, c, s);
        }
        rv1.set(l, 0.0);
        rv1.set(k, f);
        self.sigma.set(k, x);
    }

    fn reorder(&mut self) {
        let ncols = self.u.cols();
        let nrows = self.u.rows();
        let mut inc = 1usize;
        while inc <= ncols {
            inc = inc * 3 + 1;
        }
        while inc > 1 {
            inc /= 3;
            for i in inc..ncols {
                let sw = self.sigma.get(i);
                let su: Vec<f64> = (0..nrows).map(|k| self.u.get(k, i)).collect();
                let sv: Vec<f64> = (0..ncols).map(|k| self.v.get(k, i)).collect();
                let mut j = i;
                while j >= inc && self.sigma.get(j - inc) < sw {
                    self.sigma.set(j, self.sigma.get(j - inc));
                    for k in 0..nrows {
                        self.u.set(k, j, self.u.get(k, j - inc));
                    }
                    for k in 0..ncols {
                        self.v.set(k, j, self.v.get(k, j - inc));
                    }
                    j -= inc;
                    if j < inc {
                        break;
                    }
                }
                self.sigma.set(j, sw);
                for (k, &v) in su.iter().enumerate() {
                    self.u.set(k, j, v);
                }
                for (k, &v) in sv.iter().enumerate() {
                    self.v.set(k, j, v);
                }
            }
        }
    }
}

/// Economical SVD: only the first k = min(m, n) singular values and corresponding columns of U and V.
#[derive(Clone, Debug)]
pub struct SvdEcon {
    u: Matrix<f64>,
    v: Matrix<f64>,
    sigma: Vector<f64>,
}

impl SvdEcon {
    /// U (m×k), V (n×k), sigma length k with k = min(m, n).
    pub fn u(&self) -> &Matrix<f64> {
        &self.u
    }

    pub fn v(&self) -> &Matrix<f64> {
        &self.v
    }

    pub fn sigma(&self) -> &Vector<f64> {
        &self.sigma
    }

    #[deprecated(since = "0.1.0", note = "use `u()` instead")]
    pub fn get_u(&self) -> &Matrix<f64> {
        self.u()
    }

    #[deprecated(since = "0.1.0", note = "use `v()` instead")]
    pub fn get_v(&self) -> &Matrix<f64> {
        self.v()
    }

    #[deprecated(since = "0.1.0", note = "use `sigma()` instead")]
    pub fn get_sigma(&self) -> &Vector<f64> {
        self.sigma()
    }

    /// Moore–Penrose pseudoinverse A⁺ from this SVD (Section 7.2.1).
    ///
    /// Returns the matrix A⁺ such that A A⁺ A ≈ A and A⁺ A A⁺ ≈ A⁺. Uses Σ⁺ with
    /// reciprocal of singular values; singular values below `tol` are treated as zero.
    /// If `tol` is `None`, uses `max(m, n) * ε * σ_max` with ε = 1e-15.
    #[must_use]
    pub fn pseudoinverse(&self, tol: Option<f64>) -> Matrix<f64> {
        pinv_from_svd(self, tol)
    }

    /// Low-rank approximation: reconstructs A_k = U_k Σ_k V_kᵀ (Section 7.2.2).
    ///
    /// Returns the matrix of rank at most `k` that best approximates A in the Frobenius norm.
    /// Panics if `k` is greater than the number of components in this SVD.
    #[must_use]
    pub fn reconstruct_rank(&self, k: usize) -> Matrix<f64> {
        let m = self.u.rows();
        let n = self.v.rows();
        let k_full = self.sigma.rows();
        assert!(k <= k_full, "k must be ≤ number of singular values");
        // A_k = U_k Σ_k V_kᵀ: (m×k) diag(σ) (k×n) = (m×n)
        let mut u_sigma = Matrix::with_storage(m, k, Storage::Column);
        for j in 0..k {
            let s = self.sigma.get(j);
            for i in 0..m {
                u_sigma.set(i, j, self.u.get(i, j) * s);
            }
        }
        let v_k = self.v.transpose(); // k_full×n; we use rows 0..k
        let mut out = Matrix::with_storage(m, n, Storage::Column);
        out.set_zero();
        for i in 0..m {
            for j in 0..n {
                let mut sum = 0.0_f64;
                for t in 0..k {
                    sum += u_sigma.get(i, t) * v_k.get(t, j);
                }
                out.set(i, j, sum);
            }
        }
        out
    }
}

/// Builds Moore–Penrose pseudoinverse from an economical SVD: A⁺ = V Σ⁺ Uᵀ.
fn pinv_from_svd(svd: &SvdEcon, tol: Option<f64>) -> Matrix<f64> {
    let (m, n) = (svd.u().rows(), svd.v().rows());
    let k = svd.sigma().rows();
    let sigma_max = if k > 0 { svd.sigma().get(0).abs() } else { 0.0 };
    let eps = 1e-15_f64;
    let tol = tol.unwrap_or_else(|| (m.max(n) as f64) * eps * sigma_max.max(eps));
    // Σ⁺: reciprocal of sigma where |sigma| > tol (SVD may store signed singular values)
    let mut v_sigma_plus = Matrix::with_storage(n, k, Storage::Column);
    for j in 0..k {
        let s = svd.sigma().get(j);
        let abs_s = s.abs();
        let inv = if abs_s > tol { 1.0 / s } else { 0.0 };
        for i in 0..n {
            v_sigma_plus.set(i, j, svd.v().get(i, j) * inv);
        }
    }
    // A⁺ = (V Σ⁺) Uᵀ: (n×k) * (k×m) = n×m
    let u_t = svd.u().transpose();
    let mut out = Matrix::with_storage(n, m, Storage::Column);
    v_sigma_plus.mul_into(&u_t, &mut out);
    out
}

/// Moore–Penrose pseudoinverse of A via SVD (Section 7.2.1).
///
/// Returns A⁺ such that A A⁺ A ≈ A. Uses economical SVD; small singular values
/// below a tolerance are zeroed for numerical stability.
#[must_use]
pub fn pinv(a: &Matrix<f64>) -> Matrix<f64> {
    let svd = svd_econ(a);
    pinv_from_svd(&svd, None)
}

/// Economical singular value decomposition: returns U (m×k), V (n×k), sigma (length k) with k = min(m, n).
pub fn svd_econ(a: &Matrix<f64>) -> SvdEcon {
    let rows = a.rows();
    let cols = a.cols();
    debug!(rows, cols, "svd_econ");
    let mut full = Svd::new(a);
    full.decompose();
    let (m, n) = (full.u().rows(), full.v().rows());
    let k = m.min(n);
    let mut u = Matrix::with_storage(m, k, Storage::Column);
    let mut v = Matrix::with_storage(n, k, Storage::Column);
    let mut sigma = Vector::with_capacity(k);
    sigma.set_zero();
    for j in 0..k {
        sigma.set(j, full.sigma().get(j));
        for i in 0..m {
            u.set(i, j, full.u().get(i, j));
        }
        for i in 0..n {
            v.set(i, j, full.v().get(i, j));
        }
    }
    SvdEcon { u, v, sigma }
}

impl fmt::Display for Svd {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Svd U={}x{} V={}x{} sigma len={}",
            self.u.rows(),
            self.u.cols(),
            self.v.rows(),
            self.v.cols(),
            self.sigma.rows()
        )
    }
}

#[cfg(feature = "serde")]
impl serde::Serialize for Svd {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeStruct;
        let mut s = serializer.serialize_struct("Svd", 3)?;
        s.serialize_field("u", &self.u)?;
        s.serialize_field("v", &self.v)?;
        s.serialize_field("sigma", &self.sigma)?;
        s.end()
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for Svd {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(serde::Deserialize)]
        struct SvdDe {
            u: Matrix<f64>,
            v: Matrix<f64>,
            sigma: Vector<f64>,
        }
        let d = SvdDe::deserialize(deserializer)?;
        Ok(Svd {
            u: d.u,
            v: d.v,
            sigma: d.sigma,
        })
    }
}

#[cfg(feature = "serde")]
impl serde::Serialize for SvdEcon {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeStruct;
        let mut s = serializer.serialize_struct("SvdEcon", 3)?;
        s.serialize_field("u", &self.u)?;
        s.serialize_field("v", &self.v)?;
        s.serialize_field("sigma", &self.sigma)?;
        s.end()
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for SvdEcon {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(serde::Deserialize)]
        struct SvdEconDe {
            u: Matrix<f64>,
            v: Matrix<f64>,
            sigma: Vector<f64>,
        }
        let d = SvdEconDe::deserialize(deserializer)?;
        Ok(SvdEcon {
            u: d.u,
            v: d.v,
            sigma: d.sigma,
        })
    }
}
