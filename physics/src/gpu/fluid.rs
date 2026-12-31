//! Water on the graphics card: what is in the memory, and what happens in a step.

use super::FLUID;
use super::grid::GridSort;
use super::plan::{Pass, Passes, Plan, Role, Write};

/// Words of a particle: place, crowd, speed, and how the speed changes around it.
const DROP: usize = 20;
/// The walls stand this many cells inside of the grid, so that the reach of a particle has room.
const EDGE: usize = 2;
/// Steps until the particles are sorted again, so that neighbors are also close in the memory.
const SORT_EVERY: usize = 4;

/// Two opposite corners of a block of water, the lower one first.
pub type Block = [[f32; 3]; 2];

/// A tank of water. Its lower corner is at 0, and all lengths are in meters.
#[derive(Debug, Clone, PartialEq)]
pub struct GpuTank {
    /// Inner sides of the tank.
    pub size: [f32; 3],
    /// Water at the start.
    pub blocks: Vec<Block>,
    /// `x`, `z` and radius of a round pillar.
    pub pillar: Option<[f32; 3]>,
    /// Side of a cell of the grid.
    pub cell: f32,
    /// How deep the water gets.
    pub deep: f32,
    /// Share by which the weight of water this deep squeezes the lowest part.
    pub squeeze: f32,
    /// Viscosity in m²/s.
    pub thickness: f32,
    /// In m/s².
    pub gravity: f32,
    /// Seconds of a step, which has several [`substeps`](Self::substeps).
    pub step: f32,
}

/// What happens to the tank in a step.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TankMotion {
    /// Speed that the tank gains, in m/s². The water feels it the other way.
    pub pull: [f32; 3],
    /// Place of the left wall.
    pub wall: f32,
    /// Speed of the left wall.
    pub wall_speed: f32,
}

impl GpuTank {
    /// Particles in a cell of calm water.
    pub const FULL: f32 = 6.0;

    /// A tank on earth, with cells so large that the blocks have about this many particles.
    #[must_use]
    pub fn new(size: [f32; 3], blocks: Vec<Block>, particles: usize) -> Self {
        let volume = |[low, high]: &Block| (0..3).map(|k| high[k] - low[k]).product::<f32>();
        let volume: f32 = blocks.iter().map(volume).sum();
        Self {
            size,
            cell: (volume * Self::FULL / particles.max(1) as f32).cbrt(),
            pillar: None,
            deep: blocks.iter().map(|b| b[1][1]).fold(0.1, f32::max),
            squeeze: 0.05,
            thickness: 0.02,
            gravity: 9.81,
            step: 1.0 / 60.0,
            blocks,
        }
    }

    /// Nodes of the grid along each side.
    #[must_use]
    pub fn nodes(&self) -> [usize; 3] {
        self.size
            .map(|side| (side / self.cell).round() as usize + 2 * EDGE + 1)
    }

    /// Speed of sound in this water. Real water has 1480 m/s, which would need far too many steps.
    #[must_use]
    pub fn sound(&self) -> f32 {
        (self.gravity * self.deep / self.squeeze).sqrt()
    }

    /// Parts of a step, so many that sound never crosses much more than a third of a cell in one.
    #[must_use]
    pub fn substeps(&self) -> u32 {
        (self.sound() * self.step / (0.35 * self.cell)).ceil() as u32
    }

    /// Where a particle is, from its numbers on the card.
    #[must_use]
    pub fn place(&self, drop: [f32; 3]) -> [f32; 3] {
        drop.map(|x| (x - EDGE as f32) * self.cell)
    }

    /// The struct `Tank` of the shader, where lengths are in cells.
    fn uniform(&self, motion: TankMotion) -> Vec<u32> {
        let edge = EDGE as f32;
        let cells = |x: f32| x / self.cell;
        let time = self.step / self.substeps().max(1) as f32;
        let [x, y, z] = motion.pull;
        let mut numbers = [0.0; 20];
        numbers[3..8].copy_from_slice(&[
            edge,
            cells(-x),
            cells(-y - self.gravity),
            cells(-z),
            time,
        ]);
        if let Some([x, z, radius]) = self.pillar {
            numbers[8..11].copy_from_slice(&[cells(x) + edge, cells(z) + edge, cells(radius)]);
        }
        numbers[12..18].copy_from_slice(&[
            cells(motion.wall) + edge,
            cells(motion.wall_speed),
            Self::FULL,
            cells(self.sound()).powi(2),
            cells(cells(self.thickness)),
            // Nothing crosses more than half of a cell in a substep.
            0.45 / time,
        ]);
        let mut words = numbers.map(f32::to_bits).to_vec();
        for (word, nodes) in words.iter_mut().zip(self.nodes()) {
            *word = nodes as u32;
        }
        words
    }

