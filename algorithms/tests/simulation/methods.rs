use algorithms::simulation::methods::constraints::Constraints;
use algorithms::simulation::methods::energy::{Ball, Energy};
use algorithms::simulation::methods::hybrid::Hybrid;
use algorithms::simulation::methods::points::Points;
use algorithms::simulation::methods::{Material, Method, Scene};

const JELLY: Material = Material {
    young: 4e6,
    poisson: 0.3,
    density: 1000.0,
};

/// All four methods, each with a step that is short enough for this scene.
fn all(scene: &Scene) -> [(&'static str, Box<dyn Method>, f64); 4] {
    let points = Points::new(scene);
    let hybrid = Hybrid::new(scene);
    let steps = [&points as &dyn Method, &hybrid].map(|method| method.longest_step().unwrap());
    [
        ("points", Box::new(points), steps[0]),
        ("hybrid", Box::new(hybrid), steps[1]),
        ("energy", Box::new(Energy::new(scene)), 1.0 / 240.0),
        ("constraints", Box::new(Constraints::new(scene)), 1e-4),
    ]
}

fn go(method: &mut dyn Method, time: f64, step: f64) {
    for _ in 0..(time / step).round() as usize {
        method.step(step);
    }
}

fn middle(points: &[[f64; 2]]) -> [f64; 2] {
    let sum = |k: usize| points.iter().map(|p| p[k]).sum::<f64>();
    [0, 1].map(|k| sum(k) / points.len() as f64)
}

/// How far the end of a beam hangs down, as a multiple of what the formula for beams says.
fn sag(scene: &Scene, method: &mut dyn Method, step: f64) -> f64 {
    go(method, 1.2, step);
    let high: f64 = 0.2;
    let stiffness = JELLY.young / (1.0 - JELLY.poisson.powi(2)) * high.powi(3) / 12.0;
    let expected = JELLY.density * high * scene.gravity / (8.0 * stiffness);
    let tip = scene.points.len() - 4;
    -method.points()[tip][1] / expected
}

fn beam() -> Scene {
    let mut scene = Scene::beam([1.0, 0.2], 6, JELLY);
    scene.drag = 12.0;
    scene
}

#[test]
fn all_methods_bend_a_beam_as_the_formula_says() {
    let scene = beam();
    for (name, mut method, step) in all(&scene) {
        let part = sag(&scene, &mut *method, step);
        assert!((part - 1.0).abs() < 0.13, "{name}: {part}");
    }
}

#[test]
fn constraints_look_too_soft_with_few_steps() {
    let scene = beam();
    let part = |steps: f64| {
        let mut method = Constraints::new(&scene);
        sag(&scene, &mut method, 1.0 / (60.0 * steps))
    };
    let [few, more] = [10.0, 40.0].map(part);
    assert!(few > 2.0 * more && more > 1.2, "{few} {more}");
}

#[test]
fn everything_falls_equally_fast() {
    let mut scene = Scene::two_blocks(0.2, 5, 0.0, JELLY);
    scene.gravity = 9.81;
    for (name, mut method, step) in all(&scene) {
        let start = middle(method.points());
        go(&mut *method, 0.3, step);
        let end = middle(method.points());
        let expected = 0.5 * 9.81 * 0.3f64.powi(2);
        // The first step of Euler falls a little too far.
        assert!((start[1] - end[1] - expected).abs() < 0.01, "{name}");
        assert!((start[0] - end[0]).abs() < 1e-9, "{name}");
    }
}

#[test]
fn only_a_shared_grid_lets_two_blocks_meet_without_more_code() {
    let soft = Material {
        young: 1e5,
        ..JELLY
    };
    let scene = Scene::two_blocks(0.3, 8, 1.0, soft);
    let half = scene.points.len() / 2;
    for (name, mut method, step) in all(&scene) {
        go(&mut *method, 0.5, step);
        let speed: f64 = method.velocities()[..half].iter().map(|v| v[0]).sum();
        let speed = speed / half as f64;
        if name == "hybrid" {
            assert!(speed < -0.6, "{speed}");
        } else {
            assert!((speed - 1.0).abs() < 1e-6, "{name}: {speed}");
        }
    }
}

#[test]
fn only_the_two_with_forces_explode_in_long_steps() {
    let scene = beam();
    let largest = |mut method: Box<dyn Method>| {
        go(&mut *method, 0.5, 1.0 / 60.0);
        let all = method.points().iter().flatten();
        all.fold(0.0f64, |most, x| {
            if x.is_finite() {
                most.max(x.abs())
            } else {
                f64::INFINITY
            }
        })
    };
    assert!(largest(Box::new(Points::new(&scene))) > 100.0);
    assert!(largest(Box::new(Energy::new(&scene))) < 1.1);
    assert!(largest(Box::new(Constraints::new(&scene))) < 1.6);
}

#[test]
fn stress_is_the_slope_of_the_energy() {
    let f = [[1.2, 0.3], [-0.1, 0.8]];
    let stress = JELLY.stress(f);
    for r in 0..2 {
        for c in 0..2 {
            let near = |step: f64| {
                let mut f = f;
                f[r][c] += step;
                JELLY.energy(f)
            };
            let slope = (near(1e-6) - near(-1e-6)) / 2e-6;
            assert!((slope - stress[r][c]).abs() < 1e-6 * JELLY.young);
        }
    }
    // A turn costs nothing.
    let (sine, cosine) = 0.7f64.sin_cos();
    assert!(JELLY.energy([[cosine, -sine], [sine, cosine]]) < 1e-6);
}

#[test]
fn the_ball_goes_to_the_lowest_cost() {
    let mut ball = Ball {
        height: 0.8,
        velocity: -1.0,
        mass: 2.0,
        stiffness: 300.0,
    };
    let cost = |height: f64| ball.cost(height, 0.1).iter().sum::<f64>();
    let before = ball;
    let mut next = before;
    next.step(0.1);
    let lowest = cost(next.height);
    assert!(lowest < cost(next.height + 1e-3) && lowest < cost(next.height - 1e-3));
    // That is implicit Euler: the force at the new place gives the new speed.
    let push = -before.stiffness * next.height * 0.1 / before.mass;
    assert!((next.velocity - before.velocity - push).abs() < 1e-12);
    // It never gains energy, even in long steps.
    let energy = |b: &Ball| b.mass * b.velocity.powi(2) + b.stiffness * b.height.powi(2);
    for _ in 0..20 {
        let last = energy(&ball);
        ball.step(0.1);
        assert!(energy(&ball) < last);
    }
}
