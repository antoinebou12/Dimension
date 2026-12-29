//! Zero-dependency Directed Acyclic Graph (DAG): Kahn topological sort, cycle detection, and CPM.

use std::collections::VecDeque;

/// One task node inside a [`DagGraph`].
#[derive(Debug, Clone)]
pub struct DagNode {
    /// Task label.
    pub name: &'static str,
    /// Duration (ms or arbitrary units).
    pub duration: f64,
    /// Display layer column hint.
    pub layer: usize,
    /// Display vertical slot hint `[0..1]`.
    pub slot: f64,
}

/// Analyzed schedule metrics for one DAG node.
#[derive(Debug, Clone, Copy)]
pub struct NodeSchedule {
    /// Earliest start time.
    pub es: f64,
    /// Earliest finish time.
    pub ef: f64,
    /// Latest start time without delaying total makespan.
    pub ls: f64,
    /// Latest finish time.
    pub lf: f64,
    /// Float/slack (`ls - es`).
    pub slack: f64,
    /// True if the node sits on the zero-slack critical path.
    pub critical: bool,
}

/// Result of running Kahn topological sort + Critical Path Method on a [`DagGraph`].
#[derive(Debug, Clone)]
pub struct DagAnalysis {
    /// True if a cycle was detected (no valid topological order exists).
    pub has_cycle: bool,
    /// Valid topological ordering (empty when `has_cycle` is true).
    pub order: Vec<usize>,
    /// Nodes participating in a cycle (non-empty when `has_cycle` is true).
    pub cycle_nodes: Vec<usize>,
    /// Total project/frame makespan.
    pub makespan: f64,
    /// Per-node CPM timings.
    pub schedules: Vec<NodeSchedule>,
}

/// Task dependency graph supporting topological sorting, cycle detection, and critical path analysis.
#[derive(Debug, Clone)]
pub struct DagGraph {
    /// Nodes in the graph.
    pub nodes: Vec<DagNode>,
    /// Directed dependency edges `(from, to)`.
    pub edges: Vec<(usize, usize)>,
}

impl DagGraph {
    /// Loads a named preset (`"physics-frame"`, `"build-pipeline"`, or `"diamond-race"`).
    #[must_use]
    pub fn preset(name: &str, inject_cycle: bool) -> Self {
        let (nodes, mut edges) = match name {
            "build-pipeline" => (
                vec![
                    DagNode {
                        name: "Fetch",
                        duration: 2.0,
                        layer: 0,
                        slot: 0.5,
                    },
                    DagNode {
                        name: "Core",
                        duration: 4.0,
                        layer: 1,
                        slot: 0.25,
                    },
                    DagNode {
                        name: "Shaders",
                        duration: 2.5,
                        layer: 1,
                        slot: 0.75,
                    },
                    DagNode {
                        name: "WASM",
                        duration: 5.0,
                        layer: 2,
                        slot: 0.25,
                    },
                    DagNode {
                        name: "Assets",
                        duration: 1.5,
                        layer: 2,
                        slot: 0.75,
                    },
                    DagNode {
                        name: "Bundle",
                        duration: 2.0,
                        layer: 3,
                        slot: 0.5,
                    },
                ],
                vec![(0, 1), (0, 2), (1, 3), (2, 4), (3, 5), (4, 5)],
            ),
            "diamond-race" => (
                vec![
                    DagNode {
                        name: "Input",
                        duration: 1.0,
                        layer: 0,
                        slot: 0.5,
                    },
                    DagNode {
                        name: "Fast",
                        duration: 2.0,
                        layer: 1,
                        slot: 0.2,
                    },
                    DagNode {
                        name: "Slow",
                        duration: 6.0,
                        layer: 1,
                        slot: 0.8,
                    },
                    DagNode {
                        name: "Check",
                        duration: 1.5,
                        layer: 2,
                        slot: 0.2,
                    },
                    DagNode {
                        name: "Merge",
                        duration: 2.0,
                        layer: 3,
                        slot: 0.5,
                    },
                ],
                vec![(0, 1), (0, 2), (1, 3), (3, 4), (2, 4)],
            ),
            _ => (
                vec![
                    DagNode {
                        name: "Forces",
                        duration: 1.2,
                        layer: 0,
                        slot: 0.5,
                    },
                    DagNode {
                        name: "Broad",
                        duration: 1.6,
                        layer: 1,
                        slot: 0.25,
                    },
                    DagNode {
                        name: "Cloth",
                        duration: 3.1,
                        layer: 1,
                        slot: 0.75,
                    },
                    DagNode {
                        name: "Narrow",
                        duration: 2.8,
                        layer: 2,
                        slot: 0.25,
                    },
                    DagNode {
                        name: "Solve",
                        duration: 3.6,
                        layer: 3,
                        slot: 0.5,
                    },
                    DagNode {
                        name: "Render",
                        duration: 1.8,
                        layer: 4,
                        slot: 0.5,
                    },
                ],
                vec![(0, 1), (0, 2), (1, 3), (3, 4), (2, 4), (4, 5)],
            ),
        };
        if inject_cycle {
            edges.push((nodes.len() - 1, 1));
        }
        Self { nodes, edges }
    }

