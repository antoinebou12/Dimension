use algorithms::simulation::dfsph::Dfsph;
use algorithms::simulation::iisph::Iisph;
use algorithms::simulation::sph::{PlainSph, Water};
use algorithms::statistic::Pcg32;

const SPACING: f64 = 0.02;

/// Runs all three methods from the same start, and hands the water over after each step.
fn each_method(start: &Water, step: f64, steps: usize, mut look: impl FnMut(&str, usize, &Water)) {
    let mut plain = PlainSph {
        water: start.clone(),
        stiffness: 600.0,
    };
    let mut iisph = Iisph::new(start.clone());
    let mut dfsph = Dfsph::new(start.clone());
    for i in 1..=steps {
        plain.step(step);
        look("plain", i, &plain.water);
        iisph.step(step);
        look("iisph", i, &iisph.water);
        dfsph.step(step);
        look("dfsph", i, &dfsph.water);
    }
}

/// A block of water in the middle of a large box. It is squeezed, and its particles are shaken.
fn cloud() -> Water {
    let mut water = Water::new([2.0, 2.0], SPACING);
    water.gravity = [0.0; 2];
    water.fill([0.9, 0.9], [1.1, 1.1]);
    let mut random = Pcg32::new(5);
    let mut shake = |width: f64| width * (random.unit() - 0.5);
    for (x, v) in water.positions.iter_mut().zip(&mut water.velocities) {
        *x = x.map(|x| 1.0 + 0.9 * (x - 1.0) + shake(0.3 * SPACING));
        *v = [0.3 + shake(1.0), -0.2 + shake(1.0)];
    }
    water.look_around();
    water
}

fn dam() -> Water {
    let mut water = Water::new([1.2, 0.8], SPACING);
    water.fill([0.0, 0.0], [0.4, 0.6]);
    water
}

#[test]
fn the_density_changes_as_fast_as_the_speeds_say() {
    let mut water = cloud();
    let (before, rates) = (water.densities.clone(), water.squeezing());
    let time = 1e-6;
    for (x, v) in water.positions.iter_mut().zip(&water.velocities) {
        (0..2).for_each(|k| x[k] += time * v[k]);
    }
    water.look_around();
    for (i, rate) in rates.iter().enumerate() {
        let measured = (water.densities[i] - before[i]) / time;
        assert!(
            (measured - rate).abs() < 0.01 * (1.0 + rate.abs()),
            "{measured} {rate}"
        );
    }
}

#[test]
fn water_at_rest_keeps_its_density_and_carries_its_weight() {
    let mut water = Water::new([0.6, 0.6], SPACING);
    water.fill([0.0, 0.0], [0.6, 0.4]);
    each_method(&water, 1e-3, 1000, |name, i, water| {
        // Springs need to be squeezed to carry something: by g · depth / stiffness.
        let expected = if name == "plain" {
            9.81 * 0.2 / 600.0
        } else {
            0.0
        };
        if i == 1000 {
            let error = water.error();
            assert!((error - expected).abs() < 0.0011, "{name}: {error}");
            let height = water.positions.iter().map(|p| p[1]).sum::<f64>() / 600.0;
            assert!((height - 0.2).abs() < 0.005, "{name}: {height}");
        }
    });
    let mut iisph = Iisph::new(water);
    (0..500).for_each(|_| iisph.step(2e-3));
    let pressure = |depth: f64| {
        let all = iisph.water.positions.iter().zip(&iisph.pressures);
        let near = all.filter(|(x, _)| (0.4 - x[1] - depth).abs() < 0.03);
        let near: Vec<_> = near.map(|(_, p)| *p).collect();
        near.iter().sum::<f64>() / near.len() as f64
    };
    let grows = (pressure(0.3) - pressure(0.1)) / 0.2;
    assert!((grows / 9.81 - 1.0).abs() < 0.05, "{grows}");
}

#[test]
fn momentum_stays_without_gravity_and_walls() {
    let start = cloud();
    let momentum =
        |water: &Water| [0, 1].map(|k| water.velocities.iter().map(|v| v[k]).sum::<f64>());
    let before = momentum(&start);
    assert!(start.error() > 0.15);
    each_method(&start, 5e-4, 20, |name, i, water| {
        let now = momentum(water);
        let same = (0..2).all(|k| (now[k] - before[k]).abs() < 1e-9);
        assert!(same, "{name}: {before:?} {now:?}");
        assert!(i < 20 || water.error() < 0.002, "{name}: {}", water.error());
    });
}

#[test]
fn both_solvers_allow_longer_steps_than_plain_sph() {
    let start = dam();
    // The most energy and the largest error on the way, for each method.
    let worst = |step: f64| {
        let mut worst = [[0.0_f64; 2]; 3];
        each_method(&start, step, (0.8 / step) as usize, |name, _, water| {
            let names = ["plain", "iisph", "dfsph"];
            let [energy, error] = &mut worst[names.iter().position(|n| *n == name).unwrap()];
            *energy = energy.max(water.energy() / start.energy());
            *error = error.max(water.error());
        });
        worst
    };
    let calm = |[energy, error]: [f64; 2]| energy < 1.02 && error < 0.01;
    let [short, long] = [worst(1e-3), worst(5e-3)];
    assert!(short.into_iter().all(calm), "{short:?}");
    // Water cannot get more energy than it had at the start, unless the method explodes.
    assert!(
        long[0][0] > 10.0 && calm(long[1]) && calm(long[2]),
        "{long:?}"
    );
}

#[test]
fn the_second_solver_leaves_a_flow_that_squeezes_nothing() {
    let squeezing = |correct_flow: bool| {
        let mut dfsph = Dfsph::new(dam());
        dfsph.correct_flow = correct_flow;
        let mut sum = 0.0;
        for _ in 0..150 {
            dfsph.step(4e-3);
            let rates = dfsph.water.squeezing();
            sum += rates.iter().map(|r| r.max(0.0)).sum::<f64>() / rates.len() as f64;
        }
        sum / 150.0
    };
    let [with, without] = [true, false].map(squeezing);
    assert!(with < 0.3 * without, "{with} {without}");
}
