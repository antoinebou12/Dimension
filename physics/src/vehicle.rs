//! Cars, tanks and motorcycles whose wheels are springs and friction instead of bodies.
//!
//! Each wheel drops a ball of its size from its mount to the ground. The spring pushes the car up, and the tire
//! holds on to the ground with at most its grip times that force. An engine with gears turns the
//! wheels. This is cheaper and calmer than wheels that are bodies of their own.

use crate::body::{CollisionShape, RigidBody, WorldShape};
use crate::math_util::{
    V3, add, cross, dot, len, mat_vec, mul_add, neg, normalize_or, rotate, scale, sub,
};
use crate::query::Filter;
use crate::shapes::Part;
use crate::world::PhysicsWorld;
use collision::Motion;
use std::f32::consts::{FRAC_1_SQRT_2, TAU};

/// A wheel, described in the coordinates of the car: y is up and z is ahead.
#[derive(Clone, Debug, PartialEq)]
pub struct Wheel {
    /// Center of the wheel when the spring is fully pressed.
    pub mount: [f32; 3],
    /// Radius in meters.
    pub radius: f32,
    /// Width in meters.
    pub width: f32,
    /// How far the wheel can drop below the mount.
    pub travel: f32,
    /// How much of the travel the weight of the car uses up at rest, from 0 to 1.
    pub sag: f32,
    /// Damping ratio of the spring: 1 stops without a swing.
    pub damping: f32,
    /// Friction ahead and sideways.
    pub grip: [f32; 2],
    /// How much of the steering angle it takes. Negative steers the other way.
    pub steering: f32,
    /// Strength of the brake in N·m.
    pub brake: f32,
    /// Number of the axle that turns it. Wheels of the same axle always turn together, like those
    /// of a track.
    pub axle: usize,

    /// Steering angle in radians.
    pub angle: f32,
    /// How far it hangs below the mount.
    pub drop: f32,
    /// What it stands on: body, point and unit normal.
    pub contact: Option<(usize, [f32; 3], [f32; 3])>,
    /// Force of the spring in N.
    pub load: f32,
    /// Force of the ground on the tire in N, in the world.
    pub traction: [f32; 3],
    /// Share of the grip that is used. At 1, the tire slides.
    pub slip: f32,
    /// How far it has turned, in radians, for the picture.
    pub turned: f32,
}

impl Wheel {
    /// A wheel with common settings, on an axle of its own.
    #[must_use]
    pub fn new(mount: [f32; 3], radius: f32, axle: usize) -> Self {
        Self {
            mount,
            radius,
            width: 0.7 * radius,
            travel: 0.3,
            sag: 0.4,
            damping: 0.7,
            grip: [1.2, 1.1],
            steering: 0.0,
            brake: 1500.0,
            axle,
            angle: 0.0,
            drop: 0.0,
            contact: None,
            load: 0.0,
            traction: [0.0; 3],
            slip: 0.0,
            turned: 0.0,
        }
    }
}

/// Something that turns together: a wheel, or all wheels of a track.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Axle {
    /// Speed in rad/s. Positive rolls ahead.
    pub speed: f32,
    /// Moment of inertia in kg·m².
    pub inertia: f32,
    /// Share of the engine's torque that it gets.
    pub drive: f32,
    /// Side of a tank: 1 for the left track and −1 for the right one. 0 for others.
    pub side: f32,
}

/// An engine with a gearbox that shifts by itself.
#[derive(Clone, Debug, PartialEq)]
pub struct Engine {
    /// Largest torque in N·m.
    pub torque: f32,
    /// Slowest and fastest speed in turns per minute.
    pub range: [f32; 2],
    /// Turns of the engine for one turn of the wheels, for each gear ahead.
    pub gears: Vec<f32>,
    /// The same for the way back.
    pub reverse: f32,
    /// Present gear: −1 is back, 1 is the first one.
    pub gear: i32,
    /// Present speed in turns per minute.
    pub rpm: f32,
    /// Seconds until the clutch grips again after a shift.
    pub pause: f32,
}

