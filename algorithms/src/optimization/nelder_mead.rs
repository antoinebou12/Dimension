//! The method of Nelder and Mead: a triangle that walks downhill and never asks for a slope.
//!
//! With two unknowns the method keeps three places, the corners of a triangle, and their heights.
//! With `n` unknowns there are n + 1 corners. Each step tries to replace the highest corner. It is
//! mirrored at the middle of the others, and the height of the mirrored place decides what comes
//! next: go even further, stay there, go only half of the way, or stay on the old side. If nothing
//! helps, all corners move towards the lowest one.
//!
//! So the triangle grows where the ground goes down for a long way, gets long and thin in a valley,
//! and shrinks around a lowest point. This works for functions without a formula for the slope, but
//! there is no proof that it always arrives. For some functions the triangle becomes flat and stops
//! where the ground is still steep, see [`Landscape::Trap`]. A fresh triangle helps then.
//!
//! The shape with n + 1 corners is called a simplex, so the method is also known as the downhill
//! simplex method. It has nothing to do with the simplex method for linear programs.
//!
//! Sources:
//! - J. Nelder and R. Mead, "A Simplex Method for Function Minimization", 1965.
//! - J. Nocedal and S. Wright, "Numerical Optimization", 2nd edition, 2006, section 9.5, for the
//!   order of the comparisons.
//! - K. McKinnon, "Convergence of the Nelder–Mead Simplex Method to a Nonstationary Point", 1998.
//!
//! [`Landscape::Trap`]: super::landscape::Landscape::Trap

/// A place and its height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Corner<const N: usize> {
    /// The place.
    pub place: [f64; N],
    /// Height of the function there.
    pub height: f64,
}

/// What to do after the highest corner was mirrored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plan {
    /// The mirrored place is lower than all corners. Try to go twice as far.
    Further,
    /// It is lower than at least one of the corners that stay. Take it.
    Take,
    /// It is only lower than the corner that goes. Try half of the way.
    HalfWay,
    /// It is not lower than any corner. Try a place inside of the triangle.
    Inside,
}

/// Compares the mirrored place with the lowest corner, the highest one that stays, and the one that
/// goes.
///
/// # Examples
/// ```
/// use algorithms::optimization::nelder_mead::{Plan, plan};
///
/// let corners = [1.0, 2.0, 3.0];
/// assert_eq!(plan(0.5, corners), Plan::Further);
/// assert_eq!(plan(1.5, corners), Plan::Take);
/// assert_eq!(plan(2.5, corners), Plan::HalfWay);
/// assert_eq!(plan(3.5, corners), Plan::Inside);
/// ```
#[must_use]
pub fn plan(mirrored: f64, [lowest, second, highest]: [f64; 3]) -> Plan {
    if mirrored < lowest {
        Plan::Further
    } else if mirrored < second {
        Plan::Take
    } else if mirrored < highest {
        Plan::HalfWay
    } else {
        Plan::Inside
    }
}

/// How a step changed the triangle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Move {
    /// The highest corner went to its mirrored place.
    Reflect,
    /// It went twice as far.
    Expand,
    /// It went half of the way.
    ContractOutside,
    /// It moved towards the others, but stayed on its side.
    ContractInside,
    /// All corners went halfway to the lowest one.
    Shrink,
}

/// Everything that happened in one step.
#[derive(Debug, Clone, PartialEq)]
pub struct Step<const N: usize> {
    /// The corners before the step, the lowest first.
    pub before: Vec<Corner<N>>,
    /// The middle of all corners but the highest.
    pub middle: [f64; N],
    /// The highest corner, mirrored at the middle.
    pub mirrored: Corner<N>,
    /// The second place that was tried, if there was one.
    pub second: Option<Corner<N>>,
    /// What came out of it.
    pub change: Move,
}

/// A search with a triangle, or its relative with N + 1 corners for `N` unknowns.
///
/// # Examples
/// ```
/// use algorithms::optimization::nelder_mead::{NelderMead, around};
///
/// // The height |x − 1| + |y + 2| has a kink at its lowest point, so it has no slope there.
/// let ground = |[x, y]: [f64; 2]| (x - 1.0).abs() + (y + 2.0).abs();
/// let mut search = NelderMead::new(ground, around([4.0, 3.0], 1.0));
/// while search.size() > 1e-9 {
///     search.step();
/// }
/// let [x, y] = search.corners()[0].place;
/// assert!((x - 1.0).abs() < 1e-8 && (y + 2.0).abs() < 1e-8);
/// ```
#[derive(Debug, Clone)]
pub struct NelderMead<F, const N: usize> {
    function: F,
    corners: Vec<Corner<N>>,
    evaluations: usize,
}

