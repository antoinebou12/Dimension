//! Which time steps are safe, and why a simulation with a longer one explodes.
//!
//! Every linear system falls apart into parts that do not know about each other, and each part
//! follows `y' = λ y` with a complex number `λ`. One step of a method multiplies `y` by a number
//! `R(z)` with `z = h λ`. If `|R(z)|` is at most 1, nothing grows. All `z` with this property form
//! the stability region of the method, see [`Method::growth`] and [`region`].
//!
//! So the question for a safe step is: how far can `h` go until the first `h λ` leaves the region?
//! [`Method::largest_step`] answers it for a list of `λ`. For a net of springs, [`Net`] finds them,
//! and it also has an estimate that costs one pass over the springs.
//!
//! The test equation is from Dahlquist. Hairer and Wanner, *Solving Ordinary Differential Equations
//! II*, 1996, explain it for all methods here but the two that take turns between place and
//! velocity. For those, `R` is replaced by the 2 × 2 matrix that one step applies to a spring.

/// A way to go one step forward in time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// Goes along the slope at the start of the step.
    ExplicitEuler,
    /// Runge-Kutta with two slopes: goes along the slope in the middle of the step.
    MidpointRule,
    /// The classic method of Runge and Kutta with four slopes.
    RungeKutta4,
    /// First the new velocity, and then the new place with this new velocity.
    SymplecticEuler,
    /// Half a step for the velocity before the new place, and half a step after it. Friction in the
    /// second half counts with the new velocity.
    Leapfrog,
    /// Goes along the slope at the end of the step, which needs the solution of an equation.
    ImplicitEuler,
    /// Goes along the mean of the slopes at the start and at the end.
    TrapezoidalRule,
}

impl Method {
    /// All methods, from the simplest to the most patient.
    pub const ALL: [Self; 7] = [
        Self::ExplicitEuler,
        Self::MidpointRule,
        Self::RungeKutta4,
        Self::SymplecticEuler,
        Self::Leapfrog,
        Self::ImplicitEuler,
        Self::TrapezoidalRule,
    ];

    /// `R(z) − 1`: what one step adds to `y = 1`. The exact solution would add `e^z − 1`.
    ///
    /// `None` for the two methods that need a place and a velocity.
    fn change(self, z: [f64; 2]) -> Option<[f64; 2]> {
        const ONE: [f64; 2] = [1.0, 0.0];
        // 1 + z/n · next
        let nest = |n: f64, next: [f64; 2]| {
            let [re, im] = times(z, next);
            [1.0 + re / n, im / n]
        };
        Some(match self {
            Self::ExplicitEuler => z,
            // z + z²/2
            Self::MidpointRule => times(z, nest(2.0, ONE)),
            // z + z²/2 + z³/6 + z⁴/24
            Self::RungeKutta4 => times(z, nest(2.0, nest(3.0, nest(4.0, ONE)))),
            // 1 / (1 − z) − 1
            Self::ImplicitEuler => over(z, [1.0 - z[0], -z[1]]),
            // (1 + z/2) / (1 − z/2) − 1
            Self::TrapezoidalRule => over(z, [1.0 - 0.5 * z[0], -0.5 * z[1]]),
            Self::SymplecticEuler | Self::Leapfrog => return None,
        })
    }

    /// By how much one step multiplies the size of the solution, `|R(z)|` with `z = h λ`.
    ///
    /// For [`Self::SymplecticEuler`] and [`Self::Leapfrog`], `z` stands for a spring with the two
    /// values `λ` and its mirror image. The result is the largest eigenvalue of the matrix that one
    /// step applies to place and velocity.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::mechanics::stability::Method;
    ///
    /// // A spring without friction swings forever, and explicit Euler makes it grow.
    /// let swing = [0.0, 0.5];
    /// assert!(Method::ExplicitEuler.growth(swing) > 1.1);
    /// assert!((Method::Leapfrog.growth(swing) - 1.0).abs() < 1e-12);
    /// assert!(Method::ImplicitEuler.growth(swing) < 0.9);
    /// ```
    #[must_use]
    pub fn growth(self, z: [f64; 2]) -> f64 {
        let growth = match self.change(z) {
            // For a whole picture, this is several times as fast as `hypot`.
            Some([re, im]) => ((1.0 + re) * (1.0 + re) + im * im).sqrt(),
            None => {
                let spring = Spring::with_rate(z);
                largest_eigenvalue([[1.0, 0.0], [0.0, 1.0]].map(|s| self.step(&spring, s, 1.0)))
            }
        };
        if growth.is_nan() {
            f64::INFINITY
        } else {
            growth
        }
    }

