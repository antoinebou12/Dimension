//! Smoke and water on a fixed grid, with the method “Stable Fluids”.
//!
//! The grid stands still and watches the fluid pass (the view of Euler). Each step adds the forces,
//! lets the velocity travel with the flow, and then removes every source and sink with a pressure,
//! because a fluid can not be squeezed. The travel looks back along the flow and mixes old values, so
//! no number can grow, and the simulation stays stable with any time step. The pressure takes most
//! of the time: a fixed number of rounds over all cells.
//!
//! Stam, *Stable Fluids*, 1999. Harlow and Welch, *Numerical Calculation of Time-Dependent Viscous
//! Incompressible Flow of Fluid with Free Surface*, 1965 (the staggered grid).

use std::ops::Range;

/// A round obstacle that can move.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Disk {
    /// The middle, in meters from the lower left corner.
    pub center: [f32; 2],
    /// Distance from the middle to the surface.
    pub radius: f32,
    /// How fast the obstacle moves.
    pub velocity: [f32; 2],
}

/// A fluid on `columns` × `rows` square cells. The cells at the border are walls.
///
/// The grid is staggered: a cell stores its speed to the right on its left edge and its speed up on
/// its lower edge, and everything else in its middle. So the flow through all four edges is known
/// exactly. Cell number `row * columns + column` counts from the lower left corner.
///
/// # Examples
///
/// ```
/// use algorithms::simulation::stable_fluids::Fluid;
///
/// let mut fluid = Fluid::tank(32, 32, 0.05);
/// fluid.push([0.8, 0.8], 0.3, [2.0, 0.0]);
/// fluid.step(1.0 / 60.0, 200);
/// // The fluid goes to the right in the middle, and comes back above and below.
/// assert!(fluid.velocity([0.8, 0.8])[0] > 0.3);
/// assert!(fluid.velocity([0.8, 1.3])[0] < 0.0);
/// assert!(fluid.largest_divergence() < 0.1);
/// ```
#[derive(Debug, Clone)]
pub struct Fluid {
    columns: usize,
    rows: usize,
    cell: f32,
    /// Speed to the right on the left edge of each cell.
    pub right: Vec<f32>,
    /// Speed up on the lower edge of each cell.
    pub up: Vec<f32>,
    /// How much dye is in each cell.
    pub dye: Vec<f32>,
    /// Pressure of each cell times time step / (density × size of a cell). It has the unit of a
    /// speed: the difference between two cells is the change of the speed on their common edge.
    pub pressure: Vec<f32>,
    /// Acceleration of the whole fluid.
    pub force: [f32; 2],
    /// Makes small whirls stronger, because the grid makes them too weak. 0 is off.
    pub swirl: f32,
    /// How far each round goes beyond the average of the neighbors: from 1 to just below 2.
    pub over_relaxation: f32,
    /// 1 for a cell with fluid and 0 for a cell that is solid.
    open: Vec<f32>,
    /// The same without the obstacle.
    room: Vec<f32>,
    obstacle: Option<Disk>,
    solver: PressureSolver,
    // Memory for the new values of a step.
    scratch: Vec<f32>,
    scratch_up: Vec<f32>,
}

impl Fluid {
    /// A closed tank with walls on all sides.
    ///
    /// # Panics
    ///
    /// If there are less than 3 columns or rows, which leaves no room between the walls.
    #[must_use]
    pub fn tank(columns: usize, rows: usize, cell: f32) -> Self {
        assert!(columns >= 3 && rows >= 3, "no room between the walls");
        let count = columns * rows;
        let inner = |i: usize| {
            let (row, column) = (i / columns, i % columns);
            row > 0 && row + 1 < rows && column > 0 && column + 1 < columns
        };
        let room: Vec<_> = (0..count).map(|i| f32::from(u8::from(inner(i)))).collect();
        let mut fluid = Self {
            columns,
            rows,
            cell,
            right: vec![0.0; count],
            up: vec![0.0; count],
            dye: vec![0.0; count],
            pressure: vec![0.0; count],
            force: [0.0; 2],
            swirl: 0.0,
            over_relaxation: 1.85,
            open: room.clone(),
            room,
            obstacle: None,
            solver: PressureSolver::new(columns, rows),
            scratch: vec![0.0; count],
            scratch_up: vec![0.0; count],
        };
        fluid.solver.set_open(&fluid.open);
        fluid
    }

