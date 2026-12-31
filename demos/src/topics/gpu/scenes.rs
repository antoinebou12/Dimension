//! Scenes for the rigid solver on the card. Each one lists all bodies: first the large ones, then
//! the small boxes, then the small balls.

use algorithms::statistic::Pcg32;
use physics::gpu::GpuRules;
use physics::{CollisionShape, RigidBody};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Balls that somebody can throw. They wait far below at the end of the large bodies.
pub const BALLS: usize = 4;
/// Mass per volume. Only the ratios between the bodies matter.
const DENSITY: f32 = 8.0;

/// Numbers of the colors in `js/gpu/bodies.js`.
const GRAY: u32 = 0;
const BLUE: u32 = 1;
const ORANGE: u32 = 2;
const GREEN: u32 = 3;
const SKY: u32 = 4;
const PEACH: u32 = 5;
const YELLOW: u32 = 6;
const DARK: u32 = 7;

/// A body and its color.
type Thing = (RigidBody, u32);

pub struct Scene {
    pub bodies: Vec<RigidBody>,
    pub kinds: Vec<u32>,
    /// So many bodies at the start are large.
    pub big: usize,
    pub parts: [[u32; 3]; 4],
    pub rules: GpuRules,
    pub drum: Option<Drum>,
    pub view: [f32; 9],
}

#[derive(Default)]
struct Things {
    /// Fixed bodies that nobody sees, and others.
    hidden: Vec<RigidBody>,
    seen: Vec<Thing>,
    boxes: Vec<Thing>,
    balls: Vec<Thing>,
}

pub fn ball(radius: f32) -> CollisionShape {
    CollisionShape::Sphere { radius }
}

fn cube(half_extents: [f32; 3]) -> CollisionShape {
    CollisionShape::Box { half_extents }
}

/// Turned by an angle around the axis `y` or `z`.
fn about<const AXIS: usize>(angle: f32) -> [f32; 4] {
    let (sin, cos) = (0.5 * angle).sin_cos();
    let mut turn = [cos, 0.0, 0.0, 0.0];
    turn[AXIS + 1] = sin;
    turn
}

/// Nothing is cut.
const NO_EDGE: f32 = 1e9;

/// See [`GpuBodies::view`](super::GpuBodies::view). The middle is `high` above the origin.
fn view(high: f32, [w, h]: [f32; 2], [yaw, pitch]: [f32; 2], reach: f32, edge: f32) -> [f32; 9] {
    [0.0, high, 0.0, w, h, yaw, pitch, reach, edge]
}

impl Scene {
    pub fn new(name: &str, count: usize) -> Option<Self> {
        match name {
            "rain" => Some(rain(count)),
            "pyramid" => Some(pyramid(count)),
            "towers" => Some(towers(count)),
            "drum" => Some(drum(count)),
            "stack" => Some(stack(count)),
            "crash" => Some(crash()),
            _ => None,
        }
    }

    fn of(things: Things, view: [f32; 9]) -> Self {
        let Things {
            hidden,
            seen,
            boxes,
            balls,
        } = things;
        let counts = [seen.len(), BALLS, boxes.len(), balls.len()].map(|n| n as u32);
        let first = 1 + hidden.len() as u32;
        let floor = RigidBody::kinematic([0.0, -1.0, 0.0], cube([80.0, 1.0, 80.0]));
        let waiting = RigidBody::kinematic([0.0, -500.0, 0.0], ball(0.01));
        let (bodies, kinds) = std::iter::once(floor)
            .chain(hidden)
            .map(|body| (body, GRAY))
            .chain(seen)
            .chain(vec![(waiting, DARK); BALLS])
            .chain(boxes)
            .chain(balls)
            .unzip();
        let mut at = first;
        let parts = [0, 1, 2, 3].map(|k| {
            let part = [k as u32 % 2, at, counts[k]];
            at += counts[k];
            part
        });
        Self {
            bodies,
            kinds,
            big: parts[2][1] as usize,
            parts,
            rules: GpuRules::default(),
            drum: None,
            view,
        }
    }
}

