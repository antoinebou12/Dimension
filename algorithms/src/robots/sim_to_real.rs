//! Why a real robot moves differently from its model, and what to do about it.
//!
//! A model never has quite the right masses, friction and delays ([`Traits`]). There are two
//! answers. The first one is to measure: let the real robot do a test motion, and change the model
//! until it moves in the same way. [`Fit`] does this with least squares after Levenberg and
//! Marquardt, and one round costs one motion for each unknown and a few more. The second answer is
//! to give up on one exact model, and to choose a controller that works for many different ones
//! ([`Trial::practice`]). This is called domain randomization.
//!
//! Sources:
//! - C. Atkeson, C. An and J. Hollerbach, "Estimation of Inertial Parameters of Manipulator Loads
//!   and Links", 1986, for the masses from a test motion.
//! - J. Nocedal and S. Wright, "Numerical Optimization", 2006, section 10.3, for the least squares.
//! - X. B. Peng, M. Andrychowicz, W. Zaremba and P. Abbeel, "Sim-to-Real Transfer of Robotic
//!   Control with Dynamics Randomization", 2018.

use super::simulator::{Servo, Simulator};
use super::urdf::{Inertial, Robot};
use crate::linear::solve_in_place;
use crate::more_statistic::Pcg32;

/// What the description of a robot does not tell, or not exactly.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Traits {
    /// Mass of the thing in the hand, in kg.
    pub load: f64,
    /// Dry friction in all joints, compared to the description.
    pub friction: f64,
    /// Time in s from the sensors to the motors.
    pub delay: f64,
}

impl Traits {
    /// Loads, frictions and delays that a robot of this size may have.
    pub const RANGE: [[f64; 3]; 2] = [[0.0, 0.0, 0.0], [2.0, 6.0, 0.04]];

    /// The three numbers as a list, for [`Fit`].
    #[must_use]
    pub fn from_list([load, friction, delay]: [f64; 3]) -> Self {
        Self {
            load,
            friction,
            delay,
        }
    }

    /// Another robot of the same kind. A `spread` of 0 returns `self`, and 1 uses all of
    /// [`RANGE`](Self::RANGE).
    #[must_use]
    pub fn random(self, spread: f64, random: &mut Pcg32) -> Self {
        let own = [self.load, self.friction, self.delay];
        Self::from_list(std::array::from_fn(|i| {
            let [low, high] = [Self::RANGE[0][i], Self::RANGE[1][i]];
            own[i] + spread * (low + (high - low) * random.unit() - own[i])
        }))
    }
}

/// A test motion: where each joint should be at each moment.
///
/// The controllers know the masses of the empty robot and hold them against gravity. They do not
/// know the load.
#[derive(Debug, Clone)]
pub struct Trial {
    robot: Robot,
    hand: usize,
    /// One controller for each joint.
    pub servos: Vec<Servo>,
    /// Inertia of the motors. See [`Simulator::rotor`].
    pub rotor: f64,
    /// Size of a step in s.
    pub dt: f64,
    /// Number of steps.
    pub steps: usize,
}

impl Trial {
    /// Prepares a motion of `steps` steps for a robot that carries things with the link `hand`.
    ///
    /// # Errors
    ///
    /// A sentence, if there is no such link, or if a joint moves nothing.
    pub fn new(robot: &Robot, hand: &str, dt: f64, steps: usize) -> Result<Self, String> {
        let link = robot.links.iter().position(|link| link.name == hand);
        Simulator::new(robot).map_err(|error| error.to_string())?;
        let mut trial = Self {
            robot: robot.clone(),
            hand: link.ok_or_else(|| format!("there is no link {hand}"))?,
            servos: robot.moving().map(|j| Servo::new(j, 0.0, 0.0)).collect(),
            rotor: 0.05,
            dt,
            steps,
        };
        trial.tune(30.0);
        Ok(trial)
    }

    /// Changes all controllers. The joint with the weakest motor gets this stiffness in N·m/rad,
    /// and a motor that is twice as strong gets twice as much.
    ///
    /// The damping grows with the square root, so that a stiff joint swings about as long after a
    /// push as a soft one, only faster.
    pub fn tune(&mut self, stiffness: f64) {
        let strengths = self.servos.iter().map(|servo| servo.strength);
        let weakest = strengths.fold(f64::INFINITY, f64::min);
        for servo in &mut self.servos {
            let share = if servo.strength.is_finite() {
                servo.strength / weakest
            } else {
                1.0
            };
            servo.stiffness = stiffness * share;
            servo.damping = 0.4 * servo.stiffness.sqrt();
        }
    }

