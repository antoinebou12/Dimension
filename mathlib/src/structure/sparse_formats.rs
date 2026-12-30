//! Additional sparse matrix storage formats (CCS, BCRS, CDS, JDS, SKS).

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    clippy::manual_div_ceil,
    clippy::needless_range_loop,
    clippy::stable_sort_primitive
)]

use super::dense_storage::DenseStorageDynamic;
use super::sparse::SparseStorage;
use super::types::Triplet;
use crate::vector::Vector;
use std::cmp::Reverse;
use std::collections::BTreeSet;
use std::ops::{AddAssign, Mul};

/// The triplets sorted by row and column. Those at the same place are added up.
fn merged<T: Copy + AddAssign>(
    rows: usize,
    cols: usize,
    triplets: &[Triplet<T>],
) -> Vec<Triplet<T>> {
    let inside = |t: &Triplet<T>| (t.i as usize) < rows && (t.j as usize) < cols;
    assert!(triplets.iter().all(inside), "triplet outside of the matrix");
    let mut entries = triplets.to_vec();
    entries.sort_by_key(|t| (t.i, t.j));
    entries.dedup_by(|next, kept| {
        let same = (next.i, next.j) == (kept.i, kept.j);
        if same {
            kept.val += next.val;
        }
        same
    });
    entries
}

/// y = A x for the numbers of A, each with its row and its column.
fn multiply<T>(
    rows: usize,
    numbers: impl Iterator<Item = (usize, usize, T)>,
    x: &Vector<T>,
) -> Vector<T>
where
    T: Copy + Default + AddAssign + Mul<Output = T>,
{
    let mut out = Vector::with_capacity(rows);
    let (x, y) = (x.data(), out.data_mut());
    for (i, j, value) in numbers {
        y[i] += value * x[j];
    }
    out
}

// ============================================================================
// CCS (Compressed Column Storage)
// ============================================================================

/// Sparse matrix using Compressed Column Storage (CCS) format.
/// Efficient for column-wise operations. Transpose of CRS.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SparseMatrixCCS<T> {
    vals: DenseStorageDynamic<T>,
    row_indices: DenseStorageDynamic<u32>,
    col_pointers: DenseStorageDynamic<u32>,
    rows: usize,
    cols: usize,
}

impl<T: Default + Clone> SparseMatrixCCS<T> {
    pub fn new() -> Self {
        Self {
            vals: DenseStorageDynamic::new(),
            row_indices: DenseStorageDynamic::new(),
            col_pointers: DenseStorageDynamic::new(),
            rows: 0,
            cols: 0,
        }
    }

    pub fn with_dimensions(rows: usize, cols: usize) -> Self {
        let mut col_pointers = DenseStorageDynamic::with_capacity(cols + 1);
        col_pointers.resize(cols + 1);
        Self {
            vals: DenseStorageDynamic::new(),
            row_indices: DenseStorageDynamic::new(),
            col_pointers,
            rows,
            cols,
        }
    }

    pub fn rows(&self) -> usize {
        self.rows
    }

    pub fn cols(&self) -> usize {
        self.cols
    }

    pub fn get(&self, i: usize, j: usize) -> T
    where
        T: Copy + Default,
    {
        assert!(i < self.rows && j < self.cols);
        let col_ptr = self.col_pointers.data();
        for k in (col_ptr[j] as usize)..(col_ptr[j + 1] as usize) {
            if self.row_indices.data()[k] == i as u32 {
                return self.vals.data()[k];
            }
        }
        T::default()
    }

    /// Memory of the three arrays in bytes.
    #[must_use]
    pub fn bytes(&self) -> usize {
        size_of_val(self.vals.data())
            + size_of_val(self.row_indices.data())
            + size_of_val(self.col_pointers.data())
    }

