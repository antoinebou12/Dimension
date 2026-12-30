//! The demo scene: rigid bodies, jelly and water in a basin, and their copies in the render world.

use mathlib::Quat4f;
use physics::{CollisionShape, PhysicsWorld, RigidBody, SoftSolverKind, SolverKind};
use render::demo::SHAPE_COLORS;
use render::scene::{EntityId, Primitive, Primitive3D, Transform, World};
use render::{Button, ControlId, Label, Rect, Window};

/// Half of the inner size of the basin. Its walls end above the drop height.
const BASIN: [f32; 3] = [1.5, 2.0, 1.5];
const DROP_HEIGHT: f32 = 2.5;
const MAX_BODIES: usize = 64;
const MAX_SOFT_BODIES: usize = 4;
const MAX_FLUIDS: usize = 3;

const JELLY_CELLS: [usize; 3] = [3; 3];
const JELLY_SPACING: f32 = 0.12;
const WATER_COUNT: [usize; 3] = [7, 6, 7];
const WATER_SPACING: f32 = 0.11;

const GROUND_COLOR: [f32; 4] = [0.45, 0.48, 0.52, 1.0];
const RIM_COLOR: [f32; 4] = [0.2, 0.22, 0.25, 1.0];
const JELLY_COLOR: [f32; 4] = SHAPE_COLORS[3];
const WATER_COLOR: [f32; 4] = SHAPE_COLORS[0];
/// Without blue and red, which are the water and the jelly.
const BODY_COLORS: [[f32; 4]; 4] = [
    SHAPE_COLORS[1],
    SHAPE_COLORS[2],
    SHAPE_COLORS[5],
    SHAPE_COLORS[4],
];

/// Window with the buttons.
pub const SPAWN_WINDOW_ID: ControlId = ControlId(0xFF00_0100);
/// Window with the list of bodies.
pub const BODIES_TREE_WINDOW_ID: ControlId = ControlId(0xFF00_1000);
const FIRST_BUTTON_ID: u32 = 0xFF00_0101;

/// Something the user can ask for with a key, a button of the canvas or a control of the web page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    /// Drop a ball.
    Sphere,
    /// Drop a box.
    Box,
    /// Drop a capsule.
    Capsule,
    /// Drop a soft cube.
    Jelly,
    /// Drop a block of water.
    Water,
    /// Solve rigid bodies with this method from now on.
    Solver(SolverKind),
    /// Solve soft bodies with this method from now on.
    SoftSolver(SoftSolverKind),
    /// Start again. The chosen solvers stay.
    Reset,
}

/// Shows the whole basin, from the front and a bit above.
pub fn look_at_scene(camera: &mut render::backend::Camera) {
    camera.set_orbit(0.5, 0.42, 5.2, [0.0, 0.45, 0.0]);
}

/// The physics world and the entities that show it.
pub struct PhysicsScene {
    /// Simulated world.
    pub physics: PhysicsWorld,
    /// Entity of each rigid body. The planes of the basin have none.
    bodies: Vec<Option<EntityId>>,
    /// Entity of each particle.
    particles: Vec<EntityId>,
    /// Floor and rim.
    basin: Vec<EntityId>,
    spawned: u32,
}

impl PhysicsScene {
    /// Builds the start scene and its entities.
    #[must_use]
    pub fn new(world: &mut World) -> Self {
        let mut scene = Self {
            physics: PhysicsWorld::new(),
            bodies: Vec::new(),
            particles: Vec::new(),
            basin: Vec::new(),
            spawned: 0,
        };
        scene.fill(world);
        scene
    }

    fn fill(&mut self, world: &mut World) {
        let [x, y, z] = BASIN;
        self.physics.add_container([0.0, y, 0.0], BASIN);
        self.physics.add_sphere([0.0, 1.2, 0.0], 0.15, 1.0);
        let spinning = self.physics.add_box([-0.4, 1.6, 0.1], [0.14; 3], 1.5);
        self.physics.state.rigid_bodies[spinning].omega = [0.0, 2.0, 0.0];
        self.physics.add_capsule([0.5, 2.0, -0.2], 0.12, 0.096, 0.8);
        self.add_jelly([0.5, 0.6, 0.6]);

        let mut show = |primitive, transform, color| {
            let root = world.root_entity();
            let entity = world.spawn(root);
            world.set_primitive(entity, Primitive::ThreeD(primitive));
            world.set_transform(entity, transform);
            world.set_color(entity, color);
            self.basin.push(entity);
        };
        show(
            Primitive3D::Quad,
            Transform {
                position: [0.0; 3],
                rotation: [-std::f32::consts::FRAC_PI_2, 0.0, 0.0],
                rotation_quat: None,
                scale: [4.0 * x; 3],
            },
            GROUND_COLOR,
        );
        // A low rim shows where the walls are without hiding what is inside.
        const RIM: f32 = 0.03;
        for (position, half_size) in [
            ([x + RIM, RIM, 0.0], [RIM, RIM, z + 2.0 * RIM]),
            ([-x - RIM, RIM, 0.0], [RIM, RIM, z + 2.0 * RIM]),
            ([0.0, RIM, z + RIM], [x, RIM, RIM]),
            ([0.0, RIM, -z - RIM], [x, RIM, RIM]),
        ] {
            let transform = still(position, half_size.map(|half| 2.0 * half));
            show(Primitive3D::Cube, transform, RIM_COLOR);
        }
        self.sync(world);
    }

