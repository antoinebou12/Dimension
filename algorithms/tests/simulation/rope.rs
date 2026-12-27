//! A rope that feels itself.

use algorithms::simulation::rope::{Hand, Rope, loose_knot};

const FRAME: f64 = 1.0 / 60.0;

fn straight(count: usize, piece: f64) -> Vec<[f64; 3]> {
    (0..count).map(|i| [piece * i as f64, 0.0, 0.0]).collect()
}

/// A loose knot with a hand on each end that pulls to the side.
fn pulled_knot(self_collision: bool, strength: f64) -> Rope {
    let mut rope = Rope::new(loose_knot(0.02, 0.1, 0.012, 0.3), 0.01, 0.2);
    rope.self_collision = self_collision;
    rope.gravity = [0.0; 3];
    rope.drag = 1.0;
    let last = rope.points.len() - 1;
    rope.hands = [(0, -9.0), (last, 9.0)]
        .map(|(point, x)| Hand {
            point,
            target: [x, 0.0, 0.0],
            strength,
        })
        .to_vec();
    rope
}

#[test]
fn a_knot_holds_only_when_the_rope_feels_itself() {
    let mut rope = pulled_knot(true, 3.0);
    rope.substeps = 40;
    let mut deepest: f64 = 0.0;
    for _ in 0..240 {
        rope.step(FRAME);
        deepest = deepest.max(rope.deepest_overlap());
    }
    let tight = rope.span() / rope.full_length();
    assert!((0.5..0.95).contains(&tight), "{tight}");
    assert!(deepest < 0.1 * rope.radius, "{deepest}");
    assert!(!rope.contacts.is_empty());

    let mut ghost = pulled_knot(false, 3.0);
    (0..240).for_each(|_| ghost.step(FRAME));
    let open = ghost.span() / ghost.full_length();
    assert!(open > 0.99, "{open}");
}

#[test]
fn the_loose_knot_starts_without_overlaps_and_even() {
    for (piece, radius) in [(0.02, 0.01), (0.015, 0.008)] {
        let rope = Rope::new(loose_knot(piece, 0.1, 1.2 * radius, 0.3), radius, 0.2);
        assert_eq!(rope.deepest_overlap(), 0.0);
        for pair in rope.points.windows(2) {
            let way: f64 = (0..3).map(|k| (pair[1][k] - pair[0][k]).powi(2)).sum();
            assert!((way.sqrt() - piece).abs() < 1e-9);
        }
        // Both tails lie at the same height, and the loop hangs below them.
        let (first, last) = (rope.points[0], rope.points[rope.points.len() - 1]);
        assert!((first[1] - last[1]).abs() < 0.02 && first[0] < -0.4 && last[0] > 0.4);
    }
}

#[test]
fn a_rope_that_falls_on_the_floor_piles_up() {
    let deepest = |self_collision| {
        let points = (0..120).map(|i| {
            let turn = 0.4 * f64::from(i);
            let height = 0.3 + 0.0195 * f64::from(i);
            [0.004 * turn.cos(), height, 0.004 * turn.sin()]
        });
        let mut rope = Rope::new(points.collect(), 0.01, 0.3);
        rope.self_collision = self_collision;
        rope.floor = Some(0.0);
        rope.stiffness = 5.0;
        rope.drag = 0.5;
        let mut deepest: f64 = 0.0;
        for _ in 0..120 {
            rope.step(FRAME);
            deepest = deepest.max(rope.deepest_overlap());
            assert!(rope.points.iter().all(|x| x[1] > 0.0099));
        }
        deepest
    };
    let (with, without) = (deepest(true), deepest(false));
    assert!(with < 0.005, "{with}");
    assert!(without > 0.015, "{without}");
}

#[test]
fn a_free_rope_keeps_its_momentum() {
    let mut rope = pulled_knot(true, 3.0);
    rope.stiffness = 3.0;
    (0..120).for_each(|_| rope.step(FRAME));
    rope.hands.clear();
    rope.drag = 0.0;
    // Friction would also twist the rope around itself, and points have no twist.
    rope.friction = 0.0;
    let momentum = |rope: &Rope| {
        let mut sum = [0.0; 6];
        for (x, v) in rope.points.iter().zip(&rope.velocities) {
            for k in 0..3 {
                let (i, j) = ((k + 1) % 3, (k + 2) % 3);
                sum[k] += v[k];
                sum[3 + k] += x[i] * v[j] - x[j] * v[i];
            }
        }
        sum
    };
    rope.velocities.iter_mut().for_each(|v| v[1] += 0.3);
    let start = momentum(&rope);
    (0..120).for_each(|_| rope.step(FRAME));
    for (now, before) in momentum(&rope).into_iter().zip(start) {
        let one_percent = 0.01 * 0.3 * rope.points.len() as f64;
        assert!((now - before).abs() < one_percent, "{now} {before}");
    }
}

#[test]
fn friction_stops_a_sliding_rope() {
    let mut rope = Rope::new(straight(20, 0.02), 0.01, 0.1);
    rope.floor = Some(-0.01);
    rope.friction = 0.4;
    rope.velocities.fill([0.0, 0.0, 1.5]);
    (0..120).for_each(|_| rope.step(FRAME));
    // v² / (2 μ g)
    let expected = 1.5 * 1.5 / (2.0 * 0.4 * 9.81);
    let way = rope.points[7][2];
    assert!((way / expected - 1.0).abs() < 0.05, "{way} {expected}");
}

#[test]
fn a_hand_lifts_only_what_it_is_strong_enough_for() {
    // The rope weighs 0.1 kg, so it needs 0.981 N.
    for (strength, lifts) in [(0.9, false), (1.1, true)] {
        let mut rope = Rope::new(straight(10, 0.02), 0.01, 0.1);
        rope.hands = vec![Hand {
            point: 0,
            target: [0.0, 1.0, 0.0],
            strength,
        }];
        rope.drag = 4.0;
        (0..300).for_each(|_| rope.step(FRAME));
        assert_eq!(rope.points[0][1] > 0.0, lifts, "{:?}", rope.points[0]);
    }
}

#[test]
fn only_pieces_far_along_the_rope_can_touch() {
    let mut rope = Rope::new(straight(12, 0.01), 0.01, 0.1);
    // Every piece is near the next ones, but the rope is straight and does not touch itself.
    assert!(!rope.near_pairs().is_empty());
    assert!(rope.are_neighbors([2, 5]) && !rope.are_neighbors([2, 8]));
    rope.step(FRAME);
    assert!(rope.contacts.is_empty());
}
