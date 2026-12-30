//! BFGS and L-BFGS: methods like Newton's that learn the curvature on the way.
//!
//! Newton's method needs a table of curvatures at each place, which is a lot of work and often no
//! one has a formula for it. These methods only ask for the height and the slope. After a step, the
//! slope has changed, and that tells the curvature along the step. So each step improves a table
//! that holds the inverse of the curvature, and `−table · slope` is the next direction. No system of
//! equations has to be solved.
//!
//! The table must stay a bowl that opens to the top, or the next direction could go uphill. This
//! works if the slope along the step grows, and a line search with the two conditions of Wolfe makes
//! sure of it. That is why [`line_search`] belongs to the method.
//!
//! [`Memory`] tells what a search keeps:
//! - [`Memory::Table`] is BFGS, with n² numbers for `n` unknowns, and O(n²) work for each step.
//! - [`Memory::Pairs`] is L-BFGS. It only keeps the last steps and the changes of the slope, and
//!   works out `table · slope` from them without ever writing the table down.
//! - [`Memory::Nothing`] walks straight downhill, with the same line search, to compare.
//!
//! Sources:
//! - J. Nocedal and S. Wright, "Numerical Optimization", 2nd edition, 2006: algorithms 3.5 and 3.6
//!   for the line search, chapter 6 for BFGS, and section 7.2 for L-BFGS.
//! - J. Nocedal, "Updating Quasi-Newton Matrices with Limited Storage", 1980, for L-BFGS.

use std::collections::VecDeque;

fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// The two conditions of Wolfe for the length of a step, in their strong form.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wolfe {
    /// The height must fall by at least this part of what the slope at the start promises.
    pub fall: f64,
    /// The slope at the end must be at most this part of the slope at the start, without its sign.
    pub flatten: f64,
}

impl Default for Wolfe {
    /// The usual numbers for BFGS. Almost every step of length 1 is good enough for them.
    fn default() -> Self {
        Self {
            fall: 1e-4,
            flatten: 0.9,
        }
    }
}

/// One place on the line of a line search.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Trial {
    /// Length of the step as a part of the direction.
    pub part: f64,
    /// The height there.
    pub height: f64,
    /// Change of the height along the line there.
    pub slope: f64,
}

impl Wolfe {
    /// The first condition: the step goes down far enough for its length.
    #[must_use]
    pub fn falls(&self, start: &Trial, end: &Trial) -> bool {
        // Close to the lowest point, the change of the height drowns in rounding.
        let rounding = 4.0 * f64::EPSILON * start.height.abs();
        end.height <= start.height + self.fall * (end.part - start.part) * start.slope + rounding
    }

    /// The second condition: the ground at the end is much flatter than at the start.
    #[must_use]
    pub fn flattens(&self, start: &Trial, end: &Trial) -> bool {
        end.slope.abs() <= self.flatten * start.slope.abs()
    }

    /// Both conditions.
    #[must_use]
    pub fn holds(&self, start: &Trial, end: &Trial) -> bool {
        self.falls(start, end) && self.flattens(start, end)
    }
}

/// Trials before a line search gives up.
const PATIENCE: usize = 40;

