use algorithms::circuits::nodal::Kind::*;
use algorithms::circuits::nodal::Rule::*;
use algorithms::circuits::nodal::*;
use algorithms::more_statistic::Pcg32;

fn settled(parts: Vec<Part>) -> Circuit {
    let mut circuit = Circuit::new(parts).unwrap();
    circuit.settle().unwrap();
    circuit
}

fn battery(volts: f64) -> Part {
    Part::new(Voltage(Wave::Steady(volts)), 1, 0)
}

/// Sum of the currents that leave each node, and of the power that all parts take.
fn balance(circuit: &Circuit) -> (Vec<f64>, f64) {
    let mut leaving = vec![0.0; circuit.nodes() + 1];
    let mut power = 0.0;
    for (i, part) in circuit.parts().iter().enumerate() {
        let current = circuit.current(i);
        leaving[part.a] += current;
        leaving[part.b] -= current;
        power += current * (circuit.voltage(part.a) - circuit.voltage(part.b));
    }
    (leaving, power)
}

#[test]
fn a_bridge_matches_the_law_of_ohm() {
    let bridge = |unknown: f64| {
        settled(vec![
            battery(10.0),
            Part::new(Resistor(100.0), 1, 2),
            Part::new(Resistor(200.0), 2, 0),
            Part::new(Resistor(150.0), 1, 3),
            Part::new(Resistor(unknown), 3, 0),
            Part::new(Resistor(50.0), 2, 3),
        ])
    };
    // Balanced: 100 / 200 = 150 / 300.
    assert!(bridge(300.0).current(5).abs() < 1e-15);
    // Otherwise, each side is a source with a resistor (Thévenin).
    let (left, right) = (10.0 * 200.0 / 300.0, 10.0 * 450.0 / 600.0);
    let inner = 100.0 * 200.0 / 300.0 + 150.0 * 450.0 / 600.0;
    let wanted = (left - right) / (inner + 50.0);
    assert!((bridge(450.0).current(5) - wanted).abs() < 1e-14);
}

#[test]
fn currents_and_power_add_up_to_zero_in_any_network() {
    let mut random = Pcg32::new(1);
    for _ in 0..50 {
        let nodes = 2 + random.below(8) as usize;
        let mut parts = vec![battery(12.0)];
        for node in 1..=nodes {
            let ohms = 1.0 + 999.0 * random.unit();
            parts.push(Part::new(Resistor(ohms), node, node - 1));
        }
        for _ in 0..2 * nodes {
            // Not at the battery itself, because a diode there would take any current.
            let mut behind = || match random.below(nodes as u32) as usize {
                0 => 0,
                node => node + 1,
            };
            let (a, b) = (behind(), behind());
            let kind = match random.below(4) {
                0 => Current(0.1 * random.unit()),
                1 => Diode,
                2 => Capacitor(1e-6),
                _ => Resistor(1.0 + 999.0 * random.unit()),
            };
            parts.push(Part::new(kind, a, b));
        }
        let mut circuit = Circuit::new(parts).unwrap();
        for _ in 0..5 {
            circuit.step(1e-4, Trapezoidal).unwrap();
            let (leaving, power) = balance(&circuit);
            assert!(leaving.iter().all(|sum| sum.abs() < 1e-8), "{leaving:?}");
            assert!(power.abs() < 1e-6, "{power}");
        }
    }
}

/// The largest error of the voltage at a node, compared to a formula, over 20 ms.
fn largest_error(
    parts: &[Part],
    node: usize,
    steps: u32,
    rule: Rule,
    exact: impl Fn(f64) -> f64,
) -> f64 {
    let mut circuit = Circuit::new(parts.to_vec()).unwrap();
    let mut worst = 0.0_f64;
    for _ in 0..steps {
        circuit.step(0.02 / f64::from(steps), rule).unwrap();
        worst = worst.max((circuit.voltage(node) - exact(circuit.time())).abs());
    }
    worst
}