    /// Whether nothing grows, `|R(z)| ≤ 1`.
    #[must_use]
    pub fn is_stable(self, z: [f64; 2]) -> bool {
        match self.change(z) {
            // |1 + w|² − 1 = 2 Re w + |w|². Without the 1, small numbers keep all of their digits.
            Some([re, im]) => {
                let square = re * re + im * im;
                2.0 * re + square <= 1e-14 * square
            }
            None => self.growth(z) <= 1.0 + 1e-12,
        }
    }

    /// The longest step for which nothing grows, for a system with these values of `λ`.
    ///
    /// Without a limit, the result is infinity. It is 0 if any step makes one of the parts grow.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::mechanics::stability::{Method, Spring};
    ///
    /// // A spring with ω = 10 per second. Leapfrog is stable up to h ω = 2.
    /// let spring = Spring { mass: 1.0, stiffness: 100.0, damping: 0.0 };
    /// let longest = Method::Leapfrog.largest_step(&spring.rates());
    /// assert!((longest - 0.2).abs() < 1e-9);
    /// assert_eq!(Method::ExplicitEuler.largest_step(&spring.rates()), 0.0);
    /// ```
    #[must_use]
    pub fn largest_step(self, rates: &[[f64; 2]]) -> f64 {
        let steps = rates.iter().map(|&rate| self.reach(rate));
        steps.fold(f64::INFINITY, f64::min)
    }

    /// The same for one `λ`: walks from 0 in its direction until the region ends.
    fn reach(self, [re, im]: [f64; 2]) -> f64 {
        let size = re.hypot(im);
        if size == 0.0 {
            return f64::INFINITY;
        }
        let stable = |r: f64| self.is_stable([r * re / size, r * im / size]);
        // In the left half of the plane, all regions that end do so closer than 3 to zero.
        let stride = 0.01;
        let Some(outside) = (1..=400).find(|&i| !stable(stride * f64::from(i))) else {
            return f64::INFINITY;
        };
        let mut high = stride * f64::from(outside);
        let mut low = high - stride;
        for _ in 0..60 {
            let middle = 0.5 * (low + high);
            if stable(middle) {
                low = middle;
            } else {
                high = middle;
            }
        }
        // So close to zero, only rounding errors are left.
        if low < 1e-6 { 0.0 } else { low / size }
    }

    /// Place and velocity of a mass on a spring after one step.
    #[must_use]
    pub fn step(self, spring: &Spring, [x, v]: [f64; 2], step: f64) -> [f64; 2] {
        let h = step;
        let (k, c) = (spring.stiffness / spring.mass, spring.damping / spring.mass);
        let slope = |[x, v]: [f64; 2]| [v, -k * x - c * v];
        let ahead = |s: [f64; 2], t: f64| [x + t * s[0], v + t * s[1]];
        match self {
            Self::ExplicitEuler => ahead(slope([x, v]), h),
            Self::MidpointRule => ahead(slope(ahead(slope([x, v]), 0.5 * h)), h),
            Self::RungeKutta4 => {
                let first = slope([x, v]);
                let second = slope(ahead(first, 0.5 * h));
                let third = slope(ahead(second, 0.5 * h));
                let last = slope(ahead(third, h));
                let mean = |i: usize| (first[i] + 2.0 * (second[i] + third[i]) + last[i]) / 6.0;
                ahead([mean(0), mean(1)], h)
            }
            Self::SymplecticEuler => {
                let v = v + h * (-k * x - c * v);
                [x + h * v, v]
            }
            Self::Leapfrog => {
                let half = v + 0.5 * h * (-k * x - c * v);
                let x = x + h * half;
                [x, (half - 0.5 * h * k * x) / (1.0 + 0.5 * h * c)]
            }
            // v₁ = v + h (−k x₁ − c v₁) with x₁ = x + h v₁, solved for v₁.
            Self::ImplicitEuler => {
                let v = (v - h * k * x) / (1.0 + h * c + h * h * k);
                [x + h * v, v]
            }
            // Half a step with the old slope, and half a step of implicit Euler.
            Self::TrapezoidalRule => {
                Self::ImplicitEuler.step(spring, ahead(slope([x, v]), 0.5 * h), 0.5 * h)
            }
        }
    }
}

/// By how much the exact solution changes its size, `|e^z|`.
#[must_use]
pub fn exact_growth(z: [f64; 2]) -> f64 {
    z[0].exp()
}

