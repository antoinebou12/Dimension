//! Sparse matrices of typical problems, as triplets.
//!
//! - [`rod`]: heat in a rod (three diagonals).
//! - [`plate`]: heat in a plate, the five-point Laplace operator (five diagonals).
//! - [`scattered`]: a given number of entries per row at random places.

use super::types::Triplet;

/// Matrix of a rod of `n` cells whose ends are held at a fixed temperature: 2 on the diagonal and
/// -1 for each neighbor. Row `i` says: twice the temperature of cell `i` is the sum of the two
/// temperatures next to it, plus the heat that is put in.
#[must_use]
pub fn rod(n: usize) -> Vec<Triplet<f64>> {
    let mut out = Vec::with_capacity(3 * n);
    for i in 0..n {
        if i > 0 {
            out.push(entry(-1.0, i, i - 1));
        }
        out.push(entry(2.0, i, i));
        if i + 1 < n {
            out.push(entry(-1.0, i, i + 1));
        }
    }
    out
}

/// Matrix of a plate of `width` × `height` cells whose border is held at a fixed temperature: 4 on
/// the diagonal and -1 for each neighbor inside of the plate.
///
/// Cell (x, y) is number `x + y * width`. The matrix is symmetric and positive definite, so
/// [`solve_cg_sparse`](crate::solve_cg_sparse) can solve it. The triplets are sorted by row, then
/// by column.
#[must_use]
pub fn plate(width: usize, height: usize) -> Vec<Triplet<f64>> {
    let mut out = Vec::with_capacity(5 * width * height);
    for y in 0..height {
        for x in 0..width {
            let cell = x + y * width;
            if y > 0 {
                out.push(entry(-1.0, cell, cell - width));
            }
            if x > 0 {
                out.push(entry(-1.0, cell, cell - 1));
            }
            out.push(entry(4.0, cell, cell));
            if x + 1 < width {
                out.push(entry(-1.0, cell, cell + 1));
            }
            if y + 1 < height {
                out.push(entry(-1.0, cell, cell + width));
            }
        }
    }
    out
}

/// An `n` × `n` matrix with `per_row` entries in each row, at places spread by chance over the
/// row. The same `seed` gives the same matrix. Sorted by row, then by column.
///
/// # Panics
///
/// Panics if `per_row` is greater than `n`.
#[must_use]
pub fn scattered(n: usize, per_row: usize, seed: u64) -> Vec<Triplet<f64>> {
    assert!(per_row <= n, "a row has only n places");
    let mut state = seed;
    let mut out = Vec::with_capacity(n * per_row);
    for i in 0..n {
        // Selection sampling: each place is taken with the chance (still needed) / (places left).
        let mut needed = per_row;
        for j in 0..n {
            if needed == 0 {
                break;
            }
            if split_mix(&mut state) * ((n - j) as f64) < needed as f64 {
                out.push(entry(0.5 + split_mix(&mut state), i, j));
                needed -= 1;
            }
        }
    }
    out
}

fn entry(value: f64, i: usize, j: usize) -> Triplet<f64> {
    Triplet::new(value, i as u32, j as u32)
}

/// `SplitMix64`: the next number from 0 to 1, without the 1.
/// Steele, Lea, Flood: "Fast Splittable Pseudorandom Number Generators", OOPSLA 2014,
/// <https://doi.org/10.1145/2660193.2660195>.
pub(crate) fn split_mix(state: &mut u64) -> f64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((z ^ (z >> 31)) >> 11) as f64 / (1_u64 << 53) as f64
}
