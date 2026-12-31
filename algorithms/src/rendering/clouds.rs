//! Clouds from noise, and how light gets through them.
//!
//! A cloud has no surface. It is a place with more or less water in the air, so it is stored as a
//! function that tells the density at each point. Here, it comes from a small cube of noise that
//! repeats without a seam. Perlin noise alone looks like fog, and Worley noise alone looks like
//! cells. Together, they give the round heads of a cloud.
//!
//! To draw a cloud, walk along the ray of a pixel in steps. Each step takes away some of the light
//! from behind it, and sends some light of the sun to the eye.
//!
//! A. Schneider and N. Vos, *The Real-time Volumetric Cloudscapes of Horizon: Zero Dawn*, 2015;
//! S. Hillaire, *Physically Based Sky, Atmosphere and Cloud Rendering in Frostbite*, 2016.

use crate::statistic::Pcg32;

/// The cube repeats after this many heights of the cloud layer.
pub const TILE: f64 = 4.0;

/// A cube of noise that repeats in all directions.
///
/// Each place has four numbers from 0 to 1: the round heads of the clouds, and then three finer and
/// finer patterns of cells for the edges.
#[derive(Debug, Clone, PartialEq)]
pub struct Cube {
    side: usize,
    values: Vec<[u8; 4]>,
}

/// One random point, or one random slope, in each cell of a grid that repeats.
struct Grid {
    cells: usize,
    points: Vec<[f32; 3]>,
}

impl Grid {
    fn new(cells: usize, random: &mut Pcg32) -> Self {
        let points = (0..cells.pow(3)).map(|_| [0; 3].map(|_| random.unit_f32()));
        Self {
            cells,
            points: points.collect(),
        }
    }

    fn at(&self, cell: [usize; 3]) -> [f32; 3] {
        let [x, y, z] = cell.map(|v| v % self.cells);
        self.points[x + self.cells * (y + self.cells * z)]
    }

    /// 1 at a random point, and less with the distance to the closest one, for `side`³ places.
    fn worley(&self, side: usize) -> Vec<f32> {
        let scale = self.cells as f32 / side as f32;
        let mut out = Vec::with_capacity(side.pow(3));
        let mut near = [[0.0_f32; 2]; 27];
        for row in 0..side * side {
            let [y, z] = [row % side, row / side].map(|v| (v as f32 + 0.5) * scale);
            let mut last = usize::MAX;
            for i in 0..side {
                let x = (i as f32 + 0.5) * scale;
                let cell = [x, y, z].map(|v| v as usize);
                if cell[0] != last {
                    last = cell[0];
                    // The points in this cell and in the 26 around it. Along the row, only the
                    // distance in x changes.
                    for (i, near) in near.iter_mut().enumerate() {
                        let step = [i % 3, i / 3 % 3, i / 9];
                        // One cell back is the same as all cells but one ahead.
                        let point = self.at([0, 1, 2].map(|k| cell[k] + self.cells + step[k] - 1));
                        let at = [0, 1, 2].map(|k| (cell[k] + step[k]) as f32 - 1.0 + point[k]);
                        *near = [at[0], (at[1] - y).powi(2) + (at[2] - z).powi(2)];
                    }
                }
                let mut nearest = 1.0;
                for [at, rest] in near {
                    let far = (at - x) * (at - x) + rest;
                    nearest = if far < nearest { far } else { nearest };
                }
                out.push(1.0 - nearest.sqrt());
            }
        }
        out
    }

