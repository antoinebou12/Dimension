use algorithms::more_statistic::Pcg32;
use algorithms::optimization::tabu::{Building, MOST_FOR_BEST, Search, best_plan};

/// Rooms on a grid and random flows.
fn building(rows: usize, columns: usize, seed: u64) -> Building {
    let count = rows * columns;
    let mut random = Pcg32::new(seed);
    let mut flow = vec![0.0; count * count];
    for a in 0..count {
        for b in 0..a {
            let amount = f64::from(random.below(10));
            flow[a * count + b] = amount;
            flow[b * count + a] = amount;
        }
    }
    Building::new(&flow, &grid(rows, columns)).unwrap()
}

/// Steps between two rooms of a grid.
fn grid(rows: usize, columns: usize) -> Vec<f64> {
    let count = rows * columns;
    let place = |room: usize| (room / columns, room % columns);
    let steps = |a: usize, b: usize| {
        let ((r, c), (s, d)) = (place(a), place(b));
        (r.abs_diff(s) + c.abs_diff(d)) as f64
    };
    (0..count * count)
        .map(|i| steps(i / count, i % count))
        .collect()
}

/// The twelve departments of Nugent, Vollmann and Ruml, 1968, as in the collection QAPLIB.
fn nugent() -> Building {
    let flow = [
        [0, 5, 2, 4, 1, 0, 0, 6, 2, 1, 1, 1],
        [5, 0, 3, 0, 2, 2, 2, 0, 4, 5, 0, 0],
        [2, 3, 0, 0, 0, 0, 0, 5, 5, 2, 2, 2],
        [4, 0, 0, 0, 5, 2, 2, 10, 0, 0, 5, 5],
        [1, 2, 0, 5, 0, 10, 0, 0, 0, 5, 1, 1],
        [0, 2, 0, 2, 10, 0, 5, 1, 1, 5, 4, 0],
        [0, 2, 0, 2, 0, 5, 0, 10, 5, 2, 3, 3],
        [6, 0, 5, 10, 0, 1, 10, 0, 0, 0, 5, 0],
        [2, 4, 5, 0, 0, 1, 5, 0, 0, 0, 10, 10],
        [1, 5, 2, 0, 5, 5, 2, 0, 0, 0, 5, 0],
        [1, 0, 2, 5, 1, 4, 3, 5, 10, 5, 0, 2],
        [1, 0, 2, 5, 1, 0, 3, 0, 10, 0, 2, 0],
    ];
    let flow: Vec<f64> = flow.iter().flatten().map(|&v| f64::from(v)).collect();
    Building::new(&flow, &grid(3, 4)).unwrap()
}

#[test]
fn it_finds_the_published_best_plan() {
    let building = nugent();
    // Department in each room, counted from 1.
    let published = [12, 7, 9, 3, 4, 8, 11, 1, 5, 6, 10, 2];
    let mut rooms = [0; 12];
    for (room, department) in published.into_iter().enumerate() {
        rooms[department - 1] = room;
    }
    assert_eq!(building.cost(&rooms), 578.0);
    for seed in 0..6 {
        let mut search = Search::new(building.clone(), seed);
        for _ in 0..2000 {
            search.step(9);
        }
        assert_eq!(search.best_cost(), 578.0);
        assert_eq!(building.cost(search.best()), 578.0);
    }
}

#[test]
fn the_exact_plan_is_the_best_of_all() {
    fn try_all(building: &Building, rooms: &mut Vec<usize>, from: usize) -> f64 {
        if from == rooms.len() {
            return building.cost(rooms);
        }
        let mut best = f64::INFINITY;
        for i in from..rooms.len() {
            rooms.swap(from, i);
            best = best.min(try_all(building, rooms, from + 1));
            rooms.swap(from, i);
        }
        best
    }
    for (rows, columns) in [(1, 1), (1, 2), (1, 3), (2, 2), (1, 5), (2, 3)] {
        let building = building(rows, columns, 7);
        let mut rooms: Vec<usize> = (0..building.count()).collect();
        let plan = best_plan(&building).unwrap();
        assert_eq!(building.cost(&plan), try_all(&building, &mut rooms, 0));
    }
    assert!(MOST_FOR_BEST < 10 && best_plan(&building(2, 5, 1)).is_none());
}

