//! Bindings of `algorithms::optimization::ant_colony` for the page about ants.

use algorithms::optimization::annealing::City;
use algorithms::optimization::ant_colony::{Bridge, Colony, Habits, Marking, Walker};
use wasm_bindgen::prelude::*;

/// Most cities on the page. The work of a round grows with their square.
const MOST: usize = 100;
/// Most ants of a colony.
const ANTS: usize = 500;

fn cities(flat: &[f64]) -> Result<Vec<City>, String> {
    if !flat.len().is_multiple_of(2) || flat.len() > 2 * MOST {
        return Err(format!("the map has at most {MOST} cities with x and y"));
    }
    if !flat.iter().all(|v| v.is_finite()) {
        return Err("a city needs a place".into());
    }
    Ok(flat.as_chunks().0.to_vec())
}

fn habits(scent: f64, nearness: f64, fading: f64, everyone: bool) -> Result<Habits, String> {
    let powers = 0.0..=20.0;
    if !powers.contains(&scent) || !powers.contains(&nearness) || !(0.0..=1.0).contains(&fading) {
        return Err("scent and nearness go from 0 to 20, and fading from 0 to 1".into());
    }
    let marking = if everyone {
        Marking::Everyone
    } else {
        Marking::Best
    };
    Ok(Habits {
        scent,
        nearness,
        fading,
        marking,
    })
}

/// A colony that looks for a short round trip.
#[wasm_bindgen]
pub struct AntColony {
    colony: Colony,
    count: usize,
}

#[wasm_bindgen]
impl AntColony {
    #[wasm_bindgen(constructor)]
    pub fn new(flat: &[f64], ants: usize, seed: u32) -> Result<Self, String> {
        let cities = cities(flat)?;
        let ants = ants.clamp(1, ANTS);
        Ok(Self {
            colony: Colony::new(&cities, ants, Habits::default(), seed.into()),
            count: cities.len(),
        })
    }

    /// Changes how the ants choose and mark their way.
    #[wasm_bindgen(js_name = setHabits)]
    pub fn set_habits(
        &mut self,
        scent: f64,
        nearness: f64,
        fading: f64,
        everyone: bool,
    ) -> Result<(), String> {
        self.colony.habits = habits(scent, nearness, fading, everyone)?;
        Ok(())
    }

    /// Sends out every ant once, and marks the roads.
    pub fn round(&mut self) {
        self.colony.round();
    }

    /// Moves a city. The scent stays.
    #[wasm_bindgen(js_name = moveCity)]
    pub fn move_city(&mut self, city: usize, x: f64, y: f64) -> Result<(), String> {
        if city >= self.count || !(x.is_finite() && y.is_finite()) {
            return Err("there is no such city".into());
        }
        self.colony.move_city(city, [x, y]);
        Ok(())
    }

    /// The shortest tour so far. Before the first round, the cities in the order of the map.
    pub fn best(&self) -> Vec<usize> {
        self.colony.best().to_vec()
    }

    #[wasm_bindgen(getter, js_name = bestLength)]
    pub fn best_length(&self) -> f64 {
        self.colony.best_length()
    }

    /// The tours of the last round, one after another.
    pub fn tours(&self) -> Vec<usize> {
        self.colony.tours().concat()
    }

    /// The length of each tour of the last round.
    pub fn lengths(&self) -> Vec<f64> {
        self.colony.lengths().to_vec()
    }

    /// Scent of the road between each two cities, row by row.
    pub fn scent(&self) -> Vec<f64> {
        self.colony.scent().to_vec()
    }
}

/// The best length after each round, as the average of a few colonies.
#[wasm_bindgen(js_name = antRounds)]
#[allow(clippy::too_many_arguments)]
pub fn rounds(
    flat: &[f64],
    ants: usize,
    scent: f64,
    nearness: f64,
    fading: f64,
    rounds: usize,
    colonies: u32,
    seed: u32,
) -> Result<Vec<f64>, String> {
    let cities = cities(flat)?;
    let habits = habits(scent, nearness, fading, false)?;
    let (ants, colonies) = (ants.clamp(1, ANTS), colonies.clamp(1, 20));
    let mut sums = vec![0.0; rounds.min(2000)];
    for number in 0..colonies {
        let seed = u64::from(seed) + u64::from(number);
        let mut colony = Colony::new(&cities, ants, habits, seed);
        for sum in &mut sums {
            colony.round();
            *sum += colony.best_length() / f64::from(colonies);
        }
    }
    Ok(sums)
}

/// Ants between their nest and food, with two ways to go.
#[wasm_bindgen]
pub struct AntBridge {
    bridge: Bridge,
}

