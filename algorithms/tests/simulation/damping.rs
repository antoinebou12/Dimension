use algorithms::simulation::damping::{Link, Motion, NeighborDamper, drag};
use algorithms::simulation::springs::{Method, SpringNet};
use algorithms::statistic::Pcg32;
use std::f64::consts::PI;

/// One vector for each mass.
type Vectors = Vec<[f64; 3]>;

fn random_vectors(random: &mut Pcg32, count: usize) -> Vectors {
    let number = |random: &mut Pcg32| 2.0 * random.unit() - 1.0;
    (0..count)
        .map(|_| [(); 3].map(|()| number(random)))
        .collect()
}

/// Masses from 0.5 kg to 5 kg at random places, and links of different strength between them.
fn tangle(seed: u64) -> (Vectors, Vectors, Vec<f64>, NeighborDamper) {
    let mut random = Pcg32::new(seed);
    let count = 30;
    let positions = random_vectors(&mut random, count);
    let velocities = random_vectors(&mut random, count);
    let inverse_masses = (0..count).map(|_| 0.2 + 1.8 * random.unit()).collect();
    let link = |random: &mut Pcg32| {
        let a = random.below(count as u32) as usize;
        let b = (a + 1 + random.below(count as u32 - 1) as usize) % count;
        Link {
            ends: [a, b],
            strength: 3.0 * random.unit(),
        }
    };
    let links = (0..90).map(|_| link(&mut random)).collect();
    let damper = NeighborDamper::new(links);
    (positions, velocities, inverse_masses, damper)
}

fn assert_near(a: [f64; 3], b: [f64; 3], tolerance: f64) {
    for k in 0..3 {
        assert!((a[k] - b[k]).abs() <= tolerance, "{a:?} and {b:?}");
    }
}

/// A sheet of jelly that flies to the right. A ripple of `waves` half waves runs along it.
fn sheet(waves: usize) -> SpringNet {
    let (columns, rows) = (24, 8);
    let mut net = SpringNet::grid(columns, rows, 0.04, 0.01, 20.0, 0.0);
    net.gravity = [0.0; 3];
    for (i, v) in net.velocities.iter_mut().enumerate() {
        let along = (i % columns) as f64 + 0.5;
        let ripple = (PI * waves as f64 * along / columns as f64).cos();
        *v = [0.5, 0.6 * ripple, 0.0];
    }
    net
}

fn motion(net: &SpringNet) -> Motion {
    Motion::of(&net.positions, &net.velocities, &net.inverse_masses)
}

#[test]
fn neighbors_keep_a_flight_and_drag_does_not() {
    let (positions, _, inverse_masses, mut damper) = tangle(1);
    let flight = [3.0, -2.0, 0.5];
    let mut velocities = vec![flight; positions.len()];
    let step = damper.step_limit(&inverse_masses);
    damper.even_out(&mut velocities, &inverse_masses, step);
    damper.even_out_lengths(&positions, &mut velocities, &inverse_masses, step);
    // Not even the last digit changes, because all differences are exactly zero.
    assert!(velocities.iter().all(|v| *v == flight));
    assert_eq!(damper.loss(&velocities), 0.0);

    drag(&mut velocities, 2.0, 0.5);
    let left = (-1.0_f64).exp();
    assert_near(velocities[7], flight.map(|v| v * left), 1e-15);
}

#[test]
fn drag_does_not_depend_on_the_number_of_steps() {
    let mut once = vec![[1.0, 2.0, -3.0]];
    let mut often = once.clone();
    drag(&mut once, 0.8, 1.0);
    for _ in 0..1000 {
        drag(&mut often, 0.8, 1e-3);
    }
    assert_near(once[0], often[0], 1e-13);
}

