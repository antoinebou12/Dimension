//! Bindings of `algorithms::clustering` for its pages.

use algorithms::clustering::kmeans::{self, MAX_ROUNDS, Rounds};
use algorithms::clustering::mixture::{Em, Mixture};
use algorithms::images::picture::lighthouse;
use algorithms::more_statistic::Pcg32;
use algorithms::more_statistic::distributions::normal;
use std::f64::consts::PI;
use wasm_bindgen::prelude::*;

fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

/// The corner opposite to (0, 0) of the area that all examples in 2D lie in.
const AREA: [f64; 2] = [12.0, 8.0];

/// Adds random points of one bell. The arrows `a` and `b` are its two half-axes.
fn add_bell(
    points: &mut Vec<f64>,
    random: &mut Pcg32,
    count: u32,
    middle: [f64; 2],
    [a, b]: [[f64; 2]; 2],
) {
    for _ in 0..count {
        let (u, v) = (normal(random, 0.0, 1.0), normal(random, 0.0, 1.0));
        for axis in 0..2 {
            let value = middle[axis] + a[axis] * u + b[axis] * v;
            points.push(value.clamp(0.1, AREA[axis] - 0.1));
        }
    }
}

/// Example points as x and y, one after the other.
#[wasm_bindgen(js_name = clusterExample)]
pub fn cluster_example(name: &str) -> Result<Vec<f64>, String> {
    let mut random = Pcg32::new(11);
    let mut points = Vec::new();
    let mut add = |random: &mut Pcg32, count: u32, middle: [f64; 2], axes: [[f64; 2]; 2]| {
        add_bell(&mut points, random, count, middle, axes);
    };
    let upright = |x: f64, y: f64| [[x, 0.0], [0.0, y]];
    match name {
        "groups" => {
            for middle in [[3.0, 5.6], [8.6, 5.9], [6.4, 2.2]] {
                add(&mut random, 60, middle, upright(0.85, 0.75));
            }
        }
        "uneven" => {
            add(&mut random, 150, [4.0, 4.0], upright(1.45, 1.35));
            add(&mut random, 25, [9.3, 5.7], upright(0.28, 0.28));
            add(&mut random, 25, [9.3, 2.3], upright(0.28, 0.28));
        }
        "moons" => {
            for i in 0..180 {
                let angle = PI * random.unit();
                let place = match i % 2 {
                    0 => [4.5 + 2.9 * angle.cos(), 3.4 + 2.9 * angle.sin()],
                    _ => [7.4 - 2.9 * angle.cos(), 4.6 - 2.9 * angle.sin()],
                };
                add(&mut random, 1, place, upright(0.17, 0.17));
            }
        }
        "none" => {
            for _ in 0..200 {
                let place = [0.4 + 11.2 * random.unit(), 0.4 + 7.2 * random.unit()];
                add(&mut random, 1, place, upright(0.0, 0.0));
            }
        }
        "many" => {
            for i in 0..12 {
                let shift = [0.7 * random.unit() - 0.35, 0.6 * random.unit() - 0.3];
                let (x, y) = (1.6 + 2.9 * f64::from(i % 4), 1.4 + 2.6 * f64::from(i / 4));
                let place = [x + shift[0], y + shift[1]];
                add(&mut random, 40, place, upright(0.27, 0.27));
            }
        }
        "tilted" => {
            for middle in [[5.1, 4.7], [7.0, 3.0]] {
                add(&mut random, 100, middle, [[1.9, 1.0], [-0.25, 0.45]]);
            }
        }
        "nested" => {
            add(&mut random, 110, [6.0, 4.0], upright(2.1, 1.75));
            add(&mut random, 70, [6.0, 4.0], upright(0.42, 0.38));
        }
        "crossed" => {
            add(&mut random, 90, [4.6, 4.2], [[1.6, 1.2], [-0.3, 0.38]]);
            add(&mut random, 80, [8.2, 4.0], [[0.7, 1.4], [0.32, -0.18]]);
            add(&mut random, 50, [6.5, 6.2], upright(0.45, 0.42));
        }
        _ => return Err(format!("no example {name}")),
    }
    Ok(points)
}

/// Centers to start with: random points, or the choice of k-means++.
#[wasm_bindgen(js_name = kmeansStart)]
pub fn kmeans_start(
    points: &[f64],
    dimensions: u32,
    k: u32,
    seed: u32,
    careful: bool,
) -> Result<Vec<f64>, String> {
    let (dimensions, k) = (dimensions as usize, k as usize);
    let mut random = Pcg32::new(seed.into());
    let centers = if careful {
        kmeans::plus_plus(points, dimensions, k, &mut random)
    } else {
        kmeans::random_points(points, dimensions, k, &mut random)
    };
    centers.map_err(text)
}

