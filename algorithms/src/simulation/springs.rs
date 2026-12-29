//! Masses and springs, and four ways to move them through time.
//!
//! A spring pulls harder the more it is stretched (Hooke's law), and a damper slows its ends down.
//! The forces are easy. The hard part is the time step: a stiff spring turns around so quickly that
//! a simple method jumps past the turn and explodes. [`Oscillator`] is one mass on one spring, with
//! an exact solution to compare with. [`SpringNet`] is any number of masses and springs, and each
//! step costs a few passes over the springs.

/// How to get from one moment to the next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// Moves with the old velocity. Without enough damping, it explodes with every time step.
    ExplicitEuler,
    /// Changes the velocity first and moves with the new one. Stable up to a limit.
    SymplecticEuler,
    /// Uses the forces at the end of the step, which needs a system of equations. Never explodes.
    ImplicitEuler,
    /// Extended position based dynamics: moves the masses, then corrects one spring at a time.
    Xpbd,
}

/// One mass on a spring, with its place measured from the point where the spring is at rest.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Oscillator {
    /// Mass in kilograms.
    pub mass: f64,
    /// Force for each meter of stretch, in newtons per meter.
    pub stiffness: f64,
    /// Force against the motion for each meter per second.
    pub damping: f64,
}

impl Oscillator {
    /// The frequency ω = √(k / m) of the spring without damping, in radians per second.
    #[must_use]
    pub fn frequency(&self) -> f64 {
        (self.stiffness / self.mass).sqrt()
    }

    /// The largest time step that keeps the motion from growing.
    ///
    /// One step multiplies place and speed by a 2 × 2 matrix. The motion stays bounded if no
    /// eigenvalue of that matrix is larger than 1. Without damping, this gives 2 / ω for symplectic
    /// Euler and 0 for explicit Euler.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::simulation::springs::{Method, Oscillator};
    ///
    /// let spring = Oscillator { mass: 1.0, stiffness: 100.0, damping: 0.0 };
    /// assert_eq!(spring.frequency(), 10.0);
    /// assert_eq!(spring.step_limit(Method::SymplecticEuler), 0.2);
    /// assert_eq!(spring.step_limit(Method::ExplicitEuler), 0.0);
    /// ```
    #[must_use]
    pub fn step_limit(&self, method: Method) -> f64 {
        let square = self.stiffness / self.mass;
        let drag = self.damping / self.mass;
        match method {
            Method::SymplecticEuler => (drag.hypot(2.0 * square.sqrt()) - drag) / square,
            Method::ExplicitEuler => {
                let root = drag * drag - 4.0 * square;
                if root < 0.0 {
                    drag / square
                } else {
                    4.0 / (drag + root.sqrt())
                }
            }
            Method::ImplicitEuler | Method::Xpbd => f64::INFINITY,
        }
    }

    /// Place and speed after some time, from the solution on paper.
    #[must_use]
    pub fn exact(&self, place: f64, speed: f64, time: f64) -> (f64, f64) {
        let slow = 0.5 * self.damping / self.mass;
        let square = slow * slow - self.stiffness / self.mass;
        // The motion is a mix of two curves. They are waves with little damping and fade without a
        // swing with much damping.
        let (even, odd) = if square < 0.0 {
            let w = (-square).sqrt();
            let fade = (-slow * time).exp();
            (fade * (w * time).cos(), fade * (w * time).sin() / w)
        } else if square > 0.0 {
            let w = square.sqrt();
            let (a, b) = (((w - slow) * time).exp(), ((-w - slow) * time).exp());
            (0.5 * (a + b), 0.5 * (a - b) / w)
        } else {
            let fade = (-slow * time).exp();
            (fade, fade * time)
        };
        let push = speed + slow * place;
        let there = place * even + push * odd;
        (there, place * square * odd + push * even - slow * there)
    }

