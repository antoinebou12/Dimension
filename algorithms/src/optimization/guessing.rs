//! The two simplest searches: guess anywhere, or climb down with random steps.
//!
//! A clever method has to beat both of them. Guessing never gets stuck and learns nothing. The
//! climber learns quickly and gets stuck in the first dip. All other methods lie between them.
//!
//! One step looks at one new place, and costs O(n) for `n` numbers.
//!
//! Sources:
//! - S. Brooks, "A Discussion of Random Methods for Seeking Maxima", 1958, for guessing.
//! - I. Rechenberg, "Evolutionsstrategie", 1973, for the rule that one step in five should help.

use crate::more_statistic::{
    Pcg32,
    distributions::{normal, uniform},
};

/// Looks at random places in a box and remembers the best.
#[derive(Debug, Clone)]
pub struct Guesser {
    half: f64,
    guess: Vec<f64>,
    best: Vec<f64>,
    value: f64,
    random: Pcg32,
}

impl Guesser {
    /// Each of `size` numbers goes from `−half` to `half`.
    #[must_use]
    pub fn new(size: usize, half: f64, seed: u64) -> Self {
        Self {
            half,
            guess: vec![0.0; size],
            best: vec![0.0; size],
            value: f64::INFINITY,
            random: Pcg32::new(seed),
        }
    }

    /// Looks at one more place and returns it.
    pub fn step(&mut self, height: impl Fn(&[f64]) -> f64) -> &[f64] {
        for x in &mut self.guess {
            *x = uniform(&mut self.random, -self.half, self.half);
        }
        let value = height(&self.guess);
        if value < self.value {
            self.value = value;
            self.best.copy_from_slice(&self.guess);
        }
        &self.guess
    }

    /// The best place so far and its height. The height is infinite before the first step.
    #[must_use]
    pub fn best(&self) -> (&[f64], f64) {
        (&self.best, self.value)
    }
}

/// Stands at one place, looks at a random place nearby, and goes there if it is not higher.
///
/// The length of the steps adapts. It grows by half after each step that helps and shrinks a little
/// after each other one, so that it stays the same if one step in five helps. If more of them help,
/// the climber is too careful, and if fewer do, too bold.
#[derive(Debug, Clone)]
pub struct Climber {
    half: f64,
    place: Vec<f64>,
    look: Vec<f64>,
    value: f64,
    reach: f64,
    random: Pcg32,
}

impl Climber {
    /// Starts at a random place in the box where each of `size` numbers goes from `−half` to `half`.
    ///
    /// # Examples
    /// ```
    /// use algorithms::optimization::guessing::Climber;
    ///
    /// let bowl = |p: &[f64]| (p[0] - 1.0).powi(2) + (p[1] + 2.0).powi(2);
    /// let mut climber = Climber::new(2, 5.0, 1, bowl);
    /// for _ in 0..500 {
    ///     climber.step(bowl);
    /// }
    /// assert!(climber.best().1 < 1e-9);
    /// ```
    #[must_use]
    pub fn new(size: usize, half: f64, seed: u64, height: impl Fn(&[f64]) -> f64) -> Self {
        let mut random = Pcg32::new(seed);
        let place: Vec<f64> = (0..size)
            .map(|_| uniform(&mut random, -half, half))
            .collect();
        Self {
            half,
            look: place.clone(),
            value: height(&place),
            place,
            reach: 0.2 * half,
            random,
        }
    }

    /// Looks at one place nearby. Returns whether it went there.
    pub fn step(&mut self, height: impl Fn(&[f64]) -> f64) -> bool {
        for (look, x) in self.look.iter_mut().zip(&self.place) {
            let to = normal(&mut self.random, *x, self.reach);
            *look = to.clamp(-self.half, self.half);
        }
        let value = height(&self.look);
        let better = value <= self.value;
        if better {
            self.value = value;
            self.place.copy_from_slice(&self.look);
            self.reach = (1.5 * self.reach).min(self.half);
        } else {
            self.reach *= 1.5_f64.powf(-0.25);
        }
        better
    }

    /// Where the climber stands, and the height there.
    #[must_use]
    pub fn best(&self) -> (&[f64], f64) {
        (&self.place, self.value)
    }

    /// The usual length of a step along each axis.
    #[must_use]
    pub fn reach(&self) -> f64 {
        self.reach
    }
}
