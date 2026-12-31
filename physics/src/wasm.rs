//! JavaScript bindings (feature `wasm`).
//!
//! ```js
//! import init, { PhysicsWorld } from "./pkg/physics.js";
//! await init();
//!
//! const world = new PhysicsWorld();
//! world.addGround(0);
//! const crate = world.addBox([0, 3, 0], [0.5, 0.5, 0.5], 1);
//!
//! function frame(now) {
//!   world.advance((now - last) / 1000);
//!   const [x, y, z, qw, qx, qy, qz] = world.transforms().subarray(7 * crate);
//!   // draw it
//! }
//! ```
//!
//! Vectors are arrays of three numbers and quaternions are `[w, x, y, z]`. Methods that return
//! many values pack them into one typed array, which is much faster than one object per body.
//! Invalid input throws an `Error`; it never stops the module.

use std::collections::HashSet;

use crate::body::{CollisionShape, RigidBody};
use crate::fluid::{Fluid, LIQUIDS};
use crate::math_util::{add, dot, mul_add, scale};
use crate::soft_cut::Blade;
use crate::softbody::SoftBody;
use crate::state::{RigidBilateralSolver, SoftSolverKind, SolverKind};
use crate::tet::TetMesh;
use crate::world::VERTEX_RADIUS;
use collision::HeightField;
use wasm_bindgen::prelude::*;

/// Numbers per body in [`PhysicsWorld::transforms`].
const TRANSFORM: usize = 7;

fn vector<const N: usize>(what: &str, v: &[f32]) -> Result<[f32; N], JsError> {
    match <[f32; N]>::try_from(v) {
        Ok(v) if v.iter().all(|c| c.is_finite()) => Ok(v),
        _ => Err(JsError::new(&format!(
            "{what} must be an array of {N} finite numbers, got {v:?}"
        ))),
    }
}

fn counts(what: &str, v: &[u32]) -> Result<[usize; 3], JsError> {
    match <[u32; 3]>::try_from(v) {
        Ok(v) if v.iter().all(|c| (1..=100).contains(c)) => Ok(v.map(|c| c as usize)),
        _ => Err(JsError::new(&format!(
            "{what} must be three numbers from 1 to 100, got {v:?}"
        ))),
    }
}

fn positive(what: &str, v: f32) -> Result<f32, JsError> {
    if v.is_finite() && v > 0.0 {
        return Ok(v);
    }
    Err(JsError::new(&format!("{what} must be positive, got {v}")))
}

/// Corners and triangles of a mesh.
type Mesh<'a> = (&'a [[f32; 3]], &'a [[u32; 3]]);

fn mesh<'a>(positions: &'a [f32], indices: &'a [u32]) -> Result<Mesh<'a>, JsError> {
    let ((points, rest), (triangles, more)) = (positions.as_chunks(), indices.as_chunks());
    if !rest.is_empty() || !more.is_empty() {
        return Err(JsError::new(
            "a mesh needs three numbers per corner and triangle",
        ));
    }
    Ok((points, triangles))
}

fn no_solid() -> JsError {
    JsError::new("the mesh is not a solid: it is flat, inside out or empty")
}

/// A physics world for JavaScript. See the [module documentation](self) for an example.
#[wasm_bindgen]
#[derive(Default)]
pub struct PhysicsWorld {
    inner: crate::PhysicsWorld,
}

impl PhysicsWorld {
    fn piece(
        &self,
        body: usize,
        positions: &[f32],
        indices: &[u32],
        density: f32,
    ) -> Result<RigidBody, JsError> {
        let (points, triangles) = mesh(positions, indices)?;
        let bodies = &self.inner.state.rigid_bodies;
        let whole = bodies
            .get(body)
            .ok_or_else(|| JsError::new(&format!("there is no body {body}")))?;
        whole
            .piece(points, triangles, positive("density", density)?)
            .ok_or_else(no_solid)
    }

    /// The Rust world behind this object.
    #[must_use]
    pub fn inner(&self) -> &crate::PhysicsWorld {
        &self.inner
    }

    /// The Rust world behind this object, for changes.
    pub fn inner_mut(&mut self) -> &mut crate::PhysicsWorld {
        &mut self.inner
    }

    fn body(&mut self, index: usize) -> Result<&mut RigidBody, JsError> {
        let count = self.inner.state.rigid_bodies.len();
        self.inner
            .state
            .rigid_bodies
            .get_mut(index)
            .ok_or_else(|| JsError::new(&format!("body {index} does not exist, there are {count}")))
    }

    fn soft(&self, index: usize) -> Result<&SoftBody, JsError> {
        let bodies = &self.inner.state.soft_bodies;
        let count = bodies.len();
        bodies.get(index).ok_or_else(|| {
            JsError::new(&format!(
                "soft body {index} does not exist, there are {count}"
            ))
        })
    }

