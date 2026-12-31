//! Sensors that measure distances: LiDARs, and cameras with depth.
//!
//! SLAM only knows the floor. Seen from above, its x is X and its y is −Z, so that a turn to the left is
//! positive in both.

use super::build::Place;
use super::document::Kind;
use crate::viewport::math::{
    Quat, Vec3, X, Y, Z, about, add, cross, dot, length, scale, sub, turn, unit,
};
use algorithms::robots::slam::{Beam, Pose2, wrapped};
use algorithms::statistic::Pcg32;
use algorithms::statistic::distributions::normal;
use physics::{CollisionShape, PhysicsWorld, WorldShape};
use std::sync::Arc;

/// A camera measures this many distances from left to right, this often per second.
const DEPTHS: u32 = 160;
const CAMERA_RATE: f32 = 10.0;
pub const CAMERA_NOISE: f32 = 0.02;
/// Width of a picture divided by its height.
pub const ASPECT: f32 = 16.0 / 9.0;
/// Half of a camera's case, along where it looks.
const CASE: f32 = 0.05;

/// The place on the floor below something that looks in a direction.
pub fn on_floor(at: Vec3, ahead: Vec3) -> Pose2 {
    let angle = f64::from(-ahead[2]).atan2(f64::from(ahead[0]));
    Pose2::new(f64::from(at[0]), f64::from(-at[2]), angle)
}

/// All rigid bodies near a place, prepared for many rays.
pub struct Obstacles(Vec<(WorldShape, Vec3, f32)>);

impl Obstacles {
    /// Leaves out the bodies of the one who looks.
    pub fn around(world: &PhysicsWorld, own: &[usize], at: Vec3, range: f32) -> Self {
        let others = world.state.rigid_bodies.iter().enumerate();
        let others = others.filter(|(i, _)| !own.contains(i));
        let near = others.filter_map(|(_, body)| {
            let radius = match &body.shape {
                CollisionShape::Sphere { radius } => *radius,
                CollisionShape::Box { half_extents } => length(*half_extents),
                CollisionShape::Capsule {
                    radius,
                    half_height,
                } => radius + half_height,
                CollisionShape::Polyhedron(solid) => solid.radius(),
                CollisionShape::Compound(all) => all.radius,
                CollisionShape::HalfSpace => f32::INFINITY,
            };
            let away = sub(body.x, at);
            (length(away) - radius < range).then(|| (body.world_shape(), away, radius))
        });
        Self(near.collect())
    }

    /// Distance to the first thing in a direction of length 1, and whether it is the floor.
    pub fn first(&self, from: Vec3, way: Vec3, range: f32) -> Option<(f32, bool)> {
        let mut best = None;
        let mut reach = range;
        for (shape, away, radius) in &self.0 {
            if radius.is_finite() {
                let ahead = dot(*away, way);
                let beside = dot(*away, *away) - ahead * ahead;
                if ahead < -radius || beside > radius * radius {
                    continue;
                }
            }
            let hit = shape.ray_intersect(from, way);
            if let Some(distance) = hit.filter(|d| *d < reach && *d > 0.0) {
                reach = distance;
                best = Some((distance, matches!(shape, WorldShape::HalfSpace(_))));
            }
        }
        best
    }
}

/// A sensor while the simulation runs. Copies share what it saw.
#[derive(Clone, Debug)]
pub struct Eye {
    pub id: u32,
    /// Seconds since the last scan.
    wait: f32,
    /// What it hit, in the world.
    pub points: Arc<Vec<Vec3>>,
    /// The level ring, for SLAM, and where it was taken.
    pub beams: Arc<Vec<Beam>>,
    pub place: Pose2,
    pub fresh: bool,
    random: Pcg32,
}

struct Scan<'a> {
    obstacles: &'a Obstacles,
    from: Vec3,
    range: f32,
    noise: f32,
    heading: f64,
    points: Vec<Vec3>,
    random: &'a mut Pcg32,
}

impl Scan<'_> {
    fn look(&mut self, way: Vec3) -> Beam {
        let hit = self.obstacles.first(self.from, way, self.range);
        let error = normal(self.random, 0.0, f64::from(self.noise)) as f32;
        let distance = hit.map_or(self.range, |(d, _)| (d + error).max(0.01));
        if hit.is_some() {
            self.points.push(add(self.from, scale(way, distance)));
        }
        let angle = f64::from(-way[2]).atan2(f64::from(way[0]));
        Beam {
            angle: wrapped(angle - self.heading),
            range: f64::from(distance * way[0].hypot(way[2])),
            // The floor is no wall.
            hit: hit.is_some_and(|(_, floor)| !floor),
        }
    }
}

