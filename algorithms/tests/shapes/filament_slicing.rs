//! Walls, infill, supports and the path of the nozzle, against areas and volumes that are known.

use algorithms::shapes::slicing::Mesh;
use algorithms::shapes::slicing::filament::{
    FILAMENT, Kind, Layer, Pattern, Settings, infill, program, slice,
};
use algorithms::shapes::slicing::parts::Part;
use algorithms::shapes::slicing::regions::{Loop, area, distance, grow, winding};
use std::f64::consts::PI;

const PATTERNS: [Pattern; 4] = [
    Pattern::Lines,
    Pattern::Grid,
    Pattern::Triangles,
    Pattern::Gyroid,
];

fn near(a: f64, b: f64, error: f64) {
    assert!((a - b).abs() <= error, "{a} is not {b}");
}

fn block(x: f64, y: f64, z: f64) -> Mesh {
    Mesh::blocks(
        &[-0.5 * x, 0.5 * x],
        &[-0.5 * y, 0.5 * y],
        &[0.0, z],
        |_| true,
    )
}

fn length(line: &[[f64; 2]]) -> f64 {
    line.windows(2).map(|pair| distance(pair[0], pair[1])).sum()
}

fn middle([a, b]: [[f64; 2]; 2]) -> [f64; 2] {
    [0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])]
}

/// Cubic millimeters of plastic in all moves.
fn plastic(layers: &[Layer], settings: &Settings) -> f64 {
    let thread = PI * (0.5 * FILAMENT).powi(2);
    program(layers, settings)
        .moves
        .iter()
        .map(|m| thread * m.filament)
        .sum()
}

#[test]
fn a_full_part_takes_its_own_volume_of_plastic() {
    let settings = Settings {
        density: 1.0,
        pattern: Pattern::Lines,
        ..Settings::default()
    };
    for (mesh, error) in [(block(24.0, 18.0, 6.0), 0.02), (Part::Bracket.mesh(), 0.03)] {
        let layers = slice(
            &mesh,
            &Settings {
                supports: false,
                ..settings
            },
        )
        .unwrap();
        near(plastic(&layers, &settings) / mesh.volume(), 1.0, error);
    }
}

#[test]
fn every_pattern_fills_the_share_that_was_asked_for() {
    let side = 120.0;
    let square: Loop = vec![
        [-0.5 * side, -0.5 * side],
        [0.5 * side, -0.5 * side],
        [0.5 * side, 0.5 * side],
        [-0.5 * side, 0.5 * side],
    ];
    for pattern in PATTERNS {
        for density in [0.15, 0.4] {
            let settings = Settings {
                pattern,
                density,
                ..Settings::default()
            };
            let count = 24;
            let lines =
                (0..count).flat_map(|k| infill(std::slice::from_ref(&square), &settings, k));
            let covered: f64 = lines.map(|line| settings.width * length(&line)).sum();
            let share = covered / (f64::from(count as u32) * side * side);
            near(share / density, 1.0, 0.04);
        }
    }
}

#[test]
fn infill_stays_inside_of_the_walls_and_lines_lie_on_lines() {
    for (name, part) in Part::ALL {
        for pattern in PATTERNS {
            let settings = Settings {
                pattern,
                ..Settings::default()
            };
            let layers = slice(&part.mesh(), &settings).unwrap();
            for layer in &layers {
                let room = grow(&layer.inner, 1e-4);
                for line in &layer.infill {
                    assert!(line.iter().all(|&p| winding(&room, p) > 0), "{name}");
                    let steps = line.windows(2).map(|p| middle([p[0], p[1]]));
                    assert!(steps.into_iter().all(|p| winding(&room, p) > 0), "{name}");
                }
            }
        }
    }
    // The pot gets wider with each layer, but its lines stay in the same planes.
    let settings = Settings {
        density: 0.5,
        ..Settings::default()
    };
    let spacing = 2.0 * settings.width / settings.density;
    for layer in slice(&Part::Pot.mesh(), &settings).unwrap() {
        for line in &layer.infill {
            let [d, e] =
                [line[0], line[1]].map(|[x, y]| [x - y, x + y].map(|v| v / 2_f64.sqrt() / spacing));
            let off = |v: f64| (v - v.round()).abs();
            assert!(off(d[0]).max(off(e[0])).min(off(d[1]).max(off(e[1]))) < 1e-6);
        }
    }
}

