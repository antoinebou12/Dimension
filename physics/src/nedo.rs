//! Tiny neural optimizer for soft bodies (NeDO).
//!
//! A classical solver turns the gradient of the energy into a step with a fixed formula. *Neural
//! Deformable Optimizer* (Zhou et al. 2026, arXiv:2612.31513) lets a small network choose the step:
//!
//! 1. For each vertex, take the current gradient, the previous gradient and the previous step.
//!    Dividing them by their typical size makes the network independent of units and stiffness.
//! 2. Encode these 9 numbers into 32 features.
//! 3. Average the features over neighboring vertices, and over clusters of vertices to carry
//!    information farther.
//! 4. Read out a direction in \[−1, 1\]³ per vertex, and one step length per axis for the whole
//!    body, relative to the previous length.
//!
//! The physics stays outside: the network only sees gradients and proposes steps. More iterations
//! therefore give a better answer, as with any other solver.
//!
//! The network promises nothing, though. [`SoftSolverKind::Neural`](crate::SoftSolverKind) checks
//! every step and replaces those that raise the energy by a sweep of VBD, which cannot. That keeps
//! hard contacts stable, which the network never saw in training.
//!
//! This is a Rust version of the 11,238-parameter network of
//! [tinyNeDO](https://github.com/wrong-nebula/tinyNeDO) with its trained weights (Apache-2.0, see
//! `assets/tiny-nedo`).

use crate::math_util::{V3, len_sq};
use std::sync::LazyLock;

/// Number of features the network keeps per vertex.
pub const WIDTH: usize = 32;
const HIDDEN: usize = 64;
type Features = [f32; WIDTH];

/// Step length before the network has chosen one, in meters.
const FIRST_STEP: f32 = 1e-4;
/// Limits of the logarithm of the step length: 0.01 mm and 1.6 m.
const SHORTEST: f32 = -11.5;
const LONGEST: f32 = 0.5;
/// Vertices per cluster of the coarse level.
const CLUSTER_SIZE: usize = 8;

static WEIGHTS: LazyLock<Vec<f32>> = LazyLock::new(|| {
    let bytes = include_bytes!("../assets/tiny-nedo/tiny_nedo_v2_w32.f16.bin");
    let (halves, _) = bytes.as_chunks();
    halves
        .iter()
        .map(|b| f16_to_f32(u16::from_le_bytes(*b)))
        .collect()
});

/// Number of values in the weight file.
pub const WEIGHT_COUNT: usize = 11_272;

fn f16_to_f32(half: u16) -> f32 {
    let sign = if half >> 15 == 1 { -1.0 } else { 1.0 };
    let exponent = i32::from(half >> 10 & 31);
    let fraction = f32::from(half & 1023) / 1024.0;
    match exponent {
        0 => sign * fraction * 2.0_f32.powi(-14),
        31 => f32::NAN,
        e => sign * (1.0 + fraction) * 2.0_f32.powi(e - 15),
    }
}

/// `x · W + b` with the matrix stored input by input.
fn dense<const I: usize, const O: usize>(x: &[f32; I], offset: usize) -> [f32; O] {
    let weights = &WEIGHTS[offset..offset + I * O];
    let mut out = [0.0; O];
    out.copy_from_slice(&WEIGHTS[offset + I * O..offset + I * O + O]);
    // Four inputs at a time, which halves the memory traffic. All layers have 12, 32 or 64.
    for (x, rows) in x.as_chunks::<4>().0.iter().zip(weights.chunks_exact(4 * O)) {
        let (a, rest) = rows.split_at(O);
        let (b, rest) = rest.split_at(O);
        let (c, d) = rest.split_at(O);
        for (k, o) in out.iter_mut().enumerate() {
            *o += x[0] * a[k] + x[1] * b[k] + x[2] * c[k] + x[3] * d[k];
        }
    }
    out
}

/// `eˣ` between -80 and 80, with a relative error below 3e-7. The network needs thousands of these
/// per pass, and unlike `f32::exp` the compiler can compute four or more of them at once.
#[inline(always)]
fn exp(x: f32) -> f32 {
    // Adding 1.5 · 2²³ rounds to a whole number and leaves it in the lowest bits.
    const ROUND: f32 = 12_582_912.0;
    let x = x.clamp(-80.0, 80.0);
    let shifted = x * std::f32::consts::LOG2_E + ROUND;
    let n = shifted - ROUND;
    // eˣ = 2ⁿ · eʳ. ln 2 comes in two parts, so that the difference stays exact.
    let r = x - n * 0.693_359_4 + n * 2.121_944_4e-4;
    let taylor = 1.0 / 24.0 + r * (1.0 / 120.0 + r * (1.0 / 720.0));
    let power = 1.0 + r * (1.0 + r * (0.5 + r * (1.0 / 6.0 + r * taylor)));
    power * f32::from_bits((shifted.to_bits() << 23).wrapping_add(127 << 23))
}

