//! Three small simulations on a [`Tape`], and what their slopes are good for.
//!
//! The first is a throw through moving air. The slopes tell how to throw so that the ball lands on
//! a target, and with the same tape one can ask what the wind was if somebody saw the ball fly.
//! The second is a puck that bounces off a wall. It shows that an exact slope can still be the
//! wrong one, because the time steps bend the program and not the world. The third is a throw over
//! a wall, where the result jumps, and no slope tells of a jump.
//!
//! Sources:
//! - Y. Hu and others, "DiffTaichi: Differentiable Programming for Physical Simulation", 2020,
//!   section 4, for the bounce with a wrong slope and its repair.
//! - H. Suh and others, "Do Differentiable Simulators Give Better Policy Gradients?", 2022,
//!   sections 2 and 3, for the jump and for both ways to find the slope of an average.

use super::tape::{Tape, Var};
use crate::linear::solve_in_place;
use crate::more_statistic::Pcg32;
use crate::more_statistic::distributions::{normal, normal_density};
use std::f64::consts::PI;

/// Pull of the earth in m/s².
pub const GRAVITY: f64 = 9.81;

// The throw.

/// The hand lets the ball go at this height, in meters.
pub const HAND: f64 = 1.5;
/// Seconds between two steps of the throw.
pub const TICK: f64 = 0.02;
/// A throw ends after this number of steps, even if the ball is still in the air.
const LONGEST: usize = 1500;

/// The way of a ball.
#[derive(Debug, Clone)]
pub struct Flight<'t> {
    /// The place after each step, starting at the hand. `y` points up.
    pub path: Vec<[Var<'t>; 3]>,
    /// Where the ball touches the ground, as `x` and `z`.
    pub landing: [Var<'t>; 2],
}

/// Throws a ball and follows it to the ground.
///
/// `air` holds the drag in 1/m and the speed of the wind along `x` and `z` in m/s. The air slows
/// the ball by the drag times the square of the speed between both.
#[must_use]
pub fn fly<'t>(speed: [Var<'t>; 3], air: [Var<'t>; 3]) -> Flight<'t> {
    let tape = speed[0].tape();
    let [drag, wind_x, wind_z] = air;
    let [mut vx, mut vy, mut vz] = speed;
    let [mut x, mut y, mut z] = tape.inputs([0.0, HAND, 0.0]);
    let mut path = vec![[x, y, z]];
    loop {
        let (ax, az) = (vx - wind_x, vz - wind_z);
        let push = drag * (ax.square() + vy.square() + az.square() + 1e-12).sqrt();
        vx = vx - push * ax * TICK;
        vy = vy - (push * vy + GRAVITY) * TICK;
        vz = vz - push * az * TICK;
        let before = [x, y, z];
        [x, y, z] = [x + vx * TICK, y + vy * TICK, z + vz * TICK];
        path.push([x, y, z]);
        if y.value <= 0.0 || path.len() > LONGEST {
            // The ground is somewhere on the last piece of the way. Without this line, the landing
            // would jump whenever the number of steps changes.
            let part = before[1] / (before[1] - y);
            let landing = [
                before[0] + (x - before[0]) * part,
                before[2] + (z - before[2]) * part,
            ];
            return Flight { path, landing };
        }
    }
}

/// How the slopes of a throw are found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// One throw on a tape, and one pass backwards.
    Tape,
    /// One throw, and one more for each of the three unknowns with a small change.
    Differences,
}

/// One throw on the way to the target.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Try {
    /// Speed at the hand in m/s.
    pub speed: [f64; 3],
    /// Distance between the landing and the target in meters.
    pub miss: f64,
    /// How the miss changes with each part of the speed, in meters per m/s.
    pub slope: [f64; 3],
    /// Throws that were calculated so far, with this one.
    pub throws: usize,
}

