//! Substep solver for particles and soft bodies, including their contacts with rigid bodies.
//!
//! Every substep predicts positions, corrects them, and reads the velocities back from the
//! motion (position-based dynamics). Soft-body vertices are corrected by [`crate::vbd`], loose
//! particles by their [`Constraint`]s, one constraint after the other.

use crate::body::{CollisionShape, RigidBody, WorldShape};
use crate::constraint::Constraint;
use crate::fluid::FluidSolver;
use crate::math_util::{V3, cross, dot, len, len_sq, mat_vec, mul_add, scale, sub, turn};
use crate::particle::Particle;
use crate::rigid_solver::SolverBody;
use crate::soft_contact::{Above, DEPTH, SoftContact, above};
use crate::soft_cut::CutVertex;
use crate::soft_step::{NeuralMemory, SoftMemory};
use crate::state::PhysicsState;
use crate::state::SoftSolverKind;

/// How fast particles that start inside something are moved out, in m/s.
const MAX_SEPARATION_SPEED: f32 = 1.0;
/// The same for two soft bodies, in m/s. A faster push only dents them, and they jump back.
const SOFT_SEPARATION_SPEED: f32 = 0.2;

/// A particle that may touch a rigid body during this step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParticleContact {
    /// Index into `PhysicsState::particles`.
    pub particle: usize,
    /// Index into `PhysicsState::rigid_bodies`.
    pub body: usize,
}

/// Everything that can move a particle.
pub(crate) struct ParticleConstraints<'a> {
    pub constraints: &'a [Box<dyn Constraint>],
    pub contacts: &'a [ParticleContact],
    /// Pairs of particles that may collide with each other.
    pub pairs: &'a [(usize, usize)],
    /// Vertices of soft bodies near a triangle of another one, sorted by vertex.
    pub soft: &'a [SoftContact],
}

/// A vertex of a soft body and the triangle it touches in this substep.
struct Touch {
    vertex: usize,
    triangle: [usize; 3],
    place: Above,
    /// Accumulated push, and the overlap that may stay for now.
    push: f32,
    overlap: f32,
}

/// Reusable memory of the particle solver.
#[derive(Default)]
pub(crate) struct ParticleSolver {
    softs: Vec<SoftMemory>,
    fluids: Vec<FluidSolver>,
    /// Share of the friction that each particle feels. Most fluids slide along everything.
    grip: Vec<f32>,
    predicted: Vec<V3>,
    /// Where each particle would go without any constraint.
    goal: Vec<V3>,
    /// Velocities one substep ago, to estimate the acceleration.
    last_velocity: Vec<V3>,
    /// Positions one and two iterations ago, for the Chebyshev acceleration.
    history: [Vec<V3>; 2],
    /// Particles held by a constraint or contact in this substep.
    held: Vec<bool>,
    /// Accumulated normal push (mass times displacement) of each contact and each pair.
    contact_push: Vec<f32>,
    pair_push: Vec<f32>,
    /// Overlap of each contact and pair that existed before the substep and may stay for now.
    contact_overlap: Vec<f32>,
    pair_overlap: Vec<f32>,
    touches: Vec<Touch>,
    dx: Vec<V3>,
    affecting: Vec<u32>,
}

impl Touch {
    /// The vertex and the three corners, each with its share of the push.
    fn parts(&self) -> [(usize, f32); 4] {
        let ([a, b, c], [u, v, w]) = (self.triangle, self.place.shares);
        [(self.vertex, 1.0), (a, -u), (b, -v), (c, -w)]
    }

    /// How far the two sides move apart per unit of push.
    ///
    /// If only a corner far from the vertex is free, it would have to jump to make up for the
    /// others. So nothing moves by more than ten times the overlap.
    fn weight(&self, particles: &[Particle]) -> f32 {
        let parts = self
            .parts()
            .map(|(k, s)| (s.abs(), s.abs() * particles[k].inv_mass));
        let apart: f32 = parts.iter().map(|(share, moves)| share * moves).sum();
        parts
            .iter()
            .fold(apart, |weight, (_, moves)| weight.max(0.1 * moves))
    }
}

