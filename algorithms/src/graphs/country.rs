//! A random country with villages, cities, streets and highways, to search for ways in it.

use super::Graph;
use super::road_maps::dijkstra;
use super::spanning_tree::{Edge, Groups};
use crate::shapes::delaunay::Triangulation;
use crate::statistic::random::Pcg32;
use std::collections::BTreeMap;

/// How much faster a highway is than a street.
pub const FAST: f64 = 3.5;

/// A road between two places.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Road {
    /// Both ends, the smaller one first.
    pub ends: [usize; 2],
    /// Whether it is a highway.
    pub fast: bool,
}

/// Places and the roads between them. All roads lead in both directions.
#[derive(Debug, Clone, PartialEq)]
pub struct Country {
    /// Where the places are. The country is 2 wide and 1 high.
    pub places: Vec<[f64; 2]>,
    /// All roads.
    pub roads: Vec<Road>,
}

fn distance(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

impl Country {
    /// A country with `rows` rows of villages, twice as many in each row, and a few cities with
    /// highways between them. A way leads from every place to every other one.
    ///
    /// The streets are the sides of the Delaunay triangles without some of them.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::graphs::{country::Country, road_maps::dijkstra};
    /// use algorithms::statistic::Pcg32;
    ///
    /// let country = Country::new(10, &mut Pcg32::new(1));
    /// assert_eq!(country.places.len(), 200);
    /// assert!(dijkstra(&country.graph(), 0, 199).length.is_finite());
    /// ```
    ///
    /// # Panics
    ///
    /// If there are fewer than two rows.
    #[must_use]
    pub fn new(rows: usize, random: &mut Pcg32) -> Self {
        assert!(rows >= 2, "a country needs two rows of villages");
        let mut places = Vec::new();
        let columns = 2 * rows;
        for i in 0..columns * rows {
            // Each village is somewhere in its own cell, so they never sit on top of each other.
            let at = |cell: usize, random: &mut Pcg32| {
                (cell as f64 + 0.1 + 0.8 * random.unit()) / rows as f64
            };
            places.push([at(i % columns, random), at(i / columns, random)]);
        }
        let net = Triangulation::new(&places).expect("all places are close to zero");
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
        for [hub, other] in highways(&places, 4 + rows / 3, random) {
            // A new highway uses the ones that are already there.
            let trip = dijkstra(&weigh(&places, &streets), hub, other);
            for step in trip.path.windows(2) {
                streets.insert([step[0].min(step[1]), step[0].max(step[1])], true);
            }
        }
        let roads = streets.into_iter();
        Self {
            places,
            roads: roads.map(|(ends, fast)| Road { ends, fast }).collect(),
        }
    }

    /// The time that each road takes, in both directions. A street of the length 1 takes 1.
    #[must_use]
    pub fn graph(&self) -> Graph {
        let roads = self.roads.iter().map(|road| (road.ends, road.fast));
        weigh(&self.places, &roads.collect())
    }
}

/// Chooses cities that are far from each other. Each one wants a highway to the three closest others.
fn highways(places: &[[f64; 2]], cities: usize, random: &mut Pcg32) -> Vec<[usize; 2]> {
    let mut any = || random.below(places.len() as u32) as usize;
    let mut hubs = vec![any()];
    while hubs.len() < cities {
        let space = |i: usize| {
            let to_hubs = hubs.iter().map(|&hub| distance(places[i], places[hub]));
            to_hubs.fold(f64::INFINITY, f64::min)
        };
        let tries: Vec<_> = (0..30).map(|_| any()).collect();
        let best = tries.into_iter();
        hubs.extend(best.max_by(|&a, &b| space(a).total_cmp(&space(b))));
    }
    let mut pairs = Vec::new();
    for &hub in &hubs {
        let mut others: Vec<_> = hubs.iter().copied().filter(|&other| other != hub).collect();
        let away = |city: usize| distance(places[hub], places[city]);
        others.sort_by(|&a, &b| away(a).total_cmp(&away(b)));
        pairs.extend(others.iter().take(3).map(|&other| [hub, other]));
    }
    pairs
}

fn weigh(places: &[[f64; 2]], streets: &BTreeMap<[usize; 2], bool>) -> Graph {
    let mut graph = Graph::new(places.len());
    for (&[a, b], &fast) in streets {
        let length = distance(places[a], places[b]);
        graph.add_both(a, b, length / if fast { FAST } else { 1.0 });
    }
    graph
}
