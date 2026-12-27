use algorithms::mechanics::friction::{Puck, Support};
use algorithms::mechanics::friction_heat::{HeatedTable, Tabletop, Warmth};

const FACE: Support = Support::Ring(0.0);
const RIM: Support = Support::Ring(1.0);
const START: f64 = 30.0;
const STEP: f64 = 1.0 / 120.0;

/// A thin layer of metal with a width of 24 cm.
const TOP: Tabletop = Tabletop {
    side: 96,
    cell: 0.0025,
    capacity: 25.0,
    spreading: 4e-5,
};
/// The same layer, but heat stays where it is.
const STILL: Tabletop = Tabletop {
    spreading: 0.0,
    ..TOP
};

/// Loses 2.25 J until it stops, after 1.53 s on its rim and after 2.29 s on its face.
fn puck(support: Support) -> Puck {
    Puck {
        mass: 1.0,
        radius: 0.1,
        press: 9.81,
        friction: 0.1,
        support,
    }
}

fn after(top: Tabletop, support: Support, step: f64, steps: usize) -> (HeatedTable, Warmth) {
    let mut table = HeatedTable::new(top, puck(support), START).unwrap();
    let mut warmth = table.cold();
    for _ in 0..steps {
        table.step(&mut warmth, step);
    }
    (table, warmth)
}

fn hottest(warmth: &Warmth) -> f64 {
    warmth.rise.iter().copied().fold(0.0, f64::max)
}

/// Distance of a cell from the middle, in meters.
fn distance(top: Tabletop, i: usize) -> f64 {
    let from_middle = |k: usize| (k as f64 + 0.5 - 0.5 * top.side as f64) * top.cell;
    from_middle(i % top.side).hypot(from_middle(i / top.side))
}

#[test]
fn the_table_holds_what_the_puck_has_lost() {
    for top in [TOP, STILL] {
        for support in [FACE, Support::Ring(0.4), RIM, Support::Center] {
            let puck = puck(support);
            let mut table = HeatedTable::new(top, puck, START).unwrap();
            let mut warmth = table.cold();
            assert_eq!(table.energy(&warmth), 0.0);
            for i in 1..=480 {
                table.step(&mut warmth, STEP);
                let lost = puck.spin(START, f64::from(i) * STEP).unwrap().lost;
                let heat = table.energy(&warmth);
                assert!((heat - lost).abs() < 1e-8, "{support:?}: {heat} and {lost}");
            }
            // A point has no lever, so it does no work.
            let expected = if support == Support::Center {
                0.0
            } else {
                2.25
            };
            assert!((table.energy(&warmth) - expected).abs() < 1e-8);
        }
    }
}

#[test]
fn steps_and_cells_of_any_size_bring_the_same_energy() {
    // The puck stops somewhere inside of a step, and long steps are split up for the heat.
    for (step, steps) in [(0.7, 5), (0.1, 30), (1.0 / 37.0, 111), (1e-3, 3000)] {
        for support in [FACE, RIM] {
            let (table, warmth) = after(TOP, support, step, steps);
            assert!((table.energy(&warmth) - 2.25).abs() < 1e-8, "{step}");
        }
    }
    let mut hot = vec![];
    for side in [48, 96, 192] {
        let top = Tabletop {
            side,
            cell: 0.24 / side as f64,
            ..STILL
        };
        let [face, rim] = [FACE, RIM].map(|support| {
            let (table, warmth) = after(top, support, 0.1, 30);
            assert!((table.energy(&warmth) - 2.25).abs() < 1e-8, "{side}");
            hottest(&warmth)
        });
        hot.push((face, rim));
    }
    // A rim has the width of a cell. With half of it, the same energy makes it about twice as hot.
    // Not exactly, because whole cells never fill a circle evenly. The face does not depend on the grid.
    for pair in hot.windows(2) {
        assert!((pair[1].0 / pair[0].0 - 1.0).abs() < 0.05, "{hot:?}");
        assert!((1.6..2.4).contains(&(pair[1].1 / pair[0].1)), "{hot:?}");
    }
}

