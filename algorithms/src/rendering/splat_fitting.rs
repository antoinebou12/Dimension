//! Turns a picture into soft blobs, by learning.
//!
//! It starts with blobs at random places. Then it repeats three steps: draw the blobs, compare with
//! the target, and change every number of every blob a little, so that the difference gets smaller.
//! The direction comes from the gradient. One step costs about as much as drawing the picture three
//! times.
//!
//! Kerbl and others (*3D Gaussian Splatting for Real-Time Radiance Field Rendering*, 2023) learn a
//! scene in 3D this way, from many photos. Here, it is one picture in 2D, as in Zhang and others,
//! *GaussianImage*, 2024. The error is the average square of all differences. The paper of 2023
//! uses the plain difference, together with a measure for similar structures.

use super::gaussian_splatting::Footprint;
use crate::language::adam::AdamW;
use crate::more_statistic::Pcg32;
use crate::more_statistic::distributions::normal;
use std::f32::consts::PI;

/// One soft blob in a picture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Patch {
    /// The middle in pixels, from the upper left corner.
    pub center: [f32; 2],
    /// The standard deviations along both axes, in pixels.
    pub size: [f32; 2],
    /// The angle from the right to the first axis, in radians. A positive angle turns down.
    pub angle: f32,
    /// Red, green and blue from 0 to 1. While learning, they can leave this range a little.
    pub color: [f32; 3],
    /// How much of the light from behind the middle stops, more than 0 and less than 1.
    pub opacity: f32,
}

/// How many numbers describe a patch.
pub const NUMBERS: usize = 9;

/// All steps of Adam are about equally long. So each number is stored in units of its own step:
/// x, y, the logarithms of both sizes, the angle, red, green, blue, and the opacity before the
/// S-shaped curve.
const STEP: [f32; NUMBERS] = [0.4, 0.4, 0.03, 0.03, 0.04, 0.02, 0.02, 0.02, 0.06];

/// A patch ends where it has e⁻⁶ of its strength, which is 0.25%.
const REACH: f32 = 12.0;

/// The smallest size in pixels. A much smaller patch falls between two pixels, and then it cannot
/// learn any more.
const SMALLEST: f32 = 0.4;

impl Patch {
    /// The numbers that learning changes. Every value of them is allowed: a size is e to the power
    /// of its number, and an opacity goes through a curve that stays between 0 and 1.
    fn to_numbers(self) -> [f32; NUMBERS] {
        let ([x, y], [long, short], [r, g, b]) = (self.center, self.size, self.color);
        let strength = (self.opacity / (1.0 - self.opacity)).ln();
        let plain = [x, y, long.ln(), short.ln(), self.angle, r, g, b, strength];
        std::array::from_fn(|i| plain[i] / STEP[i])
    }

    fn from_numbers(numbers: &[f32; NUMBERS]) -> Self {
        let [x, y, long, short, angle, r, g, b, strength]: [f32; NUMBERS] =
            std::array::from_fn(|i| numbers[i] * STEP[i]);
        Self {
            center: [x, y],
            size: [long.exp(), short.exp()],
            angle,
            color: [r, g, b],
            opacity: 1.0 / (1.0 + (-strength).exp()),
        }
    }

    /// The entries xx, xy and yy of the covariance matrix.
    #[must_use]
    pub fn covariance(&self) -> [f32; 3] {
        let (sin, cos) = self.angle.sin_cos();
        let [a, b] = self.size.map(|size| size * size);
        [
            a * cos * cos + b * sin * sin,
            (a - b) * sin * cos,
            a * sin * sin + b * cos * cos,
        ]
    }
}

