//! Jump point search: A\* that runs over open ground without stopping.
//!
//! On a grid, there are many equally short ways across open ground, and A\* looks at all of them.
//! Jump point search agrees on one: diagonal steps first, then straight ones. Then it only has to
//! stop where a wall ends, because only there can a shortest way turn. These places are called
//! *jump points*. The cells in between are read, but never put into the list.
//!
//! This is the version in which diagonal steps may not cut the corner of a wall.
//!
//! Sources: D. Harabor and A. Grastien, *Online Graph Pruning for Pathfinding on Grid Maps*, 2011,
//! and *The JPS Pathfinding System*, 2012, for the rule about corners.

use super::Soon;
use crate::structures::astar::{Guess, Map};
use std::collections::BinaryHeap;
use std::f64::consts::SQRT_2;

/// A run over open ground in one direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Run {
    /// Cell where it starts.
    pub from: usize,
    /// Last cell that it read.
    pub to: usize,
    /// Whether it ends at a jump point, and not at a wall.
    pub found: bool,
}

/// What [`search`] found.
#[derive(Debug, Clone, PartialEq)]
pub struct Search {
    /// The cells that came out of the list, and how many of `runs` were done after each of them.
    pub stops: Vec<(usize, usize)>,
    /// All runs in order.
    pub runs: Vec<Run>,
    /// The cells where the way turns, with the start and the goal, or nothing if there is no way.
    pub path: Vec<usize>,
    /// Length of the way, or infinity.
    pub cost: f64,
    /// How many cells the runs have read.
    pub reads: usize,
}

struct Ground<'a> {
    map: &'a Map,
    width: i32,
    height: i32,
    goal: [i32; 2],
    runs: Vec<Run>,
    reads: usize,
}

impl Ground<'_> {
    fn is_free(&self, [x, y]: [i32; 2]) -> bool {
        let inside = x >= 0 && x < self.width && y >= 0 && y < self.height;
        inside && self.map.costs()[self.number([x, y])].is_finite()
    }

    const fn number(&self, [x, y]: [i32; 2]) -> usize {
        (y * self.width + x) as usize
    }

    const fn cell(&self, number: usize) -> [i32; 2] {
        [number as i32 % self.width, number as i32 / self.width]
    }

    /// Runs in one direction and returns the next jump point.
    fn run(&mut self, from: [i32; 2], [dx, dy]: [i32; 2]) -> Option<[i32; 2]> {
        let mut at = from;
        let found = loop {
            let next = [at[0] + dx, at[1] + dy];
            let corner_free = self.is_free([next[0], at[1]]) && self.is_free([at[0], next[1]]);
            if !corner_free || !self.is_free(next) {
                break None;
            }
            self.reads += 1;
            at = next;
            if at == self.goal {
                break Some(at);
            }
            let stop = if dx != 0 && dy != 0 {
                self.peek(at, [dx, 0]) || self.peek(at, [0, dy])
            } else {
                // Beside the cell is open ground, but there was a wall one step before.
                [1, -1].into_iter().any(|side| {
                    let beside = [at[0] + side * dy, at[1] + side * dx];
                    self.is_free(beside) && !self.is_free([beside[0] - dx, beside[1] - dy])
                })
            };
            if stop {
                break Some(at);
            }
        };
        if at != from {
            self.runs.push(Run {
                from: self.number(from),
                to: self.number(at),
                found: found.is_some(),
            });
        }
        found
    }

    fn peek(&mut self, from: [i32; 2], direction: [i32; 2]) -> bool {
        self.run(from, direction).is_some()
    }
}

/// Searches the shortest way with diagonal steps on a map without slow ground.
///
/// ```
/// use algorithms::graphs::jump_points::search;
/// use algorithms::structures::astar::Map;
///
/// let map = Map::parse(".......\n...#...\n...#...\n.......");
/// let found = search(&map, 7, 13);
/// // One step up beside the wall, and one down behind it.
/// assert!((found.cost - (4.0 + 2.0 * 2f64.sqrt())).abs() < 1e-12);
/// assert!(found.stops.len() < 8);
/// ```
///
/// # Panics
///
/// If the start or the goal is not on the map, or if a step costs more than 1 anywhere. On slow
/// ground, equally long ways do not cost the same, and the trick does not work.
#[must_use]
pub fn search(map: &Map, start: usize, goal: usize) -> Search {
    let costs = map.costs();
    assert!(
        start.max(goal) < costs.len(),
        "start and goal must be on the map"
    );
    assert!(
        costs.iter().all(|&cost| cost == 1.0 || cost.is_infinite()),
        "all free ground must cost the same"
    );
    let width = map.width() as i32;
    let mut ground = Ground {
        map,
        width,
        height: (costs.len() / map.width()) as i32,
        goal: [goal as i32 % width, goal as i32 / width],
        runs: Vec::new(),
        reads: 0,
    };
    let mut walked = vec![f64::INFINITY; costs.len()];
    let mut from = vec![None; costs.len()];
    let mut done = vec![false; costs.len()];
    let mut stops = Vec::new();
    walked[start] = 0.0;
    let mut open = BinaryHeap::from([Soon {
        key: 0.0,
        item: start,
    }]);
    while let Some(Soon { item: number, .. }) = open.pop() {
        if std::mem::replace(&mut done[number], true) {
            continue;
        }
        if number == goal {
            stops.push((number, ground.runs.len()));
            break;
        }
        let at = ground.cell(number);
        for direction in directions(&ground, at, from[number].map(|cell| ground.cell(cell))) {
            let Some(next) = ground.run(at, direction) else {
                continue;
            };
            let there = ground.number(next);
            let (dx, dy) = (at[0].abs_diff(next[0]), at[1].abs_diff(next[1]));
            let length = f64::from(dx.max(dy)) * if dx > 0 && dy > 0 { SQRT_2 } else { 1.0 };
            if walked[number] + length < walked[there] {
                walked[there] = walked[number] + length;
                from[there] = Some(number);
                let [gx, gy] = ground.goal;
                let left = Guess::Diagonals
                    .length(gx.abs_diff(next[0]) as usize, gy.abs_diff(next[1]) as usize);
                open.push(Soon {
                    key: walked[there] + left,
                    item: there,
                });
            }
        }
        stops.push((number, ground.runs.len()));
    }
    let mut path = Vec::new();
    if walked[goal].is_finite() {
        path = std::iter::successors(Some(goal), |&cell| from[cell]).collect();
        path.reverse();
    }
    Search {
        stops,
        runs: ground.runs,
        path,
        cost: walked[goal],
        reads: ground.reads,
    }
}

/// Where a shortest way can go on. The start can go everywhere.
fn directions(ground: &Ground, at: [i32; 2], from: Option<[i32; 2]>) -> Vec<[i32; 2]> {
    let Some(from) = from else {
        return (0..9)
            .map(|i| [i % 3 - 1, i / 3 - 1])
            .filter(|&direction| direction != [0, 0])
            .collect();
    };
    let [dx, dy] = [(at[0] - from[0]).signum(), (at[1] - from[1]).signum()];
    if dx != 0 && dy != 0 {
        return vec![[dx, dy], [dx, 0], [0, dy]];
    }
    let mut found = vec![[dx, dy]];
    for side in [1, -1] {
        let beside = [side * dy, side * dx];
        // A turn is only needed right behind the end of a wall.
        let ended = !ground.is_free([at[0] + beside[0] - dx, at[1] + beside[1] - dy]);
        if ended {
            found.extend([beside, [beside[0] + dx, beside[1] + dy]]);
        }
    }
    found
}
