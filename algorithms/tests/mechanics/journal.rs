use algorithms::mechanics::journal::*;

const JOURNAL: Journal = Journal {
    radius: 0.025,
    width: 0.03,
    clearance: 50e-6,
    viscosity: 0.05,
    spin: 120.0,
    roughness: 1e-6,
};

fn at_rest(journal: Journal, load: [f64; 2]) -> Bearing {
    let mut bearing = Bearing::new(journal, load);
    bearing.settle();
    bearing
}

/// Where the shaft is: its shift compared to the clearance, and the angle between the load and the shift.
fn place(bearing: &Bearing) -> [f64; 2] {
    let ([x, y], [fx, fy]) = (bearing.center(), bearing.load);
    let shift = x.hypot(y);
    let angle = (fx * y - fy * x).atan2(fx * x + fy * y);
    [shift / bearing.journal.clearance, angle]
}

#[test]
fn a_short_bearing_lies_where_the_formula_says() {
    let journal = Journal {
        width: 0.008,
        roughness: 1e-9,
        ..JOURNAL
    };
    for shift in [0.2, 0.5, 0.8] {
        let [load, angle] = short_bearing(&journal, shift);
        let [found, turned] = place(&at_rest(journal, [0.0, -load]));
        // The formula leaves out the flow along the ring, which costs a little of the pressure.
        assert!(
            (0.0..0.04).contains(&(found - shift)),
            "{found}, not {shift}"
        );
        assert!((turned - angle).abs() < 0.06, "{turned}, not {angle}");
    }
}

#[test]
fn oil_and_bumps_carry_the_load_from_any_side() {
    let push = |angle: f64, load: f64| [load * angle.cos(), load * angle.sin()];
    let [shift, angle] = place(&at_rest(JOURNAL, push(0.3, 3000.0)));
    for way in [1.2, 2.9, 4.4] {
        let [other, turned] = place(&at_rest(JOURNAL, push(way, 3000.0)));
        assert!((other - shift).abs() < 2e-3 && (turned - angle).abs() < 0.01);
    }
    // The pressure adds up to the load, without any contact.
    let bearing = at_rest(JOURNAL, [0.0, -3000.0]);
    let (around, along) = (720, 40);
    let mut carried = 0.0;
    for i in 0..around {
        let turn = std::f64::consts::TAU * i as f64 / f64::from(around);
        for k in 0..along {
            let pressure = bearing.pressure(turn, (f64::from(k) + 0.5) / f64::from(along));
            carried -= pressure * turn.sin();
        }
    }
    let cell = std::f64::consts::TAU * 0.025 / f64::from(around) * 0.03 / f64::from(along);
    assert!(
        (carried * cell / 3000.0 - 1.0).abs() < 0.02,
        "{}",
        carried * cell
    );
    assert!(bearing.contact_load() < 1.0);
}

#[test]
fn friction_falls_and_rises_again_with_the_speed() {
    let friction = |turns: f64| {
        let spin = std::f64::consts::TAU * turns;
        let bearing = at_rest(Journal { spin, ..JOURNAL }, [0.0, -4000.0]);
        (bearing.coefficient(), bearing.film_ratio())
    };
    let [slow, middle, fast] = [0.02, 4.0, 80.0].map(friction);
    assert!(slow.0 > 0.08 && slow.1 < 2.0, "the bumps rub: {slow:?}");
    assert!(middle.0 < 0.2 * slow.0 && middle.1 > 2.0, "{middle:?}");
    assert!(fast.0 > 2.0 * middle.0, "thick films cost more: {fast:?}");
}
