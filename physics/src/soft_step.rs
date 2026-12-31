//! One implicit time step of a soft body, solved iteration by iteration.
//!
//! Every soft-body solver here answers the same question: which positions `x` minimize
//!
//! ```text
//! E(x) = Σ m/(2h²) |x − y|² + Σ V Ψ(F)
//! ```
//!
//! the *incremental potential* of implicit Euler, where `y` is where the vertices would go
//! without elastic forces? [`SoftStep`] lets you watch a solver work on it.

use std::cmp::Ordering;

use crate::math_util::{V3, add, cross, dot, len_sq, mul_add, sub};
use crate::nedo::{Nedo, NedoTrace};
use crate::neohookean::solve_neohookean_tet;
use crate::particle::Particle;
use crate::softbody::SoftBody;
use crate::state::SoftSolverKind;
use crate::vbd::SoftSolver;

/// Relative error of an energy, which is a sum over all tetrahedra.
const ROUNDING: f32 = 1e-6;

/// Solver memory of one soft body.
#[derive(Debug)]
pub(crate) struct SoftMemory {
    vbd: SoftSolver,
    /// XPBD multipliers of each tetrahedron: shape and volume.
    multipliers: Vec<[f32; 2]>,
    /// Pairs of vertices that share an edge, for the damping.
    edges: Vec<[usize; 2]>,
    /// Triangles that the air meets, found on first use.
    skin: Vec<[usize; 3]>,
    /// Created on first use.
    neural: Option<Box<NeuralMemory>>,
}

/// The network and what it has to know about contacts.
#[derive(Clone, Debug)]
pub(crate) struct NeuralMemory {
    nedo: Nedo,
    /// Positions before and after the last step of the network in this substep.
    last_step: Vec<(V3, V3)>,
    /// How far contacts have pushed each vertex in this substep.
    push: Vec<V3>,
    /// Whether the last step was the first one of this substep.
    first: bool,
    /// The tetrahedra differ a lot in size, as they do after a cut.
    uneven: bool,
    /// Guesses that made things worse and were replaced.
    rejected: usize,
}

/// Whether some tetrahedra have less than a tenth of the volume of the largest one.
fn is_uneven(body: &SoftBody) -> bool {
    let volumes = body.mesh.rest_volumes.iter().copied();
    volumes.clone().fold(f32::MAX, f32::min) < 0.1 * volumes.fold(0.0, f32::max)
}

impl NeuralMemory {
    fn new(body: &SoftBody) -> Self {
        Self {
            nedo: Nedo::new(body.num_vertices, &body.mesh.tets),
            last_step: Vec::new(),
            push: vec![[0.0; 3]; body.num_vertices],
            first: true,
            uneven: is_uneven(body),
            rejected: 0,
        }
    }

    fn step(&mut self, particles: &[Particle], mut gradient: Vec<V3>, x: &mut [V3]) {
        // Whatever moved a vertex since the last step was a contact.
        for (i, (before, after)) in self.last_step.iter().enumerate() {
            self.nedo.set_last_update(i, sub(x[i], *before));
            let moved = sub(x[i], *after);
            // The first step of a substep still relies on the contacts of the previous one.
            self.push[i] = if self.first {
                moved
            } else {
                add(self.push[i], moved)
            };
        }
        self.first = self.last_step.is_empty();
        // A force that presses against a contact is balanced by it. Without removing it, the
        // network would see an unsolved force forever and never shorten its steps.
        for (g, push) in gradient.iter_mut().zip(&self.push) {
            let size = len_sq(*push);
            let pressing = dot(*g, *push);
            if size > 0.0 && pressing > 0.0 {
                *g = mul_add(*g, *push, -pressing / size);
            }
        }
        let free: Vec<bool> = particles.iter().map(|p| p.inv_mass > 0.0).collect();
        let steps = self.nedo.propose(&gradient, &free);
        self.last_step.clear();
        for (x, step) in x.iter_mut().zip(steps) {
            let before = *x;
            *x = add(before, step);
            self.last_step.push((before, *x));
        }
    }

    /// Tells the network that another solver went on from its last step and ended at `x`.
    fn continued(&mut self, x: &[V3]) {
        for ((_, after), x) in self.last_step.iter_mut().zip(x) {
            *after = *x;
        }
    }

    /// Tells the network that its last step was replaced by another one, which ended at `x`.
    fn replace_step(&mut self, x: &[V3]) {
        self.rejected += 1;
        self.continued(x);
        let steps = self.last_step.iter().map(|(before, x)| sub(*x, *before));
        self.nedo.follow(steps.collect());
    }
}

impl SoftMemory {
    pub fn new(body: &SoftBody) -> Self {
        let corners = [[0, 1], [0, 2], [0, 3], [1, 2], [1, 3], [2, 3]];
        let tets = body.mesh.tets.iter();
        let mut edges: Vec<[usize; 2]> = tets
            .flat_map(|t| corners.map(|[j, k]| [t[j].min(t[k]), t[j].max(t[k])]))
            .collect();
        edges.sort_unstable();
        edges.dedup();
        Self {
            vbd: SoftSolver::new(body),
            multipliers: Vec::new(),
            edges,
            skin: Vec::new(),
            neural: None,
        }
    }

