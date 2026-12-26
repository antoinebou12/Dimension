use crate::convert::{Table, require, rows};
use pyo3::prelude::*;

type Rows = Vec<Vec<f64>>;

/// Patterns in data: groups and main directions. Each row of the data is one sample.
#[pymodule]
pub mod learning {
    use super::*;

    /// Splits the samples into `count` groups. Returns the group of each sample and the centers.
    #[pyfunction]
    #[pyo3(signature = (data, count, steps=300))]
    fn kmeans(
        py: Python<'_>,
        data: Table,
        count: usize,
        steps: u32,
    ) -> PyResult<(Vec<usize>, Rows)> {
        require(data.columns > 0, "the samples have no numbers")?;
        require(
            (1..=data.rows).contains(&count),
            "count must be from 1 to the number of samples",
        )?;
        let result = py.detach(|| mathlib::kmeans(&data.matrix(), count, Some(steps)));
        Ok((result.labels().to_vec(), rows(result.centroids())))
    }

    /// Finds groups of any shape, where each sample has at least `neighbors` others (and itself)
    /// within `distance`. Returns the group of each sample, and None for samples without a group.
    #[pyfunction]
    fn dbscan(
        py: Python<'_>,
        data: Table,
        distance: f64,
        neighbors: usize,
    ) -> PyResult<Vec<Option<usize>>> {
        require(distance > 0.0, "distance must be more than 0")?;
        require(neighbors > 0, "neighbors must be at least 1")?;
        let result = py.detach(|| mathlib::dbscan(&data.matrix(), distance, neighbors));
        let labels = result.labels().iter();
        Ok(labels
            .map(|&group| (group != mathlib::NOISE).then_some(group))
            .collect())
    }

    /// Principal components: the directions in which the data varies most. Returns the mean, one
    /// direction per row, and the variance along each.
    #[pyfunction]
    #[pyo3(signature = (data, count=None))]
    fn pca(
        py: Python<'_>,
        data: Table,
        count: Option<usize>,
    ) -> PyResult<(Vec<f64>, Rows, Vec<f64>)> {
        require(data.rows > 0 && data.columns > 0, "there is no data")?;
        let result = py.detach(|| mathlib::pca(&data.matrix(), count));
        Ok((
            result.mean().as_slice().to_vec(),
            rows(&result.components().transpose()),
            result.explained_variance().as_slice().to_vec(),
        ))
    }
}
