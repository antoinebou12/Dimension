//! A soft block that sticks to a plate, stretches when it is pulled, and peels off from its edge.
//!
//! The block is a lattice of points with springs between neighbors. Each point of its underside
//! hangs on a thread of glue that starts where the point touched the plate. The thread follows the
//! law of [`NormalAdhesion`]: it pulls harder and harder up to its strongest point, then it gets
//! weaker, and at last it breaks.
//!
//! All threads together could hold a lot. But a soft block stretches, its sides move in, and the
//! threads at the edge have to carry more than those in the middle. They break first and leave
//! their load to their neighbors. This is why a soft block comes off with less force than a stiff
//! one with the same glue.
//!
//! A point inside of the block stands for a whole cell around it, a point on a side for half of one,
//! and a corner for less. Mass, springs and glue all count with this share. Otherwise the edge would
//! have too much glue, and the block would let go in the middle.
//!
//! The springs are solved with extended position-based dynamics: each spring moves its two points,
//! once in every small time step. No stiffness makes this explode. One step costs O(springs).
//!
//! Sources:
//! - M. Macklin et al., "Small Steps in Physics Simulation", 2019, for the springs.
//! - Fang et al., "Augmented Incremental Potential Contact for Sticky Interactions", 2023, for the
//!   law of the glue.

use super::adhesion::{AdhesionError, NormalAdhesion};

const GRAVITY: f64 = 9.81;
/// Small steps in one call of [`StickyBlock::step`].
const SUBSTEPS: usize = 20;
/// The gripper moves at most this fast, in m/s, wherever it is told to go.
const GRIP_SPEED: f64 = 0.4;
/// Share of the speed that is lost per second. The rest of the wobbling ends by itself.
const DRAG: f64 = 4.0;

/// Where the gripper holds the top of the block, compared with a block at rest.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Grip {
    /// Movement in meters. The second number is the height.
    pub offset: [f64; 3],
    /// Tilt around the z axis in radians. It lifts the side with positive x.
    pub tilt: f64,
}

/// What a point of the underside feels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bond {
    /// Where the thread of glue starts on the plate, or nothing if it is broken.
    pub anchor: Option<[f64; 2]>,
    /// Force of the thread in newtons.
    pub pull: f64,
    /// The part of a cell that the point stands for: 1 inside, 1/2 at an edge, 1/4 in a corner.
    pub share: f64,
}

#[derive(Debug, Clone, Copy)]
struct Spring {
    ends: [u32; 2],
    /// Length at rest.
    rest: f64,
    /// How stiff it is compared with a spring inside of the block.
    share: f64,
}

/// A soft block between a plate and a gripper.
#[derive(Debug, Clone)]
pub struct StickyBlock {
    /// Points along x, y and z. The layers lie on top of each other, so the underside comes first.
    counts: [usize; 3],
    spacing: f64,
    /// Mass of each point in kilograms.
    masses: Vec<f64>,
    stiffness: f64,
    glue: NormalAdhesion,
    points: Vec<[f64; 3]>,
    speeds: Vec<[f64; 3]>,
    before: Vec<[f64; 3]>,
    springs: Vec<Spring>,
    bonds: Vec<Bond>,
    grip: Grip,
    wanted: Grip,
    force: f64,
    peak: f64,
}

