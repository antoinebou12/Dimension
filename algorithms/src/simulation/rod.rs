//! Rods that bend and twist: springs, phone cords and wires.
//!
//! A chain of points knows where the rod is, but not how much it is twisted. So each piece between
//! two points also has a direction of its own, like a small arrow painted on it. A piece resists
//! when it is stretched or sheared, and two pieces in a row resist when they bend or twist against
//! each other. Such a line with directions is called a Cosserat rod, after the brothers who
//! described it in 1909.
//!
//! The time steps are so small that sound can not cross a piece in one of them. A step takes a time
//! that grows with the number of pieces.
//!
//! Simplified: the rod is round and keeps its thickness, and it slides along itself without
//! friction.
//!
//! Spillmann, Teschner, *CoRdE: Cosserat Rod Elements*, 2007. Kugelstadt, Schömer, *Position and
//! Orientation Based Cosserat Rods*, 2016, for the bending between two pieces.

use super::capsules::closest;
use super::hash_grid::HashGrid;
use super::joints::{
    add, cross, dot, inverse, length, multiply, rotate, scale, sub, turn_by, turn_to,
};
use std::f64::consts::{PI, TAU};

/// What a rod is made of.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Material {
    /// Young's modulus: the stress that would make the rod twice as long, in pascals.
    pub young: f64,
    /// How much it gets thinner when you stretch it, from 0 to 0.5.
    pub poisson: f64,
    /// Kilograms in a cubic meter.
    pub density: f64,
    /// The stress at which it stops to spring back, in pascals. Infinity for rubber.
    pub yield_stress: f64,
}

impl Material {
    /// Rubber, which always springs back.
    pub const RUBBER: Self = Self {
        young: 2e6,
        poisson: 0.45,
        density: 1100.0,
        yield_stress: f64::INFINITY,
    };

    /// The shear modulus: how strongly it resists when layers slide over each other.
    #[must_use]
    pub fn shear(&self) -> f64 {
        self.young / (2.0 * (1.0 + self.poisson))
    }
}

/// A rod out of straight pieces, each with a direction of its own.
///
/// # Examples
///
/// ```
/// use algorithms::simulation::rod::{Material, Rod};
/// use std::f64::consts::TAU;
///
/// // Hold both ends of a rubber rod, and turn one of them five times.
/// let mut rod = Rod::straight(0.4, 40, 0.004, Material::RUBBER);
/// rod.drag = 5.0;
/// rod.clamp_ends();
/// *rod.grips.last_mut().unwrap() = Some([5.0 * TAU, 0.0, 0.0]);
/// for _ in 0..60 {
///     rod.step(1.0 / 60.0);
/// }
/// // The rod gets out of the way, and all turns are in the twist or in the loops.
/// assert!((rod.twist() + rod.writhe() - 5.0).abs() < 0.1);
/// ```
#[derive(Debug, Clone)]
pub struct Rod {
    /// Where the points are.
    pub points: Vec<[f64; 3]>,
    /// How fast they move.
    pub velocities: Vec<[f64; 3]>,
    /// How each piece is turned, as a quaternion. Its own x axis goes along the rod.
    pub turns: Vec<[f64; 4]>,
    /// The turning momentum of each piece.
    pub spins: Vec<[f64; 3]>,
    /// Points that are held. They move with a fixed velocity.
    pub held: Vec<Option<[f64; 3]>>,
    /// Pieces that are held. They turn with a fixed speed, as an axis whose length is the speed.
    pub grips: Vec<Option<[f64; 3]>>,
    /// More forces, each on one point.
    pub pulls: Vec<(usize, [f64; 3])>,
    /// Acceleration of all points.
    pub gravity: [f64; 3],
    /// The part of the speed that is lost in a second.
    pub drag: f64,
    /// Whether the pieces feel each other.
    pub self_collision: bool,
    /// Half of the thickness.
    pub radius: f64,
    /// Bend and twist at rest between two pieces, for each length: around the rod, and across it.
    pub rest: Vec<[f64; 3]>,
    material: Material,
    lengths: Vec<f64>,
    masses: Vec<f64>,
    forces: Vec<[f64; 3]>,
    torques: Vec<[f64; 3]>,
    grid: HashGrid,
    pairs: Vec<[usize; 2]>,
    until_search: usize,
}