    fn add_jelly(&mut self, position: [f32; 3]) {
        self.physics
            .add_soft_box(position, JELLY_CELLS, JELLY_SPACING, 400.0, 3e4, 0.4);
    }

    /// Rigid bodies that are not part of the basin.
    fn loose_bodies(&self) -> impl Iterator<Item = (usize, &RigidBody)> {
        let bodies = self.physics.state.rigid_bodies.iter().enumerate();
        bodies.filter(|(_, b)| !matches!(b.shape, CollisionShape::HalfSpace))
    }

    /// Number of rigid bodies, soft bodies and blocks of water.
    #[must_use]
    pub fn body_count(&self) -> usize {
        let state = &self.physics.state;
        self.loose_bodies().count() + state.soft_bodies.len() + state.fluids.len()
    }

    /// Carries out an action. Returns `false` if the scene is full.
    pub fn apply(&mut self, action: Action, world: &mut World) -> bool {
        // Spread the drops a little, so that a pile grows instead of a perfect tower.
        let turn = self.spawned as f32 * 2.4;
        let at = [0.35 * turn.cos(), DROP_HEIGHT, 0.35 * turn.sin()];
        let state = &self.physics.state;
        let room = match action {
            Action::Sphere | Action::Box | Action::Capsule => {
                self.loose_bodies().count() < MAX_BODIES
            }
            Action::Jelly => state.soft_bodies.len() < MAX_SOFT_BODIES,
            Action::Water => state.fluids.len() < MAX_FLUIDS,
            Action::Solver(_) | Action::SoftSolver(_) | Action::Reset => true,
        };
        if !room {
            return false;
        }
        let body = match action {
            Action::Sphere => Some(self.physics.add_sphere(at, 0.13, 1.0)),
            Action::Box => Some(self.physics.add_box(at, [0.12; 3], 1.2)),
            Action::Capsule => Some(self.physics.add_capsule(at, 0.12, 0.096, 1.0)),
            Action::Jelly => {
                self.add_jelly(at);
                None
            }
            Action::Water => {
                self.physics
                    .add_fluid_box(at, WATER_COUNT, WATER_SPACING, 1000.0);
                None
            }
            Action::Solver(kind) => {
                self.set_solvers(kind, self.physics.state.config.soft_solver);
                None
            }
            Action::SoftSolver(kind) => {
                self.set_solvers(self.physics.state.config.solver, kind);
                None
            }
            Action::Reset => {
                self.reset(world);
                None
            }
        };
        if let Some(body) = body {
            let spin = [turn.sin() * 1.5, turn.cos() * 2.0, 0.5];
            self.physics.state.rigid_bodies[body].omega = spin;
        }
        if body.is_some() || matches!(action, Action::Jelly | Action::Water) {
            self.spawned += 1;
        }
        self.sync(world);
        true
    }

    fn set_solvers(&mut self, solver: SolverKind, soft: SoftSolverKind) {
        let mut config = self.physics.state.config.clone().with_solver(solver);
        config.soft_solver = soft;
        if soft == SoftSolverKind::Neural {
            // The network needs several iterations in a row to build up speed.
            config.substeps = 2;
            config.solver_iterations = config.solver_iterations.max(8);
        }
        self.physics.state.config = config;
        self.physics.state.wake_all();
    }

    fn reset(&mut self, world: &mut World) {
        for entity in self.basin.drain(..).chain(self.particles.drain(..)) {
            world.despawn(entity);
        }
        for entity in self.bodies.drain(..).flatten() {
            world.despawn(entity);
        }
        let config = self.physics.state.config.clone();
        self.physics = PhysicsWorld::new();
        self.physics.state.config = config;
        self.spawned = 0;
        self.fill(world);
    }

