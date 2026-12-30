//! Looking ahead in a game with turns, and skipping what can not matter (alpha-beta pruning).
//!
//! The tree of moves is small here, so every step of the search can be shown. The first player wants
//! the largest value at the end, and the second one the smallest. During the search, *alpha* is what
//! the first player already has for sure, and *beta* what the second one has. As soon as alpha
//! reaches beta, one of the two would never let the game come here, so the other moves of this
//! position do not matter.
//!
//! Reference: D. Knuth and R. Moore, *An Analysis of Alpha-Beta Pruning*, 1975.

/// What a step of the search did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// Came to a position for the first time.
    Enter,
    /// Read the value at the end of a line of moves.
    Read,
    /// Got the value of a move back, and it is the best one so far.
    Better,
    /// Got the value of a move back, and it changes nothing.
    NoBetter,
    /// Skipped the other moves of this position.
    Cut,
}

/// One step of the search.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Step {
    /// What happened.
    pub event: Event,
    /// The position. 0 is the root, and the moves of `n` lead to `n * branching + 1` and following.
    pub node: usize,
    /// What the first player has for sure, and `i32::MIN` for nothing yet.
    pub alpha: i32,
    /// What the second player has for sure, and `i32::MAX` for nothing yet.
    pub beta: i32,
    /// Best value of the position so far. Without any, it is the worst possible one.
    pub value: i32,
}

/// A game in which each position has the same number of moves, and all lines have the same length.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tree {
    branching: usize,
    depth: u32,
    leaves: Vec<i32>,
}

/// Result of [`Tree::search`].
#[derive(Debug, Clone)]
pub struct Search {
    /// Value of the game if both play as well as possible.
    pub value: i32,
    /// All steps in order.
    pub steps: Vec<Step>,
    /// Number of ends of the tree that were read.
    pub read: usize,
}

impl Tree {
    /// A tree with `branching` moves per position. The values at the ends are from left to right.
    ///
    /// # Errors
    ///
    /// If there are less than two moves, or the number of values is no power of `branching`.
    pub fn new(branching: usize, leaves: Vec<i32>) -> Result<Self, &'static str> {
        if branching < 2 {
            return Err("a position needs at least two moves");
        }
        let depth = leaves.len().checked_ilog(branching).unwrap_or(0);
        if depth == 0 || branching.pow(depth) != leaves.len() {
            return Err("the number of values must be a power of the number of moves");
        }
        Ok(Self {
            branching,
            depth,
            leaves,
        })
    }

    /// Number of moves in each line.
    #[must_use]
    pub fn depth(&self) -> u32 {
        self.depth
    }

    /// The values at the ends.
    #[must_use]
    pub fn leaves(&self) -> &[i32] {
        &self.leaves
    }

    /// Fewest ends that any search has to read to be sure. Alpha-beta gets there if the best move
    /// comes first in every position.
    #[must_use]
    pub fn fewest_reads(&self) -> usize {
        let half = self.depth / 2;
        self.branching.pow(half) + self.branching.pow(self.depth - half) - 1
    }

    /// The same game with the moves of each position sorted, the best one for its player first or
    /// last.
    #[must_use]
    pub fn sorted(&self, best_first: bool) -> Self {
        Self {
            leaves: self.sort(&self.leaves, true, best_first).1,
            ..self.clone()
        }
    }

    /// Value of a part of the tree, and its ends in the new order.
    fn sort(&self, leaves: &[i32], first: bool, best_first: bool) -> (i32, Vec<i32>) {
        if let [value] = leaves {
            return (*value, vec![*value]);
        }
        let mut moves: Vec<_> = leaves
            .chunks(leaves.len() / self.branching)
            .map(|part| self.sort(part, !first, best_first))
            .collect();
        moves.sort_by_key(|(value, _)| *value);
        // The first player likes large values.
        if first == best_first {
            moves.reverse();
        }
        let best = if best_first { 0 } else { moves.len() - 1 };
        let value = moves[best].0;
        (
            value,
            moves.into_iter().flat_map(|(_, part)| part).collect(),
        )
    }

    /// Finds the value of the game. With `skip`, it leaves out moves that can not matter.
    #[must_use]
    pub fn search(&self, skip: bool) -> Search {
        let mut out = Search {
            value: 0,
            steps: Vec::new(),
            read: 0,
        };
        out.value = self.visit(0, true, (i32::MIN, i32::MAX), skip, &mut out);
        out
    }

    fn visit(
        &self,
        node: usize,
        first: bool,
        (mut alpha, mut beta): (i32, i32),
        skip: bool,
        out: &mut Search,
    ) -> i32 {
        let positions = (self.leaves.len() - 1) / (self.branching - 1);
        if let Some(end) = node.checked_sub(positions) {
            let value = self.leaves[end];
            out.read += 1;
            out.record(Event::Read, node, (alpha, beta), value);
            return value;
        }
        let mut best = if first { i32::MIN } else { i32::MAX };
        out.record(Event::Enter, node, (alpha, beta), best);
        for i in 1..=self.branching {
            let next = node * self.branching + i;
            let value = self.visit(next, !first, (alpha, beta), skip, out);
            let better = if first { value > best } else { value < best };
            if better {
                best = value;
                if first {
                    alpha = alpha.max(best);
                } else {
                    beta = beta.min(best);
                }
                out.record(Event::Better, node, (alpha, beta), best);
            } else {
                out.record(Event::NoBetter, node, (alpha, beta), best);
            }
            if skip && alpha >= beta && i < self.branching {
                out.record(Event::Cut, node, (alpha, beta), best);
                break;
            }
        }
        best
    }
}

impl Search {
    fn record(&mut self, event: Event, node: usize, (alpha, beta): (i32, i32), value: i32) {
        self.steps.push(Step {
            event,
            node,
            alpha,
            beta,
            value,
        });
    }
}
