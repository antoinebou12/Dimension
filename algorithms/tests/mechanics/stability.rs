use algorithms::mechanics::stability::*;
use algorithms::more_statistic::Pcg32;
use std::f64::consts::{FRAC_1_SQRT_2, PI, SQRT_2};

/// The longest step for one λ of the size 1 in the direction of `angle`, in degrees.
fn border(method: Method, angle: f64) -> f64 {
    let (sin, cos) = angle.to_radians().sin_cos();
    method.largest_step(&[[cos, if angle == 180.0 { 0.0 } else { sin }]])
}

#[test]
fn the_borders_are_the_ones_of_the_textbooks() {
    let along_real = |method| border(method, 180.0);
    let along_imaginary = |method: Method| method.largest_step(&[[0.0, 1.0]]);
    // Where |R| = 1 on the negative real axis. For RK4, this is the root of
    // 1 + z/2 + z²/6 + z³/24 = 0.
    assert!((along_real(Method::ExplicitEuler) - 2.0).abs() < 1e-9);
    assert!((along_real(Method::MidpointRule) - 2.0).abs() < 1e-9);
    let runge = along_real(Method::RungeKutta4);
    assert!((runge - 2.785_293_563).abs() < 1e-8, "{runge}");
    let root = 1.0 - runge / 2.0 + runge * runge / 6.0 - runge.powi(3) / 24.0;
    assert!(root.abs() < 1e-8);
    // On the imaginary axis are the springs without friction.
    assert_eq!(along_imaginary(Method::ExplicitEuler), 0.0);
    assert_eq!(along_imaginary(Method::MidpointRule), 0.0);
    assert!((along_imaginary(Method::RungeKutta4) - 2.0 * SQRT_2).abs() < 1e-9);
    assert!((along_imaginary(Method::SymplecticEuler) - 2.0).abs() < 1e-6);
    assert!((along_imaginary(Method::Leapfrog) - 2.0).abs() < 1e-6);
    // With damping, explicit Euler ends at a circle around −1, leapfrog at one around 0, and
    // symplectic Euler at |z|² = 4 + 4 Re z.
    for angle in 91..270 {
        let angle = f64::from(angle);
        let cos = angle.to_radians().cos();
        let euler = border(Method::ExplicitEuler, angle);
        assert!((euler + 2.0 * cos).abs() < 1e-9, "{angle}: {euler}");
        assert!((border(Method::Leapfrog, angle) - 2.0).abs() < 1e-6);
        let symplectic = 2.0 * cos + 2.0 * (cos * cos + 1.0).sqrt();
        let found = border(Method::SymplecticEuler, angle);
        assert!((found - symplectic).abs() < 1e-6, "{angle}: {found}");
        assert_eq!(border(Method::ImplicitEuler, angle), f64::INFINITY);
        assert_eq!(border(Method::TrapezoidalRule, angle), f64::INFINITY);
    }
}

#[test]
fn a_simulation_grows_exactly_when_the_region_says_so() {
    // The simulation knows nothing of the formulas. Its size after many steps gives the growth.
    let mut random = Pcg32::new(7);
    for method in Method::ALL {
        let (mut inside, mut outside) = (0, 0);
        for _ in 0..200 {
            let z = [4.0 * random.unit() - 3.9, 6.8 * random.unit() - 3.4];
            // λ = z / h with some step, and a spring with this λ.
            let step = 0.01 + 0.2 * random.unit();
            let mut spring = Spring::with_rate(z.map(|v| v / step));
            spring.mass = 0.5 + 3.0 * random.unit();
            spring.stiffness *= spring.mass;
            spring.damping *= spring.mass;
            let size = |s: [f64; 2]| (s[0] * z[0].hypot(z[1]) / step).hypot(s[1]);
            let mut state = [1.0, 0.3];
            let mut grown = -size(state).ln();
            let steps = 3000;
            for _ in 0..steps {
                state = method.step(&spring, state, step);
                // Back to the size 1, so that no number gets too large.
                let now = size(state);
                grown += now.ln();
                state = state.map(|v| v / now);
            }
            let measured = (grown / f64::from(steps)).exp();
            let growth = method.growth(z);
            assert!(
                (measured - growth).abs() < 5e-3 * growth.max(1.0),
                "{method:?} {z:?}: {measured} {growth}"
            );
            if (growth - 1.0).abs() > 6e-3 {
                assert_eq!(measured < 1.0, method.is_stable(z), "{method:?} {z:?}");
                *(if growth < 1.0 {
                    &mut inside
                } else {
                    &mut outside
                }) += 1;
            }
        }
        assert!(inside > 9, "{method:?} {inside} {outside}");
        assert!(outside > 0 || method == Method::ImplicitEuler);
    }
}

#[test]
fn small_steps_agree_with_the_exact_solution() {
    for damping in [0.0, 3.0, 20.0, 45.0] {
        let spring = Spring {
            mass: 1.0,
            stiffness: 100.0,
            damping,
        };
        for method in Method::ALL {
            let step = 1e-4;
            let mut state = [1.0, 0.0];
            for i in 1..=10_000 {
                state = method.step(&spring, state, step);
                let exact = spring.exact(f64::from(i) * step);
                assert!((state[0] - exact).abs() < 6e-3, "{method:?} {damping} {i}");
            }
        }
        // Both rates solve λ² + c λ + k = 0.
        for [re, im] in spring.rates() {
            let real = re * re - im * im + damping * re + 100.0;
            assert!(real.abs() + (2.0 * re * im + damping * im).abs() < 1e-10);
        }
    }
}

