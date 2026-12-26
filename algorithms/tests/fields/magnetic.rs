use algorithms::fields::magnetic::*;

fn size(b: [f64; 3]) -> f64 {
    b.iter().map(|x| x * x).sum::<f64>().sqrt()
}

fn wire(path: Vec<[f64; 3]>, current: f64) -> Wire {
    Wire { path, current }
}

#[test]
fn the_formula_for_a_piece_is_the_sum_over_tiny_pieces() {
    let (a, b, at) = ([0.1, -0.2, 0.3], [0.5, 0.4, -0.1], [0.0, 0.3, 0.2]);
    let n = 2000;
    let mut sum = [0.0; 3];
    for i in 0..n {
        // The law of Biot and Savart, one short piece after the other.
        let t = (f64::from(i) + 0.5) / f64::from(n);
        let r: [f64; 3] = std::array::from_fn(|k| at[k] - a[k] - t * (b[k] - a[k]));
        let d: [f64; 3] = std::array::from_fn(|k| (b[k] - a[k]) / f64::from(n));
        let strength = PERMEABILITY / (4.0 * std::f64::consts::PI) / size(r).powi(3);
        for (k, sum) in sum.iter_mut().enumerate() {
            let (p, q) = ((k + 1) % 3, (k + 2) % 3);
            *sum += strength * (d[p] * r[q] - d[q] * r[p]);
        }
    }
    let found = segment_field(a, b, at);
    assert!((0..3).all(|k| (found[k] - sum[k]).abs() < 1e-6 * size(sum)));
}

#[test]
fn loops_and_coils_have_the_known_fields() {
    let close = |a: f64, b: f64, part: f64| (a / b - 1.0).abs() < part;
    // One loop with 5 A and a radius of 10 cm: 31.4 µT.
    let ring = [wire(coil(0.0, 0.1, 0.0, 1, 48), 5.0)];
    let [x, y, z] = field(&ring, [0.0; 3]);
    assert!(close(x, 31.416e-6, 1e-4) && close(x, loop_axis(0.1, 5.0, 0.0), 1e-9));
    assert!(y.abs() < 1e-15 && z.abs() < 1e-15);
    // On the axis: μ₀ I R² / 2 (R² + x²)^(3/2).
    let expected = 0.5 * PERMEABILITY * 5.0 * 0.01 / (0.01_f64 + 0.0225).powf(1.5);
    assert!(close(loop_axis(0.1, 5.0, 0.15), expected, 1e-12));
    assert!(close(field(&ring, [0.15, 0.0, 0.0])[0], expected, 2e-3));

    // A pair of Helmholtz is very even in its middle.
    let pair = [-0.05, 0.05].map(|x| wire(coil(x, 0.1, 0.0, 1, 96), 1.0));
    let middle = field(&pair, [0.0; 3])[0];
    assert!(close(middle, helmholtz_center(0.1, 1.0), 1e-3));
    assert!(close(field(&pair, [0.01, 0.0, 0.0])[0], middle, 2e-4));

    // Turns side by side.
    let coil = [wire(coil(0.0, 0.02, 0.4, 200, 24), 2.0)];
    let inside = field(&coil, [0.0; 3])[0];
    assert!(close(inside, coil_center(0.02, 0.4, 200, 2.0), 2e-3));
    assert!(close(inside, PERMEABILITY * 200.0 / 0.4 * 2.0, 6e-3));
}

#[test]
fn two_wires_add_up_or_cancel() {
    let long = |x: f64| vec![[x, 0.0, -100.0], [x, 0.0, 100.0]];
    let field = |b: f64| field(&[wire(long(-0.1), 3.0), wire(long(0.1), b)], [0.0; 3]);
    assert!(size(field(3.0)) < 1e-15);
    let sum = 2.0 * long_wire(0.1, 3.0);
    assert!((size(field(-3.0)) / sum - 1.0).abs() < 1e-6);
}

#[test]
fn a_place_on_the_wire_counts_as_zero() {
    let (a, b) = ([0.0; 3], [1.0, 0.0, 0.0]);
    for x in [-1.0, 0.0, 0.3, 1.0, 2.0] {
        assert_eq!(size(segment_field(a, b, [x, 0.0, 0.0])), 0.0);
    }
    assert_eq!(field(&[wire(vec![], 1.0)], [1.0; 3]), [0.0; 3]);
}
