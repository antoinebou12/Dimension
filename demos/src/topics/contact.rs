//! Bindings for the pages about magnets, friction and stable steps.
//!
//! The modules are `algorithms::fields::magnets`, `algorithms::mechanics::friction`,
//! `algorithms::mechanics::friction_heat` and `algorithms::mechanics::stability`. The page about
//! magnets counts in centimeters.

use super::fields::colored;
use algorithms::fields::magnets::{
    Hand, Magnet, Magnets, Shape, Wall, dipole_force, gap, interaction,
};
use algorithms::mechanics::friction::{
    Limit, Puck, Pulled, StickSlip, Support, Surface, slip_angle, stopping_distance,
};
use algorithms::mechanics::friction_heat::{HeatedTable, Tabletop, Warmth};
use algorithms::mechanics::stability::{Method, Net, Spring, exact_growth, region};
use algorithms::more_statistic::Pcg32;
use wasm_bindgen::prelude::*;

const CENTI: f64 = 1e-2;
const GRAVITY: f64 = 9.81;

fn length(v: [f64; 3]) -> f64 {
    v.iter().map(|x| x * x).sum::<f64>().sqrt()
}

/// Neodymium magnets with a radius of 5 mm.
fn magnet_shape(balls: usize, tesla: f64) -> Result<Shape, String> {
    if !(1..=8).contains(&balls) || !(0.0..=1.5).contains(&tesla) {
        return Err(format!("no magnets with {balls} balls and {tesla} T"));
    }
    Ok(Shape {
        radius: 0.5 * CENTI,
        balls,
        density: 7500.0,
        remanence: tesla,
    })
}

/// Half of the width and depth of the room with the magnets, and its height, in centimeters.
const ROOM: [f64; 3] = [20.0, 13.0, 18.0];

/// Half of the width and height of the table that is seen from above, in centimeters.
const TABLE: [f64; 2] = [20.0, 10.0];

/// A hand is a bit stronger than the strongest magnets of the page, in newtons.
const HAND: f64 = 40.0;

/// Magnets in a room, on its floor or without gravity, or in the plane of the page.
#[wasm_bindgen]
pub struct MagnetScene {
    scene: Magnets,
    random: Pcg32,
    /// Whether everything stays in the plane z = 0.
    flat: bool,
}

#[wasm_bindgen]
impl MagnetScene {
    /// `count` magnets made of `balls` dipoles each, at places that do not touch. `place` is
    /// `tray` for the floor of a room, `space` for the room without gravity, or `table` for a flat
    /// table that is seen from above.
    #[wasm_bindgen(constructor)]
    pub fn new(
        count: usize,
        balls: usize,
        tesla: f64,
        place: &str,
        seed: u32,
    ) -> Result<Self, String> {
        if count > 30 {
            return Err(format!("{count} magnets do not fit into the room"));
        }
        let shape = magnet_shape(balls, tesla)?;
        let mut scene = Magnets::new(shape);
        let wall = |normal, offset| Wall { normal, offset };
        let [width, depth, height] = ROOM.map(|v| v * CENTI);
        let flat = place == "table";
        scene.walls = match place {
            "table" => {
                let [width, height] = TABLE.map(|v| v * CENTI);
                vec![
                    wall([1.0, 0.0, 0.0], -width),
                    wall([-1.0, 0.0, 0.0], -width),
                    wall([0.0, 1.0, 0.0], -height),
                    wall([0.0, -1.0, 0.0], -height),
                ]
            }
            "tray" | "space" => vec![
                wall([0.0, 1.0, 0.0], 0.0),
                wall([0.0, -1.0, 0.0], -height),
                wall([1.0, 0.0, 0.0], -width),
                wall([-1.0, 0.0, 0.0], -width),
                wall([0.0, 0.0, 1.0], -depth),
                wall([0.0, 0.0, -1.0], -depth),
            ],
            _ => return Err(format!("unknown place for magnets: {place}")),
        };
        scene.gravity[1] = if place == "tray" { -GRAVITY } else { 0.0 };
        scene.drag = 0.8;
        let mut random = Pcg32::new(u64::from(seed));
        let reach = shape.half_length() + 2.0 * shape.radius;
        // With luck, a new place is free. If not, the next try allows a smaller distance.
        let mut free = if flat { 3.0 } else { 1.5 } * CENTI;
        while scene.magnets.len() < count {
            let mut any = || 2.0 * random.unit() - 1.0;
            let [x, y, z, a, b, c] = [0; 6].map(|_| any());
            let side = |t: f64, half: f64| t * (half - reach);
            let (at, axis) = match place {
                "table" => {
                    let [width, height] = TABLE.map(|v| v * CENTI);
                    ([side(x, width), side(y, height), 0.0], [a, b, 0.0])
                }
                "tray" => ([side(x, width), shape.radius, side(z, depth)], [a, 0.0, c]),
                _ => {
                    let above = 0.5 * height * (1.0 + 0.5 * y);
                    ([side(x, width), above, side(z, depth)], [a, b, c])
                }
            };
            let new = Magnet::at_rest(at, axis);
            if scene.magnets.iter().all(|m| gap(&shape, m, &new) > free) {
                scene.magnets.push(new);
            }
            free *= 0.99;
        }
        Ok(Self {
            scene,
            random,
            flat,
        })
    }

