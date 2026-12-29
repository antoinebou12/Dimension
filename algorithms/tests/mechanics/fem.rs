use algorithms::mechanics::fem::*;
use algorithms::statistic::Pcg32;

/// The bar of the page: 20 cm long, 4 cm high, 2 cm thick.
const SIZE: [f64; 2] = [0.2, 0.04];

fn rubber(young: f64, poisson: f64) -> Material {
    Material {
        young,
        poisson,
        density: 1100.0,
        thickness: 0.02,
    }
}

fn bar(rows: usize, young: f64, poisson: f64) -> Bar {
    Bar::new(SIZE, rows, rubber(young, poisson)).unwrap()
}

fn states(bar: &Bar) -> impl Iterator<Item = TriangleState> {
    (0..bar.solid.triangles().len()).map(|t| bar.solid.state(t))
}

/// The hand of the page: 1 N for 4.5 mm, and 5 N at most.
const GRIP: Grip = Grip {
    stiffness: 1.0 / 0.0045,
    strongest: 5.0,
};
/// The page takes two steps for each picture.
const STEP: f64 = 1.0 / 120.0;

/// The smallest stretch of all triangles. Below 0.577, this material gives way when it is pushed.
fn smallest_stretch(bar: &Bar) -> f64 {
    states(bar)
        .map(|s| {
            if s.area_ratio() > 0.0 {
                s.stretches()[1].0
            } else {
                -1.0
            }
        })
        .fold(f64::MAX, f64::min)
}

/// What is left of all forces on each point that is not held: load and triangles.
fn leftover(solid: &Solid) -> Vec<[f64; 2]> {
    let mut sum = solid.loads.clone();
    for (t, corners) in solid.triangles().enumerate() {
        for (corner, force) in corners.into_iter().zip(solid.corner_forces(t)) {
            sum[corner][0] += force[0];
            sum[corner][1] += force[1];
        }
    }
    sum
}

#[test]
fn a_turned_triangle_feels_nothing_and_a_stretched_one_follows_hooke() {
    let corners = [[0.1, 0.0], [0.9, 0.2], [0.3, 0.7]];
    let moved = |f: [[f64; 2]; 2]| {
        let to = |[x, y]: [f64; 2]| [f[0][0] * x + f[0][1] * y, f[1][0] * x + f[1][1] * y];
        (corners.map(to), f)
    };
    let state = |(places, f): ([[f64; 2]; 3], [[f64; 2]; 2])| {
        let mut solid = Solid::new(&corners, &[[0, 1, 2]], rubber(1e6, 0.3)).unwrap();
        solid.put(&places);
        let state = solid.state(0);
        assert!((0..4).all(|i| (state.gradient[i / 2][i % 2] - f[i / 2][i % 2]).abs() < 1e-12));
        (state, solid.corner_forces(0))
    };

    // Any rotation, also a half turn: no strain, no force.
    for angle in [0.4_f64, 1.6, 3.1] {
        let (sin, cos) = angle.sin_cos();
        let (turned, forces) = state(moved([[cos, -sin], [sin, cos]]));
        assert!(turned.strain.iter().all(|e| e.abs() < 1e-12));
        assert!(forces.iter().flatten().all(|f| f.abs() < 1e-6));
    }

    // 1% longer: E = ½ (1.01² − 1) = 0.01005, and Hooke's law for a thin sheet by hand.
    let (pulled, forces) = state(moved([[1.01, 0.0], [0.0, 1.0]]));
    let along = 1e6 / 0.91 * 0.01005;
    assert!((pulled.strain[0] - 0.01005).abs() < 1e-12);
    assert!((pulled.stress[0] - along).abs() < 1e-6);
    assert!((pulled.stress[1] - 0.3 * along).abs() < 1e-6);
    let mises = along * (1.0 - 0.3 + 0.09_f64).sqrt();
    assert!((pulled.von_mises() - mises).abs() < 1e-6);
    assert!((pulled.stretches()[0].0 - 1.01).abs() < 1e-12);

    // A triangle cannot push or turn itself.
    let (places, _) = moved([[1.01, 0.0], [0.0, 1.0]]);
    let total = |axis: usize| forces.iter().map(|f| f[axis]).sum::<f64>();
    let turn: f64 = places
        .iter()
        .zip(forces)
        .map(|(x, f)| x[0] * f[1] - x[1] * f[0])
        .sum();
    assert!(total(0).abs() < 1e-6 && total(1).abs() < 1e-6 && turn.abs() < 1e-6);
}