    /// Particles at rest that fill the blocks on a loose grid.
    fn fill(&self, mut random: impl FnMut() -> f32) -> Vec<u32> {
        let apart = self.cell / Self::FULL.cbrt();
        let mut drops = Vec::new();
        for [low, high] in &self.blocks {
            let [nx, ny, nz] =
                [0, 1, 2].map(|k| ((high[k] - low[k]) / apart).round().max(0.0) as usize);
            for i in 0..nx * ny * nz {
                let at = [i % nx, i / nx % ny, i / nx / ny];
                let place = [0, 1, 2]
                    .map(|k| low[k] + (at[k] as f32 + 0.5 + 0.4 * (random() - 0.5)) * apart);
                let inside = |[x, z, radius]: [f32; 3]| (place[0] - x).hypot(place[2] - z) < radius;
                if self.pillar.is_some_and(inside) {
                    continue;
                }
                let mut drop = [0.0; DROP];
                for k in 0..3 {
                    drop[k] = place[k] / self.cell + EDGE as f32;
                }
                drop[3] = Self::FULL;
                drops.extend(drop.map(f32::to_bits));
            }
        }
        drops
    }
}

/// Water of many particles that a graphics card moves.
///
/// ```
/// use physics::gpu::{GpuFluid, GpuTank, TankMotion};
///
/// let block = [[0.0, 0.0, 0.0], [1.0, 2.0, 1.0]];
/// let tank = GpuTank::new([4.0, 3.0, 1.0], vec![block], 10_000);
/// let mut water = GpuFluid::new(tank, || 0.5);
/// // Create everything in `water.plan()` on the card. Then do this for each step:
/// let (tank, passes) = water.step(TankMotion::default());
/// assert!(!passes.is_empty() && tank.words.len() == 20);
/// ```
#[derive(Debug, Clone)]
pub struct GpuFluid {
    tank: GpuTank,
    plan: Plan,
    sort: GridSort,
    count: usize,
    nodes: usize,
    uniform: usize,
    drops: [usize; 2],
    /// `empty`, `scatter`, `move_nodes`, `collect`, `find_cell`, `sort_drops`.
    kernels: [usize; 6],
    steps: usize,
    turn: usize,
}

impl GpuFluid {
    /// Fills the tank. `random` gives numbers from 0 to 1, which keep the particles out of rows.
    #[must_use]
    pub fn new(tank: GpuTank, random: impl FnMut() -> f32) -> Self {
        let drops = tank.fill(random);
        let count = drops.len() / DROP;
        let nodes = tank.nodes().iter().product();
        let mut plan = Plan::default();
        let start = tank.uniform(TankMotion::default());
        let uniform = plan.filled("tank", Role::Uniform, start);
        let now = plan.filled("drops", Role::Storage, drops);
        let next = plan.buffer("drops", Role::Storage, DROP * count);
        plan.also("sorted", &[next, now]);
        plan.buffer("shares", Role::Storage, 4 * nodes);
        plan.buffer("flow", Role::Storage, 4 * nodes);
        plan.buffer("cells", Role::Storage, count);
        let sort = GridSort::new(&mut plan, count, nodes);
        let entries = [
            "empty",
            "scatter",
            "move_nodes",
            "collect",
            "find_cell",
            "sort_drops",
        ];
        Self {
            kernels: plan.kernels(FLUID, entries),
            tank,
            plan,
            sort,
            count,
            nodes,
            uniform,
            drops: [now, next],
            steps: 0,
            turn: 0,
        }
    }

    /// Everything that the card needs before the first step.
    #[must_use]
    pub fn plan(&self) -> &Plan {
        &self.plan
    }

    /// Gives the plan away, which has a copy of everything that the card starts with. Afterwards,
    /// [`plan`](Self::plan) is empty.
    #[must_use]
    pub fn take_plan(&mut self) -> Plan {
        std::mem::take(&mut self.plan)
    }

    /// The tank.
    #[must_use]
    pub fn tank(&self) -> &GpuTank {
        &self.tank
    }

    /// Number of particles.
    #[must_use]
    pub fn count(&self) -> usize {
        self.count
    }

    /// Steps so far.
    #[must_use]
    pub fn steps(&self) -> usize {
        self.steps
    }

    /// Numbers of the two buffers with the particles, the current one first.
    #[must_use]
    pub fn drops(&self) -> [usize; 2] {
        [self.drops[self.turn], self.drops[1 - self.turn]]
    }

    /// What the card has to write and to do in the next step.
    #[must_use]
    pub fn step(&mut self, motion: TankMotion) -> (Write, Vec<Pass>) {
        let [empty, scatter, move_nodes, collect, find_cell, sort_drops] = self.kernels;
        let mut todo = Passes::new(self.turn);
        if self.steps.is_multiple_of(SORT_EVERY) {
            todo.run(find_cell, self.count);
            self.sort.sort(&mut todo);
            todo.run(sort_drops, self.count);
            self.turn = 1 - self.turn;
            todo.turn = self.turn;
        }
        for _ in 0..self.tank.substeps().max(1) {
            todo.run(empty, self.nodes);
            todo.run(scatter, self.count);
            todo.run(move_nodes, self.nodes);
            todo.run(collect, self.count);
        }
        self.steps += 1;
        let tank = Write {
            buffer: self.uniform,
            at: 0,
            words: self.tank.uniform(motion),
        };
        (tank, todo.list)
    }
}
