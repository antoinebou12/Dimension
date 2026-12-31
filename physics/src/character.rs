//! Players: a capsule that walks, climbs stairs, slides along walls and rides on platforms.
//!
//! [`Character`] is not a body. It asks the world what is in its way and moves by itself, so a game
//! controls it exactly. [`BodyCharacter`] steers a real body, which is cheaper and feels every push.

use crate::body::{CollisionShape, RigidBody, WorldShape};
use crate::math_util::{V3, add, cross, dot, len, len_sq, mul_add, neg, normalize_or, scale, sub};
use crate::query::Filter;
use crate::world::PhysicsWorld;
use collision::Motion;
use mathlib::math3d::QUAT_IDENTITY;

const UP: V3 = [0.0, 1.0, 0.0];

/// What a character stands on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Footing {
    /// The body below.
    pub body: usize,
    /// Unit normal of the ground.
    pub normal: [f32; 3],
    /// Where the feet touch it.
    pub point: [f32; 3],
    /// The ground is flat enough to walk on. If not, the character slides down.
    pub walkable: bool,
}

/// Something that stopped a character.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bump {
    /// The body in the way.
    pub body: usize,
    /// Center of the character when it got there.
    pub at: [f32; 3],
    /// Where they touch.
    pub point: [f32; 3],
    /// Unit normal of its surface.
    pub normal: [f32; 3],
}

/// A capsule that moves by asking the world what is in its way.
///
/// # Examples
///
/// ```
/// use physics::{Character, PhysicsWorld};
/// let mut world = PhysicsWorld::new();
/// world.add_ground(0.0);
/// world.add_box([2.0, 0.1, 0.0], [1.0, 0.1, 1.0], 0.0); // a step, 20 cm high
/// let mut hero = Character::new([0.0, 0.9, 0.0], 0.3, 0.6);
/// for _ in 0..60 {
///     hero.walk(&mut world, [2.0, 0.0, 0.0], None, 1.0 / 60.0);
///     world.step(1.0 / 60.0);
/// }
/// assert!(hero.ground.is_some_and(|g| g.walkable));
/// assert!((hero.position[1] - 1.1).abs() < 0.02); // on top of the step
/// ```
#[derive(Clone, Debug)]
pub struct Character {
    /// Center of the capsule.
    pub position: [f32; 3],
    /// Velocity in m/s.
    pub velocity: [f32; 3],
    /// Radius of the capsule.
    pub radius: f32,
    /// Half the length of its straight part.
    pub half_height: f32,
    /// Steepest ground to walk on, in radians.
    pub max_slope: f32,
    /// Highest step it climbs without a jump.
    pub step_height: f32,
    /// How fast it reaches the wished speed, in m/s², on the ground and in the air.
    pub acceleration: [f32; 2],
    /// Weight in kg, for what it stands on.
    pub mass: f32,
    /// Largest force with which it pushes things, in N.
    pub strength: f32,
    /// Gap that it keeps to everything, so that a cast never starts inside.
    pub skin: f32,
    /// What it stands on.
    pub ground: Option<Footing>,
    /// Bodies that it does not feel.
    pub ignore: Vec<usize>,
    /// What stopped it in the last step.
    pub bumps: Vec<Bump>,
}

/// Moves `v` toward `goal` by at most `most`.
fn approach(v: V3, goal: V3, most: f32) -> V3 {
    let d = sub(goal, v);
    let far = len(d);
    if far <= most {
        goal
    } else {
        mul_add(v, d, most / far)
    }
}

fn level(v: V3) -> V3 {
    [v[0], 0.0, v[2]]
}

/// The velocity over ground, bent so that it goes along a slope.
fn along_slope(wish: V3, normal: V3) -> V3 {
    let wish = level(wish);
    mul_add(wish, UP, -dot(wish, normal) / normal[1])
}

impl Character {
    /// An upright capsule with a mass of 75 kg around `position`.
    #[must_use]
    pub fn new(position: [f32; 3], radius: f32, half_height: f32) -> Self {
        Self {
            position,
            velocity: [0.0; 3],
            radius,
            half_height,
            max_slope: 0.87,
            step_height: 0.35,
            acceleration: [40.0, 8.0],
            mass: 75.0,
            strength: 400.0,
            skin: 0.01,
            ground: None,
            ignore: Vec::new(),
            bumps: Vec::new(),
        }
    }

    /// The capsule at a place.
    #[must_use]
    pub fn shape_at(&self, place: [f32; 3]) -> WorldShape {
        let shape = CollisionShape::Capsule {
            radius: self.radius,
            half_height: self.half_height,
        };
        WorldShape::new(&shape, place, &QUAT_IDENTITY)
    }

