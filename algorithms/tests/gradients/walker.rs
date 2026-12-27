use algorithms::gradients::walker::{Creature, Luck, State, Training, middle};
use algorithms::more_statistic::Pcg32;

fn creatures() -> [Creature; 2] {
    [Creature::four_legs(), Creature::worm()]
}

#[test]
fn the_slope_is_the_change_of_the_distance() {
    for creature in creatures() {
        let gait = creature.newborn(&mut Pcg32::new(3));
        let lesson = creature.learn(&gait, 80, 9);
        assert_eq!(lesson.distance, creature.distance(&gait, 80));
        for number in (0..gait.len()).step_by(7) {
            let at = |change: f64| {
                let mut gait = gait.clone();
                gait[number] += change;
                creature.distance(&gait, 80)
            };
            let near = (at(1e-5) - at(-1e-5)) / 2e-5;
            let exact = lesson.slope[number];
            assert!(
                (near - exact).abs() < 1e-4 * (1.0 + exact.abs()),
                "{number}: {near} {exact}"
            );
        }
    }
}

#[test]
fn pieces_change_the_memory_and_not_the_result() {
    let creature = Creature::four_legs();
    let gait = creature.newborn(&mut Pcg32::new(1));
    let whole = creature.learn(&gait, 100, 100);
    for piece in [1, 10, 33, 1000] {
        let parts = creature.learn(&gait, 100, piece);
        let both = whole.slope.iter().zip(&parts.slope);
        let echoes = whole.echo.iter().zip(&parts.echo);
        for (a, b) in both.chain(echoes) {
            assert!((a - b).abs() < 1e-10 * (1.0 + a.abs()), "{piece}: {a} {b}");
        }
    }
    let ten = creature.learn(&gait, 100, 10);
    assert!(ten.longest_tape * 8 < whole.longest_tape);
}

#[test]
fn slopes_teach_faster_than_luck() {
    // Shorter than on the page, so that the test is fast. Luck gets eight runs for each lesson,
    // because one lesson costs about as much.
    let (creature, steps, lessons) = (Creature::four_legs(), 200, 25);
    let start = creature.newborn(&mut Pcg32::new(0));
    let mut training = Training::new(start.clone());
    let mut luck = Luck::new(&creature, start, steps, 1);
    for _ in 0..lessons {
        let lesson = creature.learn(&training.gait, steps, 20);
        training.step(&lesson.slope, 0.02);
        for _ in 0..8 {
            luck.attempt(&creature, steps);
        }
    }
    let learned = creature.distance(&training.gait, steps);
    assert_eq!(luck.distance, creature.distance(&luck.gait, steps));
    assert!(learned > 1.5, "{learned}");
    assert!(learned > luck.distance, "{learned} {}", luck.distance);
}

#[test]
fn even_the_strongest_muscles_do_not_break_the_simulation() {
    let mut random = Pcg32::new(8);
    for creature in creatures() {
        for round in 0..3 {
            // The numbers go through a curve with limits, so 100 means "as far as it goes".
            let gait: Vec<f64> = (0..creature.newborn(&mut random).len())
                .map(|_| 100.0 * (2.0 * random.unit() - 1.0))
                .collect();
            let states = creature.run(&gait, 600);
            let calm = |state: &State| {
                let places = state.places.as_flattened().iter();
                let speeds = state.speeds.as_flattened().iter();
                places.clone().all(|v| v.is_finite())
                    && state.places.iter().all(|p| (-0.5..6.0).contains(&p[1]))
                    && speeds.clone().all(|v| v.abs() < 60.0)
            };
            assert!(states.iter().all(calm), "{round}");
        }
        // Without any muscle, the creature stays where it is.
        let still = vec![0.0; creature.muscles() * 5];
        let states = creature.run(&still, 600);
        assert!(middle(&states[600]).abs() < 0.01);
    }
}
