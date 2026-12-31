//! Cars and robots on wheels: what they look like, and who steers. A vehicle looks along its X axis.
//!
//! The wheels are only drawn. In the physics world, a vehicle is one body that slides without friction,
//! and each step it gets the speed that its wheels would give it.

use super::build::Place;
use super::document::{Chassis, Color, Drive, Kind, Material, Node};
use super::sensors::{Obstacles, on_floor};
use crate::viewport::math::{Quat, Vec3, X, Z, about, add, mul, scale, sub, turn};
use algorithms::robots::slam::practice::steer;
use algorithms::robots::slam::{Pose2, wrapped};
use geometry::path::Route;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

const STILL: Quat = super::build::STILL;
/// How far a driver sees who looks for free room, in meters.
const SIGHT: f32 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tone {
    Paint,
    Light,
    Dark,
}

/// A box or a cylinder of a vehicle, seen from its middle.
pub struct Bit {
    pub kind: Kind,
    pub at: Vec3,
    pub q: Quat,
    tone: Tone,
    rolls: bool,
}

/// The vehicle with its scale in its measures.
pub fn grown(node: &Node) -> Kind {
    let mut kind = node.kind.clone();
    if let Kind::Vehicle { size, wheel, .. } = &mut kind {
        let by = node.transform.scale;
        *size = [0, 1, 2].map(|k| size[k] * by[k]);
        *wheel = (*wheel * by[1]).min(0.5 * size[1]);
    }
    kind
}

/// What the vehicle collides as.
pub fn hull(kind: &Kind) -> Option<Kind> {
    let Kind::Vehicle { chassis, size, .. } = kind else {
        return None;
    };
    let size = *size;
    Some(match chassis {
        Chassis::Car => Kind::Box { size },
        Chassis::Rover => Kind::Cylinder {
            radius: 0.5 * size[0].min(size[2]),
            height: size[1],
        },
    })
}

pub fn bits(kind: &Kind) -> Vec<Bit> {
    let Kind::Vehicle {
        chassis,
        size,
        wheel,
        ..
    } = kind
    else {
        return Vec::new();
    };
    let ([long, high, wide], r) = (*size, *wheel);
    // From the axles to the roof.
    let low = 0.7 * r - 0.5 * high;
    let tall = 0.5 * high - low;
    let mut bits = Vec::new();
    let mut put = |kind, at, q, tone, rolls| {
        bits.push(Bit {
            kind,
            at,
            q,
            tone,
            rolls,
        });
    };
    let cuboid = |size| Kind::Box { size };
    let axles: &[f32] = match chassis {
        Chassis::Car => {
            let body = cuboid([long, 0.58 * tall, 0.88 * wide]);
            put(
                body,
                [0.0, low + 0.29 * tall, 0.0],
                STILL,
                Tone::Paint,
                false,
            );
            let roof = 0.5 * high - 0.21 * tall;
            let cabin = cuboid([0.52 * long, 0.42 * tall, 0.76 * wide]);
            put(cabin, [-0.06 * long, roof, 0.0], STILL, Tone::Light, false);
            let window = cuboid([0.02 * long, 0.3 * tall, 0.66 * wide]);
            put(window, [0.205 * long, roof, 0.0], STILL, Tone::Dark, false);
            &[0.31, -0.31]
        }
        Chassis::Rover => {
            let radius = 0.5 * long.min(wide);
            let round = |radius, height| Kind::Cylinder { radius, height };
            let body = round(0.94 * radius, 0.6 * tall);
            put(
                body,
                [0.0, low + 0.3 * tall, 0.0],
                STILL,
                Tone::Paint,
                false,
            );
            let head = round(0.7 * radius, 0.4 * tall);
            put(
                head,
                [0.0, 0.5 * high - 0.2 * tall, 0.0],
                STILL,
                Tone::Light,
                false,
            );
            // A dark window shows where it looks.
            let window = cuboid([0.24 * radius, 0.24 * tall, 0.84 * radius]);
            put(
                window,
                [0.84 * radius, low + 0.34 * tall, 0.0],
                STILL,
                Tone::Dark,
                false,
            );
            &[0.0]
        }
    };
    for x in axles {
        for side in [0.5, -0.5] {
            let tire = Kind::Cylinder {
                radius: r,
                height: 0.7 * r,
            };
            let at = [x * long, r - 0.5 * high, side * (wide - 0.7 * r)];
            put(tire, at, about(X, FRAC_PI_2), Tone::Dark, true);
            // This bar shows how the wheel turns.
            let bar = cuboid([1.3 * r, 0.28 * r, 0.08 * r]);
            let at = [at[0], at[1], side * (wide + 0.04 * r)];
            put(bar, at, STILL, Tone::Light, true);
        }
    }
    bits
}

