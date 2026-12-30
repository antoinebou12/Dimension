//! The steps of the simplex method, line search, particle swarm, Levenberg-Marquardt and L-BFGS-B for
//! the pages that explain them. Lists of steps are flat, with a fixed count of numbers for each step.

use std::cell::{Cell, RefCell};

use wasm_bindgen::prelude::*;

use crate::argmin::{
    GradientDescentOptions, Landscape, LbfgsbOptions, LevenbergMarquardtOptions, LineSearchOptions,
    Particle, PsoOptions, Swarm, backtracking, gradient_descent, lbfgsb_steps,
    levenberg_marquardt_steps,
};
use crate::simplex::{SimplexAction, simplex_steps};
use crate::{Matrix, Storage, Vector};

fn error(text: &str) -> JsError {
    JsError::new(text)
}

/// The middle of each cell of a picture, row by row from the top. `area` has the left, lower, right and
/// upper end.
pub(super) fn cells(area: &[f64], columns: usize, rows: usize) -> Result<Vec<[f64; 2]>, JsError> {
    let &[left, bottom, right, top] = area else {
        return Err(error("an area has a left, lower, right and upper end"));
    };
    let (columns, rows) = (columns.min(1000), rows.min(1000));
    let x = |i: usize| left + (right - left) * (i as f64 + 0.5) / columns as f64;
    let y = |j: usize| top - (top - bottom) * (j as f64 + 0.5) / rows as f64;
    let all = 0..columns * rows;
    Ok(all.map(|i| [x(i % columns), y(i / columns)]).collect())
}

/// Heights from 0 for the lowest to 1 for the highest. The scale is a logarithm that gets closer above
/// `part` of the range, so that valleys show details although the sides are very high.
fn shades(heights: &[f64], part: f64) -> Vec<f32> {
    let lowest = heights.iter().copied().fold(f64::INFINITY, f64::min);
    let highest = heights.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let range = (highest - lowest).max(1e-9);
    let whole = part.recip().ln_1p();
    let shade = |h: &f64| (((h - lowest) / (part * range)).ln_1p() / whole) as f32;
    heights.iter().map(shade).collect()
}

/// The ground that a search walks on.
#[wasm_bindgen(js_name = WasmLandscape)]
#[derive(Clone)]
pub struct WasmLandscape {
    land: Landscape,
}

#[wasm_bindgen(js_class = WasmLandscape)]
impl WasmLandscape {
    /// `banana`, `hills`, `four` or `eggs`.
    #[wasm_bindgen(constructor)]
    pub fn new(name: &str) -> Result<WasmLandscape, JsError> {
        let land = match name {
            "banana" => Landscape::Banana,
            "hills" => Landscape::Hills,
            "four" => Landscape::FourValleys,
            "eggs" => Landscape::EggBox,
            _ => return Err(error("unknown landscape")),
        };
        Ok(Self { land })
    }

    /// A stretched and turned bowl, with its lowest place at (x, y).
    pub fn bowl(stretch: f64, tilt: f64, x: f64, y: f64) -> WasmLandscape {
        Self {
            land: Landscape::Bowl {
                stretch,
                tilt,
                bottom: [x, y],
            },
        }
    }

    /// The height at a place and the slope there.
    pub fn at(&self, x: f64, y: f64) -> Vec<f64> {
        let (height, slope) = self.land.at([x, y]);
        vec![height, slope[0], slope[1]]
    }

    /// A picture of the heights, from 0 to 1.
    pub fn picture(&self, area: &[f64], columns: usize, rows: usize) -> Result<Vec<f32>, JsError> {
        let part = match self.land {
            Landscape::Hills | Landscape::EggBox => 0.5,
            Landscape::Bowl { .. } => 0.05,
            _ => 0.01,
        };
        let cells = cells(area, columns, rows)?;
        let heights: Vec<f64> = cells.into_iter().map(|p| self.land.height(p)).collect();
        Ok(shades(&heights, part))
    }

    /// Heights along a line: `count` places from (x, y) to (x + dx, y + dy).
    pub fn cut(&self, x: f64, y: f64, dx: f64, dy: f64, count: usize) -> Vec<f64> {
        let part = |i: usize| i as f64 / count.max(2).saturating_sub(1) as f64;
        (0..count)
            .map(|i| self.land.height([x + part(i) * dx, y + part(i) * dy]))
            .collect()
    }