    /// Remanence of the material in teslas.
    #[wasm_bindgen(js_name = setStrength)]
    pub fn set_strength(&mut self, tesla: f64) -> Result<(), String> {
        self.scene.shape = magnet_shape(self.scene.shape.balls, tesla)?;
        Ok(())
    }

    /// Friction coefficient of everything that touches, and of the table below.
    #[wasm_bindgen(js_name = setFriction)]
    pub fn set_friction(&mut self, coefficient: f64) {
        self.scene.friction = coefficient.clamp(0.0, 2.0);
        if self.flat {
            self.scene.table = self.scene.friction * GRAVITY;
        }
    }

    /// Lets time pass, at most a tenth of a second. Returns the number of steps.
    pub fn advance(&mut self, seconds: f64) -> usize {
        self.scene.advance(seconds.clamp(0.0, 0.1))
    }

    /// Number of steps that one second needs, with magnets of this strength.
    #[wasm_bindgen(js_name = stepsPerSecond)]
    pub fn steps_per_second(&self) -> f64 {
        1.0 / self.scene.largest_step()
    }

    /// Place and direction of each magnet, six numbers each.
    pub fn magnets(&self) -> Vec<f64> {
        let flat = |m: &Magnet| [m.place.map(|v| v / CENTI), m.axis].concat();
        self.scene.magnets.iter().flat_map(flat).collect()
    }

    /// Direction and strength in milliteslas of the field on the floor or in the plane of the
    /// table, four numbers for each place of a grid, row by row.
    pub fn compass(&self, columns: usize, rows: usize) -> Vec<f64> {
        let at = |i: usize, n: usize, half: f64| (2 * i + 1) as f64 / n as f64 * half - half;
        let [wide, high] = if self.flat { TABLE } else { [ROOM[0], ROOM[1]] };
        let needle = |i: usize| {
            let first = at(i % columns, columns, wide * CENTI);
            let second = at(i / columns, rows, high * CENTI);
            let place = if self.flat {
                [first, second, 0.0]
            } else {
                [first, 0.0, second]
            };
            let field = self.scene.field(place);
            let size = length(field);
            let [x, y, z] = field.map(|v| if size > 0.0 { v / size } else { 0.0 });
            [x, y, z, 1e3 * size]
        };
        let count = columns.min(100) * rows.min(100);
        (0..count).flat_map(needle).collect()
    }

    /// The magnet that a ray hits first, and the place on its axis. Empty if it hits none.
    pub fn pick(&self, origin: &[f64], direction: &[f64]) -> Result<Vec<f64>, String> {
        let origin = vector(origin)?.map(|v| v * CENTI);
        let found = self.scene.pick(origin, vector(direction)?);
        Ok(found.map_or(vec![], |(i, along)| vec![i as f64, along / CENTI]))
    }

    /// Takes a magnet at a place on its axis and pulls this place to a target.
    pub fn hold(&mut self, magnet: usize, along: f64, target: &[f64]) -> Result<(), String> {
        let half = self.scene.shape.half_length();
        let mut target = vector(target)?.map(|v| v * CENTI);
        if self.flat {
            target[2] = 0.0;
        }
        self.scene.hand = Some(Hand {
            magnet,
            along: (along * CENTI).clamp(-half, half),
            target,
            strength: HAND,
        });
        Ok(())
    }

    #[wasm_bindgen(js_name = letGo)]
    pub fn let_go(&mut self) {
        self.scene.hand = None;
    }

    /// Swaps the poles of one magnet.
    pub fn flip(&mut self, magnet: usize) {
        if let Some(magnet) = self.scene.magnets.get_mut(magnet) {
            magnet.axis = magnet.axis.map(|v| -v);
        }
    }

    /// Kicks each magnet in a random direction.
    pub fn shake(&mut self) {
        for magnet in &mut self.scene.magnets {
            magnet.velocity = [0; 3].map(|_| 3.0 * self.random.unit() - 1.5);
            if self.flat {
                magnet.velocity[2] = 0.0;
            }
        }
    }

    /// The magnetic force on each magnet in newtons, three numbers each.
    pub fn pulls(&self) -> Vec<f64> {
        self.forces().concat()
    }

    fn forces(&self) -> Vec<[f64; 3]> {
        let Magnets { magnets, shape, .. } = &self.scene;
        let on = |(i, a): (usize, &Magnet)| {
            let others = magnets.iter().enumerate().filter(|(j, _)| *j != i);
            let forces = others.map(|(_, b)| interaction(shape, a, b).force);
            forces.fold([0.0; 3], |s, f| [0, 1, 2].map(|k| s[k] + f[k]))
        };
        magnets.iter().enumerate().map(on).collect()
    }

    /// The largest magnetic force on one magnet, in newtons and as a multiple of its weight.
    #[wasm_bindgen(js_name = strongestPull)]
    pub fn strongest_pull(&self) -> Vec<f64> {
        let sizes = self.forces().into_iter().map(length);
        let most = sizes.fold(0.0, f64::max);
        vec![most, most / (self.scene.shape.mass() * GRAVITY)]
    }

