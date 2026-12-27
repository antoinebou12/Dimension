use algorithms::gradients::tape::{Tape, Var};
use algorithms::more_statistic::Pcg32;
use std::ops::{Add, Div, Mul, Neg, Sub};

/// A number that carries its slope along: the forward mode without a tape.
#[derive(Clone, Copy)]
struct Dual {
    value: f64,
    slope: f64,
}

fn dual(value: f64, slope: f64) -> Dual {
    Dual { value, slope }
}

impl Add for Dual {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        dual(self.value + o.value, self.slope + o.slope)
    }
}
impl Sub for Dual {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        dual(self.value - o.value, self.slope - o.slope)
    }
}
impl Mul for Dual {
    type Output = Self;
    fn mul(self, o: Self) -> Self {
        dual(
            self.value * o.value,
            self.slope * o.value + self.value * o.slope,
        )
    }
}
impl Div for Dual {
    type Output = Self;
    fn div(self, o: Self) -> Self {
        let top = self.slope * o.value - self.value * o.slope;
        dual(self.value / o.value, top / (o.value * o.value))
    }
}
impl Neg for Dual {
    type Output = Self;
    fn neg(self) -> Self {
        dual(-self.value, -self.slope)
    }
}
impl Add<f64> for Dual {
    type Output = Self;
    fn add(self, o: f64) -> Self {
        dual(self.value + o, self.slope)
    }
}
impl Sub<f64> for Dual {
    type Output = Self;
    fn sub(self, o: f64) -> Self {
        dual(self.value - o, self.slope)
    }
}
impl Mul<f64> for Dual {
    type Output = Self;
    fn mul(self, o: f64) -> Self {
        dual(self.value * o, self.slope * o)
    }
}

/// What a random program needs, for the tape and for dual numbers.
trait Number:
    Copy
    + Add<Output = Self>
    + Sub<Output = Self>
    + Mul<Output = Self>
    + Div<Output = Self>
    + Neg<Output = Self>
    + Add<f64, Output = Self>
    + Sub<f64, Output = Self>
    + Mul<f64, Output = Self>
{
    fn value(self) -> f64;
    /// One of the functions with one input.
    fn function(self, which: u32) -> Self;
}

impl Number for Var<'_> {
    fn value(self) -> f64 {
        self.value
    }
    fn function(self, which: u32) -> Self {
        match which {
            0 => self.sin(),
            1 => self.cos(),
            2 => self.tanh(),
            3 => self.square(),
            4 => (self.square() + 1.0).sqrt(),
            5 => self.tanh().exp(),
            6 => self.tanh().powi(3),
            _ => self.at_least(0.1),
        }
    }
}

impl Number for Dual {
    fn value(self) -> f64 {
        self.value
    }
    fn function(self, which: u32) -> Self {
        let Self { value: v, slope: s } = self;
        let tanh = dual(v.tanh(), s / v.cosh().powi(2));
        match which {
            0 => dual(v.sin(), s * v.cos()),
            1 => dual(v.cos(), -s * v.sin()),
            2 => tanh,
            3 => self * self,
            4 => dual((v * v + 1.0).sqrt(), s * v / (v * v + 1.0).sqrt()),
            5 => dual(tanh.value.exp(), tanh.slope * tanh.value.exp()),
            6 => tanh * tanh * tanh,
            _ if v > 0.1 => self,
            _ => dual(0.1, 0.0),
        }
    }
}

/// A program of 40 random steps. The choices only depend on the seed.
fn program<N: Number>(inputs: &[N], seed: u64) -> N {
    let mut random = Pcg32::new(seed);
    let mut known = inputs.to_vec();
    for _ in 0..40 {
        let count = known.len() as u32;
        let a = known[random.below(count) as usize];
        let b = known[random.below(count) as usize];
        let next = match random.below(8) {
            0 => a + b,
            1 => a - b,
            2 => a * b,
            3 => a / (b.function(3) + 1.0),
            4 => -a + 0.5,
            5 => (a - 1.5) * 0.3,
            _ => a.function(random.below(8)),
        };
        // Keeps the numbers small, so that differences are a fair test.
        known.push(if next.value().abs() > 50.0 {
            next.function(2)
        } else {
            next
        });
    }
    known[inputs.len()..]
        .iter()
        .copied()
        .reduce(|a, b| a + b)
        .unwrap()
}

#[test]
fn both_directions_agree_with_dual_numbers_and_with_differences() {
    let mut random = Pcg32::new(1);
    for seed in 0..200 {
        let values: [f64; 4] = std::array::from_fn(|_| 4.0 * random.unit() - 2.0);
        let tape = Tape::new();
        let inputs = tape.inputs(values);
        let result = program(&inputs, seed);
        let backward = tape.backward(result);
        for i in 0..4 {
            let duals: [Dual; 4] =
                std::array::from_fn(|k| dual(values[k], if k == i { 1.0 } else { 0.0 }));
            let exact = program(&duals, seed);
            let near = 1e-11 * exact.slope.abs().max(1.0);
            let size = exact.value.abs().max(1.0);
            assert!((exact.value - result.value).abs() < 1e-12 * size);
            assert!((backward.of(inputs[i]) - exact.slope).abs() < near);
            assert!((tape.forward(inputs[i]).of(result) - exact.slope).abs() < near);

            let quiet = Tape::silent();
            let at = |change: f64| {
                let mut moved = values;
                moved[i] += change;
                program(&quiet.inputs(moved), seed).value
            };
            let differences = |h: f64| (at(h) - at(-h)) / (2.0 * h);
            // Where a program has a corner in between, two sizes of the change disagree.
            let (wide, narrow) = (differences(2e-5), differences(1e-5));
            let size = exact.slope.abs().max(1.0);
            if (wide - narrow).abs() < 1e-5 * size {
                assert!((narrow - exact.slope).abs() < 1e-4 * size, "seed {seed}");
            }
        }
    }
}

#[test]
fn a_number_that_is_used_twice_adds_up_both_ways() {
    let tape = Tape::new();
    let x = tape.input(3.0);
    let y = x * x + x;
    assert_eq!(tape.backward(y).of(x), 7.0);
    assert_eq!(tape.len(), 3);
    // The lines tell where the inputs came from.
    assert_eq!(tape.steps()[1].from, [0, 0]);
    assert_eq!(tape.steps()[2].from, [1, 0]);
}

#[test]
fn a_program_in_two_pieces_has_the_same_slope() {
    let one = Tape::new();
    let x = one.input(0.7);
    let [a, b] = [x.sin(), x * x];
    let whole = one.backward(a * b + b).of(x);

    let second = Tape::new();
    let [c, d] = second.inputs([a.value, b.value]);
    let late = second.backward(c * d + d);
    let start = Tape::new();
    let x = start.input(0.7);
    let results = [(x.sin(), late.of(c)), (x * x, late.of(d))];
    assert!((start.backward_from(&results).of(x) - whole).abs() < 1e-15);
}

#[test]
fn a_silent_tape_calculates_the_same_and_stays_empty() {
    let (loud, silent) = (Tape::new(), Tape::silent());
    for seed in 0..20 {
        let a = program(&loud.inputs([0.3, -1.0, 2.0]), seed).value;
        let b = program(&silent.inputs([0.3, -1.0, 2.0]), seed).value;
        assert_eq!(a, b);
    }
    assert!(silent.is_empty() && !loud.is_empty());
    let mut loud = loud;
    loud.clear();
    assert_eq!(loud.len(), 0);
}
