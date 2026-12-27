//! Splashing water in 2D that is both particles and a grid (FLIP).
//!
//! Particles are good at moving, because they carry their speed along without blurring it. A grid
//! is good at pressure, because each cell knows its neighbors. This method uses both: in each step,
//! the particles move, write their speeds onto a grid, the grid makes the flow free of divergence,
//! and the particles read the result. If they read the new speed itself (PIC), the water gets
//! thick. If they read only the change of the speed (FLIP), it stays lively. A step costs a few
//! operations for each particle and for each round over the cells with water.
//!
//! After Zhu and Bridson, "Animating sand as a fluid" (2005).

/// Water in a box with walls that are one cell thick.
///
/// The cell in `column` and `row` has the number `row * columns + column`. Row 0 is the floor.
///
/// # Examples
///
/// ```
/// use algorithms::simulation::flip::FlipWater;
///
/// // A column of water at the left side of a box falls over and spreads.
/// let mut water = FlipWater::new(40, 20, 0.05);
/// water.fill([0.05, 0.05], [0.55, 0.75]);
/// for _ in 0..120 {
///     water.step(1.0 / 120.0, 30);
/// }
/// assert!(water.positions.iter().any(|p| p[0] > 1.5));
/// ```
#[derive(Debug, Clone)]
pub struct FlipWater {
    columns: usize,
    rows: usize,
    cell: f32,
    /// Where the particles are. Their order changes from step to step.
    pub positions: Vec<[f32; 2]>,
    /// How fast the particles move.
    pub velocities: Vec<[f32; 2]>,
    /// The speed to the right through the left edge of each cell.
    pub right: Vec<f32>,
    /// The speed up through the lower edge of each cell.
    pub up: Vec<f32>,
    /// The pressure of each cell, in units of a speed. It is 0 in air.
    pub pressure: Vec<f32>,
    /// Pulls at all particles.
    pub gravity: [f32; 2],
    /// Which part of the speed comes from the change on the grid: 0 is PIC and 1 is FLIP.
    pub flip: f32,
    /// How far each round goes beyond the average of the neighbors: from 1 to just below 2.
    pub over_relaxation: f32,
    /// How strongly a crowded cell pushes particles out. Without it, the water slowly sinks into itself.
    pub firmness: f32,
    /// How often particles that are too close are moved apart in each step.
    pub rounds_apart: usize,
    // The speeds before the pressure, and how much the particles wrote onto each edge.
    old_right: Vec<f32>,
    old_up: Vec<f32>,
    share_right: Vec<f32>,
    share_up: Vec<f32>,
    /// How full each cell is, compared to four particles.
    crowd: Vec<f32>,
    /// The cells with water, each with the number of neighbors that are not a wall.
    water: Vec<(u32, f32)>,
    /// What flows out of each of these cells.
    outflow: Vec<f32>,
    // For sorting the particles by cell.
    starts: Vec<u32>,
    places: Vec<u32>,
    sorted: Vec<[f32; 2]>,
}

/// The lower left of the four points around a place, and the share of each of them. Lengths are in
/// cells. The other points are one to the right, one above, and one above to the right.
fn corners(x: f32, y: f32, columns: usize) -> (usize, [f32; 4]) {
    let (column, row) = (x as usize, y as usize);
    let (s, t) = (x - column as f32, y - row as f32);
    let shares = [(1.0 - s) * (1.0 - t), s * (1.0 - t), (1.0 - s) * t, s * t];
    (row * columns + column, shares)
}

/// Adds a value to four points of a grid.
fn write(values: &mut [f32], columns: usize, (i, shares): (usize, [f32; 4]), value: f32) {
    let points = &mut values[i..i + columns + 2];
    points[0] += shares[0] * value;
    points[1] += shares[1] * value;
    points[columns] += shares[2] * value;
    points[columns + 1] += shares[3] * value;
}

/// The mix of the values at four points of a grid.
fn read(values: &[f32], columns: usize, (i, shares): (usize, [f32; 4])) -> f32 {
    let points = &values[i..i + columns + 2];
    shares[0] * points[0]
        + shares[1] * points[1]
        + shares[2] * points[columns]
        + shares[3] * points[columns + 1]
}

/// Puts each value at its new place. `spare` is the memory for it.
fn reorder(values: &mut Vec<[f32; 2]>, spare: &mut Vec<[f32; 2]>, places: &[u32]) {
    spare.resize(values.len(), [0.0; 2]);
    for (value, place) in values.iter().zip(places) {
        spare[*place as usize] = *value;
    }
    std::mem::swap(values, spare);
}

