use algorithms::simulation::capsules::closest;

fn mix(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [0, 1, 2].map(|k| a[k] + t * (b[k] - a[k]))
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt()
}

#[test]
fn it_finds_the_same_places_as_trying_all_of_them() {
    let mut state = 7_u64;
    let mut random = || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        (state >> 33) as f64 / (1_u64 << 30) as f64 - 1.0
    };
    for _ in 0..300 {
        let mut point = || [random(), random(), random()];
        let (a, b) = ([point(), point()], [point(), point()]);
        let found = closest(a, b);
        let n = 60;
        let at = |i: i32| f64::from(i) / f64::from(n);
        let mut nearest = f64::MAX;
        for i in 0..=n {
            for j in 0..=n {
                let places = (mix(a[0], a[1], at(i)), mix(b[0], b[1], at(j)));
                nearest = nearest.min(distance(places.0, places.1));
            }
        }
        // A search with small steps never finds a nearer place, and it comes close.
        assert!(found.distance <= nearest + 1e-12);
        assert!(nearest - found.distance < 0.05, "{found:?} {nearest}");
        let expected = mix(a[0], a[1], found.along[0]);
        assert!(distance(found.places[0], expected) < 1e-12);
        assert!((distance(found.places[0], found.places[1]) - found.distance).abs() < 1e-12);
    }
}

#[test]
fn parallel_lines_and_points_are_no_problem() {
    let line = [[0.0; 3], [2.0, 0.0, 0.0]];
    let beside = [[1.0, 1.0, 0.0], [5.0, 1.0, 0.0]];
    assert_eq!(closest(line, beside).distance, 1.0);
    let behind = [[5.0, 0.0, 0.0], [3.0, 0.0, 0.0]];
    assert_eq!(closest(line, behind).distance, 1.0);
    assert_eq!(closest(line, behind).along, [1.0, 1.0]);

    let ball = [[1.5, 3.0, 4.0]; 2];
    assert_eq!(closest(line, ball).distance, 5.0);
    assert_eq!(closest(line, ball).along[0], 0.75);
    assert_eq!(closest(ball, line).distance, 5.0);
    assert_eq!(closest(ball, [[1.5, 0.0, 0.0]; 2]).distance, 5.0);
}
