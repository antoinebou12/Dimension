use algorithms::mechanics::vbd::{Block, Net, color};

const FRAME: f64 = 1.0 / 60.0;

#[test]
fn slope_and_curvature_match_the_energy() {
    let energy = |at| {
        let mut block = Block::default();
        block.attract(at, [0.3, -0.2], 7.0);
        block.spring(at, [1.0, 0.5], 0.4, 30.0);
        block
    };
    let (at, d) = ([0.1, 0.2], 1e-5);
    let block = energy(at);
    for k in 0..2 {
        let moved = |by: f64| {
            let mut at = at;
            at[k] += by;
            energy(at)
        };
        let slope = (moved(d).energy - moved(-d).energy) / (2.0 * d);
        assert!(
            (slope - block.slope[k]).abs() < 1e-6,
            "{slope} and {:?}",
            block.slope
        );
        let bend = (moved(d).slope[k] - moved(-d).slope[k]) / (2.0 * d);
        assert!(
            (bend - block.curvature[2 * k]).abs() < 1e-5,
            "{bend} and {:?}",
            block.curvature
        );
    }
}

#[test]
fn no_two_neighbors_have_the_same_color() {
    let net = Net::new(9, 7, 0.1);
    let colors = color(net.points().len(), net.springs());
    assert!(
        net.springs()
            .iter()
            .all(|s| colors[s.ends[0]] != colors[s.ends[1]])
    );
    assert_eq!(colors.iter().max(), Some(&1));
}

#[test]
fn every_single_move_lowers_the_energy() {
    for stiffness in [1.0, 400.0, 1e6] {
        let mut net = Net::new(6, 5, 0.1);
        net.stiffness = stiffness;
        net.place(27, [0.9, 0.7]);
        net.place(14, [-0.5, -0.9]);
        net.begin(FRAME);
        let mut before = net.energy();
        for m in net.watch(30) {
            assert!(
                m.energy <= before * (1.0 + 1e-12),
                "{before} grew to {}",
                m.energy
            );
            before = m.energy;
        }
    }
}

#[test]
fn many_rounds_end_where_no_point_wants_to_move() {
    let mut net = Net::new(5, 4, 0.1);
    net.begin(FRAME);
    net.watch(2000);
    for &i in net.order() {
        let [x, y] = net.block(i, net.points()[i]).slope;
        assert!(x.hypot(y) < 1e-7, "a force of {x}, {y} is left");
    }
}

#[test]
fn points_of_one_color_can_move_in_any_order() {
    let mut forward = Net::new(6, 5, 0.1);
    forward.begin(FRAME);
    let mut backward = forward.clone();
    let mut order = forward.order().to_vec();
    order.reverse();
    order.sort_by_key(|&i| forward.colors()[i]);
    forward.round();
    for i in order {
        backward.solve_point(i);
    }
    assert_eq!(forward.points(), backward.points());
}

#[test]
fn even_one_round_never_explodes() {
    for stiffness in [100.0, 1e4, 1e8] {
        for rounds in [1, 5] {
            let mut net = Net::new(12, 10, 0.1);
            net.stiffness = stiffness;
            for _ in 0..600 {
                net.step(FRAME, rounds);
            }
            assert!(
                net.points().iter().flatten().all(|x| x.abs() < 20.0),
                "{stiffness}"
            );
        }
    }
}

#[test]
fn a_hanging_net_carries_its_weight() {
    let mut net = Net::new(5, 4, 0.1);
    for _ in 0..500 {
        net.step(FRAME, 15);
    }
    // Without its own inertia, only the springs pull at the fixed corners.
    let spring = |corner: usize| {
        let mut block = Block::default();
        for s in net.springs().iter().filter(|s| s.ends.contains(&corner)) {
            let other = s.ends[usize::from(s.ends[0] == corner)];
            block.spring(
                net.points()[corner],
                net.points()[other],
                s.rest,
                net.stiffness,
            );
        }
        block.slope[1]
    };
    let weight = net.order().len() as f64 * net.mass * net.gravity;
    let carried = spring(0) + spring(4);
    assert!(
        (carried - weight).abs() < 1e-3 * weight,
        "{carried} and {weight}"
    );
}

#[test]
fn few_rounds_make_the_net_softer_but_not_slower() {
    // The deepest point and the longest spring while the net falls for half a second.
    let fall = |rounds: usize| {
        let mut net = Net::new(12, 8, 0.05);
        net.stiffness = 1e4;
        for i in 12..net.points().len() {
            let [x, y] = net.points()[i];
            net.place(i, [x, 0.85 * y]);
        }
        let mut longest = 0.0_f64;
        for _ in 0..30 {
            net.step(1.0 / 60.0, rounds);
            longest = longest.max(net.stretch());
        }
        let lowest = net.points().iter().map(|p| p[1]).fold(0.0, f64::min);
        (lowest, longest)
    };
    let [few, many] = [2, 100].map(fall);
    assert!(few.0 < 0.95 * many.0, "{few:?} {many:?}");
    assert!(few.1 > 1.5 * many.1, "{few:?} {many:?}");
}
