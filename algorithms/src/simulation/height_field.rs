//! Water as a field of heights, with balls that float in it.
//!
//! The water is cut into upright columns, and only the height of each column is stored. A column
//! that is higher than its neighbors flows down into them, which makes waves. A ball pushes the
//! water of its columns up, and the water lifts the ball with the weight of what the ball pushes
//! away. A step costs a few operations for each column, so even large basins are fast. The price: a
//! column has one height, so a wave can not break and water can not splash.

use std::f32::consts::{PI, SQRT_2};

/// Mass of one cubic meter of water.
const WATER: f32 = 1000.0;

/// A ball that floats, sinks or is held in the water.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ball {
    /// The middle of the ball. The y axis points up, and the floor of the basin is at 0.
    pub position: [f32; 3],
    /// How fast the ball moves.
    pub velocity: [f32; 3],
    /// Distance from the middle to the surface.
    pub radius: f32,
    /// Mass compared to the same volume of water. Below 1, the ball floats.
    pub density: f32,
    /// A ball in the hand moves with its velocity and does not feel any force.
    pub held: bool,
}

impl Ball {
    /// The mass in kilograms.
    #[must_use]
    pub fn mass(&self) -> f32 {
        4.0 / 3.0 * PI * self.radius.powi(3) * self.density * WATER
    }
}

/// How deep the lowest point of a floating ball is below the surface of calm water.
///
/// Archimedes: the ball sinks in until the water that it pushes away is as heavy as the ball. The
/// volume below the surface is a cap of a sphere, which leads to an equation of degree three.
///
/// # Examples
///
/// ```
/// use algorithms::simulation::height_field::floating_depth;
///
/// // A ball that is half as dense as water floats with its middle at the surface.
/// assert!((floating_depth(0.1, 0.5) - 0.1).abs() < 1e-6);
/// // A ball that is heavier than water goes under completely.
/// assert_eq!(floating_depth(0.1, 3.0), 0.2);
/// ```
#[must_use]
pub fn floating_depth(radius: f32, density: f32) -> f32 {
    let third = (2.0 * PI - (1.0 - 2.0 * density.clamp(0.0, 1.0)).acos()) / 3.0;
    radius * (1.0 + 2.0 * third.cos())
}

/// A basin with straight walls that is filled with water.
///
/// # Examples
///
/// ```
/// use algorithms::simulation::height_field::{Ball, Basin, floating_depth};
///
/// let mut basin = Basin::new(40, 40, 0.05, 1.0);
/// basin.balls.push(Ball {
///     position: [1.0, 1.1, 1.0],
///     velocity: [0.0; 3],
///     radius: 0.2,
///     density: 0.4,
///     held: false,
/// });
/// for _ in 0..900 {
///     basin.step(1.0 / 60.0);
/// }
/// let expected = floating_depth(0.2, 0.4);
/// assert!((basin.sunk_depth(0) - expected).abs() < 0.01);
/// ```
#[derive(Debug, Clone)]
pub struct Basin {
    columns: usize,
    rows: usize,
    spacing: f32,
    depth: f32,
    /// Height of the surface above the floor. Column number `row * columns + column` stands at x =
    /// (`column` + ½) × spacing and z = (`row` + ½) × spacing.
    pub heights: Vec<f32>,
    /// How fast each height grows.
    pub speeds: Vec<f32>,
    /// The balls in the basin.
    pub balls: Vec<Ball>,
    /// Acceleration downwards.
    pub gravity: f32,
    /// The part of its speed that a wave loses in a second.
    pub damping: f32,
    /// How quickly water slows a ball down: the part of its speed that it loses in a second while it
    /// floats.
    pub drag: f32,
    /// Friction between neighbors in m²/s. It takes away short waves much faster than long ones, so
    /// that the surface does not stay rough.
    pub viscosity: f32,
    /// Height of the solid bed below each column (0 for a flat basin floor).
    pub floor: Vec<f32>,
    // Whether any column has a nonzero bed height.
    varied_floor: bool,
    // The speeds before the friction.
    old_speeds: Vec<f32>,
    // How much of each column the balls fill, now and one small step ago.
    covered: Vec<f32>,
    covered_before: Vec<f32>,
}

