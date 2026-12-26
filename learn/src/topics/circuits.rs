//! Circuits and machines: electric circuits, ladder logic with small plants, and drawings.

use algorithms::circuits::drawing::{Placed, Point, Projection, Solid, SolidError, View};
use algorithms::circuits::ladder::{Contact, Controller, Output, Rung};
use algorithms::circuits::nodal::{Circuit, Equations, Kind, Model, Part, Rule, Wave};
use std::f64::consts::TAU;
use wasm_bindgen::prelude::*;

fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

// ---------------------------------------------------------------------------------------------
// Electric circuits
// ---------------------------------------------------------------------------------------------

/// A circuit that runs step by step.
#[wasm_bindgen]
pub struct CircuitLab {
    circuit: Circuit,
}

/// `V` is a battery, `~` a sine and `_` a square wave, and R, C, L and D are the usual letters.
fn kind(letter: char, value: f64, frequency: f64) -> Result<Kind, String> {
    Ok(match letter {
        'V' => Kind::Voltage(Wave::Steady(value)),
        '~' => Kind::Voltage(Wave::Sine(value, frequency)),
        '_' => Kind::Voltage(Wave::Square(value, frequency)),
        'R' => Kind::Resistor(value),
        'C' => Kind::Capacitor(value),
        'L' => Kind::Inductor(value),
        'D' => Kind::Diode,
        _ => return Err(format!("there is no part {letter}")),
    })
}

#[wasm_bindgen]
impl CircuitLab {
    /// One letter, a pair of value and frequency, and a pair of nodes for each part.
    #[wasm_bindgen(constructor)]
    pub fn new(letters: &str, values: &[f64], ends: &[u32]) -> Result<Self, String> {
        let count = letters.chars().count();
        if values.len() != 2 * count || ends.len() != 2 * count || ends.iter().any(|&n| n > 50) {
            return Err("each part needs a value, a frequency and two nodes below 50".into());
        }
        let parts: Result<Vec<_>, String> = letters
            .chars()
            .zip(
                values
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .zip(ends.as_chunks::<2>().0),
            )
            .map(|(letter, (&[value, frequency], &[a, b]))| {
                Ok(Part::new(
                    kind(letter, value, frequency)?,
                    a as usize,
                    b as usize,
                ))
            })
            .collect();
        let circuit = Circuit::new(parts?).map_err(text)?;
        Ok(Self { circuit })
    }

    /// Gives a part another value and frequency, while the circuit runs.
    pub fn change(&mut self, part: usize, value: f64, frequency: f64) -> Result<(), String> {
        let old = self
            .circuit
            .parts()
            .get(part)
            .ok_or("there is no such part")?;
        let new = match old.kind {
            Kind::Resistor(_) => Kind::Resistor(value),
            Kind::Capacitor(_) => Kind::Capacitor(value),
            Kind::Inductor(_) => Kind::Inductor(value),
            Kind::Current(_) => Kind::Current(value),
            Kind::Diode => Kind::Diode,
            Kind::Voltage(Wave::Steady(_)) => Kind::Voltage(Wave::Steady(value)),
            Kind::Voltage(Wave::Sine(..)) => Kind::Voltage(Wave::Sine(value, frequency)),
            Kind::Voltage(Wave::Square(..)) => Kind::Voltage(Wave::Square(value, frequency)),
        };
        self.circuit.change(part, new).map_err(text)
    }

    /// Runs some steps with the trapezoidal rule. Returns the time and the voltages of the given
    /// nodes after each step.
    pub fn run(&mut self, steps: usize, seconds: f64, nodes: &[u32]) -> Result<Vec<f64>, String> {
        if nodes.iter().any(|&n| n as usize > self.circuit.nodes()) {
            return Err("there is no such node".into());
        }
        let mut trace = Vec::with_capacity(steps * (nodes.len() + 1));
        for _ in 0..steps {
            self.circuit
                .step(seconds, Rule::Trapezoidal)
                .map_err(text)?;
            trace.push(self.circuit.time());
            trace.extend(nodes.iter().map(|&n| self.circuit.voltage(n as usize)));
        }
        Ok(trace)
    }

