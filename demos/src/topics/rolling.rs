//! Bindings of `algorithms::mechanics::rolling` for the page about rolling friction.

use algorithms::mechanics::friction::{Surface, stopping_distance};
use algorithms::mechanics::rolling::{Bed, Motion, Rolling, Wheel};
use wasm_bindgen::prelude::*;

use super::rough_contact::within;

const GRAVITY: f64 = 9.81;
/// Radius of the wheel in the race, in meters.
const RADIUS: f64 = 0.4;
/// Length of a step in seconds, and the number of steps between two points of a curve.
const STEP: f64 = 1e-3;
const POINT: usize = 5;
/// Longest race in seconds.
const LONGEST: f64 = 60.0;

/// A wheel and a sliding block that start together on the same ground.
#[wasm_bindgen]
pub struct RollingRace {
    wheel: Wheel,
    angle: f64,
    start: Motion,
    wheel_motion: Motion,
    does: Rolling,
    wheel_friction: f64,
    /// Place, speed and friction of the block.
    block: [f64; 3],
    steps: usize,
    /// Time, speed of the wheel, speed of its rim, and speed of the block.
    speeds: Vec<f32>,
    /// Way of a dot on the rim: distance along the ground and height above it.
    dot: Vec<f32>,
}

#[wasm_bindgen]
impl RollingRace {
    /// `shape` is `ball`, `cylinder` or `ring`. The ground is tilted by `degrees`. `resistance` is
    /// the coefficient `b / R` of the wheel, and `grip` the friction of both. They start with the same
    /// speed, and the wheel rolls from the start on or has no spin.
    #[wasm_bindgen(constructor)]
    pub fn new(
        shape: &str,
        degrees: f64,
        resistance: f64,
        grip: f64,
        speed: f64,
        rolls: bool,
    ) -> Result<Self, String> {
        let inertia = match shape {
            "ball" => Wheel::BALL,
            "cylinder" => Wheel::CYLINDER,
            "ring" => Wheel::RING,
            _ => return Err(format!("unknown shape {shape}")),
        };
        let wheel = Wheel {
            radius: RADIUS,
            inertia,
            grip: within(grip, 0.0, 2.0, "the grip")?,
            shift: RADIUS * within(resistance, 0.0, 1.0, "the rolling resistance")?,
        };
        let speed = within(speed, -20.0, 20.0, "the speed")?;
        let start = Motion {
            speed,
            spin: if rolls { speed / RADIUS } else { 0.0 },
            ..Motion::default()
        };
        let mut race = Self {
            wheel,
            angle: within(degrees, 0.0, 80.0, "the angle")?.to_radians(),
            start,
            wheel_motion: start,
            does: Rolling::Rests,
            wheel_friction: 0.0,
            block: [0.0, speed, 0.0],
            steps: 0,
            speeds: Vec::new(),
            dot: Vec::new(),
        };
        race.write();
        Ok(race)
    }

    /// Lets time pass, at most a tenth of a second.
    pub fn advance(&mut self, seconds: f64) {
        let (pull, press) = (GRAVITY * self.angle.sin(), GRAVITY * self.angle.cos());
        let ground = Surface::even(self.wheel.grip);
        for _ in 0..(seconds.clamp(0.0, 0.1) / STEP).round() as usize {
            if self.time() >= LONGEST {
                return;
            }
            (self.does, self.wheel_friction) =
                self.wheel.step(&mut self.wheel_motion, pull, press, STEP);
            let slid = ground.step([self.block[1], 0.0], [pull, 0.0], press, STEP);
            self.block[0] += 0.5 * STEP * (self.block[1] + slid.velocity[0]);
            [self.block[1], self.block[2]] = [slid.velocity[0], slid.friction[0]];
            self.steps += 1;
            if self.steps.is_multiple_of(POINT) {
                self.write();
            }
        }
    }

    fn time(&self) -> f64 {
        self.steps as f64 * STEP
    }

    /// Adds a point to both curves.
    fn write(&mut self) {
        let motion = self.wheel_motion;
        let row = [
            self.time(),
            motion.speed,
            motion.spin * RADIUS,
            self.block[1],
        ];
        self.speeds.extend(row.map(|v| v as f32));
        let (sin, cos) = motion.angle.sin_cos();
        let dot = [motion.place - RADIUS * sin, RADIUS * (1.0 - cos)];
        self.dot.extend(dot.map(|v| v as f32));
    }

    /// Time, then place, angle, speed, speed of the rim and friction of the wheel, then place, speed
    /// and friction of the block. The friction is for a mass of 1 kg, in newtons.
    pub fn state(&self) -> Vec<f64> {
        let motion = self.wheel_motion;
        let [place, speed, friction] = self.block;
        vec![
            self.time(),
            motion.place,
            motion.angle,
            motion.speed,
            motion.spin * RADIUS,
            self.wheel_friction,
            place,
            speed,
            friction,
        ]
    }

    /// `rests`, `rolls` or `slips`.
    pub fn does(&self) -> String {
        match self.does {
            Rolling::Rests => "rests",
            Rolling::Rolls => "rolls",
            Rolling::Slips => "slips",
        }
        .into()
    }

    /// Share of all the energy so far that became heat, for the wheel.
    pub fn heat(&self) -> f64 {
        let motion = self.wheel_motion;
        let work = GRAVITY * self.angle.sin() * motion.place;
        let all = self.wheel.energy(&self.start) + work.max(0.0);
        if all > 0.0 {
            (motion.slip_heat + motion.roll_heat) / all
        } else {
            0.0
        }
    }

