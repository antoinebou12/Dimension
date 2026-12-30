use algorithms::graphs::any_angle::{Method, Spot, Walls};
use algorithms::statistic::random::Pcg32;

/// A map with random walls. `share` is how many of 100 cells are blocked.
fn random_map(random: &mut Pcg32, width: usize, height: usize, share: u32) -> Walls {
    let cells = (0..width * height).map(|_| random.below(100) < share);
    Walls::new(width, cells.collect())
}

fn spots(walls: &Walls) -> impl Iterator<Item = Spot> + '_ {
    let (w, h) = (walls.width() as i32, walls.height() as i32);
    (0..=h).flat_map(move |y| (0..=w).map(move |x| [x, y]))
}

fn distance(a: Spot, b: Spot) -> f64 {
    f64::from(a[0] - b[0]).hypot(f64::from(a[1] - b[1]))
}

fn gcd(a: i64, b: i64) -> i64 {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// Whether a line is free: cuts it at all grid lines and looks at both sides of the middle of each
/// piece, and then at both sides of all crossings on the way.
fn slow_sees(walls: &Walls, a: Spot, b: Spot) -> bool {
    let [dx, dy] = [0, 1].map(|i| i64::from(b[i] - a[i]));
    if (dx, dy) == (0, 0) {
        return true;
    }
    // All as multiples of 1 / (2 · |dx| · |dy|), or of a half if the line follows the grid.
    let (nx, ny) = (dx.abs().max(1), dy.abs().max(1));
    let whole = 2 * nx * ny;
    let mut cuts: Vec<i64> = (0..=dx.abs()).map(|i| i * whole / nx).collect();
    cuts.extend((0..=dy.abs()).map(|i| i * whole / ny));
    cuts.sort_unstable();
    cuts.dedup();
    let cells_at = |t: i64| {
        // Position times 2 · whole, so that the middle of two cuts is a whole number.
        let at = [0, 1].map(|i| i64::from(a[i]) * 2 * whole + [dx, dy][i] * t);
        let beside = |i: usize| {
            let cell = at[i].div_euclid(2 * whole) as i32;
            if at[i].rem_euclid(2 * whole) == 0 {
                vec![cell - 1, cell]
            } else {
                vec![cell]
            }
        };
        let (xs, ys) = (beside(0), beside(1));
        let mut cells = Vec::new();
        for &x in &xs {
            for &y in &ys {
                cells.push(walls.is_wall(x, y));
            }
        }
        cells
    };
    let pieces = cuts
        .windows(2)
        .all(|w| cells_at(w[0] + w[1]).contains(&false));
    let g = gcd(dx.abs(), dy.abs());
    let crossings = (1..g).all(|i| {
        let cells = cells_at(2 * whole / g * i);
        // Two walls that only touch at a corner leave no gap.
        !(cells[0] == cells[3] && cells[1] == cells[2] && cells[0] != cells[1])
    });
    pieces && crossings
}

/// Length of the shortest way, by trying each line between two corners.
fn slow_length(walls: &Walls, start: Spot, goal: Spot) -> f64 {
    let mut places = vec![goal, start];
    places.extend(spots(walls).filter(|&[x, y]| {
        let around = [(x - 1, y - 1), (x, y - 1), (x - 1, y), (x, y)];
        around
            .into_iter()
            .filter(|&(x, y)| walls.is_wall(x, y))
            .count()
            == 1
    }));
    let mut best = vec![f64::INFINITY; places.len()];
    best[1] = 0.0;
    let mut done = vec![false; places.len()];
    while let Some(next) = (0..places.len())
        .filter(|&i| !done[i] && best[i].is_finite())
        .min_by(|&a, &b| best[a].total_cmp(&best[b]))
    {
        done[next] = true;
        for i in 0..places.len() {
            let length = best[next] + distance(places[next], places[i]);
            if length < best[i] && walls.sees(places[next], places[i]) {
                best[i] = length;
            }
        }
    }
    best[0]
}

#[test]
fn a_line_is_free_if_no_wall_is_in_the_way() {
    let mut random = Pcg32::new(3);
    let mut free = 0;
    for share in [10, 25, 40] {
        for _ in 0..12 {
            let walls = random_map(&mut random, 7, 6, share);
            for a in spots(&walls) {
                for b in spots(&walls) {
                    let sees = walls.sees(a, b);
                    assert_eq!(sees, slow_sees(&walls, a, b), "{a:?} {b:?} {walls:?}");
                    assert_eq!(sees, walls.sees(b, a));
                    free += usize::from(sees);
                }
            }
        }
    }
    assert!(free > 10_000);
}

#[test]
fn light_goes_where_a_line_is_free() {
    let mut random = Pcg32::new(4);
    for share in [5, 15, 25, 40, 55] {
        for _ in 0..40 {
            let walls = random_map(&mut random, 11, 9, share);
            for from in spots(&walls) {
                let mut seen = walls.view(from);
                seen.sort_unstable_by_key(|s| (s[1], s[0]));
                seen.dedup();
                let free = spots(&walls).filter(|&to| to != from && walls.sees(from, to));
                assert_eq!(seen, free.collect::<Vec<_>>(), "{from:?} {walls:?}");
            }
        }
    }
}

#[test]
fn the_ellipses_find_the_shortest_way() {
    let mut random = Pcg32::new(8);
    let mut found = 0;
    for round in 0..600 {
        let (width, height) = (4 + round % 13, 3 + round % 9);
        let walls = random_map(&mut random, width, height, [8, 20, 35][round % 3]);
        let mut spot = || {
            [
                random.below(width as u32 + 1) as i32,
                random.below(height as u32 + 1) as i32,
            ]
        };
        let (start, goal) = (spot(), spot());
        let best = slow_length(&walls, start, goal);
        for method in [Method::Zeta, Method::Nested] {
            let search = walls.search(start, goal, method);
            assert!(
                search.length == best || (search.length - best).abs() < 1e-9,
                "{method:?} {start:?} {goal:?}: {} and not {best} in {walls:?}",
                search.length
            );
        }
        for method in [Method::Grid, Method::Theta, Method::Zeta, Method::Nested] {
            let search = walls.search(start, goal, method);
            assert!(search.length >= best - 1e-9);
            assert_eq!(search.length.is_finite(), !search.way.is_empty());
            // The length belongs to the way, and no wall is on it.
            let pieces = search.way.windows(2);
            let sum: f64 = pieces.clone().map(|w| distance(w[0], w[1])).sum();
            assert!(search.way.is_empty() || (sum - search.length).abs() < 1e-9);
            assert!(pieces.clone().all(|w| walls.sees(w[0], w[1])));
        }
        found += usize::from(best.is_finite() && best > distance(start, goal));
    }
    assert!(found > 100, "only {found} ways go around a wall");
}

/// Prints how much work each method has. Run with `--ignored --nocapture`.
#[test]
#[ignore = "only prints"]
fn work() {
    let mut random = Pcg32::new(5);
    for (name, size, share) in [
        ("open", 200, 1),
        ("rocks", 200, 10),
        ("dense", 200, 30),
        ("rooms", 200, 0),
    ] {
        let mut total = [[0.0; 4]; 4];
        for _ in 0..20 {
            let mut walls = random_map(&mut random, size, size, share);
            if name == "rooms" {
                for wall in (19..size).step_by(20) {
                    for i in 0..size {
                        walls.set(wall, i, true);
                        walls.set(i, wall, true);
                    }
                    for room in (0..size).step_by(20) {
                        for i in 0..2 {
                            let door = room + 3 + random.below(12) as usize;
                            walls.set(wall, door + i, false);
                            let door = room + 3 + random.below(12) as usize;
                            walls.set(door + i, wall, false);
                        }
                    }
                }
            }
            for (i, method) in [Method::Grid, Method::Theta, Method::Zeta, Method::Nested]
                .into_iter()
                .enumerate()
            {
                let time = std::time::Instant::now();
                let search = walls.search([3, 90], [190, 120], method);
                total[i][0] += time.elapsed().as_secs_f64() * 1000.0 / 20.0;
                total[i][1] += search.reads as f64 / 20.0;
                total[i][2] += search.steps.len() as f64 / 20.0;
                total[i][3] += if search.length.is_finite() {
                    search.length / 20.0
                } else {
                    0.0
                };
            }
        }
        for (method, [ms, reads, steps, length]) in
            ["Grid", "Theta", "Zeta", "Nested"].iter().zip(total)
        {
            println!(
                "{name:6} {method:7} {ms:8.3} ms {reads:10.0} reads {steps:8.0} steps {length:9.3} long"
            );
        }
    }
}

#[test]
fn walls_at_random_have_the_right_share() {
    let random = &mut Pcg32::new(3);
    for percent in [0, 10, 60, 100] {
        let walls = Walls::scattered(100, percent, random);
        let cells = (0..10_000).filter(|i| walls.is_wall(i % 100, i / 100));
        let share = cells.count() as f64 / 100.0;
        assert!((share - f64::from(percent)).abs() < 2.0, "{share}");
    }
}

#[test]
fn all_rooms_have_doors() {
    for (size, room) in [(40, 20), (100, 20), (50, 7), (64, 9)] {
        let random = &mut Pcg32::new(size as u64);
        let mut walls = Walls::new(size, vec![false; size * size]);
        walls.add_rooms(room, random);
        // Fills the map from one corner. All cells that are no wall must get wet.
        let mut wet = vec![false; size * size];
        let mut front = vec![[0, 0]];
        while let Some([x, y]) = front.pop() {
            if walls.is_wall(x, y) || wet[y as usize * size + x as usize] {
                continue;
            }
            wet[y as usize * size + x as usize] = true;
            front.extend([[x + 1, y], [x - 1, y], [x, y + 1], [x, y - 1]]);
        }
        let dry = |i: usize| !wet[i] && !walls.is_wall((i % size) as i32, (i / size) as i32);
        assert!(!(0..size * size).any(dry), "{size} {room}");
        assert!(wet.contains(&false));
    }
}