#[test]
fn what_one_neighbor_gets_the_other_one_loses() {
    for seed in 0..20 {
        let (positions, mut velocities, inverse_masses, mut damper) = tangle(seed);
        let step = damper.step_limit(&inverse_masses);
        let before = Motion::of(&positions, &velocities, &inverse_masses);
        damper.even_out(&mut velocities, &inverse_masses, step);
        let after = Motion::of(&positions, &velocities, &inverse_masses);
        assert_near(before.velocity, after.velocity, 1e-14);

        // Along the line between two neighbors, there is no lever either.
        damper.even_out_lengths(&positions, &mut velocities, &inverse_masses, step);
        let last = Motion::of(&positions, &velocities, &inverse_masses);
        assert_near(after.velocity, last.velocity, 1e-14);
        assert_near(after.spin, last.spin, 1e-13);
        assert!(after.wobble > last.wobble);
    }
}

#[test]
fn a_pass_never_adds_energy_up_to_the_limit() {
    for seed in 0..200 {
        let (positions, start, inverse_masses, mut damper) = tangle(seed);
        for part in [0.1, 0.5, 1.0] {
            let step = part * damper.step_limit(&inverse_masses);
            let mut both = [start.clone(), start.clone()];
            let mut energy = [f64::INFINITY; 2];
            for _ in 0..30 {
                damper.even_out(&mut both[0], &inverse_masses, step);
                damper.even_out_lengths(&positions, &mut both[1], &inverse_masses, step);
                for (velocities, before) in both.iter().zip(&mut energy) {
                    let after = Motion::of(&positions, velocities, &inverse_masses).wobble;
                    assert!(
                        after <= *before * (1.0 + 1e-14),
                        "{before} J, then {after} J"
                    );
                    *before = after;
                }
            }
        }
    }
}

#[test]
fn the_limit_is_as_long_as_it_can_be() {
    // Two equal masses that fly apart are the fastest pattern that exists.
    let mut damper = NeighborDamper::new(vec![Link {
        ends: [0, 1],
        strength: 4.0,
    }]);
    let inverse_masses = [0.5; 2];
    let limit = damper.step_limit(&inverse_masses);
    assert_eq!(limit, 0.5);
    for (part, left) in [(0.5, 0.0), (1.0, -1.0), (1.1, -1.2)] {
        let mut velocities = [[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0]];
        damper.even_out(&mut velocities, &inverse_masses, part * limit);
        assert!((velocities[0][0] - left).abs() < 1e-15);
    }
    assert_eq!(NeighborDamper::default().step_limit(&[1.0]), f64::INFINITY);
}

#[test]
fn short_ripples_on_a_chain_fade_as_fast_as_the_formula_says() {
    let (count, mass, strength, step) = (16, 0.5, 2.0, 0.05);
    let link = |i| Link {
        ends: [i, i + 1],
        strength,
    };
    let mut damper = NeighborDamper::new((0..count - 1).map(link).collect());
    let inverse_masses = vec![1.0 / mass; count];
    let mut last = 1.0;
    for waves in 1..count {
        // These cosines are the eigenvectors of the Laplacian of a chain with free ends.
        let turn = PI * waves as f64 / count as f64;
        let ripple = |i: usize| (turn * (i as f64 + 0.5)).cos();
        let mut velocities: Vec<_> = (0..count).map(|i| [0.3, ripple(i), 0.0]).collect();
        for _ in 0..5 {
            damper.even_out(&mut velocities, &inverse_masses, step);
        }
        let left = (1.0 - step * strength / mass * (2.0 - 2.0 * turn.cos())).powi(5);
        for (i, v) in velocities.iter().enumerate() {
            assert_near(*v, [0.3, left * ripple(i), 0.0], 1e-14);
        }
        assert!(left < last, "a shorter ripple has to fade faster");
        last = left;
    }
}

