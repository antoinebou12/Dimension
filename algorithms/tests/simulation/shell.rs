use algorithms::simulation::shell::{Bar, Material, Press, Shell};
use std::f64::consts::TAU;

/// Moves in short steps, and slows down what still swings.
fn calm_down(shell: &mut Shell, time: f64, drag: f64) {
    shell.drag = drag;
    shell.step(time);
}

fn holds(shell: &mut Shell, held: impl Fn([f64; 3]) -> Option<[f64; 3]>) {
    for i in 0..shell.points.len() {
        shell.held[i] = held(shell.points[i]);
    }
}

#[test]
fn a_strip_hangs_down_as_far_as_the_beam_formula_says() {
    let material = Material::rubber(0.006);
    let long = 0.1;
    let mut strip = Shell::strip([long, 0.03], [12, 4], material);
    strip.gravity = [0.0, -9.81, 0.0];
    // The first two rows are clamped, so the free part starts at the second one.
    let clamp = long / 12.0;
    holds(&mut strip, |p| (p[0] < 1.01 * clamp).then_some([0.0; 3]));
    calm_down(&mut strip, 1.5, 12.0);
    let load = 9.81 * material.density * material.thickness;
    // A clamped edge can not bend, but the hinge on it can: half a triangle more.
    let free = long - 0.5 * clamp;
    let expected = load * free.powi(4) / (8.0 * material.bending_stiffness());
    let found = -strip.points.last().unwrap()[1];
    assert!(strip.motion() < 1e-9);
    assert!(
        (found - expected).abs() < 0.12 * expected,
        "{found} instead of {expected}"
    );
}

/// Pulls a strip of metal until its strain is `strain`, and returns the stress on the way.
fn pull(strip: &mut Shell, strain: f64, steps: usize) -> Vec<[f64; 2]> {
    let (long, area) = (0.1, 0.02 * 0.001);
    let ends = strip.points.iter().map(|p| p[0]).fold(0.0, f64::max);
    let speed = if ends > long * (1.0 + strain) {
        -4.0
    } else {
        4.0
    };
    holds(strip, |p| {
        if p[0] < 1e-9 {
            Some([0.0; 3])
        } else {
            (p[0] > ends - 1e-9).then_some([speed, 0.0, 0.0])
        }
    });
    let time = (long * (1.0 + strain) - ends).abs() / 4.0;
    let mut curve = Vec::new();
    for _ in 0..steps {
        strip.step(time / steps as f64);
        let now = strip.points.iter().map(|p| p[0]).fold(0.0, f64::max);
        let held = |i: &usize| strip.held[*i] == Some([speed, 0.0, 0.0]);
        let force: f64 = (0..strip.points.len())
            .filter(held)
            .map(|i| -strip.force(i)[0])
            .sum();
        curve.push([now / long - 1.0, force / area]);
    }
    curve
}

#[test]
fn metal_springs_back_only_by_its_elastic_part() {
    let material = Material::aluminium(0.001);
    let mut strip = Shell::strip([0.1, 0.02], [20, 4], material);
    strip.drag = 2e4;
    // In the elastic part, the stress is Young's modulus times the strain.
    let start = pull(&mut strip, 0.001, 10);
    let [strain, stress] = start[9];
    assert!((stress - material.young * strain).abs() < 0.1 * stress);
    // Then it yields, and hardens.
    let flow = pull(&mut strip, 0.05, 40);
    let [strain, stress] = flow[39];
    let expected = material.yield_stress + material.hardening * (strain - stress / material.young);
    assert!(
        (stress - expected).abs() < 0.12 * expected,
        "{stress} instead of {expected}"
    );
    // Without the pull, only the elastic part goes back.
    strip.held.fill(None);
    strip.step(0.002);
    let rest = strip.points.iter().map(|p| p[0]).fold(f64::MIN, f64::max)
        - strip.points.iter().map(|p| p[0]).fold(f64::MAX, f64::min);
    let left = rest / 0.1 - 1.0;
    let expected = (1.0 + strain) * (-stress / material.young).exp() - 1.0;
    assert!(
        (left - expected).abs() < 0.0015,
        "{left} instead of {expected}"
    );
}

