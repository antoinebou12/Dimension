use algorithms::simulation::kernels::*;
use std::f64::consts::PI;

fn all(radius: f64) -> impl Iterator<Item = (Shape, usize, Kernel)> {
    let kernels = move |shape| [2, 3].map(|d| (shape, d, Kernel::new(shape, radius, d)));
    Shape::ALL.into_iter().flat_map(kernels)
}

#[test]
fn every_kernel_has_a_volume_of_one() {
    for radius in [0.05, 1.0, 3.0] {
        for (shape, dimensions, kernel) in all(radius) {
            let volume = kernel.volume(4000);
            assert!(
                (volume - 1.0).abs() < 1e-6,
                "{shape:?} {dimensions}: {volume}"
            );
        }
    }
}

#[test]
fn slope_and_laplacian_are_the_derivatives() {
    let step = 1e-4;
    for (shape, dimensions, kernel) in all(0.8) {
        // The two pieces of the spline meet at 0.4, and its third derivative jumps there.
        for r in [0.1, 0.25, 0.39, 0.41, 0.6, 0.75] {
            let [before, here, after] = [r - step, r, r + step].map(|r| kernel.weight(r));
            let slope = (after - before) / (2.0 * step);
            let bend = (after - 2.0 * here + before) / (step * step);
            let laplacian = bend + (dimensions - 1) as f64 * slope / r;
            let near = |a: f64, b: f64| (a - b).abs() < 1e-4 * (1.0 + a.abs());
            assert!(near(kernel.slope(r), slope), "{shape:?} {dimensions} {r}");
            assert!(
                near(kernel.laplacian(r), laplacian),
                "{shape:?} {dimensions} {r}"
            );
        }
    }
}

#[test]
fn every_kernel_falls_smoothly_to_zero() {
    for (shape, _, kernel) in all(2.0) {
        let weights: Vec<_> = (1..=100)
            .map(|i| kernel.weight(0.02 * f64::from(i)))
            .collect();
        assert!(weights.windows(2).all(|w| w[0] > w[1]), "{shape:?}");
        for r in [2.0, 2.5, f64::MAX] {
            assert_eq!([kernel.weight(r), kernel.slope(r)], [0.0; 2]);
        }
        assert!(kernel.slope(1.9999).abs() < 1e-3);
    }
}

#[test]
fn each_kernel_has_the_property_it_was_made_for() {
    let h: f64 = 0.5;
    let [poly6, spiky, viscosity, ..] = Shape::ALL.map(|shape| Kernel::new(shape, h, 3));
    // Poly6 stops pushing in the middle. Spiky pushes hardest there.
    assert_eq!(poly6.slope(0.0), 0.0);
    let steepest = (0..50).map(|i| spiky.slope(0.01 * f64::from(i)));
    assert_eq!(steepest.fold(0.0, f64::min), spiky.slope(0.0));
    // The Laplacian of the viscosity kernel is a cone. The one of poly6 is negative in the middle.
    for r in [0.05, 0.2, 0.45] {
        let cone = 45.0 / (PI * h.powi(6)) * (h - r);
        assert!((viscosity.laplacian(r) / cone - 1.0).abs() < 1e-9);
    }
    assert!(poly6.laplacian(0.05) < 0.0);
}

#[test]
fn the_sum_of_all_weights_is_the_density() {
    // One particle of 1 kg on each square of 10 cm × 10 cm: 100 kg per square meter.
    let mut particles = Vec::new();
    for i in 0..400 {
        particles.push([0.1 * f64::from(i % 20), 0.1 * f64::from(i / 20)]);
    }
    for shape in [Shape::Poly6, Shape::CubicSpline, Shape::WendlandC2] {
        let kernel = Kernel::new(shape, 0.4, 2);
        for place in [[1.0, 1.0], [0.95, 0.95], [1.03, 0.98]] {
            let density = kernel.density(&particles, 1.0, place);
            assert!((density - 100.0).abs() < 1.5, "{shape:?}: {density}");
        }
        assert_eq!(kernel.density(&particles, 1.0, [5.0, 5.0]), 0.0);
        assert_eq!(kernel.density(&[], 1.0, [0.0, 0.0]), 0.0);
    }
}

#[test]
#[should_panic(expected = "radius")]
fn a_radius_of_zero_is_an_error() {
    let _ = Kernel::new(Shape::Spiky, 0.0, 2);
}
