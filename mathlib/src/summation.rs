//! Adding many numbers without losing the small ones.
//!
//! A sum of floating-point numbers is rounded after every addition. If the sum is large and the
//! next number small, the end of the small number is cut off, and with many numbers this adds up.
//!
//! | Method | Extra work | Error grows with |
//! |---|---|---|
//! | [`naive_sum`] | none | the count n |
//! | [`pairwise_sum`] | almost none | log n |
//! | [`kahan_sum`] | four additions instead of one | nothing, up to about 1/ε numbers |
//!
//! Reference: N. J. Higham, "The Accuracy of Floating Point Summation", SIAM Journal on Scientific
//! Computing 14(4), 1993, <https://doi.org/10.1137/0914050>.

use std::ops::{Add, Sub};

/// Adds one number after the other.
#[must_use]
pub fn naive_sum<T: Copy + Default + Add<Output = T>>(values: &[T]) -> T {
    values.iter().fold(T::default(), |sum, &x| sum + x)
}

/// Adds the two halves on their own, and each of them in the same way.
#[must_use]
pub fn pairwise_sum<T: Copy + Default + Add<Output = T>>(values: &[T]) -> T {
    if values.len() <= 64 {
        return naive_sum(values);
    }
    let (left, right) = values.split_at(values.len() / 2);
    pairwise_sum(left) + pairwise_sum(right)
}

/// Kahan summation of a whole slice, see [`KahanSum`].
///
/// # Examples
///
/// ```
/// use mathlib::summation::{kahan_sum, naive_sum};
///
/// // Ten million times 0.1 as f32.
/// let values = vec![0.1_f32; 10_000_000];
/// assert!((naive_sum(&values) - 1e6).abs() > 80_000.0);
/// assert!((kahan_sum(&values) - 1e6).abs() < 0.1);
/// ```
#[must_use]
pub fn kahan_sum<T: Copy + Default + Add<Output = T> + Sub<Output = T>>(values: &[T]) -> T {
    let mut sum = KahanSum::new(T::default());
    for &x in values {
        sum.add(x);
    }
    sum.value()
}

/// A sum that remembers what was cut off, and adds it to the next number.
///
/// Reference: W. Kahan, "Further Remarks on Reducing Truncation Errors", Communications of the ACM
/// 8(1), 1965, <https://doi.org/10.1145/363707.363723>.
#[derive(Clone, Copy, Debug, Default)]
pub struct KahanSum<T> {
    sum: T,
    /// What the last addition added too much.
    excess: T,
}

impl<T: Copy + Default + Add<Output = T> + Sub<Output = T>> KahanSum<T> {
    /// Starts with a value.
    #[must_use]
    pub fn new(start: T) -> Self {
        Self {
            sum: start,
            excess: T::default(),
        }
    }

    /// Adds a number.
    #[inline]
    pub fn add(&mut self, x: T) {
        let wanted = x - self.excess;
        let sum = self.sum + wanted;
        self.excess = (sum - self.sum) - wanted;
        self.sum = sum;
    }

    /// The sum so far.
    #[inline]
    #[must_use]
    pub fn value(&self) -> T {
        self.sum
    }
}