    /// Place and speed after one step of a method.
    #[must_use]
    pub fn step(&self, method: Method, place: f64, speed: f64, step: f64) -> (f64, f64) {
        let acceleration = |x: f64, v: f64| -(self.stiffness * x + self.damping * v) / self.mass;
        match method {
            Method::ExplicitEuler => (
                place + step * speed,
                speed + step * acceleration(place, speed),
            ),
            Method::SymplecticEuler => {
                let speed = speed + step * acceleration(place, speed);
                (place + step * speed, speed)
            }
            Method::ImplicitEuler => {
                // Put x + h v into Hooke's law and solve for the new speed v.
                let pull = step * self.stiffness;
                let speed =
                    (self.mass * speed - pull * place) / (self.mass + step * (self.damping + pull));
                (place + step * speed, speed)
            }
            Method::Xpbd => {
                let guess = place + step * speed;
                let (k, c) = (step * step * self.stiffness, step * self.damping);
                let there = guess - (k * guess + c * (guess - place)) / (self.mass + k + c);
                (there, (there - place) / step)
            }
        }
    }
}

/// A spring with a damper between two masses of a [`SpringNet`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spring {
    /// The numbers of the two masses.
    pub ends: [usize; 2],
    /// Length at which the spring does not pull.
    pub rest: f64,
    /// Force for each meter of stretch.
    pub stiffness: f64,
    /// Force for each meter per second at which the ends move apart.
    pub damping: f64,
}

/// Masses in 3D that are connected by springs.
///
/// # Examples
///
/// ```
/// use algorithms::simulation::springs::{Method, SpringNet};
///
/// // A chain of ten masses of 10 g that hangs from its first one.
/// let mut chain = SpringNet::grid(10, 1, 0.1, 0.01, 500.0, 0.05);
/// chain.pin(0);
/// for _ in 0..600 {
///     chain.step(Method::ImplicitEuler, 1.0 / 60.0);
/// }
/// let end = chain.positions[9];
/// assert!(end[1] < -0.85 && end[1] > -1.0);
/// ```
#[derive(Debug, Clone, Default)]
pub struct SpringNet {
    /// Where the masses are.
    pub positions: Vec<[f64; 3]>,
    /// How fast they move.
    pub velocities: Vec<[f64; 3]>,
    /// One divided by the mass, and 0 for a mass that is held in place.
    pub inverse_masses: Vec<f64>,
    /// The springs, in the order in which XPBD corrects them.
    pub springs: Vec<Spring>,
    /// Acceleration of all masses.
    pub gravity: [f64; 3],
    /// Height of a floor that no mass goes through, if there is one.
    ///
    /// With XPBD, the floor takes part in each step. The other methods only feel it between two steps.
    /// Until then, the weight pushes the lowest masses down, and so it presses their springs too much:
    /// by about g h² for each mass on top, whatever the stiffness is.
    pub floor: Option<f64>,
    /// The floor holds a mass back with at most this part of the force that presses on it.
    pub friction: f64,
    // Memory that the steps use again and again.
    impulses: Vec<[f64; 3]>,
    before: Vec<[f64; 3]>,
    /// What XPBD pulled at each spring so far in this step, as force × time².
    pulls: Vec<f64>,
    links: Vec<Link>,
    solver: ConjugateGradients,
}

/// What the matrix of implicit Euler needs to know about one spring.
#[derive(Debug, Clone, Copy)]
struct Link {
    ends: [usize; 2],
    direction: [f64; 3],
    along: f64,
    across: f64,
}

/// The vectors of the method of conjugate gradients.
#[derive(Debug, Clone, Default)]
struct ConjugateGradients {
    solution: Vec<[f64; 3]>,
    residual: Vec<[f64; 3]>,
    direction: Vec<[f64; 3]>,
    product: Vec<[f64; 3]>,
}

pub(super) fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub(super) fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Adds `scale` × `b` to `a`.
pub(super) fn add_scaled(a: &mut [f64; 3], b: [f64; 3], scale: f64) {
    for k in 0..3 {
        a[k] += scale * b[k];
    }
}

/// The sum of the products of all numbers.
fn dot_all(a: &[[f64; 3]], b: &[[f64; 3]]) -> f64 {
    a.iter().zip(b).map(|(a, b)| dot(*a, *b)).sum()
}

/// Direction from the first end to the second one, and the length.
pub(super) fn span(x: &[[f64; 3]], ends: [usize; 2]) -> ([f64; 3], f64) {
    let d = sub(x[ends[1]], x[ends[0]]);
    let length = dot(d, d).sqrt();
    let scale = 1.0 / length.max(1e-12);
    (d.map(|v| v * scale), length)
}

