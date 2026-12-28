//! Bindings of `algorithms::mechanics::constraints` for the page about constraints.

use algorithms::mechanics::constraints::{
    Body, Limit, Method, Repair, Row, STEP, World, corners, correct,
};
use wasm_bindgen::prelude::*;

fn between(name: &str, value: f64, low: f64, high: f64) -> Result<f64, String> {
    if (low..=high).contains(&value) {
        Ok(value)
    } else {
        Err(format!(
            "the {name} must be from {low} to {high}, but it is {value}"
        ))
    }
}

/// One push on two bodies, and everything that leads to it.
#[wasm_bindgen]
pub struct ConstraintPush {
    bodies: [Body; 2],
    before: [Body; 2],
    rows: Vec<Row>,
    place: [f64; 2],
}

#[wasm_bindgen]
impl ConstraintPush {
    /// `scene` is "wire", "rod" or "floor". The second body has the given mass and speed, and the
    /// first one rests. `friction` only counts on the floor.
    #[wasm_bindgen(constructor)]
    pub fn new(
        scene: &str,
        mass: f64,
        speed_x: f64,
        speed_y: f64,
        friction: f64,
    ) -> Result<ConstraintPush, String> {
        let mass = between("mass", mass, 0.01, 1000.0)?;
        let friction = between("friction", friction, 0.0, 10.0)?;
        if !speed_x.is_finite() || !speed_y.is_finite() {
            return Err("the speed must be a number".into());
        }
        // Where the second body is, the place of the push and its direction.
        let (first, mut second, place, direction) = match scene {
            "wire" => {
                let wire = Body::fixed([0.0; 2], 0.45, [3.0, 0.02]);
                let normal = wire.turned([0.0, 1.0]);
                let bead = Body::new([0.0; 2], 0.0, [0.16; 2], mass);
                (wire, bead, [0.0; 2], normal)
            }
            "rod" => {
                let (a, b) = ([-0.8, -0.3], [0.8, 0.3]);
                let long = f64::hypot(1.6, 0.6);
                let ball = |at, mass| Body::new(at, 0.0, [0.16; 2], mass);
                (ball(a, 1.0), ball(b, mass), b, [1.6 / long, 0.6 / long])
            }
            "floor" => {
                let floor = Body::fixed([0.0, -1.0], 0.0, [3.0, 0.4]);
                let angle = 0.42;
                let mut tilted = Body::new([0.0; 2], angle, [0.6, 0.35], mass);
                let corner = tilted.turned([-0.6, -0.35]);
                let lowest = tilted.turned([0.6, -0.35]);
                let foot = if corner[1] < lowest[1] {
                    corner
                } else {
                    lowest
                };
                tilted.place[1] = -0.6 - foot[1];
                (floor, tilted, [foot[0], -0.6], [0.0, 1.0])
            }
            _ => return Err(format!("there is no scene {scene}")),
        };
        second.speed = [speed_x, speed_y, 0.0];
        let before = [first, second];
        let mut bodies = before;
        let mut rows = vec![Row::along(&bodies, [0, 1], place, direction)];
        if scene == "floor" {
            rows[0].limit = Limit::Apart;
            let mut rub = Row::along(&bodies, [0, 1], place, [-direction[1], direction[0]]);
            rub.limit = Limit::Grip {
                normal: 0,
                friction,
            };
            rows.push(rub);
        }
        // One row is right after one push. The two on the floor disturb each other.
        for _ in 0..if rows.len() == 1 { 1 } else { 60 } {
            for i in 0..rows.len() {
                correct(&mut rows, i, &mut bodies);
            }
        }
        Ok(Self {
            bodies,
            before,
            rows,
            place,
        })
    }

    /// The four corners of both bodies, 16 numbers.
    pub fn corners(&self) -> Vec<f64> {
        self.bodies.iter().flat_map(corners).flatten().collect()
    }

    /// The middle of both bodies and the place of the push, 6 numbers.
    pub fn places(&self) -> Vec<f64> {
        let [a, b] = self.bodies.map(|b| [b.place[0], b.place[1]]);
        [a, b, self.place].concat()
    }

