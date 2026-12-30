//! Integration tests for D* Lite (replan after edge update).

use mathlib::{DStarLite, DStarLiteResult, Graph, dijkstra, dstar_lite};

#[test]
fn dstar_lite_simple_path() {
    let mut g = Graph::new(3);
    g.add_edge(0, 1, 1.0);
    g.add_edge(1, 2, 1.0);
    let res = dstar_lite(&mut g, 0, 2);
    assert_eq!(res.path, [0, 1, 2]);
    assert!((res.dist - 2.0).abs() < 1e-10);
}

#[test]
fn dstar_lite_no_path() {
    let mut g = Graph::new(3);
    g.add_edge(0, 1, 1.0);
    let res = dstar_lite(&mut g, 0, 2);
    assert!(res.path.is_empty());
    assert!(res.dist.is_infinite());
}

#[test]
fn dstar_lite_update_edge_replan() {
    let mut g = Graph::new(4);
    g.add_edge(0, 1, 1.0);
    g.add_edge(0, 2, 10.0);
    g.add_edge(1, 3, 1.0);
    g.add_edge(2, 3, 1.0);
    let mut dl = DStarLite::new(&mut g, 0, 3);
    let res = dl.replan();
    assert_eq!(res.path, [0, 1, 3]);
    assert!((res.dist - 2.0).abs() < 1e-10);
    dl.update_edge(0, 1, 100.0);
    let res2 = dl.replan();
    assert_eq!(res2.path, [0, 2, 3]);
    assert!((res2.dist - 11.0).abs() < 1e-10);
}

/// Random numbers with a fixed seed (splitmix64).
struct Dice(u64);

impl Dice {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) % n as u64) as usize
    }
}

/// Compares a repaired path with a new search by Dijkstra on a graph with the same edges.
fn check(result: &DStarLiteResult, truth: &Graph, start: usize, goal: usize) {
    let dist = dijkstra(truth, start).dist[goal];
    if dist.is_infinite() {
        assert!(result.dist.is_infinite() && result.path.is_empty());
        return;
    }
    assert!(
        (result.dist - dist).abs() < 1e-9,
        "{} is not {dist}",
        result.dist
    );
    assert_eq!(
        (result.path[0], *result.path.last().unwrap()),
        (start, goal)
    );
    let edge = |step: &[usize]| {
        let all = truth.neighbors(step[0]).iter();
        let weights = all.filter(|(v, _)| *v == step[1]).map(|&(_, w)| w);
        weights.fold(f64::INFINITY, f64::min)
    };
    let sum: f64 = result.path.windows(2).map(edge).sum();
    assert!(
        (sum - dist).abs() < 1e-9,
        "the path adds up to {sum}, not {dist}"
    );
}

#[test]
fn repaired_paths_are_as_short_as_new_ones_on_random_graphs() {
    let mut dice = Dice(7);
    for _ in 0..150 {
        let n = 2 + dice.below(24);
        let mut graph = Graph::new(n);
        // Also two edges between the same nodes, edges in both directions, loops and weights of 0.
        for _ in 0..dice.below(4 * n) {
            graph.add_edge(dice.below(n), dice.below(n), dice.below(12) as f64 / 2.0);
        }
        let mut truth = graph.clone();
        let (mut start, goal) = (dice.below(n), dice.below(n));
        let mut plan = DStarLite::new(&mut graph, start, goal);
        for _ in 0..30 {
            let result = plan.replan();
            check(&result, &truth, start, goal);
            for _ in 0..dice.below(4) {
                let (u, v) = (dice.below(n), dice.below(n));
                let w =
                    [f64::INFINITY, dice.below(12) as f64 / 2.0][usize::from(dice.below(4) > 0)];
                plan.update_edge(u, v, w);
                truth.set_weight(u, v, w);
            }
            // Mostly along the path, as a robot does, and sometimes to any other place.
            start = match dice.below(5) {
                0 => dice.below(n),
                1 => start,
                _ => result.path.get(1).copied().unwrap_or(start),
            };
            plan.move_start(start);
        }
    }
}

