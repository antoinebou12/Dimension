use algorithms::clustering::kmeans::*;
use algorithms::more_statistic::Pcg32;
use algorithms::more_statistic::distributions::normal;

/// Points around a few places. Some are exactly the same, and many distances are exactly equal,
/// because all coordinates are multiples of 1/4.
fn cloud(random: &mut Pcg32, count: usize, dimensions: usize) -> Vec<f64> {
    let places: Vec<f64> = (0..4 * dimensions).map(|_| 9.0 * random.unit()).collect();
    let mut points = Vec::new();
    for _ in 0..count {
        let place = random.below(4) as usize * dimensions;
        for axis in 0..dimensions {
            points.push((4.0 * normal(random, places[place + axis], 1.0)).round() / 4.0);
        }
    }
    points
}

fn squared(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| (x - y).powi(2)).sum()
}

/// The first center with the smallest distance, by looking at all of them.
fn nearest(point: &[f64], centers: &[f64]) -> usize {
    let far: Vec<f64> = centers
        .chunks_exact(point.len())
        .map(|c| squared(point, c))
        .collect();
    (0..far.len()).fold(0, |best, j| if far[j] < far[best] { j } else { best })
}

fn labels(points: &[f64], dimensions: usize, centers: &[f64]) -> Vec<u32> {
    let each = points.chunks_exact(dimensions);
    each.map(|p| nearest(p, centers) as u32).collect()
}

#[test]
fn the_bounds_never_change_the_answer() {
    let mut random = Pcg32::new(1);
    for case in 0..120 {
        let dimensions = 1 + random.below(5) as usize;
        let count = 20 + random.below(200) as usize;
        let k = 1 + random.below(12) as usize;
        let points = cloud(&mut random, count, dimensions);
        let start = random_points(&points, dimensions, k, &mut random).unwrap();
        let plain = lloyd(&points, dimensions, start.clone(), MAX_ROUNDS).unwrap();
        let mut run = Rounds::new(&points, dimensions, start).unwrap();
        let mut before = f64::INFINITY;
        for round in 1.. {
            run.assign();
            assert_eq!(run.labels(), labels(&points, dimensions, run.centers()));
            // Neither step may ever make the spread larger.
            for step in 0..2 {
                assert!(run.spread() <= before * (1.0 + 1e-12), "case {case}");
                before = run.spread();
                if step == 0 && !run.move_centers() {
                    assert_eq!(plain.rounds, round, "case {case}");
                    break;
                }
            }
            if round == plain.rounds {
                break;
            }
            for (i, point) in points.chunks_exact(dimensions).enumerate() {
                let own = run.labels()[i] as usize;
                let (upper, lower) = run.bounds(i);
                for (j, center) in run.centers().chunks_exact(dimensions).enumerate() {
                    let distance = squared(point, center).sqrt();
                    assert!(if j == own {
                        distance <= upper
                    } else {
                        distance >= lower
                    });
                }
            }
        }
        assert_eq!(plain.labels, run.labels());
        assert_eq!(plain.centers, run.centers());
        assert_eq!(plain.spread, run.spread());
    }
}

#[test]
fn a_good_start_and_the_bounds_save_work() {
    // Fifteen round groups with the variance 1 in each direction.
    let mut random = Pcg32::new(2);
    let mut points = Vec::new();
    for i in 0..1500 {
        points.push(normal(&mut random, f64::from(i % 5) * 10.0, 1.0));
        points.push(normal(&mut random, f64::from(i % 3) * 10.0, 1.0));
    }
    let (mut careful, mut careless) = (Vec::new(), Vec::new());
    for _ in 0..30 {
        let found = kmeans(&points, 2, 15, &mut random).unwrap();
        // The first round knows nothing yet. The others skip more than three of four distances.
        let later = (found.rounds as u64 - 1) * 1500 * 15;
        assert!(found.distances < 1500 * 16 + later / 4);
        careful.push(found.spread);
        let start = random_points(&points, 2, 15, &mut random).unwrap();
        let plain = lloyd(&points, 2, start, MAX_ROUNDS).unwrap();
        assert_eq!(plain.distances, plain.rounds as u64 * 1500 * 15);
        careless.push(plain.spread);
    }
    let average = |list: &[f64]| list.iter().sum::<f64>() / 30.0;
    assert!(average(&careful) < 0.6 * average(&careless));
    let best = careful.into_iter().fold(f64::INFINITY, f64::min);
    assert!((best / 3000.0 - 1.0).abs() < 0.05, "{best}");
}

#[test]
fn tiny_cases_have_known_answers() {
    let mut random = Pcg32::new(3);
    // One group: the average, and n times the variance.
    let one = kmeans(&[1.0, 2.0, 3.0, 6.0], 1, 1, &mut random).unwrap();
    assert_eq!((one.centers, one.spread), (vec![3.0], 14.0));
    // As many groups as points: every point is a center.
    let points = [3.0, 1.0, 4.0, 1.0, 5.0, 9.0, 2.0, 6.0];
    let all = kmeans(&points, 2, 4, &mut random).unwrap();
    assert_eq!(all.spread, 0.0);
    let mut seen = all.labels.clone();
    seen.sort_unstable();
    assert_eq!(seen, [0, 1, 2, 3]);
    // The corners of a flat rectangle, from a start that is already at rest. There is a better
    // answer (left and right, with a spread of 1), but k-means does not find it from here.
    let corners = [0.0, 0.0, 4.0, 0.0, 0.0, 1.0, 4.0, 1.0];
    let stuck = lloyd(&corners, 2, vec![2.0, 0.0, 2.0, 1.0], 9).unwrap();
    assert_eq!((stuck.spread, stuck.rounds), (16.0, 1));
}