    /// The voltages of all nodes, with the ground first.
    #[must_use]
    pub fn voltages(&self) -> Vec<f64> {
        let nodes = 0..=self.circuit.nodes();
        nodes.map(|n| self.circuit.voltage(n)).collect()
    }

    /// The current through each part.
    #[must_use]
    pub fn currents(&self) -> Vec<f64> {
        let parts = 0..self.circuit.parts().len();
        parts.map(|p| self.circuit.current(p)).collect()
    }

    /// The parts that have a row for their own current, in the order of the rows.
    fn with_row(&self) -> Vec<usize> {
        let parts = self.circuit.parts().iter().enumerate();
        parts
            .filter(|(_, p)| matches!(p.kind, Kind::Voltage(_) | Kind::Inductor(_)))
            .map(|(i, _)| i)
            .collect()
    }

    /// The equations of the next step with the simple rule, after 0, 1, 2, … parts were added:
    /// each time the matrix row by row, and then the right side.
    #[must_use]
    pub fn stamps(&self, seconds: f64) -> Vec<f64> {
        let own = self.with_row();
        let nodes = self.circuit.nodes();
        let mut equations = Equations::new(nodes + own.len());
        let mut all = [&equations.matrix[..], &equations.right].concat();
        for (i, part) in self.circuit.parts().iter().enumerate() {
            let time = self.circuit.time() + seconds;
            let model: Model = self.circuit.model(i, time, seconds, Rule::BackwardEuler);
            let row = own.iter().position(|&p| p == i).map_or(0, |k| nodes + k);
            equations.stamp(model, part.a, part.b, row);
            all.extend(equations.matrix.iter().chain(&equations.right));
        }
        all
    }

    /// The solution of the last step: the voltages, and then the currents with their own row.
    #[must_use]
    pub fn unknowns(&self) -> Vec<f64> {
        let voltages = (1..=self.circuit.nodes()).map(|n| self.circuit.voltage(n));
        let currents = self
            .with_row()
            .into_iter()
            .map(|p| self.circuit.current(p))
            .collect::<Vec<_>>();
        voltages.chain(currents).collect()
    }
}

// ---------------------------------------------------------------------------------------------
// Ladder logic
// ---------------------------------------------------------------------------------------------

/// The machine around the controller. It moves with the outputs and sets the wires of the sensors.
enum Plant {
    /// Speed and angle of the shaft, in turns.
    Motor { speed: f64, angle: f64 },
    /// A belt that throws boxes into a carton. A light beam below its end sees them fall.
    Conveyor {
        /// Position and falling speed of each box.
        boxes: Vec<[f64; 3]>,
        /// How far the belt went.
        way: f64,
        /// Boxes in the carton.
        inside: u32,
        /// Seconds since the carton was full.
        full: f64,
    },
    /// Water level from 0 to 1, and how much somebody takes out.
    Tank { level: f64, taken: f64 },
    /// Only wires.
    Bench,
}

const BELT: f64 = 3.0;
const SPACE: f64 = 0.9;
const BEAM: f64 = -0.35;
const BOX: f64 = 0.16;

impl Plant {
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

    fn state(&self) -> Vec<f64> {
        match self {
            Self::Motor { speed, angle } => vec![*speed, *angle],
            Self::Conveyor {
                boxes,
                way,
                inside,
                full,
            } => {
                let shift = ((full - 0.4) / 1.0).clamp(0.0, 1.0);
                let mut state = vec![*way, f64::from(*inside), shift];
                state.extend(boxes.iter().flat_map(|b| [b[0], b[1]]));
                state
            }
            Self::Tank { level, .. } => vec![*level],
            Self::Bench => Vec::new(),
        }
    }
}

