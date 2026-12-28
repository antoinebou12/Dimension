//! The searches that only know heights: guessing, climbing, a swarm and differential evolution.

use std::cell::Cell;

use algorithms::more_statistic::{Pcg32, distributions::uniform};
use algorithms::optimization::differential_evolution::{Evolution, Rules};
use algorithms::optimization::guessing::{Climber, Guesser};
use algorithms::optimization::swarm::{Pulls, Swarm};
use algorithms::optimization::terrain::Terrain;

/// Height of the best place after a number of looks, for each method in the order above.
fn compete(terrain: Terrain, size: usize, looks: usize, seed: u64) -> [f64; 4] {
    let half = terrain.half();
    let count = Cell::new(0);
    let height = |place: &[f64]| {
        count.set(count.get() + 1);
        assert!(place.iter().all(|x| x.abs() <= half), "{place:?}");
        terrain.at(place)
    };
    let mut guesser = Guesser::new(size, half, seed);
    while count.get() < looks {
        guesser.step(height);
    }
    count.set(0);
    let mut climber = Climber::new(size, half, seed, height);
    while count.get() < looks {
        climber.step(height);
    }
    count.set(0);
    let mut swarm = Swarm::new(size, half, 30, seed, height);
    assert_eq!(count.get(), 30);
    while count.get() < looks {
        swarm.step(&Pulls::default(), height);
    }
    count.set(0);
    let mut group = Evolution::new(size, half, 30, seed, height);
    assert_eq!(count.get(), 30);
    while count.get() < looks {
        group.step(&Rules::default(), height);
    }
    assert_eq!(count.get(), looks);
    let ends = [guesser.best(), climber.best(), swarm.best(), group.best()];
    ends.map(|(place, value)| {
        assert_eq!(terrain.at(place), value);
        value
    })
}

/// How many of 30 runs reach the goal, for each method.
fn successes(terrain: Terrain, size: usize, looks: usize) -> [usize; 4] {
    let mut hits = [0; 4];
    for seed in 0..30 {
        for (hit, value) in hits.iter_mut().zip(compete(terrain, size, looks, seed)) {
            *hit += usize::from(value < terrain.goal());
        }
    }
    hits
}

#[test]
fn the_lowest_place_of_each_terrain_is_known() {
    let mut random = Pcg32::new(1);
    for terrain in Terrain::ALL {
        for size in 1..6 {
            let lowest: Vec<f64> = (0..size).map(|axis| terrain.lowest(axis)).collect();
            assert!(lowest.iter().all(|x| x.abs() < terrain.half()));
            assert!(terrain.at(&lowest).abs() < 1e-9, "{terrain:?}");
            // Far from the middle, and nothing else is lower.
            assert!(lowest[0].abs() > 0.3 * terrain.half());
            for _ in 0..500 {
                let reach = terrain.half() * 10_f64.powf(-6.0 * random.unit());
                let near: Vec<f64> = lowest
                    .iter()
                    .map(|x| x + uniform(&mut random, -reach, reach))
                    .collect();
                if near.iter().all(|x| x.abs() <= terrain.half()) {
                    assert!(terrain.at(&near) > -1e-9, "{terrain:?} {near:?}");
                }
            }
        }
    }
}

#[test]
fn no_other_dip_reaches_the_goal() {
    let egg = Terrain::EggBox;
    let place = [egg.lowest(0) + 1.0, egg.lowest(1)];
    assert!(egg.at(&place) > 0.99 && egg.goal() < 0.99);
    // The second best place of the function of Schwefel.
    let decoy = Terrain::Decoy;
    let value = decoy.at(&[-302.525, decoy.lowest(1)]);
    assert!((value - 118.44).abs() < 0.01 && decoy.goal() < value);
}

#[test]
fn a_climber_is_quick_in_a_bowl_and_lost_in_an_egg_box() {
    let [guesser, climber, ..] = successes(Terrain::Bowl, 5, 600);
    assert_eq!((guesser, climber), (0, 30));
    let [_, climber, swarm, _] = successes(Terrain::EggBox, 2, 1500);
    assert!(climber < 6 && swarm > 20, "{climber} {swarm}");
}

#[test]
fn differential_evolution_is_not_fooled_by_the_decoy() {
    let [_, climber, swarm, group] = successes(Terrain::Decoy, 5, 5000);
    assert!(
        group > 22 && climber < 5 && swarm < 10,
        "{climber} {swarm} {group}"
    );
}

