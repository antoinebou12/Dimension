//! From Python values to Rust and back.

use mathlib::{Matrix, Storage, Vector};
use pyo3::buffer::PyBuffer;
use pyo3::exceptions::PyValueError;
use pyo3::inspect::PyStaticExpr;
use pyo3::prelude::*;
use pyo3::type_hint_identifier;
use std::cell::RefCell;
use std::fmt::Display;

/// Turns the error of an algorithm into a `ValueError`.
pub fn invalid(error: impl Display) -> PyErr {
    PyValueError::new_err(error.to_string())
}

/// Checks a condition on the input, which the Rust function would answer with a panic.
pub fn require(condition: bool, message: &str) -> PyResult<()> {
    if condition {
        Ok(())
    } else {
        Err(invalid(message))
    }
}

/// The type that editors show for an input: anything that can be iterated.
const fn iterable(item: &'static PyStaticExpr) -> PyStaticExpr {
    const ITERABLE: PyStaticExpr = type_hint_identifier!("collections.abc", "Iterable");
    PyStaticExpr::Subscript {
        value: &ITERABLE,
        slice: item,
    }
}

/// A row of numbers: a list, or any other iterable. Arrays of doubles, such as those of NumPy, are
/// copied in one piece.
pub struct Numbers(pub Vec<f64>);

impl<'py> FromPyObject<'_, 'py> for Numbers {
    type Error = PyErr;
    const INPUT_TYPE: PyStaticExpr = iterable(&type_hint_identifier!("builtins", "float"));

    fn extract(object: Borrowed<'_, 'py, PyAny>) -> PyResult<Self> {
        if let Ok(buffer) = PyBuffer::<f64>::get(&object) {
            require(buffer.dimensions() == 1, "expected one row of numbers")?;
            return Ok(Self(buffer.to_vec(object.py())?));
        }
        let items = object.try_iter()?;
        let numbers: PyResult<_> = items.map(|item| item?.extract()).collect();
        Ok(Self(numbers?))
    }
}

/// A table of numbers: a list of rows, or a two-dimensional array.
pub struct Table {
    pub rows: usize,
    pub columns: usize,
    /// Row by row.
    pub data: Vec<f64>,
}

impl<'py> FromPyObject<'_, 'py> for Table {
    type Error = PyErr;
    const INPUT_TYPE: PyStaticExpr = iterable(&Numbers::INPUT_TYPE);

    fn extract(object: Borrowed<'_, 'py, PyAny>) -> PyResult<Self> {
        if let Ok(buffer) = PyBuffer::<f64>::get(&object)
            && let [rows, columns] = *buffer.shape()
        {
            let data = buffer.to_vec(object.py())?;
            return Ok(Self {
                rows,
                columns,
                data,
            });
        }
        let mut table = Self {
            rows: 0,
            columns: 0,
            data: Vec::new(),
        };
        for row in object.try_iter()? {
            let Numbers(row) = row?.extract()?;
            if table.rows == 0 {
                table.columns = row.len();
            }
            require(
                row.len() == table.columns,
                "all rows must have the same length",
            )?;
            table.data.extend(row);
            table.rows += 1;
        }
        Ok(table)
    }
}

impl Table {
    /// The brightness of the pixels, if the table is a gray picture.
    pub fn pixels(&self) -> Vec<f32> {
        self.data.iter().map(|&value| value as f32).collect()
    }

    pub fn matrix(&self) -> Matrix<f64> {
        Matrix::from_vec(&self.data, self.rows, self.columns, Storage::Row)
    }

    /// The matrix, if it has as many rows as columns.
    pub fn square(&self) -> PyResult<Matrix<f64>> {
        require(self.rows == self.columns, "the matrix must be square")?;
        Ok(self.matrix())
    }
}

/// Values that are stored row by row as a list of rows. `width` must not be 0.
pub fn grid<T: Clone>(values: &[T], width: usize) -> Vec<Vec<T>> {
    values.chunks(width).map(<[T]>::to_vec).collect()
}

/// A matrix as a list of rows.
pub fn rows(matrix: &Matrix<f64>) -> Vec<Vec<f64>> {
    let row = |i| (0..matrix.cols()).map(|j| matrix.get(i, j)).collect();
    (0..matrix.rows()).map(row).collect()
}

pub fn vector(numbers: &Numbers) -> Vector<f64> {
    Vector::from_slice(&numbers.0)
}

/// A function written in Python that an algorithm in Rust calls.
///
/// The algorithms expect a number and not an error. So the first exception is kept, the algorithm
/// gets NaN from then on, and [`finish`](Self::finish) raises the exception.
pub struct Callback<'py> {
    function: Bound<'py, PyAny>,
    error: RefCell<Option<PyErr>>,
}

impl<'py> Callback<'py> {
    pub fn new(function: Bound<'py, PyAny>) -> Self {
        Self {
            function,
            error: RefCell::new(None),
        }
    }

    fn call<T>(&self, run: impl FnOnce(&Bound<'py, PyAny>) -> PyResult<T>) -> Option<T> {
        if self.error.borrow().is_some() {
            return None;
        }
        run(&self.function)
            .map_err(|error| *self.error.borrow_mut() = Some(error))
            .ok()
    }

    /// The value f(x).
    pub fn at(&self, x: f64) -> f64 {
        self.call(|f| f.call1((x,))?.extract()).unwrap_or(f64::NAN)
    }

    /// The change of a state, f(t, state), written into `change`.
    pub fn change(&self, t: f64, state: &[f64], change: &mut [f64]) {
        let result = self.call(|f| {
            let Numbers(new) = f.call1((t, state.to_vec()))?.extract()?;
            require(
                new.len() == change.len(),
                "f must return one number per entry of the state",
            )?;
            change.copy_from_slice(&new);
            Ok(())
        });
        if result.is_none() {
            change.fill(f64::NAN);
        }
    }

    /// The result, or the exception that the Python function raised.
    pub fn finish<T>(self, result: T) -> PyResult<T> {
        self.error.into_inner().map_or(Ok(result), Err)
    }
}