/// A controller with its program and its machine.
#[wasm_bindgen]
pub struct PlcMachine {
    controller: Controller,
    names: &'static [&'static str],
    wires: Vec<bool>,
    plant: Plant,
}

#[wasm_bindgen]
impl PlcMachine {
    /// One of `motor`, `conveyor`, `tank` and `bench`.
    #[wasm_bindgen(constructor)]
    pub fn new(name: &str) -> Result<Self, String> {
        use Contact::{Closed, Open};
        use Output::{Coil, Count, Delay, Reset, Rise, Set};
        let rung = |blocks: &[&[Contact]], output| Rung {
            blocks: blocks.iter().map(|block| block.to_vec()).collect(),
            output,
        };
        // The wire of a stop button is on until somebody presses it. A broken wire then looks like
        // a pressed button, and the machine stops.
        let (names, wires, rungs, plant): (&'static [&'static str], _, _, _) = match name {
            "motor" => (
                &["Start", "Stop", "Motor", "Ready"],
                vec![false, true],
                vec![
                    rung(&[&[Open(0), Open(2)], &[Open(1)]], Coil(2)),
                    rung(&[&[Open(2)]], Delay(3, 2000)),
                ],
                Plant::Motor {
                    speed: 0.0,
                    angle: 0.0,
                },
            ),
            "conveyor" => (
                &["Start", "Stop", "Beam", "Run", "Belt", "Full", "Next"],
                vec![false, true, false],
                vec![
                    rung(&[&[Open(0), Open(3)], &[Open(1)]], Coil(3)),
                    rung(
                        &[&[Open(2)]],
                        Count {
                            done: 5,
                            wanted: 4,
                            reset: 6,
                        },
                    ),
                    rung(&[&[Open(5)]], Delay(6, 1500)),
                    rung(&[&[Open(3)], &[Closed(5)]], Coil(4)),
                ],
                Plant::Conveyor {
                    boxes: vec![
                        [2.7, 0.0, 0.0],
                        [1.8, 0.0, 0.0],
                        [0.9, 0.0, 0.0],
                        [0.0, 0.0, 0.0],
                    ],
                    way: 0.0,
                    inside: 0,
                    full: 0.0,
                },
            ),
            "tank" => (
                &["Low", "High", "Pump", "Alarm"],
                vec![true, false],
                vec![
                    rung(&[&[Closed(0)]], Set(2)),
                    rung(&[&[Open(1)]], Reset(2)),
                    rung(&[&[Closed(0)]], Delay(3, 3000)),
                ],
                Plant::Tank {
                    level: 0.4,
                    taken: 0.3,
                },
            ),
            "bench" => (
                &["Button", "Clear", "Edge", "Late", "Third"],
                vec![false, false],
                vec![
                    rung(&[&[Open(0)]], Rise(2)),
                    rung(&[&[Open(0)]], Delay(3, 800)),
                    rung(
                        &[&[Open(0)]],
                        Count {
                            done: 4,
                            wanted: 3,
                            reset: 1,
                        },
                    ),
                ],
                Plant::Bench,
            ),
            _ => return Err(format!("there is no machine named {name}")),
        };
        Ok(Self {
            controller: Controller::new(rungs, names.len()).map_err(text)?,
            names,
            wires,
            plant,
        })
    }

    /// The names of all bits. The inputs come first.
    #[must_use]
    pub fn names(&self) -> Vec<String> {
        self.names.iter().map(|&name| name.to_owned()).collect()
    }

    /// The program, one line of text for each rung, as in `Start | Motor & Stop = Coil Motor`.
    /// A slash in front of a name is a contact that is closed while the bit is off.
    #[must_use]
    pub fn program(&self) -> Vec<String> {
        let name = |bit: usize| self.names[bit];
        let contact = |contact: &Contact| match *contact {
            Contact::Open(bit) => name(bit).to_owned(),
            Contact::Closed(bit) => format!("/{}", name(bit)),
        };
        let output = |output: Output| match output {
            Output::Coil(bit) => format!("Coil {}", name(bit)),
            Output::Set(bit) => format!("Set {}", name(bit)),
            Output::Reset(bit) => format!("Reset {}", name(bit)),
            Output::Rise(bit) => format!("Rise {}", name(bit)),
            Output::Delay(bit, wanted) => format!("Delay {} {wanted}", name(bit)),
            Output::Count {
                done,
                wanted,
                reset,
            } => format!("Count {} {wanted} {}", name(done), name(reset)),
        };
        let rungs = self.controller.rungs().iter();
        rungs
            .map(|rung| {
                let blocks: Vec<_> = rung
                    .blocks
                    .iter()
                    .map(|block| block.iter().map(contact).collect::<Vec<_>>().join(" | "))
                    .collect();
                format!("{} = {}", blocks.join(" & "), output(rung.output))
            })
            .collect()
    }

    /// Puts the wire of an input on or off, as a button does.
    pub fn wire(&mut self, input: usize, on: bool) {
        if let Some(wire) = self.wires.get_mut(input) {
            *wire = on;
        }
    }

    /// How much water somebody takes out of the tank, from 0 to 1.
    pub fn take(&mut self, amount: f64) {
        if let Plant::Tank { taken, .. } = &mut self.plant {
            *taken = amount.clamp(0.0, 1.0);
        }
    }

    /// Moves the machine for some milliseconds, and then runs one scan.
    pub fn scan(&mut self, milliseconds: u32) {
        let seconds = f64::from(milliseconds) / 1000.0;
        self.plant
            .go(self.controller.bits(), &mut self.wires, seconds);
        self.controller.scan(&self.wires, milliseconds);
    }

    /// The wires of the inputs, which the next scan will read.
    #[must_use]
    pub fn wires(&self) -> Vec<u8> {
        self.wires.iter().map(|&on| on.into()).collect()
    }

    /// All bits after the last scan.
    #[must_use]
    pub fn bits(&self) -> Vec<u8> {
        self.controller.bits().iter().map(|&on| on.into()).collect()
    }

    /// Whether there was power at the output of each rung.
    #[must_use]
    pub fn powers(&self) -> Vec<u8> {
        let memories = self.controller.memories().iter();
        memories.map(|memory| memory.power.into()).collect()
    }

    /// The milliseconds or the count of each rung.
    #[must_use]
    pub fn values(&self) -> Vec<u32> {
        let memories = self.controller.memories().iter();
        memories.map(|memory| memory.value).collect()
    }

    /// The state of the machine: speed and angle of the motor, way of the belt, boxes in the
    /// carton, its shift and the places of the boxes, or the level of the tank.
    #[must_use]
    pub fn plant(&self) -> Vec<f64> {
        self.plant.state()
    }
}