impl SpringNet {
    /// Masses without springs yet. All have the same mass and are at rest.
    #[must_use]
    pub fn new(positions: Vec<[f64; 3]>, mass: f64) -> Self {
        let count = positions.len();
        Self {
            positions,
            velocities: vec![[0.0; 3]; count],
            inverse_masses: vec![1.0 / mass; count],
            gravity: [0.0, -9.81, 0.0],
            ..Self::default()
        }
    }

    /// A net in the XY plane, with springs along its rows, its columns and both diagonals.
    ///
    /// Mass number `row * columns + column` is at `spacing * column` to the right and
    /// `spacing * row` down. With one row, the net is a chain.
    #[must_use]
    pub fn grid(
        columns: usize,
        rows: usize,
        spacing: f64,
        mass: f64,
        stiffness: f64,
        damping: f64,
    ) -> Self {
        Self::block([columns, rows, 1], spacing, mass, stiffness, damping)
    }

    /// A block of `[columns, rows, layers]` masses. Each mass has springs to all its neighbors in
    /// the grid, also over the corners, so the block keeps its shape. The layers lie one behind the
    /// other along the Z axis, and each of them has the order of [`SpringNet::grid`].
    #[must_use]
    pub fn block(
        counts: [usize; 3],
        spacing: f64,
        mass: f64,
        stiffness: f64,
        damping: f64,
    ) -> Self {
        let [columns, rows, layers] = counts;
        let count = columns * rows * layers;
        let cell = |i: usize| [i % columns, i / columns % rows, i / (columns * rows)];
        let place = |i: usize| {
            let [x, y, z] = cell(i).map(|k| spacing * k as f64);
            [x, 0.0 - y, z]
        };
        let mut net = Self::new((0..count).map(place).collect(), mass);
        // Of the 26 neighbors, only the 13 that come later, so that each spring exists once.
        for way in 14..27 {
            let step = [way % 3, way / 3 % 3, way / 9];
            let along = (0..3).position(|k| step[k] != 1).unwrap_or(0);
            // First the springs from even places, then the ones from odd places. So neighbors in
            // the list share no mass, and the processor can work on several of them at once.
            for odd in 0..2 {
                for i in 0..count {
                    let at = cell(i);
                    let inside = (0..3).all(|k| (1..=counts[k]).contains(&(at[k] + step[k])));
                    if inside && at[along] % 2 == odd {
                        let [x, y, z] = [0, 1, 2].map(|k| at[k] + step[k] - 1);
                        net.connect(i, (z * rows + y) * columns + x, stiffness, damping);
                    }
                }
            }
        }
        net
    }

    /// Adds a spring that is at rest at the current distance of its ends.
    ///
    /// # Panics
    ///
    /// If one of the masses does not exist.
    pub fn connect(&mut self, a: usize, b: usize, stiffness: f64, damping: f64) {
        self.springs.push(Spring {
            ends: [a, b],
            rest: span(&self.positions, [a, b]).1,
            stiffness,
            damping,
        });
    }

    /// Holds a mass in place.
    pub fn pin(&mut self, index: usize) {
        self.inverse_masses[index] = 0.0;
        self.velocities[index] = [0.0; 3];
    }

    /// Moves all masses by one time step.
    ///
    /// Returns how many times the step went over all springs, which is most of its cost.
    pub fn step(&mut self, method: Method, step: f64) -> usize {
        // The springs have to feel the floor, so it comes before them and once more after them. XPBD
        // does that by itself. It only needs help with a mass that is below the floor already.
        self.land(if method == Method::Xpbd { 0.0 } else { step });
        let passes = match method {
            Method::ExplicitEuler => {
                self.collect_impulses(step, 0.0);
                self.advance_positions(step);
                self.apply_impulses(step);
                1
            }
            Method::SymplecticEuler => {
                self.collect_impulses(step, 0.0);
                self.apply_impulses(step);
                self.advance_positions(step);
                1
            }
            Method::ImplicitEuler => self.step_implicit(step),
            Method::Xpbd => {
                self.step_xpbd(step);
                2
            }
        };
        self.land(0.0);
        passes
    }