    /// Runs Kahn's algorithm and computes Critical Path Method timings.
    #[must_use]
    pub fn analyze(&self) -> DagAnalysis {
        let n = self.nodes.len();
        let mut adj = vec![Vec::<usize>::new(); n];
        let mut pred = vec![Vec::<usize>::new(); n];
        let mut indeg = vec![0usize; n];
        for &(u, v) in &self.edges {
            if u < n && v < n {
                adj[u].push(v);
                pred[v].push(u);
                indeg[v] += 1;
            }
        }

        let mut q = VecDeque::new();
        for (i, &d) in indeg.iter().enumerate() {
            if d == 0 {
                q.push_back(i);
            }
        }
        let mut order = Vec::with_capacity(n);
        while let Some(u) = q.pop_front() {
            order.push(u);
            for &v in &adj[u] {
                indeg[v] -= 1;
                if indeg[v] == 0 {
                    q.push_back(v);
                }
            }
        }

        if order.len() < n {
            let cycle_nodes: Vec<usize> = indeg
                .iter()
                .enumerate()
                .filter_map(|(i, &d)| if d > 0 { Some(i) } else { None })
                .collect();
            return DagAnalysis {
                has_cycle: true,
                order: Vec::new(),
                cycle_nodes,
                makespan: 0.0,
                schedules: vec![
                    NodeSchedule {
                        es: 0.0,
                        ef: 0.0,
                        ls: 0.0,
                        lf: 0.0,
                        slack: 0.0,
                        critical: false,
                    };
                    n
                ],
            };
        }

        let mut es = vec![0.0_f64; n];
        let mut ef = vec![0.0_f64; n];
        for &u in &order {
            let start = pred[u].iter().map(|&p| ef[p]).fold(0.0_f64, f64::max);
            es[u] = start;
            ef[u] = start + self.nodes[u].duration;
        }
        let makespan = ef.iter().copied().fold(0.0_f64, f64::max);

        let mut lf = vec![makespan; n];
        let mut ls = vec![0.0_f64; n];
        for &u in order.iter().rev() {
            let finish = if adj[u].is_empty() {
                makespan
            } else {
                adj[u].iter().map(|&v| ls[v]).fold(makespan, f64::min)
            };
            lf[u] = finish;
            ls[u] = finish - self.nodes[u].duration;
        }

        let schedules = (0..n)
            .map(|i| {
                let slack = (ls[i] - es[i]).max(0.0);
                NodeSchedule {
                    es: es[i],
                    ef: ef[i],
                    ls: ls[i],
                    lf: lf[i],
                    slack,
                    critical: slack < 1e-6,
                }
            })
            .collect();

        DagAnalysis {
            has_cycle: false,
            order,
            cycle_nodes: Vec::new(),
            makespan,
            schedules,
        }
    }
}
