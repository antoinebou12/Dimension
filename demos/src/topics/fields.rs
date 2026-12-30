//! Bindings of `algorithms::fields` for its pages.
//!
//! The pages count in the units of a desk: centimeters, nanocoulombs and milliteslas. Pictures come
//! as red, green, blue and opacity for each pixel, with colors from a table of the page.

use algorithms::fields::blending;
use algorithms::fields::boris::Particle;
use algorithms::fields::diffusion::{ConjugateGradient, MAX_RATE, POISSON, Plate, best_overshoot};
use algorithms::fields::electric::{self, Charge, PERMITTIVITY};
use algorithms::fields::lines::{contour, trace};
use algorithms::fields::magnetic::{self, Wire};
use algorithms::fields::multigrid::Multigrid;
use algorithms::fields::waves::{self, Tank, TightString};
use algorithms::mechanics::integrators::Method;
use algorithms::statistic::Pcg32;
use std::f64::consts::{PI, TAU};
use wasm_bindgen::prelude::*;

const CENTI: f64 = 1e-2;
const NANO: f64 = 1e-9;

/// Colors for values from −1 to 1. The table has red, green and blue for 256 steps from −1 to 1.
pub(super) fn colored(values: impl Iterator<Item = f64>, table: &[u8]) -> Result<Vec<u8>, String> {
    let (colors, _) = table.as_chunks::<3>();
    if colors.len() != 256 {
        return Err(format!(
            "a color table has 256 colors, not {}",
            colors.len()
        ));
    }
    let color = |value: f64| {
        let [r, g, b] = colors[(127.5 * (value + 1.0)).clamp(0.0, 255.0) as usize];
        [r, g, b, 255]
    };
    Ok(values.flat_map(color).collect())
}

/// Middle of the pixels of a picture that shows the plane z = 0 from `-half` to `half`, in meters.
/// The first row is the top.
fn pixels(half: [f64; 2], columns: usize, rows: usize) -> impl Iterator<Item = [f64; 3]> {
    (0..columns * rows).map(move |i| pixel(half, columns, rows, i))
}

fn pixel(half: [f64; 2], columns: usize, rows: usize, i: usize) -> [f64; 3] {
    let part = |k: usize, n: usize| 2.0 * (k as f64 + 0.5) / n as f64 - 1.0;
    let (x, y) = (part(i % columns, columns), part(i / columns, rows));
    [x * half[0] * CENTI, -y * half[1] * CENTI, 0.0]
}

/// Lines as one flat array: the number of points of each line, and then x and y of each point in
/// centimeters.
fn flat_lines(lines: &[Vec<[f64; 3]>]) -> Vec<f64> {
    let flat = |line: &Vec<[f64; 3]>| {
        let points = line.iter().flat_map(|p| [p[0] / CENTI, p[1] / CENTI]);
        std::iter::once(line.len() as f64)
            .chain(points)
            .collect::<Vec<_>>()
    };
    lines.iter().flat_map(flat).collect()
}

/// Point charges in the plane of the page, in centimeters and nanocoulombs.
#[wasm_bindgen]
pub struct PointCharges {
    charges: Vec<Charge>,
}

#[wasm_bindgen]
impl PointCharges {
    /// Takes x, y and the charge of each.
    #[wasm_bindgen(constructor)]
    pub fn new(flat: &[f64]) -> Self {
        let charge = |&[x, y, amount]: &[f64; 3]| Charge {
            place: [x * CENTI, y * CENTI, 0.0],
            amount: amount * NANO,
        };
        Self {
            charges: flat.as_chunks::<3>().0.iter().map(charge).collect(),
        }
    }

    /// Potential in volts at a place in the plane.
    pub fn potential(&self, x: f64, y: f64) -> f64 {
        electric::potential(&self.charges, [x * CENTI, y * CENTI, 0.0])
    }

    /// Field in volts per meter at a place in the plane.
    pub fn field(&self, x: f64, y: f64) -> Vec<f64> {
        electric::field(&self.charges, [x * CENTI, y * CENTI, 0.0])[..2].to_vec()
    }

    /// Picture of the potential. A place with `middle` volts gets half of the color.
    pub fn picture(
        &self,
        half_width: f64,
        half_height: f64,
        columns: usize,
        rows: usize,
        middle: f64,
        table: &[u8],
    ) -> Result<Vec<u8>, String> {
        let volts = pixels([half_width, half_height], columns, rows)
            .map(|at| electric::potential(&self.charges, at));
        colored(volts.map(|v| v / (v.abs() + middle)), table)
    }

    /// The potential as heights from 0 to 1 at the corners of a grid that reaches the edge, row by row
    /// from the top. No potential is 0.5, and a place with `middle` volts is halfway to the end.
    pub fn heights(
        &self,
        half_width: f64,
        half_height: f64,
        columns: usize,
        rows: usize,
        middle: f64,
    ) -> Vec<f32> {
        // The middles of the outer pixels are on the edge.
        let wider = |half: f64, count: usize| half * count as f64 / (count.max(2) - 1) as f64;
        let half = [wider(half_width, columns), wider(half_height, rows)];
        let height = |at| {
            let volts = electric::potential(&self.charges, at);
            (0.5 + 0.5 * volts / (volts.abs() + middle)) as f32
        };
        pixels(half, columns, rows).map(height).collect()
    }

    /// Lines of equal potential, four numbers for each piece.
    #[wasm_bindgen(js_name = equalPotential)]
    pub fn equal_potential(
        &self,
        half_width: f64,
        half_height: f64,
        columns: usize,
        rows: usize,
        volts: &[f64],
    ) -> Vec<f64> {
        let half = [half_width, half_height];
        let values: Vec<f64> = pixels(half, columns, rows)
            .map(|at| electric::potential(&self.charges, at))
            .collect();
        let x = |c: f64| (2.0 * (c + 0.5) / columns as f64 - 1.0) * half_width;
        let y = |r: f64| (1.0 - 2.0 * (r + 0.5) / rows as f64) * half_height;
        let lines = volts.iter().flat_map(|v| contour(&values, columns, *v));
        lines
            .flat_map(|[a, b, c, d]| [x(a), y(b), x(c), y(d)])
            .collect()
    }