/// The columns below a ball, with the half length of the line through the ball in each one.
fn below(
    ball: &Ball,
    [columns, rows]: [usize; 2],
    spacing: f32,
) -> impl Iterator<Item = (usize, f32)> {
    let Ball {
        position, radius, ..
    } = *ball;
    let range = move |middle: f32, count: usize| {
        let first = ((middle - radius) / spacing).max(0.0) as usize;
        first..(((middle + radius) / spacing + 1.0).max(0.0) as usize).min(count)
    };
    range(position[2], rows).flat_map(move |row| {
        range(position[0], columns).filter_map(move |column| {
            let dx = (column as f32 + 0.5) * spacing - position[0];
            let dz = (row as f32 + 0.5) * spacing - position[2];
            let square = radius * radius - dx * dx - dz * dz;
            (square > 0.0).then(|| (row * columns + column, square.sqrt()))
        })
    })
}

/// How much of a column is filled by the ball and below the surface.
fn inside(ball: &Ball, half: f32, surface: f32) -> f32 {
    let bottom = (ball.position[1] - half).max(0.0);
    ((ball.position[1] + half).min(surface) - bottom).max(0.0)
}

impl Basin {
    /// Calm water of the given depth in `columns` × `rows` columns. All lengths are in meters.
    ///
    /// # Panics
    ///
    /// If there are no columns.
    #[must_use]
    pub fn new(columns: usize, rows: usize, spacing: f32, depth: f32) -> Self {
        assert!(columns > 0 && rows > 0, "a basin needs columns");
        let count = columns * rows;
        Self {
            columns,
            rows,
            spacing,
            depth,
            heights: vec![depth; count],
            speeds: vec![0.0; count],
            balls: Vec::new(),
            gravity: 9.81,
            damping: 0.4,
            drag: 2.0,
            viscosity: 1e-3,
            floor: vec![0.0; count],
            varied_floor: false,
            old_speeds: vec![0.0; count],
            covered: vec![0.0; count],
            covered_before: vec![0.0; count],
        }
    }

    /// The speed of the waves, √(gravity × depth), which holds for waves much longer than the depth.
    #[must_use]
    pub fn wave_speed(&self) -> f32 {
        (self.gravity * self.depth).sqrt()
    }

    /// The longest time step for which the waves stay calm. In a longer one, a wave would get
    /// further than one column, and the heights would explode.
    #[must_use]
    pub fn step_limit(&self) -> f32 {
        self.spacing / (SQRT_2 * self.wave_speed())
    }

    /// Moves the water and the balls. Takes as many small steps as the waves need.
    pub fn step(&mut self, time: f32) {
        let steps = (time / (0.9 * self.step_limit())).ceil().max(1.0);
        for _ in 0..steps as usize {
            self.small_step(time / steps);
        }
    }

    fn small_step(&mut self, step: f32) {
        self.push_water();
        self.move_waves(step);
        self.move_balls(step);
    }

    /// Lifts the water of each column by the part that the balls fill now and did not fill before.
    ///
    /// So the water that a ball pushes away stays in the basin, as a hill that flows apart. A ball
    /// fills a column up to the average level and not up to the hill that it made itself.
    /// Otherwise, a higher hill would push away more water, and that would make it even higher.
    fn push_water(&mut self) {
        let level = self.level();
        std::mem::swap(&mut self.covered, &mut self.covered_before);
        self.covered.fill(0.0);
        for ball in &self.balls {
            for (i, half) in below(ball, [self.columns, self.rows], self.spacing) {
                self.covered[i] += inside(ball, half, level);
            }
        }
        let change = self.covered.iter().zip(&self.covered_before);
        for (height, (now, before)) in self.heights.iter_mut().zip(change) {
            *height += now - before;
        }
    }

    /// Sets the basin floor shape (`"flat"`, `"beach"`, or `"shoal"`) while keeping the water
    /// surface calm at `self.depth` above the base level.
    pub fn set_floor_profile(&mut self, kind: &str) {
        let (cols, rows) = (self.columns, self.rows);
        for row in 0..rows {
            let v = (row as f32 + 0.5) / rows as f32;
            for col in 0..cols {
                let u = (col as f32 + 0.5) / cols as f32;
                let h = match kind {
                    "beach" => ((u - 0.35) / 0.65).clamp(0.0, 1.0) * (self.depth * 0.78),
                    "shoal" => {
                        let dx = (u - 0.58) / 0.22;
                        let dz = (v - 0.5) / 0.28;
                        let d2 = dx * dx + dz * dz;
                        if d2 < 1.0 {
                            (1.0 - d2) * (1.0 - d2) * (self.depth * 0.72)
                        } else {
                            0.0
                        }
                    }
                    _ => 0.0,
                };
                let i = row * cols + col;
                self.floor[i] = h;
                self.heights[i] = self.depth.max(h + 0.04);
                self.speeds[i] = 0.0;
            }
        }
        self.varied_floor = kind == "beach" || kind == "shoal";
        self.covered.fill(0.0);
        self.covered_before.fill(0.0);
    }

