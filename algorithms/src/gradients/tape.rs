//! Exact slopes of a program: a tape that remembers each calculation and runs it backwards.
//!
//! Every program is a long chain of small steps such as `a · b` or `sin a`, and each small step has
//! a simple slope. The tape writes down which numbers went into a step and how strongly the result
//! follows each of them. Afterwards, one pass from the last step to the first gives the slope of
//! the result with respect to every number of the program. Loops and conditions need no special
//! care, because the tape only sees the steps that really happened.
//!
//! The pass costs about as much as the program itself, no matter how many inputs there are. The
//! price is memory: 24 bytes for each step.
//!
//! Sources:
//! - A. Griewank and A. Walther, "Evaluating Derivatives", 2008, chapter 3, for both directions.
//! - A. Baydin and others, "Automatic differentiation in machine learning: a survey", 2018,
//!   section 3, for the comparison of their costs.

use std::cell::RefCell;
use std::ops::{Add, Div, Mul, Neg, Sub};

/// One line of the tape: a result that depends on at most two earlier ones.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Step {
    /// The lines that the two inputs come from. A missing input points to the line itself.
    pub from: [u32; 2],
    /// How much the result changes per change of each input. Zero for a missing input.
    pub slope: [f64; 2],
}

/// The list of all steps, in the order in which they happened.
///
/// # Examples
/// ```
/// use algorithms::gradients::tape::Tape;
///
/// let tape = Tape::new();
/// let (x, y) = (tape.input(2.0), tape.input(3.0));
/// let result = x * y + x.sin();
/// let slopes = tape.backward(result);
/// assert_eq!(slopes.of(x), 3.0 + 2.0_f64.cos()); // y + cos x
/// assert_eq!(slopes.of(y), 2.0); // x
/// ```
#[derive(Debug, Clone, Default)]
pub struct Tape {
    steps: RefCell<Vec<Step>>,
    silent: bool,
}

/// A number that knows its line on the tape. It works like an `f64`.
#[derive(Debug, Clone, Copy)]
pub struct Var<'t> {
    tape: &'t Tape,
    line: u32,
    /// The number itself.
    pub value: f64,
}

/// One slope for each line of the tape.
#[derive(Debug, Clone, PartialEq)]
pub struct Slopes(Vec<f64>);

impl Slopes {
    /// The slope that belongs to a number.
    #[must_use]
    pub fn of(&self, number: Var) -> f64 {
        self.0[number.line as usize]
    }

    /// The slopes of all lines, in the order of the tape.
    #[must_use]
    pub fn all(&self) -> &[f64] {
        &self.0
    }
}

impl Tape {
    /// An empty tape.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// A tape that writes nothing down. The same program then only calculates, which is faster and
    /// needs no memory.
    #[must_use]
    pub fn silent() -> Self {
        Self {
            silent: true,
            ..Self::default()
        }
    }

    /// Puts a number on the tape that does not depend on anything.
    #[must_use]
    pub fn input(&self, value: f64) -> Var<'_> {
        self.write(value, [None, None])
    }

    /// Puts several numbers on the tape.
    #[must_use]
    pub fn inputs<const N: usize>(&self, values: [f64; N]) -> [Var<'_>; N] {
        values.map(|value| self.input(value))
    }

    /// Number of lines.
    #[must_use]
    pub fn len(&self) -> usize {
        self.steps.borrow().len()
    }

    /// Whether nothing was written yet.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// A copy of all lines.
    #[must_use]
    pub fn steps(&self) -> Vec<Step> {
        self.steps.borrow().clone()
    }

    /// Forgets all steps, but keeps the memory for the next run.
    pub fn clear(&mut self) {
        self.steps.get_mut().clear();
    }

    /// Writes down one step: its result, and the line and the slope for each input.
    fn write(&self, value: f64, inputs: [Option<(u32, f64)>; 2]) -> Var<'_> {
        if self.silent {
            return Var {
                tape: self,
                line: 0,
                value,
            };
        }
        let mut steps = self.steps.borrow_mut();
        let line = steps.len() as u32;
        let [a, b] = inputs.map(|input| input.unwrap_or((line, 0.0)));
        steps.push(Step {
            from: [a.0, b.0],
            slope: [a.1, b.1],
        });
        Var {
            tape: self,
            line,
            value,
        }
    }

    /// The slope of one result with respect to every line of the tape.
    ///
    /// This is the reverse mode. It answers "what moves this result?" for all inputs at once.
    #[must_use]
    pub fn backward(&self, result: Var) -> Slopes {
        self.backward_from(&[(result, 1.0)])
    }

    /// Like [`backward`](Self::backward), but for a weighted sum of several results.
    ///
    /// A long program can so be cut into pieces: the slopes at the start of one piece are the
    /// weights at the end of the piece before.
    #[must_use]
    pub fn backward_from(&self, results: &[(Var, f64)]) -> Slopes {
        self.backward_down_to(results, 0)
    }

    /// Like [`backward_from`](Self::backward_from), but stops after this line of the tape. This
    /// shows what the pass knows halfway. Only the lines from there on are complete.
    #[must_use]
    pub fn backward_down_to(&self, results: &[(Var, f64)], first: usize) -> Slopes {
        let steps = self.steps.borrow();
        let mut slopes = vec![0.0; steps.len()];
        for (result, weight) in results {
            slopes[result.line as usize] += weight;
        }
        for line in (first..steps.len()).rev() {
            let slope = slopes[line];
            if slope != 0.0 {
                let step = steps[line];
                // Both inputs move the result through this line, each as strongly as its slope says.
                slopes[step.from[0] as usize] += slope * step.slope[0];
                slopes[step.from[1] as usize] += slope * step.slope[1];
            }
        }
        Slopes(slopes)
    }

    /// The slope of every line with respect to one input.
    ///
    /// This is the forward mode. It answers "what does this input move?" for all results at once,
    /// but it needs one pass for each input. It could run together with the program and would then
    /// need no tape. That version is known as dual numbers.
    #[must_use]
    pub fn forward(&self, input: Var) -> Slopes {
        let steps = self.steps.borrow();
        let mut slopes = vec![0.0; steps.len()];
        slopes[input.line as usize] = 1.0;
        for line in input.line as usize + 1..steps.len() {
            let step = steps[line];
            slopes[line] = slopes[step.from[0] as usize] * step.slope[0]
                + slopes[step.from[1] as usize] * step.slope[1];
        }
        Slopes(slopes)
    }
}

