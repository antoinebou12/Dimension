//! Small physical problems to try numerical methods on, in SI units unless stated otherwise.
//!
//! | Problem | Question | Method |
//! |---|---|---|
//! | [`Orbit`] | Where is a planet at a given time? | [`rootfinding`](crate::rootfinding) |
//! | [`Shot`] | At which angle does a ball hit the basket? | [`rootfinding`](crate::rootfinding) |
//! | [`Pump`] | How much work is one stroke of an air pump? | [`quadrature`](crate::quadrature) |
//! | [`Cable`], [`Ellipse`] | How long is a curve? | [`quadrature`](crate::quadrature) |
//! | [`Sprint`] | How fast is a runner, seen from noisy positions? | [`differentiation`](crate::differentiation) |
//! | [`Cooling`], [`HaresAndLynxes`], [`Pendulum`], [`Epidemic`] | What happens next? | [`ode`](crate::ode) |
//!
//! Each model states what it leaves out. Where the answer is known as a formula, there is a method
//! for it, so that the error of a numerical method can be measured.

use crate::ode::rk4_step;
use crate::rootfinding::brent;
use crate::structure::patterns::split_mix;
use std::f64::consts::TAU;

/// Acceleration of a falling body on Earth, in m/s².
pub const GRAVITY: f64 = 9.81;

/// A body on an elliptic orbit around the Sun, without the pull of other planets. Lengths are in
/// units of the long half axis.
///
/// A body is fast near the Sun and slow far away. Kepler's equation `M = E - e·sin(E)` ties the
/// time to the place: `M` is the share of the orbit time that has passed, times 2π, and `E` is an
/// angle from the center of the ellipse. It cannot be solved for `E` with a formula.
#[derive(Clone, Copy, Debug)]
pub struct Orbit {
    /// From 0 for a circle to almost 1 for a long ellipse.
    pub eccentricity: f64,
}

impl Orbit {
    /// E - e·sin(E) - M, which is zero at the right angle.
    #[must_use]
    pub fn miss(&self, mean: f64, angle: f64) -> f64 {
        angle - self.eccentricity * angle.sin() - mean
    }

    /// How fast [`Orbit::miss`] grows with the angle.
    #[must_use]
    pub fn miss_slope(&self, angle: f64) -> f64 {
        1.0 - self.eccentricity * angle.cos()
    }

    /// Place on the orbit for an angle. The Sun is at (0, 0) and the closest point on the right.
    #[must_use]
    pub fn position(&self, angle: f64) -> [f64; 2] {
        let e = self.eccentricity;
        [angle.cos() - e, (1.0 - e * e).sqrt() * angle.sin()]
    }
}

/// A throw at a target, with drag that grows with the square of the speed. Spin and wind are left
/// out.
#[derive(Clone, Copy, Debug)]
pub struct Shot {
    /// Speed at the start, in m/s.
    pub speed: f64,
    /// Distance of the target along the ground, in m.
    pub distance: f64,
    /// Height of the target above the hand, in m.
    pub rise: f64,
    /// Drag per meter, ρ·c·A / (2·m), in 1/m. About 0.022 for a basketball.
    pub drag: f64,
}

impl Shot {
    /// Path of the ball until it is above or below the target, as [x, height above the hand].
    /// `angle` is in radians above the ground, below 90 degrees.
    ///
    /// The path is followed along x, so that every angle takes the same number of steps and the
    /// result changes smoothly with the angle.
    #[must_use]
    pub fn path(&self, angle: f64, steps: usize) -> Vec<[f64; 2]> {
        // y is [height, speed along x, speed upwards].
        let fly = |_x: f64, y: &[f64]| {
            let [_, along, up] = [y[0], y[1], y[2]];
            let speed = along.hypot(up);
            let slow = self.drag * speed;
            vec![up / along, -slow, -(GRAVITY + slow * up) / along]
        };
        let mut state = [0.0, self.speed * angle.cos(), self.speed * angle.sin()];
        let step = self.distance / steps as f64;
        let mut path = vec![[0.0, 0.0]];
        for i in 0..steps {
            rk4_step(fly, i as f64 * step, &mut state, step);
            path.push([(i + 1) as f64 * step, state[0]]);
        }
        path
    }

    /// How far above the target the ball passes, in m. Negative if it passes below.
    #[must_use]
    pub fn miss(&self, angle: f64) -> f64 {
        self.path(angle, 100).last().map_or(0.0, |end| end[1]) - self.rise
    }
}

/// An air pump that is pushed so quickly that no heat escapes, with a closed outlet and without
/// friction. The air outside pushes along.
#[derive(Clone, Copy, Debug)]
pub struct Pump {
    /// Area of the piston, in m².
    pub area: f64,
    /// Length of the air column at the start, in m.
    pub length: f64,
}

impl Pump {
    /// Pressure of the air outside, in Pa.
    pub const OUTSIDE: f64 = 101_325.0;
    /// Heat capacity ratio of air.
    pub const GAMMA: f64 = 1.4;