/// What the next step needs to go on as if nothing had happened.
#[derive(Clone, Debug, Default)]
pub(crate) struct ParticleMemory {
    last_velocity: Vec<V3>,
    softs: Vec<Option<NeuralMemory>>,
}

impl ParticleMemory {
    pub fn bytes(&self) -> usize {
        size_of_val(self.last_velocity.as_slice())
    }
}

impl ParticleSolver {
    pub fn memory(&self) -> ParticleMemory {
        ParticleMemory {
            last_velocity: self.last_velocity.clone(),
            softs: self.softs.iter().map(SoftMemory::neural).collect(),
        }
    }

    pub fn from_memory(memory: &ParticleMemory, state: &PhysicsState) -> Self {
        let bodies = state.soft_bodies.iter().zip(&memory.softs);
        let softs = bodies.map(|(body, neural)| SoftMemory::with_neural(body, neural.clone()));
        Self {
            last_velocity: memory.last_velocity.clone(),
            softs: softs.collect(),
            ..Self::default()
        }
    }

    pub fn begin(&mut self, state: &PhysicsState) {
        let n = state.particles.len();
        self.softs.truncate(state.soft_bodies.len());
        for (i, body) in state.soft_bodies.iter().enumerate() {
            match self.softs.get_mut(i) {
                Some(solver) if solver.fits(body) => {}
                Some(solver) => *solver = SoftMemory::new(body),
                None => self.softs.push(SoftMemory::new(body)),
            }
        }
        let known = self.last_velocity.len().min(n);
        self.last_velocity.truncate(n);
        self.last_velocity
            .extend(state.particles[known..].iter().map(|p| p.v));
        self.fluids
            .resize_with(state.fluids.len(), FluidSolver::default);
        self.grip.clear();
        self.grip.resize(n, 1.0);
        for fluid in &state.fluids {
            self.grip[fluid.range()].fill(fluid.grip);
        }
        self.dx.resize(n, [0.0; 3]);
        self.affecting.resize(n, 0);
    }

    /// Follows the new numbers of the particles after soft body `body`, whose vertices were
    /// `range`, was cut.
    pub fn were_cut(&mut self, body: usize, range: std::ops::Range<usize>, origins: &[CutVertex]) {
        self.softs.truncate(body);
        if let Some(old) = self.last_velocity.get(range.clone()) {
            let new: Vec<V3> = origins.iter().map(|v| v.mix(|i| old[i])).collect();
            self.last_velocity.splice(range, new);
        }
    }

    /// Slowly separates particles that already overlap something, before anything moves.
    ///
    /// Velocities are read back from the motion, so removing an old overlap in the main solve
    /// would fling the particle away. Here positions change and velocities do not.
    pub fn separate(
        &mut self,
        state: &mut PhysicsState,
        c: &ParticleConstraints<'_>,
        bodies: &mut [SolverBody],
        h: f32,
    ) {
        let limit = MAX_SEPARATION_SPEED * h;
        self.contact_overlap.clear();
        let mut placed = Placed::default();
        for contact in c.contacts {
            let s = &mut bodies[contact.body];
            let p = &mut state.particles[contact.particle];
            let shape = &state.rigid_bodies[contact.body].shape;
            let (distance, n) = placed.of(contact.body, shape, s).closest(p.x);
            let overlap = (p.radius - distance).max(0.0);
            let weight = p.inv_mass + s.inv_mass;
            let mut left = 0.0;
            if overlap > 0.0 && weight > 0.0 {
                let push = overlap.min(limit);
                p.x = mul_add(p.x, n, push * p.inv_mass / weight);
                if s.inv_mass > 0.0 {
                    s.x = mul_add(s.x, n, -push * s.inv_mass / weight);
                    placed = Placed::default();
                }
                left = overlap - push;
            }
            self.contact_overlap.push(left);
        }
        self.pair_overlap.clear();
        for &(i, j) in c.pairs {
            let (a, b) = (&state.particles[i], &state.particles[j]);
            let d = sub(a.x, b.x);
            let distance = len(d);
            let overlap = (a.radius + b.radius - distance).max(0.0);
            let (wa, wb) = (a.inv_mass, b.inv_mass);
            let mut left = 0.0;
            if overlap > 0.0 && wa + wb > 0.0 && distance > 1e-9 {
                let push = overlap.min(limit) / (distance * (wa + wb));
                state.particles[i].x = mul_add(state.particles[i].x, d, push * wa);
                state.particles[j].x = mul_add(state.particles[j].x, d, -push * wb);
                left = (overlap - limit).max(0.0);
            }
            self.pair_overlap.push(left);
        }
        self.find_touches(&mut state.particles, c.soft, SOFT_SEPARATION_SPEED * h);
    }