fn silu(x: f32) -> f32 {
    x / (1.0 + exp(-x.clamp(-20.0, 20.0)))
}

/// `x Φ(x)` with the error function after Abramowitz and Stegun 7.1.26 (error below 2e-7).
fn gelu(x: f32) -> f32 {
    let z = x.abs() * std::f32::consts::FRAC_1_SQRT_2;
    let t = 1.0 / (1.0 + 0.327_591_1 * z);
    let poly = t
        * (0.254_829_6
            + t * (-0.284_496_74 + t * (1.421_413_7 + t * (-1.453_152 + t * 1.061_405_4))));
    let erf = (1.0 - poly * exp(-z * z)).copysign(x);
    0.5 * x * (1.0 + erf)
}

/// Shifts and scales the features to mean 0 and variance 1.
fn normalize(x: &Features) -> Features {
    let mean = x.iter().sum::<f32>() / WIDTH as f32;
    let variance = x.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / WIDTH as f32;
    let scale = 1.0 / (variance + 1e-5).sqrt();
    x.map(|v| (v - mean) * scale)
}

fn soft_clip(x: f32) -> f32 {
    10.0 * (0.1 * x).tanh()
}

/// Neighbor lists: the neighbors of `i` are `items[starts[i]..starts[i + 1]]`, including `i`.
#[derive(Clone, Debug, Default)]
struct Neighbors {
    starts: Vec<usize>,
    items: Vec<usize>,
}

impl Neighbors {
    fn new(count: usize, edges: impl Iterator<Item = (usize, usize)>) -> Self {
        let mut pairs: Vec<(usize, usize)> = edges
            .flat_map(|(a, b)| [(a, b), (b, a)])
            .chain((0..count).map(|i| (i, i)))
            .collect();
        pairs.sort_unstable();
        pairs.dedup();
        let mut starts = vec![0; count + 1];
        for (a, _) in &pairs {
            starts[a + 1] += 1;
        }
        for i in 0..count {
            starts[i + 1] += starts[i];
        }
        Self {
            starts,
            items: pairs.into_iter().map(|(_, b)| b).collect(),
        }
    }

    fn of(&self, i: usize) -> &[usize] {
        &self.items[self.starts[i]..self.starts[i + 1]]
    }

    fn mean(&self, i: usize, x: &[Features]) -> Features {
        let around = self.of(i);
        let mut sum = [0.0; WIDTH];
        for &j in around {
            for (s, v) in sum.iter_mut().zip(&x[j]) {
                *s += v;
            }
        }
        sum.map(|s| s / around.len() as f32)
    }
}

/// Everything the network computed on the way to a step, for a look inside.
#[derive(Clone, Debug, Default)]
pub struct NedoTrace {
    /// What the network sees per vertex: gradient, last gradient and last step, without units.
    pub inputs: Vec<[f32; 9]>,
    /// Features per vertex after the encoder.
    pub encoded: Vec<[f32; WIDTH]>,
    /// Features per vertex after listening to neighbors and clusters.
    pub mixed: Vec<[f32; WIDTH]>,
    /// Proposed direction per vertex, each component in \[−1, 1\].
    pub direction: Vec<[f32; 3]>,
    /// Proposed step length per axis in meters.
    pub step_length: [f32; 3],
}

/// The network for one mesh, with its memory of the previous iteration.
#[derive(Clone, Debug)]
pub struct Nedo {
    fine: Neighbors,
    coarse: Neighbors,
    /// Cluster of each vertex.
    cluster: Vec<usize>,
    last_gradient: Vec<V3>,
    last_update: Vec<V3>,
    log_scale: V3,
}

