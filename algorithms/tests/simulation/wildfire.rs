use algorithms::simulation::wildfire::*;

/// Flat land of 60 × 60 trees with 5 m between them.
fn wood(moisture: f32) -> Forest {
    let mut forest = Forest::new(60, 5.0, vec![0.0; 3600], moisture, |_| 15.0);
    forest.sparks = 0.0;
    forest
}

fn burn(forest: &mut Forest, seconds: f32) {
    let mut time = 0.0;
    while time < seconds && !forest.fires().is_empty() {
        forest.step(2.0);
        time += 2.0;
    }
}

#[test]
fn it_runs_as_fast_as_rules_of_thumb_say() {
    // A tenth of the speed of the wind.
    for wind in [5.0, 10.0, 15.0] {
        let share = Forest::speed(wind, 0.0, 0.8) / wind;
        assert!((0.08..0.12).contains(&share), "{share} at {wind} m/s");
    }
    // Twice as fast for every 10° uphill.
    let [flat, ten, twenty] = [0.0, 10.0, 20.0].map(|slope| Forest::speed(0.0, slope, 0.8));
    assert!((1.7..2.5).contains(&(ten / flat)), "{}", ten / flat);
    assert!((3.0..5.0).contains(&(twenty / flat)), "{}", twenty / flat);
    // Water slows it down, and with enough of it nothing burns.
    let [dry, damp, wet] = [0.2, 1.0, 2.5].map(|moisture| Forest::speed(5.0, 0.0, moisture));
    assert!(
        dry > 2.0 * damp && damp > 0.0 && wet == 0.0,
        "{dry} {damp} {wet}"
    );
}

#[test]
fn bare_ground_stops_it_until_a_spark_crosses() {
    let mut forest = wood(0.3);
    forest.wind = [6.0, 0.0];
    for row in 0..60 {
        forest.clear([150.0, 5.0 * row as f32 + 2.5], 38.0);
    }
    forest.light([30.0, 150.0], 12.0);
    let mut sparks = forest.clone();
    burn(&mut forest, 3000.0);
    let burnt = |forest: &Forest, right: bool| {
        let all = forest.trees().iter().enumerate();
        let side = all.filter(|(i, _)| (i % 60 >= 30) == right);
        side.filter(|(_, tree)| tree.warm >= 1.0).count()
    };
    assert!(burnt(&forest, false) > 300);
    assert_eq!(burnt(&forest, true), 0);

    sparks.sparks = 5.0;
    burn(&mut sparks, 3000.0);
    assert!(burnt(&sparks, true) > 300);
}

#[test]
fn water_puts_it_out_and_the_rest_can_burn_again() {
    let mut forest = wood(0.3);
    forest.light([150.0, 150.0], 20.0);
    burn(&mut forest, 60.0);
    assert!(forest.power() > 0.0);
    forest.pour([150.0, 150.0], 80.0, 3.0);
    assert!(forest.fires().is_empty() && forest.power() == 0.0);

    let left: f32 = forest.trees().iter().map(|tree| tree.fuel).sum();
    forest.light([30.0, 30.0], 12.0);
    burn(&mut forest, 100.0);
    let now: f32 = forest.trees().iter().map(|tree| tree.fuel).sum();
    assert!(now < left);
    assert!(
        forest
            .trees()
            .iter()
            .all(|tree| tree.fuel >= 0.0 && tree.water >= 0.0)
    );
}

#[test]
fn a_pixel_leads_back_to_its_place_on_the_map() {
    let ground = (0..3600).map(|i| 0.5 * (i % 60) as f32).collect();
    let mut forest = Forest::new(60, 5.0, ground, 0.3, |_| 0.0);
    let camera = Camera {
        turn: 0.4,
        tilt: 0.5,
        away: 380.0,
    };
    let place = forest.pick(camera, 320, 200, [160.0, 100.0]).unwrap();
    assert!(place.iter().all(|m| (60.0..240.0).contains(m)), "{place:?}");
    assert_eq!(forest.pick(camera, 320, 200, [160.0, 2.0]), None);
    assert_eq!(forest.picture(camera, 320, 200, 0.0).len(), 320 * 200 * 4);
    forest.drift(1.0);
}