    /// A wind tunnel: the fluid comes in at the left with a fixed speed and leaves at the right.
    ///
    /// # Panics
    ///
    /// If there are less than 3 columns or rows.
    #[must_use]
    pub fn tunnel(columns: usize, rows: usize, cell: f32, speed: f32) -> Self {
        let mut fluid = Self::tank(columns, rows, cell);
        for row in 1..rows - 1 {
            // The last column is open but not solved. Its pressure stays 0, like the air outside.
            fluid.room[row * columns + columns - 1] = 1.0;
            fluid.right[row * columns..][..columns].fill(speed);
        }
        fluid.open.clone_from(&fluid.room);
        fluid.solver.set_open(&fluid.open);
        fluid
    }

    /// Open air above a floor: the air comes and goes at the left, at the right and at the top.
    ///
    /// # Panics
    ///
    /// If there are less than 3 columns or rows.
    #[must_use]
    pub fn open_air(columns: usize, rows: usize, cell: f32) -> Self {
        let mut fluid = Self::tank(columns, rows, cell);
        // These cells are open but not solved. Their pressure stays 0, like the air outside.
        for row in 1..rows {
            fluid.room[row * columns] = 1.0;
            fluid.room[row * columns + columns - 1] = 1.0;
        }
        fluid.room[(rows - 1) * columns..].fill(1.0);
        fluid.open.clone_from(&fluid.room);
        fluid.solver.set_open(&fluid.open);
        fluid
    }

    /// Number of columns and rows.
    #[must_use]
    pub fn size(&self) -> [usize; 2] {
        [self.columns, self.rows]
    }

    /// Says which cells inside the border are solid from now on, for obstacles of any shape.
    pub fn set_solid(&mut self, solid: impl Fn(usize) -> bool) {
        let columns = self.columns;
        for row in 1..self.rows - 1 {
            for i in row * columns + 1..(row + 1) * columns - 1 {
                let free = !solid(i);
                self.room[i] = f32::from(u8::from(free));
                if !free {
                    (self.dye[i], self.pressure[i]) = (0.0, 0.0);
                    (self.right[i], self.right[i + 1]) = (0.0, 0.0);
                    (self.up[i], self.up[i + columns]) = (0.0, 0.0);
                }
            }
        }
        self.open.clone_from(&self.room);
        self.solver.set_open(&self.open);
        let disk = self.obstacle.take();
        self.set_obstacle(disk);
    }

    /// Puts an obstacle into the fluid, moves it, or takes it out.
    pub fn set_obstacle(&mut self, obstacle: Option<Disk>) {
        if self.obstacle == obstacle {
            return;
        }
        self.obstacle = obstacle;
        self.open.clone_from(&self.room);
        if let Some(disk) = obstacle {
            for i in self.cells_near(disk.center, disk.radius) {
                if self.distance_to(i, disk.center) < disk.radius {
                    (self.open[i], self.dye[i], self.pressure[i]) = (0.0, 0.0, 0.0);
                    // The obstacle takes the fluid at its edges along.
                    let [x, y] = disk.velocity;
                    (self.right[i], self.right[i + 1]) = (x, x);
                    (self.up[i], self.up[i + self.columns]) = (y, y);
                }
            }
        }
        self.solver.set_open(&self.open);
    }

    /// Whether a cell has fluid in it.
    #[must_use]
    pub fn is_open(&self, cell: usize) -> bool {
        self.open[cell] > 0.0
    }

    /// Numbers of the cells inside the walls in a square around a place.
    fn cells_near(&self, center: [f32; 2], radius: f32) -> impl Iterator<Item = usize> + use<> {
        let range = |middle: f32, count: usize| -> Range<usize> {
            let first = ((middle - radius) / self.cell).max(1.0) as usize;
            let end = ((middle + radius) / self.cell + 1.0).max(1.0) as usize;
            first..end.min(count - 1)
        };
        let columns = self.columns;
        let (across, along) = (range(center[0], columns), range(center[1], self.rows));
        along.flat_map(move |row| across.clone().map(move |column| row * columns + column))
    }

    fn distance_to(&self, i: usize, place: [f32; 2]) -> f32 {
        let middle = [i % self.columns, i / self.columns].map(|k| (k as f32 + 0.5) * self.cell);
        (middle[0] - place[0]).hypot(middle[1] - place[1])
    }

