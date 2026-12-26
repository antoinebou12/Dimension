//! Path of a charged particle in an electric and a magnetic field, with the method of Boris.
//!
//! A magnetic field only turns the velocity, so it never changes the speed. Most integrators do not
//! know that. With explicit Euler, the particle gets faster and faster. The method of Boris turns
//! the velocity by a real rotation, so the speed stays the same up to rounding. This is why
//! simulations of plasma use it. It needs the fields once per step.

use super::vector::{add, cross, dot, scale};

/// Place and velocity of a particle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Particle {
    /// Place in meters.
    pub place: [f64; 3],
    /// Velocity in meters per second, much less than the speed of light.
    pub velocity: [f64; 3],
}

impl Particle {
    /// One step of time with the method of Boris.
    ///
    /// `fields` gives the electric field in V/m and the magnetic field in T at a place, and
    /// `charge_per_mass` is in C/kg. The electric field gives one half of its push before the
    /// rotation and the other half after it.
    ///
    /// Boris, *Relativistic plasma simulation: optimization of a hybrid code*, 1970.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::fields::boris::Particle;
    ///
    /// // A proton in a strong magnet, ten thousand steps later: still as fast.
    /// let mut proton = Particle { place: [0.0; 3], velocity: [1e5, 0.0, 0.0] };
    /// for _ in 0..10_000 {
    ///     proton.boris_step(9.58e7, 1e-9, |_| ([0.0; 3], [0.0, 0.0, 1.0]));
    /// }
    /// assert!((proton.speed() / 1e5 - 1.0).abs() < 1e-12);
    /// ```
    pub fn boris_step(
        &mut self,
        charge_per_mass: f64,
        step: f64,
        fields: impl Fn([f64; 3]) -> ([f64; 3], [f64; 3]),
    ) {
        self.place = add(self.place, scale(self.velocity, 0.5 * step));
        let (electric, magnetic) = fields(self.place);
        let push = scale(electric, 0.5 * step * charge_per_mass);
        // Half of the turn, as a vector along its axis.
        let turn = scale(magnetic, 0.5 * step * charge_per_mass);

        let before = add(self.velocity, push);
        let halfway = add(before, cross(before, turn));
        let factor = 2.0 / (1.0 + dot(turn, turn));
        let after = add(before, scale(cross(halfway, turn), factor));

        self.velocity = add(after, push);
        self.place = add(self.place, scale(self.velocity, 0.5 * step));
    }

    /// One step of time with explicit Euler, only to compare.
    pub fn euler_step(
        &mut self,
        charge_per_mass: f64,
        step: f64,
        fields: impl Fn([f64; 3]) -> ([f64; 3], [f64; 3]),
    ) {
        let (electric, magnetic) = fields(self.place);
        let force = add(electric, cross(self.velocity, magnetic));
        self.place = add(self.place, scale(self.velocity, step));
        self.velocity = add(self.velocity, scale(force, step * charge_per_mass));
    }

    /// Speed in meters per second.
    #[must_use]
    pub fn speed(&self) -> f64 {
        dot(self.velocity, self.velocity).sqrt()
    }
}