    pub fn set_from_triplets(&mut self, triplets: &[Triplet<T>])
    where
        T: Copy + Default + From<u8>,
    {
        let m = self.cols;
        let mut count: Vec<u32> = vec![0; m];
        for t in triplets {
            assert!(t.i < self.rows as u32 && t.j < m as u32);
            count[t.j as usize] += 1;
        }
        let mut col_ptr = vec![0u32; m + 1];
        for j in 0..m {
            col_ptr[j + 1] = col_ptr[j] + count[j];
        }
        let nnz = triplets.len();
        self.vals.resize(nnz);
        self.row_indices.resize(nnz);
        self.col_pointers.resize(m + 1);
        for (idx, &s) in col_ptr.iter().enumerate().take(m + 1) {
            self.col_pointers.data_mut()[idx] = s;
        }
        count.fill(0);
        for t in triplets {
            let j = t.j as usize;
            let offset = (col_ptr[j] + count[j]) as usize;
            self.row_indices.data_mut()[offset] = t.i;
            self.vals.data_mut()[offset] = t.val;
            count[j] += 1;
        }
    }
}

impl<T> SparseStorage<T> for SparseMatrixCCS<T>
where
    T: Copy
        + Default
        + From<u8>
        + std::ops::Add<Output = T>
        + std::ops::AddAssign
        + Mul<Output = T>
        + 'static,
{
    /// Triplets at the same place stay separate entries: products add them up, but `get` returns only
    /// the first one, and `nnz` counts all.
    fn from_triplets(rows: usize, cols: usize, triplets: &[Triplet<T>]) -> Self {
        let mut mat = SparseMatrixCCS::with_dimensions(rows, cols);
        mat.set_from_triplets(triplets);
        mat
    }

    fn get(&self, i: usize, j: usize) -> T {
        self.get(i, j)
    }

    fn rows(&self) -> usize {
        self.rows
    }

    fn cols(&self) -> usize {
        self.cols
    }

    fn nnz(&self) -> usize {
        self.vals.size()
    }

    fn mul_vector(&self, x: &Vector<T>) -> Vector<T> {
        assert_eq!(self.cols(), x.rows());
        #[cfg(feature = "gpu")]
        if std::any::TypeId::of::<T>() == std::any::TypeId::of::<f32>() {
            let ccs: &SparseMatrixCCS<f32> =
                unsafe { &*(self as *const SparseMatrixCCS<T> as *const SparseMatrixCCS<f32>) };
            let x_f32: &Vector<f32> = unsafe { &*(x as *const Vector<T> as *const Vector<f32>) };
            if let Some(gpu_out) = crate::gpu::try_spmv_ccs_f32(ccs, x_f32) {
                return unsafe { std::mem::transmute(gpu_out) };
            }
        }
        let mut out = Vector::with_capacity(self.rows());
        out.set_zero();
        let y = out.data_mut();
        let col_ptr = self.col_pointers.data();
        let (row_idx, vals) = (self.row_indices.data(), self.vals.data());
        for (j, &weight) in x.data().iter().enumerate() {
            let column = col_ptr[j] as usize..col_ptr[j + 1] as usize;
            for (&value, &i) in vals[column.clone()].iter().zip(&row_idx[column]) {
                y[i as usize] += value * weight;
            }
        }
        out
    }

    fn mul_vector_transpose(&self, x: &Vector<T>) -> Vector<T> {
        assert_eq!(self.rows(), x.rows());
        let mut out = Vector::with_capacity(self.cols());
        out.set_zero();
        let col_ptr = self.col_pointers.data();
        let row_idx = self.row_indices.data();
        let vals = self.vals.data();
        for j in 0..self.cols {
            let mut sum = T::default();
            for k in (col_ptr[j] as usize)..(col_ptr[j + 1] as usize) {
                let i = row_idx[k] as usize;
                sum += vals[k] * x.get(i);
            }
            out.set(j, sum);
        }
        out
    }
}

// ============================================================================
// CDS (Compressed Diagonal Storage)
// ============================================================================

/// Sparse matrix using Compressed Diagonal Storage (CDS) format.
/// Efficient for banded/diagonal matrices. Fully vectorizable.
/// Triplets at the same place are added up to one entry.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SparseMatrixCDS<T> {
    /// One number per row for each diagonal.
    vals: Vec<Vec<T>>,
    /// Where an entry was stored.
    filled: Vec<Vec<bool>>,
    diag_offsets: Vec<i32>,
    rows: usize,
    cols: usize,
}

