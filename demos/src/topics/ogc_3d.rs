//! Bindings of `algorithms::mechanics::ogc_3d`.

use algorithms::mechanics::ogc::Method;
use algorithms::mechanics::ogc_3d::{Sheets, Vec3};
use std::f64::consts::{PI, TAU};
use wasm_bindgen::prelude::*;

/// Meters between two threads of the cloth.
const SPACING: f64 = 0.048;
const BALL: f64 = 0.15;
/// Points along each side of the sheets that fall on the ball.
const SHEET: usize = 14;
/// Points along and across the towel.
const TOWEL: [usize; 2] = [27, 10];
const HEIGHT: f64 = 0.45;
/// Turns between both ends of the towel, and how much closer they come.
const TURNS: f64 = 3.0;
const SHORTER: f64 = 0.16;
/// Seconds until the towel is wound up, held, unwound and starts again.
const PHASES: [f64; 4] = [6.0, 1.5, 4.0, 1.0];

/// Points and triangles of a flat piece of cloth. `at` puts each point into space.
fn cloth([columns, rows]: [usize; 2], at: impl Fn(f64, f64) -> Vec3) -> (Vec<Vec3>, Triangles) {
    let from_middle = |i: usize, count: usize| (i as f64 - 0.5 * (count - 1) as f64) * SPACING;
    let points = (0..columns * rows)
        .map(|i| {
            at(
                from_middle(i % columns, columns),
                from_middle(i / columns, rows),
            )
        })
        .collect();
    let mut triangles = Vec::new();
    for row in 0..rows - 1 {
        for column in 0..columns - 1 {
            let i = row * columns + column;
            triangles.push([i, i + columns, i + 1]);
            triangles.push([i + 1, i + columns, i + columns + 1]);
        }
    }
    (points, triangles)
}

type Triangles = Vec<[usize; 3]>;

fn ball(radius: f64, rings: usize, sectors: usize) -> (Vec<Vec3>, Triangles) {
    let mut points = vec![[0.0, 2.0 * radius, 0.0]];
    for ring in 1..rings {
        let (out, up) = (PI * ring as f64 / rings as f64).sin_cos();
        for sector in 0..sectors {
            let (z, x) = (TAU * sector as f64 / sectors as f64).sin_cos();
            points.push([radius * out * x, radius * (1.0 + up), radius * out * z]);
        }
    }
    points.push([0.0; 3]);
    let last = points.len() - 1;
    let at = |ring: usize, sector: usize| 1 + (ring - 1) * sectors + sector % sectors;
    let mut triangles = Vec::new();
    for s in 0..sectors {
        triangles.push([0, at(1, s + 1), at(1, s)]);
        triangles.push([last, at(rings - 1, s), at(rings - 1, s + 1)]);
        for ring in 1..rings - 1 {
            triangles.push([at(ring, s), at(ring, s + 1), at(ring + 1, s)]);
            triangles.push([at(ring, s + 1), at(ring + 1, s + 1), at(ring + 1, s)]);
        }
    }
    (points, triangles)
}

/// Sheets of cloth in space that touch a ball, the ground and each other.
#[wasm_bindgen]
pub struct OgcSheets {
    scene: Sheets,
    /// First point, points, first triangle and triangles of each surface.
    parts: Vec<u32>,
    towel: bool,
    time: f64,
    shakes: f64,
    pulled: Option<usize>,
    checks: usize,
}

#[wasm_bindgen]
impl OgcSheets {
    /// The scene `ball`: two sheets that fall on a ball. Or `towel`: hands that wring a towel.
    #[wasm_bindgen(constructor)]
    pub fn new(name: &str) -> Result<Self, String> {
        let mut scene = Sheets::new(0.32 * SPACING);
        scene.floor = Some(0.0);
        let mut made = Self {
            scene,
            parts: Vec::new(),
            towel: name == "towel",
            time: 0.0,
            shakes: 0.0,
            pulled: None,
            checks: 0,
        };
        match name {
            "ball" => {
                made.add(ball(BALL, 7, 12), true);
                for (height, angle) in [(0.34_f64, 0.0_f64), (0.42, 0.25 * PI)] {
                    let (sin, cos) = angle.sin_cos();
                    let at = |x: f64, z: f64| [cos * x - sin * z, height, sin * x + cos * z];
                    made.add(cloth([SHEET; 2], at), false);
                }
            }
            "towel" => {
                made.add(cloth(TOWEL, |x, z| [x, HEIGHT, z]), false);
                made.wring();
            }
            _ => return Err(format!("no scene is called {name}")),
        }
        Ok(made)
    }

