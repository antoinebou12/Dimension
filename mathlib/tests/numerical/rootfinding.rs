use mathlib::models::{GRAVITY, Orbit, Shot};
use mathlib::rootfinding::{
    RootStep, StepKind, bisection_steps, brackets, brent_steps, newton_steps, secant_steps,
};
use mathlib::{Formula, bisection, brent, newton_1d, secant};
use std::f64::consts::TAU;

const DOTTIE: f64 = 0.739_085_133_215_160_6; // cos(x) = x

#[test]
fn all_methods_find_known_roots() {
    let f = |x: f64| x.cos() - x;
    assert!((bisection(f, 0.0, 1.0, 1e-12).unwrap() - DOTTIE).abs() < 1e-12);
    assert!((newton_1d(f, |x| -x.sin() - 1.0, 1.0, 1e-14, 20).unwrap() - DOTTIE).abs() < 1e-14);
    assert!((secant(f, 0.0, 1.0, 1e-14, 20).x - DOTTIE).abs() < 1e-14);
    assert!((brent(f, 0.0, 1.0, 1e-14, 50).x - DOTTIE).abs() < 1e-14);
    // The root is an end of the bracket.
    assert_eq!(bisection(|x| x, 0.0, 1.0, 1e-9), Some(0.0));
}

#[test]
fn faster_methods_need_fewer_steps() {
    let f = |x: f64| x * x * x - 2.0 * x - 5.0;
    let slope = |x: f64| 3.0 * x * x - 2.0;
    let root = 2.094_551_481_542_326_5;
    let quiet = |_: RootStep| {};
    let runs = [
        newton_steps(f, slope, 3.0, 1e-13, 99, quiet),
        secant_steps(f, 2.0, 3.0, 1e-13, 99, quiet),
        brent_steps(f, 2.0, 3.0, 1e-13, 99, quiet),
        bisection_steps(f, 2.0, 3.0, 1e-13, 99, quiet),
    ];
    let steps = runs.each_ref().map(|run| run.iterations);
    assert!(
        runs.iter()
            .all(|run| run.converged && (run.x - root).abs() < 1e-12)
    );
    assert!(steps[0] <= 6 && steps[1] <= 8 && steps[2] <= 9, "{steps:?}");
    assert_eq!(steps[3], 44); // 2⁻⁴⁴ < 10⁻¹³
}

#[test]
fn brent_uses_curves_but_never_leaves_the_bracket() {
    let mut kinds = Vec::new();
    let seen = |step: RootStep| {
        assert!((-5.0..=5.0).contains(&step.x));
        kinds.push(step.kind);
    };
    let result = brent_steps(|x| x.exp() - 2.0, -5.0, 5.0, 1e-12, 99, seen);
    assert!(result.converged && (result.x - 2_f64.ln()).abs() < 1e-11);
    assert!(kinds.len() <= 12, "{kinds:?}");
    for kind in [StepKind::Middle, StepKind::Secant, StepKind::Parabola] {
        assert!(kinds.contains(&kind), "{kinds:?}");
    }
    // Flat on both sides: the secant method flies away, Brent's method does not.
    assert!((brent(|x| (x - 1.0).atan(), -1.0, 20.0, 1e-12, 99).x - 1.0).abs() < 1e-11);
    assert!(secant(|x| (x - 1.0).atan(), 10.0, 20.0, 1e-12, 99).x.abs() > 1e3);
}

#[test]
fn wrong_brackets_are_refused_and_good_ones_found() {
    assert_eq!(bisection(|x| x * x + 1.0, -1.0, 1.0, 1e-9), None);
    assert!(!brent(|x| x * x + 1.0, -1.0, 1.0, 1e-9, 99).converged);
    let found = brackets(f64::sin, 1.0, 10.0, 90);
    assert_eq!(found.len(), 3); // π, 2π and 3π
    // Roots right at the ends of a piece are found once.
    let ends = brackets(|x| x * (x - 1.0), 0.0, 3.0, 3);
    assert_eq!(ends, [[0.0, 1.0]]);
    assert_eq!(brackets(|x| x * (x - 2.0), 0.0, 3.0, 3).len(), 2);
}

#[test]
fn planets_and_basketballs() {
    // Halley's comet is fast near the Sun: after 1 % of its year it is already far around.
    let orbit = Orbit {
        eccentricity: 0.9671,
    };
    let angle = brent(|e| orbit.miss(0.01 * TAU, e), 0.0, TAU, 1e-13, 99).x;
    assert!((angle - orbit.eccentricity * angle.sin() - 0.01 * TAU).abs() < 1e-12);
    assert!(angle > 0.6);

    // Without air, a throw at 45° falls back to the height of the hand after v²/g.
    let shot = Shot {
        speed: 9.0,
        distance: 81.0 / GRAVITY,
        rise: 0.0,
        drag: 0.0,
    };
    assert!(shot.miss(45_f64.to_radians()).abs() < 1e-9);
    assert!(
        Shot {
            drag: 0.022,
            ..shot
        }
        .miss(45_f64.to_radians())
            < -0.3
    );
    // A free throw has a flat and a high solution, but with drag none at 7.4 m/s. If it is too
    // steep, the ball never gets as far as the ring.
    let solutions = |speed| {
        let shot = Shot {
            speed,
            distance: 4.19,
            rise: 0.95,
            drag: 0.022,
        };
        assert!(shot.miss(82_f64.to_radians()).is_nan());
        brackets(
            |degrees: f64| shot.miss(degrees.to_radians()),
            20.0,
            75.0,
            55,
        )
    };
    assert_eq!(solutions(7.4).len(), 0);
    let both = solutions(7.8);
    assert_eq!(both.len(), 2);
    assert!((both[0][0] - 40.0).abs() < 1.5 && (both[1][0] - 60.0).abs() < 1.5);
}

#[test]
fn formulas_know_their_slope() {
    let f = Formula::parse("x^3 - 2x - 5").unwrap();
    assert_eq!((f.value(2.0), f.slope(2.0)), (-1.0, 10.0));
    let g = Formula::parse("exp(-x^2/2) * sin(pi x)").unwrap();
    let h = 1e-5;
    let nearby = (g.value(0.3 + h) - g.value(0.3 - h)) / (2.0 * h);
    assert!((g.slope(0.3) - nearby).abs() < 1e-8);
    let two = Formula::parse_with("-y + sin(t)", &["t", "y"]).unwrap();
    assert_eq!(two.value_at(&[0.0, 3.0]), -3.0);
    for wrong in ["", "x +", "(x", "foo(x)", "1..2", "x)"] {
        assert!(Formula::parse(wrong).is_err(), "{wrong}");
    }
}
