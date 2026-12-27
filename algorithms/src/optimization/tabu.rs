//! Tabu search: always take the best step, even uphill, but never go straight back.
//!
//! The example is a building. Some machines send a lot of material to each other, and each needs a
//! room. Which machine goes where, so that everything together travels as little as possible? A step
//! swaps the rooms of two machines.
//!
//! Taking only better swaps ends in the first plan that no swap improves. Tabu search goes on with
//! the least bad swap. That alone would undo it in the next step, because going back is then the
//! best swap. So for some steps, it is forbidden to put a machine back into the room that it left.
//! There is one exception: a forbidden swap that beats the best plan so far is always welcome.
//!
//! One step looks at all pairs of machines and costs O(n³) for `n` machines.
//!
//! Sources:
//! - F. Glover, "Future Paths for Integer Programming and Links to Artificial Intelligence", 1986,
//!   and "Tabu Search, Part I", 1989, for the method.
//! - É. Taillard, "Robust Taboo Search for the Quadratic Assignment Problem", 1991, for the rule
//!   about rooms, and for a table that makes a step cost only O(n²).
//! - T. Koopmans and M. Beckmann, "Assignment Problems and the Location of Economic Activities",
//!   1957, for the building.

use crate::more_statistic::Pcg32;

/// How much each pair of machines exchanges, and how far apart each pair of rooms is.
#[derive(Debug, Clone, PartialEq)]
pub struct Building {
    count: usize,
    flow: Vec<f64>,
    distance: Vec<f64>,
}

impl Building {
    /// Takes two square tables of the same size, row by row.
    ///
    /// `None` if the sizes do not fit, or if a table is not the same in both directions, has
    /// numbers below zero, or something other than zero on its diagonal.
    #[must_use]
    pub fn new(flow: &[f64], distance: &[f64]) -> Option<Self> {
        let count = flow.len().isqrt();
        let square = |table: &[f64]| {
            table.len() == count * count
                && (0..count).all(|a| {
                    table[a * count + a] == 0.0
                        && (0..a).all(|b| {
                            let way = table[a * count + b];
                            way == table[b * count + a] && way.is_finite() && way >= 0.0
                        })
                })
        };
        (square(flow) && square(distance)).then(|| Self {
            count,
            flow: flow.to_vec(),
            distance: distance.to_vec(),
        })
    }

    /// Number of machines and rooms.
    #[must_use]
    pub fn count(&self) -> usize {
        self.count
    }

    /// How much two machines exchange.
    #[must_use]
    pub fn flow(&self, a: usize, b: usize) -> f64 {
        self.flow[a * self.count + b]
    }

    /// How far apart two rooms are.
    #[must_use]
    pub fn distance(&self, a: usize, b: usize) -> f64 {
        self.distance[a * self.count + b]
    }

    /// The sum of flow times distance over all pairs, counted there and back. `rooms` has the room
    /// of each machine.
    ///
    /// # Panics
    /// If a room or a machine is missing.
    #[must_use]
    pub fn cost(&self, rooms: &[usize]) -> f64 {
        let pairs = (0..self.count).flat_map(|a| (0..a).map(move |b| (a, b)));
        2.0 * pairs
            .map(|(a, b)| self.flow(a, b) * self.distance(rooms[a], rooms[b]))
            .sum::<f64>()
    }

    /// How the cost changes if two machines swap rooms.
    ///
    /// Only the ways of these two change, so this takes O(n) instead of the O(n²) for the cost.
    #[must_use]
    pub fn change(&self, rooms: &[usize], a: usize, b: usize) -> f64 {
        let others = (0..self.count).filter(|&other| other != a && other != b);
        let sum: f64 = others
            .map(|other| {
                let more = self.flow(a, other) - self.flow(b, other);
                let room = rooms[other];
                more * (self.distance(rooms[b], room) - self.distance(rooms[a], room))
            })
            .sum();
        2.0 * sum
    }
}

/// A swap of two machines.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Swap {
    /// The two machines.
    pub machines: [usize; 2],
    /// How the cost changes.
    pub change: f64,
    /// Whether it is forbidden at the moment.
    pub tabu: bool,
}

/// A plan that changes step by step.
#[derive(Debug, Clone)]
pub struct Search {
    building: Building,
    rooms: Vec<usize>,
    cost: f64,
    best: Vec<usize>,
    best_cost: f64,
    /// Until which step a machine must not enter a room, with a row for each machine.
    tabu_until: Vec<u64>,
    step: u64,
    random: Pcg32,
}

