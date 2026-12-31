use algorithms::simulation::stable_fluids::*;
use algorithms::statistic::Pcg32;

const FRAME: f32 = 1.0 / 60.0;

/// A tank with a random velocity on every edge inside.
fn random_tank(columns: usize, rows: usize) -> Fluid {
    let mut fluid = Fluid::tank(columns, rows, 0.1);
    let mut random = Pcg32::new(1);
    for row in 1..rows - 1 {
        for column in 1..columns - 1 {
            let i = row * columns + column;
            if column > 1 {
                fluid.right[i] = random.unit_f32() - 0.5;
            }
            if row > 1 {
                fluid.up[i] = random.unit_f32() - 0.5;
            }
        }
    }
    fluid
}

/// Twice the energy of the motion for a mass of 1 on each edge.
fn energy(fluid: &Fluid) -> f32 {
    fluid.right.iter().chain(&fluid.up).map(|v| v * v).sum()
}

#[test]
fn the_pressure_removes_all_sources_and_sinks() {
    for (columns, rows) in [(24, 17), (17, 24), (3, 3), (4, 9)] {
        let mut fluid = random_tank(columns, rows);
        fluid.over_relaxation = 1.7;
        let before = fluid.largest_divergence();
        let energy_before = energy(&fluid);
        fluid.project(300);
        assert!(fluid.largest_divergence() <= 1e-4 * before.max(0.1));
        // The pressure only takes away motion, and it has nothing left to do the second time.
        assert!(energy(&fluid) <= energy_before);
        let once = fluid.right.clone();
        fluid.project(300);
        let same = |(a, b): (&f32, &f32)| (a - b).abs() < 1e-5;
        assert!(fluid.right.iter().zip(&once).all(same));
    }
}

#[test]
fn over_relaxation_needs_fewer_rounds() {
    let left = |beyond| {
        let mut fluid = Fluid::tank(40, 40, 0.1);
        fluid.over_relaxation = beyond;
        fluid.push([1.0, 1.0], 0.8, [3.0, 1.0]);
        fluid.project(100);
        fluid.largest_divergence()
    };
    assert!(left(1.9) < 0.02 * left(1.0));
}

#[test]
fn a_uniform_wind_stays_uniform() {
    let mut fluid = Fluid::tunnel(30, 12, 0.1, 2.0);
    (0..100).for_each(|_| fluid.step(FRAME, 20));
    for row in 1..11 {
        for column in 1..30 {
            let i = row * 30 + column;
            assert!((fluid.right[i] - 2.0).abs() < 1e-4);
            assert!(fluid.up[i].abs() < 1e-4);
        }
    }
}

#[test]
fn the_same_amount_passes_the_obstacle_everywhere() {
    let (columns, rows) = (48, 24);
    let mut fluid = Fluid::tunnel(columns, rows, 0.1, 1.5);
    fluid.set_obstacle(Some(Disk {
        center: [1.5, 1.23],
        radius: 0.45,
        velocity: [0.0; 2],
    }));
    (0..60).for_each(|_| fluid.step(FRAME, 80));
    for column in 1..columns {
        let edges = (1..rows - 1).map(|row| fluid.right[row * columns + column]);
        let ratio = edges.sum::<f32>() / (1.5 * (rows - 2) as f32);
        assert!((ratio - 1.0).abs() < 0.01, "{column}: {ratio}");
    }
    // The gap beside the disk is narrower, so the fluid is faster there.
    assert!(fluid.velocity([1.5, 2.0])[0] > 2.0);
    // Nothing passes the surface of the disk.
    for i in columns..columns * (rows - 1) {
        if i % columns > 1 && fluid.is_open(i) != fluid.is_open(i - 1) {
            assert_eq!(fluid.right[i], 0.0);
        }
    }
}

#[test]
fn a_moving_disk_takes_the_fluid_along() {
    let mut fluid = Fluid::tank(40, 30, 0.1);
    let mut disk = Disk {
        center: [1.0, 1.5],
        radius: 0.4,
        velocity: [1.0, 0.0],
    };
    for _ in 0..60 {
        fluid.set_obstacle(Some(disk));
        fluid.step(FRAME, 60);
        disk.center[0] += FRAME;
    }
    // Forward in front of the disk, and backwards beside it to fill the gap behind.
    assert!(fluid.velocity([2.55, 1.5])[0] > 0.4);
    assert!(fluid.velocity([2.0, 2.4])[0] < -0.1);
    fluid.set_obstacle(None);
    assert!(fluid.is_open(15 * 40 + 20));
}

#[test]
fn a_huge_time_step_does_not_explode() {
    for time in [0.1, 10.0, 1e6] {
        let mut fluid = random_tank(32, 32);
        fluid.push([1.5, 1.5], 1.0, [30.0, -20.0]);
        fluid.project(100);
        let start = energy(&fluid);
        for _ in 0..30 {
            fluid.step(time, 100);
            assert!(energy(&fluid) <= 1.01 * start, "{time}");
        }
    }
}

