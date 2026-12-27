//! How a map app finds a way across a country at once: contraction hierarchies.
//!
//! Dijkstra's algorithm looks at every crossing that is closer than the goal. For a long trip, that
//! is half of the country. But nobody thinks of all village streets on a long trip: they matter
//! only close to the start and close to the goal.
//!
//! So the map is prepared once. One place after the other is taken out, the least important one
//! first. If a shortest way led over it, a *shortcut* between its neighbors takes over. A question
//! then only goes up, from the start and from the goal to more and more important places, until both
//! searches meet at the top of the way.
//!
//! Source: R. Geisberger, P. Sanders, D. Schultes and D. Delling, *Contraction Hierarchies: Faster
//! and Simpler Hierarchical Routing in Road Networks*, 2008.

use super::{Graph, Soon};
use std::collections::{BTreeMap, BinaryHeap};

/// The answer to one question.
#[derive(Debug, Clone, PartialEq)]
pub struct Trip {
    /// All places from the start to the goal, or nothing if there is no way.
    pub path: Vec<usize>,
    /// Length of the way, or infinity.
    pub length: f64,
    /// The places that the search from the start looked at, in order.
    pub ahead: Vec<usize>,
    /// The places that a second search from the goal looked at, in order.
    pub back: Vec<usize>,
}

/// One search that goes on step by step.
struct Front<K> {
    walked: BTreeMap<usize, (f64, Option<(usize, K)>)>,
    open: BinaryHeap<Soon<usize>>,
    order: Vec<usize>,
}

impl<K: Copy> Front<K> {
    fn new(start: usize) -> Self {
        Self {
            walked: BTreeMap::from([(start, (0.0, None))]),
            open: BinaryHeap::from([Soon {
                key: 0.0,
                item: start,
            }]),
            order: Vec::new(),
        }
    }

    fn length(&self, place: usize) -> f64 {
        self.walked.get(&place).map_or(f64::INFINITY, |way| way.0)
    }

    /// Length of all ways that are still open. Old entries of the heap are dropped here.
    fn next(&mut self) -> f64 {
        while let Some(next) = self.open.peek() {
            if next.key <= self.length(next.item) {
                return next.key;
            }
            self.open.pop();
        }
        f64::INFINITY
    }

    fn step(&mut self, links: impl Fn(usize) -> Vec<(usize, f64, K)>) -> Option<usize> {
        self.next();
        let Soon { key, item: place } = self.open.pop()?;
        self.order.push(place);
        for (to, weight, kind) in links(place) {
            if key + weight < self.length(to) {
                self.walked.insert(to, (key + weight, Some((place, kind))));
                self.open.push(Soon {
                    key: key + weight,
                    item: to,
                });
            }
        }
        Some(place)
    }

    /// The places before a place, with the link from each one, back to the start.
    fn back_from(&self, place: usize) -> Vec<(usize, usize, K)> {
        let mut steps = Vec::new();
        let mut at = place;
        while let Some(&(_, Some((from, kind)))) = self.walked.get(&at) {
            steps.push((from, at, kind));
            at = from;
        }
        steps
    }
}

fn plain(graph: &Graph) -> impl Fn(usize) -> Vec<(usize, f64, ())> + '_ {
    |place| {
        let links = graph.links(place).iter();
        links.map(|link| (link.to, link.weight, ())).collect()
    }
}

/// Dijkstra's algorithm, which stops at the goal.
#[must_use]
pub fn dijkstra(graph: &Graph, start: usize, goal: usize) -> Trip {
    let mut front = Front::new(start);
    while front.step(plain(graph)).is_some_and(|place| place != goal) {}
    let length = front.length(goal);
    let mut path = Vec::new();
    if length.is_finite() {
        path.push(goal);
        path.extend(front.back_from(goal).iter().map(|step| step.0));
        path.reverse();
    }
    Trip {
        path,
        length,
        ahead: front.order,
        back: Vec::new(),
    }
}

/// Two searches that go toward each other. `turned` is the graph with all links in the other
/// direction, see [`Graph::turned`].
#[must_use]
pub fn from_both_sides(graph: &Graph, turned: &Graph, start: usize, goal: usize) -> Trip {
    // Both have seen every way that is shorter than what they walked together.
    let enough = |ahead: f64, back: f64, best: f64| ahead + back >= best;
    let (ahead, back, meeting) = meet(start, goal, plain(graph), plain(turned), enough);
    let mut path = Vec::new();
    let mut length = f64::INFINITY;
    if let Some(meeting) = meeting {
        length = ahead.length(meeting) + back.length(meeting);
        path.extend(ahead.back_from(meeting).iter().rev().map(|step| step.0));
        path.push(meeting);
        path.extend(back.back_from(meeting).iter().map(|step| step.0));
    }
    Trip {
        path,
        length,
        ahead: ahead.order,
        back: back.order,
    }
}