impl Nedo {
    /// Prepares the network for a tetrahedral mesh.
    #[must_use]
    pub fn new(num_vertices: usize, tets: &[[usize; 4]]) -> Self {
        let edges = tets.iter().flat_map(|t| {
            [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)].map(|(a, b)| (t[a], t[b]))
        });
        let fine = Neighbors::new(num_vertices, edges.clone());
        let cluster = clusters(&fine, num_vertices);
        let count = cluster.iter().max().map_or(0, |c| c + 1);
        let coarse = Neighbors::new(count, edges.map(|(a, b)| (cluster[a], cluster[b])));
        Self {
            fine,
            coarse,
            cluster,
            last_gradient: vec![[0.0; 3]; num_vertices],
            last_update: vec![[0.0; 3]; num_vertices],
            log_scale: [FIRST_STEP.ln(); 3],
        }
    }

    /// Step length that the network chose last, per axis in meters.
    #[must_use]
    pub fn step_length(&self) -> [f32; 3] {
        self.log_scale.map(f32::exp)
    }

    /// Cluster of each vertex on the coarse level.
    #[must_use]
    pub fn clusters(&self) -> &[usize] {
        &self.cluster
    }

    /// Replaces the remembered step, for example after contacts have shortened it.
    pub fn set_last_update(&mut self, i: usize, update: [f32; 3]) {
        self.last_update[i] = update;
    }

    /// Continues from steps that another solver made instead of the proposed ones.
    pub fn follow(&mut self, steps: Vec<[f32; 3]>) {
        for (k, scale) in self.log_scale.iter_mut().enumerate() {
            let longest = steps.iter().fold(0.0_f32, |m, s| m.max(s[k].abs()));
            *scale = longest.ln().clamp(SHORTEST, LONGEST);
        }
        self.last_update = steps;
    }

    /// Proposes a step for each vertex from the energy gradient. Fixed vertices get none.
    pub fn propose(&mut self, gradient: &[[f32; 3]], free: &[bool]) -> Vec<[f32; 3]> {
        let NedoTrace {
            direction,
            step_length,
            ..
        } = self.evaluate(gradient, free);
        self.log_scale = step_length.map(f32::ln);
        self.last_update = direction
            .iter()
            .map(|d| std::array::from_fn(|k| step_length[k] * d[k]))
            .collect();
        for ((last, g), free) in self.last_gradient.iter_mut().zip(gradient).zip(free) {
            *last = if *free { *g } else { [0.0; 3] };
        }
        self.last_update.clone()
    }

    /// Runs the network without remembering the result.
    #[must_use]
    pub fn evaluate(&self, gradient: &[[f32; 3]], free: &[bool]) -> NedoTrace {
        // 1 and 2: normalize and encode.
        let inputs = self.inputs(gradient, free);
        let encoded: Vec<Features> = inputs
            .iter()
            .map(|input| {
                let mut x = [0.0; 12];
                x[..9].copy_from_slice(input);
                let first: Features = dense(&x, 0);
                dense(&first.map(silu), 416)
            })
            .collect();

        // 3: exchange with neighbors, directly and through the clusters.
        let gamma = &WEIGHTS[1472..1472 + WIDTH];
        let beta = &WEIGHTS[1504..1504 + WIDTH];
        let sent: Vec<Features> = encoded
            .iter()
            .map(|h| {
                let n = normalize(h);
                std::array::from_fn(|k| n[k] * gamma[k] + beta[k])
            })
            .collect();
        let far = self.exchange_clusters(&sent);
        let mut pooled = [0.0; WIDTH];
        let mixed: Vec<Features> = (0..encoded.len())
            .map(|i| {
                let near: Features = dense(&self.fine.mean(i, &sent), 1536);
                let far = &far[self.cluster[i]];
                let x: Features = std::array::from_fn(|k| encoded[i][k] + near[k] + far[k]);
                let middle: [f32; HIDDEN] = dense(&normalize(&x), 2592);
                let change: Features = dense(&middle.map(gelu), 4704);
                let y = normalize(&std::array::from_fn(|k| x[k] + change[k]));
                for (p, v) in pooled.iter_mut().zip(&y) {
                    *p += v / encoded.len() as f32;
                }
                y
            })
            .collect();

        // 4: one step length for the body, one direction per vertex.
        let scale: Features = dense(&pooled, 7972);
        let scale: [f32; 4] = dense(&scale.map(silu), 9028);
        // Between e⁻³ and e¹ times the previous length.
        let step_length = std::array::from_fn(|k| {
            (self.log_scale[k] + 2.0 * (0.5 * scale[k]).tanh() - 1.0)
                .clamp(SHORTEST, LONGEST)
                .exp()
        });
        let direction = mixed
            .iter()
            .zip(free)
            .map(|(y, free)| {
                if !free {
                    return [0.0; 3];
                }
                let d: Features = dense(y, 6784);
                let d: [f32; 4] = dense(&d.map(silu), 7840);
                std::array::from_fn(|k| d[k].tanh())
            })
            .collect();
        NedoTrace {
            inputs,
            encoded,
            mixed,
            direction,
            step_length,
        }
    }

    /// Divides gradients and the last step by their typical size, so that units cancel out.
    fn inputs(&self, gradient: &[V3], free: &[bool]) -> Vec<[f32; 9]> {
        let count = free.iter().filter(|f| **f).count().max(1);
        let moving = || gradient.iter().zip(free).filter(|(_, f)| **f);
        let peak = moving()
            .flat_map(|(g, _)| g.iter())
            .fold(f32::MIN_POSITIVE, |m, c| m.max(c.abs()));
        let squares: f32 = moving().map(|(g, _)| len_sq(g.map(|c| c / peak))).sum();
        let rms = (peak * (squares / (3 * count) as f32).sqrt()).max(f32::MIN_POSITIVE);
        let step = self.step_length();
        (0..gradient.len())
            .map(|i| {
                let mut x = [0.0; 9];
                if free[i] {
                    for k in 0..3 {
                        x[k] = soft_clip(gradient[i][k] / rms);
                        x[3 + k] = soft_clip(self.last_gradient[i][k] / rms);
                        x[6 + k] = soft_clip(self.last_update[i][k] / step[k]);
                    }
                }
                x
            })
            .collect()
    }

    /// Averages each cluster, lets clusters talk twice, and returns their message.
    fn exchange_clusters(&self, sent: &[Features]) -> Vec<Features> {
        let clusters = self.coarse.starts.len().saturating_sub(1);
        let mut mean = vec![[0.0; WIDTH]; clusters];
        let mut size = vec![0.0_f32; clusters];
        for (x, &c) in sent.iter().zip(&self.cluster) {
            size[c] += 1.0;
            for (m, v) in mean[c].iter_mut().zip(x) {
                *m += v;
            }
        }
        for (m, s) in mean.iter_mut().zip(&size) {
            m.iter_mut().for_each(|v| *v /= s);
        }
        let hop: Vec<Features> = (0..clusters)
            .map(|c| dense::<WIDTH, WIDTH>(&self.coarse.mean(c, &mean), 9160).map(silu))
            .collect();
        (0..clusters)
            .map(|c| dense(&self.coarse.mean(c, &hop), 10216))
            .collect()
    }
}

