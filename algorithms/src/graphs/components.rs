//! What hangs together, what comes first, and how long it all takes.
//!
//! In a graph with one-way links, two places belong to the same *strong component* if a way leads
//! from each one to the other. *Tarjan's algorithm* finds all of them in a single walk. If each
//! component is only one place, the graph has no circle, and then there is an order in which
//! nothing comes before what it needs. Build tools, spreadsheets and package managers use it.
//!
//! Sources: R. E. Tarjan, *Depth-First Search and Linear Graph Algorithms*, 1972; A. B. Kahn,
//! *Topological Sorting of Large Networks*, 1962; J. E. Kelley and M. R. Walker, *Critical-Path
//! Planning and Scheduling*, 1959.

use super::{Graph, Soon};
use std::collections::BinaryHeap;

/// What the walk of [`strong_watched`] does in one step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// It comes to a new place.
    Enter {
        /// The place.
        place: usize,
        /// Where it came from. A new walk starts at a place without one.
        from: Option<usize>,
    },
    /// It finds a link to a place that it already knows and that is not in a finished group.
    Known {
        /// Start of the link.
        from: usize,
        /// Its end.
        to: usize,
    },
    /// A group is complete.
    Group(Vec<usize>),
}

/// Finds the strong components. Returns the number of the group of each place.
///
/// A link between two groups always leads to the smaller number.
///
/// ```
/// use algorithms::graphs::{Graph, components::strong};
///
/// let mut graph = Graph::new(4);
/// for (from, to) in [(0, 1), (1, 2), (2, 0), (2, 3)] {
///     graph.add(from, to, 1.0);
/// }
/// // The first three form a circle. From the last one, no way leads back.
/// assert_eq!(strong(&graph), [1, 1, 1, 0]);
/// ```
#[must_use]
pub fn strong(graph: &Graph) -> Vec<usize> {
    strong_watched(graph, |_| {})
}

/// Like [`strong`], and tells about each step.
pub fn strong_watched(graph: &Graph, mut watch: impl FnMut(Step)) -> Vec<usize> {
    const NEW: usize = usize::MAX;
    let mut number = vec![NEW; graph.len()];
    // The earliest place that each one can get back to.
    let mut earliest = vec![NEW; graph.len()];
    let mut group = vec![NEW; graph.len()];
    let (mut numbers, mut groups) = (0, 0);
    let mut waiting = Vec::new();
    for root in 0..graph.len() {
        if number[root] != NEW {
            continue;
        }
        let mut walk = vec![(root, 0)];
        while let Some(&(at, next)) = walk.last() {
            if next == 0 {
                (number[at], earliest[at]) = (numbers, numbers);
                numbers += 1;
                waiting.push(at);
                watch(Step::Enter {
                    place: at,
                    from: walk.len().checked_sub(2).map(|i| walk[i].0),
                });
            }
            if let Some(link) = graph.links(at).get(next) {
                if let Some(last) = walk.last_mut() {
                    last.1 += 1;
                }
                if number[link.to] == NEW {
                    walk.push((link.to, 0));
                } else if group[link.to] == NEW {
                    earliest[at] = earliest[at].min(number[link.to]);
                    watch(Step::Known {
                        from: at,
                        to: link.to,
                    });
                }
                // The first visit of a place happens only once, even if it has no link.
                continue;
            }
            walk.pop();
            if let Some(&(before, _)) = walk.last() {
                earliest[before] = earliest[before].min(earliest[at]);
            }
            if earliest[at] == number[at] {
                // Nobody here gets back any farther, so this is a complete group.
                let first = waiting.iter().rposition(|&p| p == at).unwrap_or(0);
                let members = waiting.split_off(first);
                for &member in &members {
                    group[member] = groups;
                }
                groups += 1;
                watch(Step::Group(members));
            }
        }
    }
    group
}

/// Puts all places in an order in which each link leads forward. If several places could be next,
/// the one with the smallest number is first.
///
/// # Errors
///
/// If there is a circle, no such order exists. The error holds the places of one circle.
pub fn order(graph: &Graph) -> Result<Vec<usize>, Vec<usize>> {
    let mut needs = vec![0usize; graph.len()];
    for place in 0..graph.len() {
        for link in graph.links(place) {
            needs[link.to] += 1;
        }
    }
    let ready = |place: usize| Soon {
        key: place as f64,
        item: place,
    };
    let free = (0..graph.len()).filter(|&place| needs[place] == 0);
    let mut open: BinaryHeap<_> = free.map(ready).collect();
    let mut found = Vec::new();
    while let Some(Soon { item: place, .. }) = open.pop() {
        found.push(place);
        for link in graph.links(place) {
            needs[link.to] -= 1;
            if needs[link.to] == 0 {
                open.push(ready(link.to));
            }
        }
    }
    if found.len() == graph.len() {
        Ok(found)
    } else {
        Err(circle(graph, &needs))
    }
}

/// A circle among the places that still need something. Each of them has such a place before it.
fn circle(graph: &Graph, needs: &[usize]) -> Vec<usize> {
    let mut before = vec![0; graph.len()];
    for place in (0..graph.len()).filter(|&place| needs[place] > 0) {
        for link in graph.links(place) {
            before[link.to] = place;
        }
    }
    let mut at = needs.iter().position(|&n| n > 0).unwrap_or(0);
    let mut seen = vec![false; graph.len()];
    while !std::mem::replace(&mut seen[at], true) {
        at = before[at];
    }
    let mut found = vec![at];
    while before[found[found.len() - 1]] != at {
        found.push(before[found[found.len() - 1]]);
    }
    found.reverse();
    found
}

/// When to do what, if everything starts as early as possible.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    /// Earliest start of each task.
    pub start: Vec<f64>,
    /// How long each task can wait without a delay for everything.
    pub slack: Vec<f64>,
    /// When all is done.
    pub end: f64,
}

/// Plans tasks that take some time. A link leads from a task to one that needs it. The weights of
/// the links are extra time to wait in between.
///
/// ```
/// use algorithms::graphs::{Graph, components::plan};
///
/// let mut tasks = Graph::new(3);
/// tasks.add(0, 2, 0.0);
/// tasks.add(1, 2, 0.0);
/// let plan = plan(&tasks, &[3.0, 5.0, 1.0]).unwrap();
/// assert_eq!((plan.start[2], plan.end), (5.0, 6.0));
/// // The first task has two days left, and the others are critical.
/// assert_eq!(plan.slack, [2.0, 0.0, 0.0]);
/// ```
///
/// # Errors
///
/// If tasks wait for each other in a circle, see [`order`].
///
/// # Panics
///
/// If not every task has a duration.
pub fn plan(graph: &Graph, durations: &[f64]) -> Result<Plan, Vec<usize>> {
    assert_eq!(graph.len(), durations.len(), "each task needs a duration");
    let order = order(graph)?;
    let mut start = vec![0.0f64; graph.len()];
    for &task in &order {
        for link in graph.links(task) {
            start[link.to] = start[link.to].max(start[task] + durations[task] + link.weight);
        }
    }
    let end = (0..graph.len()).fold(0.0f64, |end, task| end.max(start[task] + durations[task]));
    let mut latest: Vec<f64> = durations.iter().map(|duration| end - duration).collect();
    for &task in order.iter().rev() {
        for link in graph.links(task) {
            latest[task] = latest[task].min(latest[link.to] - link.weight - durations[task]);
        }
    }
    Ok(Plan {
        slack: latest
            .iter()
            .zip(&start)
            .map(|(late, early)| late - early)
            .collect(),
        start,
        end,
    })
}