#[wasm_bindgen]
impl AntBridge {
    /// The lengths of both ways, and the time `start` within which all ants leave the nest.
    #[wasm_bindgen(constructor)]
    pub fn new(
        first: f64,
        second: f64,
        ants: usize,
        start: f64,
        seed: u32,
    ) -> Result<Self, String> {
        let fine = |length: f64| (0.1..=100.0).contains(&length);
        if !fine(first) || !fine(second) || !(0.0..=1e3).contains(&start) {
            return Err(
                "a way has a length from 0.1 to 100, and the start takes up to 1000".into(),
            );
        }
        Ok(Self {
            bridge: Bridge::new([first, second], ants.clamp(1, ANTS), start, seed.into()),
        })
    }

    /// The part of the scent that is lost per unit of time.
    #[wasm_bindgen(js_name = setFading)]
    pub fn set_fading(&mut self, fading: f64) {
        self.bridge.fading = fading.clamp(0.0, 1.0);
    }

    /// Opens or closes a way.
    #[wasm_bindgen(js_name = setOpen)]
    pub fn set_open(&mut self, way: usize, open: bool) -> Result<(), String> {
        if way > 1 {
            return Err("there are two ways".into());
        }
        self.bridge.set_open(way, open);
        Ok(())
    }

    /// Lets the ants walk for a short time. An ant walks one unit of length per unit of time.
    pub fn step(&mut self, dt: f64) {
        self.bridge.step(dt.clamp(0.0, 1.0));
    }

    /// Three numbers per ant: its way, 1 if it carries food home, and how far it walked. Below 0,
    /// it still waits in the nest.
    pub fn ants(&self) -> Vec<f64> {
        let numbers = |ant: &Walker| [ant.way as f64, f64::from(u8::from(ant.home)), ant.walked];
        self.bridge.ants().iter().flat_map(numbers).collect()
    }

    /// Scent on each way.
    pub fn scent(&self) -> Vec<f64> {
        self.bridge.scent().to_vec()
    }

    /// The chance that the next ant takes the first way.
    #[wasm_bindgen(getter)]
    pub fn chance(&self) -> f64 {
        self.bridge.chance()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::topics::annealing;

    #[test]
    fn a_colony_finds_the_shortest_tour_of_a_small_map() {
        let map = annealing::places("random", 11, 4).unwrap();
        let mut colony = AntColony::new(&map, 20, 1).unwrap();
        assert!(colony.best_length().is_infinite());
        for _ in 0..100 {
            colony.round();
        }
        let exact = annealing::best(&map).unwrap();
        assert!((colony.best_length() / exact - 1.0).abs() < 1e-9);
        assert_eq!(colony.best().len(), 11);
        assert_eq!(colony.tours().len(), 20 * 11);
        assert_eq!((colony.lengths().len(), colony.scent().len()), (20, 121));
    }

    #[test]
    fn scent_and_nearness_together_beat_each_alone() {
        let map = annealing::places("random", 40, 2).unwrap();
        let end = |scent, nearness| {
            let curve = rounds(&map, 20, scent, nearness, 0.2, 60, 3, 1).unwrap();
            assert!(curve.is_sorted_by(|a, b| a >= b));
            curve[59]
        };
        let (both, scent, nearness) = (end(1.0, 4.0), end(1.0, 0.0), end(0.0, 4.0));
        assert!(
            both < nearness && nearness < scent,
            "{both} {nearness} {scent}"
        );
    }

    #[test]
    fn most_ants_take_the_short_way() {
        let short = |seed| {
            let mut bridge = AntBridge::new(1.0, 2.0, 100, 10.0, seed).unwrap();
            for _ in 0..3000 {
                bridge.step(0.02);
            }
            assert_eq!((bridge.ants().len(), bridge.scent().len()), (300, 2));
            u32::from(bridge.chance() > 0.9)
        };
        assert!((0..10).map(short).sum::<u32>() >= 8);
    }

    #[test]
    fn wrong_input_is_an_error() {
        assert!(AntColony::new(&[0.0; 3], 5, 1).is_err());
        assert!(AntColony::new(&[f64::NAN; 2], 5, 1).is_err());
        assert!(AntBridge::new(0.0, 1.0, 5, 1.0, 1).is_err());
        assert!(AntBridge::new(1.0, f64::NAN, 5, 1.0, 1).is_err());
        let mut colony = AntColony::new(&[0.0; 8], 5, 1).unwrap();
        assert!(colony.set_habits(1.0, f64::NAN, 0.1, false).is_err());
        assert!(colony.set_habits(1.0, 2.0, 0.1, true).is_ok());
        assert!(colony.move_city(4, 0.0, 0.0).is_err() && colony.move_city(3, 0.1, 0.0).is_ok());
        // All cities at one place, and maps without a tour.
        colony.round();
        for few in 0..4 {
            AntColony::new(&vec![0.5; 2 * few], 5, 1).unwrap().round();
        }
        let mut bridge = AntBridge::new(1.0, 1.0, 5, 0.0, 1).unwrap();
        assert!(bridge.set_open(2, true).is_err() && bridge.set_open(0, false).is_ok());
        bridge.set_fading(2.0);
        bridge.step(f64::NAN);
    }
}