    /// Four numbers for each point: time, speed of the wheel, speed of its rim, speed of the block.
    pub fn speeds(&self) -> Vec<f32> {
        self.speeds.clone()
    }

    /// Way of a dot on the rim, as pairs of the distance along the ground and the height above it.
    pub fn dot(&self) -> Vec<f32> {
        self.dot.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn radius(&self) -> f64 {
        RADIUS
    }

    /// What the formulas say: the angle at which the wheel starts to roll by itself, the angle at
    /// which it slips, on flat ground the way until the wheel and the block stop, and the speed at
    /// which the wheel begins to roll. The way of the wheel is for one that rolls from the start on.
    /// Angles are in degrees.
    pub fn formulas(&self) -> Vec<f64> {
        let speed = self.start.speed;
        vec![
            self.wheel.resting_angle().to_degrees(),
            self.wheel.slip_angle().to_degrees(),
            self.wheel.stopping_distance(speed, GRAVITY),
            stopping_distance(speed, self.wheel.grip, GRAVITY),
            self.wheel.rolling_speed(speed, self.start.spin),
        ]
    }
}

/// A wheel that rolls over a soft mat.
#[wasm_bindgen]
pub struct RollingMat {
    bed: Bed,
    load: f64,
    radius: f64,
}

#[wasm_bindgen]
impl RollingMat {
    /// Load in newtons, radius in meters, and the share of the work that the mat does not give back.
    #[wasm_bindgen(constructor)]
    pub fn new(load: f64, radius: f64, loss: f64) -> Result<Self, String> {
        Ok(Self {
            bed: Bed {
                stiffness: 1.4e7,
                width: 0.04,
                loss: within(loss, 0.0, 0.95, "the loss")?,
            },
            load: within(load, 1.0, 1e4, "the load")?,
            radius: within(radius, 0.01, 2.0, "the radius")?,
        })
    }

    /// Half of the length of the contact, its depth, the shift `b`, and the highest pressure. Lengths
    /// are in meters, and the pressure is in N/m².
    pub fn footprint(&self) -> Vec<f64> {
        let print = self.bed.footprint(self.load, self.radius);
        vec![
            print.half,
            print.depth,
            print.shift,
            self.bed.pressure(&print, 0.0),
        ]
    }

    /// Work that becomes heat on each meter, in joules.
    #[wasm_bindgen(js_name = lostPerMeter)]
    pub fn lost_per_meter(&self) -> f64 {
        let print = self.bed.footprint(self.load, self.radius);
        self.bed.lost_per_meter(&print)
    }

    /// Pressure at `count` + 1 places from the back of the contact to its front.
    pub fn pressure(&self, count: usize) -> Vec<f64> {
        let print = self.bed.footprint(self.load, self.radius);
        (0..=count.clamp(1, 1000))
            .map(|i| 2.0 * i as f64 / count.clamp(1, 1000) as f64 - 1.0)
            .map(|t| self.bed.pressure(&print, t * print.half))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lets the race run until nothing moves, or for a minute.
    fn finish(race: &mut RollingRace) -> Vec<f64> {
        for _ in 0..600 {
            race.advance(0.1);
            if race.does() == "rests" && race.block[1] == 0.0 {
                break;
            }
        }
        race.state()
    }

    #[test]
    fn the_wheel_and_the_block_stop_where_the_formulas_say() {
        let mut race = RollingRace::new("ball", 0.0, 0.05, 0.4, 2.0, true).unwrap();
        let end = finish(&mut race);
        let formulas = race.formulas();
        assert!((end[1] / formulas[2] - 1.0).abs() < 1e-3);
        assert!((end[6] / formulas[3] - 1.0).abs() < 1e-3);
        assert!((race.heat() - 1.0).abs() < 1e-9);
        // The dot was on the ground at the start, and never below it.
        assert!(race.dot().chunks(2).all(|p| p[1] >= 0.0));
        assert_eq!(race.speeds().len(), 2 * race.dot().len());
    }

    #[test]
    fn nothing_on_the_page_explodes() {
        for shape in ["ball", "cylinder", "ring"] {
            for degrees in [0.0, 1.0, 60.0] {
                for (resistance, grip) in [(0.0, 0.0), (0.0, 1.0), (0.1, 0.0), (0.1, 1.0)] {
                    for rolls in [true, false] {
                        let mut race =
                            RollingRace::new(shape, degrees, resistance, grip, 6.0, rolls).unwrap();
                        assert!(finish(&mut race).iter().all(|v| v.is_finite()));
                        assert!(
                            (-1e-9..=1.0 + 1e-9).contains(&race.heat()),
                            "{}",
                            race.heat()
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn wrong_input_is_an_error() {
        assert!(RollingRace::new("egg", 0.0, 0.0, 0.5, 1.0, true).is_err());
        assert!(RollingRace::new("ball", f64::NAN, 0.0, 0.5, 1.0, true).is_err());
        assert!(RollingRace::new("ball", 0.0, 0.0, -0.5, 1.0, true).is_err());
        assert!(RollingMat::new(0.0, 0.2, 0.5).is_err());
        assert!(RollingMat::new(100.0, 0.2, 1.0).is_err());
        assert_eq!(RollingMat::new(1.0, 0.2, 0.5).unwrap().pressure(0).len(), 2);
    }
}
