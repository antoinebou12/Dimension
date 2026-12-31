//! Four numbers at once: [`f32x4`] and [`f64x4`].
//!
//! They use the vector registers of x86-64 processors, and of browsers if `simd128` is on.
//! Elsewhere they are plain arrays. The results are the same everywhere.

#![allow(non_camel_case_types)]

use std::ops::{Add, Div, Mul, Sub};

#[cfg(not(any(
    target_arch = "x86_64",
    all(target_arch = "wasm32", target_feature = "simd128")
)))]
use plain as arch;

/// Four `f32` in one register.
#[derive(Clone, Copy, Debug)]
pub struct f32x4(arch::Four);

/// Four `f64` in two registers.
#[derive(Clone, Copy, Debug)]
pub struct f64x4(arch::Two, arch::Two);

impl f32x4 {
    /// Four zeros.
    pub const ZERO: Self = Self(arch::ZERO4);

    /// Puts four numbers together.
    #[inline]
    #[must_use]
    pub fn new(lanes: [f32; 4]) -> Self {
        Self(arch::load4(lanes))
    }

    /// The same number four times.
    #[inline]
    #[must_use]
    pub fn splat(value: f32) -> Self {
        Self::new([value; 4])
    }

    /// Takes the four numbers apart again.
    #[inline]
    #[must_use]
    pub fn to_array(self) -> [f32; 4] {
        arch::store4(self.0)
    }

    /// The sum of the four numbers, from the first to the last.
    #[inline]
    #[must_use]
    pub fn reduce_add(self) -> f32 {
        let [a, b, c, d] = self.to_array();
        a + b + c + d
    }

    /// The smaller number of each pair, or the one of `other` if one of them is NaN.
    #[inline]
    #[must_use]
    pub fn fast_min(self, other: Self) -> Self {
        Self(arch::min4(self.0, other.0))
    }

    /// The larger number of each pair, or the one of `other` if one of them is NaN.
    #[inline]
    #[must_use]
    pub fn fast_max(self, other: Self) -> Self {
        Self(arch::max4(self.0, other.0))
    }

    /// The square root of each number.
    #[inline]
    #[must_use]
    pub fn sqrt(self) -> Self {
        Self(arch::sqrt4(self.0))
    }

    /// One bit for each number with a minus sign, the first number in the lowest bit. For a mask,
    /// these are the numbers that it selects.
    #[inline]
    #[must_use]
    pub fn sign_bits(self) -> u32 {
        arch::signs4(self.0)
    }

    /// The first three numbers turned around: the second, the third and the first.
    #[inline]
    #[must_use]
    pub fn turn(self) -> Self {
        Self(arch::turn4(self.0))
    }

    /// The cross product, for vectors in the first three numbers.
    #[inline]
    #[must_use]
    pub fn cross(self, other: Self) -> Self {
        (self * other.turn() - self.turn() * other).turn()
    }

    /// Turns the rows of a square into its columns.
    #[inline]
    #[must_use]
    pub fn transpose(rows: [Self; 4]) -> [Self; 4] {
        arch::transpose4(rows.map(|row| row.0)).map(Self)
    }

    /// Where `self` is larger, all bits are set, and elsewhere none. Use it with [`blend`](Self::blend).
    #[inline]
    #[must_use]
    pub fn cmp_gt(self, other: Self) -> Self {
        Self(arch::greater4(self.0, other.0))
    }

    /// Takes from `yes` where the bits of this mask are set, and from `no` elsewhere.
    #[inline]
    #[must_use]
    pub fn blend(self, yes: Self, no: Self) -> Self {
        Self(arch::blend4(self.0, yes.0, no.0))
    }
}

impl f64x4 {
    /// Four zeros.
    pub const ZERO: Self = Self(arch::ZERO2, arch::ZERO2);

    /// Puts four numbers together.
    #[inline]
    #[must_use]
    pub fn new([a, b, c, d]: [f64; 4]) -> Self {
        Self(arch::load2([a, b]), arch::load2([c, d]))
    }

    /// The same number four times.
    #[inline]
    #[must_use]
    pub fn splat(value: f64) -> Self {
        Self::new([value; 4])
    }

    /// Takes the four numbers apart again.
    #[inline]
    #[must_use]
    pub fn to_array(self) -> [f64; 4] {
        let ([a, b], [c, d]) = (arch::store2(self.0), arch::store2(self.1));
        [a, b, c, d]
    }

    /// The sum of the first two numbers plus the sum of the last two.
    #[inline]
    #[must_use]
    pub fn reduce_add(self) -> f64 {
        let [a, b, c, d] = self.to_array();
        (a + b) + (c + d)
    }

