//! The same drop onto the same trampoline twice: once the cloth pushes the ball back, once it can not.

use super::check;
use algorithms::simulation::cloth::Cloth;
use algorithms::simulation::trampoline::{HeavyBall, separate, trampoline};
use wasm_bindgen::prelude::*;

const THREADS: usize = 21;
const SPACING: f32 = 0.05;
const DENSITY: f32 = 0.4;
const RADIUS: f32 = 0.12;
/// Meters between the ball and the cloth at first.
const DROP: f32 = 0.25;
const PICTURES: f32 = 60.0;
const LONGEST: usize = 600;
/// How many numbers `keep` saves for a picture.
const NUMBERS: usize = 5;
/// A thread that is so many times longer than at rest would tear. The film ends there.
const TEARS: f32 = 1.5;

struct Run {
    cloth: Cloth,
    ball: HeavyBall,
    places: Vec<f32>,
    numbers: Vec<f32>,
    ended: bool,
}

/// Both runs, picture by picture.
#[wasm_bindgen]
pub struct TrampolineFilm {
    runs: [Run; 2],
    rest: f32,
}

#[wasm_bindgen]
impl TrampolineFilm {
    /// `mass` is the one of the ball in kilograms, and `stiffness` the one of a thread in newtons per
    /// meter.
    #[wasm_bindgen(constructor)]
    pub fn new(mass: f32, stiffness: f32) -> Result<TrampolineFilm, String> {
        check("the mass", f64::from(mass), 0.01..=5.0)?;
        check("the stiffness", f64::from(stiffness), 100.0..=5000.0)?;
        let cloth = trampoline(THREADS, SPACING, DENSITY, stiffness);
        let rest = middle(&cloth);
        let runs = [false, true].map(|feels_cloth| {
            let ball = HeavyBall {
                center: [0.0, rest + 0.5 * cloth.thickness + RADIUS + DROP, 0.0],
                velocity: [0.0; 3],
                radius: RADIUS,
                mass,
                feels_cloth,
            };
            let mut run = Run {
                cloth: cloth.clone(),
                ball,
                places: Vec::new(),
                numbers: Vec::new(),
                ended: false,
            };
            run.keep(0.0, rest);
            run
        });
        Ok(Self { runs, rest })
    }

    /// Three particles for each triangle of the cloth.
    pub fn triangles(&self) -> Vec<u32> {
        self.runs[0].cloth.triangles.as_flattened().to_vec()
    }

    /// Radius of the ball.
    #[wasm_bindgen(getter)]
    pub fn radius(&self) -> f32 {
        RADIUS
    }

    /// Height of the middle of the cloth before the ball comes.
    #[wasm_bindgen(getter)]
    pub fn rest(&self) -> f32 {
        self.rest
    }

    /// Three numbers for each particle in one picture. After the end of a run, its last picture stays.
    pub fn places(&mut self, pushes_back: bool, picture: usize) -> Vec<f32> {
        let run = &mut self.runs[usize::from(pushes_back)];
        let picture = run.compute(picture, self.rest);
        let size = 3 * THREADS * THREADS;
        run.places[picture * size..][..size].to_vec()
    }

    /// Five numbers for each picture up to this one, or more if they exist already: how high the
    /// lowest point of the ball is above the cloth at rest, how deep the middle of the cloth hangs
    /// below its place at rest, the mean force of the cloth on the ball since the picture before, and
    /// how far the ball is from the middle, along X and along Z.
    pub fn numbers(&mut self, pushes_back: bool, picture: usize) -> Vec<f32> {
        let run = &mut self.runs[usize::from(pushes_back)];
        run.compute(picture, self.rest);
        run.numbers.clone()
    }
}

/// How a particle and a ball at the origin move apart: two numbers for each. `heavier` is the mass of
/// the ball divided by the one of the particle. Without `pushes_back`, the ball stays where it is.
#[wasm_bindgen(js_name = separateBall)]
pub fn separate_ball(x: f32, y: f32, reach: f32, heavier: f32, pushes_back: bool) -> Vec<f32> {
    let ball = if pushes_back { 1.0 / heavier } else { 0.0 };
    let [particle, ball] =
        separate([x, y, 0.0], [0.0; 3], reach, [1.0, ball]).unwrap_or([[0.0; 3]; 2]);
    vec![particle[0], particle[1], ball[0], ball[1]]
}

fn middle(cloth: &Cloth) -> f32 {
    cloth.positions[cloth.positions.len() / 2][1]
}

impl Run {
    /// Goes on until a picture exists, and returns its number.
    fn compute(&mut self, picture: usize, rest: f32) -> usize {
        let picture = picture.min(LONGEST);
        while self.numbers.len() <= NUMBERS * picture && !self.ended {
            let push = self.cloth.step_with_ball(&mut self.ball, 1.0 / PICTURES);
            self.keep(push[1] * PICTURES, rest);
            self.ended = self.cloth.longest_stretch() > TEARS;
        }
        picture.min(self.numbers.len() / NUMBERS - 1)
    }

    fn keep(&mut self, force: f32, rest: f32) {
        let [x, y, z] = self.ball.center;
        let height = y - self.ball.radius - 0.5 * self.cloth.thickness - rest;
        let sag = rest - middle(&self.cloth);
        self.numbers.extend([height, sag, force, x, z]);
        self.places
            .extend_from_slice(self.cloth.positions.as_flattened());
    }
}
