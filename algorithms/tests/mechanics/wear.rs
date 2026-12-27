use algorithms::mechanics::wear::{
    Material, Rubbing, WearError, archard, energy_coefficient, energy_wear,
};

const SOFT: Material = Material {
    hardness: 300.0,
    coefficient: 2e-3,
    sticks: 0.6,
};
const HARD: Material = Material {
    hardness: 900.0,
    coefficient: 1e-3,
    sticks: 0.3,
};

/// The underside of a ball with a radius of `radius` mm.
fn ball(size: [usize; 2], cell: f64, radius: f64) -> Vec<f64> {
    let middle = size.map(|n| (n as f64 - 1.0) / 2.0);
    let squares = |i: usize| {
        let x = ((i % size[0]) as f64 - middle[0]) * cell;
        let z = ((i / size[0]) as f64 - middle[1]) * cell;
        x * x + z * z
    };
    (0..size[0] * size[1])
        .map(|i| squares(i) / (2.0 * radius))
        .collect()
}

fn close(a: f64, b: f64, relative: f64) {
    assert!(
        (a - b).abs() <= relative * b.abs().max(1e-12),
        "{a} is not {b}"
    );
}

#[test]
fn both_bodies_lose_what_archard_says() {
    let shape = ball([15, 15], 0.4, 12.0);
    let mut pair = Rubbing::new(&shape, [15, 15], [50, 21], 0.4, [SOFT, HARD]).unwrap();
    pair.set_load(25.0).unwrap();
    for turn in 0..200 {
        pair.slide_to([if turn % 2 == 0 { 35 } else { 0 }, turn % 7]);
    }
    let expected = |m: Material| archard(m.coefficient, 25.0, pair.way(), m.hardness);
    close(pair.block().lost, expected(SOFT), 1e-9);
    close(pair.plate().lost, expected(HARD), 1e-9);
    // The heights tell the same as the sums.
    let area = 0.4 * 0.4;
    close(
        pair.block().worn.iter().sum::<f64>() * area,
        pair.block().lost,
        1e-9,
    );
    close(
        pair.plate().worn.iter().sum::<f64>() * area,
        pair.plate().lost,
        1e-9,
    );
}

#[test]
fn the_pressure_carries_the_load() {
    let shape = ball([20, 20], 0.25, 8.0);
    let mut pair = Rubbing::new(&shape, [20, 20], [40, 20], 0.25, [SOFT, HARD]).unwrap();
    for load in [0.01, 3.0, 500.0] {
        pair.set_load(load).unwrap();
        close(pair.pressure().iter().sum::<f64>() * 0.0625, load, 1e-9);
    }
    // A light load on a ball touches a few cells in the middle, a heavy one touches many.
    let touching = |pair: &Rubbing| pair.pressure().iter().filter(|p| **p > 0.0).count();
    let many = touching(&pair);
    pair.set_load(0.01).unwrap();
    assert!(touching(&pair) < many / 2);
}

#[test]
fn nothing_gets_lost_and_films_stop_growing() {
    let mut pair = Rubbing::new(&[0.0; 36], [6, 6], [20, 8], 0.5, [SOFT, HARD]).unwrap();
    pair.set_load(40.0).unwrap();
    pair.set_hold(300.0).unwrap();
    let mut debris = 0.0;
    for turn in 0..400 {
        pair.slide_to([if turn % 2 == 0 { 14 } else { 0 }, 1]);
        assert!(pair.debris() >= debris - 1e-12, "dust does not come back");
        debris = pair.debris();
    }
    let [plate_limit, block_limit] = pair.film_limits();
    close(plate_limit, 0.6 * 2e-3 / 300.0 * 300.0, 1e-12);
    // The middle of the track was rubbed long enough.
    close(pair.plate().film[3 * 20 + 10], plate_limit, 1e-3);
    close(pair.block().film[14], block_limit, 1e-3);
    assert!(pair.plate().film.iter().all(|film| *film <= plate_limit));
    // Beside the track, nothing happened.
    assert_eq!(pair.plate().film[10], 0.0);
    assert_eq!(pair.plate().worn[10], 0.0);
}

