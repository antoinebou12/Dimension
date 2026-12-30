//! The steps of Dijkstra, D* Lite, graph coloring, BFS and DFS for the pages that explain them. Lists that
//! have another length in each step are read step by step.

use wasm_bindgen::prelude::*;

use crate::Graph;
use crate::graph::{
    ColoringStep, DijkstraStep, RepairKind, RepairStep, Replanner, TraversalStep, bfs_steps,
    dfs_steps, dijkstra_steps, dsatur_coloring_steps, greedy_coloring_steps,
};

/// More steps than any picture can show.
const MOST_STEPS: usize = 2_000;

fn error(text: &str) -> JsError {
    JsError::new(text)
}

fn step<T>(steps: &[T], i: usize) -> Result<&T, JsError> {
    steps.get(i).ok_or_else(|| error("there is no such step"))
}

/// A node for JavaScript, with −1 for none.
fn or_none(node: Option<usize>) -> i32 {
    node.and_then(|v| i32::try_from(v).ok()).unwrap_or(-1)
}

/// A graph from pairs of nodes.
fn from_pairs(nodes: usize, pairs: &[usize], both: bool) -> Result<Graph, JsError> {
    let mut graph = Graph::new(nodes);
    for pair in pairs.as_chunks::<2>().0 {
        if pair[0] >= nodes || pair[1] >= nodes {
            return Err(error("an edge leads to a node that does not exist"));
        }
        if both {
            graph.add_edge_undirected(pair[0], pair[1], 1.0);
        } else {
            graph.add_edge(pair[0], pair[1], 1.0);
        }
    }
    Ok(graph)
}

/// A search with Dijkstra's algorithm, node by node.
#[wasm_bindgen(js_name = WasmDijkstraSteps)]
pub struct WasmDijkstraSteps {
    steps: Vec<DijkstraStep>,
}

#[wasm_bindgen(js_class = WasmDijkstraSteps)]
impl WasmDijkstraSteps {
    /// `roads` has two nodes and a length for each road, and `lanes` is 2 for roads in both directions.
    /// Lengths below 0 are allowed, and the search stops after many steps if it would never end.
    #[wasm_bindgen(constructor)]
    pub fn new(
        nodes: usize,
        roads: &[f64],
        lanes: usize,
        start: usize,
    ) -> Result<WasmDijkstraSteps, JsError> {
        if start >= nodes {
            return Err(error("the start does not exist"));
        }
        let mut graph = Graph::new(nodes);
        for road in roads.as_chunks::<3>().0 {
            #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
            let (u, v) = (road[0] as usize, road[1] as usize);
            if u >= nodes || v >= nodes {
                return Err(error("a road leads to a node that does not exist"));
            }
            graph.add_edge(u, v, road[2]);
            if lanes > 1 {
                graph.add_edge(v, u, road[2]);
            }
        }
        Ok(Self {
            steps: dijkstra_steps(&graph, start, MOST_STEPS),
        })
    }

    /// The node that each step takes out of the list.
    pub fn nodes(&self) -> Vec<usize> {
        self.steps.iter().map(|step| step.node).collect()
    }

    /// The distances after a step.
    pub fn distances(&self, i: usize) -> Result<Vec<f64>, JsError> {
        Ok(step(&self.steps, i)?.dist.clone())
    }

    /// The node before each node on its way, or −1.
    pub fn before(&self, i: usize) -> Result<Vec<i32>, JsError> {
        Ok(step(&self.steps, i)?
            .prev
            .iter()
            .map(|&u| or_none(u))
            .collect())
    }

    /// The nodes in the list after a step, nearest first.
    pub fn waiting(&self, i: usize) -> Result<Vec<usize>, JsError> {
        Ok(step(&self.steps, i)?.waiting.clone())
    }
}

/// BFS or DFS, node by node.
#[wasm_bindgen(js_name = WasmTraversalSteps)]
pub struct WasmTraversalSteps {
    steps: Vec<TraversalStep>,
}

