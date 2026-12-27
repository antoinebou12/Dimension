//! Water in 2D as a crowd of particles, with the method “Position Based Fluids”.
//!
//! The particles swim with the flow (the view of Lagrange), so there is no grid that blurs the water
//! and no water can get lost. Each particle measures its density with a kernel. Where it is too
//! high, all particles nearby move apart until the density fits, a few rounds per step. The speed
//! is what is left of the motion. A step costs a fixed time for each pair of neighbors, and the
//! particles are sorted by place, so neighbors in the water are also neighbors in memory.
//!
//! Macklin, Müller, *Position Based Fluids*, 2013.

use super::kernels::{Kernel, Shape};

/// Another particle that is near. Each pair is stored once, with the particle that comes first.
#[derive(Debug, Clone, Copy, Default)]
struct Neighbor {
    index: u32,
    /// How much each one of the two adds to the density of the other. The rest density is 1.
    weight: f32,
    /// How this weight changes when the first particle moves.
    gradient: [f32; 2],
}

/// Particles of water in a box.
///
/// # Examples
///
/// ```
/// use algorithms::simulation::particle_fluid::ParticleFluid;
///
/// // A column of water breaks and flows over the floor of the box.
/// let mut water = ParticleFluid::new([2.0, 1.0], 0.04);
/// water.fill([0.0, 0.0], [0.5, 0.8]);
/// for _ in 0..240 {
///     water.step(1.0 / 60.0);
/// }
/// let highest = water.positions.iter().map(|p| p[1]).fold(0.0, f32::max);
/// assert!(highest < 0.5);
/// ```
#[derive(Debug, Clone)]
pub struct ParticleFluid {
    /// Where the particles are. The box starts at (0, 0). Each step changes the order.
    pub positions: Vec<[f32; 2]>,
    /// How fast they move.
    pub velocities: Vec<[f32; 2]>,
    /// The number that each particle got when it was added.
    pub ids: Vec<u32>,
    /// Density of each particle in the last round, compared to calm water.
    pub densities: Vec<f32>,
    /// How hard each particle pushes, λ in the paper. Negative if it is too dense.
    pub pushes: Vec<f32>,
    /// How far the last round moved each particle.
    pub corrections: Vec<[f32; 2]>,
    /// Acceleration of all particles.
    pub gravity: [f32; 2],
    /// How many small steps one step has.
    pub substeps: usize,
    /// How many rounds of corrections each small step has.
    pub rounds: usize,
    /// Makes the pushes softer, so that particles with few neighbors stay calm. ε in the paper, as a
    /// part of what a particle in calm water has.
    pub relaxation: f32,
    /// Extra push between particles that are very close, against clumps.
    pub spread: f32,
    /// How much particles with too few neighbors pull others in: 0 is not at all, and 1 is as hard
    /// as they would push.
    pub cohesion: f32,
    /// How much of the difference in speed neighbors even out in a small step (XSPH viscosity).
    pub viscosity: f32,
    size: [f32; 2],
    spacing: f32,
    radius: f32,
    // The kernels in the middle of a particle, divided by the density of calm water.
    peak: f32,
    steepest: f32,
    /// Sum of the squared gradients of a particle in calm water.
    calm: f32,
    // The grid, and memory to sort the particles.
    cells: [usize; 2],
    starts: Vec<u32>,
    cell_of: Vec<u32>,
    before: Vec<[f32; 2]>,
    sorted: Vec<[f32; 2]>,
    sorted_ids: Vec<u32>,
    neighbors: Vec<Neighbor>,
    /// Where the neighbors of each particle start, and the end of the last ones.
    first: Vec<u32>,
    /// Sums over the neighbors of each particle: density, gradient in x and y, and squares of the
    /// gradients. The four numbers fit into one register of the processor.
    sums: Vec<[f32; 4]>,
    /// The part of the gradient that comes from the walls.
    walls: Vec<[f32; 2]>,
}

