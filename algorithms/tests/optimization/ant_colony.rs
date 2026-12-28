use algorithms::more_statistic::Pcg32;
use algorithms::optimization::annealing::{City, best_tour, tour_length};
use algorithms::optimization::ant_colony::{Bridge, Colony, Habits, Marking, chance_of_first};

fn cities(count: usize, seed: u64) -> Vec<City> {
    let mut random = Pcg32::new(seed);
    (0..count).map(|_| [random.unit(), random.unit()]).collect()
}

fn explore(cities: &[City], habits: Habits, rounds: usize, seed: u64) -> Colony {
    let mut colony = Colony::new(cities, 20, habits, seed);
    for _ in 0..rounds {
        colony.round();
    }
    colony
}

fn everyone() -> Habits {
    Habits {
        fading: 0.5,
        marking: Marking::Everyone,
        ..Habits::default()
    }
}

#[test]
fn both_ways_of_marking_find_the_exact_tour() {
    for seed in 0..4 {
        let cities = cities(10, 20 + seed);
        let best = tour_length(&cities, &best_tour(&cities).unwrap());
        for habits in [Habits::default(), everyone()] {
            let found = explore(&cities, habits, 80, seed).best_length();
            assert!((found - best).abs() < 1e-9, "{habits:?}: {found} {best}");
        }
    }
}

#[test]
fn every_ant_visits_each_city_once() {
    let cities = cities(25, 3);
    let mut colony = Colony::new(&cities, 12, Habits::default(), 1);
    assert_eq!(colony.best_length(), f64::INFINITY);
    let mut before = f64::INFINITY;
    for _ in 0..15 {
        colony.round();
        for (tour, &length) in colony.tours().iter().zip(colony.lengths()) {
            let mut sorted = tour.clone();
            sorted.sort_unstable();
            assert!(sorted.into_iter().eq(0..25));
            assert!((tour_length(&cities, tour) - length).abs() < 1e-12);
            assert!(colony.best_length() <= length);
        }
        assert!(colony.best_length() <= before);
        before = colony.best_length();
        assert_eq!(tour_length(&cities, colony.best()), before);
    }
}

#[test]
fn scent_is_the_same_in_both_directions_and_stays_between_its_limits() {
    let count = 20;
    let cities = cities(count, 5);
    for habits in [Habits::default(), everyone()] {
        let colony = explore(&cities, habits, 60, 2);
        let scent = colony.scent();
        for a in 0..count {
            for b in 0..count {
                let (there, back) = (scent[a * count + b], scent[b * count + a]);
                assert!((there - back).abs() < 1e-12 && there >= 0.0);
            }
        }
        if habits.marking == Marking::Best {
            // The formula of Stützle and Hoos, with a chance of 0.05 for the whole best tour.
            let certain = 0.05_f64.powf(1.0 / count as f64);
            let least = (1.0 - certain) / ((count as f64 / 2.0 - 1.0) * certain);
            let within = least - 1e-12..=1.0;
            assert!(scent.iter().all(|v| within.contains(v)));
            // After many rounds without a better tour, its roads smell most.
            let [first, second] = [colony.best()[0], colony.best()[1]];
            assert!(scent[first * count + second] > 0.5);
        }
    }
}

#[test]
fn scent_and_distance_together_are_better_than_one_alone() {
    let cities = cities(40, 9);
    let average = |scent, nearness| {
        let habits = Habits {
            scent,
            nearness,
            ..Habits::default()
        };
        let lengths = (0..3).map(|seed| explore(&cities, habits, 60, seed).best_length());
        lengths.sum::<f64>() / 3.0
    };
    let both = average(1.0, 4.0);
    assert!(1.1 * both < average(0.0, 4.0));
    assert!(1.5 * both < average(1.0, 0.0));
}

