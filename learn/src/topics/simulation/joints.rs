//! Rigid bodies with joints, built piece by piece from the page.

use super::{check, check_index};
use algorithms::simulation::joints::{Body, Hand, Kind, Machine, Motor};
use wasm_bindgen::prelude::*;

/// Bodies and joints that move together.
#[wasm_bindgen]
#[derive(Default)]
pub struct JointLab {
    machine: Machine,
}

fn three(v: &[f64]) -> Result<[f64; 3], String> {
    let three: [f64; 3] = v
        .try_into()
        .map_err(|_| format!("a vector has 3 numbers, not {}", v.len()))?;
    if three.iter().all(|x| x.is_finite()) {
        Ok(three)
    } else {
        Err(format!("a vector needs finite numbers, not {three:?}"))
    }
}

impl JointLab {
    fn joint(&mut self, joint: usize) -> Result<&mut Kind, String> {
        check_index("joint", joint, self.machine.joints.len())?;
        Ok(&mut self.machine.joints[joint].kind)
    }
}

#[wasm_bindgen]
impl JointLab {
    /// An empty space with gravity.
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a box, given by its middle and half of its sides. A mass of 0 makes it fixed. Returns
    /// its number.
    #[wasm_bindgen(js_name = addBox)]
    pub fn add_box(&mut self, middle: &[f64], half: &[f64], mass: f64) -> Result<usize, String> {
        let (middle, half) = (three(middle)?, three(half)?);
        check("the mass", mass, 0.0..=1e6)?;
        if half.iter().any(|h| *h <= 0.0) {
            return Err("a box needs a size".to_owned());
        }
        Ok(self.machine.add(if mass > 0.0 {
            Body::cuboid(middle, half, mass)
        } else {
            Body::fixed(middle)
        }))
    }

    /// Adds a ball. Returns its number.
    #[wasm_bindgen(js_name = addBall)]
    pub fn add_ball(&mut self, middle: &[f64], radius: f64, mass: f64) -> Result<usize, String> {
        check("the radius", radius, 1e-3..=1e3)?;
        check("the mass", mass, 1e-3..=1e6)?;
        Ok(self.machine.add(Body::ball(three(middle)?, radius, mass)))
    }

    /// Connects two bodies at a point, with an axis. `kind` is `fixed`, `ball`, `hinge` or `slider`,
    /// and `limits` are the lowest and the highest angle or distance. A ball joint only uses the
    /// second one, the angle of its cone.
    pub fn connect(
        &mut self,
        a: usize,
        b: usize,
        kind: &str,
        point: &[f64],
        axis: &[f64],
        limits: &[f64],
    ) -> Result<usize, String> {
        let &[low, high] = limits else {
            return Err("a joint needs two limits".to_owned());
        };
        for body in [a, b] {
            check_index("body", body, self.machine.bodies.len())?;
        }
        if a == b {
            return Err("a joint needs two bodies".to_owned());
        }
        let limits = [low.min(high), high];
        let motor = Motor::Off;
        let kind = match kind {
            "fixed" => Kind::Fixed,
            "ball" => Kind::Ball { cone: high },
            "hinge" => Kind::Hinge { limits, motor },
            "slider" => Kind::Slider { limits, motor },
            _ => return Err(format!("unknown joint {kind}")),
        };
        let axis = three(axis)?;
        if axis == [0.0; 3] {
            return Err("the axis needs a direction".to_owned());
        }
        Ok(self.machine.connect([a, b], kind, three(point)?, axis))
    }

    /// Changes the limits of a joint.
    #[wasm_bindgen(js_name = setLimits)]
    pub fn set_limits(&mut self, joint: usize, low: f64, high: f64) -> Result<(), String> {
        match self.joint(joint)? {
            Kind::Ball { cone } => *cone = high.max(0.0),
            Kind::Hinge { limits, .. } | Kind::Slider { limits, .. } => {
                *limits = [low.min(high), high];
            }
            Kind::Fixed => {}
        }
        Ok(())
    }