// ---------------------------------------------------------------------------------------------
// Drawings
// ---------------------------------------------------------------------------------------------

/// Points on a circle with the radius 1, as pairs of cosine and sine.
fn circle(corners: u32) -> impl Iterator<Item = (f64, f64)> + Clone {
    (0..corners).map(move |i| {
        let (sin, cos) = (TAU * f64::from(i) / f64::from(corners)).sin_cos();
        (cos, sin)
    })
}

/// An angle of two plates with a round hole in each of them, 60 × 50 × 40 mm.
fn bracket() -> Result<Solid, SolidError> {
    const ROUND: u32 = 20;
    let profile = [
        [0., 0.],
        [60., 0.],
        [60., 10.],
        [10., 10.],
        [10., 50.],
        [0., 50.],
    ];
    let ring = |place: &dyn Fn(f64, f64) -> Point| -> Vec<Point> {
        circle(ROUND)
            .map(|(c, s)| place(8.0 * c, 8.0 * s))
            .collect()
    };
    let reversed = |mut corners: Vec<Point>| {
        corners.reverse();
        corners
    };
    // The hole in the lower plate goes up, and the one in the upright plate goes to the right.
    let floor = |y: f64| ring(&move |a, b| [36.0 + a, y, 20.0 + b]);
    let wall = |x: f64| ring(&move |a, b| [x, 31.0 + a, 20.0 + b]);
    let lift = |z: f64| -> Vec<Point> { profile.iter().map(|&[x, y]| [x, y, z]).collect() };
    let mut faces = vec![
        vec![lift(40.0)],
        vec![reversed(lift(0.0))],
        // Below, and on the lower plate. Seen from its side, each hole runs clockwise.
        vec![
            vec![[0., 0., 0.], [60., 0., 0.], [60., 0., 40.], [0., 0., 40.]],
            reversed(floor(0.0)),
        ],
        vec![
            vec![
                [10., 10., 40.],
                [60., 10., 40.],
                [60., 10., 0.],
                [10., 10., 0.],
            ],
            floor(10.0),
        ],
        // Left of the upright plate, and right of it.
        vec![
            vec![[0., 0., 0.], [0., 0., 40.], [0., 50., 40.], [0., 50., 0.]],
            wall(0.0),
        ],
        vec![
            vec![
                [10., 10., 0.],
                [10., 50., 0.],
                [10., 50., 40.],
                [10., 10., 40.],
            ],
            reversed(wall(10.0)),
        ],
        vec![vec![
            [0., 50., 40.],
            [10., 50., 40.],
            [10., 50., 0.],
            [0., 50., 0.],
        ]],
        vec![vec![
            [60., 0., 40.],
            [60., 0., 0.],
            [60., 10., 0.],
            [60., 10., 40.],
        ]],
    ];
    let mut tunnel = |from: Vec<Point>, to: Vec<Point>| {
        for i in 0..from.len() {
            let next = (i + 1) % from.len();
            faces.push(vec![vec![from[i], from[next], to[next], to[i]]]);
        }
    };
    tunnel(floor(0.0), floor(10.0));
    tunnel(wall(10.0), wall(0.0));
    Solid::new(&faces)
}

