//! ICP demo state: reference and source point clouds, current transform, and correspondence data.
//!
//! This module is compiled on all targets so it can be unit-tested and benchmarked on native.

use mathlib::decomposition::icp::{icp_run, icp_step, nearest_neighbor, transform_points3};
use mathlib::{matrix4f_mul, Matrix, Matrix4f, Storage};

/// Demo state for point set registration: reference (target) and source point clouds (3×N),
/// current rigid transform, and last matched correspondence for visualization.
///
/// Point clouds are stored as column-major 3×N matrices (points as columns).
/// Correspondence lines: A = nearest reference points, B = transformed source points.
pub struct IcpDemoState {
    reference: Matrix<f64>,
    source: Matrix<f64>,
    transform: Matrix4f,
    last_error: f64,
    /// Last matched reference points (3×n, flat x,y,z per point) for correspondence lines.
    last_correspondence_a: Option<Vec<f64>>,
    /// Last transformed source points (3×n) at step time for correspondence lines.
    last_correspondence_b: Option<Vec<f64>>,
}

impl Default for IcpDemoState {
    fn default() -> Self {
        Self::new()
    }
}

impl IcpDemoState {
    /// Creates a new state with identity transform and empty point sets.
    #[must_use]
    pub fn new() -> Self {
        let mut t = Matrix4f::with_storage(4, 4, Storage::Column);
        t.set_identity();
        Self {
            reference: Matrix::with_storage(3, 0, Storage::Column),
            source: Matrix::with_storage(3, 0, Storage::Column),
            transform: t,
            last_error: 0.0,
            last_correspondence_a: None,
            last_correspondence_b: None,
        }
    }

    /// Sets the reference (target) point cloud from flat `[x,y,z, ...]` data.
    /// Does nothing if `n == 0` or `data.len() < 3 * n`.
    pub fn set_reference(&mut self, n: usize, data: &[f64]) {
        if n == 0 || data.len() < 3 * n {
            return;
        }
        let mut m = Matrix::with_storage(3, n, Storage::Column);
        for j in 0..n {
            for i in 0..3 {
                m.set(i, j, data[3 * j + i]);
            }
        }
        self.reference = m;
    }

    /// Sets the source point cloud from flat `[x,y,z, ...]` data.
    /// Does nothing if `n == 0` or `data.len() < 3 * n`.
    pub fn set_source(&mut self, n: usize, data: &[f64]) {
        if n == 0 || data.len() < 3 * n {
            return;
        }
        let mut m = Matrix::with_storage(3, n, Storage::Column);
        for j in 0..n {
            for i in 0..3 {
                m.set(i, j, data[3 * j + i]);
            }
        }
        self.source = m;
    }

    /// Resets the transform to identity and clears last error and correspondence.
    pub fn reset(&mut self) {
        self.transform.set_identity();
        self.last_error = 0.0;
        self.last_correspondence_a = None;
        self.last_correspondence_b = None;
    }

    /// Updates last_correspondence_a/b from current transform: B = transformed source,
    /// A = nearest in reference. No-op if point counts differ or are zero.
    fn update_correspondence(&mut self) {
        let n = self.reference.cols();
        if n == 0 || self.source.cols() != n {
            return;
        }
        let mut transformed = Matrix::with_storage(3, n, Storage::Column);
        transform_points3(&self.transform, &self.source, &mut transformed);
        let mut a = vec![0.0_f64; 3 * n];
        let mut b = vec![0.0_f64; 3 * n];
        for j in 0..n {
            let p = [
                transformed.get(0, j),
                transformed.get(1, j),
                transformed.get(2, j),
            ];
            let k = nearest_neighbor(&p, &self.reference);
            a[3 * j] = self.reference.get(0, k);
            a[3 * j + 1] = self.reference.get(1, k);
            a[3 * j + 2] = self.reference.get(2, k);
            b[3 * j] = transformed.get(0, j);
            b[3 * j + 1] = transformed.get(1, j);
            b[3 * j + 2] = transformed.get(2, j);
        }
        self.last_correspondence_a = Some(a);
        self.last_correspondence_b = Some(b);
    }

    /// Performs one ICP step: nearest-neighbor correspondences, best-fit rigid, then applies
    /// the delta to the current transform. Returns the current alignment error.
    /// Returns `last_error` unchanged if point sets are empty or sizes differ.
    pub fn step(&mut self) -> f64 {
        if self.reference.cols() == 0 || self.source.cols() != self.reference.cols() {
            return self.last_error;
        }
        let (delta, err) = icp_step(&self.source, &self.reference, &self.transform);
        self.transform = matrix4f_mul(&delta, &self.transform);
        self.last_error = err;
        self.update_correspondence();
        err
    }

    /// Runs ICP until error < `epsilon` or `max_iter` iterations. Returns (final_error, iterations).
    /// Returns (last_error, 0) if point sets are empty or sizes differ.
    pub fn run(&mut self, epsilon: f64, max_iter: usize) -> (f64, usize) {
        if self.reference.cols() == 0 || self.source.cols() != self.reference.cols() {
            return (self.last_error, 0);
        }
        let (err, iters) = icp_run(
            &self.source,
            &self.reference,
            &mut self.transform,
            epsilon,
            max_iter,
        );
        self.last_error = err;
        self.update_correspondence();
        (err, iters)
    }

    /// Returns the last alignment error (sum of distances after last step/run).
    #[must_use]
    pub fn last_error(&self) -> f64 {
        self.last_error
    }

    /// Writes the 4×4 transform (column-major) into `out`. No-op if `out.len() < 16`.
    pub fn get_transform(&self, out: &mut [f64]) {
        if out.len() < 16 {
            return;
        }
        for i in 0..4 {
            for j in 0..4 {
                out[j * 4 + i] = f64::from(self.transform.get(i, j));
            }
        }
    }

