//! Physics state: particles, rigid bodies, soft bodies, and configuration.

use crate::body::RigidBody;
use crate::fluid::Fluid;
use crate::math_util::{dot, len_sq, mul_add};
use crate::particle::Particle;
use crate::softbody::SoftBody;

/// How the joints between rigid bodies are solved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum RigidBilateralSolver {
    /// Projected Gauss–Seidel: one joint after the other. Weak when a chain of light bodies holds
    /// a heavy one.
    Pgs,
    /// Matrix-free conjugate gradient for all ball joints at once, only with the soft-step solver.
    ConjugateGradient,
    /// Exact factors of the system of all joints. A heavy load does not stretch a light chain.
    #[default]
    Direct,
}

impl RigidBilateralSolver {
    /// All solvers, for menus and tests.
    pub const ALL: [Self; 3] = [Self::Direct, Self::Pgs, Self::ConjugateGradient];

    /// Short lowercase name: `"direct"`, `"pgs"` or `"cg"`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Direct => "direct",
            Self::Pgs => "pgs",
            Self::ConjugateGradient => "cg",
        }
    }

    /// The solver with the given [`name`](Self::name).
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }
}

/// Method that solves joints and contacts of rigid bodies.
///
/// All three work on the same scene and may be switched at any time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum SolverKind {
    /// Impulses with soft contacts and many small substeps, as in Box2D v3. Best all-rounder.
    #[default]
    SoftStep,
    /// Extended position-based dynamics: moves bodies constraint by constraint. Simple and
    /// robust, but weak when heavy bodies rest on light ones.
    Xpbd,
    /// Augmented Vertex Block Descent: solves body by body. Best for heavy loads on light bodies.
    Avbd,
}

impl SolverKind {
    /// All solvers, for menus and tests.
    pub const ALL: [Self; 3] = [Self::SoftStep, Self::Xpbd, Self::Avbd];

    /// Short lowercase name: `"soft-step"`, `"xpbd"` or `"avbd"`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::SoftStep => "soft-step",
            Self::Xpbd => "xpbd",
            Self::Avbd => "avbd",
        }
    }

    /// The solver with the given [`name`](Self::name).
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }
}

/// Method that solves the deformation of soft bodies. All three minimize the same energy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum SoftSolverKind {
    /// Vertex Block Descent: an exact small solve per vertex. Stable at any stiffness.
    #[default]
    Vbd,
    /// Extended position-based dynamics: two constraints per tetrahedron.
    Xpbd,
    /// A small neural network that proposes the steps ([`nedo`](crate::nedo)). Meant for
    /// experiments: give it 8 or more iterations and few substeps.
    Neural,
}

impl SoftSolverKind {
    /// All solvers, for menus and tests.
    pub const ALL: [Self; 3] = [Self::Vbd, Self::Xpbd, Self::Neural];

    /// Short lowercase name: `"vbd"`, `"xpbd"` or `"neural"`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Vbd => "vbd",
            Self::Xpbd => "xpbd",
            Self::Neural => "neural",
        }
    }

    /// The solver with the given [`name`](Self::name).
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }
}

