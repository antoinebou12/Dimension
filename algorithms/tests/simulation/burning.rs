use algorithms::simulation::burning::*;

const FRAME: f32 = 1.0 / 60.0;

/// Round logs on a grate, with a gap between the columns.
fn pile(rows: usize, columns: usize, radius: f32, moisture: f32) -> Fire {
    let mut fire = Fire::new(96, 72, 0.01);
    fire.grate = 0.05;
    for row in 0..rows {
        for column in 0..columns {
            let x = 0.48 + (column as f32 - 0.5 * (columns - 1) as f32) * (2.0 * radius + 0.026);
            let y = fire.grate + radius * (2 * row + 1) as f32;
            fire.add(moisture, move |place| {
                (x - place[0]).hypot(y - place[1]) / radius
            });
        }
    }
    fire
}

/// Holds a burner below the pile for some seconds, and then lets it burn alone.
fn light(fire: &mut Fire, held: f32, alone: f32) {
    for k in 0..((held + alone) / FRAME) as usize {
        if (k as f32) * FRAME < held {
            fire.torch([0.48, 0.03], 0.03);
        }
        fire.step(FRAME);
    }
}

#[test]
fn a_beam_chars_as_fast_as_the_building_code_says() {
    let depth = |moisture: f32, minutes: usize| {
        let mut beam = Beam::new(0.1, 100, moisture);
        for second in 0..60 * minutes {
            beam.step(1.0, standard_fire(second as f32));
        }
        // The other side is still cold enough to touch.
        assert!(beam.cells().last().unwrap().temperature < 320.0);
        1000.0 * beam.charred()
    };
    // Eurocode 5 counts 0.65 mm for each minute.
    for minutes in [30, 60] {
        let rate = depth(0.12, minutes) / minutes as f32;
        assert!((rate - 0.65).abs() < 0.05, "{rate} mm/min");
    }
    // Water has to boil away first.
    assert!(depth(0.5, 30) < 0.75 * depth(0.12, 30));
    assert!((standard_fire(1800.0) - COLD - 822.0).abs() < 1.0);
}

#[test]
fn char_protects_the_wood_behind_it() {
    let mut kept = Beam::new(0.1, 100, 0.12);
    let mut brushed = kept.clone();
    for second in 0..1200 {
        for beam in [&mut kept, &mut brushed] {
            beam.step(1.0, standard_fire(second as f32));
        }
        if second % 60 == 0 {
            brushed.brush();
        }
    }
    assert!(brushed.charred() > 1.8 * kept.charred());
}

#[test]
fn heating_wood_makes_gas_char_and_steam_and_loses_no_mass() {
    let mut wood = Wood::new(0.3);
    let [mut gas, mut steam] = [0.0; 2];
    for _ in 0..2000 {
        let [g, s] = wood.warm(5e5, 1.0);
        (gas, steam) = (gas + g, steam + s);
        assert!(wood.water == 0.0 || wood.temperature <= 373.1);
    }
    assert!((steam - 0.3 * DENSITY).abs() < 0.1);
    assert!((gas + wood.fresh + wood.char - DENSITY).abs() < 0.1);
    assert!((wood.char / DENSITY - CHAR_SHARE).abs() < 0.01);
}

#[test]
fn a_dry_pile_goes_on_burning_but_one_log_and_wet_logs_go_out() {
    let burn = |mut fire: Fire| {
        light(&mut fire, 5.0, 9.0);
        fire.power()
    };
    let dry = burn(pile(2, 3, 0.035, 0.12));
    assert!(dry > 3000.0, "{dry}");
    assert!(burn(pile(1, 1, 0.05, 0.12)) < 0.05 * dry);
    assert!(burn(pile(2, 3, 0.035, 0.7)) < 0.05 * dry);
}

#[test]
fn a_fire_needs_air_and_heat() {
    let mut fire = pile(2, 3, 0.035, 0.12);
    light(&mut fire, 5.0, 3.0);
    let before = fire.power();

    let mut covered = fire.clone();
    covered.cover(true);
    let [mut free, mut starved] = [0.0; 2];
    for second in 0..16 {
        light(&mut fire, 0.0, 1.0);
        light(&mut covered, 0.0, 1.0);
        if second >= 8 {
            free += fire.power();
            starved += covered.power();
        }
    }
    assert!(starved < 0.4 * free, "{starved} of {free}");
    assert!(covered.used.iter().all(|used| (0.0..=1.0).contains(used)));

    for _ in 0..60 {
        fire.pour([0.48, 0.12], 0.2, 8.0);
        fire.step(FRAME);
    }
    light(&mut fire, 0.0, 1.0);
    assert!(fire.power() < 0.02 * before);
    assert!(fire.hottest() < 380.0);
}

#[test]
fn a_piece_falls_when_nothing_carries_it() {
    let mut fire = Fire::new(40, 40, 0.01);
    fire.add(0.1, |[x, y]| {
        ((x - 0.2).abs() / 0.05).max((y - 0.25).abs() / 0.03)
    });
    let mass = fire.mass();
    let lowest = |fire: &Fire| (0..1600).find(|&i| fire.wood(i).is_some()).unwrap() / 40;
    assert_eq!(lowest(&fire), 23);
    light(&mut fire, 0.0, 1.0);
    assert_eq!(lowest(&fire), 1);
    assert_eq!(fire.mass(), mass);
}

#[test]
fn crossed_timbers_only_lose_mass_after_ignition() {
    let mut fire = Fire3::new(3, 0.08);
    let initial = fire.mass();
    // Nine pieces, 42 cm long with a 5.6 cm square section.
    assert!((initial - 9.0 * 0.42 * 0.056 * 0.056 * DENSITY).abs() < 1e-4);
    for _ in 0..10 {
        fire.step(0.1, None);
    }
    assert_eq!(fire.mass(), initial);
    assert_eq!(fire.power(), 0.0);
    let mut mass = initial;
    for step in 0..220 {
        fire.step(0.0, (step < 150).then_some(0.0));
        let now = fire.mass();
        assert!(now <= mass + 1e-5 && now >= fire.char_mass());
        mass = now;
    }
    assert!(fire.power() > 1000.0 && fire.char_mass() > 0.05);
    assert!(mass < initial * 0.95);
}

#[test]
fn wet_timbers_char_more_slowly_and_the_camera_does_not_change_the_fire() {
    let mut dry = Fire3::new(2, 0.08);
    let mut wet = Fire3::new(2, 0.65);
    for _ in 0..100 {
        dry.step(-0.05, Some(0.1));
        wet.step(-0.05, Some(0.1));
    }
    assert!(dry.char_mass() > 2.0 * wet.char_mass());
    let mass = dry.mass();
    let a = dry.picture(0.0, 0.3);
    let b = dry.picture(1.57, 0.3);
    assert_eq!(a.len(), 384 * 256 * 4);
    assert_eq!(dry.preview(0.0, 0.3).len(), 192 * 128 * 4);
    assert!(a.iter().zip(b).filter(|(a, b)| **a != *b).count() > 10000);
    assert_eq!(dry.mass(), mass);
}