/// The spread at the end of one run, without the steps in between.
#[wasm_bindgen(js_name = kmeansSpread)]
pub fn kmeans_spread(points: &[f64], k: u32, seed: u32, careful: bool) -> Result<f64, String> {
    let start = kmeans_start(points, 2, k, seed, careful)?;
    let found = kmeans::lloyd(points, 2, start, MAX_ROUNDS).map_err(text)?;
    Ok(found.spread)
}

/// The chance of each point to be the next center of k-means++, if these centers are chosen.
#[wasm_bindgen(js_name = kmeansChances)]
pub fn kmeans_chances(points: &[f64], centers: Vec<f64>) -> Result<Vec<f64>, String> {
    let mut run = Rounds::new(points, 2, centers).map_err(text)?;
    run.assign();
    let total = run.spread();
    let (points, _) = points.as_chunks::<2>();
    let chance = |(point, &label): (&[f64; 2], &u32)| {
        let center = &run.centers()[2 * label as usize..];
        ((point[0] - center[0]).powi(2) + (point[1] - center[1]).powi(2)) / total
    };
    Ok(points.iter().zip(run.labels()).map(chance).collect())
}

/// The areas around the centers: number of corners, then x and y of each, for every center.
#[wasm_bindgen(js_name = kmeansCells)]
pub fn kmeans_cells(centers: &[f64]) -> Vec<f64> {
    let mut out = Vec::new();
    for group in 0..centers.len() / 2 {
        let cell = kmeans::cell_2d(centers, group, [0.0; 2], AREA);
        out.push(cell.len() as f64);
        out.extend(cell.into_iter().flatten());
    }
    out
}

/// One round of k-means, as it was before and after its two steps.
struct Round {
    centers: Vec<f64>,
    labels: Vec<u32>,
    /// Whether the bounds proved before the round that the point stays.
    settled: Vec<u8>,
    bounds: Vec<f64>,
    spread: f64,
    distances: u64,
}

/// A whole run of k-means in 2D, to look at one step at a time.
#[wasm_bindgen(js_name = KmeansTrace)]
pub struct Trace {
    rounds: Vec<Round>,
    end: Vec<f64>,
}

#[wasm_bindgen(js_class = KmeansTrace)]
impl Trace {
    /// Runs k-means from given centers.
    #[wasm_bindgen(constructor)]
    pub fn new(points: &[f64], centers: Vec<f64>) -> Result<Self, String> {
        let mut run = Rounds::new(points, 2, centers).map_err(text)?;
        let mut rounds = Vec::new();
        loop {
            let points = 0..run.labels().len();
            let settled = points.clone().map(|i| run.is_settled(i).into());
            let bounds = points.map(|i| <[f64; 2]>::from(run.bounds(i)));
            let mut round = Round {
                centers: run.centers().to_vec(),
                settled: settled.collect(),
                bounds: bounds.flatten().collect(),
                labels: Vec::new(),
                spread: 0.0,
                distances: 0,
            };
            run.assign();
            round.labels = run.labels().to_vec();
            round.spread = run.spread();
            round.distances = run.distances();
            rounds.push(round);
            if !run.move_centers() || rounds.len() == MAX_ROUNDS {
                let end = run.centers().to_vec();
                return Ok(Self { rounds, end });
            }
        }
    }

    /// The number of rounds. In the last one, no center moves.
    #[wasm_bindgen(getter)]
    pub fn rounds(&self) -> usize {
        self.rounds.len()
    }

    fn round(&self, number: usize) -> Result<&Round, String> {
        let round = self.rounds.get(number);
        round.ok_or_else(|| format!("there is no round {number}"))
    }

    /// The centers before a round. With the number of rounds, the centers at the end.
    pub fn centers(&self, round: usize) -> Vec<f64> {
        let known = self.rounds.get(round);
        known.map_or_else(|| self.end.clone(), |r| r.centers.clone())
    }

    /// The group of each point after the first step of a round.
    pub fn labels(&self, round: usize) -> Result<Vec<u32>, String> {
        Ok(self.round(round)?.labels.clone())
    }

    /// 1 for each point that the round skips, because the bounds prove that it stays.
    pub fn settled(&self, round: usize) -> Result<Vec<u8>, String> {
        Ok(self.round(round)?.settled.clone())
    }

    /// The upper and the lower bound of each point before a round.
    pub fn bounds(&self, round: usize) -> Result<Vec<f64>, String> {
        Ok(self.round(round)?.bounds.clone())
    }

    /// The sum of the squared distances after the first step of a round.
    pub fn spread(&self, round: usize) -> Result<f64, String> {
        Ok(self.round(round)?.spread)
    }

    /// How many distances all rounds up to this one computed.
    pub fn distances(&self, round: usize) -> Result<f64, String> {
        Ok(self.round(round)?.distances as f64)
    }
}

