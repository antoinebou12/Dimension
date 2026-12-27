//! Hash functions: a number that looks random, but is always the same for the same input.
//!
//! A hash table needs a hash to find a place for a key, and a Bloom filter needs several. A good
//! hash spreads similar keys far apart: if one bit of the input changes, each bit of the output
//! changes in half of all cases. [`avalanche`] measures that.
//!
//! These hashes are made for speed. Somebody who wants to can easily find two inputs with the same
//! hash. For signatures and passwords, use a cryptographic hash.

use crate::more_statistic::Pcg32;

/// Hash of bytes (FNV-1a with 64 bits): one step of "exclusive or" and one multiplication for each
/// byte.
///
/// It is good for short keys like words. Fowler, Noll, Vo and Eastlake, *The FNV Non-Cryptographic
/// Hash Algorithm*.
///
/// # Examples
///
/// ```
/// use algorithms::structures::hashing::fnv1a;
///
/// assert_eq!(fnv1a(b"foobar"), 0x8594_4171_f739_67e8);
/// ```
#[must_use]
pub const fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    let mut i = 0;
    while i < bytes.len() {
        hash = (hash ^ bytes[i] as u64).wrapping_mul(0x0000_0100_0000_01b3);
        i += 1;
    }
    hash
}

/// Hash of a number (`SplitMix64`): shifts bring the high bits down, and multiplications bring the
/// low bits up.
///
/// Every number has its own hash, so two different numbers never get the same one. Steele, Lea and
/// Flood, *Fast Splittable Pseudorandom Number Generators*, 2014.
///
/// # Examples
///
/// ```
/// use algorithms::structures::hashing::mix;
///
/// // Neighbors end up far apart.
/// assert_eq!([1, 2, 3].map(|x| mix(x) % 100), [65, 10, 53]);
/// ```
#[inline]
#[must_use]
pub const fn mix(x: u64) -> u64 {
    let mut z = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// How often each bit of the output changes when one bit of the input changes.
///
/// The result has 64 rows, one for each bit of the input, with 64 numbers, one for each bit of the
/// output. In a good hash, all of them are close to ½. If a number is 0, the bit of the output does
/// not depend on that bit of the input at all.
///
/// # Panics
///
/// If there are no samples.
#[must_use]
pub fn avalanche(hash: impl Fn(u64) -> u64, samples: u32, random: &mut Pcg32) -> Vec<f32> {
    assert!(samples > 0, "one sample at least");
    let mut changes = vec![[0_u32; 64]; 64];
    for _ in 0..samples {
        let x = random.next_u64();
        let before = hash(x);
        for (bit, row) in changes.iter_mut().enumerate() {
            let changed = before ^ hash(x ^ (1 << bit));
            for (i, count) in row.iter_mut().enumerate() {
                *count += (changed >> i) as u32 & 1;
            }
        }
    }
    let share = |count| count as f32 / samples as f32;
    changes.into_iter().flatten().map(share).collect()
}
