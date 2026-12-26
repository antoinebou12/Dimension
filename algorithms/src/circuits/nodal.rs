//! Circuit simulation in the way of SPICE: modified nodal analysis.
//!
//! The unknowns are the voltages of all nodes, and the currents of voltage sources and coils. Each
//! part adds a few numbers to a system of linear equations, its stamp. For a short step in time,
//! capacitors and coils behave like a resistor with a source. A diode is replaced by the tangent
//! of its curve, again and again until nothing changes (Newton's method). One step solves a dense
//! system in O(n³), which is fast for circuits with up to about a hundred nodes.
//!
//! Ho, Ruehli and Brennan, *The Modified Nodal Approach to Network Analysis*, 1975.

use crate::linear::{Singular, solve_in_place};
use std::f64::consts::TAU;
use std::fmt;

/// The voltage of a source over time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Wave {
    /// Always the same voltage, like a battery.
    Steady(f64),
    /// A sine wave with this height, and this many periods per second.
    Sine(f64, f64),
    /// Switches between 0 and this voltage, with this many periods per second. Starts high.
    Square(f64, f64),
}

impl Wave {
    /// The voltage at a time in seconds.
    #[must_use]
    pub fn at(self, time: f64) -> f64 {
        match self {
            Self::Steady(volts) => volts,
            Self::Sine(volts, frequency) => volts * (TAU * frequency * time).sin(),
            Self::Square(volts, frequency) => {
                let high = (frequency * time).rem_euclid(1.0) < 0.5;
                if high { volts } else { 0.0 }
            }
        }
    }
}

/// What a part does, with its value in ohms, farads, henries, volts or amperes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    /// The voltage is the current times the resistance.
    Resistor(f64),
    /// The current is the capacitance times the change of the voltage.
    Capacitor(f64),
    /// The voltage is the inductance times the change of the current.
    Inductor(f64),
    /// Keeps the voltage of node `a` above node `b`.
    Voltage(Wave),
    /// Keeps a current from node `a` to node `b`.
    Current(f64),
    /// Lets the current flow from node `a` to node `b`, but not back.
    Diode,
}

/// A part between two nodes. Node 0 is the ground, with 0 volts.
///
/// Its voltage is that of `a` minus that of `b`, and its current counts from `a` to `b`. So a
/// battery that works has a negative current.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Part {
    /// What it does.
    pub kind: Kind,
    /// The first node.
    pub a: usize,
    /// The second node.
    pub b: usize,
}

impl Part {
    /// A part from node `a` to node `b`.
    #[must_use]
    pub const fn new(kind: Kind, a: usize, b: usize) -> Self {
        Self { kind, a, b }
    }
}

/// How a step in time replaces the change of a voltage or current.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    /// Uses the change at the end of the step. Half of the step gives half of the error. It damps
    /// oscillations that should go on.
    BackwardEuler,
    /// Uses the mean of the changes at both ends. Half of the step gives a quarter of the error.
    Trapezoidal,
}

/// Why a circuit has no solution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CircuitError {
    /// The value of this part is not a finite number, or a resistance, capacitance or inductance
    /// is not above 0.
    Value {
        /// The index of the part.
        part: usize,
    },
    /// Nothing determines the voltage of this node. Usually it has no path to the ground.
    Voltage {
        /// The number of the node.
        node: usize,
    },
    /// Nothing determines the current of this part. Usually voltage sources form a loop.
    Current {
        /// The index of the part.
        part: usize,
    },
    /// The diodes did not settle.
    Diodes,
}

impl fmt::Display for CircuitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Value { part } => write!(f, "part {part} has an impossible value"),
            Self::Voltage { node } => write!(f, "nothing determines the voltage of node {node}"),
            Self::Current { part } => write!(f, "nothing determines the current of part {part}"),
            Self::Diodes => write!(f, "the diodes did not settle"),
        }
    }
}

impl std::error::Error for CircuitError {}