/// Distance from the target for a speed, and its slope.
#[must_use]
pub fn miss(speed: [f64; 3], air: [f64; 3], target: [f64; 2], method: Method) -> (f64, [f64; 3]) {
    let distance = |tape: &Tape, speed: [f64; 3]| {
        let speed = tape.inputs(speed);
        let landing = fly(speed, tape.inputs(air)).landing;
        let away = (landing[0] - target[0]).square() + (landing[1] - target[1]).square();
        let miss = away.sqrt();
        // The distance has a sharp point at zero, where it has no slope.
        let slope = if tape.is_empty() || miss.value < 1e-9 {
            [0.0; 3]
        } else {
            let slopes = tape.backward(miss);
            speed.map(|v| slopes.of(v))
        };
        (miss.value, slope)
    };
    match method {
        Method::Tape => distance(&Tape::new(), speed),
        Method::Differences => {
            let small = 1e-5;
            let tape = Tape::silent();
            let here = distance(&tape, speed).0;
            let slope = std::array::from_fn(|i| {
                let mut other = speed;
                other[i] += small;
                (distance(&tape, other).0 - here) / small
            });
            (here, slope)
        }
    }
}

/// Changes a throw until it lands within a centimeter of the target.
///
/// The slope says how much smaller the miss gets if the speed changes a little. So each step goes
/// just as far as it takes to make the miss zero, if the slope stayed the same all the way.
#[must_use]
pub fn aim(
    start: [f64; 3],
    air: [f64; 3],
    target: [f64; 2],
    method: Method,
    most: usize,
) -> Vec<Try> {
    let cost = if method == Method::Tape { 1 } else { 4 };
    let mut tries = Vec::new();
    let mut speed = start;
    for i in 1..=most {
        let (miss, slope) = miss(speed, air, target, method);
        tries.push(Try {
            speed,
            miss,
            slope,
            throws: i * cost,
        });
        let steep: f64 = slope.iter().map(|s| s * s).sum();
        if miss < 0.01 || steep < 1e-12 {
            break;
        }
        // At most 5 m/s in one step. Far from the target, the slope is only a rough guide.
        let part = (miss / steep).min(5.0 / steep.sqrt());
        speed = std::array::from_fn(|i| speed[i] - part * slope[i]);
    }
    tries
}

/// Looks for the target without any slope: change the best throw by chance, and keep what is better.
///
/// Lucky changes make the next ones larger, and unlucky ones make them smaller. The result only
/// holds the throws that were better than all before.
#[must_use]
pub fn aim_by_luck(
    start: [f64; 3],
    air: [f64; 3],
    target: [f64; 2],
    most: usize,
    random: &mut Pcg32,
) -> Vec<Try> {
    let tape = Tape::silent();
    let miss_of = |speed: [f64; 3]| {
        let [x, z] = fly(tape.inputs(speed), tape.inputs(air)).landing;
        (x.value - target[0]).hypot(z.value - target[1])
    };
    let mut best = Try {
        speed: start,
        miss: miss_of(start),
        slope: [0.0; 3],
        throws: 1,
    };
    let mut tries = vec![best];
    let mut size = 1.0;
    for throws in 2..=most {
        if best.miss < 0.01 {
            break;
        }
        let speed = best.speed.map(|v| v + normal(random, 0.0, size));
        let miss = miss_of(speed);
        if miss < best.miss {
            best = Try {
                speed,
                miss,
                throws,
                ..best
            };
            tries.push(best);
            size *= 1.5;
        } else {
            size *= 0.85;
        }
    }
    tries
}

/// Finds drag and wind from the way of a ball: from the result back to the cause.
///
/// `seen` has the place of the ball after every `every` steps, and `speed` is known. Each result
/// holds the air and the typical distance to what was seen, in meters.
///
/// Here, few unknowns move many results, so three passes forward along one tape give all slopes at
/// once. With them, each round solves for the change of the air that fits best (Gauss and Newton).
#[must_use]
pub fn find_air(
    speed: [f64; 3],
    seen: &[[f64; 3]],
    every: usize,
    start: [f64; 3],
    rounds: usize,
) -> Vec<([f64; 3], f64)> {
    let mut guesses = Vec::new();
    let mut air = start;
    for _ in 0..=rounds {
        let tape = Tape::new();
        let unknown = tape.inputs(air);
        let path = fly(tape.inputs(speed), unknown).path;
        let slopes = unknown.map(|u| tape.forward(u));
        let (mut matrix, mut side) = ([0.0; 9], [0.0; 3]);
        let (mut sum, mut count) = (0.0, 0.0);
        for (place, goal) in path.iter().skip(every).step_by(every.max(1)).zip(seen) {
            for (number, goal) in place.iter().zip(goal) {
                let off = goal - number.value;
                let row = [0, 1, 2].map(|k| slopes[k].of(*number));
                for i in 0..3 {
                    side[i] += row[i] * off;
                    for j in 0..3 {
                        matrix[3 * i + j] += row[i] * row[j];
                    }
                }
                sum += off * off;
            }
            count += 1.0;
        }
        guesses.push((air, (sum / f64::max(count, 1.0)).sqrt()));
        // A little weight on the old values keeps the step finite when the way says nothing about
        // the wind, as it is without drag.
        for i in 0..3 {
            matrix[4 * i] += 1e-6 * matrix[0].max(1.0);
        }
        if solve_in_place(&mut matrix, &mut side).is_err() {
            break;
        }
        air = std::array::from_fn(|i| air[i] + side[i]);
        air[0] = air[0].clamp(0.0, 1.0);
        air[1] = air[1].clamp(-40.0, 40.0);
        air[2] = air[2].clamp(-40.0, 40.0);
        if side.iter().all(|change| change.abs() < 1e-9) {
            break;
        }
    }
    guesses
}