impl<T: Default + Clone> SparseMatrixCDS<T> {
    pub fn new() -> Self {
        Self {
            vals: Vec::new(),
            filled: Vec::new(),
            diag_offsets: Vec::new(),
            rows: 0,
            cols: 0,
        }
    }

    pub fn with_diagonals(rows: usize, cols: usize, diag_offsets: Vec<i32>) -> Self {
        Self {
            vals: vec![vec![T::default(); rows]; diag_offsets.len()],
            filled: vec![vec![false; rows]; diag_offsets.len()],
            diag_offsets,
            rows,
            cols,
        }
    }

    pub fn rows(&self) -> usize {
        self.rows
    }

    pub fn cols(&self) -> usize {
        self.cols
    }

    pub fn get(&self, i: usize, j: usize) -> T
    where
        T: Copy + Default,
    {
        assert!(i < self.rows && j < self.cols);
        let diag = (j as i32) - (i as i32);
        for (idx, &offset) in self.diag_offsets.iter().enumerate() {
            if offset == diag {
                return self.vals[idx][i];
            }
        }
        T::default()
    }

    /// Stores a number. A diagonal that is not there yet is added.
    pub fn set(&mut self, i: usize, j: usize, val: T)
    where
        T: Copy,
    {
        assert!(i < self.rows && j < self.cols);
        let diag = (j as i32) - (i as i32);
        let known = self.diag_offsets.iter().position(|&offset| offset == diag);
        let idx = known.unwrap_or_else(|| {
            self.diag_offsets.push(diag);
            self.vals.push(vec![T::default(); self.rows]);
            self.filled.push(vec![false; self.rows]);
            self.vals.len() - 1
        });
        self.vals[idx][i] = val;
        self.filled[idx][i] = true;
    }

    /// The first row and column of each diagonal, and its numbers inside of the matrix.
    fn diagonals(&self) -> impl Iterator<Item = (usize, usize, &[T])> {
        let lines = self.diag_offsets.iter().zip(&self.vals);
        lines.filter_map(|(&offset, vals)| {
            let shift = offset.unsigned_abs() as usize;
            let (i, j) = if offset < 0 { (shift, 0) } else { (0, shift) };
            let count = self.rows.checked_sub(i)?.min(self.cols.checked_sub(j)?);
            Some((i, j, &vals[i..i + count]))
        })
    }
}

impl<T> SparseStorage<T> for SparseMatrixCDS<T>
where
    T: Copy
        + Default
        + From<u8>
        + std::ops::Add<Output = T>
        + std::ops::AddAssign
        + Mul<Output = T>,
{
    fn from_triplets(rows: usize, cols: usize, triplets: &[Triplet<T>]) -> Self {
        let entries = merged(rows, cols, triplets);
        let offsets: BTreeSet<i32> = entries.iter().map(|t| t.j as i32 - t.i as i32).collect();
        let mut mat = SparseMatrixCDS::with_diagonals(rows, cols, offsets.into_iter().collect());
        for t in &entries {
            mat.set(t.i as usize, t.j as usize, t.val);
        }
        mat
    }

    fn get(&self, i: usize, j: usize) -> T {
        self.get(i, j)
    }

    fn rows(&self) -> usize {
        self.rows
    }

    fn cols(&self) -> usize {
        self.cols
    }

    fn nnz(&self) -> usize {
        self.filled.iter().flatten().filter(|&&f| f).count()
    }

    fn mul_vector(&self, x: &Vector<T>) -> Vector<T> {
        assert_eq!(self.cols(), x.rows());
        let mut out = Vector::with_capacity(self.rows());
        for (i, j, diagonal) in self.diagonals() {
            let y = &mut out.data_mut()[i..];
            for ((y, &a), &x) in y.iter_mut().zip(diagonal).zip(&x.data()[j..]) {
                *y += a * x;
            }
        }
        out
    }

    fn mul_vector_transpose(&self, x: &Vector<T>) -> Vector<T> {
        assert_eq!(self.rows(), x.rows());
        let mut out = Vector::with_capacity(self.cols());
        for (i, j, diagonal) in self.diagonals() {
            let y = &mut out.data_mut()[j..];
            for ((y, &a), &x) in y.iter_mut().zip(diagonal).zip(&x.data()[i..]) {
                *y += a * x;
            }
        }
        out
    }
}

