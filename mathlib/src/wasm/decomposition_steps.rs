//! The steps of Cholesky, Householder QR, SVD and damped least squares for JavaScript.
//!
//! All matrices here are flat arrays, row by row, as people read them.

use wasm_bindgen::prelude::*;

use crate::decomposition::svd_steps::{SvdAction, SvdStep, svd_steps, turn_stretch_turn};
use crate::linear::chol_steps::{
    CholeskyAction, CholeskySteps, bowl_axes, cholesky_steps, normal_points,
};
use crate::linear::damped::{
    DampedSteps, TwoLinkArm, damped_gain, damped_steps, directions, trade_off,
};
use crate::linear::householder::{HouseholderSteps, householder_steps, least_squares_errors};
use crate::{Matrix, Storage, SvdEcon, Vector, svd_econ};

#[allow(clippy::needless_pass_by_value)] // fits into `map_err`
fn error(e: impl std::fmt::Display) -> JsError {
    JsError::new(&e.to_string())
}

fn from_rows(rows: usize, cols: usize, data: &[f64]) -> Result<Matrix<f64>, JsError> {
    if rows == 0 || cols == 0 || data.len() != rows * cols {
        return Err(error("the numbers do not fill the matrix"));
    }
    let mut out = Matrix::with_storage(rows, cols, Storage::Column);
    for (k, &value) in data.iter().enumerate() {
        out.set(k / cols, k % cols, value);
    }
    Ok(out)
}

fn to_rows(m: &Matrix<f64>) -> Vec<f64> {
    (0..m.rows())
        .flat_map(|i| (0..m.cols()).map(move |j| m.get(i, j)))
        .collect()
}

fn check_length(b: &[f64], rows: usize) -> Result<(), JsError> {
    if b.len() == rows {
        Ok(())
    } else {
        Err(error("b needs one entry per row of A"))
    }
}

/// The steps of a Cholesky decomposition, column by column.
#[wasm_bindgen]
pub struct WasmCholeskySteps {
    trace: CholeskySteps,
}

#[wasm_bindgen]
impl WasmCholeskySteps {
    /// Decomposes the symmetric n × n matrix `a`.
    #[wasm_bindgen(constructor)]
    pub fn new(n: usize, a: &[f64]) -> Result<WasmCholeskySteps, JsError> {
        let trace = cholesky_steps(&from_rows(n, n, a)?).map_err(error)?;
        Ok(Self { trace })
    }

    /// Number of steps, with the start.
    #[wasm_bindgen(getter)]
    pub fn length(&self) -> usize {
        self.trace.steps.len()
    }

    /// "start", "root", "divide", "subtract" or "stop".
    pub fn action(&self, step: usize) -> String {
        match self.trace.steps[step].action {
            CholeskyAction::Start => "start",
            CholeskyAction::Root(_) => "root",
            CholeskyAction::Divide(_) => "divide",
            CholeskyAction::Subtract(_) => "subtract",
            CholeskyAction::Stop(_) => "stop",
        }
        .to_string()
    }

    /// The column that a step works on.
    pub fn column(&self, step: usize) -> usize {
        match self.trace.steps[step].action {
            CholeskyAction::Start => 0,
            CholeskyAction::Root(j)
            | CholeskyAction::Divide(j)
            | CholeskyAction::Subtract(j)
            | CholeskyAction::Stop(j) => j,
        }
    }

    /// L as far as it is known after a step.
    pub fn l(&self, step: usize) -> Vec<f64> {
        to_rows(&self.trace.steps[step].l)
    }

    /// What is left of A after a step.
    pub fn rest(&self, step: usize) -> Vec<f64> {
        to_rows(&self.trace.steps[step].rest)
    }

    /// A direction in which xᵀAx is not positive, if the decomposition stopped.
    pub fn downhill(&self) -> Option<Vec<f64>> {
        self.trace.downhill.clone()
    }

    /// Solves A x = b. Returns y of L y = b and then x, or nothing if the decomposition stopped.
    pub fn solve(&self, b: &[f64]) -> Result<Option<Vec<f64>>, JsError> {
        check_length(b, self.trace.last().l.rows())?;
        Ok(self.trace.solve(b).map(|(y, x)| [y, x].concat()))
    }
}

/// The curvatures of the bowl xᵀAx, the smallest first, and then its axes, one after the other.
#[wasm_bindgen(js_name = bowlAxes)]
pub fn bowl_axes_wasm(n: usize, a: &[f64]) -> Result<Vec<f64>, JsError> {
    let (curvatures, axes) = bowl_axes(&from_rows(n, n, a)?).map_err(error)?;
    Ok([curvatures, axes.as_slice().to_vec()].concat())
}

/// Random points of the standard normal distribution, one after the other.
#[wasm_bindgen(js_name = normalPoints)]
pub fn normal_points_wasm(dimension: usize, count: usize, seed: u32) -> Vec<f64> {
    normal_points(dimension, count, seed).as_slice().to_vec()
}

