//! The steps of vectors, matrix × vector, elimination and LU for the pages that explain them.
//!
//! Matrices are flat and row by row here, as one reads them. Lists of steps are flat too.

use wasm_bindgen::prelude::*;

use crate::linear::combination::{column_steps, dot_steps, shadow};
use crate::linear::elimination::{
    Action, Answer, LuOptions, condition_number, corners, lu_steps, lu_work, solve_steps,
};
use crate::lu::{LuError, det};
use crate::{Matrix, Storage, Vector};

fn matrix(rows: usize, cols: usize, data: &[f64]) -> Result<Matrix<f64>, JsError> {
    if data.len() != rows * cols {
        return Err(JsError::new(&format!(
            "a {rows} × {cols} matrix needs {} numbers",
            rows * cols
        )));
    }
    Ok(Matrix::from_vec(data, rows, cols, Storage::Row))
}

fn same_length(a: &[f64], b: &[f64]) -> Result<(Vector<f64>, Vector<f64>), JsError> {
    if a.len() != b.len() {
        return Err(JsError::new("both vectors need the same length"));
    }
    Ok((Vector::from_slice(a), Vector::from_slice(b)))
}

/// An action as five numbers: its kind, the column, the row, the other row, and the factor.
/// Kinds: 0 start, 1 swap, 2 subtract, 3 no pivot, 4 forward, 5 backward.
fn code(action: Action) -> [f64; 5] {
    let (kind, column, row, other, factor) = match action {
        Action::Start => (0, 0, 0, 0, 0.0),
        Action::Swap { column, row, other } => (1, column, row, other, 0.0),
        Action::Subtract {
            column,
            from,
            row,
            factor,
        } => (2, column, row, from, factor),
        Action::NoPivot { column } => (3, column, column, 0, 0.0),
        Action::Forward { row } => (4, row, row, 0, 0.0),
        Action::Backward { row } => (5, row, row, 0, 0.0),
    };
    [
        f64::from(kind),
        column as f64,
        row as f64,
        other as f64,
        factor,
    ]
}

fn places(order: &[usize]) -> impl Iterator<Item = f64> + '_ {
    order.iter().map(|&row| row as f64)
}

/// The steps of Gaussian elimination on [A | b]. Each step has the five numbers of its action, the
/// original places of the n rows, the n² numbers of A and the n numbers of b.
#[wasm_bindgen(js_name = solveSteps)]
pub fn solve_steps_wasm(n: usize, a: &[f64], b: &[f64]) -> Result<Vec<f64>, JsError> {
    let trace = solve_steps(&matrix(n, n, a)?, &Vector::from_slice(b))?;
    let mut out = Vec::new();
    for step in trace.steps {
        out.extend(code(step.action));
        out.extend(places(&step.order));
        out.extend_from_slice(step.a.data());
        out.extend_from_slice(&step.b);
    }
    Ok(out)
}

/// What A x = b says about x. The first number is how many answers there are: 1 and x, 0 and the
/// row that cannot be true, or 2 for many, with one answer and the directions to the others.
#[wasm_bindgen(js_name = solveAnswer)]
pub fn solve_answer_wasm(n: usize, a: &[f64], b: &[f64]) -> Result<Vec<f64>, JsError> {
    let trace = solve_steps(&matrix(n, n, a)?, &Vector::from_slice(b))?;
    Ok(match trace.answer {
        Answer::One(x) => [vec![1.0], x].concat(),
        Answer::None { row } => vec![0.0, row as f64],
        Answer::Many { point, directions } => [vec![2.0], point, directions.concat()].concat(),
    })
}

/// The steps of P A = L U, L y = P b and U x = y. Each step has the five numbers of its action, the
/// original places of the n rows, the n² numbers of L and U in one matrix, y and x. Numbers that
/// are not known yet are NaN.
#[wasm_bindgen(js_name = luSteps)]
pub fn lu_steps_wasm(
    n: usize,
    a: &[f64],
    b: &[f64],
    swaps: bool,
    single: bool,
) -> Result<Vec<f64>, JsError> {
    let options = LuOptions { swaps, single };
    let mut out = Vec::new();
    for step in lu_steps(&matrix(n, n, a)?, &Vector::from_slice(b), options)? {
        out.extend(code(step.action));
        out.extend(places(&step.order));
        out.extend_from_slice(step.lu.data());
        out.extend(step.y);
        out.extend(step.x);
    }
    Ok(out)
}

/// Multiplications and divisions for one LU decomposition, and for one right side after it.
#[wasm_bindgen(js_name = luWork)]
pub fn lu_work_wasm(n: u32) -> Vec<f64> {
    let (factor, solve) = lu_work(u64::from(n));
    vec![factor as f64, solve as f64]
}

/// Largest stretch of A divided by the smallest one. Infinite for a singular matrix.
#[wasm_bindgen(js_name = conditionNumber)]
pub fn condition_number_wasm(n: usize, a: &[f64]) -> Result<f64, JsError> {
    Ok(condition_number(&matrix(n, n, a)?))
}

/// Determinant: the area or volume that A makes out of 1, negative if A turns space over.
#[wasm_bindgen(js_name = determinant)]
pub fn determinant_wasm(n: usize, a: &[f64]) -> Result<f64, JsError> {
    match det(&matrix(n, n, a)?) {
        Err(LuError::Singular) => Ok(0.0),
        result => Ok(result?),
    }
}

/// The answers for the 2ⁿ right sides whose numbers are each `error` too large or too small.
#[wasm_bindgen(js_name = solveCorners)]
pub fn solve_corners_wasm(n: usize, a: &[f64], b: &[f64], error: f64) -> Result<Vec<f64>, JsError> {
    let all = corners(&matrix(n, n, a)?, &Vector::from_slice(b), error)?;
    Ok(all.iter().flat_map(|x| x.data().to_vec()).collect())
}

/// Product and sum so far for each term of a · b.
#[wasm_bindgen(js_name = dotSteps)]
pub fn dot_steps_wasm(a: &[f64], b: &[f64]) -> Result<Vec<f64>, JsError> {
    let (a, b) = same_length(a, b)?;
    let steps = dot_steps(&a, &b);
    Ok(steps.iter().flat_map(|s| [s.product, s.sum]).collect())
}

/// The shadow of a on the line through b: its length with a sign, the angle between a and b in
/// radians, the shadow itself, and the rest of a.
#[wasm_bindgen(js_name = shadowOn)]
pub fn shadow_wasm(a: &[f64], b: &[f64]) -> Result<Vec<f64>, JsError> {
    let (a, b) = same_length(a, b)?;
    let s = shadow(&a, &b);
    Ok([&[s.length, s.angle], s.along.data(), s.across.data()].concat())
}

/// A v as a mix of columns: for each column its part vⱼ aⱼ and the sum so far.
#[wasm_bindgen(js_name = columnSteps)]
pub fn column_steps_wasm(rows: usize, a: &[f64], v: &[f64]) -> Result<Vec<f64>, JsError> {
    let steps = column_steps(&matrix(rows, v.len(), a)?, &Vector::from_slice(v));
    let both = |s: &crate::linear::combination::ColumnStep| [s.part.data(), s.sum.data()].concat();
    Ok(steps.iter().flat_map(both).collect())
}
