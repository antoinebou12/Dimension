//! Bindings of `algorithms::graphs::road_maps`, with a made-up country.

use algorithms::graphs::Graph;
use algorithms::graphs::road_maps::{Highways, Trip, dijkstra, from_both_sides};
use algorithms::graphs::spanning_tree::{Edge, Groups};
use algorithms::more_statistic::random::Pcg32;
use algorithms::shapes::delaunay::Triangulation;
use std::collections::BTreeMap;
use wasm_bindgen::prelude::*;

/// How much faster a highway is than a village street.
const FAST: f64 = 3.5;

/// Places in a country that is 1 high and 2 wide, and roads between them.
#[wasm_bindgen]
pub struct RoadMap {
    places: Vec<[f64; 2]>,
    /// Both ends of each road, and whether it is a highway.
    roads: Vec<([usize; 2], bool)>,
    graph: Graph,
    turned: Graph,
    highways: Option<Highways>,
    trip: Option<Trip>,
}

fn distance(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

#[wasm_bindgen]
impl RoadMap {
    /// A country with `rows` rows of villages, and a few cities with highways between them.
    #[wasm_bindgen(constructor)]
    pub fn new(rows: usize, seed: u32) -> Result<Self, String> {
        if !(3..=70).contains(&rows) {
            return Err("this size is not possible".to_string());
        }
        let mut random = Pcg32::new(u64::from(seed));
        let mut places = Vec::new();
        let columns = 2 * rows;
        for i in 0..columns * rows {
            // Each village is somewhere in its own cell, so they never sit on top of each other.
            let at = |cell: usize, random: &mut Pcg32| {
                (cell as f64 + 0.1 + 0.8 * random.unit()) / rows as f64
            };
            places.push([at(i % columns, &mut random), at(i / columns, &mut random)]);
        }
        let net = Triangulation::new(&places).map_err(|e| e.to_string())?;
        let mut streets = BTreeMap::new();
        for [a, b, c] in net.triangles() {
            for (a, b) in [(a, b), (b, c), (c, a)] {
                streets.insert([a.min(b), a.max(b)], false);
            }
        }
        // Very long ones are at the border, and one of five others is missing. But whatever keeps
        // the country together stays.
        let mut groups = Groups::new(places.len());
        let mut order: Vec<_> = streets
            .keys()
            .map(|&ends| Edge {
                ends,
                weight: distance(places[ends[0]], places[ends[1]]),
            })
            .collect();
        order.sort_by(|a, b| a.weight.total_cmp(&b.weight));
        for edge in &order {
            let needed = groups.join(edge.ends[0], edge.ends[1]);
            if !needed && (edge.weight > 1.9 / rows as f64 || random.below(5) == 0) {
                streets.remove(&edge.ends);
            }
        }
        // The cities are far from each other, and each one builds highways to the closest others.
        let cities = 4 + rows / 3;
        let mut hubs = vec![random.below(places.len() as u32) as usize];
        while hubs.len() < cities {
            let space = |i: usize| {
                let to_hubs = hubs.iter().map(|&hub| distance(places[i], places[hub]));
                to_hubs.fold(f64::INFINITY, f64::min)
            };
            let tries = (0..30).map(|_| random.below(places.len() as u32) as usize);
            let tries: Vec<_> = tries.collect();
            hubs.extend(
                tries
                    .into_iter()
                    .max_by(|&a, &b| space(a).total_cmp(&space(b))),
            );
        }
        for &hub in &hubs {
            let mut others: Vec<_> = hubs.iter().copied().filter(|&other| other != hub).collect();
            others.sort_by(|&a, &b| {
                let away = |city: usize| distance(places[hub], places[city]);
                away(a).total_cmp(&away(b))
            });
            for &other in others.iter().take(3) {
                // A new highway uses the ones that are already there.
                let trip = dijkstra(&weigh(&places, &streets), hub, other);
                for step in trip.path.windows(2) {
                    streets.insert([step[0].min(step[1]), step[0].max(step[1])], true);
                }
            }
        }
        let graph = weigh(&places, &streets);
        Ok(Self {
            turned: graph.turned(),
            graph,
            places,
            roads: streets.into_iter().collect(),
            highways: None,
            trip: None,
        })
    }

    pub fn places(&self) -> Vec<f64> {
        self.places.as_flattened().to_vec()
    }

    /// Three numbers for each road: both ends, and 1 for a highway.
    pub fn roads(&self) -> Vec<u32> {
        let roads = self.roads.iter();
        super::small(roads.flat_map(|&([a, b], fast)| [a, b, usize::from(fast)]))
    }

    /// Prepares the map for the search with shortcuts.
    pub fn prepare(&mut self) {
        self.highways = Some(Highways::new(&self.graph));
    }

    /// Answers a question. `method` is `ahead`, `both` or `shortcuts`.
    pub fn search(&mut self, start: usize, goal: usize, method: &str) -> Result<(), String> {
        if start.max(goal) >= self.places.len() {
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

/// The time for each road.
fn weigh(places: &[[f64; 2]], streets: &BTreeMap<[usize; 2], bool>) -> Graph {
    let mut graph = Graph::new(places.len());
    for (&[a, b], &fast) in streets {
        let length = distance(places[a], places[b]);
        graph.add_both(a, b, length / if fast { FAST } else { 1.0 });
    }
    graph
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