#[test]
fn an_overhang_is_what_the_layer_below_cannot_carry() {
    // A block of 20 mm on a block of 10 mm.
    let cuts = [-10.0, -5.0, 5.0, 10.0];
    let table = Mesh::blocks(&cuts, &cuts, &[0.0, 6.0, 9.0], |[x, y, z]| {
        z == 1 || (x == 1 && y == 1)
    });
    let settings = Settings::default();
    let layers = slice(&table, &settings).unwrap();
    for (k, layer) in layers.iter().enumerate() {
        // At 45 degrees, a layer reaches as far as it is thick.
        let expected = if k == 10 {
            400.0 - (10.0 + 2.0 * settings.layer).powi(2)
        } else {
            0.0
        };
        near(area(&layer.overhangs), expected, 1e-6);
    }
    // A cone that leans by 50 degrees from upright.
    let far = 5.0 + 10.0 * 50_f64.to_radians().tan();
    let cone = Mesh::revolve(&[[0.0, 0.0], [5.0, 0.0], [far, 10.0], [0.0, 10.0]], 48);
    for (steepest, some) in [(48.0, true), (52.0, false)] {
        let layers = slice(
            &cone,
            &Settings {
                steepest,
                ..settings
            },
        )
        .unwrap();
        assert!(
            layers[1..]
                .iter()
                .all(|layer| (area(&layer.overhangs) > 1e-3) == some)
        );
    }
}

#[test]
fn supports_stand_on_something_and_leave_a_gap() {
    let settings = Settings::default();
    for degrees in [0.0, 30.0, 75.0] {
        let layers = slice(&Part::Arch.mesh().tilted(degrees), &settings).unwrap();
        assert!(layers.iter().any(|layer| !layer.supports.is_empty()));
        for (k, layer) in layers.iter().enumerate() {
            let near_part = grow(&layer.solid, 0.9 * settings.width);
            for &line in &layer.supports {
                assert_eq!(winding(&near_part, middle(line)), 0);
                let Some(below) = k.checked_sub(1).map(|b| &layers[b]) else {
                    continue;
                };
                // Below each end, there is a support, or the part with its gap.
                for end in line {
                    let held = below.supports.iter().any(|[a, b]| {
                        a[0] == end[0] && a[1] <= end[1] + 1e-6 && end[1] <= b[1] + 1e-6
                    });
                    let on_part = winding(&grow(&below.solid, 1.1 * settings.width), end) > 0;
                    let short = distance(line[0], line[1]) < 2.0 * settings.width;
                    assert!(held || on_part || short, "layer {k}, {end:?}");
                }
            }
        }
    }
    // On its back, the arch needs none.
    let layers = slice(&Part::Arch.mesh().tilted(180.0), &settings).unwrap();
    assert!(
        layers
            .iter()
            .all(|l| area(&l.overhangs) < 1e-6 && l.supports.is_empty())
    );
}

#[test]
fn the_nearest_line_first_saves_travel_and_prints_the_same() {
    for (name, part) in Part::ALL {
        let settings = Settings {
            density: 0.3,
            ..Settings::default()
        };
        let layers = slice(&part.mesh(), &settings).unwrap();
        let sorted = program(&layers, &settings);
        let as_found = program(
            &layers,
            &Settings {
                nearest: false,
                ..settings
            },
        );
        for kind in [Kind::Wall, Kind::Infill, Kind::Support] {
            near(
                sorted.length(kind),
                as_found.length(kind),
                1e-6 * as_found.length(kind),
            );
        }
        assert!(
            sorted.length(Kind::Travel) < as_found.length(Kind::Travel),
            "{name}"
        );
        let walls: f64 = layers
            .iter()
            .flat_map(|layer| layer.walls.iter().flatten())
            .map(|l| length(l) + distance(l[0], l[l.len() - 1]))
            .sum();
        near(sorted.length(Kind::Wall), walls, 1e-6 * walls);
    }
}

#[test]
fn the_g_code_tells_the_same_as_the_moves() {
    let settings = Settings::default();
    let layers = slice(&Part::Arch.mesh(), &settings).unwrap();
    let program = program(&layers, &settings);
    assert_eq!(program.starts.len(), layers.len());
    let (mut at, mut filament) = ([0.0; 3], 0.0);
    for (i, step) in program.moves.iter().enumerate() {
        let line = program.line(i);
        let mut words = line.split(' ');
        assert_eq!(
            words.next(),
            Some(if step.kind == Kind::Travel {
                "G0"
            } else {
                "G1"
            })
        );
        for word in words {
            let value: f64 = word[1..].parse().unwrap();
            match &word[..1] {
                "X" => at[0] = value,
                "Y" => at[1] = value,
                "Z" => at[2] = value,
                "E" => filament += value,
                "F" => assert_eq!(value, 60.0 * step.kind.speed()),
                other => panic!("{other} in {line}"),
            }
        }
        for k in 0..3 {
            near(at[k], step.to[k], 0.0051);
        }
    }
    let exact: f64 = program.moves.iter().map(|m| m.filament).sum();
    near(filament / exact, 1.0, 0.001);
    // 10 mm of a line with 0.8 mm × 0.6 mm have the same volume as 2 mm of filament.
    near(
        algorithms::shapes::slicing::filament::filament_for(10.0, &settings),
        1.9956,
        1e-3,
    );
}