#[test]
fn a_longer_step_than_the_largest_explodes() {
    let spring = Spring {
        mass: 2.0,
        stiffness: 300.0,
        damping: 9.0,
    };
    for method in Method::ALL {
        let longest = method.largest_step(&spring.rates());
        if longest.is_infinite() {
            // Implicit methods stay calm for any step.
            let mut state = [1.0, 0.0];
            for _ in 0..100 {
                state = method.step(&spring, state, 1e3);
                assert!(state[0].abs() <= 1.0);
            }
            continue;
        }
        for (factor, calm) in [(0.97, true), (1.03, false)] {
            let mut state = [1.0, 0.0];
            for _ in 0..2000 {
                state = method.step(&spring, state, factor * longest);
            }
            assert_eq!(state[0].abs() < 0.1, calm, "{method:?} {state:?}");
        }
    }
}

/// A row of masses between two walls, with springs of the stiffness 1.
fn row(masses: usize) -> Net {
    let mut net = Net {
        inverse_masses: vec![1.0; masses + 2],
        links: (0..=masses).map(|i| (i, i + 1, 1.0)).collect(),
    };
    (net.inverse_masses[0], net.inverse_masses[masses + 1]) = (0.0, 0.0);
    net
}

fn largest(values: &[f64]) -> f64 {
    values.iter().fold(0.0, |m, v| m.max(v.abs()))
}

#[test]
fn a_row_of_masses_has_the_known_frequencies() {
    // ω = 2 sin(π j / 2(n + 1)) for n equal masses between two walls, and 0 for both walls.
    let squares = row(9).squares();
    assert!(squares[0].abs() < 1e-14 && squares[1].abs() < 1e-14);
    for (j, square) in squares[2..].iter().enumerate() {
        let exact = 2.0 * (PI * (j + 1) as f64 / 20.0).sin();
        assert!((square.sqrt() - exact).abs() < 1e-12, "{j} {square}");
    }
    // The estimate for ω² is 4, and the largest one here is 3.90.
    assert_eq!(row(9).bound(), 4.0);
}

#[test]
fn the_estimate_for_nets_is_safe_and_not_far_off() {
    let mut random = Pcg32::new(31);
    for _ in 0..30 {
        let count = 3 + random.below(8) as usize;
        let mut net = row(count);
        for inverse in &mut net.inverse_masses[1..=count] {
            *inverse = 0.2 + 3.0 * random.unit();
        }
        for _ in 0..count {
            let mut any = || random.below(count as u32 + 2) as usize;
            let (a, b) = (any(), any());
            if a != b {
                net.links.push((a, b, 100.0 * random.unit()));
            }
        }
        let most = largest(&net.squares());
        assert!(most <= net.bound() * (1.0 + 1e-12) && most > 0.4 * net.bound());

        // The net itself stays calm with a step below the largest, and explodes above it.
        let mut any: Vec<f64> = (0..count + 2).map(|_| random.unit() - 0.5).collect();
        (any[0], any[count + 1]) = (0.0, 0.0);
        let longest = Method::SymplecticEuler.largest_step(&net.swings());
        assert!((longest - 2.0 / most.sqrt()).abs() < 1e-5 * longest);
        for (factor, calm) in [(0.97, true), (1.03, false)] {
            let (mut places, mut speeds) = (any.clone(), vec![0.0; count + 2]);
            for _ in 0..1500 {
                net.swing(&mut places, &mut speeds, factor * longest);
                if largest(&places) > 1e6 {
                    break;
                }
            }
            assert_eq!(largest(&places) < 1e3, calm, "{factor}");
        }
        let longest = Method::ExplicitEuler.largest_step(&net.flows());
        assert!((longest - 2.0 / most).abs() < 1e-8 * longest);
        for (factor, calm) in [(0.99, true), (1.03, false)] {
            let (mut heat, mut before) = (any.clone(), any.clone());
            for _ in 0..3000 {
                net.flow(&mut heat, &mut before, factor * longest);
                if largest(&heat) > 1e6 {
                    break;
                }
            }
            assert_eq!(largest(&heat) <= 1.0, calm, "{factor}");
        }
    }
}

#[test]
fn small_implicit_steps_swallow_less_energy() {
    // A spring without friction, for the time in which ω t = 1. One long step of implicit Euler
    // keeps 71 % of the swing, and ten short ones keep 95 %.
    let after = |steps: i32| {
        let one = Method::ImplicitEuler.growth([0.0, 1.0 / f64::from(steps)]);
        one.powi(steps)
    };
    assert!((after(1) - FRAC_1_SQRT_2).abs() < 1e-12, "{}", after(1));
    assert!((after(10) - 0.9515).abs() < 1e-4, "{}", after(10));
}

#[test]
fn the_picture_and_strange_input_are_fine() {
    let picture = region(
        |z| Method::ExplicitEuler.growth(z),
        [50, 40],
        [-4.0, 1.0],
        [-2.0, 2.0],
    );
    assert_eq!(picture.len(), 2000);
    for (i, growth) in picture.iter().enumerate() {
        // A circle with the radius 1 around −1.
        let re = -4.0 + 0.1 * ((i % 50) as f64 + 0.5);
        let im = 2.0 - 0.1 * ((i / 50) as f64 + 0.5);
        assert_eq!(*growth <= 1.0, (re + 1.0).hypot(im) <= 1.0);
    }
    // Leapfrog divides by 0 at z = 1, which only means that the solution grows without limit.
    for method in Method::ALL {
        for z in [[1.0, 0.0], [2.0, 0.0], [0.0, 0.0], [1e9, 1e9], [-1e9, 3.0]] {
            assert!(method.growth(z) >= 0.0, "{method:?} {z:?}");
        }
        assert!(method.is_stable([0.0, 0.0]));
        assert_eq!(method.largest_step(&[]), f64::INFINITY);
    }
    assert_eq!(Net::default().bound(), 0.0);
    assert!(Net::default().squares().is_empty());
}