// The puck.

/// How the program treats the wall.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Wall {
    /// After each step, look whether the puck would be behind the wall, and turn its speed around.
    /// Most games do it like that.
    EachStep,
    /// Find the moment of the hit inside of the step, and start back from there.
    ExactMoment,
    /// The wall pushes back softly. The push grows by a factor of e with each stretch of this
    /// length in meters, and it is so strong that the puck turns around just at the wall.
    Soft(f64),
}

/// A puck without friction slides towards a wall at 0 and bounces back without loss.
///
/// Returns its place at the start and after each step. In the real world, it ends at
/// `speed · time − start`: a start that is a bit further away gives an end that is just as much
/// closer.
///
/// # Examples
/// ```
/// use algorithms::gradients::simulation::{Wall, slide};
/// use algorithms::gradients::tape::Tape;
///
/// let slope = |wall| {
///     let tape = Tape::new();
///     let start = tape.input(0.6);
///     let way = slide(start, 1.0, wall, 0.1, 15);
///     tape.backward(way[15]).of(start)
/// };
/// assert_eq!(slope(Wall::EachStep), 1.0); // The wrong sign!
/// assert_eq!(slope(Wall::ExactMoment), -1.0);
/// ```
#[must_use]
pub fn slide(start: Var, speed: f64, wall: Wall, step: f64, steps: usize) -> Vec<Var> {
    let (mut x, mut v) = (start, start.tape().input(-speed));
    let mut way = vec![x];
    for _ in 0..steps {
        let behind = x.value + v.value * step < 0.0;
        match wall {
            Wall::EachStep => {
                if behind && v.value < 0.0 {
                    v = -v;
                }
                x = x + v * step;
            }
            Wall::ExactMoment => {
                if behind && v.value < 0.0 {
                    let until_hit = x / -v;
                    v = -v;
                    x = v * (-until_hit + step);
                } else {
                    x = x + v * step;
                }
            }
            Wall::Soft(length) => {
                // With steps that are too long, the puck can land far behind the wall. The limit
                // keeps the push finite there.
                let depth = x * (-1.0 / length);
                let push = if depth.value < 4.0 {
                    depth.exp()
                } else {
                    depth * 0.0 + 4.0_f64.exp()
                };
                v = v + push * (0.5 * speed * speed / length * step);
                x = x + v * step;
            }
        }
        way.push(x);
    }
    way
}

// The throw over a wall.

/// Change of the angle in one step of the search, in radians for each meter per radian of slope.
const CLIMB: f64 = 0.003;

/// A throw from the ground towards a wall. A ball that hits the wall falls down at its foot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Yard {
    /// Speed of the ball in m/s.
    pub speed: f64,
    /// Distance of the wall in meters.
    pub wall: f64,
    /// Height of the wall in meters.
    pub height: f64,
}

/// Slope of the average distance at one angle, by two methods.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Estimate {
    /// The average of the slopes of all throws. It never sees a jump.
    pub from_slopes: f64,
    /// From the distances alone: throws that went far pull the angle towards them.
    pub from_distances: f64,
}

