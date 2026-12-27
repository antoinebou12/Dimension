//! Bindings of `algorithms::optimization::annealing` for the page about simulated annealing.

use algorithms::more_statistic::Pcg32;
use algorithms::optimization::annealing::{
    City, Tour, best_tour, chance_to_accept, cooled, tour_length,
};
use wasm_bindgen::prelude::*;

/// Most cities on the page.
const MOST: usize = 400;

fn cities(flat: &[f64]) -> Result<Vec<City>, String> {
    if !flat.len().is_multiple_of(2) || flat.len() > 2 * MOST {
        return Err(format!("the map has at most {MOST} cities with x and y"));
    }
    if !flat.iter().all(|v| v.is_finite()) {
        return Err("a city needs a place".into());
    }
    Ok(flat.as_chunks().0.to_vec())
}

/// Places of cities in a square from 0 to 1. `kind` is `random`, `circle`, `groups` or `grid`.
#[wasm_bindgen(js_name = annealingCities)]
pub fn places(kind: &str, count: usize, seed: u32) -> Result<Vec<f64>, String> {
    let count = count.min(MOST);
    let mut random = Pcg32::new(seed.into());
    let mut spread = |middle: f64, width: f64| middle + width * (random.unit() - 0.5);
    let place: Vec<City> = match kind {
        "random" => (0..count)
            .map(|_| [spread(0.5, 0.92), spread(0.5, 0.92)])
            .collect(),
        "circle" => (0..count)
            .map(|i| i as f64 / count as f64 * std::f64::consts::TAU)
            .map(|angle| [0.5 + 0.42 * angle.cos(), 0.5 + 0.42 * angle.sin()])
            .collect(),
        "groups" => (0..count)
            .map(|i| [[0.2, 0.25], [0.75, 0.2], [0.8, 0.75], [0.3, 0.8]][i % 4])
            .map(|[x, y]| [spread(x, 0.26), spread(y, 0.26)])
            .collect(),
        _ => return Err(format!("unknown map {kind}")),
    };
    Ok(place.into_iter().flatten().collect())
}

/// The chance to take a tour that is longer by `change`.
#[wasm_bindgen(js_name = annealingChance)]
pub fn chance(change: f64, temperature: f64) -> f64 {
    chance_to_accept(change, temperature)
}

/// Temperature after a part of the time, from 0 to 1.
#[wasm_bindgen(js_name = annealingCooled)]
pub fn temperature(hot: f64, cold: f64, part: f64) -> f64 {
    cooled(hot, cold, part)
}

/// Length of the shortest tour of all, or NaN if there are too many cities to know it.
#[wasm_bindgen(js_name = annealingBest)]
pub fn best(flat: &[f64]) -> Result<f64, String> {
    let cities = cities(flat)?;
    Ok(best_tour(&cities).map_or(f64::NAN, |order| tour_length(&cities, &order)))
}

/// Length after a whole search with `tries` tries. A `hot` of 0 only takes shorter tours.
#[wasm_bindgen(js_name = annealingRun)]
pub fn run(flat: &[f64], seed: u32, tries: u32, hot: f64, cold: f64) -> Result<f64, String> {
    let cities = cities(flat)?;
    let mut tour = Tour::new(&cities, seed.into());
    let steps = 200;
    for step in 0..steps {
        let now = if hot > 0.0 {
            cooled(hot, cold, f64::from(step) / f64::from(steps - 1))
        } else {
            0.0
        };
        tour.search(now, tries / steps);
    }
    Ok(tour.length())
}

/// A tour that the page improves a little in each frame.
#[wasm_bindgen]
pub struct AnnealingTour {
    tour: Tour,
}

#[wasm_bindgen]
impl AnnealingTour {
    #[wasm_bindgen(constructor)]
    pub fn new(flat: &[f64], seed: u32) -> Result<Self, String> {
        Ok(Self {
            tour: Tour::new(&cities(flat)?, seed.into()),
        })
    }

    /// Tries random turns at one temperature. Returns how many were taken.
    pub fn search(&mut self, temperature: f64, times: u32) -> u32 {
        self.tour.search(temperature, times.min(10_000_000))
    }

    /// Moves a city.
    #[wasm_bindgen(js_name = moveCity)]
    pub fn move_city(&mut self, city: usize, x: f64, y: f64) -> Result<(), String> {
        if city >= self.tour.order().len() || !(x.is_finite() && y.is_finite()) {
            return Err("there is no such city".into());
        }
        self.tour.move_city(city, [x, y]);
        Ok(())
    }

    /// The numbers of the cities in the order of the tour.
    pub fn order(&self) -> Vec<usize> {
        self.tour.order().to_vec()
    }

    #[wasm_bindgen(getter)]
    pub fn length(&self) -> f64 {
        self.tour.length()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_map_and_temperature_works() {
        for kind in ["random", "circle", "groups"] {
            for count in [4, 12, 200] {
                let map = places(kind, count, 3).unwrap();
                assert!(map.iter().all(|v| (0.0..=1.0).contains(v)));
                let mut tour = AnnealingTour::new(&map, 1).unwrap();
                for temperature in [1.0, 1e-3, 0.0] {
                    tour.search(temperature, 1000);
                    assert!(tour.length().is_finite());
                }
                assert_eq!(best(&map).unwrap().is_nan(), count > 13);
            }
        }
    }

    #[test]
    fn slow_cooling_beats_fast_cooling() {
        let map = places("random", 80, 2).unwrap();
        let average = |tries, hot| {
            let runs = (0..5).map(|seed| run(&map, seed, tries, hot, 0.002).unwrap());
            runs.sum::<f64>() / 5.0
        };
        let (fast, slow, greedy) = (
            average(2000, 0.3),
            average(60_000, 0.3),
            average(60_000, 0.0),
        );
        assert!(slow < fast && slow < greedy, "{fast} {slow} {greedy}");
    }

    #[test]
    fn wrong_input_is_an_error() {
        assert!(AnnealingTour::new(&[0.0; 3], 1).is_err());
        assert!(AnnealingTour::new(&[f64::NAN; 2], 1).is_err());
        assert!(places("moon", 5, 1).is_err());
        let mut tour = AnnealingTour::new(&[0.0; 8], 1).unwrap();
        assert!(tour.move_city(4, 0.0, 0.0).is_err() && tour.move_city(0, 0.1, 0.0).is_ok());
    }
}
