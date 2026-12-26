//! AdamW: walks downhill, with its own step length for every weight.
//!
//! The gradient says which way is up, but its size says little about how far to go. Adam keeps two
//! running averages for each weight, one of the gradient and one of its square. The first gives a
//! steady direction, and dividing by the root of the second makes all steps about equally long.
//! The W stands for weight decay: every step also pulls the weights a little toward zero.
//!
//! Kingma and Ba, *Adam: A Method for Stochastic Optimization*, 2015. Loshchilov and Hutter,
//! *Decoupled Weight Decay Regularization*, 2019.

/// The optimizer with its two averages for each weight.
///
/// # Examples
///
/// ```
/// use algorithms::language::adam::AdamW;
///
/// // Finds the lowest point of (x − 3)², whose gradient is 2 (x − 3).
/// let mut x = [0.0];
/// let mut optimizer = AdamW::new(1);
/// optimizer.decay = 0.0;
/// for _ in 0..500 {
///     let gradient = [2.0 * (x[0] - 3.0)];
///     optimizer.update(&mut x, &gradient, 0.05);
/// }
/// assert!((x[0] - 3.0).abs() < 0.01);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct AdamW {
    /// How much of the average gradient stays in each step. Usually 0.9.
    pub keep_gradient: f32,
    /// How much of the average squared gradient stays in each step. Usually 0.999, or 0.99 for a
    /// short training.
    pub keep_square: f32,
    /// How strongly the weights are pulled toward zero. Usually 0.01.
    pub decay: f32,
    gradient: Vec<f32>,
    square: Vec<f32>,
    steps: i32,
}

impl AdamW {
    /// Starts for this number of weights, with the usual settings.
    #[must_use]
    pub fn new(weights: usize) -> Self {
        Self {
            keep_gradient: 0.9,
            keep_square: 0.999,
            decay: 0.01,
            gradient: vec![0.0; weights],
            square: vec![0.0; weights],
            steps: 0,
        }
    }

    /// Number of updates so far.
    #[must_use]
    pub fn steps(&self) -> i32 {
        self.steps
    }

    /// The two averages of one weight, corrected for their start at zero: the average gradient, and
    /// the root of the average square. Their ratio times the rate is the step.
    ///
    /// # Panics
    ///
    /// If there is no such weight.
    #[must_use]
    pub fn averages(&self, weight: usize) -> (f32, f32) {
        let (fix_m, fix_v) = self.corrections();
        let square = self.square[weight] * fix_v;
        (self.gradient[weight] * fix_m, square.sqrt())
    }

    /// The averages start at zero, so the first ones are too small. These factors correct that.
    fn corrections(&self) -> (f32, f32) {
        let missing = |keep: f32| 1.0 - keep.powi(self.steps.max(1));
        let (m, v) = (missing(self.keep_gradient), missing(self.keep_square));
        (1.0 / m, 1.0 / v)
    }

    /// Moves every weight against its gradient. `rate` is about the length of the step.
    ///
    /// # Panics
    ///
    /// If the number of weights changed.
    pub fn update(&mut self, weights: &mut [f32], gradient: &[f32], rate: f32) {
        assert_eq!(weights.len(), self.gradient.len(), "one average per weight");
        assert_eq!(weights.len(), gradient.len(), "one gradient per weight");
        self.steps += 1;
        let (keep_m, keep_v) = (self.keep_gradient, self.keep_square);
        let (fix_m, fix_v) = self.corrections();
        let shrink = 1.0 - rate * self.decay;
        let averages = self.gradient.iter_mut().zip(&mut self.square);
        for ((w, g), (m, v)) in weights.iter_mut().zip(gradient).zip(averages) {
            *m = keep_m * *m + (1.0 - keep_m) * g;
            *v = keep_v * *v + (1.0 - keep_v) * g * g;
            *w = *w * shrink - rate * (*m * fix_m) / ((*v * fix_v).sqrt() + 1e-8);
        }
    }
}

/// Makes a gradient shorter if its length is more than `limit`, and returns the length before.
///
/// One strange example can give a huge gradient. With a limit, it cannot throw the weights far away.
pub fn limit_length(gradient: &mut [f32], limit: f32) -> f32 {
    let length = gradient.iter().map(|g| g * g).sum::<f32>().sqrt();
    if length > limit {
        let scale = limit / length;
        gradient.iter_mut().for_each(|g| *g *= scale);
    }
    length
}
