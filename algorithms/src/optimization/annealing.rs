//! Simulated annealing: a search that also takes bad steps while it is hot.
//!
//! A salesman wants to visit each city once and come back, on the shortest way. The search starts
//! with any tour and turns a random piece of it around. A shorter tour is always taken. A tour that
//! is longer by `Δ` is taken with the chance `exp(−Δ / T)`. While the temperature `T` falls, the
//! search gets more and more picky, like a metal that cools slowly and finds a good order for its
//! atoms. With `T = 0` it only goes down and gets stuck in the first tour that no single turn
//! makes shorter.
//!
//! One try costs O(1), and turning a piece around O(n) for `n` cities.
//!
//! Sources:
//! - S. Kirkpatrick, C. Gelatt and M. Vecchi, "Optimization by Simulated Annealing", Science, 1983,
//!   for the method and its use on tours.
//! - G. Croes, "A Method for Solving Traveling-Salesman Problems", Operations Research, 1958, for
//!   turning a piece around, today called 2-opt.
//! - M. Held and R. Karp, "A Dynamic Programming Approach to Sequencing Problems", 1962, for the
//!   exact answer.

use crate::more_statistic::Pcg32;

/// A place on the map.
pub type City = [f64; 2];

fn distance(a: City, b: City) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Length of a tour through the cities in this order and back to the first.
///
/// # Panics
/// If the order has a number without a city.
#[must_use]
pub fn tour_length(cities: &[City], order: &[usize]) -> f64 {
    let next = order.iter().cycle().skip(1);
    let ways = order.iter().zip(next);
    ways.map(|(&a, &b)| distance(cities[a], cities[b])).sum()
}

/// The chance to take a tour that is longer by `change`, at a temperature.
#[must_use]
pub fn chance_to_accept(change: f64, temperature: f64) -> f64 {
    if change <= 0.0 {
        1.0
    } else if temperature <= 0.0 {
        0.0
    } else {
        (-change / temperature).exp()
    }
}

/// Temperature after a part of the time, from 0 to 1.
///
/// Every equal piece of time cools by the same factor, so the search spends as much time between
/// 0.01 and 0.1 as between 0.1 and 1.
#[must_use]
pub fn cooled(hot: f64, cold: f64, part: f64) -> f64 {
    hot * (cold / hot).powf(part.clamp(0.0, 1.0))
}

/// A tour that gets shorter and shorter.
#[derive(Debug, Clone)]
pub struct Tour {
    cities: Vec<City>,
    order: Vec<usize>,
    length: f64,
    random: Pcg32,
}

impl Tour {
    /// Starts with a random tour.
    ///
    /// # Examples
    /// ```
    /// use algorithms::optimization::annealing::{Tour, cooled};
    ///
    /// // Eight cities on a circle. The shortest tour goes around.
    /// let cities: Vec<_> = (0..8)
    ///     .map(|i| f64::from(i) * std::f64::consts::TAU / 8.0)
    ///     .map(|angle| [angle.cos(), angle.sin()])
    ///     .collect();
    /// let mut tour = Tour::new(&cities, 1);
    /// for step in 0..100 {
    ///     tour.search(cooled(2.0, 0.01, f64::from(step) / 100.0), 100);
    /// }
    /// let around = 16.0 * (std::f64::consts::PI / 8.0).sin();
    /// assert!((tour.length() - around).abs() < 1e-9);
    /// ```
    #[must_use]
    pub fn new(cities: &[City], seed: u64) -> Self {
        let mut random = Pcg32::new(seed);
        let mut order: Vec<usize> = (0..cities.len()).collect();
        random.shuffle(&mut order);
        Self {
            length: tour_length(cities, &order),
            cities: cities.to_vec(),
            order,
            random,
        }
    }

    /// Tries `times` random turns at one temperature. Returns how many were taken.
    pub fn search(&mut self, temperature: f64, times: u32) -> u32 {
        let count = self.order.len();
        // Up to three cities, all tours are the same.
        if count < 4 {
            return 0;
        }
        let mut taken = 0;
        for _ in 0..times {
            // The piece from place `first` to place `last`. Its two ends change their neighbors.
            let mut pick = || self.random.below(count as u32) as usize;
            let (a, b) = (pick(), pick());
            let (first, last) = (a.min(b), a.max(b));
            // Turning one city or the whole tour around changes nothing.
            if first == last || last - first >= count - 1 {
                continue;
            }
            let city = |place: usize| self.cities[self.order[place % count]];
            let (before, start) = (city(first + count - 1), city(first));
            let (end, after) = (city(last), city(last + 1));
            let change = distance(before, end) + distance(start, after)
                - distance(before, start)
                - distance(end, after);
            let chance = chance_to_accept(change, temperature);
            if chance >= 1.0 || self.random.unit() < chance {
                self.order[first..=last].reverse();
                self.length += change;
                taken += 1;
            }
        }
        // Many small changes add up their rounding.
        self.length = tour_length(&self.cities, &self.order);
        taken
    }

    /// Moves a city to another place. The tour stays.
    ///
    /// # Panics
    /// If there is no such city.
    pub fn move_city(&mut self, city: usize, place: City) {
        self.cities[city] = place;
        self.length = tour_length(&self.cities, &self.order);
    }

    /// The cities in the order of the tour.
    #[must_use]
    pub fn order(&self) -> &[usize] {
        &self.order
    }

    /// Length of the tour.
    #[must_use]
    pub fn length(&self) -> f64 {
        self.length
    }
}

/// The largest number of cities for [`best_tour`].
pub const MOST_FOR_BEST: usize = 13;

/// The shortest tour of all, for at most [`MOST_FOR_BEST`] cities. `None` if there are more.
///
/// For every set of cities and every last city in it, it keeps the shortest way from city 0. A way
/// through a larger set starts with such a way through a smaller one, so no order is tried twice.
/// This takes O(2ⁿ n²) instead of O(n!): 13 cities need 0.6 million steps, not 240 million tours.
#[must_use]
pub fn best_tour(cities: &[City]) -> Option<Vec<usize>> {
    let count = cities.len();
    if count > MOST_FOR_BEST {
        return None;
    }
    if count < 4 {
        return Some((0..count).collect());
    }
    // City 0 is the start. Bit i of a set stands for city i + 1.
    let others = count - 1;
    let sets = 1_usize << others;
    let mut shortest = vec![f64::INFINITY; sets * others];
    let mut before = vec![0_u8; sets * others];
    for last in 0..others {
        shortest[(1 << last) * others + last] = distance(cities[0], cities[last + 1]);
    }
    for set in 1..sets {
        for last in (0..others).filter(|last| set >> last & 1 == 1) {
            let way = shortest[set * others + last];
            for next in (0..others).filter(|next| set >> next & 1 == 0) {
                let longer = way + distance(cities[last + 1], cities[next + 1]);
                let place = (set | 1 << next) * others + next;
                if longer < shortest[place] {
                    shortest[place] = longer;
                    before[place] = last as u8;
                }
            }
        }
    }
    let mut set = sets - 1;
    let home = |last: usize| shortest[set * others + last] + distance(cities[last + 1], cities[0]);
    let mut last = (0..others).min_by(|&a, &b| home(a).total_cmp(&home(b)))?;
    let mut order = vec![0];
    while set != 0 {
        order.push(last + 1);
        let earlier = before[set * others + last] as usize;
        set &= !(1 << last);
        last = earlier;
    }
    Some(order)
}
