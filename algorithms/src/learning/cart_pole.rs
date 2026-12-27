//! A pole on a cart: push the cart left and right so that the pole stays up.
//!
//! The pole hangs on a hinge without a motor, so the only way to hold it is to move the cart below
//! it. The task is small, but it has what makes robots hard to control: a push now changes the
//! angle much later, and pushing towards the goal is often wrong. It has been a test for learning
//! programs since the 1960s.
//!
//! Sources:
//! - A. Barto, R. Sutton and C. Anderson, "Neuronlike Adaptive Elements That Can Solve Difficult
//!   Learning Control Problems", IEEE Transactions on Systems, Man, and Cybernetics 13, 1983, for
//!   the task, the sizes and the limits.
//! - R. Florian, "Correct equations for the dynamics of the cart-pole system", 2007, equations 15
//!   and 16. They repair two mistakes of the first paper. The friction is left out here.

/// Place of the cart in meters, its speed, angle of the pole in radians, and how fast it turns.
///
/// Zero is the middle of the track and a pole that stands up. Positive numbers point to the right.
pub type State = [f64; 4];

/// A cart with a pole and the sizes of both.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CartPole {
    /// Mass of the cart in kilograms.
    pub cart: f64,
    /// Mass of the pole in kilograms, spread evenly over its length.
    pub pole: f64,
    /// From the hinge to the middle of the pole, in meters.
    pub half_length: f64,
}

impl CartPole {
    /// The sizes that Barto, Sutton and Anderson used: a cart of 1 kg, and a pole of 100 g and 1 m.
    pub const CLASSIC: Self = Self {
        cart: 1.0,
        pole: 0.1,
        half_length: 0.5,
    };
    /// Gravity in meters per second squared.
    pub const GRAVITY: f64 = 9.8;
    /// The track ends so far from its middle, in meters.
    pub const TRACK: f64 = 2.4;
    /// The pole counts as fallen beyond this angle: 12 degrees.
    pub const TILT: f64 = std::f64::consts::PI / 15.0;

    /// How fast the four numbers of the state change while a force in newtons pushes the cart.
    #[must_use]
    pub fn change(&self, [_, speed, angle, turning]: State, force: f64) -> State {
        let total = self.cart + self.pole;
        let (sin, cos) = angle.sin_cos();
        // What the cart would do if the pole could not turn.
        let push = (force + self.pole * self.half_length * turning * turning * sin) / total;
        let spin = (Self::GRAVITY * sin - cos * push)
            / (self.half_length * (4.0 / 3.0 - self.pole * cos * cos / total));
        let pull = push - self.pole * self.half_length * spin * cos / total;
        [speed, pull, turning, spin]
    }

    /// The state after `time` seconds with a constant force, by one step of Runge-Kutta 4.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::learning::cart_pole::CartPole;
    ///
    /// // Push to the right, and the pole falls to the left.
    /// let [place, _, angle, _] = CartPole::CLASSIC.step([0.0; 4], 10.0, 0.02);
    /// assert!(place > 0.0 && angle < 0.0);
    /// ```
    #[must_use]
    pub fn step(&self, state: State, force: f64, time: f64) -> State {
        let ahead = |slope: State, part: f64| -> State {
            std::array::from_fn(|i| state[i] + part * time * slope[i])
        };
        let a = self.change(state, force);
        let b = self.change(ahead(a, 0.5), force);
        let c = self.change(ahead(b, 0.5), force);
        let d = self.change(ahead(c, 1.0), force);
        ahead(
            std::array::from_fn(|i| (a[i] + 2.0 * b[i] + 2.0 * c[i] + d[i]) / 6.0),
            1.0,
        )
    }

    /// Energy of motion plus energy of height, in joules. It is zero if the pole stands still, and
    /// it only changes when a force pushes the cart.
    #[must_use]
    pub fn energy(&self, [_, speed, angle, turning]: State) -> f64 {
        let (m, l) = (self.pole, self.half_length);
        let cart = 0.5 * (self.cart + m) * speed * speed;
        let both = m * l * speed * turning * angle.cos();
        let turn = 0.5 * (4.0 / 3.0) * m * l * l * turning * turning;
        cart + both + turn + m * Self::GRAVITY * l * (angle.cos() - 1.0)
    }

    /// Whether the cart left the track or the pole leans more than [`TILT`](Self::TILT).
    #[must_use]
    pub fn failed([place, _, angle, _]: State) -> bool {
        !(place.abs() <= Self::TRACK && angle.abs() <= Self::TILT)
    }
}