    /// The tries of a backtracking line search, each with its length and its height. The last one is the
    /// length that it returns.
    #[allow(clippy::too_many_arguments)]
    #[wasm_bindgen(js_name = lineSearch)]
    pub fn line_search(
        &self,
        x: f64,
        y: f64,
        dx: f64,
        dy: f64,
        promise: f64,
        shrink: f64,
        first: f64,
        tries: usize,
    ) -> Vec<f64> {
        let (height, slope) = self.land.at([x, y]);
        let heights = RefCell::new(Vec::new());
        let options = line_options(promise, shrink, first, tries.saturating_sub(1));
        let cost = |p: &[f64]| {
            let height = self.land.height([p[0], p[1]]);
            heights.borrow_mut().push(height);
            height
        };
        let down = slope[0] * dx + slope[1] * dy;
        let mut scratch = [0.0; 2];
        let _ = backtracking(
            &[x, y],
            &[dx, dy],
            height,
            down,
            cost,
            &options,
            &mut scratch,
        );
        let mut length = first;
        let mut out = Vec::new();
        for height in heights.into_inner() {
            out.extend([length, height]);
            length *= shrink;
        }
        out
    }

    /// The places of a gradient descent, each with x, y and height. With one try, every step has the
    /// first length.
    #[allow(clippy::too_many_arguments)]
    pub fn descend(
        &self,
        x: f64,
        y: f64,
        promise: f64,
        shrink: f64,
        first: f64,
        tries: usize,
        steps: usize,
    ) -> Vec<f64> {
        let places = RefCell::new(Vec::new());
        let options = GradientDescentOptions {
            max_iters: steps,
            tol: 1e-6,
            line_search_options: line_options(promise, shrink, first, tries.saturating_sub(1)),
            ..Default::default()
        };
        let slope = |p: &[f64], g: &mut [f64]| {
            let (height, slope) = self.land.at([p[0], p[1]]);
            places.borrow_mut().extend([p[0], p[1], height]);
            g.copy_from_slice(&slope);
        };
        let cost = |p: &[f64]| self.land.height([p[0], p[1]]);
        let _ = gradient_descent(&[x, y], cost, slope, &options);
        places.into_inner()
    }

    /// The steps of L-BFGS-B in a box. Each one has x, y, the height, the slope, the direction, the
    /// length, and for both variables whether a side of the box holds it (1) or not (0). The last one is
    /// the end, without a direction.
    #[wasm_bindgen(js_name = inBox)]
    pub fn in_box(&self, x: f64, y: f64, low: &[f64], high: &[f64]) -> Result<Vec<f64>, JsError> {
        if low.len() != 2 || high.len() != 2 {
            return Err(error("a box has two lower and two upper ends"));
        }
        let cost = |p: &[f64]| self.land.height([p[0], p[1]]);
        let slope = |p: &[f64], g: &mut [f64]| g.copy_from_slice(&self.land.at([p[0], p[1]]).1);
        let options = LbfgsbOptions {
            max_iters: 100,
            tol: 1e-3,
            ..Default::default()
        };
        let (end, steps) = lbfgsb_steps(&[x, y], low, high, cost, slope, &options);
        let mut out = Vec::new();
        for s in steps {
            out.extend([s.x[0], s.x[1], s.cost, s.gradient[0], s.gradient[1]]);
            out.extend([s.direction[0], s.direction[1], s.alpha]);
            out.extend(s.held.iter().map(|&h| f64::from(u8::from(h))));
        }
        let (height, slope) = self.land.at([end.x[0], end.x[1]]);
        out.extend([
            end.x[0], end.x[1], height, slope[0], slope[1], 0.0, 0.0, 0.0,
        ]);
        for i in 0..2 {
            let held =
                (end.x[i] <= low[i] && slope[i] > 0.0) || (end.x[i] >= high[i] && slope[i] < 0.0);
            out.push(f64::from(u8::from(held)));
        }
        Ok(out)
    }
}

fn line_options(promise: f64, shrink: f64, first: f64, max_backtrack: usize) -> LineSearchOptions {
    LineSearchOptions {
        c1: promise,
        beta: shrink,
        alpha_init: first,
        max_backtrack,
        ..Default::default()
    }
}