/// Looks for a step that fulfills both conditions, and returns everything that it tried. The last
/// trial is the answer.
///
/// `at(part)` gives the height and the slope along the line. `start` is the place with `part` 0,
/// where the line has to go down. `first` is the first length to try.
///
/// The search first makes the step longer until it knows a piece of the line with a good place on
/// it. Then it makes the piece smaller: a curve through both ends, with the right heights and slopes,
/// tells where to look next. If rounding makes the conditions impossible, the lowest place that was
/// found is the answer. The list is empty if nothing on the line goes down.
///
/// # Examples
/// ```
/// use algorithms::optimization::quasi_newton::{Trial, Wolfe, line_search};
///
/// // The height (t − 3)², with a strict second condition.
/// let start = Trial { part: 0.0, height: 9.0, slope: -6.0 };
/// let rules = Wolfe { fall: 1e-4, flatten: 0.1 };
/// let trials = line_search(|t| ((t - 3.0) * (t - 3.0), 2.0 * (t - 3.0)), start, 1.0, rules);
/// // 1 and 2 are too short, 4 is too far, and the curve through both ends finds 3.
/// let parts: Vec<f64> = trials.iter().map(|trial| trial.part).collect();
/// assert_eq!(parts, [1.0, 2.0, 4.0, 3.0]);
/// ```
#[must_use]
pub fn line_search(
    mut at: impl FnMut(f64) -> (f64, f64),
    start: Trial,
    first: f64,
    rules: Wolfe,
) -> Vec<Trial> {
    let mut trials: Vec<Trial> = Vec::with_capacity(4);
    let mut try_part = |part: f64, trials: &mut Vec<Trial>| {
        let (height, slope) = at(part);
        let trial = Trial {
            part,
            height,
            slope,
        };
        trials.push(trial);
        trial
    };
    // The best place so far, and the other end of a piece that has a good place inside.
    let mut low = start;
    let mut part = first;
    let mut high = loop {
        let trial = try_part(part, &mut trials);
        if !rules.falls(&start, &trial) || (low.part > 0.0 && trial.height >= low.height) {
            break trial;
        }
        if rules.flattens(&start, &trial) {
            return trials;
        }
        if trial.slope >= 0.0 {
            break std::mem::replace(&mut low, trial);
        }
        low = trial;
        part *= 2.0;
        if trials.len() >= PATIENCE {
            return trials;
        }
    };
    while trials.len() < PATIENCE {
        let trial = try_part(between(&low, &high), &mut trials);
        if !rules.falls(&start, &trial) || trial.height >= low.height {
            high = trial;
        } else {
            if rules.flattens(&start, &trial) {
                return trials;
            }
            if trial.slope * (high.part - low.part) >= 0.0 {
                high = low;
            }
            low = trial;
        }
        let rest = (high.part - low.part).abs() * low.slope.abs();
        if rest <= f64::EPSILON * low.height.abs() || high.part == low.part {
            break;
        }
    }
    // No place fulfills both conditions. The function was last asked for another place, so ask again.
    if low.part > 0.0 {
        try_part(low.part, &mut trials);
    } else {
        trials.clear();
    }
    trials
}

/// Where a curve with the heights and slopes of both ends is lowest, but not too close to an end.
fn between(low: &Trial, high: &Trial) -> f64 {
    let width = high.part - low.part;
    let middle = low.part + 0.5 * width;
    let a = low.slope + high.slope - 3.0 * (high.height - low.height) / width;
    let under = a * a - low.slope * high.slope;
    if under.is_nan() || under < 0.0 {
        return middle;
    }
    let root = width.signum() * under.sqrt();
    let lowest =
        high.part - width * (high.slope + root - a) / (high.slope - low.slope + 2.0 * root);
    if !lowest.is_finite() {
        return middle;
    }
    let [near, far] = [low.part + 0.05 * width, high.part - 0.05 * width];
    lowest.clamp(near.min(far), near.max(far))
}

/// What a search keeps of the steps that it has made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Memory {
    /// Nothing, which is gradient descent with a line search.
    Nothing,
    /// The last few steps, which is L-BFGS.
    Pairs(usize),
    /// A table with a number for each pair of unknowns, which is BFGS.
    Table,
}

/// Corrects the inverse of the curvature so that it explains a step: `table · change = step`.
///
/// `table` holds `n` × `n` numbers row by row, `step` says where the search went, and `change` how
/// much the slope changed on the way. Of all symmetric tables that explain the step, this is the one
/// that differs the least from the old one, in a certain measure.
///
/// Returns false and changes nothing if the ground bent down along the step. No bowl that opens to
/// the top could explain that.
///
/// # Panics
/// If the lengths do not fit together.
pub fn correct(table: &mut [f64], step: &[f64], change: &[f64]) -> bool {
    let n = step.len();
    assert!(
        change.len() == n && table.len() == n * n,
        "one row for each unknown"
    );
    let along = dot(step, change);
    if !explains(along, step, change) {
        return false;
    }
    let guess: Vec<f64> = table.chunks_exact(n).map(|row| dot(row, change)).collect();
    let more = (1.0 + dot(change, &guess) / along) / along;
    for (i, row) in table.chunks_exact_mut(n).enumerate() {
        for (j, entry) in row.iter_mut().enumerate() {
            *entry += more * step[i] * step[j] - (step[i] * guess[j] + guess[i] * step[j]) / along;
        }
    }
    true
}

/// Whether the ground bends up along a step by more than rounding.
fn explains(along: f64, step: &[f64], change: &[f64]) -> bool {
    along > 1e-12 * (dot(step, step) * dot(change, change)).sqrt()
}

/// A step and the change of the slope along it.
#[derive(Debug, Clone, PartialEq)]
pub struct Pair {
    /// Where the search went.
    pub step: Vec<f64>,
    /// How much the slope changed on the way.
    pub change: Vec<f64>,
}