    /// Launches a smooth plane wave from the `-x` wall without changing total water volume.
    pub fn make_wave(&mut self, amplitude: f32) {
        let cols = self.columns;
        let width = (cols / 6).max(3) as f32;
        let mut added = 0.0_f64;
        for col in 0..cols {
            let s = (1.0 - col as f32 / width).max(0.0);
            let bump = amplitude * s * s;
            for row in 0..self.rows {
                self.heights[row * cols + col] += bump;
                added += f64::from(bump);
            }
        }
        let mean = (added / self.heights.len() as f64) as f32;
        for h in &mut self.heights {
            *h -= mean;
        }
    }

    /// Lets each column fall towards the average of its four neighbors.
    fn move_waves(&mut self, step: f32) {
        if self.varied_floor {
            add_variable_flow(
                &self.heights,
                &self.floor,
                &mut self.speeds,
                [self.columns, self.rows],
                self.gravity,
                self.spacing,
                step,
            );
        } else {
            let pull = (self.wave_speed() / self.spacing).powi(2) * step;
            add_flow(
                &self.heights,
                &mut self.speeds,
                [self.columns, self.rows],
                pull,
            );
        }
        // More than 1/8 would turn the shortest waves around instead of calming them.
        let share = (self.viscosity * step / (self.spacing * self.spacing)).min(0.125);
        self.old_speeds.copy_from_slice(&self.speeds);
        add_flow(
            &self.old_speeds,
            &mut self.speeds,
            [self.columns, self.rows],
            share,
        );
        let keep = (1.0 - self.damping * step).max(0.0);
        for (height, speed) in self.heights.iter_mut().zip(&mut self.speeds) {
            *speed *= keep;
            *height += step * *speed;
        }
    }

    fn move_balls(&mut self, step: f32) {
        let size = [self.columns, self.rows];
        let area = self.spacing * self.spacing;
        for ball in &mut self.balls {
            if !ball.held {
                // Add up the weight of the water that the ball pushes away. On a slope, the lift
                // also points downhill, so waves carry the ball along.
                let (mut volume, mut lift) = (0.0, [0.0; 3]);
                for (i, half) in below(ball, size, self.spacing) {
                    let part = inside(ball, half, self.heights[i]) * area;
                    volume += part;
                    let slope = slope(&self.heights, size, i);
                    lift[0] -= part * slope[0] / self.spacing;
                    lift[1] += part;
                    lift[2] -= part * slope[1] / self.spacing;
                }
                let mass = ball.mass();
                // The more water a ball has to push aside, the more it is slowed down.
                let keep = 1.0 / (1.0 + self.drag * step * volume * WATER / mass);
                ball.velocity[1] -= step * self.gravity;
                for (v, lift) in ball.velocity.iter_mut().zip(lift) {
                    *v = keep * (*v + step * self.gravity * WATER * lift / mass);
                }
            }
            for (x, v) in ball.position.iter_mut().zip(ball.velocity) {
                *x += step * v;
            }
        }
        self.keep_balls_apart();
        let walls = [self.columns, self.rows].map(|count| count as f32 * self.spacing);
        for ball in &mut self.balls {
            let bx = ((ball.position[0] / self.spacing) as usize).min(self.columns - 1);
            let bz = ((ball.position[2] / self.spacing) as usize).min(self.rows - 1);
            let bed = self.floor[bz * self.columns + bx];
            let lo_y = bed + ball.radius;
            if ball.position[1] < lo_y {
                ball.position[1] = lo_y;
                ball.velocity[1] *= -0.3;
            }
            for (k, wall) in [(0, walls[0]), (2, walls[1])] {
                let inside = ball.position[k].min(wall - ball.radius).max(ball.radius);
                if inside != ball.position[k] {
                    ball.position[k] = inside;
                    ball.velocity[k] *= -0.3;
                }
            }
        }
    }

    /// Balls that overlap share the way apart and their speed towards each other by mass.
    fn keep_balls_apart(&mut self) {
        for i in 1..self.balls.len() {
            let (first, rest) = self.balls.split_at_mut(i);
            let b = &mut rest[0];
            for a in first {
                let d = [0, 1, 2].map(|k| b.position[k] - a.position[k]);
                let distance = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                let overlap = a.radius + b.radius - distance;
                if overlap <= 0.0 || distance == 0.0 {
                    continue;
                }
                let weight = |ball: &Ball| if ball.held { 0.0 } else { 1.0 / ball.mass() };
                let (wa, wb) = (weight(a), weight(b));
                let normal = d.map(|x| x / distance);
                let closing: f32 = (0..3)
                    .map(|k| (a.velocity[k] - b.velocity[k]) * normal[k])
                    .sum();
                for k in 0..3 {
                    let share = normal[k] / (wa + wb).max(1e-12);
                    a.position[k] -= overlap * wa * share;
                    b.position[k] += overlap * wb * share;
                    a.velocity[k] -= closing.max(0.0) * wa * share;
                    b.velocity[k] += closing.max(0.0) * wb * share;
                }
            }
        }
    }