/// Blobs that learn to look like a picture.
///
/// # Examples
///
/// ```
/// use algorithms::images::picture::lighthouse;
/// use algorithms::rendering::splat_fitting::Fitter;
///
/// let mut fitter = Fitter::new(&lighthouse(48, 32), [48, 32], 60, 60, 1);
/// let before = fitter.step();
/// for _ in 0..150 {
///     fitter.step();
/// }
/// assert!(fitter.step() < 0.1 * before);
/// ```
#[derive(Debug, Clone)]
pub struct Fitter {
    size: [usize; 2],
    target: Vec<[f32; 3]>,
    /// The numbers of each patch. The first patch is in front.
    numbers: Vec<[f32; NUMBERS]>,
    /// How the error changes with each number.
    gradient: Vec<[f32; NUMBERS]>,
    optimizer: AdamW,
    /// Red, green, blue, and the light that gets through, as in the renderer.
    picture: Vec<[f32; 4]>,
    /// What the way back needs to know about each pixel of each patch: the strength of the patch
    /// there, and the light that arrived at it.
    notes: Vec<[f32; 2]>,
    /// For the way back: how the error changes with the color of each pixel, and the color that is
    /// behind the current patch.
    back: Vec<[[f32; 3]; 2]>,
    /// Sums of how strongly each patch wants to move, for `grow`.
    pulls: Vec<f32>,
    steps: usize,
    most: usize,
    random: Pcg32,
}

/// Every so many steps, new patches appear where they help most.
const GROW_EVERY: usize = 100;

impl Fitter {
    /// Spreads `start` patches over a picture, which has red, green and blue bytes for each pixel.
    /// While learning, their number can grow up to `most`.
    ///
    /// # Panics
    ///
    /// If the size of the picture does not fit to its pixels, or there is no pixel or no patch.
    #[must_use]
    pub fn new(target: &[u8], size: [usize; 2], start: usize, most: usize, seed: u64) -> Self {
        let [width, height] = size;
        assert!(
            start > 0 && width * height > 0,
            "nothing to learn, or nobody"
        );
        assert_eq!(target.len(), 3 * width * height, "three bytes per pixel");
        let mut random = Pcg32::new(seed);
        // The ellipses at two standard deviations then cover the picture about twice.
        let typical = (width as f32 * height as f32 / (2.0 * PI * start as f32)).sqrt();
        let patches: Vec<Patch> = (0..start)
            .map(|_| {
                let mut unit = || random.unit() as f32;
                Patch {
                    center: [width as f32 * unit(), height as f32 * unit()],
                    size: [0.6 + 0.8 * unit(), 0.6 + 0.8 * unit()]
                        .map(|v| (v * typical).max(SMALLEST)),
                    angle: PI * unit(),
                    color: [unit(), unit(), unit()],
                    opacity: 0.5,
                }
            })
            .collect();
        let mut fitter = Self::with_patches(target, size, &patches);
        fitter.most = most.max(start);
        fitter.random = random;
        fitter
    }

    /// Starts with given patches. Their number stays the same.
    ///
    /// # Panics
    ///
    /// If there are not three bytes for each pixel.
    #[must_use]
    pub fn with_patches(target: &[u8], size: [usize; 2], patches: &[Patch]) -> Self {
        assert_eq!(target.len(), 3 * size[0] * size[1], "three bytes per pixel");
        let color = |rgb: &[u8; 3]| rgb.map(|v| f32::from(v) / 255.0);
        let mut fitter = Self {
            size,
            target: target.as_chunks::<3>().0.iter().map(color).collect(),
            numbers: Vec::new(),
            gradient: Vec::new(),
            optimizer: AdamW::new(0),
            picture: vec![[0.0; 4]; size[0] * size[1]],
            notes: Vec::new(),
            back: Vec::new(),
            pulls: Vec::new(),
            steps: 0,
            most: patches.len(),
            random: Pcg32::new(0),
        };
        fitter.replace(patches);
        fitter
    }

    fn replace(&mut self, patches: &[Patch]) {
        self.numbers = patches.iter().map(|p| p.to_numbers()).collect();
        self.gradient = vec![[0.0; NUMBERS]; patches.len()];
        self.pulls = vec![0.0; patches.len()];
        self.optimizer = AdamW::new(NUMBERS * patches.len());
        self.optimizer.decay = 0.0;
    }