    /// Field lines, with `count` of them for the strongest charge.
    #[wasm_bindgen(js_name = fieldLines)]
    pub fn field_lines(&self, count: usize, radius: f64, reach: f64) -> Vec<f64> {
        let lines =
            electric::field_lines(&self.charges, count.min(200), radius * CENTI, reach * CENTI);
        flat_lines(&lines)
    }

    /// Flux out of a sphere in V·m: of each charge alone, and at the end of all together, added up
    /// over 2 · `rings`² patches.
    pub fn flux(&self, x: f64, y: f64, radius: f64, rings: usize) -> Vec<f64> {
        let (center, radius) = ([x * CENTI, y * CENTI, 0.0], radius * CENTI);
        let flux = |charges| electric::flux_through_sphere(charges, center, radius, rings);
        let alone = self.charges.chunks(1).map(flux);
        alone.chain([flux(&self.charges)]).collect()
    }

    /// The same as the law of Gauss gives it: the charge inside divided by ε₀.
    #[wasm_bindgen(js_name = fluxByGauss)]
    pub fn flux_by_gauss(&self, x: f64, y: f64, radius: f64) -> f64 {
        let center = [x * CENTI, y * CENTI, 0.0];
        electric::charge_inside(&self.charges, center, radius * CENTI) / PERMITTIVITY
    }

    /// The part of the field that goes straight out of a circle, at `count` places around it.
    pub fn outward(&self, x: f64, y: f64, radius: f64, count: usize) -> Vec<f64> {
        let part = |i: usize| {
            let (sin, cos) = (TAU * i as f64 / count as f64).sin_cos();
            let there = self.field(x + radius * cos, y + radius * sin);
            there[0] * cos + there[1] * sin
        };
        (0..count).map(part).collect()
    }
}

/// A small charge that flies through the field of others, without changing them.
#[wasm_bindgen]
pub struct TestCharge {
    /// Place and velocity in meters and seconds.
    state: [f64; 4],
    /// Charge divided by mass, in C/kg.
    charge_per_mass: f64,
    scratch: Vec<f64>,
}

#[wasm_bindgen]
impl TestCharge {
    /// Starts at rest. The charge is in nanocoulombs and the mass in milligrams.
    #[wasm_bindgen(constructor)]
    pub fn new(x: f64, y: f64, charge: f64, mass: f64) -> Self {
        Self {
            state: [x * CENTI, y * CENTI, 0.0, 0.0],
            charge_per_mass: charge * NANO / (mass * 1e-6),
            scratch: Vec::new(),
        }
    }

    /// Flies for `seconds`, in `steps` equal steps.
    pub fn fly(&mut self, others: &PointCharges, seconds: f64, steps: usize) {
        let push = |_t: f64, s: &[f64], out: &mut [f64]| {
            let [x, y, _] = electric::field(&others.charges, [s[0], s[1], 0.0]);
            let factor = self.charge_per_mass;
            out.copy_from_slice(&[s[2], s[3], factor * x, factor * y]);
        };
        let step = seconds / steps as f64;
        for _ in 0..steps {
            Method::Leapfrog.step(push, 0.0, step, &mut self.state, &mut self.scratch);
        }
    }

    /// Place in centimeters and velocity in centimeters per second.
    pub fn state(&self) -> Vec<f64> {
        self.state.iter().map(|v| v / CENTI).collect()
    }
}

/// Wires in space, seen as a cut in the plane z = 0. In centimeters, amperes and milliteslas.
#[wasm_bindgen]
pub struct Wires {
    wires: Vec<Wire>,
    /// Half of the width and height that a picture shows, and its size in pixels.
    half: [f64; 2],
    columns: usize,
    rows: usize,
}

#[wasm_bindgen]
impl Wires {
    /// No wires yet. The two sizes say what the pictures show.
    #[wasm_bindgen(constructor)]
    pub fn new(half_width: f64, half_height: f64, columns: usize, rows: usize) -> Self {
        Self {
            wires: Vec::new(),
            half: [half_width, half_height],
            columns,
            rows,
        }
    }

    /// Adds a coil around the x axis. `turns` · `layers` is the real number of its turns, and all
    /// layers are at the same place.
    #[wasm_bindgen(js_name = addCoil)]
    pub fn add_coil(
        &mut self,
        x: f64,
        radius: f64,
        length: f64,
        turns: usize,
        layers: f64,
        current: f64,
    ) -> Result<(), String> {
        if !(1..=100).contains(&turns) {
            return Err(format!("a coil cannot have {turns} turns"));
        }
        let sides = if turns > 4 { 20 } else { 40 };
        self.wires.push(Wire {
            path: magnetic::coil(x * CENTI, radius * CENTI, length * CENTI, turns, sides),
            current: current * layers,
        });
        Ok(())
    }

    /// Adds a wire of 20 meters that goes through the plane at right angles, towards the reader.
    #[wasm_bindgen(js_name = addLongWire)]
    pub fn add_long_wire(&mut self, x: f64, y: f64, current: f64) {
        let end = |z: f64| [x * CENTI, y * CENTI, z];
        self.wires.push(Wire {
            path: vec![end(-10.0), end(10.0)],
            current,
        });
    }

    /// Field at a place of the plane.
    pub fn field(&self, x: f64, y: f64) -> Vec<f64> {
        let there = magnetic::field(&self.wires, [x * CENTI, y * CENTI, 0.0]);
        vec![1e3 * there[0], 1e3 * there[1]]
    }

    /// The rows `from` up to, but not including, `to` of a picture of the strength. The table is
    /// for strengths from 0 to `strongest`.
    #[wasm_bindgen(js_name = pictureRows)]
    pub fn picture_rows(
        &self,
        from: usize,
        to: usize,
        strongest: f64,
        table: &[u8],
    ) -> Result<Vec<u8>, String> {
        let strength = |i: usize| {
            let at = pixel(self.half, self.columns, self.rows, i);
            let [x, y, _] = magnetic::field(&self.wires, at);
            2e3 * x.hypot(y) / strongest - 1.0
        };
        let cells = from * self.columns..to.min(self.rows) * self.columns;
        colored(cells.map(strength), table)
    }