impl FlipWater {
    /// An empty box.
    ///
    /// # Panics
    ///
    /// If there is no room between the walls, or if the size of a cell is not positive.
    #[must_use]
    pub fn new(columns: usize, rows: usize, cell: f32) -> Self {
        assert!(columns > 2 && rows > 2, "the walls need two cells");
        assert!(cell > 0.0, "a cell needs a size");
        let empty = vec![0.0; columns * rows];
        Self {
            columns,
            rows,
            cell,
            positions: Vec::new(),
            velocities: Vec::new(),
            right: empty.clone(),
            up: empty.clone(),
            pressure: empty.clone(),
            gravity: [0.0, -9.81],
            flip: 0.95,
            over_relaxation: 1.8,
            firmness: 0.1,
            rounds_apart: 2,
            old_right: empty.clone(),
            old_up: empty.clone(),
            share_right: empty.clone(),
            share_up: empty.clone(),
            crowd: empty,
            water: Vec::new(),
            outflow: Vec::new(),
            starts: Vec::new(),
            places: Vec::new(),
            sorted: Vec::new(),
        }
    }

    /// Fills a rectangle with particles at rest, four for each cell.
    pub fn fill(&mut self, min: [f32; 2], max: [f32; 2]) {
        let spacing = 0.5 * self.cell;
        let count = [0, 1].map(|k| ((max[k] - min[k]) / spacing).round().max(0.0) as usize);
        for row in 0..count[1] {
            for column in 0..count[0] {
                let middle = [column, row].map(|i| (i as f32 + 0.5) * spacing);
                self.positions
                    .push([min[0] + middle[0], min[1] + middle[1]]);
                self.velocities.push([0.0; 2]);
            }
        }
    }

    /// Moves the water. The pressure gets better with more `rounds`.
    ///
    /// No particle should cross more than about two cells in one step.
    pub fn step(&mut self, time: f32, rounds: usize) {
        self.move_particles(time);
        self.sort_particles();
        for _ in 0..self.rounds_apart {
            self.keep_apart();
        }
        self.write_grid();
        self.solve_pressure(time, rounds);
        self.read_grid();
    }

    /// Lets the particles fall and fly, but not through the walls.
    pub fn move_particles(&mut self, time: f32) {
        for (x, v) in self.positions.iter_mut().zip(&mut self.velocities) {
            for k in 0..2 {
                v[k] += time * self.gravity[k];
                x[k] += time * v[k];
            }
        }
        self.keep_inside();
    }

    fn keep_inside(&mut self) {
        // A particle is half a cell wide, so its middle stays a quarter of a cell away.
        let low = 1.25 * self.cell;
        let high = [self.columns, self.rows].map(|n| (n as f32 - 1.25) * self.cell);
        for (x, v) in self.positions.iter_mut().zip(&mut self.velocities) {
            for k in 0..2 {
                let inside = x[k].min(high[k]).max(low);
                if inside != x[k] {
                    x[k] = inside;
                    v[k] = 0.0;
                }
            }
        }
    }

    /// Sorts the particles by cell, so that neighbors lie side by side in memory (counting sort).
    fn sort_particles(&mut self) {
        let (scale, columns) = (1.0 / self.cell, self.columns);
        self.starts.clear();
        self.starts.resize(columns * self.rows + 1, 0);
        self.places.clear();
        for x in &self.positions {
            let cell = (x[1] * scale) as usize * columns + (x[0] * scale) as usize;
            self.places.push(cell as u32);
            self.starts[cell] += 1;
        }
        let mut end = 0;
        for start in &mut self.starts {
            end += *start;
            *start = end;
        }
        // From here on, `places` holds the new place of each particle instead of its cell.
        for place in self.places.iter_mut().rev() {
            let start = &mut self.starts[*place as usize];
            *start -= 1;
            *place = *start;
        }
        reorder(&mut self.positions, &mut self.sorted, &self.places);
        reorder(&mut self.velocities, &mut self.sorted, &self.places);
    }