    /// The volume of the water in cubic meters. It is what the columns hold, without the balls.
    #[must_use]
    pub fn volume(&self) -> f32 {
        let mut sum = 0.0_f64;
        for ((&h, &f), &c) in self.heights.iter().zip(&self.floor).zip(&self.covered) {
            sum += f64::from(h) - f64::from(f) - f64::from(c);
        }
        sum as f32 * self.spacing * self.spacing
    }

    /// Average height of the surface above the floor. It rises when a ball falls into the water.
    #[must_use]
    pub fn level(&self) -> f32 {
        let sum: f64 = self.heights.iter().map(|h| f64::from(*h)).sum();
        (sum / self.heights.len() as f64) as f32
    }

    /// How deep the lowest point of a ball is below the average height of the water.
    #[must_use]
    pub fn sunk_depth(&self, ball: usize) -> f32 {
        let ball = &self.balls[ball];
        let deep = self.level() - (ball.position[1] - ball.radius);
        deep.clamp(0.0, 2.0 * ball.radius)
    }

    /// Number of columns along x and along z.
    #[must_use]
    pub fn size(&self) -> [usize; 2] {
        [self.columns, self.rows]
    }
}

/// Adds `scale` × (sum of the four neighbors − 4 × own value) to `out`. The sum over all columns does
/// not change, because what one column loses, its neighbors get. Nothing flows through the walls.
fn add_flow(values: &[f32], out: &mut [f32], [columns, rows]: [usize; 2], scale: f32) {
    for (row, out) in out.chunks_exact_mut(columns).enumerate() {
        // A wall acts like a neighbor with the same height.
        let line = |row: usize| &values[row * columns..][..columns];
        let (here, above, below) = (
            line(row),
            line(row.saturating_sub(1)),
            line((row + 1).min(rows - 1)),
        );
        let last = columns - 1;
        out[0] += scale * (here[1.min(last)] - here[0]);
        out[last] += scale * (here[last.saturating_sub(1)] - here[last]);
        for i in 0..columns {
            out[i] += scale * (above[i] + below[i] - 2.0 * here[i]);
        }
        for (out, three) in out[1..].iter_mut().zip(here.windows(3)) {
            *out += scale * (three[0] + three[2] - 2.0 * three[1]);
        }
    }
}

/// Flux-conserving wave acceleration with spatially varying bed height `floor`.
///
/// Each interior edge uses the average water depth `d` on its two sides so waves slow down over
/// shallow shoals and beaches while preserving exact total water volume.
fn add_variable_flow(
    heights: &[f32],
    floor: &[f32],
    out: &mut [f32],
    [columns, rows]: [usize; 2],
    gravity: f32,
    spacing: f32,
    step: f32,
) {
    let base = gravity * step / (spacing * spacing);
    for row in 0..rows {
        let row_off = row * columns;
        for col in 0..columns {
            let i = row_off + col;
            if col + 1 < columns {
                let j = i + 1;
                let d_edge = (0.5 * ((heights[i] - floor[i]) + (heights[j] - floor[j]))).max(0.02);
                let flux = base * d_edge * (heights[j] - heights[i]);
                out[i] += flux;
                out[j] -= flux;
            }
            if row + 1 < rows {
                let j = i + columns;
                let d_edge = (0.5 * ((heights[i] - floor[i]) + (heights[j] - floor[j]))).max(0.02);
                let flux = base * d_edge * (heights[j] - heights[i]);
                out[i] += flux;
                out[j] -= flux;
            }
        }
    }
}

/// How much the surface rises from one column to the next, along x and along z.
fn slope(heights: &[f32], [columns, rows]: [usize; 2], i: usize) -> [f32; 2] {
    let (row, column) = (i / columns, i % columns);
    let half = |more: usize, less: usize| 0.5 * (heights[more] - heights[less]);
    [
        half(
            i + usize::from(column + 1 < columns),
            i - usize::from(column > 0),
        ),
        half(
            if row + 1 < rows { i + columns } else { i },
            i.saturating_sub(if row > 0 { columns } else { 0 }),
        ),
    ]
}