    fn fluid(&mut self, index: usize) -> Result<&mut Fluid, JsError> {
        let fluid = self.inner.state.fluids.get_mut(index);
        fluid.ok_or_else(|| JsError::new("no such fluid"))
    }

    fn pair(&mut self, a: usize, b: usize) -> Result<(), JsError> {
        self.body(a)?;
        self.body(b)?;
        if a == b {
            return Err(JsError::new("a joint needs two different bodies"));
        }
        Ok(())
    }
}

#[wasm_bindgen]
impl PhysicsWorld {
    /// Creates an empty world.
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds an infinite floor at the given height. Returns the index of the body.
    #[wasm_bindgen(js_name = addGround)]
    pub fn add_ground(&mut self, height: f32) -> usize {
        self.inner.add_ground(height)
    }

    /// Adds a floor and four invisible walls. Returns the index of the floor.
    #[wasm_bindgen(js_name = addContainer)]
    pub fn add_container(&mut self, center: &[f32], half_size: &[f32]) -> Result<usize, JsError> {
        let (center, half) = (vector("center", center)?, vector("halfSize", half_size)?);
        Ok(self.inner.add_container(center, half))
    }

    /// Adds a box. A mass of 0 makes it fixed.
    #[wasm_bindgen(js_name = addBox)]
    pub fn add_box(
        &mut self,
        position: &[f32],
        half_size: &[f32],
        mass: f32,
    ) -> Result<usize, JsError> {
        let (x, half) = (
            vector("position", position)?,
            vector("halfSize", half_size)?,
        );
        Ok(self.inner.add_box(x, half, mass))
    }

    /// Adds a body made from a closed mesh with outward faces and a density in kg/m³.
    ///
    /// Its position is the center of mass, so draw the vertices relative to that.
    #[wasm_bindgen(js_name = addMesh)]
    pub fn add_mesh(
        &mut self,
        positions: &[f32],
        indices: &[u32],
        density: f32,
    ) -> Result<usize, JsError> {
        let (points, triangles) = mesh(positions, indices)?;
        self.inner
            .add_mesh(points, triangles, positive("density", density)?)
            .ok_or_else(no_solid)
    }

    /// Cuts a piece out of a body and adds it as a new one. It keeps the motion it had.
    ///
    /// The mesh is given relative to the center of mass and the axes of `body`, which stays as it
    /// is. Call [`PhysicsWorld::become_piece`] for the last piece.
    #[wasm_bindgen(js_name = addPiece)]
    pub fn add_piece(
        &mut self,
        body: usize,
        positions: &[f32],
        indices: &[u32],
        density: f32,
    ) -> Result<usize, JsError> {
        let piece = self.piece(body, positions, indices, density)?;
        Ok(self.inner.add_body(piece))
    }

    /// Like [`PhysicsWorld::add_piece`], but the piece takes the place of the body.
    #[wasm_bindgen(js_name = becomePiece)]
    pub fn become_piece(
        &mut self,
        body: usize,
        positions: &[f32],
        indices: &[u32],
        density: f32,
    ) -> Result<(), JsError> {
        let piece = self.piece(body, positions, indices, density)?;
        self.inner.state.rigid_bodies[body] = piece;
        Ok(())
    }

    /// Edges of the convex solid that a body collides as, six numbers per edge, relative to its
    /// center of mass and its axes. Empty for other shapes.
    #[wasm_bindgen(js_name = solidEdges)]
    #[must_use]
    pub fn solid_edges(&self, body: usize) -> Vec<f32> {
        let shape = self.inner.state.rigid_bodies.get(body).map(|b| &b.shape);
        let Some(CollisionShape::Polyhedron(solid)) = shape else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for face in solid.faces() {
            for (k, &p) in face.corners.iter().enumerate() {
                let q = face.corners[(k + 1) % face.corners.len()];
                // Both faces at an edge have it, in opposite directions.
                if p < q {
                    out.extend([p, q].map(|v| solid.vertices()[v as usize]).as_flattened());
                }
            }
        }
        out
    }

    /// Adds a ball. A mass of 0 makes it fixed.
    #[wasm_bindgen(js_name = addSphere)]
    pub fn add_sphere(
        &mut self,
        position: &[f32],
        radius: f32,
        mass: f32,
    ) -> Result<usize, JsError> {
        let x = vector("position", position)?;
        Ok(self.inner.add_sphere(x, positive("radius", radius)?, mass))
    }

    /// Adds an upright capsule. A mass of 0 makes it fixed.
    #[wasm_bindgen(js_name = addCapsule)]
    pub fn add_capsule(
        &mut self,
        position: &[f32],
        radius: f32,
        half_height: f32,
        mass: f32,
    ) -> Result<usize, JsError> {
        let x = vector("position", position)?;
        let radius = positive("radius", radius)?;
        Ok(self.inner.add_capsule(x, radius, half_height, mass))
    }

