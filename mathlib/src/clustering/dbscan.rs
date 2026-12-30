//! DBSCAN clustering (sequential; optional parallel neighborhood computation when `parallel` feature is enabled).
//!
//! Data layout: rows = samples, cols = features. Noise points have label `NOISE`.

use crate::distance;
use crate::events::{debug, info};
use crate::matrix::Matrix;
use std::fmt;

/// Label for noise points (not assigned to any cluster).
pub const NOISE: usize = usize::MAX;

/// Result of DBSCAN: cluster label per point (NOISE for noise).
#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct DbscanResult {
    /// labels[i] = cluster index (0, 1, ...) or NOISE.
    pub(crate) labels: Vec<usize>,
}

impl DbscanResult {
    #[inline]
    pub fn labels(&self) -> &[usize] {
        &self.labels
    }

    #[inline]
    pub fn is_noise(&self, i: usize) -> bool {
        self.labels[i] == NOISE
    }

    /// Number of clusters (max label + 1, excluding NOISE).
    pub fn n_clusters(&self) -> usize {
        self.labels
            .iter()
            .filter(|&&l| l != NOISE)
            .max()
            .map_or(0, |&m| m + 1)
    }
}

/// Run DBSCAN on `data` (rows = samples, cols = features). Points within `eps` (Euclidean) are neighbors.
/// A point is core if its neighborhood, which includes itself, has at least `min_pts` points. Returns
/// labels (cluster id or NOISE).
///
/// # Panics
///
/// If `eps` is not above 0, or if `min_pts` is 0.
pub fn dbscan(data: &Matrix<f64>, eps: f64, min_pts: usize) -> DbscanResult {
    let (n_samples, n_features) = (data.rows(), data.cols());
    assert!(eps > 0.0 && min_pts >= 1);
    debug!(n_samples, n_features, eps, min_pts, "dbscan");
    let neighbors = compute_neighbors(data, n_samples, eps * eps);
    let result = grow_clusters(&neighbors, min_pts, |_, _, _| {});
    info!(n_clusters = result.n_clusters(), "dbscan ok");
    result
}

/// One step of [`dbscan_steps`]: a cluster grows from a core point to its neighbors.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DbscanStep {
    /// The core point.
    pub point: usize,
    /// Its cluster.
    pub cluster: usize,
    /// The neighbors that no step of this cluster has reached before. The core points among them get
    /// a step of their own later.
    pub reached: Vec<usize>,
}

/// What [`dbscan_steps`] finds on the way to the result.
#[derive(Clone, Debug)]
pub struct DbscanSteps {
    /// For each point, all points within `eps`, including itself.
    pub neighbors: Vec<Vec<usize>>,
    /// One step for each core point, in the order in which the clusters grow.
    pub steps: Vec<DbscanStep>,
    /// The same as from [`dbscan`].
    pub result: DbscanResult,
}

/// Runs [`dbscan`] and keeps its steps, for pictures.
///
/// # Panics
///
/// As [`dbscan`].
pub fn dbscan_steps(data: &Matrix<f64>, eps: f64, min_pts: usize) -> DbscanSteps {
    assert!(eps > 0.0 && min_pts >= 1);
    let neighbors = compute_neighbors(data, data.rows(), eps * eps);
    let mut known = vec![false; data.rows()];
    let mut steps: Vec<DbscanStep> = Vec::new();
    let result = grow_clusters(&neighbors, min_pts, |point, cluster, neighbor| {
        if point == neighbor {
            known[point] = true;
            steps.push(DbscanStep {
                point,
                cluster,
                reached: Vec::new(),
            });
        } else if !std::mem::replace(&mut known[neighbor], true)
            && let Some(step) = steps.last_mut()
        {
            step.reached.push(neighbor);
        }
    });
    DbscanSteps {
        neighbors,
        steps,
        result,
    }
}

/// How many points of `data` are within `eps` of a place. DBSCAN calls a point core if this number is
/// at least `min_pts` there. For a picture, `edge` is the size of a pixel: a point whose circle ends
/// inside of the pixel counts in part. With 0, the number is whole.
#[must_use]
pub fn neighbor_density(data: &Matrix<f64>, place: &[f64], eps: f64, edge: f64) -> f64 {
    let share = |i: usize| {
        let square = |(j, &x): (usize, &f64)| (data.get(i, j) - x).powi(2);
        let inside = eps - place.iter().enumerate().map(square).sum::<f64>().sqrt();
        if edge > 0.0 {
            (inside / edge + 0.5).clamp(0.0, 1.0)
        } else {
            f64::from(u8::from(inside >= 0.0))
        }
    };
    (0..data.rows()).map(share).sum()
}

/// Finds the core points and lets a cluster grow from each one that has none yet. Calls
/// `visit(i, cluster, i)` when a cluster takes the core point i, and `visit(i, cluster, j)` for each
/// neighbor j that has no cluster then.
fn grow_clusters(
    neighbors: &[Vec<usize>],
    min_pts: usize,
    mut visit: impl FnMut(usize, usize, usize),
) -> DbscanResult {
    let is_core: Vec<bool> = neighbors.iter().map(|near| near.len() >= min_pts).collect();
    let mut labels = vec![NOISE; neighbors.len()];
    let mut cluster_id = 0usize;
    for i in 0..neighbors.len() {
        if labels[i] != NOISE || !is_core[i] {
            continue;
        }
        expand_cluster(neighbors, &is_core, &mut labels, i, cluster_id, &mut visit);
        cluster_id += 1;
    }
    DbscanResult { labels }
}

/// Neighbors: for each point, indices of points within eps (including self).
fn compute_neighbors(data: &Matrix<f64>, n_samples: usize, eps_sq: f64) -> Vec<Vec<usize>> {
    #[cfg(all(feature = "parallel", not(target_arch = "wasm32")))]
    {
        crate::cpu::threads::map(0..n_samples, |i| {
            let mut nb = Vec::with_capacity(64);
            for j in 0..n_samples {
                if distance::squared_euclidean_rows(data, i, j) <= eps_sq {
                    nb.push(j);
                }
            }
            nb
        })
    }

    #[cfg(not(all(feature = "parallel", not(target_arch = "wasm32"))))]
    {
        let mut neighbors = Vec::with_capacity(n_samples);
        for i in 0..n_samples {
            let mut nb = Vec::with_capacity(64);
            for j in 0..n_samples {
                if distance::squared_euclidean_rows(data, i, j) <= eps_sq {
                    nb.push(j);
                }
            }
            neighbors.push(nb);
        }
        neighbors
    }
}

fn expand_cluster(
    neighbors: &[Vec<usize>],
    is_core: &[bool],
    labels: &mut [usize],
    seed: usize,
    cluster_id: usize,
    visit: &mut impl FnMut(usize, usize, usize),
) {
    let mut stack = vec![seed];
    while let Some(i) = stack.pop() {
        if labels[i] != NOISE {
            continue;
        }
        labels[i] = cluster_id;
        visit(i, cluster_id, i);
        for &j in &neighbors[i] {
            if labels[j] == NOISE {
                visit(i, cluster_id, j);
                if is_core[j] {
                    stack.push(j);
                } else {
                    labels[j] = cluster_id;
                }
            }
        }
    }
}

impl fmt::Display for DbscanResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "DbscanResult labels len={} n_clusters={}",
            self.labels.len(),
            self.n_clusters()
        )
    }
}
