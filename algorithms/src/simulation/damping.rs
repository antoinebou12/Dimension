//! Ways to calm a body that wobbles, and what each of them does to the rest of its motion.
//!
//! [`drag`] slows every mass down by itself, as if the body moved through honey. The wobble stops,
//! but so does the flight. A [`NeighborDamper`] only looks at how differently two neighbors move,
//! and lets them exchange an impulse: what one of them gets, the other one loses. So the body as a
//! whole flies on as if nothing had happened. [`Motion`] splits a motion into these parts.
//!
//! Li, Liu and Kavan, *Laplacian Damping for Projective Dynamics*, 2018, use the same idea with a
//! system of equations for each step. Here, each step is one pass over the links, which needs a
//! short enough time step.

use super::springs::{SpringNet, add_scaled, dot, span, sub};

/// Slows all masses down as if they moved through a thick liquid.
///
/// A mass loses the part `rate` of its speed in each second. The result is exact, so it does not
/// depend on how many steps make up a second.
///
/// # Examples
///
/// ```
/// use algorithms::simulation::damping::drag;
///
/// let mut velocities = [[2.0, 0.0, 0.0]];
/// drag(&mut velocities, 0.5, 1.0);
/// assert_eq!(velocities[0][0], 2.0 * (-0.5_f64).exp());
/// ```
pub fn drag(velocities: &mut [[f64; 3]], rate: f64, step: f64) {
    let left = (-rate * step).exp();
    velocities.iter_mut().flatten().for_each(|v| *v *= left);
}

/// Two masses that feel how differently they move.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Link {
    /// The numbers of the two masses.
    pub ends: [usize; 2],
    /// Force for each meter per second between the two masses. Never negative.
    pub strength: f64,
}

/// Lets neighbors even out their velocities.
///
/// The change of a velocity is the sum of the differences to its neighbors. This sum is the
/// Laplacian of the graph that the links form, so the method is called Laplacian damping. It is the
/// same rule as for heat: a velocity spreads over the body, and none of it gets lost.
///
/// # Examples
///
/// ```
/// use algorithms::simulation::damping::{Link, NeighborDamper};
///
/// // Two masses of 1 kg, and only the first one moves.
/// let mut damper = NeighborDamper::new(vec![Link { ends: [0, 1], strength: 2.0 }]);
/// let mut velocities = [[1.0, 0.0, 0.0], [0.0; 3]];
/// damper.even_out(&mut velocities, &[1.0, 1.0], 0.25);
/// assert_eq!(velocities, [[0.5, 0.0, 0.0], [0.5, 0.0, 0.0]]);
/// ```
#[derive(Debug, Clone, Default)]
pub struct NeighborDamper {
    /// The pairs of neighbors. Their order does not matter.
    pub links: Vec<Link>,
    /// Memory that the steps use again and again.
    impulses: Vec<[f64; 3]>,
}

impl NeighborDamper {
    /// A damper with these links.
    #[must_use]
    pub fn new(links: Vec<Link>) -> Self {
        Self {
            links,
            impulses: Vec::new(),
        }
    }

    /// Links the two ends of each spring.
    #[must_use]
    pub fn along_springs(net: &SpringNet, strength: f64) -> Self {
        let link = |ends| Link { ends, strength };
        Self::new(net.springs.iter().map(|s| link(s.ends)).collect())
    }

    /// The longest time step for which a pass surely takes energy away instead of adding some.
    ///
    /// It is the time in which a mass would take over the mean velocity of its neighbors completely,
    /// for the mass where this goes fastest. The fastest pattern of the whole graph is at most twice
    /// as fast. So it changes its sign after a longer step, but never grows.
    #[must_use]
    pub fn step_limit(&self, inverse_masses: &[f64]) -> f64 {
        let mut rates = vec![0.0; inverse_masses.len()];
        for Link { ends, strength } in &self.links {
            for &end in ends {
                rates[end] += strength * inverse_masses[end];
            }
        }
        1.0 / rates.iter().fold(0.0, |most: f64, rate| most.max(*rate))
    }

    /// Lets neighbors exchange the difference of their velocities during a time step.
    ///
    /// This keeps the momentum. A body that turns also has neighbors with different velocities, so
    /// its spin gets slower.
    ///
    /// # Panics
    ///
    /// If a link has a mass that does not exist.
    pub fn even_out(&mut self, velocities: &mut [[f64; 3]], inverse_masses: &[f64], step: f64) {
        self.exchange(velocities, inverse_masses, step, |_, difference| difference);
    }

