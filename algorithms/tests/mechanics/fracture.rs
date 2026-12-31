use algorithms::mechanics::fracture::crash::{Crash, Phase, block, pane, vase};
use algorithms::mechanics::fracture::pieces::{cells, seeds};
use algorithms::mechanics::fracture::testing::{Load, Machine};
use algorithms::mechanics::fracture::{Stuff, fracture_criterion};

const BAR: [f64; 3] = [0.08, 0.02, 0.01];

/// Runs a test until the bar is in two parts. Returns the largest force and the work of the machine.
fn break_bar(load: Load, notch: f64, stuff: Stuff) -> (f64, f64) {
    let mut machine = Machine::new(load, BAR, notch, 120, stuff, 5);
    let (mut peak, mut work) = (0.0_f64, 0.0);
    for _ in 0..2000 {
        let before = machine.way;
        machine.advance(20);
        work += machine.force * (machine.way - before);
        peak = peak.max(machine.force);
        if machine.solid.parts().iter().any(|&part| part > 0) {
            return (peak, work);
        }
    }
    panic!("the bar still holds after {} m", machine.way);
}

#[test]
fn sideways_shear_rotates_principal_crack_plane() {
    let tensile = fracture_criterion(100.0, 0.0, 80.0);
    assert!(tensile.will_fracture);
    assert!((tensile.crack_angle_deg.abs() - 90.0).abs() < 1e-6);

    let pure_shear = fracture_criterion(0.0, 60.0, 80.0);
    assert!(pure_shear.will_fracture, "sqrt(3)*60 > 80");
    assert!((pure_shear.crack_angle_deg.abs() - 45.0).abs() < 1e-6);
}

#[test]
fn the_pieces_fill_the_body_and_share_their_sides() {
    let (low, high) = ([-0.1, 0.0, -0.02], [0.1, 0.15, 0.03]);
    let pieces = cells(&seeds(120, low, high, 7, |_| 1.0), low, high, false);
    let volume: f64 = pieces.iter().map(|p| p.volume()).sum();
    assert!((volume / (0.2 * 0.15 * 0.05) - 1.0).abs() < 1e-9);
    for (i, piece) in pieces.iter().enumerate() {
        for other in piece.sides.iter().filter_map(|side| side.behind) {
            assert!(pieces[other].sides.iter().any(|s| s.behind == Some(i)));
        }
    }
}

#[test]
fn breaking_takes_energy_in_proportion_to_the_toughness_and_less_with_a_notch() {
    let (glass, ceramic) = (Stuff::glass(), Stuff::ceramic());
    let (force, work) = break_bar(Load::Pull, 0.0, glass);
    let (_, more) = break_bar(Load::Pull, 0.0, ceramic);
    let ratio = ceramic.toughness / glass.toughness;
    assert!((more / work / ratio - 1.0).abs() < 0.05, "{more} {work}");
    let (weaker, _) = break_bar(Load::Pull, 0.4, glass);
    assert!(weaker < 0.6 * force, "{weaker} {force}");
}

#[test]
fn metal_carries_its_yield_stress_and_no_more() {
    let metal = Stuff::metal();
    let mut machine = Machine::new(Load::Pull, BAR, 0.0, 50, metal, 5);
    let yields = metal.yield_stress / metal.young * BAR[0];
    let mut peak = 0.0_f64;
    while machine.way < 2.0 * yields {
        machine.advance(50);
        peak = peak.max(machine.force);
    }
    let formula = metal.yield_stress * BAR[1] * BAR[2];
    assert!((peak / formula - 1.0).abs() < 0.08, "{peak} {formula}");
    assert_eq!(machine.solid.broken(), 0);
}

#[test]
fn a_slow_ball_bounces_a_fast_one_breaks_and_no_energy_appears() {
    let (radius, mass) = (0.0125, 0.0638);
    let hit = |stuff: Stuff, speed: f64| {
        let mut crash = pane(stuff, 60, 3, Some([0.02, 0.24, 0.0]));
        crash.shoot([0.02, 0.24, 0.02], [0.0, 0.0, -speed], radius, mass);
        while crash.phase() != Phase::Hit && crash.ball.is_some_and(|(b, _)| b.position[1] > 0.1) {
            crash.advance(0.01, 1);
        }
        while crash.phase() == Phase::Hit {
            crash.advance(0.01, 200);
        }
        let e = crash.energies();
        assert!(e.lost() > -0.01 * e.before, "{e:?}");
        (crash.parts(), e)
    };
    let (parts, e) = hit(Stuff::ceramic(), 1.0);
    assert!(parts == 1 && e.cracks == 0.0);
    assert!(hit(Stuff::glass(), 1.0).0 > 1);
    let (parts, e) = hit(Stuff::glass(), 12.0);
    assert!(parts > 6 && e.cracks > 0.0);
    let (parts, e) = hit(Stuff::metal(), 12.0);
    assert!(parts == 1 && e.ball < 0.5 * e.before);
}

#[test]
fn all_parts_come_to_rest_on_the_floor() {
    let mut crash = block(Stuff::glass(), 40, 2, None);
    crash.shoot([0.0, 0.07, 0.12], [0.0, 0.0, -15.0], 0.0125, 0.0638);
    let mut time = 0.0;
    while crash.phase() != Phase::Still && time < 6.0 {
        time += crash.advance(0.01, 200);
    }
    assert!(crash.parts() > 3);
    let mass: f64 = crash.solid.bodies.iter().map(|b| b.mass()).sum();
    assert!((mass / (2500.0 * 0.12_f64.powi(3)) - 1.0).abs() < 1e-9);
    for (shape, body) in crash.solid.shapes.iter().zip(&crash.solid.bodies) {
        let lowest = shape.points.iter().map(|&p| body.to_world(p)[1]);
        assert!(lowest.fold(f64::MAX, f64::min) > -0.003);
        assert!(body.position[1] < 0.13);
    }
}

#[test]
fn the_shards_of_a_vase_lie_still() {
    let places = |crash: &Crash| -> Vec<_> {
        let bodies = crash.solid.bodies.iter();
        bodies.map(|b| b.position).collect()
    };
    let way = |a: [f64; 3], b: [f64; 3]| (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt();
    // How far a shard goes from 2 s to 3 s without getting anywhere, in mm.
    let shake = |seed| {
        let mut crash = vase(Stuff::glass(), 120, seed, Some([0.0, 0.12, 0.06]));
        crash.shoot([0.0, 0.12, 0.11], [0.0, 0.0, -14.0], 0.0125, 0.0638);
        let mut time = 0.0;
        while time < 2.0 {
            time += crash.advance(0.01, 200);
        }
        assert!(crash.parts() > 20);
        let start = places(&crash);
        let (mut last, mut path) = (start.clone(), 0.0);
        while time < 3.0 {
            time += crash.advance(0.01, 200);
            let next = places(&crash);
            path += last
                .iter()
                .zip(&next)
                .map(|(a, b)| way(*a, *b))
                .sum::<f64>();
            last = next;
        }
        let net: f64 = start.iter().zip(&last).map(|(a, b)| way(*a, *b)).sum();
        1000.0 * (path - net) / last.len() as f64
    };
    let shakes: Vec<_> = std::thread::scope(|scope| {
        let throws: Vec<_> = (0..4)
            .map(|seed| scope.spawn(move || shake(seed)))
            .collect();
        throws.into_iter().map(|t| t.join().unwrap()).collect()
    });
    let mean = shakes.iter().sum::<f64>() / 4.0;
    assert!(mean < 1.5, "{shakes:?}");
}