    /// Moves one step: `wish` is the wanted velocity over ground, `jump` a speed upward.
    ///
    /// A jump only works on walkable ground. Call it once before each step of the world.
    pub fn walk(&mut self, world: &mut PhysicsWorld, wish: [f32; 3], jump: Option<f32>, dt: f32) {
        let gravity = world.state.config.gravity_vector();
        let standing = self.ground.filter(|g| g.walkable);
        let carried = standing.map_or([0.0; 3], |g| {
            world.state.rigid_bodies[g.body].velocity_at(g.point)
        });
        let mut own = sub(self.velocity, carried);
        let mut jumped = false;
        if let Some(g) = standing {
            own = approach(own, along_slope(wish, g.normal), self.acceleration[0] * dt);
            own = mul_add(own, g.normal, -dot(own, g.normal).max(0.0));
            if let Some(speed) = jump {
                own[1] = own[1].max(0.0) + speed;
                jumped = true;
            } else {
                self.press(world, g, dt);
            }
        } else {
            let sideways = approach(level(own), level(wish), self.acceleration[1] * dt);
            own = mul_add([sideways[0], own[1], sideways[2]], gravity, dt);
        }
        self.velocity = add(own, carried);
        self.travel(world, standing.is_some() && !jumped, dt);
        if jumped {
            self.ground = None;
        }
    }

    /// Moves with [`velocity`](Self::velocity) and stops at everything in the way. `stick` keeps the
    /// feet on ground that falls away, such as stairs that lead down.
    pub fn travel(&mut self, world: &mut PhysicsWorld, stick: bool, dt: f32) {
        self.bumps.clear();
        self.make_room(world);
        let start = self.position;
        let way = scale(self.velocity, dt);
        let (end, mut velocity) = self.slide(world, start, way, true, dt);
        self.position = end;

        let wanted = len(level(way));
        let ahead = normalize_or(level(way), [0.0; 3]);
        let went = |p: V3| dot(sub(p, start), ahead);
        if stick
            && wanted > 1e-5
            && went(end) < 0.99 * wanted
            && let Some(higher) = self.climb(world, start, level(way), dt)
            && went(higher) > went(end) + 1e-4
        {
            self.position = higher;
            velocity = level(self.velocity);
        }
        self.velocity = velocity;
        self.find_ground(world, if stick { self.step_height } else { 0.0 });
    }

    /// Goes up, ahead and down again. Returns where it can stand then.
    fn climb(&mut self, world: &mut PhysicsWorld, from: V3, ahead: V3, dt: f32) -> Option<V3> {
        let (top, _) = self.cast(world, from, scale(UP, self.step_height));
        let foot = normalize_or(ahead, [0.0; 3]);
        let (over, _) = self.slide(world, top, ahead, false, dt);
        let drop = top[1] - from[1] + self.skin;
        let (down, hit) = self.cast(world, over, scale(UP, -drop));
        let bump = hit?;
        // The ball at the feet rests on the edge of the step at first. Look at the step itself.
        let higher = down[1] > from[1] + 1e-4;
        (higher && self.is_flat(world, down, &bump, foot)).then_some(down)
    }

    /// Whether the surface under the feet is flat. The edge of a step has a slanted normal although
    /// the step is flat, so a ray looks a little farther ahead.
    fn is_flat(&self, world: &PhysicsWorld, at: V3, bump: &Bump, ahead: V3) -> bool {
        let flat = self.max_slope.cos();
        if bump.normal[1] >= flat {
            return true;
        }
        let ahead = if ahead == [0.0; 3] {
            normalize_or(level(neg(bump.normal)), [0.0; 3])
        } else {
            ahead
        };
        let toe = mul_add(bump.point, ahead, 0.02);
        let from = [toe[0], at[1], toe[2]];
        let down = scale(UP, bump.point[1] - 0.05 - at[1]);
        let hit = world.ray_cast(from, down, Filter::without(&self.ignore));
        hit.is_some_and(|h| h.normal[1] >= flat)
    }

    /// Moves along `way` up to the first thing that is in the way.
    fn cast(&self, world: &PhysicsWorld, from: V3, way: V3) -> (V3, Option<Bump>) {
        let far = len(way);
        if far < 1e-7 {
            return (from, None);
        }
        let dir = scale(way, 1.0 / far);
        let reach = far + 2.0 * self.skin;
        let motion = Motion::slide(scale(dir, reach));
        let filter = Filter::without(&self.ignore);
        let hit = world.sweep(&self.shape_at(from), &motion, filter);
        let Some(hit) = hit.filter(|h| dot(h.normal, dir) < -1e-3) else {
            return (add(from, way), None);
        };
        // Stop where the gap, measured along the normal, is still as wide as the skin.
        let back = self.skin / (-dot(hit.normal, dir)).max(0.2);
        let go = hit.fraction * reach - back;
        if go >= far {
            return (add(from, way), None);
        }
        let at = mul_add(from, dir, go.max(0.0));
        let bump = Bump {
            body: hit.body,
            at,
            point: hit.point,
            normal: hit.normal,
        };
        (at, Some(bump))
    }

