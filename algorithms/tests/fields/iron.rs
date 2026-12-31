use algorithms::fields::iron::{Grain, SATURATION, magnetize};
use algorithms::fields::magnetic::PERMEABILITY;
use algorithms::fields::magnets::{dipole_field, dipole_force};
use std::f64::consts::PI;

/// Cubes of iron on a grid, those whose middle is inside.
fn cut(side: f64, reach: i32, inside: impl Fn([f64; 3]) -> bool) -> Vec<Grain> {
    let range = || (-reach..reach).map(|k| (f64::from(k) + 0.5) * side);
    let all = range().flat_map(|x| range().flat_map(move |y| range().map(move |z| [x, y, z])));
    all.filter(|p| inside(*p))
        .map(|p| Grain::new(p, side.powi(3)))
        .collect()
}

fn total(grains: &[Grain]) -> [f64; 3] {
    [0, 1, 2].map(|k| grains.iter().map(|g| g.moment[k]).sum())
}

#[test]
fn a_ball_of_grains_answers_like_a_ball() {
    let (radius, softness): (f64, f64) = (0.05, 50.0);
    let mut grains = cut(0.01, 5, |[x, y, z]| x * x + y * y + z * z < radius * radius);
    let count = grains.len();
    assert!(count > 400);
    let field = [0.0, 0.03, 0.04];
    let rounds = magnetize(&mut grains, &vec![field; count], softness, 60);
    assert!(rounds < 30, "{rounds} rounds");
    // The grains fill a little more or less than the ball, so its volume is theirs.
    let volume: f64 = grains.iter().map(|g| g.volume).sum();
    let answer = 3.0 * volume / PERMEABILITY * (softness - 1.0) / (softness + 2.0);
    for (found, field) in total(&grains).iter().zip(field) {
        assert!(
            (found - answer * field).abs() < 0.06 * answer * 0.05,
            "{found}"
        );
    }
}

#[test]
fn a_needle_gets_a_far_stronger_magnet_along_its_length() {
    let mut needle: Vec<Grain> = (0..20)
        .map(|k| Grain::new([0.0, 0.01 * f64::from(k), 0.0], 1e-6))
        .collect();
    let mut answer = |field: [f64; 3]| {
        magnetize(&mut needle, &[field; 20], 200.0, 60);
        total(&needle).iter().map(|m| m * m).sum::<f64>().sqrt()
    };
    let (along, across) = (answer([0.0, 1e-3, 0.0]), answer([1e-3, 0.0, 0.0]));
    assert!(along > 2.5 * across, "{along} {across}");
    // No field makes iron stronger than this.
    let most = SATURATION / PERMEABILITY * 20e-6;
    let strong = answer([0.0, 50.0, 0.0]);
    assert!((strong / most - 1.0).abs() < 1e-3);
}

/// A thick plate acts like a mirror: it pulls as another magnet would, as far behind its surface.
#[test]
fn a_plate_pulls_either_pole_almost_like_a_mirror() {
    let side = 0.05;
    let plate = cut(side, 8, |[_, y, _]| -0.2 < y && y < 0.0);
    for (height, share) in [(0.1, 0.6), (0.2, 0.55)] {
        for moment in [[0.0, 300.0, 0.0], [0.0, -300.0, 0.0], [300.0, 0.0, 0.0]] {
            let magnet = [0.0, height, 0.0];
            let from = |place: [f64; 3]| [0, 1, 2].map(|k| place[k] - magnet[k]);
            let outside: Vec<[f64; 3]> = plate
                .iter()
                .map(|g| dipole_field(moment, from(g.place), 0.0))
                .collect();
            let mut plate = plate.clone();
            magnetize(&mut plate, &outside, 100.0, 40);
            let mut force = [0.0; 3];
            for grain in &plate {
                let away = from(grain.place).map(|v| -v);
                let part = dipole_force(moment, grain.moment, away, 0.0);
                (0..3).for_each(|k| force[k] += part[k]);
            }
            let [x, y, z] = moment;
            let square = 2.0 * y * y + x * x + z * z;
            let mirror = 3.0 * PERMEABILITY * square / (4.0 * PI * (2.0 * height).powi(4));
            let found = -force[1] / mirror;
            assert!(share < found && found < 1.05, "{found} at {height} m");
            assert!(force[0].abs() + force[2].abs() < 1e-3 * mirror);
        }
    }
}
