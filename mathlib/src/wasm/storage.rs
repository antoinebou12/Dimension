//! WASM bindings for the pages about storage order and sparse matrices.

use wasm_bindgen::prelude::*;

use super::bench::loop_order;
use crate::linear::product;
use crate::structure::access::{Access, CacheModel, Walk, product_misses, walk};
use crate::structure::patterns;
use crate::{SparseMatrixCRS, SparseStorage, Storage, Triplet, Vector, solve_cg_sparse};

/// How a loop over a matrix touches memory. Six numbers for each step: row, column, position in
/// memory, 1 if the number was in the cache and 0 if its line had to be fetched, the number of the
/// line, and the line that left the cache (-1 if none did).
#[wasm_bindgen(js_name = storageWalk)]
pub fn storage_walk(
    rows: usize,
    cols: usize,
    row_major: bool,
    by_row: bool,
    per_line: usize,
    capacity: usize,
) -> Result<Vec<i32>, JsError> {
    if per_line == 0 || capacity == 0 || rows * cols > 1 << 16 {
        return Err(JsError::new(
            "the cache needs room, and the matrix must be small",
        ));
    }
    let storage = if row_major {
        Storage::Row
    } else {
        Storage::Column
    };
    let order = if by_row { Walk::ByRow } else { Walk::ByColumn };
    let mut cache = CacheModel::new(per_line, capacity);
    Ok(walk(rows, cols, storage, order)
        .flat_map(|[i, j, position]| {
            let (hit, evicted) = match cache.read(position) {
                Access::Hit => (1, -1),
                Access::Miss { evicted } => (0, evicted.map_or(-1, |line| line as i32)),
            };
            let line = position / per_line;
            [
                i as i32,
                j as i32,
                position as i32,
                hit,
                line as i32,
                evicted,
            ]
        })
        .collect())
}

/// The multiplications of an n × n matrix product in the order in which the loops reach them, three
/// numbers for each: i, j and k. Blocks of `block` × `block` for the order "blocked".
#[wasm_bindgen(js_name = productSteps)]
pub fn product_steps(n: usize, order: &str, block: usize) -> Result<Vec<u32>, JsError> {
    if n > 32 || block == 0 {
        return Err(JsError::new("the matrix must be small"));
    }
    let mut steps = Vec::with_capacity(3 * n * n * n);
    product::visit(loop_order(order)?, [n; 3], [block; 2], |i, j, k| {
        steps.extend([i as u32, j as u32, k as u32]);
    });
    Ok(steps)
}

/// How many cache lines an n × n matrix product fetches, in a model of a cache.
#[wasm_bindgen(js_name = productMisses)]
pub fn product_misses_wasm(
    n: usize,
    order: &str,
    block: usize,
    per_line: usize,
    capacity: usize,
) -> Result<f64, JsError> {
    if n > 128 || block == 0 || per_line == 0 || capacity == 0 {
        return Err(JsError::new(
            "the matrix must be small, and the cache needs room",
        ));
    }
    let misses = product_misses(loop_order(order)?, n, [block; 2], per_line, capacity);
    Ok(misses as f64)
}

/// A sparse matrix with everything that the page shows of it.
#[wasm_bindgen]
pub struct SparseLab {
    rows: usize,
    cols: usize,
    triplets: Vec<Triplet<f64>>,
}

#[wasm_bindgen]
impl SparseLab {
    /// Matrix of the heat in a plate of `width` × `height` cells.
    pub fn plate(width: usize, height: usize) -> SparseLab {
        let cells = width * height;
        SparseLab {
            rows: cells,
            cols: cells,
            triplets: patterns::plate(width, height),
        }
    }

    /// Matrix from a list of entries, three numbers for each: row, column, value.
    #[wasm_bindgen(js_name = fromEntries)]
    pub fn from_entries(rows: usize, cols: usize, entries: &[f64]) -> Result<SparseLab, JsError> {
        let mut triplets = Vec::with_capacity(entries.len() / 3);
        for entry in entries.chunks_exact(3) {
            let (i, j) = (entry[0] as usize, entry[1] as usize);
            if i >= rows || j >= cols {
                return Err(JsError::new("an entry is outside of the matrix"));
            }
            triplets.push(Triplet::new(entry[2], i as u32, j as u32));
        }
        Ok(SparseLab {
            rows,
            cols,
            triplets,
        })
    }