    /// Random slopes at the corners, with a smooth way between them. About −1 to 1.
    fn perlin(&self, place: [f32; 3]) -> f32 {
        let place = place.map(|v| v * self.cells as f32);
        let cell = place.map(|v| v as usize);
        let inside = [0, 1, 2].map(|k| place[k] - cell[k] as f32);
        let share = inside.map(|t| t * t * t * (t * (t * 6.0 - 15.0) + 10.0));
        let mut sum = 0.0;
        for corner in 0..8 {
            let step = [corner & 1, corner >> 1 & 1, corner >> 2];
            let slope = self.at([0, 1, 2].map(|k| cell[k] + step[k]));
            let mut part = 0.0;
            let mut weight = 1.0;
            for k in 0..3 {
                part += (2.0 * slope[k] - 1.0) * (inside[k] - step[k] as f32);
                weight *= if step[k] == 1 {
                    share[k]
                } else {
                    1.0 - share[k]
                };
            }
            sum += weight * part;
        }
        1.6 * sum
    }
}

/// Moves `value` from the range that starts at `low` and ends at 1 to the range from 0 to 1.
fn from(value: f64, low: f64) -> f64 {
    ((value - low) / (1.0 - low).max(1e-6)).clamp(0.0, 1.0)
}

/// Goes smoothly from 0 at `start` to 1 at `end`. The start can be the larger one.
fn smooth(start: f64, end: f64, value: f64) -> f64 {
    let t = ((value - start) / (end - start)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Cube {
    /// Computes the noise for `side`³ places.
    ///
    /// # Panics
    ///
    /// If there are less than 2 places along each side.
    #[must_use]
    pub fn new(side: usize, seed: u64) -> Self {
        assert!(side >= 2, "{side} places");
        let mut random = Pcg32::new(seed);
        let waves = [4, 8].map(|cells| Grid::new(cells, &mut random));
        let cells = [4, 8, 16].map(|cells| Grid::new(cells, &mut random).worley(side));
        let one = |index: usize| {
            let place = [index % side, index / side % side, index / side / side]
                .map(|v| (v as f32 + 0.5) / side as f32);
            let [a, b, c] = [0, 1, 2].map(|k| cells[k][index]);
            let heads = 0.625 * a + 0.25 * b + 0.125 * c;
            let perlin = 0.68 * waves[0].perlin(place) + 0.32 * waves[1].perlin(place);
            let perlin = (0.5 + 0.5 * perlin).clamp(0.0, 1.0);
            // Where the cells are low, the smooth noise has to be larger to count.
            let both = heads + perlin * (1.0 - heads);
            [both, heads, 0.7 * b + 0.3 * c, c]
        };
        let mut values: Vec<[f32; 4]> = (0..side.pow(3)).map(one).collect();
        // Stretch the heads from 0 to 1, so that the cover of the sky is easy to choose.
        let mut sorted: Vec<f32> = values.iter().map(|value| value[0]).collect();
        let mut part = |share: usize| {
            let index = (sorted.len() - 1) * share / 100;
            *sorted.select_nth_unstable_by(index, f32::total_cmp).1
        };
        let (low, high) = (part(2), part(98));
        for value in &mut values {
            value[0] = (value[0] - low) / (high - low).max(1e-6);
        }
        let byte = |v: f32| (255.0 * v.clamp(0.0, 1.0) + 0.5) as u8;
        Self {
            side,
            values: values.into_iter().map(|value| value.map(byte)).collect(),
        }
    }

    /// The four numbers of all places, x first, for a texture of a graphics card.
    #[must_use]
    pub fn bytes(&self) -> Vec<u8> {
        self.values.as_flattened().to_vec()
    }

    /// The four numbers at any place, mixed from the eight closest ones, as a graphics card does it.
    /// The cube fills the space from 0 to 1 and repeats after that.
    #[must_use]
    pub fn at(&self, place: [f64; 3]) -> [f64; 4] {
        let side = self.side as i64;
        let place = place.map(|v| (v - v.floor()) * side as f64 - 0.5);
        let mut sum = [0.0; 4];
        for corner in 0..8 {
            let mut weight = 1.0;
            let cell = [0, 1, 2].map(|k| {
                let upper = corner >> k & 1;
                let share = place[k] - place[k].floor();
                weight *= if upper == 1 { share } else { 1.0 - share };
                (place[k].floor() as i64 + upper).rem_euclid(side) as usize
            });
            let value = self.values[cell[0] + self.side * (cell[1] + self.side * cell[2])];
            for (sum, value) in sum.iter_mut().zip(value) {
                *sum += weight * f64::from(value) / 255.0;
            }
        }
        sum
    }
}

/// What kind of clouds there are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Weather {
    /// How much of the sky has clouds, from 0 to 1.
    pub cover: f64,
    /// How much the fine noise takes away at the edges, from 0 to 1.
    pub detail: f64,
}

impl Weather {
    /// The density from 0 to 1. The layer of clouds goes from the height 0 to 1.
    #[must_use]
    pub fn density(&self, cube: &Cube, place: [f64; 3]) -> f64 {
        let height = place[1];
        // Clouds are flat below, where the air gets cold enough for drops, and round above.
        let profile = smooth(0.0, 0.1, height) * smooth(1.0, 0.35, height);
        if profile <= 0.0 {
            return 0.0;
        }
        let [heads, ..] = cube.at(place.map(|v| v / TILE));
        let body = from(heads * profile, 1.0 - self.cover);
        if body <= 0.0 {
            return 0.0;
        }
        let [_, _, middle, fine] = cube.at(place.map(|v| v * 4.0 / TILE));
        from(body, self.detail * (1.0 - 0.6 * middle - 0.4 * fine))
    }
}

/// One step on the way of a ray.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Step {
    /// The middle of the step.
    pub place: [f64; 3],
    /// How much of the light is lost per unit of length.
    pub density: f64,
    /// The part of the sunlight that gets here through the cloud.
    pub sun: f64,
    /// The part of the light from this step that gets to the eye, before the step itself.
    pub left: f64,
    /// The light that this step adds to the pixel.
    pub gives: f64,
}

