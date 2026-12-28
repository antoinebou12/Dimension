use algorithms::more_statistic::random::Pcg32;
use algorithms::structures::astar::{Guess, Map, Rule};

const DIJKSTRA: Rule = Rule {
    walked: 1.0,
    guessed: 0.0,
    guess: Guess::Streets,
    diagonals: false,
};
const A_STAR: Rule = Rule {
    guessed: 1.0,
    ..DIJKSTRA
};

/// A map with random walls and slow ground. The first and the last cell are free.
fn random_map(random: &mut Pcg32, width: usize, height: usize) -> Map {
    let mut costs: Vec<f64> = (0..width * height)
        .map(|_| match random.below(10) {
            0..3 => f64::INFINITY,
            3 => 5.0,
            4 => 2.5,
            _ => 1.0,
        })
        .collect();
    costs[0] = 1.0;
    costs[width * height - 1] = 1.0;
    Map::new(width, costs)
}

/// Cost of the shortest way to each cell, by trying all steps again and again.
fn slow(map: &Map, diagonals: bool) -> Vec<f64> {
    let (w, h) = (map.width() as i32, (map.costs().len() / map.width()) as i32);
    let mut best = vec![f64::INFINITY; map.costs().len()];
    best[0] = 0.0;
    let wall = |x: i32, y: i32| {
        x < 0 || y < 0 || x >= w || y >= h || map.costs()[(y * w + x) as usize].is_infinite()
    };
    for _ in 0..best.len() {
        for cell in 0..w * h {
            for (dx, dy) in (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (dx, dy))) {
                let (x, y) = (cell % w + dx, cell / w + dy);
                let diagonal = dx != 0 && dy != 0;
                let blocked = diagonal && (!diagonals || wall(x - dx, y) || wall(x, y - dy));
                if wall(x, y) || blocked {
                    continue;
                }
                let to = (y * w + x) as usize;
                let length = if diagonal { 2f64.sqrt() } else { 1.0 };
                best[to] = best[to].min(best[cell as usize] + length * map.costs()[to]);
            }
        }
    }
    best
}

#[test]
fn every_safe_guess_finds_a_shortest_way() {
    let mut random = Pcg32::new(1);
    let mut found = 0;
    for _ in 0..40 {
        let map = random_map(&mut random, 9, 7);
        for (guess, diagonals) in [
            (Guess::Streets, false),
            (Guess::Straight, false),
            (Guess::Diagonals, false),
            (Guess::Diagonals, true),
            (Guess::Straight, true),
        ] {
            let best = slow(&map, diagonals)[62];
            let search = map.search(
                0,
                62,
                &Rule {
                    guess,
                    diagonals,
                    ..A_STAR
                },
            );
            assert!(
                search.cost == best || (search.cost - best).abs() < 1e-9,
                "{map:?}"
            );
            found += usize::from(best.is_finite());
            // The cost belongs to the path, and each step goes to a neighbor.
            if best.is_finite() {
                assert_eq!((search.path[0], *search.path.last().unwrap()), (0, 62));
                let walk = search.path.windows(2).map(|w| {
                    let (dx, dy) = ((w[0] % 9).abs_diff(w[1] % 9), (w[0] / 9).abs_diff(w[1] / 9));
                    assert!(dx <= 1 && dy <= 1 && (diagonals || dx + dy == 1));
                    ((dx + dy) as f64).sqrt() * map.costs()[w[1]]
                });
                assert!((walk.sum::<f64>() - search.cost).abs() < 1e-9);
            } else {
                assert!(search.path.is_empty());
            }
        }
    }
    assert!(found > 40);
}

#[test]
fn the_guess_saves_work_and_never_adds_some() {
    let mut random = Pcg32::new(6);
    for _ in 0..50 {
        let map = random_map(&mut random, 30, 20);
        let (slow, fast) = (map.search(0, 599, &DIJKSTRA), map.search(0, 599, &A_STAR));
        assert_eq!(slow.cost, fast.cost);
        assert!(fast.visits.len() <= slow.visits.len());
    }
    // On an open field, only the way itself is left.
    let open = Map::new(30, vec![1.0; 600]);
    assert_eq!(open.search(0, 599, &A_STAR).visits.len(), 49);
    assert_eq!(open.search(0, 599, &DIJKSTRA).visits.len(), 600);
}

#[test]
fn more_weight_makes_the_way_at_most_so_much_longer() {
    let mut random = Pcg32::new(9);
    let mut longer = 0;
    for _ in 0..100 {
        let map = random_map(&mut random, 20, 20);
        let best = map.search(0, 399, &A_STAR).cost;
        for guessed in [1.5, 2.0, 5.0] {
            let cost = map.search(0, 399, &Rule { guessed, ..A_STAR }).cost;
            assert!(cost >= best && (cost <= guessed * best || best.is_infinite()));
            longer += usize::from(cost > best);
        }
    }
    assert!(longer > 10, "only {longer} ways were longer");
}

#[test]
fn a_guess_that_is_too_long_can_miss_the_shortest_way() {
    let mut random = Pcg32::new(4);
    let wrong = (0..200).filter(|_| {
        let map = random_map(&mut random, 12, 12);
        let safe = Rule {
            guess: Guess::Diagonals,
            diagonals: true,
            ..A_STAR
        };
        let cost = |guess| map.search(0, 143, &Rule { guess, ..safe }).cost;
        cost(Guess::Streets) > cost(Guess::Diagonals) + 1e-9
    });
    assert!(wrong.count() > 5);
}

#[test]
fn no_way_through_the_corner_of_two_walls() {
    let map = Map::parse(".#\n#.");
    let rule = Rule {
        diagonals: true,
        ..A_STAR
    };
    let search = map.search(0, 3, &rule);
    assert!(search.path.is_empty() && search.cost.is_infinite());
    assert_eq!(search.visits.len(), 1);
}

#[test]
fn the_start_can_be_the_goal() {
    let search = Map::parse("...").search(1, 1, &A_STAR);
    assert_eq!((search.cost, search.path), (0.0, vec![1]));
}
