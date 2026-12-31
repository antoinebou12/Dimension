use algorithms::mechanics::fracture::crash::{Crash, Phase, block, pane, vase};
use algorithms::mechanics::fracture::modes::{Plate, Tip};
use algorithms::mechanics::fracture::patterns::Sheet;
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

#[test]
fn the_field_at_a_crack_is_in_balance_and_follows_hooke() {
    let tip = Tip {
        opening: 1.3e6,
        sliding: -0.7e6,
        tearing: 0.9e6,
        young: 70e9,
        poisson: 0.22,
    };
    let stress = |x: f64, y: f64| tip.stress(x.hypot(y), y.atan2(x));
    let shift = |x: f64, y: f64| tip.shift(x.hypot(y), y.atan2(x));
    let d = 1e-6;
    for (x, y) in [
        (0.01, 0.004),
        (-0.006, 0.009),
        (-0.012, -0.003),
        (0.002, -0.01),
    ] {
        let here = stress(x, y);
        let size = here.iter().fold(0.0_f64, |most, s| most.max(s.abs()));
        let along = |k: usize| (stress(x + d, y)[k] - stress(x - d, y)[k]) / (2.0 * d);
        let across = |k: usize| (stress(x, y + d)[k] - stress(x, y - d)[k]) / (2.0 * d);
        // No force is left at any place. The stresses are xx, yy, zz, xy, xz and yz.
        for force in [
            along(0) + across(3),
            along(3) + across(1),
            along(4) + across(5),
        ] {
            assert!(force.abs() < 1e-5 * size / 0.01, "{force}");
        }
        // The stretch of the material belongs to these stresses.
        let slope = |ahead: [f64; 3], behind: [f64; 3]| -> [f64; 3] {
            std::array::from_fn(|k| (ahead[k] - behind[k]) / (2.0 * d))
        };
        let dx = slope(shift(x + d, y), shift(x - d, y));
        let dy = slope(shift(x, y + d), shift(x, y - d));
        let shear = tip.young / (2.0 * (1.0 + tip.poisson));
        let [xx, yy, zz, xy, xz, yz] = here;
        let stretch = |own: f64, others: f64| (own - tip.poisson * others) / tip.young;
        for (found, wanted) in [
            (dx[0], stretch(xx, yy + zz)),
            (dy[1], stretch(yy, xx + zz)),
            (0.0, stretch(zz, xx + yy)),
            (dy[0] + dx[1], xy / shear),
            (dx[2], xz / shear),
            (dy[2], yz / shear),
        ] {
            assert!(
                (found - wanted).abs() < 1e-5 * size / shear,
                "{found}, not {wanted}"
            );
        }
    }
    // Nothing holds on to the open sides of the crack.
    for side in [1.0, -1.0] {
        let [_, yy, _, xy, _, yz] = tip.stress(0.01, side * std::f64::consts::PI);
        assert!(yy.abs() + xy.abs() + yz.abs() < 1e-6 * tip.opening);
    }
}

#[test]
fn a_crack_runs_when_it_sets_free_more_energy_than_it_costs() {
    let plate = Plate {
        stress: 50e6,
        young: 70e9,
        toughness: 8.0,
    };
    let length = plate.critical_length();
    // At 50 MPa, a scratch of a seventh of a millimeter is enough to break glass.
    assert!((1.3e-4..1.6e-4).contains(&length), "{length}");
    assert!((plate.strength(length) / plate.stress - 1.0).abs() < 1e-12);
    // There, the sum of both energies is at its highest.
    let sum = |length: f64| {
        let [cost, back] = plate.energies(length);
        cost - back
    };
    assert!(sum(length) > sum(0.9 * length) && sum(length) > sum(1.1 * length));
    // The stress intensity gives the same answer.
    let tip = Tip {
        opening: plate.stress * (std::f64::consts::PI * 0.5 * length).sqrt(),
        sliding: 0.0,
        tearing: 0.0,
        young: 70e9,
        poisson: 0.0,
    };
    assert!((tip.release() / plate.toughness - 1.0).abs() < 1e-12);
}

/// Breaks a sheet and returns the largest load that it needed.
fn break_sheet(sheet: &mut Sheet) -> f64 {
    let mut most = 0.0_f64;
    while let Some(load) = sheet.advance() {
        most = most.max(load);
    }
    most
}

#[test]
fn glass_cracks_like_a_star_wood_along_its_grain_and_a_wall_at_its_joints() {
    // The cracks of glass go to all sides, and at least one of them reaches the edge.
    let mut glass = Sheet::glass(30, 26, 3);
    break_sheet(&mut glass);
    let [wide, high] = glass.size();
    let mut sides = [false; 8];
    for spring in glass.broken() {
        let [x, y] = [
            spring.crack[0][0] - 0.5 * wide,
            spring.crack[0][1] - 0.5 * high,
        ];
        if x.hypot(y) > 5.0 {
            sides[((y.atan2(x) / std::f64::consts::TAU).rem_euclid(1.0) * 8.0) as usize % 8] = true;
        }
    }
    assert!(sides.iter().filter(|side| **side).count() >= 3, "{sides:?}");

    // Pulled along its grain, wood holds far more than pulled across it.
    let wood = |degrees: f64| {
        let mut wood = Sheet::wood(26, 22, degrees.to_radians(), 5);
        (break_sheet(&mut wood), wood)
    };
    let [along, _, across] = [0.0, 45.0, 90.0].map(|degrees| wood(degrees).0);
    assert!(along > 4.0 * across, "{along} and {across}");
    // At an angle, the crack follows the grain and not the shortest way, which is flat.
    let (_, tilted) = wood(60.0);
    let cracks: Vec<[f64; 2]> = tilted.broken().map(|spring| spring.crack[0]).collect();
    let mean =
        |of: &dyn Fn(&[f64; 2]) -> f64| cracks.iter().map(of).sum::<f64>() / cracks.len() as f64;
    let [x, y] = [mean(&|p| p[0]), mean(&|p| p[1])];
    let wide = mean(&|p| (p[0] - x).powi(2)) - mean(&|p| (p[1] - y).powi(2));
    let rises = (0.5 * (2.0 * mean(&|p| (p[0] - x) * (p[1] - y))).atan2(wide)).to_degrees();
    println!("wood: {along} along, {across} across, the crack rises by {rises} degrees");
    assert!((rises - 30.0).abs() < 12.0, "{rises}");

    // Weak mortar breaks, and with mortar that is as strong as the bricks the crack goes through them.
    let joints = |mortar: f64| {
        let mut wall = Sheet::bricks(32, 24, mortar, 2);
        break_sheet(&mut wall);
        let broken = wall.broken();
        let (joints, all) = broken.fold((0, 0), |(j, n), s| (j + i32::from(s.joint), n + 1));
        // The steps lead up to the top.
        let highest = wall.broken().map(|s| s.crack[0][1]).fold(0.0, f64::max);
        println!("mortar {mortar}: {joints} of {all} in joints, up to {highest}");
        assert!(highest > 0.75 * wall.size()[1], "{mortar}: {highest}");
        f64::from(joints) / f64::from(all)
    };
    let [weak, strong] = [0.15, 1.5].map(joints);
    assert!(weak > 0.9 && strong < 0.5, "{weak} and {strong}");
}
