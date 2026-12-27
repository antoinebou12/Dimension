//! The colors of noise: white, pink, brown, blue and violet.
//!
//! White light has all colors in it, and white noise has all tones, each one equally strong. The
//! other colors are named after light with more of the slow or more of the fast waves. From one
//! octave to the next, which is twice the frequency, the power per hertz changes by a fixed amount:
//!
//! | Color | Power per hertz | Per octave |
//! |---|---|---|
//! | Brown | 1 / f² | −6 dB |
//! | Pink | 1 / f | −3 dB |
//! | White | the same everywhere | 0 dB |
//! | Blue | f | +3 dB |
//! | Violet | f² | +6 dB |
//!
//! The dice for pink noise are an idea of R. F. Voss, which M. Gardner described in *Scientific
//! American* in April 1978. J. McCartney found the order in which only one die rolls at a time. The
//! spectrum follows P. D. Welch, *The use of fast Fourier transform for the estimation of power
//! spectra*, 1967.

use crate::more_statistic::random::Pcg32;
use std::f64::consts::TAU;

/// How the power changes with the frequency.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Color {
    /// Deep rumble, like a waterfall far away.
    Brown,
    /// Steady rain.
    Pink,
    /// The hiss of an old radio.
    White,
    /// A higher hiss.
    Blue,
    /// Only the sharpest part of the hiss.
    Violet,
}

/// All colors, from the deepest to the highest sound.
pub const COLORS: [Color; 5] = [
    Color::Brown,
    Color::Pink,
    Color::White,
    Color::Blue,
    Color::Violet,
];

/// Dice that make pink noise, see [`Dice::roll`].
///
/// All of them together are the sound. The first one rolls at every second step, the next one at
/// every fourth step, and so on. So there are changes of every length, from very short to very long.
#[derive(Debug, Clone)]
pub struct Dice {
    values: Vec<f64>,
    sum: f64,
    step: u64,
    random: Pcg32,
}

impl Dice {
    /// All dice, already rolled once. Each of them covers one more octave.
    ///
    /// # Panics
    ///
    /// Panics if there are more than 60 dice.
    #[must_use]
    pub fn new(count: usize, seed: u64) -> Self {
        assert!(count <= 60);
        let mut random = Pcg32::new(seed);
        let values: Vec<f64> = (0..count).map(|_| die(&mut random)).collect();
        Self {
            sum: values.iter().sum(),
            values,
            step: 0,
            random,
        }
    }

    /// What the dice show, from −1 to 1 each.
    #[must_use]
    pub fn values(&self) -> &[f64] {
        &self.values
    }

    /// Goes one step on, and returns the die that rolled, if there was one.
    ///
    /// The number of zeros at the end of the step number says which one it is. It is 0 for every
    /// second number, 1 for every fourth and 2 for every eighth, so there is never more than one.
    pub fn roll(&mut self) -> Option<usize> {
        self.step += 1;
        let which = self.step.trailing_zeros() as usize;
        let value = self.values.get_mut(which)?;
        self.sum -= *value;
        *value = die(&mut self.random);
        self.sum += *value;
        Some(which)
    }

    /// The sum of all dice and of one more number that is new every time.
    pub fn next_sample(&mut self) -> f64 {
        self.roll();
        self.sum + die(&mut self.random)
    }
}

/// A random number from −1 to 1.
fn die(random: &mut Pcg32) -> f64 {
    2.0 * random.unit() - 1.0
}

/// `count` samples of noise with the mean 0 and the usual size 1 (the root of the mean square).
///
/// Brown noise adds up white noise, and violet noise takes the difference of neighbors. In the same
/// way, blue noise is the difference of neighbors in pink noise. Brown noise forgets slowly. Without
/// that, it would wander away without a limit.
///
/// # Examples
///
/// ```
/// use algorithms::sound::noise_colors::{Color, noise, slope};
///
/// let white = noise(Color::White, 1 << 16, 1);
/// assert!(slope(&white).abs() < 0.3);
/// // Half the power with every octave.
/// let pink = noise(Color::Pink, 1 << 16, 1);
/// assert!((slope(&pink) + 3.0).abs() < 0.4);
/// ```
#[must_use]
pub fn noise(color: Color, count: usize, seed: u64) -> Vec<f64> {
    let mut random = Pcg32::new(seed);
    let white = |random: &mut Pcg32| die(random);
    // 16 dice reach down to less than 1 Hz at 48 000 samples per second.
    let mut dice = Dice::new(16, seed);
    let mut last = 0.0;
    let mut samples: Vec<f64> = match color {
        Color::White => (0..count).map(|_| white(&mut random)).collect(),
        Color::Pink => (0..count).map(|_| dice.next_sample()).collect(),
        Color::Brown => {
            const KEEP: f64 = 0.999;
            let step = |_| {
                last = KEEP * last + white(&mut random);
                last
            };
            (0..count).map(step).collect()
        }
        Color::Violet => (0..count)
            .map(|_| difference(&mut last, white(&mut random)))
            .collect(),
        Color::Blue => (0..count)
            .map(|_| difference(&mut last, dice.next_sample()))
            .collect(),
    };
    level(&mut samples);
    samples
}

fn difference(last: &mut f64, now: f64) -> f64 {
    now - std::mem::replace(last, now)
}