#[test]
fn without_sticking_everything_is_dust() {
    let dry = [SOFT, HARD].map(|m| Material { sticks: 0.0, ..m });
    let mut pair = Rubbing::new(&[0.0; 9], [3, 3], [9, 3], 1.0, dry).unwrap();
    pair.slide_to([6, 0]);
    assert_eq!(pair.stuck(), [0.0, 0.0]);
    assert!(pair.debris() > 0.0);
    close(pair.debris(), pair.block().lost + pair.plate().lost, 1e-12);
}

#[test]
fn a_ball_gets_a_flat_spot() {
    let shape = ball([21, 21], 0.25, 6.0);
    let mut pair = Rubbing::new(&shape, [21, 21], [61, 21], 0.25, [SOFT, HARD]).unwrap();
    pair.set_load(20.0).unwrap();
    let touching = |pair: &Rubbing| pair.pressure().iter().filter(|p| **p > 0.0).count();
    let highest = |pair: &Rubbing| pair.pressure().iter().fold(0.0_f64, |a, b| a.max(*b));
    let (cells, pressure) = (touching(&pair), highest(&pair));
    for turn in 0..2000 {
        pair.slide_to([if turn % 2 == 0 { 40 } else { 0 }, 0]);
    }
    println!(
        "{cells} cells at {pressure}, later {} at {}, worn {}",
        touching(&pair),
        highest(&pair),
        pair.height()
    );
    // The same load on a larger area.
    assert!(touching(&pair) > cells);
    assert!(highest(&pair) < pressure / 2.0);
}

#[test]
fn a_cut_in_2d_is_a_slice_of_the_block_in_3d() {
    let row: Vec<f64> = ball([12, 1], 0.5, 9.0);
    let block: Vec<f64> = row.iter().copied().cycle().take(12 * 5).collect();
    let mut flat = Rubbing::new(&row, [12, 1], [30, 1], 0.5, [SOFT, HARD]).unwrap();
    let mut solid = Rubbing::new(&block, [12, 5], [30, 5], 0.5, [SOFT, HARD]).unwrap();
    flat.set_load(4.0).unwrap();
    solid.set_load(20.0).unwrap();
    for turn in 0..50 {
        for pair in [&mut flat, &mut solid] {
            pair.slide_to([if turn % 2 == 0 { 18 } else { 0 }, 0]);
        }
    }
    for (a, b) in flat.plate().worn.iter().zip(&solid.plate().worn[60..]) {
        close(*a, *b, 1e-9);
    }
}

#[test]
fn no_number_that_is_allowed_makes_it_explode() {
    let wild = Material {
        hardness: 1.0,
        coefficient: 1.0,
        sticks: 1.0,
    };
    let shape = ball([9, 9], 1.0, 3.0);
    let mut pair = Rubbing::new(&shape, [9, 9], [30, 15], 1.0, [wild, wild]).unwrap();
    pair.set_load(1e4).unwrap();
    pair.set_stiffness(1e9).unwrap();
    pair.set_hold(1e6).unwrap();
    for turn in 0..500 {
        pair.slide_to([(turn * 13) % 22, (turn * 5) % 7]);
        close(pair.pressure().iter().sum(), 1e4, 1e-6);
    }
    close(pair.block().lost, 1e4 * pair.way(), 1e-6);
    assert!(pair.block().worn.iter().all(|depth| depth.is_finite()));
    assert!(pair.debris() >= 0.0);
}

