//! Bindings of `algorithms::mechanics::muscle` for the page about muscles.

use algorithms::mechanics::muscle::arm::{Arm, LIMITS, joints, muscles};
use algorithms::mechanics::muscle::elbow::{self, Cord, Elbow, Nerves, Shape};
use algorithms::mechanics::muscle::fatigue::{Fatigue, endurance};
use algorithms::mechanics::muscle::flesh::Flesh;
use algorithms::mechanics::muscle::pennate::Pennate;
use algorithms::mechanics::muscle::tendon::{Unit, pull};
use algorithms::mechanics::muscle::{by_length, by_speed, excite, passive};
use wasm_bindgen::prelude::*;

fn check(name: &str, value: f64, range: std::ops::RangeInclusive<f64>) -> Result<f64, String> {
    if range.contains(&value) {
        Ok(value)
    } else {
        let (low, high) = range.into_inner();
        Err(format!(
            "{name} must be from {low} to {high}, but it is {value}"
        ))
    }
}

/// Names of the muscles of the arm, in the order in which `MuscleArm` counts them.
#[wasm_bindgen(js_name = muscleNames)]
pub fn muscle_names() -> Vec<String> {
    muscles().iter().map(|m| m.name.to_string()).collect()
}

/// Strength of a muscle compared to its best one: for its length, for its speed, and the force that
/// is there without any signal.
#[wasm_bindgen(js_name = muscleCurves)]
pub fn muscle_curves(length: f64, speed: f64) -> Vec<f64> {
    vec![by_length(length), by_speed(speed), passive(length)]
}

/// How active a muscle is after some time, if the nerves send this signal.
#[wasm_bindgen(js_name = exciteMuscle)]
pub fn excite_muscle(activation: f64, signal: f64, time: f64) -> f64 {
    excite(activation, signal.clamp(0.0, 1.0), time.max(0.0))
}

/// The force of a tendon that is longer by this part, compared to the strength of its muscle.
#[wasm_bindgen(js_name = tendonPull)]
pub fn tendon_pull(strain: f64) -> f64 {
    pull(strain)
}

/// How many seconds a muscle can hold a part of its strength, or infinity.
#[wasm_bindgen(js_name = muscleEndurance)]
pub fn muscle_endurance(active: f64) -> f64 {
    endurance(active.clamp(1e-6, 1.0))
}

/// A muscle with slanted fibers that pulls at a weight.
#[wasm_bindgen]
pub struct MusclePennate {
    muscle: Pennate,
}

#[wasm_bindgen]
impl MusclePennate {
    /// A muscle with a volume in cubic meters, its length and thickness in meters, and the angle of
    /// its fibers in degrees.
    #[wasm_bindgen(constructor)]
    pub fn new(volume: f64, long: f64, thick: f64, angle: f64) -> Result<MusclePennate, String> {
        let volume = check("the volume", volume, 1e-7..=1e-2)?;
        let long = check("the length", long, 0.01..=1.0)?;
        let thick = check("the thickness", thick, 0.001..=0.5)?;
        let angle = check("the angle", angle, 0.0..=45.0)?.to_radians();
        Ok(Self {
            muscle: Pennate::new(volume, long, thick, angle),
        })
    }

    /// Moves on by up to a tenth of a second, with a signal from 0 to 1 and a load in newtons.
    pub fn advance(&mut self, signal: f64, load: f64, time: f64) -> Result<(), String> {
        let signal = check("the signal", signal, 0.0..=1.0)?;
        let load = check("the load", load, 0.0..=1e5)?;
        let time = check("the time", time, 0.0..=0.1)?;
        let steps = (time / 1e-3).ceil() as usize;
        for _ in 0..steps {
            self.muscle.advance(signal, load, time / steps as f64);
        }
        Ok(())
    }

    /// Lengths in meters of a sheet of tendon, between the sheets, of the fibers and of the whole
    /// muscle, the angle of the fibers in radians, their length and speed compared to the best ones,
    /// the activation, and the largest pull in newtons for the best length.
    pub fn state(&self) -> Vec<f64> {
        let m = &self.muscle;
        vec![
            m.sheet,
            m.thick,
            m.length * m.fiber,
            m.whole(m.length),
            m.angle(m.length),
            m.length,
            m.speed,
            m.activation,
            m.force(1.0, 1.0, 0.0),
        ]
    }
}

