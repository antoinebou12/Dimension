use algorithms::fields::diffusion::*;
use algorithms::linear::solve_in_place;
use algorithms::more_statistic::Pcg32;
use std::f64::consts::PI;

/// A square with fixed edges and one arc of a sine in both directions. For such a wave, the
/// Laplacian is the wave itself times a number, which comes with it.
fn sine(side: usize, waves: (usize, usize)) -> (Plate, Vec<f64>, f64) {
    let mut plate = Plate::new(side, side);
    let (last, mut u) = (side - 1, vec![0.0; side * side]);
    let turn = |k: usize| PI * k as f64 / last as f64;
    for i in 0..u.len() {
        let (x, y) = (i % side, i / side);
        plate.fixed[i] = x == 0 || y == 0 || x == last || y == last;
        u[i] = (turn(waves.0) * x as f64).sin() * (turn(waves.1) * y as f64).sin();
    }
    let part = |k: usize| -4.0 * (0.5 * turn(k)).sin().powi(2);
    (plate, u, part(waves.0) + part(waves.1))
}

fn largest_error(a: &[f64], b: impl Iterator<Item = f64>) -> f64 {
    a.iter().zip(b).fold(0.0, |m, (x, y)| m.max((x - y).abs()))
}

#[test]
fn a_wave_of_heat_fades_by_the_exact_factor() {
    let (plate, start, laplacian) = sine(33, (2, 3));
    let mut scratch = vec![0.0; start.len()];
    let mut solver = ConjugateGradient::default();
    for rate in [0.1, 0.25] {
        let (mut explicit, mut implicit) = (start.clone(), start.clone());
        for _ in 0..20 {
            plate.heat_explicit(&mut explicit, rate, &mut scratch);
            plate.heat_implicit(&mut implicit, rate, &mut solver);
        }
        let factor = (1.0 + rate * laplacian).powi(20);
        assert!(largest_error(&explicit, start.iter().map(|u| factor * u)) < 1e-12);
        let factor = (1.0 - rate * laplacian).powi(-20);
        assert!(largest_error(&implicit, start.iter().map(|u| factor * u)) < 1e-5);
    }
}

#[test]
fn only_the_implicit_step_survives_a_large_rate() {
    let mut random = Pcg32::new(6);
    let plate = Plate::new(20, 15);
    let start: Vec<f64> = (0..300).map(|_| random.unit()).collect();
    let mut scratch = vec![0.0; 300];
    let mut solver = ConjugateGradient::default();
    let mut largest = |rate: f64, implicit: bool| {
        let mut u = start.clone();
        for _ in 0..300 {
            if implicit {
                plate.heat_implicit(&mut u, rate, &mut solver);
            } else {
                plate.heat_explicit(&mut u, rate, &mut scratch);
            }
        }
        u.iter().fold(0.0_f64, |m, v| m.max(v.abs()))
    };
    assert!(largest(MAX_RATE, false) <= 1.0);
    assert!(largest(1.1 * MAX_RATE, false) > 1e6);
    assert!(largest(100.0, true) <= 1.0);
}

#[test]
fn an_insulated_plate_loses_no_heat() {
    let mut random = Pcg32::new(7);
    let plate = Plate::new(24, 10);
    let mut u: Vec<f64> = (0..240).map(|_| 100.0 * random.unit()).collect();
    let total: f64 = u.iter().sum();
    for i in 0..500 {
        if i % 2 == 0 {
            plate.heat_explicit(&mut u, 0.2, &mut vec![0.0; 240]);
        } else {
            plate.heat_implicit(&mut u, 5.0, &mut ConjugateGradient::default());
        }
    }
    assert!((u.iter().sum::<f64>() / total - 1.0).abs() < 1e-6);
    // In the end, it is equally warm everywhere.
    assert!(largest_error(&u, std::iter::repeat(total / 240.0)) < 1e-2);
}