#[test]
fn rubber_springs_back_completely() {
    let mut strip = Shell::strip([0.1, 0.02], [10, 2], Material::rubber(0.003));
    for p in &mut strip.points {
        // Rolled up to a part of a cylinder, and longer than before.
        let angle = p[0] / 0.05;
        *p = [0.06 * angle.sin(), 0.06 * (1.0 - angle.cos()), p[2]];
    }
    calm_down(&mut strip, 1.0, 20.0);
    let [first, last] = [strip.points[0], *strip.points.last().unwrap()];
    let way = [0, 1, 2].map(|k| (first[k] - last[k]).powi(2));
    let straight = way.iter().sum::<f64>().sqrt();
    assert!((straight - (0.1f64.powi(2) + 0.02f64.powi(2)).sqrt()).abs() < 1e-4);
}

#[test]
fn a_tube_needs_as_much_force_as_the_formulas_say() {
    let (radius, height, thickness) = (0.025, 0.08, 0.0012);
    let mut material = Material::aluminium(thickness);
    // The formulas are for a metal that does not harden.
    material.hardening = 0.0;
    let mut tube = Shell::tube(radius, height, [28, 16], material);
    tube.floor = Some(0.0);
    tube.press = Some(Press {
        height,
        speed: 15.0,
        force: 0.0,
    });
    let way = 0.6 * height;
    let forces: Vec<_> = (0..60)
        .map(|_| {
            tube.step(way / 15.0 / 60.0);
            tube.press.unwrap().force
        })
        .collect();
    // First the whole ring has to yield. The plates hold its ends, so it can not get wider there, and
    // such a sheet yields at 2 / √3 times the yield stress of a free bar.
    let peak = forces.iter().copied().fold(0.0, f64::max);
    let ring = 2.0 / 3f64.sqrt() * material.yield_stress * TAU * radius * thickness;
    assert!((peak / ring - 1.0).abs() < 0.05, "{peak} instead of {ring}");
    // After that, one fold after the other needs less. Abramowicz and Jones, 1984, for the mean. This
    // coarse net is up to a third too stiff, and a finer one comes closer.
    let mean = forces.iter().sum::<f64>() / 60.0;
    let moment = material.yield_stress * thickness.powi(2) / (2.0 * 3f64.sqrt());
    let expected = moment * (20.79 * (2.0 * radius / thickness).sqrt() + 11.9) / 0.86;
    assert!(
        (0.85..1.35).contains(&(mean / expected)),
        "{mean} instead of {expected}"
    );
    assert!(tube.points.iter().flatten().all(|c| c.abs() < 0.1));
}

#[test]
fn a_free_sheet_does_not_move_by_itself() {
    let mut dome = Shell::dome(0.03, 0.01, 6, Material::rubber(0.002));
    for (p, v) in dome.points.iter().zip(&mut dome.velocities) {
        *v = [30.0 * p[1], 20.0 * p[2], -10.0 * p[0]];
    }
    let before = dome.momentum();
    dome.step(0.05);
    let after = dome.momentum();
    for k in 0..3 {
        assert!((before[k] - after[k]).abs() < 1e-12);
    }
}

#[test]
fn a_thin_dome_stays_inside_out_and_a_thick_one_jumps_back() {
    let height = |thickness: f64| {
        let mut dome = Shell::dome(0.03, 0.012, 8, Material::rubber(thickness));
        for p in &mut dome.points {
            p[1] = -p[1];
        }
        calm_down(&mut dome, 0.4, 30.0);
        let edge = dome.points.last().unwrap()[1];
        dome.points[0][1] - edge
    };
    assert!(height(0.001) < -0.008);
    assert!(height(0.006) > 0.01);
}

#[test]
fn a_bar_gets_harder_and_remembers_how_far_it_flowed() {
    let material = Material::aluminium(0.001);
    let mut bar = Bar::new(material);
    let (young, hardening) = (material.young, material.hardening);
    let top = bar.pull(0.03);
    // Behind the yield stress, the curve has the slope E H / (E + H).
    let elastic = material.yield_stress / young;
    let slope = young * hardening / (young + hardening);
    let expected = material.yield_stress + slope * (0.03 - elastic);
    assert!((top - expected).abs() < 1e-6 * expected);
    // Without a pull, it goes back along the first slope.
    assert!((bar.rest - (0.03 - top / young)).abs() < 1e-12);
    assert!(bar.pull(bar.rest).abs() < 1.0);
    // And it only starts to flow again at the last stress.
    let flowed = bar.flowed;
    bar.pull(0.03);
    assert!((bar.flowed - flowed).abs() < 1e-12);
    bar.pull(0.031);
    assert!(bar.flowed > flowed);
}