    /// Drives a hinge or a slider at a speed, with a largest torque or force. 0 turns it off.
    #[wasm_bindgen(js_name = setMotor)]
    pub fn set_motor(&mut self, joint: usize, speed: f64, strength: f64) -> Result<(), String> {
        if let Kind::Hinge { motor, .. } | Kind::Slider { motor, .. } = self.joint(joint)? {
            *motor = if strength > 0.0 {
                Motor::Speed { speed, strength }
            } else {
                Motor::Off
            };
        }
        Ok(())
    }

    /// Pulls a hinge or a slider towards a place, like a spring with a damper.
    #[wasm_bindgen(js_name = setSpring)]
    pub fn set_spring(
        &mut self,
        joint: usize,
        target: f64,
        stiffness: f64,
        damping: f64,
    ) -> Result<(), String> {
        if let Kind::Hinge { motor, .. } | Kind::Slider { motor, .. } = self.joint(joint)? {
            *motor = Motor::Spring {
                target,
                stiffness: stiffness.max(0.0),
                damping: damping.max(0.0),
            };
        }
        Ok(())
    }

    /// Small steps in one step, and the part of the speed that the air takes in a second.
    #[wasm_bindgen(js_name = setSteps)]
    pub fn set_steps(&mut self, substeps: usize, drag: f64) {
        self.machine.substeps = substeps.clamp(1, 1000);
        self.machine.drag = drag.max(0.0);
    }

    /// Takes a body in the hand, at a place in the world.
    pub fn grab(&mut self, body: usize, place: &[f64], stiffness: f64) -> Result<(), String> {
        check_index("body", body, self.machine.bodies.len())?;
        check("the stiffness", stiffness, 1e-3..=1e9)?;
        let target = three(place)?;
        self.machine.hand = Some(Hand {
            body,
            point: self.machine.bodies[body].to_local(target),
            target,
            stiffness,
        });
        Ok(())
    }

    /// Moves the hand.
    #[wasm_bindgen(js_name = moveHand)]
    pub fn move_hand(&mut self, place: &[f64]) -> Result<(), String> {
        let place = three(place)?;
        if let Some(hand) = &mut self.machine.hand {
            hand.target = place;
        }
        Ok(())
    }

    /// The point of the body in the hand and the place where the hand is, or nothing.
    pub fn hand(&self) -> Vec<f64> {
        self.machine.hand.map_or_else(Vec::new, |hand| {
            let place = self.machine.bodies[hand.body].to_world(hand.point);
            [place, hand.target].concat()
        })
    }

    /// Lets go.
    pub fn release(&mut self) {
        self.machine.hand = None;
    }

    /// Changes the speed of a body at once.
    pub fn kick(&mut self, body: usize, velocity: &[f64], spin: &[f64]) -> Result<(), String> {
        check_index("body", body, self.machine.bodies.len())?;
        self.machine.bodies[body].velocity = three(velocity)?;
        self.machine.bodies[body].spin = three(spin)?;
        Ok(())
    }

    /// Moves everything.
    pub fn step(&mut self, time: f64) {
        self.machine.step(time);
    }

    /// Seven numbers for each body: its place, and its orientation as a quaternion (w, x, y, z).
    pub fn transforms(&self) -> Vec<f64> {
        let flat = |b: &Body| {
            let ([x, y, z], [w, i, j, k]) = (b.position, b.orientation);
            [x, y, z, w, i, j, k]
        };
        self.machine.bodies.iter().flat_map(flat).collect()
    }

    /// The angle of a hinge, the distance of a slider, or the angle between the two axes.
    pub fn reading(&self, joint: usize) -> Result<f64, String> {
        check_index("joint", joint, self.machine.joints.len())?;
        Ok(self.machine.reading(joint))
    }

    /// Nine numbers: the place of a joint, and its axis on both bodies.
    pub fn place(&self, joint: usize) -> Result<Vec<f64>, String> {
        check_index("joint", joint, self.machine.joints.len())?;
        let (place, [a, b]) = self.machine.joint_place(joint);
        Ok([place, a, b].concat())
    }

    /// The largest distance between two points that belong together.
    #[wasm_bindgen(js_name = largestError)]
    pub fn largest_error(&self) -> f64 {
        self.machine.largest_error()
    }

    /// Energy of the motion and the height.
    pub fn energy(&self) -> f64 {
        self.machine.energy()
    }
}
