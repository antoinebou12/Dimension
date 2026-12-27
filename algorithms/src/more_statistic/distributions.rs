//! Random numbers from five distributions, and two distributions as functions.
//!
//! Every sampler turns even random numbers from [`Pcg32`] into numbers of another shape with a
//! formula of one or two lines. The normal and the Student t distribution also come as density,
//! as cumulative distribution function (the chance of a value up to `x`) and as quantile (its
//! inverse), which statistics needs for its intervals and tests.

use super::Pcg32;
use std::f64::consts::{PI, TAU};

/// A number between `low` and `high`, all equally likely.
#[inline]
pub fn uniform(random: &mut Pcg32, low: f64, high: f64) -> f64 {
    low + (high - low) * random.unit()
}

/// A number from the normal distribution, the bell curve.
///
/// Box and Muller (1958): the angle and the distance of a point from a round bell in 2D are
/// independent, and both have a simple formula. The function returns one of its two coordinates.
///
/// # Examples
///
/// ```
/// use algorithms::more_statistic::{distributions::normal, Pcg32};
///
/// let mut random = Pcg32::new(1);
/// let near = (0..1000).filter(|_| normal(&mut random, 0.0, 1.0).abs() < 1.0);
/// assert!((650..720).contains(&near.count())); // about 68%
/// ```
#[inline]
pub fn normal(random: &mut Pcg32, mean: f64, deviation: f64) -> f64 {
    let distance = (-2.0 * (1.0 - random.unit()).ln()).sqrt();
    mean + deviation * distance * (TAU * random.unit()).cos()
}

/// The time until the next event, if events happen `rate` times per unit of time on average.
///
/// The share of times that are longer than x is e⁻ʳᵃᵗᵉ·ˣ. Solving this for x turns an even random
/// number into an exponential one.
#[inline]
pub fn exponential(random: &mut Pcg32, rate: f64) -> f64 {
    -(1.0 - random.unit()).ln() / rate
}

/// The number of events in one unit of time, if there are `mean` events on average.
///
/// The function plays the events one after the other, so its work grows with the mean. For
/// thousands of events, a [`normal`] number with the variance `mean` is as good.
///
/// # Panics
///
/// If `mean` is not a finite number of at least 0.
pub fn poisson(random: &mut Pcg32, mean: f64) -> u32 {
    assert!(mean.is_finite() && mean >= 0.0, "no such mean: {mean}");
    let mut events = 0;
    let mut time = exponential(random, mean);
    while time < 1.0 {
        events += 1;
        time += exponential(random, mean);
    }
    events
}

/// The number of successes in `tries` independent tries with the same chance.
///
/// Instead of trying each time, the function jumps from success to success. The length of a jump
/// has the geometric distribution. So the work grows with the number of successes, and never
/// covers more than half of the tries.
///
/// # Panics
///
/// If `chance` is not between 0 and 1.
pub fn binomial(random: &mut Pcg32, tries: u32, chance: f64) -> u32 {
    assert!((0.0..=1.0).contains(&chance), "no such chance: {chance}");
    if chance > 0.5 {
        return tries - binomial(random, tries, 1.0 - chance);
    }
    if chance == 0.0 {
        return 0;
    }
    let of_failure = (-chance).ln_1p();
    let mut successes = 0;
    let mut at = 0.0;
    loop {
        at += ((1.0 - random.unit()).ln() / of_failure).floor() + 1.0;
        if at > f64::from(tries) {
            return successes;
        }
        successes += 1;
    }
}

/// Height of the bell curve with mean 0 and standard deviation 1.
#[inline]
#[must_use]
pub fn normal_density(x: f64) -> f64 {
    (-0.5 * x * x).exp() / TAU.sqrt()
}

/// Chance that a normal number with mean 0 and standard deviation 1 is less than `x`.
///
/// Marsaglia (2004): a power series near the middle, and a continued fraction in the tails. The
/// relative error stays below 10⁻¹³, also for tiny chances.
///
/// # Examples
///
/// ```
/// use algorithms::more_statistic::distributions::normal_cdf;
///
/// assert_eq!(normal_cdf(0.0), 0.5);
/// assert!((normal_cdf(1.0) - 0.841_344_746_068_543).abs() < 1e-14);
/// ```
#[must_use]
pub fn normal_cdf(x: f64) -> f64 {
    if x < 0.0 {
        normal_tail(-x)
    } else {
        1.0 - normal_tail(x)
    }
}

/// Chance of a value above `x`, for `x` ≥ 0.
fn normal_tail(x: f64) -> f64 {
    if x < 2.5 {
        // x + x³/3 + x⁵/(3·5) + x⁷/(3·5·7) + …
        let (mut term, mut sum, mut odd) = (x, x, 1.0);
        while term > 1e-17 * sum {
            odd += 2.0;
            term *= x * x / odd;
            sum += term;
        }
        0.5 - normal_density(x) * sum
    } else {
        // 1/(x + 1/(x + 2/(x + 3/(x + …)))), from the inside out.
        let inner = (1..=150).rev().fold(x, |f, k| x + f64::from(k) / f);
        normal_density(x) / inner
    }
}