/// Solver configuration. The defaults suit scenes measured in meters, kilograms and seconds.
///
/// Raise `substeps` first when a scene is too soft or too fast; it helps more than extra
/// iterations at the same cost.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PhysicsConfig {
    /// Fixed time step of [`PhysicsWorld::advance`](crate::PhysicsWorld::advance) (seconds).
    pub dt: f32,
    /// Number of substeps per step.
    pub substeps: u32,
    /// Solver iterations per substep.
    pub solver_iterations: u32,
    /// Bias-free passes per substep for rigid bodies. They remove the velocity that the
    /// push-out of overlapping bodies added, so contacts do not gain energy.
    pub stabilization_iterations: u32,
    /// Over-relaxation of particle constraints, in \[1, 2\).
    pub sor_omega: f32,
    /// Bodies slower than this (m/s) for half a second fall asleep. 0 disables sleeping.
    pub sleep_threshold: f32,
    /// Gravity vector applied to all dynamic bodies each substep.
    pub gravity: [f32; 3],
    /// Fraction of linear and angular velocity lost per second.
    pub damping: f32,
    /// Coulomb friction coefficient for contacts (0 = frictionless).
    pub contact_friction: f32,
    /// Restitution coefficient for rigid contacts (0 = inelastic, 1 = perfectly elastic).
    pub contact_restitution: f32,
    /// Rolling friction coefficient for spheres and capsules (0 = none).
    pub contact_rolling_friction: f32,
    /// How joints are solved.
    pub rigid_bilateral_solver: RigidBilateralSolver,
    /// Max iterations for CG when `rigid_bilateral_solver` is `ConjugateGradient`.
    pub cg_max_iter: u32,
    /// Tolerance for CG convergence (squared residual).
    pub cg_tolerance: f32,
    /// Share of the ball-joint error that CG removes per substep (Baumgarte), in \[0, 1\].
    pub constraint_gamma: f32,
    /// Use Chebyshev acceleration for soft bodies. Pays off with 8 or more iterations.
    pub use_acceleration: bool,
    /// Estimated spectral radius ρ for the Chebyshev acceleration, in \[0, 1).
    pub acceleration_rho: f32,
    /// When true, simulate in the XY plane.
    pub dim2: bool,
    /// Share of last step's impulses reused as the first guess (1 = all, 0 = start from zero).
    pub warmstart_gamma: f32,
    /// AVBD only: remove leftover position error in one extra iteration after the velocities
    /// were computed, so that it adds no energy.
    pub post_stabilize: bool,
    /// How rigid bodies are solved. Set it with [`with_solver`](Self::with_solver) to also get
    /// fitting substep and iteration counts.
    pub solver: SolverKind,
    /// How soft bodies are solved.
    pub soft_solver: SoftSolverKind,
    /// AVBD: how fast the penalty of a violated constraint grows (β in the paper).
    pub avbd_penalty: f32,
    /// Extra distance at which contacts are created ahead of touching.
    pub contact_margin: f32,
    /// Largest distance a contact may push bodies apart in one substep. 0 = no extra limit.
    pub contact_max_correction: f32,
}

impl Default for PhysicsConfig {
    fn default() -> Self {
        Self {
            dt: 1.0 / 60.0,
            substeps: 4,
            solver_iterations: 2,
            stabilization_iterations: 1,
            sor_omega: 1.0,
            sleep_threshold: 0.05,
            gravity: [0.0, -9.81, 0.0],
            damping: 0.0,
            contact_friction: 0.5,
            contact_restitution: 0.1,
            contact_rolling_friction: 0.02,
            rigid_bilateral_solver: RigidBilateralSolver::default(),
            cg_max_iter: 50,
            cg_tolerance: 1e-12,
            constraint_gamma: 0.3,
            use_acceleration: false,
            acceleration_rho: 0.5,
            dim2: false,
            warmstart_gamma: 1.0,
            post_stabilize: true,
            solver: SolverKind::default(),
            soft_solver: SoftSolverKind::default(),
            avbd_penalty: 1e5,
            contact_margin: 0.01,
            contact_max_correction: 0.0,
        }
    }
}

impl PhysicsConfig {
    /// Selects a solver together with the substeps and iterations that suit it.
    #[must_use]
    pub fn with_solver(mut self, solver: SolverKind) -> Self {
        self.solver = solver;
        (self.substeps, self.solver_iterations) = match solver {
            SolverKind::SoftStep => (4, 2),
            SolverKind::Xpbd => (10, 2),
            // Each sweep passes a force on by about one body: 12 hold a tower of 10 boxes, 24 one of 15.
            SolverKind::Avbd => (2, 24),
        };
        self
    }

    /// Gravity, without its z component in 2D mode.
    #[must_use]
    pub fn gravity_vector(&self) -> [f32; 3] {
        let [x, y, z] = self.gravity;
        [x, y, if self.dim2 { 0.0 } else { z }]
    }
}