impl Eye {
    pub fn new(id: u32) -> Self {
        Self {
            id,
            wait: 1.0,
            points: Arc::default(),
            beams: Arc::default(),
            place: Pose2::default(),
            fresh: false,
            random: Pcg32::new(u64::from(id) + 11),
        }
    }

    /// Whether it is time to measure again.
    pub fn is_due(&mut self, kind: &Kind, dt: f32) -> bool {
        let rate = match kind {
            Kind::Lidar { rate, .. } => *rate,
            _ => CAMERA_RATE,
        };
        self.wait += dt;
        self.fresh = self.wait * rate >= 0.999;
        if self.fresh {
            self.wait = (self.wait - 1.0 / rate).clamp(0.0, 0.5 / rate);
        }
        self.fresh
    }

    /// It measures with the next step, whenever it did last.
    pub fn hurry(&mut self) {
        (self.wait, self.fresh) = (1.0, false);
    }

    /// Looks around. `aim` is the point that a camera looks at.
    pub fn measure(
        &mut self,
        kind: &Kind,
        place: &Place,
        aim: Option<Vec3>,
        obstacles: &Obstacles,
    ) {
        let ahead = match aim {
            Some(aim) => sub(aim, place.at),
            None => turn(place.q, X),
        };
        self.place = on_floor(place.at, ahead);
        let (range, noise) = match kind {
            Kind::Lidar { range, noise, .. } => (*range, *noise),
            Kind::Camera { depth, .. } => (*depth, CAMERA_NOISE),
            _ => return,
        };
        let mut scan = Scan {
            obstacles,
            from: place.at,
            range,
            noise,
            heading: self.place.angle,
            points: Vec::new(),
            random: &mut self.random,
        };
        let mut level = Vec::new();
        match kind {
            Kind::Lidar {
                beams,
                channels,
                fov,
                vertical,
                ..
            } => {
                for channel in 0..*channels {
                    let part = match channels {
                        1 => 0.0,
                        n => channel as f32 / (n - 1) as f32 - 0.5,
                    };
                    let (up, flat) = (part * vertical).to_radians().sin_cos();
                    for beam in 0..*beams {
                        let part = (beam as f32 + 0.5) / *beams as f32 - 0.5;
                        let (left, ahead) = (part * fov).to_radians().sin_cos();
                        let seen = scan.look(turn(place.q, [flat * ahead, up, -flat * left]));
                        if channel == channels / 2 {
                            level.push(seen);
                        }
                    }
                }
            }
            Kind::Camera { fov, .. } => {
                let wide = 2.0 * ((0.5 * fov.to_radians()).tan() * ASPECT).atan();
                for beam in 0..DEPTHS {
                    let part = (beam as f32 + 0.5) / DEPTHS as f32 - 0.5;
                    let (sin, cos) = (scan.heading as f32 + part * wide).sin_cos();
                    level.push(scan.look([cos, 0.0, -sin]));
                }
            }
            _ => {}
        }
        self.points = Arc::new(scan.points);
        self.beams = Arc::new(level);
    }

    pub fn bytes(&self) -> usize {
        size_of_val(&self.points[..]) + size_of_val(&self.beams[..])
    }
}

/// The case of a sensor, and its place in the world. That of a camera ends behind its eye, so that it
/// does not see it.
pub fn case(kind: &Kind, place: &Place, aim: Option<Vec3>) -> Option<(Kind, Place)> {
    match kind {
        Kind::Lidar { .. } => {
            let shape = Kind::Cylinder {
                radius: 0.07,
                height: 0.09,
            };
            Some((shape, *place))
        }
        Kind::Camera { depth, .. } if *depth > 0.0 => {
            let ahead = unit(sub(aim?, place.at))?;
            let q = facing(ahead);
            let shape = Kind::Box {
                size: [2.0 * CASE, 0.08, 0.11],
            };
            let at = sub(place.at, scale(ahead, CASE + 0.005));
            Some((shape, Place { at, q }))
        }
        _ => None,
    }
}

/// Turns X to a direction and keeps Y up.
fn facing(ahead: Vec3) -> Quat {
    let left = (-ahead[2]).atan2(ahead[0]);
    let up = ahead[1].atan2(ahead[0].hypot(ahead[2]));
    crate::viewport::math::mul(about(Y, left), about(Z, up))
}

/// Right and up of someone who looks in a direction.
pub fn sides(ahead: Vec3) -> [Vec3; 2] {
    let right = unit(cross(ahead, Y)).unwrap_or(X);
    [right, cross(right, ahead)]
}