    /// Whether fluid can pass the left edge and the lower edge of a cell.
    fn edges_open(&self, i: usize) -> [bool; 2] {
        let open = |j: usize| self.open[i] * self.open[j] > 0.0;
        [open(i - 1), open(i - self.columns)]
    }

    /// Gives the fluid around a place a velocity, fully in the middle and less towards the radius.
    pub fn push(&mut self, center: [f32; 2], radius: f32, velocity: [f32; 2]) {
        for i in self.cells_near(center, radius) {
            let near = (1.0 - self.distance_to(i, center) / radius).max(0.0);
            let [left, below] = self.edges_open(i);
            if left {
                self.right[i] += near * (velocity[0] - self.right[i]);
            }
            if below {
                self.up[i] += near * (velocity[1] - self.up[i]);
            }
        }
    }

    /// Moves the fluid by one time step. `iterations` is the number of rounds for the pressure.
    pub fn step(&mut self, time: f32, iterations: usize) {
        self.add_forces(time);
        self.move_velocity(time);
        self.project(iterations);
        self.move_dye(time);
    }

    /// Transports circulation along segments between adjacent cell centers.
    ///
    /// Trace each end back with a midpoint step. The old velocity dotted with this
    /// stretched segment gives the new component along the original segment.
    /// Follow with [`Self::project`]. Keep travel below about one cell per step.
    /// This is the single-step pullback from *Covector Fluids* (2022).
    pub fn move_covector(&mut self, time: f32) {
        let n = self.columns;
        let h = self.cell;
        let mut x = std::mem::take(&mut self.scratch);
        let mut y = std::mem::take(&mut self.scratch_up);
        // Store displacement in cell units so a stationary edge stays exact.
        for i in 0..x.len() {
            let [u, v] = self.speed_in(i);
            let p = [(i % n) as f32 + 0.5, (i / n) as f32 + 0.5];
            let [a, b] = self.velocity([h * p[0] - 0.5 * time * u, h * p[1] - 0.5 * time * v]);
            x[i] = -time * a / h;
            y[i] = -time * b / h;
        }
        // Keep the original field available for interpolation until both components are done.
        let mut right = self.right.clone();
        let mut up = self.up.clone();
        for row in 1..self.rows {
            for col in 1..n {
                let i = row * n + col;
                let component = |j: usize, dx: f32, dy: f32| {
                    let mid = [
                        col as f32 + 0.5 * (1.0 - dx + x[i] + x[j]),
                        row as f32 + 0.5 * (1.0 - dy + y[i] + y[j]),
                    ];
                    let [u, v] = self.velocity(mid.map(|a| a * h));
                    u * (dx + (x[i] - x[j])) + v * (dy + (y[i] - y[j]))
                };
                let [left, below] = self.edges_open(i);
                if left && row + 1 < self.rows {
                    right[i] = component(i - 1, 1.0, 0.0);
                }
                if below && col + 1 < n {
                    up[i] = component(i - n, 0.0, 1.0);
                }
            }
        }
        self.right = right;
        self.up = up;
        self.scratch = x;
        self.scratch_up = y;
    }

    /// First part of a step: gravity, wind and extra swirl change the velocity.
    pub fn add_forces(&mut self, time: f32) {
        if self.force != [0.0; 2] {
            for i in self.columns..self.right.len() {
                if i % self.columns == 0 {
                    continue;
                }
                let [left, below] = self.edges_open(i);
                self.right[i] += f32::from(u8::from(left)) * time * self.force[0];
                self.up[i] += f32::from(u8::from(below)) * time * self.force[1];
            }
        }
        if self.swirl > 0.0 {
            self.add_swirl(time);
        }
    }

    /// Lets light fluid rise, such as hot air. `acceleration` tells how fast each cell gets faster
    /// upwards.
    pub fn lift(&mut self, time: f32, acceleration: impl Fn(usize) -> f32) {
        let columns = self.columns;
        for row in 2..self.rows {
            for i in row * columns + 1..(row + 1) * columns - 1 {
                if self.open[i] * self.open[i - columns] > 0.0 {
                    self.up[i] += 0.5 * time * (acceleration(i) + acceleration(i - columns));
                }
            }
        }
    }