    /// Each number without its sign.
    #[inline]
    #[must_use]
    pub fn abs(self) -> Self {
        Self(arch::abs2(self.0), arch::abs2(self.1))
    }
}

impl From<[f32; 4]> for f32x4 {
    #[inline]
    fn from(lanes: [f32; 4]) -> Self {
        Self::new(lanes)
    }
}

impl From<[f64; 4]> for f64x4 {
    #[inline]
    fn from(lanes: [f64; 4]) -> Self {
        Self::new(lanes)
    }
}

macro_rules! operators {
    ($($operator:ident $name:ident $four:ident $two:ident)*) => {$(
        impl $operator for f32x4 {
            type Output = Self;
            #[inline]
            fn $name(self, other: Self) -> Self {
                Self(arch::$four(self.0, other.0))
            }
        }

        impl $operator for f64x4 {
            type Output = Self;
            #[inline]
            fn $name(self, other: Self) -> Self {
                Self(arch::$two(self.0, other.0), arch::$two(self.1, other.1))
            }
        }
    )*};
}

operators! {
    Add add add4 add2
    Sub sub sub4 sub2
    Mul mul mul4 mul2
    Div div div4 div2
}

#[cfg(target_arch = "x86_64")]
mod arch {
    use std::arch::x86_64::{
        __m128, __m128d, _mm_add_pd, _mm_add_ps, _mm_and_ps, _mm_andnot_pd, _mm_andnot_ps,
        _mm_cmpgt_ps, _mm_div_pd, _mm_div_ps, _mm_max_ps, _mm_min_ps, _mm_movehl_ps, _mm_movelh_ps,
        _mm_movemask_ps, _mm_mul_pd, _mm_mul_ps, _mm_or_ps, _mm_set1_pd, _mm_shuffle_ps,
        _mm_sqrt_ps, _mm_sub_pd, _mm_sub_ps, _mm_unpackhi_ps, _mm_unpacklo_ps,
    };
    use std::mem::transmute;

    pub type Four = __m128;
    pub type Two = __m128d;

    // SAFETY: An array of four `f32` has the size of the register, and every bit pattern is fine.
    pub const ZERO4: Four = unsafe { transmute::<[f32; 4], Four>([0.0; 4]) };
    // SAFETY: The same with two `f64`.
    pub const ZERO2: Two = unsafe { transmute::<[f64; 2], Two>([0.0; 2]) };

    macro_rules! sse2 {
        ($($name:ident($($value:ident: $kind:ty),*) -> $result:ty { $($body:tt)* })*) => {$(
            #[inline]
            pub fn $name($($value: $kind),*) -> $result {
                // SAFETY: Every x86-64 processor has SSE2, and an array is as large as its register.
                unsafe { $($body)* }
            }
        )*};
    }

    sse2! {
        load4(lanes: [f32; 4]) -> Four { transmute(lanes) }
        store4(a: Four) -> [f32; 4] { transmute(a) }
        add4(a: Four, b: Four) -> Four { _mm_add_ps(a, b) }
        sub4(a: Four, b: Four) -> Four { _mm_sub_ps(a, b) }
        mul4(a: Four, b: Four) -> Four { _mm_mul_ps(a, b) }
        div4(a: Four, b: Four) -> Four { _mm_div_ps(a, b) }
        sqrt4(a: Four) -> Four { _mm_sqrt_ps(a) }
        signs4(a: Four) -> u32 { _mm_movemask_ps(a).cast_unsigned() }
        turn4(a: Four) -> Four { _mm_shuffle_ps::<0b11_00_10_01>(a, a) }
        min4(a: Four, b: Four) -> Four { _mm_min_ps(a, b) }
        max4(a: Four, b: Four) -> Four { _mm_max_ps(a, b) }
        greater4(a: Four, b: Four) -> Four { _mm_cmpgt_ps(a, b) }
        blend4(mask: Four, yes: Four, no: Four) -> Four {
            _mm_or_ps(_mm_and_ps(mask, yes), _mm_andnot_ps(mask, no))
        }
        transpose4(rows: [Four; 4]) -> [Four; 4] {
            let [a, b, c, d] = rows;
            let (top, low) = (_mm_unpacklo_ps(a, b), _mm_unpacklo_ps(c, d));
            let (far, end) = (_mm_unpackhi_ps(a, b), _mm_unpackhi_ps(c, d));
            [
                _mm_movelh_ps(top, low),
                _mm_movehl_ps(low, top),
                _mm_movelh_ps(far, end),
                _mm_movehl_ps(end, far),
            ]
        }

        load2(lanes: [f64; 2]) -> Two { transmute(lanes) }
        store2(a: Two) -> [f64; 2] { transmute(a) }
        add2(a: Two, b: Two) -> Two { _mm_add_pd(a, b) }
        sub2(a: Two, b: Two) -> Two { _mm_sub_pd(a, b) }
        mul2(a: Two, b: Two) -> Two { _mm_mul_pd(a, b) }
        div2(a: Two, b: Two) -> Two { _mm_div_pd(a, b) }
        abs2(a: Two) -> Two { _mm_andnot_pd(_mm_set1_pd(-0.0), a) }
    }
}

