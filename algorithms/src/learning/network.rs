//! A small neural network, and its gradient by hand.
//!
//! Each layer multiplies its inputs with weights, adds a constant, and bends the result with tanh.
//! The last layer does not bend. To learn, the network has to know how each weight changes the
//! result. Backpropagation finds that with the chain rule, from the last layer to the first, for
//! about twice the work of computing the result.
//!
//! D. Rumelhart, G. Hinton and R. Williams, "Learning representations by back-propagating errors",
//! Nature 323, 1986.

use crate::statistic::{Pcg32, distributions::normal};

/// The numbers that a network computed, and how much each of them matters. Reuse one to save memory.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Trace {
    /// The input, then the output of each layer.
    values: Vec<f32>,
    /// For each of these numbers, how the result changes with it.
    slopes: Vec<f32>,
}

impl Trace {
    /// After [`back`](Network::back): how the result changes with each of the first `count` inputs.
    ///
    /// # Panics
    ///
    /// If there are not so many numbers.
    #[must_use]
    pub fn input_slopes(&self, count: usize) -> &[f32] {
        &self.slopes[..count]
    }
}

/// Layers of numbers, where each number depends on all numbers of the layer before.
///
/// # Examples
///
/// ```
/// use algorithms::statistic::Pcg32;
/// use algorithms::learning::network::{Network, Trace};
///
/// // Two inputs, a layer of eight numbers, and one output.
/// let network = Network::new(&[2, 8, 1], 1.0, &mut Pcg32::new(1));
/// let mut trace = Trace::default();
/// let before = network.run(&[0.3, -0.7], &mut trace)[0];
///
/// // How does the output change with each weight?
/// let mut gradient = vec![0.0; network.weights.len()];
/// network.back(&mut trace, &[1.0], &mut gradient);
///
/// // A small step along the gradient makes the output larger.
/// let mut better = network.clone();
/// for (weight, slope) in better.weights.iter_mut().zip(&gradient) {
///     *weight += 0.01 * slope;
/// }
/// assert!(better.run(&[0.3, -0.7], &mut trace)[0] > before);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Network {
    sizes: Vec<usize>,
    /// All weights, layer by layer. Each output of a layer has one weight for each input and then
    /// the constant.
    pub weights: Vec<f32>,
}

impl Network {
    /// Makes a network with random weights. `sizes` has the number of inputs, then the size of each
    /// layer.
    ///
    /// The weights are scaled so that all layers give numbers of about the same size. The last
    /// layer is multiplied by `last` in addition. With a small number there, the network starts
    /// without an opinion.
    ///
    /// # Panics
    ///
    /// If there are less than two sizes.
    #[must_use]
    pub fn new(sizes: &[usize], last: f32, random: &mut Pcg32) -> Self {
        assert!(sizes.len() >= 2, "a network needs inputs and outputs");
        let mut weights = Vec::new();
        for (layer, pair) in sizes.windows(2).enumerate() {
            let scale = if layer + 2 == sizes.len() { last } else { 1.0 };
            let deviation = f64::from(scale) / (pair[0] as f64).sqrt();
            for _ in 0..pair[1] {
                weights.extend((0..pair[0]).map(|_| normal(random, 0.0, deviation) as f32));
                weights.push(0.0);
            }
        }
        Self {
            sizes: sizes.to_vec(),
            weights,
        }
    }

