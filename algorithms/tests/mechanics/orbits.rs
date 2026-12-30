use std::f64::consts::PI;

use algorithms::mechanics::integrators::DormandPrince;
use algorithms::mechanics::orbits::{
    Body, Orbit, SUN, Transfer, Vec2, energy, figure_eight, track, triangle,
};
use algorithms::statistic::random::Pcg32;

fn apart(a: Vec2, b: Vec2) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Orbits of all kinds, from almost straight falls to fast hyperbolas.
fn some_orbits() -> impl Iterator<Item = Orbit> {
    let mut random = Pcg32::new(4);
    (0..200).map(move |_| {
        let mut number = |low: f64, high: f64| low + (high - low) * random.unit();
        let (angle, speed) = (number(0.0, 2.0 * PI), number(0.3, 2.0) * SUN.sqrt());
        Orbit {
            pull: SUN,
            place: [number(0.7, 1.5), number(-0.5, 0.5)],
            velocity: [speed * angle.cos(), speed * angle.sin()],
        }
    })
}

#[test]
fn the_place_agrees_with_small_steps() {
    let pull = |_: f64, s: &[f64], out: &mut [f64]| {
        let cube = s[0].hypot(s[1]).powi(3);
        out.copy_from_slice(&[s[2], s[3], -SUN * s[0] / cube, -SUN * s[1] / cube]);
    };
    let mut kinds = [0, 0];
    for orbit in some_orbits() {
        // A body that almost hits the sun is hard for the small steps, not for the formula.
        if orbit.ends()[0] < 0.05 {
            continue;
        }
        kinds[usize::from(orbit.energy() > 0.0)] += 1;
        let ([x, y], [u, v]) = (orbit.place, orbit.velocity);
        let mut solver = DormandPrince::new(0.0, &[x, y, u, v], 1e-3, 1e-12);
        while solver.time() < 0.8 {
            solver.step(pull, 0.8).unwrap();
        }
        let end = orbit.after(0.8);
        let state = solver.state();
        assert!(apart(end.place, [state[0], state[1]]) < 1e-7, "{orbit:?}");
        assert!(
            apart(end.velocity, [state[2], state[3]]) < 1e-5,
            "{orbit:?}"
        );
    }
    assert!(kinds[0] > 40 && kinds[1] > 40, "{kinds:?}");
}

#[test]
fn energy_spin_and_direction_stay_and_the_way_back_works() {
    for orbit in some_orbits() {
        for time in [1e-6, 0.1, 3.0, 40.0] {
            let end = orbit.after(time);
            assert!(
                (end.energy() - orbit.energy()).abs() < 1e-6 * SUN,
                "{orbit:?}"
            );
            assert!((end.spin() - orbit.spin()).abs() < 1e-8 * SUN, "{orbit:?}");
            if orbit.ends()[0] > 0.01 {
                assert!(apart(end.stretch(), orbit.stretch()) < 1e-7, "{orbit:?}");
                let back = end.after(-time);
                assert!(
                    apart(back.place, orbit.place) < 1e-6,
                    "{orbit:?} after {time}"
                );
            }
        }
    }
}

#[test]
fn a_body_that_just_escapes_has_a_place_too() {
    // At exactly the speed of escape, the orbit is a parabola. Barker's equation gives its place.
    let orbit = Orbit {
        pull: 1.0,
        place: [1.0, 0.0],
        velocity: [0.0, 2.0_f64.sqrt()],
    };
    assert!((apart(orbit.stretch(), [0.0; 2]) - 1.0).abs() < 1e-14);
    for time in [0.01, 1.0, 50.0] {
        let [x, y] = orbit.after(time).place;
        let half = y / 2.0;
        assert!((x - (1.0 - half * half)).abs() < 1e-9 * (1.0 + half * half));
        assert!((2.0_f64.sqrt() * (half + half.powi(3) / 3.0) - time).abs() < 1e-9 * time);
    }
}