impl Search {
    /// Starts with a random plan.
    ///
    /// # Examples
    /// ```
    /// use algorithms::optimization::tabu::{Building, Search};
    ///
    /// // Four rooms in a row. Machine 0 works with 1, 1 with 2, and 2 with 3.
    /// let near = |a: usize, b: usize| if a.abs_diff(b) == 1 { 1.0 } else { 0.0 };
    /// let table = |of: fn(usize, usize) -> f64| -> Vec<f64> {
    ///     (0..16).map(|i| of(i / 4, i % 4)).collect()
    /// };
    /// let flow = table(near);
    /// let distance = table(|a, b| a.abs_diff(b) as f64);
    /// let building = Building::new(&flow, &distance).expect("the tables fit");
    ///
    /// let mut search = Search::new(building, 1);
    /// for _ in 0..50 {
    ///     search.step(3);
    /// }
    /// // Three neighbors, there and back.
    /// assert_eq!(search.best_cost(), 6.0);
    /// ```
    #[must_use]
    pub fn new(building: Building, seed: u64) -> Self {
        let mut random = Pcg32::new(seed);
        let mut rooms: Vec<usize> = (0..building.count).collect();
        random.shuffle(&mut rooms);
        let cost = building.cost(&rooms);
        Self {
            best: rooms.clone(),
            best_cost: cost,
            tabu_until: vec![0; building.count * building.count],
            step: 0,
            building,
            rooms,
            cost,
            random,
        }
    }

    /// All swaps from here, each pair once.
    pub fn swaps(&self) -> impl Iterator<Item = Swap> + '_ {
        let count = self.building.count;
        let pairs = (0..count).flat_map(move |a| (a + 1..count).map(move |b| (a, b)));
        pairs.map(move |(a, b)| Swap {
            machines: [a, b],
            change: self.building.change(&self.rooms, a, b),
            tabu: self.is_tabu(a, self.rooms[b]) && self.is_tabu(b, self.rooms[a]),
        })
    }

    /// Whether a machine must not go into a room at the moment.
    #[must_use]
    pub fn is_tabu(&self, machine: usize, room: usize) -> bool {
        self.tabu_until[machine * self.building.count + room] > self.step
    }

    /// Takes the best swap that is allowed, whether it helps or not. The two machines must not
    /// return to their old rooms for `tabu` steps, or up to a quarter longer. The random part keeps
    /// the search from running in a large circle.
    ///
    /// `None` if every swap is forbidden. Then the step passes, and the oldest rule ends sooner.
    pub fn step(&mut self, tabu: u32) -> Option<Swap> {
        // Cost is a sum with rounding, and "better" must mean more than that.
        let record = self.best_cost - 1e-9 * (1.0 + self.best_cost.abs());
        let allowed = self
            .swaps()
            .filter(|swap| !swap.tabu || self.cost + swap.change < record);
        let chosen = allowed.min_by(|a, b| a.change.total_cmp(&b.change));
        self.step += 1;
        let swap = chosen?;
        for machine in swap.machines {
            let time = u64::from(tabu + self.random.below(tabu / 4 + 1));
            let room = self.rooms[machine];
            self.tabu_until[machine * self.building.count + room] = self.step + time;
        }
        self.take(swap);
        Some(swap)
    }

    /// Takes the best swap only if it helps. `None` at the end, where no swap does.
    pub fn step_down(&mut self) -> Option<Swap> {
        let best = self.swaps().min_by(|a, b| a.change.total_cmp(&b.change));
        let swap = best.filter(|swap| swap.change < -1e-9 * (1.0 + self.cost.abs()))?;
        self.step += 1;
        self.take(swap);
        Some(swap)
    }

    fn take(&mut self, swap: Swap) {
        let [a, b] = swap.machines;
        self.rooms.swap(a, b);
        // Not the old cost plus the change, because many small errors would add up.
        self.cost = self.building.cost(&self.rooms);
        if self.cost < self.best_cost {
            self.best_cost = self.cost;
            self.best.clone_from(&self.rooms);
        }
    }

    /// The room of each machine now.
    #[must_use]
    pub fn rooms(&self) -> &[usize] {
        &self.rooms
    }

    /// Cost of the plan now.
    #[must_use]
    pub fn cost(&self) -> f64 {
        self.cost
    }

    /// The room of each machine in the best plan so far.
    #[must_use]
    pub fn best(&self) -> &[usize] {
        &self.best
    }

    /// Cost of the best plan so far.
    #[must_use]
    pub fn best_cost(&self) -> f64 {
        self.best_cost
    }
}

/// The largest building for [`best_plan`].
pub const MOST_FOR_BEST: usize = 9;

/// The best plan of all, for at most [`MOST_FOR_BEST`] machines. `None` if there are more.
///
/// It fills one room after the other and turns back as soon as the machines so far cost more than
/// the best plan that it knows. Another machine can only add to the cost.
#[must_use]
pub fn best_plan(building: &Building) -> Option<Vec<usize>> {
    fn extend(
        building: &Building,
        rooms: &mut Vec<usize>,
        cost: f64,
        best: &mut (f64, Vec<usize>),
    ) {
        if cost >= best.0 {
            return;
        }
        let machine = rooms.len();
        if machine == building.count {
            *best = (cost, rooms.clone());
            return;
        }
        for room in 0..building.count {
            if rooms.contains(&room) {
                continue;
            }
            let ways = rooms.iter().enumerate();
            let more: f64 = ways
                .map(|(other, &at)| building.flow(machine, other) * building.distance(room, at))
                .sum();
            rooms.push(room);
            extend(building, rooms, cost + 2.0 * more, best);
            rooms.pop();
        }
    }
    if building.count > MOST_FOR_BEST {
        return None;
    }
    let mut best = (f64::INFINITY, Vec::new());
    extend(building, &mut Vec::new(), 0.0, &mut best);
    Some(best.1)
}
