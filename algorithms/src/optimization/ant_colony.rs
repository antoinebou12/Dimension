//! Ant colony optimization: many simple walkers who mark good ways with scent.
//!
//! No ant knows the map. Each one leaves scent on its way and prefers ways that already smell. More
//! ants cross a short way in the same time, so it gets more scent, and then even more ants take it.
//! Scent also fades, so that old mistakes are forgotten.
//!
//! [`Bridge`] is the experiment with real ants that started this: two ways between a nest and food.
//! [`Colony`] uses the same idea for the shortest round trip through many cities.
//!
//! A round costs O(ants · n²) for `n` cities.
//!
//! Sources:
//! - S. Goss, S. Aron, J.-L. Deneubourg and J. Pasteels, "Self-organized Shortcuts in the Argentine
//!   Ant", Naturwissenschaften, 1989, for the bridge and the rule of choice.
//! - M. Dorigo, V. Maniezzo and A. Colorni, "Ant System: Optimization by a Colony of Cooperating
//!   Agents", 1996, for round trips.
//! - T. Stützle and H. Hoos, "MAX-MIN Ant System", 2000, for scent with limits, where only the best
//!   ant marks its way.

use super::annealing::{City, tour_length};
use crate::more_statistic::Pcg32;

/// Who leaves scent after a round.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Marking {
    /// Every ant, and more on a shorter tour. This is the Ant System.
    Everyone,
    /// Only the best ant so far. The scent stays between two limits, so that no road is ever
    /// certain or forgotten. This is the MAX-MIN Ant System.
    Best,
}

/// How the ants decide.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Habits {
    /// How much the scent counts. The papers call it α.
    pub scent: f64,
    /// How much a short road counts. The papers call it β.
    pub nearness: f64,
    /// The part of the scent that is lost in each round, above 0 and at most 1. Often called ρ.
    pub fading: f64,
    /// Who leaves scent.
    pub marking: Marking,
}

impl Default for Habits {
    fn default() -> Self {
        Self {
            scent: 1.0,
            nearness: 4.0,
            fading: 0.2,
            marking: Marking::Best,
        }
    }
}

/// Ants that look for a short round trip.
#[derive(Debug, Clone)]
pub struct Colony {
    /// How the ants decide. It may change between two rounds.
    pub habits: Habits,
    cities: Vec<City>,
    /// Scent on the road between each two cities, as a table with a row for each city.
    scent: Vec<f64>,
    /// How much each road attracts an ant in this round.
    pull: Vec<f64>,
    tours: Vec<Vec<usize>>,
    lengths: Vec<f64>,
    best: Vec<usize>,
    best_length: f64,
    /// Cities that the ant on its way has not seen yet.
    unseen: Vec<usize>,
    random: Pcg32,
}

impl Colony {
    /// Puts ants on a map without scent.
    ///
    /// # Examples
    /// ```
    /// use algorithms::optimization::ant_colony::{Colony, Habits};
    ///
    /// // Eight cities on a circle. The shortest tour goes around.
    /// let cities: Vec<_> = (0..8)
    ///     .map(|i| f64::from(i) * std::f64::consts::TAU / 8.0)
    ///     .map(|angle| [angle.cos(), angle.sin()])
    ///     .collect();
    /// let mut colony = Colony::new(&cities, 8, Habits::default(), 1);
    /// for _ in 0..20 {
    ///     colony.round();
    /// }
    /// let around = 16.0 * (std::f64::consts::PI / 8.0).sin();
    /// assert!((colony.best_length() - around).abs() < 1e-9);
    /// ```
    #[must_use]
    pub fn new(cities: &[City], ants: usize, habits: Habits, seed: u64) -> Self {
        let roads = cities.len() * cities.len();
        Self {
            habits,
            cities: cities.to_vec(),
            // All roads smell the same, so the first round only looks at the distance.
            scent: vec![1.0; roads],
            pull: vec![0.0; roads],
            tours: vec![Vec::new(); ants],
            lengths: vec![f64::INFINITY; ants],
            best: (0..cities.len()).collect(),
            best_length: f64::INFINITY,
            unseen: Vec::new(),
            random: Pcg32::new(seed),
        }
    }

