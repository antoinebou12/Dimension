use algorithms::mechanics::restitution::{Ball, BounceMap, Room, heights, stops_after};
use algorithms::statistic::random::Pcg32;

const RADIUS: f64 = 0.1;

fn floor(restitution: f64) -> BounceMap {
    BounceMap::new([4.0, 4.0], [8, 8], |_, _| restitution)
}

fn close(a: f64, b: f64, by: f64) {
    assert!((a - b).abs() <= by, "{a} is not close to {b}");
}

/// A room with one ball that falls from `height` above the floor.
fn drop(map: BounceMap, height: f64, sideways: [f64; 2]) -> Room {
    let mut room = Room::new(map);
    let velocity = [sideways[0], 0.0, sideways[1]];
    room.balls
        .push(Ball::new([1.0, height + RADIUS, 2.0], velocity, RADIUS));
    room
}

#[test]
fn each_top_is_the_square_of_the_coefficient_lower() {
    for restitution in [0.3, 0.8, 0.95] {
        // The length of the steps does not matter.
        for step in [0.004, 0.3] {
            let mut room = drop(floor(restitution), 2.0, [0.0; 2]);
            while room.time() < 5.0 {
                room.step(step);
            }
            let tops = &room.balls[0].tops;
            assert!(tops.len() > 3);
            for (top, height) in tops.iter().zip(heights(2.0, restitution, tops.len())) {
                close(top[1] - RADIUS, height, 1e-9);
            }
        }
    }
}

#[test]
fn a_hit_takes_away_the_same_share_of_the_energy_and_the_flight_none() {
    let mut room = drop(floor(0.7), 1.5, [0.0; 2]);
    let mut last = room.energy();
    let mut hits = 0;
    while !room.balls[0].rests {
        room.step(1e-3);
        let now = room.energy();
        let more = room.balls[0].hits.len() - hits;
        // At the very end, there are several hits in one step, and the last bit of energy is lost.
        if last > 1e-3 {
            close(now, last * 0.49_f64.powi(more as i32), 1e-9);
        }
        hits += more;
        last = now;
    }
    assert!(hits > 10);
    assert_eq!(room.energy(), 0.0);
    // Infinitely many hits need a limited time.
    close(room.time(), stops_after(1.5, 0.7, room.gravity), 0.03);
}

#[test]
fn the_ball_asks_the_map_where_it_hits() {
    // Bouncy on the left, dull on the right.
    let map = BounceMap::new([4.0, 4.0], [40, 40], |x, _| if x < 2.0 { 0.9 } else { 0.4 });
    let mut room = drop(map.clone(), 1.0, [0.8, 0.1]);
    for _ in 0..200 {
        room.step(0.01);
    }
    let hits = &room.balls[0].hits;
    assert!(hits.iter().any(|hit| hit.restitution == 0.9));
    assert!(hits.iter().any(|hit| hit.restitution == 0.4));
    let mut height = 1.0;
    for hit in hits {
        assert_eq!(hit.restitution, map.at(hit.place[0], hit.place[1]));
        height *= hit.restitution * hit.restitution;
        // The last hit takes the rest, which is below a hundredth of a millimeter.
        close(hit.height, height, 1e-5);
    }
}

#[test]
fn walls_and_an_elastic_floor_keep_all_energy() {
    let mut random = Pcg32::new(4);
    let mut room = Room::new(floor(1.0));
    for i in 0..9 {
        let [x, z] = [(i % 3) as f64 + 1.0, (i / 3) as f64 + 1.0];
        let velocity = [0, 1, 2].map(|_| 4.0 * random.unit() - 2.0);
        room.balls.push(Ball::new([x, 1.0, z], velocity, RADIUS));
    }
    let before = room.energy();
    let mut met = false;
    for _ in 0..4000 {
        let sideways: Vec<_> = room.balls.iter().map(|b| b.velocity[0].abs()).collect();
        room.step(1.0 / 240.0);
        // Walls only turn a speed around, so any other change comes from another ball.
        met |= room
            .balls
            .iter()
            .zip(sideways)
            .any(|(b, v)| (b.velocity[0].abs() - v).abs() > 1e-9);
        for ball in &room.balls {
            assert!(ball.place[1] >= RADIUS - 1e-9);
            for k in [0, 2] {
                assert!((RADIUS - 1e-9..=4.0 - RADIUS + 1e-9).contains(&ball.place[k]));
            }
        }
    }
    assert!(met, "no two balls met");
    close(room.energy(), before, 1e-6 * before);

    // A ball that fills the way between two walls only moves in the other directions.
    for radius in [0.5, 0.8] {
        let mut narrow = Room::new(BounceMap::new([1.0, 4.0], [1, 1], |_, _| 1.0));
        let ball = Ball::new([0.5, 2.0, 2.0], [1.0, 0.0, 1.0], radius);
        narrow.balls.push(ball);
        narrow.step(0.5);
        assert_eq!(narrow.balls[0].place[0], 0.5);
        close(narrow.balls[0].place[2], 2.5, 1e-12);
    }
}
