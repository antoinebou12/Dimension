use algorithms::more_statistic::Pcg32;
use algorithms::more_statistic::metropolis::metropolis_step;
use algorithms::more_statistic::statistics::Summary;

#[test]
fn a_walk_finds_the_mean_and_the_spread_of_a_tilted_bell() {
    // Mean (1, −2), standard deviations 1 and 0.5, correlation 0.6. The factor 40 does not matter.
    let density = |p: &[f64; 2]| {
        let (x, y) = (p[0] - 1.0, (p[1] + 2.0) / 0.5);
        40.0 * (-(x * x - 1.2 * x * y + y * y) / (2.0 * 0.64)).exp()
    };
    const STEPS: u32 = 200_000;
    let mut random = Pcg32::new(1);
    let mut at = [1.0, -2.0];
    let (mut x, mut y, mut both) = (Summary::default(), Summary::default(), 0.0);
    let mut accepted = 0;
    for _ in 0..STEPS {
        let before = at;
        let step = metropolis_step(density, &mut at, 0.9, &mut random);
        assert_eq!(at, if step.accepted { step.to } else { before });
        assert!(step.accepted || step.ratio < 1.0);
        accepted += u32::from(step.accepted);
        x.add(at[0]);
        y.add(at[1]);
        both += (at[0] - 1.0) * (at[1] + 2.0);
    }
    assert!((x.mean() - 1.0).abs() < 0.03 && (y.mean() + 2.0).abs() < 0.02);
    assert!((x.deviation() - 1.0).abs() < 0.03 && (y.deviation() - 0.5).abs() < 0.02);
    assert!((both / f64::from(STEPS) - 0.3).abs() < 0.02);
    assert!((0.2..0.8).contains(&(f64::from(accepted) / f64::from(STEPS))));
}

#[test]
fn a_walk_never_enters_a_place_without_density() {
    let disk = |p: &[f64; 2]| f64::from(u8::from(p[0].hypot(p[1]) < 1.0));
    let mut random = Pcg32::new(2);
    let mut at = [0.0, 0.0];
    let mut inner = 0;
    for _ in 0..50_000 {
        metropolis_step(disk, &mut at, 0.7, &mut random);
        assert!(disk(&at) > 0.0);
        inner += u32::from(at[0].hypot(at[1]) < 0.5);
    }
    // A disk with half of the radius has a quarter of the area.
    assert!((f64::from(inner) / 50_000.0 - 0.25).abs() < 0.02);
}