/// The ray of one pixel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ray {
    /// Where the walk starts.
    pub from: [f64; 3],
    /// The direction, with a length of 1.
    pub way: [f64; 3],
    /// How far the walk goes.
    pub length: f64,
}

/// Walks along a ray in equal steps. At each one, it walks a shorter way towards the sun with
/// `sun_steps` steps of `sun_step`, to see how much light arrives.
///
/// `density` says how much light gets lost per unit of length. Within a step, it counts as the same
/// everywhere. For that case, the light of a step has an exact formula, so the result does not get
/// brighter or darker with the number of steps.
pub fn march(
    density: impl Fn([f64; 3]) -> f64,
    ray: &Ray,
    steps: usize,
    sun: [f64; 3],
    sun_steps: usize,
    sun_step: f64,
) -> Vec<Step> {
    let size = ray.length / steps.max(1) as f64;
    let mut left = 1.0;
    let ahead = |from: [f64; 3], way: [f64; 3], far: f64| [0, 1, 2].map(|k| from[k] + far * way[k]);
    (0..steps)
        .map(|i| {
            let place = ahead(ray.from, ray.way, (i as f64 + 0.5) * size);
            let here = density(place);
            let between: f64 = (0..sun_steps)
                .map(|k| density(ahead(place, sun, (k as f64 + 0.5) * sun_step)))
                .sum();
            let sun = (-between * sun_step).exp();
            let through = (-here * size).exp();
            let step = Step {
                place,
                density: here,
                sun,
                left,
                gives: left * (1.0 - through) * sun,
            };
            left *= through;
            step
        })
        .collect()
}

/// How much light goes into a direction when it meets a drop, by the formula of Henyey and
/// Greenstein. `cosine` is 1 if the light goes straight on. With `forward` = 0, all directions get
/// the same, and close to 1, almost all of the light goes on.
///
/// The average over all directions is 1.
#[must_use]
pub fn phase(cosine: f64, forward: f64) -> f64 {
    let g = forward;
    (1.0 - g * g) / (1.0 + g * g - 2.0 * g * cosine).powf(1.5)
}
