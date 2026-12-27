use algorithms::simulation::springs::*;
use std::f64::consts::PI;

const METHODS: [Method; 4] = [
    Method::ExplicitEuler,
    Method::SymplecticEuler,
    Method::ImplicitEuler,
    Method::Xpbd,
];

/// The largest distance from the middle during many steps from a stretched start.
fn reach(spring: &Oscillator, method: Method, step: f64, steps: usize) -> f64 {
    let mut state = (1.0, 0.0);
    let mut largest: f64 = 0.0;
    for _ in 0..steps {
        state = spring.step(method, state.0, state.1, step);
        largest = largest.max(state.0.abs());
    }
    largest
}

fn spring(damping: f64) -> Oscillator {
    Oscillator {
        mass: 2.0,
        stiffness: 50.0,
        damping,
    }
}

#[test]
fn the_exact_solution_obeys_the_law_of_the_spring() {
    // Little damping, exactly enough to stop the swing, and more than that.
    for damping in [0.0, 1.0, 20.0, 60.0] {
        let s = spring(damping);
        let start = s.exact(0.3, -0.2, 0.0);
        assert!((start.0 - 0.3).abs() < 1e-15 && (start.1 + 0.2).abs() < 1e-15);
        let d = 1e-5;
        for time in [0.1, 0.7, 2.0] {
            let [before, now, after] = [-d, 0.0, d].map(|t| s.exact(0.3, -0.2, time + t));
            let speed = (after.0 - before.0) / (2.0 * d);
            let acceleration = (after.1 - before.1) / (2.0 * d);
            assert!((speed - now.1).abs() < 1e-7);
            let force = -s.stiffness * now.0 - s.damping * now.1;
            assert!((s.mass * acceleration - force).abs() < 1e-6);
        }
    }
    // Without damping, the spring is back after 2π / ω.
    let (place, speed) = spring(0.0).exact(1.0, 0.0, 2.0 * PI / 5.0);
    assert!((place - 1.0).abs() < 1e-12 && speed.abs() < 1e-12);
}

#[test]
fn small_steps_come_close_to_the_exact_solution() {
    let s = spring(1.0);
    for method in METHODS {
        let error = |steps: usize| {
            let step = 1.0 / steps as f64;
            let mut state = (1.0, 0.0);
            for _ in 0..steps {
                state = s.step(method, state.0, state.1, step);
            }
            (state.0 - s.exact(1.0, 0.0, 1.0).0).abs()
        };
        // Ten times as many steps give a tenth of the error.
        let ratio = error(1_000) / error(10_000);
        assert!((9.0..11.0).contains(&ratio), "{method:?} {ratio}");
        assert!(error(10_000) < 1e-3, "{method:?}");
    }
}

#[test]
fn the_step_limit_separates_calm_from_exploding() {
    for damping in [0.0, 1.0, 20.0, 60.0] {
        let s = spring(damping);
        for method in [Method::ExplicitEuler, Method::SymplecticEuler] {
            let limit = s.step_limit(method);
            if limit > 0.0 {
                let largest = reach(&s, method, 0.99 * limit, 2000);
                assert!(largest < 50.0, "{method:?} {damping} {largest}");
            }
            let largest = reach(&s, method, 1.02 * limit + 0.01, 20_000);
            assert!(largest > 1e6, "{method:?} {damping} {largest}");
        }
        for method in [Method::ImplicitEuler, Method::Xpbd] {
            assert!(reach(&s, method, 100.0, 100) <= 1.0);
        }
    }
    // The rule for one spring without damping.
    let limit = spring(0.0).step_limit(Method::SymplecticEuler);
    assert_eq!(limit, 2.0 / spring(0.0).frequency());
}

#[test]
fn for_one_spring_xpbd_is_implicit_euler() {
    let s = spring(3.0);
    let (mut a, mut b) = ((1.0, 0.5), (1.0, 0.5));
    for _ in 0..50 {
        a = s.step(Method::ImplicitEuler, a.0, a.1, 0.05);
        b = s.step(Method::Xpbd, b.0, b.1, 0.05);
        assert!((a.0 - b.0).abs() < 1e-12 && (a.1 - b.1).abs() < 1e-10);
    }
}