/// An arm with six muscles, and a weight in its hand.
#[wasm_bindgen]
pub struct MuscleArm {
    arm: Arm,
}

#[wasm_bindgen]
impl MuscleArm {
    /// An arm that hangs down.
    #[wasm_bindgen(constructor)]
    #[allow(clippy::new_without_default)]
    pub fn new() -> MuscleArm {
        Self { arm: Arm::new() }
    }

    /// Weight in the hand in kilograms, the least activation of all muscles, and whether the nerves
    /// send signals at all.
    pub fn set(&mut self, load: f64, tension: f64, awake: bool) -> Result<(), String> {
        self.arm.load = check("the weight", load, 0.0..=60.0)?;
        self.arm.tension = check("the tension", tension, 0.0..=1.0)?;
        self.arm.awake = awake;
        Ok(())
    }

    /// Where the hand should go, in meters from the shoulder.
    #[wasm_bindgen(js_name = setGoal)]
    pub fn set_goal(&mut self, x: f64, y: f64) -> Result<(), String> {
        self.arm.goal = [
            check("the goal", x, -10.0..=10.0)?,
            check("the goal", y, -10.0..=10.0)?,
        ];
        Ok(())
    }

    /// Pushes the hand with this force in newtons, until the next call.
    pub fn push(&mut self, x: f64, y: f64) -> Result<(), String> {
        self.arm.push = [
            check("the push", x, -500.0..=500.0)?,
            check("the push", y, -500.0..=500.0)?,
        ];
        Ok(())
    }

    /// Holds the arm still at these angles. Each muscle gets the signal that is needed for it.
    pub fn pose(&mut self, shoulder: f64, elbow: f64) -> Result<(), String> {
        let [low, high] = LIMITS[0];
        let shoulder = check("the angle of the shoulder", shoulder, low..=high)?;
        let [low, high] = LIMITS[1];
        let elbow = check("the angle of the elbow", elbow, low..=high)?;
        self.arm.angles = [shoulder, elbow];
        self.arm.speeds = [0.0; 2];
        self.arm.goal = self.arm.hand();
        self.arm.activations = self.arm.signals();
        Ok(())
    }

    /// Ties a muscle to another place of the last bone that it pulls, in meters from the joint.
    pub fn attach(&mut self, muscle: usize, along: f64) -> Result<(), String> {
        let along = check("the distance from the joint", along, 0.02..=0.3)?;
        let tied = self.arm.muscles.get_mut(muscle);
        let tied = tied.ok_or("there is no such muscle")?;
        if let Some((_, place)) = tied.points.last_mut() {
            place[0] = along;
        }
        tied.fit();
        Ok(())
    }

    /// Moves the arm by up to a tenth of a second.
    pub fn advance(&mut self, time: f64) {
        if time > 0.0 {
            self.arm.advance(time.min(0.1));
        }
    }

    /// Angles of the shoulder and the elbow in radians.
    pub fn angles(&self) -> Vec<f64> {
        self.arm.angles.to_vec()
    }

    /// Places of the elbow and the hand, two numbers each.
    pub fn joints(&self) -> Vec<f64> {
        joints(self.arm.angles).as_flattened().to_vec()
    }

    /// How active each muscle is, from 0 to 1.
    pub fn activations(&self) -> Vec<f64> {
        self.arm.activations.clone()
    }

    /// The force of each muscle in newtons.
    pub fn forces(&self) -> Vec<f64> {
        self.arm.forces()
    }

    /// Length of the fibers of each muscle in meters, their best length, and the largest force of
    /// the muscle in newtons. Three numbers for each muscle.
    pub fn fibers(&self) -> Vec<f64> {
        let one = |tied: &algorithms::mechanics::muscle::arm::Tied| {
            let stretch = tied.muscle.stretch(tied.lie(self.arm.angles).length);
            let best = tied.muscle.fiber;
            [stretch * best, best, tied.muscle.strength]
        };
        self.arm.muscles.iter().flat_map(one).collect()
    }