impl Yard {
    /// Where the ball stops, for an angle in radians.
    #[must_use]
    pub fn distance<'t>(&self, angle: Var<'t>) -> Var<'t> {
        let (sin, cos) = (angle.sin(), angle.cos());
        let flight = sin * cos * (2.0 * self.speed * self.speed / GRAVITY);
        if sin.value <= 0.0 {
            return flight * 0.0;
        }
        if cos.value <= 0.0 || flight.value <= self.wall {
            return flight;
        }
        let until_wall = self.wall / (self.speed * cos.value);
        let height = until_wall * (self.speed * sin.value - 0.5 * GRAVITY * until_wall);
        if height > self.height {
            flight
        } else {
            // The angle does not matter for this result, and the tape knows it.
            angle * 0.0 + self.wall
        }
    }

    /// The distance and its slope, in meters and meters per radian.
    #[must_use]
    pub fn at(&self, angle: f64) -> (f64, f64) {
        self.on_tape(&mut Tape::new(), angle)
    }

    /// The same, on a tape that was used before.
    fn on_tape(&self, tape: &mut Tape, angle: f64) -> (f64, f64) {
        tape.clear();
        let angle = tape.input(angle);
        let distance = self.distance(angle);
        (distance.value, tape.backward(distance).of(angle))
    }

    /// The average distance if the angle varies by `spread` around its middle, the slope of this
    /// average, and the average of the slopes. All with many evenly placed angles instead of chance.
    #[must_use]
    pub fn average(&self, angle: f64, spread: f64) -> (f64, Estimate) {
        let (mut distance, mut from_slopes, mut from_distances) = (0.0, 0.0, 0.0);
        let half = 500;
        let mut tape = Tape::new();
        for i in -half..=half {
            let away = 5.0 * f64::from(i) / f64::from(half);
            let weight = normal_density(away) * 5.0 / f64::from(half);
            let (value, slope) = self.on_tape(&mut tape, angle + spread * away);
            distance += weight * value;
            from_slopes += weight * slope;
            from_distances += weight * value * away / spread;
        }
        let estimate = Estimate {
            from_slopes,
            from_distances,
        };
        (distance, estimate)
    }

    /// Both estimates from a few random throws.
    ///
    /// The second one compares each throw with the throw at the middle angle. This changes nothing
    /// on average, and it makes the result much less noisy.
    #[must_use]
    pub fn estimate(
        &self,
        angle: f64,
        spread: f64,
        throws: usize,
        random: &mut Pcg32,
    ) -> (Vec<f64>, Estimate) {
        let middle = self.at(angle).0;
        let mut angles = Vec::with_capacity(throws);
        let (mut slopes, mut distances) = (0.0, 0.0);
        for _ in 0..throws {
            let away = normal(random, 0.0, 1.0);
            let (value, slope) = self.at(angle + spread * away);
            angles.push(angle + spread * away);
            slopes += slope;
            distances += (value - middle) * away / spread;
        }
        let count = throws.max(1) as f64;
        let estimate = Estimate {
            from_slopes: slopes / count,
            from_distances: distances / count,
        };
        (angles, estimate)
    }

    /// Places of the ball in the air as distance and height, up to where it stops.
    #[must_use]
    pub fn path(&self, angle: f64, points: usize) -> Vec<[f64; 2]> {
        let end = self.at(angle).0;
        let (sin, cos) = angle.sin_cos();
        let stopped = cos > 0.0 && end == self.wall;
        let time = if stopped {
            self.wall / (self.speed * cos)
        } else {
            2.0 * self.speed * sin.max(0.0) / GRAVITY
        };
        let mut path: Vec<[f64; 2]> = (0..=points)
            .map(|i| {
                let t = time * i as f64 / points.max(1) as f64;
                let height = t * (self.speed * sin - 0.5 * GRAVITY * t);
                [self.speed * cos * t, height.max(0.0)]
            })
            .collect();
        if stopped {
            path.push([self.wall, 0.0]);
        }
        path
    }

    /// Changes the angle step by step, so that the ball goes further on average.
    ///
    /// Each step throws `throws` balls and uses one of the two estimates. Returns all angles.
    #[must_use]
    pub fn climb(
        &self,
        start: f64,
        spread: f64,
        throws: usize,
        steps: usize,
        from_slopes: bool,
        random: &mut Pcg32,
    ) -> Vec<f64> {
        let mut angles = vec![start];
        let mut angle = start;
        for _ in 0..steps {
            let estimate = self.estimate(angle, spread, throws, random).1;
            let slope = if from_slopes {
                estimate.from_slopes
            } else {
                estimate.from_distances
            };
            angle = (angle + CLIMB * slope).clamp(0.0, 0.5 * PI);
            angles.push(angle);
        }
        angles
    }
}