    /// Lets the given number of seconds pass and moves the entities.
    pub fn advance(&mut self, seconds: f32, world: &mut World) {
        self.physics.advance(seconds);
        self.sync(world);
    }

    /// Creates entities for new bodies and particles and moves all of them into place.
    fn sync(&mut self, world: &mut World) {
        let state = &self.physics.state;
        let root = world.root_entity();
        for (i, body) in state.rigid_bodies.iter().enumerate() {
            if i == self.bodies.len() {
                let look = look(&body.shape).map(|(primitive, _)| {
                    let entity = world.spawn(root);
                    world.set_primitive(entity, Primitive::ThreeD(primitive));
                    world.set_color(entity, BODY_COLORS[i % BODY_COLORS.len()]);
                    entity
                });
                self.bodies.push(look);
            }
            if let (Some(entity), Some((_, scale))) = (self.bodies[i], look(&body.shape)) {
                let mut transform = still(body.x, scale);
                transform.rotation_quat = Some(turn(&body.shape, body.q));
                world.set_transform(entity, transform);
            }
        }
        for (i, particle) in state.particles.iter().enumerate() {
            if i == self.particles.len() {
                let water = state.fluids.iter().any(|f| f.range().contains(&i));
                let entity = world.spawn(root);
                world.set_primitive(entity, Primitive::ThreeD(Primitive3D::Sphere));
                world.set_color(entity, if water { WATER_COLOR } else { JELLY_COLOR });
                self.particles.push(entity);
            }
            let entity = self.particles[i];
            world.set_transform(entity, still(particle.x, [2.0 * particle.radius; 3]));
        }
    }

    /// Length of the total momentum in kg·m/s.
    #[must_use]
    pub fn momentum(&self) -> f32 {
        let p = self.physics.state.linear_momentum();
        p.iter().map(|c| c * c).sum::<f32>().sqrt()
    }

    /// One line of text per body.
    #[must_use]
    pub fn describe(&self) -> Vec<String> {
        let state = &self.physics.state;
        let point = |x: [f32; 3]| format!("({:.2}, {:.2}, {:.2})", x[0], x[1], x[2]);
        let middle = |range: std::ops::Range<usize>| {
            let count = range.len() as f32;
            let sum = state.particles[range].iter().fold([0.0; 3], |s, p| {
                std::array::from_fn(|k| s[k] + p.x[k] / count)
            });
            point(sum)
        };
        let rigid = self.loose_bodies().map(|(i, body)| {
            let shape = match &body.shape {
                CollisionShape::Sphere { .. } => "ball",
                CollisionShape::Box { .. } => "box",
                CollisionShape::Capsule { .. } => "capsule",
                CollisionShape::Polyhedron(_) | CollisionShape::Compound(_) => "solid",
                CollisionShape::HalfSpace => "plane",
            };
            let state = if body.sleeping { " asleep" } else { "" };
            format!("{i} {shape} at {}{state}", point(body.x))
        });
        let soft = state.soft_bodies.iter().map(|b| {
            let range = b.particle_offset..b.particle_offset + b.num_vertices;
            format!("jelly, {} vertices at {}", range.len(), middle(range))
        });
        let fluids = state.fluids.iter().map(|f| {
            let count = f.range().len();
            format!("water, {count} particles at {}", middle(f.range()))
        });
        rigid.chain(soft).chain(fluids).collect()
    }

    /// Buttons of the canvas: what they say and do, from top to bottom.
    fn buttons(&self) -> [(String, Action); 8] {
        let config = &self.physics.state.config;
        let next = |all: [SolverKind; 3]| {
            let i = all.iter().position(|k| *k == config.solver).unwrap_or(0);
            all[(i + 1) % all.len()]
        };
        let next_soft = |all: [SoftSolverKind; 3]| {
            let i = all.iter().position(|k| *k == config.soft_solver);
            all[(i.unwrap_or(0) + 1) % all.len()]
        };
        [
            ("Drop ball".into(), Action::Sphere),
            ("Drop box".into(), Action::Box),
            ("Drop capsule".into(), Action::Capsule),
            ("Drop jelly".into(), Action::Jelly),
            ("Pour water".into(), Action::Water),
            (
                format!("Rigid: {}", config.solver.name()),
                Action::Solver(next(SolverKind::ALL)),
            ),
            (
                format!("Soft: {}", config.soft_solver.name()),
                Action::SoftSolver(next_soft(SoftSolverKind::ALL)),
            ),
            ("Reset".into(), Action::Reset),
        ]
    }