#[test]
fn both_rules_reach_the_exact_curves_with_their_order() {
    // 1 kΩ and 4.7 µF. The voltage goes to 5 V with e⁻ᵗᐟᴿᶜ.
    let rc = [
        battery(5.0),
        Part::new(Resistor(1000.0), 1, 2),
        Part::new(Capacitor(4.7e-6), 2, 0),
    ];
    let rc_exact = |t: f64| 5.0 * (1.0 - (-t / 4.7e-3).exp());
    // 10 Ω, 100 mH and 10 µF. The voltage overshoots and rings.
    let rlc = [
        battery(5.0),
        Part::new(Resistor(10.0), 1, 2),
        Part::new(Inductor(0.1), 2, 3),
        Part::new(Capacitor(1e-5), 3, 0),
    ];
    let rlc_exact = |t: f64| {
        let (damping, natural) = (10.0 / 0.2, 1.0 / (0.1_f64 * 1e-5));
        let turn = (natural - damping * damping).sqrt();
        let wave = (turn * t).cos() + damping / turn * (turn * t).sin();
        5.0 * (1.0 - (-damping * t).exp() * wave)
    };
    for (rule, factor) in [(BackwardEuler, 2.0), (Trapezoidal, 4.0)] {
        for (parts, node, exact) in [
            (&rc[..], 2, &rc_exact as &dyn Fn(f64) -> f64),
            (&rlc[..], 3, &rlc_exact),
        ] {
            let [coarse, fine] = [4000, 8000].map(|n| largest_error(parts, node, n, rule, exact));
            assert!(
                (coarse / fine - factor).abs() < 0.1 * factor,
                "{rule:?}: {coarse} {fine}"
            );
        }
    }
    assert!(largest_error(&rlc, 3, 8000, Trapezoidal, rlc_exact) < 1e-4);
}

#[test]
fn only_the_trapezoidal_rule_keeps_an_oscillation() {
    let parts = [
        battery(1.0),
        Part::new(Inductor(1e-3), 1, 2),
        Part::new(Capacitor(1e-6), 2, 0),
    ];
    for (rule, highest) in [(Trapezoidal, 2.0), (BackwardEuler, 1.0)] {
        let mut circuit = Circuit::new(parts.to_vec()).unwrap();
        let mut last = 0.0_f64;
        for step in 0..20_000 {
            circuit.step(2e-6, rule).unwrap();
            if step >= 19_000 {
                last = last.max(circuit.voltage(2));
            }
        }
        assert!((last - highest).abs() < 0.01, "{rule:?}: {last}");
    }
}

#[test]
fn a_rectifier_lets_one_direction_through() {
    let mut circuit = Circuit::new(vec![
        Part::new(Voltage(Wave::Sine(10.0, 50.0)), 1, 0),
        Part::new(Diode, 1, 2),
        Part::new(Capacitor(1e-4), 2, 0),
        Part::new(Resistor(1000.0), 2, 0),
    ])
    .unwrap();
    let (mut low, mut high) = (f64::INFINITY, 0.0_f64);
    for _ in 0..4000 {
        circuit.step(2.5e-5, Trapezoidal).unwrap();
        let current = circuit.current(1);
        let voltage = circuit.voltage(1) - circuit.voltage(2);
        let curve = 1e-12 * ((voltage / 0.025_85).exp() - 1.0);
        assert!((current - curve).abs() < 1e-6 * (1.0 + curve.abs()));
        if circuit.time() > 0.04 {
            low = low.min(circuit.voltage(2));
            high = high.max(circuit.voltage(2));
        }
    }
    // The diode takes about 0.7 V. The capacitor holds the voltage up for almost 20 ms.
    assert!(
        (9.2..9.5).contains(&high) && (7.6..8.2).contains(&low),
        "{low} {high}"
    );
}

#[test]
fn sources_follow_their_waves() {
    assert_eq!(Wave::Square(3.0, 100.0).at(0.001), 3.0);
    assert_eq!(Wave::Square(3.0, 100.0).at(0.006), 0.0);
    assert!((Wave::Sine(2.0, 50.0).at(0.005) - 2.0).abs() < 1e-12);
    let mut circuit = settled(vec![
        Part::new(Current(0.002), 0, 1),
        Part::new(Resistor(500.0), 1, 0),
    ]);
    assert!((circuit.voltage(1) - 1.0).abs() < 1e-12);
    circuit.change(1, Resistor(1500.0)).unwrap();
    circuit.settle().unwrap();
    assert!((circuit.voltage(1) - 3.0).abs() < 1e-12);
}

#[test]
fn impossible_circuits_name_their_problem() {
    let error = |parts: Vec<Part>| match Circuit::new(parts) {
        Ok(mut circuit) => circuit.settle().unwrap_err(),
        Err(error) => error,
    };
    let zero = Part::new(Resistor(0.0), 1, 0);
    assert_eq!(
        error(vec![battery(1.0), zero]),
        CircuitError::Value { part: 1 }
    );
    let floating = Part::new(Resistor(1.0), 2, 3);
    assert_eq!(
        error(vec![battery(1.0), floating]),
        CircuitError::Voltage { node: 3 }
    );
    assert_eq!(
        error(vec![battery(1.0), battery(2.0)]),
        CircuitError::Current { part: 1 }
    );
    // No current flows into a full capacitor, so nothing holds the node behind it.
    let blocked = Part::new(Capacitor(1e-6), 1, 2);
    assert_eq!(
        error(vec![battery(1.0), blocked]),
        CircuitError::Voltage { node: 2 }
    );
    assert!(Circuit::new(vec![]).unwrap().settle().is_ok());
}