    /// One field line that starts at a place, as x and y of its points. It goes around once at
    /// most, and ends when it is `reach` centimeters away from the middle. The turns of a coil are
    /// not quite flat, so their field leaves the plane a little. The line leaves out that part.
    pub fn line(&self, x: f64, y: f64, reach: f64) -> Vec<f64> {
        let start = [x * CENTI, y * CENTI, 0.0];
        let limit = reach * CENTI;
        let field = |at| {
            let [x, y, _] = magnetic::field(&self.wires, at);
            [x, y, 0.0]
        };
        let follow = |step: f64| {
            let step = |at: [f64; 3]| (at[0].hypot(at[1]) < limit).then_some(step);
            trace(field, start, step, 700)
        };
        // Stop where the line comes back to its start. If it does not, go the other way too.
        let mut points = follow(0.4 * CENTI);
        let far = |p: &[f64; 3]| (p[0] - start[0]).hypot(p[1] - start[1]);
        match points.iter().skip(4).position(|p| far(p) < 0.25 * CENTI) {
            Some(back) => points.truncate(back + 5),
            None => {
                let before = follow(-0.4 * CENTI);
                points.splice(0..1, before.into_iter().rev());
            }
        }
        let flat = points.iter().flat_map(|p| [p[0], p[1]]);
        flat.map(|v| v / CENTI).collect()
    }
}

/// Field on the axis of a flat coil in milliteslas, from the formula.
#[wasm_bindgen(js_name = loopAxisField)]
pub fn loop_axis_field(radius: f64, ampere_turns: f64, along: f64) -> f64 {
    1e3 * magnetic::loop_axis(radius * CENTI, ampere_turns, along * CENTI)
}

/// Field in the middle of a coil in milliteslas, from the formula.
#[wasm_bindgen(js_name = coilCenterField)]
pub fn coil_center_field(radius: f64, length: f64, turns: usize, current: f64) -> f64 {
    1e3 * magnetic::coil_center(radius * CENTI, length * CENTI, turns, current)
}

/// Field next to a long wire in milliteslas, from the formula.
#[wasm_bindgen(js_name = longWireField)]
pub fn long_wire_field(distance: f64, current: f64) -> f64 {
    1e3 * magnetic::long_wire(distance * CENTI, current)
}

/// Charge of a proton divided by its mass, in C/kg.
const PROTON: f64 = 9.578_833_143e7;

/// Fields for a proton to fly through, with strengths in SI units.
enum Room {
    /// The same field everywhere: along x, and an electric field along y.
    Even { electric: f64, magnetic: f64 },
    /// Two coils that hold the proton between them.
    Bottle(Vec<Wire>),
}

impl Room {
    fn fields(&self, at: [f64; 3]) -> ([f64; 3], [f64; 3]) {
        match self {
            Self::Even { electric, magnetic } => ([0.0, *electric, 0.0], [*magnetic, 0.0, 0.0]),
            Self::Bottle(coils) => ([0.0; 3], magnetic::field(coils, at)),
        }
    }
}

/// Two protons with the same start, one moved by the method of Boris and one by Euler.
#[wasm_bindgen]
pub struct ProtonFlight {
    room: Room,
    boris: Particle,
    euler: Particle,
    start: Particle,
    /// Seconds of one step.
    step: f64,
    steps_per_turn: f64,
}

/// Half of the distance between the coils of the bottle, and their radius, in meters.
const BOTTLE: [f64; 2] = [0.3, 0.15];

#[wasm_bindgen]
impl ProtonFlight {
    /// `kind` is `even`, `across` or `bottle`. The proton starts in the middle with 100 km/s, and
    /// `angle` degrees between its path and the magnetic field.
    #[wasm_bindgen(constructor)]
    pub fn new(kind: &str, angle: f64, steps_per_turn: f64) -> Result<Self, String> {
        let even = |electric| Room::Even {
            electric,
            magnetic: 0.02,
        };
        let room = match kind {
            "even" => even(0.0),
            "across" => even(200.0),
            "bottle" => Room::Bottle(
                [-BOTTLE[0], BOTTLE[0]]
                    .map(|x| Wire {
                        path: magnetic::coil(x, BOTTLE[1], 0.0, 1, 32),
                        current: 40_000.0,
                    })
                    .into(),
            ),
            _ => return Err(format!("unknown room {kind}")),
        };
        if !(3.0..=1000.0).contains(&steps_per_turn) {
            return Err(format!("{steps_per_turn} steps per turn are not possible"));
        }
        let (sin, cos) = angle.to_radians().sin_cos();
        let start = Particle {
            place: [0.0; 3],
            velocity: [1e5 * cos, 0.0, 1e5 * sin],
        };
        let period = TAU / (PROTON * room.fields([0.0; 3]).1[0]);
        Ok(Self {
            room,
            boris: start,
            euler: start,
            start,
            step: period / steps_per_turn,
            steps_per_turn,
        })
    }

    /// Moves both by one step.
    pub fn advance(&mut self) {
        let fields = |at| self.room.fields(at);
        self.boris.boris_step(PROTON, self.step, fields);
        self.euler.euler_step(PROTON, self.step, fields);
    }

    /// Places of both in centimeters.
    pub fn places(&self) -> Vec<f64> {
        let both = [self.boris.place, self.euler.place];
        both.concat().iter().map(|v| v / CENTI).collect()
    }

    /// Energy of both, compared with the start. Motion only, without the electric field.
    pub fn energies(&self) -> Vec<f64> {
        let part = |p: &Particle| (p.speed() / self.start.speed()).powi(2);
        vec![part(&self.boris), part(&self.euler)]
    }

    /// Radius of the turns at the start in centimeters, `m v / q B` with the speed across the field.
    #[wasm_bindgen(getter)]
    pub fn radius(&self) -> f64 {
        let [x, y, z] = self.room.fields([0.0; 3]).1;
        let strength = x.hypot(y).hypot(z);
        let across = self.start.velocity[2];
        across / (PROTON * strength) / CENTI
    }

