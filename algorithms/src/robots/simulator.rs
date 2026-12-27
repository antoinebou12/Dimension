//! The loop inside of a robot simulator: motors, friction, stops, and small steps of time.
//!
//! A simulator repeats the same few things about a thousand times per second. A controller compares
//! the joints with where they should be and asks the motors for a torque ([`Servo`]). Forward
//! dynamics turns the torques into accelerations. The accelerations change the speeds, and the new
//! speeds move the joints ([`Simulator::step`]). For `n` joints, a step costs O(n²), because
//! friction and stops at one joint are felt at all others.
//!
//! What is left out: the bodies never touch each other or the ground, and they never bend.
//!
//! Sources:
//! - R. Featherstone, "Rigid Body Dynamics Algorithms", 2008, for the dynamics.
//! - E. Todorov, T. Erez and Y. Tassa, "MuJoCo: A physics engine for model-based control", 2012,
//!   for damping at the end of the step, and friction and stops as limited pushes.

use super::dynamics::Mechanism;
use super::urdf::{Joint, Robot};

/// A motor with a controller that pulls its joint to a wanted position, like a spring.
///
/// This is a PD controller: P for the distance to the goal, D for the speed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Servo {
    /// Torque for each radian of error.
    pub stiffness: f64,
    /// Torque against each rad/s of speed.
    pub damping: f64,
    /// The largest torque of the motor.
    pub strength: f64,
    /// The largest speed of the motor.
    pub fastest: f64,
}

impl Servo {
    /// Takes the limits of the motor from the file.
    #[must_use]
    pub fn new(joint: &Joint, stiffness: f64, damping: f64) -> Self {
        Self {
            stiffness,
            damping,
            strength: joint.effort,
            fastest: joint.velocity,
        }
    }

    /// The torque that the motor gives. `extra` is added to what the spring asks for.
    ///
    /// A motor gets weak close to its largest speed: from 90% on, its torque in the direction of
    /// the motion falls to 0. It can always brake.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::robots::simulator::Servo;
    ///
    /// let servo = Servo { stiffness: 50.0, damping: 5.0, strength: 20.0, fastest: 3.0 };
    /// assert_eq!(servo.torque(0.1, 0.0, 0.0, 0.0), 5.0);
    /// // Far away from its goal, the motor gives all that it has.
    /// assert_eq!(servo.torque(2.0, 0.0, 0.0, 0.0), 20.0);
    /// ```
    #[must_use]
    pub fn torque(&self, wanted: f64, position: f64, speed: f64, extra: f64) -> f64 {
        let asked = self.stiffness * (wanted - position) - self.damping * speed + extra;
        let part = if asked * speed > 0.0 {
            10.0 * (1.0 - speed.abs() / self.fastest)
        } else {
            1.0
        };
        if part <= 0.0 {
            return 0.0;
        }
        let most = self.strength * part.min(1.0);
        asked.clamp(-most, most)
    }
}

/// How fast a joint may come back if it has passed its stop, in rad/s or m/s.
const WAY_BACK: f64 = 0.5;
/// How often friction and stops are adjusted to each other in a step.
const ROUNDS: usize = 100;

/// A robot in motion.
#[derive(Debug, Clone)]
pub struct Simulator {
    /// Bodies and joints.
    pub mechanism: Mechanism,
    /// Position of each joint that moves.
    pub positions: Vec<f64>,
    /// Speed of each joint.
    pub speeds: Vec<f64>,
    /// Accelerations of the last step, after friction and stops.
    pub accelerations: Vec<f64>,
    /// Torque of dry friction and stops in the last step.
    pub held: Vec<f64>,
    /// Torque against each unit of speed.
    pub damping: Vec<f64>,
    /// Torque that dry friction can hold.
    pub friction: Vec<f64>,
    /// Inertia of the motors, felt through their gears.
    ///
    /// A gear that slows a motor down by a factor of 100 makes its small rotor feel 10,000 times
    /// as heavy. URDF has no place for this number, so it starts with 0.
    pub rotor: Vec<f64>,
    /// First and last position of each joint.
    pub stops: Vec<[f64; 2]>,
    // Reused in each step.
    pushes: Vec<f64>,
    answers: Vec<f64>,
}