    /// Action of a button that was clicked on the canvas.
    #[must_use]
    pub fn clicked(&self, control: ControlId) -> Option<Action> {
        let index = control.0.checked_sub(FIRST_BUTTON_ID)?;
        self.buttons()
            .get(index as usize)
            .map(|(_, action)| *action)
    }

    /// Window with the buttons, below the statistics.
    #[must_use]
    pub fn button_panel(&self, viewport_width: f32) -> Window {
        const ROW: f32 = 24.0;
        const GAP: f32 = 5.0;
        const WIDTH: f32 = 180.0;
        let buttons = self.buttons();
        let height = 24.0 + GAP + (buttons.len() + 1) as f32 * (ROW + GAP);
        let x = (viewport_width - WIDTH - 10.0).max(10.0);
        let mut window = Window::new(SPAWN_WINDOW_ID, Rect::new(x, 130.0, WIDTH, height));
        window.title_bar_height = 24.0;
        let body = window.body_rect();
        let row = |i: usize| {
            let y = body.y + GAP + i as f32 * (ROW + GAP);
            Rect::new(body.x + 4.0, y, body.w - 8.0, ROW)
        };
        for (i, (text, _)) in buttons.iter().enumerate() {
            let id = FIRST_BUTTON_ID + i as u32;
            window.add_button(Button::new(ControlId(id), row(i)));
            window.add_label(Label::new_overlay(
                ControlId(id | 0x800),
                row(i),
                text.clone(),
            ));
        }
        window.add_label(Label::new(
            ControlId(FIRST_BUTTON_ID | 0x400),
            row(buttons.len()),
            format!("Momentum {:.2}", self.momentum()),
        ));
        window
    }

    /// Window with one line per body, at the top left.
    #[must_use]
    pub fn body_panel(&self) -> Window {
        const ROW: f32 = 20.0;
        let lines = self.describe();
        let height = (lines.len() as f32 * ROW + 28.0).max(80.0);
        let rect = Rect::new(10.0, 10.0, 320.0, height);
        let mut window = Window::new(BODIES_TREE_WINDOW_ID, rect);
        window.title_bar_height = 20.0;
        let body = window.body_rect();
        for (i, line) in lines.into_iter().enumerate() {
            let y = body.y + 4.0 + i as f32 * ROW;
            let row = Rect::new(body.x + 4.0, y, body.w - 8.0, ROW - 2.0);
            let id = ControlId(BODIES_TREE_WINDOW_ID.0 + 1 + i as u32);
            window.add_label(Label::new(id, row, line));
        }
        window
    }
}

fn still(position: [f32; 3], scale: [f32; 3]) -> Transform {
    Transform {
        position,
        rotation: [0.0; 3],
        rotation_quat: None,
        scale,
    }
}

/// Primitive and scale that show a shape. Planes are not drawn. The primitives are one unit wide,
/// while the engine works with radii and half sizes.
fn look(shape: &CollisionShape) -> Option<(Primitive3D, [f32; 3])> {
    match *shape {
        CollisionShape::Sphere { radius } => Some((Primitive3D::Sphere, [2.0 * radius; 3])),
        CollisionShape::Box { half_extents } => {
            Some((Primitive3D::Cube, half_extents.map(|half| 2.0 * half)))
        }
        CollisionShape::Capsule {
            radius,
            half_height,
        } => {
            // From the middle to a tip, the primitive measures 0.9.
            let length = (half_height + radius) / 0.9;
            Some((Primitive3D::Capsule, [2.0 * radius, 2.0 * radius, length]))
        }
        // This demo has no solids, and there is no primitive for them.
        CollisionShape::Polyhedron(_) | CollisionShape::Compound(_) | CollisionShape::HalfSpace => {
            None
        }
    }
}

