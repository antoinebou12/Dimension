use algorithms::robots::parallel::{Platform, Search};
use algorithms::robots::pose::{Pose, product, turn_around, turn_from};
use algorithms::statistic::Pcg32;

fn platform() -> Platform {
    Platform::new(1.0, 0.6, 0.2)
}

fn distance(a: &Pose, b: &Pose) -> f64 {
    let shift = a.place.iter().zip(b.place).map(|(x, y)| (x - y).powi(2));
    let turn = turn_from(&a.turn, &b.turn).map(|x| x * x);
    (shift.sum::<f64>() + turn.iter().sum::<f64>()).sqrt()
}

#[test]
fn newton_finds_the_pose_from_the_lengths_of_the_legs() {
    let home = Pose::new([0.0, 0.0, 1.1], [0.0; 3]);
    let mut random = Pcg32::new(8);
    for _ in 0..100 {
        let mut any = |size: f64| size * (2.0 * random.unit() - 1.0);
        let place = [any(0.25), any(0.25), 1.1 + any(0.2)];
        let pose = Pose::new(place, [any(0.3), any(0.3), any(0.3)]);
        let rounds = platform().walk(&home, &platform().lengths(&pose), 1e-12);
        let last = rounds.last().unwrap();
        assert!(distance(&last.pose, &pose) < 1e-9, "{rounds:?}");
        // The number of correct digits doubles in every round.
        assert!(rounds.len() <= 7, "{}", rounds.len());
    }
}

#[test]
fn the_jacobian_is_the_slope_of_the_lengths() {
    let platform = platform();
    let pose = Pose::new([0.1, -0.2, 1.0], [0.2, -0.1, 0.3]);
    let rows = platform.jacobian(&pose);
    let small = 1e-6;
    for k in 0..6 {
        let moved = |by: f64| {
            let mut next = pose;
            if k < 3 {
                next.place[k] += by;
            } else {
                let axis = std::array::from_fn(|i| if i == k - 3 { 1.0 } else { 0.0 });
                next.turn = product(&turn_around(axis, by), &pose.turn);
            }
            platform.lengths(&next)
        };
        let (before, after) = (moved(-small), moved(small));
        for leg in 0..6 {
            let slope = (after[leg] - before[leg]) / (2.0 * small);
            assert!((slope - rows[leg][k]).abs() < 1e-8);
        }
    }
}

#[test]
fn six_lengths_fit_several_poses() {
    let platform = platform();
    let pose = Pose::new([0.1, -0.05, 1.0], [0.15, -0.1, 0.2]);
    let wanted = platform.lengths(&pose);
    // Everything is flat on the ground and on the plate, so the mirror image below fits as well.
    let mut mirrored = pose;
    mirrored.place[2] = -pose.place[2];
    for (row, line) in mirrored.turn.iter_mut().enumerate() {
        for (column, value) in line.iter_mut().enumerate() {
            if (row == 2) != (column == 2) {
                *value = -*value;
            }
        }
    }
    assert!(platform.error(&mirrored, &wanted) < 1e-12);

    let mut search = Search::new(platform.clone(), wanted, 4);
    for _ in 0..600 {
        search.try_one();
    }
    for known in [&pose, &mirrored] {
        assert!(
            search
                .found
                .iter()
                .any(|found| distance(found, known) < 1e-6)
        );
    }
    for found in &search.found {
        assert!(platform.error(found, &wanted) < 1e-10);
    }
    assert!(
        (4..=40).contains(&search.found.len()),
        "{}",
        search.found.len()
    );
}