    /// Every ant walks one tour, and then the scent changes.
    pub fn round(&mut self) {
        if self.cities.is_empty() {
            return;
        }
        self.smell();
        for ant in 0..self.tours.len() {
            self.walk(ant);
            self.lengths[ant] = tour_length(&self.cities, &self.tours[ant]);
            if self.lengths[ant] < self.best_length {
                self.best_length = self.lengths[ant];
                self.best.clone_from(&self.tours[ant]);
            }
        }
        match self.habits.marking {
            Marking::Everyone => self.mark_all(),
            Marking::Best => self.mark_best(),
        }
    }

    /// Works out the pull of each road once per round: `scentᵅ · (1 / length)ᵝ`.
    fn smell(&mut self) {
        let Habits {
            scent, nearness, ..
        } = self.habits;
        let count = self.cities.len();
        for (a, &[ax, ay]) in self.cities.iter().enumerate() {
            for (b, &[bx, by]) in self.cities.iter().enumerate() {
                // Two cities in the same place would have an endless pull.
                let length = (ax - bx).hypot(ay - by).max(1e-9);
                let road = a * count + b;
                self.pull[road] = self.scent[road].powf(scent) * length.powf(-nearness);
            }
        }
    }

    /// One ant starts anywhere and draws the next city from those it has not seen, until none is
    /// left. The chance of a city is its share of the pull of all of them.
    fn walk(&mut self, ant: usize) {
        let count = self.cities.len();
        self.unseen.clear();
        self.unseen.extend(0..count);
        let tour = &mut self.tours[ant];
        tour.clear();
        let mut pick = self.random.below(count as u32) as usize;
        loop {
            let here = self.unseen.swap_remove(pick);
            tour.push(here);
            if self.unseen.is_empty() {
                return;
            }
            let pull = &self.pull[here * count..][..count];
            let whole: f64 = self.unseen.iter().map(|&city| pull[city]).sum();
            let mut ticket = self.random.unit() * whole;
            let found = self.unseen.iter().position(|&city| {
                ticket -= pull[city];
                ticket < 0.0
            });
            // Rounding can leave a tiny rest at the end.
            pick = found.unwrap_or(self.unseen.len() - 1);
        }
    }

    fn mark_all(&mut self) {
        let keep = 1.0 - self.habits.fading;
        self.scent.iter_mut().for_each(|scent| *scent *= keep);
        // Measured in lengths of the best tour, so that the size of the map does not matter.
        let whole = self.best_length / self.tours.len() as f64;
        for (tour, length) in self.tours.iter().zip(&self.lengths) {
            add_scent(&mut self.scent, tour, whole / length.max(1e-12));
        }
    }

    /// Fading and marking the same tour forever leads to the scent `1` on its roads and to nothing
    /// on all others. The lower limit keeps them alive. With it, an ant who only follows the scent
    /// still walks the whole best tour with a chance of about 1 in 20, and tries something else in
    /// all other cases.
    fn mark_best(&mut self) {
        let Habits { fading, .. } = self.habits;
        self.scent
            .iter_mut()
            .for_each(|scent| *scent *= 1.0 - fading);
        add_scent(&mut self.scent, &self.best, fading);
        let count = self.cities.len() as f64;
        let certain = 0.05_f64.powf(1.0 / count);
        let choices = (count / 2.0 - 1.0).max(1.0);
        let least = ((1.0 - certain) / (choices * certain)).min(1.0);
        self.scent
            .iter_mut()
            .for_each(|scent| *scent = scent.clamp(least, 1.0));
    }

    /// Moves a city to another place. The scent stays, so the ants only have to repair their tour.
    ///
    /// # Panics
    /// If there is no such city.
    pub fn move_city(&mut self, city: usize, place: City) {
        self.cities[city] = place;
        if self.best_length.is_finite() {
            self.best_length = tour_length(&self.cities, &self.best);
        }
    }

    /// The cities in the order of the best tour so far.
    #[must_use]
    pub fn best(&self) -> &[usize] {
        &self.best
    }

    /// Length of the best tour so far. Infinite before the first round.
    #[must_use]
    pub fn best_length(&self) -> f64 {
        self.best_length
    }

    /// Tours of all ants in the last round.
    #[must_use]
    pub fn tours(&self) -> &[Vec<usize>] {
        &self.tours
    }

    /// Lengths of the tours of the last round.
    #[must_use]
    pub fn lengths(&self) -> &[f64] {
        &self.lengths
    }

    /// Scent on the road from each city to each other one, row by row.
    #[must_use]
    pub fn scent(&self) -> &[f64] {
        &self.scent
    }
}

