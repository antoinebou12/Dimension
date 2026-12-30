use mathlib::svm::{SvmKernel, svm_steps};
use mathlib::{Matrix, Storage, SvmError, SvmOptions, svm, svm_rbf};

#[test]
fn svm_separable_two_classes() {
    let mut x = Matrix::with_storage(6, 2, Storage::Column);
    x.set(0, 0, 1.0);
    x.set(0, 1, 2.0);
    x.set(1, 0, 2.0);
    x.set(1, 1, 3.0);
    x.set(2, 0, 2.0);
    x.set(2, 1, 2.0);
    x.set(3, 0, 0.0);
    x.set(3, 1, 0.0);
    x.set(4, 0, 1.0);
    x.set(4, 1, 0.0);
    x.set(5, 0, 0.0);
    x.set(5, 1, 1.0);
    let y = [1.0, 1.0, 1.0, -1.0, -1.0, -1.0];
    let result = svm(&x, &y, None).unwrap();
    let pred = result.predict(&x);
    for (i, &label) in y.iter().enumerate() {
        assert_eq!(
            pred[i], label,
            "sample {} predicted {} expected {}",
            i, pred[i], label
        );
    }
}

#[test]
fn svm_error_label_length() {
    let mut x = Matrix::with_storage(3, 2, Storage::Column);
    x.set(0, 0, 1.0);
    x.set(0, 1, 0.0);
    x.set(1, 0, 0.0);
    x.set(1, 1, 1.0);
    x.set(2, 0, 1.0);
    x.set(2, 1, 1.0);
    let y = [1.0, -1.0]; // length 2, x has 3 rows
    let err = svm(&x, &y, None).unwrap_err();
    assert!(matches!(err, SvmError::LabelLength));
}

#[test]
fn svm_error_single_class() {
    let mut x = Matrix::with_storage(3, 2, Storage::Column);
    x.set(0, 0, 1.0);
    x.set(0, 1, 0.0);
    x.set(1, 0, 0.0);
    x.set(1, 1, 1.0);
    x.set(2, 0, 1.0);
    x.set(2, 1, 1.0);
    let y = [1.0, 1.0, 1.0];
    let err = svm(&x, &y, None).unwrap_err();
    assert!(matches!(err, SvmError::SingleClass));
}

#[test]
fn svm_error_empty_data() {
    let x = Matrix::with_storage(0, 2, Storage::Column);
    let y: [f64; 0] = [];
    let err = svm(&x, &y, None).unwrap_err();
    assert!(matches!(err, SvmError::EmptyData));

    let x_no_cols = Matrix::with_storage(3, 0, Storage::Column);
    let y_no_cols = [1.0, -1.0, 1.0];
    let err2 = svm(&x_no_cols, &y_no_cols, None).unwrap_err();
    assert!(matches!(err2, SvmError::EmptyData));
}

// --- RBF ---

#[test]
fn svm_rbf_separable_two_classes() {
    let mut x = Matrix::with_storage(6, 2, Storage::Column);
    x.set(0, 0, 1.0);
    x.set(0, 1, 2.0);
    x.set(1, 0, 2.0);
    x.set(1, 1, 3.0);
    x.set(2, 0, 2.0);
    x.set(2, 1, 2.0);
    x.set(3, 0, 0.0);
    x.set(3, 1, 0.0);
    x.set(4, 0, 1.0);
    x.set(4, 1, 0.0);
    x.set(5, 0, 0.0);
    x.set(5, 1, 1.0);
    let y = [1.0, 1.0, 1.0, -1.0, -1.0, -1.0];
    let result = svm_rbf(&x, &y, 0.5, None).unwrap();
    let pred = result.predict(&x);
    for (i, &label) in y.iter().enumerate() {
        assert_eq!(
            pred[i], label,
            "sample {} predicted {} expected {}",
            i, pred[i], label
        );
    }
}

#[test]
fn svm_rbf_error_label_length() {
    let mut x = Matrix::with_storage(3, 2, Storage::Column);
    x.set(0, 0, 1.0);
    x.set(0, 1, 0.0);
    x.set(1, 0, 0.0);
    x.set(1, 1, 1.0);
    x.set(2, 0, 1.0);
    x.set(2, 1, 1.0);
    let y = [1.0, -1.0];
    let err = svm_rbf(&x, &y, 0.5, None).unwrap_err();
    assert!(matches!(err, SvmError::LabelLength));
}