    /// The largest gap in centimeters at which two magnets in one line pull harder than friction
    /// with the table can hold, up to one meter. 0 if they do not even move when they touch.
    #[wasm_bindgen(js_name = jumpGap)]
    pub fn jump_gap(&self) -> f64 {
        let shape = &self.scene.shape;
        let touching = 2.0 * (shape.half_length() + shape.radius) / CENTI;
        let holds = self.scene.table * shape.mass();
        let moves = |gap: f64| {
            let [a, b] = magnet_pair(touching + gap, 0.0, 0.0);
            length(interaction(shape, &b, &a).force) > holds
        };
        let (mut low, mut high) = (0.0, 100.0);
        for _ in 0..50 {
            let middle = 0.5 * (low + high);
            if moves(middle) {
                low = middle;
            } else {
                high = middle;
            }
        }
        low
    }

    /// For each magnet, 1 if it touches another one and 0 if not.
    pub fn touches(&self) -> Vec<u8> {
        let Magnets { magnets, shape, .. } = &self.scene;
        let touches = |i: usize| {
            let near = |j: usize| j != i && gap(shape, &magnets[i], &magnets[j]) < 1e-4;
            u8::from((0..magnets.len()).any(near))
        };
        (0..magnets.len()).map(touches).collect()
    }

    /// Number of magnets that touch at least one other.
    pub fn touching(&self) -> usize {
        self.touches().iter().filter(|&&t| t == 1).count()
    }
}

fn vector(v: &[f64]) -> Result<[f64; 3], String> {
    match <[f64; 3]>::try_from(v) {
        Ok(v) if v.iter().all(|x| x.is_finite()) => Ok(v),
        _ => Err(format!("expected three finite numbers, got {v:?}")),
    }
}

/// Two magnets in the plane of the page. The first one lies along x with its middle at 0. The
/// second one is at `x` and `y`, in centimeters, and is turned by `angle`, in radians.
fn magnet_pair(x: f64, y: f64, angle: f64) -> [Magnet; 2] {
    let first = Magnet::at_rest([0.0; 3], [1.0, 0.0, 0.0]);
    let place = [x * CENTI, y * CENTI, 0.0];
    let axis = [angle.cos(), angle.sin(), 0.0];
    [first, Magnet::at_rest(place, axis)]
}

/// Force on the second of two magnets (x and y, in newtons), the torque on the first and on the
/// second (newton meters), and the gap between them (centimeters).
#[wasm_bindgen(js_name = magnetPairForces)]
pub fn magnet_pair_forces(
    balls: usize,
    tesla: f64,
    x: f64,
    y: f64,
    angle: f64,
) -> Result<Vec<f64>, String> {
    let shape = magnet_shape(balls, tesla)?;
    let [first, second] = magnet_pair(x, y, angle);
    let on = interaction(&shape, &second, &first);
    let [own, other] = on.torques.map(|t| t[2]);
    let free = gap(&shape, &first, &second) / CENTI;
    Ok(vec![on.force[0], on.force[1], other, own, free])
}

/// How the force falls in one direction from the first magnet: the distance in centimeters, the
/// force between the two magnets, and the force between two single dipoles that are as strong.
/// Three numbers for each of `count` distances, from the one where they touch up to `far`.
#[wasm_bindgen(js_name = magnetForceCurve)]
pub fn magnet_force_curve(
    balls: usize,
    tesla: f64,
    direction: f64,
    angle: f64,
    far: f64,
    count: usize,
) -> Result<Vec<f64>, String> {
    let shape = magnet_shape(balls, tesla)?;
    let near = touching_distance(&shape, direction, angle);
    let whole = shape.ball_moment() * balls as f64;
    let count = count.clamp(2, 1000);
    let point = |i: usize| {
        let distance = near * (far / near).powf(i as f64 / (count - 1) as f64);
        let (sin, cos) = direction.sin_cos();
        let [first, second] = magnet_pair(distance * cos, distance * sin, angle);
        let bars = interaction(&shape, &second, &first).force;
        let [a, b] = [first, second].map(|m| m.axis.map(|v| v * whole));
        let dipoles = dipole_force(b, a, second.place, 0.0);
        [distance, length(bars), length(dipoles)]
    };
    Ok((0..count).flat_map(point).collect())
}

/// Distance in centimeters at which the two magnets touch, in one direction from the first.
#[wasm_bindgen(js_name = magnetTouchingDistance)]
pub fn magnet_touching_distance(balls: usize, direction: f64, angle: f64) -> Result<f64, String> {
    Ok(touching_distance(
        &magnet_shape(balls, 1.0)?,
        direction,
        angle,
    ))
}

fn touching_distance(shape: &Shape, direction: f64, angle: f64) -> f64 {
    let (sin, cos) = direction.sin_cos();
    let mut distance = 2.0 * (shape.half_length() + shape.radius) / CENTI;
    // Each round goes on by the gap, so it never goes too far.
    for _ in 0..200 {
        let [first, second] = magnet_pair(distance * cos, distance * sin, angle);
        distance -= gap(shape, &first, &second) / CENTI;
    }
    distance
}

/// By which power the force changes with the distance at one place: −4 for two dipoles.
#[wasm_bindgen(js_name = magnetForceSlope)]
pub fn magnet_force_slope(balls: usize, x: f64, y: f64, angle: f64) -> Result<f64, String> {
    let shape = magnet_shape(balls, 1.0)?;
    let force = |factor: f64| {
        let [first, second] = magnet_pair(factor * x, factor * y, angle);
        length(interaction(&shape, &second, &first).force)
    };
    Ok((force(1.001) / force(0.999)).ln() / (1.001_f64 / 0.999).ln())
}

