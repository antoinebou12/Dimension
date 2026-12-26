//! Heat that spreads, and the Poisson equation, on a grid of square cells.
//!
//! Heat flows from hot to cold, so each cell moves towards the mean of its neighbors. The operator
//! behind this is the Laplacian: the sum of the neighbors, minus the cell itself as often as it has
//! neighbors. The Poisson equation asks the question the other way around: which temperatures does
//! a plate have in the end, if we know where heat comes in? Its solvers also give a time step that
//! never explodes.
//!
//! One pass over the grid costs O(cells). The solvers differ in how many passes they need.

/// Shape of a plate, and the cells that keep their value.
///
/// Values are flat slices, row by row. The edges of the plate are insulated: no heat goes through
/// them. A cell that is `fixed` keeps its value whatever its neighbors do, like a wall that a
/// heater keeps warm.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plate {
    /// Cells per row.
    pub width: usize,
    /// Which cells keep their value, row by row.
    pub fixed: Vec<bool>,
}

/// An equation for every cell that is not fixed: `keep · u − spread · Laplacian(u) = source`.
///
/// With `keep` = 0 and `spread` = 1 this is the Poisson equation. With `keep` = 1 it is one step of
/// heat, where `source` holds the temperatures before the step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Equation {
    /// Weight of the cell itself.
    pub keep: f64,
    /// Weight of the differences to its neighbors.
    pub spread: f64,
}

/// The Poisson equation, `−Laplacian(u) = source`.
pub const POISSON: Equation = Equation {
    keep: 0.0,
    spread: 1.0,
};

/// The explicit step explodes if `rate` is larger than this.
pub const MAX_RATE: f64 = 0.25;

impl Plate {
    /// A plate without fixed cells.
    #[must_use]
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            fixed: vec![false; width * height],
        }
    }

    /// Sum of the direct neighbors of a cell, and how many there are.
    #[inline]
    fn neighbors(&self, u: &[f64], i: usize) -> (f64, f64) {
        let x = i % self.width;
        let mut sum = 0.0;
        let mut count = 0.0;
        let mut look = |exists: bool, at: usize| {
            if exists {
                sum += u[at];
                count += 1.0;
            }
        };
        look(x > 0, i.wrapping_sub(1));
        look(x + 1 < self.width, i + 1);
        look(i >= self.width, i.wrapping_sub(self.width));
        look(i + self.width < u.len(), i + self.width);
        (sum, count)
    }

    /// Writes the Laplacian of `u` to `out`: how much each cell is below the mean of its neighbors,
    /// times their number. Fixed cells get zero.
    pub fn laplacian(&self, u: &[f64], out: &mut [f64]) {
        /// Adds what comes from the neighbors on one side.
        fn flow(out: &mut [f64], cells: &[f64], neighbors: &[f64]) {
            for ((out, cell), neighbor) in out.iter_mut().zip(cells).zip(neighbors) {
                *out += neighbor - cell;
            }
        }
        // One side after the other for a whole row, so the processor can do several cells at once.
        let width = self.width.max(1);
        let row = |y: usize| &u[y * width..][..width];
        for (y, out) in out.chunks_exact_mut(width).enumerate() {
            let cells = row(y);
            out.fill(0.0);
            flow(&mut out[1..], &cells[1..], cells);
            flow(out, cells, &cells[1..]);
            if y > 0 {
                flow(out, cells, row(y - 1));
            }
            if (y + 1) * width < u.len() {
                flow(out, cells, row(y + 1));
            }
            for (out, &fixed) in out.iter_mut().zip(&self.fixed[y * width..]) {
                *out = if fixed { 0.0 } else { *out };
            }
        }
    }

    /// One explicit step of heat: every cell moves towards its neighbors as they are now.
    ///
    /// `rate` is the conductivity α times the step of time, divided by the area of a cell. It must
    /// not be more than [`MAX_RATE`]. With more, a cell jumps to the other side of the mean of its
    /// neighbors, a bit further each time. `scratch` has the size of the plate.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::fields::diffusion::Plate;
    ///
    /// // One hot cell in a row of three gives heat to both sides, and none gets lost.
    /// let mut u = [0.0, 8.0, 0.0];
    /// Plate::new(3, 1).heat_explicit(&mut u, 0.25, &mut [0.0; 3]);
    /// assert_eq!(u, [2.0, 4.0, 2.0]);
    /// ```
    pub fn heat_explicit(&self, u: &mut [f64], rate: f64, scratch: &mut [f64]) {
        self.laplacian(u, scratch);
        for (u, change) in u.iter_mut().zip(scratch) {
            *u += rate * *change;
        }
    }

    /// One implicit step of heat: every cell moves towards its neighbors as they will be after the
    /// step. This never explodes, but it takes a solver. Returns the number of its iterations.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::fields::diffusion::{ConjugateGradient, Plate};
    ///
    /// // A step that is 4000 times too long for the explicit way: all cells are equally warm.
    /// let mut u = [0.0, 9.0, 0.0];
    /// Plate::new(3, 1).heat_implicit(&mut u, 1000.0, &mut ConjugateGradient::default());
    /// assert!(u.iter().all(|t| (t - 3.0).abs() < 0.01));
    /// ```
    pub fn heat_implicit(&self, u: &mut [f64], rate: f64, solver: &mut ConjugateGradient) -> usize {
        let step = Equation {
            keep: 1.0,
            spread: rate,
        };
        let before = u.to_vec();
        solver.solve(self, step, u, &before, 1e-6, 1000)
    }

    /// One pass of Jacobi: every cell takes the value that fits to the old values of its neighbors.
    /// `scratch` has the size of the plate.
    pub fn jacobi(&self, equation: Equation, u: &mut [f64], source: &[f64], scratch: &mut [f64]) {
        for (i, new) in scratch.iter_mut().enumerate() {
            *new = if self.fixed[i] {
                u[i]
            } else {
                self.fitting(equation, u, source[i], i)
            };
        }
        u.copy_from_slice(scratch);
    }

    /// One pass of successive over-relaxation: every cell takes the value that fits to its
    /// neighbors, and goes a bit further in the same direction.
    ///
    /// Cells later in the pass already see the new values. With `overshoot` = 1, this is the method
    /// of Gauss and Seidel. Between 1 and 2 it can be much faster, see [`best_overshoot`].
    pub fn over_relax(&self, equation: Equation, u: &mut [f64], source: &[f64], overshoot: f64) {
        for i in 0..u.len() {
            if !self.fixed[i] {
                u[i] += overshoot * (self.fitting(equation, u, source[i], i) - u[i]);
            }
        }
    }

    /// The value of a cell that fulfills its own equation, if its neighbors stay.
    #[inline]
    fn fitting(&self, equation: Equation, u: &[f64], source: f64, i: usize) -> f64 {
        let (sum, count) = self.neighbors(u, i);
        (source + equation.spread * sum) / (equation.keep + equation.spread * count)
    }

    /// Writes what is missing in each equation to `out`: `source − keep · u + spread ·
    /// Laplacian(u)`. Fixed cells get zero.
    pub fn residual(&self, equation: Equation, u: &[f64], source: &[f64], out: &mut [f64]) {
        self.laplacian(u, out);
        for (i, out) in out.iter_mut().enumerate() {
            if !self.fixed[i] {
                *out = source[i] - equation.keep * u[i] + equation.spread * *out;
            }
        }
    }
}

