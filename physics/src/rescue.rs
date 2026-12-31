//! Puts back what a step has lost: bodies and particles whose place or speed is no number any more.
//!
//! Without it, one of them would spread to everything that it touches, and the whole scene would
//! stop for good.

use crate::integration::XpbdIntegrator;
use crate::math_util::V3;
use crate::state::PhysicsState;

/// What the last step has put back to where it was before, at rest.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rescued {
    /// Indices of rigid bodies.
    pub bodies: Vec<usize>,
    /// Indices of particles, which soft bodies and liquids are made of.
    pub particles: Vec<usize>,
}

impl Rescued {
    /// Whether everything was fine.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.bodies.is_empty() && self.particles.is_empty()
    }
}

/// Where everything was the last time that it had a place.
#[derive(Clone, Debug, Default)]
pub(crate) struct Places {
    bodies: Vec<(V3, [f32; 4])>,
    particles: Vec<V3>,
}

fn fine(numbers: &[f32]) -> bool {
    numbers.iter().all(|n| n.is_finite())
}

impl Places {
    pub fn note(&mut self, state: &PhysicsState) {
        self.bodies
            .resize(state.rigid_bodies.len(), ([0.0; 3], [1.0, 0.0, 0.0, 0.0]));
        for (place, b) in self.bodies.iter_mut().zip(&state.rigid_bodies) {
            if fine(&b.x) && fine(&b.q) {
                *place = (b.x, b.q);
            }
        }
        self.particles.resize(state.particles.len(), [0.0; 3]);
        for (place, p) in self.particles.iter_mut().zip(&state.particles) {
            if fine(&p.x) {
                *place = p.x;
            }
        }
    }

    pub fn restore(&self, state: &mut PhysicsState, solver: &mut XpbdIntegrator) -> Rescued {
        let mut rescued = Rescued::default();
        for (i, (b, (x, q))) in state.rigid_bodies.iter_mut().zip(&self.bodies).enumerate() {
            if !(fine(&b.x) && fine(&b.q) && fine(&b.v) && fine(&b.omega)) {
                (b.x, b.q, b.v, b.omega) = (*x, *q, [0.0; 3], [0.0; 3]);
                rescued.bodies.push(i);
            }
        }
        for (i, (p, x)) in state.particles.iter_mut().zip(&self.particles).enumerate() {
            if !(fine(&p.x) && fine(&p.v)) {
                (p.x, p.v) = (*x, [0.0; 3]);
                rescued.particles.push(i);
            }
        }
        if !rescued.is_empty() {
            solver.forget();
        }
        rescued
    }
}
