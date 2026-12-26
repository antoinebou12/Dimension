//! The Poisson equation with several grids at once, in O(cells).
//!
//! A few passes of Gauss-Seidel make the error smooth, but they hardly make it smaller. A smooth
//! error does not need a fine grid: with every second point, it is as easy to see, and a wave of the
//! error is only half as many cells long. So multigrid corrects the rest on a coarser grid, which
//! does the same with an even coarser one. The error falls by about the same factor in each cycle,
//! no matter how large the grid is.
//!
//! Brandt, *Multi-level adaptive solutions to boundary-value problems*, 1977.

use super::diffusion::{POISSON, Plate};

/// Grids from fine to coarse, for a square whose border has the value zero.
///
/// # Examples
///
/// ```
/// use algorithms::fields::multigrid::Multigrid;
///
/// // Heat comes in at one point in the middle of a plate with cold edges.
/// let side = 65;
/// let mut source = vec![0.0; side * side];
/// source[32 * side + 32] = 1.0;
/// let mut u = vec![0.0; side * side];
/// let mut grids = Multigrid::new(side);
/// let left = (0..8).map(|_| grids.cycle(&mut u, &source)).last();
/// assert!(left < Some(1e-6));
/// ```
#[derive(Debug, Clone)]
pub struct Multigrid {
    grids: Vec<Grid>,
}

#[derive(Debug, Clone)]
struct Grid {
    side: usize,
    plate: Plate,
    u: Vec<f64>,
    source: Vec<f64>,
    residual: Vec<f64>,
}

impl Multigrid {
    /// Makes room for a square with `side` × `side` points, the border included.
    ///
    /// # Panics
    ///
    /// If `side` is not a power of two plus one, like 65 or 129, or is less than 3.
    #[must_use]
    pub fn new(side: usize) -> Self {
        let halves = side.wrapping_sub(1);
        assert!(
            halves >= 2 && halves.is_power_of_two(),
            "wrong size: {side}"
        );
        let sides = std::iter::successors(Some(halves), |&n| (n > 2).then_some(n / 2));
        let grid = |halves: usize| {
            let side = halves + 1;
            let mut plate = Plate::new(side, side);
            for (i, fixed) in plate.fixed.iter_mut().enumerate() {
                let (x, y) = (i % side, i / side);
                *fixed = x == 0 || y == 0 || x == halves || y == halves;
            }
            Grid {
                side,
                plate,
                u: vec![0.0; side * side],
                source: vec![0.0; side * side],
                residual: vec![0.0; side * side],
            }
        };
        Self {
            grids: sides.map(grid).collect(),
        }
    }

    /// One V-cycle: down to the coarsest grid and up again. It improves `u`, and returns how much
    /// was missing in all equations before, as the root of the sum of the squares.
    ///
    /// It costs about as much as seven passes over the fine grid.
    ///
    /// # Panics
    ///
    /// If `u` or `source` does not have the size of the square.
    pub fn cycle(&mut self, u: &mut [f64], source: &[f64]) -> f64 {
        let fine = &mut self.grids[0];
        fine.u.copy_from_slice(u);
        fine.source.copy_from_slice(source);
        fine.plate.residual(POISSON, u, source, &mut fine.residual);
        let missing = fine.residual.iter().map(|r| r * r).sum::<f64>().sqrt();
        improve(&mut self.grids);
        u.copy_from_slice(&self.grids[0].u);
        missing
    }
}

/// Improves the solution of the first grid with the help of all the others.
fn improve(grids: &mut [Grid]) {
    let Some((fine, others)) = grids.split_first_mut() else {
        return;
    };
    fine.smooth();
    if let Some(coarse) = others.first_mut() {
        fine.plate
            .residual(POISSON, &fine.u, &fine.source, &mut fine.residual);
        fine.restrict_to(coarse);
        coarse.u.fill(0.0);
        improve(others);
        fine.add_from(&others[0]);
    }
    fine.smooth();
}

impl Grid {
    fn smooth(&mut self) {
        for _ in 0..2 {
            self.plate
                .over_relax(POISSON, &mut self.u, &self.source, 1.0);
        }
    }

    /// Asks the coarse grid for what is still missing here. Each coarse point takes the mean of the
    /// nine points around it, where the nearer ones count more.
    fn restrict_to(&self, coarse: &mut Self) {
        let r = &self.residual;
        for y in 1..coarse.side - 1 {
            for x in 1..coarse.side - 1 {
                let i = 2 * (y * self.side + x);
                let (up, down) = (i - self.side, i + self.side);
                let edges = r[i - 1] + r[i + 1] + r[up] + r[down];
                let corners = r[up - 1] + r[up + 1] + r[down - 1] + r[down + 1];
                let mean = (4.0 * r[i] + 2.0 * edges + corners) / 16.0;
                // The cells have four times the area there, so they get four times the heat.
                coarse.source[y * coarse.side + x] = 4.0 * mean;
            }
        }
    }

    /// Adds the correction of the coarse grid. A point between coarse points takes their mean.
    fn add_from(&mut self, coarse: &Self) {
        for y in 1..self.side - 1 {
            for x in 1..self.side - 1 {
                let at = |x: usize, y: usize| coarse.u[y * coarse.side + x];
                let (left, right) = (x / 2, x.div_ceil(2));
                let (up, down) = (y / 2, y.div_ceil(2));
                let sum = at(left, up) + at(right, up) + at(left, down) + at(right, down);
                self.u[y * self.side + x] += 0.25 * sum;
            }
        }
    }
}