    /// Slows down each mass that would be below the floor after the time `ahead`, and puts it back
    /// if it is below already. Friction takes a part of the speed sideways (Coulomb's law).
    fn land(&mut self, ahead: f64) {
        let Some(floor) = self.floor else { return };
        let masses = self.positions.iter_mut().zip(&mut self.velocities);
        for ((x, v), w) in masses.zip(&self.inverse_masses) {
            if x[1] + ahead * v[1] < floor && *w > 0.0 {
                x[1] = x[1].max(floor);
                let allowed = if ahead > 0.0 {
                    (floor - x[1]) / ahead
                } else {
                    0.0
                };
                let stopped = (allowed - v[1]).max(0.0);
                let sideways = v[0].hypot(v[2]);
                let left = (sideways - self.friction * stopped).max(0.0) / sideways.max(1e-12);
                *v = [left * v[0], v[1] + stopped, left * v[2]];
            }
        }
    }

    /// Puts each mass that is below the floor back on it, in the middle of a step of XPBD. Friction
    /// takes a part of its way sideways in this step (Coulomb's law).
    fn push_out(&mut self) {
        let Some(floor) = self.floor else { return };
        let masses = self.positions.iter_mut().zip(&self.before);
        for ((x, old), w) in masses.zip(&self.inverse_masses) {
            let depth = floor - x[1];
            if depth > 0.0 && *w > 0.0 {
                let way = [x[0] - old[0], x[2] - old[2]];
                let far = way[0].hypot(way[1]);
                let left = (far - self.friction * depth).max(0.0) / far.max(1e-12);
                *x = [old[0] + left * way[0], floor, old[2] + left * way[1]];
            }
        }
    }

    /// Adds up what the springs do to each mass during a step: force × time.
    ///
    /// Implicit Euler also needs to know how the forces change when all masses move on for the time
    /// `ahead` with their current velocity.
    fn collect_impulses(&mut self, step: f64, ahead: f64) {
        self.impulses.clear();
        self.impulses.resize(self.positions.len(), [0.0; 3]);
        for spring in &self.springs {
            let [a, b] = spring.ends;
            let (n, length) = span(&self.positions, spring.ends);
            let motion = sub(self.velocities[b], self.velocities[a]);
            let speed = dot(motion, n);
            // Sideways, only a stretched spring pulls back.
            let taut = (1.0 - spring.rest / length.max(1e-12)).max(0.0);
            let stretch = length - spring.rest + ahead * (1.0 - taut) * speed;
            let along = step * (spring.stiffness * stretch + spring.damping * speed);
            let across = step * spring.stiffness * ahead * taut;
            for k in 0..3 {
                let pull = along * n[k] + across * motion[k];
                self.impulses[a][k] += pull;
                self.impulses[b][k] -= pull;
            }
        }
    }

    fn apply_impulses(&mut self, step: f64) {
        let targets = self.velocities.iter_mut().zip(&self.impulses);
        for ((v, impulse), w) in targets.zip(&self.inverse_masses) {
            if *w > 0.0 {
                add_scaled(v, *impulse, *w);
                add_scaled(v, self.gravity, step);
            }
        }
    }

    fn advance_positions(&mut self, step: f64) {
        for (x, v) in self.positions.iter_mut().zip(&self.velocities) {
            add_scaled(x, *v, step);
        }
    }

    /// Solves (M + h D + h² K) Δv = h (f − h K v), where M holds the masses, and K and D tell how
    /// the forces change with place and velocity (Baraff and Witkin, 1998).
    fn step_implicit(&mut self, step: f64) -> usize {
        self.collect_impulses(step, step);
        self.links.clear();
        self.links.extend(self.springs.iter().map(|spring| {
            let (direction, length) = span(&self.positions, spring.ends);
            let stiff = step * step * spring.stiffness;
            Link {
                ends: spring.ends,
                direction,
                along: stiff + step * spring.damping,
                across: stiff * (1.0 - spring.rest / length.max(1e-12)).max(0.0),
            }
        }));
        for (impulse, w) in self.impulses.iter_mut().zip(&self.inverse_masses) {
            if *w > 0.0 {
                add_scaled(impulse, self.gravity, step / w);
            } else {
                *impulse = [0.0; 3];
            }
        }
        let iterations = self
            .solver
            .solve(&self.links, &self.inverse_masses, &self.impulses);
        for (v, change) in self.velocities.iter_mut().zip(&self.solver.solution) {
            add_scaled(v, *change, 1.0);
        }
        self.advance_positions(step);
        iterations + 1
    }