/// A number from the page, if it lies in the range that makes sense.
fn within(value: f64, low: f64, high: f64, name: &str) -> Result<f64, String> {
    if (low..=high).contains(&value) {
        Ok(value)
    } else {
        Err(format!("{name} must be from {low} to {high}, got {value}"))
    }
}

/// The coefficients of a surface for forward, backward and sideways.
fn friction_limit(limit: &[f64]) -> Result<Limit, String> {
    let &[forward, backward, sideways] = limit else {
        return Err(format!("expected three coefficients, got {limit:?}"));
    };
    for value in [forward, backward, sideways] {
        within(value, 0.0, 3.0, "a friction coefficient")?;
    }
    Ok(Limit::one_way(forward, backward, sideways))
}

/// A block of 1 kg on ground that can be tilted, with a rope that pulls it along the ground.
///
/// `x` points down the slope.
#[wasm_bindgen]
pub struct FrictionSlope {
    surface: Surface,
    angle: f64,
    rope: f64,
    place: f64,
    velocity: f64,
    friction: f64,
}

#[wasm_bindgen]
impl FrictionSlope {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self {
            surface: Surface::even(0.5),
            angle: 0.0,
            rope: 0.0,
            place: 0.0,
            velocity: 0.0,
            friction: 0.0,
        }
    }

    /// Static and kinetic friction, the angle of the ground in degrees, and the pull of the rope in
    /// newtons.
    pub fn set(
        &mut self,
        resting: f64,
        sliding: f64,
        degrees: f64,
        rope: f64,
    ) -> Result<(), String> {
        let resting = within(resting, 0.0, 3.0, "static friction")?;
        self.surface = Surface {
            resting: Limit::circle(resting),
            sliding: Limit::circle(within(sliding, 0.0, resting, "kinetic friction")?),
        };
        self.angle = within(degrees, 0.0, 80.0, "the angle")?.to_radians();
        self.rope = within(rope, 0.0, 50.0, "the pull")?;
        Ok(())
    }

    /// Puts the block to a place in meters, at rest.
    pub fn put(&mut self, place: f64) {
        (self.place, self.velocity) = (place, 0.0);
    }

    /// Lets time pass, at most a tenth of a second.
    pub fn advance(&mut self, seconds: f64) {
        let steps = 100;
        let step = seconds.clamp(0.0, 0.1) / f64::from(steps);
        let (sin, cos) = self.angle.sin_cos();
        let pull = [GRAVITY * sin + self.rope, 0.0];
        for _ in 0..steps {
            let done = self
                .surface
                .step([self.velocity, 0.0], pull, GRAVITY * cos, step);
            [self.velocity, _] = done.velocity;
            [self.friction, _] = done.friction;
            self.place += step * self.velocity;
        }
    }

    /// Place, velocity, the push of the ground away from itself, all pull along the ground without
    /// friction, friction, and the angle at which the block starts to slide without a rope, in
    /// degrees.
    pub fn state(&self) -> Vec<f64> {
        let (sin, cos) = self.angle.sin_cos();
        let resting = self.surface.resting.along[0];
        vec![
            self.place,
            self.velocity,
            GRAVITY * cos,
            GRAVITY * sin + self.rope,
            self.friction,
            slip_angle(resting).to_degrees(),
        ]
    }

    /// Friction on a block that was at rest, for `count` pulls from 0 to `most` newtons, as two
    /// numbers each. The ground is the same as now.
    pub fn curve(&self, most: f64, count: usize) -> Vec<f64> {
        let press = GRAVITY * self.angle.cos();
        let count = count.clamp(2, 2000);
        let point = |i: usize| {
            let pull = most * i as f64 / (count - 1) as f64;
            let done = self.surface.step([0.0; 2], [pull, 0.0], press, 1e-3);
            [pull, -done.friction[0]]
        };
        (0..count).flat_map(point).collect()
    }
}

impl Default for FrictionSlope {
    fn default() -> Self {
        Self::new()
    }
}

/// A block that a spring pulls over a floor at a constant speed.
#[wasm_bindgen]
pub struct FrictionStickSlip {
    rig: StickSlip,
    state: Pulled,
}

#[wasm_bindgen]
impl FrictionStickSlip {
    #[wasm_bindgen(constructor)]
    pub fn new(
        mass: f64,
        stiffness: f64,
        speed: f64,
        still: f64,
        sliding: f64,
    ) -> Result<Self, String> {
        let mut new = Self {
            rig: StickSlip {
                mass: within(mass, 0.01, 100.0, "the mass")?,
                stiffness: 1.0,
                speed: 1.0,
                still: 1.0,
                sliding: 1.0,
            },
            state: Pulled::default(),
        };
        new.set(stiffness, speed, still, sliding)?;
        Ok(new)
    }