#[test]
fn the_block_stays_on_the_plate_and_goes_straight() {
    let mut pair = Rubbing::new(&[0.0; 4], [2, 2], [10, 6], 2.0, [SOFT, HARD]).unwrap();
    assert_eq!(pair.place(), [4, 2]);
    assert_eq!(pair.slide_to([0, 0]), 4);
    assert_eq!(pair.slide_to([usize::MAX, usize::MAX]), 8);
    assert_eq!(pair.place(), [8, 4]);
    // Two diagonal steps and two straight ones, then four diagonal and four straight ones.
    close(pair.way(), 2.0 * (6.0 * 2f64.sqrt() + 6.0), 1e-12);
    assert_eq!(pair.slide_to([8, 4]), 0);
}

#[test]
fn wrong_input_is_an_error() {
    let new = |shape: &[f64], size, plate, cell, material| {
        Rubbing::new(shape, size, plate, cell, [material, HARD]).map(|_| ())
    };
    assert_eq!(new(&[], [0, 0], [4, 4], 1.0, SOFT), Err(WearError::Size));
    assert_eq!(
        new(&[0.0; 3], [2, 2], [4, 4], 1.0, SOFT),
        Err(WearError::Size)
    );
    assert_eq!(
        new(&[0.0; 4], [2, 2], [4, 1], 1.0, SOFT),
        Err(WearError::TooLarge)
    );
    assert!(new(&[f64::NAN; 4], [2, 2], [4, 4], 1.0, SOFT).is_err());
    assert!(new(&[0.0; 4], [2, 2], [4, 4], 0.0, SOFT).is_err());
    let hardness = Material {
        hardness: 0.0,
        ..SOFT
    };
    assert!(new(&[0.0; 4], [2, 2], [4, 4], 1.0, hardness).is_err());
    let sticks = Material {
        sticks: 1.5,
        ..SOFT
    };
    assert!(new(&[0.0; 4], [2, 2], [4, 4], 1.0, sticks).is_err());
}

#[test]
fn both_laws_agree_only_at_the_reference() {
    // At a friction of 0.4, this body loses the same by both laws.
    let coefficient = energy_coefficient(SOFT.coefficient, SOFT.hardness, 0.4);
    for (load, way) in [(0.5, 10.0), (30.0, 1e7)] {
        let law = archard(SOFT.coefficient, load, way, SOFT.hardness);
        close(energy_wear(coefficient, 0.4, load, way), law, 1e-12);
        close(energy_wear(coefficient, 0.1, load, way), law / 4.0, 1e-12);
        close(energy_wear(coefficient, 0.8, load, way), 2.0 * law, 1e-12);
        // Without friction there is no work, and so no wear.
        assert_eq!(energy_wear(coefficient, 0.0, load, way), 0.0);
    }
}

#[test]
fn the_energy_law_counts_the_work() {
    // The same work of friction, reached in two ways: half of the friction for twice the way.
    let grippy = energy_wear(1e-6, 0.8, 20.0, 500.0);
    let slippery = energy_wear(1e-6, 0.4, 20.0, 1000.0);
    close(grippy, slippery, 1e-12);
    // 0.8 · 20 N · 0.5 m are 8 J, and a joule is 1000 N·mm.
    close(grippy, 1e-6 * 8.0 * 1000.0, 1e-12);
}

/// In a simulation, the energy law is Archard's law with a coefficient that grows with friction.
#[test]
fn a_simulated_track_follows_the_energy_law() {
    let reference = 0.4;
    let coefficient = energy_coefficient(HARD.coefficient, HARD.hardness, reference);
    for friction in [0.2, 0.7] {
        let plate = Material {
            coefficient: coefficient * friction * HARD.hardness,
            sticks: 0.0,
            ..HARD
        };
        let mut pair = Rubbing::new(&[0.0; 12], [4, 3], [20, 3], 0.5, [SOFT, plate]).unwrap();
        pair.set_load(15.0).unwrap();
        for turn in 0..60 {
            pair.slide_to([if turn % 2 == 0 { 16 } else { 0 }, 0]);
        }
        let law = energy_wear(coefficient, friction, 15.0, pair.way());
        close(pair.plate().lost, law, 1e-9);
    }
}