    /// Time of one turn in microseconds, `2π m / q B`.
    #[wasm_bindgen(getter)]
    pub fn period(&self) -> f64 {
        1e6 * self.step * self.steps_per_turn
    }

    /// Angle in degrees below which the proton gets out of the bottle. Zero in an even field.
    #[wasm_bindgen(getter, js_name = lossAngle)]
    pub fn loss_angle(&self) -> f64 {
        let strength = |x: f64| self.room.fields([x, 0.0, 0.0]).1[0];
        match self.room {
            Room::Even { .. } => 0.0,
            // The strongest place on the axis is next to a coil.
            Room::Bottle(_) => (strength(0.0) / strength(BOTTLE[0]))
                .sqrt()
                .asin()
                .to_degrees(),
        }
    }

    /// Corners of the coils in centimeters, one coil after the other with equally many corners.
    pub fn coils(&self) -> Vec<f64> {
        let wires: &[Wire] = match &self.room {
            Room::Even { .. } => &[],
            Room::Bottle(coils) => coils,
        };
        let corners = wires.iter().flat_map(|wire| wire.path.concat());
        corners.map(|v| v / CENTI).collect()
    }
}

/// A flat tank of water where one cell is one millimeter, and waves run with 25 cm/s.
#[wasm_bindgen]
pub struct WaveTank {
    tank: Tank,
    width: usize,
    height: usize,
    /// Seconds since the start.
    time: f64,
    /// Waves per second.
    frequency: f64,
    /// Places that go up and down in millimeters, with the strength of each.
    sources: Vec<[f64; 3]>,
    /// Square of the height along one column, as a mean over time, and that column.
    screen: Vec<f32>,
    column: usize,
    /// Energy that has passed through the window that measures the direction.
    window: [usize; 4],
    flow: [f64; 2],
}

/// Millimeters per second, and the part of a cell that a wave crosses in one step.
const WAVE_SPEED: f64 = 250.0;
const REACH: f64 = 0.8;

#[wasm_bindgen]
impl WaveTank {
    #[wasm_bindgen(constructor)]
    pub fn new(width: usize, height: usize) -> Result<Self, String> {
        if !(100..=1000).contains(&width) || !(100..=1000).contains(&height) {
            return Err(format!("no tank with {width} × {height} cells"));
        }
        let tank = Tank::new(width, height, REACH as f32).map_err(|e| e.to_string())?;
        Ok(Self {
            tank,
            width,
            height,
            time: 0.0,
            frequency: 15.0,
            sources: Vec::new(),
            screen: vec![0.0; height],
            column: width - Tank::BEACH - 2,
            window: [0; 4],
            flow: [0.0; 2],
        })
    }

    /// Seconds of one step.
    #[wasm_bindgen(getter, js_name = stepTime)]
    pub fn step_time(&self) -> f64 {
        REACH / WAVE_SPEED
    }

    /// Cells at each edge where waves run out.
    #[wasm_bindgen(getter)]
    pub fn beach(&self) -> usize {
        Tank::BEACH
    }

    /// Wavelength in millimeters where the waves are fast.
    #[wasm_bindgen(getter)]
    pub fn wavelength(&self) -> f64 {
        WAVE_SPEED / self.frequency
    }

    #[wasm_bindgen(js_name = setFrequency)]
    pub fn set_frequency(&mut self, frequency: f64) {
        // Keep the phase, so that the source does not jump.
        let turns = self.time * self.frequency;
        self.frequency = frequency.clamp(1.0, 40.0);
        self.time = turns / self.frequency;
        self.forget();
    }

    /// Makes the water calm, and takes away the walls and the slow places.
    pub fn clear(&mut self) {
        self.tank.calm();
        self.shape(|_, _| Some(1.0));
        self.time = 0.0;
        self.forget();
    }

    /// Point sources, with x and y of each.
    #[wasm_bindgen(js_name = setSources)]
    pub fn set_sources(&mut self, places: &[f64]) {
        // Far from a point source, the height falls with the root of the distance. This strength
        // gives a height of 1 at a distance of 40 cells.
        let turn = TAU * REACH / self.wavelength();
        let strength = 4.0 * REACH * REACH * (PI * turn / REACH * 40.0 / 2.0).sqrt() * 0.5;
        let places = places.as_chunks::<2>().0.iter();
        self.sources = places.map(|&[x, y]| [x, y, strength]).collect();
        self.forget();
    }

    /// A row of sources from the top to the bottom, which makes straight waves of height 1.
    #[wasm_bindgen(js_name = setStraight)]
    pub fn set_straight(&mut self, x: f64) {
        let strength = 2.0 * REACH * TAU * REACH / self.wavelength();
        let rows = 1..self.height - 1;
        self.sources = rows.map(|y| [x, y as f64, strength]).collect();
        self.forget();
    }

    /// Changes the speed of the waves in all cells for which `speed` gives a number.
    fn shape(&mut self, speed: impl Fn(f64, f64) -> Option<f64>) {
        for y in 0..self.height {
            for x in 0..self.width {
                if let Some(speed) = speed(x as f64, y as f64) {
                    self.tank.set_speed(x, y, speed as f32);
                }
            }
        }
        self.forget();
    }

    /// A round wall, or with `speed` = 1 a round hole in it.
    pub fn brush(&mut self, x: f64, y: f64, radius: f64, speed: f64) {
        self.shape(|a, b| ((a - x).hypot(b - y) <= radius).then_some(speed));
    }

    /// A wall with slits: `x` is its place, and each slit has a middle and a width.
    pub fn slits(&mut self, x: f64, slits: &[f64]) {
        let (slits, _) = slits.as_chunks::<2>();
        let open = |y: f64| slits.iter().any(|[at, wide]| (y - at).abs() <= 0.5 * wide);
        self.shape(|a, b| ((a - x).abs() <= 1.5 && !open(b)).then_some(0.0));
    }

    /// Slower waves to the right of a line through (`x`, `y`) that leans by `angle` degrees.
    pub fn slab(&mut self, x: f64, y: f64, angle: f64, speed: f64) {
        let (sin, cos) = angle.to_radians().sin_cos();
        self.shape(|a, b| ((a - x) * cos + (b - y) * sin > 0.0).then_some(speed));
    }

