use algorithms::circuits::ladder::Contact::*;
use algorithms::circuits::ladder::Output::*;
use algorithms::circuits::ladder::*;
use algorithms::more_statistic::Pcg32;

fn rung(blocks: &[&[Contact]], output: Output) -> Rung {
    let blocks = blocks.iter().map(|block| block.to_vec()).collect();
    Rung { blocks, output }
}

/// Runs a program with one input, and returns one bit after each scan.
fn answers(program: Vec<Rung>, bits: usize, bit: Bit, inputs: &str) -> String {
    let mut controller = Controller::new(program, bits).unwrap();
    let on = |input| controller.scan(&[input == '1'], 10)[bit];
    inputs
        .chars()
        .map(on)
        .map(|b| if b { '1' } else { '0' })
        .collect()
}

#[test]
fn contacts_are_and_and_or() {
    // Any formula can be written as a list of conditions that must all be true.
    let program = vec![rung(
        &[&[Open(0), Closed(1)], &[Open(2)], &[Closed(0), Open(1)]],
        Coil(3),
    )];
    let mut controller = Controller::new(program, 4).unwrap();
    for number in 0..8 {
        let [a, b, c] = [0, 1, 2].map(|bit| number >> bit & 1 == 1);
        assert_eq!(
            controller.scan(&[a, b, c], 1)[3],
            (a || !b) && c && (!a || b)
        );
    }
    // Without contacts, there is always power.
    assert_eq!(answers(vec![rung(&[], Coil(1))], 2, 1, "01"), "11");
}

#[test]
fn a_latch_holds_and_stop_wins() {
    let program = vec![rung(&[&[Open(0), Open(2)], &[Closed(1)]], Coil(2))];
    let mut controller = Controller::new(program, 3).unwrap();
    let mut random = Pcg32::new(1);
    let mut motor = false;
    for _ in 0..1000 {
        let [start, stop] = [0; 2].map(|_| random.below(4) == 0);
        motor = (start || motor) && !stop;
        assert_eq!(controller.scan(&[start, stop], 10)[2], motor);
    }
}

#[test]
fn a_delay_needs_power_without_a_break() {
    let delay = |ms| vec![rung(&[&[Open(0)]], Delay(1, ms))];
    assert_eq!(answers(delay(30), 2, 1, "0111011111100"), "0000000011100");
    assert_eq!(answers(delay(0), 2, 1, "0110"), "0110");
    let mut controller = Controller::new(delay(30), 2).unwrap();
    controller.scan(&[true], 10);
    controller.scan(&[true], u32::MAX);
    assert_eq!(
        controller.memories()[0],
        Memory {
            power: true,
            value: 30
        }
    );
}

#[test]
fn edges_and_counters_see_each_press_once() {
    assert_eq!(
        answers(vec![rung(&[&[Open(0)]], Rise(1))], 2, 1, "0111011"),
        "0100010"
    );
    let counter = Count {
        done: 1,
        wanted: 2,
        reset: 2,
    };
    let program = vec![rung(&[&[Open(0)]], counter)];
    assert_eq!(answers(program.clone(), 3, 1, "0110110010"), "0000111111");
    // The reset wins over a press at the same time.
    let mut controller = Controller::new(program, 3).unwrap();
    for (press, value) in [(true, 1), (false, 1), (true, 2), (false, 2), (true, 3)] {
        controller.scan(&[press], 10);
        assert_eq!(controller.memories()[0].value, value);
    }
    let last = vec![rung(&[&[Open(0)]], counter), rung(&[], Coil(2))];
    assert_eq!(answers(last, 3, 1, "10101010"), "00000000");
}

#[test]
fn rungs_run_from_top_to_bottom() {
    // Upward, a signal needs one more scan for each rung.
    let down = vec![rung(&[&[Open(0)]], Coil(1)), rung(&[&[Open(1)]], Coil(2))];
    let up = vec![rung(&[&[Open(1)]], Coil(2)), rung(&[&[Open(0)]], Coil(1))];
    assert_eq!(answers(down, 3, 2, "0110"), "0110");
    assert_eq!(answers(up, 3, 2, "0110"), "0011");
    // If two rungs write the same bit, only the last one counts.
    let twice = vec![rung(&[&[Open(0)]], Coil(1)), rung(&[&[Closed(0)]], Coil(1))];
    assert_eq!(answers(twice, 2, 1, "01"), "10");
    let hold = vec![
        rung(&[&[Open(0)]], Set(1)),
        rung(&[&[Open(1)]], Delay(2, 20)),
        rung(&[&[Open(2)]], Reset(1)),
    ];
    assert_eq!(answers(hold, 3, 1, "0100000"), "0110000");
}

#[test]
fn a_program_only_uses_bits_that_exist() {
    let new = |rung| Controller::new(vec![rung], 2).unwrap_err();
    assert_eq!(new(rung(&[&[Open(2)]], Coil(0))), UnknownBit(2));
    assert_eq!(new(rung(&[], Coil(3))), UnknownBit(3));
    let counter = Count {
        done: 1,
        wanted: 1,
        reset: 4,
    };
    assert_eq!(new(rung(&[], counter)), UnknownBit(4));
}