impl StickyBlock {
    /// A block that rests on the plate and touches it with its whole underside.
    ///
    /// `counts` are the points along x, y and z, `spacing` their distance in meters, `density` is
    /// in kg/m³ and `stiffness` is that of one spring in N/m. The force of the `glue` is for the area
    /// of one cell, which is `spacing` times `spacing`.
    ///
    /// # Errors
    /// [`AdhesionError`] if there are fewer than two points in a direction or a number is not
    /// positive.
    ///
    /// # Examples
    /// ```
    /// use algorithms::mechanics::adhesion::NormalAdhesion;
    /// use algorithms::mechanics::sticky_block::{Grip, StickyBlock};
    ///
    /// // Threads that hold best at 3 mm and break at 12 mm.
    /// let glue = NormalAdhesion::new(0.003, 0.012, 2.0, 0.2)?;
    /// let mut block = StickyBlock::new([5, 4, 5], 0.015, 1000.0, 200.0, glue)?;
    /// block.set_grip(Grip { offset: [0.0, 0.1, 0.0], tilt: 0.0 });
    /// for _ in 0..120 {
    ///     block.step(1.0 / 60.0);
    /// }
    /// assert_eq!(block.holding(), 0);
    /// # Ok::<(), algorithms::mechanics::adhesion::AdhesionError>(())
    /// ```
    pub fn new(
        counts: [usize; 3],
        spacing: f64,
        density: f64,
        stiffness: f64,
        glue: NormalAdhesion,
    ) -> Result<Self, AdhesionError> {
        if counts.iter().any(|&n| n < 2) {
            return Err(AdhesionError::InvalidParameter(
                "a block needs at least 2 points in each direction",
            ));
        }
        if !(spacing.is_finite() && spacing > 0.0 && density.is_finite() && density > 0.0) {
            return Err(AdhesionError::InvalidParameter(
                "spacing and density must be positive",
            ));
        }
        let points: Vec<[f64; 3]> = (0..counts.iter().product())
            .map(|i| rest_place(counts, spacing, i))
            .collect();
        let cell = density * spacing.powi(3);
        let masses = (0..points.len())
            .map(|i| cell * share(counts, place(counts, i), [true; 3]))
            .collect();
        let mut block = Self {
            counts,
            spacing,
            masses,
            stiffness: 1.0,
            glue,
            speeds: vec![[0.0; 3]; points.len()],
            before: points.clone(),
            springs: springs(counts, spacing),
            bonds: Vec::new(),
            grip: Grip::default(),
            wanted: Grip::default(),
            force: 0.0,
            peak: 0.0,
            points,
        };
        block.set_stiffness(stiffness)?;
        block.reset();
        Ok(block)
    }

    /// Puts the block back on the plate, at rest and with new glue.
    pub fn reset(&mut self) {
        for i in 0..self.points.len() {
            self.points[i] = rest_place(self.counts, self.spacing, i);
        }
        self.speeds.fill([0.0; 3]);
        let layer = self.counts[0] * self.counts[2];
        self.bonds.clear();
        self.bonds.extend(self.points[..layer].iter().map(|p| Bond {
            anchor: Some([p[0], p[2]]),
            pull: 0.0,
            share: 1.0,
        }));
        for (i, bond) in self.bonds.iter_mut().enumerate() {
            bond.share = share(self.counts, place(self.counts, i), [true, false, true]);
        }
        self.grip = Grip::default();
        self.wanted = Grip::default();
        self.force = 0.0;
        self.peak = 0.0;
    }

    /// Changes the stiffness of the springs in N/m.
    ///
    /// # Errors
    /// [`AdhesionError`] if it is not positive.
    pub fn set_stiffness(&mut self, stiffness: f64) -> Result<(), AdhesionError> {
        if !(stiffness.is_finite() && stiffness > 0.0) {
            return Err(AdhesionError::InvalidParameter(
                "the stiffness must be positive",
            ));
        }
        self.stiffness = stiffness;
        Ok(())
    }

    /// Changes the glue. Threads that are already broken stay broken.
    pub fn set_glue(&mut self, glue: NormalAdhesion) {
        self.glue = glue;
    }

    /// Tells the gripper where to go. It moves there with a limited speed, and it never squeezes the
    /// block to less than half of its height.
    pub fn set_grip(&mut self, grip: Grip) {
        if !(grip.tilt.is_finite() && grip.offset.iter().all(|x| x.is_finite())) {
            return;
        }
        let half = 0.5 * (self.counts[0] - 1) as f64 * self.spacing;
        let height = (self.counts[1] - 1) as f64 * self.spacing;
        let tilt = grip.tilt.clamp(-0.6, 0.6);
        let lowest = half * tilt.abs().sin() - 0.5 * height;
        let [x, y, z] = grip.offset.map(|x| x.clamp(-5.0 * height, 5.0 * height));
        self.wanted = Grip {
            offset: [x, y.max(lowest), z],
            tilt,
        };
    }

    /// Moves everything on by `time` seconds. More than a twentieth of a second counts as that.
    pub fn step(&mut self, time: f64) {
        if !(time.is_finite() && time > 0.0) {
            return;
        }
        let step = time.min(0.05) / SUBSTEPS as f64;
        let mut force = 0.0;
        for _ in 0..SUBSTEPS {
            force += self.substep(step);
        }
        self.force = force / SUBSTEPS as f64;
        self.peak = self.peak.max(self.force);
    }

