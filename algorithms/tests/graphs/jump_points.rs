use algorithms::graphs::jump_points::search;
use algorithms::more_statistic::random::Pcg32;
use algorithms::structures::astar::{Guess, Map, Rule};

const A_STAR: Rule = Rule {
    walked: 1.0,
    guessed: 1.0,
    guess: Guess::Diagonals,
    diagonals: true,
};

fn random_map(random: &mut Pcg32, width: usize, height: usize, share: u32) -> Map {
    let mut costs: Vec<f64> = (0..width * height)
        .map(|_| {
            if random.below(100) < share {
                f64::INFINITY
            } else {
                1.0
            }
        })
        .collect();
    costs[0] = 1.0;
    costs[width * height - 1] = 1.0;
    Map::new(width, costs)
}

#[test]
fn it_finds_a_way_that_is_as_short_as_with_a_star() {
    let mut random = Pcg32::new(2);
    let mut found = 0;
    for round in 0..1500 {
        let (width, height) = (3 + round % 14, 2 + round % 11);
        let map = random_map(&mut random, width, height, [10, 25, 40][round % 3]);
        let goal = width * height - 1;
        let (slow, fast) = (map.search(0, goal, &A_STAR), search(&map, 0, goal));
        assert!(
            slow.cost == fast.cost || (slow.cost - fast.cost).abs() < 1e-9,
            "{} and not {} in {map:?}",
            fast.cost,
            slow.cost
        );
        // All pieces of the way are straight or diagonal, and free.
        let mut length = 0.0;
        for piece in fast.path.windows(2) {
            let at = |cell: usize| [(cell % width) as i32, (cell / width) as i32];
            let (a, b) = (at(piece[0]), at(piece[1]));
            let [dx, dy] = [b[0] - a[0], b[1] - a[1]];
            assert!(dx == 0 || dy == 0 || dx.abs() == dy.abs());
            for i in 0..=dx.abs().max(dy.abs()) {
                let cell = [a[0] + i * dx.signum(), a[1] + i * dy.signum()];
                assert_eq!(
                    map.costs()[cell[1] as usize * width + cell[0] as usize],
                    1.0
                );
            }
            length += f64::from(dx).hypot(f64::from(dy));
        }
        assert!(fast.path.is_empty() || (length - fast.cost).abs() < 1e-9);
        assert_eq!(fast.path.is_empty(), fast.cost.is_infinite());
        found += usize::from(fast.cost.is_finite());
    }
    assert!(found > 500);
}

#[test]
fn it_puts_far_fewer_places_into_the_list() {
    let mut random = Pcg32::new(7);
    let (mut slow, mut fast) = (0, 0);
    for _ in 0..20 {
        let map = random_map(&mut random, 80, 80, 10);
        slow += map.search(0, 6399, &A_STAR).visits.len();
        fast += search(&map, 0, 6399).stops.len();
    }
    assert!(2 * fast < slow, "{fast} against {slow}");
}

#[test]
#[should_panic(expected = "all free ground must cost the same")]
fn slow_ground_is_an_error() {
    let _ = search(&Map::parse("1511"), 0, 3);
}