    /// Vorticity confinement (Fedkiw, Stam, Jensen, 2001): pushes the fluid around the middle of
    /// each whirl, in the direction in which it already turns.
    fn add_swirl(&mut self, time: f32) {
        let columns = self.columns;
        self.scratch.fill(0.0);
        for row in 1..self.rows - 1 {
            for i in row * columns + 1..(row + 1) * columns - 1 {
                // Twice the speed at which the fluid around the corner of the cell turns.
                let turn = self.up[i] - self.up[i - 1] - self.right[i] + self.right[i - columns];
                self.scratch[i] = turn / self.cell;
            }
        }
        for row in 2..self.rows - 2 {
            for i in row * columns + 2..(row + 1) * columns - 2 {
                if self.edges_open(i) != [true; 2] {
                    continue;
                }
                let turn = &self.scratch;
                // Uphill towards the middle of the whirl.
                let x = turn[i + 1].abs() - turn[i - 1].abs();
                let y = turn[i + columns].abs() - turn[i - columns].abs();
                let push = time * self.swirl * turn[i] * self.cell / (x.hypot(y) + 1e-6);
                self.right[i] += push * y;
                self.up[i] -= push * x;
            }
        }
    }

    /// Second part: every velocity travels with the flow (advection).
    ///
    /// The method asks where the fluid at an edge was one time step ago, and takes the velocity from
    /// there.
    pub fn move_velocity(&mut self, time: f32) {
        let columns = self.columns;
        let scale = time / self.cell;
        let grid = [columns, self.rows];
        let mut moved = std::mem::take(&mut self.scratch);

        let (right, up) = (&self.right, &self.up);
        moved.copy_from_slice(right);
        for row in 1..self.rows - 1 {
            for column in 1..columns {
                let i = row * columns + column;
                if self.open[i] * self.open[i - 1] > 0.0 {
                    let x = column as f32 - scale * right[i];
                    // The speed up at the left edge is the average of four edges nearby.
                    let rise = up[i] + up[i - 1] + up[i + columns] + up[i + columns - 1];
                    let y = row as f32 - scale * 0.25 * rise;
                    moved[i] = sample(right, grid, x, y);
                }
            }
        }
        std::mem::swap(&mut self.right, &mut moved);
        // The old speed to the right is in `moved` now, and `right` is the new one.
        let old = moved;
        let mut moved = std::mem::take(&mut self.scratch_up);
        moved.copy_from_slice(up);
        for row in 1..self.rows {
            for column in 1..columns - 1 {
                let i = row * columns + column;
                if self.open[i] * self.open[i - columns] > 0.0 {
                    let y = row as f32 - scale * up[i];
                    let along = old[i] + old[i + 1] + old[i - columns] + old[i - columns + 1];
                    let x = column as f32 - scale * 0.25 * along;
                    moved[i] = sample(up, grid, x, y);
                }
            }
        }
        std::mem::swap(&mut self.up, &mut moved);
        self.scratch_up = moved;
        self.scratch = old;
    }

    /// Third part: finds the pressure that stops all fluid from piling up, and lets it push
    /// (projection).
    ///
    /// The pressure of the last step is a good first guess, because the flow changes slowly. After
    /// a sudden change it can be worse than no guess at all, and then it is made smaller first.
    pub fn project(&mut self, iterations: usize) {
        let columns = self.columns;
        self.scratch.fill(0.0);
        for row in 1..self.rows - 1 {
            for i in row * columns + 1..(row + 1) * columns - 1 {
                self.scratch[i] = self.outflow(i);
            }
        }
        self.check_guess();
        self.solver.solve(
            &mut self.pressure,
            &self.scratch,
            iterations,
            self.over_relaxation,
        );
        for row in 1..self.rows {
            for i in row * columns + 1..(row + 1) * columns {
                let here = self.pressure[i];
                let left = self.open[i] * self.open[i - 1];
                let below = self.open[i] * self.open[i - columns];
                self.right[i] -= left * (here - self.pressure[i - 1]);
                self.up[i] -= below * (here - self.pressure[i - columns]);
            }
        }
    }