/// A part for the duration of one step: a straight line between voltage and current.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Model {
    /// current = conductance · voltage + `extra`
    Flow {
        /// In siemens, which is 1 / ohm.
        conductance: f64,
        /// In amperes.
        extra: f64,
    },
    /// voltage = resistance · current + `extra`, where the current is an unknown of its own.
    Force {
        /// In ohms.
        resistance: f64,
        /// In volts.
        extra: f64,
    },
}

/// A system of linear equations that grows part by part.
///
/// The first rows say that the currents at node 1, 2, … add up to 0 (Kirchhoff). The other rows
/// hold the equation of a part with a [`Model::Force`].
#[derive(Debug, Clone, PartialEq)]
pub struct Equations {
    /// Row by row, one column for each unknown.
    pub matrix: Vec<f64>,
    /// The right side.
    pub right: Vec<f64>,
}

impl Equations {
    /// Equations with this many unknowns, all of them zero.
    #[must_use]
    pub fn new(unknowns: usize) -> Self {
        Self {
            matrix: vec![0.0; unknowns * unknowns],
            right: vec![0.0; unknowns],
        }
    }

    fn clear(&mut self) {
        self.matrix.fill(0.0);
        self.right.fill(0.0);
    }

    /// Adds a part between the nodes `a` and `b`: its stamp.
    ///
    /// `own` is the row for its own current, which only a [`Model::Force`] uses.
    pub fn stamp(&mut self, model: Model, a: usize, b: usize, own: usize) {
        let unknowns = self.right.len();
        // The ground has no row and no column, because its voltage is known.
        let ends = [(a, 1.0), (b, -1.0)];
        let ends = ends.into_iter().filter(|end| end.0 > 0);
        match model {
            Model::Flow { conductance, extra } => {
                for (row, sign) in ends.clone() {
                    for (column, other) in ends.clone() {
                        self.matrix[(row - 1) * unknowns + column - 1] +=
                            sign * other * conductance;
                    }
                    self.right[row - 1] -= sign * extra;
                }
            }
            Model::Force { resistance, extra } => {
                for (node, sign) in ends {
                    self.matrix[(node - 1) * unknowns + own] += sign;
                    self.matrix[own * unknowns + node - 1] += sign;
                }
                self.matrix[own * unknowns + own] -= resistance;
                self.right[own] += extra;
            }
        }
    }
}

/// Parts and their state at one point in time.
///
/// # Examples
///
/// ```
/// use algorithms::circuits::nodal::{Circuit, Kind, Part, Wave};
///
/// // Two resistors share 9 volts.
/// let mut circuit = Circuit::new(vec![
///     Part::new(Kind::Voltage(Wave::Steady(9.0)), 1, 0),
///     Part::new(Kind::Resistor(1000.0), 1, 2),
///     Part::new(Kind::Resistor(2000.0), 2, 0),
/// ])?;
/// circuit.settle()?;
/// assert!((circuit.voltage(2) - 6.0).abs() < 1e-12);
/// assert!((circuit.current(1) - 0.003).abs() < 1e-15);
/// # Ok::<(), algorithms::circuits::nodal::CircuitError>(())
/// ```
#[derive(Debug, Clone)]
pub struct Circuit {
    parts: Vec<Part>,
    /// The number of nodes without the ground.
    nodes: usize,
    /// The row for the current of each part that needs one, and otherwise 0.
    own: Vec<usize>,
    time: f64,
    /// Whether the voltages and currents of the last step are known.
    started: bool,
    /// Voltage and current of each part.
    state: Vec<(f64, f64)>,
    /// The voltage at which each diode is replaced by its tangent.
    guess: Vec<f64>,
    solution: Vec<f64>,
    equations: Equations,
}

/// Current of a diode in the wrong direction, in amperes.
const LEAK: f64 = 1e-12;
/// The voltage that makes the current of a diode e times as large, at 27 °C.
const THERMAL: f64 = 0.025_85;