/// Runs both searches until no better way can come. Returns also where they met.
fn meet<K: Copy>(
    start: usize,
    goal: usize,
    links: impl Fn(usize) -> Vec<(usize, f64, K)>,
    turned: impl Fn(usize) -> Vec<(usize, f64, K)>,
    enough: impl Fn(f64, f64, f64) -> bool,
) -> (Front<K>, Front<K>, Option<usize>) {
    let (mut ahead, mut back) = (Front::new(start), Front::new(goal));
    let mut best = (f64::INFINITY, None);
    loop {
        let next = [ahead.next(), back.next()];
        if (next[0].is_infinite() && next[1].is_infinite()) || enough(next[0], next[1], best.0) {
            break;
        }
        let place = if next[0] <= next[1] {
            ahead.step(&links)
        } else {
            back.step(&turned)
        };
        if let Some(place) = place {
            let length = ahead.length(place) + back.length(place);
            if length < best.0 {
                best = (length, Some(place));
            }
        }
    }
    (ahead, back, best.1)
}

/// A link of the prepared map, and the place in its middle if it is a shortcut.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Road {
    weight: f64,
    over: Option<usize>,
}

/// A map that is ready for questions.
///
/// ```
/// use algorithms::graphs::{Graph, road_maps::Highways};
///
/// let mut map = Graph::new(5);
/// for i in 0..4 {
///     map.add_both(i, i + 1, 1.0);
/// }
/// let highways = Highways::new(&map);
/// let trip = highways.search(0, 4);
/// assert_eq!((trip.path, trip.length), (vec![0, 1, 2, 3, 4], 4.0));
/// ```
#[derive(Debug, Clone)]
pub struct Highways {
    /// When each place was taken out. The last one is the most important.
    rank: Vec<usize>,
    /// Roads from each place to more important ones.
    up: Vec<BTreeMap<usize, Road>>,
    /// Roads to each place from more important ones.
    down: Vec<BTreeMap<usize, Road>>,
}

/// Keeps the shorter one of two roads between the same places.
fn build(roads: &mut BTreeMap<usize, Road>, to: usize, road: Road) {
    let old = roads.entry(to).or_insert(road);
    if road.weight < old.weight {
        *old = road;
    }
}

impl Highways {
    /// Prepares a map. This is the slow part, but it happens only once.
    #[must_use]
    pub fn new(graph: &Graph) -> Self {
        let count = graph.len();
        let mut up = vec![BTreeMap::new(); count];
        let mut down = vec![BTreeMap::new(); count];
        for (from, up) in up.iter_mut().enumerate() {
            for link in graph.links(from).iter().filter(|link| link.to != from) {
                let road = Road {
                    weight: link.weight,
                    over: None,
                };
                build(up, link.to, road);
                build(&mut down[link.to], from, road);
            }
        }
        let mut map = Self {
            rank: vec![usize::MAX; count],
            up,
            down,
        };
        // Neighbors that are gone. This spreads the work evenly over the map.
        let mut gone = vec![0usize; count];
        let mut open: BinaryHeap<_> = (0..count)
            .map(|place| Soon {
                key: map.price(place, 0),
                item: place,
            })
            .collect();
        let mut next_rank = 0;
        while let Some(Soon { item: place, .. }) = open.pop() {
            // Prices change when neighbors leave. If this one is no longer the lowest, wait.
            let key = map.price(place, gone[place]);
            if open.peek().is_some_and(|next| key > next.key) {
                open.push(Soon { key, item: place });
                continue;
            }
            for (from, to, weight) in map.needed(place) {
                let road = Road {
                    weight,
                    over: Some(place),
                };
                build(&mut map.up[from], to, road);
                build(&mut map.down[to], from, road);
            }
            // From now on, nobody goes down to this place.
            for from in map.down[place].keys().copied().collect::<Vec<_>>() {
                map.up[from].remove(&place);
                gone[from] += 1;
            }
            for to in map.up[place].keys().copied().collect::<Vec<_>>() {
                map.down[to].remove(&place);
                gone[to] += 1;
            }
            map.rank[place] = next_rank;
            next_rank += 1;
        }
        map
    }