#[test]
fn the_colony_repairs_its_tour_after_a_city_moves() {
    let mut cities = cities(12, 4);
    let mut colony = explore(&cities, Habits::default(), 40, 1);
    cities[5] = [2.0, 2.0];
    colony.move_city(5, cities[5]);
    let old = colony.best_length();
    assert!((old - tour_length(&cities, colony.best())).abs() < 1e-12);
    for _ in 0..80 {
        colony.round();
    }
    let best = tour_length(&cities, &best_tour(&cities).unwrap());
    assert!((colony.best_length() - best).abs() < 1e-9);
}

#[test]
fn small_and_odd_maps_work() {
    for count in 0..4 {
        let colony = explore(&cities(count, 1), Habits::default(), 5, 1);
        assert_eq!(colony.best().len(), count);
        assert_eq!(colony.best_length().is_finite(), count > 0);
    }
    // All cities in the same place, and a rule that takes everything to the extreme.
    let strict = Habits {
        scent: 5.0,
        nearness: 10.0,
        fading: 1.0,
        marking: Marking::Everyone,
    };
    for habits in [Habits::default(), strict] {
        assert_eq!(
            explore(&[[0.5; 2]; 6], habits, 10, 1).best_length(),
            0.0,
            "{habits:?}"
        );
    }
}

#[test]
fn the_rule_of_choice_is_the_published_one() {
    assert_eq!(chance_of_first(0.0, 0.0), 0.5);
    // 40² / (40² + 20²)
    assert!((chance_of_first(20.0, 0.0) - 0.8).abs() < 1e-15);
    assert!((chance_of_first(7.0, 3.0) + chance_of_first(3.0, 7.0) - 1.0).abs() < 1e-15);
}

/// How many of 100 colonies end with more than 80% of the ants on way 0, and how many with less
/// than 20%.
fn colonies(mut run: impl FnMut(u64) -> Bridge) -> (usize, usize) {
    let chances: Vec<f64> = (0..100).map(|seed| run(seed).chance()).collect();
    let count = |test: fn(&&f64) -> bool| chances.iter().filter(test).count();
    (count(|c| **c > 0.8), count(|c| **c < 0.2))
}

fn walk(bridge: &mut Bridge, time: f64) {
    for _ in 0..(time / 0.05) as usize {
        bridge.step(0.05);
    }
}

#[test]
fn ants_find_the_short_way() {
    let (short, _) = colonies(|seed| {
        let mut bridge = Bridge::new([1.0, 2.0], 100, 10.0, seed);
        walk(&mut bridge, 60.0);
        bridge
    });
    assert!(short >= 95, "{short}");
    // Between equal ways, each colony still agrees on one, but any of the two.
    let (first, second) = colonies(|seed| {
        let mut bridge = Bridge::new([1.0, 1.0], 100, 10.0, seed);
        walk(&mut bridge, 200.0);
        bridge
    });
    assert!(first > 25 && second > 25, "{first} {second}");
}

#[test]
fn ants_miss_a_shortcut_that_opens_late() {
    let (short, long) = colonies(|seed| {
        let mut bridge = Bridge::new([1.0, 2.0], 60, 10.0, seed);
        bridge.set_open(0, false);
        assert_eq!(bridge.chance(), 0.0);
        walk(&mut bridge, 30.0);
        assert!(
            bridge
                .ants()
                .iter()
                .all(|ant| ant.way == 1 || ant.walked < 0.0)
        );
        assert_eq!(bridge.scent()[0], 0.0);
        bridge.set_open(0, true);
        walk(&mut bridge, 60.0);
        bridge
    });
    assert_eq!((short, long), (0, 100));
}

#[test]
fn without_lasting_scent_there_is_no_trail() {
    let (short, long) = colonies(|seed| {
        let mut bridge = Bridge::new([1.0, 2.0], 60, 10.0, seed);
        bridge.fading = 2.0;
        walk(&mut bridge, 60.0);
        bridge
    });
    assert_eq!((short, long), (0, 0));
}