#[test]
fn an_empty_group_takes_the_farthest_point() {
    let points = [0.0, 1.0, 2.0, 9.0];
    let far = vec![1.0, 500.0, 600.0];
    let mut run = Rounds::new(&points, 1, far.clone()).unwrap();
    run.assign();
    assert_eq!(run.labels(), [0, 0, 0, 0]);
    assert!(run.move_centers());
    // The average is 3, so 9 is the farthest point. After that it is 0.
    assert_eq!(run.centers(), [3.0, 9.0, 0.0]);
    assert_eq!(run.labels(), [2, 0, 0, 1]);
    let end = lloyd(&points, 1, far, MAX_ROUNDS).unwrap();
    assert_eq!(end.labels, [2, 2, 0, 1]);
    assert_eq!(end.spread, 0.5);
}

#[test]
fn equal_points_are_no_problem() {
    let mut random = Pcg32::new(4);
    let same = [2.5; 14];
    let found = kmeans(&same, 2, 5, &mut random).unwrap();
    assert_eq!(found.spread, 0.0);
    assert!(found.centers.iter().all(|&c| c == 2.5));
    // Two different places for three groups.
    let two = [1.0, 1.0, 1.0, 8.0, 8.0];
    let found = kmeans(&two, 1, 3, &mut random).unwrap();
    assert_eq!(found.spread, 0.0);
    assert_ne!(found.labels[0], found.labels[4]);
}

#[test]
fn plus_plus_follows_the_squared_distances() {
    // If the first center is 0, the others have the weights 1, 4 and 25.
    let points = [0.0, 1.0, 2.0, 5.0];
    let mut random = Pcg32::new(5);
    let mut seen = [0.0_f64; 4];
    let mut runs = 0.0_f64;
    while runs < 6000.0 {
        let centers = plus_plus(&points, 1, 2, &mut random).unwrap();
        if centers[0] == 0.0 {
            seen[points.iter().position(|&p| p == centers[1]).unwrap()] += 1.0;
            runs += 1.0;
        }
    }
    for (count, weight) in seen.iter().zip([0.0, 1.0, 4.0, 25.0]) {
        let (share, expected) = (count / runs, weight / 30.0);
        // Four standard deviations of such a share.
        let error = 4.0 * (expected * (1.0 - expected) / runs).sqrt();
        assert!((share - expected).abs() <= error, "{share} {expected}");
    }
    // Different points, in any number.
    for k in 1..=4 {
        let mut chosen = random_points(&points, 1, k, &mut random).unwrap();
        chosen.sort_by(f64::total_cmp);
        chosen.dedup();
        assert_eq!(chosen.len(), k);
    }
}

#[test]
fn bad_input_is_an_error() {
    let mut random = Pcg32::new(6);
    let mut try_it = |points: &[f64], dimensions, k| kmeans(points, dimensions, k, &mut random);
    assert_eq!(try_it(&[1.0, 2.0], 1, 0), Err(BadInput::NoGroups));
    let too_many = BadInput::TooManyGroups { k: 3, points: 2 };
    assert_eq!(try_it(&[1.0, 2.0], 1, 3), Err(too_many));
    assert_eq!(
        try_it(&[], 1, 1),
        Err(BadInput::TooManyGroups { k: 1, points: 0 })
    );
    for dimensions in [0, 2] {
        let values = 3;
        let incomplete = BadInput::Incomplete { values, dimensions };
        assert_eq!(try_it(&[1.0; 3], dimensions, 1), Err(incomplete));
    }
    for bad in [f64::NAN, f64::NEG_INFINITY, 1e101] {
        let index = 2;
        let expected = Err(BadInput::BadValue { index });
        assert_eq!(try_it(&[1.0, 2.0, bad], 1, 1), expected);
        assert_eq!(lloyd(&[1.0; 4], 1, vec![0.0, 0.0, bad], 9), expected);
    }
    assert!(Rounds::new(&[1.0, 2.0], 1, vec![]).is_err());
    // The largest numbers still work.
    let points = [-LARGEST, LARGEST, 0.0, LARGEST];
    let found = kmeans(&points, 1, 2, &mut Pcg32::new(1)).unwrap();
    assert!(found.spread.is_finite() && found.centers.iter().all(|c| c.is_finite()));
}

#[test]
fn cells_share_the_area_among_the_centers() {
    let mut random = Pcg32::new(7);
    let (low, high) = ([-1.0, -2.0], [3.0, 2.0]);
    for k in 1..9 {
        let centers: Vec<f64> = (0..2 * k).map(|_| 6.0 * random.unit() - 3.0).collect();
        let mut total = 0.0;
        for group in 0..k {
            let cell = cell_2d(&centers, group, low, high);
            let mut middle = [0.0; 2];
            for (i, a) in cell.iter().enumerate() {
                let b = cell[(i + 1) % cell.len()];
                total += 0.5 * (a[0] * b[1] - b[0] * a[1]);
                middle = [0, 1].map(|axis| middle[axis] + a[axis] / cell.len() as f64);
            }
            // The cell is convex, so the average of its corners is inside.
            assert!(cell.is_empty() || nearest(&middle, &centers) == group);
        }
        assert!((total - 16.0).abs() < 1e-9, "{k}: {total}");
    }
}
