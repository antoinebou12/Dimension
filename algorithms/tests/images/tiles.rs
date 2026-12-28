use algorithms::images::tiles::{
    Order, Patterns, Rules, Step, Tile, Wave, fill, land, roads, roads_and_rivers, village,
};
use algorithms::more_statistic::Pcg32;
use std::collections::BTreeSet;

/// Fails if two neighbors do not fit together.
fn check(rules: &Rules, grid: &[usize], columns: usize) {
    for (i, &here) in grid.iter().enumerate() {
        if (i + 1) % columns > 0 {
            assert!(rules.fit(here, grid[i + 1], 0), "place {i} to the right");
        }
        if let Some(&below) = grid.get(i + columns) {
            assert!(rules.fit(here, below, 1), "place {i} to below");
        }
    }
}

/// All ways to fill a grid, found by trying everything place by place.
fn all_ways(rules: &Rules, columns: usize, rows: usize) -> Vec<Vec<usize>> {
    let mut ways = vec![Vec::new()];
    for place in 0..columns * rows {
        let mut longer = Vec::new();
        for way in &ways {
            for option in 0..rules.count() {
                let fits_left = place % columns == 0 || rules.fit(way[place - 1], option, 0);
                if fits_left && (place < columns || rules.fit(way[place - columns], option, 1)) {
                    longer.push([way.as_slice(), &[option]].concat());
                }
            }
        }
        ways = longer;
    }
    ways
}

fn options(wave: &Wave, place: usize) -> BTreeSet<usize> {
    wave.options(place).collect()
}

#[test]
fn a_filled_grid_obeys_all_rules() {
    let mut random = Pcg32::new(1);
    for tiles in [
        roads(),
        roads_and_rivers(),
        village(),
        land(2, 4.0),
        land(5, 20.0),
    ] {
        let rules = Rules::of_tiles(&tiles);
        assert_eq!(rules.count(), tiles.len());
        for (columns, rows) in [(1, 1), (9, 1), (8, 6), (30, 20)] {
            let grid = fill(&rules, columns, rows, &mut random).unwrap();
            assert_eq!(grid.len(), columns * rows);
            check(&rules, &grid, columns);
            for (i, &here) in grid.iter().enumerate() {
                if (i + 1) % columns > 0 {
                    assert_eq!(tiles[here].edges[0], tiles[grid[i + 1]].edges[2]);
                }
            }
        }
    }
}

#[test]
fn it_finds_a_way_exactly_if_there_is_one() {
    let mut random = Pcg32::new(5);
    let (mut solvable, mut hopeless, mut dead_ends) = (0, 0, 0);
    for round in 0..600 {
        // Four options with random rules, so tight that about half of them have no solution.
        let table: Vec<bool> = (0..32).map(|_| random.unit() < 0.4).collect();
        let rules = Rules::new(vec![1.0, 2.0, 0.5, 1.0], |a, b, side| {
            table[side * 16 + a * 4 + b]
        });
        let ways = all_ways(&rules, 4, 3);
        let mut wave = Wave::new(&rules, 4, 3, &mut random);
        if round % 2 == 0 {
            wave.order = Order::Any;
        }
        // What belongs to a solution is never removed before the first choice.
        for way in &ways {
            assert!((0..12).all(|place| options(&wave, place).contains(&way[place])));
        }
        let end = loop {
            match wave.step(&rules, &mut random) {
                Step::TookBack { .. } => dead_ends += 1,
                step @ (Step::Done | Step::Impossible) => break step,
                _ => {}
            }
        };
        if ways.is_empty() {
            assert_eq!(end, Step::Impossible);
            assert_eq!(wave.finished(), None);
            hopeless += 1;
        } else {
            assert_eq!(end, Step::Done);
            assert!(ways.contains(&wave.finished().unwrap()));
            solvable += 1;
        }
    }
    assert!(solvable > 50 && hopeless > 50 && dead_ends > 50);
}

