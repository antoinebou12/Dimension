//! Integration in one dimension: the area under f(x) from a to b.
//!
//! | Rule | Idea | Error for a smooth f with n places |
//! |---|---|---|
//! | [`trapezoidal`] | straight lines from place to place | 1/n² |
//! | [`simpson`] | parabolas through three places | 1/n⁴ |
//! | [`gauss_legendre`] | the n best places | exact for polynomials up to degree 2n - 1 |
//! | [`adaptive_simpson`] | more places where the curve bends | follows the tolerance |
//!
//! [`trapezoidal_samples`] adds up measured points instead of a formula.
//!
//! References: G. H. Golub and J. H. Welsch, "Calculation of Gauss Quadrature Rules", Mathematics of
//! Computation 23, 1969, <https://doi.org/10.1090/S0025-5718-69-99647-1>; J. N. Lyness, "Notes on
//! the Adaptive Simpson Quadrature Routine", Journal of the ACM 16(3), 1969,
//! <https://doi.org/10.1145/321526.321537>.

/// Trapezoidal rule: approximate ∫_a^b f(x) dx with `n` points (n ≥ 2).
#[must_use]
pub fn trapezoidal<F>(f: F, a: f64, b: f64, n: usize) -> f64
where
    F: Fn(f64) -> f64,
{
    assert!(n >= 2);
    let h = (b - a) / (n - 1) as f64;
    let mut sum = 0.5 * (f(a) + f(b));
    for i in 1..(n - 1) {
        sum += f(a + i as f64 * h);
    }
    sum * h
}

/// Trapezoidal rule for measured points, which may have different distances. Zero for fewer than
/// two points.
///
/// # Panics
///
/// Panics if `x` and `y` differ in length.
#[must_use]
pub fn trapezoidal_samples(x: &[f64], y: &[f64]) -> f64 {
    assert_eq!(x.len(), y.len(), "each x needs one y");
    x.windows(2)
        .zip(y.windows(2))
        .map(|(x, y)| (x[1] - x[0]) * (y[0] + y[1]) / 2.0)
        .sum()
}

/// Composite Simpson's rule: approximate ∫_a^b f(x) dx with `n` subintervals (n even, n ≥ 2).
#[must_use]
pub fn simpson<F>(f: F, a: f64, b: f64, n: usize) -> f64
where
    F: Fn(f64) -> f64,
{
    assert!(n >= 2 && n.is_multiple_of(2));
    let h = (b - a) / n as f64;
    let mut sum = f(a) + f(b);
    for i in 1..n {
        let x = a + i as f64 * h;
        let w = if i % 2 == 0 { 2.0 } else { 4.0 };
        sum += w * f(x);
    }
    sum * (h / 3.0)
}

/// Gauss–Legendre quadrature: approximate ∫_a^b f(x) dx with the n-point rule (n ≥ 1).
///
/// Computes the rule with [`gauss_legendre_rule`] each time. To integrate many functions, call that
/// once and reuse it.
///
/// # Panics
///
/// Panics if `n` is 0.
#[must_use]
pub fn gauss_legendre<F>(f: F, a: f64, b: f64, n: usize) -> f64
where
    F: Fn(f64) -> f64,
{
    let (nodes, weights) = gauss_legendre_rule(n);
    let scale = (b - a) / 2.0;
    let shift = f64::midpoint(a, b);
    let mut sum = 0.0;
    for (&node, &weight) in nodes.iter().zip(weights.iter()) {
        sum += weight * f(shift + scale * node);
    }
    sum * scale
}

/// Places and weights of the n-point Gauss–Legendre rule on [-1, 1].
///
/// The places are the roots of the Legendre polynomial of degree n, found with Newton's method.
///
/// # Panics
///
/// Panics if `n` is 0.
#[must_use]
pub fn gauss_legendre_rule(n: usize) -> (Vec<f64>, Vec<f64>) {
    assert!(n >= 1, "a rule needs at least one place");
    let mut nodes = vec![0.0; n];
    let mut weights = vec![0.0; n];
    for i in 0..n.div_ceil(2) {
        let guess = std::f64::consts::PI * (i as f64 + 0.75) / (n as f64 + 0.5);
        let mut x = guess.cos();
        for _ in 0..100 {
            let (value, slope) = legendre(n, x);
            let step = value / slope;
            x -= step;
            if step.abs() < 1e-15 {
                break;
            }
        }
        // The middle place of an odd rule is exactly zero.
        if 2 * i + 1 == n {
            x = 0.0;
        }
        let (_, slope) = legendre(n, x);
        let weight = 2.0 / ((1.0 - x * x) * slope * slope);
        // The rule is symmetric.
        (nodes[i], nodes[n - 1 - i]) = (-x, x);
        (weights[i], weights[n - 1 - i]) = (weight, weight);
    }
    (nodes, weights)
}