    /// A lens with slower waves: the part that two circles with the same radius share.
    pub fn lens(&mut self, x: f64, y: f64, radius: f64, thickness: f64, speed: f64) {
        let shift = radius - 0.5 * thickness;
        let inside = |a: f64, b: f64, side: f64| (a - x - side * shift).hypot(b - y) < radius;
        self.shape(|a, b| (inside(a, b, 1.0) && inside(a, b, -1.0)).then_some(speed));
    }

    /// The column whose brightness is measured, and the corners of the window that measures the
    /// direction.
    pub fn measure(&mut self, column: usize, x0: usize, y0: usize, x1: usize, y1: usize) {
        self.column = column.min(self.width - 1);
        self.window = [x0, y0, x1.min(self.width - 3), y1.min(self.height - 3)].map(|v| v.max(2));
        self.forget();
    }

    fn forget(&mut self) {
        self.screen.fill(0.0);
        self.flow = [0.0; 2];
    }

    /// Runs some steps. The sources move by `drift` millimeters per second to the right.
    pub fn advance(&mut self, steps: usize, drift: f64) {
        // The measurements forget with the time, so that they follow every change.
        let fresh = 1.0 / (6.0 * self.wavelength() / REACH);
        let time = self.step_time();
        for _ in 0..steps {
            let height = (TAU * self.time * self.frequency).cos();
            for source in &mut self.sources {
                let [x, y, strength] = *source;
                source[0] += drift * time;
                // Four cells get a part (a cubic spline), so that a moving source does not rattle.
                let (left, t) = (x.floor(), x.fract());
                let ends = [(1.0 - t).powi(3), t.powi(3)];
                let near = 4.0 - 6.0 * t * t + 3.0 * t.powi(3);
                let parts = [ends[0], near, 6.0 - ends[0] - near - ends[1], ends[1]];
                for (i, part) in parts.into_iter().enumerate() {
                    let at = left + i as f64 - 1.0;
                    let inside = at >= 1.0 && at < (self.width - 1) as f64;
                    if inside && y >= 0.0 && y < self.height as f64 {
                        let push = strength * part / 6.0 * height;
                        self.tank.push(at as usize, y as usize, push as f32);
                    }
                }
            }
            self.tank.step();
            self.time += time;
            for (y, mean) in self.screen.iter_mut().enumerate() {
                let square = self.tank.height_at(self.column, y).powi(2);
                *mean += (square - *mean) * fresh as f32;
            }
            let [x0, y0, x1, y1] = self.window;
            if x1 > x0 {
                let now = self.tank.flow([x0, y0], [x1, y1]);
                for (sum, now) in self.flow.iter_mut().zip(now) {
                    *sum += (f64::from(now) - *sum) * fresh;
                }
            }
        }
    }

    /// Places of the sources, two numbers each.
    pub fn sources(&self) -> Vec<f64> {
        self.sources.iter().flat_map(|s| [s[0], s[1]]).collect()
    }

    /// Picture of the water. Walls get the color `wall`.
    pub fn picture(&self, strongest: f64, table: &[u8], wall: &[u8]) -> Result<Vec<u8>, String> {
        let heights = self.tank.heights().iter();
        let mut out = colored(heights.map(|h| f64::from(*h) / strongest), table)?;
        if let [r, g, b] = *wall {
            for (i, pixel) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let (x, y) = (i % self.width, i / self.width);
                let edge = x == 0 || y == 0 || x == self.width - 1 || y == self.height - 1;
                if self.tank.is_wall(x, y) && !edge {
                    *pixel = [r, g, b, 255];
                }
            }
        }
        Ok(out)
    }

    /// The water as heights from 0 to 1 at every `every`-th cell from `margin` to `size - margin`, row by
    /// row from the top. Calm water is 0.5, and a crest of `strongest` is 1. Walls are 2.
    pub fn surface(&self, margin: usize, every: usize, strongest: f64) -> Vec<f32> {
        let every = every.max(1);
        let cells = |size: usize| (margin..=(size - margin).min(size - 1)).step_by(every);
        let heights = self.tank.heights();
        let height = |x: usize, y: usize| {
            if self.tank.is_wall(x, y) {
                return 2.0;
            }
            let part = f64::from(heights[y * self.width + x]) / strongest;
            (0.5 + 0.5 * part.clamp(-1.0, 1.0)) as f32
        };
        cells(self.height)
            .flat_map(|y| cells(self.width).map(move |x| (x, y)))
            .map(|(x, y)| height(x, y))
            .collect()
    }

    /// Mean of the square of the height along the measured column.
    pub fn brightness(&self) -> Vec<f32> {
        self.screen.clone()
    }

    /// Places of the bright bands on the measured column in millimeters.
    #[wasm_bindgen(js_name = brightBands)]
    pub fn bright_bands(&self) -> Vec<f32> {
        let strongest = self.screen.iter().copied().fold(0.0, f32::max);
        waves::peaks(&self.screen, 0.25 * strongest)
    }

    /// Direction of the waves in the window in degrees, counterclockwise from the right.
    pub fn direction(&self) -> f64 {
        (-self.flow[1]).atan2(self.flow[0]).to_degrees()
    }

    /// Wavelength along a row between two columns in millimeters, or 0 if there is no whole wave.
    #[wasm_bindgen(js_name = wavelengthAlong)]
    pub fn wavelength_along(&self, row: usize, from: usize, to: usize) -> f32 {
        if row >= self.height || from >= to || to > self.width {
            return 0.0;
        }
        let heights = &self.tank.heights()[row * self.width..][from..to];
        waves::wavelength(heights).unwrap_or(0.0)
    }
}

/// Places of the bright bands of two sources on one side of the middle, from the formula.
#[wasm_bindgen(js_name = brightPlaces)]
pub fn bright_places(distance: f64, spacing: f64, wavelength: f64) -> Vec<f64> {
    if !(wavelength > 0.1 && spacing < 1e4) {
        return Vec::new();
    }
    waves::bright_places(distance, spacing, wavelength)
}

