use algorithms::fields::electric::*;
use algorithms::more_statistic::Pcg32;

fn nano(x: f64, y: f64, amount: f64) -> Charge {
    Charge {
        place: [x, y, 0.0],
        amount: amount * 1e-9,
    }
}

#[test]
fn known_values() {
    // The permittivity of empty space in CODATA 2022.
    assert!((PERMITTIVITY / 8.854_187_818_8e-12 - 1.0).abs() < 1e-9);
    // Halfway between +1 nC and −1 nC at a distance of 20 cm, both fields add up.
    let pair = [nano(-0.1, 0.0, 1.0), nano(0.1, 0.0, -1.0)];
    let [x, y, _] = field(&pair, [0.0; 3]);
    assert!((x - 2.0 * 898.755_178_62).abs() < 1e-6 && y == 0.0);
    assert!(potential(&pair, [0.0, 0.3, 0.0]).abs() < 1e-12);
    // Far away on the axis, a dipole falls with the third power of the distance: 2 k p / r³.
    let far = field(&pair, [100.0, 0.0, 0.0])[0];
    let expected = -2.0 * COULOMB * 0.2e-9 / 100.0_f64.powi(3);
    assert!((far / expected).abs() - 1.0 < 1e-5);
}

#[test]
fn the_field_is_the_slope_of_the_potential() {
    let mut random = Pcg32::new(5);
    let mut number = |size: f64| size * (2.0 * random.unit() - 1.0);
    let charges: Vec<_> = (0..5)
        .map(|_| nano(number(0.2), number(0.2), number(3.0)))
        .collect();
    let (at, d) = ([0.31, -0.27, 0.12], 1e-5);
    let there = field(&charges, at);
    for axis in 0..3 {
        let shifted = |by: f64| {
            let mut place = at;
            place[axis] += by;
            potential(&charges, place)
        };
        let slope = (shifted(d) - shifted(-d)) / (2.0 * d);
        assert!((there[axis] + slope).abs() < 1e-5 * (1.0 + slope.abs()));
    }
}

#[test]
fn the_flux_only_counts_the_charge_inside() {
    let charges = [
        nano(0.03, 0.02, 2.0),
        nano(-0.05, 0.0, -0.5),
        nano(0.3, 0.1, 9.0),
    ];
    let inside = charge_inside(&charges, [0.0; 3], 0.1);
    assert!((inside - 1.5e-9).abs() < 1e-20);
    let flux = flux_through_sphere(&charges, [0.0; 3], 0.1, 100);
    assert!((flux * PERMITTIVITY / inside - 1.0).abs() < 1e-3, "{flux}");
    // No charge inside: as much goes in as comes out.
    let empty = flux_through_sphere(&charges, [0.0, -0.3, 0.0], 0.1, 100);
    assert!(empty.abs() < 1e-3 * flux, "{empty}");
}

#[test]
fn field_lines_go_from_plus_to_minus() {
    let pair = [nano(-0.1, 0.0, 1.0), nano(0.1, 0.0, -1.0)];
    let lines = field_lines(&pair, 16, 0.01, 2.0);
    // All lines of the first charge arrive, except the ones that leave the picture. The other
    // charge fills the gaps, so both have about the same number.
    let ends = |line: &Vec<[f64; 3]>| (line[0], line[line.len() - 1]);
    let near = |p: [f64; 3], x: f64| (p[0] - x).hypot(p[1]) < 0.0101;
    let whole = lines.iter().map(ends);
    let whole = whole
        .filter(|(a, b)| near(*a, -0.1) && near(*b, 0.1))
        .count();
    assert!((12..=16).contains(&whole), "{whole}");
    assert!(lines.len() <= 20, "{}", lines.len());

    // Along a field line, the potential always falls.
    let line = &lines[0];
    let volts: Vec<f64> = line.iter().map(|p| potential(&pair, *p)).collect();
    assert!(volts.windows(2).all(|v| v[1] < v[0]));

    // Three times the charge gives three times as many lines.
    let far = [nano(-50.0, 0.0, 3.0), nano(50.0, 0.0, 1.0)];
    let count = |x: f64| {
        let lines = field_lines(&far, 12, 0.01, 60.0);
        lines.iter().filter(|line| near(line[0], x)).count()
    };
    assert_eq!((count(-50.0), count(50.0)), (12, 4));
}

#[test]
fn nothing_and_zero_are_no_problem() {
    assert_eq!(field(&[], [1.0; 3]), [0.0; 3]);
    assert_eq!(field(&[nano(0.0, 0.0, 1.0)], [0.0; 3]), [0.0; 3]);
    assert!(field_lines(&[], 16, 0.01, 1.0).is_empty());
    assert!(field_lines(&[nano(0.0, 0.0, 0.0)], 16, 0.01, 1.0).is_empty());
    assert_eq!(potential(&[nano(0.0, 0.0, 0.0)], [0.0; 3]), 0.0);
}