/// [`Method::growth`] for each pixel of a picture, row by row from the top.
///
/// `real` and `imaginary` say from where to where the picture goes in both directions.
#[must_use]
pub fn region(
    growth: impl Fn([f64; 2]) -> f64,
    [columns, rows]: [usize; 2],
    real: [f64; 2],
    imaginary: [f64; 2],
) -> Vec<f32> {
    let at =
        |i: usize, n: usize, from: f64, to: f64| from + (to - from) * (i as f64 + 0.5) / n as f64;
    let mut picture = Vec::with_capacity(columns * rows);
    for row in 0..rows {
        let im = at(row, rows, imaginary[1], imaginary[0]);
        picture.extend((0..columns).map(|i| growth([at(i, columns, real[0], real[1]), im]) as f32));
    }
    picture
}

/// A mass on a spring with a damper, `m x'' + c x' + k x = 0`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spring {
    /// Mass in kilograms.
    pub mass: f64,
    /// Stiffness in N/m.
    pub stiffness: f64,
    /// Damping in N·s/m.
    pub damping: f64,
}

impl Spring {
    /// The spring of 1 kg that belongs to `λ` and its mirror image.
    #[must_use]
    pub fn with_rate([re, im]: [f64; 2]) -> Self {
        Self {
            mass: 1.0,
            stiffness: re * re + im * im,
            damping: -2.0 * re,
        }
    }

    /// The two values of `λ`: a pair of mirror images for a spring that swings, and two real numbers
    /// for one with so much damping that it does not.
    #[must_use]
    pub fn rates(&self) -> [[f64; 2]; 2] {
        let half = -0.5 * self.damping / self.mass;
        let square = self.stiffness / self.mass;
        let under = half * half - square;
        if under < 0.0 {
            let im = (-under).sqrt();
            return [[half, im], [half, -im]];
        }
        // The product of both is ω². For a small number, this keeps more digits than a difference.
        let far = half - under.sqrt();
        let near = if far == 0.0 { 0.0 } else { square / far };
        [[near, 0.0], [far, 0.0]]
    }

    /// Where the mass really is after `time`, if it starts at rest at the place 1.
    #[must_use]
    pub fn exact(&self, time: f64) -> f64 {
        let [first, second] = self.rates();
        let [half, im] = first;
        if im > 0.0 {
            let turn = im * time;
            return (half * time).exp() * (turn.cos() - half / im * turn.sin());
        }
        let [near, far] = [first[0], second[0]];
        if (near - far).abs() < 1e-9 * far.abs() || far == 0.0 {
            return (near * time).exp() * (1.0 - near * time);
        }
        (near * (far * time).exp() - far * (near * time).exp()) / (near - far)
    }
}

/// The largest absolute value of both eigenvalues of a 2 × 2 matrix, given by its columns.
fn largest_eigenvalue([a, b]: [[f64; 2]; 2]) -> f64 {
    let half = 0.5 * (a[0] + b[1]);
    let product = a[0] * b[1] - a[1] * b[0];
    let under = half * half - product;
    if under < 0.0 {
        // Two mirror images, so the product is the square of their size.
        product.sqrt()
    } else {
        half.abs() + under.sqrt()
    }
}

fn times(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [a[0] * b[0] - a[1] * b[1], a[0] * b[1] + a[1] * b[0]]
}

fn over(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    let square = b[0] * b[0] + b[1] * b[1];
    let [re, im] = times(a, [b[0], -b[1]]);
    [re / square, im / square]
}

/// Many things with connections: masses with springs, or the pieces of a rod with heat that flows.
///
/// Both have the same matrix. A spring pulls with `k · (difference of places)`, and heat flows with
/// `k · (difference of temperatures)`. The difference comes after that: for masses the matrix gives
/// the acceleration, and for heat it gives the change itself.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Net {
    /// One divided by the mass, or by the heat capacity. 0 stands for a wall that never changes.
    pub inverse_masses: Vec<f64>,
    /// Two things and the stiffness of the connection between them.
    pub links: Vec<(usize, usize, f64)>,
}

