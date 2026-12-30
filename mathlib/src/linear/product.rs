//! The matrix product C = A · B with its three loops in different orders.
//!
//! The product needs three loops: over the rows `i` of A, over the columns `j` of B, and over the
//! index `k` in between. They can be nested in any order. For each entry of C, all orders here add
//! the same numbers one after the other, so the results agree **to the last bit**. What changes is
//! the way through memory: with column-major storage, a step in `i` goes to the next number, and a
//! step to the next column jumps over all rows.
//!
//! All slices are column-major: entry (i, j) of a matrix with `m` rows is at `i + j * m`.
//!
//! Reference: K. Goto and R. van de Geijn, "Anatomy of High-Performance Matrix Multiplication",
//! ACM Transactions on Mathematical Software 34(3), 2008, <https://doi.org/10.1145/1356052.1356053>.

use std::ops::{AddAssign, Mul};

/// Which loop of the matrix product is outside, in the middle and inside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoopOrder {
    /// One entry of C after the other, each a dot product of a row of A and a column of B.
    /// Jumps through A.
    Ijk,
    /// One row of C after the other. The best order for row-major storage, and the worst here:
    /// the inner loop jumps through B and C.
    Ikj,
    /// One column of C after the other, as a mix of the columns of A. No jumps.
    Jki,
    /// Like [`LoopOrder::Jki`], but on blocks of A that fit into the cache, with four columns of A
    /// at a time.
    Blocked,
}

/// Rows of a block of A. Together with [`BLOCK_COLUMNS`] a block of `f64` takes 128 KiB, which
/// fits into the second cache of common processors, and one column of it takes 2 KiB.
const BLOCK_ROWS: usize = 256;
/// Columns of a block of A.
const BLOCK_COLUMNS: usize = 64;

/// Computes C = A · B for an `m` × `inner` matrix A and an `inner` × `n` matrix B.
/// `dims` is `[m, inner, n]`.
///
/// # Panics
///
/// Panics if the length of a slice does not fit its dimensions.
///
/// # Examples
///
/// ```
/// use mathlib::linear::product::{LoopOrder, multiply};
///
/// // A = [1 3; 2 4] and B = [5; 6], stored column by column.
/// let mut c = [0.0; 2];
/// multiply(LoopOrder::Jki, [2, 2, 1], &[1.0, 2.0, 3.0, 4.0], &[5.0, 6.0], &mut c);
/// assert_eq!(c, [23.0, 34.0]);
/// ```
pub fn multiply<T>(order: LoopOrder, dims: [usize; 3], a: &[T], b: &[T], c: &mut [T])
where
    T: Copy + From<u8> + AddAssign + Mul<Output = T>,
{
    let [m, inner, n] = dims;
    assert_eq!(a.len(), m * inner, "A must have m * inner entries");
    assert_eq!(b.len(), inner * n, "B must have inner * n entries");
    assert_eq!(c.len(), m * n, "C must have m * n entries");
    c.fill(T::from(0));
    match order {
        LoopOrder::Ijk => ijk(dims, a, b, c),
        LoopOrder::Ikj => ikj(dims, a, b, c),
        LoopOrder::Jki => jki(dims, a, b, c),
        LoopOrder::Blocked => blocked(dims, a, b, c),
    }
}

fn ijk<T>([m, inner, n]: [usize; 3], a: &[T], b: &[T], c: &mut [T])
where
    T: Copy + From<u8> + AddAssign + Mul<Output = T>,
{
    for i in 0..m {
        for j in 0..n {
            let mut sum = T::from(0);
            for k in 0..inner {
                sum += a[i + k * m] * b[k + j * inner];
            }
            c[i + j * m] = sum;
        }
    }
}

fn ikj<T>([m, inner, n]: [usize; 3], a: &[T], b: &[T], c: &mut [T])
where
    T: Copy + AddAssign + Mul<Output = T>,
{
    for i in 0..m {
        for k in 0..inner {
            let weight = a[i + k * m];
            for j in 0..n {
                c[i + j * m] += weight * b[k + j * inner];
            }
        }
    }
}

fn jki<T>([m, inner, n]: [usize; 3], a: &[T], b: &[T], c: &mut [T])
where
    T: Copy + AddAssign + Mul<Output = T>,
{
    for j in 0..n {
        let column = &mut c[j * m..(j + 1) * m];
        for k in 0..inner {
            add_scaled(column, &a[k * m..(k + 1) * m], b[k + j * inner]);
        }
    }
}