    /// Moves two particles apart if they are closer than they were at the start. The grid can not
    /// see this, because it only knows sums over many particles.
    fn keep_apart(&mut self) {
        let wanted = 0.5 * self.cell;
        let columns = self.columns;
        for row in 1..self.rows - 1 {
            for column in 1..columns - 1 {
                let cell = row * columns + column;
                let start = |cell: usize| self.starts[cell] as usize;
                for i in start(cell)..start(cell + 1) {
                    // This cell with the next one, and the three cells above.
                    let above = cell + columns;
                    let ranges = [i + 1..start(cell + 2), start(above - 1)..start(above + 2)];
                    for j in ranges.into_iter().flatten() {
                        let (a, b) = (self.positions[i], self.positions[j]);
                        let d = [b[0] - a[0], b[1] - a[1]];
                        let square = d[0] * d[0] + d[1] * d[1];
                        if square >= wanted * wanted || square == 0.0 {
                            continue;
                        }
                        let distance = square.sqrt();
                        let half = 0.5 * (wanted - distance) / distance;
                        self.positions[i] = [a[0] - half * d[0], a[1] - half * d[1]];
                        self.positions[j] = [b[0] + half * d[0], b[1] + half * d[1]];
                    }
                }
            }
        }
        self.keep_inside();
    }

    /// Gives each edge the average speed of the particles nearby, and finds the cells with water.
    pub fn write_grid(&mut self) {
        let (scale, columns) = (1.0 / self.cell, self.columns);
        for values in [
            &mut self.right,
            &mut self.up,
            &mut self.share_right,
            &mut self.share_up,
            &mut self.crowd,
            &mut self.outflow,
        ] {
            values.clear();
            values.resize(columns * self.rows, 0.0);
        }
        for (p, v) in self.positions.iter().zip(&self.velocities) {
            let [x, y] = p.map(|x| x * scale);
            // Each kind of value has its own points: on the left edges, on the lower edges, and in
            // the middle of the cells.
            let left_edges = corners(x, y - 0.5, columns);
            write(&mut self.right, columns, left_edges, v[0]);
            write(&mut self.share_right, columns, left_edges, 1.0);
            let lower_edges = corners(x - 0.5, y, columns);
            write(&mut self.up, columns, lower_edges, v[1]);
            write(&mut self.share_up, columns, lower_edges, 1.0);
            write(
                &mut self.crowd,
                columns,
                corners(x - 0.5, y - 0.5, columns),
                0.25,
            );
            // For now, this marks the cells with water.
            self.outflow[y as usize * columns + x as usize] = 1.0;
        }
        for (speeds, shares) in [
            (&mut self.right, &self.share_right),
            (&mut self.up, &self.share_up),
        ] {
            for (speed, share) in speeds.iter_mut().zip(shares) {
                *speed /= share.max(1e-9);
            }
        }
        self.water.clear();
        for row in 1..self.rows - 1 {
            for column in 1..columns - 1 {
                let i = row * columns + column;
                if self.outflow[i] > 0.0 {
                    let walls = [
                        column == 1,
                        column + 2 == columns,
                        row == 1,
                        row + 2 == self.rows,
                    ];
                    let open = 4 - walls.into_iter().filter(|wall| *wall).count();
                    self.water.push((i as u32, open as f32));
                } else {
                    self.pressure[i] = 0.0;
                }
            }
        }
        self.mirror_speeds();
        self.mirror_crowd();
        self.old_right.copy_from_slice(&self.right);
        self.old_up.copy_from_slice(&self.up);
    }

    /// Along a wall, the water slides as if the wall was not there.
    fn mirror_speeds(&mut self) {
        let (columns, rows) = (self.columns, self.rows);
        self.right.copy_within(columns..2 * columns, 0);
        let last = (rows - 1) * columns;
        self.right.copy_within(last - columns..last, last);
        for line in self.up.chunks_exact_mut(columns) {
            line[0] = line[1];
            line[columns - 1] = line[columns - 2];
        }
    }

    /// What the particles wrote into a wall belongs to the cell in front of it.
    fn mirror_crowd(&mut self) {
        let (columns, rows) = (self.columns, self.rows);
        for i in 0..columns {
            self.crowd[columns + i] += self.crowd[i];
            self.crowd[(rows - 2) * columns + i] += self.crowd[(rows - 1) * columns + i];
        }
        for line in self.crowd.chunks_exact_mut(columns) {
            line[1] += line[0];
            line[columns - 2] += line[columns - 1];
        }
    }

