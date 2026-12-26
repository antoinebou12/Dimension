//! Sparse Cholesky factors: solve one large system of equations again and again.
//!
//! A symmetric matrix `A` with positive pivots is the product `L D Lᵀ`, with a lower triangle `L`
//! and a diagonal `D`. Finding them takes most of the work. After that, every new right side costs
//! one pass down and one pass up through `L`.
//!
//! `L` has more entries than `A`, and how many depends on the order of the unknowns. For a surface,
//! [`nested_dissection`] keeps them few: cut the surface into two halves, and put the unknowns on
//! the cut last. The two halves then never mix (George, *Nested dissection of a regular finite
//! element mesh*, 1973).
//!
//! The factorization finds one row of `L` after the other, with the elimination tree of Davis,
//! *Algorithm 849: A concise sparse Cholesky factorization package*, 2005.

use crate::GeometryError;

const NONE: u32 = u32::MAX;

/// A symmetric matrix by rows. Every row lists its columns in rising order, on both sides of the
/// diagonal and the diagonal itself.
#[derive(Clone, Debug, Default)]
pub struct SymmetricMatrix {
    /// Row `i` has the entries from `starts[i]` to `starts[i + 1]`.
    pub starts: Vec<usize>,
    /// Column of each entry.
    pub columns: Vec<u32>,
    /// Value of each entry.
    pub values: Vec<f64>,
}

impl SymmetricMatrix {
    /// Columns and values of a row.
    pub fn row(&self, i: usize) -> impl Iterator<Item = (usize, f64)> + '_ {
        let range = self.starts[i]..self.starts[i + 1];
        let columns = self.columns[range.clone()].iter().map(|c| *c as usize);
        columns.zip(self.values[range].iter().copied())
    }

    /// Number of rows.
    #[must_use]
    pub fn len(&self) -> usize {
        self.starts.len().saturating_sub(1)
    }

    /// `true` for a matrix without rows.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// The factors `L` and `D` of a symmetric matrix with positive pivots.
///
/// # Examples
///
/// ```
/// use geometry::geodesic::{SparseCholesky, SymmetricMatrix};
/// // [4 1 0]
/// // [1 3 1]
/// // [0 1 2]
/// let matrix = SymmetricMatrix {
///     starts: vec![0, 2, 5, 7],
///     columns: vec![0, 1, 0, 1, 2, 1, 2],
///     values: vec![4.0, 1.0, 1.0, 3.0, 1.0, 1.0, 2.0],
/// };
/// let factor = SparseCholesky::new(&matrix, &[0, 2, 1])?;
/// let x = factor.solve(&[6.0, 10.0, 8.0]);
/// assert!(x.iter().zip([1.0, 2.0, 3.0]).all(|(x, y)| (x - y).abs() < 1e-12));
/// # Ok::<(), geometry::GeometryError>(())
/// ```
#[derive(Clone, Debug)]
pub struct SparseCholesky {
    /// The unknowns in the order of the elimination.
    order: Vec<u32>,
    /// Column `j` of `L` has the entries from `starts[j]` to `starts[j + 1]`, without the ones on
    /// the diagonal.
    starts: Vec<usize>,
    rows: Vec<u32>,
    values: Vec<f64>,
    /// One divided by each entry of `D`.
    inverse: Vec<f64>,
}

impl SparseCholesky {
    /// Finds the factors. `order` lists every unknown once, in the order of the elimination.
    ///
    /// # Errors
    /// Returns `GeometryError::InvalidParameter` if `order` does not fit to the matrix, and
    /// `GeometryError::DegenerateMesh` if a pivot is not positive.
    pub fn new(matrix: &SymmetricMatrix, order: &[u32]) -> Result<Self, GeometryError> {
        let n = matrix.len();
        let mut place = vec![NONE; n];
        for (at, &v) in order.iter().enumerate() {
            match place.get_mut(v as usize) {
                Some(slot) if *slot == NONE => *slot = at as u32,
                _ => return Err(bad_order()),
            }
        }
        if order.len() != n {
            return Err(bad_order());
        }
        // Entries of row k left of the diagonal, in the new order.
        let left_of = |k: usize| {
            let row = matrix.row(order[k] as usize);
            row.map(|(column, value)| (place[column] as usize, value))
                .filter(move |(i, _)| *i <= k)
        };

        // The elimination tree. L has an entry (k, i) for every i on the way from an entry of A
        // in row k up to k. Walking there once per row also counts the entries of each column.
        let mut parent = vec![NONE; n];
        let mut seen = vec![NONE; n];
        let mut starts = vec![0; n + 1];
        for k in 0..n {
            seen[k] = k as u32;
            for (mut i, _) in left_of(k) {
                while seen[i] != k as u32 {
                    if parent[i] == NONE {
                        parent[i] = k as u32;
                    }
                    starts[i + 1] += 1;
                    seen[i] = k as u32;
                    i = parent[i] as usize;
                }
            }
        }
        for i in 0..n {
            starts[i + 1] += starts[i];
        }

        // Row k of L solves a triangular system with the rows above it.
        let mut rows = vec![0; starts[n]];
        let mut values = vec![0.0; starts[n]];
        let mut end: Vec<usize> = starts[..n].to_vec();
        let mut inverse = vec![0.0; n];
        let mut work = vec![0.0; n];
        let mut pattern = vec![0_u32; n];
        let mut way = Vec::new();
        seen.fill(NONE);
        for k in 0..n {
            // The columns of row k, each one before those above it in the tree.
            let mut first = n;
            seen[k] = k as u32;
            for (mut i, value) in left_of(k) {
                work[i] += value;
                while seen[i] != k as u32 {
                    way.push(i as u32);
                    seen[i] = k as u32;
                    i = parent[i] as usize;
                }
                first -= way.len();
                pattern[first..first + way.len()].copy_from_slice(&way);
                way.clear();
            }
            let mut pivot = std::mem::take(&mut work[k]);
            for &i in &pattern[first..] {
                let i = i as usize;
                let value = std::mem::take(&mut work[i]);
                let column = starts[i]..end[i];
                for (row, entry) in rows[column.clone()].iter().zip(&values[column]) {
                    work[*row as usize] -= entry * value;
                }
                let entry = value * inverse[i];
                pivot -= entry * value;
                rows[end[i]] = k as u32;
                values[end[i]] = entry;
                end[i] += 1;
            }
            if !(pivot > 0.0 && pivot.is_finite()) {
                return Err(GeometryError::DegenerateMesh(format!(
                    "pivot {k} of the matrix is {pivot}"
                )));
            }
            inverse[k] = 1.0 / pivot;
        }
        Ok(Self {
            order: order.to_vec(),
            starts,
            rows,
            values,
            inverse,
        })
    }

