//! A toy version of the models that make a 3D shape from a word or a picture.
//!
//! It has the same two halves as the large ones. The *decoder* is a network that gets two numbers,
//! the code of a shape, and a place, and answers with the distance to the surface. Nobody tells it
//! what the two numbers mean: the codes of all examples are learned together with the weights. The
//! *flow* is a second network. It moves random points to the codes that belong to a word, so it can
//! come up with new ones.
//!
//! The large models do this with codes of thousands of numbers, billions of weights and hundreds of
//! thousands of examples. This one has five words, and all of its examples are simple.
//!
//! J. J. Park and others, *DeepSDF: Learning Continuous Signed Distance Functions for Shape
//! Representation*, 2019. X. Liu, C. Gong and Q. Liu, *Flow Straight and Fast: Learning to Generate
//! and Transfer Data with Rectified Flow*, 2022.

use super::network::{Network, Trace};
use crate::optimization::adam::Adam;
use crate::rendering::vector::{Vec3, vec3};
use crate::shapes::field_modeling::{Node, Op};
use crate::statistic::{Pcg32, distributions::normal};

/// The words that the model knows.
pub const WORDS: [&str; 5] = ["ball", "box", "can", "ring", "chair"];
/// Examples for each word.
pub const EXAMPLES: usize = 16;
/// Steps of [`ShapeModel::study_shapes`] until the result is as good as it gets.
pub const SHAPE_STEPS: u32 = 12_000;
/// Steps of [`ShapeModel::study_flow`] until the result is as good as it gets.
pub const FLOW_STEPS: u32 = 6_000;

/// The two numbers that stand for a shape.
pub type Code = [f32; 2];

const CODES: usize = WORDS.len() * EXAMPLES;
/// The code, the place, and its sine and cosine, which help with sharp corners.
const DECODER: [usize; 5] = [11, 48, 48, 48, 1];
/// The place, the time, and one number for each word.
const FLOW: [usize; 4] = [3 + WORDS.len(), 40, 40, 2];
/// Farther from the surface, the exact distance does not matter.
const NEAR: f32 = 0.16;
/// Places that [`ShapeModel::grid`] computes at once.
const LANES: usize = 8;

/// The model, and what it needs for learning.
#[derive(Debug, Clone)]
pub struct ShapeModel {
    decoder: Network,
    flow: Network,
    codes: Vec<Code>,
    examples: Vec<Node>,
    shape_teacher: Teacher,
    flow_teacher: Teacher,
    random: Pcg32,
}

/// Adam works with `f64`, so it has its own copy of the numbers that it changes.
#[derive(Debug, Clone)]
struct Teacher {
    adam: Adam,
    place: Vec<f64>,
    steps: u32,
}

impl Teacher {
    fn new(numbers: impl Iterator<Item = f32>) -> Self {
        let place: Vec<f64> = numbers.map(f64::from).collect();
        Self {
            adam: Adam::new(place.len()),
            place,
            steps: 0,
        }
    }

    /// Large steps at first, and small ones at the end.
    fn step(&mut self, gradient: &[f32], all: u32) {
        let share = (f64::from(self.steps) / f64::from(all)).min(1.0);
        let rate = 4e-3 * 0.04_f64.powf(share);
        let slope: Vec<f64> = gradient.iter().map(|&v| f64::from(v)).collect();
        self.adam.step(&mut self.place, &slope, rate);
        self.steps += 1;
    }
}

/// The shapes to learn from, all of them with a size below 1 in each direction.
fn example(word: usize, random: &mut Pcg32) -> Node {
    let mut between = |low: f64, high: f64| low + (high - low) * random.unit();
    let shape = |op, size: &[f64], place: [f64; 3]| {
        Node::new(op, &[size, &place, &[1.0; 3]].concat(), vec![])
    };
    let middle = [0.0; 3];
    match word {
        0 => shape(Op::Ball, &[between(0.35, 0.65)], middle),
        1 => {
            let half = [0; 3].map(|_| between(0.28, 0.6));
            shape(Op::Box, &[half[0], half[1], half[2], 0.03], middle)
        }
        2 => {
            let size = [between(0.2, 0.42), between(0.45, 0.72)];
            shape(Op::Cylinder, &size, middle)
        }
        3 => {
            let size = [between(0.42, 0.56), between(0.12, 0.2)];
            shape(Op::Ring, &size, middle)
        }
        _ => {
            let (wide, seat) = (between(0.34, 0.5), between(-0.16, 0.06));
            let back = between(0.5, 0.75);
            let side = 0.09;
            let legs = 0.5 * (seat + 0.65);
            let leg = |x| shape(Op::Box, &[side, legs, wide, 0.02], [x, legs - 0.65, 0.0]);
            Node::new(
                Op::Union,
                &[0.0],
                vec![
                    shape(Op::Box, &[wide, 0.1, wide, 0.02], [0.0, seat, 0.0]),
                    shape(
                        Op::Box,
                        &[wide, 0.5 * (back - seat), side, 0.02],
                        [0.0, 0.5 * (back + seat), side - wide],
                    ),
                    leg(side - wide),
                    leg(wide - side),
                ],
            )
        }
    }
}