    /// Moves the masses as if there were no springs, and then corrects the length of one spring
    /// after the other (Macklin, Müller, Chentanez, 2016).
    ///
    /// It goes over the springs forward and then back. One direction alone would treat the first
    /// and the last spring of a mass differently, and that lets a block of stiff springs shake
    /// harder and harder. There and back, the corrections are symmetric, and the shaking dies out.
    ///
    /// The floor corrects the masses as well, before and after each round over the springs. If it came
    /// only after the step, nothing would hold the lowest masses in the meantime.
    fn step_xpbd(&mut self, step: f64) {
        self.before.clone_from(&self.positions);
        for ((x, v), w) in
            (self.positions.iter_mut().zip(&mut self.velocities)).zip(&self.inverse_masses)
        {
            if *w > 0.0 {
                add_scaled(v, self.gravity, step);
            }
            add_scaled(x, *v, step);
        }
        self.pulls.clear();
        self.pulls.resize(self.springs.len(), 0.0);
        self.push_out();
        for i in 0..self.springs.len() {
            self.correct(i, step);
        }
        self.push_out();
        for i in (0..self.springs.len()).rev() {
            self.correct(i, step);
        }
        self.push_out();
        for ((v, x), old) in (self.velocities.iter_mut().zip(&self.positions)).zip(&self.before) {
            *v = sub(*x, *old).map(|d| d / step);
        }
    }

    /// Moves both ends of a spring until it fits, for XPBD.
    #[inline]
    fn correct(&mut self, i: usize, step: f64) {
        let spring = &self.springs[i];
        let [a, b] = spring.ends;
        let (wa, wb) = (self.inverse_masses[a], self.inverse_masses[b]);
        let (n, length) = span(&self.positions, spring.ends);
        let moved = sub(
            sub(self.positions[b], self.before[b]),
            sub(self.positions[a], self.before[a]),
        );
        // The usual formula divides by the stiffness. Here everything is multiplied with
        // stiffness × h², so a spring without stiffness is fine, too.
        let (k, c) = (step * step * spring.stiffness, step * spring.damping);
        let missing = k * (length - spring.rest) + c * dot(n, moved) - self.pulls[i];
        let pull = missing / (1.0 + (k + c) * (wa + wb));
        self.pulls[i] += pull;
        add_scaled(&mut self.positions[a], n, wa * pull);
        add_scaled(&mut self.positions[b], n, -wb * pull);
    }

    /// Kinetic energy, plus the energy in the springs, plus the energy of the height.
    #[must_use]
    pub fn energy(&self) -> f64 {
        let masses = self.positions.iter().zip(&self.velocities);
        let motion: f64 = masses
            .zip(&self.inverse_masses)
            .filter(|(_, w)| **w > 0.0)
            .map(|((x, v), w)| (0.5 * dot(*v, *v) - dot(self.gravity, *x)) / w)
            .sum();
        let stored = |s: &Spring| {
            let stretch = span(&self.positions, s.ends).1 - s.rest;
            0.5 * s.stiffness * stretch * stretch
        };
        motion + self.springs.iter().map(stored).sum::<f64>()
    }