#[test]
fn a_net_with_one_spring_moves_like_the_oscillator() {
    let s = spring(1.5);
    for method in METHODS {
        let mut net = SpringNet::grid(2, 1, 1.0, s.mass, s.stiffness, s.damping);
        net.gravity = [0.0; 3];
        net.pin(0);
        net.positions[1][0] = 1.2;
        let mut state = (0.2, 0.0);
        for _ in 0..100 {
            net.step(method, 0.01);
            state = s.step(method, state.0, state.1, 0.01);
            assert!((net.positions[1][0] - 1.0 - state.0).abs() < 1e-9);
            assert!((net.velocities[1][0] - state.1).abs() < 1e-8);
        }
    }
}

#[test]
fn the_chain_hangs_down_by_the_weight_below_each_spring() {
    // Each spring carries all masses below it. n springs stretch by m g / k × (1 + 2 + … + n).
    let (mass, stiffness) = (0.1, 200.0);
    let expected = 1.0 + mass * 9.81 / stiffness * 55.0;
    for (method, step) in [
        (Method::SymplecticEuler, 0.002),
        (Method::ImplicitEuler, 0.05),
        (Method::Xpbd, 0.0005),
    ] {
        let mut chain = SpringNet::grid(11, 1, 0.1, mass, stiffness, 2.0);
        chain.pin(0);
        // Start straight down, and wait until it rests.
        for (i, x) in chain.positions.iter_mut().enumerate() {
            *x = [0.0, -0.1 * i as f64, 0.0];
        }
        for _ in 0..(60.0 / step) as usize {
            chain.step(method, step);
        }
        let end = -chain.positions[10][1];
        assert!((end - expected).abs() < 3e-3, "{method:?} {end} {expected}");
    }
}

#[test]
fn a_free_net_keeps_its_momentum() {
    for method in METHODS {
        let mut net = SpringNet::grid(5, 4, 0.1, 0.02, 80.0, 0.1);
        net.gravity = [0.0; 3];
        net.positions[7] = [0.25, 0.05, 0.1];
        net.velocities[3] = [1.0, 2.0, -0.5];
        for _ in 0..200 {
            net.step(method, 0.002);
        }
        let sum = |k: usize| net.velocities.iter().map(|v| v[k]).sum::<f64>();
        for (k, expected) in [1.0, 2.0, -0.5].into_iter().enumerate() {
            assert!((sum(k) - expected).abs() < 1e-8, "{method:?}");
        }
    }
}

#[test]
fn the_limit_of_a_net_is_right_and_implicit_euler_ignores_it() {
    let calm = |method, step: f64, damping| {
        let mut net = SpringNet::grid(6, 5, 0.1, 0.01, 400.0, damping);
        net.gravity = [0.0; 3];
        net.pin(0);
        net.positions[14][0] += 1e-3;
        let start = net.energy();
        for _ in 0..3000 {
            net.step(method, step);
            if net.energy() > 100.0 * start {
                return false;
            }
        }
        true
    };
    for damping in [0.0, 0.5] {
        let limit = SpringNet::grid(6, 5, 0.1, 0.01, 400.0, damping).step_limit();
        assert!(calm(Method::SymplecticEuler, 0.97 * limit, damping));
        assert!(!calm(Method::SymplecticEuler, 1.03 * limit, damping));
        assert!(calm(Method::ImplicitEuler, 20.0 * limit, damping));
        assert!(calm(Method::Xpbd, 20.0 * limit, damping));
    }
}

#[test]
fn small_nets_are_fine() {
    for method in METHODS {
        let mut nothing = SpringNet::new(Vec::new(), 1.0);
        nothing.step(method, 0.01);
        // One mass without a spring falls.
        let mut one = SpringNet::new(vec![[0.0; 3]], 1.0);
        one.step(method, 0.1);
        assert!((one.velocities[0][1] + 0.981).abs() < 1e-9);
        // Two masses in the same place have no direction, but also no trouble.
        let mut same = SpringNet::new(vec![[0.0; 3]; 2], 1.0);
        same.connect(0, 1, 100.0, 1.0);
        same.step(method, 0.1);
        assert!(same.positions.iter().flatten().all(|x| x.is_finite()));
    }
    assert_eq!(
        SpringNet::new(vec![[0.0; 3]], 1.0).step_limit(),
        f64::INFINITY
    );
}