fn weights(numbers: &[f64]) -> Result<PsoOptions, JsError> {
    let &[inertia, cognitive, social] = numbers else {
        return Err(error("a swarm has three weights"));
    };
    Ok(PsoOptions {
        inertia,
        cognitive,
        social,
    })
}

/// A particle swarm that moves one step at a time.
#[wasm_bindgen(js_name = WasmSwarm)]
pub struct WasmSwarm {
    land: Landscape,
    swarm: Swarm,
}

#[wasm_bindgen(js_class = WasmSwarm)]
impl WasmSwarm {
    /// `area` has the left, lower, right and upper end, and `weights` are the ones for going on, for the
    /// own best place, and for the best place of the swarm.
    #[wasm_bindgen(constructor)]
    pub fn new(
        ground: &WasmLandscape,
        area: &[f64],
        count: usize,
        weights_: &[f64],
        seed: u32,
    ) -> Result<WasmSwarm, JsError> {
        if area.len() != 4 || count == 0 {
            return Err(error("a swarm needs an area with four ends and a particle"));
        }
        let land = ground.land;
        let swarm = Swarm::new(
            (area[..2].to_vec(), area[2..].to_vec()),
            count,
            |places| heights(land, places),
            weights(weights_)?,
            Some(u64::from(seed) + 1),
        );
        Ok(Self { land, swarm })
    }

    /// Moves every particle once.
    pub fn step(&mut self) {
        let land = self.land;
        self.swarm.step(|places| heights(land, places));
    }

    /// Eight numbers for each particle, always in the same order: its place, its velocity, its height,
    /// its best place, and the height there.
    pub fn particles(&self) -> Vec<f64> {
        let mut all: Vec<&Particle> = self.swarm.particles.iter().collect();
        all.sort_by_key(|p| p.id);
        all.iter()
            .flat_map(|p| {
                [
                    p.position[0],
                    p.position[1],
                    p.velocity[0],
                    p.velocity[1],
                    p.cost,
                    p.best_position[0],
                    p.best_position[1],
                    p.best_cost,
                ]
            })
            .collect()
    }

    /// The best place of the swarm and its height.
    pub fn best(&self) -> Vec<f64> {
        let place = &self.swarm.best_position;
        vec![place[0], place[1], self.swarm.best_cost]
    }
}

fn heights(land: Landscape, places: &[Vec<f64>]) -> Vec<f64> {
    places.iter().map(|p| land.height([p[0], p[1]])).collect()
}

/// Steps of one particle. `particle` has its place, its velocity, its own best place and the best place
/// of the swarm. Every four numbers of `random`, from 0 to 1, give another step: the new place and the
/// three parts of the velocity.
#[wasm_bindgen(js_name = particleSteps)]
pub fn particle_steps_wasm(
    particle: &[f64],
    weights_: &[f64],
    random: &[f64],
) -> Result<Vec<f64>, JsError> {
    if particle.len() != 8 {
        return Err(error("a particle has eight numbers here"));
    }
    let options = weights(weights_)?;
    let two = |i: usize| particle[i..i + 2].to_vec();
    let mut start = Particle::new(0, two(0), two(2), 0.0);
    start.best_position = two(4);
    let far = [f64::INFINITY; 2];
    let mut out = Vec::new();
    for numbers in random.chunks_exact(4) {
        let mut p = start.clone();
        let next = Cell::new(0);
        p.fly(&particle[6..], (&far.map(|v| -v), &far), &options, || {
            numbers[next.replace(next.get() + 1)]
        });
        out.extend_from_slice(&p.position);
        out.extend(p.parts.concat());
    }
    Ok(out)
}

/// A curve with two numbers a and b that has to go through points.
#[wasm_bindgen(js_name = WasmFit)]
pub struct WasmFit {
    curve: Curve,
    points: Vec<[f64; 2]>,
}

#[derive(Clone, Copy)]
enum Curve {
    /// `a · e^(−b t)`: something that fades away.
    Fading,
    /// `a · t / (b + t)`: something that fills up.
    Filling,
    /// `b · sin(a t)`: a wave.
    Wave,
}

