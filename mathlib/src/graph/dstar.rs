//! D* Lite: finds a shortest path, and repairs it after edges have changed instead of searching again.
//!
//! The search runs backwards, from the goal to the start, and remembers two numbers for each node.
//! `g` is the distance to the goal that it used last, and `rhs` is what the distance has to be according
//! to the neighbors: the smallest sum of an edge weight and the `g` behind it. After a change, both are
//! different at a few nodes. Only these go into the queue, and only from there the change spreads.
//!
//! [`DStarLite`] keeps the graph and its memory together. [`Replanner`] is the memory alone, for a graph
//! that somebody else owns. Weights have to be 0 or more, and infinity closes an edge.
//!
//! S. Koenig and M. Likhachev, "D* Lite", AAAI 2002, the version with moves of the start.

use std::cmp::Ordering;
use std::collections::BTreeSet;

use crate::events::debug;
use crate::graph::types::{Graph, Weight};

/// Result of D* Lite replan: path from start to goal (if any), and distance.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct DStarLiteResult {
    /// Path from start to goal (empty if no path).
    pub path: Vec<usize>,
    /// Distance from start to goal; `f64::INFINITY` if no path.
    pub dist: Weight,
}

/// A distance to the goal: the sum of the weights, and the number of edges for equal sums.
///
/// The paper needs weights above 0. Otherwise, two nodes with an edge of weight 0 in both directions could
/// each take an outdated distance from the other one, forever. The number of edges always grows.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Far(Weight, usize);

const UNKNOWN: Far = Far(Weight::INFINITY, 0);

impl Far {
    /// The distance behind one more edge.
    fn over(self, weight: Weight) -> Self {
        let sum = weight + self.0;
        // Also for a weight that is not a number.
        if sum < Weight::INFINITY {
            Self(sum, self.1 + 1)
        } else {
            UNKNOWN
        }
    }
}

impl Eq for Far {}

impl PartialOrd for Far {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Far {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.total_cmp(&other.0).then(self.1.cmp(&other.1))
    }
}

/// The place in the queue: the guess for a whole path through the node, then its distance to the goal.
type Key = (Far, Far);

/// What happened to a node that was taken out of the queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RepairKind {
    /// Its distance got smaller, and is final for this search.
    Shorter,
    /// Its distance was too small. It is unknown for now, and its neighbors have to look for another way.
    Longer,
    /// The start has moved since it came into the queue, so it went back in at a later place.
    Later,
}

/// One step of [`Replanner::repair_steps`], with everything that is known after it.
#[derive(Clone, Debug)]
pub struct RepairStep {
    /// The node that was taken out of the queue.
    pub node: usize,
    /// What happened to it.
    pub kind: RepairKind,
    /// The distance to the goal of each node.
    pub g: Vec<Weight>,
    /// The distance that the neighbors of each node promise.
    pub rhs: Vec<Weight>,
    /// The nodes in the queue, the next one first.
    pub waiting: Vec<usize>,
}

type Guess = Box<dyn Fn(usize, usize) -> Weight + Send + Sync>;

/// The memory of D* Lite, without the graph.
///
/// Every method that takes a graph needs the one for which it was made, with the changes that were
/// reported by [`edge_changed`](Self::edge_changed).
pub struct Replanner {
    start: usize,
    goal: usize,
    guess: Option<Guess>,
    g: Vec<Far>,
    rhs: Vec<Far>,
    queue: BTreeSet<(Key, usize)>,
    keys: Vec<Option<Key>>,
    /// How far the start has moved, as the guess measures it. Old keys are too small by at most this much.
    moved: Weight,
    looked_at: usize,
}

impl Replanner {
    /// A memory for a graph with `nodes` nodes, which knows nothing yet.
    ///
    /// # Panics
    /// Panics if `start` or `goal` is not a node.
    #[must_use]
    pub fn new(nodes: usize, start: usize, goal: usize) -> Self {
        assert!(start < nodes && goal < nodes);
        let mut plan = Self {
            start,
            goal,
            guess: None,
            g: vec![UNKNOWN; nodes],
            rhs: vec![UNKNOWN; nodes],
            queue: BTreeSet::new(),
            keys: vec![None; nodes],
            moved: 0.0,
            looked_at: 0,
        };
        plan.rhs[goal] = Far(0.0, 0);
        plan.queue_up(goal);
        plan
    }

