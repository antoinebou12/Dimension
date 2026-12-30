use algorithms::optimization::adam::Adam;
use algorithms::optimization::descent::{Momentum, descend};
use algorithms::optimization::landscape::Landscape;

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

#[test]
fn two_steps_by_hand() {
    let mut adam = Adam::new(1);
    let mut place = [1.0];
    adam.step(&mut place, &[4.0], 0.1);
    // m = 0.4 and v = 0.016. Divided by 0.1 and 0.001, that is 4 and 4².
    let (m, v) = adam.stored(0);
    assert!(close(m, 0.4) && close(v, 0.016) && close(place[0], 0.9));
    adam.step(&mut place, &[2.0], 0.1);
    // m = 0.9 · 0.4 + 0.1 · 2 and v = 0.999 · 0.016 + 0.001 · 4, divided by 0.19 and 0.001999.
    let (m, v) = adam.stored(0);
    assert!(close(m, 0.56) && close(v, 0.019_984));
    let (m, size) = adam.averages(0);
    assert!(close(m, 2.947_368_4) && close(size * size, 9.996_998_5));
    assert!(close(place[0], 0.9 - 0.1 * m / size));
}

#[test]
fn steps_do_not_depend_on_the_size_of_the_slope() {
    let mut place = [0.0, 0.0];
    Adam::new(2).step(&mut place, &[1e-3, -1e3], 0.1);
    assert!((place[0] + 0.1).abs() < 1e-5 && (place[1] - 0.1).abs() < 1e-9);

    let run = |scale: f64| {
        let mut adam = Adam::new(2);
        let mut place = [2.0, -1.0];
        for _ in 0..100 {
            let slope = [scale * place[0], 50.0 * scale * place[1]];
            adam.step(&mut place, &slope, 0.05);
        }
        place
    };
    let (small, large) = (run(1.0), run(1000.0));
    assert!(close(small[0], large[0]) && close(small[1], large[1]));
}

#[test]
fn it_finds_the_bend_of_the_banana() {
    let mut adam = Adam::new(2);
    let mut place = [-1.3, 1.6];
    for _ in 0..4000 {
        let slope = Landscape::Banana.at(place).slope;
        adam.step(&mut place, &slope, 0.02);
    }
    assert!((place[0] - 1.0).abs() < 1e-3 && (place[1] - 1.0).abs() < 1e-3);
}

/// Lengths of the steps on a slope that is 7 everywhere, with the rate 1.
fn lengths(keep_square: f64, correct: bool) -> Vec<f64> {
    let mut adam = Adam::new(1);
    (adam.keep_square, adam.correct) = (keep_square, correct);
    let mut place = [0.0];
    let steps = (0..100).map(|_| {
        let before = place[0];
        adam.step(&mut place, &[7.0], 1.0);
        before - place[0]
    });
    steps.collect()
}

#[test]
fn without_the_correction_the_first_steps_have_the_wrong_length() {
    assert!(lengths(0.999, true).iter().all(|s| close(*s, 1.0)));
    let raw = lengths(0.999, false);
    for (i, step) in raw.iter().enumerate() {
        let t = i as i32 + 1;
        let formula = (1.0 - 0.9_f64.powi(t)) / (1.0 - 0.999_f64.powi(t)).sqrt();
        assert!(close(*step, formula));
    }
    // Too long with the usual settings, most of all at step 12.
    assert!((raw[0] - 3.16).abs() < 0.01 && (raw[11] - 6.57).abs() < 0.01);
    assert!(raw.iter().all(|step| *step <= raw[11]));
    // Too short if both averages forget equally fast.
    assert!((lengths(0.9, false)[0] - 0.316).abs() < 1e-3);
}

/// 60 steps in a valley.
fn walk(mut step: impl FnMut(&mut [f64; 2], &[f64; 2])) -> [f64; 2] {
    let mut place = [-4.0, 1.8];
    for _ in 0..60 {
        let slope = Landscape::Valley { narrow: 20.0 }.at(place).slope;
        step(&mut place, &slope);
    }
    place
}

#[test]
fn without_some_parts_it_is_an_older_method() {
    let family = |keep_slope: f64, measure: bool, rate: f64| {
        let mut adam = Adam::new(2);
        (adam.keep_slope, adam.keep_square) = (keep_slope, 0.9);
        (adam.measure, adam.correct) = (measure, false);
        walk(|place, slope| adam.step(place, slope, rate))
    };
    let plain = walk(|place, slope| descend(place, slope, 0.08));
    assert_eq!(family(0.0, false, 0.08), plain);

    // The average is a tenth of the sum that the ball keeps.
    let mut ball = Momentum::new(2, 0.9);
    let heavy = walk(|place, slope| ball.step(place, slope, 0.02));
    let average = family(0.9, false, 0.2);
    assert!(close(average[0], heavy[0]) && close(average[1], heavy[1]));

    // RMSprop as on the slides: MeanSquare ← 0.9 MeanSquare + 0.1 slope².
    let mut mean = [0.0; 2];
    let slides = walk(|place, slope| {
        for i in 0..2 {
            mean[i] = 0.9 * mean[i] + 0.1 * slope[i] * slope[i];
            place[i] -= 0.05 * slope[i] / mean[i].sqrt();
        }
    });
    let measured = family(0.0, true, 0.05);
    assert!(close(measured[0], slides[0]) && close(measured[1], slides[1]));
}

/// The example of Reddi, Kale and Kumar, section 3. Of three functions on [−1, 1], one is 3x and two
/// are −x. Together they are x, so the lowest point is −1.
#[test]
fn rare_large_slopes_lead_it_to_the_wrong_side() {
    let mut adam = Adam::new(1);
    (adam.keep_slope, adam.keep_square, adam.correct) = (0.0, 0.1, false);
    let (mut wrong, mut right) = ([0.0], [0.0]);
    for t in 0..30_000 {
        let slope = [if t % 3 == 0 { 3.0 } else { -1.0 }];
        let rate = 0.5 / f64::from(t + 1).sqrt();
        adam.step(&mut wrong, &slope, rate);
        descend(&mut right, &slope, rate);
        for place in [&mut wrong, &mut right] {
            place[0] = place[0].clamp(-1.0, 1.0);
        }
    }
    assert!(wrong[0] > 0.98 && right[0] < -0.98);
}