fn blocked<T>([m, inner, n]: [usize; 3], a: &[T], b: &[T], c: &mut [T])
where
    T: Copy + AddAssign + Mul<Output = T>,
{
    for first in (0..inner).step_by(BLOCK_COLUMNS) {
        let end = (first + BLOCK_COLUMNS).min(inner);
        for top in (0..m).step_by(BLOCK_ROWS) {
            let bottom = (top + BLOCK_ROWS).min(m);
            let part = |k: usize| &a[k * m + top..k * m + bottom];
            for j in 0..n {
                let out = &mut c[j * m + top..j * m + bottom];
                let weight = |k: usize| b[k + j * inner];
                let mut k = first;
                while k + 4 <= end {
                    add_four_scaled(
                        out,
                        [part(k), part(k + 1), part(k + 2), part(k + 3)],
                        [weight(k), weight(k + 1), weight(k + 2), weight(k + 3)],
                    );
                    k += 4;
                }
                for k in k..end {
                    add_scaled(out, part(k), weight(k));
                }
            }
        }
    }
}

/// Calls `seen` with `(i, j, k)` for each multiplication, in the order in which the loops reach it.
///
/// `block` holds the rows and columns of a block of A for [`LoopOrder::Blocked`]. The kernel of
/// [`multiply`] takes blocks of 256 × 64 and works on four columns side by side. Here, the four
/// columns come one after the other.
///
/// # Panics
///
/// Panics if a block is empty.
pub fn visit(
    order: LoopOrder,
    [m, inner, n]: [usize; 3],
    [block_rows, block_columns]: [usize; 2],
    mut seen: impl FnMut(usize, usize, usize),
) {
    match order {
        LoopOrder::Ijk => nested([m, n, inner], &mut seen),
        LoopOrder::Ikj => nested([m, inner, n], |i, k, j| seen(i, j, k)),
        LoopOrder::Jki => nested([n, inner, m], |j, k, i| seen(i, j, k)),
        LoopOrder::Blocked => {
            for first in (0..inner).step_by(block_columns) {
                for top in (0..m).step_by(block_rows) {
                    let columns = block_columns.min(inner - first);
                    let rows = block_rows.min(m - top);
                    nested([n, columns, rows], |j, k, i| seen(top + i, j, first + k));
                }
            }
        }
    }
}

fn nested([outer, middle, inner]: [usize; 3], mut seen: impl FnMut(usize, usize, usize)) {
    for p in 0..outer {
        for q in 0..middle {
            for r in 0..inner {
                seen(p, q, r);
            }
        }
    }
}

/// out += weight · column. The compiler turns this loop into SIMD, because each entry is on its own.
#[inline]
fn add_scaled<T: Copy + AddAssign + Mul<Output = T>>(out: &mut [T], column: &[T], weight: T) {
    for (o, &x) in out.iter_mut().zip(column) {
        *o += x * weight;
    }
}

/// Adds four scaled columns at once, so that `out` is loaded and stored once instead of four times.
#[inline]
fn add_four_scaled<T: Copy + AddAssign + Mul<Output = T>>(
    out: &mut [T],
    [p, q, r, s]: [&[T]; 4],
    [wp, wq, wr, ws]: [T; 4],
) {
    let four = p.iter().zip(q).zip(r).zip(s);
    for (o, (((&p, &q), &r), &s)) in out.iter_mut().zip(four) {
        let mut sum = *o;
        sum += p * wp;
        sum += q * wq;
        sum += r * wr;
        sum += s * ws;
        *o = sum;
    }
}

/// The transpose of a column-major matrix with `rows` rows, column-major too.
///
/// Works on squares of 32 × 32 numbers, so that both matrices stay in the cache.
pub(crate) fn transposed<T: Copy>(data: &[T], rows: usize, cols: usize) -> Vec<T> {
    const SIDE: usize = 32;
    assert_eq!(data.len(), rows * cols);
    let mut out = data.to_vec();
    for left in (0..cols).step_by(SIDE) {
        for top in (0..rows).step_by(SIDE) {
            for j in left..(left + SIDE).min(cols) {
                for i in top..(top + SIDE).min(rows) {
                    out[j + i * cols] = data[i + j * rows];
                }
            }
        }
    }
    out
}

/// Sets each entry of `out` to `combine` of the two entries at the same place of `a` and `b`.
///
/// # Panics
///
/// Panics if the lengths differ.
pub(crate) fn zip_into<T: Copy>(a: &[T], b: &[T], out: &mut [T], combine: impl Fn(T, T) -> T) {
    assert_eq!(a.len(), b.len());
    assert_eq!(a.len(), out.len());
    for ((o, &x), &y) in out.iter_mut().zip(a).zip(b) {
        *o = combine(x, y);
    }
}
