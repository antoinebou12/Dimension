//! Piles of bodies whose contacts are grouped, reduced, and split into islands.

use algorithms::mechanics::manifolds::area;
use algorithms::mechanics::pile::{Keep, Pile, UPRIGHT, shape::Shape};
use algorithms::statistic::random::Pcg32;
use std::f64::consts::FRAC_PI_4;
use wasm_bindgen::prelude::*;

/// Wood, in kg/m³.
const WOOD: f64 = 700.0;
/// So many thrown balls stay. Then the oldest one is thrown again.
const BALLS: usize = 6;

/// The quaternion of a turn around z.
fn tilted(angle: f64) -> [f64; 4] {
    let (sin, cos) = (0.5 * angle).sin_cos();
    [cos, 0.0, 0.0, sin]
}

fn put(pile: &mut Pile, shape: Shape, place: [f64; 3], turn: [f64; 4], density: f64) {
    let number = pile.add(shape, place, density);
    pile.bodies[number].rigid.set_orientation(turn);
}

fn fill(pile: &mut Pile, scene: &str, size: usize) -> Result<(), String> {
    const REST: [f64; 4] = [1.0, 0.0, 0.0, 0.0];
    // In the plane, everything is a thin slice.
    let deep = if pile.flat { 0.02 } else { 0.12 };
    let brick = || Shape::cuboid([0.12, 0.1, deep]);
    match scene {
        // A plate with this many corners, which lands on its edge.
        "plate" => {
            let turn = [0.62, -0.72, 0.2, 0.24];
            let plate = Shape::drum(0.2, 0.03, size.max(3));
            put(pile, plate, [0.0, 0.35, 0.0], turn, WOOD);
        }
        "plank" => {
            let corners = size.max(2);
            let mut outline: Vec<_> = (0..corners)
                .map(|i| [0.8 * i as f64 / (corners - 1) as f64 - 0.4, -0.06])
                .collect();
            outline.extend([[0.4, 0.06], [-0.4, 0.06]]);
            put(
                pile,
                Shape::prism(&outline, deep),
                [0.0, 0.35, 0.0],
                REST,
                WOOD,
            );
        }
        "tower" => {
            for i in 0..size {
                let place = [0.0, 0.081 + 0.162 * i as f64, 0.0];
                put(pile, Shape::drum(0.15, 0.08, 16), place, UPRIGHT, WOOD);
            }
        }
        // Drums and boxes that fall into a box without a lid.
        "heap" => {
            for [x, z] in [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]] {
                let half = [0.05 + 0.65 * z * z, 0.15, 0.05 + 0.65 * x * x];
                put(
                    pile,
                    Shape::cuboid(half),
                    [0.7 * x, 0.15, 0.7 * z],
                    REST,
                    0.0,
                );
            }
            let mut random = Pcg32::new(5);
            for i in 0..size {
                let (layer, spot) = (i / 9, i % 9);
                let mut near = |k: usize| 0.4 * (k as f64 - 1.0) + 0.06 * (random.unit() - 0.5);
                let place = [near(spot % 3), 0.5 + 0.32 * layer as f64, near(spot / 3)];
                let turn = [1.0, 0.3 * near(2), near(i % 3), 0.2 * near(i % 2)];
                let shape = if i % 2 == 0 {
                    Shape::drum(0.13, 0.07, 16)
                } else {
                    Shape::cuboid([0.13, 0.08, 0.1])
                };
                let turn = if i % 4 == 0 { UPRIGHT } else { turn };
                put(pile, shape, place, turn, WOOD);
            }
        }
        // Two slopes of tiles, with a box and a plank between them.
        "trough" => {
            let long = 0.6 / size.max(1) as f64;
            for side in [-1.0, 1.0_f64] {
                let turn = tilted(FRAC_PI_4 * side);
                let (sin, cos) = FRAC_PI_4.sin_cos();
                for i in 0..size.max(1) {
                    let up = (2 * i + 1) as f64 * long;
                    let place = [
                        side * (up * cos + 0.05 * sin),
                        up * sin - 0.05 * cos + 0.1,
                        0.0,
                    ];
                    let tile = Shape::cuboid([long, 0.05, 0.5]);
                    put(pile, tile, place, turn, 0.0);
                }
            }
            let small = Shape::cuboid([0.2, 0.2, if pile.flat { deep } else { 0.2 }]);
            put(pile, small, [0.02, 0.75, 0.0], tilted(0.6), WOOD);
            put(pile, brick(), [-0.05, 1.25, 0.0], tilted(0.3), WOOD);
        }
        // Boxes on a floor of tiles that lie side by side.
        "tiles" => {
            let half = 0.8 / size.max(1) as f64;
            let at = |i: usize| (2 * i + 1) as f64 * half - 0.8;
            for i in 0..size * size {
                let tile = Shape::cuboid([half, 0.05, half]);
                put(pile, tile, [at(i % size), 0.05, at(i / size)], REST, 0.0);
            }
            let plate = Shape::cuboid([0.36, 0.05, 0.36]);
            put(pile, plate, [0.03, 0.4, 0.02], tilted(0.1), WOOD);
            put(pile, brick(), [-0.1, 0.8, 0.05], tilted(0.4), WOOD);
            let drum = Shape::drum(0.13, 0.08, 16);
            put(pile, drum, [0.15, 1.2, -0.1], UPRIGHT, WOOD);
        }
        // A plank that leans against the steps of a staircase.
        "steps" => {
            for i in 0..size {
                let high = 0.09 * (i + 1) as f64;
                let place = [0.24 * i as f64 - 0.4, high, 0.0];
                put(pile, Shape::cuboid([0.12, high, 0.4]), place, REST, 0.0);
            }
            let end = 0.24 * size as f64 - 0.4;
            for i in 0..3 {
                let place = [end - 0.3 - 0.35 * i as f64, 1.2 + 0.3 * i as f64, 0.0];
                put(pile, brick(), place, tilted(0.2 + 0.4 * i as f64), WOOD);
            }
        }
        // As many towers of boxes, next to each other or in a square.
        "towers" => {
            let side = if pile.flat {
                size
            } else {
                (size as f64).sqrt().ceil() as usize
            };
            let at = |i: usize| 0.75 * (i as f64 - 0.5 * (side as f64 - 1.0));
            for i in 0..size {
                let z = if pile.flat { 0.0 } else { at(i / side) };
                for k in 0..5 {
                    let place = [at(i % side), 0.101 + 0.202 * k as f64, z];
                    put(pile, brick(), place, REST, WOOD);
                }
            }
        }
        "dominoes" => {
            for i in 0..size {
                let x = 0.2 * (i as f64 - 0.5 * (size as f64 - 1.0));
                let domino = Shape::cuboid([0.025, 0.18, 0.09]);
                put(pile, domino, [x, 0.181, 0.0], REST, WOOD);
            }
        }
        // Planks that lie on pillars, so that everything is one island.
        "bridge" => {
            for i in 0..=size {
                let x = 0.8 * (i as f64 - 0.5 * size as f64);
                for k in 0..3 {
                    let place = [x, 0.101 + 0.202 * k as f64, 0.0];
                    put(pile, brick(), place, REST, WOOD);
                }
                if i < size {
                    let plank = Shape::cuboid([0.36, 0.03, deep]);
                    put(pile, plank, [x + 0.4, 0.64, 0.0], REST, WOOD);
                }
            }
        }
        _ => return Err(format!("there is no scene {scene}")),
    }
    Ok(())
}