/// The overshoot that makes [`Plate::over_relax`] fastest for the Poisson equation on a square with
/// `side` free cells between fixed edges (Young, 1954).
#[must_use]
pub fn best_overshoot(side: usize) -> f64 {
    2.0 / (1.0 + (std::f64::consts::PI / (side + 1) as f64).sin())
}

/// Conjugate gradients, a solver that never goes in the same direction twice.
///
/// The solution is the lowest point of a bowl with as many directions as there are cells. Going
/// straight downhill zigzags. This method chooses each direction so that it does not spoil what the
/// ones before have reached. It works for symmetric equations like these, and only needs the
/// Laplacian, never a matrix.
///
/// Hestenes and Stiefel, *Methods of conjugate gradients for solving linear systems*, 1952.
#[derive(Debug, Clone, Default)]
pub struct ConjugateGradient {
    residual: Vec<f64>,
    direction: Vec<f64>,
    effect: Vec<f64>,
    size: f64,
}

impl ConjugateGradient {
    /// Prepares the solver for a new problem. `u` is the first guess.
    pub fn start(&mut self, plate: &Plate, equation: Equation, u: &[f64], source: &[f64]) {
        self.residual.resize(u.len(), 0.0);
        self.effect.resize(u.len(), 0.0);
        plate.residual(equation, u, source, &mut self.residual);
        self.direction.clone_from(&self.residual);
        self.size = dot(&self.residual, &self.residual);
    }

    /// One iteration, which costs about as much as one pass of the other solvers. Returns how much
    /// is missing in all equations together, as the root of the sum of the squares.
    pub fn iterate(&mut self, plate: &Plate, equation: Equation, u: &mut [f64]) -> f64 {
        if self.size == 0.0 {
            return 0.0;
        }
        plate.laplacian(&self.direction, &mut self.effect);
        for (effect, direction) in self.effect.iter_mut().zip(&self.direction) {
            *effect = equation.keep * direction - equation.spread * *effect;
        }
        // Go in this direction until the ground is flat.
        let far = self.size / dot(&self.direction, &self.effect);
        for (i, u) in u.iter_mut().enumerate() {
            *u += far * self.direction[i];
            self.residual[i] -= far * self.effect[i];
        }
        // The next direction is straight downhill, corrected by the last one.
        let size = dot(&self.residual, &self.residual);
        let correction = size / self.size;
        for (direction, residual) in self.direction.iter_mut().zip(&self.residual) {
            *direction = residual + correction * *direction;
        }
        self.size = size;
        size.sqrt()
    }

    /// Improves `u` until the part that is missing in the equations is `tolerance` times smaller
    /// than the source, or after `limit` iterations. Returns the number of iterations.
    ///
    /// A Poisson equation without any fixed cell has a solution only if its source adds up to zero.
    pub fn solve(
        &mut self,
        plate: &Plate,
        equation: Equation,
        u: &mut [f64],
        source: &[f64],
        tolerance: f64,
        limit: usize,
    ) -> usize {
        self.start(plate, equation, u, source);
        let goal = tolerance * dot(source, source).sqrt().max(self.size.sqrt());
        let mut left = self.size.sqrt();
        let mut count = 0;
        while left > goal && count < limit {
            left = self.iterate(plate, equation, u);
            count += 1;
        }
        count
    }
}

/// Sum of the products. Four sums side by side are faster than one, because the processor does not
/// have to wait for the last addition before it starts the next.
fn dot(a: &[f64], b: &[f64]) -> f64 {
    let (a, a_rest) = a.as_chunks::<4>();
    let (b, b_rest) = b.as_chunks::<4>();
    let mut sums = [0.0; 4];
    for (a, b) in a.iter().zip(b) {
        for (sum, (x, y)) in sums.iter_mut().zip(a.iter().zip(b)) {
            *sum += x * y;
        }
    }
    let rest: f64 = a_rest.iter().zip(b_rest).map(|(x, y)| x * y).sum();
    sums.iter().sum::<f64>() + rest
}