impl Curve {
    /// The height at `t`, and its slopes for a and b.
    fn at(self, a: f64, b: f64, t: f64) -> (f64, [f64; 2]) {
        match self {
            Self::Fading => {
                let e = (-b * t).exp();
                (a * e, [e, -a * t * e])
            }
            Self::Filling => {
                // Without a limit, the curve would break apart at t = −b.
                let below = (b + t).max(1e-3);
                (a * t / below, [t / below, -a * t / (below * below)])
            }
            Self::Wave => {
                let (sin, cos) = (a * t).sin_cos();
                (b * sin, [b * t * cos, sin])
            }
        }
    }
}

#[wasm_bindgen(js_class = WasmFit)]
impl WasmFit {
    /// `fading`, `filling` or `wave`, and the points as pairs of t and height.
    #[wasm_bindgen(constructor)]
    pub fn new(curve: &str, points: &[f64]) -> Result<WasmFit, JsError> {
        let curve = match curve {
            "fading" => Curve::Fading,
            "filling" => Curve::Filling,
            "wave" => Curve::Wave,
            _ => return Err(error("unknown curve")),
        };
        let points = points.chunks_exact(2).map(|p| [p[0], p[1]]).collect();
        Ok(Self { curve, points })
    }

    /// Heights of the curve at `count` places from `from` to `to`.
    pub fn curve(&self, a: f64, b: f64, from: f64, to: f64, count: usize) -> Vec<f64> {
        let t = |i: usize| from + (to - from) * i as f64 / count.max(2).saturating_sub(1) as f64;
        (0..count).map(|i| self.curve.at(a, b, t(i)).0).collect()
    }

    fn misses(&self, p: &[f64]) -> Vec<f64> {
        let miss = |q: &[f64; 2]| self.curve.at(p[0], p[1], q[0]).0 - q[1];
        self.points.iter().map(miss).collect()
    }

    /// Sum of the squared distances between the curve and the points.
    #[wasm_bindgen(js_name = sumOfSquares)]
    pub fn sum_of_squares(&self, a: f64, b: f64) -> f64 {
        self.misses(&[a, b]).iter().map(|v| v * v).sum()
    }

    /// A picture of that sum, from 0 to 1, with a from left to right and b from below to above. It is
    /// flat where the sum is far above the one of a curve that is 0 everywhere.
    pub fn picture(&self, area: &[f64], columns: usize, rows: usize) -> Result<Vec<f32>, JsError> {
        let cells = cells(area, columns, rows)?;
        let far = 3.0 * self.points.iter().map(|q| q[1] * q[1]).sum::<f64>();
        let sum = |p: [f64; 2]| self.sum_of_squares(p[0], p[1]).min(far);
        let heights: Vec<f64> = cells.into_iter().map(sum).collect();
        Ok(shades(&heights, 0.02))
    }

    /// The tries of Levenberg-Marquardt. Each one has a and b, the sum of squares, the damping, the step
    /// for a and b, and the sum of squares behind the step. It is taken if this is smaller.
    pub fn tries(&self, a: f64, b: f64, damping: f64, count: usize) -> Result<Vec<f64>, JsError> {
        let slopes = |p: &[f64]| {
            let row = |q: &[f64; 2]| self.curve.at(p[0], p[1], q[0]).1;
            let rows: Vec<f64> = self.points.iter().flat_map(row).collect();
            Matrix::from_vec(&rows, self.points.len(), 2, Storage::Row)
        };
        let options = LevenbergMarquardtOptions {
            max_iters: count,
            tol: 1e-5,
            lambda0: damping,
            ..Default::default()
        };
        let misses = |p: &[f64]| self.misses(p);
        let (_, tries) = levenberg_marquardt_steps(&[a, b], misses, slopes, &options)
            .map_err(|e| error(&e.to_string()))?;
        Ok(tries
            .iter()
            .flat_map(|t| {
                [
                    t.x[0],
                    t.x[1],
                    t.residual_norm_sq,
                    t.lambda,
                    t.step[0],
                    t.step[1],
                    t.trial_norm_sq,
                ]
            })
            .collect())
    }

