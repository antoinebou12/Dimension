//! Numbers between 0 and 1 for the choices of a path.
//!
//! B. Burley, *Practical Hash-based Owen Scrambling*, 2020; I. Georgiev and M. Fajardo, *Blue-noise
//! Dithered Sampling*, 2016.

use crate::images::blue_noise;
use crate::statistic::Pcg32;

/// Where the numbers of a path come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Sampler {
    /// Independent random numbers.
    Random,
    /// Sobol points with Owen scrambling, which fill the space evenly and give less noise.
    #[default]
    Sobol,
    /// The same Sobol points in all pixels, shifted by a blue noise mask. The noise is as strong,
    /// but neighbors differ, so that the eye sees less of it at low sample counts.
    BlueNoise,
}

const SIDE: usize = 64;

/// What all paths share.
pub(super) struct Source {
    kind: Sampler,
    seed: u32,
    mask: Vec<u32>,
}

pub(super) struct Samples<'a> {
    source: &'a Source,
    pixel: [usize; 2],
    hash: u32,
    index: u32,
    dimension: u32,
    random: Pcg32,
}

#[inline]
fn mix(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x21f0_aaad);
    x ^= x >> 15;
    x = x.wrapping_mul(0xd35a_2d97);
    x ^ (x >> 15)
}

/// Owen scrambling of a number with its bits in reverse order (Laine and Karras).
#[inline]
fn scramble(x: u32, seed: u32) -> u32 {
    let mut x = x.reverse_bits();
    x ^= x.wrapping_mul(0x3d20_adea);
    x = x.wrapping_add(seed);
    x = x.wrapping_mul((seed >> 16) | 1);
    x ^= x.wrapping_mul(0x0552_6c56);
    x ^= x.wrapping_mul(0x53a2_2864);
    x.reverse_bits()
}

/// Second dimension of the Sobol sequence. The first one is the number with its bits reversed.
#[inline]
fn sobol(index: u32) -> u32 {
    let mut x = index.reverse_bits();
    x ^= x << 16;
    x ^= (x & 0x00ff_00ff) << 8;
    x ^= (x & 0x0f0f_0f0f) << 4;
    x ^= (x & 0x3333_3333) << 2;
    x ^ ((x & 0x5555_5555) << 1)
}

#[inline]
fn unit(x: u32) -> f32 {
    (x >> 8) as f32 * (1.0 / 16_777_216.0)
}

impl Source {
    pub fn new(kind: Sampler, seed: u32) -> Self {
        let mask = if kind == Sampler::BlueNoise {
            let ranks = blue_noise::mask(SIDE, u64::from(seed) + 1);
            let step = u32::MAX / (SIDE * SIDE) as u32;
            ranks
                .iter()
                .map(|r| u32::from(*r) * step + step / 2)
                .collect()
        } else {
            Vec::new()
        };
        Self { kind, seed, mask }
    }

    pub fn start(&self, x: usize, y: usize, width: usize, index: u32) -> Samples<'_> {
        let pixel = (y * width + x) as u32;
        let hash = mix(pixel ^ mix(self.seed));
        Samples {
            source: self,
            pixel: [x, y],
            hash,
            index,
            dimension: 0,
            random: Pcg32::with_stream(
                u64::from(index) << 32 | u64::from(self.seed),
                u64::from(pixel),
            ),
        }
    }
}

impl Source {
    /// Numbers for one photon. All rounds together are one long row of points.
    pub fn photon(&self, round: u32, count: usize, index: usize) -> Samples<'_> {
        let index = round.wrapping_mul(count as u32).wrapping_add(index as u32);
        Samples {
            source: self,
            pixel: [0; 2],
            hash: mix(!self.seed),
            index,
            dimension: 0,
            random: Pcg32::with_stream(u64::from(index), !u64::from(self.seed)),
        }
    }

    /// A time between 0 and 1 for a whole round, evenly spread over the rounds.
    pub fn time(&self, round: u32) -> f32 {
        unit(scramble(round.reverse_bits(), mix(self.seed ^ 0x71ce)))
    }
}

impl Samples<'_> {
    /// Two numbers that belong together, for example for a direction.
    #[inline]
    pub fn pair(&mut self) -> [f32; 2] {
        self.dimension = self.dimension.wrapping_add(1);
        match self.source.kind {
            Sampler::Random => [self.random.unit_f32(), self.random.unit_f32()],
            Sampler::Sobol => {
                let seed = mix(self
                    .hash
                    .wrapping_add(self.dimension.wrapping_mul(0x9e37_79b9)));
                let index = scramble(self.index, seed);
                [
                    unit(scramble(index.reverse_bits(), mix(seed ^ 0xa511_e9b3))),
                    unit(scramble(sobol(index), mix(seed ^ 0x63d8_3595))),
                ]
            }
            Sampler::BlueNoise => {
                let seed = mix(self.source.seed ^ self.dimension.wrapping_mul(0x9e37_79b9));
                let index = scramble(self.index, seed);
                let shift = |hash: u32| {
                    let x = (self.pixel[0] + (hash & 63) as usize) % SIDE;
                    let y = (self.pixel[1] + (hash >> 6 & 63) as usize) % SIDE;
                    self.source.mask[y * SIDE + x]
                };
                [
                    unit(index.reverse_bits().wrapping_add(shift(mix(seed ^ 1)))),
                    unit(sobol(index).wrapping_add(shift(mix(seed ^ 2)))),
                ]
            }
        }
    }

    #[inline]
    pub fn one(&mut self) -> f32 {
        self.pair()[0]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_formula_is_the_sobol_sequence() {
        for index in [0, 1, 2, 3, 77, 4095, 0x1234_5678, u32::MAX] {
            let (mut n, mut column, mut wanted) = (index, 1_u32 << 31, 0);
            while n > 0 {
                if n & 1 == 1 {
                    wanted ^= column;
                }
                n >>= 1;
                column ^= column >> 1;
            }
            assert_eq!(sobol(index), wanted, "{index}");
        }
    }

    /// 16 Sobol points have exactly one point in each of 16 equal boxes, whatever their shape.
    #[test]
    fn sobol_points_fill_boxes_of_every_shape() {
        let source = Source::new(Sampler::Sobol, 5);
        let points: Vec<_> = (0..16).map(|i| source.start(3, 9, 64, i).pair()).collect();
        for across in [1, 2, 4, 8, 16] {
            let mut seen = [0; 16];
            for [u, v] in &points {
                let (x, y) = (u * across as f32, v * (16 / across) as f32);
                seen[y as usize * across + x as usize] += 1;
            }
            assert_eq!(seen, [1; 16], "{across} across");
        }
    }
}
