//! Finding `x` with f(x) = 0, in one dimension.
//!
//! | Method | Needs | Correct digits per step |
//! |---|---|---|
//! | [`bisection`] | two places where f has different signs | 0.3, always |
//! | [`secant`] | two guesses | grows by a factor of 1.6 near the root |
//! | [`newton_1d`] | one guess and the slope f' | doubles near the root |
//! | [`brent`] | two places where f has different signs | like the secant method, never lost |
//!
//! Each method also exists with the ending `_steps`. That version reports every [`RootStep`] to a
//! function, for example to draw it.
//!
//! References: R. P. Brent, "Algorithms for Minimization without Derivatives", Prentice-Hall 1973,
//! chapter 4; W. H. Press et al., "Numerical Recipes", 3rd edition, Cambridge 2007, chapter 9.

#![expect(
    clippy::float_cmp,
    reason = "a search ends when no number is left between two places, which only `==` can tell"
)]

/// Result of a root-finding algorithm.
#[derive(Clone, Debug)]
pub struct RootResult {
    /// Approximate root.
    pub x: f64,
    /// Function value at x (should be near zero).
    pub fx: f64,
    /// Number of steps, each with one new place where f was computed.
    pub iterations: u32,
    /// Whether the algorithm converged.
    pub converged: bool,
}

/// How a step chose its new place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepKind {
    /// The middle between two places.
    Middle,
    /// Where the line through two points of the curve crosses zero.
    Secant,
    /// Where the tangent crosses zero.
    Tangent,
    /// Where a sideways parabola through three points crosses zero.
    Parabola,
}

/// One step of a root-finding algorithm.
#[derive(Clone, Copy, Debug)]
pub struct RootStep {
    /// The new place.
    pub x: f64,
    /// f at the new place.
    pub fx: f64,
    /// How the place was chosen.
    pub kind: StepKind,
    /// The two places that the choice was based on. For [`StepKind::Tangent`] both are the place
    /// of the tangent. For the methods with a bracket, the root is between them.
    pub from: [f64; 2],
}

/// The most steps of [`bisection`]. More halvings than this are not possible with `f64`.
const MAX_HALVINGS: usize = 2200;

/// Bisection: find a root of `f` in `[a, b]` assuming f(a) and f(b) have different signs.
///
/// Returns a point `x` in the bracket with `|b - a| <= tol`, or `None` if the bracket is invalid.
#[must_use]
pub fn bisection<F>(f: F, a: f64, b: f64, tol: f64) -> Option<f64>
where
    F: Fn(f64) -> f64,
{
    let result = bisection_steps(f, a, b, tol, MAX_HALVINGS, |_| {});
    result.converged.then_some(result.x)
}

/// [`bisection`] with at most `max_iter` steps. `seen` is called with each of them.
pub fn bisection_steps<F>(
    f: F,
    mut a: f64,
    mut b: f64,
    tol: f64,
    max_iter: usize,
    mut seen: impl FnMut(RootStep),
) -> RootResult
where
    F: Fn(f64) -> f64,
{
    let (fa, fb) = (f(a), f(b));
    if let Some(done) = end_of_bracket(a, fa, b, fb) {
        return done;
    }
    let mut steps = 0;
    while (b - a).abs() > tol && steps < max_iter {
        let middle = a + (b - a) / 2.0;
        // The bracket has no number between its ends any more.
        if middle == a || middle == b {
            break;
        }
        let fx = f(middle);
        steps += 1;
        seen(RootStep {
            x: middle,
            fx,
            kind: StepKind::Middle,
            from: [a, b],
        });
        if fx == 0.0 {
            return found(middle, fx, steps, true);
        }
        if same_side(fa, fx) {
            a = middle;
        } else {
            b = middle;
        }
    }
    let x = a + (b - a) / 2.0;
    let narrow = (b - a).abs() <= tol || x == a || x == b;
    found(x, f(x), steps, narrow)
}

/// Newton's method in one variable: solve f(x) = 0 given derivative `df`.
///
/// Returns `x` as soon as |f(x)| < tol, or when a step is too small to change `x`: then no number
/// next to it is better, but |f(x)| can still be above `tol`. Returns `None` if neither happens
/// within `max_iters` steps, or if the tangent is flat.
#[must_use]
pub fn newton_1d<F, D>(f: F, df: D, x0: f64, tol: f64, max_iters: usize) -> Option<f64>
where
    F: Fn(f64) -> f64,
    D: Fn(f64) -> f64,
{
    let result = newton_steps(f, df, x0, tol, max_iters, |_| {});
    result.converged.then_some(result.x)
}

