use algorithms::images::curl_noise::{Ball, Flow, PERIOD, Vector, advance, perlin};
use algorithms::more_statistic::random::Pcg32;

const FLOW: Flow = Flow {
    seed: 5,
    layers: 3,
    gain: 0.7,
};
const BALL: Ball = Ball {
    center: [4.0, 3.5, 4.2],
    radius: 1.1,
    near: 0.9,
};
const STEP: f64 = 1e-5;

fn random_places(count: usize) -> Vec<Vector> {
    let mut random = Pcg32::new(11);
    (0..count)
        .map(|_| [0; 3].map(|_| f64::from(PERIOD) * random.unit()))
        .collect()
}

fn moved(place: Vector, k: usize, by: f64) -> Vector {
    let mut place = place;
    place[k] += by;
    place
}

/// How much more flows out of a tiny box than into it.
fn divergence(place: Vector, flow: impl Fn(Vector) -> Vector) -> f64 {
    let side = |k| flow(moved(place, k, STEP))[k] - flow(moved(place, k, -STEP))[k];
    (0..3).map(side).sum::<f64>() / (2.0 * STEP)
}

fn length(v: Vector) -> f64 {
    v.iter().map(|x| x * x).sum::<f64>().sqrt()
}

#[test]
fn slopes_match_small_steps_and_the_noise_repeats() {
    let mut high = 0.0_f64;
    for place in random_places(4000) {
        let (height, slope) = perlin(place, PERIOD, 3);
        high = high.max(height.abs());
        for (k, slope) in slope.iter().enumerate() {
            let [before, after] = [-STEP, STEP].map(|by| perlin(moved(place, k, by), PERIOD, 3).0);
            assert!(((after - before) / (2.0 * STEP) - slope).abs() < 1e-6);
            let (same, _) = perlin(moved(place, k, -2.0 * f64::from(PERIOD)), PERIOD, 3);
            assert!((same - height).abs() < 1e-9);
        }
    }
    assert!((0.7..1.1).contains(&high), "{high}");
}

#[test]
fn directions_have_no_favorite() {
    // The mean slope over many corners is zero in each direction, and its square 2/3.
    let (mut mean, mut square) = ([0.0; 3], [0.0; 3]);
    let corners = 40 * 40 * 40;
    for i in 0..corners {
        let place = [i % 40, i / 40 % 40, i / 1600].map(f64::from);
        let (height, slope) = perlin(place, 64, 9);
        assert!(height.abs() < 1e-12, "the noise is zero at every corner");
        for k in 0..3 {
            mean[k] += slope[k] / f64::from(corners);
            square[k] += slope[k] * slope[k] / f64::from(corners);
        }
    }
    for k in 0..3 {
        assert!(mean[k].abs() < 0.02, "{mean:?}");
        assert!((square[k] - 2.0 / 3.0).abs() < 0.02, "{square:?}");
    }
}

#[test]
fn nothing_piles_up_in_curl_noise() {
    let (mut worst, mut naive) = (0.0_f64, 0.0_f64);
    for place in random_places(3000) {
        let flat = |[x, y, z]: Vector| {
            let [a, b] = FLOW.flat([x, y], z);
            [a, b, 0.0]
        };
        let unrelated = |[x, y, z]: Vector| {
            let [a, b] = FLOW.unrelated([x, y], z);
            [a, b, 0.0]
        };
        let wind = |p| BALL.wind(p, [1.0, 0.3, -0.2]);
        worst = worst.max(divergence(place, flat).abs());
        worst = worst.max(divergence(place, |p| FLOW.space(p, 0.7)).abs());
        naive = naive.max(divergence(place, unrelated).abs());
        // The formulas around the ball hold outside of it.
        if length([0, 1, 2].map(|k| place[k] - BALL.center[k])) > BALL.radius + 0.01 {
            worst = worst.max(divergence(place, |p| FLOW.around(p, 0.7, &BALL)).abs());
            worst = worst.max(divergence(place, wind).abs());
        }
    }
    assert!(worst < 1e-5, "{worst}");
    assert!(naive > 5.0, "{naive}");
}