/// Where a crowd starts: `width` × `depth` around the middle, and layers from `low` on.
struct Room {
    width: f32,
    depth: f32,
    low: f32,
    layer: f32,
}

/// Small things on a loose grid above the ground, wherever `fits` has nothing against it.
fn crowd(count: usize, room: Room, fits: impl Fn(f32, f32) -> bool) -> Things {
    let mut random = Pcg32::new(7);
    let mut random = move || random.unit_f32();
    let cells = |side: f32| ((side / 0.72) as usize).max(1);
    let (nx, nz) = (cells(room.width), cells(room.depth));
    let mut things = Things::default();
    let mut i = 0;
    while things.boxes.len() + things.balls.len() < count {
        let across = |k: usize, n: usize, side: f32| ((k as f32 + 0.5) / n as f32 - 0.5) * side;
        let layer = (i / (nx * nz)) as f32 + 0.4 * random();
        let place = [
            across(i % nx, nx, room.width),
            room.low + layer * room.layer,
            across(i / nx % nz, nz, room.depth),
        ];
        i += 1;
        if !fits(place[0], place[1]) {
            continue;
        }
        let turn = [(); 4].map(|()| random() - 0.5);
        let mut size = || 0.16 + 0.09 * random();
        let sizes = [size(), size(), size()];
        let luck = random();
        let (list, shape, kinds) = if luck < 0.4 {
            let kinds = [ORANGE, YELLOW, ORANGE];
            (&mut things.balls, ball(sizes[0] + 0.02), kinds)
        } else {
            (&mut things.boxes, cube(sizes), [BLUE, SKY, GREEN])
        };
        let body = RigidBody::new(place, DENSITY * shape.volume(), shape);
        list.push((body.with_orientation(turn), kinds[i % 3]));
    }
    things
}

fn rain(count: usize) -> Scene {
    let w = (count as f32 * 0.06).cbrt();
    let wall = |[x, z]: [f32; 2]| {
        let half = if x == 0.0 {
            [w + 0.8, 15.0, 0.4]
        } else {
            [0.4, 15.0, w]
        };
        let place = [x * (w + 0.4), 14.0, z * (w + 0.4)];
        (RigidBody::kinematic(place, cube(half)), GRAY)
    };
    let room = Room {
        width: 2.0 * w - 0.4,
        depth: 2.0 * w - 0.4,
        low: 3.0,
        layer: 1.7,
    };
    let walls = [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]];
    let things = Things {
        seen: walls.map(wall).to_vec(),
        ..crowd(count, room, |_, _| true)
    };
    let edge = 0.45 * w;
    let view = view(edge, [1.6 * w, 1.25 * w], [0.6, 0.5], 2.1 * w, edge);
    Scene::of(things, view)
}

fn pyramid(count: usize) -> Scene {
    let boxes_of = |rows: usize| rows * (rows + 1) * (2 * rows + 1) / 6;
    let rows = (1..).take_while(|&n| n == 1 || boxes_of(n) <= count);
    let rows = rows.last().unwrap_or(1);
    let mut boxes = Vec::new();
    for y in 0..rows {
        let wide = rows - y;
        let kind = [BLUE, SKY, GREEN, ORANGE, PEACH][y / 3 % 5];
        for i in 0..wide * wide {
            let across = |k: usize| 0.51 * (k as f32 - 0.5 * (wide - 1) as f32);
            let place = [across(i % wide), 0.25 + 0.5 * y as f32, across(i / wide)];
            boxes.push((RigidBody::new(place, 1.0, cube([0.25; 3])), kind));
        }
    }
    let w = 0.25 * rows as f32;
    let view = view(0.75 * w, [1.6 * w, 1.35 * w], [0.7, 0.3], 3.0 * w, NO_EDGE);
    Scene::of(
        Things {
            boxes,
            ..Things::default()
        },
        view,
    )
}