    /// The first step for each damping: its two numbers and the sum of squares behind it.
    #[wasm_bindgen(js_name = stepsFor)]
    pub fn steps_for(&self, a: f64, b: f64, dampings: &[f64]) -> Result<Vec<f64>, JsError> {
        let mut out = Vec::new();
        for &damping in dampings {
            let first = self.tries(a, b, damping, 1)?;
            out.extend(first.get(4..7).unwrap_or(&[0.0, 0.0, 0.0]));
        }
        Ok(out)
    }
}

/// The tables of the simplex method for min c·x with A x = b and x ≥ 0, with A row by row. Each one has
/// 4 + m + (m + 1)(n + m + 1) numbers: whether it still looks for a start (1), what happens next (0 a
/// pivot, 1 the end, 2 no solution, 3 no limit), the row and the column of the pivot, the variable of
/// each row, and the table.
#[wasm_bindgen(js_name = simplexSteps)]
pub fn simplex_steps_wasm(c: &[f64], a: &[f64], b: &[f64]) -> Result<Vec<f64>, JsError> {
    let (n, m) = (c.len(), b.len());
    if a.len() != n * m {
        return Err(error("the table does not fit to c and b"));
    }
    let a = Matrix::from_vec(a, m, n, Storage::Row);
    let steps = simplex_steps(&Vector::from_slice(c), &a, &Vector::from_slice(b))
        .map_err(|e| error(&e.to_string()))?;
    let mut out = Vec::new();
    for step in steps {
        let (kind, row, column) = match step.action {
            SimplexAction::Pivot { row, column } => (0.0, row, column),
            SimplexAction::Optimal => (1.0, 0, 0),
            SimplexAction::Infeasible => (2.0, 0, 0),
            SimplexAction::Unbounded { column } => (3.0, 0, column),
        };
        out.extend([
            f64::from(u8::from(step.searching)),
            kind,
            row as f64,
            column as f64,
        ]);
        out.extend(step.basis.iter().map(|&v| v as f64));
        out.extend_from_slice(step.table.data());
    }
    Ok(out)
}

/// A net of `columns` × `rows` knots that is pulled tight above the heights `limits`, found by L-BFGS-B
/// with one unknown for each knot. The knots at the edge stay at the heights of `start`; with one row,
/// it is a rope with two ends. Each step has the energy of the net, how many knots touch their limit,
/// and all heights.
#[wasm_bindgen(js_name = tightNet)]
pub fn tight_net_wasm(
    columns: usize,
    rows: usize,
    start: &[f64],
    limits: &[f64],
    max_steps: usize,
) -> Result<Vec<f64>, JsError> {
    let n = columns * rows;
    if start.len() != n || limits.len() != n || n == 0 {
        return Err(error("the net needs a height and a limit for each knot"));
    }
    let edge = |i: usize| {
        let (x, y) = (i % columns, i / columns);
        x == 0 || x + 1 == columns || (rows > 1 && (y == 0 || y + 1 == rows))
    };
    let pick = |i: usize, limit: f64| if edge(i) { start[i] } else { limit };
    let low: Vec<f64> = (0..n).map(|i| pick(i, limits[i])).collect();
    let high: Vec<f64> = (0..n).map(|i| pick(i, f64::INFINITY)).collect();
    let mut threads = Vec::new();
    for i in 0..n {
        if i % columns + 1 < columns {
            threads.push((i, i + 1));
        }
        if i + columns < n {
            threads.push((i, i + columns));
        }
    }
    let energy = |u: &[f64]| -> f64 {
        let each = threads.iter().map(|&(i, j)| (u[i] - u[j]).powi(2));
        0.5 * each.sum::<f64>()
    };
    let slope = |u: &[f64], g: &mut [f64]| {
        g.fill(0.0);
        for &(i, j) in &threads {
            g[i] += u[i] - u[j];
            g[j] += u[j] - u[i];
        }
    };
    let options = LbfgsbOptions {
        max_iters: max_steps,
        tol: 1e-6,
        ..Default::default()
    };
    let (end, steps) = lbfgsb_steps(start, &low, &high, energy, slope, &options);
    let mut out = Vec::new();
    let states = steps.iter().map(|s| (s.cost, &s.x));
    for (cost, x) in states.chain([(end.cost, &end.x)]) {
        let touching = (0..n).filter(|&i| !edge(i) && x[i] <= low[i]).count();
        out.extend([cost, touching as f64]);
        out.extend_from_slice(x);
    }
    Ok(out)
}