#[wasm_bindgen(js_class = WasmTraversalSteps)]
impl WasmTraversalSteps {
    /// `pairs` has two nodes for each edge. `deep` is DFS, otherwise it is BFS.
    #[wasm_bindgen(constructor)]
    pub fn new(
        nodes: usize,
        pairs: &[usize],
        start: usize,
        deep: bool,
    ) -> Result<WasmTraversalSteps, JsError> {
        // Both searches follow an edge in both directions, so each pair is needed only once.
        let graph = from_pairs(nodes, pairs, false)?;
        let steps = if deep {
            dfs_steps(&graph, start)
        } else {
            bfs_steps(&graph, start)
        };
        Ok(Self { steps })
    }

    /// The nodes in the order of their visits.
    pub fn nodes(&self) -> Vec<usize> {
        self.steps.iter().map(|step| step.node).collect()
    }

    /// The node from which each step found its node, or −1.
    pub fn parents(&self) -> Vec<i32> {
        self.steps.iter().map(|step| or_none(step.parent)).collect()
    }

    /// The list after a step, with the newest entries at the end.
    pub fn waiting(&self, i: usize) -> Result<Vec<usize>, JsError> {
        Ok(step(&self.steps, i)?.waiting.clone())
    }
}

/// A graph coloring, node by node.
#[wasm_bindgen(js_name = WasmColoringSteps)]
pub struct WasmColoringSteps {
    steps: Vec<ColoringStep>,
    order: Vec<usize>,
}

#[wasm_bindgen(js_class = WasmColoringSteps)]
impl WasmColoringSteps {
    /// `pairs` has two nodes for each edge, and `order` has all nodes in the order in which the greedy
    /// coloring takes them. With `dsatur`, the algorithm chooses the order.
    #[wasm_bindgen(constructor)]
    pub fn new(
        pairs: &[usize],
        order: Vec<usize>,
        dsatur: bool,
    ) -> Result<WasmColoringSteps, JsError> {
        // The library takes the nodes by their numbers, so they get new ones.
        let mut place = vec![usize::MAX; order.len()];
        for (i, &node) in order.iter().enumerate() {
            match place.get_mut(node) {
                Some(free) if *free == usize::MAX => *free = i,
                _ => return Err(error("the order needs each node once")),
            }
        }
        let known = |node: &usize| place.get(*node).copied().unwrap_or(usize::MAX);
        let renamed: Vec<usize> = pairs.iter().map(known).collect();
        let graph = from_pairs(order.len(), &renamed, true)?;
        let steps = if dsatur {
            dsatur_coloring_steps(&graph)
        } else {
            greedy_coloring_steps(&graph)
        };
        Ok(Self { steps, order })
    }

    /// The node that each step colors.
    pub fn nodes(&self) -> Vec<usize> {
        self.steps.iter().map(|s| self.order[s.node]).collect()
    }

    /// The color that it gets.
    pub fn colors(&self) -> Vec<usize> {
        self.steps.iter().map(|step| step.color).collect()
    }

    /// The colors of its neighbors.
    pub fn forbidden(&self, i: usize) -> Result<Vec<usize>, JsError> {
        Ok(step(&self.steps, i)?.forbidden.clone())
    }

    /// How many different colors each node saw around it before a step. Only for `DSatur`.
    pub fn saturation(&self, i: usize) -> Result<Vec<usize>, JsError> {
        let seen = &step(&self.steps, i)?.saturation;
        let mut out = vec![0; self.order.len()];
        for (&node, &count) in self.order.iter().zip(seen) {
            out[node] = count;
        }
        Ok(out)
    }
}

/// A map of squares with a robot, and its plan from D* Lite. Each square is a node, row by row.
#[wasm_bindgen(js_name = WasmRobotPlan)]
pub struct WasmRobotPlan {
    graph: Graph,
    plan: Replanner,
    walls: Vec<bool>,
    width: usize,
    goal: usize,
}

/// Steps to the sides, up and down, without looking at walls. No real way is shorter.
fn guess(width: usize) -> impl Fn(usize, usize) -> f64 {
    move |a, b| ((a % width).abs_diff(b % width) + (a / width).abs_diff(b / width)) as f64
}