impl ParticleFluid {
    /// An empty box of the given width and height. Calm water has one particle on each square of
    /// `spacing` × `spacing`. The radius of the kernel is 2.5 times the spacing, which gives about 20
    /// neighbors.
    ///
    /// # Panics
    ///
    /// If the spacing or the size is not positive.
    #[must_use]
    pub fn new(size: [f32; 2], spacing: f32) -> Self {
        assert!(spacing > 0.0 && size[0] > 0.0 && size[1] > 0.0, "no room");
        let radius = 2.5 * spacing;
        // Calm water is a square pattern. Its density comes from the kernel itself.
        let density = Kernel::new(Shape::Poly6, f64::from(radius), 2);
        let push = Kernel::new(Shape::Spiky, f64::from(radius), 2);
        let pattern = (-2..=2).flat_map(|x| (-2..=2).map(move |y| [x, y]));
        let distances: Vec<f64> = pattern
            .map(|[x, y]: [i32; 2]| f64::from(spacing) * f64::from(x * x + y * y).sqrt())
            .collect();
        let rest: f64 = distances.iter().map(|r| density.weight(*r)).sum();
        let others = distances.iter().filter(|r| **r > 0.0);
        let calm: f64 = others.map(|r| (push.slope(*r) / rest).powi(2)).sum();
        Self {
            positions: Vec::new(),
            velocities: Vec::new(),
            ids: Vec::new(),
            densities: Vec::new(),
            pushes: Vec::new(),
            corrections: Vec::new(),
            gravity: [0.0, -9.81],
            substeps: 2,
            rounds: 3,
            relaxation: 0.3,
            spread: 0.02,
            cohesion: 0.1,
            viscosity: 0.02,
            size,
            spacing,
            radius,
            peak: (density.weight(0.0) / rest) as f32,
            steepest: (push.slope(0.0) / rest) as f32,
            calm: calm as f32,
            cells: size.map(|s| (s / radius) as usize + 1),
            starts: Vec::new(),
            cell_of: Vec::new(),
            before: Vec::new(),
            sorted: Vec::new(),
            sorted_ids: Vec::new(),
            neighbors: Vec::new(),
            first: vec![0],
            sums: Vec::new(),
            walls: Vec::new(),
        }
    }

    /// The radius of the kernels.
    #[must_use]
    pub fn radius(&self) -> f32 {
        self.radius
    }

    /// Adds calm water in the rectangle from `min` to `max`.
    pub fn fill(&mut self, min: [f32; 2], max: [f32; 2]) {
        let count = [0, 1].map(|k| ((max[k] - min[k]) / self.spacing).round().max(0.0) as usize);
        for row in 0..count[1] {
            for column in 0..count[0] {
                let x = min[0] + (column as f32 + 0.5) * self.spacing;
                self.add([x, min[1] + (row as f32 + 0.5) * self.spacing]);
            }
        }
    }

    /// Adds a particle at rest.
    pub fn add(&mut self, position: [f32; 2]) {
        self.ids.push(self.positions.len() as u32);
        self.positions.push(position);
        self.velocities.push([0.0; 2]);
    }

    /// Moves the water by one step.
    pub fn step(&mut self, time: f32) {
        let step = time / self.substeps.max(1) as f32;
        for _ in 0..self.substeps.max(1) {
            self.move_freely(step);
            self.find_pairs();
            for _ in 0..self.rounds {
                self.correct_density();
            }
            self.update_velocities(step);
        }
    }

    fn move_freely(&mut self, step: f32) {
        // A particle that moves by more than a radius could jump through others.
        let limit = self.radius / step;
        self.before.clone_from(&self.positions);
        for (x, v) in self.positions.iter_mut().zip(&mut self.velocities) {
            for k in 0..2 {
                v[k] = (v[k] + step * self.gravity[k]).clamp(-limit, limit);
                x[k] += step * v[k];
            }
        }
        self.keep_inside();
    }

    fn keep_inside(&mut self) {
        let margin = 0.25 * self.spacing;
        let size = self.size;
        for x in &mut self.positions {
            for k in 0..2 {
                x[k] = x[k].min(size[k] - margin).max(margin);
            }
        }
    }

