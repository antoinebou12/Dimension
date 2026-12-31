//! [`PhysicsWorld`]: the simplest way to run a simulation.

use crate::body::{CollisionShape, RigidBody};
use crate::body_constraint::{
    PositionalConstraint, RevoluteConstraint, RigidMotorConstraint, RigidSpringConstraint,
};
use crate::buoyancy::Water;
use crate::events::{Events, Hit};
use crate::fluid::Fluid;
use crate::integration::{Integrator, XpbdIntegrator};
use crate::joint::{Joint, JointKind, Spring};
use crate::math_util::{V3, len, mul_add, rotate_inv, sub};
use crate::particle::Particle;
use crate::pipeline::{CollisionPipeline, collide};
use crate::rescue::{Places, Rescued};
use crate::rigid_solver::{RigidConstraints, capture_rest_poses};
use crate::softbody::SoftBody;
use crate::state::PhysicsState;
use crate::tet::TetMesh;
use collision::{HeightField, TriangleMesh};
use std::sync::Arc;

/// Most steps [`PhysicsWorld::advance`] takes at once, so a slow frame cannot cause slower ones.
const MAX_STEPS_PER_CALL: u32 = 4;

/// Collision radius of soft-body vertices per edge length. A vertex that meets the middle of a
/// square of four vertices is 0.707 edges away from each, so two radii must exceed that.
pub(crate) const VERTEX_RADIUS: f32 = 0.36;

/// First thing a ray hits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RayHit {
    /// Index of the body.
    pub body: usize,
    /// Distance along the ray, in multiples of the direction's length.
    pub distance: f32,
    /// World-space point of the hit.
    pub point: [f32; 3],
}

/// A simulation with collision detection built in.
///
/// Bodies are referred to by index. All positions, anchors and axes are in world space.
///
/// # Examples
///
/// ```
/// use physics::PhysicsWorld;
///
/// let mut world = PhysicsWorld::new();
/// world.add_ground(0.0);
/// let ball = world.add_sphere([0.0, 3.0, 0.0], 0.5, 1.0);
/// for _ in 0..180 {
///     world.step(1.0 / 60.0);
/// }
/// let height = world.state.rigid_bodies[ball].x[1];
/// assert!((height - 0.5).abs() < 0.01);
/// ```
#[derive(Default)]
pub struct PhysicsWorld {
    /// Bodies, particles and settings.
    pub state: PhysicsState,
    /// Joints and the contacts of the last step.
    pub integrator: XpbdIntegrator,
    /// Contact detection.
    pub pipeline: CollisionPipeline,
    /// What happened in the last step.
    pub events: Events,
    /// Water that carries rigid bodies.
    pub water: Option<Water>,
    pub(crate) leftover: f32,
    places: Places,
    rescued: Rescued,
}

impl PhysicsWorld {
    /// Creates an empty world with the default settings.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a body and returns its index.
    pub fn add_body(&mut self, body: RigidBody) -> usize {
        self.state.add_rigid_body(body)
    }

    /// Adds an infinite horizontal floor at the given height.
    pub fn add_ground(&mut self, height: f32) -> usize {
        let floor = RigidBody::kinematic([0.0, height, 0.0], CollisionShape::HalfSpace);
        self.add_body(floor)
    }

    /// Adds a fixed terrain. Everything below its surface is solid.
    pub fn add_terrain(&mut self, position: [f32; 3], field: HeightField) -> usize {
        let shape = CollisionShape::HeightField(Arc::new(field));
        self.add_body(RigidBody::kinematic(position, shape))
    }

    /// Adds a ball. A mass of 0 makes it fixed.
    pub fn add_sphere(&mut self, position: [f32; 3], radius: f32, mass: f32) -> usize {
        self.add_body(RigidBody::new(
            position,
            mass,
            CollisionShape::Sphere { radius },
        ))
    }

    /// Adds a box. A mass of 0 makes it fixed.
    pub fn add_box(&mut self, position: [f32; 3], half_extents: [f32; 3], mass: f32) -> usize {
        self.add_body(RigidBody::new(
            position,
            mass,
            CollisionShape::Box { half_extents },
        ))
    }

    /// Adds an upright capsule. A mass of 0 makes it fixed.
    pub fn add_capsule(
        &mut self,
        position: [f32; 3],
        radius: f32,
        half_height: f32,
        mass: f32,
    ) -> usize {
        self.add_body(RigidBody::new(
            position,
            mass,
            CollisionShape::Capsule {
                radius,
                half_height,
            },
        ))
    }