impl<'t> Var<'t> {
    /// The tape of this number, to put more numbers on it.
    #[must_use]
    pub fn tape(self) -> &'t Tape {
        self.tape
    }

    /// The line of the tape where this number stands.
    #[must_use]
    pub fn line(self) -> usize {
        self.line as usize
    }

    /// A step with one input.
    #[inline]
    fn then(self, value: f64, slope: f64) -> Self {
        self.tape.write(value, [Some((self.line, slope)), None])
    }

    /// A step with two inputs.
    #[inline]
    fn with(self, other: Self, value: f64, slopes: [f64; 2]) -> Self {
        let inputs = [Some((self.line, slopes[0])), Some((other.line, slopes[1]))];
        self.tape.write(value, inputs)
    }

    /// The number times itself.
    #[must_use]
    pub fn square(self) -> Self {
        self.then(self.value * self.value, 2.0 * self.value)
    }

    /// The square root. Its slope at zero is infinite.
    #[must_use]
    pub fn sqrt(self) -> Self {
        let root = self.value.sqrt();
        self.then(root, 0.5 / root)
    }

    /// A power with a fixed exponent.
    #[must_use]
    pub fn powi(self, exponent: i32) -> Self {
        let slope = f64::from(exponent) * self.value.powi(exponent - 1);
        self.then(self.value.powi(exponent), slope)
    }

    /// The sine of an angle in radians.
    #[must_use]
    pub fn sin(self) -> Self {
        let (sin, cos) = self.value.sin_cos();
        self.then(sin, cos)
    }

    /// The cosine of an angle in radians.
    #[must_use]
    pub fn cos(self) -> Self {
        let (sin, cos) = self.value.sin_cos();
        self.then(cos, -sin)
    }

    /// The exponential function.
    #[must_use]
    pub fn exp(self) -> Self {
        let value = self.value.exp();
        self.then(value, value)
    }

    /// An S-shaped curve from −1 to 1.
    #[must_use]
    pub fn tanh(self) -> Self {
        let value = self.value.tanh();
        self.then(value, 1.0 - value * value)
    }

    /// The number, but not less than `limit`. Below the limit, the result does not move at all, so
    /// its slope is zero.
    #[must_use]
    pub fn at_least(self, limit: f64) -> Self {
        if self.value > limit {
            self.then(self.value, 1.0)
        } else {
            self.then(limit, 0.0)
        }
    }
}

impl Add for Var<'_> {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        self.with(other, self.value + other.value, [1.0, 1.0])
    }
}

impl Sub for Var<'_> {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        self.with(other, self.value - other.value, [1.0, -1.0])
    }
}

impl Mul for Var<'_> {
    type Output = Self;
    fn mul(self, other: Self) -> Self {
        // If `a` grows by a bit, `a · b` grows by `b` times that bit.
        self.with(other, self.value * other.value, [other.value, self.value])
    }
}

impl Div for Var<'_> {
    type Output = Self;
    fn div(self, other: Self) -> Self {
        let part = 1.0 / other.value;
        let value = self.value * part;
        self.with(other, value, [part, -value * part])
    }
}

impl Neg for Var<'_> {
    type Output = Self;
    fn neg(self) -> Self {
        self.then(-self.value, -1.0)
    }
}

impl Add<f64> for Var<'_> {
    type Output = Self;
    fn add(self, other: f64) -> Self {
        self.then(self.value + other, 1.0)
    }
}

impl Sub<f64> for Var<'_> {
    type Output = Self;
    fn sub(self, other: f64) -> Self {
        self.then(self.value - other, 1.0)
    }
}

impl Mul<f64> for Var<'_> {
    type Output = Self;
    fn mul(self, other: f64) -> Self {
        self.then(self.value * other, other)
    }
}