    /// Moment arms of each muscle at the shoulder and at the elbow, in meters.
    #[wasm_bindgen(js_name = momentArms)]
    pub fn moment_arms(&self) -> Vec<f64> {
        let lies = self.arm.muscles.iter().map(|m| m.lie(self.arm.angles).arms);
        lies.flatten().collect()
    }

    /// Moment arms of a muscle at the elbow, for angles evenly from straight to bent.
    #[wasm_bindgen(js_name = elbowCurve)]
    pub fn elbow_curve(&self, muscle: usize, count: usize) -> Result<Vec<f64>, String> {
        let tied = self.arm.muscles.get(muscle);
        let tied = tied.ok_or("there is no such muscle")?;
        if !(2..=1000).contains(&count) {
            return Err(format!("{count} is no good number of points for a curve"));
        }
        let [low, high] = LIMITS[1];
        let arm = |i: usize| {
            let elbow = low + (high - low) * i as f64 / (count - 1) as f64;
            tied.lie([self.arm.angles[0], elbow]).arms[1]
        };
        Ok((0..count).map(arm).collect())
    }

    /// The torques that gravity needs at the shoulder and the elbow, in newton meters.
    pub fn needed(&self) -> Vec<f64> {
        self.arm.needed().to_vec()
    }

    /// The way of a muscle as a line, two numbers for each point.
    pub fn line(&self, muscle: usize) -> Vec<f64> {
        let tied = self.arm.muscles.get(muscle);
        tied.map_or_else(Vec::new, |m| m.line(self.arm.angles).into_flattened())
    }

    /// The places where a muscle is tied to the bones, two numbers each.
    pub fn points(&self, muscle: usize) -> Vec<f64> {
        let Some(tied) = self.arm.muscles.get(muscle) else {
            return Vec::new();
        };
        let place = |point: usize| tied.place(point, self.arm.angles);
        (0..tied.points.len()).flat_map(place).collect()
    }
}

/// A soft muscle that hangs from a bone and holds a weight.
#[wasm_bindgen]
pub struct MuscleFlesh {
    flesh: Flesh,
}

#[wasm_bindgen]
impl MuscleFlesh {
    /// A muscle with this length and largest radius in meters.
    #[wasm_bindgen(constructor)]
    pub fn new(length: f64, radius: f64, slices: usize) -> Result<MuscleFlesh, String> {
        check("the length", length, 0.01..=10.0)?;
        check("the radius", radius, 0.001..=1.0)?;
        check("the number of slices", slices as f64, 4.0..=40.0)?;
        Ok(Self {
            flesh: Flesh::new(length, radius, slices, 0.0),
        })
    }

    /// How active it is, the weight in kilograms, and whether it keeps its volume.
    pub fn set(&mut self, activation: f64, load: f64, keeps_volume: bool) -> Result<(), String> {
        self.flesh.activation = check("the activation", activation, 0.0..=1.0)?;
        self.flesh.load = check("the weight", load, 0.0..=60.0)?;
        self.flesh.keeps_volume = keeps_volume;
        Ok(())
    }

    /// Moves the muscle by up to a tenth of a second.
    pub fn advance(&mut self, time: f64) {
        if time > 0.0 {
            self.flesh.advance(time.min(0.1));
        }
    }

    /// Three numbers for each point.
    pub fn points(&self) -> Vec<f32> {
        let points = self.flesh.points().as_flattened();
        points.iter().map(|x| *x as f32).collect()
    }

    /// Three points for each triangle of the surface.
    pub fn surface(&self) -> Vec<u32> {
        let triangles = self.flesh.surface().into_flattened();
        triangles.into_iter().map(|p| p as u32).collect()
    }

    /// The points of all fibers, one fiber after the other.
    pub fn fibers(&self) -> Vec<u32> {
        let points = self.flesh.fibers().into_iter().flatten();
        points.map(|p| p as u32).collect()
    }