    /// Adds an upright cylinder with its center of mass at `position`. With two different radii it
    /// is a cut cone. A mass of 0 makes it fixed.
    pub fn add_cylinder(
        &mut self,
        position: [f32; 3],
        [bottom, top]: [f32; 2],
        half_height: f32,
        mass: f32,
    ) -> usize {
        let shape = CollisionShape::Cylinder {
            half_height,
            bottom,
            top,
        };
        self.add_body(RigidBody::new(position, mass, shape))
    }

    /// Adds fixed triangles whose outside is where their corners run counter-clockwise.
    ///
    /// Returns `None` if an index has no vertex or no triangle has an area.
    pub fn add_ground_mesh(
        &mut self,
        positions: &[[f32; 3]],
        triangles: &[[u32; 3]],
    ) -> Option<usize> {
        let mesh = TriangleMesh::new(positions.to_vec(), triangles.to_vec())?;
        let shape = CollisionShape::Mesh(Arc::new(mesh));
        Some(self.add_body(RigidBody::kinematic([0.0; 3], shape)))
    }

    /// Adds a body made from a closed mesh with outward faces and a density in kg/m³.
    ///
    /// Returns `None` if the mesh is flat, inside out or empty; see [`RigidBody::from_mesh`].
    pub fn add_mesh(
        &mut self,
        positions: &[[f32; 3]],
        triangles: &[[u32; 3]],
        density: f32,
    ) -> Option<usize> {
        let body = RigidBody::from_mesh(positions, triangles, density)?;
        Some(self.add_body(body))
    }

    /// Adds a soft block of `cells` cubes with edge length `spacing`, centered on `position`.
    ///
    /// `density` is in kg/m³, `young` (stiffness) in Pa, `poisson` below 0.5. Against everything
    /// but other soft bodies, the vertices collide as balls that nothing small can slip between.
    pub fn add_soft_box(
        &mut self,
        position: [f32; 3],
        cells: [usize; 3],
        spacing: f32,
        density: f32,
        young: f32,
        poisson: f32,
    ) -> usize {
        let (mut vertices, mesh) = TetMesh::cube(cells[0], cells[1], cells[2], spacing);
        let corner: V3 = std::array::from_fn(|i| position[i] - 0.5 * cells[i] as f32 * spacing);
        for v in &mut vertices {
            *v = mul_add(corner, *v, 1.0);
        }
        let radius = VERTEX_RADIUS * spacing;
        self.add_soft_mesh(&vertices, mesh, radius, density, young, poisson)
    }

    /// Adds a soft body of any shape, with its vertices at places in the world.
    ///
    /// Against everything but soft bodies, the vertices collide as balls with this `radius`. About
    /// half the length of an edge is good. The other numbers are as in
    /// [`add_soft_box`](Self::add_soft_box).
    ///
    /// # Examples
    ///
    /// ```
    /// use physics::{PhysicsWorld, TetMesh};
    ///
    /// // A C made of jelly. Its two arms feel each other when they bend together.
    /// let (points, mesh) = TetMesh::cells([4, 5, 2], 0.1, |[x, y, _]| x == 0 || y == 0 || y == 4);
    /// let mut world = PhysicsWorld::new();
    /// let body = world.add_soft_mesh(&points, mesh, 0.05, 1000.0, 2e4, 0.3);
    /// world.state.soft_bodies[body].self_collision = true;
    /// ```
    pub fn add_soft_mesh(
        &mut self,
        vertices: &[[f32; 3]],
        mesh: TetMesh,
        radius: f32,
        density: f32,
        young: f32,
        poisson: f32,
    ) -> usize {
        let offset = self.state.particles.len();
        let masses = mesh.lumped_masses(vertices.len(), density);
        let points = vertices.iter().zip(&masses);
        let points = points.map(|(v, m)| Particle::new(*v, 1.0 / m).with_radius(radius));
        self.state.particles.extend(points);
        let body = SoftBody::from_youngs(offset, vertices.len(), mesh, young, poisson);
        self.state.add_soft_body(body)
    }

    /// Adds a block of liquid with `count` particles per axis, centered on `position`.
    ///
    /// `spacing` is the distance between particles and `density` is in kg/m³ (water: 1000).
    pub fn add_fluid_box(
        &mut self,
        position: [f32; 3],
        count: [usize; 3],
        spacing: f32,
        density: f32,
    ) -> usize {
        let offset = self.state.particles.len();
        let inv_mass = 1.0 / (density * spacing.powi(3));
        for i in 0..count.iter().product() {
            let cell = [
                i % count[0],
                i / count[0] % count[1],
                i / count[0] / count[1],
            ];
            let x = std::array::from_fn(|k| {
                position[k] + spacing * (cell[k] as f32 - 0.5 * (count[k] as f32 - 1.0))
            });
            let particle = Particle::new(x, inv_mass).with_radius(0.5 * spacing);
            self.state.particles.push(particle);
        }
        let number = self.state.particles.len() - offset;
        self.state.fluids.push(Fluid::new(offset, number, spacing));
        self.state.fluids.len() - 1
    }

