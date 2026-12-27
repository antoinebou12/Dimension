use algorithms::fields::diffusion::*;
use algorithms::fields::multigrid::Multigrid;
use algorithms::more_statistic::Pcg32;

#[test]
fn the_error_falls_equally_fast_on_every_size() {
    let mut random = Pcg32::new(9);
    for side in [3, 5, 17, 65, 129] {
        let source: Vec<f64> = (0..side * side).map(|_| random.unit() - 0.5).collect();
        let mut u = vec![0.0; side * side];
        let mut grids = Multigrid::new(side);
        let first = grids.cycle(&mut u, &source);
        for _ in 0..7 {
            grids.cycle(&mut u, &source);
        }
        let left = grids.cycle(&mut u, &source);
        assert!(left < 1e-7 * first, "{side}: {left}");
    }
}

#[test]
fn it_agrees_with_conjugate_gradients() {
    let side = 33;
    let mut random = Pcg32::new(10);
    let source: Vec<f64> = (0..side * side).map(|_| random.unit()).collect();
    let mut plate = Plate::new(side, side);
    for (i, fixed) in plate.fixed.iter_mut().enumerate() {
        *fixed = [i % side, i / side]
            .iter()
            .any(|c| *c == 0 || *c == side - 1);
    }
    let (mut a, mut b) = (vec![0.0; source.len()], vec![0.0; source.len()]);
    let mut grids = Multigrid::new(side);
    for _ in 0..15 {
        grids.cycle(&mut a, &source);
    }
    ConjugateGradient::default().solve(&plate, POISSON, &mut b, &source, 1e-13, 500);
    assert!(a.iter().zip(&b).all(|(a, b)| (a - b).abs() < 1e-9));
}

#[test]
#[should_panic(expected = "wrong size")]
fn a_size_that_cannot_be_halved_is_refused() {
    let _ = Multigrid::new(100);
}
