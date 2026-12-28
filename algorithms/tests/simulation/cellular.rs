use algorithms::simulation::cellular::{Element, FallingSand, GameOfLife, LifeRule};

#[test]
fn sand_falls_conserves_count_and_sinks_through_water() {
    let mut world = FallingSand::new(24, 24, 42);
    for col in 6..18 {
        for row in 18..24 {
            world.set(col, row, Element::Water);
        }
    }
    let water_before = world.counts()[Element::Water as usize];
    for col in 10..14 {
        for row in 2..6 {
            world.set(col, row, Element::Sand);
        }
    }
    let sand_before = world.counts()[Element::Sand as usize];

    for _ in 0..80 {
        world.step();
    }

    let counts = world.counts();
    assert_eq!(counts[Element::Sand as usize], sand_before);
    assert_eq!(counts[Element::Water as usize], water_before);

    // Every grain should have settled into the lower half beneath or at the bottom of the pool.
    let mut sand_rows_sum = 0usize;
    let mut water_rows_sum = 0usize;
    for row in 0..24 {
        for col in 0..24 {
            match world.get(col, row) {
                Element::Sand => sand_rows_sum += row,
                Element::Water => water_rows_sum += row,
                _ => {}
            }
        }
    }
    let sand_mean_row = sand_rows_sum as f32 / sand_before as f32;
    let water_mean_row = water_rows_sum as f32 / water_before as f32;
    assert!(
        sand_mean_row > water_mean_row,
        "sand mean row {sand_mean_row} should be below water mean row {water_mean_row}"
    );
}

#[test]
fn water_spreads_horizontally_and_extinguishes_fire_into_steam() {
    let mut world = FallingSand::new(32, 16, 11);
    for col in 0..32 {
        world.set(col, 15, Element::Stone);
    }
    world.paint(16, 10, 2, Element::Water);
    let initial_water = world.counts()[Element::Water as usize];
    for _ in 0..40 {
        world.step();
    }
    // Spread across the stone floor without vanishing.
    assert_eq!(world.counts()[Element::Water as usize], initial_water);
    let occupied_cols = (0..32)
        .filter(|&col| world.get(col, 14) == Element::Water)
        .count();
    assert!(
        occupied_cols >= 8,
        "water only spanned {occupied_cols} cols"
    );

    // Direct contact between water and fire creates steam.
    let mut reaction = FallingSand::new(12, 12, 3);
    reaction.set(6, 6, Element::Water);
    reaction.set(6, 7, Element::Fire);
    reaction.step();
    let counts = reaction.counts();
    assert!(counts[Element::Steam as usize] >= 1);
}

#[test]
fn falling_sand_presets_and_rgba_are_valid() {
    for preset in ["hourglass", "waterfall", "sandpile"] {
        let mut world = FallingSand::new(80, 50, 9);
        world.load_preset(preset);
        let counts = world.counts();
        assert!(
            counts[Element::Sand as usize] + counts[Element::Water as usize] > 50,
            "preset {preset} should populate active elements"
        );
        for _ in 0..10 {
            world.step();
        }
        assert_eq!(world.rgba(false).len(), 80 * 50 * 4);
        assert_eq!(world.rgba(true).len(), 80 * 50 * 4);
    }
}

#[test]
fn life_blinker_block_and_glider() {
    // Still life: 2x2 block never changes.
    let mut block = GameOfLife::new(10, 10);
    for (col, row) in [(4, 4), (5, 4), (4, 5), (5, 5)] {
        block.set(col, row, true);
    }
    block.step();
    assert_eq!(block.alive_count(), 4);
    for (col, row) in [(4, 4), (5, 4), (4, 5), (5, 5)] {
        assert!(block.is_alive(col, row));
    }

    // Oscillator: blinker has period 2.
    let mut blinker = GameOfLife::new(11, 11);
    blinker.stamp("blinker", 5, 5, 1);
    let initial = blinker.cells().to_vec();
    blinker.step();
    assert_ne!(blinker.cells(), initial.as_slice());
    blinker.step();
    assert_eq!(blinker.alive_count(), 3);
    assert!(blinker.is_alive(5, 4) && blinker.is_alive(5, 5) && blinker.is_alive(5, 6));

    // Spaceship: glider moves (+1, +1) every 4 generations.
    let mut glider = GameOfLife::new(20, 20);
    glider.stamp("glider", 6, 6, 1);
    let centroid = |life: &GameOfLife| {
        let mut sx = 0usize;
        let mut sy = 0usize;
        let mut count = 0usize;
        for row in 0..life.height() {
            for col in 0..life.width() {
                if life.is_alive(col, row) {
                    sx += col;
                    sy += row;
                    count += 1;
                }
            }
        }
        (sx as f32 / count as f32, sy as f32 / count as f32)
    };
    let before = centroid(&glider);
    for _ in 0..4 {
        glider.step();
    }
    let after = centroid(&glider);
    assert!((after.0 - before.0 - 1.0).abs() < 1e-4);
    assert!((after.1 - before.1 - 1.0).abs() < 1e-4);
}

#[test]
fn life_glider_gun_and_alternative_rules() {
    let mut gun = GameOfLife::new(60, 40);
    gun.set_wrap(false);
    gun.stamp("gun", 25, 12, 1);
    let start_alive = gun.alive_count();
    assert_eq!(start_alive, 36);
    for _ in 0..60 {
        gun.step();
    }
    assert!(
        gun.alive_count() > start_alive,
        "gun should emit gliders and grow alive count (got {})",
        gun.alive_count()
    );
    assert_eq!(gun.generation(), 60);
    assert_eq!(gun.rgba(false).len(), 60 * 40 * 4);

    // HighLife (B36/S23) births a cell with 6 neighbors; Conway (B3/S23) does not.
    assert!(LifeRule::HighLife.next_state(false, 6));
    assert!(!LifeRule::Conway.next_state(false, 6));
    // Seeds (B2/S) never survives, only births on 2.
    assert!(LifeRule::Seeds.next_state(false, 2));
    assert!(!LifeRule::Seeds.next_state(true, 2));
    assert!(!LifeRule::Seeds.next_state(true, 3));
}