    /// Picks the closest triangle for each vertex, and pushes vertices out that are behind it.
    fn find_touches(&mut self, particles: &mut [Particle], soft: &[SoftContact], limit: f32) {
        self.touches.clear();
        for near in soft.chunk_by(|a, b| a.vertex == b.vertex) {
            let vertex = near[0].vertex;
            let p = &particles[vertex];
            let places = near.iter().filter_map(|c| {
                let place = above(p.x, c.triangle.map(|k| particles[k].x))?;
                (place.height > -DEPTH * p.radius).then_some((c.triangle, place))
            });
            let closest = places.min_by(|(_, a), (_, b)| a.height.abs().total_cmp(&b.height.abs()));
            let Some((triangle, place)) = closest else {
                continue;
            };
            let overlap = (-place.height).max(0.0);
            let touch = Touch {
                vertex,
                triangle,
                place,
                push: 0.0,
                overlap: (overlap - limit).max(0.0),
            };
            let weight = touch.weight(particles);
            if weight <= 0.0 {
                continue;
            }
            if overlap > 0.0 {
                let push = scale(place.normal, overlap.min(limit) / weight);
                for (k, share) in touch.parts() {
                    let p = &mut particles[k];
                    p.x = mul_add(p.x, push, share * p.inv_mass);
                }
            }
            self.touches.push(touch);
        }
    }

    fn solve_touches(&mut self, particles: &[Particle], friction: f32) {
        let mut touches = std::mem::take(&mut self.touches);
        for touch in &mut touches {
            let weight = touch.weight(particles);
            let n = touch.place.normal;
            let (mut apart, mut slip) = ([0.0; 3], [0.0; 3]);
            for (k, share) in touch.parts() {
                apart = mul_add(apart, self.predicted[k], share);
                slip = mul_add(slip, sub(self.predicted[k], particles[k].x), share);
            }
            let depth = -dot(apart, n) - touch.overlap;
            let Some(normal) = accumulate(&mut touch.push, depth / weight) else {
                continue;
            };
            let drag = friction_step(slip, n, friction * depth.max(0.0));
            let push = mul_add(scale(n, normal), drag, 1.0 / weight);
            for (k, share) in touch.parts() {
                self.displace(k, push, share * particles[k].inv_mass);
            }
        }
        self.touches = touches;
    }