impl Default for Engine {
    fn default() -> Self {
        Self {
            torque: 320.0,
            range: [900.0, 6500.0],
            gears: vec![12.0, 7.5, 5.2, 3.9, 3.1],
            reverse: 12.0,
            gear: 1,
            rpm: 900.0,
            pause: 0.0,
        }
    }
}

impl Engine {
    /// Torque at full throttle for a speed: strongest a little above the middle.
    #[must_use]
    pub fn torque_at(&self, rpm: f32) -> f32 {
        let [_, high] = self.range;
        let x = (rpm / high).clamp(0.0, 1.1);
        self.torque * (1.0 - 1.6 * (x - 0.6) * (x - 0.6)).max(0.0) * f32::from(rpm < high)
    }

    fn ratio(&self) -> f32 {
        if self.gear < 0 {
            -self.reverse
        } else {
            let last = self.gears.len().max(1) - 1;
            let k = (self.gear.max(1) as usize - 1).min(last);
            self.gears.get(k).copied().unwrap_or(10.0)
        }
    }

    /// Follows the wheels, shifts, and returns the torque on them.
    fn run(&mut self, wheel_speed: f32, throttle: f32, dt: f32) -> f32 {
        let turning = wheel_speed * self.ratio() * 60.0 / TAU;
        self.rpm = turning.clamp(self.range[0], self.range[1] * 1.05);
        self.pause = (self.pause - dt).max(0.0);
        if self.pause == 0.0 && self.gear > 0 {
            let [_, high] = self.range;
            if self.rpm > 0.85 * high && (self.gear as usize) < self.gears.len() {
                self.gear += 1;
                self.pause = 0.25;
            } else if self.rpm < 0.4 * high && self.gear > 1 {
                self.gear -= 1;
                self.pause = 0.25;
            }
        }
        if self.pause > 0.0 {
            return 0.0;
        }
        self.torque_at(turning.max(self.range[0])) * throttle.abs() * self.ratio()
    }
}

/// How a vehicle turns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Steering {
    /// Some wheels turn by at most this angle.
    Wheels(f32),
    /// Both tracks run at different speeds.
    Tracks,
    /// The front wheel turns by at most the first angle, and the rider leans into the curve, at most
    /// by the second one.
    Lean(f32, f32),
}

/// What the driver does, each from −1 to 1 or from 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Controls {
    /// Forward (1) or back (−1). Against the motion, it brakes.
    pub throttle: f32,
    /// To the left (−1) or to the right (1), as the driver sees it.
    pub steer: f32,
    /// All brakes.
    pub brake: f32,
    /// Only the brakes of the wheels that the engine turns.
    pub hand_brake: f32,
}

/// A body on wheels.
///
/// # Examples
///
/// ```
/// use physics::{Controls, PhysicsWorld, Vehicle};
/// let mut world = PhysicsWorld::new();
/// world.add_ground(0.0);
/// let mut car = Vehicle::car(&mut world, [0.0, 1.0, 0.0]);
/// let gas = Controls { throttle: 1.0, ..Controls::default() };
/// for _ in 0..180 {
///     car.drive(&mut world, gas, 1.0 / 60.0);
///     world.step(1.0 / 60.0);
/// }
/// assert!(car.speed(&world) > 10.0); // 36 km/h after 3 s
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Vehicle {
    /// Index of its body.
    pub body: usize,
    /// All wheels.
    pub wheels: Vec<Wheel>,
    /// What turns them.
    pub axles: Vec<Axle>,
    /// The engine.
    pub engine: Engine,
    /// How it turns.
    pub steering: Steering,
    /// Stiffness of the bars that press the inner wheels down in a curve, from 0 to 1.
    pub anti_roll: f32,
    /// Drag of the air in N per (m/s)².
    pub air: f32,
}

/// A wheel on the ground during one step.
struct Hold {
    wheel: usize,
    arm: V3,
    ahead: V3,
    side: V3,
    other: usize,
    point: V3,
    /// Inverse mass that a push along each direction feels.
    mobility: [f32; 2],
    limit: f32,
    push: [f32; 2],
}