    /// The entries in the order in which they arrive, three numbers for each: row, column, value.
    pub fn entries(&self) -> Vec<f64> {
        self.triplets
            .iter()
            .flat_map(|t| [f64::from(t.i), f64::from(t.j), t.val])
            .collect()
    }

    /// Where each row starts in the arrays of CSR, or each column in those of CSC, and at the end
    /// the count of all entries.
    pub fn starts(&self, by_column: bool) -> Vec<u32> {
        if by_column {
            let turn = |t: &Triplet<f64>| Triplet::new(t.val, t.j, t.i);
            let turned: Vec<_> = self.triplets.iter().map(turn).collect();
            SparseMatrixCRS::from_triplets(self.cols, self.rows, &turned)
                .row_ptr()
                .to_vec()
        } else {
            self.matrix().row_ptr().to_vec()
        }
    }

    /// Place of each entry in the arrays of CSR or CSC: the next free one of its row or column.
    pub fn slots(&self, by_column: bool) -> Vec<u32> {
        let mut next = self.starts(by_column);
        let place = |t: &Triplet<f64>| {
            let free = &mut next[if by_column { t.j } else { t.i } as usize];
            *free += 1;
            *free - 1
        };
        self.triplets.iter().map(place).collect()
    }

    /// The product with a vector, step by step. Four numbers for each entry, in the order in which
    /// the loop reaches it: its place in the arrays, its row, its column, and the sum of its row
    /// after the step. `format` is coo, csr or csc.
    #[wasm_bindgen(js_name = timesSteps)]
    pub fn times_steps(&self, x: &[f64], format: &str) -> Result<Vec<f64>, JsError> {
        if x.len() != self.cols {
            return Err(JsError::new("the vector needs one number for each column"));
        }
        let mut order: Vec<usize> = (0..self.triplets.len()).collect();
        match format {
            "coo" => {}
            "csr" | "csc" => {
                for (entry, &slot) in self.slots(format == "csc").iter().enumerate() {
                    order[slot as usize] = entry;
                }
            }
            _ => return Err(JsError::new("the format is coo, csr or csc")),
        }
        let mut sums = vec![0.0; self.rows];
        let step = |(slot, entry): (usize, usize)| {
            let t = &self.triplets[entry];
            let sum = &mut sums[t.i as usize];
            *sum += t.val * x[t.j as usize];
            [slot as f64, f64::from(t.i), f64::from(t.j), *sum]
        };
        Ok(order.into_iter().enumerate().flat_map(step).collect())
    }

    /// Solves matrix · x = `right` with conjugate gradients. The matrix must be symmetric and
    /// positive definite, as the one of the plate is.
    pub fn solve(&self, right: &[f64]) -> Result<Vec<f64>, JsError> {
        if right.len() != self.rows || self.rows != self.cols {
            return Err(JsError::new("the right side needs one number for each row"));
        }
        let steps = 4 * self.rows.max(16);
        let x = solve_cg_sparse(&self.matrix(), &Vector::from_slice(right), 1e-10, steps)?;
        Ok(x.data().to_vec())
    }

    /// Memory in bytes as dense, COO, CSR and CSC matrix of `f64`.
    pub fn bytes(&self) -> Vec<f64> {
        let entries = size_of_val(self.triplets.as_slice());
        let crs = self.matrix().bytes();
        // CSC has the same arrays with rows and columns exchanged.
        let ccs = crs + self.cols * 4 - self.rows * 4;
        [self.rows * self.cols * 8, entries, crs, ccs]
            .map(|bytes| bytes as f64)
            .to_vec()
    }
}

impl SparseLab {
    fn matrix(&self) -> SparseMatrixCRS<f64> {
        SparseMatrixCRS::from_triplets(self.rows, self.cols, &self.triplets)
    }
}
