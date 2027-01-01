//! Bindings for the figure about soft iron on the page about magnets, in centimeters.
//!
//! The module is `algorithms::fields::iron`.

use algorithms::fields::iron::{Grain, magnetize};
use algorithms::fields::lines::trace;
use algorithms::fields::magnetic::PERMEABILITY;
use algorithms::fields::magnets::{dipole_field, dipole_force};
use std::f64::consts::PI;
use wasm_bindgen::prelude::*;

const CENTI: f64 = 1e-2;
/// A bar of four balls with a radius of 5 mm.
const BALLS: usize = 4;
const RADIUS: f64 = 0.5 * CENTI;
const TESLA: f64 = 1.2;

fn minus(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn plus(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// A piece of iron below y = 0, and a bar magnet that can be moved. Both are symmetric to the plane
/// z = 0, so the field stays in it.
#[wasm_bindgen]
pub struct IronPiece {
    grains: Vec<Grain>,
    side: f64,
    /// Middles of the balls of the magnet, and the moment of each.
    balls: [[f64; 3]; BALLS],
    moment: [f64; 3],
}

impl IronPiece {
    fn is_inside(&self, place: [f64; 3]) -> bool {
        let half = 0.5001 * self.side;
        let in_iron = |g: &Grain| minus(place, g.place).iter().all(|d| d.abs() <= half);
        let in_ball = |b: &[f64; 3]| {
            let [x, y, z] = minus(place, *b);
            x * x + y * y + z * z < RADIUS * RADIUS
        };
        self.balls.iter().any(in_ball) || self.grains.iter().any(in_iron)
    }

    fn field(&self, place: [f64; 3]) -> [f64; 3] {
        let magnet = self.balls.iter().map(|b| (self.moment, *b, RADIUS));
        let iron = self.grains.iter().map(|g| (g.moment, g.place, self.side));
        magnet
            .chain(iron)
            .map(|(moment, at, closest)| dipole_field(moment, minus(place, at), closest))
            .fold([0.0; 3], plus)
    }
}

#[wasm_bindgen]
impl IronPiece {
    /// `columns` × `rows` × `depth` cubes with sides of `side` centimeters. The depth has to be even
    /// or 1.
    #[wasm_bindgen(constructor)]
    pub fn new(columns: usize, rows: usize, depth: usize, side: f64) -> Result<Self, String> {
        let count = columns * rows * depth;
        if !(1..=800).contains(&count) || !(0.1..=5.0).contains(&side) {
            return Err(format!("no iron with {count} cubes of {side} cm"));
        }
        let side = side * CENTI;
        let middle = |k: usize, count: usize| (k as f64 + 0.5 - 0.5 * count as f64) * side;
        let grains = (0..count).map(|i| {
            let (x, y, z) = (i % columns, i / columns % rows, i / columns / rows);
            let place = [
                middle(x, columns),
                -(y as f64 + 0.5) * side,
                middle(z, depth),
            ];
            Grain::new(place, side.powi(3))
        });
        Ok(Self {
            grains: grains.collect(),
            side,
            balls: [[0.0; 3]; BALLS],
            moment: [0.0; 3],
        })
    }

    /// Puts the middle of the magnet at a place, turned by `angle`, and magnetizes the iron again.
    /// Returns the force on the magnet in newtons, its torque in N·m, what a mirror instead of the
    /// iron would pull with, and the field in the strongest grain in teslas.
    pub fn put(&mut self, x: f64, y: f64, angle: f64, softness: f64) -> Vec<f64> {
        let (sin, cos) = angle.sin_cos();
        let size = TESLA / PERMEABILITY * 4.0 / 3.0 * PI * RADIUS.powi(3);
        self.moment = [size * cos, size * sin, 0.0];
        let middle = [x * CENTI, y * CENTI, 0.0];
        for (k, ball) in self.balls.iter_mut().enumerate() {
            let along = (2.0 * k as f64 + 1.0 - BALLS as f64) * RADIUS;
            *ball = plus(middle, [along * cos, along * sin, 0.0]);
        }
        let outside: Vec<[f64; 3]> = self
            .grains
            .iter()
            .map(|g| {
                let parts = self.balls.iter().map(|b| minus(g.place, *b));
                parts
                    .map(|r| dipole_field(self.moment, r, RADIUS))
                    .fold([0.0; 3], plus)
            })
            .collect();
        magnetize(&mut self.grains, &outside, softness.max(1.0), 60);

        let (mut force, mut torque) = ([0.0; 3], 0.0);
        let mut mirror = 0.0;
        for ball in &self.balls {
            let mut pull = [0.0; 3];
            for grain in &self.grains {
                let away = minus(*ball, grain.place);
                let part = dipole_force(self.moment, grain.moment, away, RADIUS);
                pull = plus(pull, part);
                let field = dipole_field(grain.moment, away, RADIUS);
                torque += self.moment[0] * field[1] - self.moment[1] * field[0];
            }
            let arm = minus(*ball, middle);
            torque += arm[0] * pull[1] - arm[1] * pull[0];
            force = plus(force, pull);
            // The picture in the mirror has its poles the other way around.
            for other in &self.balls {
                let image = [other[0], -other[1], 0.0];
                let turned = [-self.moment[0], self.moment[1], 0.0];
                mirror += dipole_force(self.moment, turned, minus(*ball, image), RADIUS)[1];
            }
        }
        let strongest = self.grains.iter().map(|g| self.strength(g));
        let strongest = strongest.fold(0.0, f64::max);
        vec![force[0], force[1], torque, mirror, strongest]
    }

    /// The grains in the plane of the page: x, y, and the direction and strength of each in teslas.
    pub fn grains(&self) -> Vec<f64> {
        let near = |g: &&Grain| g.place[2].abs() < 0.6 * self.side && g.place[2] >= 0.0;
        let grains = self.grains.iter().filter(near);
        grains
            .flat_map(|g| {
                let scale = PERMEABILITY / g.volume;
                let [x, y, _] = g.place.map(|v| v / CENTI);
                [x, y, scale * g.moment[0], scale * g.moment[1]]
            })
            .collect()
    }

    /// A field line in the plane as x, y, …, from a point next to the magnet. It ends at iron, at
    /// the magnet and at the border of the picture.
    pub fn line(&self, x: f64, y: f64, backwards: bool, border: f64) -> Vec<f64> {
        let step = if backwards { -0.2 } else { 0.2 } * CENTI;
        let go_on = |p: [f64; 3]| {
            let far = p[0].abs().max(p[1].abs()) > border * CENTI;
            (!far && !self.is_inside(p)).then_some(step)
        };
        let start = [x * CENTI, y * CENTI, 0.0];
        let line = trace(|p| self.field(p), start, go_on, 400);
        line.into_iter()
            .flat_map(|[x, y, _]| [x / CENTI, y / CENTI])
            .collect()
    }
}

impl IronPiece {
    fn strength(&self, grain: &Grain) -> f64 {
        let [x, y, z] = grain.moment;
        (x * x + y * y + z * z).sqrt() * PERMEABILITY / grain.volume
    }
}