impl Simulator {
    /// The robot at rest, with all joints at 0 or at their stop next to it.
    ///
    /// # Errors
    ///
    /// [`NoMass`](super::dynamics::NoMass) if a joint moves a link without a mass.
    pub fn new(robot: &Robot) -> Result<Self, super::dynamics::NoMass> {
        let mechanism = Mechanism::new(robot)?;
        let n = mechanism.joints();
        let of_joints = |value: fn(&Joint) -> f64| robot.moving().map(value).collect();
        let stops: Vec<_> = robot.moving().map(|j| [j.lower, j.upper]).collect();
        Ok(Self {
            mechanism,
            positions: stops
                .iter()
                .map(|&[low, high]| 0.0_f64.clamp(low, high))
                .collect(),
            speeds: vec![0.0; n],
            accelerations: vec![0.0; n],
            held: vec![0.0; n],
            damping: of_joints(|joint| joint.damping),
            friction: of_joints(|joint| joint.friction),
            rotor: vec![0.0; n],
            stops,
            pushes: vec![0.0; n],
            answers: vec![0.0; n * n],
        })
    }

    /// Moves everything ahead by `dt` seconds, while the motors push with `torques`.
    ///
    /// First come the new speeds, and then the joints move with them. The other way around, a
    /// pendulum would gain energy with every swing.
    ///
    /// # Panics
    ///
    /// If there is not one torque for each joint.
    pub fn step(&mut self, torques: &[f64], dt: f64) {
        let n = self.positions.len();
        for i in 0..n {
            // Damping belongs to the speed at the end of the step, which is speed + dt · a. The
            // part with the unknown a acts like more inertia. So damping can never overshoot.
            self.mechanism.extra[i] = self.rotor[i] + dt * self.damping[i];
            self.pushes[i] = torques[i] - self.damping[i] * self.speeds[i];
        }
        self.mechanism.accelerations(
            &self.positions,
            &self.speeds,
            &self.pushes,
            &mut self.accelerations,
        );
        for (speed, acceleration) in self.speeds.iter_mut().zip(&self.accelerations) {
            *speed += dt * acceleration;
        }
        self.hold(dt);
        for (position, speed) in self.positions.iter_mut().zip(&self.speeds) {
            *position += dt * speed;
        }
    }

    /// Lets friction and stops change the new speeds.
    ///
    /// Dry friction gives any torque up to its limit, just enough to stop the joint. A stop pushes
    /// only back, and only as much as it takes to end the step at the stop. A push at one joint
    /// speeds up the others too. So all of them are adjusted in turns, a few times, until nothing
    /// changes anymore.
    fn hold(&mut self, dt: f64) {
        let n = self.speeds.len();
        let free = |i: usize| {
            let end = self.positions[i] + dt * self.speeds[i];
            self.friction[i] <= 0.0 && end >= self.stops[i][0] && end <= self.stops[i][1]
        };
        self.held.fill(0.0);
        if (0..n).all(free) {
            return;
        }
        for i in 0..n {
            let answer = &mut self.answers[i * n..][..n];
            self.mechanism.answer_to_push(i, answer);
        }
        // Pushes of friction and of the stops, as torque times time.
        self.pushes.fill(0.0);
        for _ in 0..ROUNDS {
            let mut largest: f64 = 0.0;
            for i in 0..n {
                let answer = &self.answers[i * n..][..n];
                let gives_way = answer[i];
                let most = self.friction[i] * dt;
                let rubbed = (self.pushes[i] - self.speeds[i] / gives_way).clamp(-most, most);
                let mut change = rubbed - self.pushes[i];
                self.pushes[i] = rubbed;

                let speed = self.speeds[i] + change * gives_way;
                let [low, high] = self.stops[i].map(|stop| (stop - self.positions[i]) / dt);
                let (low, high) = (low.min(WAY_BACK), high.max(-WAY_BACK));
                // What the stop gives now, plus what is missing. It can give less than before.
                let before = self.held[i];
                let without = speed - before * gives_way;
                self.held[i] = (without.clamp(low, high) - without) / gives_way;
                change += self.held[i] - before;

                for (speed, answer) in self.speeds.iter_mut().zip(answer) {
                    *speed += change * answer;
                }
                largest = largest.max((change * gives_way).abs());
            }
            if largest < 1e-10 {
                break;
            }
        }
        for (held, push) in self.held.iter_mut().zip(&self.pushes) {
            *held = (*held + push) / dt;
        }
        for i in 0..n {
            let answers = (0..n).map(|j| self.answers[j * n + i] * self.held[j]);
            self.accelerations[i] += answers.sum::<f64>();
        }
    }
}
