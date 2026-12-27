//! Particle swarm optimization: searchers who fly, remember and follow the best of them.
//!
//! Each particle has a place and a speed. It keeps a part of its speed, and two forces change it:
//! one pulls to the best place that the particle has seen itself, the other to the best place that
//! anybody has seen. Both have a random strength, so the particles swing around these places and
//! look at what lies between them.
//!
//! One step moves one particle and looks at one new place. It costs O(n) for `n` numbers.
//!
//! Sources:
//! - J. Kennedy and R. Eberhart, "Particle Swarm Optimization", 1995, for the method.
//! - M. Clerc and J. Kennedy, "The Particle Swarm: Explosion, Stability, and Convergence in a
//!   Multidimensional Complex Space", 2002, for numbers with which the swarm settles.

use crate::more_statistic::{Pcg32, distributions::uniform};

/// How a particle changes its speed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pulls {
    /// The part of the speed that stays. Close to 1, the swarm flies around for a long time.
    pub keep: f64,
    /// The largest pull to the best place of the particle itself.
    pub own: f64,
    /// The largest pull to the best place of all.
    pub shared: f64,
}

impl Default for Pulls {
    /// The numbers of Clerc and Kennedy.
    fn default() -> Self {
        Self {
            keep: 0.729_84,
            own: 1.496_17,
            shared: 1.496_17,
        }
    }
}

/// Particles that look for the lowest point of a function.
#[derive(Debug, Clone)]
pub struct Swarm {
    half: f64,
    size: usize,
    places: Vec<f64>,
    speeds: Vec<f64>,
    /// The best place that each particle has seen, and the height there.
    own: Vec<f64>,
    own_values: Vec<f64>,
    /// The particle that has seen the best place of all.
    leader: usize,
    next: usize,
    random: Pcg32,
}

impl Swarm {
    /// Spreads `count` particles, at least one, over the box where each of `size` numbers goes from
    /// `−half` to `half`.
    ///
    /// # Examples
    /// ```
    /// use algorithms::optimization::swarm::{Pulls, Swarm};
    ///
    /// let bowl = |p: &[f64]| (p[0] - 1.0).powi(2) + (p[1] + 2.0).powi(2);
    /// let mut swarm = Swarm::new(2, 5.0, 20, 1, bowl);
    /// for _ in 0..3000 {
    ///     swarm.step(&Pulls::default(), bowl);
    /// }
    /// assert!(swarm.best().1 < 1e-9);
    /// ```
    #[must_use]
    pub fn new(
        size: usize,
        half: f64,
        count: usize,
        seed: u64,
        height: impl Fn(&[f64]) -> f64,
    ) -> Self {
        let mut random = Pcg32::new(seed);
        let count = count.max(1);
        let places: Vec<f64> = (0..count * size)
            .map(|_| uniform(&mut random, -half, half))
            .collect();
        // Half of the way to another random place.
        let speeds = places
            .iter()
            .map(|x| 0.5 * (uniform(&mut random, -half, half) - x))
            .collect();
        let mut swarm = Self {
            half,
            size,
            speeds,
            own: places.clone(),
            own_values: (0..count)
                .map(|i| height(&places[i * size..][..size]))
                .collect(),
            places,
            leader: 0,
            next: 0,
            random,
        };
        let order = |&a: &usize, &b: &usize| swarm.own_values[a].total_cmp(&swarm.own_values[b]);
        swarm.leader = (0..count).min_by(order).unwrap_or(0);
        swarm
    }

    /// Moves the next particle.
    pub fn step(&mut self, pulls: &Pulls, height: impl Fn(&[f64]) -> f64) {
        let (size, particle) = (self.size, self.next);
        self.next = (particle + 1) % self.own_values.len();
        for axis in 0..size {
            let i = particle * size + axis;
            let x = self.places[i];
            let to_own = self.own[i] - x;
            let to_best = self.own[self.leader * size + axis] - x;
            let speed = pulls.keep * self.speeds[i]
                + pulls.own * self.random.unit() * to_own
                + pulls.shared * self.random.unit() * to_best;
            let moved = x + speed;
            // The walls of the box stop a particle.
            self.places[i] = moved.clamp(-self.half, self.half);
            self.speeds[i] = if moved.abs() > self.half { 0.0 } else { speed };
        }
        let range = particle * size..(particle + 1) * size;
        let value = height(&self.places[range.clone()]);
        if value < self.own_values[particle] {
            self.own_values[particle] = value;
            self.own[range.clone()].copy_from_slice(&self.places[range]);
            if value < self.own_values[self.leader] {
                self.leader = particle;
            }
        }
    }

    /// Numbers of all particles, one particle after the other.
    #[must_use]
    pub fn places(&self) -> &[f64] {
        &self.places
    }

    /// The speed for each number of `places`.
    #[must_use]
    pub fn speeds(&self) -> &[f64] {
        &self.speeds
    }

    /// The best place that anybody has seen, and the height there.
    #[must_use]
    pub fn best(&self) -> (&[f64], f64) {
        (
            &self.own[self.leader * self.size..][..self.size],
            self.own_values[self.leader],
        )
    }
}