    /// Writes the transformed source points (flat x,y,z per point) into `out`.
    /// No-op if `out.len() < 3 * point_count()`.
    pub fn get_transformed_source(&self, out: &mut [f64]) {
        let n = self.source.cols();
        if out.len() < 3 * n {
            return;
        }
        let mut tmp = Matrix::with_storage(3, n, Storage::Column);
        transform_points3(&self.transform, &self.source, &mut tmp);
        for j in 0..n {
            for i in 0..3 {
                out[3 * j + i] = tmp.get(i, j);
            }
        }
    }

    /// Writes the reference points (flat x,y,z per point) into `out`.
    /// No-op if `out.len() < 3 * point_count()`.
    pub fn get_reference_points(&self, out: &mut [f64]) {
        let n = self.reference.cols();
        if out.len() < 3 * n {
            return;
        }
        for j in 0..n {
            for i in 0..3 {
                out[3 * j + i] = self.reference.get(i, j);
            }
        }
    }

    /// Number of points in the reference (and expected source) cloud.
    #[must_use]
    pub fn point_count(&self) -> usize {
        self.reference.cols()
    }

    /// Whether correspondence data from the last step/run is available.
    #[must_use]
    pub fn has_correspondence(&self) -> bool {
        self.last_correspondence_a.is_some() && self.last_correspondence_b.is_some()
    }

    /// Copies last matched reference points (A) into `out`. No-op if no correspondence.
    pub fn get_last_correspondence_a(&self, out: &mut [f64]) {
        if let Some(a) = &self.last_correspondence_a {
            let len = out.len().min(a.len());
            out[..len].copy_from_slice(&a[..len]);
        }
    }

    /// Copies last transformed source points (B) into `out`. No-op if no correspondence.
    pub fn get_last_correspondence_b(&self, out: &mut [f64]) {
        if let Some(b) = &self.last_correspondence_b {
            let len = out.len().min(b.len());
            out[..len].copy_from_slice(&b[..len]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::IcpDemoState;

    #[test]
    fn new_has_identity_and_zero_error() {
        let s = IcpDemoState::new();
        assert_eq!(s.point_count(), 0);
        assert!((s.last_error() - 0.0).abs() < 1e-10);
        assert!(!s.has_correspondence());
        let mut t = [0.0; 16];
        s.get_transform(&mut t);
        assert!((t[0] - 1.0).abs() < 1e-6);
        assert!((t[5] - 1.0).abs() < 1e-6);
        assert!((t[10] - 1.0).abs() < 1e-6);
        assert!((t[15] - 1.0).abs() < 1e-6);
    }

    #[test]
    fn set_reference_source_empty_ignored() {
        let mut s = IcpDemoState::new();
        s.set_reference(0, &[]);
        s.set_source(0, &[]);
        assert_eq!(s.point_count(), 0);
        s.set_reference(1, &[1.0, 0.0, 0.0]); // need 3 elements
        assert_eq!(s.point_count(), 1);
    }

    #[test]
    fn set_reference_source_sizes() {
        let mut s = IcpDemoState::new();
        let ref_data = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
        s.set_reference(3, &ref_data);
        assert_eq!(s.point_count(), 3);
        s.set_source(3, &ref_data);
        assert_eq!(s.point_count(), 3);
    }

    #[test]
    fn step_run_empty_no_panic() {
        let mut s = IcpDemoState::new();
        let e = s.step();
        assert_eq!(e, 0.0);
        let (err, iters) = s.run(1e-8, 10);
        assert_eq!(err, 0.0);
        assert_eq!(iters, 0);
    }

    #[test]
    fn run_identical_clouds_converges() {
        let mut s = IcpDemoState::new();
        // Same point layout as mathlib/tests/linear/icp.rs: 5 points, source = target
        let mut pts = vec![0.0_f64; 15];
        for j in 0..5 {
            pts[3 * j] = (j as f64) * 0.5;
            pts[3 * j + 1] = (j as f64) * 0.1;
            pts[3 * j + 2] = 0.0;
        }
        let n = 5;
        s.set_reference(n, &pts);
        s.set_source(n, &pts);
        let (err, iters) = s.run(1e-8, 20);
        // When source = reference, ICP should converge quickly with small error
        assert!(
            err < 2.0,
            "error should be small when source=reference, got {}",
            err
        );
        assert!((1..=20).contains(&iters));
        assert!(s.has_correspondence());
    }

    #[test]
    fn run_translated_cloud_converges() {
        let mut s = IcpDemoState::new();
        let mut ref_pts = vec![0.0_f64; 15];
        for j in 0..5 {
            ref_pts[3 * j] = (j as f64) * 0.5;
            ref_pts[3 * j + 1] = (j as f64) * 0.1;
            ref_pts[3 * j + 2] = 0.0;
        }
        let mut src_pts = ref_pts.clone();
        for i in (0..15).step_by(3) {
            src_pts[i] += 0.5;
            src_pts[i + 1] += 0.2;
        }
        let n = 5;
        s.set_reference(n, &ref_pts);
        s.set_source(n, &src_pts);
        let (err, iters) = s.run(1e-6, 50);
        assert!(
            err < 5.0,
            "error should be bounded after alignment, got {}",
            err
        );
        assert!((1..=50).contains(&iters));
    }

    #[test]
    fn reset_clears_transform_and_correspondence() {
        let mut s = IcpDemoState::new();
        let pts = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        s.set_reference(2, &pts);
        s.set_source(2, &pts);
        let _ = s.run(1e-8, 5);
        assert!(s.has_correspondence());
        s.reset();
        assert!(!s.has_correspondence());
        assert!((s.last_error() - 0.0).abs() < 1e-10);
    }
}
