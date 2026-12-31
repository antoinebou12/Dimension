//! A world of the crate `physics` that a page builds piece by piece.

mod character;
mod doll;
mod events;
mod hair;
mod joints;
mod sweeps;
mod vehicles;
mod water;

pub use doll::DollMap;
pub use hair::HairLab;
pub use sweeps::Sweep;

use physics::{CollisionShape, PhysicsWorld, RigidBody, Vehicle};
use wasm_bindgen::prelude::*;

type V3 = [f32; 3];

/// A point of a body in the hand of the user.
struct Hand {
    body: usize,
    point: V3,
    target: V3,
    strength: f32,
}

/// Bodies, joints, vehicles, a character, a doll and water.
#[wasm_bindgen]
pub struct WorldLab {
    world: PhysicsWorld,
    hand: Option<Hand>,
    /// Each with the grip of its tires on a dry road.
    vehicles: Vec<(Vehicle, Vec<[f32; 2]>)>,
    walker: Option<character::Walker>,
    doll: Option<doll::Doll>,
}

fn finite<const N: usize>(what: &str, v: &[f32]) -> Result<[f32; N], String> {
    match <[f32; N]>::try_from(v) {
        Ok(v) if v.iter().all(|x| x.is_finite()) => Ok(v),
        _ => Err(format!("{what} needs {N} finite numbers, not {v:?}")),
    }
}

/// A shape by its name: `ball` with its radius, `box` with half of its sides, `capsule` with its
/// radius and half of the length between its ends, `cylinder` with half of its height and the radii
/// below and above, or `hull` with its corners.
fn shape(kind: &str, size: &[f32]) -> Result<CollisionShape, String> {
    if size
        .iter()
        .any(|x| !x.is_finite() || kind != "hull" && *x < 0.0)
    {
        return Err(format!("not a size: {size:?}"));
    }
    Ok(match (kind, size) {
        ("ball", &[radius]) => CollisionShape::Sphere { radius },
        ("box", &[x, y, z]) => CollisionShape::Box {
            half_extents: [x, y, z],
        },
        ("capsule", &[radius, half_height]) => CollisionShape::Capsule {
            radius,
            half_height,
        },
        ("cylinder", &[half_height, bottom, top]) => CollisionShape::Cylinder {
            half_height,
            bottom,
            top,
        },
        ("hull", corners) => {
            let solid = collision::Polyhedron::from_points(corners.as_chunks::<3>().0, 1e-4, 64);
            CollisionShape::Polyhedron(solid.ok_or("these corners are flat")?.into())
        }
        _ => return Err(format!("unknown shape {kind} with {} numbers", size.len())),
    })
}

/// A quaternion of length 1. Nothing stands for no turn.
fn turn(q: &[f32]) -> Result<[f32; 4], String> {
    if q.is_empty() {
        return Ok([1.0, 0.0, 0.0, 0.0]);
    }
    let q = finite::<4>("a turn", q)?;
    let size = q.iter().map(|x| x * x).sum::<f32>().sqrt();
    if size < 1e-6 {
        return Err("a turn needs a direction".to_owned());
    }
    Ok(q.map(|x| x / size))
}

impl WorldLab {
    fn body(&mut self, body: usize) -> Result<&mut RigidBody, String> {
        let bodies = &mut self.world.state.rigid_bodies;
        bodies
            .get_mut(body)
            .ok_or_else(|| format!("no body {body}"))
    }

    /// A spring with a damper between the hand and the body.
    fn pull(&mut self) {
        let Some(hand) = &self.hand else { return };
        let b = &mut self.world.state.rigid_bodies[hand.body];
        let point = b.to_world(hand.point);
        let size = |v: V3| v.iter().map(|x| x * x).sum::<f32>().sqrt();
        let arm = size([0, 1, 2].map(|k| b.x[k] - point[k])) / b.shape.bounding_radius();
        // The end of a long body gives way more easily than its middle.
        let mass = 1.0 / (b.inv_mass * (1.0 + 2.0 * arm * arm)).max(1e-6);
        let v = b.velocity_at(point);
        let force: V3 = [0, 1, 2].map(|k| 12.0 * mass * (8.0 * (hand.target[k] - point[k]) - v[k]));
        let keep = (hand.strength / size(force).max(1e-9)).min(1.0);
        b.apply_force(force.map(|x| x * keep), point);
        b.wake();
    }
}