#[test]
fn an_even_stretch_is_exact_on_a_crooked_mesh() {
    // The patch test: if the edge is stretched evenly, all points inside must stay in balance
    // where the same stretch puts them, however crooked the triangles are.
    let mut random = Pcg32::new(11);
    let n = 5;
    let mut points = Vec::new();
    for i in 0..=n {
        for j in 0..=n {
            let inside = (1..n).contains(&i) && (1..n).contains(&j);
            let mut away = || {
                if inside {
                    0.4 * random.unit() - 0.2
                } else {
                    0.0
                }
            };
            points.push([i as f64 + away(), j as f64 + away()]);
        }
    }
    let at = |i: usize, j: usize| i * (n + 1) + j;
    let squares = (0..n * n).map(|k| (k / n, k % n));
    let triangles: Vec<_> = squares
        .flat_map(|(i, j)| {
            let [a, b, c, d] = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
            [[a, b, c], [a, c, d]]
        })
        .collect();
    let stretch = |[x, y]: [f64; 2]| [1.04 * x + 0.02 * y, 0.97 * y - 0.02 * x];

    let mut solid = Solid::new(&points, &triangles, rubber(1e6, 0.3)).unwrap();
    // Only the edge moves to its new place at first, and the solver finds the rest.
    let edge = |p: usize| {
        [p / (n + 1), p % (n + 1)]
            .iter()
            .any(|k| *k == 0 || *k == n)
    };
    let start = |(p, x): (usize, &[f64; 2])| if edge(p) { stretch(*x) } else { *x };
    solid.put(&points.iter().enumerate().map(start).collect::<Vec<_>>());
    (0..points.len())
        .filter(|p| edge(*p))
        .for_each(|p| solid.hold(p));
    solid.settle().unwrap();
    for (place, x) in solid.places().iter().zip(&points) {
        let wanted = stretch(*x);
        assert!((place[0] - wanted[0]).hypot(place[1] - wanted[1]) < 1e-9);
    }
}

#[test]
fn smaller_triangles_get_closer_to_beam_theory() {
    let part = |rows: usize, poisson: f64, force: f64| {
        let mut bar = bar(rows, 1e6, poisson);
        bar.pull([0.0, -force]);
        bar.solid.settle().unwrap();
        -bar.tip()[1] / bar.theory(force, SIZE[0])
    };
    // Without sideways strain, nothing disturbs the bar at the wall. Each time the triangles get
    // half as large, a quarter of the error is left, down to well below one percent.
    let missing = [2, 4, 8, 16].map(|rows| 1.0 - part(rows, 0.0, 0.02));
    assert!((missing[3] - 0.0113).abs() < 0.001, "{missing:?}");
    for pair in missing.windows(2) {
        assert!((2.5..4.1).contains(&(pair[0] / pair[1])), "{missing:?}");
    }
    let limit = missing[3] - (missing[2] - missing[3]) / 3.0;
    assert!(limit.abs() < 0.002, "the limit misses by {limit}");

    // The numbers that the page shows at first.
    let shown = [1, 2, 4, 8, 16].map(|rows| (100.0 * part(rows, 0.3, 0.5)).round());
    assert_eq!(shown, [29.0, 62.0, 86.0, 96.0, 98.0]);
}