    /// Where joint `i` should be at a time: slow and fast swings, so that all traits show up.
    #[must_use]
    pub fn wanted(joint: usize, time: f64) -> f64 {
        let own = 1.0 + 0.3 * joint as f64;
        let slow = 0.4 * (1.0 - (2.0 * own * time).cos());
        let fast = 0.15 * (3.5 * own * time).sin() * (1.0 - (-2.0 * time).exp());
        if joint.is_multiple_of(2) {
            slow + fast
        } else {
            0.9 * slow - fast
        }
    }

    /// Lets a robot with these traits do the motion. Returns the positions of all joints, step
    /// after step, with the start as the first ones.
    #[must_use]
    pub fn run(&self, traits: &Traits) -> Vec<f64> {
        let n = self.servos.len();
        let mut robot = self.robot.clone();
        if traits.load > 0.0 {
            robot.links[self.hand].hold(traits.load);
        }
        // Both have the same joints as in `new`, where they were fine.
        let made = Simulator::new(&robot).and_then(|s| Ok((s, Simulator::new(&self.robot)?)));
        let Ok((mut simulator, empty)) = made else {
            return Vec::new();
        };
        let mut model = empty.mechanism;
        simulator.rotor.fill(self.rotor);
        for friction in &mut simulator.friction {
            *friction *= traits.friction;
        }
        let mut positions = simulator.positions.clone();
        let mut speeds = simulator.speeds.clone();
        positions.reserve(n * self.steps);
        speeds.reserve(n * self.steps);
        let (mut torques, mut gravity) = (vec![0.0; n], vec![0.0; n]);
        let (mut seen, mut seen_speeds) = (vec![0.0; n], vec![0.0; n]);
        let still = vec![0.0; n];
        for step in 0..self.steps {
            // The controller sees the robot as it was a moment ago, between two steps.
            let past = (step as f64 - traits.delay / self.dt).max(0.0);
            let (before, part) = (past as usize, past.fract());
            let after = (before + 1).min(step);
            for i in 0..n {
                let between =
                    |all: &[f64]| all[before * n + i] * (1.0 - part) + all[after * n + i] * part;
                (seen[i], seen_speeds[i]) = (between(&positions), between(&speeds));
            }
            model.torques(&seen, &still, &still, &mut gravity);
            for (i, servo) in self.servos.iter().enumerate() {
                let wanted = Self::wanted(i, step as f64 * self.dt);
                torques[i] = servo.torque(wanted, seen[i], seen_speeds[i], gravity[i]);
            }
            simulator.step(&torques, self.dt);
            positions.extend_from_slice(&simulator.positions);
            speeds.extend_from_slice(&simulator.speeds);
        }
        positions
    }

    /// Typical distance (root mean square) of the joints from where they should be, in radians.
    #[must_use]
    pub fn miss(&self, traits: &Traits) -> f64 {
        let n = self.servos.len();
        let positions = self.run(traits);
        let squares = positions.iter().enumerate().map(|(k, position)| {
            let time = (k / n) as f64 * self.dt;
            (position - Self::wanted(k % n, time)).powi(2)
        });
        (squares.sum::<f64>() / positions.len().max(1) as f64).sqrt()
    }

    /// Practice in simulation: tries each stiffness on all robots, and returns the one with the
    /// smallest average miss. For one stiffness and one robot, this costs one motion.
    ///
    /// With a single robot, the result fits that robot and maybe no other one. With many random
    /// robots, it has to work for all of them.
    #[must_use]
    pub fn practice(&self, choices: &[f64], robots: &[Traits]) -> Option<f64> {
        let average = |stiffness: f64| {
            let mut trial = self.clone();
            trial.tune(stiffness);
            robots.iter().map(|traits| trial.miss(traits)).sum::<f64>()
        };
        let results = choices
            .iter()
            .map(|&stiffness| (average(stiffness), stiffness));
        let best = results.min_by(|a, b| a.0.total_cmp(&b.0));
        best.map(|(_, stiffness)| stiffness)
    }
}

impl super::urdf::Link {
    /// Puts a small ball of this mass into the hand, at the center of mass of the link.
    fn hold(&mut self, load: f64) {
        let (radius, link) = (0.03_f64, self.inertial);
        let ball = 0.4 * load * radius * radius;
        let old = link.unwrap_or(Inertial {
            origin: super::pose::Pose::IDENTITY,
            mass: 0.0,
            moments: [[0.0; 3]; 3],
        });
        let mut moments = old.moments;
        for (i, row) in moments.iter_mut().enumerate() {
            row[i] += ball;
        }
        self.inertial = Some(Inertial {
            mass: old.mass + load,
            moments,
            ..old
        });
    }
}