#[wasm_bindgen]
impl WorldLab {
    /// An empty world with gravity.
    #[wasm_bindgen(constructor)]
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Self {
            world: PhysicsWorld::new(),
            hand: None,
            vehicles: Vec::new(),
            walker: None,
            doll: None,
        }
    }

    /// Adds a floor without end. Returns its number.
    #[wasm_bindgen(js_name = addFloor)]
    pub fn add_floor(&mut self, height: f32) -> usize {
        self.world.add_ground(height)
    }

    /// Adds a body: a `ball` with its radius, a `box` with half of its sides, a `capsule` with its
    /// radius and half of its straight part, a `cylinder` with half of its height and its radii, or
    /// a `hull` with its corners. An empty `turn` leaves it upright. A mass of 0 makes it fixed.
    /// Returns its number.
    #[wasm_bindgen(js_name = addBody)]
    pub fn add_body(
        &mut self,
        kind: &str,
        size: &[f32],
        middle: &[f32],
        turn: &[f32],
        mass: f32,
    ) -> Result<usize, String> {
        let (shape, middle) = (shape(kind, size)?, finite("a place", middle)?);
        let body = if mass > 0.0 {
            RigidBody::new(middle, mass, shape)
        } else {
            RigidBody::kinematic(middle, shape)
        };
        let body = body.with_orientation(self::turn(turn)?);
        Ok(self.world.add_body(body))
    }

    /// Changes how a surface grips and how it bounces.
    #[wasm_bindgen(js_name = setSurface)]
    pub fn set_surface(&mut self, body: usize, friction: f32, bounce: f32) -> Result<(), String> {
        let body = self.body(body)?;
        (body.friction, body.restitution) = (friction.max(0.0), bounce.clamp(0.0, 1.0));
        Ok(())
    }

    /// Changes the speed of a body at once.
    pub fn kick(&mut self, body: usize, velocity: &[f32], spin: &[f32]) -> Result<(), String> {
        let (v, omega) = (finite("a speed", velocity)?, finite("a spin", spin)?);
        let body = self.body(body)?;
        (body.v, body.omega) = (v, omega);
        body.wake();
        Ok(())
    }

    /// Puts a body somewhere at once, at rest.
    pub fn place(&mut self, body: usize, middle: &[f32], turn: &[f32]) -> Result<(), String> {
        let (x, q) = (finite("a place", middle)?, self::turn(turn)?);
        let body = self.body(body)?;
        (body.x, body.q, body.v, body.omega) = (x, q, [0.0; 3], [0.0; 3]);
        body.wake();
        Ok(())
    }

    /// Moves everything.
    pub fn step(&mut self, seconds: f32) {
        self.pull();
        self.world.step(seconds);
    }

    /// Number of bodies.
    #[wasm_bindgen(js_name = bodyCount)]
    pub fn body_count(&self) -> usize {
        self.world.state.rigid_bodies.len()
    }

    /// Seven numbers for each body: its middle, and its orientation as a quaternion (w, x, y, z).
    pub fn poses(&self) -> Vec<f32> {
        let bodies = &self.world.state.rigid_bodies;
        let pose = |b: &RigidBody| {
            let ([x, y, z], [w, i, j, k]) = (b.x, b.q);
            [x, y, z, w, i, j, k]
        };
        bodies.iter().flat_map(pose).collect()
    }

    /// Velocity and spin of a body.
    pub fn speeds(&mut self, body: usize) -> Result<Vec<f32>, String> {
        let b = self.body(body)?;
        Ok([b.v, b.omega].concat())
    }

    /// Triangles of a body around its middle, nine numbers each. A floor has none.
    pub fn skin(&self, body: usize) -> Vec<f32> {
        let body = self.world.state.rigid_bodies.get(body);
        let triangles = body.map(|b| b.shape.triangles(28)).unwrap_or_default();
        triangles.into_iter().flatten().flatten().collect()
    }

    /// Which bodies sleep.
    pub fn sleeping(&self) -> Vec<u8> {
        let bodies = &self.world.state.rigid_bodies;
        bodies.iter().map(|b| u8::from(b.sleeping)).collect()
    }

    /// Takes a body in the hand at a place in the world. The hand pulls with at most `strength` N.
    pub fn grab(&mut self, body: usize, place: &[f32], strength: f32) -> Result<(), String> {
        let target = finite("a place", place)?;
        let b = self.body(body)?;
        if !b.is_kinematic() {
            let point = b.to_local(target);
            self.hand = Some(Hand {
                body,
                point,
                target,
                strength: strength.max(0.0),
            });
        }
        Ok(())
    }

    /// Moves the hand.
    #[wasm_bindgen(js_name = moveHand)]
    pub fn move_hand(&mut self, place: &[f32]) -> Result<(), String> {
        let place = finite("a place", place)?;
        if let Some(hand) = &mut self.hand {
            hand.target = place;
        }
        Ok(())
    }

    /// The point of the body in the hand and the place where the hand is, or nothing.
    pub fn hand(&self) -> Vec<f32> {
        self.hand.as_ref().map_or_else(Vec::new, |hand| {
            let body = &self.world.state.rigid_bodies[hand.body];
            [body.to_world(hand.point), hand.target].concat()
        })
    }

    /// Lets go.
    pub fn release(&mut self) {
        self.hand = None;
    }
}
