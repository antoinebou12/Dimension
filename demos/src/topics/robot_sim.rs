//! Bindings of `algorithms::robots::simulator` and `sim_to_real` for the page about simulators.

use algorithms::more_statistic::Pcg32;
use algorithms::robots::dynamics::Mechanism;
use algorithms::robots::models;
use algorithms::robots::sim_to_real::{Fit, Traits, Trial};
use algorithms::robots::simulator::{Servo, Simulator};
use algorithms::robots::urdf::Robot;
use wasm_bindgen::prelude::*;

/// Inertia of each motor, felt through its gears, in kg·m².
const ROTOR: f64 = 0.05;

fn arm() -> Result<Robot, String> {
    Robot::read(models::ARM).map_err(|problems| problems[0].to_string())
}

/// An arm in a simulator that goes on in single steps, with all numbers of each step.
#[wasm_bindgen]
pub struct ArmLoop {
    simulator: Simulator,
    /// What the controller knows about the masses.
    model: Mechanism,
    servos: Vec<Servo>,
    dt: f64,
    helped: bool,
    wanted: Vec<f64>,
    given: f64,
    heat: f64,
    start: f64,
}

#[wasm_bindgen]
impl ArmLoop {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Result<Self, String> {
        let robot = arm()?;
        let mut simulator = Simulator::new(&robot).map_err(|e| e.to_string())?;
        simulator.rotor.fill(ROTOR);
        let mut arm = Self {
            model: simulator.mechanism.clone(),
            servos: robot.moving().map(|j| Servo::new(j, 0.0, 0.0)).collect(),
            wanted: vec![0.0; simulator.positions.len()],
            simulator,
            dt: 0.002,
            helped: true,
            given: 0.0,
            heat: 0.0,
            start: 0.0,
        };
        arm.start = arm.energy();
        Ok(arm)
    }

    /// Changes the controller, the step of time, and whether the motors hold the weight of the arm.
    #[wasm_bindgen(js_name = setLoop)]
    pub fn set_loop(&mut self, stiffness: f64, damping: f64, dt: f64, helped: bool) {
        for servo in &mut self.servos {
            servo.stiffness = stiffness.clamp(0.0, 1000.0);
            servo.damping = damping.clamp(0.0, 100.0);
        }
        self.dt = dt.clamp(1e-4, 0.05);
        self.helped = helped;
    }

    /// Changes where the joints should be.
    #[wasm_bindgen(js_name = setWanted)]
    pub fn set_wanted(&mut self, wanted: &[f64]) -> Result<(), String> {
        if wanted.len() != self.wanted.len() || !wanted.iter().all(|x| x.is_finite()) {
            return Err(format!("there must be {} angles", self.wanted.len()));
        }
        self.wanted.copy_from_slice(wanted);
        Ok(())
    }

    fn energy(&mut self) -> f64 {
        let Simulator {
            mechanism,
            positions,
            speeds,
            rotor,
            ..
        } = &mut self.simulator;
        let (motion, height) = mechanism.energy(positions, speeds);
        let motors = rotor.iter().zip(speeds).map(|(i, v)| 0.5 * i * *v * *v);
        motion + height + motors.sum::<f64>()
    }

    /// Goes on by one step. Returns nine lists with one number for each joint: angles and speeds
    /// from the sensors, torques of the spring and against gravity, the torque after the limits of
    /// the motor, friction and stops, accelerations, and the new speeds and angles.
    pub fn step(&mut self) -> Vec<f64> {
        let n = self.wanted.len();
        let before = [
            self.simulator.positions.clone(),
            self.simulator.speeds.clone(),
        ];
        let [positions, speeds] = &before;
        let mut gravity = vec![0.0; n];
        if self.helped {
            let still = vec![0.0; n];
            self.model.torques(positions, &still, &still, &mut gravity);
        }
        let mut springs = Vec::with_capacity(n);
        let mut torques = Vec::with_capacity(n);
        for (i, servo) in self.servos.iter().enumerate() {
            let (wanted, at, speed) = (self.wanted[i], positions[i], speeds[i]);
            springs.push(servo.stiffness * (wanted - at) - servo.damping * speed);
            torques.push(servo.torque(wanted, at, speed, gravity[i]));
        }
        self.simulator.step(&torques, self.dt);
        let after = &self.simulator;
        let mut resistance = Vec::with_capacity(n);
        for i in 0..n {
            let mean = 0.5 * (speeds[i] + after.speeds[i]);
            // Damping acts with the speed at the end of the step.
            let against = after.held[i] - after.damping[i] * after.speeds[i];
            self.given += torques[i] * mean * self.dt;
            self.heat -= against * mean * self.dt;
            resistance.push(against);
        }
        [
            positions,
            speeds,
            &springs,
            &gravity,
            &torques,
            &resistance,
            &after.accelerations,
            &after.speeds,
            &after.positions,
        ]
        .into_iter()
        .flatten()
        .copied()
        .collect()
    }