    /// Changes everything but the mass while the block moves on.
    pub fn set(
        &mut self,
        stiffness: f64,
        speed: f64,
        still: f64,
        sliding: f64,
    ) -> Result<(), String> {
        self.rig = StickSlip {
            mass: self.rig.mass,
            stiffness: within(stiffness, 1.0, 1000.0, "the stiffness")?,
            speed: within(speed, 0.01, 10.0, "the speed")?,
            still: within(still, 0.0, 100.0, "static friction")?,
            sliding: within(sliding, 0.0, still, "kinetic friction")?,
        };
        Ok(())
    }

    /// Lets time pass, at most a tenth of a second.
    pub fn advance(&mut self, seconds: f64) {
        let steps = 200;
        let step = seconds.clamp(0.0, 0.1) / f64::from(steps);
        for _ in 0..steps {
            self.rig.step(&mut self.state, step);
        }
    }

    /// Place and velocity of the block, place of the pulled end, and force of the spring.
    pub fn state(&self) -> Vec<f64> {
        let Pulled {
            place,
            velocity,
            end,
        } = self.state;
        vec![place, velocity, end, self.rig.spring(&self.state)]
    }

    /// Seconds of sticking and slipping: both measured in a simulation of its own, and then both
    /// from the formulas. Empty if the block does not stick again within a minute.
    pub fn times(&self) -> Vec<f64> {
        let measured = self.rig.measure(1e-4, 60.0);
        measured.map_or(vec![], |[stick, slip]| {
            vec![stick, slip, self.rig.stick_time(), self.rig.slip_time()]
        })
    }
}

/// The limit curve of a surface: friction forces for a normal force of 1, two numbers each.
/// `limit` has the coefficients for forward, backward and sideways.
#[wasm_bindgen(js_name = frictionLimitCurve)]
pub fn friction_limit_curve(limit: &[f64], count: usize) -> Result<Vec<f64>, String> {
    Ok(friction_limit(limit)?
        .curve(count.clamp(8, 1000))
        .flatten()
        .collect())
}

/// Friction on a thing that slides in the direction of `angle` in radians, for a normal force of 1.
#[wasm_bindgen(js_name = frictionSliding)]
pub fn friction_sliding(limit: &[f64], angle: f64) -> Result<Vec<f64>, String> {
    let limit = friction_limit(limit)?;
    Ok(limit.sliding([angle.cos(), angle.sin()]).to_vec())
}

/// A block that slides until it stops: x, y and both parts of the velocity after each step. The
/// naive version goes on for all `steps`.
///
/// The ground falls by `slope` radians in the direction of x. The block starts at 0 with a `speed`
/// in m/s and an `angle` in radians.
#[wasm_bindgen(js_name = frictionTrack)]
pub fn friction_track(
    limit: &[f64],
    speed: f64,
    angle: f64,
    slope: f64,
    step: f64,
    steps: usize,
    naive: bool,
) -> Result<Vec<f64>, String> {
    let limit = friction_limit(limit)?;
    let surface = Surface {
        resting: limit,
        sliding: limit,
    };
    let speed = within(speed, 0.0, 20.0, "the speed")?;
    let step = within(step, 1e-4, 0.5, "the step")?;
    let slope = within(slope, 0.0, 1.5, "the slope")?;
    let (pull, press) = ([GRAVITY * slope.sin(), 0.0], GRAVITY * slope.cos());
    let mut velocity = [speed * angle.cos(), speed * angle.sin()];
    let mut place = [0.0; 2];
    let mut track = vec![0.0, 0.0, velocity[0], velocity[1]];
    for _ in 0..steps.min(5000) {
        let done = if naive {
            surface.naive_step(velocity, pull, press, step)
        } else {
            surface.step(velocity, pull, press, step)
        };
        velocity = done.velocity;
        place = [0, 1].map(|k| place[k] + step * velocity[k]);
        track.extend(place);
        track.extend(velocity);
        // Nothing changes any more once a block rests.
        if !naive && done.sticks() {
            break;
        }
    }
    Ok(track)
}

/// Distance in meters until a block stops on a flat floor.
#[wasm_bindgen(js_name = frictionStoppingDistance)]
pub fn friction_stopping_distance(speed: f64, coefficient: f64) -> f64 {
    stopping_distance(speed, coefficient, GRAVITY)
}

const FACE: Support = Support::Ring(0.0);
const RIM: Support = Support::Ring(1.0);

/// A puck of 1 kg with a radius of 10 cm on a flat floor.
fn puck(support: Support, friction: f64) -> Puck {
    Puck {
        mass: 1.0,
        radius: 0.1,
        press: GRAVITY,
        friction,
        support,
    }
}

/// Three pucks of 1 kg with a radius of 10 cm that turn in place, `time` seconds after they started with
/// `start` radians per second. The first touches the floor with a point in the middle, the second with
/// its whole face, and the third with its rim.
///
/// Five numbers for each: how far it has turned in radians, how fast it turns, the energy it has lost
/// in joules, 1 if friction stops it or 0 if not, and the time of the stop in seconds.
#[wasm_bindgen(js_name = frictionSpin)]
pub fn friction_spin(friction: f64, start: f64, time: f64) -> Result<Vec<f64>, String> {
    let friction = within(friction, 0.0, 3.0, "friction")?;
    let start = within(start, -100.0, 100.0, "the spin")?;
    let time = within(time, 0.0, 1000.0, "the time")?;
    let mut numbers = Vec::with_capacity(15);
    for support in [Support::Center, FACE, RIM] {
        let now = puck(support, friction)
            .spin(start, time)
            .ok_or("this puck is not possible")?;
        let stops = f64::from(u8::from(now.stop.is_some()));
        let stop = now.stop.unwrap_or(0.0);
        numbers.extend([now.angle, now.speed, now.lost, stops, stop]);
    }
    Ok(numbers)
}