    /// One step of learning. Returns the average square of all differences before the step.
    pub fn step(&mut self) -> f32 {
        if self.steps > 0 && self.steps.is_multiple_of(GROW_EVERY) && self.pulls.len() < self.most {
            self.grow();
        }
        let error = self.draw();
        self.trace_back();
        // Long steps at first, short ones at the end.
        let rate = 0.1 + 0.9 * 0.5_f32.powf(self.steps as f32 / 300.0);
        let numbers = self.numbers.as_flattened_mut();
        self.optimizer
            .update(numbers, self.gradient.as_flattened(), rate);
        let largest = self.size[0].max(self.size[1]) as f32;
        for numbers in &mut self.numbers {
            for i in [2, 3] {
                numbers[i] = numbers[i].clamp(SMALLEST.ln() / STEP[i], largest.ln() / STEP[i]);
            }
        }
        self.steps += 1;
        error
    }

    /// Draws all patches from the front to the back, and returns the average square of all
    /// differences to the target.
    pub fn draw(&mut self) -> f32 {
        self.picture.fill([0.0, 0.0, 0.0, 1.0]);
        self.notes.clear();
        for numbers in &self.numbers {
            let patch = Patch::from_numbers(numbers);
            let [r, g, b] = patch.color;
            let Some(footprint) =
                Footprint::new(patch.center, patch.covariance(), REACH, self.size)
            else {
                continue;
            };
            for row in footprint.rows() {
                let (mut weight, mut factor) = (patch.opacity * row.weight, row.factor);
                for pixel in &mut self.picture[row.pixels] {
                    let light = pixel[3];
                    let part = light * weight;
                    pixel[0] += part * r;
                    pixel[1] += part * g;
                    pixel[2] += part * b;
                    pixel[3] = light - part;
                    self.notes.push([weight, light]);
                    weight *= factor;
                    factor *= footprint.change;
                }
            }
        }
        let differences = self.picture.iter().zip(&self.target);
        let sum: f32 = differences
            .map(|(p, t)| (0..3).map(|i| (p[i] - t[i]).powi(2)).sum::<f32>())
            .sum();
        sum / (3 * self.target.len()) as f32
    }

    /// Finds out how the error changes with each number, from the last picture.
    ///
    /// This is the chain rule, applied from the last patch to the first one. The color `c` and the
    /// strength `α` of a patch change a pixel by `light · α` and by `light · (c − behind)`. The
    /// notes have the light, and the color behind the patch grows on the way to the front.
    fn trace_back(&mut self) {
        let scale = 2.0 / (3 * self.target.len()) as f32;
        let pixels = self.picture.iter().zip(&self.target);
        self.back.clear();
        self.back
            .extend(pixels.map(|(p, t)| [[0, 1, 2].map(|i| scale * (p[i] - t[i])), [0.0; 3]]));
        let mut end = self.notes.len();
        let all = self.numbers.iter().zip(&mut self.gradient);
        for ((numbers, gradient), pull) in all.zip(&mut self.pulls).rev() {
            gradient.fill(0.0);
            let patch = Patch::from_numbers(numbers);
            let Some(footprint) =
                Footprint::new(patch.center, patch.covariance(), REACH, self.size)
            else {
                continue;
            };
            let start = end - footprint.rows().map(|row| row.pixels.len()).sum::<usize>();
            let mut notes = self.notes[start..end].iter();
            end = start;
            let (sin, cos) = patch.angle.sin_cos();
            let [long, short] = patch.size;
            // Sums over all pixels of the slope of α, times 1, u, v, u², v² and u·v. Here, u and v
            // are the distances along both axes, in standard deviations.
            let [mut one, mut su, mut sv, mut suu, mut svv, mut suv] = [0.0_f32; 6];
            let mut colors = [0.0_f32; 3];
            for row in footprint.rows() {
                let place = row.pixels.start;
                let dx = (place % self.size[0]) as f32 + 0.5 - patch.center[0];
                let dy = (place / self.size[0]) as f32 + 0.5 - patch.center[1];
                let (mut u, mut v) = ((cos * dx + sin * dy) / long, (cos * dy - sin * dx) / short);
                let pixels = self.back[row.pixels].iter_mut();
                for ([slope, behind], [weight, light]) in pixels.zip(&mut notes) {
                    let mut change = 0.0;
                    for i in 0..3 {
                        change += slope[i] * (patch.color[i] - behind[i]);
                        colors[i] += slope[i] * light * weight;
                        behind[i] += weight * (patch.color[i] - behind[i]);
                    }
                    let change = change * light * weight;
                    one += change;
                    su += change * u;
                    sv += change * v;
                    suu += change * u * u;
                    svv += change * v * v;
                    suv += change * u * v;
                    u += cos / long;
                    v -= sin / short;
                }
            }
            let [r, g, b] = colors;
            let plain = [
                su * cos / long - sv * sin / short,
                su * sin / long + sv * cos / short,
                suu,
                svv,
                suv * (long / short - short / long),
                r,
                g,
                b,
                one * (1.0 - patch.opacity),
            ];
            *pull += plain[0].hypot(plain[1]);
            for i in 0..NUMBERS {
                gradient[i] = plain[i] * STEP[i];
            }
        }
    }