    /// The largest time step at which symplectic Euler is stable near the current shape.
    ///
    /// The fastest way in which the net can swing decides. A few hundred products with the
    /// stiffness matrix find it, because each product enlarges the fastest swing the most.
    #[must_use]
    pub fn step_limit(&self) -> f64 {
        let links = |part: fn(&Spring) -> f64| -> Vec<Link> {
            let link = |spring: &Spring| {
                let (direction, length) = span(&self.positions, spring.ends);
                let taut = (1.0 - spring.rest / length.max(1e-12)).max(0.0);
                Link {
                    ends: spring.ends,
                    direction,
                    along: part(spring),
                    across: part(spring) * taut,
                }
            };
            self.springs.iter().map(link).collect()
        };
        let (stiff, damped) = (links(|s| s.stiffness), links(|s| s.damping));
        let count = self.positions.len();
        // Neighbors that move in opposite directions are close to the fastest swing.
        let start = |i: usize| {
            let sign = if i.is_multiple_of(2) { 1.0 } else { -1.0 };
            [sign, 0.5 + 0.1 * (i % 7) as f64, 0.3]
        };
        let mut swing: Vec<[f64; 3]> = (0..count).map(start).collect();
        let mut force = vec![[0.0; 3]; count];
        for _ in 0..300 {
            force.fill([0.0; 3]);
            add_product(&stiff, &swing, &mut force);
            for ((s, f), w) in swing.iter_mut().zip(&force).zip(&self.inverse_masses) {
                *s = f.map(|v| v * w);
            }
            let size = dot_all(&swing, &swing).sqrt();
            if size == 0.0 {
                return f64::INFINITY;
            }
            swing.iter_mut().flatten().for_each(|v| *v /= size);
        }
        // This swing behaves like one mass on one spring.
        let mut along = |links: &[Link]| {
            force.fill([0.0; 3]);
            add_product(links, &swing, &mut force);
            dot_all(&swing, &force)
        };
        let whole = Oscillator {
            stiffness: along(&stiff),
            damping: along(&damped),
            mass: (swing.iter().zip(&self.inverse_masses))
                .filter(|(_, w)| **w > 0.0)
                .map(|(s, w)| dot(*s, *s) / w)
                .sum(),
        };
        whole.step_limit(Method::SymplecticEuler)
    }
}

/// Adds the matrix of the springs times `x` to `out`, spring by spring. Nobody has to store the
/// matrix, which would be almost empty.
fn add_product(links: &[Link], x: &[[f64; 3]], out: &mut [[f64; 3]]) {
    for link in links {
        let [a, b] = link.ends;
        let d = sub(x[a], x[b]);
        let n = link.direction;
        let along = (link.along - link.across) * dot(d, n);
        for k in 0..3 {
            let part = along * n[k] + link.across * d[k];
            out[a][k] += part;
            out[b][k] -= part;
        }
    }
}

impl ConjugateGradients {
    /// Solves (M + springs) x = `target` and returns the number of steps.
    ///
    /// Each step walks along one direction to the lowest error, and the next direction does not
    /// spoil what the earlier ones reached (Hestenes and Stiefel, 1952). Masses that are held have
    /// a target of 0, and they stay there.
    fn solve(&mut self, links: &[Link], inverse_masses: &[f64], target: &[[f64; 3]]) -> usize {
        const TOLERANCE: f64 = 1e-6;
        self.solution.clear();
        self.solution.resize(target.len(), [0.0; 3]);
        self.product.resize(target.len(), [0.0; 3]);
        self.residual.clear();
        self.residual.extend_from_slice(target);
        self.direction.clear();
        self.direction.extend_from_slice(target);
        let mut error = dot_all(target, target);
        let enough = error * TOLERANCE * TOLERANCE;
        let limit = 3 * target.len();
        for iteration in 0..limit {
            if error <= enough {
                return iteration;
            }
            self.product.fill([0.0; 3]);
            add_product(links, &self.direction, &mut self.product);
            for ((out, d), w) in (self.product.iter_mut().zip(&self.direction)).zip(inverse_masses)
            {
                if *w > 0.0 {
                    add_scaled(out, *d, 1.0 / w);
                } else {
                    *out = [0.0; 3];
                }
            }
            let length = error / dot_all(&self.direction, &self.product);
            for i in 0..target.len() {
                add_scaled(&mut self.solution[i], self.direction[i], length);
                add_scaled(&mut self.residual[i], self.product[i], -length);
            }
            let left = dot_all(&self.residual, &self.residual);
            let keep = left / error;
            for (d, r) in self.direction.iter_mut().zip(&self.residual) {
                for k in 0..3 {
                    d[k] = r[k] + keep * d[k];
                }
            }
            error = left;
        }
        limit
    }
}