#[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
mod arch {
    use std::arch::wasm32::{
        f32x4, f32x4_extract_lane, f32x4_pmax, f32x4_pmin, f64x2, f64x2_extract_lane,
        i32x4_bitmask, i32x4_shuffle, v128, v128_bitselect,
    };

    pub use std::arch::wasm32::{
        f32x4_add as add4, f32x4_div as div4, f32x4_gt as greater4, f32x4_mul as mul4,
        f32x4_sqrt as sqrt4, f32x4_sub as sub4, f64x2_abs as abs2, f64x2_add as add2,
        f64x2_div as div2, f64x2_mul as mul2, f64x2_sub as sub2,
    };

    pub type Four = v128;
    pub type Two = v128;

    pub const ZERO4: Four = f32x4(0.0, 0.0, 0.0, 0.0);
    pub const ZERO2: Two = f64x2(0.0, 0.0);

    #[inline]
    pub fn load4([a, b, c, d]: [f32; 4]) -> Four {
        f32x4(a, b, c, d)
    }

    #[inline]
    pub fn store4(a: Four) -> [f32; 4] {
        [
            f32x4_extract_lane::<0>(a),
            f32x4_extract_lane::<1>(a),
            f32x4_extract_lane::<2>(a),
            f32x4_extract_lane::<3>(a),
        ]
    }

    #[inline]
    pub fn signs4(a: Four) -> u32 {
        u32::from(i32x4_bitmask(a))
    }

    #[inline]
    pub fn turn4(a: Four) -> Four {
        i32x4_shuffle::<1, 2, 0, 3>(a, a)
    }

    #[inline]
    pub fn transpose4([a, b, c, d]: [Four; 4]) -> [Four; 4] {
        let [top, low] = [(a, b), (c, d)].map(|(a, b)| i32x4_shuffle::<0, 4, 1, 5>(a, b));
        let [far, end] = [(a, b), (c, d)].map(|(a, b)| i32x4_shuffle::<2, 6, 3, 7>(a, b));
        [
            i32x4_shuffle::<0, 1, 4, 5>(top, low),
            i32x4_shuffle::<2, 3, 6, 7>(top, low),
            i32x4_shuffle::<0, 1, 4, 5>(far, end),
            i32x4_shuffle::<2, 3, 6, 7>(far, end),
        ]
    }

    #[inline]
    pub fn load2([a, b]: [f64; 2]) -> Two {
        f64x2(a, b)
    }

    #[inline]
    pub fn store2(a: Two) -> [f64; 2] {
        [f64x2_extract_lane::<0>(a), f64x2_extract_lane::<1>(a)]
    }

    // The web keeps the first number if one is NaN and x86 the second, so they are swapped here.
    #[inline]
    pub fn min4(a: Four, b: Four) -> Four {
        f32x4_pmin(b, a)
    }

    #[inline]
    pub fn max4(a: Four, b: Four) -> Four {
        f32x4_pmax(b, a)
    }

    #[inline]
    pub fn blend4(mask: Four, yes: Four, no: Four) -> Four {
        v128_bitselect(yes, no, mask)
    }
}

/// The same with plain arrays. The tests compare the registers with it.
#[cfg_attr(test, allow(dead_code))]
#[cfg(any(
    test,
    not(any(
        target_arch = "x86_64",
        all(target_arch = "wasm32", target_feature = "simd128")
    ))
))]
mod plain {
    use std::array::from_fn;

    pub type Four = [f32; 4];
    pub type Two = [f64; 2];

    pub const ZERO4: Four = [0.0; 4];
    pub const ZERO2: Two = [0.0; 2];

    macro_rules! lanes {
        ($($name:ident($($value:ident),*) -> $kind:ty { $i:ident => $lane:expr })*) => {$(
            #[inline]
            pub fn $name($($value: $kind),*) -> $kind {
                from_fn(|$i| $lane)
            }
        )*};
    }