    /// Sorts the particles into cells as large as the kernel, and lists all pairs that are near.
    ///
    /// The list stays the same for all rounds of a small step, because sorting takes longer than
    /// looking at a few pairs too many.
    pub fn find_pairs(&mut self) {
        let [columns, rows] = self.cells;
        let count = self.positions.len();
        self.before.resize(count, [0.0; 2]);
        self.cell_of.clear();
        self.starts.clear();
        // One empty cell at the end of each row and one empty row on top, so that every cell has
        // neighbors to the right and above.
        let wide = columns + 1;
        self.starts.resize(wide * (rows + 1) + 1, 0);
        let scale = 1.0 / self.radius;
        for x in &self.positions {
            let column = ((x[0] * scale) as usize).min(columns - 1);
            let row = ((x[1] * scale) as usize).min(rows - 1);
            let cell = row * wide + column;
            self.cell_of.push(cell as u32);
            self.starts[cell] += 1;
        }
        let mut end = 0;
        for start in &mut self.starts {
            end += *start;
            *start = end;
        }
        // From here on, `cell_of` holds the new place of each particle.
        for cell in self.cell_of.iter_mut().rev() {
            let start = &mut self.starts[*cell as usize];
            *start -= 1;
            *cell = *start;
        }
        let places = &self.cell_of;
        for values in [&mut self.positions, &mut self.velocities, &mut self.before] {
            reorder(values, &mut self.sorted, places);
        }
        reorder(&mut self.ids, &mut self.sorted_ids, places);

        self.neighbors.clear();
        self.first.clear();
        self.first.push(0);
        let reach = self.radius * self.radius;
        for row in 0..rows {
            for column in 0..columns {
                let cell = row * wide + column;
                let start = |cell: usize| self.starts[cell] as usize;
                for i in start(cell)..start(cell + 1) {
                    let here = self.positions[i];
                    // The cells of a row lie side by side in memory. So all neighbors are in two
                    // pieces: the rest of this cell with the next one, and three cells above.
                    let above = cell + wide;
                    let ranges = [
                        i + 1..start(cell + 2),
                        start(above - usize::from(column > 0))..start(above + 2),
                    ];
                    for j in ranges.into_iter().flatten() {
                        let there = self.positions[j];
                        let d = [here[0] - there[0], here[1] - there[1]];
                        if d[0] * d[0] + d[1] * d[1] < reach {
                            self.neighbors.push(Neighbor {
                                index: j as u32,
                                ..Neighbor::default()
                            });
                        }
                    }
                    self.first.push(self.neighbors.len() as u32);
                }
            }
        }
    }

    /// One round: measures the density of each particle, and moves particles that are too close.
    pub fn correct_density(&mut self) {
        self.measure_density();
        let count = self.positions.len();
        self.corrections.clear();
        self.corrections.resize(count, [0.0; 2]);
        // The extra push grows quickly when two particles are nearer than about 0.2 radii.
        let scale = 1.0 / ((1.0_f32 - 0.2 * 0.2).powi(3) * self.peak);
        let strength = self.spread / self.calm;
        for (i, range) in self.first.windows(2).enumerate() {
            let mut sum = [0.0; 2];
            for near in &self.neighbors[range[0] as usize..range[1] as usize] {
                let j = near.index as usize;
                let close = near.weight * scale;
                let close = close * close;
                let push = self.pushes[i] + self.pushes[j] - strength * close * close;
                let change = near.gradient.map(|g| push * g);
                sum = [sum[0] + change[0], sum[1] + change[1]];
                self.corrections[j][0] -= change[0];
                self.corrections[j][1] -= change[1];
            }
            self.corrections[i][0] += sum[0];
            self.corrections[i][1] += sum[1];
        }
        for (i, x) in self.positions.iter_mut().enumerate() {
            for k in 0..2 {
                // A wall pushes back as hard as the particle does, so the factor is 2. It never pulls.
                self.corrections[i][k] += 2.0 * self.pushes[i].min(0.0) * self.walls[i][k];
                x[k] += self.corrections[i][k];
            }
        }
        self.keep_inside();
    }