/// Small steps between two searches for pieces that are near each other.
const SEARCH: usize = 16;

impl Rod {
    /// A rod through points, which is at rest in this shape.
    ///
    /// # Panics
    ///
    /// With fewer than three points.
    #[must_use]
    pub fn new(points: Vec<[f64; 3]>, radius: f64, material: Material) -> Self {
        assert!(points.len() > 2, "a rod needs three points");
        let ways: Vec<_> = points.windows(2).map(|p| sub(p[1], p[0])).collect();
        let lengths: Vec<_> = ways.iter().map(|way| length(*way)).collect();
        // The shortest turn from piece to piece adds no twist.
        let mut turns = vec![turn_to(ways[0])];
        for way in &ways[1..] {
            let last = turns[turns.len() - 1];
            turns.push(multiply(last, turn_to(rotate(inverse(last), *way))));
        }
        let mut masses = vec![0.0; points.len()];
        for (i, long) in lengths.iter().enumerate() {
            let half = 0.5 * material.density * PI * radius * radius * long;
            masses[i] += half;
            masses[i + 1] += half;
        }
        let mut rod = Self {
            velocities: vec![[0.0; 3]; points.len()],
            held: vec![None; points.len()],
            forces: vec![[0.0; 3]; points.len()],
            spins: vec![[0.0; 3]; turns.len()],
            grips: vec![None; turns.len()],
            torques: vec![[0.0; 3]; turns.len()],
            rest: Vec::new(),
            pulls: Vec::new(),
            gravity: [0.0; 3],
            drag: 0.0,
            self_collision: true,
            grid: HashGrid::default(),
            pairs: Vec::new(),
            until_search: 0,
            points,
            turns,
            radius,
            material,
            lengths,
            masses,
        };
        rod.rest = (1..rod.turns.len()).map(|i| rod.bend(i)).collect();
        rod
    }

    /// A straight rod along the x axis, with its middle at the origin.
    #[must_use]
    pub fn straight(long: f64, pieces: usize, radius: f64, material: Material) -> Self {
        let place = |i: usize| [long * (i as f64 / pieces as f64 - 0.5), 0.0, 0.0];
        Self::new((0..=pieces).map(place).collect(), radius, material)
    }

    /// A coil around the y axis that goes down from the origin, as a spring has it.
    #[must_use]
    pub fn coil(
        [wide, rise]: [f64; 2],
        [rounds, pieces]: [usize; 2],
        radius: f64,
        material: Material,
    ) -> Self {
        let place = |i: usize| {
            let round = i as f64 / pieces as f64;
            let (sine, cosine) = (TAU * round).sin_cos();
            [0.5 * wide * cosine, -rise * round, 0.5 * wide * sine]
        };
        let points = (0..=rounds * pieces).map(place).collect();
        Self::new(points, radius, material)
    }

    /// Holds both ends where they are, so that they do not turn either.
    pub fn clamp_ends(&mut self) {
        let last = self.points.len() - 1;
        for i in [0, 1, last - 1, last] {
            self.held[i] = Some([0.0; 3]);
        }
        self.grips[0] = Some([0.0; 3]);
        self.grips[last - 1] = Some([0.0; 3]);
    }

    /// Bend and twist between piece `i - 1` and piece `i`, for each length.
    ///
    /// The first number is the twist around the rod. The other two are the bend. They are twice the
    /// tangent of half the angle, which has no limit. So no force can fold the rod back on itself.
    #[must_use]
    pub fn bend(&self, i: usize) -> [f64; 3] {
        let long = 0.5 * (self.lengths[i - 1] + self.lengths[i]);
        scale(self.half_tangent(i), 2.0 / long)
    }

