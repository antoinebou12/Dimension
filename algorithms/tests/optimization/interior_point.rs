use algorithms::optimization::corner_walk::{NoWalk, corner_walk};
use algorithms::optimization::interior_point::{InteriorPoint, Program, Wall};
use std::f64::consts::{FRAC_1_SQRT_2, TAU};

fn straight([x, y]: [f64; 2], limit: f64) -> Wall<2> {
    Wall::Straight { out: [x, y], limit }
}

/// A polygon with walls in all directions, at different distances from the origin.
fn polygon(sides: usize, seed: usize) -> Vec<Wall<2>> {
    let wall = |i: usize| {
        let (y, x) = (TAU * i as f64 / sides as f64 + 0.1).sin_cos();
        straight([x, y], 1.0 + 0.3 * ((i * seed) % 7) as f64 / 7.0)
    };
    (0..sides).map(wall).collect()
}

/// All corners of a region with straight walls, by trying each pair of walls.
fn corners(program: &Program<2>) -> Vec<([usize; 2], [f64; 2])> {
    let line = |i: usize| match program.walls[i] {
        Wall::Straight { out, limit } => (out, limit),
        Wall::Round { .. } => unreachable!(),
    };
    let mut found = Vec::new();
    for i in 0..program.walls.len() {
        for j in 0..i {
            let ((a, b), (c, d)) = (line(i), line(j));
            let under = a[0] * c[1] - a[1] * c[0];
            if under.abs() < 1e-12 {
                continue;
            }
            let place = [(b * c[1] - d * a[1]) / under, (a[0] * d - c[0] * b) / under];
            if program
                .walls
                .iter()
                .all(|wall| wall.room(&place).value > -1e-9)
            {
                found.push(([i, j], place));
            }
        }
    }
    found
}

fn cost(angle: f64) -> [f64; 2] {
    let (y, x) = angle.sin_cos();
    [x, y]
}

/// Walks until the gap is tiny and returns all places.
fn walk(program: &Program<2>, start: [f64; 2], part: f64) -> Vec<[f64; 2]> {
    let mut walk = InteriorPoint::new(program, start, 1.0).unwrap();
    let mut places = vec![start];
    while walk.gap() > 1e-10 && places.len() < 100 {
        let Some(step) = walk.step(part) else { break };
        assert!(step.part > 0.0 && step.part <= 1.0);
        assert!(program.is_inside(&walk.place()) && walk.prices().iter().all(|p| *p > 0.0));
        places.push(walk.place());
    }
    places
}

#[test]
fn both_methods_find_the_best_corner() {
    for sides in [3, 4, 6, 11, 40] {
        for seed in 1..6 {
            for turn in 0..9 {
                let program = Program {
                    cost: cost(0.7 * f64::from(turn)),
                    walls: polygon(sides, seed),
                };
                let corners = corners(&program);
                let costs = corners.iter().map(|(_, place)| program.cost_at(place));
                let best = costs.fold(f64::INFINITY, f64::min);
                let places = walk(&program, [0.2, -0.3], 0.1);
                let found = program.cost_at(places.last().unwrap());
                assert!(
                    (found - best).abs() < 1e-8,
                    "{sides} {seed} {turn}: {found} {best}"
                );
                assert!(places.len() < 30, "{}", places.len());
                for (walls, _) in &corners {
                    let way = corner_walk(&program, *walls).unwrap();
                    let end = program.cost_at(way.last().unwrap());
                    assert!((end - best).abs() < 1e-9);
                    // The cost only falls, and each stop is a corner.
                    assert!(way.is_sorted_by(|a, b| program.cost_at(b) < program.cost_at(a)));
                    for stop in &way {
                        let near = |(_, c): &([usize; 2], [f64; 2])| {
                            (c[0] - stop[0]).hypot(c[1] - stop[1]) < 1e-9
                        };
                        assert!(corners.iter().any(near));
                    }
                }
            }
        }
    }
}

