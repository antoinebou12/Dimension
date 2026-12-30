//! Adam: walking downhill with a step of its own for each unknown.
//!
//! [`descend`](super::descent::descend) multiplies all slopes with the same rate. If one direction is
//! a hundred times as steep as another, no rate is right for both. Adam keeps two averages for each
//! unknown that slowly forget: one of the slope and one of its square. A step is the first divided by
//! the root of the second. The size of the slope cancels, so each unknown moves by about `rate` as
//! long as its slope keeps its sign.
//!
//! The method is made of three parts, and each of them can be left out:
//!
//! | `keep_slope` | `measure` | `correct` | is known as |
//! |---|---|---|---|
//! | 0 | no | any | gradient descent |
//! | 0.9 | no | no | momentum, whose own rate is `1 − keep_slope` times this one |
//! | 0 | yes | no | RMSprop, on the first slides with `keep_square` = 0.9 |
//! | 0.9 | yes | yes | Adam |
//!
//! One step costs O(n) for `n` unknowns, and the averages need two numbers for each of them.
//! [`language::adam`](crate::language::adam) has the version for the weights of a network, which
//! also pulls them toward zero.
//!
//! Sources:
//! - D. Kingma and J. Ba, "Adam: A Method for Stochastic Optimization", 2015, algorithm 1.
//! - G. Hinton, "Neural Networks for Machine Learning", 2012, lecture 6, for RMSprop by T. Tieleman.
//! - S. Reddi, S. Kale and S. Kumar, "On the Convergence of Adam and Beyond", 2018, for an example
//!   where it walks to the wrong side.

/// Avoids a division by zero.
const TINY: f64 = 1e-8;

/// Gradient descent with its own step length for each unknown.
///
/// # Examples
/// ```
/// use algorithms::optimization::adam::Adam;
///
/// // Two slopes of very different size, and both unknowns go by the rate.
/// let mut place = [0.0, 0.0];
/// let mut adam = Adam::new(2);
/// adam.step(&mut place, &[0.02, -500.0], 0.1);
/// assert!((place[0] + 0.1).abs() < 1e-6 && (place[1] - 0.1).abs() < 1e-6);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Adam {
    /// How much of the average slope stays in each step, from 0 to just below 1. The paper calls it
    /// β₁ and takes 0.9. With 0, only the slope of this step counts.
    pub keep_slope: f64,
    /// How much of the average square stays in each step, from 0 to just below 1. The paper calls it
    /// β₂ and takes 0.999.
    pub keep_square: f64,
    /// Whether the step is divided by the root of the average square.
    pub measure: bool,
    /// Whether the averages are corrected for their start at zero.
    pub correct: bool,
    slope: Vec<f64>,
    square: Vec<f64>,
    steps: i32,
}

impl Adam {
    /// Starts with empty averages for `size` unknowns, and with the settings of the paper.
    #[must_use]
    pub fn new(size: usize) -> Self {
        Self {
            keep_slope: 0.9,
            keep_square: 0.999,
            measure: true,
            correct: true,
            slope: vec![0.0; size],
            square: vec![0.0; size],
            steps: 0,
        }
    }

    /// The average slope and the average square of one unknown, as they are stored.
    ///
    /// # Panics
    /// If there is no such unknown.
    #[must_use]
    pub fn stored(&self, unknown: usize) -> (f64, f64) {
        (self.slope[unknown], self.square[unknown])
    }

    /// The average slope of one unknown and the root of its average square, as the last step has used
    /// them. Their ratio times the rate is the step.
    ///
    /// # Panics
    /// If there is no such unknown.
    #[must_use]
    pub fn averages(&self, unknown: usize) -> (f64, f64) {
        let (slope, square) = self.stored(unknown);
        let (slope_part, square_part) = self.parts();
        (slope / slope_part, (square / square_part).sqrt())
    }

    /// The averages start at zero. After a few steps, they hold only this part of a full average.
    fn parts(&self) -> (f64, f64) {
        if self.correct {
            let part = |keep: f64| 1.0 - keep.powi(self.steps.max(1));
            (part(self.keep_slope), part(self.keep_square))
        } else {
            (1.0, 1.0)
        }
    }

    /// One step.
    ///
    /// # Panics
    /// If there is not one slope for each unknown.
    pub fn step(&mut self, place: &mut [f64], slope: &[f64], rate: f64) {
        assert_eq!(slope.len(), self.slope.len(), "one slope for each unknown");
        assert_eq!(place.len(), slope.len(), "one slope for each unknown");
        self.steps = self.steps.saturating_add(1);
        let (slope_part, square_part) = self.parts();
        for (i, s) in slope.iter().enumerate() {
            let first = &mut self.slope[i];
            let second = &mut self.square[i];
            *first = self.keep_slope * *first + (1.0 - self.keep_slope) * s;
            *second = self.keep_square * *second + (1.0 - self.keep_square) * s * s;
            let size = if self.measure {
                (*second / square_part).sqrt() + TINY
            } else {
                1.0
            };
            place[i] -= rate * (*first / slope_part) / size;
        }
    }
}