    /// Makes sure that the old pressure is not worse than starting from 0. If it is, it is scaled to
    /// the best size. `scratch` holds how much flows out of each cell.
    ///
    /// The rounds of the solver walk down a hill: they lower half of the sum of the pressure
    /// differences squared, plus the sum of pressure times outflow. At pressure 0 this is 0. Below
    /// 0, the push can only take energy out of the flow, so no sudden change makes it explode, not
    /// even with a single round.
    fn check_guess(&mut self) {
        let columns = self.columns;
        let (mut work, mut size) = (0.0, 0.0);
        for row in 1..self.rows {
            // One sum for each row keeps the rounding errors small.
            let (mut row_work, mut row_size) = (0.0, 0.0);
            for i in row * columns + 1..(row + 1) * columns {
                let here = self.pressure[i];
                let left = self.open[i] * self.open[i - 1] * (here - self.pressure[i - 1]);
                let open = self.open[i] * self.open[i - columns];
                let below = open * (here - self.pressure[i - columns]);
                row_work -= here * self.scratch[i];
                row_size += left * left + below * below;
            }
            work += row_work;
            size += row_size;
        }
        if size > 2.0 * work {
            let scale = (work / size).max(0.0);
            self.pressure.iter_mut().for_each(|p| *p *= scale);
        }
    }

    /// Last part: the dye travels with the flow, like the velocity.
    pub fn move_dye(&mut self, time: f32) {
        let mut dye = std::mem::take(&mut self.dye);
        self.carry(&mut dye, time);
        self.dye = dye;
    }

    /// Anything else that the fluid takes along, such as heat, with one value for each cell.
    pub fn carry(&mut self, values: &mut Vec<f32>, time: f32) {
        let scale = time / self.cell;
        let grid = [self.columns, self.rows];
        self.scratch.copy_from_slice(values);
        for row in 1..self.rows - 1 {
            for column in 1..self.columns {
                let i = row * self.columns + column;
                if self.open[i] > 0.0 {
                    let [x, y] = self.speed_in(i);
                    let (x, y) = (column as f32 - scale * x, row as f32 - scale * y);
                    self.scratch[i] = sample(values, grid, x, y);
                }
            }
        }
        std::mem::swap(values, &mut self.scratch);
    }

    /// The velocity in the middle of a cell: the average of opposite edges.
    #[must_use]
    pub fn speed_in(&self, i: usize) -> [f32; 2] {
        let next = if i % self.columns + 1 < self.columns {
            self.right[i + 1]
        } else {
            self.right[i]
        };
        let above = self.up.get(i + self.columns).unwrap_or(&self.up[i]);
        [0.5 * (self.right[i] + next), 0.5 * (self.up[i] + above)]
    }

    /// How much more fluid leaves a cell than enters it, as a speed. In a real fluid, this is 0.
    #[must_use]
    pub fn outflow(&self, i: usize) -> f32 {
        self.right[i + 1] - self.right[i] + self.up[i + self.columns] - self.up[i]
    }

    /// The largest divergence of all cells with fluid: outflow divided by the size of a cell.
    #[must_use]
    pub fn largest_divergence(&self) -> f32 {
        let inner = (1..self.rows - 1).flat_map(|row| {
            let start = row * self.columns;
            start + 1..start + self.columns - 1
        });
        let open = inner.filter(|&i| self.open[i] > 0.0);
        open.map(|i| self.outflow(i).abs()).fold(0.0, f32::max) / self.cell
    }

    /// The velocity at any place, in meters from the lower left corner.
    #[must_use]
    pub fn velocity(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        let grid = [self.columns, self.rows];
        let (x, y) = (x / self.cell, y / self.cell);
        [
            sample(&self.right, grid, x, y - 0.5),
            sample(&self.up, grid, x - 0.5, y),
        ]
    }

    /// Follows the flow from a place, as it is now. Each point is `time` seconds after the one before
    /// it. The line ends after `points` points, or where it leaves the grid.
    #[must_use]
    pub fn streamline(&self, start: [f32; 2], points: usize, time: f32) -> Vec<[f32; 2]> {
        let size = [self.columns, self.rows].map(|cells| cells as f32 * self.cell);
        let mut place = start;
        let mut line = Vec::new();
        for _ in 0..points {
            line.push(place);
            let [vx, vy] = self.velocity(place);
            // Half a step first, and then a full step with the velocity there (midpoint method).
            let half = [place[0] + 0.5 * time * vx, place[1] + 0.5 * time * vy];
            let [vx, vy] = self.velocity(half);
            place = [place[0] + time * vx, place[1] + time * vy];
            if !(0..2).all(|k| (0.0..size[k]).contains(&place[k])) {
                break;
            }
        }
        line
    }
}