#[test]
fn a_block_has_a_spring_to_each_neighbor() {
    let [x, y, z] = [4, 3, 5];
    let block = SpringNet::block([x, y, z], 0.1, 0.01, 50.0, 0.1);
    let along = (x - 1) * y * z + x * (y - 1) * z + x * y * (z - 1);
    let across = 2 * ((x - 1) * (y - 1) * z + (x - 1) * y * (z - 1) + x * (y - 1) * (z - 1));
    let corners = 4 * (x - 1) * (y - 1) * (z - 1);
    assert_eq!(block.springs.len(), along + across + corners);
    let longest = block.springs.iter().map(|s| s.rest).fold(0.0, f64::max);
    assert!((longest - 0.1 * 3_f64.sqrt()).abs() < 1e-12);
}

#[test]
fn a_sliding_block_stops_after_the_distance_of_coulombs_law() {
    // Friction μ stops a block with the speed v after v² / (2 μ g).
    let mut block = SpringNet::block([4, 3, 4], 0.05, 0.01, 400.0, 0.5);
    block.floor = Some(-0.1);
    block.friction = 0.4;
    block.velocities.fill([1.0, 0.0, 0.0]);
    let middle = |net: &SpringNet| net.positions.iter().map(|x| x[0]).sum::<f64>() / 48.0;
    let start = middle(&block);
    for _ in 0..2000 {
        block.step(Method::Xpbd, 1.0 / 1000.0);
    }
    let way = middle(&block) - start;
    assert!((way * 2.0 * 0.4 * 9.81 - 1.0).abs() < 0.05, "{way}");
    assert!(block.velocities.iter().flatten().all(|v| v.abs() < 0.01));
}

#[test]
fn the_lowest_springs_carry_the_weight_on_top_and_no_more() {
    // The floor has to hold the lowest masses during a step. If it only puts them back afterwards,
    // the springs carry 1.32 times the weight, and the cube never stops completely.
    let (side, mass) = (4, 0.002);
    let mut cube = SpringNet::block([side; 3], 0.05, mass, 400.0, 0.05);
    cube.floor = Some(-0.15);
    cube.friction = 0.6;
    for _ in 0..3840 {
        cube.step(Method::Xpbd, 1.0 / 1920.0);
    }
    assert!(cube.velocities.iter().flatten().all(|v| v.abs() < 1e-9));
    let row = |i: usize| i / side % side;
    let mut carried = 0.0;
    for spring in &cube.springs {
        let [a, b] = spring.ends;
        if row(a) != row(b) && row(a).max(row(b)) == side - 1 {
            let (a, b) = (cube.positions[a], cube.positions[b]);
            let way = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
            let length = way.iter().map(|d| d * d).sum::<f64>().sqrt();
            carried += spring.stiffness * (spring.rest - length) * way[1].abs() / length;
        }
    }
    let weight = 9.81 * mass * (side * side * (side - 1)) as f64;
    assert!((carried / weight - 1.0).abs() < 0.04, "{carried} {weight}");
}

#[test]
fn a_cube_on_the_floor_never_explodes() {
    // The softest and the stiffest springs of the page. A hand pulls one corner through the whole
    // room with 6 m/s, as fast as the page allows, and lets go again.
    for (stiffness, damping) in [(10.0, 0.0), (10.0, 0.2), (3000.0, 0.0), (3000.0, 0.2)] {
        let mut cube = SpringNet::block([5, 5, 5], 0.05, 0.002, stiffness, damping);
        cube.floor = Some(-0.6);
        cube.friction = 0.6;
        let inverse_mass = cube.inverse_masses[0];
        for frame in 0..180 {
            let held = frame % 60 >= 40;
            if held {
                cube.pin(0);
            } else {
                cube.inverse_masses[0] = inverse_mass;
            }
            let way = if frame % 120 < 60 {
                [0.05, 0.05, -0.05]
            } else {
                [-0.05, 0.0, 0.05]
            };
            for _ in 0..8 {
                if held {
                    for (x, d) in cube.positions[0].iter_mut().zip(way) {
                        *x += d / 8.0;
                    }
                }
                cube.step(Method::Xpbd, 1.0 / 480.0);
            }
            // The hand puts in about 200 J. A sweep in only one direction shakes the stiff cube
            // up to 3000 J.
            let energy = cube.energy();
            assert!(energy < 500.0, "{stiffness} {damping} {frame} {energy}");
            assert!(cube.positions.iter().all(|x| x[1] >= -0.6 - 1e-9));
        }
    }
}
