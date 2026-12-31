//! Bindings of `algorithms::simulation::wind_tunnel` for the page about the wind tunnel.

use super::check;
use algorithms::simulation::wind_tunnel::{Beat, Method, Smoke, Tunnel, measured_beat};
use wasm_bindgen::prelude::*;

/// Time of a step: air at twice the speed of the wind moves by half a cell.
const STEP: f32 = 0.25;
/// Steps between two bits of smoke.
const PUFF: usize = 6;

/// The measured number of Strouhal of a round rod.
#[wasm_bindgen(js_name = measuredBeat)]
pub fn measured_beat_of(reynolds: f64) -> f64 {
    f64::from(measured_beat(reynolds as f32))
}

/// Air that flows around a shape. All lengths are in cells, and the wind has the speed 1.
#[wasm_bindgen]
pub struct WindTunnel {
    tunnel: Tunnel,
    smoke: Smoke,
    beat: Beat,
    size: f32,
    steps: usize,
    /// The force of the last steps, which wobbles less than one of them.
    force: [f32; 2],
}

#[wasm_bindgen]
impl WindTunnel {
    /// A box with this many cells. The number of rows has to be a power of two.
    #[wasm_bindgen(constructor)]
    pub fn new(columns: usize, rows: usize, pipes: usize) -> Result<WindTunnel, String> {
        check("the number of columns", columns as f64, 8.0..=1024.0)?;
        check("the number of rows", rows as f64, 8.0..=512.0)?;
        if !rows.is_power_of_two() {
            return Err(format!(
                "the number of rows is {rows}, which is no power of two"
            ));
        }
        let pipe = |k: usize| [0.5, rows as f32 * (k as f32 + 0.5) / pipes as f32];
        Ok(Self {
            tunnel: Tunnel::new(columns, rows),
            smoke: Smoke::new((0..pipes.min(200)).map(pipe).collect()),
            beat: Beat::default(),
            size: rows as f32 / 8.0,
            steps: 0,
            force: [0.0; 2],
        })
    }

    /// Puts a shape into the wind. Two numbers for each corner. `size` is its thickness across the wind,
    /// and `reynolds` tells how much stronger the momentum of the air is than its viscosity.
    #[wasm_bindgen(js_name = setShape)]
    pub fn set_shape(&mut self, outline: &[f32], size: f64, reynolds: f64) -> Result<(), String> {
        let size = check("the size", size, 1.0..=512.0)? as f32;
        let reynolds = check("the Reynolds number", reynolds, 1.0..=1e6)? as f32;
        if outline.iter().any(|x| !x.is_finite()) {
            return Err("a corner of the shape is no place".into());
        }
        let points: Vec<_> = outline.chunks_exact(2).map(|p| [p[0], p[1]]).collect();
        self.tunnel.set_shape(&points);
        self.tunnel.viscosity = size / reynolds;
        self.size = size;
        self.beat = Beat::default();
        Ok(())
    }

    /// Whether the air only looks at one cell to find the speed that it takes along, and not at four.
    #[wasm_bindgen(js_name = setSimple)]
    pub fn set_simple(&mut self, simple: bool) {
        self.tunnel.method = if simple {
            Method::OneCell
        } else {
            Method::FourCells
        };
        self.beat = Beat::default();
    }

    /// Lets the wind start again.
    pub fn restart(&mut self) {
        self.tunnel.restart();
        self.smoke.lines.iter_mut().for_each(|line| line.clear());
        self.beat = Beat::default();
        self.steps = 0;
    }

    /// Goes on by some steps.
    pub fn advance(&mut self, steps: usize) {
        let mut sum = [0.0; 2];
        let steps = steps.min(1000);
        for _ in 0..steps {
            self.tunnel.step(STEP);
            let [along, across] = self.tunnel.force();
            sum = [sum[0] + along, sum[1] + across];
            self.beat.add(across, STEP, 20.0 * self.size);
            self.smoke
                .advance(&self.tunnel, STEP, self.steps.is_multiple_of(PUFF));
            self.steps += 1;
        }
        if steps > 0 {
            self.force = sum.map(|f| f / steps as f32);
        }
    }

