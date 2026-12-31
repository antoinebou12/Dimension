//! The passes that sort things by cell, with the shader [`GRID`](super::GRID).

use super::plan::{Passes, Plan, Role, Work};

/// Numbers that one team of workers sums up at once.
const BLOCK: usize = 256;

#[derive(Debug, Clone)]
pub(super) struct GridSort {
    things: usize,
    /// How many numbers each level has: the cells, the sums of their blocks, the sums of those, and
    /// so on. The last one has a single number, the sum of all.
    levels: Vec<usize>,
    kernels: [usize; 5],
}

impl GridSort {
    /// Needs the buffer `cells` with the cell of each thing. Adds `starts` and `order`.
    pub fn new(plan: &mut Plan, things: usize, cells: usize) -> Self {
        let mut levels = vec![cells + 2];
        while let Some(&count) = levels.last().filter(|&&count| count > 1) {
            levels.push(count.div_ceil(BLOCK));
        }
        plan.buffer("starts", Role::Storage, levels.iter().sum());
        plan.buffer("order", Role::Storage, things);
        let mut first = 0;
        for &count in &levels[..levels.len() - 1] {
            let above = first + count;
            let part = [first, count, above, 0].map(|x| x as u32);
            plan.filled("part", Role::Uniform, part.to_vec());
            first = above;
        }
        let entries = ["clear", "count", "sum_block", "add_above", "hand_out"];
        Self {
            things,
            levels,
            kernels: plan.kernels(super::GRID, entries),
        }
    }

    pub fn sort(&self, todo: &mut Passes) {
        let [clear, count, sum_block, add_above, hand_out] = self.kernels;
        let top = self.levels.len() - 1;
        todo.run(clear, self.levels.iter().sum());
        todo.run(count, self.things);
        for level in 0..top {
            let blocks = self.levels[level + 1] as u32;
            todo.add(sum_block, Work::Teams(blocks), level);
        }
        for level in (0..top.saturating_sub(1)).rev() {
            todo.run_round(add_above, self.levels[level], level);
        }
        todo.run(hand_out, self.things);
    }
}
