//! The steps of a dot product and of matrix × vector against the library.

use mathlib::linear::combination::{column_steps, dot_steps, shadow};
use mathlib::{Matrix, Storage, Vector};
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};

fn vector(values: &[f64]) -> Vector<f64> {
    Vector::from_slice(values)
}

#[test]
fn the_products_add_up_to_the_dot_product() {
    let (a, b) = (vector(&[1.0, -2.0, 3.0]), vector(&[4.0, 5.0, 0.5]));
    let steps = dot_steps(&a, &b);
    assert_eq!(
        steps.iter().map(|s| s.product).collect::<Vec<_>>(),
        [4.0, -10.0, 1.5]
    );
    assert_eq!(
        steps.iter().map(|s| s.sum).collect::<Vec<_>>(),
        [4.0, -6.0, -4.5]
    );
    assert_eq!(steps[2].sum, a.dot(&b));
}

#[test]
fn a_shadow_and_the_rest_are_at_a_right_angle_and_add_up() {
    let (a, b) = (vector(&[3.0, 1.0, -2.0]), vector(&[1.0, 4.0, 2.0]));
    let s = shadow(&a, &b);
    assert!(s.across.dot(&b).abs() < 1e-12);
    assert!((s.along.norm() - s.length.abs()).abs() < 1e-12);
    for i in 0..3 {
        assert!((s.along.get(i) + s.across.get(i) - a.get(i)).abs() < 1e-12);
    }
}

#[test]
fn the_sign_of_the_shadow_follows_the_angle() {
    let b = vector(&[2.0, 0.0]);
    for (a, length, angle) in [
        ([1.0, 1.0], 1.0, FRAC_PI_4),
        ([0.0, 3.0], 0.0, FRAC_PI_2),
        ([-1.0, 1.0], -1.0, 3.0 * FRAC_PI_4),
        ([-2.0, 0.0], -2.0, PI),
    ] {
        let s = shadow(&vector(&a), &b);
        assert!((s.length - length).abs() < 1e-12);
        assert!((s.angle - angle).abs() < 1e-12);
    }
}

#[test]
fn a_zero_vector_has_no_angle_and_no_shadow() {
    let zero = vector(&[0.0, 0.0]);
    let s = shadow(&vector(&[1.0, 2.0]), &zero);
    assert_eq!((s.length, s.along.data()), (0.0, &[0.0, 0.0][..]));
    assert!(s.angle.is_nan());
    assert!(shadow(&zero, &vector(&[1.0, 2.0])).angle.is_nan());
}

#[test]
fn the_parts_of_the_columns_add_up_to_the_product() {
    // Two unknowns, three rows.
    let a = Matrix::from_vec(&[1.0, 2.0, 0.0, -1.0, 3.0, 4.0], 3, 2, Storage::Row);
    let v = vector(&[2.0, -1.0]);
    let steps = column_steps(&a, &v);
    assert_eq!(steps[0].part.data(), [2.0, 0.0, 6.0]);
    assert_eq!(steps[1].part.data(), [-2.0, 1.0, -4.0]);
    assert_eq!(steps[0].sum.data(), [2.0, 0.0, 6.0]);
    assert_eq!(steps[1].sum.data(), (&a * &v).data());
}