/// The colors of a picture as points in 3D: red, green and blue from 0 to 255.
#[wasm_bindgen(js_name = KmeansPicture)]
pub struct Picture {
    pixels: Vec<u8>,
    points: Vec<f64>,
    found: Option<kmeans::Clusters>,
}

#[wasm_bindgen(js_class = KmeansPicture)]
impl Picture {
    /// Draws a lighthouse at sunset.
    #[wasm_bindgen(constructor)]
    pub fn new(width: u32, height: u32) -> Result<Self, String> {
        if !(8..=640).contains(&width) || !(8..=640).contains(&height) {
            return Err(format!("no picture with {width} × {height} pixels"));
        }
        let pixels = lighthouse(width as usize, height as usize);
        Ok(Self {
            points: pixels.iter().map(|&v| v.into()).collect(),
            pixels,
            found: None,
        })
    }

    /// Finds the best k colors, with or without the bounds of Hamerly.
    pub fn reduce(&mut self, k: u32, bounds: bool) -> Result<(), String> {
        let mut random = Pcg32::new(5);
        let found = if bounds {
            kmeans::kmeans(&self.points, 3, k as usize, &mut random)
        } else {
            kmeans::plus_plus(&self.points, 3, k as usize, &mut random)
                .and_then(|start| kmeans::lloyd(&self.points, 3, start, MAX_ROUNDS))
        };
        self.found = Some(found.map_err(text)?);
        Ok(())
    }

    fn found(&self) -> Result<&kmeans::Clusters, String> {
        let found = self.found.as_ref();
        found.ok_or_else(|| "call reduce first".to_owned())
    }

    /// The pixels as red, green and blue.
    pub fn pixels(&self) -> Vec<u8> {
        self.pixels.clone()
    }

    /// How many different colors the picture has.
    #[wasm_bindgen(js_name = countColors)]
    pub fn count_colors(&self) -> usize {
        let mut colors = self.pixels.as_chunks::<3>().0.to_vec();
        colors.sort_unstable();
        colors.dedup();
        colors.len()
    }

    /// The chosen colors.
    pub fn centers(&self) -> Result<Vec<f64>, String> {
        Ok(self.found()?.centers.clone())
    }

    /// The number of the color of each pixel.
    pub fn labels(&self) -> Result<Vec<u32>, String> {
        Ok(self.found()?.labels.clone())
    }

    /// The picture in the chosen colors.
    pub fn reduced(&self) -> Result<Vec<u8>, String> {
        let found = self.found()?;
        let color = |&label: &u32| &found.centers[3 * label as usize..][..3];
        let values = found.labels.iter().flat_map(color);
        Ok(values.map(|v| v.round() as u8).collect())
    }

    /// The typical distance between a pixel and its new color.
    pub fn error(&self) -> Result<f64, String> {
        let found = self.found()?;
        Ok((found.spread / found.labels.len() as f64).sqrt())
    }

    /// How many distances k-means computed.
    pub fn distances(&self) -> Result<f64, String> {
        Ok(self.found()?.distances as f64)
    }

    /// The number of rounds.
    pub fn rounds(&self) -> Result<usize, String> {
        Ok(self.found()?.rounds)
    }
}

/// Example points for a mixture in 1D or 3D, drawn from known bells. The coordinates of a point
/// stand next to each other.
#[wasm_bindgen(js_name = mixtureExample)]
pub fn mixture_example(name: &str) -> Result<Vec<f64>, String> {
    let (dimensions, count, weights, means, covariances) = match name {
        "line" => (
            1,
            180,
            vec![0.25, 0.45, 0.3],
            vec![2.4, 5.6, 9.2],
            vec![0.3, 1.0, 0.25],
        ),
        "space" => (
            3,
            1200,
            vec![0.4, 0.35, 0.25],
            vec![-0.7, -0.3, 0.1, 0.8, 0.2, -0.3, 0.0, 0.7, 0.5],
            // A flat plate, a long cigar and a ball.
            vec![
                0.2, 0.0, 0.05, 0.0, 0.01, 0.0, 0.05, 0.0, 0.15, //
                0.02, 0.03, 0.0, 0.03, 0.17, 0.05, 0.0, 0.05, 0.04, //
                0.025, 0.0, 0.0, 0.0, 0.025, 0.0, 0.0, 0.0, 0.025,
            ],
        ),
        _ => return Err(format!("no example {name}")),
    };
    let bells = Mixture::new(dimensions, weights, means, covariances).map_err(text)?;
    let mut random = Pcg32::new(12);
    Ok((0..count).flat_map(|_| bells.sample(&mut random)).collect())
}

