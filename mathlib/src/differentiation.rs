//! The slope of a function from its values.
//!
//! A difference quotient has two errors that pull in opposite directions. A large step `h` cuts off
//! the bend of the curve (**truncation**). A small step subtracts two numbers that are almost equal,
//! so that their rounding errors remain (**cancellation**), divided by a tiny h.
//!
//! | Formula | Truncation | Best h, about |
//! |---|---|---|
//! | [`diff_forward`], [`diff_backward`] | h | ε^(1/2) ≈ 1e-8 |
//! | [`diff_central`] | h² | ε^(1/3) ≈ 6e-6 |
//! | [`diff_richardson`] | h⁴ | ε^(1/5) ≈ 7e-4 |
//!
//! Measured values have errors that are much larger than rounding. For those there is
//! [`fitted_slopes`], which fits a line through several neighbors.
//!
//! References: W. H. Press et al., "Numerical Recipes", 3rd edition, Cambridge 2007, chapter 5.7;
//! A. Savitzky and M. J. E. Golay, "Smoothing and Differentiation of Data by Simplified Least
//! Squares Procedures", Analytical Chemistry 36(8), 1964, <https://doi.org/10.1021/ac60214a047>.

/// Default step size for finite differences: h = ε^(1/3) * max(|x|, 1).
#[must_use]
pub fn default_step(x: f64) -> f64 {
    f64::EPSILON.cbrt() * x.abs().max(1.0)
}

/// Forward difference: f'(x) ≈ (f(x + h) - f(x)) / h.
#[must_use]
pub fn diff_forward<F>(f: F, x: f64, h: f64) -> f64
where
    F: Fn(f64) -> f64,
{
    (f(x + h) - f(x)) / h
}

/// Backward difference: f'(x) ≈ (f(x) - f(x - h)) / h.
#[must_use]
pub fn diff_backward<F>(f: F, x: f64, h: f64) -> f64
where
    F: Fn(f64) -> f64,
{
    (f(x) - f(x - h)) / h
}

/// Central difference: f'(x) ≈ (f(x + h) - f(x - h)) / (2h).
#[must_use]
pub fn diff_central<F>(f: F, x: f64, h: f64) -> f64
where
    F: Fn(f64) -> f64,
{
    (f(x + h) - f(x - h)) / (2.0 * h)
}

/// Richardson extrapolation: two central differences, with steps h and h/2.
///
/// The error of the central difference shrinks to a quarter when the step is halved. So the two
/// results tell what the error is, and it can be taken off: f'(x) ≈ (4 D(h/2) - D(h)) / 3.
///
/// Reference: L. F. Richardson, "The Approximate Arithmetical Solution by Finite Differences of
/// Physical Problems", Philosophical Transactions A 210, 1911,
/// <https://doi.org/10.1098/rsta.1911.0009>.
///
/// # Examples
///
/// ```
/// use mathlib::{diff_central, diff_richardson};
///
/// let exact = 1.0_f64.cos();
/// assert!((diff_central(f64::sin, 1.0, 0.1) - exact).abs() > 8e-4);
/// assert!((diff_richardson(f64::sin, 1.0, 0.1) - exact).abs() < 2e-7);
/// ```
#[must_use]
pub fn diff_richardson<F>(f: F, x: f64, h: f64) -> f64
where
    F: Fn(f64) -> f64,
{
    let wide = diff_central(&f, x, h);
    let narrow = diff_central(&f, x, h / 2.0);
    (4.0 * narrow - wide) / 3.0
}

/// Second derivative (central): f''(x) ≈ (f(x + h) - 2f(x) + f(x - h)) / h².
#[must_use]
pub fn diff2_central<F>(f: F, x: f64, h: f64) -> f64
where
    F: Fn(f64) -> f64,
{
    (f(x + h) - 2.0 * f(x) + f(x - h)) / (h * h)
}

/// Slope at each measured point: the line that fits best through the point and `reach` neighbors on
/// each side (least squares). With `reach` 1 and equal distances this is the central difference.
///
/// More neighbors average the noise away, but also flatten quick changes. At the ends, only the
/// neighbors that exist count.
///
/// # Panics
///
/// Panics if `t` and `y` differ in length or `reach` is 0.
///
/// # Examples
///
/// ```
/// use mathlib::fitted_slopes;
///
/// let slopes = fitted_slopes(&[0.0, 1.0, 2.0, 3.0], &[0.0, 2.0, 4.0, 6.0], 1);
/// assert_eq!(slopes, [2.0; 4]);
/// ```
#[must_use]
pub fn fitted_slopes(t: &[f64], y: &[f64], reach: usize) -> Vec<f64> {
    assert_eq!(t.len(), y.len(), "each time needs one value");
    assert!(reach >= 1, "a slope needs neighbors");
    (0..t.len())
        .map(|i| {
            let window = i.saturating_sub(reach)..(i + reach + 1).min(t.len());
            line_slope(&t[window.clone()], &y[window])
        })
        .collect()
}

/// Slope of the line that fits best through the points.
fn line_slope(t: &[f64], y: &[f64]) -> f64 {
    let count = t.len() as f64;
    let center = t.iter().sum::<f64>() / count;
    let height = y.iter().sum::<f64>() / count;
    let (mut above, mut below) = (0.0, 0.0);
    for (&t, &y) in t.iter().zip(y) {
        above += (t - center) * (y - height);
        below += (t - center).powi(2);
    }
    above / below
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diff_central_x_squared() {
        let f = |x: f64| x * x;
        let h = 2.0_f64.powi(-17); // power-of-2 step avoids decimal repr issues
        let df = diff_central(f, 2.0, h);
        assert!((df - 4.0).abs() < 1e-8, "df = {}, expected 4.0", df);
    }

    #[test]
    fn diff2_central_x_squared() {
        let f = |x: f64| x * x;
        let h = 2.0_f64.powi(-17);
        let d2f = diff2_central(f, 2.0, h);
        assert!((d2f - 2.0).abs() < 1e-8, "d2f = {}, expected 2.0", d2f);
    }
}