/// The steps of a QR decomposition with Householder mirrors.
#[wasm_bindgen]
pub struct WasmHouseholderSteps {
    trace: HouseholderSteps,
}

#[wasm_bindgen]
impl WasmHouseholderSteps {
    /// Decomposes the matrix `a` and applies the same mirrors to `b`.
    #[wasm_bindgen(constructor)]
    pub fn new(
        rows: usize,
        cols: usize,
        a: &[f64],
        b: &[f64],
    ) -> Result<WasmHouseholderSteps, JsError> {
        check_length(b, rows)?;
        let trace =
            householder_steps(&from_rows(rows, cols, a)?, &Vector::from_slice(b)).map_err(error)?;
        Ok(Self { trace })
    }

    /// Number of mirrors.
    #[wasm_bindgen(getter)]
    pub fn length(&self) -> usize {
        self.trace.mirrors.len()
    }

    /// Unit vector at a right angle to a mirror, or zeros if no mirror is needed.
    pub fn normal(&self, mirror: usize) -> Vec<f64> {
        self.trace.mirrors[mirror].normal.clone()
    }

    /// The entry on the diagonal of R that a mirror makes.
    pub fn target(&self, mirror: usize) -> f64 {
        self.trace.mirrors[mirror].target
    }

    /// The matrix after so many mirrors. After the last one it is R.
    pub fn r(&self, mirrors: usize) -> Vec<f64> {
        to_rows(&self.trace.stages[mirrors].r)
    }

    /// The product of so many mirrors. After the last one it is Q.
    pub fn q(&self, mirrors: usize) -> Vec<f64> {
        to_rows(&self.trace.stages[mirrors].q)
    }

    /// The right side b after so many mirrors.
    pub fn c(&self, mirrors: usize) -> Vec<f64> {
        self.trace.stages[mirrors].c.clone()
    }

    /// The best x, or nothing if a column is a combination of the others.
    pub fn solve(&self) -> Option<Vec<f64>> {
        self.trace.solve().ok()
    }

    /// The distance that is left for the best x.
    pub fn distance(&self) -> f64 {
        self.trace.distance()
    }
}

/// Condition number and relative errors of x with the normal equations, Householder mirrors and
/// Gram–Schmidt, for two columns with a distance of about `epsilon`. NaN means: no answer.
#[wasm_bindgen(js_name = leastSquaresErrors)]
pub fn least_squares_errors_wasm(epsilon: f64) -> Vec<f64> {
    let e = least_squares_errors(epsilon);
    vec![
        e.condition,
        e.normal_equations.unwrap_or(f64::NAN),
        e.householder.unwrap_or(f64::NAN),
        e.gram_schmidt.unwrap_or(f64::NAN),
    ]
}

/// The steps of a singular value decomposition.
#[wasm_bindgen]
pub struct WasmSvdSteps {
    steps: Vec<SvdStep>,
}

#[wasm_bindgen]
impl WasmSvdSteps {
    /// Decomposes the matrix `a`, which must not have more columns than rows.
    #[wasm_bindgen(constructor)]
    pub fn new(rows: usize, cols: usize, a: &[f64]) -> Result<WasmSvdSteps, JsError> {
        let steps = svd_steps(&from_rows(rows, cols, a)?).map_err(error)?;
        Ok(Self { steps })
    }

    /// Number of steps, with the start and the end.
    #[wasm_bindgen(getter)]
    pub fn length(&self) -> usize {
        self.steps.len()
    }

    /// "start", "left", "right", "sweep" or "finish".
    pub fn action(&self, step: usize) -> String {
        match self.steps[step].action {
            SvdAction::Start => "start",
            SvdAction::Left(_) => "left",
            SvdAction::Right(_) => "right",
            SvdAction::Sweep => "sweep",
            SvdAction::Finish => "finish",
        }
        .to_string()
    }

    /// The column that a mirror from the left clears, or the row that one from the right clears.
    pub fn index(&self, step: usize) -> usize {
        match self.steps[step].action {
            SvdAction::Left(i) | SvdAction::Right(i) => i,
            _ => 0,
        }
    }

    /// B, which starts as A and becomes Σ.
    pub fn b(&self, step: usize) -> Vec<f64> {
        to_rows(&self.steps[step].b)
    }

    /// U so far.
    pub fn u(&self, step: usize) -> Vec<f64> {
        to_rows(&self.steps[step].u)
    }

    /// V so far.
    pub fn v(&self, step: usize) -> Vec<f64> {
        to_rows(&self.steps[step].v)
    }

    /// Unit vector at a right angle to the mirror of a step.
    pub fn normal(&self, step: usize) -> Vec<f64> {
        self.steps[step].normal.clone()
    }

    /// The turns of a sweep. Four numbers each: 1 for a turn from the right, the two columns or
    /// rows, and the angle in radians.
    pub fn turns(&self, step: usize) -> Vec<f64> {
        let turns = self.steps[step].turns.iter();
        turns
            .flat_map(|t| {
                [
                    f64::from(u8::from(t.from_right)),
                    t.p as f64,
                    t.q as f64,
                    t.angle,
                ]
            })
            .collect()
    }
}

