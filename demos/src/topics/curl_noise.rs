//! Bindings of `algorithms::images::curl_noise` for the page about curl noise.

use algorithms::fields::lines::contour;
use algorithms::images::curl_noise::{Ball, Flow, PERIOD, Vector, advance};
use algorithms::more_statistic::random::Pcg32;
use wasm_bindgen::prelude::*;

const SIZE: f64 = PERIOD as f64;
/// Longer steps are cut into several ones.
const STEP: f64 = 1.0 / 30.0;

fn flow(seed: u32, layers: u32) -> Flow {
    Flow {
        seed,
        layers: layers.clamp(1, 5),
        gain: 0.7,
    }
}

/// Squares of the grid in one direction, after which the pattern repeats.
#[wasm_bindgen(js_name = curlSize)]
pub fn curl_size() -> f64 {
    SIZE
}

/// The landscape of a flat flow, `side` × `side` heights from about −1 to 1, row by row from below.
#[wasm_bindgen(js_name = curlHeights)]
pub fn curl_heights(seed: u32, layers: u32, time: f64, side: usize) -> Vec<f32> {
    let flow = flow(seed, layers);
    let at = |i: usize| (i as f64 + 0.5) * SIZE / side as f64;
    let height = |i: usize| flow.height([at(i % side), at(i / side)], time).0 as f32;
    (0..side * side).map(height).collect()
}

/// Lines of equal height as x and y of both ends of each piece.
#[wasm_bindgen(js_name = curlLines)]
pub fn curl_lines(seed: u32, layers: u32, time: f64, levels: &[f64], cells: usize) -> Vec<f64> {
    let flow = flow(seed, layers);
    let cells = cells.clamp(1, 400);
    let (width, scale) = (cells + 1, SIZE / cells as f64);
    let at = |i: usize| [(i % width) as f64 * scale, (i / width) as f64 * scale];
    let heights: Vec<f64> = (0..width * width)
        .map(|i| flow.height(at(i), time).0)
        .collect();
    let lines = levels
        .iter()
        .flat_map(|&level| contour(&heights, width, level));
    lines.flatten().map(|x| x * scale).collect()
}

/// `count` × `count` arrows as x, y and both parts of the speed.
#[wasm_bindgen(js_name = curlArrows)]
pub fn curl_arrows(curl: bool, seed: u32, layers: u32, time: f64, count: usize) -> Vec<f64> {
    let flow = flow(seed, layers);
    let at = |i: usize| (i as f64 + 0.5) * SIZE / count as f64;
    (0..count * count)
        .flat_map(|i| {
            let place = [at(i % count), at(i / count)];
            let [a, b] = speed(&flow, curl, place, time);
            [place[0], place[1], a, b]
        })
        .collect()
}

fn speed(flow: &Flow, curl: bool, place: [f64; 2], time: f64) -> [f64; 2] {
    if curl {
        flow.flat(place, time)
    } else {
        flow.unrelated(place, time)
    }
}

/// Particles in a square. Those that leave it on one side come back on the other.
#[wasm_bindgen]
pub struct CurlSwarm {
    places: Vec<[f64; 2]>,
    curl: bool,
}

#[wasm_bindgen]
impl CurlSwarm {
    /// With `curl`, one noise is a landscape. Without it, two noises are the two parts of the speed.
    #[wasm_bindgen(constructor)]
    pub fn new(count: usize, curl: bool) -> Self {
        let mut random = Pcg32::new(7);
        Self {
            places: (0..count.min(50_000))
                .map(|_| [SIZE * random.unit(), SIZE * random.unit()])
                .collect(),
            curl,
        }
    }

    /// Moves all particles. The noise stands still or changes, depending on `time`.
    pub fn step(&mut self, seed: u32, layers: u32, time: f64, seconds: f64) {
        let flow = flow(seed, layers);
        let steps = (seconds.clamp(0.0, 0.2) / STEP).ceil();
        for _ in 0..steps as usize {
            for place in &mut self.places {
                let next = advance(*place, seconds.min(0.2) / steps, |p| {
                    speed(&flow, self.curl, p, time)
                });
                *place = next.map(|x| x.rem_euclid(SIZE));
            }
        }
    }

    /// x and y of all particles.
    pub fn places(&self) -> Vec<f32> {
        self.places.iter().flatten().map(|&x| x as f32).collect()
    }