#[test]
fn taking_back_restores_the_grid_and_forbids_the_choice() {
    let rules = Rules::of_tiles(&roads_and_rivers());
    let mut seen = 0;
    for seed in 0..60 {
        let mut random = Pcg32::new(seed);
        let mut wave = Wave::new(&rules, 9, 6, &mut random);
        wave.order = Order::Any;
        let state = |wave: &Wave| (0..54).map(|p| options(wave, p)).collect::<Vec<_>>();
        let mut before = vec![state(&wave)];
        loop {
            match wave.step(&rules, &mut random) {
                Step::Chose { place, option } => {
                    let now = state(&wave);
                    assert!(before.last().unwrap()[place].contains(&option));
                    assert!(wave.dead_end().is_some() || now[place] == BTreeSet::from([option]));
                    before.push(now);
                }
                Step::TookBack { place, option } => {
                    seen += 1;
                    before.pop();
                    let old = before.last_mut().unwrap();
                    let now = state(&wave);
                    // The same as before the choice, without this option and what depends on it.
                    assert!(now.iter().zip(&*old).all(|(now, old)| now.is_subset(old)));
                    assert!(!now[place].contains(&option));
                    if wave.dead_end().is_none() {
                        old[place].remove(&option);
                        let everywhere = now.iter().zip(&*old);
                        let same = everywhere.filter(|(now, old)| now == old).count();
                        assert!(same > 27, "only {same} places are as before");
                    }
                    *old = now;
                }
                Step::StartedAgain => before = vec![state(&wave)],
                Step::Done => break,
                Step::Impossible => panic!("there is always a way"),
            }
        }
        check(&rules, &wave.finished().unwrap(), 9);
    }
    assert!(seen > 20, "{seen} dead ends");
}

#[test]
fn the_least_choice_first_avoids_dead_ends() {
    let rules = Rules::of_tiles(&roads_and_rivers());
    let dead_ends = |order, columns, rows, runs| {
        let mut count = 0;
        for seed in 0..runs {
            let mut random = Pcg32::new(seed);
            let mut wave = Wave::new(&rules, columns, rows, &mut random);
            wave.order = order;
            // Some runs in a random order would take millions of steps.
            for _ in 0..3000 {
                match wave.step(&rules, &mut random) {
                    Step::TookBack { .. } => count += 1,
                    Step::Done => break,
                    _ => {}
                }
            }
        }
        count
    };
    assert_eq!(dead_ends(Order::LeastChoice, 9, 6, 60), 0);
    assert_eq!(dead_ends(Order::LeastChoice, 24, 16, 5), 0);
    assert!(dead_ends(Order::Any, 9, 6, 60) > 20);
    assert!(dead_ends(Order::Any, 24, 16, 5) > 2000);
}

#[test]
fn hard_rules_need_new_starts_and_still_work() {
    // Bends and empty tiles only. Large grids run into dead ends far away from the wrong choice.
    let mut tiles = roads();
    tiles.retain(|t| t.edges.iter().sum::<u8>() == 0 || t.edges[0] + t.edges[2] == 1);
    tiles.retain(|t| t.edges.iter().sum::<u8>() != 3);
    let tiles: Vec<Tile> = tiles
        .into_iter()
        .map(|t| Tile { weight: 1.0, ..t })
        .collect();
    assert_eq!(tiles.len(), 5);
    let rules = Rules::of_tiles(&tiles);
    let mut again = 0;
    for seed in 0..12 {
        let mut random = Pcg32::new(seed);
        let mut wave = Wave::new(&rules, 40, 26, &mut random);
        while let step @ (Step::Chose { .. } | Step::TookBack { .. } | Step::StartedAgain) =
            wave.step(&rules, &mut random)
        {
            again += usize::from(step == Step::StartedAgain);
        }
        check(&rules, &wave.finished().unwrap(), 40);
    }
    assert!(again > 0);
}

#[test]
fn the_reader_can_choose_what_is_left() {
    let rules = Rules::of_tiles(&village());
    let mut random = Pcg32::new(2);
    let mut wave = Wave::new(&rules, 7, 5, &mut random);
    let door = rules.count() - 1;
    assert!(wave.choose(&rules, 17, door));
    // The other three parts of the house are clear now.
    assert_eq!(options(&wave, 9), BTreeSet::from([door - 3]));
    assert_eq!(options(&wave, 10), BTreeSet::from([door - 2]));
    assert_eq!(options(&wave, 16), BTreeSet::from([door - 1]));
    // An option that is gone changes nothing.
    let before: Vec<_> = (0..35).map(|p| options(&wave, p)).collect();
    assert!(!wave.choose(&rules, 9, 0));
    assert!((0..35).all(|p| options(&wave, p) == before[p]));
    while wave.step(&rules, &mut random) != Step::Done {}
    let grid = wave.finished().unwrap();
    assert_eq!(grid[17], door);
    check(&rules, &grid, 7);
}