    /// Finds the pressure that lets as much water into each cell as out of it, and changes the
    /// speeds by it.
    pub fn solve_pressure(&mut self, time: f32, rounds: usize) {
        self.stop_at_walls();
        let columns = self.columns;
        // Crowded cells are allowed to lose some water.
        let push = self.firmness * self.cell / time.max(1e-9);
        self.outflow.clear();
        for &(i, _) in &self.water {
            let i = i as usize;
            let out = self.right[i + 1] - self.right[i] + self.up[i + columns] - self.up[i];
            self.outflow
                .push(out - push * (self.crowd[i] - 1.0).max(0.0));
        }
        self.check_guess();
        let p = &mut self.pressure;
        for _ in 0..rounds {
            for (&(i, open), outflow) in self.water.iter().zip(&self.outflow) {
                let i = i as usize;
                // Walls and air have the pressure 0. Only walls do not count as neighbors.
                let sum = p[i - columns] + p[i - 1] + p[i + 1] + p[i + columns];
                p[i] += self.over_relaxation * ((sum - outflow) / open - p[i]);
            }
        }
        for i in columns..self.right.len() {
            self.right[i] -= p[i] - p[i - 1];
            self.up[i] -= p[i] - p[i - columns];
        }
        self.stop_at_walls();
        self.mirror_speeds();
    }

    /// The rounds start with the pressure of the last step. After a splash, this can be worse than
    /// starting from 0, and the water would boil. In this case it is scaled to the best size, as in
    /// [`stable_fluids`](super::stable_fluids).
    fn check_guess(&mut self) {
        let (p, columns) = (&mut self.pressure, self.columns);
        let (mut work, mut size) = (0.0, 0.0);
        for (&(i, open), outflow) in self.water.iter().zip(&self.outflow) {
            let i = i as usize;
            let sum = p[i - columns] + p[i - 1] + p[i + 1] + p[i + columns];
            work -= p[i] * outflow;
            size += p[i] * (open * p[i] - sum);
        }
        if size > 2.0 * work {
            let scale = (work / size).max(0.0);
            p.iter_mut().for_each(|p| *p *= scale);
        }
    }

    /// Nothing flows through a wall.
    fn stop_at_walls(&mut self) {
        let (columns, rows) = (self.columns, self.rows);
        for line in self.right.chunks_exact_mut(columns) {
            (line[0], line[1], line[columns - 1]) = (0.0, 0.0, 0.0);
        }
        self.up[..2 * columns].fill(0.0);
        self.up[(rows - 1) * columns..].fill(0.0);
    }

    /// Gives the particles their new speeds: a mix of the speed on the grid, and of their own speed
    /// with the change on the grid.
    pub fn read_grid(&mut self) {
        let (scale, columns) = (1.0 / self.cell, self.columns);
        for (p, v) in self.positions.iter().zip(&mut self.velocities) {
            let [x, y] = p.map(|x| x * scale);
            let left_edges = corners(x, y - 0.5, columns);
            let lower_edges = corners(x - 0.5, y, columns);
            let new = [
                read(&self.right, columns, left_edges),
                read(&self.up, columns, lower_edges),
            ];
            let old = [
                read(&self.old_right, columns, left_edges),
                read(&self.old_up, columns, lower_edges),
            ];
            for k in 0..2 {
                v[k] = new[k] + self.flip * (v[k] - old[k]);
            }
        }
    }

    /// The largest difference between what flows into a cell with water and out of it, for each
    /// second and compared to the size of the cell.
    #[must_use]
    pub fn largest_divergence(&self) -> f32 {
        let out =
            |i: usize| self.right[i + 1] - self.right[i] + self.up[i + self.columns] - self.up[i];
        let cells = self.water.iter().map(|(i, _)| out(*i as usize).abs());
        cells.fold(0.0, f32::max) / self.cell
    }

    /// The number of cells with water.
    #[must_use]
    pub fn wet_cells(&self) -> usize {
        self.water.len()
    }

    /// Energy for each kilogram of water: from the motion, and from the height above the floor.
    #[must_use]
    pub fn energy(&self) -> [f32; 2] {
        let count = self.positions.len().max(1) as f32;
        let motion = self
            .velocities
            .iter()
            .map(|v| 0.5 * (v[0] * v[0] + v[1] * v[1]));
        let height = self.positions.iter().map(|p| p[1] - self.cell);
        [
            motion.sum::<f32>() / count,
            -self.gravity[1] * height.sum::<f32>() / count,
        ]
    }

    /// The number of columns and rows, with the walls.
    #[must_use]
    pub fn size(&self) -> [usize; 2] {
        [self.columns, self.rows]
    }
}