    /// Slides along everything it meets. Returns the end and the velocity that is left.
    fn slide(
        &mut self,
        world: &mut PhysicsWorld,
        from: V3,
        way: V3,
        push: bool,
        dt: f32,
    ) -> (V3, V3) {
        let (mut at, mut left, mut velocity) = (from, way, self.velocity);
        let mut planes: Vec<V3> = Vec::new();
        for _ in 0..5 {
            let (to, hit) = self.cast(world, at, left);
            left = sub(left, sub(to, at));
            at = to;
            let Some(bump) = hit else { break };
            if push {
                self.bumps.push(bump);
                self.shove(world, &bump, dt);
            }
            let mut normal = bump.normal;
            // A steep slope is a wall, or it would lift the character.
            let steep = normal[1] > 0.0 && normal[1] < self.max_slope.cos();
            if steep && self.ground.is_some_and(|g| g.walkable) {
                normal = normalize_or(level(normal), normal);
            }
            // Keep up with what moves out of the way, but do not let a loose body carry you along.
            let body = &world.state.rigid_bodies[bump.body];
            let moving = body.velocity_at(bump.point);
            let moving = if body.is_kinematic() {
                moving
            } else {
                scale(bump.normal, dot(moving, bump.normal).min(0.0))
            };
            planes.push(normal);
            left = clip(left, &planes);
            velocity = add(clip(sub(velocity, moving), &planes), moving);
            if len_sq(left) < 1e-12 {
                break;
            }
        }
        (at, velocity)
    }

    /// Pushes a loose body away, as hard as the character can.
    fn shove(&self, world: &mut PhysicsWorld, bump: &Bump, dt: f32) {
        let b = &mut world.state.rigid_bodies[bump.body];
        // The ground is pressed by the weight instead.
        if b.is_kinematic() || bump.normal[1] > self.max_slope.cos() {
            return;
        }
        let speed = dot(sub(b.velocity_at(bump.point), self.velocity), bump.normal);
        if speed > 0.0 {
            let shared = 1.0 / (b.inv_mass + 1.0 / self.mass);
            let push = (speed * shared).min(self.strength * dt);
            b.apply_impulse(scale(bump.normal, -push), bump.point);
        }
    }

    /// Presses on the ground with the weight.
    fn press(&self, world: &mut PhysicsWorld, ground: Footing, dt: f32) {
        let gravity = world.state.config.gravity_vector();
        let b = &mut world.state.rigid_bodies[ground.body];
        if !b.is_kinematic() && dt > 0.0 {
            b.apply_force(scale(gravity, self.mass), ground.point);
        }
    }

    /// Leaves everything that moved into the character.
    fn make_room(&mut self, world: &PhysicsWorld) {
        for _ in 0..4 {
            let mut planes: Vec<(V3, f32)> = Vec::new();
            let filter = Filter::without(&self.ignore);
            let shape = self.shape_at(self.position);
            world.contacts_of(&shape, self.skin, filter, &mut |_, m| {
                planes.push((neg(m.normal), self.skin + m.depth()));
            });
            let mut out = [0.0; 3];
            for _ in 0..8 {
                for (normal, depth) in &planes {
                    out = mul_add(out, *normal, (depth - dot(out, *normal)).max(0.0));
                }
            }
            self.position = add(self.position, out);
            if len(out) < 0.1 * self.skin {
                return;
            }
        }
    }

    fn find_ground(&mut self, world: &PhysicsWorld, reach: f32) {
        self.ground = None;
        let near = 0.5 * self.skin;
        let (to, hit) = self.cast(world, self.position, scale(UP, -reach - near));
        let Some(bump) = hit else { return };
        let fell = self.position[1] - to[1];
        let walkable = self.is_flat(world, to, &bump, [0.0; 3]);
        if fell > near && !walkable {
            return;
        }
        self.position = to;
        // On an edge, walk as if the step were already below the feet.
        let edge = walkable && bump.normal[1] < self.max_slope.cos();
        self.ground = Some(Footing {
            body: bump.body,
            normal: if edge { UP } else { bump.normal },
            point: bump.point,
            walkable,
        });
    }
}