/// The table below two of the pucks of [`friction_spin`]: number 0 touches it with its whole face, and
/// number 1 with its rim.
///
/// The table is a thin layer of metal, so that the little energy of a puck makes it visibly warmer.
#[wasm_bindgen]
pub struct FrictionHeat {
    tables: [HeatedTable; 2],
    now: [Warmth; 2],
    /// Steps since the start.
    step: usize,
    /// Both tables after each [`HEAT_KEPT`] steps, to go back without a start from zero.
    kept: Vec<[Warmth; 2]>,
}

/// Steps in a second.
const HEAT_RATE: usize = 120;
/// Steps between two moments that are kept, a quarter of a second.
const HEAT_KEPT: usize = 30;

const HEAT_TOP: Tabletop = Tabletop {
    side: 96,
    cell: 0.0025,
    capacity: 25.0,
    spreading: 4e-5,
};

#[wasm_bindgen]
impl FrictionHeat {
    /// `start` is the spin in radians per second. If the heat does not spread, it stays where friction
    /// brings it.
    #[wasm_bindgen(constructor)]
    pub fn new(friction: f64, start: f64, spreads: bool) -> Result<Self, String> {
        let friction = within(friction, 0.0, 3.0, "friction")?;
        let start = within(start, -100.0, 100.0, "the spin")?;
        let top = Tabletop {
            spreading: if spreads { HEAT_TOP.spreading } else { 0.0 },
            ..HEAT_TOP
        };
        let table = |support| {
            HeatedTable::new(top, puck(support, friction), start)
                .ok_or("this table is not possible")
        };
        let tables = [table(FACE)?, table(RIM)?];
        let now = tables.each_ref().map(HeatedTable::cold);
        Ok(Self {
            tables,
            step: 0,
            kept: vec![now.clone()],
            now,
        })
    }

    /// Cells in each row of a table.
    #[wasm_bindgen(getter)]
    pub fn side(&self) -> usize {
        HEAT_TOP.side
    }

    /// Width of a table in meters.
    #[wasm_bindgen(getter)]
    pub fn width(&self) -> f64 {
        HEAT_TOP.side as f64 * HEAT_TOP.cell
    }

    /// Radius of the pucks in meters.
    #[wasm_bindgen(getter)]
    pub fn radius(&self) -> f64 {
        puck(RIM, 0.0).radius
    }

    /// Goes to a time in seconds, also backward, and returns the time of the step that is closest to
    /// it. It starts from the last moment before that it has kept, so it takes 30 steps at most
    /// if it was there before.
    pub fn go(&mut self, time: f64) -> Result<f64, String> {
        let goal = (within(time, 0.0, 60.0, "the time")? * HEAT_RATE as f64).round() as usize;
        let last = (goal / HEAT_KEPT).min(self.kept.len() - 1);
        if goal < self.step || last * HEAT_KEPT > self.step {
            self.now.clone_from(&self.kept[last]);
            self.step = last * HEAT_KEPT;
        }
        while self.step < goal {
            for (table, now) in self.tables.iter_mut().zip(&mut self.now) {
                table.step(now, 1.0 / HEAT_RATE as f64);
            }
            self.step += 1;
            if self.step == self.kept.len() * HEAT_KEPT {
                self.kept.push(self.now.clone());
            }
        }
        Ok(goal as f64 / HEAT_RATE as f64)
    }

    fn warmth(&self, table: usize) -> Result<&Warmth, String> {
        self.now
            .get(table)
            .ok_or_else(|| format!("there is no table {table}"))
    }

    /// Heat in a table since the start, in joules.
    pub fn energy(&self, table: usize) -> Result<f64, String> {
        let warmth = self.warmth(table)?;
        Ok(self.tables[table].energy(warmth))
    }

    /// How much warmer the hottest cell of a table is than at the start, in degrees.
    pub fn hottest(&self, table: usize) -> Result<f64, String> {
        Ok(self.warmth(table)?.rise.iter().copied().fold(0.0, f64::max))
    }

    /// How much warmer each cell in the row through the middle of a table is.
    pub fn cut(&self, table: usize) -> Result<Vec<f64>, String> {
        let side = HEAT_TOP.side;
        Ok(self.warmth(table)?.rise[side / 2 * side..][..side].to_vec())
    }

    /// Picture of a table. The colors go from the start to `most` degrees more.
    pub fn picture(&self, table: usize, most: f64, colors: &[u8]) -> Result<Vec<u8>, String> {
        let most = within(most, 1e-3, 1e6, "the temperature")?;
        let rise = self.warmth(table)?.rise.iter();
        colored(rise.map(|rise| 2.0 * rise / most - 1.0), colors)
    }
}

/// The size of one step for `z = h λ`, for a method by its name. `exact` is the true solution.
fn stability_method(name: &str) -> Result<impl Fn([f64; 2]) -> f64 + use<>, String> {
    let method = match name {
        "exact" => None,
        _ => Some(step_method(name)?),
    };
    Ok(move |z| method.map_or(exact_growth(z), |method| method.growth(z)))
}