/// Groups each vertex that is still alone with its free neighbors.
fn clusters(fine: &Neighbors, count: usize) -> Vec<usize> {
    let mut cluster = vec![usize::MAX; count];
    let mut next = 0;
    for i in 0..count {
        if cluster[i] != usize::MAX {
            continue;
        }
        cluster[i] = next;
        let free = fine.of(i).iter().filter(|j| **j != i);
        let mut size = 1;
        for &j in free {
            if size < CLUSTER_SIZE && cluster[j] == usize::MAX {
                cluster[j] = next;
                size += 1;
            }
        }
        next += 1;
    }
    cluster
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weights_have_the_documented_layout() {
        assert_eq!(WEIGHTS.len(), WEIGHT_COUNT);
        assert!(WEIGHTS.iter().all(|w| w.is_finite()));
        // The encoder is padded from 9 to 12 inputs, so its last three rows are zero.
        assert!(WEIGHTS[9 * WIDTH..12 * WIDTH].iter().all(|w| *w == 0.0));
    }

    #[test]
    fn half_floats_decode() {
        for (bits, value) in [
            (0x3c00, 1.0),
            (0xc000, -2.0),
            (0x3555, 0.333_25),
            (0x0001, 5.960_464_5e-8),
        ] {
            assert!((f16_to_f32(bits) - value).abs() < 1e-5 * value.abs());
        }
    }

    #[test]
    fn fast_exp_is_exact_to_rounding() {
        for i in -80_000..=80_000 {
            let x = i as f32 * 1e-3;
            let error = exp(x) / x.exp() - 1.0;
            assert!(error.abs() < 3e-7, "exp({x}): {error}");
        }
        // Outside of its range it stays finite, which is all that GELU needs.
        assert!(exp(-1e9) < 1e-34 && exp(1e9).is_finite());
    }

    #[test]
    fn gelu_matches_known_values() {
        for (x, want) in [
            (0.0, 0.0),
            (1.0, 0.841_345),
            (-1.0, -0.158_655),
            (3.0, 2.995_95),
        ] {
            assert!((gelu(x) - want).abs() < 1e-4, "gelu({x}) = {}", gelu(x));
        }
    }

    #[test]
    fn every_vertex_belongs_to_a_small_cluster() {
        let (vertices, mesh) = crate::TetMesh::cube(5, 5, 5, 0.1);
        let nedo = Nedo::new(vertices.len(), &mesh.tets);
        let count = nedo.clusters().iter().max().unwrap() + 1;
        for c in 0..count {
            let size = nedo.clusters().iter().filter(|x| **x == c).count();
            assert!((1..=CLUSTER_SIZE).contains(&size));
        }
        assert!(count * 3 < vertices.len(), "{count} clusters");
    }
}
