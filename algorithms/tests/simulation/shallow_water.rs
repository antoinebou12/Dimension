use algorithms::simulation::shallow_water::*;
use algorithms::statistic::Pcg32;

const G: f64 = 9.81;

fn channel(columns: usize, spacing: f64) -> Water {
    Water::new(vec![0.0; columns], columns, spacing).unwrap()
}

/// Rough ground with islands that stick out of a lake at height 0.
fn islands(columns: usize, rows: usize) -> Water {
    let mut random = Pcg32::new(9);
    let ground = (0..columns * rows).map(|_| 3.0 * random.unit() - 2.2);
    let mut water = Water::new(ground.collect(), columns, 1.0).unwrap();
    water.fill(0.0);
    water
}

fn fastest(water: &Water) -> f64 {
    let speeds = (0..water.depth.len()).map(|i| water.speed(i));
    speeds.map(|[u, v]| u.hypot(v)).fold(0.0, f64::max)
}

#[test]
fn a_calm_lake_with_islands_stays_calm() {
    for sharp in [false, true] {
        let mut water = islands(40, 30);
        water.sharp = sharp;
        let before = water.depth.clone();
        assert!(before.contains(&0.0));
        water.advance(20.0);
        assert!(fastest(&water) < 1e-12, "{}", fastest(&water));
        let most = |f: fn((&f64, &f64)) -> f64| {
            let pairs = before.iter().zip(&water.depth);
            pairs.map(f).fold(0.0, f64::max)
        };
        assert!(most(|(a, b)| (a - b).abs()) < 1e-12);
    }
}

#[test]
fn a_lake_starts_to_flow_if_the_ground_is_treated_naively() {
    // One hill deep under the water.
    let hill = |i: usize| (-(i as f64 - 50.0).powi(2) / 40.0).exp();
    let mut water = Water::new((0..100).map(hill).collect(), 100, 1.0).unwrap();
    water.fill(1.2);
    water.sharp = false;
    let mut naive = water.clone();
    naive.balanced = false;
    water.advance(30.0);
    naive.advance(30.0);
    assert!(fastest(&water) < 1e-12);
    assert!(fastest(&naive) > 0.02, "{}", fastest(&naive));
}

#[test]
fn no_water_is_lost_on_wild_ground() {
    let mut random = Pcg32::new(3);
    for sharp in [false, true] {
        let mut water = islands(30, 30);
        water.sharp = sharp;
        for cell in 0..water.depth.len() {
            water.depth[cell] = if random.unit() < 0.3 {
                4.0 * random.unit()
            } else {
                0.0
            };
        }
        let before = water.volume();
        for _ in 0..200 {
            water.step(water.step_limit());
            assert!(water.depth.iter().all(|h| *h >= 0.0 && h.is_finite()));
        }
        let error = (water.volume() / before - 1.0).abs();
        assert!(error < 1e-12, "{error}");
    }
}

/// Mean error of the depth after a dam broke in the middle of a channel of 100 m.
fn dam_error(columns: usize, right: f64, sharp: bool) -> f64 {
    let spacing = 100.0 / columns as f64;
    let mut water = channel(columns, spacing);
    water.sharp = sharp;
    water.depth.fill(right);
    water.depth[..columns / 2].fill(2.0);
    let time = 4.0;
    water.advance(time);
    let exact = DamBreak::new(2.0, right, G).unwrap();
    let place = |i: usize| ((i as f64 + 0.5) * spacing - 50.0) / time;
    let errors = (0..columns).map(|i| (water.depth[i] - exact.at(place(i))[0]).abs());
    errors.sum::<f64>() / columns as f64
}

#[test]
fn a_dam_break_gets_closer_to_the_exact_answer_with_more_cells() {
    for right in [0.0, 0.5] {
        for sharp in [false, true] {
            let [coarse, fine] = [100, 400].map(|n| dam_error(n, right, sharp));
            assert!(coarse < 0.05, "{coarse}");
            assert!(fine < 0.45 * coarse, "{coarse} and {fine}");
        }
        assert!(dam_error(200, right, true) < 0.5 * dam_error(200, right, false));
    }
}