    fn half_tangent(&self, i: usize) -> [f64; 3] {
        let [w, way @ ..] = multiply(inverse(self.turns[i - 1]), self.turns[i]);
        scale(way, 1.0 / w)
    }

    /// How much longer a piece is than at rest, and how much it leans to its two sides.
    #[must_use]
    pub fn strain(&self, i: usize) -> [f64; 3] {
        let edge = sub(self.points[i + 1], self.points[i]);
        // The edge as the piece sees it. Without any strain it would be [1, 0, 0].
        let [x, y, z] = rotate(inverse(self.turns[i]), scale(edge, 1.0 / self.lengths[i]));
        [x - 1.0, y, z]
    }

    /// The largest small step that is still stable.
    #[must_use]
    pub fn longest_step(&self) -> f64 {
        let Material { young, density, .. } = self.material;
        let along = self.lengths.iter().copied().fold(f64::INFINITY, f64::min);
        let across = self.radius * (young / self.material.shear()).sqrt();
        0.4 * along.min(across) / (young / density).sqrt()
    }

    /// Moves everything by one step, which has as many small steps as it needs.
    pub fn step(&mut self, time: f64) {
        let count = (time / self.longest_step()).ceil().max(1.0);
        let step = time / count;
        for _ in 0..count as usize {
            self.forces.fill([0.0; 3]);
            self.torques.fill([0.0; 3]);
            for &(i, pull) in &self.pulls {
                self.forces[i] = add(self.forces[i], pull);
            }
            self.stretch_and_shear();
            self.bend_and_twist();
            self.advance(step);
            if self.self_collision {
                self.keep_pieces_apart(step);
            }
        }
    }

    /// A piece wants to be as long as at rest, and to look along the line between its points.
    fn stretch_and_shear(&mut self) {
        let area = PI * self.radius * self.radius;
        let along = self.material.young * area;
        // The stress in a sheared round rod is not even, and it resists a tenth less.
        let across = 0.9 * self.material.shear() * area;
        for i in 0..self.turns.len() {
            let edge = sub(self.points[i + 1], self.points[i]);
            let [longer, y, z] = self.strain(i);
            let pull = [along * longer, across * y, across * z];
            let force = rotate(self.turns[i], pull);
            self.forces[i] = add(self.forces[i], force);
            self.forces[i + 1] = sub(self.forces[i + 1], force);
            self.torques[i] = add(self.torques[i], cross(edge, force));
        }
    }

    /// Two pieces in a row want to stand to each other as at rest.
    fn bend_and_twist(&mut self) {
        let Material {
            young,
            yield_stress,
            ..
        } = self.material;
        let radius = self.radius;
        let round = PI * radius.powi(4) / 4.0;
        let stiffness = [
            2.0 * self.material.shear() * round,
            young * round,
            young * round,
        ];
        // The moments at which the rod yields through its whole thickness: for a twist and a bend.
        let most =
            [2.0 * PI / (3.0 * 3f64.sqrt()), 4.0 / 3.0].map(|k| k * yield_stress * radius.powi(3));
        for i in 1..self.turns.len() {
            let now = self.bend(i);
            let mut moment = [0, 1, 2].map(|k| stiffness[k] * (now[k] - self.rest[i - 1][k]));
            let bend = moment[1].hypot(moment[2]) / most[1];
            let size = bend.hypot(moment[0] / most[0]);
            if size > 1.0 {
                // What is too much for the material becomes its new shape at rest.
                moment = scale(moment, 1.0 / size);
                self.rest[i - 1] = [0, 1, 2].map(|k| now[k] - moment[k] / stiffness[k]);
            }
            // The tangent grows faster than the angle, in the direction of the bend most of all.
            let tangent = self.half_tangent(i);
            let along = scale(tangent, dot(tangent, moment));
            let own = add(add(moment, cross(moment, tangent)), along);
            let torque = rotate(self.turns[i], own);
            self.torques[i - 1] = add(self.torques[i - 1], torque);
            self.torques[i] = sub(self.torques[i], torque);
        }
    }

