//! Smoke on a grid.

use super::check;
use algorithms::simulation::stable_fluids::{Disk, Fluid};
use wasm_bindgen::prelude::*;

/// A wind tunnel or a closed tank.
#[wasm_bindgen]
pub struct SmokeLab {
    fluid: Fluid,
    cell: f32,
}

#[wasm_bindgen]
impl SmokeLab {
    /// A wind tunnel, or a closed tank if the speed is 0.
    #[wasm_bindgen(constructor)]
    pub fn new(columns: usize, rows: usize, cell: f32, speed: f32) -> Result<SmokeLab, String> {
        check("the number of columns", columns as f64, 3.0..=2000.0)?;
        check("the number of rows", rows as f64, 3.0..=2000.0)?;
        check("the size of a cell", f64::from(cell), 1e-4..=100.0)?;
        let fluid = if speed == 0.0 {
            Fluid::tank(columns, rows, cell)
        } else {
            Fluid::tunnel(columns, rows, cell, speed)
        };
        Ok(Self { fluid, cell })
    }

    /// Lets dye come in at the left, in stripes that are `width` cells wide.
    pub fn stripes(&mut self, width: usize) {
        let [columns, rows] = self.fluid.size();
        let width = width.max(1);
        for row in 1..rows - 1 {
            // The first stripe on both sides of the middle is dark.
            let from_middle = (2 * row).abs_diff(rows - 1) / 2;
            let stripe = (from_middle + width / 2) / width;
            self.fluid.dye[row * columns] = f32::from(u8::from(stripe.is_multiple_of(2)));
        }
    }

    /// Fills the cells inside a rectangle with dye. The numbers are cells.
    #[wasm_bindgen(js_name = fillDye)]
    pub fn fill_dye(&mut self, x0: usize, y0: usize, x1: usize, y1: usize, amount: f32) {
        let [columns, rows] = self.fluid.size();
        for row in y0.max(1)..y1.min(rows - 1) {
            for i in row * columns + x0.max(1)..row * columns + x1.min(columns - 1) {
                if self.fluid.is_open(i) {
                    self.fluid.dye[i] = amount;
                }
            }
        }
    }

    /// Adds dye around a place.
    #[wasm_bindgen(js_name = addDye)]
    pub fn add_dye(&mut self, x: f32, y: f32, radius: f32, amount: f32) {
        let [columns, _] = self.fluid.size();
        for i in 0..self.fluid.dye.len() {
            let dx = ((i % columns) as f32 + 0.5) * self.cell - x;
            let dy = ((i / columns) as f32 + 0.5) * self.cell - y;
            if dx * dx + dy * dy < radius * radius && self.fluid.is_open(i) {
                self.fluid.dye[i] = (self.fluid.dye[i] + amount).min(1.0);
            }
        }
    }

    /// Puts a round obstacle at a place, with its velocity. A radius of 0 takes it away.
    #[wasm_bindgen(js_name = setObstacle)]
    pub fn set_obstacle(&mut self, x: f32, y: f32, radius: f32, vx: f32, vy: f32) {
        let disk = Disk {
            center: [x, y],
            radius,
            velocity: [vx, vy],
        };
        self.fluid.set_obstacle((radius > 0.0).then_some(disk));
    }

    /// Gives the fluid around a place a velocity.
    pub fn push(&mut self, x: f32, y: f32, radius: f32, vx: f32, vy: f32) {
        self.fluid.push([x, y], radius.max(1e-6), [vx, vy]);
    }

    /// Strength of the extra swirl, and how far each round of the pressure goes.
    #[wasm_bindgen(js_name = setOptions)]
    pub fn set_options(&mut self, swirl: f32, over_relaxation: f32) -> Result<(), String> {
        let beyond = check(
            "the over-relaxation",
            f64::from(over_relaxation),
            0.1..=1.99,
        )?;
        self.fluid.over_relaxation = beyond as f32;
        self.fluid.swirl = swirl.max(0.0);
        Ok(())
    }

    /// Moves the fluid.
    pub fn step(&mut self, time: f32, iterations: usize) {
        self.fluid.step(time, iterations.min(10_000));
    }

    /// The part of a step that moves the velocity along.
    #[wasm_bindgen(js_name = moveVelocity)]
    pub fn move_velocity(&mut self, time: f32) {
        self.fluid.move_velocity(time);
    }

    /// The part of a step that stops the fluid from piling up.
    pub fn project(&mut self, iterations: usize) {
        self.fluid.project(iterations.min(10_000));
    }

    /// The part of a step that moves the dye.
    #[wasm_bindgen(js_name = moveDye)]
    pub fn move_dye(&mut self, time: f32) {
        self.fluid.move_dye(time);
    }

    /// Dye of each cell, row by row from below.
    pub fn dye(&self) -> Vec<f32> {
        self.fluid.dye.clone()
    }

    /// Pressure of each cell.
    pub fn pressure(&self) -> Vec<f32> {
        self.fluid.pressure.clone()
    }

    /// Speed in the middle of each cell.
    pub fn speed(&self) -> Vec<f32> {
        let count = self.fluid.dye.len();
        let speed = |i| {
            let [x, y] = self.fluid.speed_in(i);
            (x * x + y * y).sqrt()
        };
        (0..count).map(speed).collect()
    }

    /// Speed to the right on the left edge of each cell.
    pub fn right(&self) -> Vec<f32> {
        self.fluid.right.clone()
    }

    /// Speed up on the lower edge of each cell.
    pub fn up(&self) -> Vec<f32> {
        self.fluid.up.clone()
    }

    /// 1 for each cell with fluid.
    pub fn open(&self) -> Vec<u8> {
        let count = self.fluid.dye.len();
        (0..count).map(|i| self.fluid.is_open(i).into()).collect()
    }

    /// Divergence of each cell with fluid: how much more flows out than in, divided by its size.
    pub fn divergence(&self) -> Vec<f32> {
        let [columns, rows] = self.fluid.size();
        let inside = |i: usize| {
            let (row, column) = (i / columns, i % columns);
            row > 0 && row + 1 < rows && column > 0 && column + 1 < columns
        };
        let value = |i| {
            if inside(i) && self.fluid.is_open(i) {
                self.fluid.outflow(i) / self.cell
            } else {
                0.0
            }
        };
        (0..columns * rows).map(value).collect()
    }

    /// The largest divergence.
    #[wasm_bindgen(js_name = largestDivergence)]
    pub fn largest_divergence(&self) -> f32 {
        self.fluid.largest_divergence()
    }

    /// The velocity at a place.
    pub fn velocity(&self, x: f32, y: f32) -> Vec<f32> {
        self.fluid.velocity([x, y]).to_vec()
    }

    /// Follows the flow from a place, two numbers for each point.
    pub fn streamline(&self, x: f32, y: f32, points: usize, time: f32) -> Vec<f32> {
        let [columns, rows] = self.fluid.size();
        let size = [columns as f32 * self.cell, rows as f32 * self.cell];
        let mut place = [x, y];
        let mut line = Vec::with_capacity(2 * points.min(10_000));
        for _ in 0..points.min(10_000) {
            line.extend(place);
            let [vx, vy] = self.fluid.velocity(place);
            // Half a step first, and then a full step with the velocity there (midpoint method).
            let half = [place[0] + 0.5 * time * vx, place[1] + 0.5 * time * vy];
            let [vx, vy] = self.fluid.velocity(half);
            place = [place[0] + time * vx, place[1] + time * vy];
            let inside = |k: usize| (0.0..size[k]).contains(&place[k]);
            if !inside(0) || !inside(1) {
                break;
            }
        }
        line
    }
}