impl Vehicle {
    /// A body with wheels and without an engine to speak of. Set the rest yourself.
    #[must_use]
    pub fn new(body: usize, wheels: Vec<Wheel>, axles: Vec<Axle>, steering: Steering) -> Self {
        Self {
            body,
            wheels,
            axles,
            engine: Engine::default(),
            steering,
            anti_roll: 0.3,
            air: 0.5,
        }
    }

    /// Adds a small car with a mass of 1200 kg that drives with its rear wheels.
    pub fn car(world: &mut PhysicsWorld, at: [f32; 3]) -> Self {
        let parts = vec![
            block([0.85, 0.22, 1.9], [0.0, 0.0, 0.0]),
            block([0.7, 0.24, 0.85], [0.0, 0.46, -0.2]),
        ];
        let (body, middle) = add_parts(world, at, parts, 1200.0);
        let mut wheels = Vec::new();
        for (k, (x, z)) in [(-0.8, 1.25), (0.8, 1.25), (-0.8, -1.25), (0.8, -1.25)]
            .into_iter()
            .enumerate()
        {
            let mut wheel = Wheel::new(sub([x, 0.0, z], middle), 0.34, k);
            wheel.steering = if z > 0.0 { 1.0 } else { 0.0 };
            wheels.push(wheel);
        }
        let axle = |drive| Axle {
            speed: 0.0,
            inertia: 1.2,
            drive,
            side: 0.0,
        };
        let axles = vec![axle(0.0), axle(0.0), axle(0.5), axle(0.5)];
        Self::new(body, wheels, axles, Steering::Wheels(0.6))
    }

    /// Adds a tank with a mass of 9 t and seven wheels on each track.
    pub fn tank(world: &mut PhysicsWorld, at: [f32; 3]) -> Self {
        let gun = CollisionShape::Cylinder {
            half_height: 0.9,
            bottom: 0.08,
            top: 0.06,
        };
        let ahead = [FRAC_1_SQRT_2, FRAC_1_SQRT_2, 0.0, 0.0];
        let parts = vec![
            block([0.9, 0.35, 2.3], [0.0, 0.0, 0.0]),
            block([0.65, 0.22, 0.8], [0.0, 0.57, -0.2]),
            Part::new(gun, [0.0, 0.6, 1.5]).turned(ahead),
        ];
        let (body, middle) = add_parts(world, at, parts, 9000.0);
        let mut wheels = Vec::new();
        for (axle, side) in [(0, -1.0), (1, 1.0)] {
            for k in 0..7 {
                let z = 2.0 * (k as f32 / 3.0 - 1.0);
                // The first and the last wheel sit higher, to climb.
                let lift = if k == 0 || k == 6 { 0.18 } else { 0.0 };
                let mount = sub([1.15 * side, -0.05 + lift, z], middle);
                let mut wheel = Wheel::new(mount, 0.32, axle);
                (wheel.width, wheel.travel) = (0.45, 0.25);
                (wheel.grip, wheel.brake) = ([1.3, 0.7], 4000.0);
                wheels.push(wheel);
            }
        }
        let axle = |side| Axle {
            speed: 0.0,
            inertia: 60.0,
            drive: 0.5,
            side,
        };
        let mut tank = Self::new(body, wheels, vec![axle(-1.0), axle(1.0)], Steering::Tracks);
        tank.engine.torque = 1500.0;
        tank.engine.range = [600.0, 3000.0];
        tank.engine.gears = vec![14.0, 9.0, 6.5];
        tank.engine.reverse = 14.0;
        tank.air = 3.0;
        tank
    }