/// A part with flat faces, and its pictures.
#[wasm_bindgen]
pub struct DrawingPart {
    solid: Solid,
}

#[wasm_bindgen]
impl DrawingPart {
    /// One of `bracket`, `steps` and `wedge`.
    #[wasm_bindgen(constructor)]
    pub fn new(name: &str) -> Result<Self, String> {
        let solid = match name {
            "bracket" => bracket(),
            "steps" => {
                let outline = [
                    [0., 0.],
                    [60., 0.],
                    [60., 12.],
                    [40., 12.],
                    [40., 26.],
                    [20., 26.],
                    [20., 40.],
                    [0., 40.],
                ];
                let hole: Vec<_> = circle(20)
                    .map(|(c, s)| [11.0 + 5.0 * c, 13.0 + 5.0 * s])
                    .collect();
                Solid::extrude(&outline, &[&hole], 30.0)
            }
            "wedge" => {
                let outline = [[0., 0.], [55., 0.], [55., 8.], [0., 36.]];
                let hole = [[8., 8.], [20., 8.], [20., 18.], [8., 18.]];
                Solid::extrude(&outline, &[&hole], 28.0)
            }
            _ => return Err(format!("there is no part named {name}")),
        };
        solid.map(|solid| Self { solid }).map_err(text)
    }

    /// All corners: x, y and z.
    #[must_use]
    pub fn points(&self) -> Vec<f64> {
        self.solid.points().iter().flatten().copied().collect()
    }

    /// All corners in a picture: right, up and toward the viewer.
    #[must_use]
    pub fn seen(&self, yaw: f64, pitch: f64) -> Vec<f64> {
        let view = View::around(yaw, pitch);
        let points = self.solid.points().iter();
        points.flat_map(|&p| view.project(p)).collect()
    }

    /// The two corners of each edge, and 1 if it belongs into this picture.
    #[must_use]
    pub fn edges(&self, yaw: f64, pitch: f64) -> Vec<u32> {
        let picture = self.solid.look(View::around(yaw, pitch));
        let edges = self.solid.edges().iter();
        edges
            .flat_map(|e| [e.ends[0], e.ends[1], picture.draws(e).into()])
            .collect()
    }