fn step_method(name: &str) -> Result<Method, String> {
    Ok(match name {
        "euler" => Method::ExplicitEuler,
        "midpoint" => Method::MidpointRule,
        "rk4" => Method::RungeKutta4,
        "symplectic" => Method::SymplecticEuler,
        "leapfrog" => Method::Leapfrog,
        "implicit" => Method::ImplicitEuler,
        "trapezoidal" => Method::TrapezoidalRule,
        _ => return Err(format!("unknown method: {name}")),
    })
}

/// By how much one step multiplies the solution, for `z = h λ`.
#[wasm_bindgen(js_name = stabilityGrowth)]
pub fn stability_growth(method: &str, re: f64, im: f64) -> Result<f64, String> {
    Ok(stability_method(method)?([re, im]))
}

/// The growth for each pixel of a picture, row by row from the top. `window` says from where to
/// where it goes: left, right, bottom and top.
#[wasm_bindgen(js_name = stabilityRegion)]
pub fn stability_region(
    method: &str,
    columns: usize,
    rows: usize,
    window: &[f64],
) -> Result<Vec<f32>, String> {
    let &[left, right, bottom, top] = window else {
        return Err(format!("expected four borders, got {window:?}"));
    };
    let size = [columns.min(1000), rows.min(1000)];
    let growth = stability_method(method)?;
    Ok(region(growth, size, [left, right], [bottom, top]))
}

fn stability_spring(mass: f64, stiffness: f64, damping: f64) -> Result<Spring, String> {
    Ok(Spring {
        mass: within(mass, 0.1, 100.0, "the mass")?,
        stiffness: within(stiffness, 0.0, 1e5, "the stiffness")?,
        damping: within(damping, 0.0, 1e4, "the damping")?,
    })
}

/// Both values of `λ` of a spring as real and imaginary parts, the growth of one step, and the
/// longest safe step in seconds, which may be infinite.
#[wasm_bindgen(js_name = stabilitySpring)]
pub fn stability_spring_rates(
    method: &str,
    mass: f64,
    stiffness: f64,
    damping: f64,
    step: f64,
) -> Result<Vec<f64>, String> {
    let method = step_method(method)?;
    let rates = stability_spring(mass, stiffness, damping)?.rates();
    let growth = rates.map(|rate| method.growth(rate.map(|v| v * step)));
    let longest = method.largest_step(&rates);
    let [first, second] = rates;
    Ok([first, second, [growth[0].max(growth[1]), longest]].concat())
}

/// Place of the mass after each step, if it starts at rest at the place 1. It ends early when it
/// is farther away than 1000.
#[wasm_bindgen(js_name = stabilityMotion)]
pub fn stability_motion(
    method: &str,
    mass: f64,
    stiffness: f64,
    damping: f64,
    step: f64,
    steps: usize,
) -> Result<Vec<f64>, String> {
    let method = step_method(method)?;
    let spring = stability_spring(mass, stiffness, damping)?;
    let step = within(step, 1e-4, 10.0, "the step")?;
    let mut state = [1.0, 0.0];
    let mut places = vec![1.0];
    for _ in 0..steps.min(100_000) {
        state = method.step(&spring, state, step);
        places.push(state[0]);
        if state[0].is_nan() || state[0].abs() > 1000.0 {
            break;
        }
    }
    Ok(places)
}

/// The same motion without any error of a method, at `count` times from 0 to `seconds`.
#[wasm_bindgen(js_name = stabilityExact)]
pub fn stability_exact(
    mass: f64,
    stiffness: f64,
    damping: f64,
    seconds: f64,
    count: usize,
) -> Result<Vec<f64>, String> {
    let spring = stability_spring(mass, stiffness, damping)?;
    let count = count.clamp(2, 10_000);
    let time = |i: usize| seconds * i as f64 / (count - 1) as f64;
    Ok((0..count).map(|i| spring.exact(time(i))).collect())
}

/// Many things in a row, between two walls: masses with springs, or pieces of a rod with heat.
#[wasm_bindgen]
pub struct StabilityNet {
    net: Net,
    heat: bool,
    values: Vec<f64>,
    speeds: Vec<f64>,
    before: Vec<f64>,
    /// The size of each `λ`, in rising order.
    rates: Vec<f64>,
    longest: f64,
}

#[wasm_bindgen]
impl StabilityNet {
    /// `count` masses of 1 kg with springs of 100 N/m between them. The spring in the middle is
    /// `factor` times as stiff.
    pub fn springs(count: usize, factor: f64) -> Result<Self, String> {
        let factor = within(factor, 0.1, 1000.0, "the factor")?;
        let count = count.clamp(2, 60);
        let mut net = Self::row(count, 1.0, 100.0);
        net.links[count / 2].2 *= factor;
        // The masses start as if somebody pulled one of them up.
        let peak = (count + 1) as f64 * 0.3;
        let at = |i: usize| {
            let i = i as f64;
            (i / peak).min(((count + 1) as f64 - i) / ((count + 1) as f64 - peak))
        };
        let values = (0..count + 2).map(at).collect();
        Ok(Self::start(net, false, values))
    }

