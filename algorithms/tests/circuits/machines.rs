use algorithms::circuits::machines::{Machine, Plant};

/// Scans every 10 ms.
fn run(machine: &mut Machine, seconds: f64) {
    (0..(100.0 * seconds) as u32).for_each(|_| machine.scan(10));
}

fn press(machine: &mut Machine, button: usize) {
    for _ in 0..2 {
        machine.wires[button] ^= true;
        run(machine, 0.1);
    }
}

#[test]
fn the_motor_starts_gets_ready_and_stops() {
    let mut machine = Machine::motor();
    let speed = |machine: &Machine| match machine.plant {
        Plant::Motor { speed, .. } => speed,
        _ => unreachable!(),
    };
    run(&mut machine, 1.0);
    assert_eq!(speed(&machine), 0.0);
    press(&mut machine, 0);
    run(&mut machine, 1.5);
    assert!(speed(&machine) > 0.9);
    assert_eq!(machine.controller().bits(), [false, true, true, false]);
    run(&mut machine, 1.0);
    assert_eq!(machine.controller().bits(), [false, true, true, true]);
    press(&mut machine, 1);
    run(&mut machine, 3.0);
    assert!(speed(&machine) < 0.01);
    assert_eq!(machine.controller().bits(), [false, true, false, false]);
}

#[test]
fn every_carton_gets_four_boxes() {
    let mut machine = Machine::conveyor();
    press(&mut machine, 0);
    let (mut most, mut full, mut before) = (0, 0, 0);
    for _ in 0..6000 {
        machine.scan(10);
        let Plant::Conveyor { inside, .. } = machine.plant else {
            unreachable!()
        };
        most = most.max(inside);
        full += u32::from(inside == 4 && before == 3);
        before = inside;
    }
    assert_eq!(most, 4);
    assert!(full >= 8, "{full}");
}

#[test]
fn an_empty_tank_gives_an_alarm() {
    let mut machine = Machine::tank();
    // More than the pump can bring.
    machine.plant = Plant::Tank {
        level: 0.4,
        taken: 1.0,
    };
    run(&mut machine, 10.0);
    assert_eq!(machine.controller().bits(), [false, false, true, true]);
    assert!(matches!(machine.plant, Plant::Tank { level, .. } if level == 0.0));
}

#[test]
fn every_program_can_be_read() {
    let machines = [
        Machine::motor(),
        Machine::conveyor(),
        Machine::tank(),
        Machine::bench(),
    ];
    for machine in machines {
        let program = machine.program();
        assert_eq!(program.len(), machine.controller().rungs().len());
        assert!(program.iter().all(|line| line.contains(" = ")));
    }
    assert_eq!(
        Machine::conveyor().program(),
        [
            "Start | Run & Stop = Coil Run",
            "Beam = Count Full 4 Next",
            "Full = Delay Next 1500",
            "Run & /Full = Coil Belt",
        ]
    );
}