    /// Speed of both bodies along x and y and their spin, before and after: 12 numbers.
    pub fn speeds(&self) -> Vec<f64> {
        let all = self.before.iter().chain(&self.bodies);
        all.flat_map(|b| b.speed).collect()
    }

    /// The six numbers of J for each row.
    pub fn slopes(&self) -> Vec<f64> {
        self.rows.iter().flat_map(|r| r.slope).flatten().collect()
    }

    /// J·v before, the effective mass, the push and J·v after, for each row.
    pub fn numbers(&self) -> Vec<f64> {
        let one = |r: &Row| {
            [
                r.rate(&self.before),
                1.0 / r.give(&self.before),
                r.push,
                r.rate(&self.bodies),
            ]
        };
        self.rows.iter().flat_map(one).collect()
    }
}

/// Bodies with joints and contacts that move.
#[wasm_bindgen]
pub struct ConstraintWorld {
    world: World,
    /// Steps for each 1/60 s.
    steps: usize,
}

#[wasm_bindgen]
impl ConstraintWorld {
    /// `scene` is "chain", "tower" or "bridge", and `ratio` is the mass of the heavy bodies compared
    /// to the light ones.
    #[wasm_bindgen(constructor)]
    pub fn new(scene: &str, ratio: f64) -> Result<ConstraintWorld, String> {
        let ratio = between("mass ratio", ratio, 0.01, 1000.0)?;
        let world = match scene {
            "chain" => World::chain(8, ratio),
            "tower" => World::stack(6, ratio),
            "bridge" => World::bridge(10, ratio),
            _ => return Err(format!("there is no scene {scene}")),
        };
        Ok(Self { world, steps: 1 })
    }

    /// Moves everything by 1/60 s.
    pub fn step(&mut self) {
        for _ in 0..self.steps {
            self.world.step(self.time());
        }
    }

    /// Cuts each 1/60 s into this many steps.
    #[wasm_bindgen(js_name = setSteps)]
    pub fn set_steps(&mut self, steps: usize) {
        self.steps = steps.clamp(1, 100);
    }

    /// Rounds in each step. 0 solves all joints at once instead.
    #[wasm_bindgen(js_name = setRounds)]
    pub fn set_rounds(&mut self, rounds: usize) {
        self.world.method = match rounds {
            0 => Method::AtOnce,
            _ => Method::Rounds(rounds.min(1000)),
        };
    }

    #[wasm_bindgen(js_name = setWarmStart)]
    pub fn set_warm_start(&mut self, on: bool) {
        self.world.warm_start = on;
    }

    /// `kind` is "never", "push" or "spring". The spring swings `frequency` times per second.
    #[wasm_bindgen(js_name = setRepair)]
    pub fn set_repair(&mut self, kind: &str, frequency: f64) -> Result<(), String> {
        self.world.repair = match kind {
            "never" => Repair::Never,
            "push" => Repair::Push(0.1),
            "spring" => Repair::Spring {
                frequency: between("frequency", frequency, 0.1, 60.0)?,
                damping: 1.0,
            },
            _ => return Err(format!("there is no repair {kind}")),
        };
        Ok(())
    }

    /// Middle, angle, half width, half height and mass of each body. The first one is the ground.
    pub fn bodies(&self) -> Vec<f64> {
        let one = |b: &Body| {
            let [x, y, angle] = b.place;
            [x, y, angle, b.half[0], b.half[1], b.mass()]
        };
        self.world.bodies.iter().flat_map(one).collect()
    }

    /// Both points of each joint and the force on the first body, 6 numbers each.
    pub fn joints(&self) -> Vec<f64> {
        let (all, time) = (&self.world.bodies, self.time());
        let one = |j: &algorithms::mechanics::constraints::Joint| {
            let [p, q] = [0, 1].map(|k| all[j.bodies[k]].to_world(j.points[k]));
            let force = j.push.map(|p| -p / time);
            [p, q, force].concat()
        };
        self.world.joints.iter().flat_map(one).collect()
    }