    /// Adds a soft block. `young` is the stiffness in Pa, `poisson` is below 0.5.
    #[wasm_bindgen(js_name = addSoftBox)]
    pub fn add_soft_box(
        &mut self,
        position: &[f32],
        cells: &[u32],
        spacing: f32,
        density: f32,
        young: f32,
        poisson: f32,
    ) -> Result<usize, JsError> {
        let (x, cells) = (vector("position", position)?, counts("cells", cells)?);
        let spacing = positive("spacing", spacing)?;
        let density = positive("density", density)?;
        let young = positive("young", young)?;
        if !(0.0..0.5).contains(&poisson) {
            return Err(JsError::new("poisson must be at least 0 and below 0.5"));
        }
        Ok(self
            .inner
            .add_soft_box(x, cells, spacing, density, young, poisson))
    }

    /// Like `addSoftBox`, but only with the cells that have a 1 in `filled`. The x axis comes first
    /// there, then y, then z. So you can build letters, rings and stairs.
    #[wasm_bindgen(js_name = addSoftCells)]
    #[allow(clippy::too_many_arguments)] // the same order as `addSoftBox`
    pub fn add_soft_cells(
        &mut self,
        position: &[f32],
        cells: &[u32],
        filled: &[u8],
        spacing: f32,
        density: f32,
        young: f32,
        poisson: f32,
    ) -> Result<usize, JsError> {
        let x: [f32; 3] = vector("position", position)?;
        let cells: [usize; 3] = counts("cells", cells)?;
        let spacing = positive("spacing", spacing)?;
        let density = positive("density", density)?;
        let young = positive("young", young)?;
        if !(0.0..0.5).contains(&poisson) {
            return Err(JsError::new("poisson must be at least 0 and below 0.5"));
        }
        if filled.len() != cells.iter().product::<usize>() || filled.iter().all(|f| *f == 0) {
            return Err(JsError::new(
                "filled needs a number for each cell, and one 1",
            ));
        }
        let (mut points, mesh) = TetMesh::cells(cells, spacing, |[x, y, z]| {
            filled[x + cells[0] * (y + cells[1] * z)] != 0
        });
        for p in &mut points {
            *p = std::array::from_fn(|k| x[k] + p[k] - 0.5 * cells[k] as f32 * spacing);
        }
        let radius = VERTEX_RADIUS * spacing;
        let world = &mut self.inner;
        Ok(world.add_soft_mesh(&points, mesh, radius, density, young, poisson))
    }

    /// Whether a soft body feels itself when it folds. The pieces of a cut inherit it.
    #[wasm_bindgen(js_name = setSoftSelfCollision)]
    pub fn set_soft_self_collision(&mut self, index: usize, on: bool) -> Result<(), JsError> {
        self.soft(index)?;
        self.inner.state.soft_bodies[index].self_collision = on;
        Ok(())
    }

    /// Cuts a soft body along the plane `normal · x = offset`. Returns the numbers of all pieces.
    ///
    /// The largest piece keeps `index`. All particles may get new numbers, so ask again for
    /// `softRange`, `softSurface` and `fluidRange`.
    #[wasm_bindgen(js_name = cutSoftBody)]
    pub fn cut_soft_body(
        &mut self,
        index: usize,
        normal: &[f32],
        offset: f32,
    ) -> Result<Vec<u32>, JsError> {
        let normal = vector("normal", normal)?;
        let pieces = self.inner.cut_soft_body(index, normal, offset)?;
        Ok(pieces.into_iter().map(|i| i as u32).collect())
    }

    /// Cuts a soft body along a blade that may end inside of it. Returns the numbers of all pieces.
    ///
    /// `ends` has four numbers for each end of the blade: a direction and how far the blade
    /// reaches that way. It covers only points with `direction · x <= reach`. If the cut does not
    /// go through, there is one piece. It is still a new mesh, as after `cutSoftBody`.
    #[wasm_bindgen(js_name = cutSoftBodyWith)]
    pub fn cut_soft_body_with(
        &mut self,
        index: usize,
        normal: &[f32],
        offset: f32,
        ends: &[f32],
    ) -> Result<Vec<u32>, JsError> {
        let mut blade = Blade::new(vector("normal", normal)?, offset);
        for end in ends.chunks(4) {
            let [x, y, z, reach] = vector("each end of a blade", end)?;
            blade = blade.until([x, y, z], reach);
        }
        let pieces = self.inner.cut_soft_body_with(index, &blade)?;
        Ok(pieces.into_iter().map(|i| i as u32).collect())
    }

