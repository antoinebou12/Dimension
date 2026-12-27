//! How a graphics card splits work among thousands of small workers.
//!
//! A compute shader is a small program that runs once for each cell of a picture. The runs come in
//! groups, and each group has a small and very fast memory that its members share. The large memory
//! is slow. So a group first copies what all of its members need, waits until everybody is done,
//! and then works from the copy. This module does the same on the processor and counts how often it
//! touches the slow memory.
//!
//! Sources: [WebGPU Shading Language](https://www.w3.org/TR/WGSL/), about groups, shared memory and
//! barriers; M. Harris, *Optimizing Parallel Reduction in CUDA*, 2007.

/// A picture with one number per cell, and the groups that work on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Grid {
    /// Cells in a row.
    pub width: usize,
    /// Number of rows.
    pub height: usize,
    /// Each group works on this many cells in a row, and as many rows.
    pub group: usize,
}

/// A blurred picture, and how often its makers looked into the large memory.
#[derive(Debug, Clone, PartialEq)]
pub struct Blur {
    /// The picture.
    pub cells: Vec<f32>,
    /// Number of cells that were read from the large memory.
    pub reads: usize,
}

impl Grid {
    /// Groups in a row and in a column. The last ones may stick out over the edge.
    ///
    /// ```
    /// use algorithms::rendering::compute::Grid;
    ///
    /// assert_eq!(Grid { width: 100, height: 64, group: 8 }.groups(), [13, 8]);
    /// ```
    #[must_use]
    pub const fn groups(&self) -> [usize; 2] {
        [
            self.width.div_ceil(self.group),
            self.height.div_ceil(self.group),
        ]
    }

    /// The cell at a place. Outside of the picture, it is the closest one at the edge.
    fn cell(&self, x: isize, y: isize) -> usize {
        let x = x.clamp(0, self.width as isize - 1) as usize;
        let y = y.clamp(0, self.height as isize - 1) as usize;
        y * self.width + x
    }

    /// Gives each cell the mean of all cells up to `radius` away in both directions. Every worker
    /// reads all of them from the large memory.
    #[must_use]
    pub fn blur_alone(&self, input: &[f32], radius: usize) -> Blur {
        let (r, mut reads) = (radius as isize, 0);
        let mut cells = vec![0.0; input.len()];
        for (i, cell) in cells.iter_mut().enumerate() {
            let (x, y) = ((i % self.width) as isize, (i / self.width) as isize);
            let mut sum = 0.0;
            for row in y - r..=y + r {
                for column in x - r..=x + r {
                    sum += input[self.cell(column, row)];
                    reads += 1;
                }
            }
            *cell = sum / ((2 * radius + 1).pow(2)) as f32;
        }
        Blur { cells, reads }
    }

    /// The same picture as [`blur_alone`](Self::blur_alone), but each group shares what it reads.
    #[must_use]
    pub fn blur_in_groups(&self, input: &[f32], radius: usize) -> Blur {
        let side = self.group + 2 * radius;
        let mut shared = vec![0.0; side * side];
        let mut cells = vec![0.0; input.len()];
        let mut reads = 0;
        let [columns, rows] = self.groups();
        for group in 0..columns * rows {
            let (left, top) = (group % columns * self.group, group / columns * self.group);
            // First, the members copy the cells of the group and a border around it.
            for (i, copy) in shared.iter_mut().enumerate() {
                let x = (left + i % side) as isize - radius as isize;
                let y = (top + i / side) as isize - radius as isize;
                *copy = input[self.cell(x, y)];
                reads += 1;
            }
            // Here, a graphics card needs a barrier: nobody goes on before all copies are there.
            for y in 0..self.group.min(self.height - top) {
                for x in 0..self.group.min(self.width - left) {
                    let window = (y..=y + 2 * radius)
                        .flat_map(|row| &shared[row * side + x..=row * side + x + 2 * radius]);
                    let mean = window.sum::<f32>() / ((2 * radius + 1).pow(2)) as f32;
                    cells[(top + y) * self.width + left + x] = mean;
                }
            }
        }
        Blur { cells, reads }
    }
}

/// Adds up numbers in pairs, as many workers do it at the same time.
///
/// The result has one row for each round, starting with the numbers themselves. In each round,
/// every worker adds one number of the second half to one of the first half, so half of them is
/// left. A single number that has no partner just waits.
///
/// ```
/// use algorithms::rendering::compute::sum_rounds;
///
/// let rounds = sum_rounds(&[1.0, 2.0, 3.0, 4.0]);
/// assert_eq!(rounds, [vec![1.0, 2.0, 3.0, 4.0], vec![4.0, 6.0], vec![10.0]]);
/// ```
#[must_use]
pub fn sum_rounds(numbers: &[f64]) -> Vec<Vec<f64>> {
    let mut rounds = vec![numbers.to_vec()];
    while let Some(last) = rounds.last().filter(|last| last.len() > 1) {
        let (first, second) = last.split_at(last.len().div_ceil(2));
        let add = |(i, x): (usize, &f64)| x + second.get(i).unwrap_or(&0.0);
        let sums = first.iter().enumerate().map(add).collect();
        rounds.push(sums);
    }
    rounds
}