    /// Angles of this moment.
    pub fn positions(&self) -> Vec<f64> {
        self.simulator.positions.clone()
    }

    /// Where the energy went since the start, in joules: work of the motors, change of the energy
    /// of motion and height, heat, and what is missing in this account.
    pub fn ledger(&mut self) -> Vec<f64> {
        let change = self.energy() - self.start;
        vec![
            self.given,
            change,
            self.heat,
            change + self.heat - self.given,
        ]
    }
}

/// The step of time and the length of the test motion.
const DT: f64 = 0.004;
const STEPS: usize = 750;

/// A “real” arm with a hidden load, friction and delay, and a model that should move like it.
#[wasm_bindgen]
pub struct ArmTwin {
    trial: Trial,
    real: Traits,
    measured: Vec<f64>,
    fit: Option<Fit<3>>,
}

#[wasm_bindgen]
impl ArmTwin {
    /// Each seed gives another real arm. Its sensors are wrong by up to 0.2 degrees.
    #[wasm_bindgen(constructor)]
    pub fn new(seed: u32) -> Result<Self, String> {
        let trial = Trial::new(&arm()?, "hand", DT, STEPS)?;
        let mut random = Pcg32::new(u64::from(seed));
        let described = Traits::from_list([0.0, 1.0, 0.0]);
        let real = described.random(1.0, &mut random);
        let mut measured = trial.run(&real);
        for position in &mut measured {
            *position += 0.2_f64.to_radians() * (2.0 * random.unit() - 1.0);
        }
        Ok(Self {
            trial,
            real,
            measured,
            fit: None,
        })
    }

    /// Seconds between two poses.
    #[wasm_bindgen(getter)]
    pub fn dt(&self) -> f64 {
        DT
    }

    /// Load in kg, friction compared to the file, and delay in s of the real arm.
    pub fn real(&self) -> Vec<f64> {
        vec![self.real.load, self.real.friction, self.real.delay]
    }

    /// The recorded angles of the real arm: all joints of the first moment, and so on.
    pub fn measured(&self) -> Vec<f64> {
        self.measured.clone()
    }

    /// Where the joints should be, in the same order.
    pub fn wanted(&self) -> Vec<f64> {
        let joints = self.trial.servos.len();
        let all =
            (0..self.measured.len()).map(|i| Trial::wanted(i % joints, (i / joints) as f64 * DT));
        all.collect()
    }

    /// The motion of the model with these numbers.
    pub fn play(&self, load: f64, friction: f64, delay: f64) -> Vec<f64> {
        self.trial.run(&inside([load, friction, delay]))
    }

    /// Starts a search for the numbers. Returns them with the typical error in radians.
    #[wasm_bindgen(js_name = startFit)]
    pub fn start_fit(&mut self, load: f64, friction: f64, delay: f64) -> Vec<f64> {
        let traits = inside([load, friction, delay]);
        let start = [traits.load, traits.friction, traits.delay];
        let trial = &self.trial;
        let model = |numbers: &[f64; 3]| trial.run(&Traits::from_list(*numbers));
        let fit = Fit::new(start, Traits::RANGE, &self.measured, &model);
        let state = [&fit.guess[..], &[fit.error]].concat();
        self.fit = Some(fit);
        state
    }

    /// One round of the search. Returns load, friction, delay, the typical error, and 1 if it can
    /// still get better.
    #[wasm_bindgen(js_name = improveFit)]
    pub fn improve_fit(&mut self) -> Result<Vec<f64>, String> {
        let fit = self.fit.as_mut().ok_or("the search has not started")?;
        let trial = &self.trial;
        let model = |numbers: &[f64; 3]| trial.run(&Traits::from_list(*numbers));
        let more = fit.improve(&self.measured, &model);
        Ok([&fit.guess[..], &[fit.error, f64::from(u8::from(more))]].concat())
    }
}

fn inside(numbers: [f64; 3]) -> Traits {
    let [low, high] = Traits::RANGE;
    Traits::from_list(std::array::from_fn(|i| {
        if numbers[i].is_nan() {
            low[i]
        } else {
            numbers[i].clamp(low[i], high[i])
        }
    }))
}