    /// Adds a motorcycle with a rider, 260 kg together.
    pub fn motorcycle(world: &mut PhysicsWorld, at: [f32; 3]) -> Self {
        let rider = CollisionShape::Capsule {
            radius: 0.17,
            half_height: 0.28,
        };
        let parts = vec![
            block([0.12, 0.22, 0.55], [0.0, 0.0, 0.0]),
            Part::new(rider, [0.0, 0.55, -0.2]),
        ];
        let (body, middle) = add_parts(world, at, parts, 260.0);
        let wheels = [0.72, -0.72].into_iter().enumerate().map(|(k, z)| {
            let mut wheel = Wheel::new(sub([0.0, -0.05, z], middle), 0.31, k);
            (wheel.width, wheel.travel) = (0.14, 0.25);
            (wheel.grip, wheel.brake) = ([1.3, 1.6], 600.0);
            wheel.steering = if z > 0.0 { 1.0 } else { 0.0 };
            wheel
        });
        let axle = |drive| Axle {
            speed: 0.0,
            inertia: 0.6,
            drive,
            side: 0.0,
        };
        let mut bike = Self::new(
            body,
            wheels.collect(),
            vec![axle(0.0), axle(1.0)],
            Steering::Lean(0.6, 0.85),
        );
        bike.engine.torque = 95.0;
        bike.engine.range = [1200.0, 10000.0];
        bike.engine.gears = vec![14.0, 10.0, 8.0, 6.6, 5.7];
        bike.anti_roll = 0.0;
        bike.air = 0.35;
        bike
    }

    /// Speed ahead in m/s.
    #[must_use]
    pub fn speed(&self, world: &PhysicsWorld) -> f32 {
        let b = &world.state.rigid_bodies[self.body];
        dot(b.v, rotate(&b.q, [0.0, 0.0, 1.0]))
    }

    /// Center and orientation of a wheel in the world. Its axle is the x axis.
    #[must_use]
    pub fn wheel_pose(&self, world: &PhysicsWorld, wheel: usize) -> ([f32; 3], [f32; 4]) {
        use mathlib::math3d::quat_mul;
        let (b, w) = (&world.state.rigid_bodies[self.body], &self.wheels[wheel]);
        let place = b.to_world(sub(w.mount, [0.0, w.drop, 0.0]));
        let about = |half: f32, axis: V3| {
            let (s, c) = half.sin_cos();
            [c, s * axis[0], s * axis[1], s * axis[2]]
        };
        let steer = about(0.5 * w.angle, [0.0, 1.0, 0.0]);
        let roll = about(0.5 * w.turned, [1.0, 0.0, 0.0]);
        (place, quat_mul(&b.q, &quat_mul(&steer, &roll)))
    }

    /// Puts the forces of one step on the car and on what it stands on. Call it before each step of
    /// the world.
    pub fn drive(&mut self, world: &mut PhysicsWorld, controls: Controls, dt: f32) {
        let gravity = len(world.state.config.gravity_vector());
        let speed = self.speed(world);
        self.steer(world, controls, speed, gravity, dt);
        self.find_ground(world);
        self.press_springs(world, gravity, dt);

        let driven: f32 = self.axles.iter().map(|a| a.drive.abs()).sum();
        let turning = self.axles.iter().map(|a| a.speed * a.drive.abs());
        let turning = turning.sum::<f32>() / driven.max(1e-6);
        let throttle = controls.throttle.clamp(-1.0, 1.0);
        // Gas against the motion is a brake first.
        let against = throttle * speed < 0.0 && speed.abs() > 0.5;
        if !against && throttle != 0.0 {
            let back = throttle < 0.0;
            if back != (self.engine.gear < 0) {
                self.engine.gear = if back { -1 } else { 1 };
            }
        }
        let gas = if against { 0.0 } else { throttle };
        let mut torque = self.engine.run(turning, gas, dt);
        let mut brake = controls
            .brake
            .max(if against { throttle.abs() } else { 0.0 });
        if let Steering::Lean(..) = self.steering {
            // A rider holds back before the bike goes over its rear or its front wheel.
            let mass = 1.0 / world.state.rigid_bodies[self.body].inv_mass;
            let most = 0.4 * mass * gravity * self.base() / self.height().max(0.1);
            let most = most * self.wheels[0].radius;
            torque = torque.clamp(-most, most);
            let full: f32 = self.wheels.iter().map(|w| w.brake).sum();
            brake = brake.min(most / full.max(1e-6));
        }
        // Without gas, the engine slows the car down a little.
        let coast = if gas == 0.0 { 0.04 } else { 0.0 };

        for (k, axle) in self.axles.iter_mut().enumerate() {
            let mut push = torque * axle.drive;
            if self.steering == Steering::Tracks && axle.side != 0.0 {
                let turn = controls.steer.clamp(-1.0, 1.0);
                let full = self.engine.torque * self.engine.ratio().abs() * axle.drive;
                push += axle.side * turn * full * if gas == 0.0 { 0.7 } else { 0.9 };
            }
            axle.speed += push / axle.inertia * dt;
            let own = self.wheels.iter().filter(|w| w.axle == k);
            let hand = if axle.drive != 0.0 {
                controls.hand_brake
            } else {
                0.0
            };
            let turns = self.steering == Steering::Tracks && controls.steer != 0.0;
            let still = if gas == 0.0 && !turns { coast } else { 0.0 };
            let stop: f32 = own
                .map(|w| w.brake * brake.max(2.0 * hand).max(still))
                .sum();
            let most = stop / axle.inertia * dt;
            axle.speed -= axle.speed.clamp(-most, most);
        }
        self.hold_ground(world, brake.max(controls.hand_brake), dt);
        for w in &mut self.wheels {
            w.turned = (w.turned + self.axles[w.axle].speed * dt) % TAU;
        }
        let b = &mut world.state.rigid_bodies[self.body];
        let drag = scale(b.v, -self.air * len(b.v));
        b.force = add(b.force, drag);
    }