/// A 2 × 2 matrix as turn, stretch and turn: angle of the first turn, the two singular values, −1 if
/// it also mirrors, and the angle of the last turn.
#[wasm_bindgen(js_name = turnStretchTurn)]
pub fn turn_stretch_turn_wasm(a: &[f64]) -> Result<Vec<f64>, JsError> {
    let t = turn_stretch_turn(&from_rows(2, 2, a)?);
    let mirror = if t.mirrored { -1.0 } else { 1.0 };
    let [first, second] = t.stretch;
    Ok(vec![t.angle_in, first, second, mirror, t.angle_out])
}

/// A picture as a sum of layers: the singular values and vectors of its matrix of gray values.
#[wasm_bindgen]
pub struct WasmLayers {
    svd: SvdEcon,
}

#[wasm_bindgen]
impl WasmLayers {
    /// Decomposes a picture of `rows` × `cols` gray values.
    #[wasm_bindgen(constructor)]
    pub fn new(rows: usize, cols: usize, picture: &[f64]) -> Result<WasmLayers, JsError> {
        let svd = svd_econ(&from_rows(rows, cols, picture)?);
        Ok(Self { svd })
    }

    /// The singular values, the largest first.
    pub fn sigma(&self) -> Vec<f64> {
        self.svd.sigma().data().to_vec()
    }

    /// The sum of the first `count` layers.
    pub fn sum(&self, count: usize) -> Vec<f64> {
        to_rows(
            &self
                .svd
                .reconstruct_rank(count.min(self.svd.sigma().rows())),
        )
    }
}

/// Damped least squares, min ‖Ax − b‖² + λ²‖x‖², with the numbers on the way.
#[wasm_bindgen]
pub struct WasmDampedSteps {
    steps: DampedSteps,
}

#[wasm_bindgen]
impl WasmDampedSteps {
    /// Solves with the damping `lambda`. Without damping, it can fail for a singular matrix.
    #[wasm_bindgen(constructor)]
    pub fn new(
        rows: usize,
        cols: usize,
        a: &[f64],
        b: &[f64],
        lambda: f64,
    ) -> Result<WasmDampedSteps, JsError> {
        check_length(b, rows)?;
        let steps = damped_steps(&from_rows(rows, cols, a)?, b, lambda).map_err(error)?;
        Ok(Self { steps })
    }

    /// AAᵀ.
    pub fn square(&self) -> Vec<f64> {
        to_rows(&self.steps.square)
    }

    /// AAᵀ + λ²I.
    pub fn damped(&self) -> Vec<f64> {
        to_rows(&self.steps.damped)
    }

    /// The solution of (AAᵀ + λ²I) y = b.
    pub fn y(&self) -> Vec<f64> {
        self.steps.y.clone()
    }

    /// The answer x = Aᵀy.
    pub fn x(&self) -> Vec<f64> {
        self.steps.x.clone()
    }

    /// ‖Ax − b‖.
    #[wasm_bindgen(getter)]
    pub fn error(&self) -> f64 {
        self.steps.error
    }

    /// ‖x‖.
    #[wasm_bindgen(getter)]
    pub fn size(&self) -> f64 {
        self.steps.size
    }
}

/// The singular directions of A, one after the other: σ, the share of b, the direction in the space
/// of b and the one in the space of x.
#[wasm_bindgen(js_name = singularDirections)]
pub fn singular_directions(
    rows: usize,
    cols: usize,
    a: &[f64],
    b: &[f64],
) -> Result<Vec<f64>, JsError> {
    check_length(b, rows)?;
    let a = from_rows(rows, cols, a)?;
    Ok(directions(&a, b)
        .into_iter()
        .flat_map(|d| [vec![d.sigma, d.share], d.output, d.input].concat())
        .collect())
}

/// σ / (σ² + λ²), the factor of a singular direction with damping.
#[wasm_bindgen(js_name = dampedGain)]
pub fn damped_gain_wasm(sigma: f64, lambda: f64) -> f64 {
    damped_gain(sigma, lambda)
}

/// Error and size of the damped answer for each λ, in pairs.
#[wasm_bindgen(js_name = dampedTradeOff)]
pub fn damped_trade_off(
    rows: usize,
    cols: usize,
    a: &[f64],
    b: &[f64],
    lambdas: &[f64],
) -> Result<Vec<f64>, JsError> {
    check_length(b, rows)?;
    Ok(trade_off(&from_rows(rows, cols, a)?, b, lambdas).concat())
}

/// A flat robot arm with two links of the lengths `l1` and `l2`, and joint angles in radians.
/// Returns the elbow, the hand and the Jacobian (row by row), 8 numbers.
#[wasm_bindgen(js_name = twoLinkArm)]
pub fn two_link_arm(l1: f64, l2: f64, shoulder: f64, elbow: f64) -> Vec<f64> {
    let arm = TwoLinkArm {
        links: [l1, l2],
        angles: [shoulder, elbow],
    };
    [arm.joints().as_flattened(), &to_rows(&arm.jacobian())].concat()
}