    /// Length, thickness and volume, compared to the start.
    pub fn sizes(&self) -> Vec<f64> {
        vec![
            self.flesh.length(),
            self.flesh.thickness(),
            self.flesh.volume(),
        ]
    }
}

/// An elbow in space with a biceps and a triceps, and the bodies of both.
///
/// In all lists, the biceps comes first. All places are in space, with the shoulder at the origin.
#[wasm_bindgen]
pub struct MuscleElbow {
    arm: Elbow,
    shape: Shape,
}

#[wasm_bindgen]
impl MuscleElbow {
    /// An arm that hangs down.
    #[wasm_bindgen(constructor)]
    #[allow(clippy::new_without_default)]
    pub fn new() -> MuscleElbow {
        let arm = Elbow::new();
        Self {
            shape: Shape::new(&arm),
            arm,
        }
    }

    /// Weight in the hand in kilograms, and the angle between the upper arm and straight down.
    pub fn set(&mut self, load: f64, shoulder: f64) -> Result<(), String> {
        self.arm.load = check("the weight", load, 0.0..=60.0)?;
        self.arm.shoulder = check("the angle of the shoulder", shoulder, -1.0..=3.2)?;
        Ok(())
    }

    /// Brings the elbow to an angle and holds it there. Both muscles stay active by `tension`.
    pub fn hold(&mut self, angle: f64, tension: f64) -> Result<(), String> {
        let [low, high] = elbow::LIMITS;
        self.arm.nerves = Nerves::Hold {
            angle: check("the angle of the elbow", angle, low..=high)?,
            tension: check("the tension", tension, 0.0..=1.0)?,
        };
        Ok(())
    }

    /// Lets both muscles get tired, this many times faster than real ones. With 0, they are fresh
    /// again and stay so.
    pub fn tire(&mut self, times: f64) -> Result<(), String> {
        self.arm.tires = check("the speed", times, 0.0..=1000.0)?;
        if times == 0.0 {
            self.arm.fatigue = [Fatigue::default(); 2];
        }
        Ok(())
    }

    /// Sends these signals to both muscles, from 0 to 1.
    pub fn excite(&mut self, biceps: f64, triceps: f64) -> Result<(), String> {
        self.arm.nerves = Nerves::Signals([
            check("the signal", biceps, 0.0..=1.0)?,
            check("the signal", triceps, 0.0..=1.0)?,
        ]);
        Ok(())
    }

    /// Pushes the hand across the forearm with this force in newtons, until the next call.
    pub fn push(&mut self, force: f64) -> Result<(), String> {
        self.arm.push = check("the push", force, -500.0..=500.0)?;
        Ok(())
    }

    /// Moves the arm and the bodies of the muscles by up to a tenth of a second.
    pub fn advance(&mut self, time: f64) {
        if time > 0.0 {
            self.arm.advance(time.min(0.1));
            self.shape.follow(&self.arm, time.min(0.1));
        }
    }

    /// From the frame of the upper arm to space.
    fn turned(&self, place: [f64; 3]) -> [f64; 3] {
        let (sin, cos) = self.arm.shoulder.sin_cos();
        let [x, y, z] = place;
        [cos * x - sin * y, sin * x + cos * y, z]
    }

    /// Places of the elbow and the hand, three numbers each.
    pub fn joints(&self) -> Vec<f64> {
        let hand = elbow::hand(self.arm.angle);
        let both = [[0.0, -elbow::UPPER, 0.0], hand].map(|p| self.turned(p));
        both.as_flattened().to_vec()
    }

    /// The line of a muscle with its tendons, three numbers for each point.
    pub fn cord(&self, muscle: usize) -> Vec<f64> {
        let cord = Cord::new(muscle.min(1), self.arm.angle);
        cord.points
            .into_iter()
            .flat_map(|p| self.turned(p))
            .collect()
    }

    /// The angle of the elbow in radians.
    pub fn angle(&self) -> f64 {
        self.arm.angle
    }