fn keep(name: &str, reach: f64, angle: f64) -> Result<Keep, String> {
    match name {
        "all" => Ok(Keep::All),
        "four" => Ok(Keep::Four),
        "patches" if reach > 0.0 && angle >= 0.0 => Ok(Keep::Patches(reach, angle)),
        _ => Err(format!("{name} {reach} {angle} is no choice of contacts")),
    }
}

/// A scene with bodies that fall, and all that is known about their contacts and islands.
#[wasm_bindgen]
pub struct PileLab {
    pile: Pile,
    balls: Vec<usize>,
}

#[wasm_bindgen]
impl PileLab {
    /// A scene with a name, and a number that says how large it is. In a flat one, nothing leaves the
    /// xy plane. All contacts count at first.
    #[wasm_bindgen(constructor)]
    pub fn new(scene: &str, size: usize, flat: bool) -> Result<PileLab, String> {
        let mut pile = Pile::new(Keep::All);
        pile.flat = flat;
        fill(&mut pile, scene, size.min(150))?;
        Ok(Self {
            pile,
            balls: Vec::new(),
        })
    }

    /// Chooses the contacts of the solver: `all`, `four` for each pair of bodies, or four for each of
    /// the `patches`, which have a reach in meters and an angle in radians.
    pub fn keep(&mut self, name: &str, reach: f64, angle: f64) -> Result<(), String> {
        self.pile.keep = keep(name, reach, angle)?;
        self.wake();
        Ok(())
    }

    /// How often the solver goes through all contacts.
    pub fn rounds(&mut self, rounds: usize) {
        self.pile.rounds = rounds.clamp(1, 200);
    }

    /// Whether calm islands fall asleep, and whether the floor connects islands.
    pub fn rules(&mut self, sleep: bool, floor_connects: bool) {
        (self.pile.sleep, self.pile.floor_connects) = (sleep, floor_connects);
        self.wake();
    }

    fn wake(&mut self) {
        for i in 0..self.pile.bodies.len() {
            self.pile.wake(self.pile.bodies[i].island);
        }
    }

