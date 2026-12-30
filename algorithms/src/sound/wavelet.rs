//! The wavelet transform, and cleaning a sound with it.
//!
//! One step splits a sound into a rough half and the details that are missing in it, and the next
//! step splits the rough half again. A click only changes a few details, while hiss is spread evenly
//! over all of them, so small details can be thrown away.
//!
//! Mallat, *A theory for multiresolution signal decomposition: the wavelet representation*, 1989.
//! Daubechies, *Orthonormal bases of compactly supported wavelets*, 1988. The limit for small
//! numbers is from Donoho and Johnstone, *Ideal spatial adaptation by wavelet shrinkage*, 1994.

use crate::statistic::{Pcg32, distributions::normal};
use std::f64::consts::{FRAC_1_SQRT_2, TAU};
use std::ops::Range;

/// The shape that a sound is compared with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wavelet {
    /// One step up and one step down, the shortest wavelet.
    Haar,
    /// Four factors, whose details are 0 for every straight line.
    Daubechies4,
}

impl Wavelet {
    /// The factors that make the rough half. Their squares add up to 1.
    #[must_use]
    pub fn factors(self) -> Vec<f64> {
        match self {
            Self::Haar => vec![FRAC_1_SQRT_2; 2],
            Self::Daubechies4 => {
                let root = 3.0_f64.sqrt();
                let all = [1.0 + root, 3.0 + root, 3.0 - root, 1.0 - root];
                all.map(|x| x * FRAC_1_SQRT_2 / 4.0).to_vec()
            }
        }
    }
}

/// The same factors backward, with every second sign changed. They make the details.
fn detail_factors(factors: &[f64]) -> Vec<f64> {
    let signs = [1.0, -1.0].into_iter().cycle();
    factors
        .iter()
        .rev()
        .zip(signs)
        .map(|(f, s)| f * s)
        .collect()
}

/// One step: the rough half and the details. The sound continues at its start, like a loop.
fn split(sound: &[f64], factors: &[f64]) -> (Vec<f64>, Vec<f64>) {
    let mix = |factors: &[f64], start: usize| -> f64 {
        let samples = (start..).map(|i| sound[i % sound.len()]);
        factors.iter().zip(samples).map(|(f, x)| f * x).sum()
    };
    let details = detail_factors(factors);
    let starts = (0..sound.len()).step_by(2);
    starts.map(|i| (mix(factors, i), mix(&details, i))).unzip()
}

/// The way back. The transform is a rotation, so the same factors undo it.
fn join(rough: &[f64], fine: &[f64], factors: &[f64]) -> Vec<f64> {
    let details = detail_factors(factors);
    let count = 2 * rough.len();
    let mut sound = vec![0.0; count];
    for (i, (r, d)) in rough.iter().zip(fine).enumerate() {
        for (k, (f, g)) in factors.iter().zip(&details).enumerate() {
            sound[(2 * i + k) % count] += r * f + d * g;
        }
    }
    sound
}

/// What happens to the numbers that are compared with a limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    /// Small numbers become 0, and all others move toward 0 by the limit.
    Soft,
    /// Small numbers become 0, and all others stay as they are.
    Hard,
    /// Large numbers become 0, against crackles.
    Peaks,
}

impl Rule {
    /// The number after the rule.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::sound::wavelet::Rule;
    ///
    /// assert_eq!([-3.0, 0.5, 2.0].map(|x| Rule::Soft.apply(x, 1.0)), [-2.0, 0.0, 1.0]);
    /// assert_eq!([-3.0, 0.5, 2.0].map(|x| Rule::Hard.apply(x, 1.0)), [-3.0, 0.0, 2.0]);
    /// assert_eq!([-3.0, 0.5, 2.0].map(|x| Rule::Peaks.apply(x, 1.0)), [0.0, 0.5, 0.0]);
    /// ```
    #[must_use]
    pub fn apply(self, number: f64, limit: f64) -> f64 {
        let is_small = number.abs() <= limit;
        match self {
            Self::Soft if !is_small => number - limit.copysign(number),
            Self::Hard if !is_small => number,
            Self::Peaks if is_small => number,
            _ => 0.0,
        }
    }
}

/// The sound does not fit to the number of levels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BadLength;

impl std::fmt::Display for BadLength {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the length of the sound must be divisible by two for each level")
    }
}

impl std::error::Error for BadLength {}

/// A sound as a rough version and the details of each level.
///
/// # Examples
///
/// ```
/// use algorithms::sound::wavelet::{Levels, Wavelet};
///
/// let sound = [4.0, 4.0, 4.0, 4.0, 9.0, 1.0, 4.0, 4.0];
/// let levels = Levels::new(&sound, Wavelet::Haar, 2)?;
/// // Only the pair (9, 1) has a difference, so only one detail is not 0.
/// assert_eq!(levels.details(1).iter().filter(|d| d.abs() > 1e-9).count(), 1);
/// let back = levels.sound();
/// assert!(sound.iter().zip(back).all(|(a, b)| (a - b).abs() < 1e-12));
/// # Ok::<(), algorithms::sound::wavelet::BadLength>(())
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Levels {
    wavelet: Wavelet,
    rough: Vec<f64>,
    /// The finest details come first.
    details: Vec<Vec<f64>>,
}