    pub fn neural(&self) -> Option<NeuralMemory> {
        self.neural.as_deref().cloned()
    }

    pub fn with_neural(body: &SoftBody, neural: Option<NeuralMemory>) -> Self {
        Self {
            neural: neural.map(Box::new),
            ..Self::new(body)
        }
    }

    pub fn fits(&self, body: &SoftBody) -> bool {
        self.vbd.fits(body)
    }

    /// Prepares for a new substep.
    pub fn begin(&mut self, body: &SoftBody) {
        self.multipliers.clear();
        self.multipliers.resize(body.mesh.tets.len(), [0.0; 2]);
        if let Some(neural) = &mut self.neural {
            neural.last_step.clear();
        }
    }

    /// Calms vibrations: the ends of each edge lose some of the speed along the edge.
    ///
    /// Each pair of pushes is equal, opposite and in line, so the momentum and the spin of the
    /// body stay the same.
    pub fn damp(&self, body: &SoftBody, particles: &mut [Particle], h: f32) {
        if body.damping <= 0.0 {
            return;
        }
        let share = 1.0 - (-body.damping * h).exp();
        for &[i, j] in &self.edges {
            let (a, b) = (&particles[i], &particles[j]);
            let edge = sub(b.x, a.x);
            let weight = (a.inv_mass + b.inv_mass) * len_sq(edge);
            if weight > 0.0 {
                let push = share * dot(sub(b.v, a.v), edge) / weight;
                let (wa, wb) = (a.inv_mass, b.inv_mass);
                particles[i].v = mul_add(particles[i].v, edge, push * wa);
                particles[j].v = mul_add(particles[j].v, edge, -push * wb);
            }
        }
    }

    /// The air takes speed from the surface where it moves across itself.
    pub fn brake(&mut self, body: &SoftBody, particles: &mut [Particle], h: f32) {
        if body.drag <= 0.0 {
            return;
        }
        if self.skin.is_empty() {
            self.skin = body.mesh.surface();
        }
        let mut normals = vec![[0.0; 3]; particles.len()];
        for t in &self.skin {
            let [a, b, c] = t.map(|i| particles[i].x);
            let normal = cross(sub(b, a), sub(c, a));
            for &i in t {
                normals[i] = add(normals[i], normal);
            }
        }
        for (p, normal) in particles.iter_mut().zip(normals) {
            let size = len_sq(normal).sqrt();
            if size > 0.0 && !p.is_kinematic() {
                let speed = dot(p.v, normal) / size;
                let rate = h * body.drag * (1.0 + speed.abs());
                p.v = mul_add(p.v, normal, -speed * rate / (1.0 + rate) / size);
            }
        }
    }

    /// One iteration. The slices hold this body's vertices only.
    pub fn iterate(
        &mut self,
        kind: SoftSolverKind,
        body: &SoftBody,
        particles: &[Particle],
        goal: &[V3],
        x: &mut [V3],
        h: f32,
    ) {
        match kind {
            SoftSolverKind::Vbd => self.vbd.sweep(body, particles, goal, x, h),
            SoftSolverKind::Xpbd => {
                let mesh = &body.mesh;
                for (t, l) in self.multipliers.iter_mut().enumerate() {
                    let [shape, volume] = l;
                    solve_neohookean_tet(
                        particles,
                        x,
                        &mesh.tets[t],
                        &mesh.dm_inv[t],
                        body.mu,
                        body.lambda,
                        mesh.rest_volumes[t],
                        h * h,
                        shape,
                        volume,
                    );
                }
            }
            SoftSolverKind::Neural => {
                let before = self.vbd.energy(body, particles, goal, x, h);
                let start = x.to_vec();
                let gradient = self.vbd.gradient(body, particles, goal, x, h);
                let neural = self
                    .neural
                    .get_or_insert_with(|| Box::new(NeuralMemory::new(body)));
                neural.step(particles, gradient, x);
                // The network promises nothing, least of all in contacts, which it never saw in
                // training. A step that raises the energy is replaced by one that cannot.
                let after = self.vbd.energy(body, particles, goal, x, h);
                let limit = before + ROUNDING * before.abs();
                if after.partial_cmp(&limit).is_none_or(Ordering::is_gt) {
                    x.copy_from_slice(&start);
                    self.vbd.sweep(body, particles, goal, x, h);
                    neural.replace_step(x);
                } else if neural.uneven {
                    // The network learned on even meshes. On splinters it leaves errors that hardly
                    // count in the energy of the whole body, but that throw single vertices.
                    self.vbd.sweep(body, particles, goal, x, h);
                    neural.continued(x);
                }
            }
        }
    }
}