    /// Throws a ball with a radius in meters from a place with a speed in m/s. The numbers have to be
    /// finite.
    pub fn throw(&mut self, place: &[f64], velocity: &[f64], radius: f64) -> Result<(), String> {
        let three = |v: &[f64]| <[f64; 3]>::try_from(v).ok();
        let (Some(mut place), Some(velocity)) = (three(place), three(velocity)) else {
            return Err("a place and a velocity have three numbers".into());
        };
        let sum: f64 = place.iter().chain(&velocity).sum();
        if !sum.is_finite() || !(0.01..=1.0).contains(&radius) {
            return Err("this ball can not be thrown".into());
        }
        place[1] = place[1].max(radius);
        let ball = if self.balls.len() < BALLS {
            self.pile.add(Shape::Ball(radius), place, 3.0 * WOOD)
        } else {
            let ball = self.balls.remove(0);
            self.pile.wake(self.pile.bodies[ball].island);
            ball
        };
        self.balls.push(ball);
        let rigid = &mut self.pile.bodies[ball].rigid;
        (rigid.position, rigid.velocity, rigid.spin) = (place, velocity, [0.0; 3]);
        Ok(())
    }

    /// First part of a step: looks for contacts and chooses the ones for the solver.
    pub fn find(&mut self) {
        self.pile.find();
    }

    /// Second part: finds the islands and lets them sleep. The time is in seconds.
    pub fn group(&mut self, time: f64) {
        self.pile.group(time);
    }

    /// Last part: the solver, and the motion.
    pub fn solve(&mut self, time: f64) {
        self.pile.solve(time);
    }

    /// The shape of a body: its radius for a ball. Otherwise half of its thickness, and then the
    /// corners of its outline.
    pub fn shape(&self, body: usize) -> Vec<f64> {
        match self.pile.bodies.get(body).map(|body| &body.shape) {
            None => Vec::new(),
            Some(Shape::Ball(radius)) => vec![*radius],
            Some(shape) => {
                let (outline, half) = shape.outline().unwrap_or((&[], 0.0));
                let corners = outline.as_flattened().iter().copied();
                std::iter::once(half).chain(corners).collect()
            }
        }
    }

    /// Where all bodies are, with seven numbers each: the center, and the turn as a quaternion.
    pub fn places(&self) -> Vec<f64> {
        let each = self.pile.bodies.iter().map(|body| &body.rigid);
        each.flat_map(|b| b.position.into_iter().chain(b.orientation()))
            .collect()
    }

    /// The island of each body, or -1 if it never moves.
    pub fn islands(&self) -> Vec<i32> {
        let island = |body: &_| self.number(body);
        self.pile.bodies.iter().map(island).collect()
    }

    fn number(&self, body: &algorithms::mechanics::pile::Body) -> i32 {
        if body.fixed() { -1 } else { body.island as i32 }
    }

    /// 1 for each body that sleeps, and 0 for the others.
    pub fn asleep(&self) -> Vec<u8> {
        let asleep = self.pile.bodies.iter().map(|body| body.asleep);
        asleep.map(u8::from).collect()
    }

    /// All contacts, with twelve numbers each: place, normal, depth in meters, push in newtons, patch,
    /// when it was chosen (or -1), body, and the other body (or -1 for the floor).
    pub fn contacts(&self) -> Vec<f64> {
        let each = self.pile.contacts.iter();
        each.flat_map(|c| {
            let ([x, y, z], [u, v, w]) = (c.point.pos, c.point.normal);
            let order = c.order.map_or(-1.0, |order| order as f64);
            let other = c.other.map_or(-1.0, |other| other as f64);
            let [patch, body] = [c.patch, c.body].map(|i| i as f64);
            [
                x,
                y,
                z,
                u,
                v,
                w,
                c.point.depth,
                c.push,
                patch,
                order,
                body,
                other,
            ]
        })
        .collect()
    }

    /// How many contacts there are, and how many the solver got.
    pub fn counts(&self) -> Vec<usize> {
        let kept = self.pile.contacts.iter().filter(|c| c.order.is_some());
        vec![self.pile.contacts.len(), kept.count()]
    }

    /// The area in m² that all contacts of the patches span, and the one of those that were kept.
    pub fn areas(&self) -> Vec<f64> {
        self.pile.areas().to_vec()
    }

    /// The largest speed in m/s with which two surfaces still run into each other.
    #[wasm_bindgen(js_name = leftOver)]
    pub fn left_over(&self) -> f64 {
        self.pile.left_over()
    }

    /// The weight of all bodies in newtons.
    pub fn weight(&self) -> f64 {
        let masses = self.pile.bodies.iter().map(|body| body.rigid.mass());
        masses.sum::<f64>() * -self.pile.gravity
    }

    /// The energy of all bodies in joules.
    pub fn energy(&self) -> f64 {
        self.pile.energy()
    }
}

/// The area around some points in the plane, two numbers each.
#[wasm_bindgen(js_name = areaAround)]
#[must_use]
pub fn area_around(points: &[f64]) -> f64 {
    let (points, _) = points.as_chunks();
    if points.is_empty() { 0.0 } else { area(points) }
}