/// Some bell curves.
#[wasm_bindgen(js_name = MixtureBells)]
pub struct Bells(Mixture);

#[wasm_bindgen(js_class = MixtureBells)]
impl Bells {
    /// Takes k weights that add up to 1, k means and k covariances, row by row.
    #[wasm_bindgen(constructor)]
    pub fn new(
        dimensions: u32,
        weights: Vec<f64>,
        means: Vec<f64>,
        covariances: Vec<f64>,
    ) -> Result<Self, String> {
        let bells = Mixture::new(dimensions as usize, weights, means, covariances);
        Ok(Self(bells.map_err(text)?))
    }

    /// The part of the points that each bell has.
    pub fn weights(&self) -> Vec<f64> {
        self.0.weights().to_vec()
    }

    /// The middle of each bell.
    pub fn means(&self) -> Vec<f64> {
        self.0.means().to_vec()
    }

    /// The matrices that turn a circle or a ball with the radius 1 into the shape of each bell.
    pub fn factors(&self) -> Vec<f64> {
        self.0.factors().to_vec()
    }

    /// The share of each bell in each point.
    pub fn shares(&self, points: &[f64]) -> Result<Vec<f64>, String> {
        self.each(points, |bells, point, shares| {
            bells.share(point, shares);
        })
    }

    /// Weight times density of each bell at each point.
    pub fn parts(&self, points: &[f64]) -> Result<Vec<f64>, String> {
        self.each(points, |bells, point, parts| {
            bells.log_parts(point, parts);
            for part in parts {
                *part = part.exp();
            }
        })
    }

    /// How the shares of one point come about. For each bell: its weight, its density, the product
    /// of both, and the share.
    pub fn table(&self, point: &[f64]) -> Result<Vec<f64>, String> {
        let products = self.parts(point)?;
        if products.len() != self.0.weights().len() {
            return Err("the table is for one point".to_owned());
        }
        let shares = self.shares(point)?;
        let mut out = Vec::new();
        for ((&weight, product), share) in self.0.weights().iter().zip(products).zip(shares) {
            let density = if weight > 0.0 { product / weight } else { 0.0 };
            out.extend([weight, density, product, share]);
        }
        Ok(out)
    }

    /// Runs a function for each point, which writes one number per bell.
    fn each(
        &self,
        points: &[f64],
        write: fn(&Mixture, &[f64], &mut [f64]),
    ) -> Result<Vec<f64>, String> {
        let (d, k) = (self.0.dimensions(), self.0.weights().len());
        if !points.len().is_multiple_of(d) {
            return Err(format!("a point needs {d} coordinates"));
        }
        let mut out = vec![0.0; points.len() / d * k];
        for (point, out) in points.chunks_exact(d).zip(out.chunks_exact_mut(k)) {
            write(&self.0, point, out);
        }
        Ok(out)
    }
}

/// A whole run of EM, to look at one step at a time.
#[wasm_bindgen(js_name = MixtureTrace)]
pub struct MixtureTrace {
    /// The bells before each round, and the log-likelihood that its E step finds.
    rounds: Vec<(Mixture, f64)>,
}

#[wasm_bindgen(js_class = MixtureTrace)]
impl MixtureTrace {
    /// Starts with equal round bells at the centers. It stops when a point wins less than 0.00001
    /// on average, or after 100 rounds.
    #[wasm_bindgen(constructor)]
    pub fn new(points: &[f64], dimensions: u32, centers: Vec<f64>) -> Result<Self, String> {
        let dimensions = dimensions as usize;
        let mut run = Em::from_centers(points, dimensions, centers).map_err(text)?;
        let least = 1e-5 * (points.len() / dimensions) as f64;
        let mut rounds: Vec<(Mixture, f64)> = Vec::new();
        loop {
            let bells = run.mixture().clone();
            let now = run.e_step();
            let ready = rounds.last().is_some_and(|(_, last)| now - last < least);
            rounds.push((bells, now));
            if ready || rounds.len() == 100 {
                return Ok(Self { rounds });
            }
            run.m_step();
        }
    }

    /// The number of rounds.
    #[wasm_bindgen(getter)]
    pub fn rounds(&self) -> usize {
        self.rounds.len()
    }

    fn round(&self, number: usize) -> Result<&(Mixture, f64), String> {
        let round = self.rounds.get(number);
        round.ok_or_else(|| format!("there is no round {number}"))
    }

    /// The bells before the E step of a round.
    pub fn bells(&self, round: usize) -> Result<Bells, String> {
        Ok(Bells(self.round(round)?.0.clone()))
    }

    /// The log-likelihood of these bells.
    #[wasm_bindgen(js_name = logLikelihood)]
    pub fn log_likelihood(&self, round: usize) -> Result<f64, String> {
        Ok(self.round(round)?.1)
    }
}