/// The search for a stiffness that works, on one arm or on many random ones.
#[wasm_bindgen]
pub struct ArmPractice {
    trial: Trial,
}

#[wasm_bindgen]
impl ArmPractice {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Result<Self, String> {
        Ok(Self {
            trial: Trial::new(&arm()?, "hand", DT, 500)?,
        })
    }

    /// Load, friction and delay of random arms, one after the other. With a spread of 0, all are
    /// the arm of the file.
    pub fn arms(&self, count: usize, spread: f64, seed: u32) -> Vec<f64> {
        let mut random = Pcg32::new(u64::from(seed));
        let described = Traits::from_list([0.0, 1.0, 0.0]);
        let arms =
            (0..count.min(1000)).map(|_| described.random(spread.clamp(0.0, 1.0), &mut random));
        arms.flat_map(|t| [t.load, t.friction, t.delay]).collect()
    }

    /// Typical distance in radians from the wanted motion, for one arm with this stiffness.
    pub fn miss(&mut self, stiffness: f64, load: f64, friction: f64, delay: f64) -> f64 {
        self.trial.tune(stiffness.clamp(1.0, 1000.0));
        self.trial.miss(&inside([load, friction, delay]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_numbers_of_a_step_fit_together() {
        let mut arm = ArmLoop::new().unwrap();
        arm.set_loop(80.0, 8.0, 0.002, true);
        arm.set_wanted(&[0.8, 0.7, 0.9]).unwrap();
        for _ in 0..500 {
            let all = arm.step();
            let [q, v, spring, help, torque, _, a, new_v, new_q] =
                std::array::from_fn(|k| &all[3 * k..3 * k + 3]);
            for i in 0..3 {
                assert!((v[i] + 0.002 * a[i] - new_v[i]).abs() < 1e-9);
                assert!((q[i] + 0.002 * new_v[i] - new_q[i]).abs() < 1e-12);
                let asked: f64 = spring[i] + help[i];
                assert!((asked - torque[i]).abs() < 1e-12 || asked.abs() > torque[i].abs());
            }
        }
        let [given, change, heat, missing] = arm.ledger()[..] else {
            panic!("four numbers");
        };
        // The arm starts upright, so its weight does work as well, and the motors have to brake.
        assert!(heat > 1.0, "{given} {change} {heat}");
        assert!(
            missing.abs() < 0.02 * heat,
            "{given} {change} {heat} {missing}"
        );
        assert!(arm.set_wanted(&[0.0]).is_err());
    }

    /// The largest values of all sliders of the page.
    #[test]
    fn no_setting_breaks_the_loop() {
        for stiffness in [0.0, 200.0] {
            for damping in [0.0, 20.0] {
                for dt in [0.0005, 0.02, 0.03] {
                    let mut arm = ArmLoop::new().unwrap();
                    for step in 0..1500 {
                        arm.set_loop(stiffness, damping, dt, step % 2 == 0);
                        let side = if step / 50 % 2 == 0 { 1.8 } else { -1.8 };
                        arm.set_wanted(&[side, -side, side]).unwrap();
                        let all = arm.step();
                        assert!(all.iter().all(|x| x.abs() < 1e6), "{all:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_model_becomes_the_real_arm() {
        let mut twin = ArmTwin::new(1).unwrap();
        assert!(twin.improve_fit().is_err());
        let start = twin.start_fit(0.0, 1.0, 0.0);
        let mut state = Vec::new();
        for _ in 0..15 {
            state = twin.improve_fit().unwrap();
            if state[4] == 0.0 {
                break;
            }
        }
        assert!(state[3] < 0.1 * start[3], "{start:?} {state:?}");
        for ((found, real), tolerance) in state.iter().zip(twin.real()).zip([0.02, 0.1, 0.001]) {
            assert!((found - real).abs() < tolerance, "{found} {real}");
        }
        assert_eq!(twin.measured().len(), twin.wanted().len());
        assert_eq!(twin.play(f64::NAN, 1.0, 0.0).len(), 3 * (STEPS + 1));
    }

    #[test]
    fn a_spread_of_0_repeats_the_arm_of_the_file() {
        let practice = ArmPractice::new().unwrap();
        assert_eq!(practice.arms(2, 0.0, 5), [0.0, 1.0, 0.0, 0.0, 1.0, 0.0]);
        assert_eq!(practice.arms(3, 1.0, 5).len(), 9);
    }
}