    /// Uses a guess for the distance from one node to another, and forgets everything else. See
    /// [`DStarLite::with_heuristic`] for what the guess has to fulfill.
    #[must_use]
    pub fn with_heuristic(
        self,
        guess: impl Fn(usize, usize) -> Weight + Send + Sync + 'static,
    ) -> Self {
        let mut plan = Self::new(self.g.len(), self.start, self.goal);
        plan.guess = Some(Box::new(guess));
        plan.queue_up(plan.goal);
        plan
    }

    /// The node where the path starts.
    #[must_use]
    pub fn start(&self) -> usize {
        self.start
    }

    /// The distance from each node to the goal, as far as the searches needed it. Infinity for a node that
    /// no search has reached, and possibly out of date for one that does not matter for the path.
    #[must_use]
    pub fn distances(&self) -> Vec<Weight> {
        sums(&self.g)
    }

    /// How many nodes the last repair took out of the queue. One that came back counts again.
    #[must_use]
    pub fn looked_at(&self) -> usize {
        self.looked_at
    }

    /// Tells that the weight of an edge from `u` has changed in the graph, or that the edge is new.
    pub fn edge_changed(&mut self, graph: &Graph, u: usize) {
        self.look_again(graph, u);
    }

    /// Moves the start, for example because a robot has walked on.
    ///
    /// # Panics
    /// Panics if `start` is not a node.
    pub fn move_start(&mut self, start: usize) {
        assert!(start < self.g.len());
        self.moved += self.guess(self.start, start);
        self.start = start;
    }

    /// Brings the distances up to date that matter for the path from the start.
    pub fn repair(&mut self, graph: &Graph) {
        self.run(graph, |_, _, _| {});
    }

    /// The same as [`repair`](Self::repair), and keeps each step.
    #[must_use]
    pub fn repair_steps(&mut self, graph: &Graph) -> Vec<RepairStep> {
        let mut steps = Vec::new();
        self.run(graph, |plan, node, kind| {
            steps.push(RepairStep {
                node,
                kind,
                g: sums(&plan.g),
                rhs: sums(&plan.rhs),
                waiting: plan.queue.iter().map(|&(_, u)| u).collect(),
            });
        });
        steps
    }

    /// The path and its length after a repair.
    #[must_use]
    pub fn result(&self, graph: &Graph) -> DStarLiteResult {
        // The start itself can still be in the queue, so only its promise is up to date.
        let dist = self.rhs[self.start].0;
        let path = if dist.is_finite() {
            self.path(graph)
        } else {
            Vec::new()
        };
        DStarLiteResult { path, dist }
    }

    fn guess(&self, from: usize, to: usize) -> Weight {
        self.guess.as_ref().map_or(0.0, |guess| guess(from, to))
    }

    fn key(&self, u: usize) -> Key {
        let dist = self.g[u].min(self.rhs[u]);
        (
            Far(dist.0 + self.guess(self.start, u) + self.moved, 0),
            dist,
        )
    }

    /// Puts a node into the queue if its two numbers differ, and takes it out if they agree.
    fn queue_up(&mut self, u: usize) {
        if let Some(key) = self.keys[u].take() {
            self.queue.remove(&(key, u));
        }
        if self.g[u] != self.rhs[u] {
            let key = self.key(u);
            self.keys[u] = Some(key);
            self.queue.insert((key, u));
        }
    }

    /// The best that the neighbors of a node promise.
    fn promise(&self, graph: &Graph, u: usize) -> Far {
        let all = graph.neighbors(u).iter();
        all.map(|&(v, w)| self.g[v].over(w))
            .min()
            .unwrap_or(UNKNOWN)
    }

    fn look_again(&mut self, graph: &Graph, u: usize) {
        if u != self.goal {
            self.rhs[u] = self.promise(graph, u);
        }
        self.queue_up(u);
    }

    fn run(&mut self, graph: &Graph, mut after: impl FnMut(&Self, usize, RepairKind)) {
        self.looked_at = 0;
        while let Some(&(old, u)) = self.queue.first() {
            let start = self.start;
            // Nothing that waits can lead to a shorter path any more.
            if old >= self.key(start) && self.rhs[start] <= self.g[start] {
                break;
            }
            self.looked_at += 1;
            let kind = if old < self.key(u) {
                self.queue_up(u);
                RepairKind::Later
            } else if self.g[u] > self.rhs[u] {
                self.g[u] = self.rhs[u];
                self.queue_up(u);
                RepairKind::Shorter
            } else {
                self.g[u] = UNKNOWN;
                self.look_again(graph, u);
                RepairKind::Longer
            };
            if kind != RepairKind::Later {
                for &(v, _) in graph.in_neighbors(u) {
                    self.look_again(graph, v);
                }
            }
            after(self, u, kind);
        }
    }

