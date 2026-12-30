//! The steps of DBSCAN, PCA and the SVM for the pages that explain them. Points are flat arrays, one
//! after the other.

use wasm_bindgen::prelude::*;

use crate::clustering::{DbscanSteps, NOISE, dbscan, dbscan_steps, neighbor_density};
use crate::decomposition::pca::{Pca, pca, spread_along};
use crate::svm::{SvmKernel, SvmOptions, SvmRbfResult, SvmResult, SvmStep, svm_steps};
use crate::{Matrix, Storage};

fn error(text: &str) -> JsError {
    JsError::new(text)
}

fn table(points: &[f64], columns: usize) -> Result<Matrix<f64>, JsError> {
    if columns == 0 || points.is_empty() || !points.len().is_multiple_of(columns) {
        return Err(error("there are no points, or a number is missing"));
    }
    if points.iter().any(|v| !v.is_finite()) {
        return Err(error("a point is not a number"));
    }
    let mut out = Matrix::with_storage(points.len() / columns, columns, Storage::Column);
    for (k, &value) in points.iter().enumerate() {
        out.set(k / columns, k % columns, value);
    }
    Ok(out)
}

/// A number at each corner of a grid, row by row from the top. `area` has the left, lower, right and
/// upper end.
fn grid(
    area: &[f64],
    columns: usize,
    rows: usize,
    value: impl Fn(&[f64; 2]) -> f64,
) -> Result<Vec<f32>, JsError> {
    let &[left, bottom, right, top] = area else {
        return Err(error("an area has a left, lower, right and upper end"));
    };
    if !(2..=1000).contains(&columns) || !(2..=1000).contains(&rows) {
        return Err(error("a grid needs 2 to 1000 rows and columns"));
    }
    let x = |i: usize| left + (right - left) * i as f64 / (columns - 1) as f64;
    let y = |j: usize| top - (top - bottom) * j as f64 / (rows - 1) as f64;
    let all = 0..columns * rows;
    Ok(all
        .map(|k| value(&[x(k % columns), y(k / columns)]) as f32)
        .collect())
}

/// DBSCAN for points in the plane, with its steps.
#[wasm_bindgen(js_name = WasmDbscanSteps)]
pub struct WasmDbscanSteps {
    data: Matrix<f64>,
    eps: f64,
    trace: DbscanSteps,
}

#[wasm_bindgen(js_class = WasmDbscanSteps)]
impl WasmDbscanSteps {
    #[wasm_bindgen(constructor)]
    pub fn new(points: &[f64], eps: f64, min_pts: usize) -> Result<WasmDbscanSteps, JsError> {
        let data = table(points, 2)?;
        if eps.is_nan() || eps <= 0.0 || min_pts == 0 {
            return Err(error("the radius and the number of points must be above 0"));
        }
        let trace = dbscan_steps(&data, eps, min_pts);
        Ok(Self { data, eps, trace })
    }

    /// Number of steps in which a group grows.
    #[wasm_bindgen(getter)]
    pub fn length(&self) -> usize {
        self.trace.steps.len()
    }

    /// The core point of a step, its group, and the points that it reaches first.
    pub fn step(&self, k: usize) -> Vec<usize> {
        self.trace.steps.get(k).map_or(Vec::new(), |step| {
            [&[step.point, step.cluster], &step.reached[..]].concat()
        })
    }

    /// The points in the circle around point `i`, with itself.
    pub fn neighbors(&self, i: usize) -> Vec<usize> {
        self.trace.neighbors.get(i).cloned().unwrap_or_default()
    }

    /// How many points are in each circle.
    pub fn counts(&self) -> Vec<usize> {
        self.trace.neighbors.iter().map(Vec::len).collect()
    }

    /// The group of each point, or -1 for noise.
    pub fn labels(&self) -> Vec<i32> {
        let number = |&l: &usize| i32::try_from(l).unwrap_or(-1);
        self.trace.result.labels().iter().map(number).collect()
    }

    /// How many points a circle around each corner of a grid has. `edge` is the size of a cell.
    pub fn density(
        &self,
        area: &[f64],
        columns: usize,
        rows: usize,
        edge: f64,
    ) -> Result<Vec<f32>, JsError> {
        grid(area, columns, rows, |place| {
            neighbor_density(&self.data, place, self.eps, edge)
        })
    }
}

/// For each radius, the number of groups that DBSCAN finds, and the number of points without a group.
#[wasm_bindgen(js_name = dbscanForRadii)]
pub fn dbscan_for_radii_wasm(
    points: &[f64],
    min_pts: usize,
    radii: &[f64],
) -> Result<Vec<usize>, JsError> {
    let data = table(points, 2)?;
    if min_pts == 0 || radii.iter().any(|r| r.is_nan() || *r <= 0.0) {
        return Err(error("a radius and the number of points must be above 0"));
    }
    let run = |&eps: &f64| {
        let found = dbscan(&data, eps, min_pts);
        let noise = found.labels().iter().filter(|&&l| l == NOISE).count();
        [found.n_clusters(), noise]
    };
    Ok(radii.iter().flat_map(run).collect())
}

/// A cloud of points with its principal components.
#[wasm_bindgen(js_name = WasmCloud)]
pub struct WasmCloud {
    data: Matrix<f64>,
    pca: Pca,
}

