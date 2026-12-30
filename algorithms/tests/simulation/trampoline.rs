use algorithms::simulation::cloth::Cloth;
use algorithms::simulation::trampoline::{HeavyBall, separate, trampoline};

const FRAME: f32 = 1.0 / 60.0;
const RADIUS: f32 = 0.12;
const MASS: f32 = 0.25;

fn middle(cloth: &Cloth) -> f32 {
    cloth.positions[cloth.positions.len() / 2][1]
}

/// A ball at rest, 25 cm above the cloth.
fn ball_above(cloth: &Cloth, feels_cloth: bool) -> HeavyBall {
    HeavyBall {
        center: [0.0, middle(cloth) + RADIUS + 0.25, 0.0],
        velocity: [0.0; 3],
        radius: RADIUS,
        mass: MASS,
        feels_cloth,
    }
}

#[test]
fn a_contact_neither_makes_nor_loses_momentum() {
    // A loose sheet without gravity, and a ball that flies into it at an angle.
    let mut cloth = Cloth::sheet(9, 9, 0.05, 0.3);
    (cloth.gravity, cloth.air) = ([0.0; 3], 0.0);
    let mut ball = ball_above(&cloth, true);
    ball.velocity = [0.4, -2.0, 0.1];
    let momentum = |cloth: &Cloth, ball: &HeavyBall| {
        [0, 1, 2].map(|k| {
            let particles = cloth.velocities.iter().zip(&cloth.inverse_masses);
            ball.mass * ball.velocity[k] + particles.map(|(v, w)| v[k] / w).sum::<f32>()
        })
    };
    let before = momentum(&cloth, &ball);
    let pushed: f32 = (0..30)
        .map(|_| cloth.step_with_ball(&mut ball, FRAME)[1])
        .sum();
    let after = momentum(&cloth, &ball);
    assert!(pushed > 0.05, "{pushed}");
    for k in 0..3 {
        assert!((after[k] - before[k]).abs() < 1e-3, "{before:?} {after:?}");
    }

    // A pinned particle leaves the whole way to the ball, and a ball that feels nothing to the particle.
    let way = |weights| separate([0.0, -0.1, 0.0], [0.0; 3], 0.12, weights).unwrap();
    let close = |a: f32, b: f32| (a - b).abs() < 1e-6;
    let ([x, b], [y, c]) = (way([0.0, 4.0]), way([2000.0, 0.0]));
    assert!(close(x[1], 0.0) && close(b[1], 0.02));
    assert!(close(y[1], -0.02) && close(c[1], 0.0));
    assert_eq!(separate([0.0; 3], [0.0; 3], 0.12, [0.0, 0.0]), None);
}

#[test]
fn without_the_push_the_ball_falls_as_if_there_were_no_cloth() {
    let mut cloth = trampoline(21, 0.05, 0.4, 500.0);
    let rest = middle(&cloth);
    let mut ball = ball_above(&cloth, false);
    let start = ball.center[1];
    let time = 18.0 * FRAME;
    for _ in 0..18 {
        assert_eq!(cloth.step_with_ball(&mut ball, FRAME), [0.0; 3]);
    }
    let fallen = 0.5 * 9.81 * time * time;
    assert!((start - ball.center[1] - fallen).abs() < 0.002);
    assert!(middle(&cloth) < rest - 0.1); // the ball takes the cloth along
}

#[test]
fn the_cloth_throws_the_ball_back() {
    let mut cloth = trampoline(21, 0.05, 0.4, 500.0);
    let mut ball = ball_above(&cloth, true);
    let start = ball.center;
    let (mut pushed, mut lowest, mut rebound) = (0.0, f32::MAX, f32::MIN);
    for _ in 0..60 {
        pushed += cloth.step_with_ball(&mut ball, FRAME)[1];
        lowest = lowest.min(ball.center[1]);
        if lowest < start[1] - 0.26 {
            rebound = rebound.max(ball.center[1]);
        }
        // The surface of the ball never reaches the particles.
        for x in &cloth.positions {
            let d = [0, 1, 2].map(|k| x[k] - ball.center[k]);
            assert!((d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() > RADIUS);
        }
    }
    assert!(rebound - lowest > 0.15, "{lowest} {rebound}");
    // All of the momentum of the ball comes from its weight and from the cloth.
    let weight = MASS * 9.81 * 60.0 * FRAME;
    assert!((MASS * ball.velocity[1] - (pushed - weight)).abs() < 1e-3);
    // It falls on the middle, so it has no reason to leave it.
    assert!(ball.center[0].abs() < 0.002 && ball.center[2].abs() < 0.002);
}

#[test]
fn half_of_the_step_gives_almost_the_same_bounce() {
    let hung = trampoline(21, 0.05, 0.4, 500.0);
    let bounce = |substeps| {
        let mut cloth = hung.clone();
        cloth.substeps = substeps;
        let mut ball = ball_above(&cloth, true);
        let mut lowest = f32::MAX;
        let path: Vec<f32> = (0..45)
            .map(|_| {
                cloth.step_with_ball(&mut ball, FRAME);
                lowest = lowest.min(middle(&cloth));
                ball.center[1]
            })
            .collect();
        let top = path[25..].iter().copied().fold(f32::MIN, f32::max);
        (middle(&hung) - lowest, top)
    };
    let ((sag, top), (finer_sag, finer_top)) = (bounce(40), bounce(80));
    assert!((sag / finer_sag - 1.0).abs() < 0.03, "{sag} {finer_sag}");
    assert!((top - finer_top).abs() < 0.03, "{top} {finer_top}");
}