/// The value between four grid points, each weighted by how near it is. Outside of the grid, the
/// nearest value at the border counts.
#[inline]
fn sample(values: &[f32], [columns, rows]: [usize; 2], x: f32, y: f32) -> f32 {
    let x = x.clamp(0.0, (columns - 1) as f32);
    let y = y.clamp(0.0, (rows - 1) as f32);
    let (column, row) = ((x as usize).min(columns - 2), (y as usize).min(rows - 2));
    let (s, t) = (x - column as f32, y - row as f32);
    let four = &values[row * columns + column..][..columns + 2];
    let below = four[0] + s * (four[1] - four[0]);
    let above = four[columns] + s * (four[columns + 1] - four[columns]);
    below + t * (above - below)
}

/// Finds the pressure of all cells with successive over-relaxation.
///
/// Each round sets every cell to the value that makes its own outflow 0, and goes a little beyond
/// it, because the neighbors are going to change in the same direction. The cells are colored like
/// a chessboard. A black cell only looks at white ones, so all black cells can change at the same
/// time. The two colors are stored apart, and then the processor computes four cells or more with
/// each instruction.
#[derive(Debug, Clone)]
struct PressureSolver {
    columns: usize,
    rows: usize,
    /// How many cells of one color to store for each row.
    half: usize,
    colors: [Color; 2],
}

/// The cells of one color. The cell in a column is at half of the number of the column.
#[derive(Debug, Clone)]
struct Color {
    pressure: Vec<f32>,
    outflow: Vec<f32>,
    /// One divided by the number of open neighbors, and 0 for a cell without fluid.
    share: Vec<f32>,
}

impl PressureSolver {
    fn new(columns: usize, rows: usize) -> Self {
        let half = columns / 2 + 1;
        let color = Color {
            pressure: vec![0.0; half * rows],
            outflow: vec![0.0; half * rows],
            share: vec![0.0; half * rows],
        };
        Self {
            columns,
            rows,
            half,
            colors: [color.clone(), color],
        }
    }

    /// Calls `visit` for each cell inside the walls, with its color and its place there.
    fn for_each_cell(&mut self, mut visit: impl FnMut(&mut Color, usize, usize)) {
        for row in 1..self.rows - 1 {
            for column in 1..self.columns - 1 {
                let color = &mut self.colors[(row + column) % 2];
                visit(
                    color,
                    row * self.half + column / 2,
                    row * self.columns + column,
                );
            }
        }
    }

    fn set_open(&mut self, open: &[f32]) {
        let columns = self.columns;
        self.for_each_cell(|color, place, i| {
            let around = open[i - 1] + open[i + 1] + open[i - columns] + open[i + columns];
            color.share[place] = if open[i] * around > 0.0 {
                1.0 / around
            } else {
                0.0
            };
        });
    }

    /// Improves the pressure in place. `outflow` is what leaves each cell before the push.
    fn solve(&mut self, pressure: &mut [f32], outflow: &[f32], rounds: usize, beyond: f32) {
        self.for_each_cell(|color, place, i| {
            color.pressure[place] = pressure[i];
            color.outflow[place] = outflow[i];
        });
        for _ in 0..rounds {
            for color in 0..2 {
                for row in 1..self.rows - 1 {
                    self.relax_row(color, row, beyond);
                }
            }
        }
        self.for_each_cell(|color, place, i| pressure[i] = color.pressure[place]);
    }

    fn relax_row(&mut self, color: usize, row: usize, beyond: f32) {
        let half = self.half;
        let [even, odd] = &mut self.colors;
        let (own, others) = if color == 0 { (even, odd) } else { (odd, even) };
        // In every second row, the cells of this color start one column further to the right.
        let start = 1 - (row + color) % 2;
        let count = half - 1;
        let line = |row: usize| &others.pressure[row * half..][..half];
        let beside = line(row);
        let (above, below) = (&line(row + 1)[start..], &line(row - 1)[start..]);
        let place = row * half + start;
        let pressure = &mut own.pressure[place..][..count];
        let (outflow, share) = (&own.outflow[place..][..count], &own.share[place..][..count]);
        for k in 0..count {
            let around = beside[k] + beside[k + 1] + above[k] + below[k];
            pressure[k] += beyond * ((around - outflow[k]) * share[k] - pressure[k]);
        }
    }
}