/// Aggregated physics state: all bodies and solver config.
///
/// Constraints are held separately in the integrator so that the state
/// remains serializable and easy to snapshot.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PhysicsState {
    /// Point-mass particles (also serves as soft body vertices).
    pub particles: Vec<Particle>,
    /// Rigid bodies with orientation and inertia.
    pub rigid_bodies: Vec<RigidBody>,
    /// Soft bodies (tetrahedral mesh referencing particles).
    pub soft_bodies: Vec<SoftBody>,
    /// Fluids (consecutive particles that keep a constant density).
    #[cfg_attr(feature = "serde", serde(default))]
    pub fluids: Vec<Fluid>,
    /// Configuration (dt, substeps, gravity, etc.).
    pub config: PhysicsConfig,
}

impl PhysicsState {
    /// Creates an empty state with default config.
    #[must_use]
    pub fn new() -> Self {
        Self {
            particles: Vec::new(),
            rigid_bodies: Vec::new(),
            soft_bodies: Vec::new(),
            fluids: Vec::new(),
            config: PhysicsConfig::default(),
        }
    }

    /// Creates state with the given particles and default config.
    #[must_use]
    pub fn with_particles(particles: Vec<Particle>) -> Self {
        Self {
            particles,
            rigid_bodies: Vec::new(),
            soft_bodies: Vec::new(),
            fluids: Vec::new(),
            config: PhysicsConfig::default(),
        }
    }

    /// Returns the number of particles.
    #[must_use]
    pub fn num_particles(&self) -> usize {
        self.particles.len()
    }

    /// Returns the number of rigid bodies.
    #[must_use]
    pub fn num_rigid_bodies(&self) -> usize {
        self.rigid_bodies.len()
    }

    /// Returns the number of soft bodies.
    #[must_use]
    pub fn num_soft_bodies(&self) -> usize {
        self.soft_bodies.len()
    }

    /// Add a rigid body and return its index.
    pub fn add_rigid_body(&mut self, body: RigidBody) -> usize {
        let idx = self.rigid_bodies.len();
        self.rigid_bodies.push(body);
        idx
    }

    /// Kinetic energy of all particles and rigid bodies.
    #[must_use]
    pub fn kinetic_energy(&self) -> f32 {
        let particles = self.particles.iter().filter(|p| !p.is_kinematic());
        particles
            .map(|p| 0.5 * len_sq(p.v) / p.inv_mass)
            .chain(self.rigid_bodies.iter().map(RigidBody::kinetic_energy))
            .sum()
    }

    /// Gravitational energy of all particles and rigid bodies, zero at the origin.
    #[must_use]
    pub fn potential_energy(&self) -> f32 {
        let particles = self.particles.iter().map(|p| (p.x, p.inv_mass));
        particles
            .chain(self.rigid_bodies.iter().map(|b| (b.x, b.inv_mass)))
            .filter(|(_, w)| *w > 0.0)
            .map(|(x, w)| -dot(self.config.gravity, x) / w)
            .sum()
    }

    /// Total linear momentum of all particles and rigid bodies.
    #[must_use]
    pub fn linear_momentum(&self) -> [f32; 3] {
        let particles = self.particles.iter().map(|p| (p.v, p.inv_mass));
        particles
            .chain(self.rigid_bodies.iter().map(|b| (b.v, b.inv_mass)))
            .filter(|(_, w)| *w > 0.0)
            .fold([0.0; 3], |sum, (v, w)| mul_add(sum, v, 1.0 / w))
    }

    /// Wakes every rigid body, for example after changing gravity.
    pub fn wake_all(&mut self) {
        self.rigid_bodies.iter_mut().for_each(RigidBody::wake);
    }

    /// Add a soft body whose vertices are already in `self.particles`.
    pub fn add_soft_body(&mut self, body: SoftBody) -> usize {
        let idx = self.soft_bodies.len();
        self.soft_bodies.push(body);
        idx
    }
}

impl Default for PhysicsState {
    fn default() -> Self {
        Self::new()
    }
}