    /// Only the first part of a step: the air takes its speed along.
    pub fn carry(&mut self) {
        self.tunnel.carry(STEP);
    }

    /// Only the second part: the shape holds the air inside of it.
    pub fn stop(&mut self) {
        self.tunnel.stop(STEP);
    }

    /// Only the last part: the pressure pushes the air.
    pub fn press(&mut self) {
        self.tunnel.press(STEP);
    }

    /// The time since the start.
    pub fn time(&self) -> f64 {
        self.steps as f64 * f64::from(STEP)
    }

    /// One number for each cell, row by row from below.
    fn each(&self, value: impl Fn(usize, usize) -> f32) -> Vec<f32> {
        let [columns, rows] = self.tunnel.size();
        let cells = (0..rows).flat_map(|j| (0..columns).map(move |i| (i, j)));
        cells.map(|(i, j)| value(i, j)).collect()
    }

    /// The part of each cell that the shape fills.
    pub fn filled(&self) -> Vec<f32> {
        self.each(|i, j| self.tunnel.filled(i, j))
    }

    /// How fast the air is in each cell.
    pub fn speeds(&self) -> Vec<f32> {
        self.each(|i, j| {
            let [u, v] = self.tunnel.middle(i, j);
            u.hypot(v)
        })
    }

    /// The pressure in each cell. 0.5 stops the wind.
    pub fn pressures(&self) -> Vec<f32> {
        self.each(|i, j| self.tunnel.pressure(i, j))
    }

    /// How fast the air turns in each cell.
    pub fn swirls(&self) -> Vec<f32> {
        self.each(|i, j| self.tunnel.swirl(i, j))
    }

    /// How much more air leaves each cell than comes in.
    pub fn excess(&self) -> Vec<f32> {
        self.each(|i, j| self.tunnel.excess(i, j))
    }

    /// Speed through the left and through the lower side of each cell. Two numbers for each cell.
    pub fn sides(&self) -> Vec<f32> {
        let [columns, rows] = self.tunnel.size();
        let cells = (0..rows).flat_map(|j| (0..columns).map(move |i| (i, j)));
        cells.flat_map(|(i, j)| self.tunnel.sides(i, j)).collect()
    }

    /// Where the air at a place was before `time`, if the flow stays as it is.
    pub fn origin(&self, x: f32, y: f32, time: f32) -> Vec<f32> {
        self.tunnel.drift([x, y], -time).to_vec()
    }

    /// Lines that follow the flow, from places evenly at the left side. First the number of points of each
    /// line, and then all points.
    pub fn streamlines(&self, count: usize) -> Vec<f32> {
        let [columns, rows] = self.tunnel.size();
        let start = |k: usize| [0.0, rows as f32 * (k as f32 + 0.5) / count as f32];
        let lines: Vec<_> = (0..count.min(200))
            .map(|k| self.tunnel.streamline(start(k), 2 * columns))
            .collect();
        flat(&lines)
    }

    /// The smoke of each pipe, in the same form as the streamlines.
    pub fn smoke(&self) -> Vec<f32> {
        let lines: Vec<Vec<_>> = self
            .smoke
            .lines
            .iter()
            .map(|line| line.iter().copied().collect())
            .collect();
        flat(&lines)
    }

    /// Drag and lift, compared to half the density · speed² · size.
    pub fn force(&self) -> Vec<f64> {
        self.force.map(|f| f64::from(2.0 * f / self.size)).to_vec()
    }

    /// The number of Strouhal: how many vortices leave each side while the wind moves by the size of the
    /// shape. 0 if they do not leave evenly.
    pub fn beat(&self) -> f64 {
        let least = 0.01 * self.size;
        f64::from(self.beat.frequency(least).unwrap_or(0.0) * self.size)
    }
}

fn flat(lines: &[Vec<[f32; 2]>]) -> Vec<f32> {
    let line = |line: &Vec<[f32; 2]>| [vec![line.len() as f32], line.concat()].concat();
    lines.iter().flat_map(line).collect()
}
