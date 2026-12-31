use algorithms::mechanics::muscle::elbow::{Elbow, Nerves};
use algorithms::mechanics::muscle::fatigue::{Fatigue, endurance};
use algorithms::mechanics::muscle::pennate::Pennate;

fn muscle(degrees: f64) -> Pennate {
    Pennate::new(1.5e-4, 0.2, 0.024, degrees.to_radians())
}

#[test]
fn slanted_fibers_are_stronger_and_slower() {
    let [straight, feather] = [0.0, 22.0].map(muscle);
    // Both are 20 cm long and have the same volume.
    for m in [straight, feather] {
        assert!((m.whole(1.0) - 0.2).abs() < 1e-12);
        assert!((m.area * m.fiber - 1.5e-4).abs() < 1e-12);
    }
    let force = |m: &Pennate| m.force(1.0, 1.0, 0.0);
    assert!(force(&feather) > 2.5 * force(&straight));
    // With a light load, the straight one is faster, and it gets shorter by more.
    let run = |mut m: Pennate| {
        let start = m.whole(1.0);
        let mut fastest = 0.0_f64;
        for _ in 0..400 {
            let before = m.whole(m.length);
            m.advance(1.0, 20.0, 1e-3);
            fastest = fastest.max((before - m.whole(m.length)) / 1e-3);
        }
        (fastest, start - m.whole(m.length))
    };
    let ((fast, far), (slow, near)) = (run(straight), run(feather));
    assert!(
        fast > 1.5 * slow && far > 1.5 * near,
        "{fast} {far} and {slow} {near}"
    );
}

#[test]
fn turning_fibers_work_like_a_gear() {
    let m = muscle(25.0);
    for length in [0.6, 0.8, 1.0, 1.2] {
        let step = 1e-6;
        let along = (m.whole(length + step) - m.whole(length - step)) / (2.0 * step * m.fiber);
        assert!((along * m.angle(length).cos() - 1.0).abs() < 1e-6);
        // What the fibers put in comes out at the end of the muscle.
        let speed = 0.2;
        let [out, fibers] = [m.force(0.7, length, speed), {
            m.force(0.7, length, speed) / m.angle(length).cos()
        }];
        assert!((out * along - fibers).abs() < 1e-6 * fibers);
    }
    assert!(m.angle(0.7) > m.angle(1.0));
}

/// Measured for elbows by L. A. Frey Law and K. G. Avin, *Endurance time is joint-specific*, 2010:
/// 17.98 seconds times the part of the strength to the power of -2.21.
#[test]
fn a_weight_can_be_held_as_long_as_measured() {
    for part in [0.3, 0.5, 0.7_f64] {
        let measured = 17.98 * part.powf(-2.21);
        let ratio = endurance(part) / measured;
        assert!((0.7..1.5).contains(&ratio), "{part}: {ratio}");
        let mut fatigue = Fatigue::default();
        let mut time = 0.0;
        while fatigue.left() > part {
            fatigue.advance(part, 0.1);
            time += 0.1;
        }
        assert!((time - endurance(part)).abs() < 0.2);
    }
}

#[test]
fn a_tired_arm_lets_the_weight_down() {
    let mut arm = Elbow::new();
    arm.load = 9.0;
    arm.nerves = Nerves::Hold {
        angle: 1.5,
        tension: 0.0,
    };
    arm.advance(2.0);
    assert!((arm.angle - 1.5).abs() < 0.02);
    let part = arm.units[0].activation;
    arm.tires = 20.0;
    let expected = endurance(part) / arm.tires;
    arm.advance(0.8 * expected);
    assert!((arm.angle - 1.5).abs() < 0.05, "it still holds");
    arm.advance(0.4 * expected + 2.0);
    assert!(arm.angle < 1.2, "{}", arm.angle);
}