/// Value and slope of the Legendre polynomial of degree `n` at `x`, which is not 1 or -1.
fn legendre(n: usize, x: f64) -> (f64, f64) {
    let (mut before, mut value) = (1.0, x);
    for k in 2..=n {
        let k = k as f64;
        (before, value) = (
            value,
            ((2.0 * k - 1.0) * x * value - (k - 1.0) * before) / k,
        );
    }
    (value, n as f64 * (x * value - before) / (x * x - 1.0))
}

/// Result of [`adaptive_simpson`].
#[derive(Clone, Debug)]
pub struct AdaptiveIntegral {
    /// The integral.
    pub value: f64,
    /// Sum of the estimated errors of all pieces.
    pub error: f64,
    /// How often f was computed.
    pub evaluations: usize,
    /// The pieces from left to right, each with its start and end.
    pub pieces: Vec<[f64; 2]>,
    /// False if `max_evaluations` was reached before the tolerance.
    pub converged: bool,
}

/// Simpson's rule that halves a piece until it is good enough, so the places gather where the
/// curve bends.
///
/// For each piece, the rule over the whole is compared with the rule over its two halves. A
/// fifteenth of the difference estimates the error of the halves, which is then taken off
/// (Richardson extrapolation).
///
/// The error is only an estimate. A narrow peak between the first places stays unseen.
///
/// # Examples
///
/// ```
/// use mathlib::quadrature::adaptive_simpson;
///
/// let area = adaptive_simpson(f64::sqrt, 0.0, 1.0, 1e-8, 10_000);
/// assert!(area.converged && (area.value - 2.0 / 3.0).abs() < 1e-8);
/// ```
#[must_use]
pub fn adaptive_simpson<F>(
    f: F,
    a: f64,
    b: f64,
    tol: f64,
    max_evaluations: usize,
) -> AdaptiveIntegral
where
    F: Fn(f64) -> f64,
{
    let first = Piece::new(a, b, [f(a), f(f64::midpoint(a, b)), f(b)], tol);
    let mut result = AdaptiveIntegral {
        value: 0.0,
        error: 0.0,
        evaluations: 3,
        pieces: Vec::new(),
        converged: true,
    };
    // Pieces that wait, the leftmost one on top.
    let mut waiting = vec![first];
    while let Some(piece) = waiting.pop() {
        let [left, right] = piece.halve(&f);
        result.evaluations += 2;
        let change = left.simpson + right.simpson - piece.simpson;
        let good = change.abs() <= 15.0 * piece.tol;
        // Neighboring numbers cannot be split further.
        let tiny = left.b <= left.a || right.b <= right.a;
        let budget = result.evaluations + 2 * waiting.len() + 4 <= max_evaluations;
        if good || tiny || !budget {
            result.converged &= good;
            result.value += left.simpson + right.simpson + change / 15.0;
            result.error += change.abs() / 15.0;
            result.pieces.push([piece.a, piece.b]);
        } else {
            waiting.push(right);
            waiting.push(left);
        }
    }
    result
}

/// A piece of the interval with f at its start, middle and end.
struct Piece {
    a: f64,
    b: f64,
    f: [f64; 3],
    simpson: f64,
    tol: f64,
}

impl Piece {
    fn new(a: f64, b: f64, f: [f64; 3], tol: f64) -> Self {
        let simpson = (b - a) / 6.0 * (f[0] + 4.0 * f[1] + f[2]);
        Self {
            a,
            b,
            f,
            simpson,
            tol,
        }
    }

    fn halve(&self, f: impl Fn(f64) -> f64) -> [Self; 2] {
        let middle = f64::midpoint(self.a, self.b);
        let [start, center, end] = self.f;
        let half = |a: f64, b: f64, fa: f64, fb: f64| {
            Self::new(a, b, [fa, f(f64::midpoint(a, b)), fb], self.tol / 2.0)
        };
        [
            half(self.a, middle, start, center),
            half(middle, self.b, center, end),
        ]
    }
}