// ============================================================================
// BCRS (Block Compressed Row Storage)
// ============================================================================

/// Sparse matrix using Block Compressed Row Storage (BCRS) format.
/// Efficient for matrices with dense block structure.
/// Triplets at the same place are added up to one entry.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SparseMatrixBCRS<T> {
    block_vals: DenseStorageDynamic<T>,
    block_col_indices: DenseStorageDynamic<u32>,
    row_pointers: DenseStorageDynamic<u32>,
    rows: usize,
    cols: usize,
    block_rows: usize,
    block_cols: usize,
    entries: usize,
}

impl<T: Default> SparseMatrixBCRS<T> {
    pub fn new() -> Self {
        Self {
            block_vals: DenseStorageDynamic::new(),
            block_col_indices: DenseStorageDynamic::new(),
            row_pointers: DenseStorageDynamic::new(),
            rows: 0,
            cols: 0,
            block_rows: 1,
            block_cols: 1,
            entries: 0,
        }
    }

    pub fn with_dimensions(rows: usize, cols: usize, block_rows: usize, block_cols: usize) -> Self {
        let num_block_rows = (rows + block_rows - 1) / block_rows;
        let mut row_pointers = DenseStorageDynamic::with_capacity(num_block_rows + 1);
        row_pointers.resize(num_block_rows + 1);
        Self {
            block_vals: DenseStorageDynamic::new(),
            block_col_indices: DenseStorageDynamic::new(),
            row_pointers,
            rows,
            cols,
            block_rows,
            block_cols,
            entries: 0,
        }
    }

    pub fn rows(&self) -> usize {
        self.rows
    }

    pub fn cols(&self) -> usize {
        self.cols
    }

    pub fn get(&self, i: usize, j: usize) -> T
    where
        T: Copy + Default,
    {
        assert!(i < self.rows && j < self.cols);
        let block_row = i / self.block_rows;
        let block_col = j / self.block_cols;
        let local_i = i % self.block_rows;
        let local_j = j % self.block_cols;

        let row_ptr = self.row_pointers.data();
        let block_size = self.block_rows * self.block_cols;

        for k in (row_ptr[block_row] as usize)..(row_ptr[block_row + 1] as usize) {
            if self.block_col_indices.data()[k] == block_col as u32 {
                let block_offset = k * block_size;
                let elem_offset = local_i * self.block_cols + local_j;
                return self.block_vals.data()[block_offset + elem_offset];
            }
        }
        T::default()
    }
}