#[test]
fn it_finds_the_exact_plan() {
    for seed in 0..3 {
        let building = building(2, 4, seed);
        let best = building.cost(&best_plan(&building).unwrap());
        let mut search = Search::new(building, seed);
        for _ in 0..300 {
            search.step(8);
        }
        assert_eq!(search.best_cost(), best);
    }
}

#[test]
fn the_change_is_the_difference_of_the_costs() {
    let building = building(3, 4, 2);
    let search = Search::new(building.clone(), 5);
    assert_eq!(search.swaps().count(), 12 * 11 / 2);
    for swap in search.swaps() {
        let mut rooms = search.rooms().to_vec();
        let [a, b] = swap.machines;
        rooms.swap(a, b);
        let change = building.cost(&rooms) - search.cost();
        assert!((change - swap.change).abs() < 1e-9);
    }
}

#[test]
fn a_memory_helps_where_going_down_gets_stuck() {
    let mut sums = [0.0; 3];
    for seed in 0..8 {
        let building = building(4, 4, seed);
        let mut down = Search::new(building.clone(), seed);
        let mut before = down.cost();
        while down.step_down().is_some() {
            assert!(down.cost() < before);
            before = down.cost();
        }
        assert!(down.swaps().all(|swap| swap.change > -1e-6));
        // Without a memory, it leaves the dead end and returns at once.
        let mut forgetful = Search::new(building.clone(), seed);
        let mut tabu = Search::new(building, seed);
        for _ in 0..300 {
            forgetful.step(0);
            tabu.step(12);
        }
        for (sum, search) in sums.iter_mut().zip([&down, &forgetful, &tabu]) {
            *sum += search.best_cost();
        }
    }
    let [down, forgetful, tabu] = sums;
    assert!(tabu < 0.99 * down && tabu < 0.99 * forgetful, "{sums:?}");
}

#[test]
fn a_machine_does_not_return_to_its_room_too_early() {
    let mut search = Search::new(building(3, 4, 4), 1);
    let mut left: Vec<(usize, usize, usize)> = Vec::new();
    for step in 0..200 {
        let (rooms, best) = (search.rooms().to_vec(), search.best_cost());
        let Some(swap) = search.step(8) else { continue };
        let [a, b] = swap.machines;
        let too_early = |machine: usize, room: usize| {
            left.iter()
                .any(|&(m, r, when)| (m, r) == (machine, room) && step - when <= 8)
        };
        // Both would return, so the swap must have set a new record.
        if too_early(a, rooms[b]) && too_early(b, rooms[a]) {
            assert!(swap.tabu && search.cost() < best);
        }
        for machine in [a, b] {
            assert!(search.is_tabu(machine, rooms[machine]));
            left.push((machine, rooms[machine], step));
        }
    }
}

#[test]
fn wrong_tables_are_refused_and_small_ones_work() {
    let good = [0.0, 1.0, 1.0, 0.0];
    assert!(Building::new(&good, &good).is_some());
    for bad in [
        vec![0.0, 1.0, 2.0, 0.0],
        vec![1.0, 1.0, 1.0, 0.0],
        vec![0.0, -1.0, -1.0, 0.0],
        vec![0.0, f64::NAN, f64::NAN, 0.0],
        vec![0.0; 9],
        vec![0.0; 3],
    ] {
        assert!(Building::new(&good, &bad).is_none(), "{bad:?}");
    }
    for count in 0..3 {
        let mut search = Search::new(building(1, count, 1), 1);
        for _ in 0..5 {
            search.step(3);
        }
        assert_eq!(search.best().len(), count);
    }
}