fn decoder_input([a, b]: Code, [x, y, z]: [f32; 3]) -> [f32; DECODER[0]] {
    let (u, v, w) = (3.2 * x, 3.2 * y, 3.2 * z);
    [
        a,
        b,
        2.0 * x,
        2.0 * y,
        2.0 * z,
        u.sin(),
        v.sin(),
        w.sin(),
        u.cos(),
        v.cos(),
        w.cos(),
    ]
}

fn flow_input([x, y]: Code, time: f32, word: usize) -> [f32; FLOW[0]] {
    let mut input = [0.0; FLOW[0]];
    input[..3].copy_from_slice(&[x, y, 2.0 * time - 1.0]);
    input[3 + word] = 1.0;
    input
}

impl ShapeModel {
    /// A model that knows nothing. The codes of each word start close together, on a circle.
    #[must_use]
    pub fn new(seed: u64) -> Self {
        // The examples are always the same, so that codes from a file fit to them.
        let mut fixed = Pcg32::new(77);
        let examples = (0..CODES).map(|i| example(i / EXAMPLES, &mut fixed));
        let examples = examples.collect();
        let mut random = Pcg32::new(seed);
        let codes = (0..CODES).map(|i| {
            let angle = (i / EXAMPLES) as f64 / WORDS.len() as f64 * std::f64::consts::TAU;
            let (sin, cos) = (angle + 0.3).sin_cos();
            [cos, sin].map(|v| normal(&mut random, v, 0.12) as f32)
        });
        let codes: Vec<Code> = codes.collect();
        let decoder = Network::new(&DECODER, 0.2, &mut random);
        let flow = Network::new(&FLOW, 0.2, &mut random);
        Self::assemble(decoder, flow, codes, examples, random)
    }

    fn assemble(
        decoder: Network,
        flow: Network,
        codes: Vec<Code>,
        examples: Vec<Node>,
        random: Pcg32,
    ) -> Self {
        let numbers = decoder.weights.iter().copied();
        let shape_teacher = Teacher::new(numbers.chain(codes.iter().flatten().copied()));
        let flow_teacher = Teacher::new(flow.weights.iter().copied());
        Self {
            decoder,
            flow,
            codes,
            examples,
            shape_teacher,
            flow_teacher,
            random,
        }
    }

    /// How many weights both networks have.
    #[must_use]
    pub fn weights(&self) -> [usize; 2] {
        [self.decoder.weights.len(), self.flow.weights.len()]
    }

    /// The codes of all examples, first those of the first word.
    #[must_use]
    pub fn codes(&self) -> &[Code] {
        &self.codes
    }

    /// Steps of learning so far, for the shapes and for the flow.
    #[must_use]
    pub fn steps(&self) -> [u32; 2] {
        [self.shape_teacher.steps, self.flow_teacher.steps]
    }

    /// The exact shape of an example.
    ///
    /// # Panics
    ///
    /// If there is no such example.
    #[must_use]
    pub fn example(&self, index: usize) -> &Node {
        &self.examples[index]
    }

    /// Learns from 256 random places around 16 examples, and returns the average error of the
    /// distance.
    pub fn study_shapes(&mut self) -> f32 {
        let (shapes, places) = (16, 16);
        let mut gradient = vec![0.0; self.shape_teacher.place.len()];
        let (weights, codes) = gradient.split_at_mut(self.decoder.weights.len());
        let mut trace = Trace::default();
        let part = 1.0 / (shapes * places) as f32;
        let mut sum = 0.0;
        for _ in 0..shapes {
            let which = self.random.below(CODES as u32) as usize;
            let code = self.codes[which];
            for i in 0..places {
                let place = near_surface(&self.examples[which], i % 4 == 0, &mut self.random);
                let wanted = self.examples[which].sample(place).0 as f32;
                let input = decoder_input(code, <[f64; 3]>::from(place).map(|v| v as f32));
                let found = self.decoder.run(&input, &mut trace)[0];
                let error = found.clamp(-NEAR, NEAR) - wanted.clamp(-NEAR, NEAR);
                sum += error.abs();
                // The size of the error counts, but not its square, so that a few bad places near a
                // corner do not decide everything.
                let slope = part * (error / 0.02).clamp(-1.0, 1.0);
                self.decoder.back(&mut trace, &[slope], weights);
                for (k, slope) in trace.input_slopes(2).iter().enumerate() {
                    codes[2 * which + k] += slope;
                }
            }
            // Codes stay near the middle, so that there are no large gaps between them.
            for k in 0..2 {
                codes[2 * which + k] += 2e-4 * code[k];
            }
        }
        self.shape_teacher.step(&gradient, SHAPE_STEPS);
        let count = self.decoder.weights.len();
        let (weights, codes) = self.shape_teacher.place.split_at(count);
        copy(weights, &mut self.decoder.weights);
        for (code, new) in self.codes.iter_mut().zip(codes.chunks(2)) {
            *code = [new[0] as f32, new[1] as f32];
        }
        sum * part
    }