    /// A rod with a length of 1 m in `count` pieces, and a material in which heat spreads with
    /// 0.01 m²/s. Its left part starts hot, and both ends stay cold.
    pub fn rod(count: usize) -> Self {
        let count = count.clamp(2, 60);
        let size = 1.0 / (count + 1) as f64;
        // Heat flows with material / size, and a piece holds size · temperature.
        let net = Self::row(count, 1.0 / size, 0.01 / size);
        let hot = |i: usize| f64::from(u8::from(i > 0 && 5 * i <= 2 * (count + 1)));
        let values = (0..count + 2).map(hot).collect();
        Self::start(net, true, values)
    }

    fn row(count: usize, inverse_mass: f64, stiffness: f64) -> Net {
        let mut inverse_masses = vec![inverse_mass; count + 2];
        (inverse_masses[0], inverse_masses[count + 1]) = (0.0, 0.0);
        Net {
            inverse_masses,
            links: (0..=count).map(|i| (i, i + 1, stiffness)).collect(),
        }
    }

    fn start(net: Net, heat: bool, values: Vec<f64>) -> Self {
        let (all, method) = if heat {
            (net.flows(), Method::ExplicitEuler)
        } else {
            (net.swings(), Method::SymplecticEuler)
        };
        let size = |rate: &[f64; 2]| rate[0].hypot(rate[1]);
        // The two walls do not move, so their λ is 0.
        let mut rates: Vec<f64> = all.iter().map(size).collect();
        rates.sort_by(f64::total_cmp);
        Self {
            longest: method.largest_step(&all),
            rates: rates.split_off(2),
            speeds: vec![0.0; values.len()],
            before: values.clone(),
            heat,
            values,
            net,
        }
    }

    /// Goes some steps forward. It stops when a value gets larger than 1000, and says so.
    pub fn advance(&mut self, step: f64, steps: usize) -> bool {
        for _ in 0..steps.min(10_000) {
            if self.values.iter().any(|v| v.is_nan() || v.abs() > 1000.0) {
                return true;
            }
            if self.heat {
                self.net.flow(&mut self.values, &mut self.before, step);
            } else {
                self.net.swing(&mut self.values, &mut self.speeds, step);
            }
        }
        false
    }

    /// Places or temperatures, with both walls.
    pub fn values(&self) -> Vec<f64> {
        self.values.clone()
    }

    /// The size of each `λ`: `ω` for springs and `ω²` for heat.
    pub fn rates(&self) -> Vec<f64> {
        self.rates.clone()
    }

    /// The longest safe step in seconds: the exact one, and the one from the quick estimate.
    pub fn longest(&self) -> Vec<f64> {
        let bound = self.net.bound();
        let quick = if self.heat {
            2.0 / bound
        } else {
            2.0 / bound.sqrt()
        };
        vec![self.longest, quick]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_the_same_from_both_sides_of_a_moment() {
        for spreads in [false, true] {
            let mut straight = FrictionHeat::new(0.1, 30.0, spreads).unwrap();
            straight.go(1.6).unwrap();
            let mut there_and_back = FrictionHeat::new(0.1, 30.0, spreads).unwrap();
            for time in [0.4, 3.2, 0.0, 2.5, 1.7, 1.6] {
                there_and_back.go(time).unwrap();
            }
            assert_eq!(there_and_back.now, straight.now);
            // 3.2 s are 384 steps: the start and 12 later moments.
            assert_eq!(there_and_back.kept.len(), 13);
            // Any moment snaps to a step, and the pucks can be shown at the same one.
            assert_eq!(straight.go(1.603).unwrap(), 192.0 / 120.0);
        }
    }

    #[test]
    fn both_tables_get_the_energy_of_their_pucks() {
        let mut heat = FrictionHeat::new(0.2, 30.0, true).unwrap();
        for time in [0.5, 1.0, 4.0] {
            let time = heat.go(time).unwrap();
            let pucks = friction_spin(0.2, 30.0, time).unwrap();
            for table in 0..2 {
                let lost = pucks[5 * (table + 1) + 2];
                assert!((heat.energy(table).unwrap() - lost).abs() < 1e-8);
            }
        }
        let cut = heat.cut(1).unwrap();
        assert_eq!(cut.len(), heat.side());
        assert!(heat.hottest(1).unwrap() >= cut.iter().copied().fold(0.0, f64::max));
    }

    #[test]
    fn wrong_input_is_an_error() {
        assert!(FrictionHeat::new(-0.1, 30.0, true).is_err());
        assert!(FrictionHeat::new(0.1, f64::NAN, true).is_err());
        let mut heat = FrictionHeat::new(0.1, 30.0, true).unwrap();
        for time in [-0.1, 1e9, f64::NAN] {
            assert!(heat.go(time).is_err());
        }
        assert!(heat.energy(2).is_err() && heat.hottest(2).is_err() && heat.cut(2).is_err());
        let colors = [0; 768];
        assert!(heat.picture(1, 8.0, &colors).is_ok());
        assert!(heat.picture(2, 8.0, &colors).is_err());
        assert!(heat.picture(1, 0.0, &colors).is_err());
        assert!(heat.picture(1, 8.0, &colors[1..]).is_err());
        assert!(friction_spin(0.1, 30.0, -1.0).is_err());
    }
}