    /// One small step. Returns the force that pulls the plate up.
    fn substep(&mut self, step: f64) -> f64 {
        self.move_grip(step);
        let free = self.points.len() - self.bonds.len(); // the top layer is held
        let slower = (-DRAG * step).exp();
        let mut force = self.pull_glue(step);

        for i in 0..free {
            let speed = &mut self.speeds[i];
            speed[1] -= GRAVITY * step;
            self.before[i] = self.points[i];
            for (x, v) in self.points[i].iter_mut().zip(speed) {
                *v *= slower;
                *x += *v * step;
            }
        }
        for i in free..self.points.len() {
            self.points[i] = self.held_place(i);
        }

        // A spring moves its points by `stretch / (weights + softness)`. Points in the gripper
        // have no weight, because nothing moves them.
        let softness = 1.0 / (self.stiffness * step * step);
        for &Spring { ends, rest, share } in &self.springs {
            let [a, b] = ends.map(|i| i as usize);
            let [wa, wb] = [a, b].map(|i| if i < free { 1.0 / self.masses[i] } else { 0.0 });
            if wa + wb == 0.0 {
                continue;
            }
            let (p, q) = (self.points[a], self.points[b]);
            let d = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
            let length = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            if length < 1e-12 {
                continue;
            }
            let push = (length - rest) / ((wa + wb + softness / share) * length);
            for k in 0..3 {
                self.points[a][k] += wa * push * d[k];
                self.points[b][k] -= wb * push * d[k];
            }
        }

        for i in 0..free {
            let p = &mut self.points[i];
            if p[1] <= 0.0 {
                // The plate pushes back. A point that touches it does not slide.
                force += self.masses[i] * p[1] / (step * step);
                *p = [self.before[i][0], 0.0, self.before[i][2]];
                if let Some(bond) = self.bonds.get_mut(i) {
                    bond.anchor.get_or_insert([p[0], p[2]]);
                }
            }
            for k in 0..3 {
                self.speeds[i][k] = (self.points[i][k] - self.before[i][k]) / step;
            }
        }
        force
    }

    /// Lets every thread of glue pull at its point. Returns how much all of them pull the plate up.
    fn pull_glue(&mut self, step: f64) -> f64 {
        let mut up = 0.0;
        for (i, bond) in self.bonds.iter_mut().enumerate() {
            bond.pull = 0.0;
            let Some([x, z]) = bond.anchor else { continue };
            let (p, mass) = (self.points[i], self.masses[i]);
            let d = [p[0] - x, p[1], p[2] - z];
            let length = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            if length >= self.glue.d_a {
                bond.anchor = None;
                continue;
            }
            if length < 1e-12 {
                continue;
            }
            // Never more than it takes to reach the anchor in this step, or the point would swing.
            bond.pull = (bond.share * self.glue.force(length)).min(mass * length / (step * step));
            for (speed, d) in self.speeds[i].iter_mut().zip(d) {
                *speed -= bond.pull * d / length * step / mass;
            }
            up += bond.pull * d[1] / length;
        }
        up
    }

    /// Moves the gripper towards the place where it should be.
    fn move_grip(&mut self, step: f64) {
        let most = GRIP_SPEED * step;
        for k in 0..3 {
            let way = self.wanted.offset[k] - self.grip.offset[k];
            self.grip.offset[k] += way.clamp(-most, most);
        }
        // As fast as the side of the block would move with it.
        let most = most / (0.5 * (self.counts[0] - 1) as f64 * self.spacing);
        self.grip.tilt += (self.wanted.tilt - self.grip.tilt).clamp(-most, most);
    }

    /// Where the gripper holds a point of the top layer.
    fn held_place(&self, i: usize) -> [f64; 3] {
        let [x, y, z] = rest_place(self.counts, self.spacing, i);
        let (sin, cos) = self.grip.tilt.sin_cos();
        let [dx, dy, dz] = self.grip.offset;
        [x * cos + dx, y + x * sin + dy, z + dz]
    }

    /// Points along x, y and z.
    #[must_use]
    pub fn counts(&self) -> [usize; 3] {
        self.counts
    }

