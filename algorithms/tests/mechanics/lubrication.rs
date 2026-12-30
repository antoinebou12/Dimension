use algorithms::mechanics::lubrication::{
    DRY_FRICTION, Film, FloatingPad, Pad, Regime, endless_friction, narrow_load, stribeck_curve,
};

const PAD: Pad = Pad {
    length: 0.08,
    width: 0.08,
    wedge: 25e-6,
    viscosity: 0.05,
    speed: 2.0,
    roughness: 1e-6,
};
const LOWEST: f64 = 20e-6;

fn close(a: f64, b: f64, part: f64) {
    assert!((a - b).abs() <= part * b.abs(), "{a} is not close to {b}");
}

#[test]
fn an_endless_pad_agrees_with_the_exact_solution() {
    for wedge in [2e-6, 10e-6, 23.8e-6, 60e-6] {
        let pad = Pad { wedge, ..PAD };
        let film = Film::new(pad, LOWEST, 201, 1);
        close(film.oil_load(), pad.endless_load(LOWEST), 1e-3);
        close(film.friction(), endless_friction(&pad, LOWEST), 1e-3);
    }
    // The best pad of the textbooks: 0.1602 · η U L² / h² for a gap that is 2.189 times as high at
    // the entry.
    let best = Pad {
        wedge: 1.189 * LOWEST,
        ..PAD
    };
    let scale = PAD.viscosity * PAD.speed * (PAD.length / LOWEST).powi(2);
    close(best.endless_load(LOWEST) / scale, 0.1602, 1e-3);
}

#[test]
fn a_very_wide_pad_is_like_an_endless_one_and_a_narrow_one_carries_less() {
    let share = |ratio: f64, rows| {
        let pad = Pad {
            width: ratio * PAD.length,
            ..PAD
        };
        let film = Film::new(pad, LOWEST, 97, rows);
        film.oil_load() / (pad.width * pad.endless_load(LOWEST))
    };
    // Only two strips at the ends, about as wide as half of the length, lose their pressure.
    assert!(share(100.0, 801) > 0.99);
    let shares = [8.0, 4.0, 2.0, 1.0, 0.5, 0.25].map(|ratio| share(ratio, 65));
    assert!(shares.is_sorted_by(|a, b| a > b), "{shares:?}");
    // Textbooks give 0.44 for a square pad with the best tilt.
    close(shares[3], 0.44, 0.03);
    // The formula for very narrow pads, with a parabola of pressure across them.
    let pad = Pad {
        width: 0.02 * PAD.length,
        ..PAD
    };
    let film = Film::new(pad, LOWEST, 401, 33);
    close(film.oil_load(), narrow_load(&pad, LOWEST), 0.03);
}

#[test]
fn no_oil_gets_lost() {
    // What enters in front and does not leave behind has to leave at the two sides.
    let (columns, rows) = (161, 161);
    let film = Film::new(PAD, LOWEST, columns, rows);
    let p = film.pressures();
    let (dx, dz) = (PAD.length / 160.0, PAD.width / 160.0);
    let through = |i: usize| {
        let h = 0.5 * (film.gaps()[i] + film.gaps()[i + 1]);
        let push = |z: usize| (p[z * columns + i + 1] - p[z * columns + i]) / dx;
        let along: f64 = (0..rows).map(push).sum::<f64>() * dz;
        0.5 * PAD.speed * h * PAD.width - h.powi(3) * along / (12.0 * PAD.viscosity)
    };
    let sides = 2.0 * film.side_leak().iter().sum::<f64>() * dx;
    assert!(sides > 0.05 * through(0));
    close(through(0) - through(columns - 2), sides, 0.02);
}

#[test]
fn a_flat_plate_sinks_as_the_solution_of_stefan_says() {
    // An endless plate that sinks with the speed v feels the force η v L³ / h³ per meter.
    let pad = Pad {
        wedge: 0.0,
        speed: 0.0,
        ..PAD
    };
    let load = 5e4;
    let mut film = Film::new(pad, LOWEST, 201, 1);
    film.carry(load);
    let speed = load * (LOWEST / pad.length).powi(3) / pad.viscosity;
    close(film.sinks(), speed, 1e-3);

    // From this follows how high it is after a time: 1/h² − 1/h₀² = 2 F t / (η L³).
    let mut floating = FloatingPad::new(pad, load, LOWEST, 65, 1);
    let time = 2.0;
    for _ in 0..120 {
        floating.step(time / 120.0);
    }
    let rate = 2.0 * load * time / (pad.viscosity * pad.length.powi(3));
    let height = (LOWEST.powi(-2) + rate).powf(-0.5);
    assert!(height < 0.5 * LOWEST);
    close(floating.lowest(), height, 0.02);
}

#[test]
fn the_pad_floats_where_oil_and_load_are_equal() {
    for start in [5e-6, 200e-6] {
        for speed in [0.5, 2.0, 20.0] {
            let pad = Pad { speed, ..PAD };
            let mut floating = FloatingPad::new(pad, 3000.0, start, 33, 17);
            for _ in 0..1200 {
                floating.step(1.0 / 60.0);
            }
            assert!(floating.film_ratio() > 4.0);
            close(floating.film().oil_load(), 3000.0, 1e-3);
            let after = floating.lowest();
            floating.settle();
            close(after, floating.lowest(), 1e-3);
        }
    }
    // Tilted the wrong way, the oil carries nothing. The pad sinks until the bumps do.
    let pad = Pad {
        wedge: -5e-6,
        ..PAD
    };
    let mut floating = FloatingPad::new(pad, 2000.0, LOWEST, 33, 17);
    floating.settle();
    assert!(floating.film().oil_load() < 1e-6 * 2000.0);
    close(floating.film().contact_load(), 2000.0, 0.01);
}

#[test]
fn friction_first_falls_and_then_rises_with_the_speed() {
    let curve = stribeck_curve(PAD, 8e4, [1e-4, 20.0], 60);
    let first = curve[0];
    // At a crawl, the bumps at the lower edge carry almost everything.
    assert_eq!(Regime::of(first.film_ratio), Regime::Boundary);
    assert!(first.contact > 0.9);
    close(first.friction, DRY_FRICTION, 0.1);
    let least = curve
        .iter()
        .enumerate()
        .min_by(|a, b| a.1.friction.total_cmp(&b.1.friction))
        .unwrap()
        .0;
    assert!((5..55).contains(&least), "{least}");
    assert!(curve[least].friction < 0.02 * first.friction);
    assert!(curve[..=least].is_sorted_by(|a, b| a.friction > b.friction));
    assert!(curve[least..].is_sorted_by(|a, b| a.friction < b.friction));
    assert!(curve.is_sorted_by(|a, b| a.film_ratio < b.film_ratio));
    assert_eq!(Regime::of(curve[59].film_ratio), Regime::Full);
}