#[test]
fn equal_times_sweep_equal_areas_and_the_round_closes() {
    let comet = Orbit {
        pull: SUN,
        place: [0.4, 0.0],
        velocity: [0.0, 1.35 * SUN.sqrt()],
    };
    let period = comet.period();
    assert!(apart(comet.after(period).place, comet.place) < 1e-9);
    let area = |from: f64| -> f64 {
        let points: Vec<_> = (0..=4000)
            .map(|i| {
                comet
                    .after(from + period / 12.0 * f64::from(i) / 4000.0)
                    .place
            })
            .collect();
        points
            .windows(2)
            .map(|p| 0.5 * (p[0][0] * p[1][1] - p[0][1] * p[1][0]))
            .sum()
    };
    let [closest, farthest] = comet.ends();
    let half = 0.5 * (closest + farthest);
    let whole = PI * half * (closest * farthest).sqrt();
    for i in 0..12 {
        let piece = area(period * f64::from(i) / 12.0);
        assert!((piece / (whole / 12.0) - 1.0).abs() < 1e-4, "piece {i}");
    }
}

#[test]
fn planets_follow_the_third_law() {
    // Distance in astronomical units and years for one round, from NASA's planetary fact sheet.
    for (far, years) in [
        (0.387, 0.241),
        (0.723, 0.615),
        (1.524, 1.881),
        (5.203, 11.86),
    ] {
        let planet = Orbit {
            pull: SUN,
            place: [far, 0.0],
            velocity: [0.0, (SUN / far).sqrt()],
        };
        assert!((planet.period() / years - 1.0).abs() < 2e-3);
    }
}

#[test]
fn a_ship_meets_its_planet_and_flies_along_with_it() {
    for goal in [0.723, 1.524, 5.203] {
        let way = Transfer::new(SUN, 1.0, goal);
        let ship = Orbit {
            pull: SUN,
            place: [1.0, 0.0],
            velocity: [0.0, SUN.sqrt() + way.first],
        };
        let around = (SUN / goal).sqrt();
        let planet = Orbit {
            pull: SUN,
            place: [goal * way.lead.cos(), goal * way.lead.sin()],
            velocity: [-around * way.lead.sin(), around * way.lead.cos()],
        };
        let [end, met] = [ship, planet].map(|o| o.after(way.time));
        assert!(apart(end.place, met.place) < 1e-9, "goal {goal}");
        assert!((apart(end.velocity, met.velocity) - way.second.abs()).abs() < 1e-8);
        // After the waiting time, the same angle between the planets comes back.
        let angle = |radius: f64| way.wait * (SUN / radius.powi(3)).sqrt();
        let turns = (angle(1.0) - angle(goal)) / (2.0 * PI);
        assert!((turns.abs() - 1.0).abs() < 1e-12);
    }
}

#[test]
fn three_bodies_follow_the_eight_and_keep_their_energy() {
    // The time for one round, from Chenciner and Montgomery.
    let period = 6.325_913_98;
    let start = figure_eight();
    let frames = track(&start, period, 3, 1e-12).unwrap();
    for (a, b) in frames[3].iter().zip(&start) {
        assert!(apart(a.place, b.place) < 1e-5);
    }
    // After a third of the time, each body is where another one started.
    let next = |b: &Body| start.iter().any(|s| apart(s.place, b.place) < 1e-5);
    assert!(frames[1].iter().all(next));
    assert!((energy(&frames[3]) - energy(&start)).abs() < 1e-9);
}

#[test]
fn the_triangle_throws_out_its_lightest_body() {
    let start = triangle();
    let frames = track(&start, 70.0, 70, 1e-12).unwrap();
    let end = frames.last().unwrap();
    assert!((energy(end) / energy(&start) - 1.0).abs() < 1e-6);
    // Szebehely and Peters: the bodies 4 and 5 stay a pair, and body 3 leaves.
    assert!(apart(end[1].place, end[2].place) < 2.0);
    assert!(apart(end[0].place, end[2].place) > 5.0);
    let middle = |k: usize| end.iter().map(|b| b.pull * b.place[k]).sum::<f64>();
    assert!(middle(0).abs() < 1e-7 && middle(1).abs() < 1e-7);
}

#[test]
fn both_ends_belong_to_the_same_ellipse() {
    for (eccentricity, half) in [(0.0, 1.0), (0.3, 2.0), (0.967, 17.8)] {
        let [near, far] = Orbit::on_ellipse(SUN, eccentricity, half);
        for end in [near, far] {
            let [closest, farthest] = end.ends();
            assert!((closest - half * (1.0 - eccentricity)).abs() < 1e-9 * half);
            assert!((farthest - half * (1.0 + eccentricity)).abs() < 1e-9 * half);
        }
        assert!((near.spin() - far.spin()).abs() < 1e-9 * near.spin());
        let later = near.after(0.5 * near.period()).place;
        assert!((0..2).all(|k| (later[k] - far.place[k]).abs() < 1e-6 * half));
    }
}