#[test]
fn poisson_gives_the_sine_back() {
    let (plate, exact, laplacian) = sine(33, (1, 2));
    let source: Vec<f64> = exact.iter().map(|u| -laplacian * u).collect();
    let mut u = vec![0.0; exact.len()];
    let mut solver = ConjugateGradient::default();
    let count = solver.solve(&plate, POISSON, &mut u, &source, 1e-12, 500);
    assert!(largest_error(&u, exact.iter().copied()) < 1e-10);
    // One wave is one direction, so one iteration is enough.
    assert!(count <= 2, "{count}");
}

#[test]
fn all_solvers_agree_with_elimination() {
    let mut random = Pcg32::new(8);
    let (width, height) = (9, 7);
    let mut plate = Plate::new(width, height);
    let mut start = vec![0.0; width * height];
    for i in 0..start.len() {
        plate.fixed[i] = random.below(6) == 0;
        if plate.fixed[i] {
            start[i] = 10.0 * random.unit();
        }
    }
    let source: Vec<f64> = start.iter().map(|_| random.unit() - 0.3).collect();
    for equation in [
        POISSON,
        Equation {
            keep: 1.0,
            spread: 3.0,
        },
    ] {
        // The same equations as a full matrix. One column is the effect of one cell.
        let n = start.len();
        let mut matrix = vec![0.0; n * n];
        let (mut effect, mut unit) = (vec![0.0; n], vec![0.0; n]);
        for column in 0..n {
            unit.fill(0.0);
            unit[column] = 1.0;
            plate.laplacian(&unit, &mut effect);
            for row in 0..n {
                matrix[row * n + column] = if plate.fixed[row] {
                    unit[row]
                } else {
                    equation.keep * unit[row] - equation.spread * effect[row]
                };
            }
        }
        let pick = |i: usize| if plate.fixed[i] { start[i] } else { source[i] };
        let mut exact: Vec<f64> = (0..n).map(pick).collect();
        solve_in_place(&mut matrix, &mut exact).unwrap();

        let mut answers = [(); 4].map(|()| start.clone());
        let [jacobi, gauss_seidel, over_relaxed, conjugate] = &mut answers;
        for _ in 0..3000 {
            plate.jacobi(equation, jacobi, &source, &mut effect);
            plate.over_relax(equation, gauss_seidel, &source, 1.0);
            plate.over_relax(equation, over_relaxed, &source, 1.5);
        }
        ConjugateGradient::default().solve(&plate, equation, conjugate, &source, 1e-13, 500);
        for answer in &answers {
            assert!(largest_error(answer, exact.iter().copied()) < 1e-9);
        }
    }
}

#[test]
fn over_relaxation_needs_far_fewer_passes() {
    let (plate, exact, laplacian) = sine(65, (1, 1));
    let source: Vec<f64> = exact.iter().map(|u| -laplacian * u).collect();
    let passes = |overshoot: f64| {
        let mut u = vec![0.0; exact.len()];
        let mut done = 0;
        while largest_error(&u, exact.iter().copied()) > 1e-3 {
            plate.over_relax(POISSON, &mut u, &source, overshoot);
            done += 1;
        }
        done
    };
    let (slow, fast) = (passes(1.0), passes(best_overshoot(63)));
    assert!(slow > 15 * fast, "{slow} {fast}");
}

#[test]
fn the_laplacian_is_right_on_plates_of_every_shape() {
    let mut random = Pcg32::new(5);
    for (width, height) in [(0, 0), (4, 0), (1, 1), (1, 5), (5, 1), (2, 2), (6, 4)] {
        let mut plate = Plate::new(width, height);
        let u: Vec<f64> = plate.fixed.iter().map(|_| random.unit()).collect();
        for fixed in &mut plate.fixed {
            *fixed = random.unit() < 0.2;
        }
        let mut fast = vec![9.0; u.len()];
        plate.laplacian(&u, &mut fast);
        let simple = (0..u.len()).map(|i| {
            let near = |j: &usize| {
                let across = (i % width).abs_diff(j % width);
                across + (i / width).abs_diff(j / width) == 1
            };
            let flow: f64 = (0..u.len()).filter(near).map(|j| u[j] - u[i]).sum();
            if plate.fixed[i] { 0.0 } else { flow }
        });
        assert!(largest_error(&fast, simple) < 1e-12, "{width} x {height}");
    }
}