    /// Distance between the first and the last wheel.
    fn base(&self) -> f32 {
        let along = self.wheels.iter().map(|w| w.mount[2]);
        let [back, front] = along.fold([f32::MAX, f32::MIN], |r, z| [r[0].min(z), r[1].max(z)]);
        (front - back).max(0.1)
    }

    /// Height of the center of mass above the ground.
    fn height(&self) -> f32 {
        let below = self.wheels.iter().map(|w| w.radius + w.drop - w.mount[1]);
        below.fold(0.0, f32::max)
    }

    fn steer(
        &mut self,
        world: &mut PhysicsWorld,
        controls: Controls,
        speed: f32,
        gravity: f32,
        dt: f32,
    ) {
        // Seen from behind, x points to the left.
        let wish = -controls.steer.clamp(-1.0, 1.0);
        let base = self.base();
        let goal = match self.steering {
            Steering::Tracks => return,
            Steering::Wheels(most) => wish * most / (1.0 + 0.004 * speed * speed),
            Steering::Lean(most, lean) => {
                // Turn only as far as the lean can hold.
                let sharp = lean.tan() * gravity / (speed * speed).max(0.1);
                wish * most.min((base * sharp).atan())
            }
        };
        for w in &mut self.wheels {
            // All wheels turn around the same point, so the inner one turns more.
            let around = if goal == 0.0 {
                0.0
            } else {
                base / goal.tan() - w.mount[0]
            };
            let own = if around == 0.0 {
                goal
            } else {
                (base / around).atan()
            };
            let step = 3.0 * dt;
            w.angle += (own * w.steering - w.angle).clamp(-step, step);
        }
        if let Steering::Lean(_, most) = self.steering {
            let front = self.wheels.iter().find(|w| w.steering > 0.0);
            let bend = front.map_or(0.0, |w| w.angle.tan() / base);
            // Weight and centrifugal force meet in the line of the wheels.
            let lean = (speed * speed * bend / gravity.max(0.1)).atan();
            let lean = lean.clamp(-most, most);
            let b = &mut world.state.rigid_bodies[self.body];
            let ahead = rotate(&b.q, [0.0, 0.0, 1.0]);
            let level = normalize_or(cross([0.0, 1.0, 0.0], ahead), [1.0, 0.0, 0.0]);
            let up = cross(ahead, level);
            let goal = add(scale(up, lean.cos()), scale(level, lean.sin()));
            let now = rotate(&b.q, [0.0, 1.0, 0.0]);
            let miss = dot(cross(now, goal), ahead);
            let mass = 1.0 / dot(ahead, mat_vec(&b.inv_inertia_world(), ahead));
            // With tires that hold, more than the body has to turn. But if they slide, a torque for
            // all of it would throw the bike over.
            let rate = 12.0_f32.min(0.2 / dt);
            let torque = 2.0 * mass * rate * (rate * miss - 2.0 * dot(b.omega, ahead));
            b.torque = mul_add(b.torque, ahead, torque);
            b.wake();
        }
    }