    lanes! {
        load4(a) -> Four { i => a[i] }
        store4(a) -> Four { i => a[i] }
        add4(a, b) -> Four { i => a[i] + b[i] }
        sub4(a, b) -> Four { i => a[i] - b[i] }
        mul4(a, b) -> Four { i => a[i] * b[i] }
        div4(a, b) -> Four { i => a[i] / b[i] }
        sqrt4(a) -> Four { i => a[i].sqrt() }
        turn4(a) -> Four { i => a[[1, 2, 0, 3][i]] }
        min4(a, b) -> Four { i => if a[i] < b[i] { a[i] } else { b[i] } }
        max4(a, b) -> Four { i => if a[i] > b[i] { a[i] } else { b[i] } }
        greater4(a, b) -> Four { i => f32::from_bits(if a[i] > b[i] { u32::MAX } else { 0 }) }
        blend4(mask, yes, no) -> Four { i => if mask[i].to_bits() == 0 { no[i] } else { yes[i] } }

        load2(a) -> Two { i => a[i] }
        store2(a) -> Two { i => a[i] }
        add2(a, b) -> Two { i => a[i] + b[i] }
        sub2(a, b) -> Two { i => a[i] - b[i] }
        mul2(a, b) -> Two { i => a[i] * b[i] }
        div2(a, b) -> Two { i => a[i] / b[i] }
        abs2(a) -> Two { i => a[i].abs() }
    }

    #[inline]
    pub fn signs4(a: Four) -> u32 {
        (0..4).map(|i| (a[i].to_bits() >> 31) << i).sum()
    }

    #[inline]
    pub fn transpose4(rows: [Four; 4]) -> [Four; 4] {
        from_fn(|i| rows.map(|row| row[i]))
    }
}

#[cfg(test)]
mod tests {
    use super::{arch, f32x4, plain};

    #[test]
    fn a_cross_product_is_at_a_right_angle_to_both() {
        let [a, b] = [[1.0, 2.0, 3.0, 0.0], [-4.0, 0.5, 2.0, 0.0]].map(f32x4::new);
        assert_eq!(a.cross(b).to_array(), [2.5, -14.0, 8.5, 0.0]);
    }

    #[test]
    fn rows_become_columns() {
        let rows = [0.0, 4.0, 8.0, 12.0].map(|n| [n, n + 1.0, n + 2.0, n + 3.0]);
        let turned = f32x4::transpose(rows.map(f32x4::new)).map(f32x4::to_array);
        assert_eq!(turned, plain::transpose4(rows));
        assert_eq!(turned[1], [1.0, 5.0, 9.0, 13.0]);
    }

    /// Every pair of these numbers, bit for bit, also where a comparison is tricky.
    #[test]
    fn the_registers_agree_with_plain_arrays() {
        let numbers = [0.0, -0.0, 1.5, -2.25, 1e30, 1e-40, f32::INFINITY, f32::NAN];
        let fours = numbers.map(|a| [a, 3.0, a, -a]);
        let bits = |lanes: [f32; 4]| lanes.map(f32::to_bits);
        let known = |lanes: [f32; 4]| lanes.map(|x| if x.is_nan() { 0 } else { x.to_bits() });
        let value = |lanes: [f64; 2]| lanes.map(|x| if x.is_nan() { 0 } else { x.to_bits() });
        for a in fours {
            for b in fours.map(|[w, x, y, z]| [z, y, x, w]) {
                let (left, right) = (arch::load4(a), arch::load4(b));
                let mask = arch::greater4(left, right);
                let pairs = [
                    (arch::min4(left, right), plain::min4(a, b)),
                    (arch::max4(left, right), plain::max4(a, b)),
                    (mask, plain::greater4(a, b)),
                    (
                        arch::blend4(mask, left, right),
                        plain::blend4(plain::greater4(a, b), a, b),
                    ),
                ];
                for (found, expected) in pairs {
                    assert_eq!(bits(arch::store4(found)), bits(expected), "{a:?} {b:?}");
                }
                let pairs = [
                    (arch::div4(left, right), plain::div4(a, b)),
                    (arch::sqrt4(left), plain::sqrt4(a)),
                    (arch::turn4(left), plain::turn4(a)),
                ];
                for (found, expected) in pairs {
                    assert_eq!(known(arch::store4(found)), known(expected), "{a:?} {b:?}");
                }
                if a.iter().all(|x| !x.is_nan()) {
                    assert_eq!(arch::signs4(left), plain::signs4(a), "{a:?}");
                }

                let (a, b) = ([a[0], a[1]].map(f64::from), [b[0], b[1]].map(f64::from));
                let (left, right) = (arch::load2(a), arch::load2(b));
                let pairs = [
                    (arch::add2(left, right), plain::add2(a, b)),
                    (arch::sub2(left, right), plain::sub2(a, b)),
                    (arch::mul2(left, right), plain::mul2(a, b)),
                    (arch::div2(left, right), plain::div2(a, b)),
                    (arch::abs2(left), plain::abs2(a)),
                ];
                for (found, expected) in pairs {
                    assert_eq!(value(arch::store2(found)), value(expected), "{a:?} {b:?}");
                }
            }
        }
    }
}