/// Angle behind a border in degrees, from the law of Snell. Not a number if nothing gets through.
#[wasm_bindgen(js_name = snellAngle)]
pub fn snell_angle(angle: f64, speed_before: f64, speed_behind: f64) -> f64 {
    waves::refracted_angle(angle.to_radians(), speed_before, speed_behind)
        .map_or(f64::NAN, f64::to_degrees)
}

/// Wavelength in front of a source that moves, from the law of Doppler.
#[wasm_bindgen(js_name = dopplerWavelength)]
pub fn doppler_wavelength(wavelength: f64, source_speed: f64) -> f64 {
    waves::doppler_wavelength(wavelength, source_speed, WAVE_SPEED)
}

/// A string between two fixed ends, 120 pieces long.
#[wasm_bindgen]
pub struct StringModel {
    string: TightString,
}

/// Pieces of the string.
const PIECES: usize = 120;

#[wasm_bindgen]
impl StringModel {
    /// Pulls the string up to `height` at a place from 0 to 1, and lets it go.
    pub fn pluck(place: f64, height: f64) -> Result<Self, String> {
        if !(place > 0.0 && place < 1.0) {
            return Err(format!("there is no place {place} between the ends"));
        }
        Ok(Self {
            string: TightString::pluck(PIECES, place, height),
        })
    }

    /// Starts in the shape of a sine with `mode` arcs.
    pub fn mode(mode: usize, height: f64) -> Self {
        Self {
            string: TightString::mode(PIECES, mode, height),
        }
    }

    /// Steps until the string has its first shape again.
    #[wasm_bindgen(getter)]
    pub fn period(&self) -> usize {
        2 * PIECES
    }

    pub fn advance(&mut self, steps: usize) {
        (0..steps).for_each(|_| self.string.step());
    }

    pub fn heights(&self) -> Vec<f64> {
        self.string.heights().to_vec()
    }

    /// How much of each of the first modes is in the shape now.
    pub fn modes(&self, count: usize) -> Vec<f64> {
        self.string.modes(count)
    }
}

/// A plate of copper with cells of one millimeter, from 0 to 100 °C.
#[wasm_bindgen]
pub struct CopperPlate {
    plate: Plate,
    heat: Vec<f64>,
    scratch: Vec<f64>,
    solver: ConjugateGradient,
}

/// How quickly copper evens out a difference in temperature, in mm²/s.
const COPPER: f64 = 111.0;

#[wasm_bindgen]
impl CopperPlate {
    /// Starts with 20 °C everywhere.
    #[wasm_bindgen(constructor)]
    pub fn new(width: usize, height: usize) -> Result<Self, String> {
        if !(2..=1000).contains(&width) || !(2..=1000).contains(&height) {
            return Err(format!("no plate with {width} × {height} cells"));
        }
        Ok(Self {
            plate: Plate::new(width, height),
            heat: vec![20.0; width * height],
            scratch: vec![0.0; width * height],
            solver: ConjugateGradient::default(),
        })
    }

    /// The longest step in milliseconds that the explicit way survives.
    #[wasm_bindgen(getter)]
    pub fn limit(&self) -> f64 {
        1e3 * MAX_RATE / COPPER
    }

    /// Gives all cells one temperature, and takes away the walls.
    pub fn reset(&mut self, temperature: f64) {
        self.heat.fill(temperature);
        self.plate.fixed.fill(false);
    }

    /// Keeps the first and the last column at their temperatures.
    pub fn walls(&mut self, left: f64, right: f64) {
        let width = self.plate.width;
        for (i, (heat, fixed)) in self.heat.iter_mut().zip(&mut self.plate.fixed).enumerate() {
            match i % width {
                x if x < 2 => (*heat, *fixed) = (left, true),
                x if x + 2 >= width => (*heat, *fixed) = (right, true),
                _ => {}
            }
        }
    }

    /// Gives the cells of a round spot a temperature. In its outer half, the change is weaker.
    pub fn paint(&mut self, x: f64, y: f64, radius: f64, temperature: f64) {
        let width = self.plate.width;
        for (i, heat) in self.heat.iter_mut().enumerate() {
            let distance = ((i % width) as f64 - x).hypot((i / width) as f64 - y);
            if distance < radius && !self.plate.fixed[i] {
                let weight = (2.0 - 2.0 * distance / radius).min(1.0);
                *heat += weight * (temperature - *heat);
            }
        }
    }

    /// Does some steps of `milliseconds` each. Returns the iterations of the solver for one of
    /// them, or 0 for explicit steps.
    pub fn advance(&mut self, steps: usize, milliseconds: f64, implicit: bool) -> f64 {
        let rate = COPPER * 1e-3 * milliseconds;
        let mut iterations = 0;
        for _ in 0..steps {
            if implicit {
                iterations += self
                    .plate
                    .heat_implicit(&mut self.heat, rate, &mut self.solver);
            } else {
                self.plate
                    .heat_explicit(&mut self.heat, rate, &mut self.scratch);
            }
        }
        iterations as f64 / steps.max(1) as f64
    }

    /// Lowest, mean and highest temperature.
    pub fn range(&self) -> Vec<f64> {
        let low = self.heat.iter().copied().fold(f64::INFINITY, f64::min);
        let high = self.heat.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let mean = self.heat.iter().sum::<f64>() / self.heat.len() as f64;
        vec![low, mean, high]
    }

    /// The temperatures as heights, where 0 °C is 0 and 100 °C is 1.
    pub fn heights(&self) -> Vec<f32> {
        let height = |t: &f64| (t / 100.0).clamp(0.0, 1.0) as f32;
        self.heat.iter().map(height).collect()
    }

    /// Picture of the temperatures from 0 to 100 °C.
    pub fn picture(&self, table: &[u8]) -> Result<Vec<u8>, String> {
        colored(self.heat.iter().map(|t| t / 50.0 - 1.0), table)
    }
}

/// Four solvers for the same Poisson equation. Each starts at zero, and the exact answer is known.
#[wasm_bindgen]
pub struct PoissonRace {
    side: usize,
    plate: Plate,
    exact: Vec<f64>,
    source: Vec<f64>,
    scratch: Vec<f64>,
    jacobi: Vec<f64>,
    relaxed: Vec<f64>,
    conjugate: Vec<f64>,
    multigrid: Vec<f64>,
    gradient: ConjugateGradient,
    grids: Multigrid,
}

