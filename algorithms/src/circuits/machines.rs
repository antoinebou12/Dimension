//! Small machines for a controller to run: a motor, a conveyor, a tank, and a bench with buttons.
//!
//! Each one has a program in [ladder logic](super::ladder), and a simple model of what the outputs
//! do to the motor, the boxes or the water. The model sets the wires of the sensors, and so the
//! program sees what it did.

use super::ladder::{Contact, Controller, Output, Rung};

/// What moves in a [`Machine`].
#[derive(Debug, Clone, PartialEq)]
pub enum Plant {
    /// A motor with a heavy shaft.
    Motor {
        /// Turns per second.
        speed: f64,
        /// Angle of the shaft in turns, from 0 to 1.
        angle: f64,
    },
    /// A belt that throws boxes into a carton. A light beam below its end sees them fall.
    Conveyor {
        /// How far each box is along the belt, its height, and how fast it falls.
        boxes: Vec<[f64; 3]>,
        /// How far the belt went.
        way: f64,
        /// Boxes in the carton.
        inside: u32,
        /// Seconds since the carton was full.
        full: f64,
    },
    /// A tank with a pump.
    Tank {
        /// Water level from 0 to 1.
        level: f64,
        /// How much water somebody takes out, from 0 to 1.
        taken: f64,
    },
    /// Only wires.
    Bench,
}

/// Length of the belt.
const BELT: f64 = 3.0;
/// From one box on the belt to the next.
const SPACE: f64 = 0.9;
/// Height of the light beam. The belt is at 0.
const BEAM: f64 = -0.35;
/// Half of the size of a box.
const BOX: f64 = 0.16;

impl Plant {
    /// Moves the machine for some seconds with these outputs, and sets the wires of its sensors.
    fn go(&mut self, bits: &[bool], wires: &mut [bool], seconds: f64) {
        match self {
            Self::Motor { speed, angle } => {
                let goal = if bits[2] { 1.0 } else { 0.0 };
                *speed += (goal - *speed) * (seconds / 0.5).min(1.0);
                *angle = (*angle + *speed * seconds).fract();
            }
            Self::Conveyor {
                boxes,
                way,
                inside,
                full,
            } => {
                let step = if bits[4] { 0.8 * seconds } else { 0.0 };
                if (*way / SPACE).floor() < ((*way + step) / SPACE).floor() {
                    boxes.push([0.0, 0.0, 0.0]);
                }
                *way += step;
                for [x, y, fall] in boxes.iter_mut() {
                    if *x < BELT + BOX {
                        *x += step;
                    } else {
                        *fall += 9.81 * seconds;
                        *y -= *fall * seconds;
                    }
                }
                let before = boxes.len();
                boxes.retain(|b| b[1] > -1.2);
                *inside += (before - boxes.len()) as u32;
                *full = if bits[5] { *full + seconds } else { 0.0 };
                if *full > 0.9 {
                    *inside = 0;
                }
                wires[2] = boxes.iter().any(|b| (b[1] - BEAM).abs() < BOX);
            }
            Self::Tank { level, taken } => {
                let pump = if bits[2] { 0.2 } else { 0.0 };
                *level = (*level + (pump - 0.3 * *taken) * seconds).clamp(0.0, 1.0);
                wires[0] = *level > 0.25;
                wires[1] = *level > 0.8;
            }
            Self::Bench => {}
        }
    }
}

/// A controller with its program, its wires and the machine that it runs.
///
/// # Examples
///
/// ```
/// use algorithms::circuits::machines::{Machine, Plant};
///
/// let mut machine = Machine::tank();
/// assert_eq!(machine.program()[0], "/Low = Set Pump");
/// // Somebody takes water. The pump runs from time to time, and the tank never gets empty.
/// machine.plant = Plant::Tank { level: 0.4, taken: 0.3 };
/// for _ in 0..6000 {
///     machine.scan(10);
///     assert!(matches!(machine.plant, Plant::Tank { level, .. } if level > 0.2 && level < 0.85));
/// }
/// ```
#[derive(Debug, Clone)]
pub struct Machine {
    /// The wires of the inputs, which the next scan will read.
    pub wires: Vec<bool>,
    /// The machine itself.
    pub plant: Plant,
    controller: Controller,
    names: &'static [&'static str],
}

