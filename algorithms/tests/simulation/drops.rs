use algorithms::simulation::drops::*;

/// Vapor and water with the pull that new boxes have.
fn sides() -> (f32, f32) {
    phases(5.5).unwrap()
}

/// A box in which waves calm down fast. This does not change where the water comes to rest.
fn calm(columns: usize, rows: usize) -> Drops {
    let mut fluid = Drops::new(columns, rows);
    fluid.settling = 1.5;
    fluid
}

fn mass(fluid: &Drops) -> f64 {
    fluid.density().iter().map(|&d| f64::from(d)).sum()
}

/// How many cells of water a column has, with a part of a cell at the surface.
fn height(fluid: &Drops, column: usize) -> f32 {
    let (vapor, water) = sides();
    let cells = fluid.density().iter().skip(column);
    cells
        .step_by(fluid.columns())
        .map(|d| ((d - vapor) / (water - vapor)).clamp(0.0, 1.0))
        .sum()
}

#[test]
fn the_parts_in_balance_have_the_density_and_flow_they_should() {
    let velocity = [0.08, -0.05];
    let parts = balance(1.7, velocity);
    let sum = |value: &dyn Fn(usize) -> f32| -> f32 { (0..9).map(|k| value(k) * parts[k]).sum() };
    assert!((sum(&|_| 1.0) - 1.7).abs() < 1e-6);
    for axis in 0..2 {
        let flow = sum(&|k| MOVES[k][axis] as f32);
        assert!((flow - 1.7 * velocity[axis]).abs() < 1e-6);
    }
    // The flow of momentum is the pressure of a third, plus what the velocity carries.
    let across = sum(&|k| (MOVES[k][0] * MOVES[k][1]) as f32);
    assert!((across - 1.7 * velocity[0] * velocity[1]).abs() < 1e-6);
    let along = sum(&|k| (MOVES[k][0] * MOVES[k][0]) as f32);
    assert!((along - 1.7 * (1.0 / 3.0 + velocity[0] * velocity[0])).abs() < 1e-6);
}

#[test]
fn water_and_vapor_separate_only_with_enough_pull() {
    assert_eq!(phases(3.0), None);
    assert_eq!(phases(4.0), None);
    let mut last = (1.0, 1.0);
    for pull in [4.2, 4.5, 5.0, 5.5, 6.0, 7.0] {
        let (vapor, water) = phases(pull).unwrap();
        assert!(vapor < last.0 && water > last.1);
        let difference = pressure(vapor, pull) - pressure(water, pull);
        assert!(difference.abs() < 1e-5, "both sides press equally");
        last = (vapor, water);
    }
}

#[test]
fn a_flat_surface_ends_at_the_predicted_densities() {
    for pull in [4.5, 5.5, 6.5] {
        let (vapor, water) = phases(pull).unwrap();
        let mut fluid = Drops::new(48, 1);
        fluid.pull = pull;
        fluid.fill(|x, _| x.abs_diff(24) < 12);
        for _ in 0..4000 {
            fluid.step();
        }
        let density = fluid.density();
        assert!((density[0] - vapor).abs() < 5e-3, "vapor at {pull}");
        assert!((density[24] - water).abs() < 0.01, "water at {pull}");

        // Across the surface, the pressure and the forces inside of it add up to a constant.
        let charm = |x: usize| 1.0 - (-density[x % 48]).exp();
        let total = |x: usize| {
            let (before, here, after) = (charm(x + 47), charm(x), charm(x + 1));
            let force = pull / 6.0 * here * (after - before);
            let inner = pull / 12.0 * here * (after + before);
            density[x] / 3.0 - inner + force * force / (4.0 * density[x])
        };
        for x in 1..48 {
            assert!((total(x) - total(0)).abs() < 1e-4, "cell {x} at {pull}");
        }
    }
}

#[test]
fn small_drops_have_more_pressure_inside() {
    // The rule of Laplace: the jump of the pressure is the surface tension divided by the radius.
    for (columns, size) in [(32, 8.0), (44, 12.0), (56, 17.0)] {
        let mut fluid = calm(columns, columns);
        fluid.add_drop([columns as f32 / 2.0; 2], size, [0.0; 2]);
        for _ in 0..1500 {
            fluid.step();
        }
        let density = fluid.density();
        let (inside, outside) = (density[columns * columns / 2 + columns / 2], density[0]);
        let parts = density.iter().map(|d| (d - outside) / (inside - outside));
        let radius = (parts.sum::<f32>() / std::f32::consts::PI).sqrt();
        let tension = (pressure(inside, 5.5) - pressure(outside, 5.5)) * radius;
        assert!((tension - 0.095).abs() < 0.004, "{tension} at {radius}");
    }
}

#[test]
fn nothing_is_lost() {
    let mut fluid = Drops::new(40, 40);
    fluid.add_drop([14.0, 20.0], 7.0, [0.05, 0.0]);
    fluid.add_drop([28.0, 22.0], 6.0, [-0.03, 0.01]);
    let flow = |fluid: &Drops, axis: usize| -> f64 {
        let cells = fluid.density().iter().zip(fluid.velocity());
        cells.map(|(&d, v)| f64::from(d * v[axis])).sum()
    };
    let (all, flows) = (mass(&fluid), [0, 1].map(|axis| flow(&fluid, axis)));
    for _ in 0..500 {
        fluid.step();
    }
    assert!((mass(&fluid) - all).abs() < 1e-3 * all);
    for axis in 0..2 {
        let now = flow(&fluid, axis);
        assert!((now - flows[axis]).abs() < 0.05, "{now} was {flows:?}");
    }
}