impl<T> SparseStorage<T> for SparseMatrixBCRS<T>
where
    T: Copy
        + Default
        + From<u8>
        + std::ops::Add<Output = T>
        + std::ops::AddAssign
        + Mul<Output = T>
        + 'static,
{
    fn from_triplets(rows: usize, cols: usize, triplets: &[Triplet<T>]) -> Self {
        const SIZE: usize = 2;
        let entries = merged(rows, cols, triplets);
        let block = |t: &Triplet<T>| (t.i / SIZE as u32, t.j / SIZE as u32);
        let blocks: BTreeSet<(u32, u32)> = entries.iter().map(block).collect();
        let blocks: Vec<_> = blocks.into_iter().collect();

        let mut mat = SparseMatrixBCRS::with_dimensions(rows, cols, SIZE, SIZE);
        mat.entries = entries.len();
        mat.block_vals.resize(blocks.len() * SIZE * SIZE);
        for t in &entries {
            let k = blocks.partition_point(|&b| b < block(t));
            let place = (t.i as usize % SIZE) * SIZE + t.j as usize % SIZE;
            mat.block_vals.data_mut()[k * SIZE * SIZE + place] = t.val;
        }
        for (row, start) in mat.row_pointers.data_mut().iter_mut().enumerate() {
            *start = blocks.partition_point(|&(r, _)| (r as usize) < row) as u32;
        }
        let columns: Vec<u32> = blocks.iter().map(|&(_, column)| column).collect();
        mat.block_col_indices = DenseStorageDynamic::from_slice(&columns);
        mat
    }

    fn get(&self, i: usize, j: usize) -> T {
        self.get(i, j)
    }

    fn rows(&self) -> usize {
        self.rows
    }

    fn cols(&self) -> usize {
        self.cols
    }

    fn nnz(&self) -> usize {
        self.entries
    }

    fn mul_vector(&self, x: &Vector<T>) -> Vector<T> {
        assert_eq!(self.cols(), x.rows());
        let mut out = Vector::with_capacity(self.rows());
        out.set_zero();

        let num_block_rows = (self.rows + self.block_rows - 1) / self.block_rows;
        let row_ptr = self.row_pointers.data();
        let block_col_idx = self.block_col_indices.data();
        let block_vals = self.block_vals.data();
        let block_size = self.block_rows * self.block_cols;

        for block_row in 0..num_block_rows {
            for k in (row_ptr[block_row] as usize)..(row_ptr[block_row + 1] as usize) {
                let block_col = block_col_idx[k] as usize;
                let block_offset = k * block_size;

                for local_i in 0..self.block_rows {
                    let global_i = block_row * self.block_rows + local_i;
                    if global_i >= self.rows {
                        break;
                    }
                    for local_j in 0..self.block_cols {
                        let global_j = block_col * self.block_cols + local_j;
                        if global_j >= self.cols {
                            break;
                        }
                        let elem_offset = local_i * self.block_cols + local_j;
                        out.set(
                            global_i,
                            out.get(global_i)
                                + block_vals[block_offset + elem_offset] * x.get(global_j),
                        );
                    }
                }
            }
        }
        out
    }

    fn mul_vector_transpose(&self, x: &Vector<T>) -> Vector<T> {
        assert_eq!(self.rows(), x.rows());
        let mut out = Vector::with_capacity(self.cols());
        out.set_zero();

        let num_block_rows = (self.rows + self.block_rows - 1) / self.block_rows;
        let row_ptr = self.row_pointers.data();
        let block_col_idx = self.block_col_indices.data();
        let block_vals = self.block_vals.data();
        let block_size = self.block_rows * self.block_cols;

        for block_row in 0..num_block_rows {
            for k in (row_ptr[block_row] as usize)..(row_ptr[block_row + 1] as usize) {
                let block_col = block_col_idx[k] as usize;
                let block_offset = k * block_size;

                for local_j in 0..self.block_cols {
                    let global_j = block_col * self.block_cols + local_j;
                    if global_j >= self.cols {
                        break;
                    }
                    for local_i in 0..self.block_rows {
                        let global_i = block_row * self.block_rows + local_i;
                        if global_i >= self.rows {
                            break;
                        }
                        let elem_offset = local_i * self.block_cols + local_j;
                        out.set(
                            global_j,
                            out.get(global_j)
                                + block_vals[block_offset + elem_offset] * x.get(global_i),
                        );
                    }
                }
            }
        }
        out
    }
}

// ============================================================================
// JDS (Jagged Diagonal Storage)
// ============================================================================

/// Sparse matrix using Jagged Diagonal Storage (JDS) format.
/// Optimized for parallel processing and vectorization.
/// Triplets at the same place are added up to one entry.
///
/// The rows are sorted by length. The first entries of all rows are stored first, then all second
/// ones, and so on.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SparseMatrixJDS<T> {
    vals: DenseStorageDynamic<T>,
    col_indices: DenseStorageDynamic<u32>,
    jagged_pointers: DenseStorageDynamic<u32>,
    /// The rows from the longest to the shortest.
    permutation: DenseStorageDynamic<u32>,
    rows: usize,
    cols: usize,
}

impl<T: Default> SparseMatrixJDS<T> {
    pub fn new() -> Self {
        Self {
            vals: DenseStorageDynamic::new(),
            col_indices: DenseStorageDynamic::new(),
            jagged_pointers: DenseStorageDynamic::new(),
            permutation: DenseStorageDynamic::new(),
            rows: 0,
            cols: 0,
        }
    }

