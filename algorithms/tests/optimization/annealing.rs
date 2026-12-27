use algorithms::more_statistic::Pcg32;
use algorithms::optimization::annealing::{
    City, MOST_FOR_BEST, Tour, best_tour, chance_to_accept, cooled, tour_length,
};

fn cities(count: usize, seed: u64) -> Vec<City> {
    let mut random = Pcg32::new(seed);
    (0..count).map(|_| [random.unit(), random.unit()]).collect()
}

/// Length of the shortest tour, by trying every order.
fn try_all(cities: &[City]) -> f64 {
    fn extend(cities: &[City], order: &mut Vec<usize>, best: &mut f64) {
        if order.len() == cities.len() {
            *best = best.min(tour_length(cities, order));
        }
        for next in 1..cities.len() {
            if !order.contains(&next) {
                order.push(next);
                extend(cities, order, best);
                order.pop();
            }
        }
    }
    let mut best = f64::INFINITY;
    extend(cities, &mut vec![0], &mut best);
    best
}

fn anneal(cities: &[City], seed: u64, steps: u32, tries: u32) -> Tour {
    let mut tour = Tour::new(cities, seed);
    for step in 0..steps {
        let part = f64::from(step) / f64::from(steps - 1);
        tour.search(cooled(0.5, 0.002, part), tries);
    }
    tour
}

fn visits_each_once(order: &[usize]) -> bool {
    let mut sorted = order.to_vec();
    sorted.sort_unstable();
    sorted.into_iter().eq(0..order.len())
}

#[test]
fn the_exact_tour_is_the_shortest_of_all() {
    for count in 0..8 {
        let cities = cities(count, count as u64 + 1);
        let order = best_tour(&cities).unwrap();
        assert!(visits_each_once(&order) && order.len() == count);
        if count > 0 {
            assert!((tour_length(&cities, &order) - try_all(&cities)).abs() < 1e-12);
        }
    }
    assert_eq!(best_tour(&cities(MOST_FOR_BEST + 1, 1)), None);
}

#[test]
fn slow_cooling_finds_the_exact_tour() {
    for seed in 0..6 {
        let cities = cities(10, 20 + seed);
        let best = tour_length(&cities, &best_tour(&cities).unwrap());
        let found = anneal(&cities, seed, 100, 200);
        assert!(visits_each_once(found.order()));
        assert!(
            (found.length() - best).abs() < 1e-9,
            "{} {best}",
            found.length()
        );
    }
}

#[test]
fn heat_helps_where_going_down_gets_stuck() {
    let cities = cities(60, 7);
    let average = |hot: bool| {
        let lengths = (0..6).map(|seed| {
            if hot {
                return anneal(&cities, seed, 100, 600).length();
            }
            let mut tour = Tour::new(&cities, seed);
            let mut before = tour.length();
            // As many tries as with heat. The length never grows.
            for _ in 0..100 {
                tour.search(0.0, 600);
                assert!(tour.length() <= before + 1e-12);
                before = tour.length();
            }
            tour.length()
        });
        lengths.sum::<f64>() / 6.0
    };
    assert!(average(true) < 0.98 * average(false));
}

#[test]
fn the_length_is_kept_up_to_date() {
    let cities = cities(40, 3);
    let mut tour = Tour::new(&cities, 1);
    for temperature in [f64::INFINITY, 10.0, 0.1, 0.0] {
        let taken = tour.search(temperature, 5000);
        assert!(taken <= 5000);
        assert!((tour.length() - tour_length(&cities, tour.order())).abs() < 1e-9);
        assert!(visits_each_once(tour.order()));
    }
    tour.move_city(5, [3.0, 3.0]);
    assert!(tour.length() > 6.0);
}

#[test]
fn the_rule_takes_every_better_tour_and_some_worse_ones() {
    assert_eq!(chance_to_accept(-1.0, 0.5), 1.0);
    assert_eq!(chance_to_accept(0.0, 0.0), 1.0);
    assert_eq!(chance_to_accept(1.0, 0.0), 0.0);
    assert!((chance_to_accept(1.0, 1.0) - (-1.0_f64).exp()).abs() < 1e-15);
    // The same factor in the same time.
    assert_eq!(cooled(8.0, 0.5, 0.0), 8.0);
    assert!((cooled(8.0, 0.5, 0.5) - 2.0).abs() < 1e-12);
    assert!((cooled(8.0, 0.5, 2.0) - 0.5).abs() < 1e-12);
}

#[test]
fn small_and_odd_maps_work() {
    for count in 0..4 {
        let mut tour = Tour::new(&cities(count, 1), 1);
        assert_eq!(tour.search(1.0, 100), 0);
        assert!(tour.length().is_finite());
    }
    // All cities in the same place.
    let mut tour = Tour::new(&[[0.5, 0.5]; 6], 1);
    tour.search(0.1, 100);
    assert_eq!(tour.length(), 0.0);
}