/// `table · slope` for the table that [`correct`] would make out of these pairs, the oldest first,
/// if it starts with `scale` on its diagonal.
///
/// It needs two loops over the pairs and never writes the table down, so `m` pairs of `n` numbers
/// cost O(m n).
#[must_use]
pub fn two_loops(pairs: &VecDeque<Pair>, scale: f64, slope: &[f64]) -> Vec<f64> {
    let mut result = slope.to_vec();
    let mut parts = Vec::with_capacity(pairs.len());
    for Pair { step, change } in pairs.iter().rev() {
        let part = dot(step, &result) / dot(step, change);
        add(&mut result, change, -part);
        parts.push(part);
    }
    result.iter_mut().for_each(|r| *r *= scale);
    for (Pair { step, change }, part) in pairs.iter().zip(parts.iter().rev()) {
        let other = dot(change, &result) / dot(step, change);
        add(&mut result, step, part - other);
    }
    result
}

/// `to += part · x`
fn add(to: &mut [f64], x: &[f64], part: f64) {
    to.iter_mut().zip(x).for_each(|(t, x)| *t += part * x);
}

/// What one step of a [`Search`] did.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    /// The direction of the line search.
    pub direction: Vec<f64>,
    /// All lengths that the line search tried. The last one was taken.
    pub trials: Vec<Trial>,
    /// The way that was taken and the change of the slope on it.
    pub pair: Pair,
}

/// A search for the lowest point of a function that gives its height and writes its slope.
///
/// # Examples
/// ```
/// use algorithms::optimization::quasi_newton::{Memory, Search};
///
/// // A bowl with its lowest point at (1, −2).
/// let bowl = |x: &[f64], slope: &mut [f64]| {
///     let [a, b] = [x[0] - 1.0, x[1] + 2.0];
///     (slope[0], slope[1]) = (2.0 * a, 20.0 * b);
///     a * a + 10.0 * b * b
/// };
/// let mut search = Search::new(bowl, vec![5.0, 3.0], Memory::Table);
/// while search.steepness() > 1e-9 && search.step().is_some() {}
/// assert!((search.place()[0] - 1.0).abs() < 1e-9 && (search.place()[1] + 2.0).abs() < 1e-9);
/// assert!(search.evaluations() < 20);
/// ```
#[derive(Debug, Clone)]
pub struct Search<F> {
    function: F,
    memory: Memory,
    /// The conditions for the length of a step.
    pub rules: Wolfe,
    place: Vec<f64>,
    height: f64,
    slope: Vec<f64>,
    /// Inverse of the curvature, for [`Memory::Table`].
    table: Vec<f64>,
    pairs: VecDeque<Pair>,
    /// The first guess for the inverse of the curvature, the same in all directions.
    scale: Option<f64>,
    /// How much the last step should have gone down, if the slope stayed the same.
    last: Option<f64>,
    evaluations: usize,
}

impl<F: FnMut(&[f64], &mut [f64]) -> f64> Search<F> {
    /// Starts at `place` and evaluates the function there.
    #[must_use]
    pub fn new(mut function: F, place: Vec<f64>, memory: Memory) -> Self {
        let mut slope = vec![0.0; place.len()];
        let height = function(&place, &mut slope);
        Self {
            function,
            memory,
            rules: Wolfe::default(),
            place,
            height,
            slope,
            table: Vec::new(),
            pairs: VecDeque::new(),
            scale: None,
            last: None,
            evaluations: 1,
        }
    }

    /// Where the search is.
    #[must_use]
    pub fn place(&self) -> &[f64] {
        &self.place
    }

    /// Height of the function there.
    #[must_use]
    pub fn height(&self) -> f64 {
        self.height
    }

    /// Slope of the function there.
    #[must_use]
    pub fn slope(&self) -> &[f64] {
        &self.slope
    }

    /// Length of the slope.
    #[must_use]
    pub fn steepness(&self) -> f64 {
        dot(&self.slope, &self.slope).sqrt()
    }

    /// How often the search has asked for the height and the slope of a place.
    #[must_use]
    pub fn evaluations(&self) -> usize {
        self.evaluations
    }

    /// What BFGS believes to be the inverse of the curvature, row by row. Nothing before the first
    /// step, and nothing with another memory.
    #[must_use]
    pub fn table(&self) -> Option<&[f64]> {
        (!self.table.is_empty()).then_some(&self.table)
    }

    /// How many numbers the search remembers about the curvature.
    #[must_use]
    pub fn remembered(&self) -> usize {
        self.table.len() + 2 * self.pairs.len() * self.place.len()
    }