    pub fn rows(&self) -> usize {
        self.rows
    }

    pub fn cols(&self) -> usize {
        self.cols
    }

    /// All entries, one jagged diagonal after the other.
    fn numbers(&self) -> impl Iterator<Item = (usize, usize, T)>
    where
        T: Copy,
    {
        self.jagged_pointers.data().windows(2).flat_map(|ends| {
            let range = ends[0] as usize..ends[1] as usize;
            let (vals, cols) = (
                &self.vals.data()[range.clone()],
                &self.col_indices.data()[range],
            );
            let rows = self.permutation.data().iter();
            rows.zip(vals.iter().zip(cols))
                .map(|(&i, (&value, &j))| (i as usize, j as usize, value))
        })
    }
}

impl<T> SparseStorage<T> for SparseMatrixJDS<T>
where
    T: Copy
        + Default
        + From<u8>
        + std::ops::Add<Output = T>
        + std::ops::AddAssign
        + Mul<Output = T>
        + 'static,
{
    fn from_triplets(rows: usize, cols: usize, triplets: &[Triplet<T>]) -> Self {
        let entries = merged(rows, cols, triplets);
        let row = |i: u32| {
            let start = entries.partition_point(|t| t.i < i);
            &entries[start..entries.partition_point(|t| t.i <= i)]
        };
        let mut permutation: Vec<u32> = (0..rows as u32).collect();
        permutation.sort_by_key(|&i| Reverse(row(i).len()));

        let (mut vals, mut col_indices, mut jagged_pointers) = (Vec::new(), Vec::new(), vec![0]);
        let longest = permutation.first().map_or(0, |&i| row(i).len());
        for k in 0..longest {
            for t in permutation.iter().map_while(|&i| row(i).get(k)) {
                vals.push(t.val);
                col_indices.push(t.j);
            }
            jagged_pointers.push(vals.len() as u32);
        }

        Self {
            vals: DenseStorageDynamic::from_slice(&vals),
            col_indices: DenseStorageDynamic::from_slice(&col_indices),
            jagged_pointers: DenseStorageDynamic::from_slice(&jagged_pointers),
            permutation: DenseStorageDynamic::from_slice(&permutation),
            rows,
            cols,
        }
    }

    fn get(&self, i: usize, j: usize) -> T {
        assert!(i < self.rows && j < self.cols);
        let mut rows = self.permutation.data().iter();
        let place = rows.position(|&row| row as usize == i).unwrap_or(self.rows);
        let ends = self.jagged_pointers.data().windows(2);
        let mut places = ends
            .map(|ends| (ends[0] as usize + place, ends[1] as usize))
            .take_while(|(k, end)| k < end);
        let found = places.find(|&(k, _)| self.col_indices.data()[k] as usize == j);
        found.map_or(T::default(), |(k, _)| self.vals.data()[k])
    }

    fn rows(&self) -> usize {
        self.rows
    }

    fn cols(&self) -> usize {
        self.cols
    }

    fn nnz(&self) -> usize {
        self.vals.size()
    }

    fn mul_vector(&self, x: &Vector<T>) -> Vector<T> {
        assert_eq!(self.cols(), x.rows());
        multiply(self.rows, self.numbers(), x)
    }

    fn mul_vector_transpose(&self, x: &Vector<T>) -> Vector<T> {
        assert_eq!(self.rows(), x.rows());
        multiply(self.cols, self.numbers().map(|(i, j, v)| (j, i, v)), x)
    }
}

// ============================================================================
// SKS (Skyline Storage)
// ============================================================================

/// Sparse matrix using Skyline Storage (SKS) format.
/// Efficient if all entries are close to the diagonal.
/// Triplets at the same place are added up to one entry.
///
/// Each row is stored from its first entry up to the diagonal, and each column from its first entry
/// down to the diagonal. The zeros in between are stored too, but `nnz` does not count them.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SparseMatrixSKS<T> {
    vals: DenseStorageDynamic<T>,
    /// Where each line starts: first the rows, then the columns.
    line_pointers: DenseStorageDynamic<u32>,
    rows: usize,
    cols: usize,
    entries: usize,
}