#[test]
fn free_choices_follow_the_weights() {
    let rules = Rules::new(vec![1.0, 2.0, 5.0], |_, _, _| true);
    let grid = fill(&rules, 100, 80, &mut Pcg32::new(3)).unwrap();
    for (option, share) in [(0, 0.125), (1, 0.25), (2, 0.625)] {
        let count = grid.iter().filter(|&&o| o == option).count() as f64;
        // Four standard deviations are at most 0.022.
        assert!((count / 8000.0 - share).abs() < 0.022, "{option}: {count}");
    }
}

#[test]
fn the_same_seed_gives_the_same_map() {
    let rules = Rules::of_tiles(&land(4, 10.0));
    let map = |seed| fill(&rules, 20, 15, &mut Pcg32::new(seed));
    assert_eq!(map(4), map(4));
    assert_ne!(map(4), map(5));
}

#[test]
fn land_has_no_steps_of_two_levels() {
    let levels = 5;
    let tiles = land(levels, 1.0);
    assert_eq!(tiles.len(), 5 + 14 * 4);
    for tile in tiles {
        let corners: BTreeSet<_> = tile
            .edges
            .iter()
            .flat_map(|label| [label / levels, label % levels])
            .collect();
        assert!(corners.last().unwrap() - corners.first().unwrap() <= 1);
    }
}

/// A house with a door on a meadow, 9 pixels wide.
const HOUSE: [u8; 63] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, //
    0, 0, 0, 2, 0, 0, 0, 0, 0, //
    0, 0, 2, 2, 2, 0, 0, 0, 0, //
    0, 0, 1, 3, 1, 0, 0, 0, 0, //
    0, 0, 1, 3, 1, 0, 0, 4, 0, //
    5, 5, 5, 5, 5, 5, 5, 5, 5, //
    5, 5, 5, 5, 5, 5, 5, 5, 5, //
];

#[test]
fn a_learned_picture_only_has_squares_of_the_drawing() {
    for (size, turned) in [(2, false), (3, false), (3, true)] {
        let patterns = Patterns::learn(&HOUSE, 9, size, turned);
        let (columns, rows) = (25 - size + 1, 18 - size + 1);
        let grid = fill(patterns.rules(), columns, rows, &mut Pcg32::new(6)).unwrap();
        let picture = patterns.picture(&grid, columns);
        assert_eq!(picture.len(), 25 * 18);
        assert!(picture.iter().collect::<BTreeSet<_>>().len() > 2);
        // All squares of the drawing, which goes on at the opposite edge.
        let square = |picture: &[u8], width: usize, x: usize, y: usize| {
            let height = picture.len() / width;
            let pixel = |i| picture[(y + i / size) % height * width + (x + i % size) % width];
            (0..size * size).map(pixel).collect::<Vec<u8>>()
        };
        let mut known: BTreeSet<Vec<u8>> =
            (0..63).map(|i| square(&HOUSE, 9, i % 9, i / 9)).collect();
        if turned {
            for _ in 0..3 {
                for old in known.clone() {
                    let mirrored = |i: usize| old[i / size * size + size - 1 - i % size];
                    let diagonal = |i: usize| old[i % size * size + i / size];
                    known.insert((0..size * size).map(mirrored).collect());
                    known.insert((0..size * size).map(diagonal).collect());
                }
            }
        }
        assert_eq!(known.len(), patterns.rules().count());
        for y in 0..rows {
            for x in 0..columns {
                assert!(known.contains(&square(&picture, 25, x, y)), "{x}, {y}");
            }
        }
    }
}

#[test]
fn one_color_stays_one_color() {
    let patterns = Patterns::learn(&[7; 20], 5, 3, true);
    assert_eq!(patterns.rules().count(), 1);
    let grid = fill(patterns.rules(), 6, 4, &mut Pcg32::new(1)).unwrap();
    assert_eq!(patterns.picture(&grid, 6), [7; 48]);
}