#[wasm_bindgen(js_class = WasmCloud)]
impl WasmCloud {
    /// `size` is the count of numbers for each point.
    #[wasm_bindgen(constructor)]
    pub fn new(points: &[f64], size: usize) -> Result<WasmCloud, JsError> {
        let data = table(points, size)?;
        if data.rows() < size {
            return Err(error("a cloud needs at least as many points as directions"));
        }
        let pca = pca(&data, None);
        Ok(Self { data, pca })
    }

    /// The middle of the cloud.
    pub fn mean(&self) -> Vec<f64> {
        let mean = self.pca.mean();
        (0..mean.rows()).map(|i| mean.get(i)).collect()
    }

    /// One component after the other, each with length 1.
    pub fn components(&self) -> Vec<f64> {
        let all = self.pca.components();
        (0..all.cols())
            .flat_map(|j| (0..all.rows()).map(move |i| all.get(i, j)))
            .collect()
    }

    /// The variance along each component.
    pub fn spreads(&self) -> Vec<f64> {
        let all = self.pca.explained_variance();
        (0..all.rows()).map(|i| all.get(i)).collect()
    }

    /// The variance along any direction.
    #[wasm_bindgen(js_name = spreadAlong)]
    pub fn spread_along(&self, direction: &[f64]) -> Result<f64, JsError> {
        if direction.len() != self.data.cols() {
            return Err(error("a direction needs one number for each column"));
        }
        Ok(spread_along(&self.data, direction))
    }
}

/// The training of an SVM for points in the plane.
#[wasm_bindgen(js_name = WasmSvmSteps)]
pub struct WasmSvmSteps {
    data: Matrix<f64>,
    sides: Vec<f64>,
    kernel: SvmKernel,
    steps: Vec<SvmStep>,
}

enum Model {
    Line(SvmResult),
    Bumps(SvmRbfResult),
}

impl Model {
    fn decision(&self, place: &[f64]) -> f64 {
        match self {
            Model::Line(line) => line.decision_row(place),
            Model::Bumps(bumps) => bumps.decision_row(place),
        }
    }
}

impl WasmSvmSteps {
    fn state(&self, k: usize) -> &SvmStep {
        &self.steps[k.min(self.steps.len() - 1)]
    }

    fn model(&self, k: usize) -> Model {
        let SvmStep { alpha, bias, .. } = self.state(k);
        let (x, y) = (&self.data, &self.sides);
        match self.kernel {
            SvmKernel::Linear => Model::Line(SvmResult::from_alpha(x, y, alpha, *bias)),
            SvmKernel::Rbf(gamma) => {
                Model::Bumps(SvmRbfResult::from_alpha(x, y, alpha, *bias, gamma))
            }
        }
    }
}

#[wasm_bindgen(js_class = WasmSvmSteps)]
impl WasmSvmSteps {
    /// `sides` has 1 or -1 for each point. With a `gamma` of 0, the border is straight.
    #[wasm_bindgen(constructor)]
    pub fn new(
        points: &[f64],
        sides: &[f64],
        gamma: f64,
        strictness: f64,
    ) -> Result<WasmSvmSteps, JsError> {
        let data = table(points, 2)?;
        if !(gamma >= 0.0 && strictness > 0.0) {
            return Err(error("gamma cannot be negative, and C must be above 0"));
        }
        let kernel = if gamma > 0.0 {
            SvmKernel::Rbf(gamma)
        } else {
            SvmKernel::Linear
        };
        let options = SvmOptions {
            c: strictness,
            ..Default::default()
        };
        let steps = svm_steps(&data, sides, kernel, Some(options))
            .map_err(|e| JsError::new(&e.to_string()))?;
        Ok(Self {
            data,
            sides: sides
                .iter()
                .map(|v| if *v > 0.0 { 1.0 } else { -1.0 })
                .collect(),
            kernel,
            steps,
        })
    }

    /// Number of steps. State 0 is the start, and the state with this number is the solution.
    #[wasm_bindgen(getter)]
    pub fn length(&self) -> usize {
        self.steps.len() - 1
    }

    /// The weight of each point.
    pub fn weights(&self, k: usize) -> Vec<f64> {
        self.state(k).alpha.clone()
    }

    /// The two points that the next step changes, or nothing at the end.
    pub fn pair(&self, k: usize) -> Vec<usize> {
        self.state(k).pair.map_or(Vec::new(), |p| p.to_vec())
    }

    /// How much two points disagree about the place of the border.
    pub fn gap(&self, k: usize) -> f64 {
        self.state(k).gap
    }

    /// The decision value at each point.
    pub fn values(&self, k: usize) -> Vec<f64> {
        let model = self.model(k);
        let place = |i: usize| [self.data.get(i, 0), self.data.get(i, 1)];
        (0..self.data.rows())
            .map(|i| model.decision(&place(i)))
            .collect()
    }

    /// The two numbers of w and the bias of a straight border, or nothing for a curved one.
    pub fn line(&self, k: usize) -> Vec<f64> {
        match self.model(k) {
            Model::Line(line) => vec![line.weights().get(0), line.weights().get(1), line.bias()],
            Model::Bumps(_) => Vec::new(),
        }
    }

    /// The decision value at each corner of a grid.
    pub fn picture(
        &self,
        k: usize,
        area: &[f64],
        columns: usize,
        rows: usize,
    ) -> Result<Vec<f32>, JsError> {
        let model = self.model(k);
        grid(area, columns, rows, |place| model.decision(place))
    }
}