    /// How bad it is to take a place out now: new shortcuts minus the roads that go away.
    fn price(&self, place: usize, gone: usize) -> f64 {
        let roads = self.up[place].len() + self.down[place].len();
        self.needed(place).len() as f64 - roads as f64 + gone as f64
    }

    /// The shortcuts that have to replace a place.
    fn needed(&self, place: usize) -> Vec<(usize, usize, f64)> {
        let mut found = Vec::new();
        for (&from, first) in &self.down[place] {
            let ways = self.up[place].iter().filter(|(to, _)| **to != from);
            let ways: Vec<_> = ways
                .map(|(&to, second)| (to, first.weight + second.weight))
                .collect();
            let longest = ways.iter().fold(0.0, |most: f64, way| most.max(way.1));
            let around = self.around(from, place, longest);
            for (to, length) in ways {
                if around.get(&to).is_none_or(|&other| other > length) {
                    found.push((from, to, length));
                }
            }
        }
        found
    }

    /// Short ways from a place that do not lead over another one. It is fine to miss some, because
    /// that only gives a shortcut too many.
    fn around(&self, from: usize, without: usize, longest: f64) -> BTreeMap<usize, f64> {
        const MOST: usize = 60;
        let mut walked = BTreeMap::from([(from, 0.0)]);
        let mut open = BinaryHeap::from([Soon {
            key: 0.0,
            item: from,
        }]);
        let mut steps = 0;
        while let Some(Soon { key, item }) = open.pop() {
            if key > longest || steps == MOST {
                break;
            }
            if key > walked[&item] {
                continue;
            }
            steps += 1;
            for (&to, road) in self.up[item].iter().filter(|(to, _)| **to != without) {
                let length = key + road.weight;
                if walked.get(&to).is_none_or(|&old| length < old) {
                    walked.insert(to, length);
                    open.push(Soon {
                        key: length,
                        item: to,
                    });
                }
            }
        }
        walked
    }

    /// How important each place is. The highest number is the top of the map.
    #[must_use]
    pub fn ranks(&self) -> &[usize] {
        &self.rank
    }

    /// All shortcuts, each as its two ends and the place in its middle.
    #[must_use]
    pub fn shortcuts(&self) -> Vec<[usize; 3]> {
        let ends = |place: usize| {
            let up = self.up[place]
                .iter()
                .map(move |(&to, road)| (place, to, road));
            let down = self.down[place]
                .iter()
                .map(move |(&from, road)| (from, place, road));
            up.chain(down)
        };
        (0..self.rank.len())
            .flat_map(ends)
            .filter_map(|(from, to, road)| road.over.map(|over| [from, to, over]))
            .collect()
    }

    /// Answers one question.
    ///
    /// # Panics
    ///
    /// If one of the places does not exist.
    #[must_use]
    pub fn search(&self, start: usize, goal: usize) -> Trip {
        assert!(
            start.max(goal) < self.rank.len(),
            "start and goal must be on the map"
        );
        let roads = |roads: &BTreeMap<usize, Road>| {
            let roads = roads.iter();
            roads
                .map(|(&to, road)| (to, road.weight, road.over))
                .collect()
        };
        // Ways go up and then down, so one search alone may still find a better top.
        let enough = |ahead: f64, back: f64, best: f64| ahead.min(back) >= best;
        let (ahead, back, top) = meet(
            start,
            goal,
            |place| roads(&self.up[place]),
            |place| roads(&self.down[place]),
            enough,
        );
        let mut path = Vec::new();
        let mut length = f64::INFINITY;
        if let Some(top) = top {
            length = ahead.length(top) + back.length(top);
            path.push(start);
            for &(from, to, over) in ahead.back_from(top).iter().rev() {
                self.unpack(from, to, over, &mut path);
            }
            for &(to, from, over) in &back.back_from(top) {
                self.unpack(from, to, over, &mut path);
            }
        }
        Trip {
            path,
            length,
            ahead: ahead.order,
            back: back.order,
        }
    }

    /// Replaces a shortcut by the real roads below it.
    fn unpack(&self, from: usize, to: usize, over: Option<usize>, path: &mut Vec<usize>) {
        match over {
            Some(over) => {
                self.unpack(from, over, self.down[over][&from].over, path);
                self.unpack(over, to, self.up[over][&to].over, path);
            }
            None => path.push(to),
        }
    }
}