#[test]
fn svm_rbf_error_single_class() {
    let mut x = Matrix::with_storage(3, 2, Storage::Column);
    x.set(0, 0, 1.0);
    x.set(0, 1, 0.0);
    x.set(1, 0, 0.0);
    x.set(1, 1, 1.0);
    x.set(2, 0, 1.0);
    x.set(2, 1, 1.0);
    let y = [1.0, 1.0, 1.0];
    let err = svm_rbf(&x, &y, 0.5, None).unwrap_err();
    assert!(matches!(err, SvmError::SingleClass));
}

#[test]
fn svm_rbf_error_empty_data() {
    let x = Matrix::with_storage(0, 2, Storage::Column);
    let y: [f64; 0] = [];
    let err = svm_rbf(&x, &y, 0.5, None).unwrap_err();
    assert!(matches!(err, SvmError::EmptyData));
}

/// Points in two groups with a clear gap between them, on a line that turns with `turn`.
fn two_groups(turn: u32) -> (Matrix<f64>, Vec<f64>) {
    let mut seed = u64::from(turn) + 1;
    let mut random = || {
        seed = seed * 16_807 % 2_147_483_647;
        seed as f64 / 2_147_483_647.0
    };
    let (sin, cos) = (f64::from(turn) * 0.7).sin_cos();
    let mut x = Matrix::with_storage(30, 2, Storage::Column);
    let mut y = Vec::new();
    for i in 0..30 {
        let side = if i % 3 == 0 { 1.0 } else { -1.0 };
        let (across, along) = (side * (0.5 + 3.0 * random()) + 1.0, 8.0 * random() - 4.0);
        x.set(i, 0, cos * across - sin * along);
        x.set(i, 1, sin * across + cos * along);
        y.push(side);
    }
    (x, y)
}

#[test]
fn groups_with_a_gap_are_split_without_mistakes() {
    let options = SvmOptions {
        c: 100.0,
        ..Default::default()
    };
    for turn in 0..50 {
        let (x, y) = two_groups(turn);
        let linear = svm(&x, &y, Some(options.clone())).unwrap();
        assert_eq!(linear.predict(&x), y, "linear, turn {turn}");
        let rbf = svm_rbf(&x, &y, 0.5, Some(options.clone())).unwrap();
        assert_eq!(rbf.predict(&x), y, "rbf, turn {turn}");
    }
}

fn matrix(points: &[[f64; 2]]) -> Matrix<f64> {
    let mut x = Matrix::with_storage(points.len(), 2, Storage::Column);
    for (i, p) in points.iter().enumerate() {
        x.set(i, 0, p[0]);
        x.set(i, 1, p[1]);
    }
    x
}

/// The widest street between x = 0 and x = 2 has its middle at x = 1, whatever is behind its edges.
#[test]
fn only_the_points_at_the_edge_hold_the_street() {
    let y = [-1.0, 1.0, -1.0, 1.0];
    for far in [[[-3.0, 1.0], [4.0, -2.0]], [[-0.5, 7.0], [9.0, 3.0]]] {
        let x = matrix(&[[0.0, 0.0], [2.0, 0.0], far[0], far[1]]);
        let steps = svm_steps(&x, &y, SvmKernel::Linear, None).unwrap();
        let end = steps.last().unwrap();
        for (alpha, wanted) in end.alpha.iter().zip([0.5, 0.5, 0.0, 0.0]) {
            assert!((alpha - wanted).abs() < 1e-3, "{:?}", end.alpha);
        }
        let line = svm(&x, &y, None).unwrap();
        assert_eq!(line.bias(), end.bias);
        for (place, value) in [([1.0, 5.0], 0.0), ([0.0, 5.0], -1.0), ([2.0, 5.0], 1.0)] {
            assert!((line.decision_row(&place) - value).abs() < 1e-2);
        }
    }
}

#[test]
fn a_ring_needs_a_curved_border() {
    let turn = |i: usize, r: f64| {
        let (s, c) = (i as f64 * std::f64::consts::TAU / 12.0).sin_cos();
        [r * c, r * s]
    };
    let points: Vec<_> = (0..24)
        .map(|i| turn(i, if i < 12 { 0.5 } else { 2.0 }))
        .collect();
    let y: Vec<_> = (0..24).map(|i| if i < 12 { 1.0 } else { -1.0 }).collect();
    let x = matrix(&points);
    let options = SvmOptions {
        c: 100.0,
        ..Default::default()
    };
    let curved = svm_rbf(&x, &y, 0.5, Some(options.clone())).unwrap();
    assert_eq!(curved.predict(&x), y);
    let straight = svm(&x, &y, Some(options)).unwrap();
    assert_ne!(straight.predict(&x), y);
}