/// Round towers of bricks. Each ring covers the gaps of the one below.
fn towers(count: usize) -> Scene {
    const RING: usize = 28;
    const RADIUS: f32 = 2.75;
    let half = [0.29, 0.16, 0.22];
    let round = |x: f32| x.round() as usize;
    let bricks = count as f32 / RING as f32;
    let high = round(bricks / 5.0).clamp(4, 72);
    let many = round(bricks / high as f32).max(1);
    let around = if many == 1 {
        0.0
    } else {
        1.55 * RADIUS / (PI / many.max(3) as f32).sin()
    };
    let mut boxes = Vec::new();
    for tower in 0..many {
        let (z, x) = (TAU * tower as f32 / many as f32 + 0.5).sin_cos();
        for y in 0..high {
            let kind = [ORANGE, PEACH, YELLOW, BLUE, SKY][(tower + y / 6) % 5];
            for i in 0..RING {
                let angle = TAU * (i as f32 + 0.5 * (y % 2) as f32) / RING as f32;
                let (sin, cos) = angle.sin_cos();
                let place = [
                    around * x + RADIUS * cos,
                    half[1] * (1 + 2 * y) as f32,
                    around * z + RADIUS * sin,
                ];
                let brick = RigidBody::new(place, 1.0, cube(half));
                boxes.push((brick.with_orientation(about::<1>(FRAC_PI_2 - angle)), kind));
            }
        }
    }
    let top = 2.0 * half[1] * high as f32;
    let wide = around + RADIUS;
    let reach = 1.7 * wide.max(0.6 * top);
    let view = view(
        0.42 * top,
        [1.15 * wide, 0.64 * top],
        [0.3, 0.28],
        reach,
        NO_EDGE,
    );
    let things = Things {
        boxes,
        ..Things::default()
    };
    let mut scene = Scene::of(things, view);
    scene.rules.friction = 0.7;
    scene
}

/// A drum that turns, with four blades that lift the things.
pub struct Drum {
    /// Number of its first plank in the list of bodies.
    pub first: usize,
    /// Angle, distance from the axis, half sides and color.
    planks: Vec<(f32, f32, [f32; 3], u32)>,
    /// How high the axis is.
    high: f32,
}

impl Drum {
    /// Radians per second.
    const SPEED: f32 = 0.4;

    /// The planks after so many seconds.
    pub fn at(&self, time: f32) -> Vec<RigidBody> {
        let place = |&(start, far, half, _): &(f32, f32, [f32; 3], u32)| {
            let angle = start + Self::SPEED * time;
            let (sin, cos) = angle.sin_cos();
            let speed = Self::SPEED * far;
            RigidBody::kinematic([far * cos, self.high + far * sin, 0.0], cube(half))
                .with_orientation(about::<2>(angle))
                .with_velocity([-speed * sin, speed * cos, 0.0], [0.0, 0.0, Self::SPEED])
        };
        self.planks.iter().map(place).collect()
    }
}

