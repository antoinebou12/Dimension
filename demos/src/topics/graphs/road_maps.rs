//! Bindings of `algorithms::graphs::road_maps` and `country`.

use algorithms::graphs::Graph;
use algorithms::graphs::country::Country;
use algorithms::graphs::road_maps::{Highways, Trip, dijkstra, from_both_sides};
use algorithms::statistic::random::Pcg32;
use wasm_bindgen::prelude::*;

/// Places in a country that is 1 high and 2 wide, and roads between them.
#[wasm_bindgen]
pub struct RoadMap {
    country: Country,
    graph: Graph,
    turned: Graph,
    highways: Option<Highways>,
    trip: Option<Trip>,
}

#[wasm_bindgen]
impl RoadMap {
    /// A country with `rows` rows of villages, and a few cities with highways between them.
    #[wasm_bindgen(constructor)]
    pub fn new(rows: usize, seed: u32) -> Result<Self, String> {
        if !(3..=70).contains(&rows) {
            return Err("this size is not possible".to_string());
        }
        let country = Country::new(rows, &mut Pcg32::new(u64::from(seed)));
        let graph = country.graph();
        Ok(Self {
            country,
            turned: graph.turned(),
            graph,
            highways: None,
            trip: None,
        })
    }

    pub fn places(&self) -> Vec<f64> {
        self.country.places.as_flattened().to_vec()
    }

    /// Three numbers for each road: both ends, and 1 for a highway.
    pub fn roads(&self) -> Vec<u32> {
        let roads = self.country.roads.iter();
        super::small(roads.flat_map(|road| [road.ends[0], road.ends[1], usize::from(road.fast)]))
    }

    /// Prepares the map for the search with shortcuts.
    pub fn prepare(&mut self) {
        self.highways = Some(Highways::new(&self.graph));
    }

    /// Answers a question. `method` is `ahead`, `both` or `shortcuts`.
    pub fn search(&mut self, start: usize, goal: usize, method: &str) -> Result<(), String> {
        if start.max(goal) >= self.graph.len() {
            return Err("start and goal must be on the map".to_string());
        }
        self.trip = Some(match (method, &self.highways) {
            ("ahead", _) => dijkstra(&self.graph, start, goal),
            ("both", _) => from_both_sides(&self.graph, &self.turned, start, goal),
            ("shortcuts", Some(highways)) => highways.search(start, goal),
            ("shortcuts", None) => return Err("prepare the map first".to_string()),
            _ => return Err(format!("no search is called {method}")),
        });
        Ok(())
    }

    /// Travel time of the way, or infinity.
    #[wasm_bindgen(getter)]
    pub fn length(&self) -> f64 {
        self.trip.as_ref().map_or(f64::INFINITY, |trip| trip.length)
    }

    pub fn path(&self) -> Vec<u32> {
        super::small(self.trip.iter().flat_map(|trip| &trip.path).copied())
    }

    /// The places that the search from the start looked at.
    pub fn ahead(&self) -> Vec<u32> {
        super::small(self.trip.iter().flat_map(|trip| &trip.ahead).copied())
    }

    /// The places that the search from the goal looked at.
    pub fn back(&self) -> Vec<u32> {
        super::small(self.trip.iter().flat_map(|trip| &trip.back).copied())
    }

    /// When each place was taken out while the map was prepared. The last one is the top.
    pub fn ranks(&self) -> Vec<u32> {
        super::small(self.highways.iter().flat_map(Highways::ranks).copied())
    }

    /// Three numbers for each shortcut: both ends, and the place in its middle. All roads lead in
    /// both directions, so each one is here once.
    pub fn shortcuts(&self) -> Vec<u32> {
        let all = self.highways.iter().flat_map(Highways::shortcuts);
        super::small(all.filter(|[a, b, _]| a < b).flatten())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_searches_agree_in_the_country_of_the_page() {
        let mut map = RoadMap::new(17, 5).unwrap();
        map.prepare();
        assert!(!map.shortcuts().is_empty());
        let mut work = [0; 3];
        for i in 0..60 {
            let (start, goal) = (i * 7 % 578, (i * 131 + 300) % 578);
            let mut lengths = [0.0; 3];
            for (k, method) in ["ahead", "both", "shortcuts"].into_iter().enumerate() {
                map.search(start, goal, method).unwrap();
                lengths[k] = map.length();
                work[k] += map.ahead().len() + map.back().len();
                assert_eq!(
                    (map.path()[0], *map.path().last().unwrap()),
                    (start as u32, goal as u32)
                );
            }
            assert!(
                (lengths[0] - lengths[1]).abs() < 1e-9 && (lengths[0] - lengths[2]).abs() < 1e-9
            );
        }
        assert!(work[1] < work[0] && 4 * work[2] < work[0], "{work:?}");
    }

    #[test]
    fn wrong_input_is_an_error() {
        assert!(RoadMap::new(1, 1).is_err());
        let mut map = RoadMap::new(3, 1).unwrap();
        assert!(map.search(0, 1, "shortcuts").is_err());
        assert!(map.search(0, 18, "ahead").is_err() && map.search(0, 1, "up").is_err());
    }
}