impl<T: Default> SparseMatrixSKS<T> {
    pub fn new() -> Self {
        Self::with_dimensions(0, 0)
    }

    pub fn with_dimensions(rows: usize, cols: usize) -> Self {
        Self {
            vals: DenseStorageDynamic::new(),
            line_pointers: DenseStorageDynamic::with_capacity(rows + cols + 1),
            rows,
            cols,
            entries: 0,
        }
    }

    pub fn rows(&self) -> usize {
        self.rows
    }

    pub fn cols(&self) -> usize {
        self.cols
    }

    /// The line that holds a place of the matrix, and the position along this line.
    fn place(&self, i: usize, j: usize) -> (usize, usize) {
        if j <= i { (i, j) } else { (self.rows + j, i) }
    }

    /// The position where a line ends: at the diagonal, or at the edge of the matrix.
    fn end(&self, line: usize) -> usize {
        match line.checked_sub(self.rows) {
            None => (line + 1).min(self.cols),
            Some(column) => column.min(self.rows),
        }
    }

    /// The position where a line starts, and its numbers.
    fn line(&self, line: usize) -> (usize, &[T]) {
        let pointers = self.line_pointers.data();
        let vals = &self.vals.data()[pointers[line] as usize..pointers[line + 1] as usize];
        (self.end(line) - vals.len(), vals)
    }

    /// All stored numbers, one line after the other.
    fn numbers(&self) -> impl Iterator<Item = (usize, usize, T)>
    where
        T: Copy,
    {
        (0..self.rows + self.cols).flat_map(move |line| {
            let (start, vals) = self.line(line);
            let column = line.checked_sub(self.rows);
            (start..).zip(vals).map(move |(k, &value)| match column {
                None => (line, k, value),
                Some(column) => (k, column, value),
            })
        })
    }
}

impl<T> SparseStorage<T> for SparseMatrixSKS<T>
where
    T: Copy
        + Default
        + From<u8>
        + std::ops::Add<Output = T>
        + std::ops::AddAssign
        + Mul<Output = T>,
{
    fn from_triplets(rows: usize, cols: usize, triplets: &[Triplet<T>]) -> Self {
        let entries = merged(rows, cols, triplets);
        let mut mat = SparseMatrixSKS::with_dimensions(rows, cols);
        mat.entries = entries.len();

        let mut lengths = vec![0; rows + cols];
        for t in &entries {
            let (line, k) = mat.place(t.i as usize, t.j as usize);
            lengths[line] = lengths[line].max(mat.end(line) - k);
        }
        let mut size = 0;
        for (start, length) in mat.line_pointers.data_mut()[1..].iter_mut().zip(lengths) {
            size += length;
            *start = size as u32;
        }
        mat.vals.resize(size);
        for t in &entries {
            let (line, k) = mat.place(t.i as usize, t.j as usize);
            let end = mat.line_pointers.data()[line + 1] as usize;
            let from_end = mat.end(line) - k;
            mat.vals.data_mut()[end - from_end] = t.val;
        }
        mat
    }

    fn get(&self, i: usize, j: usize) -> T {
        assert!(i < self.rows && j < self.cols);
        let (line, k) = self.place(i, j);
        let (start, vals) = self.line(line);
        k.checked_sub(start).map_or(T::default(), |k| vals[k])
    }

    fn rows(&self) -> usize {
        self.rows
    }

    fn cols(&self) -> usize {
        self.cols
    }

    fn nnz(&self) -> usize {
        self.entries
    }

    fn mul_vector(&self, x: &Vector<T>) -> Vector<T> {
        assert_eq!(self.cols(), x.rows());
        multiply(self.rows, self.numbers(), x)
    }

    fn mul_vector_transpose(&self, x: &Vector<T>) -> Vector<T> {
        assert_eq!(self.rows(), x.rows());
        multiply(self.cols, self.numbers().map(|(i, j, v)| (j, i, v)), x)
    }
}