/// [`newton_1d`] with a report. `seen` is called with each step.
pub fn newton_steps<F, D>(
    f: F,
    df: D,
    x0: f64,
    tol: f64,
    max_iter: usize,
    mut seen: impl FnMut(RootStep),
) -> RootResult
where
    F: Fn(f64) -> f64,
    D: Fn(f64) -> f64,
{
    let (mut x, mut fx) = (x0, f(x0));
    for step in 0..max_iter {
        if fx.abs() < tol || fx == 0.0 {
            return found(x, fx, step, true);
        }
        let slope = df(x);
        let next = x - fx / slope;
        // A flat tangent never crosses zero, and a place outside of f has no value.
        if slope.abs() < 1e-15 || !next.is_finite() {
            return found(x, fx, step, false);
        }
        let before = x;
        (x, fx) = (next, f(next));
        seen(RootStep {
            x,
            fx,
            kind: StepKind::Tangent,
            from: [before; 2],
        });
        // The step was too small to change the number: this is as close as it gets.
        if x == before {
            return found(x, fx, step + 1, true);
        }
    }
    found(x, fx, max_iter, fx.abs() < tol)
}

/// Secant method: find root of f using two initial guesses x0, x1 (no derivative).
///
/// It has converged when |f(x)| <= tol, or when a step is too small to change `x`. In the second
/// case |f(x)| can still be above `tol`, see `fx` of the result.
#[must_use]
pub fn secant<F>(f: F, x0: f64, x1: f64, tol: f64, max_iter: usize) -> RootResult
where
    F: Fn(f64) -> f64,
{
    secant_steps(f, x0, x1, tol, max_iter, |_| {})
}

/// [`secant`] with a report. `seen` is called with each step.
pub fn secant_steps<F>(
    f: F,
    x0: f64,
    x1: f64,
    tol: f64,
    max_iter: usize,
    mut seen: impl FnMut(RootStep),
) -> RootResult
where
    F: Fn(f64) -> f64,
{
    let (mut before, mut f_before) = (x0, f(x0));
    let (mut x, mut fx) = (x1, f(x1));
    for step in 0..max_iter {
        if fx.abs() <= tol {
            return found(x, fx, step, true);
        }
        let next = x - fx * (x - before) / (fx - f_before);
        // Both places have the same height, so the line through them never crosses zero.
        if !next.is_finite() {
            return found(x, fx, step, false);
        }
        let from = [before, x];
        (before, f_before) = (x, fx);
        (x, fx) = (next, f(next));
        seen(RootStep {
            x,
            fx,
            kind: StepKind::Secant,
            from,
        });
        if x == before {
            return found(x, fx, step + 1, true);
        }
    }
    found(x, fx, max_iter, fx.abs() <= tol)
}

/// Brent's method: robust hybrid combining bisection, secant, and inverse quadratic interpolation.
///
/// Finds a root of f in [a, b], where f(a) and f(b) have different signs, up to about `tol`. With
/// `tol = 0` it goes on until neighboring numbers are reached.
#[must_use]
pub fn brent<F>(f: F, a: f64, b: f64, tol: f64, max_iter: usize) -> RootResult
where
    F: Fn(f64) -> f64,
{
    brent_steps(f, a, b, tol, max_iter, |_| {})
}