#[test]
fn a_spin_gets_lost_unless_only_the_lengths_count() {
    let net = sheet(0);
    let spin = 2.5;
    let turning: Vec<_> = (net.positions.iter())
        .map(|x| [-spin * x[1], spin * x[0], 0.0])
        .collect();
    let (strength, step) = (0.05, 1e-3);
    let mut damper = NeighborDamper::along_springs(&net, strength);
    let at = |velocities: &[[f64; 3]]| Motion::of(&net.positions, velocities, &net.inverse_masses);
    let before = at(&turning);

    let mut velocities = turning.clone();
    damper.even_out(&mut velocities, &net.inverse_masses, step);
    // Neighbors at the distance d differ by spin × d, and this difference has the lever d.
    let squares: f64 = net.springs.iter().map(|s| s.rest * s.rest).sum();
    let after = at(&velocities);
    let lost = before.spin[2] - after.spin[2];
    assert!((lost - step * strength * spin * squares).abs() < 1e-15);
    assert!(lost > 0.0);

    let mut velocities = turning.clone();
    damper.even_out_lengths(&net.positions, &mut velocities, &net.inverse_masses, step);
    for (v, old) in velocities.iter().zip(&turning) {
        assert_near(*v, *old, 1e-15);
    }
}

#[test]
fn drag_can_take_as_much_out_of_the_wobble() {
    let net = sheet(4);
    let mut damper = NeighborDamper::along_springs(&net, 0.05);
    let before = motion(&net);
    let rate = damper.matching_drag(&net.velocities, &before);
    let step = 1e-6;
    let mut both = [net.velocities.clone(), net.velocities.clone()];
    damper.even_out(&mut both[0], &net.inverse_masses, step);
    drag(&mut both[1], rate, step);
    let [neighbors, honey] = both.map(|v| {
        let after = Motion::of(&net.positions, &v, &net.inverse_masses);
        (before.wobble - after.wobble) / step
    });
    assert!((neighbors / damper.loss(&net.velocities) - 1.0).abs() < 1e-4);
    assert!((neighbors / honey - 1.0).abs() < 1e-4);
    // Without a wobble, there is nothing to match.
    let flight = Motion::default();
    assert_eq!(damper.matching_drag(&net.velocities, &flight), 0.0);
}

#[test]
fn a_sheet_calms_down_and_flies_on() {
    let step = 1.0 / 480.0;
    let seconds = 4.0;
    let start = sheet(4);
    assert!(step < start.step_limit());
    let mut damper = NeighborDamper::along_springs(&start, 0.05);
    assert!(step < damper.step_limit(&start.inverse_masses));
    let rate = damper.matching_drag(&start.velocities, &motion(&start));
    let [mut free, mut honey, mut calm] = [start.clone(), start.clone(), start.clone()];
    for _ in 0..(seconds / step) as usize {
        drag(&mut honey.velocities, rate, step);
        damper.even_out(&mut calm.velocities, &calm.inverse_masses, step);
        for net in [&mut free, &mut honey, &mut calm] {
            net.step(Method::SymplecticEuler, step);
        }
    }
    let [free_motion, honey_motion, calm_motion] = [&free, &honey, &calm].map(motion);
    // Without damping, the time step alone neither adds nor takes much energy.
    assert!((free.energy() / start.energy() - 1.0).abs() < 0.02);
    assert_near(free_motion.velocity, [0.5, 0.0, 0.0], 1e-12);
    assert_near(calm_motion.velocity, [0.5, 0.0, 0.0], 1e-12);
    let way = calm_motion.center[0] - motion(&start).center[0];
    assert!((way - 0.5 * seconds).abs() < 1e-12);
    let left = 0.5 * (-rate * seconds).exp();
    assert_near(honey_motion.velocity, [left, 0.0, 0.0], 1e-12);
    assert!(calm_motion.wobble < 0.01 * motion(&start).wobble);
    assert!(honey_motion.wobble < 0.01 * motion(&start).wobble);
}

#[test]
fn a_held_mass_stays_and_calms_its_neighbors() {
    let mut damper = NeighborDamper::new(vec![Link {
        ends: [0, 1],
        strength: 1.0,
    }]);
    let mut velocities = [[0.0; 3], [1.0, 0.0, 0.0]];
    for _ in 0..200 {
        damper.even_out(&mut velocities, &[0.0, 1.0], 0.1);
    }
    assert_eq!(velocities[0], [0.0; 3]);
    assert!(velocities[1][0].abs() < 1e-8);
    // Nothing can move, so there is nothing to measure.
    assert_eq!(
        Motion::of(&[[1.0; 3]], &[[1.0; 3]], &[0.0]),
        Motion::default()
    );
}
