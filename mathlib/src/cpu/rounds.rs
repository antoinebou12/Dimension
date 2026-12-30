//! The loops of [`simd`](super::simd) and [`sequential`](super::sequential) round by round, for
//! pictures of them.

use super::x4::{f32x4, f64x4};

/// What a loop does with each pair of numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Work {
    /// `a[i] + b[i]`
    Add,
    /// `s * a[i]`
    Scale(f64),
    /// The sum of all `a[i] * b[i]`.
    Dot,
}

/// One round of a loop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Round {
    /// Index of the first number of this round.
    pub at: usize,
    /// Numbers of this round: 4, or 1 for the rest that does not fill a register.
    pub lanes: usize,
    /// What the lanes computed. Only the first `lanes` numbers count.
    pub results: [f64; 4],
    /// The sum of all results up to here.
    pub total: f64,
    /// Additions and multiplications of this round. One for a whole register counts once.
    pub instructions: usize,
}

macro_rules! rounds {
    ($(#[$about:meta])* $name:ident, $number:ty, $lanes:ty, $registers:literal) => {
        $(#[$about])*
        ///
        /// Without `lanes`, every round takes one number.
        ///
        /// # Panics
        ///
        /// If the lengths of `a` and `b` differ.
        #[must_use]
        pub fn $name(work: Work, a: &[$number], b: &[$number], lanes: bool) -> Vec<Round> {
            assert_eq!(a.len(), b.len());
            // Only the dot product adds the lanes, and then the result to the sum so far.
            let across = |adds| if work == Work::Dot { adds } else { 0 };
            let wide = if lanes { a.len() / 4 * 4 } else { 0 };
            let mut total: $number = 0.0;
            let mut rounds = Vec::new();
            for at in (0..wide).step_by(4) {
                let load = |x: &[$number]| <$lanes>::new([x[at], x[at + 1], x[at + 2], x[at + 3]]);
                let result = match work {
                    Work::Add => load(a) + load(b),
                    Work::Scale(s) => <$lanes>::splat(s as $number) * load(a),
                    Work::Dot => load(a) * load(b),
                };
                total += result.reduce_add();
                rounds.push(Round {
                    at,
                    lanes: 4,
                    results: result.to_array().map(f64::from),
                    total: f64::from(total),
                    instructions: $registers + across(4),
                });
            }
            for at in wide..a.len() {
                let result = match work {
                    Work::Add => a[at] + b[at],
                    Work::Scale(s) => s as $number * a[at],
                    Work::Dot => a[at] * b[at],
                };
                total += result;
                rounds.push(Round {
                    at,
                    lanes: 1,
                    results: [f64::from(result), 0.0, 0.0, 0.0],
                    total: f64::from(total),
                    instructions: 1 + across(1),
                });
            }
            rounds
        }
    };
}

rounds!(
    /// The rounds of a loop over `f32`, four numbers in one register.
    rounds_f32,
    f32,
    f32x4,
    1
);
rounds!(
    /// The rounds of a loop over `f64`. Four numbers need two registers.
    rounds_f64,
    f64,
    f64x4,
    2
);