    fn add(&mut self, (points, triangles): (Vec<Vec3>, Triangles), wall: bool) {
        let first = [self.scene.points().len(), self.scene.triangles().len()];
        self.scene.add(&points, &triangles, wall);
        let part = [first[0], points.len(), first[1], triangles.len()];
        self.parts.extend(part.map(|n| n as u32));
    }

    /// Moves the hands that hold both ends of the towel.
    fn wring(&mut self) {
        let [wind, hold, unwind, rest] = PHASES;
        let t = self.time % (wind + hold + unwind + rest);
        let part = (t / wind).min((wind + hold + unwind - t) / unwind);
        let part = part.clamp(0.0, 1.0);
        let wound = part * part * (3.0 - 2.0 * part);
        let [columns, rows] = TOWEL;
        for (column, side) in [(0, -1.0), (columns - 1, 1.0)] {
            let (sin, cos) = (side * PI * TURNS * wound).sin_cos();
            let x = side * 0.5 * (columns - 1) as f64 * SPACING * (1.0 - SHORTER * wound);
            for row in 0..rows {
                let out = (row as f64 - 0.5 * (rows - 1) as f64) * SPACING * (1.0 - 0.4 * wound);
                let place = [x, HEIGHT + out * sin, out * cos];
                self.scene.hold(row * columns + column, Some(place));
            }
        }
    }

    /// First point, points, first triangle and triangles of each surface.
    pub fn parts(&self) -> Vec<u32> {
        self.parts.clone()
    }

    pub fn points(&self) -> Vec<f32> {
        let numbers = self.scene.points().as_flattened().iter();
        numbers.map(|&x| x as f32).collect()
    }

    /// Three numbers of points for each triangle.
    pub fn triangles(&self) -> Vec<u32> {
        let numbers = self.scene.triangles().as_flattened().iter();
        numbers.map(|&i| i as u32).collect()
    }

    #[wasm_bindgen(getter)]
    pub fn reach(&self) -> f64 {
        self.scene.reach()
    }

    /// Radius of the ball that each point must stay in, in meters.
    pub fn balls(&self) -> Vec<f32> {
        self.scene.balls().iter().map(|&r| r as f32).collect()
    }

    /// The places where an edge goes through a triangle, found without the distances above.
    pub fn crossings(&self) -> Vec<f32> {
        let places = self.scene.crossings();
        places.as_flattened().iter().map(|&x| x as f32).collect()
    }

    #[wasm_bindgen(getter, js_name = smallestGap)]
    pub fn smallest_gap(&self) -> f64 {
        self.scene.smallest_gap()
    }

    /// How often the last step measured all distances.
    #[wasm_bindgen(getter)]
    pub fn checks(&self) -> usize {
        self.checks
    }

    /// Pulls a point to a place. A negative number of a point lets go.
    pub fn pull(&mut self, point: i32, x: f64, y: f64, z: f64) {
        if let Some(before) = self.pulled.take() {
            self.scene.hold(before, None);
        }
        let point = usize::try_from(point).ok();
        let place = [x, y, z];
        self.pulled =
            point.filter(|&p| p < self.scene.points().len() && place.iter().all(|v| v.is_finite()));
        if let Some(point) = self.pulled {
            self.scene.hold(point, Some(place));
        }
    }

    /// Throws all cloth up and around, in waves with this speed in meters per second.
    pub fn shake(&mut self, speed: f64) {
        self.shakes += 1.0;
        for point in 0..self.scene.points().len() {
            let [x, y, z] = self.scene.points()[point].map(|v| 9.0 * v + 2.0 * self.shakes);
            let wave = [
                (y + 2.0 * z).sin(),
                (x - z).sin().abs(),
                (y - 2.0 * x).cos(),
            ];
            self.scene.throw(point, wave.map(|w| speed * w));
        }
    }

    pub fn step(&mut self, seconds: f64, balls: bool) {
        // Two short steps with half of the rounds stretch the cloth less than a long one.
        const PARTS: usize = 2;
        let method = Method {
            rounds: 5,
            circles: balls,
        };
        self.checks = 0;
        for _ in 0..PARTS {
            self.time += seconds / PARTS as f64;
            if self.towel {
                self.wring();
            }
            self.scene.step(seconds / PARTS as f64, method);
            self.checks += self.scene.checks();
        }
    }
}
