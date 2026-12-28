use crate::convert::{Table, grid, invalid, require, rows};
use algorithms::clustering::mixture;
use algorithms::more_statistic::Pcg32;
use pyo3::prelude::*;

type Rows = Vec<Vec<f64>>;
/// Weights, means, covariances and shares.
type Mixture = (Vec<f64>, Rows, Vec<Rows>, Rows);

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

    /// Finds `count` groups with soft borders: a mixture of Gaussians, with the EM algorithm.
    ///
    /// Returns the weight, the mean and the covariance matrix of each group, and for each sample its
    /// share of each group. The shares of a sample add up to 1.
    #[pyfunction]
    #[pyo3(signature = (data, count, seed=1))]
    fn gaussian_mixture(py: Python<'_>, data: Table, count: usize, seed: u64) -> PyResult<Mixture> {
        let d = data.columns;
        require(d > 0, "the samples have no numbers")?;
        let found = py.detach(|| mixture::fit(&data.data, d, count, &mut Pcg32::new(seed)));
        let found = found.map_err(invalid)?;
        let shapes = found.mixture.covariances().chunks(d * d);
        Ok((
            found.mixture.weights().to_vec(),
            grid(found.mixture.means(), d),
            shapes.map(|shape| grid(shape, d)).collect(),
            grid(&found.shares, count),
        ))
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