    /// Density and push of each particle, from all pairs in reach.
    ///
    /// The rule for each particle is C = density − 1 = 0. The push λ = −C / (Σ |∇C|² + ε) is the size
    /// of a step along the gradients that would bring C to 0.
    pub fn measure_density(&mut self) {
        self.sums.clear();
        self.sums
            .resize(self.positions.len(), [self.peak, 0.0, 0.0, 0.0]);
        let scale = 1.0 / self.radius;
        for (i, range) in self.first.windows(2).enumerate() {
            let here = self.positions[i];
            let mut sum = [0.0; 4];
            for near in &mut self.neighbors[range[0] as usize..range[1] as usize] {
                let j = near.index as usize;
                let there = self.positions[j];
                // The tiny number gives two particles at the same place a direction to move apart.
                let x = (here[0] - there[0]) * scale + 1e-5;
                let y = (here[1] - there[1]) * scale;
                let square = x * x + y * y + 1e-12;
                let distance = square.sqrt();
                // Poly6 for the density and spiky for its gradient, as in the paper.
                let inside = (1.0 - square).max(0.0);
                let left = (1.0 - distance).max(0.0);
                let slope = self.steepest * left * left;
                let along = slope / distance;
                near.weight = self.peak * inside * inside * inside;
                near.gradient = [x * along, y * along];
                let change = [
                    near.weight,
                    near.gradient[0],
                    near.gradient[1],
                    slope * slope,
                ];
                let other = &mut self.sums[j];
                *other = [
                    other[0] + change[0],
                    other[1] - change[1],
                    other[2] - change[2],
                    other[3] + change[3],
                ];
                (0..4).for_each(|k| sum[k] += change[k]);
            }
            (0..4).for_each(|k| self.sums[i][k] += sum[k]);
        }
        self.feel_walls();
        self.densities.clear();
        self.densities.extend(self.sums.iter().map(|sum| sum[0]));
        self.pushes.clear();
        let softer = self.relaxation * self.calm;
        let cohesion = self.cohesion;
        self.pushes
            .extend(self.sums.iter().map(|[density, x, y, squares]| {
                let error = density - 1.0;
                let part = if error < 0.0 { cohesion } else { 1.0 };
                -part * error / (x * x + y * y + squares + softer)
            }));
    }

    /// Lets the walls count as calm water. Otherwise, a particle at a wall would miss half of its
    /// neighbors, and the water would be pressed together there.
    fn feel_walls(&mut self) {
        let scale = 1.0 / self.radius;
        self.walls.clear();
        self.walls.resize(self.positions.len(), [0.0; 2]);
        for (i, x) in self.positions.iter().enumerate() {
            for k in 0..2 {
                for (distance, sign) in [(x[k], 1.0), (self.size[k] - x[k], -1.0)] {
                    if distance < self.radius {
                        let [part, slope] = behind_wall(distance * scale);
                        self.sums[i][0] += part;
                        self.walls[i][k] += sign * slope * scale;
                    }
                }
                self.sums[i][1 + k] += self.walls[i][k];
            }
        }
    }

    fn update_velocities(&mut self, step: f32) {
        let moved = self.positions.iter().zip(&self.before);
        for (v, (x, old)) in self.velocities.iter_mut().zip(moved) {
            *v = [(x[0] - old[0]) / step, (x[1] - old[1]) / step];
        }
        if self.viscosity == 0.0 {
            return;
        }
        // Each particle takes over a little of the speed of its neighbors.
        self.sums.fill([0.0; 4]);
        for (i, range) in self.first.windows(2).enumerate() {
            let here = self.velocities[i];
            let mut sum = [0.0; 2];
            for near in &self.neighbors[range[0] as usize..range[1] as usize] {
                let j = near.index as usize;
                let there = self.velocities[j];
                let x = near.weight * (there[0] - here[0]);
                let y = near.weight * (there[1] - here[1]);
                sum = [sum[0] + x, sum[1] + y];
                self.sums[j][0] -= x;
                self.sums[j][1] -= y;
            }
            self.sums[i][0] += sum[0];
            self.sums[i][1] += sum[1];
        }
        for (v, change) in self.velocities.iter_mut().zip(&self.sums) {
            v[0] += self.viscosity * change[0];
            v[1] += self.viscosity * change[1];
        }
    }

    /// How many pairs of neighbors the last small step had.
    #[must_use]
    pub fn pair_count(&self) -> usize {
        self.neighbors.len()
    }
}

/// Which part of the kernel is behind a wall, and how this changes with the distance (both as parts
/// of the radius). The formula is a polynomial that is close to the integral of poly6.
fn behind_wall(distance: f32) -> [f32; 2] {
    let left = 1.0 - distance;
    let cube = left * left * left;
    let line = 1.0 + 1.67 * distance;
    [
        0.5 * cube * left * line,
        0.5 * cube * (1.67 * left - 4.0 * line),
    ]
}

/// Moves each value to its new place.
fn reorder<T: Copy + Default>(values: &mut Vec<T>, scratch: &mut Vec<T>, places: &[u32]) {
    scratch.resize(values.len(), T::default());
    for (value, place) in values.iter().zip(places) {
        scratch[*place as usize] = *value;
    }
    std::mem::swap(values, scratch);
}