    /// Like [`NeighborDamper::even_out`], but two neighbors only exchange the part of the
    /// difference along the line between them, which makes this line longer or shorter.
    ///
    /// This keeps the momentum and the spin, because nothing pushes sideways.
    ///
    /// # Panics
    ///
    /// If a link has a mass that does not exist.
    pub fn even_out_lengths(
        &mut self,
        positions: &[[f64; 3]],
        velocities: &mut [[f64; 3]],
        inverse_masses: &[f64],
        step: f64,
    ) {
        self.exchange(velocities, inverse_masses, step, |ends, difference| {
            let (along, _) = span(positions, ends);
            along.map(|n| n * dot(along, difference))
        });
    }

    /// Gives the ends of each link opposite impulses. `part` picks what they feel of the difference
    /// between their velocities.
    fn exchange(
        &mut self,
        velocities: &mut [[f64; 3]],
        inverse_masses: &[f64],
        step: f64,
        part: impl Fn([usize; 2], [f64; 3]) -> [f64; 3],
    ) {
        self.impulses.clear();
        self.impulses.resize(velocities.len(), [0.0; 3]);
        // All links look at the old velocities, so their order does not matter.
        for link in &self.links {
            let [a, b] = link.ends;
            let felt = part(link.ends, sub(velocities[b], velocities[a]));
            add_scaled(&mut self.impulses[a], felt, step * link.strength);
            add_scaled(&mut self.impulses[b], felt, -step * link.strength);
        }
        for ((v, impulse), w) in velocities
            .iter_mut()
            .zip(&self.impulses)
            .zip(inverse_masses)
        {
            add_scaled(v, *impulse, *w);
        }
    }

    /// Energy that [`NeighborDamper::even_out`] takes away in each second, for a short time step.
    #[must_use]
    pub fn loss(&self, velocities: &[[f64; 3]]) -> f64 {
        let lost = |link: &Link| {
            let difference = sub(velocities[link.ends[1]], velocities[link.ends[0]]);
            link.strength * dot(difference, difference)
        };
        self.links.iter().map(lost).sum()
    }

    /// The rate with which [`drag`] takes as much energy out of the wobble as this damper does now.
    #[must_use]
    pub fn matching_drag(&self, velocities: &[[f64; 3]], motion: &Motion) -> f64 {
        if motion.wobble > 0.0 {
            // Energy goes with the square of the speed, so it fades twice as fast.
            0.5 * self.loss(velocities) / motion.wobble
        } else {
            0.0
        }
    }
}

/// What a body does as a whole, and what is left for its parts.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Motion {
    /// Mass of the whole body.
    pub mass: f64,
    /// Center of mass.
    pub center: [f64; 3],
    /// Velocity of the center of mass.
    pub velocity: [f64; 3],
    /// Angular momentum around the center of mass.
    pub spin: [f64; 3],
    /// Kinetic energy that is left for somebody who flies along with the center of mass. A spin is a
    /// part of it.
    pub wobble: f64,
}

impl Motion {
    /// Measures the masses that can move. An inverse mass of 0 stands for one that is held.
    #[must_use]
    pub fn of(positions: &[[f64; 3]], velocities: &[[f64; 3]], inverse_masses: &[f64]) -> Self {
        let masses = || {
            let all = positions.iter().zip(velocities).zip(inverse_masses);
            all.filter(|(_, w)| **w > 0.0)
                .map(|((x, v), w)| (*x, *v, 1.0 / w))
        };
        let mut motion = Self::default();
        for (x, v, mass) in masses() {
            motion.mass += mass;
            add_scaled(&mut motion.center, x, mass);
            add_scaled(&mut motion.velocity, v, mass);
        }
        if motion.mass == 0.0 {
            return motion;
        }
        motion.center = motion.center.map(|x| x / motion.mass);
        motion.velocity = motion.velocity.map(|v| v / motion.mass);
        for (x, v, mass) in masses() {
            let (r, u) = (sub(x, motion.center), sub(v, motion.velocity));
            let turn = [
                r[1] * u[2] - r[2] * u[1],
                r[2] * u[0] - r[0] * u[2],
                r[0] * u[1] - r[1] * u[0],
            ];
            add_scaled(&mut motion.spin, turn, mass);
            motion.wobble += 0.5 * mass * dot(u, u);
        }
        motion
    }
}