    /// Takes hold of all vertices of a soft body with `normal · x >= offset`, like a clamp.
    ///
    /// They move by `shift` now, and from now on nothing else moves them.
    #[wasm_bindgen(js_name = holdSoftBody)]
    pub fn hold_soft_body(
        &mut self,
        index: usize,
        normal: &[f32],
        offset: f32,
        shift: &[f32],
    ) -> Result<(), JsError> {
        let (normal, shift) = (vector("normal", normal)?, vector("shift", shift)?);
        let body = self.soft(index)?;
        let range = body.particle_offset..body.particle_offset + body.num_vertices;
        let particles = self.inner.state.particles[range].iter_mut();
        for p in particles.filter(|p| dot(normal, p.x) >= offset) {
            (p.inv_mass, p.v) = (0.0, [0.0; 3]);
            p.x = add(p.x, shift);
        }
        Ok(())
    }

    /// Pushes all free vertices of a soft body by `impulse` (in N s) together.
    #[wasm_bindgen(js_name = pushSoftBody)]
    pub fn push_soft_body(&mut self, index: usize, impulse: &[f32]) -> Result<(), JsError> {
        let impulse = vector("impulse", impulse)?;
        let body = self.soft(index)?;
        let range = body.particle_offset..body.particle_offset + body.num_vertices;
        let particles = &mut self.inner.state.particles[range];
        let free = || particles.iter().filter(|p| p.inv_mass > 0.0);
        let mass: f32 = free().map(|p| 1.0 / p.inv_mass).sum();
        for p in particles.iter_mut().filter(|p| p.inv_mass > 0.0) {
            p.v = mul_add(p.v, impulse, 1.0 / mass);
        }
        Ok(())
    }

    /// Adds a block of liquid with `count` particles per axis. Water has a density of 1000.
    #[wasm_bindgen(js_name = addFluidBox)]
    pub fn add_fluid_box(
        &mut self,
        position: &[f32],
        count: &[u32],
        spacing: f32,
        density: f32,
    ) -> Result<usize, JsError> {
        let (x, count) = (vector("position", position)?, counts("count", count)?);
        let spacing = positive("spacing", spacing)?;
        let density = positive("density", density)?;
        Ok(self.inner.add_fluid_box(x, count, spacing, density))
    }

    /// Gives a fluid the thickness of a liquid from [`LIQUIDS`], for example `"honey"`.
    #[wasm_bindgen(js_name = fillFluid)]
    pub fn fill_fluid(&mut self, index: usize, liquid: &str) -> Result<(), JsError> {
        let known = LIQUIDS.iter().find(|l| l.name == liquid);
        let known = known.ok_or_else(|| {
            let names = LIQUIDS.map(|l| l.name).join(", ");
            JsError::new(&format!("liquid must be one of {names}, got {liquid:?}"))
        })?;
        self.fluid(index)?.fill_with(known);
        Ok(())
    }

    /// Share of the difference to the air that a drop at the surface loses in a second.
    #[wasm_bindgen(js_name = setCooling)]
    pub fn set_cooling(&mut self, index: usize, share: f32) -> Result<(), JsError> {
        if !(share.is_finite() && share >= 0.0) {
            return Err(JsError::new("cooling must be zero or a positive number"));
        }
        let heat = self.fluid(index)?.heat.as_mut();
        heat.ok_or_else(|| JsError::new("this fluid has no temperature"))?
            .cooling = share;
        Ok(())
    }

    /// Adds a fixed terrain of `count` corners along x and z, with the heights row after row.
    #[wasm_bindgen(js_name = addTerrain)]
    pub fn add_terrain(
        &mut self,
        position: &[f32],
        count: &[u32],
        spacing: &[f32],
        heights: Vec<f32>,
    ) -> Result<usize, JsError> {
        let (x, spacing) = (vector("position", position)?, vector("spacing", spacing)?);
        let count = <[u32; 2]>::try_from(count).ok();
        let field = count
            .and_then(|count| HeightField::new(count.map(|c| c as usize), spacing, heights))
            .ok_or_else(|| JsError::new("the heights do not fit count and spacing"))?;
        Ok(self.inner.add_terrain(x, field))
    }

    /// Joins two bodies at a point, like a shoulder.
    #[wasm_bindgen(js_name = addBallJoint)]
    pub fn add_ball_joint(&mut self, a: usize, b: usize, anchor: &[f32]) -> Result<usize, JsError> {
        self.pair(a, b)?;
        Ok(self.inner.add_ball_joint(a, b, vector("anchor", anchor)?))
    }

    /// Joins two bodies along an axis, like a door.
    #[wasm_bindgen(js_name = addHinge)]
    pub fn add_hinge(
        &mut self,
        a: usize,
        b: usize,
        anchor: &[f32],
        axis: &[f32],
    ) -> Result<usize, JsError> {
        self.pair(a, b)?;
        let (anchor, axis) = (vector("anchor", anchor)?, vector("axis", axis)?);
        Ok(self.inner.add_hinge(a, b, anchor, axis))
    }