#[test]
fn a_released_bar_swings_at_the_right_pace_and_comes_to_rest() {
    let mut bar = bar(4, 1e6, 0.3);
    bar.pull([0.0, -0.5]);
    bar.solid.settle().unwrap();
    let start = bar.tip()[1];
    bar.pull([0.0; 2]);
    let time = 1.0 / 2000.0;
    let mut crossings = Vec::new();
    let mut before = start;
    for i in 1..=2400 {
        bar.solid.step(time).unwrap();
        let now = bar.tip()[1];
        if before < 0.0 && now >= 0.0 {
            crossings.push(i as f64 * time);
        }
        assert!(now.abs() <= start.abs());
        before = now;
    }
    // Euler and Bernoulli: ω = 3.516 √(E I / (ρ A L⁴)). Four rows of triangles bend only 86.5% as
    // far as they should, which makes the bar faster. The theory is for a slender bar, and this one
    // is a little slower, because it also shears.
    let inertia = 0.02 * SIZE[1].powi(3) / 12.0;
    let line = 1100.0 * 0.02 * SIZE[1];
    let omega = 3.516 * (1e6 * inertia / (line * SIZE[0].powi(4)) / 0.865).sqrt();
    let expected = std::f64::consts::TAU / omega;
    let measured = (crossings[4] - crossings[0]) / 4.0;
    assert!(
        (measured / expected - 1.0).abs() < 0.04,
        "{measured} instead of {expected} s"
    );

    for _ in 0..240 {
        bar.solid.step(1.0 / 60.0).unwrap();
    }
    assert!(bar.tip()[1].abs() < 1e-6);
}

#[test]
fn no_setting_of_the_page_crushes_a_triangle() {
    // The material gets weaker below 58% of its length, and then a triangle collapses.
    const LARGEST: f64 = 5.0;
    let good = |bar: &Bar| {
        let least = smallest_stretch(bar);
        assert!(least > 0.7, "{} points: {least}", bar.solid.places().len());
    };
    for (rows, frames) in [(2, 200), (4, 150), (8, 25)] {
        // At rest, with the softest rubber.
        for poisson in if rows < 8 {
            vec![0.0, 0.49]
        } else {
            vec![0.49]
        } {
            let mut bar = bar(rows, 1e6, poisson);
            for way in [[0.0, -1.0], [-1.0, 0.0], [0.7, 0.7], [-0.7, 0.7]] {
                bar.pull(way.map(|w| LARGEST * w));
                bar.solid.settle().unwrap();
                let left = leftover(&bar.solid);
                assert!(left[rows + 1..].iter().flatten().all(|f| f.abs() < 1e-3));
                good(&bar);
            }
        }
        // All sliders jump from one end to the other, and the hand lets go suddenly.
        let mut random = Pcg32::new(1);
        let mut bar = bar(rows, 1e6, 0.4);
        let (mut force, mut material) = ([0.0, -LARGEST], [1e6, 0.4]);
        for frame in 1..=frames {
            if frame % 20 == 0 {
                let (sin, cos) = (std::f64::consts::TAU * random.unit()).sin_cos();
                force = [LARGEST * cos, LARGEST * sin];
            }
            if frame % 35 == 0 {
                material[0] = [1e6, 1e7][random.below(2) as usize];
                material[1] = [0.0, 0.49][random.below(2) as usize];
            }
            if frame % 90 == 0 {
                bar.pull([0.0; 2]);
            }
            for _ in 0..2 {
                bar.pull_towards(force, 1.0 / 120.0);
                bar.stiffen_towards(material[0], material[1], 1.0 / 120.0)
                    .unwrap();
                bar.solid.step(1.0 / 120.0).unwrap();
            }
            good(&bar);
        }
    }
}

#[test]
fn a_held_bar_comes_to_rest_and_the_spring_of_the_hand_fits() {
    for (rows, young) in [(2, 1e6), (4, 1e6), (8, 1e6), (4, 3e6), (4, 1e7)] {
        // Below, above, next to the bar, and far away, where the hand pulls as hard as it can.
        for place in [[0.2, -0.07], [0.2, 0.03], [0.24, 0.0], [0.1, 0.12]] {
            let mut bar = bar(rows, young, 0.4);
            let hold = |bar: &mut Bar| {
                bar.hold_towards(place, GRIP, STEP).unwrap();
                // A wrong derivative of the force would cost Newton's method many more rounds.
                assert!(bar.solid.step(STEP).unwrap() <= 5);
                bar.tip()
            };
            for _ in 0..264 {
                hold(&mut bar);
            }
            let rest = bar.tip();
            for _ in 0..60 {
                let now = hold(&mut bar);
                let moved = (now[0] - rest[0]).hypot(now[1] - rest[1]);
                assert!(moved < 1e-5, "{rows} rows, {young} Pa, {place:?}: {moved}");
            }

            let force = bar.force();
            let way = [place[0] - rest[0], place[1] - rest[1]];
            let length = way[0].hypot(way[1]);
            let size = (GRIP.stiffness * length).min(GRIP.strongest);
            for axis in 0..2 {
                assert!((force[axis] - size * way[axis] / length).abs() < 0.005);
            }

            // The same force without a hand bends the bar as far, so letting go of the pointer
            // while the force stays changes nothing.
            bar.pull(force);
            assert_eq!(bar.force(), force);
            bar.solid.settle().unwrap();
            let without = bar.tip();
            assert!((without[0] - rest[0]).hypot(without[1] - rest[1]) < 1e-5);
        }
    }
}