    fn advance(&mut self, step: f64) {
        let keep = (-self.drag * step).exp();
        for i in 0..self.points.len() {
            self.velocities[i] = if let Some(velocity) = self.held[i] {
                velocity
            } else {
                let faster = add(self.gravity, scale(self.forces[i], 1.0 / self.masses[i]));
                scale(add(self.velocities[i], scale(faster, step)), keep)
            };
            self.points[i] = add(self.points[i], scale(self.velocities[i], step));
        }
        for i in 0..self.turns.len() {
            let speed = if let Some(speed) = self.grips[i] {
                speed
            } else {
                self.spins[i] = scale(add(self.spins[i], scale(self.torques[i], step)), keep);
                // A piece that spins fast wobbles like a top. So it turns around the axis that it has
                // in the middle of the step, or the wobble would grow.
                let half = turn_by(
                    self.turns[i],
                    scale(self.turning_speed(i, self.turns[i]), 0.5 * step),
                );
                self.turning_speed(i, half)
            };
            self.turns[i] = turn_by(self.turns[i], scale(speed, step));
        }
    }

    /// How fast a piece turns that stands like this. A disk turns more easily across than around
    /// itself.
    fn turning_speed(&self, i: usize, turn: [f64; 4]) -> [f64; 3] {
        let across = self.material.density * self.lengths[i] * PI * self.radius.powi(4) / 4.0;
        let [x, y, z] = rotate(inverse(turn), self.spins[i]);
        rotate(turn, [x / (2.0 * across), y / across, z / across])
    }

    /// Pushes pieces apart that are not neighbors, but overlap.
    fn keep_pieces_apart(&mut self, step: f64) {
        let wide = 2.0 * self.radius;
        if self.until_search == 0 {
            self.until_search = SEARCH;
            let middles: Vec<_> = self
                .points
                .windows(2)
                .map(|p| [0, 1, 2].map(|k| (0.5 * (p[0][k] + p[1][k])) as f32))
                .collect();
            let longest = self.lengths.iter().copied().fold(0.0, f64::max);
            let reach = (longest + 1.5 * wide) as f32;
            // Pieces within half a turn of the tightest loop always look near to each other.
            let near = (PI * wide / longest).ceil() as usize + 1;
            self.grid.rebuild(&middles, reach);
            self.pairs.clear();
            let pairs = &mut self.pairs;
            self.grid.visit_pairs(&middles, reach, |a, b| {
                let [a, b] = [a as usize, b as usize];
                if a.abs_diff(b) > near {
                    pairs.push([a, b]);
                }
            });
        }
        self.until_search -= 1;
        for &[a, b] in &self.pairs {
            let ends = |i: usize| [self.points[i], self.points[i + 1]];
            let found = closest(ends(a), ends(b));
            if found.distance >= wide || found.distance == 0.0 {
                continue;
            }
            // Only a part of the overlap goes away in each small step, or it would be a hit.
            let way = sub(found.places[1], found.places[0]);
            let push = scale(way, 0.1 * (wide - found.distance) / found.distance);
            let [s, t] = found.along;
            let shares = [(a, s - 1.0), (a + 1, -s), (b, 1.0 - t), (b + 1, t)];
            let whole: f64 = shares.iter().map(|(_, share)| share * share).sum();
            for (i, share) in shares {
                if self.held[i].is_none() {
                    let part = scale(push, share / whole);
                    self.points[i] = add(self.points[i], part);
                    self.velocities[i] = add(self.velocities[i], scale(part, 1.0 / step));
                }
            }
        }
    }

    /// How many times the rod is twisted around itself.
    #[must_use]
    pub fn twist(&self) -> f64 {
        let each = (1..self.turns.len()).map(|i| {
            let [w, x, ..] = multiply(inverse(self.turns[i - 1]), self.turns[i]);
            2.0 * x.atan2(w) / TAU
        });
        each.sum()
    }