    /// What there is to know about a muscle: signal, activation, length of the fibers compared to the
    /// best one, their speed compared to the fastest one, force in newtons, moment arm in meters, how
    /// much longer its tendon is, as a part of its length, and the part of it that is not tired.
    pub fn state(&self, muscle: usize) -> Vec<f64> {
        let m = muscle.min(1);
        let (unit, cord) = (&self.arm.units[m], Cord::new(m, self.arm.angle));
        vec![
            self.arm.signals()[m],
            unit.activation,
            unit.stretch(),
            unit.speed,
            unit.force(cord.length),
            cord.moment_arm,
            unit.strain(cord.length).max(0.0),
            self.arm.fatigue[m].left(),
        ]
    }

    /// The torque in newton meters that is needed against gravity.
    pub fn needed(&self) -> f64 {
        self.arm.needed()
    }

    /// Moment arms of a muscle in meters, for angles evenly from straight to bent.
    #[wasm_bindgen(js_name = momentArms)]
    pub fn moment_arms(&self, muscle: usize, count: usize) -> Result<Vec<f64>, String> {
        check("the number of points", count as f64, 2.0..=1000.0)?;
        let [low, high] = elbow::LIMITS;
        let angle = |i: usize| low + (high - low) * i as f64 / (count - 1) as f64;
        let arm = |i: usize| Cord::new(muscle.min(1), angle(i)).moment_arm;
        Ok((0..count).map(arm).collect())
    }

    /// The points of the body of a muscle, three numbers each.
    pub fn points(&self, muscle: usize) -> Vec<f32> {
        let points = self.shape.bellies[muscle.min(1)].points();
        let places = points.iter().flat_map(|p| self.turned(*p));
        places.map(|x| x as f32).collect()
    }

    /// Three points for each triangle of the surface of a body.
    pub fn surface(&self) -> Vec<u32> {
        let triangles = self.shape.bellies[0].surface().into_flattened();
        triangles.into_iter().map(|p| p as u32).collect()
    }

    /// The points of all fibers of a body, one fiber after the other.
    pub fn fibers(&self) -> Vec<u32> {
        let points = self.shape.bellies[0].fibers().into_iter().flatten();
        points.map(|p| p as u32).collect()
    }

    /// Volume in cubic centimeters, volume compared to the start, and thickness compared to the
    /// start.
    pub fn sizes(&self, muscle: usize) -> Vec<f64> {
        let body = &self.shape.bellies[muscle.min(1)];
        vec![1e6 * body.cubic_meters(), body.volume(), body.thickness()]
    }
}

/// The biceps of the elbow with elastic tendons, before a step.
fn before_step(activation: f64, fiber: f64) -> Result<Unit, String> {
    let mut unit = Elbow::new().units[0];
    unit.activation = check("the activation", activation, 0.0..=1.0)?;
    unit.fiber = check("the length of the fibers", fiber, 0.01..=0.4)?;
    Ok(unit)
}

/// The ranges in which a muscle looks for the new length of its fibers, two numbers in meters for each
/// round. `whole` is the length with the tendon, `fiber` the length of the fibers before, and `step`
/// the time in seconds.
#[wasm_bindgen(js_name = muscleHalvings)]
pub fn muscle_halvings(
    activation: f64,
    fiber: f64,
    whole: f64,
    step: f64,
    count: usize,
) -> Result<Vec<f64>, String> {
    let whole = check("the length of the muscle", whole, 0.1..=0.6)?;
    let step = check("the time step", step, 1e-5..=10.0)?;
    let ranges = before_step(activation, fiber)?.halvings(whole, step, count.min(60));
    Ok(ranges.as_flattened().to_vec())
}

/// The force of the fibers and the force of the tendon in newtons, for each length in `lengths` that
/// the fibers could have after the step.
#[wasm_bindgen(js_name = muscleBalance)]
pub fn muscle_balance(
    activation: f64,
    fiber: f64,
    whole: f64,
    step: f64,
    lengths: &[f64],
) -> Result<Vec<f64>, String> {
    let unit = before_step(activation, fiber)?;
    let step = check("the time step", step, 1e-5..=10.0)?;
    let both = |length: &f64| unit.compare(*length, whole, step);
    Ok(lengths.iter().flat_map(both).collect())
}