/// Shifts and scales samples to the mean 0 and the usual size 1.
fn level(samples: &mut [f64]) {
    let count = samples.len().max(1) as f64;
    let mean = samples.iter().sum::<f64>() / count;
    samples.iter_mut().for_each(|x| *x -= mean);
    let size = (samples.iter().map(|x| x * x).sum::<f64>() / count).sqrt();
    if size > 0.0 {
        samples.iter_mut().for_each(|x| *x /= size);
    }
}

/// How the power of a sound is spread over the frequencies.
///
/// The sound is cut into pieces of `size` samples that overlap by half. Each piece fades in and out,
/// and the result is the mean of the power of all pieces. There are `size / 2 + 1` numbers, from the
/// frequency 0 to half of the sampling rate. They have the unit power per band, and their sum is
/// about the mean square of the sound.
///
/// # Panics
///
/// Panics if the size is not a power of two or larger than the sound.
#[must_use]
pub fn spectrum(samples: &[f64], size: usize) -> Vec<f64> {
    assert!(size.is_power_of_two() && size >= 2 && size <= samples.len());
    let fade: Vec<f64> = (0..size)
        .map(|i| 0.5 - 0.5 * (TAU * i as f64 / size as f64).cos())
        .collect();
    let mut power = vec![0.0; size / 2 + 1];
    let mut wave = vec![[0.0; 2]; size];
    let mut pieces = 0.0;
    for piece in samples.windows(size).step_by(size / 2) {
        for ((w, x), f) in wave.iter_mut().zip(piece).zip(&fade) {
            *w = [x * f, 0.0];
        }
        fourier(&mut wave);
        for (p, [re, im]) in power.iter_mut().zip(&wave) {
            *p += re * re + im * im;
        }
        pieces += 1.0;
    }
    // The fading takes away 5/8 of the power. All bands except for the first and the last one stand
    // for two waves, one that turns left and one that turns right.
    let scale = 2.0 / (0.375 * (size * size) as f64 * pieces);
    power.iter_mut().for_each(|p| *p *= scale);
    power[0] *= 0.5;
    power[size / 2] *= 0.5;
    power
}

/// The fast Fourier transform of complex numbers, in place. The length must be a power of two.
fn fourier(wave: &mut [[f64; 2]]) {
    let size = wave.len();
    // Sort by the bits of the index in reverse order, so that pairs of halves lie side by side.
    let shift = usize::BITS - size.trailing_zeros();
    for i in 0..size {
        let k = i.reverse_bits() >> shift;
        if i < k {
            wave.swap(i, k);
        }
    }
    // One full turn in `size` steps, of which only the first half is needed.
    let turns: Vec<[f64; 2]> = (0..size / 2)
        .map(|i| (TAU * i as f64 / size as f64).sin_cos())
        .map(|(sin, cos)| [cos, -sin])
        .collect();
    let mut half = 1;
    while half < size {
        for start in (0..size).step_by(2 * half) {
            let (first, second) = wave[start..start + 2 * half].split_at_mut(half);
            for (i, (a, b)) in first.iter_mut().zip(second).enumerate() {
                let [cos, sin] = turns[i * (size / (2 * half))];
                let turned = [cos * b[0] - sin * b[1], cos * b[1] + sin * b[0]];
                *b = [a[0] - turned[0], a[1] - turned[1]];
                *a = [a[0] + turned[0], a[1] + turned[1]];
            }
        }
        half *= 2;
    }
}

/// The mean power per hertz in each octave of a [`spectrum`], as pairs of the middle frequency and the
/// power in decibels. The frequency is a part of the sampling rate.
///
/// Eight points for each octave are far enough apart to smooth out the chance.
#[must_use]
pub fn bands(power: &[f64], from: f64, to: f64) -> Vec<[f64; 2]> {
    const PARTS: f64 = 8.0;
    let size = 2.0 * power.len().saturating_sub(1) as f64;
    let count = ((to / from).log2() * PARTS).round().max(1.0) as usize;
    (0..count)
        .filter_map(|i| {
            let edge = |i: usize| from * 2f64.powf(i as f64 / PARTS);
            let [low, high] =
                [i, i + 1].map(|i| ((edge(i) * size).round() as usize).min(power.len()));
            let band = power.get(low..high).filter(|band| !band.is_empty())?;
            let mean = band.iter().sum::<f64>() / band.len() as f64;
            Some([(edge(i) * edge(i + 1)).sqrt(), 10.0 * mean.log10()])
        })
        .collect()
}

/// How many decibels the power of a sound changes per octave: a straight line through the bands from
/// 1/500 to 1/12 of the sampling rate, so from about 100 to 4000 Hz for 48 000 samples per second.
///
/// # Panics
///
/// Panics if there are fewer than 4096 samples.
#[must_use]
pub fn slope(samples: &[f64]) -> f64 {
    let points = bands(&spectrum(samples, 4096), 1.0 / 500.0, 1.0 / 12.0);
    let count = points.len() as f64;
    let mean = [0, 1].map(|k| {
        let value = |p: &[f64; 2]| if k == 0 { p[0].log2() } else { p[1] };
        points.iter().map(value).sum::<f64>() / count
    });
    let (mut across, mut along) = (0.0, 0.0);
    for [frequency, power] in points {
        let x = frequency.log2() - mean[0];
        across += x * (power - mean[1]);
        along += x * x;
    }
    across / along
}
