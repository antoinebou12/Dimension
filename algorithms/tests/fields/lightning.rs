use algorithms::fields::lightning::*;

#[test]
fn a_picky_bolt_is_a_line_and_one_without_taste_is_a_disc() {
    let found = [0, 4, 12].map(|picky| {
        let grow = |seed: u64| {
            let mut bolt = Bolt::new([241, 241, 1], picky, seed);
            bolt.start([120, 120, 0]);
            bolt.grow(if picky == 0 { 2500 } else { 250 });
            bolt.dimension().unwrap()
        };
        (0..4).map(grow).sum::<f64>() / 4.0
    });
    assert!((1.9..=2.0).contains(&found[0]), "{found:?}");
    assert!((1.4..1.7).contains(&found[1]), "{found:?}");
    assert!((1.1..1.35).contains(&found[2]), "{found:?}");
}

#[test]
fn ground_and_metal_keep_the_voltage_zero_while_the_bolt_comes_closer() {
    let mut bolt = Bolt::new([50, 50, 50], 8, 3);
    bolt.set_ground(0.3);
    bolt.add_metal([25, 0, 25], 15);
    bolt.start([32, 49, 25]);
    let hit = loop {
        for up in [0.0, 7.0, 14.0] {
            assert!(bolt.voltage([25.0, up, 25.0]).abs() < 0.05);
        }
        for x in [0.0, 20.0, 45.0] {
            assert!(bolt.voltage([x, -0.5, 30.0]).abs() < 1e-3);
        }
        if let Some(hit) = bolt.step() {
            break hit;
        }
    };
    let last = bolt.pieces().len() - 1;
    let end = bolt.pieces()[last].cell;
    match hit {
        Hit::Metal => assert!(end[0] == 25 && end[1] < 15 && end[2] == 25),
        Hit::Ground => assert_eq!(end[1], 0),
    }

    // The way of the current has no gaps, and all of it feeds the end.
    let way = bolt.way(last);
    assert_eq!(way[0], 0);
    for pair in way.windows(2) {
        let [a, b] = [pair[0], pair[1]].map(|i| bolt.pieces()[i].cell);
        assert!((0..3).all(|k| (a[k] - b[k]).abs() <= 1));
    }
    assert_eq!(bolt.feeds()[0] as usize, bolt.pieces().len());
}

#[test]
fn a_mast_catches_the_bolts_that_come_down_near_it() {
    let caught = |away: i32| {
        let hits = (0..60).filter(|&seed| {
            let mut bolt = Bolt::new([140, 80, 1], 8, seed);
            bolt.set_ground(0.3);
            bolt.add_metal([50, 0, 0], 25);
            bolt.start([50 + away, 79, 0]);
            bolt.grow(4000) == Some(Hit::Metal)
        });
        hits.count()
    };
    let [near, middle, far] = [0, 20, 60].map(caught);
    assert!(near >= 48 && far <= 3, "{near} {middle} {far}");
    assert!((12..=45).contains(&middle), "{middle}");
}