/// Adds scent to all roads of a tour, in both directions.
fn add_scent(scent: &mut [f64], tour: &[usize], amount: f64) {
    let count = tour.len();
    for (&a, &b) in tour.iter().zip(tour.iter().cycle().skip(1)) {
        scent[a * count + b] += amount;
        scent[b * count + a] += amount;
    }
}

/// The chance that an ant takes the first of two ways, for the number of ants that marked each.
///
/// Goss and others watched real ants and found `(k + a)ʰ / ((k + a)ʰ + (k + b)ʰ)` with `k = 20` and
/// `h = 2`. The first ants choose by chance, and the more ants have passed, the clearer it gets.
#[must_use]
pub fn chance_of_first(a: f64, b: f64) -> f64 {
    let [a, b] = [a, b].map(|marks| (20.0 + marks).powi(2));
    a / (a + b)
}

/// An ant on the bridge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Walker {
    /// The way that it is on, 0 or 1.
    pub way: usize,
    /// Whether it carries food back to the nest.
    pub home: bool,
    /// How far it has walked on this way. Negative while it still waits in the nest.
    pub walked: f64,
}

/// Two ways between a nest and food, and ants who walk there and back at speed 1.
///
/// An ant chooses its way in the nest, comes back on the same way with food, and marks it. So the
/// first marks are on the short way, because its ants are back first. Real Argentine ants also mark
/// on the way out and choose again at the food. The simpler rule here is the one that led to the
/// algorithm for round trips.
#[derive(Debug, Clone)]
pub struct Bridge {
    /// The part of the scent that is lost per unit of time. Real ants had almost none.
    pub fading: f64,
    lengths: [f64; 2],
    open: [bool; 2],
    scent: [f64; 2],
    ants: Vec<Walker>,
    random: Pcg32,
}

impl Bridge {
    /// Ants leave the nest one by one, all of them within `start` units of time.
    ///
    /// # Examples
    /// ```
    /// use algorithms::optimization::ant_colony::Bridge;
    ///
    /// // The second way is twice as long.
    /// let mut bridge = Bridge::new([1.0, 2.0], 100, 10.0, 1);
    /// assert_eq!(bridge.chance(), 0.5);
    /// for _ in 0..2000 {
    ///     bridge.step(0.02);
    /// }
    /// assert!(bridge.chance() > 0.9);
    /// ```
    #[must_use]
    pub fn new(lengths: [f64; 2], ants: usize, start: f64, seed: u64) -> Self {
        let waiting = (1..=ants).map(|i| Walker {
            way: 0,
            home: false,
            walked: -start * i as f64 / ants as f64,
        });
        Self {
            fading: 0.0,
            lengths,
            open: [true; 2],
            scent: [0.0; 2],
            ants: waiting.collect(),
            random: Pcg32::new(seed),
        }
    }

    /// Opens or closes a way. Ants who are on it still finish their trip.
    ///
    /// # Panics
    /// If `way` is not 0 or 1.
    pub fn set_open(&mut self, way: usize, open: bool) {
        self.open[way] = open;
    }

    /// The chance that the next ant takes way 0.
    #[must_use]
    pub fn chance(&self) -> f64 {
        match self.open {
            [true, true] => chance_of_first(self.scent[0], self.scent[1]),
            [first, _] => f64::from(u8::from(first)),
        }
    }

    /// Lets time pass.
    pub fn step(&mut self, dt: f64) {
        let keep = (-self.fading * dt).exp();
        self.scent.iter_mut().for_each(|scent| *scent *= keep);
        for i in 0..self.ants.len() {
            let mut ant = self.ants[i];
            let mut leaves = ant.walked < 0.0;
            ant.walked += dt;
            if !leaves && ant.walked >= self.lengths[ant.way] {
                ant.walked -= self.lengths[ant.way];
                if ant.home {
                    self.scent[ant.way] += 1.0;
                    leaves = true;
                }
                ant.home = !ant.home;
            }
            if leaves && ant.walked >= 0.0 {
                let first = self.random.unit() < self.chance();
                ant.way = usize::from(!first);
            }
            self.ants[i] = ant;
        }
    }

    /// All ants.
    #[must_use]
    pub fn ants(&self) -> &[Walker] {
        &self.ants
    }

    /// Scent on each way.
    #[must_use]
    pub fn scent(&self) -> [f64; 2] {
        self.scent
    }
}