/// Corners for a start: the place itself, and one place at this distance along each axis.
#[must_use]
pub fn around<const N: usize>(place: [f64; N], distance: f64) -> Vec<[f64; N]> {
    let mut corners = vec![place; N + 1];
    for (i, corner) in corners.iter_mut().skip(1).enumerate() {
        corner[i] += distance;
    }
    corners
}

impl<F: FnMut([f64; N]) -> f64, const N: usize> NelderMead<F, N> {
    /// Starts with these corners.
    ///
    /// # Panics
    /// If there is not one corner more than there are unknowns, or without any unknown.
    #[must_use]
    pub fn new(function: F, corners: Vec<[f64; N]>) -> Self {
        assert!(
            N > 0 && corners.len() == N + 1,
            "a triangle has one corner more than there are unknowns"
        );
        let mut search = Self {
            function,
            corners: Vec::with_capacity(N + 1),
            evaluations: 0,
        };
        for place in corners {
            let corner = search.ask(place);
            search.corners.push(corner);
        }
        search.sort();
        search
    }

    fn ask(&mut self, place: [f64; N]) -> Corner<N> {
        self.evaluations += 1;
        // A place without a height is as bad as a place can be.
        let height = (self.function)(place);
        Corner {
            place,
            height: if height.is_nan() {
                f64::INFINITY
            } else {
                height
            },
        }
    }

    /// The lowest corner first. Among equal heights, the older one stays in front.
    fn sort(&mut self) {
        self.corners.sort_by(|a, b| a.height.total_cmp(&b.height));
    }

    /// The corners, the lowest first.
    #[must_use]
    pub fn corners(&self) -> &[Corner<N>] {
        &self.corners
    }

    /// How often the search has asked for a height.
    #[must_use]
    pub fn evaluations(&self) -> usize {
        self.evaluations
    }

    /// Distance from the lowest corner to the one that is farthest away.
    #[must_use]
    pub fn size(&self) -> f64 {
        let first = self.corners[0].place;
        let far = |c: &Corner<N>| {
            let squares = c.place.iter().zip(first).map(|(a, b)| (a - b).powi(2));
            squares.sum::<f64>().sqrt()
        };
        self.corners.iter().map(far).fold(0.0, f64::max)
    }

    /// Puts a fresh triangle of this size around the lowest corner.
    pub fn restart(&mut self, distance: f64) {
        let places = around(self.corners[0].place, distance);
        self.corners.truncate(1);
        for &place in &places[1..] {
            let corner = self.ask(place);
            self.corners.push(corner);
        }
        self.sort();
    }

    /// One step. It asks for one or two heights, or for N more if all corners have to move.
    pub fn step(&mut self) -> Step<N> {
        let before = self.corners.clone();
        let worst = before[N];
        let mut middle = [0.0; N];
        for corner in &before[..N] {
            for (m, v) in middle.iter_mut().zip(corner.place) {
                *m += v / N as f64;
            }
        }
        // 0 is the middle, 1 the highest corner, and −1 its mirrored place.
        let on_the_line =
            |t: f64| std::array::from_fn(|i| middle[i] + t * (worst.place[i] - middle[i]));
        let mirrored = self.ask(on_the_line(-1.0));
        let heights = [before[0].height, before[N - 1].height, worst.height];
        let (second, taken, change) = match plan(mirrored.height, heights) {
            Plan::Take => (None, Some(mirrored), Move::Reflect),
            Plan::Further => {
                let far = self.ask(on_the_line(-2.0));
                if far.height < mirrored.height {
                    (Some(far), Some(far), Move::Expand)
                } else {
                    (Some(far), Some(mirrored), Move::Reflect)
                }
            }
            Plan::HalfWay => {
                let half = self.ask(on_the_line(-0.5));
                let good = half.height <= mirrored.height;
                (Some(half), good.then_some(half), Move::ContractOutside)
            }
            Plan::Inside => {
                let half = self.ask(on_the_line(0.5));
                let good = half.height < worst.height;
                (Some(half), good.then_some(half), Move::ContractInside)
            }
        };
        let change = if let Some(corner) = taken {
            self.corners[N] = corner;
            change
        } else {
            self.shrink();
            Move::Shrink
        };
        self.sort();
        Step {
            before,
            middle,
            mirrored,
            second,
            change,
        }
    }

    fn shrink(&mut self) {
        let lowest = self.corners[0].place;
        for i in 1..=N {
            let old = self.corners[i].place;
            self.corners[i] = self.ask(std::array::from_fn(|k| 0.5 * (lowest[k] + old[k])));
        }
    }
}
