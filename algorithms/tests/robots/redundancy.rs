use algorithms::robots::chain::Chain;
use algorithms::robots::redundancy::{Holder, Wish};

fn holder() -> Holder {
    Holder::new(Chain::seven(), vec![0.4, 0.7, -0.3, -1.4, 0.2, 0.9, 0.1])
}

/// Runs for some seconds and returns the largest error of the hand, in meters and in radians.
fn run(arm: &mut Holder, seconds: f64) -> f64 {
    let dt = 1.0 / 240.0;
    let steps = (seconds / dt) as usize;
    let errors = (0..steps).flat_map(|_| arm.step(dt));
    errors.fold(0.0, f64::max)
}

#[test]
fn the_elbow_walks_on_its_circle_while_the_hand_stays() {
    let mut arm = holder();
    let circle = arm.elbow_circle().unwrap();
    let start = circle.angle(arm.chain.frames(&arm.positions)[3].place);
    for turn in [0.8, -0.9] {
        let goal = start + turn;
        arm.wish = Wish::Elbow(goal);
        let miss = run(&mut arm, 4.0);
        assert!(miss < 2e-3, "the hand moved by {miss}");
        let elbow = arm.chain.frames(&arm.positions)[3].place;
        let want = circle.point(goal);
        let far = elbow
            .iter()
            .zip(want)
            .map(|(a, b)| (a - b).powi(2))
            .sum::<f64>()
            .sqrt();
        assert!(far < 5e-3, "the elbow is {far} from its place");
    }
}

#[test]
fn the_free_motion_makes_room_for_a_ball() {
    let mut arm = holder();
    let elbow = arm.chain.frames(&arm.positions)[3].place;
    // The ball touches the elbow from one side.
    let ball = [elbow[0], elbow[1] - 0.12, elbow[2]];
    let before = arm.room(ball, 0.1);
    arm.wish = Wish::Away(ball, 0.1);
    let miss = run(&mut arm, 3.0);
    let after = arm.room(ball, 0.1);
    assert!(miss < 2e-3, "the hand moved by {miss}");
    assert!(before < 0.03 && after > 0.09, "{before} {after}");
}

#[test]
fn joints_leave_their_limits_without_the_hand() {
    let mut arm = holder();
    arm.wish = Wish::Elbow(arm.elbow_circle().unwrap().angle([0.0, -1.0, 0.0]));
    run(&mut arm, 3.0);
    let used = |arm: &Holder| {
        let joints = arm.positions.iter().zip(&arm.chain.links);
        joints
            .map(|(at, link)| (at / link.range[1]).powi(2))
            .sum::<f64>()
    };
    let before = used(&arm);
    arm.wish = Wish::Middle;
    let miss = run(&mut arm, 4.0);
    assert!(miss < 2e-3, "the hand moved by {miss}");
    assert!(used(&arm) < before, "{before} {}", used(&arm));
    let joints = arm.positions.iter().zip(&arm.chain.links);
    for (at, link) in joints {
        assert!(*at >= link.range[0] && *at <= link.range[1]);
    }
}