    /// How many times the rod winds around itself in loops, as seen from all sides on average.
    ///
    /// Twist and writhe together are the turns that went in at the ends. So a loop can take twist
    /// away. Both ends count as if they went on for ever.
    #[must_use]
    pub fn writhe(&self) -> f64 {
        let last = self.points.len() - 1;
        let far = 1e3 * self.lengths.iter().sum::<f64>();
        let beyond = |end: usize, next: usize| {
            let way = sub(self.points[end], self.points[next]);
            add(self.points[end], scale(way, far / length(way)))
        };
        let mut line = vec![beyond(0, 1)];
        line.extend(&self.points);
        line.push(beyond(last, last - 1));
        let mut whole = 0.0;
        for i in 0..line.len() - 1 {
            for j in i + 2..line.len() - 1 {
                whole += solid_angle([line[i], line[i + 1]], [line[j], line[j + 1]]);
            }
        }
        whole / TAU
    }

    /// How deep the worst overlap of two pieces is.
    #[must_use]
    pub fn deepest_overlap(&self) -> f64 {
        let near = (TAU * self.radius / self.lengths[0]).ceil() as usize + 1;
        let mut worst = 0.0f64;
        for a in 0..self.turns.len() {
            for b in a + near + 1..self.turns.len() {
                let ends = |i: usize| [self.points[i], self.points[i + 1]];
                worst = worst.max(2.0 * self.radius - closest(ends(a), ends(b)).distance);
            }
        }
        worst
    }

    /// The energy in the bent, twisted and stretched rod, and in its motion.
    #[must_use]
    pub fn energy(&self) -> f64 {
        let area = PI * self.radius * self.radius;
        let round = area * self.radius * self.radius / 4.0;
        let (young, shear) = (self.material.young, self.material.shear());
        let mut whole = 0.0;
        for i in 0..self.turns.len() {
            let [longer, y, z] = self.strain(i);
            let strain = young * longer * longer + 0.9 * shear * (y * y + z * z);
            whole += 0.5 * area * strain * self.lengths[i];
            whole += 0.5 * dot(self.spins[i], self.turning_speed(i, self.turns[i]));
            if i > 0 {
                let [x, y, z] = sub(self.bend(i), self.rest[i - 1]);
                let long = 0.5 * (self.lengths[i - 1] + self.lengths[i]);
                let strain = 2.0 * shear * x * x + young * (y * y + z * z);
                whole += 0.5 * round * strain * long;
            }
        }
        for (v, mass) in self.velocities.iter().zip(&self.masses) {
            whole += 0.5 * mass * dot(*v, *v);
        }
        whole
    }

    /// The sum of mass times velocity, and the turning momentum around the origin.
    #[must_use]
    pub fn momentum(&self) -> [[f64; 3]; 2] {
        let mut sums = [[0.0; 3]; 2];
        for ((x, v), mass) in self.points.iter().zip(&self.velocities).zip(&self.masses) {
            sums[0] = add(sums[0], scale(*v, *mass));
            sums[1] = add(sums[1], scale(cross(*x, *v), *mass));
        }
        sums[1] = self.spins.iter().fold(sums[1], |sum, spin| add(sum, *spin));
        sums
    }
}

/// The part of all directions from which two lines look crossed, as an angle with the sign of the
/// crossing.
fn solid_angle(a: [[f64; 3]; 2], b: [[f64; 3]; 2]) -> f64 {
    // The four ends make a shape with four corners on the ball of directions.
    let ways = [[0, 0], [0, 1], [1, 1], [1, 0]].map(|[i, j]| sub(b[j], a[i]));
    let mut sides = [[0.0; 3]; 4];
    for k in 0..4 {
        let side = cross(ways[k], ways[(k + 1) % 4]);
        let long = length(side);
        if long < 1e-12 * length(ways[k]) * length(ways[(k + 1) % 4]) {
            return 0.0; // both lines are in one plane
        }
        sides[k] = scale(side, 1.0 / long);
    }
    let angles = (0..4).map(|k| dot(sides[k], sides[(k + 1) % 4]).clamp(-1.0, 1.0).asin());
    let turn = dot(cross(sub(b[1], b[0]), sub(a[1], a[0])), ways[0]);
    angles.sum::<f64>() * turn.signum()
}