#[wasm_bindgen]
impl PoissonRace {
    /// A square with 2ᵇⁱᵗˢ + 1 points on each side, for `bits` from 3 to 8. The answer has one
    /// large hill, some ripples and noise.
    #[wasm_bindgen(constructor)]
    pub fn new(bits: u32) -> Result<Self, String> {
        if !(3..=8).contains(&bits) {
            return Err(format!("bits must be from 3 to 8, got {bits}"));
        }
        let last = 1_usize << bits;
        let side = last + 1;
        let mut plate = Plate::new(side, side);
        let mut random = Pcg32::new(12);
        let mut exact = vec![0.0; side * side];
        for i in 0..exact.len() {
            let (x, y) = (i % side, i / side);
            plate.fixed[i] = x == 0 || y == 0 || x == last || y == last;
            if !plate.fixed[i] {
                let wave = |n: f64| {
                    let turn = PI * n / last as f64;
                    (turn * x as f64).sin() * (turn * y as f64).sin()
                };
                exact[i] = wave(1.0) + 0.35 * wave(9.0) + 0.5 * (random.unit() - 0.5);
            }
        }
        let mut source = vec![0.0; exact.len()];
        plate.laplacian(&exact, &mut source);
        source.iter_mut().for_each(|s| *s = -*s);
        let zero = vec![0.0; exact.len()];
        let mut race = Self {
            side,
            plate,
            source,
            scratch: zero.clone(),
            jacobi: zero.clone(),
            relaxed: zero.clone(),
            conjugate: zero.clone(),
            multigrid: zero,
            gradient: ConjugateGradient::default(),
            grids: Multigrid::new(side),
            exact,
        };
        race.restart();
        Ok(race)
    }

    /// All solvers start again at zero.
    pub fn restart(&mut self) {
        for guess in [
            &mut self.jacobi,
            &mut self.relaxed,
            &mut self.conjugate,
            &mut self.multigrid,
        ] {
            guess.fill(0.0);
        }
        self.gradient
            .start(&self.plate, POISSON, &self.conjugate, &self.source);
    }

    /// Points on each side.
    #[wasm_bindgen(getter)]
    pub fn side(&self) -> usize {
        self.side
    }

    /// The overshoot that is best for this size.
    #[wasm_bindgen(getter, js_name = bestOvershoot)]
    pub fn best_overshoot(&self) -> f64 {
        best_overshoot(self.side - 2)
    }

    /// One pass or cycle of one solver: `jacobi`, `relaxed`, `conjugate` or `multigrid`.
    pub fn advance(&mut self, solver: &str, overshoot: f64) -> Result<(), String> {
        let (plate, source) = (&self.plate, &self.source);
        match solver {
            "jacobi" => plate.jacobi(POISSON, &mut self.jacobi, source, &mut self.scratch),
            "relaxed" => plate.over_relax(POISSON, &mut self.relaxed, source, overshoot),
            "conjugate" => {
                self.gradient.iterate(plate, POISSON, &mut self.conjugate);
            }
            "multigrid" => {
                self.grids.cycle(&mut self.multigrid, source);
            }
            _ => return Err(format!("unknown solver {solver}")),
        }
        Ok(())
    }

    fn guess(&self, solver: &str) -> Result<&[f64], String> {
        Ok(match solver {
            "jacobi" => &self.jacobi,
            "relaxed" => &self.relaxed,
            "conjugate" => &self.conjugate,
            "multigrid" => &self.multigrid,
            _ => return Err(format!("unknown solver {solver}")),
        })
    }

    /// Typical error of a solver, compared with the size of the exact answer.
    pub fn error(&self, solver: &str) -> Result<f64, String> {
        let pairs = self.guess(solver)?.iter().zip(&self.exact);
        let wrong: f64 = pairs.map(|(u, exact)| (u - exact).powi(2)).sum();
        let size: f64 = self.exact.iter().map(|exact| exact * exact).sum();
        Ok((wrong / size).sqrt())
    }

    /// The error as heights from 0 to 1, where 0.5 is right and `strongest` too much is 1.
    pub fn heights(&self, solver: &str, strongest: f64) -> Result<Vec<f32>, String> {
        let pairs = self.guess(solver)?.iter().zip(&self.exact);
        let height = |(u, exact): (&f64, &f64)| {
            (0.5 + 0.5 * ((u - exact) / strongest).clamp(-1.0, 1.0)) as f32
        };
        Ok(pairs.map(height).collect())
    }

    /// Picture of the error, where an error of `strongest` gets the full color.
    pub fn picture(&self, solver: &str, strongest: f64, table: &[u8]) -> Result<Vec<u8>, String> {
        let pairs = self.guess(solver)?.iter().zip(&self.exact);
        colored(pairs.map(|(u, exact)| (u - exact) / strongest), table)
    }
}

/// Size of the pictures for the blending.
const PICTURE: [usize; 2] = [240, 150];

/// Two pictures, and one with a part of the second in the first.
#[wasm_bindgen]
pub struct PictureBlend {
    evening: [Vec<f64>; 3],
    balloon: [Vec<f64>; 3],
    copied: Vec<u8>,
    blended: Vec<u8>,
    iterations: usize,
    pixels: usize,
}

#[wasm_bindgen]
impl PictureBlend {
    /// Paints the two pictures.
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    #[wasm_bindgen(getter)]
    pub fn width(&self) -> usize {
        PICTURE[0]
    }

    #[wasm_bindgen(getter)]
    pub fn height(&self) -> usize {
        PICTURE[1]
    }

    /// The picture that gets a new part.
    pub fn target(&self) -> Vec<u8> {
        packed(&self.evening)
    }

    /// The picture that the part comes from.
    pub fn patch(&self) -> Vec<u8> {
        packed(&self.balloon)
    }