    /// Drops every wheel until it stands on something.
    fn find_ground(&mut self, world: &PhysicsWorld) {
        let b = &world.state.rigid_bodies[self.body];
        let down = rotate(&b.q, [0.0, -1.0, 0.0]);
        let skip = [self.body];
        for w in &mut self.wheels {
            // Start above the mount, so that the wheel does not begin inside the ground.
            let start = add(b.to_world(w.mount), scale(down, -0.5 * w.radius));
            let far = w.travel + 0.5 * w.radius;
            let ball = CollisionShape::Sphere { radius: w.radius };
            let ball = WorldShape::new(&ball, start, &[1.0, 0.0, 0.0, 0.0]);
            let hit = world.sweep(
                &ball,
                &Motion::slide(scale(down, far)),
                Filter::without(&skip),
            );
            let hit = hit.filter(|h| dot(h.normal, down) < -0.2);
            w.drop = hit.map_or(w.travel, |h| (h.fraction * far - 0.5 * w.radius).max(0.0));
            w.contact = hit.map(|h| (h.body, h.point, h.normal));
        }
    }

    fn press_springs(&mut self, world: &mut PhysicsWorld, gravity: f32, dt: f32) {
        let b = &world.state.rigid_bodies[self.body];
        let share = 1.0 / (b.inv_mass * self.wheels.len() as f32);
        let mut loads: Vec<f32> = Vec::with_capacity(self.wheels.len());
        for w in &self.wheels {
            let Some((other, point, normal)) = w.contact else {
                loads.push(0.0);
                continue;
            };
            let travel = w.travel.max(0.01);
            let stiffness = share * gravity / (w.sag.clamp(0.05, 1.0) * travel);
            let damping = 2.0 * w.damping * (stiffness * share).sqrt();
            let ground = world.state.rigid_bodies[other].velocity_at(point);
            let sinks = -dot(sub(b.velocity_at(point), ground), normal);
            // Implicit in the speed, so that light cars do not jump.
            let push = stiffness * (travel - w.drop + sinks * dt) + damping * sinks;
            let ease = 1.0 + dt * (damping + stiffness * dt) / share;
            // At the end of the way, hard rubber stops it.
            let end = if w.drop <= 0.0 {
                share * sinks.max(0.0) / dt
            } else {
                0.0
            };
            loads.push((push / ease).max(0.0) + 0.5 * end);
        }
        // Bars between the left and the right side lean against rolling.
        let old = loads.clone();
        for i in 0..self.wheels.len() {
            for j in i + 1..self.wheels.len() {
                let (a, b) = (&self.wheels[i], &self.wheels[j]);
                let opposite =
                    (a.mount[2] - b.mount[2]).abs() < 0.05 && a.mount[0] * b.mount[0] < 0.0;
                if opposite && old[i] > 0.0 && old[j] > 0.0 {
                    let shift = 0.5 * self.anti_roll * (old[i] - old[j]);
                    loads[i] += shift;
                    loads[j] = (loads[j] - shift).max(0.0);
                }
            }
        }
        for (w, load) in self.wheels.iter_mut().zip(loads) {
            w.load = load;
            if let Some((other, point, normal)) = w.contact {
                let push = scale(normal, load);
                let bodies = &mut world.state.rigid_bodies;
                bodies[self.body].apply_force(push, point);
                bodies[other].apply_force(neg(push), point);
            }
        }
    }