#[test]
fn a_hand_takes_over_softly_and_never_crushes_the_bar() {
    // It starts where it pulls with the force that was there before.
    let mut swung = bar(4, 1e6, 0.4);
    swung.pull([1.0, -2.0]);
    swung.solid.settle().unwrap();
    let tip = swung.tip();
    let place = [0, 1].map(|k| tip[k] + [1.0, -2.0][k] / GRIP.stiffness);
    for _ in 0..30 {
        swung.hold_towards(place, GRIP, STEP).unwrap();
        swung.solid.step(STEP).unwrap();
        assert!((swung.tip()[1] - tip[1]).abs() < 1e-6);
    }
    assert!((swung.force()[1] + 2.0).abs() < 1e-3);

    // The pointer jumps up and down, and then anywhere, as often as it hurts the most.
    for (rows, steps) in [(2, 900), (4, 500), (8, 120)] {
        for every in [9, 18, 60] {
            let mut bar = bar(rows, 1e6, 0.49);
            let mut random = Pcg32::new(every);
            let mut place = [0.2, -0.14];
            for k in 0..steps {
                if k % every == 0 {
                    place = if k < steps / 2 {
                        [0.25 - place[0], -place[1]]
                    } else {
                        [0.28 * random.unit() - 0.03, 0.28 * random.unit() - 0.14]
                    };
                }
                bar.hold_towards(place, GRIP, STEP).unwrap();
                bar.solid.step(STEP).unwrap();
                let least = smallest_stretch(&bar);
                assert!(least > 0.7, "{rows} rows, every {every} steps: {least}");
            }
        }
    }

    let weak = Grip {
        strongest: 0.0,
        ..GRIP
    };
    let refused = swung.hold_towards(place, weak, STEP);
    assert!(matches!(refused, Err(FemError::Impossible(_))));
}

#[test]
fn wrong_shapes_and_loose_ones_are_errors() {
    let square = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    let new = |triangles: &[[usize; 3]], young| Solid::new(&square, triangles, rubber(young, 0.3));
    let whole = [[0, 1, 2], [0, 2, 3]];
    assert_eq!(
        new(&[[0, 1, 9]], 1e6).unwrap_err(),
        FemError::NoSuchPoint(9)
    );
    assert_eq!(
        new(&[[0, 1, 2], [0, 3, 2]], 1e6).unwrap_err(),
        FemError::FlatTriangle(1)
    );
    assert!(matches!(
        new(&whole, f64::NAN),
        Err(FemError::Impossible(_))
    ));
    assert!(matches!(
        new(&whole[..1], 1e6),
        Err(FemError::Impossible(_))
    ));
    assert!(matches!(
        Bar::new(SIZE, 0, rubber(1e6, 0.3)),
        Err(FemError::Impossible(_))
    ));
    // Nothing holds this one, so it has no place to rest.
    let mut loose = new(&whole, 1e6).unwrap();
    loose.loads[0] = [1.0, 0.0];
    assert_eq!(loose.settle(), Err(FemError::NotSolved));
    // But it can fly: 1 N for 1 ms on 22 kg.
    loose.step(1e-3).unwrap();
    let middle = loose.places().iter().map(|x| x[0]).sum::<f64>() / 4.0;
    assert!(middle > 0.5);
}
