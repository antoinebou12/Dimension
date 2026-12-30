//! Circuits and machines: electric circuits, ladder logic with small plants, and drawings.

use algorithms::circuits::drawing::{Placed, Point, Projection, Solid, View};
use algorithms::circuits::machines::{Machine, Plant};
use algorithms::circuits::nodal::{Circuit, Equations, Kind, Model, Part, Rule, Wave};
use algorithms::circuits::solids::{bracket, steps, wedge};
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

/// A controller with its program and its machine.
#[wasm_bindgen]
pub struct PlcMachine {
    machine: Machine,
}

#[wasm_bindgen]
impl PlcMachine {
    /// One of `motor`, `conveyor`, `tank` and `bench`.
    #[wasm_bindgen(constructor)]
    pub fn new(name: &str) -> Result<Self, String> {
        let machine = match name {
            "motor" => Machine::motor(),
            "conveyor" => Machine::conveyor(),
            "tank" => Machine::tank(),
            "bench" => Machine::bench(),
            _ => return Err(format!("there is no machine named {name}")),
        };
        Ok(Self { machine })
    }

    /// The names of all bits. The inputs come first.
    #[must_use]
    pub fn names(&self) -> Vec<String> {
        let names = self.machine.names().iter();
        names.map(|&name| name.to_owned()).collect()
    }

    /// The program, one line of text for each rung, as in `Start | Motor & Stop = Coil Motor`.
    /// A slash in front of a name is a contact that is closed while the bit is off.
    #[must_use]
    pub fn program(&self) -> Vec<String> {
        self.machine.program()
    }

    /// Puts the wire of an input on or off, as a button does.
    pub fn wire(&mut self, input: usize, on: bool) {
        if let Some(wire) = self.machine.wires.get_mut(input) {
            *wire = on;
        }
    }

    /// How much water somebody takes out of the tank, from 0 to 1.
    pub fn take(&mut self, amount: f64) {
        if let Plant::Tank { taken, .. } = &mut self.machine.plant {
            *taken = amount.clamp(0.0, 1.0);
        }
    }

    /// Moves the machine for some milliseconds, and then runs one scan.
    pub fn scan(&mut self, milliseconds: u32) {
        self.machine.scan(milliseconds);
    }

    /// The wires of the inputs, which the next scan will read.
    #[must_use]
    pub fn wires(&self) -> Vec<u8> {
        self.machine.wires.iter().map(|&on| on.into()).collect()
    }

    /// All bits after the last scan.
    #[must_use]
    pub fn bits(&self) -> Vec<u8> {
        let bits = self.machine.controller().bits().iter();
        bits.map(|&on| on.into()).collect()
    }

    /// Whether there was power at the output of each rung.
    #[must_use]
    pub fn powers(&self) -> Vec<u8> {
        let memories = self.machine.controller().memories().iter();
        memories.map(|memory| memory.power.into()).collect()
    }

    /// The milliseconds or the count of each rung.
    #[must_use]
    pub fn values(&self) -> Vec<u32> {
        let memories = self.machine.controller().memories().iter();
        memories.map(|memory| memory.value).collect()
    }

    /// The state of the machine: speed and angle of the motor, way of the belt, boxes in the
    /// carton, its shift and the places of the boxes, or the level of the tank.
    #[must_use]
    pub fn plant(&self) -> Vec<f64> {
        match &self.machine.plant {
            Plant::Motor { speed, angle } => vec![*speed, *angle],
            Plant::Conveyor {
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
            Plant::Tank { level, .. } => vec![*level],
            Plant::Bench => Vec::new(),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Drawings
// ---------------------------------------------------------------------------------------------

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
            "steps" => steps(),
            "wedge" => wedge(),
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