#[test]
fn the_exact_dam_break_obeys_the_laws_at_its_front() {
    for right in [0.01, 0.3, 0.9] {
        let dam = DamBreak::new(1.0, right, G).unwrap();
        let ([h, u], s) = (dam.middle, dam.front);
        // Water and momentum that the front collects per second.
        assert!((h * u - s * (h - right)).abs() < 1e-9);
        let push = h * u * u + 0.5 * G * (h * h - right * right);
        assert!((push - s * h * u).abs() < 1e-9);
        // No jumps anywhere else.
        for place in [-G.sqrt(), u - (G * h).sqrt()] {
            let [a, b] = [-1e-9, 1e-9].map(|d| dam.at(place + d));
            assert!((a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6);
        }
    }
    assert!(DamBreak::new(1.0, 1.0, G).is_err());
    assert!(DamBreak::new(f64::NAN, 0.0, G).is_err());
}

#[test]
fn water_that_swings_in_a_bowl_follows_thackers_solution() {
    // In a bowl with the shape of a parabola, the surface stays a tilted plane that swings, and the
    // shore moves up and down without friction (Thacker, 1981).
    let (count, half, deep, swing) = (200, 2.0, 0.1, 0.5);
    let spacing = 2.0 * half / count as f64;
    let place = |i: usize| (i as f64 + 0.5) * spacing - half;
    let ground = (0..count).map(|i| deep * (place(i).powi(2) - 1.0));
    let mut water = Water::new(ground.collect(), count, spacing).unwrap();
    let omega = (2.0 * G * deep).sqrt();
    let exact = |i: usize, t: f64| {
        let middle = swing * (omega * t).cos();
        (deep * (1.0 - (place(i) - middle).powi(2))).max(0.0)
    };
    for (i, depth) in water.depth.iter_mut().enumerate() {
        *depth = exact(i, 0.0);
    }
    let period = std::f64::consts::TAU / omega;
    for part in [0.25, 0.5, 1.0, 2.0] {
        let mut now = water.clone();
        now.advance(part * period);
        let errors = (0..count).map(|i| (now.depth[i] - exact(i, part * period)).abs());
        let error = errors.sum::<f64>() / count as f64;
        assert!(error < 0.02 * deep, "{error} after {part}");
    }
}

#[test]
fn a_small_wave_has_the_speed_of_the_textbook() {
    let mut water = channel(400, 0.5);
    let hill = |i: usize| 1e-3 * (-((i as f64 - 100.0) / 8.0).powi(2)).exp();
    for i in 0..400 {
        water.depth[i] = 2.0 + hill(i);
        // Half of a hill at rest goes to each side. This one only goes to the right.
        water.flow[i][0] = (G * 2.0).sqrt() * hill(i);
    }
    water.advance(20.0);
    let top = (0..400).max_by(|a, b| water.depth[*a].total_cmp(&water.depth[*b]));
    let speed = (top.unwrap() as f64 - 100.0) * 0.5 / 20.0;
    assert!((speed / (G * 2.0).sqrt() - 1.0).abs() < 0.01, "{speed}");
}

#[test]
fn both_directions_are_the_same() {
    let (columns, rows) = (24, 17);
    let hill = |i: usize, j: usize| {
        let [x, z] = [i as f64 - 9.0, j as f64 - 6.0];
        0.8 * (-(x * x + z * z) / 20.0).exp()
    };
    let depth = |i: usize, j: usize| if i + 2 * j < 20 { 1.5 } else { 0.1 };
    let mut ground = Vec::new();
    let mut turned = Vec::new();
    for j in 0..rows {
        ground.extend((0..columns).map(|i| hill(i, j)));
    }
    for i in 0..columns {
        turned.extend((0..rows).map(|j| hill(i, j)));
    }
    let mut one = Water::new(ground, columns, 1.0).unwrap();
    let mut two = Water::new(turned, rows, 1.0).unwrap();
    for j in 0..rows {
        for i in 0..columns {
            one.depth[j * columns + i] = depth(i, j);
            two.depth[i * rows + j] = depth(i, j);
        }
    }
    one.roughness = 0.03;
    two.roughness = 0.03;
    one.advance(3.0);
    two.advance(3.0);
    for j in 0..rows {
        for i in 0..columns {
            let [a, b] = [j * columns + i, i * rows + j];
            assert!((one.depth[a] - two.depth[b]).abs() < 1e-12);
            assert!((one.flow[a][0] - two.flow[b][1]).abs() < 1e-12);
            assert!((one.flow[a][1] - two.flow[b][0]).abs() < 1e-12);
        }
    }
}

/// A river of 1 m²/s over a bump, after it has settled. The lake at its end has this level.
fn river(level: f64, bump: f64, roughness: f64) -> Water {
    let count = 250;
    let hill = |i: usize| {
        let x = (i as f64 + 0.5) * 0.1 - 10.0;
        (bump * (1.0 - x * x / 4.0)).max(0.0)
    };
    let mut water = Water::new((0..count).map(hill).collect(), count, 0.1).unwrap();
    water.roughness = roughness;
    water.sides[0] = Side::Inflow(1.0);
    water.sides[1] = Side::Lake(level);
    water.fill(level);
    water.advance(200.0);
    water
}

/// Height that the water would reach if all its speed became height.
fn head(water: &Water, i: usize) -> f64 {
    let [u, _] = water.speed(i);
    water.ground()[i] + water.depth[i] + u * u / (2.0 * G)
}

#[test]
fn a_calm_river_dips_over_a_bump_and_keeps_its_energy() {
    let water = river(1.2, 0.2, 0.0);
    // The same amount of water flows everywhere.
    for i in 5..245 {
        assert!((water.flow[i][0] - 1.0).abs() < 0.01, "{:?}", water.flow[i]);
        assert!(water.froude(i) < 1.0);
        assert!((head(&water, i) / head(&water, 230) - 1.0).abs() < 0.003);
    }
    let level = |i: usize| water.ground()[i] + water.depth[i];
    assert!(level(100) < level(20) - 0.01);
}

#[test]
fn a_fast_river_jumps_behind_the_bump() {
    let water = river(0.76, 0.4, 0.012);
    // Calm before the bump, as fast as its waves on the top, fast behind it, and calm again.
    assert!(water.froude(20) < 0.5);
    let line: Vec<_> = (90..200)
        .step_by(5)
        .map(|i| (i, water.depth[i], water.froude(i)))
        .collect();
    println!("jump {line:.2?}");
    let critical = (0..250).find(|i| water.froude(*i) >= 1.0).unwrap();
    assert!((97..105).contains(&critical), "{critical}");
    assert!(water.froude(115) > 1.5);
    assert!(water.froude(240) < 0.6);
    let jump = (100..240).find(|i| water.froude(*i) > 1.2 && water.froude(i + 4) < 1.0);
    let jump = jump.expect("a jump");
    let [before, after] = [jump - 3, jump + 6];
    assert_eq!(water.ground()[before], 0.0, "the jump is at {jump}");
    // Belanger's formula for the two depths. Water and momentum stay the same, but energy is lost.
    let f = water.froude(before);
    let ratio = 0.5 * ((1.0 + 8.0 * f * f).sqrt() - 1.0);
    let found = water.depth[after] / water.depth[before];
    println!("jump at {jump} from {f:.2}: {found:.3} and {ratio:.3}");
    assert!((found / ratio - 1.0).abs() < 0.04, "{found} and {ratio}");
    assert!(head(&water, after) < 0.95 * head(&water, before));
}

#[test]
fn friction_gives_the_speed_of_mannings_formula() {
    // A long slope of 1 %, where water of 1 m²/s finds its own depth.
    let (count, slope, roughness) = (200, 0.01, 0.03);
    let ground = (0..count).map(|i| slope * (count - i) as f64);
    let mut water = Water::new(ground.collect(), count, 1.0).unwrap();
    water.roughness = roughness;
    water.sides[0] = Side::Inflow(1.0);
    water.sides[1] = Side::Open;
    water.advance(300.0);
    let depth = (roughness / f64::sqrt(slope)).powf(0.6);
    assert!((water.depth[100] / depth - 1.0).abs() < 0.01);
    assert!((water.flow[100][0] - 1.0).abs() < 0.01);
}

#[test]
fn impossible_water_is_an_error() {
    assert!(Water::new(vec![], 1, 1.0).is_err());
    assert!(Water::new(vec![0.0; 5], 2, 1.0).is_err());
    assert!(Water::new(vec![0.0; 4], 0, 1.0).is_err());
    assert!(Water::new(vec![0.0; 4], 2, 0.0).is_err());
    assert!(Water::new(vec![f64::NAN; 4], 2, 1.0).is_err());
    // A single cell and dry ground do nothing.
    let mut one = Water::new(vec![0.0], 1, 1.0).unwrap();
    one.advance(1.0);
    one.fill(1.0);
    one.advance(1.0);
    assert_eq!(one.depth, [1.0]);
    assert!(one.set_ground(1, 0.0).is_err() && one.set_ground(0, f64::NAN).is_err());
    one.set_ground(0, 3.0).unwrap();
    assert_eq!((one.ground()[0], one.depth[0]), (3.0, 1.0));
}

#[test]
fn water_and_ground_can_change_around_a_place() {
    let mut water = Water::new(vec![0.0; 600], 30, 0.5).unwrap();
    water.pour([4.0, 5.0], 2.0, 7.0);
    assert!((water.volume() - 7.0).abs() < 1e-12);
    // Deepest at the place, and nothing outside of the radius.
    let place = |cell: usize| [cell % 30, cell / 30].map(|k| (k as f64 + 0.5) * 0.5);
    let deepest = (0..600).max_by(|&a, &b| water.depth[a].total_cmp(&water.depth[b]));
    let [x, z] = place(deepest.unwrap());
    assert!((x - 4.0).hypot(z - 5.0) < 0.5);
    for (cell, &depth) in water.depth.iter().enumerate() {
        let [x, z] = place(cell);
        assert_eq!(depth > 0.0, (x - 4.0).hypot(z - 5.0) < 2.0);
    }
    // At the border, less of the circle is on the map, but the volume stays right.
    water.pour([0.0, 0.0], 2.0, 3.0);
    assert!((water.volume() - 10.0).abs() < 1e-12);

    let changed = water.raise([10.0, 5.0], 1.5, -0.8).unwrap();
    assert!(changed.len() > 20 && changed.iter().all(|&cell| water.ground()[cell] < 0.0));
    let lowest = water.ground().iter().copied().fold(0.0, f64::min);
    assert!((-0.8..-0.7).contains(&lowest));
    assert!(water.raise([10.0, 5.0], 1.5, f64::NAN).is_err());
}

#[test]
fn the_surface_ends_at_the_ground() {
    const WET: f64 = 1e-3;
    // A beach that rises from −1 to 1.
    let ground = (0..200).map(|i| f64::from(i % 20) / 9.5 - 1.0);
    let mut water = Water::new(ground.collect(), 20, 1.0).unwrap();
    water.fill(0.0);
    for (cell, level) in water.levels(WET).into_iter().enumerate() {
        let ground = water.ground()[cell];
        if water.depth[cell] > WET {
            assert!(level.abs() < 1e-12);
        } else {
            assert!(level <= ground - WET);
            let beside = water.depth[cell - 1] > WET;
            assert!(!beside || level.abs() < 1e-12);
        }
    }
}