    /// Force of the hand after the piston has moved by `x`, in N.
    #[must_use]
    pub fn force(&self, x: f64) -> f64 {
        let pressure = (self.length / (self.length - x)).powf(Self::GAMMA);
        Self::OUTSIDE * self.area * (pressure - 1.0)
    }

    /// Work of the hand up to `x`, in J, from the formula.
    #[must_use]
    pub fn work(&self, x: f64) -> f64 {
        let squeeze = (self.length / (self.length - x)).powf(Self::GAMMA - 1.0);
        let gas = self.length * (squeeze - 1.0) / (Self::GAMMA - 1.0);
        Self::OUTSIDE * self.area * (gas - x)
    }
}

/// A cable that hangs between two masts of the same height. It does not stretch.
#[derive(Clone, Copy, Debug)]
pub struct Cable {
    /// Distance of the masts, in m.
    pub span: f64,
    /// Pull at the lowest point divided by the weight per meter, in m. Small for a slack cable.
    pub tightness: f64,
}

impl Cable {
    /// The cable whose lowest point is `sag` meters below the masts. There is no formula for its
    /// tightness, so [`brent`] looks for it.
    ///
    /// # Panics
    ///
    /// Panics if `span` or `sag` is not positive.
    #[must_use]
    pub fn with_sag(span: f64, sag: f64) -> Self {
        assert!(span > 0.0 && sag > 0.0, "a cable needs a span and a sag");
        // A parabola with this sag is a bit less tight, and the sag itself is more than enough to add.
        let parabola = span * span / (8.0 * sag);
        let too_deep = |tightness| Self { span, tightness }.height(span / 2.0) - sag;
        let tightness = brent(too_deep, parabola, parabola + sag, 0.0, 100).x;
        Self { span, tightness }
    }

    /// Height above the lowest point, at the distance `x` from the middle.
    #[must_use]
    pub fn height(&self, x: f64) -> f64 {
        self.tightness * ((x / self.tightness).cosh() - 1.0)
    }

    /// Length of cable per meter of ground at `x`: √(1 + slope²).
    #[must_use]
    pub fn stretch(&self, x: f64) -> f64 {
        (x / self.tightness).sinh().hypot(1.0)
    }

    /// Length of the whole cable, from the formula.
    #[must_use]
    pub fn length(&self) -> f64 {
        2.0 * self.tightness * (self.span / (2.0 * self.tightness)).sinh()
    }
}

/// An ellipse. There is no formula with ordinary functions for the way around it.
#[derive(Clone, Copy, Debug)]
pub struct Ellipse {
    /// Half axis along x.
    pub a: f64,
    /// Half axis along y.
    pub b: f64,
}

impl Ellipse {
    /// Place at an angle, `[a·cos, b·sin]`.
    #[must_use]
    pub fn position(&self, angle: f64) -> [f64; 2] {
        [self.a * angle.cos(), self.b * angle.sin()]
    }

    /// Way per radian at an angle.
    #[must_use]
    pub fn stretch(&self, angle: f64) -> f64 {
        (self.a * angle.sin()).hypot(self.b * angle.cos())
    }
}

/// A sprint: the runner starts at rest and gets close to the top speed.
#[derive(Clone, Copy, Debug)]
pub struct Sprint {
    /// Top speed, in m/s.
    pub top_speed: f64,
    /// Time until 63 % of the top speed are reached, in s.
    pub rise_time: f64,
}

impl Sprint {
    /// Way from the start after the time `t`, in m.
    #[must_use]
    pub fn position(&self, t: f64) -> f64 {
        self.top_speed * (t + self.rise_time * (-t / self.rise_time).exp_m1())
    }

    /// Speed after the time `t`, in m/s.
    #[must_use]
    pub fn speed(&self, t: f64) -> f64 {
        -self.top_speed * (-t / self.rise_time).exp_m1()
    }
}

/// `n` random errors with a normal distribution around 0 (Box-Muller method). `spread` is the
/// standard deviation. The same `seed` gives the same errors.
///
/// Reference: G. E. P. Box and M. E. Muller, "A Note on the Generation of Random Normal Deviates",
/// Annals of Mathematical Statistics 29(2), 1958, <https://doi.org/10.1214/aoms/1177706645>.
#[must_use]
pub fn errors(n: usize, spread: f64, seed: u64) -> Vec<f64> {
    let mut state = seed;
    (0..n)
        .map(|_| {
            let size = (-2.0 * (1.0 - split_mix(&mut state)).ln()).sqrt();
            spread * size * (TAU * split_mix(&mut state)).cos()
        })
        .collect()
}

/// Something that changes with time: y' = f(t, y).
pub trait Change {
    /// State at time 0.
    fn start(&self) -> Vec<f64>;
    /// How fast each number of the state changes.
    fn rate(&self, t: f64, y: &[f64]) -> Vec<f64>;
    /// The state from a formula, if there is one.
    fn exact(&self, _t: f64) -> Option<Vec<f64>> {
        None
    }
}