    /// All points, layer by layer from the bottom, and row by row along x in each layer.
    #[must_use]
    pub fn points(&self) -> &[[f64; 3]] {
        &self.points
    }

    /// The glue under each point of the underside.
    #[must_use]
    pub fn bonds(&self) -> &[Bond] {
        &self.bonds
    }

    /// How many threads are not broken.
    #[must_use]
    pub fn holding(&self) -> usize {
        self.bonds.iter().filter(|b| b.anchor.is_some()).count()
    }

    /// Where the gripper is now.
    #[must_use]
    pub fn grip(&self) -> Grip {
        self.grip
    }

    /// Force that pulls the plate up, in newtons, as a mean over the last step. It is negative
    /// while the block presses on the plate.
    #[must_use]
    pub fn force(&self) -> f64 {
        self.force
    }

    /// Largest force since the last [`reset`](Self::reset) or [`clear_peak`](Self::clear_peak).
    #[must_use]
    pub fn peak(&self) -> f64 {
        self.peak
    }

    /// Forgets the largest force, for a new try.
    pub fn clear_peak(&mut self) {
        self.peak = 0.0;
    }

    /// Force of the glue if every thread pulled as hard as it can at the same moment.
    #[must_use]
    pub fn strongest(&self) -> f64 {
        self.bonds.iter().map(|b| b.share).sum::<f64>() * self.glue.max_force()
    }
}

/// Number of a point along x, y and z.
fn place([nx, _, nz]: [usize; 3], i: usize) -> [usize; 3] {
    [i % nx, i / (nx * nz), i / nx % nz]
}

/// The part of a whole cell that is inside of the block, seen along the chosen axes.
fn share(counts: [usize; 3], at: [usize; 3], axes: [bool; 3]) -> f64 {
    let on_side = |k: &usize| axes[*k] && (at[*k] == 0 || at[*k] == counts[*k] - 1);
    0.5_f64.powi((0..3).filter(on_side).count() as i32)
}

/// Where a point is when the block is at rest. The middle of the underside is at zero.
fn rest_place(counts: [usize; 3], spacing: f64, i: usize) -> [f64; 3] {
    let [x, y, z] = place(counts, i);
    let from_middle = |i: usize, n: usize| (i as f64 - 0.5 * (n - 1) as f64) * spacing;
    [
        from_middle(x, counts[0]),
        y as f64 * spacing,
        from_middle(z, counts[2]),
    ]
}

/// Springs along the edges and the diagonals of all cells.
///
/// The springs of one direction come one after the other, first those that start at an even place.
/// So the block has no side that is always solved first.
fn springs(counts: [usize; 3], spacing: f64) -> Vec<Spring> {
    /// Half of the 26 neighbors. The other half has the same springs, seen from the other end.
    const NEIGHBORS: [[isize; 3]; 13] = [
        [1, 0, 0],
        [0, 1, 0],
        [0, 0, 1],
        [1, 1, 0],
        [-1, 1, 0],
        [0, 1, 1],
        [0, 1, -1],
        [1, 0, 1],
        [1, 0, -1],
        [1, 1, 1],
        [-1, 1, 1],
        [1, 1, -1],
        [-1, 1, -1],
    ];
    let [nx, ny, nz] = counts;
    let at = |[x, y, z]: [usize; 3]| (y * nx * nz + z * nx + x) as u32;
    let mut out = Vec::with_capacity(13 * nx * ny * nz);
    for way in NEIGHBORS {
        let rest = spacing * (way.iter().map(|w| w * w).sum::<isize>() as f64).sqrt();
        for parity in 0..2 {
            for y in 0..ny {
                for z in 0..nz {
                    for x in (0..nx).filter(|x| (x + y + z) % 2 == parity) {
                        let from = [x, y, z];
                        let to = [0, 1, 2].map(|k| from[k].checked_add_signed(way[k]));
                        if let [Some(x), Some(y), Some(z)] = to
                            && x < nx
                            && y < ny
                            && z < nz
                        {
                            out.push(Spring {
                                ends: [at(from), at([x, y, z])],
                                rest,
                                // A spring on a side belongs to fewer cells.
                                share: share(counts, from, way.map(|w| w == 0)),
                            });
                        }
                    }
                }
            }
        }
    }
    out
}
