//! Whole numbers with 256 bits, because the largest ones in Rust have 128.

use std::cmp::Ordering;
use std::ops::{Add, Neg, Sub};

/// A signed whole number with 256 bits: `high` times 2¹²⁸ plus `low`.
///
/// Results that do not fit wrap around without a word, so the caller has to know that they fit.
/// The table at [`Plane`](super::Plane) shows it for everything that the kernel computes.
///
/// # Examples
///
/// ```
/// use geometry::exact::Int256;
/// let square = Int256::product(i128::MAX, i128::MAX);
/// assert_eq!((square - square).sign(), 0);
/// assert!(square > Int256::product(i128::MAX, i128::MAX - 1));
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Int256 {
    // The derived order compares `high` first, which is right for two's complement.
    high: i128,
    low: u128,
}

impl Int256 {
    /// The product of two numbers. It always fits.
    #[must_use]
    pub fn product(a: i128, b: i128) -> Self {
        let (high, low) = wide_product(a as u128, b as u128);
        // As a `u128`, a negative `a` is larger by 2¹²⁸, which adds `b` to the high half.
        let too_much = if a < 0 { b } else { 0 }.wrapping_add(if b < 0 { a } else { 0 });
        Self {
            high: (high as i128).wrapping_sub(too_much),
            low,
        }
    }

    /// This number times `factor`.
    #[must_use]
    pub fn times(self, factor: i128) -> Self {
        let (high, low) = wide_product(self.low, factor as u128);
        let too_much = if factor < 0 { self.low as i128 } else { 0 };
        Self {
            high: (high as i128)
                .wrapping_sub(too_much)
                .wrapping_add(self.high.wrapping_mul(factor)),
            low,
        }
    }

    /// 1, 0 or -1.
    #[must_use]
    pub fn sign(self) -> i32 {
        match self.high.signum() {
            0 => i32::from(self.low != 0),
            sign => sign as i32,
        }
    }

    /// The number without its sign, as the high and the low half.
    #[must_use]
    pub fn magnitude(self) -> (u128, u128) {
        let positive = if self.high < 0 { -self } else { self };
        (positive.high as u128, positive.low)
    }

    /// How many bits the number without its sign has.
    #[must_use]
    pub fn bits(self) -> u32 {
        match self.magnitude() {
            (0, low) => 128 - low.leading_zeros(),
            (high, _) => 256 - high.leading_zeros(),
        }
    }

    /// The closest number of type `f64`, or one next to it. Its relative error is at most 2⁻⁵².
    #[must_use]
    pub fn to_f64(self) -> f64 {
        const HIGH: f64 = 2.0 * (1_u128 << 127) as f64;
        let (high, low) = self.magnitude();
        let size = high as f64 * HIGH + low as f64;
        if self.high < 0 {
            -size
        } else {
            size
        }
    }

    /// Compares the fractions `a / b` and `c / d`, where `b` and `d` are above zero.
    #[must_use]
    pub fn compare_fractions([a, b]: [Self; 2], [c, d]: [Self; 2]) -> Ordering {
        a.sign().cmp(&c.sign()).then_with(|| {
            // Multiplied by both denominators, this needs up to 512 bits.
            let sizes = long_product(a, d).cmp(&long_product(c, b));
            if a.sign() < 0 {
                sizes.reverse()
            } else {
                sizes
            }
        })
    }
}

impl From<i128> for Int256 {
    fn from(value: i128) -> Self {
        Self {
            high: if value < 0 { -1 } else { 0 },
            low: value as u128,
        }
    }
}

impl Add for Int256 {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        let (low, carry) = self.low.overflowing_add(other.low);
        Self {
            high: self
                .high
                .wrapping_add(other.high)
                .wrapping_add(i128::from(carry)),
            low,
        }
    }
}

impl Neg for Int256 {
    type Output = Self;

    fn neg(self) -> Self {
        let (low, borrow) = 0_u128.overflowing_sub(self.low);
        Self {
            high: 0_i128
                .wrapping_sub(self.high)
                .wrapping_sub(i128::from(borrow)),
            low,
        }
    }
}

impl Sub for Int256 {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        self + -other
    }
}

/// The product of two numbers with 128 bits, as its high and low half. Long multiplication, with 64
/// bits as one digit.
fn wide_product(a: u128, b: u128) -> (u128, u128) {
    const DIGIT: u128 = u64::MAX as u128;
    let ([a1, a0], [b1, b0]) = ([a >> 64, a & DIGIT], [b >> 64, b & DIGIT]);
    let low = a0 * b0;
    let middle = a1 * b0 + (low >> 64);
    let other = a0 * b1 + (middle & DIGIT);
    (
        a1 * b1 + (middle >> 64) + (other >> 64),
        (other << 64) | (low & DIGIT),
    )
}

/// The sizes of two numbers multiplied: 512 bits, with the highest ones first.
fn long_product(a: Int256, b: Int256) -> [u128; 4] {
    let ((a1, a0), (b1, b0)) = (a.magnitude(), b.magnitude());
    let (p1, p0) = wide_product(a0, b0);
    let (q2, q1) = wide_product(a1, b0);
    let (r2, r1) = wide_product(a0, b1);
    let (s3, s2) = wide_product(a1, b1);
    let (sum, first) = p1.overflowing_add(q1);
    let (sum, second) = sum.overflowing_add(r1);
    let (next, third) = q2.overflowing_add(r2);
    let (next, fourth) = next.overflowing_add(s2);
    let (next, fifth) = next.overflowing_add(u128::from(first) + u128::from(second));
    let carry = u128::from(third) + u128::from(fourth) + u128::from(fifth);
    [s3 + carry, next, sum, p0]
}