/// [`brent`] with a report. `seen` is called with each step.
pub fn brent_steps<F>(
    f: F,
    a: f64,
    b: f64,
    tol: f64,
    max_iter: usize,
    mut seen: impl FnMut(RootStep),
) -> RootResult
where
    F: Fn(f64) -> f64,
{
    // `b` is the best place so far, `a` the one before it, and the root is between `b` and `c`.
    let (mut a, mut fa) = (a, f(a));
    let (mut b, mut fb) = (b, f(b));
    if let Some(done) = end_of_bracket(a, fa, b, fb) {
        return done;
    }
    let (mut c, mut fc) = (a, fa);
    // Length of the last move, and of the one before it.
    let mut last = b - a;
    let mut earlier = last;
    for step in 0..max_iter {
        if same_side(fb, fc) {
            (c, fc) = (a, fa);
            last = b - a;
            earlier = last;
        }
        if fc.abs() < fb.abs() {
            (a, b, c) = (b, c, b);
            (fa, fb, fc) = (fb, fc, fb);
        }
        let close = 2.0 * f64::EPSILON * b.abs() + 0.5 * tol;
        let half = 0.5 * (c - b);
        if half.abs() <= close || fb == 0.0 {
            return found(b, fb, step, true);
        }
        let mut kind = StepKind::Middle;
        let mut next = half;
        if earlier.abs() >= close && fa.abs() > fb.abs() {
            let (guess, guess_kind) = interpolate([a, b, c], [fa, fb, fc]);
            // Only accept a guess inside the bracket that shrinks faster than halving.
            let inside = guess * half > 0.0 && guess.abs() < 1.5 * half.abs() - 0.5 * close;
            if inside && guess.abs() < 0.5 * earlier.abs() {
                (next, kind) = (guess, guess_kind);
            }
        }
        (earlier, last) = if kind == StepKind::Middle {
            (half, half)
        } else {
            (last, next)
        };
        let from = [b, c];
        (a, fa) = (b, fb);
        b += if next.abs() > close {
            next
        } else {
            close.max(f64::MIN_POSITIVE).copysign(half)
        };
        fb = f(b);
        seen(RootStep {
            x: b,
            fx: fb,
            kind,
            from,
        });
    }
    found(b, fb, max_iter, false)
}

/// Pieces of `[a, b]` in which f changes its sign, found by looking at `n` + 1 places.
///
/// Each piece is a valid start for [`bisection`] and [`brent`]. A root right between two pieces
/// belongs to the left one, and a root at `a` to the first. Two roots in the same piece stay unseen,
/// and a pole also changes the sign.
///
/// # Examples
///
/// ```
/// use mathlib::rootfinding::brackets;
///
/// assert_eq!(brackets(|x| x * x - 2.0, -2.0, 2.0, 4), [[-2.0, -1.0], [1.0, 2.0]]);
/// ```
#[must_use]
pub fn brackets<F>(f: F, a: f64, b: f64, n: usize) -> Vec<[f64; 2]>
where
    F: Fn(f64) -> f64,
{
    let place = |i: usize| a + (b - a) * i as f64 / n as f64;
    let mut out = Vec::new();
    let mut before = f(a);
    for i in 1..=n {
        let value = f(place(i));
        let root = if before == 0.0 {
            i == 1
        } else {
            value == 0.0 || !same_side(before, value)
        };
        if before.is_finite() && value.is_finite() && root {
            out.push([place(i - 1), place(i)]);
        }
        before = value;
    }
    out
}

/// How far to go from `b` to where the curve through the points crosses zero: a sideways parabola
/// through three points, or a line if `a` and `c` are the same place.
fn interpolate([a, b, c]: [f64; 3], [fa, fb, fc]: [f64; 3]) -> (f64, StepKind) {
    let s = fb / fa;
    if a == c {
        return (-(c - b) * s / (1.0 - s), StepKind::Secant);
    }
    let (q, r) = (fa / fc, fb / fc);
    let above = s * ((c - b) * q * (q - r) - (b - a) * (r - 1.0));
    let below = (q - 1.0) * (r - 1.0) * (s - 1.0);
    (-above / below, StepKind::Parabola)
}

/// The answer if an end of the bracket is the root already, or if there is no change of sign.
fn end_of_bracket(a: f64, fa: f64, b: f64, fb: f64) -> Option<RootResult> {
    if fa == 0.0 {
        return Some(found(a, fa, 0, true));
    }
    if fb == 0.0 {
        return Some(found(b, fb, 0, true));
    }
    let valid = fa.is_finite() && fb.is_finite() && !same_side(fa, fb);
    (!valid).then(|| found(a, fa, 0, false))
}

/// Whether two values are on the same side of zero. A product of tiny values would become zero.
fn same_side(p: f64, q: f64) -> bool {
    (p > 0.0) == (q > 0.0)
}

fn found(x: f64, fx: f64, steps: usize, converged: bool) -> RootResult {
    RootResult {
        x,
        fx,
        iterations: u32::try_from(steps).unwrap_or(u32::MAX),
        converged,
    }
}
