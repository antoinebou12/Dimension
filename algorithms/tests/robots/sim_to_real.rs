use algorithms::more_statistic::Pcg32;
use algorithms::robots::models;
use algorithms::robots::sim_to_real::{Fit, Traits, Trial};
use algorithms::robots::urdf::Robot;

const DESCRIBED: Traits = Traits {
    load: 0.0,
    friction: 1.0,
    delay: 0.0,
};

fn trial(steps: usize) -> Trial {
    let robot = Robot::read(models::ARM).unwrap();
    Trial::new(&robot, "hand", 0.004, steps).unwrap()
}

fn robots(count: usize, seed: u64) -> Vec<Traits> {
    let mut random = Pcg32::new(seed);
    let robots = (0..count).map(|_| DESCRIBED.random(1.0, &mut random));
    robots.collect()
}

#[test]
fn a_test_motion_tells_load_friction_and_delay() {
    let trial = trial(750);
    let model = |numbers: &[f64; 3]| trial.run(&Traits::from_list(*numbers));
    let mut random = Pcg32::new(2);
    let others = robots(4, 3);
    for truth in others.iter().map(|t| [t.load, t.friction, t.delay]) {
        let mut measured = model(&truth);
        // A sensor that is wrong by up to 0.2 degrees.
        for position in &mut measured {
            *position += 0.0035 * (2.0 * random.unit() - 1.0);
        }
        let mut fit = Fit::new([0.0, 1.0, 0.0], Traits::RANGE, &measured, &model);
        let mut rounds = 1;
        while fit.improve(&measured, &model) {
            rounds += 1;
        }
        assert!(rounds < 15);
        for ((found, truth), tolerance) in fit.guess.iter().zip(truth).zip([0.01, 0.05, 0.0005]) {
            assert!((found - truth).abs() < tolerance, "{found} {truth}");
        }
        // Only the noise of the sensor is left: 0.2 degrees / √3.
        assert!(fit.error < 0.0022);
    }
}

#[test]
fn practice_on_many_robots_gives_a_softer_controller_that_fails_less() {
    let trial = trial(500);
    let choices = [12.0, 27.0, 60.0, 135.0, 450.0];
    let one = trial.practice(&choices, &[DESCRIBED]).unwrap();
    let many = trial.practice(&choices, &robots(12, 1)).unwrap();
    // One perfect model rewards the stiffest one.
    assert_eq!((one, many), (450.0, 60.0));
    let average = |stiffness: f64, robots: &[Traits]| {
        let mut trial = trial.clone();
        trial.tune(stiffness);
        robots.iter().map(|r| trial.miss(r)).sum::<f64>() / robots.len() as f64
    };
    // On robots that neither of them has seen before:
    let fresh = robots(12, 99);
    let (bold, robust) = (average(one, &fresh), average(many, &fresh));
    assert!(robust < 0.7 * bold, "{robust} {bold}");
    // On the described robot, the stiff one is better.
    assert!(average(one, &[DESCRIBED]) < 0.5 * average(many, &[DESCRIBED]));
}

#[test]
fn all_robots_of_the_range_stay_calm() {
    let mut trial = trial(500);
    for stiffness in [5.0, 60.0, 450.0] {
        trial.tune(stiffness);
        for load in [0.0, 2.0] {
            for friction in [0.0, 6.0] {
                for delay in [0.0, 0.04] {
                    let miss = trial.miss(&Traits {
                        load,
                        friction,
                        delay,
                    });
                    assert!(miss.is_finite() && miss < 1.0, "{miss}");
                }
            }
        }
    }
}