#[test]
fn heat_that_stays_shows_where_friction_works() {
    let (_, face) = after(STILL, FACE, STEP, 480);
    let (_, rim) = after(STILL, RIM, STEP, 480);
    // The energy per area of the face is `3 Q r / (2π R³)`, because the outer parts slide faster.
    let slope = 3.0 * 2.25 / (2.0 * std::f64::consts::PI * 0.1_f64.powi(3)) / STILL.capacity;
    for (i, (face, rim)) in face.rise.iter().zip(&rim.rise).enumerate() {
        let r = distance(STILL, i);
        if r <= 0.1 {
            assert!((face / (slope * r) - 1.0).abs() < 2e-3, "{r}: {face}");
        } else {
            assert_eq!(*face, 0.0);
        }
        assert_eq!(*rim > 0.0, (r - 0.1).abs() <= 0.5 * STILL.cell, "{r}");
    }
    assert!((hottest(&face) - 4.3).abs() < 0.05, "{}", hottest(&face));
    // The cells of the rim share the same energy, and there are about as many as fit on its line.
    let cells = rim.rise.iter().filter(|&&rise| rise > 0.0).count() as f64;
    let each = 2.25 / cells / (STILL.capacity * STILL.cell * STILL.cell);
    assert!((hottest(&rim) / each - 1.0).abs() < 0.015, "{each}");
    let line = 2.0 * std::f64::consts::PI * 0.1 / STILL.cell;
    assert!((cells / line - 1.0).abs() < 0.1, "{cells} {line}");
}

#[test]
fn heat_spreads_at_the_speed_of_the_theory() {
    // Far away from the edges, the mean square of the distance grows by 4 α t in a plane.
    let wide = Tabletop { side: 200, ..TOP };
    for support in [FACE, RIM] {
        let (mut table, mut warmth) = after(wide, support, STEP, 300);
        let spread = |warmth: &Warmth| {
            let sum: f64 = warmth.rise.iter().sum();
            let squares = warmth.rise.iter().enumerate();
            squares
                .map(|(i, rise)| rise * distance(wide, i).powi(2))
                .sum::<f64>()
                / sum
        };
        let (before, hot) = (spread(&warmth), hottest(&warmth));
        for _ in 0..240 {
            let last = hottest(&warmth);
            table.step(&mut warmth, STEP);
            // The puck rests, so nothing gets hotter any more.
            assert!(hottest(&warmth) <= last);
        }
        let growth = spread(&warmth) - before;
        assert!((growth / (4.0 * 4e-5 * 2.0) - 1.0).abs() < 1e-6, "{growth}");
        assert!(hottest(&warmth) < 0.9 * hot);
        assert!((table.energy(&warmth) - 2.25).abs() < 1e-8);
    }
}

#[test]
fn an_even_temperature_stays_even() {
    let mut table = HeatedTable::new(TOP, puck(Support::Center), START).unwrap();
    let mut warmth = table.cold();
    for even in [0.0, 7.0] {
        warmth.rise.fill(even);
        for _ in 0..50 {
            table.step(&mut warmth, STEP);
        }
        assert!(warmth.rise.iter().all(|&rise| rise == even));
    }
}

#[test]
fn quick_spreading_and_long_steps_stay_calm() {
    // One explicit step would be 48 times too long here.
    let quick = Tabletop {
        side: 48,
        cell: 0.005,
        spreading: 1e-3,
        ..TOP
    };
    let (table, warmth) = after(quick, RIM, 0.3, 200);
    assert!((table.energy(&warmth) - 2.25).abs() < 1e-8);
    // After a minute, it is equally warm everywhere.
    let mean = 2.25 / (0.24 * 0.24 * 25.0);
    for rise in &warmth.rise {
        assert!((rise / mean - 1.0).abs() < 1e-3, "{rise} {mean}");
    }
}

#[test]
fn impossible_tables_give_no_answer() {
    let table = |top, puck, start| HeatedTable::new(top, puck, start).is_some();
    assert!(table(TOP, puck(FACE), START));
    for bad in [-1.0, f64::NAN, f64::INFINITY] {
        assert!(!table(Tabletop { cell: bad, ..TOP }, puck(FACE), START));
        assert!(!table(
            Tabletop {
                capacity: bad,
                ..TOP
            },
            puck(FACE),
            START
        ));
        assert!(!table(
            Tabletop {
                spreading: bad,
                ..TOP
            },
            puck(FACE),
            START
        ));
        assert!(!table(TOP, puck(Support::Ring(bad)), START));
    }
    assert!(!table(TOP, puck(FACE), f64::NAN));
    // Smaller than the puck, without any cell, and with cells larger than the puck.
    for (side, cell) in [(80, 0.0025), (0, 0.0025), (10, 0.2)] {
        let top = Tabletop { side, cell, ..TOP };
        assert!(!table(top, puck(FACE), START), "{side}");
    }
    // Steps that make no sense change nothing.
    let mut table = HeatedTable::new(TOP, puck(FACE), START).unwrap();
    let mut warmth = table.cold();
    for step in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        table.step(&mut warmth, step);
    }
    assert_eq!(warmth, table.cold());
}