    /// Advances all particles by one substep of length `h`. `bodies` get pushed back.
    pub fn substep(
        &mut self,
        state: &mut PhysicsState,
        c: &ParticleConstraints<'_>,
        bodies: &mut [SolverBody],
        h: f32,
    ) {
        if state.particles.is_empty() {
            return;
        }
        self.predict(state, h);
        self.contact_push.clear();
        self.contact_push.resize(c.contacts.len(), 0.0);
        self.pair_push.clear();
        self.pair_push.resize(c.pairs.len(), 0.0);
        for (solver, body) in self.softs.iter_mut().zip(&state.soft_bodies) {
            solver.begin(body);
        }
        for (solver, fluid) in self.fluids.iter_mut().zip(&state.fluids) {
            solver.find_neighbors(fluid, &self.predicted[fluid.range()]);
        }
        let config = &state.config;
        let mut omega = 1.0;
        for iteration in 0..config.solver_iterations.max(1) {
            for (solver, body) in self.softs.iter_mut().zip(&state.soft_bodies) {
                let range = body.particle_offset..body.particle_offset + body.num_vertices;
                solver.iterate(
                    config.soft_solver,
                    body,
                    &state.particles[range.clone()],
                    &self.goal[range.clone()],
                    &mut self.predicted[range],
                    h,
                );
            }
            if config.use_acceleration && config.soft_solver == SoftSolverKind::Vbd {
                omega = chebyshev_weight(iteration, config.acceleration_rho, omega);
                self.accelerate(state, omega, iteration);
            }
            for (solver, fluid) in self.fluids.iter_mut().zip(&state.fluids) {
                let range = fluid.range();
                solver.solve_density(
                    fluid,
                    &state.particles[range.clone()],
                    &mut self.predicted[range],
                );
            }
            self.solve_constraints(&state.particles, c.constraints, config.sor_omega);
            self.solve_pairs(&state.particles, c.pairs, config.contact_friction);
            self.solve_touches(&state.particles, config.contact_friction);
            self.solve_contacts(state, c.contacts, bodies, h);
        }

        let keep = 1.0 / (1.0 + h * state.config.damping.max(0.0));
        for (i, p) in state.particles.iter_mut().enumerate() {
            self.last_velocity[i] = p.v;
            if p.is_kinematic() {
                continue;
            }
            let mut next = self.predicted[i];
            if state.config.dim2 {
                next[2] = p.x[2];
            }
            p.v = scale(sub(next, p.x), keep / h);
            p.x = next;
        }
        for (solver, body) in self.softs.iter_mut().zip(&state.soft_bodies) {
            let range = body.particle_offset..body.particle_offset + body.num_vertices;
            let particles = &mut state.particles[range];
            solver.damp(body, particles, h);
            solver.brake(body, particles, h);
        }
        for (solver, fluid) in self.fluids.iter_mut().zip(&mut state.fluids) {
            let range = fluid.range();
            let (particles, x) = (&mut state.particles[range.clone()], &self.predicted[range]);
            solver.apply_viscosity(fluid, particles, x);
            solver.apply_flow(fluid, particles, x, h);
            solver.spread_heat(fluid, h);
        }
    }

    fn predict(&mut self, state: &PhysicsState, h: f32) {
        let gravity = state.config.gravity_vector();
        let strength = len_sq(gravity);
        self.goal.clear();
        self.predicted.clear();
        self.held.clear();
        self.held.resize(state.particles.len(), false);
        for p in &state.particles {
            let drift = mul_add(p.x, p.v, h);
            let fall = if p.is_kinematic() { 0.0 } else { h * h };
            self.goal.push(mul_add(drift, gravity, fall));
        }
        self.predicted.extend_from_slice(&self.goal);

        // Start soft vertices where they probably end up. Gravity counts only as far as the
        // vertex really accelerated in the last substep: a resting body starts at rest and a
        // falling one starts falling, so few sweeps are enough for both.
        // XPBD measures inertia from its starting point, so it always starts at the goal.
        if strength > 0.0 && state.config.soft_solver != SoftSolverKind::Xpbd {
            for body in &state.soft_bodies {
                for i in body.particle_offset..body.particle_offset + body.num_vertices {
                    let p = &state.particles[i];
                    if p.is_kinematic() {
                        continue;
                    }
                    let change = sub(p.v, self.last_velocity[i]);
                    let share = (dot(change, gravity) / (h * strength)).clamp(0.0, 1.0);
                    self.predicted[i] = mul_add(mul_add(p.x, p.v, h), gravity, share * h * h);
                }
            }
        }
    }