#[test]
fn nobody_beats_guessing_on_the_needle() {
    let hits = successes(Terrain::Needle, 2, 1000);
    // The hole up to the goal covers this part of the box.
    let part = std::f64::consts::PI * 0.5 * 0.25_f64.powi(2) / 100.0;
    let expected = 30.0 * (1.0 - (1.0 - part).powi(1000));
    assert!(
        (hits[0] as f64 - expected).abs() < 8.0,
        "{hits:?} {expected}"
    );
    assert!(hits.iter().all(|&hit| hit < 28), "{hits:?}");
}

#[test]
fn a_trial_is_made_of_the_members_that_it_names() {
    let terrain = Terrain::Canyon;
    let height = |place: &[f64]| terrain.at(place);
    let (size, half) = (3, terrain.half());
    let rules = Rules {
        reach: 0.6,
        mixing: 0.4,
    };
    let mut group = Evolution::new(size, half, 12, 3, height);
    for step in 0..400 {
        let before = group.places().to_vec();
        let old = group.values().to_vec();
        let trial = group.step(&rules, height).clone();
        let of = |member: usize, axis: usize| before[member * size + axis];
        let [ahead, behind] = trial.pair;
        let mut names = [trial.target, trial.base, ahead, behind];
        assert_eq!(trial.target, step % 12);
        names.sort_unstable();
        assert!(names.is_sorted_by(|a, b| a < b), "{names:?}");
        let mut taken = 0;
        for axis in 0..size {
            let start = of(trial.base, axis);
            let moved = start + 0.6 * (of(ahead, axis) - of(behind, axis));
            if moved.abs() <= half {
                assert_eq!(trial.mutant[axis], moved);
            } else {
                // Halfway to the wall.
                let wall = half.copysign(moved);
                assert!((trial.mutant[axis] - 0.5 * (start + wall)).abs() < 1e-12);
            }
            let from_step = trial.place[axis] == trial.mutant[axis];
            assert!(from_step || trial.place[axis] == of(trial.target, axis));
            taken += usize::from(from_step);
        }
        assert!(taken > 0);
        assert_eq!(trial.won, trial.value <= old[trial.target]);
        let now = &group.places()[trial.target * size..][..size];
        assert_eq!(now == trial.place, trial.won);
    }
}

#[test]
fn the_group_stretches_along_the_canyon() {
    let terrain = Terrain::Canyon;
    let height = |place: &[f64]| terrain.at(place);
    let mut group = Evolution::new(2, terrain.half(), 40, 1, height);
    for _ in 0..600 {
        group.step(&Rules::default(), height);
    }
    // How far the members spread along the diagonal and across it.
    let spread = |sign: f64| {
        let sums = group.places().as_chunks::<2>().0.iter();
        let sums: Vec<f64> = sums.map(|[x, y]| x + sign * y).collect();
        let mean = sums.iter().sum::<f64>() / 40.0;
        sums.iter().map(|s| (s - mean).powi(2)).sum::<f64>().sqrt()
    };
    assert!(spread(1.0) > 3.0 * spread(-1.0));
}

#[test]
fn a_swarm_with_much_speed_never_settles() {
    let terrain = Terrain::Bowl;
    let height = |place: &[f64]| terrain.at(place);
    let speed = |keep| {
        let mut swarm = Swarm::new(2, terrain.half(), 20, 1, height);
        for _ in 0..4000 {
            swarm.step(
                &Pulls {
                    keep,
                    ..Pulls::default()
                },
                height,
            );
        }
        swarm.speeds().iter().map(|v| v.abs()).sum::<f64>() / 40.0
    };
    assert!(speed(0.73) < 1e-3 && speed(1.0) > 1.0);
}

#[test]
fn the_climber_adapts_its_steps() {
    let terrain = Terrain::Bowl;
    let height = |place: &[f64]| terrain.at(place);
    let mut climber = Climber::new(2, terrain.half(), 1, height);
    let mut helped = 0;
    for _ in 0..200 {
        helped += usize::from(climber.step(height));
    }
    // Close to the lowest point, only short steps help, and about one in five does.
    assert!(climber.reach() < 0.01);
    assert!((20..80).contains(&helped), "{helped}");
}

#[test]
fn tiny_groups_work() {
    let flat = |_: &[f64]| 1.0;
    let mut group = Evolution::new(1, 1.0, 0, 1, flat);
    let mut swarm = Swarm::new(1, 1.0, 0, 1, flat);
    for _ in 0..50 {
        group.step(&Rules::default(), flat);
        swarm.step(&Pulls::default(), flat);
    }
    assert_eq!((group.values().len(), swarm.places().len()), (4, 1));
    assert!(group.places().iter().all(|x| x.abs() <= 1.0));
}