/// The value that a normal number stays below with this chance: the inverse of [`normal_cdf`].
///
/// Starts with the rational approximation of Acklam (2003), which has a relative error of
/// 1.15 · 10⁻⁹, and improves it to about 10⁻¹⁵ with one step of Newton's method. Returns infinity
/// for the chances 0 and 1, and NaN outside of them.
///
/// # Examples
///
/// ```
/// use algorithms::more_statistic::distributions::normal_quantile;
///
/// // 95% of all values lie within 1.96 standard deviations.
/// assert!((normal_quantile(0.975) - 1.959_963_984_540_054).abs() < 1e-14);
/// ```
#[must_use]
pub fn normal_quantile(chance: f64) -> f64 {
    if chance > 0.5 {
        return -normal_quantile(1.0 - chance);
    }
    if chance <= 0.0 || chance.is_nan() {
        return if chance == 0.0 {
            f64::NEG_INFINITY
        } else {
            f64::NAN
        };
    }
    let polynomial = |factors: &[f64], x: f64| factors.iter().fold(0.0, |sum, f| sum * x + f);
    let rough = if chance < 0.024_25 {
        let q = (-2.0 * chance.ln()).sqrt();
        polynomial(&ACKLAM_TAIL.0, q) / polynomial(&ACKLAM_TAIL.1, q)
    } else {
        let q = chance - 0.5;
        q * polynomial(&ACKLAM_MIDDLE.0, q * q) / polynomial(&ACKLAM_MIDDLE.1, q * q)
    };
    rough - (normal_tail(-rough.min(0.0)) - chance) / normal_density(rough)
}

const ACKLAM_TAIL: ([f64; 6], [f64; 5]) = (
    [
        -7.784_894_002_430_293e-3,
        -3.223_964_580_411_365e-1,
        -2.400_758_277_161_838,
        -2.549_732_539_343_734,
        4.374_664_141_464_968,
        2.938_163_982_698_783,
    ],
    [
        7.784_695_709_041_462e-3,
        3.224_671_290_700_398e-1,
        2.445_134_137_142_996,
        3.754_408_661_907_416,
        1.0,
    ],
);

const ACKLAM_MIDDLE: ([f64; 6], [f64; 6]) = (
    [
        -3.969_683_028_665_376e1,
        2.209_460_984_245_205e2,
        -2.759_285_104_469_687e2,
        1.383_577_518_672_69e2,
        -3.066_479_806_614_716e1,
        2.506_628_277_459_239,
    ],
    [
        -5.447_609_879_822_406e1,
        1.615_858_368_580_409e2,
        -1.556_989_798_598_866e2,
        6.680_131_188_771_972e1,
        -1.328_068_155_288_572e1,
        1.0,
    ],
);

/// Height of the Student t distribution. With many `degrees` of freedom it becomes the bell curve,
/// and with few of them its tails are fat.
#[must_use]
pub fn student_density(t: f64, degrees: f64) -> f64 {
    let half = 0.5 * degrees;
    let height = (ln_gamma(half + 0.5) - ln_gamma(half)).exp() / (degrees * PI).sqrt();
    height * (-(half + 0.5) * (t * t / degrees).ln_1p()).exp()
}

/// Chance that a number from the Student t distribution is less than `t`.
///
/// The number of `degrees` of freedom may have a fraction, as in the test of Welch. The relative
/// error is about 10⁻¹³. It comes from the logarithm of the gamma function (Lanczos, 1964).
///
/// # Examples
///
/// ```
/// use algorithms::more_statistic::distributions::student_cdf;
///
/// // One degree of freedom gives the distribution of Cauchy.
/// assert!((student_cdf(1.0, 1.0) - 0.75).abs() < 1e-13);
/// ```
#[must_use]
pub fn student_cdf(t: f64, degrees: f64) -> f64 {
    if t < 0.0 {
        student_tail(-t, degrees)
    } else {
        1.0 - student_tail(t, degrees)
    }
}

/// Chance of a value above `t`, for `t` ≥ 0.
fn student_tail(t: f64, degrees: f64) -> f64 {
    let whole = degrees + t * t;
    0.5 * incomplete_beta(0.5 * degrees, 0.5, degrees / whole, t * t / whole)
}