#[test]
fn the_center_is_the_lowest_place_of_the_barrier() {
    let program = Program {
        cost: cost(2.0),
        walls: polygon(5, 3),
    };
    let best = corners(&program)
        .iter()
        .map(|(_, place)| program.cost_at(place))
        .fold(f64::INFINITY, f64::min);
    let mut place = [0.0, 0.0];
    for weight in [3.0, 1.0, 0.3, 0.1, 0.03, 1e-3, 1e-5] {
        place = program.center(place, weight);
        let lowest = program.barrier(&place, weight).value;
        // Nothing on a fine net around it is lower.
        for i in -100..=100 {
            for j in -100..=100 {
                let other = [
                    place[0] + 0.02 * f64::from(i),
                    place[1] + 0.02 * f64::from(j),
                ];
                assert!(program.barrier(&other, weight).value >= lowest - 1e-12);
            }
        }
        // The cost is above the best one by at most the weight times the number of walls.
        let above = program.cost_at(&place) - best;
        assert!(above > 0.0 && above <= 5.0 * weight, "{weight}: {above}");
    }
}

#[test]
fn round_walls_give_the_known_places() {
    let disc = Wall::Round {
        middle: [0.0, 0.0],
        radius: 1.0,
    };
    let end = |walls: Vec<Wall<2>>, cost, start| {
        *walk(&Program { cost, walls }, start, 0.1).last().unwrap()
    };
    let near = |[a, b]: [f64; 2], [x, y]: [f64; 2]| (a - x).hypot(b - y) < 1e-4;
    // In a circle, the best place is against the cost.
    let found = end(vec![disc], [-1.0, -1.0], [0.3, -0.5]);
    assert!(near(found, [FRAC_1_SQRT_2; 2]), "{found:?}");
    // Two circles meet at (0, ±0.6), and a cost that points up ends in the lower corner.
    let lens = |x| Wall::Round {
        middle: [x, 0.0],
        radius: 1.0,
    };
    let found = end(vec![lens(0.8), lens(-0.8)], [0.1, 1.0], [0.0, 0.2]);
    assert!(near(found, [0.0, -0.6]), "{found:?}");
    // A straight wall cuts the circle, and the best place is where both meet.
    let found = end(
        vec![disc, straight([1.0, 0.0], 0.6)],
        [-1.0, -0.2],
        [0.0, 0.0],
    );
    assert!(near(found, [0.6, 0.8]), "{found:?}");
    let program = Program {
        cost: [1.0, 0.0],
        walls: vec![disc],
    };
    assert_eq!(corner_walk(&program, [0, 0]), Err(NoWalk::Round));
}

#[test]
fn the_weight_falls_by_the_chosen_part() {
    let program = Program {
        cost: cost(4.0),
        walls: polygon(6, 2),
    };
    for part in [0.5, 0.1, 0.02] {
        let mut walk = InteriorPoint::new(&program, [0.1, 0.1], 0.5).unwrap();
        let mut weights = vec![walk.weight()];
        while walk.gap() > 1e-9 {
            walk.step(part).unwrap();
            weights.push(walk.weight());
        }
        // Linear convergence: after the first steps, one jump is enough for each weight.
        for pair in weights.windows(2).skip(6) {
            assert!(
                (pair[1] / pair[0] - part).abs() < 1e-12,
                "{part}: {weights:?}"
            );
        }
    }
}

#[test]
fn the_gap_is_a_promise() {
    let program = Program {
        cost: cost(1.0),
        walls: polygon(7, 4),
    };
    let costs = corners(&program)
        .into_iter()
        .map(|(_, p)| program.cost_at(&p));
    let best = costs.fold(f64::INFINITY, f64::min);
    let mut walk = InteriorPoint::new(&program, [-0.5, 0.4], 1.0).unwrap();
    for _ in 0..12 {
        let step = walk.step(0.1).unwrap();
        // After one whole jump, the prices balance the cost, and the gap is a limit.
        if step.part == 1.0 {
            for _ in 0..6 {
                let above = program.cost_at(&walk.place()) - best;
                assert!(above > -1e-12 && above <= walk.gap() + 1e-12);
                walk.step(0.1).unwrap();
            }
            return;
        }
    }
    // Without a whole jump, the prices balance up to what the parts have left over.
    assert!(program.cost_at(&walk.place()) - best <= walk.gap() + 1e-9);
}