#[test]
fn dye_moves_with_the_wind() {
    let mut fluid = Fluid::tunnel(60, 20, 0.1, 1.0);
    for row in 8..12 {
        fluid.dye[row * 60 + 10..row * 60 + 14].fill(1.0);
    }
    let measure = |fluid: &Fluid| {
        let sum: f32 = fluid.dye.iter().sum();
        let place = |(i, d): (usize, &f32)| (i % 60) as f32 * 0.1 * d;
        (
            sum,
            fluid.dye.iter().enumerate().map(place).sum::<f32>() / sum,
        )
    };
    let (amount, start) = measure(&fluid);
    (0..120).for_each(|_| fluid.step(FRAME, 10));
    let (later, end) = measure(&fluid);
    assert!((end - start - 2.0).abs() < 0.01, "{}", end - start);
    assert!((later / amount - 1.0).abs() < 1e-3);
}

#[test]
fn stirring_keeps_most_of_the_dye_and_makes_no_new_colors() {
    let mut fluid = Fluid::tank(50, 40, 0.1);
    for row in 1..39 {
        fluid.dye[row * 50 + 1..row * 50 + 25].fill(1.0);
    }
    let start: f32 = fluid.dye.iter().sum();
    for i in 0..300 {
        let angle = 0.05 * i as f32;
        let place = [2.5 + angle.cos(), 2.0 + angle.sin()];
        fluid.push(place, 0.6, [-3.0 * angle.sin(), 3.0 * angle.cos()]);
        fluid.step(FRAME, 40);
        assert!(fluid.dye.iter().all(|d| (0.0..=1.0).contains(d)));
    }
    let end: f32 = fluid.dye.iter().sum();
    assert!((end / start - 1.0).abs() < 0.1, "{end} of {start}");
}

#[test]
fn swirl_keeps_a_whirl_alive_and_a_force_drives_the_wind() {
    let spin = |swirl| {
        let mut fluid = Fluid::tank(40, 40, 0.05);
        fluid.swirl = swirl;
        for angle in 0..12 {
            let (y, x) = (angle as f32 * std::f32::consts::TAU / 12.0).sin_cos();
            fluid.push([1.0 + 0.3 * x, 1.0 + 0.3 * y], 0.15, [-y, x]);
        }
        (0..120).for_each(|_| fluid.step(FRAME, 40));
        energy(&fluid)
    };
    assert!(spin(2.0) > 1.2 * spin(0.0));

    let mut fluid = Fluid::tunnel(20, 10, 0.1, 1.0);
    fluid.force = [2.0, 0.0];
    fluid.add_forces(0.5);
    assert_eq!(fluid.right[5 * 20 + 10], 2.0);
    // The edge between the wall and the fluid keeps the speed of the fan.
    assert_eq!(fluid.right[5 * 20 + 1], 1.0);
}

#[test]
fn a_line_follows_a_whirl_and_ends_at_the_border() {
    let (size, cell) = (40, 0.1);
    let mut fluid = Fluid::tank(size, size, cell);
    // Everything turns around the middle, one radian in each second.
    let middle = 0.5 * size as f32 * cell;
    for row in 0..size {
        for column in 0..size {
            let i = row * size + column;
            fluid.right[i] = middle - (row as f32 + 0.5) * cell;
            fluid.up[i] = (column as f32 + 0.5) * cell - middle;
        }
    }
    let line = fluid.streamline([middle + 1.0, middle], 63, 0.1);
    assert_eq!(line.len(), 63);
    for (i, [x, y]) in line.into_iter().enumerate() {
        let (sin, cos) = (0.1 * i as f32).sin_cos();
        let error = (x - middle - cos).hypot(y - middle - sin);
        assert!(error < 0.02, "{i}: {error}");
    }

    fluid.right.fill(1.0);
    fluid.up.fill(0.0);
    let line = fluid.streamline([1.0, 2.0], 1000, 0.1);
    assert!((28..=32).contains(&line.len()), "{}", line.len());
    assert!(line.iter().all(|&[x, y]| x < 4.0 && y == 2.0));
}

#[test]
fn covector_transport_follows_a_sheared_segment() {
    // u = y, v = 0. The backward map (x - t*y, y) tilts a vertical
    // segment. Its circulation per unit length becomes -t*y.
    let mut flow = Fluid::tank(20, 20, 0.1);
    for (i, u) in flow.right.iter_mut().enumerate() {
        *u = ((i / 20) as f32 + 0.5) * 0.1;
    }
    flow.move_covector(0.05);
    let i = 10 * 20 + 10;
    assert!((flow.right[i] - 1.05).abs() < 1e-6);
    assert!((flow.up[i] + 0.05).abs() < 1e-6);
}

#[test]
fn covector_zero_step_preserves_every_edge() {
    let mut flow = random_tank(19, 15);
    let old = flow.clone();
    flow.move_covector(0.0);
    for (a, b) in flow
        .right
        .iter()
        .chain(&flow.up)
        .zip(old.right.iter().chain(&old.up))
    {
        assert!((a - b).abs() < 2e-6);
    }
}