/// The material of one bit, if it is not that of the vehicle.
pub fn dress(node: &Node, number: usize) -> Option<Material> {
    let tone = bits(&grown(node)).get(number)?.tone;
    let plain = |color| Material {
        color: Color(color),
        roughness: 0.6,
        shading: node.material.shading.clone(),
        ..Material::default()
    };
    match tone {
        Tone::Paint => None,
        Tone::Light => Some(plain(node.material.color.0.map(|c| 115 + (c / 9) * 5))),
        Tone::Dark => Some(plain([0x1e, 0x22, 0x2c])),
    }
}

/// How a bit is turned after its wheel has rolled by an angle.
pub fn rolled(node: &Node, number: usize, angle: f32) -> Option<Quat> {
    let bits = bits(&grown(node));
    let bit = bits.get(number).filter(|bit| bit.rolls)?;
    Some(mul(about(Z, -angle), bit.q))
}

#[derive(Clone, Debug)]
pub struct Driver {
    pub id: u32,
    /// How far along the path the point is that it drives to.
    way: Option<f32>,
    /// How far the wheels have turned, in radians.
    pub rolled: f32,
    /// The direction in which it explores, and the place where it chose it.
    goal: Option<(f32, [f32; 2])>,
    /// Where it has been, so that it goes elsewhere.
    trail: Arc<Vec<[f32; 2]>>,
    /// Seconds for which a car still goes back, to get around something.
    back: f32,
}

impl Driver {
    pub fn new(id: u32) -> Self {
        Self {
            id,
            way: None,
            rolled: 0.0,
            goal: None,
            trail: Arc::default(),
            back: 0.0,
        }
    }

    pub fn roll(&mut self, way: f32, wheel: f32) {
        self.rolled = (self.rolled + way / wheel.max(0.01)).rem_euclid(TAU);
    }

    /// Which part of the full speed and of the full turn to the left it wants.
    pub fn decide(
        &mut self,
        kind: &Kind,
        place: &Place,
        route: Option<&Route>,
        near: impl FnOnce(f32) -> Obstacles,
        dt: f32,
    ) -> [f32; 2] {
        let Kind::Vehicle {
            chassis,
            size,
            drive,
            ..
        } = kind
        else {
            return [0.0; 2];
        };
        match (drive, route) {
            (Drive::Path, Some(route)) => self.follow(route, place, 0.55 * size[0] + 0.25),
            (Drive::Explore, _) => {
                let is_car = *chassis == Chassis::Car;
                self.explore(is_car, *size, place, &near(SIGHT), dt)
            }
            _ => [0.0; 2],
        }
    }

    /// Drives after a point that stays a bit ahead of it on the path.
    fn follow(&mut self, route: &Route, place: &Place, lead: f32) -> [f32; 2] {
        let all = route.length();
        let mut way = self.way.unwrap_or_else(|| route.nearest(place.at));
        let pose = floor_pose(place);
        let gap = |way: f32| {
            let [x, _, z] = route.at(way);
            (f64::from(x) - pose.x).hypot(f64::from(-z) - pose.y) as f32
        };
        let mut left = 40;
        while gap(way) < lead && left > 0 {
            way += 0.05;
            left -= 1;
            if route.is_closed() {
                way = way.rem_euclid(all);
            } else if way > all {
                way = all;
                break;
            }
        }
        self.way = Some(way);
        let away = gap(way);
        if !route.is_closed() && way >= all && away < 0.15 {
            return [0.0; 2];
        }
        let [x, _, z] = route.at(way);
        let [ahead, left] = steer(&pose, [f64::from(x), f64::from(-z)]).map(|v| v as f32);
        // At the end of an open path it slows down.
        let end = if route.is_closed() || way < all {
            1.0
        } else {
            (away / lead).clamp(0.2, 1.0)
        };
        [ahead * end, left]
    }