impl Circuit {
    /// A circuit at time 0 without any charge or current.
    ///
    /// # Errors
    ///
    /// [`CircuitError::Value`] if a value makes no sense.
    pub fn new(parts: Vec<Part>) -> Result<Self, CircuitError> {
        for (i, part) in parts.iter().enumerate() {
            check(part.kind, i)?;
        }
        let nodes = parts.iter().map(|p| p.a.max(p.b)).max().unwrap_or(0);
        let mut unknowns = nodes;
        let mut own = vec![0; parts.len()];
        for (row, part) in own.iter_mut().zip(&parts) {
            if matches!(part.kind, Kind::Voltage(_) | Kind::Inductor(_)) {
                *row = unknowns;
                unknowns += 1;
            }
        }
        Ok(Self {
            nodes,
            own,
            time: 0.0,
            started: false,
            state: vec![(0.0, 0.0); parts.len()],
            guess: vec![0.0; parts.len()],
            solution: vec![0.0; unknowns],
            equations: Equations::new(unknowns),
            parts,
        })
    }

    /// The parts, in the order of [`new`](Self::new).
    #[must_use]
    pub fn parts(&self) -> &[Part] {
        &self.parts
    }

    /// The number of nodes without the ground.
    #[must_use]
    pub fn nodes(&self) -> usize {
        self.nodes
    }

    /// Seconds since the start.
    #[must_use]
    pub fn time(&self) -> f64 {
        self.time
    }

    /// The voltage of a node against the ground.
    #[must_use]
    pub fn voltage(&self, node: usize) -> f64 {
        if node == 0 {
            0.0
        } else {
            self.solution[node - 1]
        }
    }

    /// The current through a part, from its node `a` to its node `b`.
    #[must_use]
    pub fn current(&self, part: usize) -> f64 {
        self.state[part].1
    }

    /// Gives a part a new value, while its charge or current stays.
    ///
    /// # Errors
    ///
    /// [`CircuitError::Value`] if the value makes no sense.
    ///
    /// # Panics
    ///
    /// If the new kind is not the old one with another value.
    pub fn change(&mut self, part: usize, kind: Kind) -> Result<(), CircuitError> {
        let old = &mut self.parts[part].kind;
        assert_eq!(std::mem::discriminant(old), std::mem::discriminant(&kind));
        check(kind, part)?;
        *old = kind;
        Ok(())
    }

    /// Goes forward in time.
    ///
    /// The first step always uses [`Rule::BackwardEuler`], because the trapezoidal rule needs the
    /// currents before the step. This does not change its order of accuracy.
    ///
    /// # Errors
    ///
    /// If the equations have no solution. The state then stays at the old time.
    pub fn step(&mut self, seconds: f64, rule: Rule) -> Result<(), CircuitError> {
        let rule = if self.started {
            rule
        } else {
            Rule::BackwardEuler
        };
        self.solve(seconds, rule)?;
        self.time += seconds;
        self.started = true;
        Ok(())
    }

    /// Finds the state that does not change any more, for the present voltage of the sources.
    /// Capacitors are full, and coils are just wires.
    ///
    /// # Errors
    ///
    /// If the equations have no solution.
    pub fn settle(&mut self) -> Result<(), CircuitError> {
        // In a step without end, every change per second is 0.
        self.solve(f64::INFINITY, Rule::BackwardEuler)?;
        self.started = true;
        Ok(())
    }

    fn solve(&mut self, seconds: f64, rule: Rule) -> Result<(), CircuitError> {
        let time = if seconds.is_finite() {
            self.time + seconds
        } else {
            self.time
        };
        for _ in 0..100 {
            self.equations.clear();
            for (i, part) in self.parts.iter().enumerate() {
                let model = self.model(i, time, seconds, rule);
                self.equations.stamp(model, part.a, part.b, self.own[i]);
            }
            let Equations { matrix, right } = &mut self.equations;
            if let Err(Singular { column }) = solve_in_place(matrix, right) {
                return Err(if column < self.nodes {
                    CircuitError::Voltage { node: column + 1 }
                } else {
                    let part = self.own.iter().rposition(|&row| row == column);
                    CircuitError::Current {
                        part: part.unwrap_or(0),
                    }
                });
            }
            if self.improve_guesses() {
                self.finish(time, seconds, rule);
                return Ok(());
            }
        }
        Err(CircuitError::Diodes)
    }