    /// Glues two bodies together in their current pose.
    #[wasm_bindgen(js_name = addWeld)]
    pub fn add_weld(&mut self, a: usize, b: usize, anchor: &[f32]) -> Result<usize, JsError> {
        self.pair(a, b)?;
        Ok(self.inner.add_weld(a, b, vector("anchor", anchor)?))
    }

    /// Spins body `a` relative to body `b` (rad/s), with at most `maxTorque` (N·m).
    #[wasm_bindgen(js_name = addMotor)]
    pub fn add_motor(
        &mut self,
        a: usize,
        b: usize,
        axis: &[f32],
        speed: f32,
        max_torque: f32,
    ) -> Result<usize, JsError> {
        self.pair(a, b)?;
        let axis = vector("axis", axis)?;
        Ok(self.inner.add_motor(a, b, axis, speed, max_torque))
    }

    /// Connects two points of two bodies with a spring at its rest length.
    #[wasm_bindgen(js_name = addSpring)]
    pub fn add_spring(
        &mut self,
        a: usize,
        b: usize,
        anchor_a: &[f32],
        anchor_b: &[f32],
        stiffness: f32,
        damping: f32,
    ) -> Result<usize, JsError> {
        self.pair(a, b)?;
        let (on_a, on_b) = (vector("anchorA", anchor_a)?, vector("anchorB", anchor_b)?);
        let stiffness = positive("stiffness", stiffness)?;
        Ok(self
            .inner
            .add_spring(a, b, on_a, on_b, stiffness, damping.max(0.0)))
    }

    /// Changes the speed of a motor (rad/s) and wakes its bodies.
    #[wasm_bindgen(js_name = setMotorSpeed)]
    pub fn set_motor_speed(&mut self, motor: usize, speed: f32) -> Result<(), JsError> {
        let motors = &mut self.inner.integrator.rigid_motors;
        let motor = motors
            .get_mut(motor)
            .ok_or_else(|| JsError::new("no such motor"))?;
        motor.target_speed = speed;
        let (a, b) = (motor.body_a, motor.body_b);
        self.body(a)?.wake();
        self.body(b)?.wake();
        Ok(())
    }

    /// Turns a body to the quaternion `[w, x, y, z]`.
    #[wasm_bindgen(js_name = setOrientation)]
    pub fn set_orientation(&mut self, body: usize, q: &[f32]) -> Result<(), JsError> {
        let q = vector::<4>("orientation", q)?;
        let body = self.body(body)?;
        *body = body.clone().with_orientation(q);
        body.wake();
        Ok(())
    }

    /// Moves a body to a new place without giving it speed.
    #[wasm_bindgen(js_name = setPosition)]
    pub fn set_position(&mut self, body: usize, position: &[f32]) -> Result<(), JsError> {
        let x = vector("position", position)?;
        let body = self.body(body)?;
        body.x = x;
        body.wake();
        Ok(())
    }

    /// Sets linear (m/s) and angular (rad/s) velocity.
    #[wasm_bindgen(js_name = setVelocity)]
    pub fn set_velocity(
        &mut self,
        body: usize,
        linear: &[f32],
        angular: &[f32],
    ) -> Result<(), JsError> {
        let (v, omega) = (vector("linear", linear)?, vector("angular", angular)?);
        let body = self.body(body)?;
        (body.v, body.omega) = (v, omega);
        body.wake();
        Ok(())
    }

    /// Sets friction and bounciness of one body.
    #[wasm_bindgen(js_name = setMaterial)]
    pub fn set_material(
        &mut self,
        body: usize,
        friction: f32,
        restitution: f32,
    ) -> Result<(), JsError> {
        let body = self.body(body)?;
        (body.friction, body.restitution) = (friction, restitution);
        Ok(())
    }

    /// Hits a body at a point with an impulse (N·s).
    #[wasm_bindgen(js_name = applyImpulse)]
    pub fn apply_impulse(
        &mut self,
        body: usize,
        impulse: &[f32],
        point: &[f32],
    ) -> Result<(), JsError> {
        let (impulse, point) = (vector("impulse", impulse)?, vector("point", point)?);
        self.body(body)?.apply_impulse(impulse, point);
        Ok(())
    }