    /// Goes where there is room and where it has been least. It has only a few short rays, like the
    /// sensors of a cheap robot.
    fn explore(
        &mut self,
        is_car: bool,
        size: Vec3,
        place: &Place,
        near: &Obstacles,
        dt: f32,
    ) -> [f32; 2] {
        let pose = floor_pose(place);
        let (here, heading) = ([pose.x as f32, pose.y as f32], pose.angle as f32);
        let turned = |angle: f32| wrapped(f64::from(angle - heading)) as f32;
        // Free way for the whole width in a direction on the floor.
        let room = |angle: f32| {
            let (left, ahead) = angle.sin_cos();
            let (way, aside) = ([ahead, 0.0, -left], [-left, 0.0, -ahead]);
            let turn = (angle - heading).cos().abs();
            let [long, wide] = [0.5 * size[0], 0.5 * size[2] + 0.06];
            let rays = [0.0, wide, -wide].map(|off| {
                let from = add(place.at, scale(aside, off));
                near.first(from, way, SIGHT).map_or(SIGHT, |hit| hit.0)
            });
            rays.into_iter().fold(SIGHT, f32::min) - long * turn
        };
        let from = |p: &[f32; 2], q: [f32; 2]| (p[0] - q[0]).hypot(p[1] - q[1]);
        if self.trail.last().is_none_or(|last| from(last, here) > 0.4) {
            let trail = Arc::make_mut(&mut self.trail);
            trail.push(here);
            if trail.len() > 600 {
                trail.drain(..200);
            }
        }
        let ahead = room(heading);
        let stuck = |(goal, _): (f32, _)| turned(goal).abs() < 0.2 && ahead < 0.45;
        let done = |(_, start): (f32, [f32; 2])| from(&start, here) > 1.0;
        if self.goal.is_none_or(|goal| stuck(goal) || done(goal)) {
            let mut best = f32::NEG_INFINITY;
            for k in 0..24 {
                let angle = heading + k as f32 * TAU / 24.0;
                let free = room(angle);
                let reach = free.min(1.8);
                let (sin, cos) = angle.sin_cos();
                let there = [here[0] + reach * cos, here[1] + reach * sin];
                let known = |p: &[f32; 2]| (-(from(p, there) / 0.7).powi(2)).exp();
                let known: f32 = self.trail.iter().map(known).sum();
                let blocked = if free < 0.5 { 5.0 } else { 0.0 };
                let score = 0.4 * free.min(2.5) - known - 0.25 * turned(angle).abs() - blocked;
                if score > best {
                    best = score;
                    self.goal = Some((angle, here));
                }
            }
        }
        let off = turned(self.goal.map_or(heading, |goal| goal.0));
        let side = off.signum();
        if self.back > 0.0 {
            self.back -= dt;
            let free = room(heading + PI) > 0.15;
            return [if free { -0.5 } else { 0.0 }, side];
        }
        if is_car && ahead < 0.35 {
            self.back = 1.4;
        }
        // It keeps away from what is beside it.
        let beside = |degrees: f32| {
            let angle = heading + f32::to_radians(degrees);
            let (left, ahead) = angle.sin_cos();
            let hit = near.first(place.at, [ahead, 0.0, -left], SIGHT);
            (0.5 * size[2] + 0.25 - hit.map_or(SIGHT, |hit| hit.0)).max(0.0)
        };
        let push = 3.0 * (beside(-60.0) - beside(60.0));
        let slow = ((ahead - 0.15) / 1.2).clamp(0.0, 1.0);
        let along = if is_car {
            off.cos().max(0.45)
        } else {
            (1.6 * off.cos() - 0.6).max(0.0)
        };
        [slow * along, (1.8 * off + push).clamp(-1.0, 1.0)]
    }
}

pub fn floor_pose(place: &Place) -> Pose2 {
    on_floor(place.at, turn(place.q, X))
}

/// A car turns only while it rolls, and never on the spot.
pub fn sharpest(chassis: Chassis, long: f32, speed: f32) -> f32 {
    match chassis {
        Chassis::Car => speed.abs() / (0.8 * long.max(0.05)),
        Chassis::Rover => f32::INFINITY,
    }
}

/// The part of `v` across `axis`, a vector of length 1.
pub fn across(v: Vec3, axis: Vec3) -> Vec3 {
    sub(v, scale(axis, crate::viewport::math::dot(v, axis)))
}