    /// Finds how hard each tire has to hold on so that it neither spins nor slides, as far as its
    /// grip allows.
    fn hold_ground(&mut self, world: &mut PhysicsWorld, brake: f32, dt: f32) {
        let gravity = world.state.config.gravity_vector();
        let bodies = &mut world.state.rigid_bodies;
        let b = &bodies[self.body];
        let inertia = b.inv_inertia_world();
        // Speeds at the end of the step if the tires did nothing.
        let mut v = mul_add(b.v, add(gravity, scale(b.force, b.inv_mass)), dt);
        let mut omega = mul_add(b.omega, mat_vec(&inertia, b.torque), dt);
        let mut holds = Vec::with_capacity(self.wheels.len());
        for (k, w) in self.wheels.iter_mut().enumerate() {
            (w.traction, w.slip) = ([0.0; 3], 0.0);
            let Some((other, point, normal)) = w.contact else {
                continue;
            };
            let (s, c) = w.angle.sin_cos();
            let ahead = rotate(&b.q, [s, 0.0, c]);
            let ahead = normalize_or(mul_add(ahead, normal, -dot(ahead, normal)), ahead);
            let side = cross(normal, ahead);
            let arm = sub(point, b.x);
            let feels = |n: V3| {
                let turn = cross(arm, n);
                let o = &bodies[other];
                let far = cross(sub(point, o.x), n);
                b.inv_mass
                    + dot(turn, mat_vec(&inertia, turn))
                    + o.inv_mass
                    + dot(far, mat_vec(&o.inv_inertia_world(), far))
            };
            let axle = &self.axles[w.axle];
            holds.push(Hold {
                wheel: k,
                arm,
                ahead,
                side,
                other,
                point,
                mobility: [
                    feels(ahead) + w.radius * w.radius / axle.inertia,
                    feels(side),
                ],
                limit: w.load * dt,
                push: [0.0; 2],
            });
        }
        let ground: Vec<V3> = holds
            .iter()
            .map(|h| bodies[h.other].velocity_at(h.point))
            .collect();
        for _ in 0..12 {
            for (h, ground) in holds.iter_mut().zip(&ground) {
                let w = &self.wheels[h.wheel];
                let axle = &mut self.axles[w.axle];
                let slides = sub(add(v, cross(omega, h.arm)), *ground);
                let spins = axle.speed * w.radius - dot(slides, h.ahead);
                let old = h.push;
                let want = [
                    old[0] + spins / h.mobility[0],
                    old[1] - dot(slides, h.side) / h.mobility[1],
                ];
                // The grip is an oval: what goes ahead is missing in the curve.
                let used = (want[0] / w.grip[0]).hypot(want[1] / w.grip[1]);
                let keep = (h.limit / used.max(1e-9)).min(1.0);
                h.push = want.map(|p| p * keep);
                let change = [h.push[0] - old[0], h.push[1] - old[1]];
                let p = mul_add(scale(h.ahead, change[0]), h.side, change[1]);
                v = mul_add(v, p, bodies[self.body].inv_mass);
                omega = add(omega, mat_vec(&inertia, cross(h.arm, p)));
                axle.speed -= change[0] * w.radius / axle.inertia;
            }
        }
        for h in &holds {
            let w = &mut self.wheels[h.wheel];
            let push = mul_add(scale(h.ahead, h.push[0]), h.side, h.push[1]);
            w.traction = scale(push, 1.0 / dt);
            let used = (h.push[0] / w.grip[0]).hypot(h.push[1] / w.grip[1]);
            w.slip = if h.limit > 0.0 { used / h.limit } else { 0.0 };
            bodies[self.body].apply_force(w.traction, h.point);
            bodies[h.other].apply_force(neg(w.traction), h.point);
        }
        let parked = brake > 0.0 || holds.is_empty();
        if parked && len(v) < 0.02 {
            for a in &mut self.axles {
                a.speed = 0.0;
            }
        }
    }
}

fn block(half_extents: V3, at: V3) -> Part {
    Part::new(CollisionShape::Box { half_extents }, at)
}

/// Adds a body of several parts. Returns it and its center of mass relative to `at`.
fn add_parts(world: &mut PhysicsWorld, at: V3, parts: Vec<Part>, mass: f32) -> (usize, V3) {
    let volume: f32 = parts.iter().map(|p| p.shape.volume()).sum();
    let moved = |p: Part| Part {
        at: add(p.at, at),
        ..p
    };
    let parts = parts.into_iter().map(moved).collect();
    let mut body = RigidBody::from_parts(parts, mass / volume).expect("the parts have a volume");
    body.friction = 0.6;
    let middle = sub(body.x, at);
    (world.add_body(body), middle)
}