    /// Rigid-body solver: `"soft-step"`, `"xpbd"` or `"avbd"`.
    ///
    /// Setting it also picks substeps and iterations that suit the solver.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn solver(&self) -> String {
        self.inner.state.config.solver.name().into()
    }

    /// Selects the rigid-body solver.
    #[wasm_bindgen(setter)]
    pub fn set_solver(&mut self, name: &str) -> Result<(), JsError> {
        let kind = SolverKind::from_name(name)
            .ok_or_else(|| JsError::new(&format!("unknown solver {name:?}")))?;
        let config = &mut self.inner.state.config;
        *config = config.clone().with_solver(kind);
        self.inner.state.wake_all();
        Ok(())
    }

    /// How joints are solved: `"direct"` (all at once), `"pgs"` (one after the other) or `"cg"`.
    #[wasm_bindgen(getter, js_name = jointSolver)]
    #[must_use]
    pub fn joint_solver(&self) -> String {
        let kind = self.inner.state.config.rigid_bilateral_solver;
        kind.name().into()
    }

    /// Selects how joints are solved.
    #[wasm_bindgen(setter, js_name = jointSolver)]
    pub fn set_joint_solver(&mut self, name: &str) -> Result<(), JsError> {
        let kind = RigidBilateralSolver::from_name(name)
            .ok_or_else(|| JsError::new(&format!("unknown joint solver {name:?}")))?;
        self.inner.state.config.rigid_bilateral_solver = kind;
        self.inner.state.wake_all();
        Ok(())
    }

    /// Soft-body solver: `"vbd"`, `"xpbd"` or `"neural"`.
    #[wasm_bindgen(getter, js_name = softSolver)]
    #[must_use]
    pub fn soft_solver(&self) -> String {
        self.inner.state.config.soft_solver.name().into()
    }

    /// Selects the soft-body solver.
    #[wasm_bindgen(setter, js_name = softSolver)]
    pub fn set_soft_solver(&mut self, name: &str) -> Result<(), JsError> {
        self.inner.state.config.soft_solver = SoftSolverKind::from_name(name)
            .ok_or_else(|| JsError::new(&format!("unknown soft solver {name:?}")))?;
        Ok(())
    }

    /// Substeps per step.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn substeps(&self) -> u32 {
        self.inner.state.config.substeps
    }

    /// Sets the substeps per step.
    #[wasm_bindgen(setter)]
    pub fn set_substeps(&mut self, count: u32) {
        self.inner.state.config.substeps = count.clamp(1, 100);
    }

    /// Solver iterations per substep.
    #[wasm_bindgen(getter)]
    #[must_use]
    pub fn iterations(&self) -> u32 {
        self.inner.state.config.solver_iterations
    }

    /// Sets the solver iterations per substep.
    #[wasm_bindgen(setter)]
    pub fn set_iterations(&mut self, count: u32) {
        self.inner.state.config.solver_iterations = count.clamp(1, 1000);
    }

    /// Changes gravity (m/s²) and wakes all bodies.
    #[wasm_bindgen(js_name = setGravity)]
    pub fn set_gravity(&mut self, gravity: &[f32]) -> Result<(), JsError> {
        self.inner.state.config.gravity = vector("gravity", gravity)?;
        self.inner.state.wake_all();
        Ok(())
    }

    /// Turns sleeping of resting bodies on or off.
    #[wasm_bindgen(js_name = setSleeping)]
    pub fn set_sleeping(&mut self, enabled: bool) {
        self.inner.state.config.sleep_threshold = if enabled { 0.05 } else { 0.0 };
        self.inner.state.wake_all();
    }

    /// Advances by exactly `dt` seconds.
    pub fn step(&mut self, dt: f32) -> Result<(), JsError> {
        self.inner.step(positive("dt", dt)?);
        Ok(())
    }

    /// Advances by the time since the last call, in fixed steps. Call it once per frame.
    ///
    /// Returns the number of steps taken.
    pub fn advance(&mut self, elapsed: f32) -> u32 {
        self.inner.advance(elapsed)
    }

    /// Number of rigid bodies.
    #[wasm_bindgen(getter, js_name = bodyCount)]
    #[must_use]
    pub fn body_count(&self) -> usize {
        self.inner.state.rigid_bodies.len()
    }

    /// Seven numbers per body: position and quaternion `[w, x, y, z]`.
    #[must_use]
    pub fn transforms(&self) -> Vec<f32> {
        let bodies = &self.inner.state.rigid_bodies;
        let mut out = Vec::with_capacity(TRANSFORM * bodies.len());
        for b in bodies {
            out.extend(b.x);
            out.extend(b.q);
        }
        out
    }

    /// Six numbers per body: linear and angular velocity.
    #[must_use]
    pub fn velocities(&self) -> Vec<f32> {
        let bodies = self.inner.state.rigid_bodies.iter();
        bodies.flat_map(|b| [b.v, b.omega]).flatten().collect()
    }

    /// Four numbers per body: the kind and its sizes.
    ///
    /// 0 = floor or wall; 1 = ball `[radius]`; 2 = capsule `[radius, halfHeight]`;
    /// 3 = box `[halfX, halfY, halfZ]`; 4 = any other solid `[radius of the ball around it]`;
    /// 5 = cylinder and 6 = tapered capsule, both `[radius below, radius on top, halfHeight]`.
    #[must_use]
    pub fn shapes(&self) -> Vec<f32> {
        let bodies = self.inner.state.rigid_bodies.iter();
        bodies
            .flat_map(|b| match b.shape {
                CollisionShape::HalfSpace | CollisionShape::HeightField(_) => [0.0; 4],
                CollisionShape::Sphere { radius } => [1.0, radius, 0.0, 0.0],
                CollisionShape::Capsule {
                    radius,
                    half_height,
                } => [2.0, radius, half_height, 0.0],
                CollisionShape::Box {
                    half_extents: [x, y, z],
                } => [3.0, x, y, z],
                CollisionShape::Cylinder {
                    half_height,
                    bottom,
                    top,
                } => [5.0, bottom, top, half_height],
                CollisionShape::TaperedCapsule {
                    half_height,
                    bottom,
                    top,
                } => [6.0, bottom, top, half_height],
                CollisionShape::Polyhedron(_)
                | CollisionShape::Compound(_)
                | CollisionShape::Group(_)
                | CollisionShape::Mesh(_) => [4.0, b.shape.bounding_radius(), 0.0, 0.0],
            })
            .collect()
    }

    /// One flag per body: 1 while it sleeps.
    #[must_use]
    pub fn sleeping(&self) -> Vec<u8> {
        let bodies = self.inner.state.rigid_bodies.iter();
        bodies.map(|b| u8::from(b.sleeping)).collect()
    }

    /// Positions of all particles: vertices of soft bodies, then drops, in the order added.
    #[must_use]
    pub fn particles(&self) -> Vec<f32> {
        let particles = &self.inner.state.particles;
        particles.iter().flat_map(|p| p.x).collect()
    }

    /// First particle and number of particles of a soft body.
    #[wasm_bindgen(js_name = softRange)]
    pub fn soft_range(&self, index: usize) -> Result<Vec<u32>, JsError> {
        let body = self.soft(index)?;
        Ok(vec![body.particle_offset as u32, body.num_vertices as u32])
    }

    /// Surface triangles of a soft body, as particle indices, counterclockwise from outside.
    #[wasm_bindgen(js_name = softSurface)]
    pub fn soft_surface(&self, index: usize) -> Result<Vec<u32>, JsError> {
        let body = self.soft(index)?;
        let triangles = body.mesh.surface().into_iter().flatten();
        Ok(triangles.map(|i| body.global_index(i) as u32).collect())
    }

    /// For each triangle of `softSurface`, 1 if a cut has made it and 0 if it was always outside.
    #[wasm_bindgen(js_name = softCutFaces)]
    pub fn soft_cut_faces(&self, index: usize) -> Result<Vec<u8>, JsError> {
        let body = self.soft(index)?;
        let cut: HashSet<_> = body.cut_faces.iter().copied().collect();
        let faces = body.mesh.surface().into_iter();
        Ok(faces
            .map(|mut face| {
                face.sort_unstable();
                u8::from(cut.contains(&face))
            })
            .collect())
    }

    /// Number of cuts in a soft body that end inside of it.
    #[wasm_bindgen(js_name = softWounds)]
    pub fn soft_wounds(&self, index: usize) -> Result<usize, JsError> {
        Ok(self.soft(index)?.wounds.len())
    }

    /// Corners of the tetrahedra of a soft body as particle indices, four for each.
    #[wasm_bindgen(js_name = softTetrahedra)]
    pub fn soft_tetrahedra(&self, index: usize) -> Result<Vec<u32>, JsError> {
        let body = self.soft(index)?;
        let corners = body.mesh.tets.iter().flatten();
        Ok(corners.map(|&i| body.global_index(i) as u32).collect())
    }

    /// Volume of a soft body now, and its volume at rest.
    #[wasm_bindgen(js_name = softVolume)]
    pub fn soft_volume(&self, index: usize) -> Result<Vec<f32>, JsError> {
        let body = self.soft(index)?;
        let range = body.particle_offset..body.particle_offset + body.num_vertices;
        let points: Vec<_> = self.inner.state.particles[range]
            .iter()
            .map(|p| p.x)
            .collect();
        let rest = body.mesh.rest_volumes.iter().sum();
        Ok(vec![body.mesh.volume(&points), rest])
    }

    /// How fast vibrations inside a soft body die down, in 1/s. The pieces of a cut inherit it.
    #[wasm_bindgen(js_name = setSoftDamping)]
    pub fn set_soft_damping(&mut self, index: usize, damping: f32) -> Result<(), JsError> {
        self.soft(index)?;
        if !(damping.is_finite() && damping >= 0.0) {
            return Err(JsError::new("damping must be zero or a positive number"));
        }
        self.inner.state.soft_bodies[index].damping = damping;
        Ok(())
    }

    /// First particle and number of particles of a fluid.
    #[wasm_bindgen(js_name = fluidRange)]
    pub fn fluid_range(&self, index: usize) -> Result<Vec<u32>, JsError> {
        let fluid = self.inner.state.fluids.get(index);
        let range = fluid.ok_or_else(|| JsError::new("no such fluid"))?.range();
        Ok(vec![range.start as u32, range.len() as u32])
    }

    /// Density of each particle of a fluid relative to its rest density (1 = at rest).
    #[wasm_bindgen(js_name = fluidDensities)]
    pub fn fluid_densities(&self, index: usize) -> Result<Vec<f32>, JsError> {
        let fluid = self.inner.state.fluids.get(index);
        let fluid = fluid.ok_or_else(|| JsError::new("no such fluid"))?;
        Ok(fluid.densities(&self.inner.state.particles))
    }

    /// How thick each particle of a fluid feels now, in pascal seconds.
    #[wasm_bindgen(js_name = fluidThickness)]
    pub fn fluid_thickness(&self, index: usize) -> Result<Vec<f32>, JsError> {
        let fluid = self.inner.state.fluids.get(index);
        let fluid = fluid.ok_or_else(|| JsError::new("no such fluid"))?;
        Ok((0..fluid.range().len())
            .map(|i| fluid.viscosity_of(i))
            .collect())
    }

    /// Temperature of each particle in °C. Empty for fluids without one.
    #[wasm_bindgen(js_name = fluidTemperatures)]
    pub fn fluid_temperatures(&self, index: usize) -> Result<Vec<f32>, JsError> {
        let fluid = self.inner.state.fluids.get(index);
        let fluid = fluid.ok_or_else(|| JsError::new("no such fluid"))?;
        let heat = fluid.heat.as_ref();
        Ok(heat.map_or_else(Vec::new, |heat| heat.temperatures.clone()))
    }

    /// Contacts of the last step, seven numbers each: point, normal and normal impulse (N·s).
    #[must_use]
    pub fn contacts(&self) -> Vec<f32> {
        let bodies = &self.inner.state.rigid_bodies;
        let mut out = Vec::new();
        for c in &self.inner.integrator.rigid_contacts {
            let on_a = bodies[c.body_a].to_world(c.r_a);
            let on_b = bodies[c.body_b].to_world(c.r_b);
            out.extend(scale(add(on_a, on_b), 0.5));
            out.extend(c.normal);
            out.push(c.lambda_accum[0]);
        }
        out
    }

    /// Pairs of bodies that the broad phase found, two indices each.
    #[must_use]
    pub fn pairs(&self) -> Vec<u32> {
        let pairs = self.inner.pipeline.candidate_pairs().iter();
        pairs.flat_map(|&(a, b)| [a as u32, b as u32]).collect()
    }

    /// First body on a ray: `[body, distance, x, y, z]`, or an empty array.
    pub fn raycast(&self, origin: &[f32], direction: &[f32]) -> Result<Vec<f32>, JsError> {
        let (origin, direction) = (vector("origin", origin)?, vector("direction", direction)?);
        let Some(hit) = self.inner.raycast(origin, direction) else {
            return Ok(Vec::new());
        };
        let [x, y, z] = hit.point;
        Ok(vec![hit.body as f32, hit.distance, x, y, z])
    }

    /// Pulls the point of a body that was grabbed at `local` (in its own frame) toward `target`.
    ///
    /// Call it before each step while the pointer drags the body. `strength` around 10 per
    /// second feels direct without throwing things around.
    pub fn drag(
        &mut self,
        body: usize,
        local: &[f32],
        target: &[f32],
        strength: f32,
    ) -> Result<(), JsError> {
        let (local, target) = (vector("local", local)?, vector("target", target)?);
        let body = self.body(body)?;
        if body.is_kinematic() {
            return Ok(());
        }
        let point = body.to_world(local);
        let wanted = scale(mul_add(target, point, -1.0), strength);
        let missing = mul_add(wanted, body.velocity_at(point), -1.0);
        let impulse = scale(missing, 0.4 / body.inv_mass);
        body.apply_impulse(impulse, point);
        Ok(())
    }

    /// Converts a world-space point into the frame of a body.
    #[wasm_bindgen(js_name = toLocal)]
    pub fn to_local(&mut self, body: usize, point: &[f32]) -> Result<Vec<f32>, JsError> {
        let point = vector("point", point)?;
        Ok(self.body(body)?.to_local(point).to_vec())
    }

    /// Kinetic energy in joules.
    #[wasm_bindgen(getter, js_name = kineticEnergy)]
    #[must_use]
    pub fn kinetic_energy(&self) -> f32 {
        self.inner.state.kinetic_energy()
    }

    /// Energy of height in joules, relative to the origin.
    #[wasm_bindgen(getter, js_name = potentialEnergy)]
    #[must_use]
    pub fn potential_energy(&self) -> f32 {
        self.inner.state.potential_energy()
    }
}