impl Machine {
    /// A motor that runs from the start button to the stop button, and says after 2 seconds that it
    /// is ready.
    #[must_use]
    pub fn motor() -> Self {
        use Contact::Open;
        // The wire of a stop button is on until somebody presses it. A broken wire then looks like
        // a pressed button, and the machine stops.
        Self::new(
            &["Start", "Stop", "Motor", "Ready"],
            &[false, true],
            vec![
                rung(&[&[Open(0), Open(2)], &[Open(1)]], Output::Coil(2)),
                rung(&[&[Open(2)]], Output::Delay(3, 2000)),
            ],
            Plant::Motor {
                speed: 0.0,
                angle: 0.0,
            },
        )
    }

    /// A belt that puts four boxes into each carton, and waits while the next carton comes.
    #[must_use]
    pub fn conveyor() -> Self {
        use Contact::{Closed, Open};
        let count = Output::Count {
            done: 5,
            wanted: 4,
            reset: 6,
        };
        Self::new(
            &["Start", "Stop", "Beam", "Run", "Belt", "Full", "Next"],
            &[false, true, false],
            vec![
                rung(&[&[Open(0), Open(3)], &[Open(1)]], Output::Coil(3)),
                rung(&[&[Open(2)]], count),
                rung(&[&[Open(5)]], Output::Delay(6, 1500)),
                rung(&[&[Open(3)], &[Closed(5)]], Output::Coil(4)),
            ],
            Plant::Conveyor {
                boxes: [2.7, 1.8, 0.9, 0.0].map(|x| [x, 0.0, 0.0]).to_vec(),
                way: 0.0,
                inside: 0,
                full: 0.0,
            },
        )
    }

    /// A tank whose pump starts at a low level and stops at a high one. An alarm comes if the level
    /// stays low for 3 seconds.
    #[must_use]
    pub fn tank() -> Self {
        use Contact::{Closed, Open};
        Self::new(
            &["Low", "High", "Pump", "Alarm"],
            &[true, false],
            vec![
                rung(&[&[Closed(0)]], Output::Set(2)),
                rung(&[&[Open(1)]], Output::Reset(2)),
                rung(&[&[Closed(0)]], Output::Delay(3, 3000)),
            ],
            Plant::Tank {
                level: 0.4,
                taken: 0.3,
            },
        )
    }

    /// Two buttons, and one rung for each output that remembers something.
    #[must_use]
    pub fn bench() -> Self {
        use Contact::Open;
        let count = Output::Count {
            done: 4,
            wanted: 3,
            reset: 1,
        };
        Self::new(
            &["Button", "Clear", "Edge", "Late", "Third"],
            &[false, false],
            vec![
                rung(&[&[Open(0)]], Output::Rise(2)),
                rung(&[&[Open(0)]], Output::Delay(3, 800)),
                rung(&[&[Open(0)]], count),
            ],
            Plant::Bench,
        )
    }

    fn new(names: &'static [&'static str], wires: &[bool], rungs: Vec<Rung>, plant: Plant) -> Self {
        let controller = Controller::new(rungs, names.len());
        Self {
            controller: controller.expect("the programs above only use their own bits"),
            wires: wires.to_vec(),
            names,
            plant,
        }
    }

    /// The names of all bits. The inputs come first.
    #[must_use]
    pub fn names(&self) -> &'static [&'static str] {
        self.names
    }

    /// The controller with its bits after the last scan.
    #[must_use]
    pub fn controller(&self) -> &Controller {
        &self.controller
    }

    /// The program, one line of [text](Rung::text) for each rung.
    #[must_use]
    pub fn program(&self) -> Vec<String> {
        let rungs = self.controller.rungs().iter();
        rungs.map(|rung| rung.text(self.names)).collect()
    }

    /// Moves the machine for some milliseconds, and then runs one scan.
    pub fn scan(&mut self, milliseconds: u32) {
        let seconds = f64::from(milliseconds) / 1000.0;
        let bits = self.controller.bits();
        self.plant.go(bits, &mut self.wires, seconds);
        self.controller.scan(&self.wires, milliseconds);
    }
}

fn rung(blocks: &[&[Contact]], output: Output) -> Rung {
    Rung {
        blocks: blocks.iter().map(|block| block.to_vec()).collect(),
        output,
    }
}