    /// Takes a round part of the second picture, and puts its middle at (`x`, `y`) of the first.
    pub fn paste(&mut self, x: f64, y: f64, radius: f64) {
        let [width, height] = PICTURE;
        // Only this window changes. It is a bit larger than the part, so that it has a border.
        let window = |middle: f64, size: usize| {
            let clamp = |v: f64| v.clamp(0.0, size as f64) as usize;
            clamp(middle - radius - 1.0)..clamp(middle + radius + 2.0)
        };
        let (columns, rows) = (window(x, width), window(y, height));
        let cells: Vec<[usize; 2]> = rows
            .flat_map(|b| columns.clone().map(move |a| [a, b]))
            .collect();
        // The same place in the second picture, if it has one.
        let from = |[a, b]: [usize; 2]| {
            let a = (a + BALLOON[0]).checked_sub(x.round() as usize)?;
            let b = (b + BALLOON[1]).checked_sub(y.round() as usize)?;
            (a < width && b < height).then_some(b * width + a)
        };
        let round = |[a, b]: [usize; 2]| (a as f64 - x).hypot(b as f64 - y) < radius;
        let mask: Vec<bool> = cells
            .iter()
            .map(|&cell| round(cell) && from(cell).is_some())
            .collect();

        let mut copied = self.evening.clone();
        let mut blended = self.evening.clone();
        self.pixels = mask.iter().filter(|&&inside| inside).count();
        self.iterations = 0;
        for channel in 0..3 {
            let there = |&cell| from(cell).map_or(0.0, |i| self.balloon[channel][i]);
            let patch: Vec<f64> = cells.iter().map(there).collect();
            let here = |&[a, b]: &[usize; 2]| self.evening[channel][b * width + a];
            let mut part: Vec<f64> = cells.iter().map(here).collect();
            self.iterations += blending::blend(&mut part, &patch, columns.len(), &mask);
            for (i, [a, b]) in cells.iter().enumerate().filter(|&(i, _)| mask[i]) {
                copied[channel][b * width + a] = patch[i];
                blended[channel][b * width + a] = part[i];
            }
        }
        self.copied = packed(&copied);
        self.blended = packed(&blended);
    }

    /// The part as it is.
    pub fn copied(&self) -> Vec<u8> {
        self.copied.clone()
    }

    /// The part with the brightness of its new place.
    pub fn blended(&self) -> Vec<u8> {
        self.blended.clone()
    }

    /// Iterations of the solver for all three colors together.
    #[wasm_bindgen(getter)]
    pub fn iterations(&self) -> usize {
        self.iterations
    }

    /// Number of pixels of the part, which the solver had to find.
    #[wasm_bindgen(getter)]
    pub fn pixels(&self) -> usize {
        self.pixels
    }
}

impl Default for PictureBlend {
    fn default() -> Self {
        Self {
            evening: painted(evening),
            balloon: painted(balloon),
            copied: Vec::new(),
            blended: Vec::new(),
            iterations: 0,
            pixels: 0,
        }
    }
}

/// Asks for the color of each pixel, from 0 to 1.
fn painted(color: impl Fn(f64, f64, f64) -> [f64; 3]) -> [Vec<f64>; 3] {
    let [width, height] = PICTURE;
    let mut random = Pcg32::new(3);
    let mut out = [(); 3].map(|()| Vec::with_capacity(width * height));
    for i in 0..width * height {
        let grain = random.unit() - 0.5;
        let pixel = color((i % width) as f64, (i / width) as f64, grain);
        for (channel, value) in out.iter_mut().zip(pixel) {
            channel.push(value);
        }
    }
    out
}

/// Red, green, blue and opacity as bytes.
fn packed(channels: &[Vec<f64>; 3]) -> Vec<u8> {
    let byte = |v: f64| (255.0 * v).clamp(0.0, 255.0) as u8;
    let [red, green, blue] = channels;
    let pixels = red.iter().zip(green).zip(blue);
    pixels
        .flat_map(|((r, g), b)| [byte(*r), byte(*g), byte(*b), 255])
        .collect()
}

fn mix(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    let t = t.clamp(0.0, 1.0);
    std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t)
}

/// An evening sky over dark hills.
fn evening(x: f64, y: f64, grain: f64) -> [f64; 3] {
    let sky = mix([0.16, 0.20, 0.42], [0.98, 0.62, 0.36], y / 115.0);
    let hill = |height: f64, long: f64, phase: f64| height + 9.0 * (x / long + phase).sin();
    let far = 112.0 + 0.4 * (hill(0.0, 21.0, 1.0) + hill(0.0, 9.0, 0.0));
    let color = if y > hill(130.0, 34.0, 2.2) {
        [0.10, 0.11, 0.16]
    } else if y > far {
        [0.30, 0.24, 0.36]
    } else {
        sky
    };
    color.map(|c| c + 0.02 * grain)
}

/// Middle of the balloon in its picture.
const BALLOON: [usize; 2] = [120, 75];

/// A striped balloon in front of a pale sky.
fn balloon(x: f64, y: f64, grain: f64) -> [f64; 3] {
    let (u, v) = (x - BALLOON[0] as f64, y - BALLOON[1] as f64);
    let sky = mix([0.66, 0.78, 0.88], [0.86, 0.91, 0.93], y / 150.0);
    // The envelope is a ball that gets narrow at its lower end.
    let wide = if v < -8.0 {
        (24.0_f64.powi(2) - (v + 8.0).powi(2)).max(0.0).sqrt()
    } else {
        24.0 - 0.035 * (v + 8.0).powi(2)
    };
    let color = if (-32.0..16.0).contains(&v) && u.abs() < wide {
        // The stripes follow the round shape.
        let around = (u / wide).asin();
        let stripe = ((around + PI) * 3.5 / PI * 2.0) as usize % 2;
        let color = [[0.86, 0.22, 0.20], [0.98, 0.86, 0.52]][stripe];
        color.map(|c| c * (0.72 + 0.28 * (around + 0.5).cos()))
    } else if (22.0..29.0).contains(&v) && u.abs() < 4.5 {
        [0.42, 0.28, 0.16]
    } else if (16.0..22.0).contains(&v) && (u.abs() - 4.0).abs() < 0.7 {
        [0.35, 0.35, 0.38]
    } else {
        sky
    };
    color.map(|c| c + 0.02 * grain)
}
