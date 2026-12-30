//! What a traversal knows after each node, for pictures that explain it.

/// One step of [`bfs_steps`](super::bfs_steps) or [`dfs_steps`](super::dfs_steps).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TraversalStep {
    /// The node that was taken out of the list and visited.
    pub node: usize,
    /// The node from which it was found. `None` for the source.
    pub parent: Option<usize>,
    /// The list after its neighbors were added, with the newest entries at the end. BFS takes the next
    /// node from the front, DFS from the end.
    pub waiting: Vec<usize>,
}

/// Keeps the steps, and who added each entry last.
pub(super) struct Recorder {
    pub steps: Vec<TraversalStep>,
    parents: Vec<Option<usize>>,
}

impl Recorder {
    pub fn new(nodes: usize) -> Self {
        Self {
            steps: Vec::new(),
            parents: vec![None; nodes],
        }
    }

    /// `node` was visited and added all entries after the first `old` ones.
    pub fn record(&mut self, node: usize, old: usize, list: impl Iterator<Item = usize>) {
        let waiting: Vec<usize> = list.collect();
        for &v in &waiting[old..] {
            self.parents[v] = Some(node);
        }
        self.steps.push(TraversalStep {
            node,
            parent: self.parents[node],
            waiting,
        });
    }
}