    /// The share of `side` × `side` small squares that have no particle.
    pub fn empty(&self, side: usize) -> f64 {
        let side = side.clamp(1, 200);
        let mut full = vec![false; side * side];
        for place in &self.places {
            let [i, j] = place.map(|x| ((x / SIZE * side as f64) as usize).min(side - 1));
            full[j * side + i] = true;
        }
        full.iter().filter(|full| !**full).count() as f64 / full.len() as f64
    }
}

/// Half the size of the box in which the smoke blows: along the wind, up, and to the side.
const BOX: Vector = [4.0, 2.2, 2.2];
/// Rows of nozzles, one for each color.
const ROWS: usize = 3;

/// Smoke that blows around a ball, from nozzles on the left.
#[wasm_bindgen]
pub struct CurlSmoke {
    places: Vec<Vector>,
    before: Vec<Vector>,
    /// The nozzle where each particle starts.
    nozzles: Vec<Vector>,
    random: Pcg32,
    ball: Ball,
    time: f64,
}

#[wasm_bindgen]
impl CurlSmoke {
    #[wasm_bindgen(constructor)]
    pub fn new(count: usize) -> Self {
        let mut random = Pcg32::new(3);
        let nozzles: Vec<Vector> = (0..count.min(30_000))
            .map(|i| {
                let up = ((i % ROWS) as f64 - 1.0) * 0.75;
                let side = 1.5 * (2.0 * random.unit() - 1.0);
                [-BOX[0], up, side]
            })
            .collect();
        let mut smoke = Self {
            places: Vec::new(),
            before: Vec::new(),
            nozzles,
            random,
            ball: Ball {
                center: [-0.6, 0.0, 0.0],
                radius: 0.9,
                near: 0.8,
            },
            time: 0.0,
        };
        // At the start, the smoke fills the whole way.
        for i in 0..smoke.nozzles.len() {
            let mut place = smoke.nozzle(i);
            place[0] += 2.0 * BOX[0] * smoke.random.unit();
            smoke.places.push(smoke.ball.outside(place));
        }
        smoke.before = smoke.places.clone();
        smoke
    }

    fn nozzle(&mut self, i: usize) -> Vector {
        let spread = [0; 3].map(|_| 0.06 * (2.0 * self.random.unit() - 1.0));
        [0, 1, 2].map(|k| self.nozzles[i][k] + spread[k])
    }

    #[wasm_bindgen(js_name = moveBall)]
    pub fn move_ball(&mut self, x: f64, y: f64, z: f64) {
        let place = [x, y, z];
        if place.iter().all(|x| x.is_finite()) {
            self.ball.center = [0, 1, 2].map(|k| place[k].clamp(-0.6 * BOX[k], 0.6 * BOX[k]));
        }
    }

    /// Middle and radius of the ball.
    pub fn ball(&self) -> Vec<f64> {
        let [x, y, z] = self.ball.center;
        vec![x, y, z, self.ball.radius]
    }

    /// Half the size of the box.
    pub fn size(&self) -> Vec<f64> {
        BOX.to_vec()
    }

    /// Blows for a short time with a wind and swirls of some strength.
    pub fn step(&mut self, seconds: f64, wind: f64, swirls: f64, layers: u32) {
        let seconds = seconds.clamp(0.0, 0.05);
        let flow = flow(12, layers);
        self.time += 0.3 * seconds;
        let (time, ball) = (self.time, self.ball);
        self.before.clone_from(&self.places);
        for i in 0..self.places.len() {
            let next = advance(self.places[i], seconds, |p| {
                let steady = ball.wind(p, [wind, 0.0, 0.0]);
                if swirls == 0.0 {
                    return steady;
                }
                let noise = flow.around(p, time, &ball);
                [0, 1, 2].map(|k| steady[k] + swirls * noise[k])
            });
            self.places[i] = ball.outside(next);
            let [x, y, z] = self.places[i];
            if x > BOX[0] || x < -BOX[0] - 0.3 || y.abs() > BOX[1] || z.abs() > BOX[2] {
                self.places[i] = self.nozzle(i);
                self.before[i] = self.places[i];
            }
        }
    }

    /// Where each particle is and where it was before the last step: six numbers for each. The
    /// particles of the three rows of nozzles take turns.
    pub fn trails(&self) -> Vec<f32> {
        let pairs = self.places.iter().zip(&self.before);
        pairs
            .flat_map(|(a, b)| [a[0], a[1], a[2], b[0], b[1], b[2]])
            .map(|x| x as f32)
            .collect()
    }
}