    /// Adds a floor and four walls: an open box around `center` with the given inner size.
    ///
    /// The floor is at `center[1] − half_extents[1]`. Returns the index of the floor; the walls
    /// at −x, +x, −z and +z follow it.
    pub fn add_container(&mut self, center: [f32; 3], half_extents: [f32; 3]) -> usize {
        let [x, y, z] = half_extents;
        let floor = self.add_ground(center[1] - y);
        // Quarter turns that point the upper side of a half-space into the box.
        let s = std::f32::consts::FRAC_1_SQRT_2;
        let walls = [
            ([-x, 0.0, 0.0], [s, 0.0, 0.0, -s]),
            ([x, 0.0, 0.0], [s, 0.0, 0.0, s]),
            ([0.0, 0.0, -z], [s, s, 0.0, 0.0]),
            ([0.0, 0.0, z], [s, -s, 0.0, 0.0]),
        ];
        for (offset, q) in walls {
            let at = std::array::from_fn(|k| center[k] + offset[k]);
            let wall = RigidBody::kinematic(at, CollisionShape::HalfSpace);
            self.add_body(wall.with_orientation(q));
        }
        floor
    }

    /// Joins two bodies at a point, like a shoulder. They no longer collide with each other.
    pub fn add_ball_joint(&mut self, a: usize, b: usize, anchor: [f32; 3]) -> usize {
        let [r_a, r_b] = self.anchors(a, b, anchor);
        let joints = &mut self.integrator.positional_constraints;
        joints.push(PositionalConstraint::new(a, b, r_a, r_b, 0.0));
        joints.len() - 1
    }

    /// Joins two bodies along an axis, like a door. They no longer collide with each other.
    pub fn add_hinge(&mut self, a: usize, b: usize, anchor: [f32; 3], axis: [f32; 3]) -> usize {
        let [r_a, r_b] = self.anchors(a, b, anchor);
        let local = rotate_inv(&self.state.rigid_bodies[a].q, axis);
        let joints = &mut self.integrator.revolute_constraints;
        joints.push(RevoluteConstraint::new(a, b, r_a, r_b, local, 0.0, 0.0));
        joints.len() - 1
    }

    /// Glues two bodies together in their current pose.
    pub fn add_weld(&mut self, a: usize, b: usize, anchor: [f32; 3]) -> usize {
        let index = self.add_hinge(a, b, anchor, [0.0, 1.0, 0.0]);
        let joint = &mut self.integrator.revolute_constraints[index];
        *joint = joint.clone().locked();
        index
    }

    /// Spins body `a` relative to body `b` about an axis.
    pub fn add_motor(
        &mut self,
        a: usize,
        b: usize,
        axis: [f32; 3],
        speed: f32,
        max_torque: f32,
    ) -> usize {
        let local = rotate_inv(&self.state.rigid_bodies[a].q, axis);
        let motors = &mut self.integrator.rigid_motors;
        motors.push(RigidMotorConstraint::new(a, b, local, speed, max_torque));
        motors.len() - 1
    }

    /// Connects two world-space points of two bodies with a spring at its rest length.
    pub fn add_spring(
        &mut self,
        a: usize,
        b: usize,
        anchor_a: [f32; 3],
        anchor_b: [f32; 3],
        stiffness: f32,
        damping: f32,
    ) -> usize {
        let bodies = &self.state.rigid_bodies;
        let (r_a, r_b) = (bodies[a].to_local(anchor_a), bodies[b].to_local(anchor_b));
        let spring = RigidSpringConstraint::new(a, b, r_a, r_b, 1.0 / stiffness, -1.0);
        let springs = &mut self.integrator.rigid_springs;
        springs.push(spring.with_damping(damping));
        springs.len() - 1
    }

    /// Starts a joint between two bodies: `at` a point, with a main axis, both in world space.
    ///
    /// It holds them together in every way until its methods free some axes. Then hand it to
    /// [`add_joint`](Self::add_joint).
    #[must_use]
    pub fn joint(&self, a: usize, b: usize, at: [f32; 3], axis: [f32; 3]) -> Joint {
        Joint::new(&self.state.rigid_bodies, a, b, at, axis)
    }