    /// Solves `A x = right`.
    ///
    /// # Panics
    /// Panics if `right` does not have one number per row.
    #[must_use]
    pub fn solve(&self, right: &[f64]) -> Vec<f64> {
        assert_eq!(right.len(), self.order.len(), "one number per row");
        let mut y: Vec<f64> = self.order.iter().map(|v| right[*v as usize]).collect();
        for j in 0..y.len() {
            let value = y[j];
            // Most of a right side is often zero, and then so are whole parts of the result.
            if value != 0.0 {
                for (row, entry) in self.column(j) {
                    y[row] -= entry * value;
                }
            }
        }
        for j in (0..y.len()).rev() {
            let below: f64 = self.column(j).map(|(row, entry)| entry * y[row]).sum();
            y[j] = y[j] * self.inverse[j] - below;
        }
        let mut x = vec![0.0; y.len()];
        for (v, value) in self.order.iter().zip(y) {
            x[*v as usize] = value;
        }
        x
    }

    /// Number of entries in `L` below the diagonal.
    #[must_use]
    pub fn entries(&self) -> usize {
        self.values.len()
    }

    fn column(&self, j: usize) -> impl Iterator<Item = (usize, f64)> + '_ {
        let range = self.starts[j]..self.starts[j + 1];
        let rows = self.rows[range.clone()].iter().map(|r| *r as usize);
        rows.zip(self.values[range].iter().copied())
    }
}

fn bad_order() -> GeometryError {
    GeometryError::InvalidParameter("the order must list every unknown once".to_string())
}

/// An order of the unknowns with few entries in the factor, from the place of each unknown.
///
/// Cuts the set in the middle of its longest side. The unknowns next to the cut come last, and
/// both halves are cut again. For a surface with `n` points, a cut has about `√n` of them.
#[must_use]
pub fn nested_dissection(matrix: &SymmetricMatrix, places: &[[f64; 3]]) -> Vec<u32> {
    let mut all: Vec<u32> = (0..matrix.len() as u32).collect();
    // For each unknown, the last cut that had it on the right side.
    let mut cut_of = vec![0_u32; all.len()];
    let mut backward = Vec::with_capacity(all.len());
    // The order is found from its end: the cut first, then everything in one half.
    let mut waiting = vec![(0, all.len())];
    let mut cuts = 0;
    while let Some((start, end)) = waiting.pop() {
        let part = &mut all[start..end];
        if part.len() <= 24 {
            backward.extend_from_slice(part);
            continue;
        }
        let size = |k: usize| {
            let along = part.iter().map(|v| places[*v as usize][k]);
            along.clone().fold(f64::NEG_INFINITY, f64::max) - along.fold(f64::INFINITY, f64::min)
        };
        let axis = (0..3)
            .max_by(|a, b| size(*a).total_cmp(&size(*b)))
            .expect("there are three axes");
        let middle = part.len() / 2;
        part.select_nth_unstable_by(middle, |a, b| {
            places[*a as usize][axis].total_cmp(&places[*b as usize][axis])
        });
        cuts += 1;
        for v in &part[middle..] {
            cut_of[*v as usize] = cuts;
        }
        // Move the left unknowns with a neighbor on the right behind the other left ones.
        let mut inner = middle;
        let mut i = 0;
        while i < inner {
            let v = part[i] as usize;
            if matrix.row(v).any(|(w, _)| cut_of[w] == cuts) {
                inner -= 1;
                part.swap(i, inner);
            } else {
                i += 1;
            }
        }
        backward.extend_from_slice(&part[inner..middle]);
        waiting.push((start, start + inner));
        waiting.push((start + middle, end));
    }
    backward.reverse();
    backward
}