    /// Learns how to get from random points to the codes, and returns the average square of the
    /// error. The codes should be ready.
    ///
    /// Take a random point and a random code, and some place on the straight line between them. The
    /// network sees the place and the word, and has to say in which direction the code lies.
    pub fn study_flow(&mut self) -> f32 {
        let batch = 128;
        let part = 1.0 / batch as f32;
        let mut gradient = vec![0.0; self.flow.weights.len()];
        let mut trace = Trace::default();
        let mut sum = 0.0;
        for _ in 0..batch {
            let which = self.random.below(CODES as u32) as usize;
            let code = self.codes[which];
            let start = self.noise();
            let time = self.random.unit() as f32;
            let place = [0, 1].map(|k| (1.0 - time) * start[k] + time * code[k]);
            let input = flow_input(place, time, which / EXAMPLES);
            let found = self.flow.run(&input, &mut trace);
            let error = [0, 1].map(|k| found[k] - (code[k] - start[k]));
            sum += error[0] * error[0] + error[1] * error[1];
            let slope = error.map(|e| 2.0 * part * e);
            self.flow.back(&mut trace, &slope, &mut gradient);
        }
        self.flow_teacher.step(&gradient, FLOW_STEPS);
        copy(&self.flow_teacher.place, &mut self.flow.weights);
        sum * part
    }

    /// A random point to start from. All of its values are possible, but most are near 0.
    pub fn noise(&mut self) -> Code {
        [0; 2].map(|_| normal(&mut self.random, 0.0, 1.0) as f32)
    }

    /// The direction in which the flow moves a point for a word, at a time from 0 to 1.
    ///
    /// # Panics
    ///
    /// If there is no such word.
    #[must_use]
    pub fn velocity(&self, word: usize, place: Code, time: f32) -> Code {
        assert!(word < WORDS.len(), "the model has {} words", WORDS.len());
        let mut trace = Trace::default();
        let out = self.flow.run(&flow_input(place, time, word), &mut trace);
        [out[0], out[1]]
    }

    /// Follows the flow in equal steps. Returns all places on the way, and the last one is the code.
    ///
    /// # Panics
    ///
    /// If there is no such word.
    #[must_use]
    pub fn generate(&self, word: usize, start: Code, steps: u32) -> Vec<Code> {
        let dt = 1.0 / steps.max(1) as f32;
        let mut way = vec![start];
        let mut place = start;
        for i in 0..steps.max(1) {
            let speed = self.velocity(word, place, i as f32 * dt);
            place = [0, 1].map(|k| place[k] + dt * speed[k]);
            way.push(place);
        }
        way
    }

    /// The distance from a place to the surface of the shape with this code.
    #[must_use]
    pub fn distance(&self, code: Code, place: [f32; 3]) -> f32 {
        let mut trace = Trace::default();
        self.decoder.run(&decoder_input(code, place), &mut trace)[0]
    }