    fn solve_constraints(
        &mut self,
        particles: &[Particle],
        constraints: &[Box<dyn Constraint>],
        sor: f32,
    ) {
        for c in constraints {
            c.solve(
                particles,
                &self.predicted,
                &mut self.dx,
                &mut self.affecting,
            );
            // Apply at once, so the next constraint already sees the corrected positions.
            for k in 0..c.num_particles() {
                let i = c.particle_index(k);
                if self.affecting[i] == 0 {
                    continue;
                }
                if particles[i].inv_mass > 0.0 {
                    let share = sor / self.affecting[i] as f32;
                    self.predicted[i] = mul_add(self.predicted[i], self.dx[i], share);
                    self.held[i] = true;
                }
                self.dx[i] = [0.0; 3];
                self.affecting[i] = 0;
            }
        }
    }

    fn solve_pairs(&mut self, particles: &[Particle], pairs: &[(usize, usize)], friction: f32) {
        for (k, &(i, j)) in pairs.iter().enumerate() {
            let (a, b) = (&particles[i], &particles[j]);
            let weight = a.inv_mass + b.inv_mass;
            let d = sub(self.predicted[i], self.predicted[j]);
            let distance = len(d);
            let depth = a.radius + b.radius - self.pair_overlap[k] - distance;
            if weight <= 0.0 || distance < 1e-9 {
                continue;
            }
            let Some(normal) = accumulate(&mut self.pair_push[k], depth / weight) else {
                continue;
            };
            let n = scale(d, 1.0 / distance);
            let slip = sub(sub(self.predicted[i], a.x), sub(self.predicted[j], b.x));
            let friction = self.grip[i].min(self.grip[j]) * friction;
            let drag = friction_step(slip, n, friction * depth.max(0.0));
            let push = mul_add(scale(n, normal), drag, 1.0 / weight);
            self.displace(i, push, a.inv_mass);
            self.displace(j, push, -b.inv_mass);
        }
    }

    /// Moves particle `i` by `push · w` through an outside force.
    ///
    /// The goal moves along. Otherwise the next soft-body sweep would pull the vertex back and
    /// the momentum that the other side received would be lost.
    fn displace(&mut self, i: usize, push: V3, w: f32) {
        self.predicted[i] = mul_add(self.predicted[i], push, w);
        self.goal[i] = mul_add(self.goal[i], push, w);
        self.held[i] = true;
    }

    fn solve_contacts(
        &mut self,
        state: &PhysicsState,
        contacts: &[ParticleContact],
        bodies: &mut [SolverBody],
        h: f32,
    ) {
        let mut placed = Placed::default();
        for (k, contact) in contacts.iter().enumerate() {
            let s = &mut bodies[contact.body];
            let shape = placed.of(contact.body, &state.rigid_bodies[contact.body].shape, s);
            if self.solve_contact(state, k, *contact, shape, s, h) {
                placed = Placed::default();
            }
        }
    }