    /// The direction of the next step: minus the learned table times the slope.
    #[must_use]
    pub fn direction(&self) -> Vec<f64> {
        let mut way = if self.table.is_empty() {
            two_loops(&self.pairs, self.scale.unwrap_or(1.0), &self.slope)
        } else {
            let rows = self.table.chunks_exact(self.place.len());
            rows.map(|row| dot(row, &self.slope)).collect()
        };
        way.iter_mut().for_each(|v| *v = -*v);
        way
    }

    /// One step: a direction, a line search along it, and a correction of what is known about the
    /// curvature. `None` if nothing in the direction goes down, which means that the search is done.
    pub fn step(&mut self) -> Option<Step> {
        let direction = self.direction();
        let start = Trial {
            part: 0.0,
            height: self.height,
            slope: dot(&self.slope, &direction),
        };
        if start.slope.is_nan() || start.slope >= 0.0 {
            return None;
        }
        // With a learned curvature, the whole way is the best guess. Without one, the first step has
        // the length 1, and each other one the gain that the last one promised.
        let first = match (self.scale, self.last) {
            (Some(_), _) => 1.0,
            (None, Some(last)) => last / start.slope,
            (None, None) => 1.0 / dot(&direction, &direction).sqrt(),
        };
        let mut place = self.place.clone();
        let mut slope = self.slope.clone();
        let at = |part: f64| {
            for ((p, from), way) in place.iter_mut().zip(&self.place).zip(&direction) {
                *p = from + part * way;
            }
            self.evaluations += 1;
            let height = (self.function)(&place, &mut slope);
            (height, dot(&slope, &direction))
        };
        let trials = line_search(at, start, first, self.rules);
        let end = *trials.last()?;
        let pair = Pair {
            step: difference(&place, &self.place),
            change: difference(&slope, &self.slope),
        };
        self.last = Some(end.part * start.slope);
        (self.place, self.slope, self.height) = (place, slope, end.height);
        self.learn(&pair);
        Some(Step {
            direction,
            trials,
            pair,
        })
    }

    fn learn(&mut self, pair: &Pair) {
        let Pair { step, change } = pair;
        let along = dot(step, change);
        if self.memory == Memory::Nothing || !explains(along, step, change) {
            return;
        }
        let scale = along / dot(change, change);
        match self.memory {
            Memory::Nothing => {}
            Memory::Table => {
                if self.table.is_empty() {
                    let n = step.len();
                    self.table = vec![0.0; n * n];
                    self.table
                        .iter_mut()
                        .step_by(n + 1)
                        .for_each(|d| *d = scale);
                }
                correct(&mut self.table, step, change);
                self.scale.get_or_insert(scale);
            }
            Memory::Pairs(most) => {
                self.pairs.push_back(pair.clone());
                while self.pairs.len() > most {
                    self.pairs.pop_front();
                }
                self.scale = Some(scale);
            }
        }
    }
}

fn difference(a: &[f64], b: &[f64]) -> Vec<f64> {
    a.iter().zip(b).map(|(x, y)| x - y).collect()
}

/// The least and the largest part of the true curvature that a learned table believes in, over all
/// directions. `[1, 1]` means that both are the same.
///
/// `learned` is the inverse of a curvature, as in [`Search::table`]. `None` if one of them does not
/// open to the top.
///
/// # Examples
/// ```
/// use algorithms::optimization::quasi_newton::agreement;
///
/// // It believes in curvature 1 everywhere, but the ground bends by 2 and by 0.5.
/// let parts = agreement([[1.0, 0.0], [0.0, 1.0]], [[2.0, 0.0], [0.0, 0.5]]);
/// assert_eq!(parts, Some([0.5, 2.0]));
/// ```
#[must_use]
pub fn agreement(learned: [[f64; 2]; 2], truth: [[f64; 2]; 2]) -> Option<[f64; 2]> {
    let determinant = |[[a, b], [c, d]]: [[f64; 2]; 2]| a * d - b * c;
    let product = determinant(learned) * determinant(truth);
    if learned[0][0] <= 0.0 || truth[0][0] <= 0.0 || determinant(learned) <= 0.0 || product <= 0.0 {
        return None;
    }
    // The eigenvalues of learned · truth, which say how much more the ground bends than believed.
    let sum: f64 = (0..2)
        .map(|i| (0..2).map(|j| learned[i][j] * truth[j][i]).sum::<f64>())
        .sum();
    let large = 0.5 * sum + (0.25 * sum * sum - product).max(0.0).sqrt();
    Some([1.0 / large, large / product])
}