/// Rotation of the primitive. A capsule points along y in the engine and along z in the renderer.
fn turn(shape: &CollisionShape, [w, x, y, z]: [f32; 4]) -> Quat4f {
    if !matches!(shape, CollisionShape::Capsule { .. }) {
        return Quat4f { w, x, y, z };
    }
    // First a quarter turn around x, which takes z to y.
    let c = std::f32::consts::FRAC_1_SQRT_2;
    Quat4f {
        w: c * (w + x),
        x: c * (x - w),
        y: c * (y - z),
        z: c * (y + z),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DROPS: [Action; 5] = [
        Action::Sphere,
        Action::Box,
        Action::Capsule,
        Action::Jelly,
        Action::Water,
    ];

    #[test]
    fn bodies_are_drawn_in_their_real_size() {
        let ball = CollisionShape::Sphere { radius: 0.2 };
        assert_eq!(look(&ball).unwrap().1, [0.4; 3]);
        let half_extents = [0.1, 0.2, 0.3];
        let cube = CollisionShape::Box { half_extents };
        assert_eq!(look(&cube).unwrap().1, [0.2, 0.4, 0.6]);
    }

    #[test]
    fn capsules_are_drawn_along_their_axis() {
        let shape = CollisionShape::Capsule {
            radius: 0.1,
            half_height: 0.2,
        };
        // Turns the vector p with the quaternion q.
        let rotate = |q: Quat4f, p: [f32; 3]| {
            let v = [q.x, q.y, q.z];
            let cross = |a: [f32; 3], b: [f32; 3]| {
                std::array::from_fn::<f32, 3, _>(|i| {
                    a[(i + 1) % 3] * b[(i + 2) % 3] - a[(i + 2) % 3] * b[(i + 1) % 3]
                })
            };
            let t = cross(v, p);
            let u = cross(v, std::array::from_fn(|i| t[i] + q.w * p[i]));
            std::array::from_fn::<f32, 3, _>(|i| p[i] + 2.0 * u[i])
        };
        for q in [
            [1.0, 0.0, 0.0, 0.0],
            [0.5, 0.5, 0.5, 0.5],
            [0.8, 0.0, 0.6, 0.0],
        ] {
            let [w, x, y, z] = q;
            let axis = rotate(Quat4f { w, x, y, z }, [0.0, 1.0, 0.0]);
            let drawn = rotate(turn(&shape, q), [0.0, 0.0, 1.0]);
            for i in 0..3 {
                assert!((axis[i] - drawn[i]).abs() < 1e-6, "{axis:?} {drawn:?}");
            }
        }
    }

    #[test]
    fn everything_stays_in_the_basin_with_every_solver() {
        for solver in SolverKind::ALL {
            let mut world = World::new();
            let mut scene = PhysicsScene::new(&mut world);
            scene.apply(Action::Solver(solver), &mut world);
            for action in DROPS {
                assert!(scene.apply(action, &mut world), "{action:?} was refused");
                for _ in 0..30 {
                    scene.advance(1.0 / 60.0, &mut world);
                }
            }
            for _ in 0..120 {
                scene.advance(1.0 / 60.0, &mut world);
            }
            let bodies = scene.loose_bodies().map(|(_, b)| b.x);
            let particles = scene.physics.state.particles.iter().map(|p| p.x);
            for x in bodies.chain(particles) {
                assert!(x[1] > -0.05 && x[1] < 3.0, "{solver:?}: height {}", x[1]);
                assert!(
                    x[0].abs() < BASIN[0] + 0.05 && x[2].abs() < BASIN[2] + 0.05,
                    "{solver:?}: {x:?} left the basin"
                );
            }
        }
    }

    #[test]
    fn reset_restores_the_start_and_keeps_the_solvers() {
        let mut world = World::new();
        let mut scene = PhysicsScene::new(&mut world);
        let start = scene.body_count();
        for action in DROPS {
            scene.apply(action, &mut world);
        }
        assert_eq!(scene.body_count(), start + DROPS.len());
        scene.apply(Action::Solver(SolverKind::Avbd), &mut world);
        scene.apply(Action::Reset, &mut world);
        assert_eq!(scene.body_count(), start);
        assert_eq!(scene.describe().len(), start);
        assert_eq!(scene.physics.state.config.solver, SolverKind::Avbd);
        assert_eq!(scene.particles.len(), scene.physics.state.particles.len());
    }

    #[test]
    fn a_full_scene_refuses_more() {
        let mut world = World::new();
        let mut scene = PhysicsScene::new(&mut world);
        let poured = (0..10).filter(|_| scene.apply(Action::Water, &mut world));
        assert_eq!(poured.count(), MAX_FLUIDS);
    }

    #[test]
    fn every_button_of_the_panel_has_its_action() {
        let mut world = World::new();
        let scene = PhysicsScene::new(&mut world);
        let ids: Vec<_> = (0..scene.buttons().len() as u32)
            .map(|i| scene.clicked(ControlId(FIRST_BUTTON_ID + i)))
            .collect();
        assert_eq!(ids[0], Some(Action::Sphere));
        assert_eq!(ids.last(), Some(&Some(Action::Reset)));
        assert!(ids.iter().all(Option::is_some));
        assert_eq!(scene.clicked(SPAWN_WINDOW_ID), None);
    }
}