    /// The distances at `(cells + 1)³` places in the cube from −1 to 1, x first. Also returns how
    /// often the network was asked.
    ///
    /// On a fine grid, it first asks only at every fourth place. Where the surface is far away, the
    /// places in between get a mix of those, because only the ones next to the surface have to be
    /// right.
    ///
    /// # Panics
    ///
    /// If `cells` is not a multiple of 4.
    #[must_use]
    pub fn grid(&self, code: Code, cells: usize) -> (Vec<f32>, usize) {
        assert!(cells >= 4 && cells.is_multiple_of(4), "{cells} cells");
        // The blocks must not be larger than the smallest parts of the shapes.
        let stride = match cells {
            32.. => 4,
            16.. => 2,
            _ => 1,
        };
        let side = cells + 1;
        let index = |[x, y, z]: [usize; 3]| x + side * (y + side * z);
        let coarse = |[x, y, z]: [usize; 3]| x % stride + y % stride + z % stride == 0;
        let all = || {
            (0..side)
                .flat_map(move |z| (0..side).flat_map(move |y| (0..side).map(move |x| [x, y, z])))
        };
        let mut values = vec![0.0; side.pow(3)];
        let first: Vec<_> = all().filter(|&p| coarse(p)).collect();
        self.ask(code, cells, &first, |p, d| values[index(p)] = d);

        let mut second = Vec::new();
        for p in all().filter(|&p| !coarse(p)) {
            let low = p.map(|v| (v / stride).min(cells / stride - 1) * stride);
            let share = [0, 1, 2].map(|k| (p[k] - low[k]) as f32 / stride as f32);
            let (mut sum, mut near) = (0.0, false);
            for corner in 0..8 {
                let mut weight = 1.0;
                let q = [0, 1, 2].map(|k| {
                    let upper = corner >> k & 1 == 1;
                    weight *= if upper { share[k] } else { 1.0 - share[k] };
                    low[k] + if upper { stride } else { 0 }
                });
                let value = values[index(q)];
                sum += weight * value;
                near |= value.abs() < 0.9 * NEAR;
            }
            values[index(p)] = sum;
            if near {
                second.push(p);
            }
        }
        self.ask(code, cells, &second, |p, d| values[index(p)] = d);
        (values, first.len() + second.len())
    }

    /// Asks the decoder at many places of a grid, eight at a time.
    fn ask(
        &self,
        code: Code,
        cells: usize,
        places: &[[usize; 3]],
        mut take: impl FnMut([usize; 3], f32),
    ) {
        let mut memory = Vec::new();
        for group in places.chunks(LANES) {
            let mut inputs = [[0.0; LANES]; DECODER[0]];
            for (lane, p) in group.iter().enumerate() {
                let place = p.map(|v| 2.0 * v as f32 / cells as f32 - 1.0);
                for (row, value) in inputs.iter_mut().zip(decoder_input(code, place)) {
                    row[lane] = value;
                }
            }
            let out = self.decoder.run_many(&inputs, &mut memory)[0];
            for (p, d) in group.iter().zip(out) {
                take(*p, d);
            }
        }
    }

    /// Everything that was learned, as bytes for a file.
    #[must_use]
    pub fn store(&self) -> Vec<u8> {
        let numbers = self.decoder.weights.iter().chain(&self.flow.weights);
        (numbers.chain(self.codes.iter().flatten()))
            .flat_map(|v| v.to_le_bytes())
            .collect()
    }

    /// Reads what [`store`](Self::store) wrote. Nothing if the length is wrong.
    #[must_use]
    pub fn load(bytes: &[u8]) -> Option<Self> {
        let mut model = Self::new(1);
        let (parts, rest) = bytes.as_chunks::<4>();
        let [decoder, flow] = model.weights();
        if !rest.is_empty() || parts.len() != decoder + flow + 2 * CODES {
            return None;
        }
        let numbers: Vec<f32> = parts.iter().map(|&b| f32::from_le_bytes(b)).collect();
        if numbers.iter().any(|v| !v.is_finite()) {
            return None;
        }
        let (first, rest) = numbers.split_at(decoder);
        let (second, codes) = rest.split_at(flow);
        model.decoder.weights.copy_from_slice(first);
        model.flow.weights.copy_from_slice(second);
        let codes = codes.chunks(2).map(|c| [c[0], c[1]]).collect();
        let mut model = Self::assemble(
            model.decoder,
            model.flow,
            codes,
            model.examples,
            model.random,
        );
        model.shape_teacher.steps = SHAPE_STEPS;
        model.flow_teacher.steps = FLOW_STEPS;
        Some(model)
    }
}

fn copy(from: &[f64], to: &mut [f32]) {
    for (to, from) in to.iter_mut().zip(from) {
        *to = *from as f32;
    }
}

/// A random place: anywhere, or close to the surface, where it matters the most.
fn near_surface(shape: &Node, anywhere: bool, random: &mut Pcg32) -> Vec3 {
    let mut one = || 2.0 * random.unit() - 1.0;
    let mut place = vec3(one(), one(), one());
    if anywhere {
        return place;
    }
    // Go as far as the distance says, against the direction in which it grows. Twice, because the
    // distance near a corner is not exact.
    for _ in 0..2 {
        let e = 1e-3;
        let here = shape.sample(place).0;
        let slope = |step: Vec3| (shape.sample(place + step).0 - here) / e;
        let up = vec3(
            slope(vec3(e, 0.0, 0.0)),
            slope(vec3(0.0, e, 0.0)),
            slope(vec3(0.0, 0.0, e)),
        );
        place = place - up * here;
    }
    let mut blur = || normal(random, 0.0, 0.05);
    place + vec3(blur(), blur(), blur())
}