    /// Follows the best promise from node to node. The number of edges to the goal shrinks with each one.
    fn path(&self, graph: &Graph) -> Vec<usize> {
        let mut path = vec![self.start];
        let mut u = self.start;
        while u != self.goal && path.len() <= self.g.len() {
            let all = graph.neighbors(u).iter();
            let Some(&(v, _)) = all.min_by_key(|&&(v, w)| self.g[v].over(w)) else {
                break;
            };
            path.push(v);
            u = v;
        }
        path
    }
}

fn sums(distances: &[Far]) -> Vec<Weight> {
    distances.iter().map(|far| far.0).collect()
}

/// D* Lite: a graph with a start and a goal whose path can be repaired after edges have changed.
///
/// The first [`replan`](Self::replan) is a search from the goal to the start. Later ones only look at the
/// nodes whose distance to the goal has changed and that matter for the path. That is little work if edges
/// change close to the start, as for a robot that sees its surroundings. Changes close to the goal can
/// cost more than a new search, because the distances of many nodes depend on them.
///
/// # Example
///
/// ```
/// use mathlib::{DStarLite, Graph};
/// let mut g = Graph::from_grid_2d(20, 20);
/// let mut plan = DStarLite::new(&mut g, 0, 399);
/// assert_eq!(plan.replan().dist, 38.0);
/// // The first step to the right is closed.
/// plan.update_edge(0, 1, f64::INFINITY);
/// let repaired = plan.replan();
/// assert_eq!(repaired.dist, 38.0);
/// assert_eq!(repaired.path[1], 20);
/// ```
pub struct DStarLite<'a> {
    graph: &'a mut Graph,
    plan: Replanner,
}

impl<'a> DStarLite<'a> {
    /// Creates state with graph, start and goal. Call `replan()` to get initial path.
    ///
    /// Without a guess, each search looks at all nodes that are nearer to the goal than the start is, as
    /// Dijkstra does. That is always right. See [`with_heuristic`](Self::with_heuristic) for less work.
    ///
    /// # Panics
    /// Panics if `start` or `goal` is not a node.
    pub fn new(graph: &'a mut Graph, start: usize, goal: usize) -> Self {
        let plan = Replanner::new(graph.num_nodes(), start, goal);
        Self { graph, plan }
    }

    /// Uses a guess for the distance from one node to another, such as the straight line on a map, so that
    /// the searches look in the direction of the start. Forgets all earlier searches.
    ///
    /// The guess has to be 0 from a node to itself, and otherwise between 0 and the shortest distance, also
    /// after all later changes. A guess for `a` to `c` may not be longer than the ones for `a` to `b` and
    /// `b` to `c` together. If it breaks these rules, the path can be longer than the shortest one.
    #[must_use]
    pub fn with_heuristic(
        self,
        guess: impl Fn(usize, usize) -> Weight + Send + Sync + 'static,
    ) -> Self {
        Self {
            plan: self.plan.with_heuristic(guess),
            graph: self.graph,
        }
    }

    /// Updates edge (u, v) to new cost. Add the edge if missing. Call `replan()` after updates.
    ///
    /// If there are several edges from `u` to `v`, the first one changes. An edge from `v` to `u` is another
    /// edge and stays as it is.
    ///
    /// # Panics
    /// Panics if `u` or `v` is not a node.
    pub fn update_edge(&mut self, u: usize, v: usize, new_cost: Weight) {
        self.graph.set_weight(u, v, new_cost);
        self.plan.edge_changed(self.graph, u);
    }

    /// Moves the start, for example because a robot has walked on. Call `replan()` afterwards.
    ///
    /// # Panics
    /// Panics if `start` is not a node.
    pub fn move_start(&mut self, start: usize) {
        self.plan.move_start(start);
    }

    /// Repairs the distances that have changed, and returns path and distance from start to goal.
    pub fn replan(&mut self) -> DStarLiteResult {
        self.plan.repair(self.graph);
        self.plan.result(self.graph)
    }

    /// How many nodes the last `replan()` had to look at.
    #[must_use]
    pub fn looked_at(&self) -> usize {
        self.plan.looked_at()
    }
}

/// One-shot: run replan from start to goal on the given graph. For incremental use, use `DStarLite::new` and call `replan()` / `update_edge()` / `replan()`.
#[must_use]
pub fn dstar_lite(graph: &mut Graph, start: usize, goal: usize) -> DStarLiteResult {
    let num_nodes = graph.num_nodes();
    debug!(num_nodes, start, goal, "dstar_lite");
    let mut dl = DStarLite::new(graph, start, goal);
    dl.replan()
}
