use algorithms::mechanics::ccd::{
    Ball, Balls, TurningBox, Vec2, Way, advance_box, ball_wall_hit, point_edge_hit,
};
use algorithms::more_statistic::random::Pcg32;

fn distance(p: Vec2, [a, b]: [Vec2; 2]) -> f64 {
    let edge = [b[0] - a[0], b[1] - a[1]];
    let length = edge[0] * edge[0] + edge[1] * edge[1];
    let along = (((p[0] - a[0]) * edge[0] + (p[1] - a[1]) * edge[1]) / length).clamp(0.0, 1.0);
    (p[0] - a[0] - along * edge[0]).hypot(p[1] - a[1] - along * edge[1])
}

#[test]
fn hits_agree_with_a_search_in_tiny_steps() {
    let mut random = Pcg32::new(2);
    let (mut hits, mut misses) = (0, 0);
    for _ in 0..400 {
        let mut place = || [random.unit(), random.unit()];
        let mut way = || Way {
            from: place(),
            to: place(),
        };
        let (p, edge) = (way(), [way(), way()]);
        // The point changes the side of the line, while its foot is on the edge.
        let side = |t: f64| {
            let [p, a, b] = [p.at(t), edge[0].at(t), edge[1].at(t)];
            let area = (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
            (area, distance(p, [a, b]))
        };
        let steps = 4000;
        let found = (0..steps)
            .map(|i| f64::from(i) / f64::from(steps))
            .find(|&t| {
                let (a, b) = (side(t), side(t + 1.0 / f64::from(steps)));
                a.0 * b.0 <= 0.0 && a.1.min(b.1) < 2e-3
            });
        match (point_edge_hit(p, edge), found) {
            (Some(hit), Some(t)) => {
                assert!((hit.time - t).abs() < 1e-3, "{} and {t}", hit.time);
                assert!(side(hit.time).1 < 1e-9);
                hits += 1;
            }
            (None, None) => misses += 1,
            // The search in steps may see a close miss at the end of an edge.
            (None, Some(t)) => assert!(side(t).1 > 1e-7),
            (Some(hit), None) => panic!("only the equation found {hit:?}"),
        }
    }
    assert!(hits > 50 && misses > 50, "{hits} hits, {misses} misses");
}

#[test]
fn a_point_on_the_line_of_the_edge_hits_its_end() {
    let edge = [Way::still([2.0, 0.0]), Way::still([3.0, 0.0])];
    let hit = point_edge_hit(
        Way {
            from: [0.0, 0.0],
            to: [4.0, 0.0],
        },
        edge,
    )
    .expect("a hit");
    assert_eq!((hit.time, hit.along), (0.5, 0.0));
    let back = point_edge_hit(
        Way {
            from: [5.0, 0.0],
            to: [1.0, 0.0],
        },
        edge,
    )
    .expect("a hit");
    assert_eq!((back.time, back.along), (0.5, 1.0));
    assert_eq!(
        point_edge_hit(
            Way {
                from: [0.0, 0.0],
                to: [1.0, 0.0]
            },
            edge
        ),
        None
    );
    assert_eq!(
        point_edge_hit(Way::still([2.5, 0.0]), edge).map(|h| h.time),
        Some(0.0)
    );
}

#[test]
fn both_may_move() {
    // They come toward each other and meet in the middle.
    let point = Way {
        from: [0.0, 0.0],
        to: [2.0, 0.0],
    };
    let edge = [
        Way {
            from: [2.0, -1.0],
            to: [0.0, -1.0],
        },
        Way {
            from: [2.0, 1.0],
            to: [0.0, 1.0],
        },
    ];
    assert_eq!(point_edge_hit(point, edge).map(|h| h.time), Some(0.5));
    // The point runs away as fast as the edge follows.
    let away = Way {
        from: [-1.0, 0.0],
        to: [-3.0, 0.0],
    };
    assert_eq!(point_edge_hit(away, edge), None);
}

#[test]
fn a_ball_touches_with_its_rim() {
    let wall = [[1.0, -1.0], [1.0, 1.0]];
    let (time, normal) = ball_wall_hit(
        Way {
            from: [0.0, 0.0],
            to: [2.0, 0.0],
        },
        0.2,
        wall,
    )
    .expect("a hit");
    assert!((time - 0.4).abs() < 1e-12);
    assert_eq!(normal, [-1.0, 0.0]);
    // Over the end of the wall: only the rim touches the corner.
    let over = Way {
        from: [0.0, 1.1],
        to: [2.0, 1.1],
    };
    let (time, normal) = ball_wall_hit(over, 0.2, wall).expect("a hit");
    assert!((over.at(time)[0] - (1.0 - 0.03_f64.sqrt())).abs() < 1e-12);
    assert!(normal[1] > 0.0);
    assert_eq!(
        ball_wall_hit(
            Way {
                from: [0.0, 1.3],
                to: [2.0, 1.3]
            },
            0.2,
            wall
        ),
        None
    );
}

/// A square room of two meters with a wall in it, and balls that fly in all directions.
fn room(speed: f64) -> Balls {
    let c = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
    let walls = vec![
        [c[0], c[1]],
        [c[1], c[2]],
        [c[2], c[3]],
        [c[3], c[0]],
        [[0.0, -0.4], [0.3, 0.5]],
    ];
    let ball = |i: u32| {
        let (sin, cos) = (2.4 * f64::from(i)).sin_cos();
        Ball {
            at: [-0.5, 0.1 * f64::from(i % 5)],
            speed: [speed * cos, speed * sin],
        }
    };
    Balls {
        balls: (0..20).map(ball).collect(),
        radius: 0.05,
        walls,
    }
}

#[test]
fn no_ball_ever_leaves_the_room_from_hit_to_hit() {
    for speed in [0.5, 30.0, 1e4] {
        let mut room = room(speed);
        let mut hits = 0;
        for _ in 0..2000 {
            hits += room.step_to_hits(1.0 / 60.0, 50);
            for ball in &room.balls {
                assert!(
                    room.walls
                        .iter()
                        .all(|&w| distance(ball.at, w) > 0.05 - 1e-9),
                    "{ball:?}"
                );
                assert!(ball.at[0].abs() < 1.0 && ball.at[1].abs() < 1.0, "{ball:?}");
                assert!((ball.speed[0].hypot(ball.speed[1]) / speed - 1.0).abs() < 1e-9);
            }
        }
        assert!(hits > 20);
    }
}

#[test]
fn slow_balls_are_safe_without_it_and_fast_ones_are_not() {
    let outside = |speed| {
        let mut room = room(speed);
        for _ in 0..600 {
            room.step_and_look(1.0 / 60.0);
        }
        room.balls
            .iter()
            .filter(|b| b.at[0].abs() > 1.1 || b.at[1].abs() > 1.1)
            .count()
    };
    assert_eq!(outside(1.0), 0);
    assert!(outside(30.0) > 15);
}

#[test]
fn a_turning_box_stops_right_in_front_of_the_wall() {
    for turn in [0.0, 1.0, -7.0, 40.0] {
        let shape = TurningBox {
            distance: 2.0,
            speed: 2.5,
            angle: 0.3,
            turn,
            half: [0.5, 0.1],
        };
        let jumps = advance_box(&shape, 1e-6, 10_000);
        let last = jumps.last().expect("at least one");
        assert!(
            last.distance > 0.0 && last.distance <= 1e-6,
            "{last:?} with {turn}"
        );
        // Nothing happened before, not even between two jumps.
        let first = (0..100_000)
            .map(|i| f64::from(i) * 1e-5)
            .find(|&t| shape.gap(t) <= 1e-6);
        assert!((first.expect("a hit") - last.time).abs() < 2e-5);
        assert!(jumps.windows(2).all(|w| w[1].time > w[0].time));
    }
}

#[test]
fn a_box_that_misses_ends_at_time_one() {
    let shape = TurningBox {
        distance: 2.0,
        speed: 0.5,
        angle: 0.0,
        turn: 2.0,
        half: [0.4, 0.2],
    };
    let last = *advance_box(&shape, 1e-6, 1000)
        .last()
        .expect("at least one");
    assert_eq!(last.time, 1.0);
    assert!(last.distance > 0.9);
}