impl Net {
    /// A number that `ω²` never exceeds, from one pass over the links: the largest `2 Σk / m`, with
    /// the sum over all springs of one mass.
    ///
    /// The reason is `(a − b)² ≤ 2a² + 2b²`: the energy in the springs is at most as large as if each
    /// mass had springs of twice the stiffness to a wall. So it also holds for nets in 3D.
    ///
    /// Leapfrog is stable up to `2 / ω`, so `2 / √bound` is always safe.
    #[must_use]
    pub fn bound(&self) -> f64 {
        let mut sums = vec![0.0; self.inverse_masses.len()];
        for &(a, b, stiffness) in &self.links {
            sums[a] += stiffness;
            sums[b] += stiffness;
        }
        let each = sums.iter().zip(&self.inverse_masses);
        each.map(|(sum, inverse)| 2.0 * sum * inverse)
            .fold(0.0, f64::max)
    }

    /// All `ω²` of the net in rising order: the eigenvalues of its matrix.
    ///
    /// This takes about `n³` operations, so it is for small nets and for tests of [`Self::bound`].
    #[must_use]
    pub fn squares(&self) -> Vec<f64> {
        let n = self.inverse_masses.len();
        // With the root of the masses on both sides, the matrix becomes symmetric.
        let roots: Vec<f64> = self.inverse_masses.iter().map(|m| m.sqrt()).collect();
        let mut matrix = vec![0.0; n * n];
        for &(a, b, stiffness) in &self.links {
            matrix[a * n + a] += stiffness * roots[a] * roots[a];
            matrix[b * n + b] += stiffness * roots[b] * roots[b];
            matrix[a * n + b] -= stiffness * roots[a] * roots[b];
            matrix[b * n + a] -= stiffness * roots[a] * roots[b];
        }
        let mut values = symmetric_eigenvalues(&mut matrix, n);
        values.sort_by(f64::total_cmp);
        values
    }

    /// The values of `λ` for masses with springs and without damping: `±iω`, one of each pair.
    #[must_use]
    pub fn swings(&self) -> Vec<[f64; 2]> {
        let squares = self.squares().into_iter();
        squares.map(|s| [0.0, s.max(0.0).sqrt()]).collect()
    }

    /// The values of `λ` for heat: `−ω²`, on the real axis.
    #[must_use]
    pub fn flows(&self) -> Vec<[f64; 2]> {
        self.squares().into_iter().map(|s| [-s, 0.0]).collect()
    }

    /// Adds `scale` times the pull of all links to `to`.
    fn pull(&self, values: &[f64], scale: f64, to: &mut [f64]) {
        for &(a, b, stiffness) in &self.links {
            let force = scale * stiffness * (values[b] - values[a]);
            to[a] += force * self.inverse_masses[a];
            to[b] -= force * self.inverse_masses[b];
        }
    }

    /// One step of [`Method::SymplecticEuler`] for masses on springs.
    pub fn swing(&self, places: &mut [f64], speeds: &mut [f64], step: f64) {
        self.pull(places, step, speeds);
        for (place, speed) in places.iter_mut().zip(speeds) {
            *place += step * *speed;
        }
    }

    /// One step of [`Method::ExplicitEuler`] for heat. `before` is space for a copy.
    pub fn flow(&self, heat: &mut [f64], before: &mut [f64], step: f64) {
        before.copy_from_slice(heat);
        self.pull(before, step, heat);
    }
}

/// Eigenvalues of a symmetric matrix with `n` rows, by the method of Jacobi: turn one pair of axes
/// after the other so that their entry becomes 0, until only the diagonal is left.
fn symmetric_eigenvalues(matrix: &mut [f64], n: usize) -> Vec<f64> {
    let size = matrix.iter().map(|v| v * v).sum::<f64>();
    for _ in 0..50 {
        let mut rest = 0.0;
        for p in 0..n {
            for q in p + 1..n {
                let entry = matrix[p * n + q];
                rest += entry * entry;
                if entry == 0.0 {
                    continue;
                }
                let slope = (matrix[q * n + q] - matrix[p * n + p]) / (2.0 * entry);
                let tan = slope.signum() / (slope.abs() + slope.hypot(1.0));
                let cos = 1.0 / tan.hypot(1.0);
                let sin = tan * cos;
                for k in 0..n {
                    let (a, b) = (matrix[k * n + p], matrix[k * n + q]);
                    matrix[k * n + p] = cos * a - sin * b;
                    matrix[k * n + q] = sin * a + cos * b;
                }
                for k in 0..n {
                    let (a, b) = (matrix[p * n + k], matrix[q * n + k]);
                    matrix[p * n + k] = cos * a - sin * b;
                    matrix[q * n + k] = sin * a + cos * b;
                }
            }
        }
        if rest <= 1e-28 * size {
            break;
        }
    }
    (0..n).map(|i| matrix[i * n + i]).collect()
}