#[test]
fn two_drops_become_one() {
    let mut fluid = calm(44, 28);
    fluid.add_drop([15.0, 14.0], 6.0, [0.0; 2]);
    fluid.add_drop([29.0, 14.0], 6.0, [0.0; 2]);
    let middle = 14 * 44 + 22;
    assert!(fluid.density()[middle] < 1.2, "a gap");
    for _ in 0..2500 {
        fluid.step();
    }
    // One round drop with the area of both, still in the middle.
    let size = 2.0 * 6.0 * 2.0_f32.sqrt();
    let row = &fluid.density()[14 * 44..15 * 44];
    let width = row.iter().filter(|&&d| d > 1.2).count();
    assert!((height(&fluid, 22) - size).abs() < 1.0);
    assert!((width as f32 - size).abs() < 1.5, "{width} cells wide");
}

#[test]
fn a_fluid_between_two_walls_flows_as_a_parabola() {
    // Without the pull, this is an ordinary fluid.
    let mut fluid = Drops::new(3, 23);
    fluid.pull = 0.0;
    fluid.gravity = [1e-5, 0.0];
    fluid.set_density(|_, _| 1.0);
    fluid.set_solid(|_, y| y == 0 || y == 22);
    for _ in 0..8000 {
        fluid.step();
    }
    let viscosity = (0.8 - 0.5) / 3.0;
    for y in 1..22 {
        // The walls are in the middle between a solid and an open cell.
        let (below, above) = (y as f32 - 0.5, 21.5 - y as f32);
        let expected = 1e-5 / (2.0 * viscosity) * below * above;
        let [along, up] = fluid.velocity()[y * 3];
        assert!(
            (along - expected).abs() < 5e-5,
            "row {y}: {along}, {expected}"
        );
        assert!(up.abs() < 1e-6);
    }
}

#[test]
fn water_spreads_on_what_it_likes() {
    // The angle at the edge of a drop follows from its height and its area. The expected ones are
    // from a drop two times larger, and so small, the width of the surface changes them a bit.
    let angle = |wetting: f32| {
        let mut fluid = calm(60, 26);
        fluid.wetting = wetting;
        fluid.set_solid(|_, y| y == 0);
        fluid.fill(|x, y| (x as f32 - 30.0).hypot(y as f32) < 10.0);
        for _ in 0..1300 {
            fluid.step();
        }
        let area: f32 = (0..60).map(|x| height(&fluid, x)).sum();
        let height = height(&fluid, 30);
        let (mut low, mut high) = (0.01_f32, 3.1_f32);
        for _ in 0..30 {
            let angle = 0.5 * (low + high);
            let radius = height / (1.0 - angle.cos());
            if radius * radius * (angle - angle.sin() * angle.cos()) > area {
                low = angle;
            } else {
                high = angle;
            }
        }
        low.to_degrees()
    };
    for (wetting, expected) in [(0.5, 120.0), (0.75, 90.0), (1.25, 50.0)] {
        let angle = angle(wetting);
        assert!(
            (angle - expected).abs() < 8.0,
            "{angle} degrees at {wetting}"
        );
    }
}

#[test]
fn water_climbs_higher_in_a_thinner_tube() {
    // Two tubes that stand in the same water, 8 and 14 cells wide, and 22 cells outside of them.
    let spaces = [(2, 10), (12, 26), (28, 50)];
    let mut fluid = Drops::new(50, 40);
    fluid.settling = 1.0;
    fluid.gravity = [0.0, -4e-4];
    fluid.set_solid(|x, y| {
        let open = spaces
            .iter()
            .any(|&(left, right)| (left..right).contains(&x));
        y == 0 || y == 39 || (!open && y > 4)
    });
    fluid.fill(|_, y| y < 16);
    for _ in 0..5000 {
        fluid.step();
    }
    // The rule of Jurin for two plates: 2 · tension · cos(angle) / (weight · gap).
    let climb = 2.0 * 0.095 * 67.3_f32.to_radians().cos() / (2.2 * 4e-4);
    let found = spaces.map(|(left, right)| {
        let sum: f32 = (left..right).map(|x| height(&fluid, x)).sum();
        let gap = (right - left) as f32;
        sum / gap - climb / gap
    });
    assert!((found[0] - found[2]).abs() < 0.5, "{found:?}");
    assert!((found[1] - found[2]).abs() < 0.5, "{found:?}");
}

#[test]
fn solid_cells_stay_empty_and_open_ones_fill() {
    let mut fluid = Drops::new(20, 20);
    fluid.fill(|_, y| y < 8);
    fluid.set_solid(|x, _| x == 5);
    for _ in 0..50 {
        fluid.step();
    }
    for y in 0..20 {
        assert_eq!(fluid.density()[y * 20 + 5], 0.0);
        assert_eq!(fluid.velocity()[y * 20 + 5], [0.0; 2]);
    }
    fluid.set_solid(|_, _| false);
    let (vapor, _) = sides();
    assert!((fluid.density()[5] - vapor).abs() < 1e-5);
}