    /// Place of each contact and the force on the second body, 4 numbers each.
    pub fn contacts(&self) -> Vec<f64> {
        let time = self.time();
        let one = |t: &algorithms::mechanics::constraints::Touch| {
            let ([x, y], [press, rub]) = (t.contact.normal, t.push.map(|p| p / time));
            let place = t.contact.place;
            [place[0], place[1], x * press - y * rub, y * press + x * rub]
        };
        self.world.contacts().iter().flat_map(one).collect()
    }

    /// The widest gap in a joint or the deepest overlap, in meters.
    #[wasm_bindgen(getter)]
    pub fn error(&self) -> f64 {
        self.world.error()
    }

    /// Takes the body at a place, and pulls it to another one. Returns whether there is a body.
    pub fn grab(&mut self, x: f64, y: f64) -> bool {
        let inside = |b: &Body| {
            let [u, v] = b.to_local([x, y]);
            // Thin rods are hard to hit, so a bit beside them is fine too.
            u.abs() < b.half[0] + 0.05 && v.abs() < b.half[1] + 0.05
        };
        let found = self.world.bodies.iter().skip(1).position(inside);
        self.world.hand = found.map(|i| {
            let body = &self.world.bodies[i + 1];
            (i + 1, body.to_local([x, y]), [x, y])
        });
        found.is_some()
    }

    /// Moves the hand.
    pub fn pull(&mut self, x: f64, y: f64) {
        if let Some((_, _, target)) = &mut self.world.hand {
            *target = [x.clamp(-5.0, 5.0), y.clamp(-1.0, 5.0)];
        }
    }

    pub fn release(&mut self) {
        self.world.hand = None;
    }
}

impl ConstraintWorld {
    /// Length of one step in seconds.
    fn time(&self) -> f64 {
        STEP / self.steps as f64
    }
}

/// Force along the vertical in each joint.
fn forces_of(world: &World) -> Vec<f64> {
    let rows = world.rows().iter().skip(1).step_by(2);
    rows.map(|r| r.push / STEP).collect()
}

/// One step of a chain with a weight, in slow motion.
#[wasm_bindgen]
pub struct ConstraintRounds {
    world: World,
    right: Vec<f64>,
}

#[wasm_bindgen]
impl ConstraintRounds {
    /// A chain of `rods` rods. With `earlier` steps of ten rounds each before, the pushes start with
    /// those of the last step. With 0, they start at zero.
    #[wasm_bindgen(constructor)]
    pub fn new(rods: usize, ratio: f64, earlier: usize) -> Result<ConstraintRounds, String> {
        if !(1..=30).contains(&rods) || earlier > 1000 {
            return Err("this is too much for this picture".into());
        }
        let mut world = World::chain(rods, between("mass ratio", ratio, 0.01, 1000.0)?);
        world.pairs.clear();
        let hanging = world.bodies.clone();
        for _ in 0..earlier {
            world.step(STEP);
            // Only the pushes count here, so somebody puts the chain back each time.
            world.bodies.clone_from(&hanging);
        }
        world.begin(STEP);
        let mut exact = world.clone();
        exact.solve_joints().map_err(|e| e.to_string())?;
        let right = forces_of(&exact);
        Ok(Self { world, right })
    }

    /// Force in each joint now, in newtons.
    pub fn forces(&self) -> Vec<f64> {
        forces_of(&self.world)
    }

    /// Force in each joint when all of them are right.
    pub fn right(&self) -> Vec<f64> {
        self.right.clone()
    }

    /// Corrects both rows of one joint.
    #[wasm_bindgen(js_name = correctJoint)]
    pub fn correct_joint(&mut self, joint: usize) -> Result<(), String> {
        if joint >= self.right.len() {
            return Err(format!("there is no joint {joint}"));
        }
        self.world.correct_row(2 * joint);
        self.world.correct_row(2 * joint + 1);
        Ok(())
    }

    pub fn round(&mut self) {
        self.world.round();
    }

    /// Speed along the vertical of each rod and the weight.
    pub fn speeds(&self) -> Vec<f64> {
        self.world.bodies[1..].iter().map(|b| b.speed[1]).collect()
    }

    /// The matrix J·M⁻¹·Jᵀ of all joints, row by row.
    pub fn matrix(&self) -> Vec<f64> {
        self.world.matrix()
    }
}