#[test]
fn repaired_paths_are_as_short_as_new_ones_on_grids_with_a_guess() {
    let mut dice = Dice(11);
    for _ in 0..40 {
        let (rows, cols) = (3 + dice.below(10), 3 + dice.below(10));
        let n = rows * cols;
        let mut graph = Graph::from_grid_2d(rows, cols);
        let mut truth = graph.clone();
        let (mut start, goal) = (dice.below(n), dice.below(n));
        let steps = move |a: usize, b: usize| {
            ((a / cols).abs_diff(b / cols) + (a % cols).abs_diff(b % cols)) as f64
        };
        let mut plan = DStarLite::new(&mut graph, start, goal).with_heuristic(steps);
        for _ in 0..60 {
            let result = plan.replan();
            check(&result, &truth, start, goal);
            // A place gets a wall around it, or opens again, now and then with slow ground.
            let wall = dice.below(n);
            let w = [f64::INFINITY, 1.0, 1.0, 3.0][dice.below(4)];
            let around: Vec<usize> = truth.neighbors(wall).iter().map(|&(v, _)| v).collect();
            for v in around {
                for (a, b) in [(wall, v), (v, wall)] {
                    plan.update_edge(a, b, w);
                    truth.set_weight(a, b, w);
                }
            }
            start = match dice.below(8) {
                0 => dice.below(n),
                _ => result.path.get(1).copied().unwrap_or(start),
            };
            plan.move_start(start);
        }
    }
}

#[test]
fn a_repair_looks_at_few_places_unless_the_change_is_at_the_goal() {
    let (side, start, goal) = (40, 0, 40 * 40 - 1);
    let close = |plan: &mut DStarLite, place: usize| {
        for v in [place - 1, place + 1, place - side, place + side] {
            plan.update_edge(place, v, f64::INFINITY);
            plan.update_edge(v, place, f64::INFINITY);
        }
    };
    let mut graph = Graph::from_grid_2d(side, side);
    // Dijkstra looks at every place, because the goal is the last one.
    let all = side * side;
    let mut plan = DStarLite::new(&mut graph, start, goal);
    assert_eq!(plan.replan().dist, 78.0);
    assert!(plan.looked_at() > all / 2);

    // A wall next to the robot, on its path.
    close(&mut plan, side + 1);
    assert_eq!(plan.replan().dist, 78.0);
    assert!(plan.looked_at() < all / 100, "{}", plan.looked_at());

    // The robot has walked on, and a place far behind it changes.
    plan.move_start(20 * side + 20);
    close(&mut plan, 3 * side + 3);
    assert_eq!(plan.replan().dist, 38.0);
    assert!(plan.looked_at() < all / 100, "{}", plan.looked_at());

    // One of the two ways into the corner with the goal closes. Now almost everything can change.
    close(&mut plan, goal - side - 1);
    let _ = plan.replan();
    plan.update_edge(goal - side, goal, 9.0);
    plan.update_edge(goal - 1, goal, 9.0);
    assert_eq!(plan.replan().dist, 46.0);
    assert!(plan.looked_at() > all / 4, "{}", plan.looked_at());
}

#[test]
fn update_edge_changes_both_lists_of_the_graph() {
    let mut graph = Graph::new(3);
    graph.add_edge(0, 1, 5.0);
    graph.add_edge(1, 0, 2.0);
    graph.add_edge(0, 1, 7.0);
    let mut plan = DStarLite::new(&mut graph, 0, 1);
    plan.update_edge(0, 1, 9.0);
    plan.update_edge(2, 1, 4.0);
    // The first of the two edges changed, and the second one is shorter now.
    assert_eq!(plan.replan().dist, 7.0);
    assert_eq!(graph.neighbors(0), [(1, 9.0), (1, 7.0)]);
    assert_eq!(graph.in_neighbors(1), [(0, 9.0), (0, 7.0), (2, 4.0)]);
    assert_eq!(graph.in_neighbors(0), [(1, 2.0)]);
    assert_eq!(graph.neighbors(2), [(1, 4.0)]);
}