#[test]
fn nothing_flows_into_the_ball() {
    let mut random = Pcg32::new(2);
    for _ in 0..2000 {
        let v = [0; 3].map(|_| 2.0 * random.unit() - 1.0);
        let away = v.map(|x| x / length(v));
        let at = |distance: f64| [0, 1, 2].map(|k| BALL.center[k] + distance * away[k]);
        let through = |v: Vector| (0..3).map(|k| v[k] * away[k]).sum::<f64>();
        let surface = at(BALL.radius);
        assert!(through(FLOW.around(surface, 1.3, &BALL)).abs() < 1e-9);
        assert!(through(BALL.wind(surface, [1.0, 0.0, 0.5])).abs() < 1e-9);
        // The ball changes nothing far away, and there is no jump where its reach ends.
        let edge = BALL.radius + BALL.near;
        assert_eq!(
            FLOW.around(at(edge + 0.01), 1.3, &BALL),
            FLOW.space(at(edge + 0.01), 1.3)
        );
        let [inner, outer] = [-1e-7, 1e-7].map(|d| FLOW.around(at(edge + d), 1.3, &BALL));
        assert!(length([0, 1, 2].map(|k| inner[k] - outer[k])) < 1e-4);
    }
    let far = BALL.wind([400.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
    assert!((far[0] - 1.0).abs() < 1e-6);
}

#[test]
fn particles_stay_outside_of_the_ball() {
    for start in random_places(300) {
        let mut place = BALL.outside(start);
        // Steps that are ten times longer than those of the page.
        for i in 0..200 {
            let time = 0.02 * f64::from(i);
            place = advance(place, 0.3, |p| {
                let (a, b) = (FLOW.around(p, time, &BALL), BALL.wind(p, [1.5, 0.0, 0.0]));
                [0, 1, 2].map(|k| 2.0 * a[k] + b[k])
            });
            place = BALL.outside(place);
            assert!(place.iter().all(|x| x.is_finite()));
            assert!(length([0, 1, 2].map(|k| place[k] - BALL.center[k])) > BALL.radius - 1e-9);
        }
    }
}

/// The share of small squares without a particle.
fn empty(places: &[[f64; 2]]) -> f64 {
    const SIDE: usize = 16;
    let mut full = [false; SIDE * SIDE];
    for place in places {
        let [i, j] = place.map(|x| (x / f64::from(PERIOD) * SIDE as f64) as usize % SIDE);
        full[j * SIDE + i] = true;
    }
    full.iter().filter(|full| !**full).count() as f64 / full.len() as f64
}

#[test]
fn only_unrelated_noises_leave_empty_places() {
    let start: Vec<[f64; 2]> = random_places(1024)
        .iter()
        .map(|&[x, y, _]| [x, y])
        .collect();
    // By chance alone, 1 in e⁴ squares is empty.
    assert!((empty(&start) - 0.018).abs() < 0.015);
    let flow = Flow { layers: 1, ..FLOW };
    let run = |speed: &dyn Fn([f64; 2], f64) -> [f64; 2]| {
        let mut places = start.clone();
        for i in 0..80 {
            let time = f64::from(i) / 40.0;
            for place in &mut places {
                *place = advance(*place, 0.05, |p| speed(p, time))
                    .map(|x| x.rem_euclid(f64::from(PERIOD)));
            }
        }
        empty(&places)
    };
    let (even, piled) = (
        run(&|p, t| flow.flat(p, t)),
        run(&|p, t| flow.unrelated(p, t)),
    );
    assert!(even < 0.05, "{even}");
    assert!(piled > 0.4, "{piled}");
}

#[test]
fn particles_stay_on_their_circle() {
    let mut place = [1.0, 0.0];
    for _ in 0..600 {
        place = advance(place, 0.02, |[x, y]| [-y, x]);
    }
    assert!((place[0].hypot(place[1]) - 1.0).abs() < 1e-4);
}