    /// Adds a joint. Its bodies no longer collide with each other.
    pub fn add_joint(&mut self, joint: Joint) -> usize {
        self.pipeline.ignore_pair(joint.body_a, joint.body_b);
        self.integrator.joints.push(joint);
        self.integrator.joints.len() - 1
    }

    /// The joints made with [`add_joint`](Self::add_joint).
    #[must_use]
    pub fn joints(&self) -> &[Joint] {
        &self.integrator.joints
    }

    /// Changes a joint and wakes its bodies.
    pub fn joint_mut(&mut self, index: usize) -> &mut Joint {
        let joint = &mut self.integrator.joints[index];
        for i in [joint.body_a, joint.body_b] {
            self.state.rigid_bodies[i].wake();
        }
        joint
    }

    /// Ties a point of A to a point of B so that they stay between two distances, like a rope or a
    /// rod. With a spring, the ends are soft.
    pub fn add_rope(
        &mut self,
        [a, b]: [usize; 2],
        [on_a, on_b]: [[f32; 3]; 2],
        range: [f32; 2],
        spring: Option<Spring>,
    ) -> usize {
        let mut joint = self.joint(a, b, on_a, sub(on_a, on_b));
        joint.frame_b.at = self.state.rigid_bodies[b].to_local(on_b);
        joint.kind = JointKind::Distance { range, spring };
        self.integrator.joints.push(joint);
        self.integrator.joints.len() - 1
    }

    /// Hangs two bodies on one rope that runs over two fixed points.
    ///
    /// With a `ratio` of 2, the rope is doubled on the side of B, which halves its way.
    pub fn add_pulley(
        &mut self,
        [a, b]: [usize; 2],
        [on_a, on_b]: [[f32; 3]; 2],
        [over_a, over_b]: [[f32; 3]; 2],
        ratio: f32,
    ) -> usize {
        let mut joint = self.joint(a, b, on_a, [0.0, 1.0, 0.0]);
        joint.frame_b.at = self.state.rigid_bodies[b].to_local(on_b);
        joint.kind = JointKind::Pulley {
            over_a,
            over_b,
            ratio,
            length: len(sub(on_a, over_a)) + ratio * len(sub(on_b, over_b)),
        };
        self.integrator.joints.push(joint);
        self.integrator.joints.len() - 1
    }

    /// Meshes two wheels that turn about fixed axes. A turn of A turns B by `−ratio`: the number of
    /// teeth of A over that of B.
    pub fn add_gear(
        &mut self,
        [a, b]: [usize; 2],
        [axis_a, axis_b]: [[f32; 3]; 2],
        ratio: f32,
    ) -> usize {
        self.add_meshing([a, b], [axis_a, axis_b], JointKind::Gear { ratio })
    }

    /// Lets the pinion A, which turns about a fixed axis, move the rack B along `way`.
    ///
    /// A turn by 1 rad moves the rack by `radius`.
    pub fn add_rack(
        &mut self,
        [pinion, rack]: [usize; 2],
        axis: [f32; 3],
        way: [f32; 3],
        radius: f32,
    ) -> usize {
        self.add_meshing([pinion, rack], [axis, way], JointKind::Rack { radius })
    }

    fn add_meshing(&mut self, [a, b]: [usize; 2], axes: [V3; 2], kind: JointKind) -> usize {
        let at = self.state.rigid_bodies[a].x;
        let mut joint = self.joint(a, b, at, axes[0]);
        joint.frame_b = self.joint(a, b, at, axes[1]).frame_b;
        joint.kind = kind;
        self.add_joint(joint)
    }

    /// Adds an invisible fixed point to hang joints on. Nothing collides with it or finds it.
    pub fn add_anchor(&mut self, at: [f32; 3]) -> usize {
        let mut body = RigidBody::kinematic(at, CollisionShape::Sphere { radius: 1e-3 });
        (body.groups, body.collides_with) = (0, 0);
        self.add_body(body)
    }

    /// Takes the present pose as the rest pose of all joints and springs that have none yet.
    ///
    /// The first step does the same. Call it if you move the bodies before that.
    pub fn hold_rest_pose(&mut self) {
        let i = &mut self.integrator;
        let mut joints = RigidConstraints {
            balls: &mut [],
            hinges: &mut i.revolute_constraints,
            springs: &mut i.rigid_springs,
            motors: &mut [],
            joints: &mut [],
            contacts: &mut [],
        };
        capture_rest_poses(&mut joints, &self.state.rigid_bodies);
    }

    fn anchors(&mut self, a: usize, b: usize, anchor: V3) -> [V3; 2] {
        self.pipeline.ignore_pair(a, b);
        [a, b].map(|i| self.state.rigid_bodies[i].to_local(anchor))
    }