    /// Pushes a particle out of a rigid body and gives the body the opposite impulse. Returns
    /// whether the body has moved.
    fn solve_contact(
        &mut self,
        state: &PhysicsState,
        index: usize,
        contact: ParticleContact,
        shape: &WorldShape,
        s: &mut SolverBody,
        h: f32,
    ) -> bool {
        let i = contact.particle;
        let (p, body): (&Particle, &RigidBody) =
            (&state.particles[i], &state.rigid_bodies[contact.body]);
        let (distance, n) = shape.closest(self.predicted[i]);
        if !distance.is_finite() {
            return false; // It has left the terrain.
        }
        let depth = p.radius - self.contact_overlap[index] - distance;
        if depth <= 0.0 && self.contact_push[index] <= 0.0 {
            return false;
        }
        let arm = sub(mul_add(self.predicted[i], n, -distance), s.x);
        let weight = p.inv_mass + s.mobility(arm, n);
        if weight <= 0.0 {
            return false;
        }
        // A push takes away the speed towards the surface. If it added some, a drop that slides
        // below a steep wall of a terrain would be shot out of it.
        let slip = sub(sub(self.predicted[i], p.x), scale(s.velocity_at(arm), h));
        let most = MAX_SEPARATION_SPEED * h - dot(slip, n);
        let depth = depth.min(most.max(0.0));
        let Some(normal) = accumulate(&mut self.contact_push[index], depth / weight) else {
            return false;
        };
        let friction = self.grip[i] * state.config.contact_friction * body.friction.max(0.0).sqrt();
        let drag = friction_step(slip, n, friction * depth.max(0.0));
        // Mass times displacement: `w · push` moves the particle, the body gets the rest.
        let push = mul_add(scale(n, normal), drag, 1.0 / weight);
        self.displace(i, push, p.inv_mass);
        let moves = s.inv_mass > 0.0;
        if moves {
            s.push(push, arm, -1.0 / h);
            s.x = mul_add(s.x, push, -s.inv_mass);
            let twist = mat_vec(&s.inv_inertia, cross(arm, push));
            s.q = turn(&s.q, scale(twist, -1.0));
        }
        moves
    }

    /// Chebyshev semi-iteration: extrapolates along the last two iterates.
    fn accelerate(&mut self, state: &PhysicsState, omega: f32, iteration: u32) {
        let [last, before] = &mut self.history;
        if iteration > 0 && omega > 1.0 {
            for body in &state.soft_bodies {
                for i in body.particle_offset..body.particle_offset + body.num_vertices {
                    // Extrapolating a vertex that is in contact would push it into the obstacle.
                    if !self.held[i] && state.particles[i].inv_mass > 0.0 {
                        let step = sub(self.predicted[i], before[i]);
                        self.predicted[i] = mul_add(before[i], step, omega);
                    }
                }
            }
        }
        std::mem::swap(last, before);
        last.clone_from(&self.predicted);
        if iteration == 0 {
            before.clone_from(last);
        }
    }
}

/// The body of the last contact in its place. The contacts of a body follow each other, and most
/// bodies stay where they are.
#[derive(Default)]
struct Placed {
    body: usize,
    shape: Option<WorldShape>,
}

impl Placed {
    fn of(&mut self, body: usize, shape: &CollisionShape, s: &SolverBody) -> &WorldShape {
        if self.body != body {
            (self.body, self.shape) = (body, None);
        }
        let new = || WorldShape::new(shape, s.x, &s.q);
        self.shape.get_or_insert_with(new)
    }
}

/// Weight of iteration `n` (from 0) for a sweep that shrinks the error by `rho`.
fn chebyshev_weight(n: u32, rho: f32, last: f32) -> f32 {
    match n {
        0 => 1.0,
        1 => 2.0 / (2.0 - rho * rho),
        _ => 4.0 / (4.0 - rho * rho * last),
    }
}

/// Adds `change` to a push that may never become negative (contacts do not pull).
///
/// Returns the change that was really applied, or `None` if there is none.
fn accumulate(push: &mut f32, change: f32) -> Option<f32> {
    let old = *push;
    *push = (old + change).max(0.0);
    let applied = *push - old;
    (applied != 0.0).then_some(applied)
}

/// Displacement that undoes the tangential part of `slip`, up to the length `max`.
fn friction_step(slip: V3, n: V3, max: f32) -> V3 {
    let tangential = mul_add(slip, n, -dot(slip, n));
    let size = len(tangential);
    if size <= 1e-12 {
        return [0.0; 3];
    }
    scale(tangential, -(max / size).min(1.0))
}
