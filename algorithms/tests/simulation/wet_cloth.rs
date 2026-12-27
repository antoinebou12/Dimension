use algorithms::simulation::cloth::{Ball, Cloth};
use algorithms::simulation::wet_cloth::WetCloth;

const FRAME: f32 = 1.0 / 60.0;

/// A sheet that hangs through, because its whole border is held a little too close together.
fn pocket(size: usize, spacing: f32, capacity: f32) -> WetCloth {
    let mut wet = WetCloth::new(Cloth::sheet(size, size, spacing, 0.4), 0.012);
    wet.capacity = capacity;
    wet.cloth.iterations = 3;
    wet.cloth.bend_compliance = 0.1;
    let half = 0.5 * spacing * (size - 1) as f32;
    for x in &mut wet.cloth.positions {
        let depth = (1.0 - (x[0] / half).powi(2)) * (1.0 - (x[2] / half).powi(2));
        *x = [0.8 * x[0], -0.5 * half * depth, 0.8 * x[2]];
    }
    for i in 0..size {
        for border in [i, i * size, i * size + size - 1, (size - 1) * size + i] {
            wet.cloth.pin(border);
        }
    }
    wet
}

fn all_water(wet: &WetCloth) -> f32 {
    wet.free_water() + wet.absorbed_water()
}

fn is_finite(wet: &WetCloth) -> bool {
    let all = |x: &Vec<[f32; 3]>| x.as_flattened().iter().all(|c| c.is_finite());
    all(&wet.cloth.positions) && all(&wet.cloth.velocities) && all(&wet.drops) && all(&wet.speeds)
}

#[test]
fn a_raincoat_lets_no_drop_through() {
    let mut coat = pocket(15, 0.02, 0.0);
    for i in 0..240 {
        if i < 30 {
            coat.pour([0.01, 0.1, 0.01], 0.03, 1.5, 4);
        }
        coat.step(FRAME);
    }
    let lowest = coat.cloth.positions.iter().map(|x| x[1]);
    let lowest = lowest.fold(f32::INFINITY, f32::min);
    assert!(lowest < -0.02, "the pocket hangs through");
    for x in &coat.drops {
        assert!(x[1] > lowest, "{x:?} is below {lowest}");
    }
    assert_eq!(coat.drops.len(), 120);
    assert_eq!(coat.absorbed_water(), 0.0);
}

#[test]
fn no_water_gets_lost_and_the_cloth_gets_heavier() {
    let mut towel = pocket(13, 0.025, 1.5);
    let dry = towel.cloth.mass();
    let most = towel.capacity * towel.dry_mass();
    let mut heaviest = 0.0_f32;
    for i in 0..400 {
        if i < 80 {
            towel.pour([0.02, 0.1, 0.01], 0.05, 1.0, 1);
        }
        towel.step(FRAME);
        heaviest = heaviest.max(towel.absorbed_water());
        let poured = (i + 1).min(80) as f32 * towel.drop_mass();
        assert!((all_water(&towel) / poured - 1.0).abs() < 1e-4);
    }
    // This is more water than the towel can hold. The low part gets full and lets water through, and
    // the high part stays a little drier.
    let below = |x: &&[f32; 3]| x[1] < -0.3;
    assert!(
        heaviest > 0.5 * most && heaviest < 1.1 * most,
        "{heaviest} kg, and the towel can hold {most} kg"
    );
    assert!(towel.drops.iter().filter(below).count() > 3);
    assert!(towel.water.iter().all(|w| *w >= 0.0));
    assert!(towel.cloth.mass() > 1.5 * dry);
    towel.dry();
    towel.step(FRAME);
    assert!((towel.cloth.mass() / dry - 1.0).abs() < 1e-4);
}