    /// Computes the output, and keeps the numbers of all layers for [`back`](Self::back).
    ///
    /// # Panics
    ///
    /// If the input has the wrong size.
    pub fn run<'a>(&self, input: &[f32], trace: &'a mut Trace) -> &'a [f32] {
        assert_eq!(input.len(), self.sizes[0], "one number for each input");
        let values = &mut trace.values;
        values.clear();
        values.extend_from_slice(input);
        let mut first = 0;
        let mut weights = self.weights.as_slice();
        for (layer, pair) in self.sizes.windows(2).enumerate() {
            let inputs = pair[0];
            let (now, later) = weights.split_at(pair[1] * (inputs + 1));
            for row in now.chunks_exact(inputs + 1) {
                let products = row.iter().zip(&values[first..first + inputs]);
                let sum = row[inputs] + products.map(|(w, v)| w * v).sum::<f32>();
                let last = layer + 2 == self.sizes.len();
                values.push(if last { sum } else { sum.tanh() });
            }
            weights = later;
            first += inputs;
        }
        &values[first..]
    }

    /// Computes the outputs for `N` inputs at once: `input[i][k]` is number `i` of input `k`.
    ///
    /// The processor can work on such rows of numbers with one instruction. So this is several times
    /// as fast as [`run`](Self::run), but it uses a formula for tanh that is off by up to 0.0001.
    ///
    /// # Panics
    ///
    /// If the input has the wrong size.
    pub fn run_many<'a, const N: usize>(
        &self,
        input: &[[f32; N]],
        values: &'a mut Vec<[f32; N]>,
    ) -> &'a [[f32; N]] {
        assert_eq!(input.len(), self.sizes[0], "one row for each input");
        values.clear();
        values.extend_from_slice(input);
        let mut first = 0;
        let mut weights = self.weights.as_slice();
        for (layer, pair) in self.sizes.windows(2).enumerate() {
            let inputs = pair[0];
            let (now, later) = weights.split_at(pair[1] * (inputs + 1));
            for row in now.chunks_exact(inputs + 1) {
                let mut sum = [row[inputs]; N];
                for (weight, value) in row.iter().zip(&values[first..first + inputs]) {
                    for k in 0..N {
                        sum[k] += weight * value[k];
                    }
                }
                if layer + 2 < self.sizes.len() {
                    sum = sum.map(fast_tanh);
                }
                values.push(sum);
            }
            weights = later;
            first += inputs;
        }
        &values[first..]
    }

    /// Backpropagation: adds to `gradient` how the result changes with each weight.
    ///
    /// `trace` comes from [`run`](Self::run). `slope` says how the result changes with each output.
    /// For the gradient of an output, it is 1. For the gradient of an error, it is the slope of the
    /// error.
    ///
    /// # Panics
    ///
    /// If one of the slices has the wrong size.
    pub fn back(&self, trace: &mut Trace, slope: &[f32], gradient: &mut [f32]) {
        let Trace { values, slopes } = trace;
        assert_eq!(gradient.len(), self.weights.len(), "one slope per weight");
        slopes.clear();
        slopes.resize(values.len(), 0.0);
        let mut place = values.len() - slope.len();
        slopes[place..].copy_from_slice(slope);
        let mut end = self.weights.len();
        for (layer, pair) in self.sizes.windows(2).enumerate().rev() {
            let (inputs, start) = (pair[0], end - pair[1] * (pair[0] + 1));
            let (before, after) = slopes.split_at_mut(place);
            let before = &mut before[place - inputs..];
            let input = &values[place - inputs..place];
            let rows = self.weights[start..end].chunks_exact(inputs + 1);
            let changes = gradient[start..end].chunks_exact_mut(inputs + 1);
            for ((row, change), &slope) in rows.zip(changes).zip(after.iter()) {
                for i in 0..inputs {
                    change[i] += slope * input[i];
                    before[i] += slope * row[i];
                }
                change[inputs] += slope;
            }
            // The inputs of all layers but the first come out of tanh, whose slope is 1 - tanh².
            if layer > 0 {
                for (slope, value) in before.iter_mut().zip(input) {
                    *slope *= 1.0 - value * value;
                }
            }
            (place, end) = (place - inputs, start);
        }
    }
}

/// The start of the continued fraction of tanh. It needs no jumps, so rows of numbers are fast.
#[inline]
fn fast_tanh(x: f32) -> f32 {
    let x = x.clamp(-4.97, 4.97);
    let s = x * x;
    let above = x * (135_135.0 + s * (17_325.0 + s * (378.0 + s)));
    let below = 135_135.0 + s * (62_370.0 + s * (3_150.0 + 28.0 * s));
    above / below
}