#[test]
fn more_walls_cost_corners_but_hardly_any_steps_inside() {
    let count = |sides: usize| {
        let program = Program {
            cost: [0.0, 1.0],
            walls: (0..sides)
                .map(|i| straight(cost(TAU * (i as f64 + 0.3) / sides as f64), 1.0))
                .collect(),
        };
        let corners = corners(&program);
        let far = |a: &([usize; 2], [f64; 2])| a.1[1];
        let top = corners
            .iter()
            .max_by(|a, b| far(a).total_cmp(&far(b)))
            .unwrap()
            .0;
        let inside = walk(&program, [0.0, 0.9], 0.1).len() - 1;
        (corner_walk(&program, top).unwrap().len() - 1, inside)
    };
    for sides in [10, 50, 200] {
        let (corners, inside) = count(sides);
        println!("{sides}: {corners} {inside}");
        assert!(corners.abs_diff(sides / 2) <= 1, "{sides}: {corners}");
        assert!(inside < 25, "{sides}: {inside}");
    }
}

#[test]
fn if_a_whole_edge_is_best_the_middle_of_it_wins() {
    // In a square, all places with y = 0 are equally good.
    let walls = vec![
        straight([-1.0, 0.0], 0.0),
        straight([0.0, -1.0], 0.0),
        straight([1.0, 0.0], 1.0),
        straight([0.0, 1.0], 1.0),
    ];
    let program = Program {
        cost: [0.0, 1.0],
        walls,
    };
    let [x, y] = program.center([0.2, 0.7], 1e-6);
    assert!((x - 0.5).abs() < 1e-9 && y < 1e-5);
    let way = corner_walk(&program, [2, 3]).unwrap();
    assert_eq!(way.last(), Some(&[1.0, 0.0]));
}

#[test]
fn questions_without_an_answer_are_noticed() {
    let open = Program {
        cost: [-1.0, 0.0],
        walls: vec![straight([-1.0, 0.0], 0.0), straight([0.0, -1.0], 0.0)],
    };
    assert_eq!(corner_walk(&open, [0, 1]), Err(NoWalk::Endless));
    assert_eq!(corner_walk(&open, [0, 0]), Err(NoWalk::NoCorner));
    assert_eq!(corner_walk(&open, [0, 9]), Err(NoWalk::NoCorner));
    assert!(InteriorPoint::new(&open, [-1.0, 1.0], 1.0).is_none());
    assert!(InteriorPoint::new(&open, [f64::NAN, 1.0], 1.0).is_none());
}

#[test]
fn three_unknowns_work_too() {
    // The corner of a cube that is cut off by one more wall: x + y + z ≤ 2.
    let axis = |i: usize, sign: f64| std::array::from_fn(|j| if i == j { sign } else { 0.0 });
    let mut walls: Vec<Wall<3>> = (0..3)
        .flat_map(|i| [(axis(i, 1.0), 1.0), (axis(i, -1.0), 0.0)])
        .map(|(out, limit)| Wall::Straight { out, limit })
        .collect();
    walls.push(Wall::Straight {
        out: [1.0; 3],
        limit: 2.0,
    });
    let program = Program {
        cost: [-3.0, -2.0, -1.0],
        walls,
    };
    let mut inside = InteriorPoint::new(&program, [0.2, 0.2, 0.9], 1.0).unwrap();
    while inside.gap() > 1e-10 {
        inside.step(0.1).unwrap();
    }
    let way = corner_walk(&program, [1, 3, 5]).unwrap();
    assert_eq!(way[0], [0.0; 3]);
    for place in [inside.place(), *way.last().unwrap()] {
        assert!(
            place
                .iter()
                .zip([1.0, 1.0, 0.0])
                .all(|(a, b)| (a - b).abs() < 1e-8)
        );
    }
}