#[wasm_bindgen(js_class = WasmRobotPlan)]
impl WasmRobotPlan {
    /// A map without walls.
    #[wasm_bindgen(constructor)]
    pub fn new(
        width: usize,
        height: usize,
        start: usize,
        goal: usize,
    ) -> Result<WasmRobotPlan, JsError> {
        if width == 0 || height == 0 || width > 200 || height > 200 {
            return Err(error("a map has 1 to 200 squares on each side"));
        }
        if start >= width * height || goal >= width * height {
            return Err(error("the start and the goal have to be on the map"));
        }
        Ok(Self {
            graph: Graph::from_grid_2d(height, width),
            plan: Replanner::new(width * height, start, goal).with_heuristic(guess(width)),
            walls: vec![false; width * height],
            width,
            goal,
        })
    }

    /// Closes a square, or opens it. The robot knows this at once, but repairs its plan later.
    pub fn wall(&mut self, square: usize, closed: bool) -> Result<(), JsError> {
        let Some(wall) = self.walls.get_mut(square) else {
            return Err(error("this square is not on the map"));
        };
        *wall = closed;
        let around: Vec<usize> = self.graph.neighbors(square).iter().map(|e| e.0).collect();
        for &next in &around {
            let shut = closed || self.walls[next];
            let weight = if shut { f64::INFINITY } else { 1.0 };
            self.graph.set_weight(square, next, weight);
            self.graph.set_weight(next, square, weight);
        }
        for u in around.into_iter().chain([square]) {
            self.plan.edge_changed(&self.graph, u);
        }
        Ok(())
    }

    /// Moves the robot to another square.
    pub fn walk(&mut self, square: usize) -> Result<(), JsError> {
        if square >= self.walls.len() {
            return Err(error("this square is not on the map"));
        }
        self.plan.move_start(square);
        Ok(())
    }

    /// Repairs the plan and returns the steps.
    pub fn repair(&mut self) -> WasmRepairSteps {
        WasmRepairSteps {
            steps: self.plan.repair_steps(&self.graph),
        }
    }

    /// The squares from the robot to the goal, or nothing if there is no way.
    pub fn path(&self) -> Vec<usize> {
        self.plan.result(&self.graph).path
    }

    /// The steps from each square to the goal, as far as the robot knows them.
    pub fn distances(&self) -> Vec<f64> {
        self.plan.distances()
    }

    /// How many squares a new search on the same map would look at.
    #[wasm_bindgen(js_name = newSearch)]
    pub fn new_search(&self) -> usize {
        let mut plan = Replanner::new(self.walls.len(), self.plan.start(), self.goal)
            .with_heuristic(guess(self.width));
        plan.repair(&self.graph);
        plan.looked_at()
    }
}

/// The steps of one repair.
#[wasm_bindgen(js_name = WasmRepairSteps)]
pub struct WasmRepairSteps {
    steps: Vec<RepairStep>,
}

#[wasm_bindgen(js_class = WasmRepairSteps)]
impl WasmRepairSteps {
    /// The square that each step takes out of the queue.
    pub fn nodes(&self) -> Vec<usize> {
        self.steps.iter().map(|step| step.node).collect()
    }

    /// What happens to it: 0 for a shorter distance, 1 for one that was too short, 2 for later.
    pub fn kinds(&self) -> Vec<u8> {
        let number = |kind| match kind {
            RepairKind::Shorter => 0,
            RepairKind::Longer => 1,
            RepairKind::Later => 2,
        };
        self.steps.iter().map(|step| number(step.kind)).collect()
    }

    /// The distance of each square after a step.
    pub fn distances(&self, i: usize) -> Result<Vec<f64>, JsError> {
        Ok(step(&self.steps, i)?.g.clone())
    }

    /// The distance that the neighbors of each square promise.
    pub fn promises(&self, i: usize) -> Result<Vec<f64>, JsError> {
        Ok(step(&self.steps, i)?.rhs.clone())
    }

    /// The squares in the queue after a step, the next one first.
    pub fn waiting(&self, i: usize) -> Result<Vec<usize>, JsError> {
        Ok(step(&self.steps, i)?.waiting.clone())
    }
}
