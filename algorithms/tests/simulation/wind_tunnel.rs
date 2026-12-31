use algorithms::simulation::wind_tunnel::*;

const TIME: f32 = 0.25;

/// A round rod with a thickness of 8 cells.
fn rod() -> Vec<[f32; 2]> {
    let point = |i: i32| {
        let (sine, cosine) = (std::f32::consts::TAU * i as f32 / 40.0).sin_cos();
        [32.0 + 4.0 * cosine, 32.0 + 4.0 * sine]
    };
    (0..40).map(point).collect()
}

fn tunnel(reynolds: f32) -> Tunnel {
    let mut tunnel = Tunnel::new(112, 64);
    tunnel.viscosity = 8.0 / reynolds;
    tunnel.set_shape(&rod());
    tunnel
}

#[test]
fn vortices_leave_a_rod_as_often_as_measured() {
    let mut tunnel = tunnel(100.0);
    let mut beat = Beat::default();
    let (mut drag, mut lift, mut count) = (0.0, 0.0_f32, 0.0);
    for step in 0..3200 {
        tunnel.step(TIME);
        let [along, across] = tunnel.force().map(|f| 2.0 * f / 8.0);
        beat.add(across, TIME, 150.0);
        if step >= 2000 {
            drag += along;
            lift = lift.max(across);
            count += 1.0;
        }
    }
    let beats = 8.0 * beat.frequency(0.05).expect("vortices leave it evenly");
    let measured = measured_beat(100.0);
    assert!(
        (beats / measured - 1.0).abs() < 0.12,
        "{beats}, not {measured}"
    );
    // Many others computed 1.3 to 1.4 for the drag, and 0.3 to 0.35 for the lift, without walls.
    assert!((1.2..1.7).contains(&(drag / count)), "{}", drag / count);
    assert!((0.2..0.5).contains(&lift), "{lift}");
}

#[test]
fn the_simple_method_blurs_the_vortices() {
    let swing = |method: Method| {
        let mut tunnel = tunnel(100.0);
        tunnel.method = method;
        (0..3200).fold(0.0_f32, |most, step| {
            tunnel.step(TIME);
            if step < 2400 {
                0.0
            } else {
                most.max(tunnel.force()[1].abs())
            }
        })
    };
    let [simple, better] = [Method::OneCell, Method::FourCells].map(swing);
    assert!(simple < 0.35 * better, "{simple} and {better}");
}

#[test]
fn the_shape_gets_what_the_air_loses() {
    // Too slow for vortices, so the picture stands still after a while.
    let mut tunnel = tunnel(20.0);
    let mut beat = Beat::default();
    for _ in 0..1600 {
        tunnel.step(TIME);
        beat.add(tunnel.force()[1], TIME, 150.0);
    }
    assert_eq!(beat.frequency(0.05), None);
    let [columns, rows] = tunnel.size();
    let worst = (0..columns * rows)
        .map(|k| tunnel.excess(k % columns, k / columns).abs())
        .fold(0.0, f32::max);
    assert!(worst < 1e-3, "air gets lost: {worst}");
    // Pressure and momentum that pass through a column of cells.
    let passes = |i: usize| -> f32 {
        let one = |j| {
            let [u, _] = tunnel.middle(i, j);
            let slope = tunnel.sides(i + 1, j)[0] - tunnel.sides(i, j)[0];
            tunnel.pressure(i, j) + u * u - tunnel.viscosity * slope
        };
        (0..rows).map(one).sum()
    };
    let lost = passes(4) - passes(columns - 5);
    let force = tunnel.force()[0];
    assert!((force / lost - 1.0).abs() < 0.03, "{force} and {lost}");
}

#[test]
fn a_tilted_plate_gets_lift() {
    let lift = |angle: f32| {
        let mut tunnel = Tunnel::new(96, 64);
        tunnel.viscosity = 0.1;
        let (sine, cosine) = angle.to_radians().sin_cos();
        let corner =
            |[x, y]: [f32; 2]| [30.0 + x * cosine + y * sine, 32.0 - x * sine + y * cosine];
        let plate = [[-10.0, -1.0], [10.0, -1.0], [10.0, 1.0], [-10.0, 1.0]];
        tunnel.set_shape(&plate.map(corner));
        for _ in 0..900 {
            tunnel.step(TIME);
        }
        tunnel.force()[1]
    };
    let [down, flat, up] = [-10.0, 0.0, 10.0].map(lift);
    assert!(up > 3.0 && (up + down).abs() < 0.1 * up, "{up} and {down}");
    assert!(flat.abs() < 0.05 * up, "{flat}");
}