#[test]
fn a_full_cloth_that_hangs_drips_from_its_lower_end() {
    let mut cloth = Cloth::sheet(9, 13, 0.02, 0.4);
    for x in &mut cloth.positions {
        *x = [x[0], -x[2], 0.0];
    }
    (0..9).for_each(|i| cloth.pin(i));
    let mut towel = WetCloth::new(cloth, 0.012);
    (0..117).for_each(|i| towel.fill(i, 1.0));
    let start = all_water(&towel);
    for _ in 0..600 {
        towel.step(FRAME);
    }
    assert!(towel.drops.len() > 3);
    assert!((all_water(&towel) / start - 1.0).abs() < 1e-4);
    assert!(towel.filling(4) < towel.filling(112));
    // Down is where gravity pulls. Without it, nothing drips.
    towel.cloth.gravity = [0.0; 3];
    (0..117).for_each(|i| towel.fill(i, 1.5));
    let count = towel.drops.len();
    let before = towel.absorbed_water();
    towel.spread(FRAME);
    assert!((towel.absorbed_water() / before - 1.0).abs() < 1e-4);
    assert_eq!(towel.drops.len(), count);
}

#[test]
fn a_mesh_with_a_broken_triangle_and_pins_stays_finite() {
    // A fan of twelve triangles around one particle, one of them without an area.
    let mut places = vec![[0.0; 3]];
    places.extend((0..12).map(|i| {
        let angle = std::f32::consts::TAU * i as f32 / 12.0;
        [0.05 * angle.cos(), 0.0, 0.05 * angle.sin()]
    }));
    places.push(places[1]);
    let mut triangles: Vec<[u32; 3]> = (1..13).map(|i| [0, i % 12 + 1, i]).collect();
    triangles.push([1, 13, 0]);
    let mut cloth = Cloth::from_mesh(places, triangles, 0.4);
    (0..4).for_each(|i| cloth.pin(i));
    let mut wet = WetCloth::new(cloth, 0.012);
    (wet.spreading, wet.sinking) = (10.0, 10.0);
    wet.fill(0, 1.0);
    let start = all_water(&wet);
    wet.pour([0.0, 0.05, 0.0], 0.0, 1.0, 2);
    // Two drops at the same place, and one that has no speed.
    wet.drops[1] = wet.drops[0];
    for _ in 0..30 {
        wet.step(FRAME);
    }
    assert!(is_finite(&wet));
    assert!(wet.water.iter().all(|w| *w >= 0.0));
    let poured = 2.0 * wet.drop_mass();
    assert!((all_water(&wet) / (start + poured) - 1.0).abs() < 1e-4);
}

#[test]
fn water_and_cloth_share_their_momentum() {
    for capacity in [0.0, 3.0] {
        let mut cloth = Cloth::sheet(13, 13, 0.02, 0.4);
        cloth.gravity = [0.0; 3];
        cloth.air = 0.0;
        let mut wet = WetCloth::new(cloth, 0.012);
        wet.capacity = capacity;
        wet.pour([0.01, 0.05, 0.02], 0.03, 0.4, 40);
        wet.speeds.iter_mut().for_each(|v| v[0] = 0.2);
        let momentum = |wet: &WetCloth| {
            let cloth = wet.cloth.velocities.iter().zip(&wet.cloth.inverse_masses);
            let cloth = cloth.map(|(v, w)| v.map(|v| v / w));
            let drops = wet.speeds.iter().map(|v| v.map(|v| v * wet.drop_mass()));
            cloth
                .chain(drops)
                .fold([0.0; 3], |sum, p| [0, 1, 2].map(|k| sum[k] + p[k]))
        };
        let before = momentum(&wet);
        for _ in 0..60 {
            wet.step(FRAME);
        }
        let after = momentum(&wet);
        let size = 40.0 * wet.drop_mass();
        for k in 0..3 {
            let error = (after[k] - before[k]).abs() / size;
            assert!(error < 0.03, "{capacity}: {before:?} became {after:?}");
        }
        // The cloth moves because of the water.
        assert!(wet.cloth.positions[84][1] < -0.02);
    }
}