    /// What a part does during a step that ends at `time`.
    #[must_use]
    pub fn model(&self, part: usize, time: f64, seconds: f64, rule: Rule) -> Model {
        let (voltage, current) = self.state[part];
        // Trapezoidal: half of the change comes from the start of the step, where it is known.
        let (factor, known) = match rule {
            Rule::BackwardEuler => (1.0, 0.0),
            Rule::Trapezoidal => (2.0, 1.0),
        };
        match self.parts[part].kind {
            Kind::Resistor(ohms) => Model::Flow {
                conductance: 1.0 / ohms,
                extra: 0.0,
            },
            Kind::Capacitor(farads) => {
                let conductance = factor * farads / seconds;
                Model::Flow {
                    conductance,
                    extra: -conductance * voltage - known * current,
                }
            }
            Kind::Inductor(henries) => {
                let resistance = factor * henries / seconds;
                Model::Force {
                    resistance,
                    extra: -resistance * current - known * voltage,
                }
            }
            Kind::Voltage(wave) => Model::Force {
                resistance: 0.0,
                extra: wave.at(time),
            },
            Kind::Current(amperes) => Model::Flow {
                conductance: 0.0,
                extra: amperes,
            },
            Kind::Diode => {
                // The curve is LEAK · (exp(v / THERMAL) − 1), and this is its tangent.
                let guess = self.guess[part];
                let growth = (guess / THERMAL).exp();
                let conductance = LEAK * growth / THERMAL;
                Model::Flow {
                    conductance,
                    extra: LEAK * (growth - 1.0) - conductance * guess,
                }
            }
        }
    }

    /// Compares the new voltage of each diode with the guess behind its tangent, and moves the
    /// guess. True if all of them were right.
    fn improve_guesses(&mut self) -> bool {
        let mut right = true;
        for (part, guess) in self.parts.iter().zip(&mut self.guess) {
            if part.kind != Kind::Diode {
                continue;
            }
            let mut next = across(part, &self.equations.right);
            // Above the bend, the tangent is far too flat, and the next exponential would explode.
            // So go to the place where the curve has the current that the tangent promises.
            let bend = THERMAL * (THERMAL / LEAK).ln();
            if next > bend {
                let from = guess.max(bend);
                next = from + THERMAL * ((next - from) / THERMAL).max(-0.9).ln_1p();
            }
            right &= (next - *guess).abs() < 1e-9;
            *guess = next;
        }
        right
    }

    /// Stores the solution, and the voltage and current of each part for the next step.
    fn finish(&mut self, time: f64, seconds: f64, rule: Rule) {
        self.solution.copy_from_slice(&self.equations.right);
        for i in 0..self.parts.len() {
            let voltage = across(&self.parts[i], &self.solution);
            let current = match self.model(i, time, seconds, rule) {
                Model::Flow { conductance, extra } => conductance * voltage + extra,
                Model::Force { .. } => self.solution[self.own[i]],
            };
            self.state[i] = (voltage, current);
        }
    }
}

/// The voltage between the ends of a part.
fn across(part: &Part, solution: &[f64]) -> f64 {
    let [a, b] = [part.a, part.b].map(|node| match node {
        0 => 0.0,
        _ => solution[node - 1],
    });
    a - b
}

fn check(kind: Kind, part: usize) -> Result<(), CircuitError> {
    let fine = match kind {
        Kind::Resistor(x) | Kind::Capacitor(x) | Kind::Inductor(x) => x.is_finite() && x > 0.0,
        Kind::Voltage(Wave::Steady(x)) | Kind::Current(x) => x.is_finite(),
        Kind::Voltage(Wave::Sine(x, f) | Wave::Square(x, f)) => x.is_finite() && f.is_finite(),
        Kind::Diode => true,
    };
    if fine {
        Ok(())
    } else {
        Err(CircuitError::Value { part })
    }
}