/// One implicit Euler step of one soft body, without contacts.
///
/// # Examples
///
/// ```
/// use physics::{PhysicsWorld, SoftSolverKind, SoftStep};
///
/// let mut world = PhysicsWorld::new();
/// world.add_soft_box([0.0; 3], [2, 2, 2], 0.2, 1000.0, 1e5, 0.3);
/// world.state.particles[0].x[1] -= 0.1; // Pull a corner.
/// let mut step = SoftStep::new(&world.state, 0, 1.0 / 60.0);
/// let before = step.residual();
/// for _ in 0..20 {
///     step.iterate(SoftSolverKind::Vbd);
/// }
/// assert!(step.residual() < 1e-2 * before);
/// ```
#[derive(Debug)]
pub struct SoftStep {
    body: SoftBody,
    particles: Vec<Particle>,
    goal: Vec<V3>,
    x: Vec<V3>,
    h: f32,
    memory: SoftMemory,
}

impl SoftStep {
    /// Prepares a step of length `h` for soft body `index`, starting from the current positions.
    ///
    /// # Panics
    ///
    /// Panics if there is no such soft body.
    #[must_use]
    pub fn new(state: &crate::PhysicsState, index: usize, h: f32) -> Self {
        let body = state.soft_bodies[index].clone();
        let range = body.particle_offset..body.particle_offset + body.num_vertices;
        let particles = state.particles[range].to_vec();
        let gravity = state.config.gravity_vector();
        let goal = particles
            .iter()
            .map(|p| {
                let fall = if p.is_kinematic() { 0.0 } else { h * h };
                std::array::from_fn(|k| p.x[k] + h * p.v[k] + fall * gravity[k])
            })
            .collect();
        let mut memory = SoftMemory::new(&body);
        memory.begin(&body);
        Self {
            x: particles.iter().map(|p| p.x).collect(),
            goal,
            h,
            memory,
            particles,
            body,
        }
    }

    /// Runs one iteration of the given solver.
    ///
    /// XPBD measures inertia from its starting point, so it has to start at the goal positions.
    /// The first iteration takes care of that; do not switch to XPBD in the middle of a step.
    pub fn iterate(&mut self, kind: SoftSolverKind) {
        let untouched = self.memory.multipliers.iter().all(|m| *m == [0.0; 2]);
        if kind == SoftSolverKind::Xpbd && untouched {
            self.x.clone_from(&self.goal);
        }
        self.memory.iterate(
            kind,
            &self.body,
            &self.particles,
            &self.goal,
            &mut self.x,
            self.h,
        );
    }

    /// Moves every free vertex by `−rate · gradient / stiffness of its inertia`: plain descent.
    pub fn descend(&mut self, rate: f32) {
        let gradient = self.gradient();
        for ((x, g), p) in self.x.iter_mut().zip(gradient).zip(&self.particles) {
            let step = -rate * p.inv_mass * self.h * self.h;
            *x = mul_add(*x, g, step);
        }
    }

    /// Current positions.
    #[must_use]
    pub fn positions(&self) -> &[[f32; 3]] {
        &self.x
    }

    /// Gradient of the energy, zero at fixed vertices. Its negative is the net force.
    #[must_use]
    pub fn gradient(&mut self) -> Vec<[f32; 3]> {
        self.memory
            .vbd
            .gradient(&self.body, &self.particles, &self.goal, &self.x, self.h)
    }

    /// Size of the gradient: 0 means the step is solved exactly.
    #[must_use]
    pub fn residual(&mut self) -> f32 {
        self.gradient()
            .iter()
            .map(|g| len_sq(*g))
            .sum::<f32>()
            .sqrt()
    }

    /// Value of the incremental potential, relative to an undeformed body at its goal.
    #[must_use]
    pub fn energy(&mut self) -> f32 {
        self.memory
            .vbd
            .energy(&self.body, &self.particles, &self.goal, &self.x, self.h)
    }

    /// What the neural solver would do next, with all its intermediate values.
    ///
    /// Does not change the positions or the memory of the network.
    #[must_use]
    pub fn neural_trace(&mut self) -> NedoTrace {
        let gradient = self.gradient();
        let free: Vec<bool> = self.particles.iter().map(|p| !p.is_kinematic()).collect();
        match &self.memory.neural {
            Some(memory) => memory.nedo.evaluate(&gradient, &free),
            None => Nedo::new(free.len(), &self.body.mesh.tets).evaluate(&gradient, &free),
        }
    }

    /// How many guesses of the neural solver raised the energy and were replaced by a VBD sweep.
    #[must_use]
    pub fn neural_rejected(&self) -> usize {
        self.memory.neural.as_ref().map_or(0, |n| n.rejected)
    }

    /// Step length per axis that the neural solver used last, if it ran.
    #[must_use]
    pub fn neural_step_length(&self) -> Option<[f32; 3]> {
        self.memory.neural.as_ref().map(|n| n.nedo.step_length())
    }
}