    /// The lines of a picture: two ends, and 1 if the line is hidden.
    #[must_use]
    pub fn lines(&self, yaw: f64, pitch: f64) -> Vec<f64> {
        flat(&self.solid.look(View::around(yaw, pitch)).lines())
    }

    /// The faces that look at the viewer, from back to front. Each has its number, its normal, the
    /// number of its corners, and the corners as steps: two ends each.
    #[must_use]
    pub fn faces(&self, yaw: f64, pitch: f64) -> Vec<f64> {
        let view = View::around(yaw, pitch);
        let picture = self.solid.look(view);
        let mut out = Vec::new();
        for face in picture.painting_order() {
            let border = self.solid.border(face);
            out.push(face as f64);
            out.extend(self.solid.normal(face));
            out.push(border.len() as f64);
            for &id in border.iter().flatten() {
                let [x, y, _] = view.project(self.solid.points()[id as usize]);
                out.extend([x, y]);
            }
        }
        out
    }

    /// What hides an edge: for each face that looks at the viewer its number, the number of hidden
    /// stretches, and the stretches from 0 to 1. The last entry has the number −1 and the union.
    pub fn cuts(&self, yaw: f64, pitch: f64, edge: usize) -> Result<Vec<f64>, String> {
        let edge = self
            .solid
            .edges()
            .get(edge)
            .ok_or("there is no such edge")?;
        let picture = self.solid.look(View::around(yaw, pitch));
        let mut out = Vec::new();
        let mut add = |face: f64, stretches: &[[f64; 2]]| {
            out.extend([face, stretches.len() as f64]);
            out.extend(stretches.iter().flatten());
        };
        for face in (0..self.solid.faces()).filter(|&f| picture.faces_viewer(f)) {
            add(face as f64, &picture.hidden_by(edge, face));
        }
        add(-1.0, &picture.hidden(edge));
        Ok(out)
    }

    /// The sheet with three views: width, height and depth, and then for the front, the top and the
    /// side view its corner, its size, the number of its lines, and the lines.
    #[must_use]
    pub fn sheet(&self, first_angle: bool, gap: f64) -> Vec<f64> {
        let sheet = self.solid.sheet(projection(first_angle), gap);
        let mut out = sheet.extent.to_vec();
        for placed in [&sheet.front, &sheet.top, &sheet.side] {
            out.extend(placed.corner);
            out.extend(placed.size);
            out.push(placed.lines.len() as f64);
            out.extend(flat(&placed.lines));
        }
        out
    }

    /// Where a corner of the part is in the front, the top and the side view.
    pub fn spots(&self, point: usize, first_angle: bool, gap: f64) -> Result<Vec<f64>, String> {
        let points = self.solid.points();
        let &point = points.get(point).ok_or("there is no such corner")?;
        let sheet = self.solid.sheet(projection(first_angle), gap);
        let spot = |placed: &Placed| {
            let seen = |p: Point| placed.view.project(p);
            let low = |k: usize| points.iter().map(|&p| seen(p)[k]).fold(f64::MAX, f64::min);
            [0, 1].map(|k| placed.corner[k] + seen(point)[k] - low(k))
        };
        Ok([&sheet.front, &sheet.top, &sheet.side]
            .into_iter()
            .flat_map(spot)
            .collect())
    }
}

fn projection(first_angle: bool) -> Projection {
    if first_angle {
        Projection::FirstAngle
    } else {
        Projection::ThirdAngle
    }
}

fn flat(lines: &[algorithms::circuits::drawing::Line]) -> Vec<f64> {
    let numbers = |l: &algorithms::circuits::drawing::Line| {
        let hidden = if l.hidden { 1.0 } else { 0.0 };
        [l.from[0], l.from[1], l.to[0], l.to[1], hidden]
    };
    lines.iter().flat_map(numbers).collect()
}