/// The value that a number from the Student t distribution stays below with this chance: the
/// inverse of [`student_cdf`].
///
/// Returns infinity for the chances 0 and 1, and NaN outside of them.
///
/// # Examples
///
/// ```
/// use algorithms::more_statistic::distributions::student_quantile;
///
/// // From the usual table: 10 degrees of freedom, 95% in the middle.
/// assert!((student_quantile(0.975, 10.0) - 2.228).abs() < 5e-4);
/// ```
#[must_use]
pub fn student_quantile(chance: f64, degrees: f64) -> f64 {
    if chance < 0.5 {
        return -student_quantile(1.0 - chance, degrees);
    }
    let tail = 1.0 - chance;
    // The tails of Student are fatter than the normal ones, so the solution is further out. From
    // there on the curve bends to one side only, and Newton's method never jumps over the solution.
    let mut t = normal_quantile(chance);
    if !t.is_finite() {
        return t;
    }
    for _ in 0..200 {
        let step = (student_tail(t, degrees) - tail) / student_density(t, degrees);
        t += step;
        if step.abs() <= 1e-14 * t {
            break;
        }
    }
    t
}

/// The chance that the sum of `degrees` squared standard normal numbers is at most `x`.
///
/// This is the chi-square distribution. It tells whether counts are further away from what one
/// expects than luck explains.
///
/// # Examples
///
/// ```
/// use algorithms::more_statistic::distributions::chi_square_cdf;
///
/// // The table of every textbook: with one degree of freedom, 95% lie below 3.841.
/// assert!((chi_square_cdf(3.841, 1.0) - 0.95).abs() < 1e-4);
/// ```
#[must_use]
pub fn chi_square_cdf(x: f64, degrees: f64) -> f64 {
    if x.is_nan() || degrees.is_nan() || degrees <= 0.0 {
        return f64::NAN;
    }
    if x <= 0.0 || x == f64::INFINITY {
        return f64::from(x > 0.0);
    }
    // This is the regularized incomplete gamma function P(a, z).
    let (a, z) = (0.5 * degrees, 0.5 * x);
    let front = (a * z.ln() - z - ln_gamma(a)).exp();
    if z < a + 1.0 {
        // To the left of the middle, a sum gets small quickly.
        let mut term = 1.0 / a;
        let mut sum = term;
        let mut n = a;
        while term > 1e-17 * sum {
            n += 1.0;
            term *= z / n;
            sum += term;
        }
        return (front * sum).min(1.0);
    }
    // To the right, a continued fraction gives the rest, from the outside in (Lentz, 1976).
    let mut b = z + 1.0 - a;
    let (mut c, mut d) = (f64::INFINITY, 1.0 / b);
    let mut value = d;
    for n in 1..10_000 {
        let part = f64::from(n) * (a - f64::from(n));
        b += 2.0;
        d = 1.0 / (b + part * d);
        c = b + part / c;
        value *= c * d;
        if (c * d - 1.0).abs() <= 1e-16 {
            break;
        }
    }
    1.0 - front * value
}

/// The logarithm of the gamma function for `x` > 0, with the nine numbers of Lanczos for g = 7.
/// Γ(n) = (n − 1)!, and the function also has values in between.
fn ln_gamma(x: f64) -> f64 {
    const FACTORS: [f64; 8] = [
        676.520_368_121_885_1,
        -1_259.139_216_722_402_8,
        771.323_428_777_653_1,
        -176.615_029_162_140_6,
        12.507_343_278_686_905,
        -0.138_571_095_265_720_12,
        9.984_369_578_019_572e-6,
        1.505_632_735_149_311_6e-7,
    ];
    let mut sum = 0.999_999_999_999_809_9;
    for (i, factor) in FACTORS.iter().enumerate() {
        sum += factor / (x + i as f64);
    }
    let shifted = x + 6.5;
    (x - 0.5) * shifted.ln() - shifted + (sum * TAU.sqrt()).ln()
}

/// The regularized incomplete beta function Iₓ(a, b), with y = 1 − x.
///
/// A continued fraction, from the outside in (Lentz, 1976). It is quick on one side of the middle
/// of the distribution, and a mirror brings the other side there.
fn incomplete_beta(a: f64, b: f64, x: f64, y: f64) -> f64 {
    if x == 0.0 || y == 0.0 {
        return x;
    }
    if x > (a + 1.0) / (a + b + 2.0) {
        return 1.0 - incomplete_beta(b, a, y, x);
    }
    let ln_beta = ln_gamma(a) + ln_gamma(b) - ln_gamma(a + b);
    let front = (a * x.ln() + b * y.ln() - ln_beta).exp() / a;
    let (mut c, mut d) = (1.0, 1.0 / (1.0 - (a + b) * x / (a + 1.0)));
    let mut value = d;
    for m in 1..10_000 {
        let m = f64::from(m);
        let double = a + 2.0 * m;
        let even = m * (b - m) * x / ((double - 1.0) * double);
        let odd = -(a + m) * (a + b + m) * x / (double * (double + 1.0));
        let before = value;
        for part in [even, odd] {
            d = 1.0 / (1.0 + part * d);
            c = 1.0 + part / c;
            value *= c * d;
        }
        if (value - before).abs() <= 1e-16 * value {
            break;
        }
    }
    front * value
}
