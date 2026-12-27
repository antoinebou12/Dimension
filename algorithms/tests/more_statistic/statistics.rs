use algorithms::more_statistic::Pcg32;
use algorithms::more_statistic::distributions::normal;
use algorithms::more_statistic::statistics::*;

fn close(value: f64, wanted: f64, relative: f64) {
    let error = (value - wanted).abs();
    assert!(error <= relative * wanted.abs(), "{value} is not {wanted}");
}

#[test]
fn one_pass_keeps_its_digits() {
    // NIST StRD, data set NumAcc4: the values are huge compared to their spread.
    let values: Vec<f64> = std::iter::once(10_000_000.2)
        .chain((0..1000).map(|i| 10_000_000.1 + 0.2 * f64::from(i % 2)))
        .collect();
    let summary = Summary::of(&values);
    close(summary.mean(), 10_000_000.2, 1e-15);
    close(summary.deviation(), 0.1, 1e-7);
}

#[test]
fn a_line_matches_the_certified_values() {
    // NIST StRD, data set Norris: two ways to measure ozone.
    let y = [
        0.1, 338.8, 118.1, 888.0, 9.2, 228.1, 668.5, 998.5, 449.1, 778.9, 559.2, 0.3, 0.1, 778.1,
        668.8, 339.3, 448.9, 10.8, 557.7, 228.3, 998.0, 888.8, 119.6, 0.3, 0.6, 557.6, 339.3,
        888.0, 998.5, 778.9, 10.2, 117.6, 228.9, 668.4, 449.2, 0.2,
    ];
    let x = [
        0.2, 337.4, 118.2, 884.6, 10.1, 226.5, 666.3, 996.3, 448.6, 777.0, 558.2, 0.4, 0.6, 775.5,
        666.9, 338.0, 447.5, 11.6, 556.0, 228.1, 995.8, 887.6, 120.2, 0.3, 0.3, 556.8, 339.1,
        887.2, 999.0, 779.0, 11.1, 118.3, 229.2, 669.1, 448.9, 0.5,
    ];
    let line = fit_line(&x, &y).unwrap();
    close(line.intercept, -0.262_323_073_774_029, 1e-11);
    close(line.slope, 1.002_116_818_020_45, 1e-13);
    close(line.error_at(0.0), 0.232_818_234_301_152, 1e-11);
    close(line.slope_error(), 0.429_796_848_199_937e-3, 1e-11);
    close(line.deviation, 0.884_796_396_144_373, 1e-11);
    close(line.r_squared, 0.999_993_745_883_712, 1e-14);
    assert!(line.p_value().unwrap() < 1e-80);
}

#[test]
fn two_groups_compare_like_in_the_paper_of_student() {
    // Extra hours of sleep with two medicines (Student, 1908). R gives the same answers.
    let first = Summary::of(&[0.7, -1.6, -0.2, -1.2, -0.1, 3.4, 3.7, 0.8, 0.0, 2.0]);
    let second = Summary::of(&[1.9, 0.8, 1.1, 0.1, -0.1, 4.4, 5.5, 1.6, 4.6, 3.4]);
    let test = t_test(&first, &second).unwrap();
    assert!((test.t - -1.8608).abs() < 5e-5);
    assert!((test.degrees - 17.776).abs() < 5e-4);
    assert!((test.p_value - 0.079_39).abs() < 5e-6);
    assert_eq!(t_test(&second, &first).unwrap().p_value, test.p_value);
    // The same ten people took both, so the differences tell much more.
    let more = [1.2, 2.4, 1.3, 1.3, 0.0, 1.0, 1.8, 0.8, 4.6, 1.4];
    let (low, high) = Summary::of(&more).interval(0.95).unwrap();
    assert!((low - 0.700_114).abs() < 1e-6 && (high - 2.459_886).abs() < 1e-6);
}

#[test]
fn intervals_catch_the_truth_as_often_as_they_promise() {
    let mut random = Pcg32::new(3);
    for (count, level) in [(3, 0.95), (10, 0.8), (40, 0.99)] {
        let mut caught = 0;
        for _ in 0..4000 {
            let mut sample = Summary::default();
            for _ in 0..count {
                sample.add(normal(&mut random, 7.0, 2.0));
            }
            let (low, high) = sample.interval(level).unwrap();
            caught += i32::from((low..=high).contains(&7.0));
        }
        // Five standard deviations of such a count.
        let slack = 5.0 * (4000.0 * level * (1.0 - level)).sqrt();
        assert!((f64::from(caught) - 4000.0 * level).abs() < slack);
    }
}

#[test]
fn small_samples_give_an_error_and_not_a_guess() {
    let too_few = |needed, found| StatisticsError::TooFew { needed, found };
    let one = Summary::of(&[4.0]);
    assert_eq!(one.interval(0.95), Err(too_few(2, 1)));
    assert_eq!(fit_line(&[1.0], &[1.0]), Err(too_few(2, 1)));
    let same = Summary::of(&[4.0, 4.0]);
    assert_eq!(same.interval(1.0), Err(StatisticsError::Level(1.0)));
    assert_eq!(same.interval(0.5), Ok((4.0, 4.0)));
    assert_eq!(t_test(&same, &same), Err(StatisticsError::NoSpread));
    let steep = fit_line(&[2.0, 2.0], &[1.0, 5.0]);
    assert_eq!(steep, Err(StatisticsError::NoSpread));
    // Two points always lie on a line, so nothing tells how much they vary.
    let line = fit_line(&[0.0, 1.0], &[1.0, 3.0]).unwrap();
    assert_eq!((line.at(2.0), line.r_squared), (5.0, 1.0));
    assert_eq!(line.reach(0.95), Err(too_few(3, 2)));
}