fn drum(count: usize) -> Scene {
    const SIDES: usize = 20;
    const BLADES: usize = 4;
    let r = (count as f32 * 0.2).cbrt();
    let (long, high) = (0.9 * r, 1.25 * r);
    let side = |i: usize| {
        let half = [0.3, (PI / SIDES as f32).tan() * (r + 0.6), 0.5 * long];
        (TAU * i as f32 / SIDES as f32, r + 0.3, half, GRAY)
    };
    let blade = |i: usize| {
        let half = [0.15 * r, 0.12, 0.5 * long];
        (FRAC_PI_2 * i as f32 + 0.2, 0.86 * r, half, DARK)
    };
    let lid = |z: f32| {
        let place = [0.0, high, z * (0.5 * long + 0.5)];
        RigidBody::kinematic(place, cube([1.1 * r, 1.1 * r, 0.5]))
    };
    let hidden = vec![lid(1.0), lid(-1.0)];
    let drum = Drum {
        first: 1 + hidden.len(),
        planks: (0..SIDES).map(side).chain((0..BLADES).map(blade)).collect(),
        high,
    };
    let clear_of_blades = |x: f32, y: f32| {
        let (y, far) = (y - high, x.hypot(y - high));
        far < 0.66 * r || far < r - 0.5 && (2.0 * (y.atan2(x) - 0.2)).sin().abs() > 0.25
    };
    let room = Room {
        width: 1.8 * r,
        depth: long - 0.6,
        low: high - 0.88 * r,
        layer: 0.62,
    };
    let kinds = drum.planks.iter().map(|plank| plank.3);
    let things = Things {
        hidden,
        seen: drum.at(0.0).into_iter().zip(kinds).collect(),
        ..crowd(count, room, clear_of_blades)
    };
    let view = view(high, [1.35 * r, 1.25 * r], [0.35, 0.16], 1.9 * r, NO_EDGE);
    Scene {
        drum: Some(drum),
        ..Scene::of(things, view)
    }
}

/// Boxes one on the other.
fn stack(count: usize) -> Scene {
    let block = |i: usize| {
        let place = [0.0, 0.25 + 0.5 * i as f32, 0.0];
        (RigidBody::new(place, 1.0, cube([0.25; 3])), BLUE)
    };
    let high = 0.25 * count as f32;
    let view = view(high, [high, 1.1 * high], [0.6, 0.2], 3.0 * high, NO_EDGE);
    let things = Things {
        boxes: (0..count).map(block).collect(),
        ..Things::default()
    };
    Scene::of(things, view)
}

/// Two boxes and a ball that meet in empty space, where nothing changes their momentum.
fn crash() -> Scene {
    let body = |x: [f32; 3], mass, shape, v, spin| {
        let body = RigidBody::new([x[0], x[1] + 50.0, x[2]], mass, shape);
        (body.with_velocity(v, spin), BLUE)
    };
    let still = [0.0; 3];
    let boxes = vec![
        body(
            [-2.0, 0.0, 0.0],
            2.0,
            cube([0.3, 0.2, 0.4]),
            [4.0, 0.0, 0.0],
            [1.0, 2.0, 0.0],
        ),
        body(
            [0.0, 2.0, 0.0],
            3.0,
            cube([0.25; 3]),
            [0.0, -3.0, 0.2],
            still,
        ),
    ];
    let balls = vec![body(
        [2.0, 0.1, 0.1],
        1.0,
        ball(0.4),
        [-3.0, 0.0, 0.0],
        still,
    )];
    let things = Things {
        boxes,
        balls,
        ..Things::default()
    };
    let view = view(50.0, [4.0, 3.0], [0.6, 0.3], 8.0, NO_EDGE);
    let mut scene = Scene::of(things, view);
    scene.rules.gravity = [0.0; 3];
    scene.rules.drag = 0.0;
    scene
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_scene_draws_all_that_moves_and_starts_above_the_floor() {
        for name in ["rain", "pyramid", "towers", "drum", "stack"] {
            let scene = Scene::new(name, 3000).unwrap();
            let small = &scene.bodies[scene.big..];
            assert!((2500..=3500).contains(&small.len()), "{name}");
            let [seen, thrown, boxes, balls] = scene.parts;
            assert_eq!(seen[1] + seen[2], thrown[1], "{name}");
            assert_eq!(boxes[1] as usize, scene.big, "{name}");
            assert_eq!((boxes[2] + balls[2]) as usize, small.len(), "{name}");
            assert_eq!(scene.kinds.len(), scene.bodies.len());
            for body in small {
                let CollisionShape::Box { half_extents } = body.shape else {
                    continue;
                };
                assert!(body.x[1] + 1e-4 >= half_extents[1], "{name}");
            }
        }
    }
}
