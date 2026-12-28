//! Differential evolution: a group of places that uses its own differences as steps.
//!
//! How far should a random step go, and in which direction? This method asks the group. The step
//! from one member to another, both chosen by chance, is added to a third one. While the group is
//! spread out, the steps are long, and when it closes in, they get short. In a narrow valley, the
//! group lies along the valley, and so do the steps. Nobody has to set a step size.
//!
//! The new place then takes some of its numbers from the member that it wants to replace. It stays
//! only if it is at least as good.
//!
//! One step looks at one new place, and costs O(n) for `n` numbers.
//!
//! Source: R. Storn and K. Price, "Differential Evolution: A Simple and Efficient Heuristic for
//! Global Optimization over Continuous Spaces", 1997, the version DE/rand/1/bin. There, all new
//! places enter the group together after each round. Here, each enters at once, which saves a copy.

use crate::more_statistic::{Pcg32, distributions::uniform};

/// The two numbers that somebody has to choose.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rules {
    /// How much of a difference becomes a step, usually from 0.4 to 1. The paper calls it F.
    pub reach: f64,
    /// The chance of each number to come from the step and not from the old place. The paper calls
    /// it CR. A high one helps if the numbers depend on each other.
    pub mixing: f64,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            reach: 0.7,
            mixing: 0.9,
        }
    }
}

/// How a new place came about.
#[derive(Debug, Clone, PartialEq)]
pub struct Trial {
    /// The member that the new place wants to replace.
    pub target: usize,
    /// The member where the step starts.
    pub base: usize,
    /// The step goes from the second of these members to the first.
    pub pair: [usize; 2],
    /// The base after the step.
    pub mutant: Vec<f64>,
    /// The new place: some numbers of the mutant, the others from the target.
    pub place: Vec<f64>,
    /// The height there.
    pub value: f64,
    /// Whether it was good enough to replace the target.
    pub won: bool,
}

/// A group that looks for the lowest point of a function.
#[derive(Debug, Clone)]
pub struct Evolution {
    half: f64,
    size: usize,
    places: Vec<f64>,
    values: Vec<f64>,
    trial: Trial,
    next: usize,
    random: Pcg32,
}

impl Evolution {
    /// Spreads `count` members over the box where each of `size` numbers goes from `−half` to
    /// `half`. A step needs four different members, so there are at least that many.
    ///
    /// # Examples
    /// ```
    /// use algorithms::optimization::differential_evolution::{Evolution, Rules};
    ///
    /// // The lowest point is at (1, 1), at the end of a bent valley.
    /// let banana = |p: &[f64]| (1.0 - p[0]).powi(2) + 100.0 * (p[1] - p[0] * p[0]).powi(2);
    /// let mut group = Evolution::new(2, 5.0, 20, 1, banana);
    /// for _ in 0..4000 {
    ///     group.step(&Rules::default(), banana);
    /// }
    /// let (place, value) = group.best();
    /// assert!(value < 1e-9 && (place[0] - 1.0).abs() < 1e-3);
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
        let count = count.max(4);
        let places: Vec<f64> = (0..count * size)
            .map(|_| uniform(&mut random, -half, half))
            .collect();
        Self {
            half,
            size,
            values: (0..count)
                .map(|i| height(&places[i * size..][..size]))
                .collect(),
            places,
            trial: Trial {
                target: 0,
                base: 0,
                pair: [0; 2],
                mutant: vec![0.0; size],
                place: vec![0.0; size],
                value: f64::INFINITY,
                won: false,
            },
            next: 0,
            random,
        }
    }

    /// Tries to replace the next member of the group.
    pub fn step(&mut self, rules: &Rules, height: impl Fn(&[f64]) -> f64) -> &Trial {
        let (size, count) = (self.size, self.values.len());
        let target = self.next;
        self.next = (target + 1) % count;
        // Three others, all different.
        let mut chosen = [target; 4];
        for i in 1..4 {
            while chosen[..i].contains(&chosen[i]) {
                chosen[i] = self.random.below(count as u32) as usize;
            }
        }
        let [_, base, ahead, behind] = chosen;
        let trial = &mut self.trial;
        (trial.target, trial.base, trial.pair) = (target, base, [ahead, behind]);
        // One number always comes from the step, or the new place could be the old one.
        let sure = self.random.below(size.max(1) as u32) as usize;
        for axis in 0..size {
            let of = |member: usize| self.places[member * size + axis];
            let mut moved = of(base) + rules.reach * (of(ahead) - of(behind));
            if moved.abs() > self.half {
                // Outside of the box: halfway from the base to the wall.
                moved = 0.5 * (of(base) + self.half.copysign(moved));
            }
            trial.mutant[axis] = moved;
            let taken = axis == sure || self.random.unit() < rules.mixing;
            trial.place[axis] = if taken { moved } else { of(target) };
        }
        trial.value = height(&trial.place);
        trial.won = trial.value <= self.values[target];
        if trial.won {
            self.places[target * size..][..size].copy_from_slice(&trial.place);
            self.values[target] = trial.value;
        }
        trial
    }

    /// Numbers of all members, one member after the other.
    #[must_use]
    pub fn places(&self) -> &[f64] {
        &self.places
    }

    /// The height of each member.
    #[must_use]
    pub fn values(&self) -> &[f64] {
        &self.values
    }

    /// Place and height of the best member.
    #[must_use]
    pub fn best(&self) -> (&[f64], f64) {
        let order = |&a: &usize, &b: &usize| self.values[a].total_cmp(&self.values[b]);
        let best = (0..self.values.len()).min_by(order).unwrap_or(0);
        (
            &self.places[best * self.size..][..self.size],
            self.values[best],
        )
    }
}