/// A cup of coffee that cools, and a thermometer in it. The state is [coffee, thermometer] in °C.
///
/// Both follow Newton's law of cooling: the rate is the difference to the surroundings divided by a
/// time constant. The thermometer is too small to cool the coffee. Its time constant is much
/// shorter, which makes the problem stiff.
#[derive(Clone, Copy, Debug)]
pub struct Cooling {
    /// Temperature of the coffee at the start, in °C.
    pub hot: f64,
    /// Temperature of the room and, at the start, of the thermometer, in °C.
    pub room: f64,
    /// Time constant of the cup, in s.
    pub cup: f64,
    /// Time constant of the thermometer, in s. It differs from the one of the cup.
    pub thermometer: f64,
}

impl Change for Cooling {
    fn start(&self) -> Vec<f64> {
        vec![self.hot, self.room]
    }

    fn rate(&self, _t: f64, y: &[f64]) -> Vec<f64> {
        vec![
            (self.room - y[0]) / self.cup,
            (y[0] - y[1]) / self.thermometer,
        ]
    }

    fn exact(&self, t: f64) -> Option<Vec<f64>> {
        let above = self.hot - self.room;
        let slow = (-t / self.cup).exp();
        let fast = (-t / self.thermometer).exp();
        let follow = self.cup / (self.cup - self.thermometer);
        Some(vec![
            self.room + above * slow,
            self.room + above * follow * (slow - fast),
        ])
    }
}

/// Hares and the lynxes that eat them (Lotka-Volterra model). The state is [hares, lynxes].
///
/// Hares grow without limit if there are no lynxes, and nothing else than the two matters. Without
/// numerical errors, the numbers return to where they started, again and again.
#[derive(Clone, Copy, Debug)]
pub struct HaresAndLynxes {
    /// Growth of the hares per time.
    pub births: f64,
    /// Share of the hares that one lynx eats per time.
    pub hunting: f64,
    /// Share of the lynxes that starve per time without hares.
    pub deaths: f64,
    /// Growth of the lynxes per hare and time.
    pub feeding: f64,
    /// Hares and lynxes at the start.
    pub start: [f64; 2],
}

impl HaresAndLynxes {
    /// A number that stays the same on the exact path. It is smallest at the resting point.
    #[must_use]
    pub fn constant(&self, y: &[f64]) -> f64 {
        self.feeding * y[0] - self.deaths * y[0].ln() + self.hunting * y[1]
            - self.births * y[1].ln()
    }
}

impl Change for HaresAndLynxes {
    fn start(&self) -> Vec<f64> {
        self.start.to_vec()
    }

    fn rate(&self, _t: f64, y: &[f64]) -> Vec<f64> {
        vec![
            y[0] * (self.births - self.hunting * y[1]),
            y[1] * (self.feeding * y[0] - self.deaths),
        ]
    }
}

/// A weight on a light rod without friction. The state is [angle, angular speed]. The angle is in
/// radians, 0 when it hangs down.
#[derive(Clone, Copy, Debug)]
pub struct Pendulum {
    /// Length of the rod, in m.
    pub length: f64,
    /// Angle at the start, in radians.
    pub angle: f64,
}

impl Pendulum {
    /// Energy per mass, in J/kg. Zero at rest at the bottom. It stays the same on the exact path.
    #[must_use]
    pub fn energy(&self, y: &[f64]) -> f64 {
        0.5 * (self.length * y[1]).powi(2) + GRAVITY * self.length * (1.0 - y[0].cos())
    }
}

impl Change for Pendulum {
    fn start(&self) -> Vec<f64> {
        vec![self.angle, 0.0]
    }

    fn rate(&self, _t: f64, y: &[f64]) -> Vec<f64> {
        vec![y[1], -GRAVITY / self.length * y[0].sin()]
    }
}

/// An illness that makes immune (SIR model of Kermack and McKendrick). The state is [healthy, ill,
/// recovered], as shares of all people.
///
/// Everybody meets everybody, nobody is born or dies, and nobody changes the behavior.
///
/// Reference: W. O. Kermack and A. G. McKendrick, "A Contribution to the Mathematical Theory of
/// Epidemics", Proceedings of the Royal Society A 115, 1927, <https://doi.org/10.1098/rspa.1927.0118>.
#[derive(Clone, Copy, Debug)]
pub struct Epidemic {
    /// How many people one ill person infects as long as nobody is immune.
    pub infected_by_one: f64,
    /// How long a person is infectious on average, in days.
    pub ill_days: f64,
    /// Share of the people who are ill at the start.
    pub first: f64,
}

impl Change for Epidemic {
    fn start(&self) -> Vec<f64> {
        vec![1.0 - self.first, self.first, 0.0]
    }

    fn rate(&self, _t: f64, y: &[f64]) -> Vec<f64> {
        let recover = y[1] / self.ill_days;
        let infect = self.infected_by_one * y[0] * recover;
        vec![-infect, infect - recover, recover]
    }
}