#[test]
fn water_spreads_like_the_exact_solution() {
    let length = 0.4;
    let mut strip = WetCloth::new(Cloth::sheet(41, 5, 0.01, 0.4), 0.01);
    strip.capacity = 2.0;
    strip.spreading = 4e-4;
    let wave = |x: f32| (std::f32::consts::PI * (x / length + 0.5)).cos();
    for i in 0..205 {
        strip.fill(i, 0.5 + 0.4 * wave(strip.cloth.positions[i][0]));
    }
    for _ in 0..4000 {
        strip.spread(1.0 / 400.0);
    }
    // A cosine keeps its shape, and gets lower by exp(-π² D t / L²).
    let rate = (std::f32::consts::PI / length).powi(2) * strip.spreading;
    let height = 0.4 * (-rate * 10.0).exp();
    for i in 82..123 {
        let exact = 0.5 + height * wave(strip.cloth.positions[i][0]);
        assert!((strip.filling(i) - exact).abs() < 0.005);
    }

    // In a strip that hangs, the water comes to rest with less and less of it higher up.
    for x in &mut strip.cloth.positions {
        *x = [0.0, x[0], x[2]];
    }
    strip.sinking = 4e-3;
    for _ in 0..20_000 {
        strip.spread(1.0 / 100.0);
    }
    let (low, high) = (strip.filling(82 + 5), strip.filling(82 + 15));
    let ratio = (-0.1 * strip.sinking / strip.spreading).exp();
    assert!((high / low / ratio - 1.0).abs() < 0.01, "{}", high / low);
}

#[test]
fn heavy_wet_cloth_falls_faster_through_air() {
    let fall = |share: f32| {
        let mut wet = WetCloth::new(Cloth::sheet(9, 9, 0.05, 0.4), 0.012);
        wet.cloth.air = 1.5;
        for i in 0..81 {
            wet.fill(i, share);
        }
        wet.spreading = 0.0;
        for _ in 0..30 {
            wet.step(FRAME);
        }
        let mass = 0.4 * (1.0 + 3.0 * share);
        // The air pushes in proportion to the speed, so the speed goes to m g / (air · area).
        let last = mass * 9.81 / 1.5;
        let exact = last * (1.0 - (-0.5 * 9.81 / last).exp());
        let speed = -wet.cloth.velocities[40][1];
        assert!((speed / exact - 1.0).abs() < 0.03, "{speed}, not {exact}");
        speed
    };
    assert!(fall(1.0) > 1.3 * fall(0.0));
}

#[test]
fn nothing_explodes_with_the_largest_values_of_the_page() {
    for (capacity, spreading, sinking, drag, substeps, frame) in [
        (0.0, 0.0, 0.0, 0.0, 6, FRAME),
        (8.0, 1.0, 1.0, 100.0, 6, FRAME),
        (0.5, 1.0, 0.0, 0.0, 4, FRAME),
        (8.0, 0.0, 1.0, 5.0, 2, 3.0 * FRAME),
    ] {
        let mut wet = pocket(9, 0.03, capacity);
        (wet.spreading, wet.sinking) = (spreading, sinking);
        (wet.drag, wet.substeps, wet.floor) = (drag, substeps, -0.3);
        wet.seeping = drag;
        wet.walls = 0.2;
        wet.cloth.floor = Some(-0.3);
        wet.cloth.ball = Some(Ball {
            center: [0.0, -0.1, 0.0],
            radius: 0.06,
        });
        for i in 0..150 {
            if i < 30 {
                wet.pour([0.0, 0.1, 0.0], 0.02, 5.0, 6);
            }
            // The hand jumps from one end of the picture to the other.
            if i % 50 < 35 {
                let side = if i % 7 < 3 { 1.0 } else { -1.0 };
                wet.grab(40, 0.05, [side, side, -side]);
            } else {
                wet.release();
            }
            wet.step(frame);
        }
        assert!(is_finite(&wet));
        assert!(wet.water.iter().all(|w| *w >= 0.0));
        let poured = 180.0 * wet.drop_mass();
        assert!((all_water(&wet) / poured - 1.0).abs() < 1e-3);
        let fastest = wet.speeds.iter().chain(&wet.cloth.velocities);
        let fastest = fastest.flatten().fold(0.0_f32, |m, v| m.max(v.abs()));
        assert!(fastest < 12.0, "{fastest} m/s");
    }
}