    /// Finds contacts and advances the world by `dt` seconds.
    pub fn step(&mut self, dt: f32) {
        self.places.note(&self.state);
        let i = &mut self.integrator;
        self.pipeline
            .update_rigid(&self.state, &mut i.rigid_contacts, dt);
        self.pipeline.update_particles(
            &self.state,
            &mut i.particle_contacts,
            &mut i.particle_pairs,
            dt,
        );
        self.pipeline
            .update_soft(&self.state, &mut i.soft_contacts, dt);
        if let Some(water) = &mut self.water {
            let gravity = self.state.config.gravity_vector();
            water.carry(&mut self.state.rigid_bodies, gravity, dt);
        }
        self.events
            .before(&self.state.rigid_bodies, &i.rigid_contacts);
        self.integrator.step(&mut self.state, dt);
        self.events.after(
            &self.state,
            &self.integrator.rigid_contacts,
            self.pipeline.sensor_overlaps(),
        );
        self.rescued = self.places.restore(&mut self.state, &mut self.integrator);
        if !self.rescued.is_empty() {
            let fine = |h: &Hit| h.speed.is_finite() && h.impulse.is_finite();
            self.events.hits.retain(fine);
        }
    }

    /// What the last step could not compute. It is back where it was before, at rest.
    #[must_use]
    pub fn rescued(&self) -> &Rescued {
        &self.rescued
    }

    /// Advances by the time that passed since the last call, in fixed steps of `config.dt`.
    ///
    /// Call it once per rendered frame. Fixed steps make the result independent of the frame
    /// rate; the remainder is kept for the next call. Returns the number of steps taken.
    pub fn advance(&mut self, elapsed: f32) -> u32 {
        let dt = self.state.config.dt;
        if dt.is_nan() || dt <= 0.0 || !elapsed.is_finite() {
            return 0;
        }
        self.leftover = (self.leftover + elapsed.max(0.0)).min(dt * MAX_STEPS_PER_CALL as f32);
        let mut steps = 0;
        // Half an ulp of tolerance: 1/60 + 1/60 must count as two steps of 1/60.
        while self.leftover >= dt * 0.999 {
            self.step(dt);
            self.leftover = (self.leftover - dt).max(0.0);
            steps += 1;
        }
        steps
    }

    /// Finds the first body that a ray hits.
    #[must_use]
    pub fn raycast(&self, origin: [f32; 3], direction: [f32; 3]) -> Option<RayHit> {
        let hits = self.state.rigid_bodies.iter().enumerate();
        hits.filter(|(_, b)| !b.sensor)
            .filter_map(|(i, b)| Some((i, b.world_shape().ray_intersect(origin, direction)?)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(body, distance)| RayHit {
                body,
                distance,
                point: mul_add(origin, direction, distance),
            })
    }

    /// Largest gap between the two sides of a ball joint or a hinge, in meters. Without errors it is
    /// 0, so it tells how well the solver holds the joints together.
    #[must_use]
    pub fn joint_error(&self) -> f32 {
        let bodies = &self.state.rigid_bodies;
        let gap = |a: usize, b: usize, r_a, r_b| {
            len(sub(bodies[a].to_world(r_a), bodies[b].to_world(r_b)))
        };
        let balls = self.integrator.positional_constraints.iter();
        let hinges = self.integrator.revolute_constraints.iter();
        balls
            .map(|j| gap(j.body_a, j.body_b, j.r_a, j.r_b))
            .chain(hinges.map(|j| gap(j.body_a, j.body_b, j.r_a, j.r_b)))
            .fold(0.0, f32::max)
    }

    /// The Cholesky factor of all joints in the last step, with
    /// [`RigidBilateralSolver::Direct`](crate::RigidBilateralSolver::Direct): the first column of
    /// each row that is stored, and the rows up to the diagonal, one after the other.
    #[must_use]
    pub fn joint_factor(&self) -> (&[usize], &[f64]) {
        self.integrator.joint_factor()
    }

    /// Deepest overlap between two rigid bodies that may collide, in meters.
    ///
    /// Only pairs that the last step found close to each other count, so it is 0 before the first
    /// step.
    #[must_use]
    pub fn deepest_overlap(&self) -> f32 {
        let pairs = self.pipeline.candidate_pairs().iter();
        pairs
            .filter_map(|&(a, b)| {
                let [a, b] = [a, b].map(|i| self.state.rigid_bodies[i].world_shape());
                collide(&a, &b, 0.0).map(|m| m.depth())
            })
            .fold(0.0, f32::max)
    }
}