impl Levels {
    /// Splits a sound this many times.
    ///
    /// # Errors
    ///
    /// If the sound is empty, or if its length cannot be halved so often.
    pub fn new(sound: &[f64], wavelet: Wavelet, levels: usize) -> Result<Self, BadLength> {
        if sound.is_empty() || levels as u32 > sound.len().trailing_zeros() {
            return Err(BadLength);
        }
        let factors = wavelet.factors();
        let mut new = Self {
            wavelet,
            rough: sound.to_vec(),
            details: Vec::with_capacity(levels),
        };
        for _ in 0..levels {
            let (rough, fine) = split(&new.rough, &factors);
            new.rough = rough;
            new.details.push(fine);
        }
        Ok(new)
    }

    /// Puts the sound together again.
    #[must_use]
    pub fn sound(&self) -> Vec<f64> {
        let factors = self.wavelet.factors();
        let finer = self.details.iter().rev();
        finer.fold(self.rough.clone(), |rough, fine| {
            join(&rough, fine, &factors)
        })
    }

    /// Number of levels.
    #[must_use]
    pub fn count(&self) -> usize {
        self.details.len()
    }

    /// The rough version at the end.
    #[must_use]
    pub fn rough(&self) -> &[f64] {
        &self.rough
    }

    /// The details of a level. Level 1 is the finest one, with the highest tones.
    ///
    /// # Panics
    ///
    /// If there is no such level.
    #[must_use]
    pub fn details(&self, level: usize) -> &[f64] {
        assert!(level >= 1, "the first level has the number 1");
        &self.details[level - 1]
    }

    /// The tones of a level in hertz, for `rate` samples in a second. The borders are soft.
    #[must_use]
    pub fn tones(level: usize, rate: f64) -> Range<f64> {
        let top = rate / f64::from(1_u32 << level.min(31));
        0.5 * top..top
    }

    /// The deviation of the hiss, from the median size of the finest details. For normal noise, this
    /// median is 0.6745 times the deviation, and the few details of the sound do not move it.
    #[must_use]
    pub fn hiss(&self) -> f64 {
        let Some(finest) = self.details.first() else {
            return 0.0;
        };
        let mut sizes: Vec<f64> = finest.iter().map(|d| d.abs()).collect();
        let middle = sizes.len() / 2;
        *sizes.select_nth_unstable_by(middle, f64::total_cmp).1 / 0.6745
    }

    /// The limit of Donoho and Johnstone: hiss · √(2 ln n) for n samples.
    #[must_use]
    pub fn limit(&self) -> f64 {
        let samples = self.rough.len() << self.details.len();
        self.hiss() * (2.0 * (samples as f64).ln()).sqrt()
    }

    /// Applies a rule to all details and returns how many of them are not 0 after it.
    pub fn clean(&mut self, rule: Rule, limit: f64) -> usize {
        let all = self.details.iter_mut().flatten();
        all.map(|detail| {
            *detail = rule.apply(*detail, limit);
            usize::from(*detail != 0.0)
        })
        .sum()
    }

    /// The scalogram: a row for each level with the finest one first, and in each row the largest
    /// detail of each of `columns` equal parts of the time.
    #[must_use]
    pub fn scalogram(&self, columns: usize) -> Vec<f64> {
        let largest = |row: &[f64], column: usize| {
            let start = column * row.len() / columns;
            let end = ((column + 1) * row.len()).div_ceil(columns).max(start + 1);
            row[start..end]
                .iter()
                .fold(0.0, |most, d| d.abs().max(most))
        };
        let rows = self.details.iter();
        rows.flat_map(|row| (0..columns).map(move |column| largest(row, column)))
            .collect()
    }
}

/// Four plucked notes with soft starts.
#[must_use]
pub fn melody(rate: f64, count: usize) -> Vec<f64> {
    const NOTES: [f64; 4] = [196.0, 246.9, 293.7, 392.0];
    let length = count as f64 / rate / NOTES.len() as f64;
    let sample = |i: usize| -> f64 {
        let time = i as f64 / rate;
        let note = |(k, tone): (usize, &f64)| {
            let since = time - k as f64 * length;
            if since < 0.0 {
                return 0.0;
            }
            let wave = |n: f64| (TAU * n * tone * since).sin();
            let height = 0.32 * (since / 0.01).min(1.0) * (-4.0 * since).exp();
            height * (wave(1.0) + 0.4 * wave(2.0) + 0.15 * wave(3.0))
        };
        NOTES.iter().enumerate().map(note).sum()
    };
    (0..count).map(sample).collect()
}

/// Eight clicks of about 3 milliseconds, like a stick on wood.
#[must_use]
pub fn sticks(rate: f64, count: usize) -> Vec<f64> {
    let length = count as f64 / rate / 8.0;
    let sample = |i: usize| {
        let since = (i as f64 / rate) % length - 0.24 * length;
        if since < 0.0 {
            0.0
        } else {
            0.55 * (-900.0 * since).exp() * (TAU * 3100.0 * since + 1.2).sin()
        }
    };
    (0..count).map(sample).collect()
}

/// Adds hiss: a normal random number for each sample.
pub fn add_hiss(sound: &mut [f64], deviation: f64, random: &mut Pcg32) {
    for sample in sound {
        *sample += normal(random, 0.0, deviation);
    }
}

/// Adds crackles, like dust on a record: single samples that jump by up to `height`.
pub fn add_crackles(sound: &mut [f64], number: usize, height: f64, random: &mut Pcg32) {
    if sound.is_empty() {
        return;
    }
    for _ in 0..number {
        let place = random.below(sound.len() as u32) as usize;
        let jump = height * (0.4 + 0.6 * random.unit());
        sound[place] += if random.unit() < 0.5 { jump } else { -jump };
    }
}