    /// Removes patches that are almost invisible, and doubles the ones that pull the most.
    ///
    /// A strong pull in changing directions shows that one patch does the work of several. A large
    /// one becomes two smaller ones, and a small one gets a copy next to it, as in the paper.
    fn grow(&mut self) {
        let patches = self.patches();
        let more = (patches.len() / 2 + 1).min(self.most - patches.len());
        let mut pulls = self.pulls.clone();
        pulls.sort_by(|a, b| b.total_cmp(a));
        // Without a value at this place, every patch is doubled.
        let enough = pulls.get(more).copied().unwrap_or(-1.0);
        let large = 0.02 * self.size[0].max(self.size[1]) as f32;
        let mut next = Vec::with_capacity(patches.len() + more);
        for (mut patch, pull) in patches.into_iter().zip(&self.pulls) {
            if patch.opacity < 0.02 {
                continue;
            }
            if *pull <= enough {
                next.push(patch);
                continue;
            }
            // The new one gets a random place inside of the old one.
            let (sin, cos) = patch.angle.sin_cos();
            let [u, v] = patch
                .size
                .map(|size| size * normal(&mut self.random, 0.0, 1.0) as f32);
            if patch.size[0].max(patch.size[1]) > large {
                patch.size = patch.size.map(|size| size / 1.6);
            }
            next.push(patch);
            patch.center[0] += u * cos - v * sin;
            patch.center[1] += u * sin + v * cos;
            next.push(patch);
        }
        if !next.is_empty() {
            self.replace(&next);
        }
    }

    /// All patches as they are now, from the front to the back.
    #[must_use]
    pub fn patches(&self) -> Vec<Patch> {
        self.numbers.iter().map(Patch::from_numbers).collect()
    }

    /// How the error changes with each number of each patch: x, y, the logarithms of both sizes,
    /// the angle, the three colors, and the opacity before the S-shaped curve.
    pub fn gradient(&mut self) -> Vec<[f32; NUMBERS]> {
        self.draw();
        self.trace_back();
        let all = self.gradient.iter();
        all.map(|g| std::array::from_fn(|i| g[i] / STEP[i]))
            .collect()
    }

    /// The number of steps so far.
    #[must_use]
    pub fn steps(&self) -> usize {
        self.steps
    }

    /// The last picture. Each pixel has red, green, blue, and the light that still gets through.
    #[must_use]
    pub fn picture(&self) -> &[[f32; 4]] {
        &self.picture
    }
}