/// A search for the unknown numbers of a model, so that it repeats a measurement.
///
/// # Examples
///
/// ```
/// use algorithms::robots::sim_to_real::Fit;
///
/// // How high is a throw at each time? Unknown are the first speed and the gravity.
/// let height = |&[speed, gravity]: &[f64; 2]| -> Vec<f64> {
///     (0..10).map(|i| 0.1 * f64::from(i)).map(|t| speed * t - 0.5 * gravity * t * t).collect()
/// };
/// let measured = height(&[4.0, 1.62]);
/// let mut fit = Fit::new([1.0, 9.81], [[0.0; 2], [20.0; 2]], &measured, &height);
/// while fit.improve(&measured, &height) {}
/// // It was on the moon.
/// assert!((fit.guess[1] - 1.62).abs() < 1e-6);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Fit<const N: usize> {
    /// The best numbers so far.
    pub guess: [f64; N],
    /// Typical difference (root mean square) between the model and the measurement.
    pub error: f64,
    /// The smallest and the largest numbers that are allowed.
    pub range: [[f64; N]; 2],
    /// Large values lead to small and safe changes.
    caution: f64,
    values: Vec<f64>,
}

impl<const N: usize> Fit<N> {
    /// Starts at a guess.
    pub fn new(
        guess: [f64; N],
        range: [[f64; N]; 2],
        measured: &[f64],
        model: &impl Fn(&[f64; N]) -> Vec<f64>,
    ) -> Self {
        let values = model(&guess);
        Self {
            guess,
            error: typical_difference(&values, measured),
            range,
            caution: 1e-3,
            values,
        }
    }

    /// One round: finds how each number changes the outcome, and changes all of them together.
    ///
    /// Returns `false` if no change helps anymore.
    pub fn improve(&mut self, measured: &[f64], model: &impl Fn(&[f64; N]) -> Vec<f64>) -> bool {
        // Slopes: change one number by a thousandth of its range and look what happens.
        let nudges: [f64; N] = std::array::from_fn(|i| {
            let whole = self.range[1][i] - self.range[0][i];
            // At the upper end, go down.
            let up = self.guess[i] + 1e-3 * whole <= self.range[1][i];
            if up { 1e-3 * whole } else { -1e-3 * whole }
        });
        let slopes: [Vec<f64>; N] = std::array::from_fn(|i| {
            let mut other = self.guess;
            other[i] += nudges[i];
            let changed = model(&other);
            let pairs = changed.iter().zip(&self.values);
            pairs.map(|(b, a)| (b - a) / nudges[i]).collect()
        });
        let missing = || measured.iter().zip(&self.values).map(|(m, v)| m - v);
        let mut square = [[0.0; N]; N];
        let mut pull = [0.0; N];
        for i in 0..N {
            for j in 0..N {
                square[i][j] = slopes[i].iter().zip(&slopes[j]).map(|(a, b)| a * b).sum();
            }
            pull[i] = slopes[i].iter().zip(missing()).map(|(a, b)| a * b).sum();
        }
        // The straight line that fits best tells the change. If it was too bold, try a smaller one.
        while self.caution < 1e9 {
            let mut change = pull;
            let mut matrix: Vec<f64> = square.iter().flatten().copied().collect();
            for i in 0..N {
                matrix[i * N + i] += self.caution * square[i][i] + 1e-12;
            }
            if solve_in_place(&mut matrix, &mut change).is_err() {
                return false;
            }
            let guess: [f64; N] = std::array::from_fn(|i| {
                (self.guess[i] + change[i]).clamp(self.range[0][i], self.range[1][i])
            });
            let values = model(&guess);
            let error = typical_difference(&values, measured);
            if error < self.error {
                let enough = error > 0.999_9 * self.error;
                self.caution = (0.1 * self.caution).max(1e-9);
                (self.guess, self.values, self.error) = (guess, values, error);
                return !enough;
            }
            self.caution *= 10.0;
        }
        false
    }

    /// What the model gives with the best numbers so far.
    #[must_use]
    pub fn values(&self) -> &[f64] {
        &self.values
    }
}

fn typical_difference(a: &[f64], b: &[f64]) -> f64 {
    let squares = a.iter().zip(b).map(|(a, b)| (a - b).powi(2));
    (squares.sum::<f64>() / a.len().max(1) as f64).sqrt()
}