/// The part of `v` that goes into none of the planes.
fn clip(v: V3, planes: &[V3]) -> V3 {
    let enters = |v: V3, skip: &[usize]| {
        let mut all = planes.iter().enumerate();
        all.any(|(i, n)| !skip.contains(&i) && dot(v, *n) < -1e-5)
    };
    if !enters(v, &[]) {
        return v;
    }
    for (i, n) in planes.iter().enumerate() {
        let along = mul_add(v, *n, -dot(v, *n));
        if dot(v, *n) < 0.0 && !enters(along, &[i]) {
            return along;
        }
    }
    // Two walls leave only the line where they meet.
    for (i, a) in planes.iter().enumerate() {
        for (j, b) in planes.iter().enumerate().skip(i + 1) {
            let line = cross(*a, *b);
            if len(line) > 1e-3 {
                let line = normalize_or(line, UP);
                let along = scale(line, dot(v, line));
                if !enters(along, &[i, j]) {
                    return along;
                }
            }
        }
    }
    [0.0; 3]
}

/// Steers a capsule that is a real body of the world.
///
/// # Examples
///
/// ```
/// use physics::{BodyCharacter, PhysicsWorld};
/// let mut world = PhysicsWorld::new();
/// world.add_ground(0.0);
/// let mut hero = BodyCharacter::new(&mut world, [0.0, 0.9, 0.0], 0.3, 0.6, 75.0);
/// for _ in 0..60 {
///     hero.walk(&mut world, [2.0, 0.0, 0.0], None, 1.0 / 60.0);
///     world.step(1.0 / 60.0);
/// }
/// assert!(world.state.rigid_bodies[hero.body].x[0] > 1.5);
/// ```
#[derive(Clone, Debug)]
pub struct BodyCharacter {
    /// Index of its body.
    pub body: usize,
    /// Steepest ground to walk on, in radians.
    pub max_slope: f32,
    /// How fast it reaches the wished speed, in m/s², on the ground and in the air.
    pub acceleration: [f32; 2],
    /// What it stands on.
    pub ground: Option<Footing>,
}

impl BodyCharacter {
    /// Adds an upright capsule that cannot fall over.
    pub fn new(
        world: &mut PhysicsWorld,
        position: [f32; 3],
        radius: f32,
        half_height: f32,
        mass: f32,
    ) -> Self {
        let shape = CollisionShape::Capsule {
            radius,
            half_height,
        };
        let mut body = RigidBody::new(position, mass, shape);
        body.inv_inertia = [0.0; 9];
        // Its motor moves it. Friction would only make it stick to walls.
        (body.friction, body.rolling_friction) = (0.0, 0.0);
        Self {
            body: world.add_body(body),
            max_slope: 0.87,
            acceleration: [40.0, 8.0],
            ground: None,
        }
    }

    /// Sets the velocity for the next step from the wish and from what it stands on.
    pub fn walk(&mut self, world: &mut PhysicsWorld, wish: [f32; 3], jump: Option<f32>, dt: f32) {
        self.find_ground(world);
        let standing = self.ground.filter(|g| g.walkable);
        let gravity = world.state.config.gravity_vector();
        let carried = standing.map_or([0.0; 3], |g| {
            world.state.rigid_bodies[g.body].velocity_at(g.point)
        });
        let body = &mut world.state.rigid_bodies[self.body];
        let mut own = sub(body.v, carried);
        if let Some(g) = standing {
            own = approach(own, along_slope(wish, g.normal), self.acceleration[0] * dt);
            if let Some(speed) = jump {
                own[1] = own[1].max(0.0) + speed;
            } else {
                // Without friction it would slide down the slope.
                let down = mul_add(gravity, g.normal, -dot(gravity, g.normal));
                body.force = mul_add(body.force, down, -1.0 / body.inv_mass);
            }
        } else {
            let sideways = approach(level(own), level(wish), self.acceleration[1] * dt);
            own = [sideways[0], own[1], sideways[2]];
        }
        body.v = add(own, carried);
        if len(wish) > 0.0 || jump.is_some() {
            body.wake();
        }
    }

    fn find_ground(&mut self, world: &PhysicsWorld) {
        let feet = world.state.rigid_bodies[self.body].world_shape();
        let mut best: Option<Footing> = None;
        let filter = Filter::without(std::slice::from_ref(&self.body));
        world.contacts_of(&feet, 0.03, filter, &mut |body, m| {
            let normal = neg(m.normal);
            if normal[1] > 0.05 && best.is_none_or(|b| normal[1] > b.normal[1]) {
                best = Some(Footing {
                    body,
                    normal,
                    point: m.points()[0].on_b,
                    walkable: normal[1] >= self.max_slope.cos(),
                });
            }
        });
        self.ground = best;
    }
}
