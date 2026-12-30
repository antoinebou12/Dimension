use mathlib::noise::HeightMap;

#[test]
fn light_on_a_plane_follows_its_angle() {
    // It rises by 1 for each step to the right, so it is tilted by 45 degrees.
    let map = HeightMap::from_fn(5, 4, 0.5, |x, _| 0.1 + x);
    let half = 0.5_f64.sqrt();
    let cases = [
        ([0.0, 0.0, 3.0], half),
        ([-1.0, 0.0, 1.0], 1.0),
        ([1.0, 0.0, 1.0], 0.0),
        ([5.0, 0.0, 1.0], 0.0),
    ];
    for (sun, wanted) in cases {
        let light = map.light(sun);
        assert!(light.iter().all(|light| (light - wanted).abs() < 1e-12));
    }
}

#[test]
fn triangles_cover_the_map_once_and_face_up() {
    let map = HeightMap::from_fn(7, 5, 0.5, |x, y| x * y);
    let place = |k: usize| [(k % 7) as f64 * 0.5, (k / 7) as f64 * 0.5];
    let areas = map.triangles().into_iter().map(|corners| {
        let [a, b, c] = corners.map(place);
        0.5 * ((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]))
    });
    let areas: Vec<f64> = areas.collect();
    assert_eq!(areas.len(), 2 * 6 * 4);
    assert!(areas.iter().all(|&area| area == 0.125));
}

#[test]
fn the_contour_of_a_cone_is_a_circle() {
    let cone = |x: f64, y: f64| (x - 2.0).hypot(y - 2.0);
    let map = HeightMap::from_fn(81, 81, 0.05, cone);
    let mut length = 0.0;
    for [x0, y0, x1, y1] in map.contour(1.5) {
        assert!((cone(x0, y0) - 1.5).abs() < 1e-3 && (cone(x1, y1) - 1.5).abs() < 1e-3);
        length += (x1 - x0).hypot(y1 - y0);
    }
    let around = 3.0 * std::f64::consts::PI;
    assert!((length - around).abs() < 0.01, "{length}");
    assert!(map.contour(-1.0).is_empty());
}

#[test]
fn the_brush_raises_a_soft_hill_and_stops_at_one() {
    let mut map = HeightMap::from_fn(11, 11, 0.1, |_, _| 0.5);
    let at = |map: &HeightMap, i: usize| map.heights()[5 * 11 + i];
    map.raise(0.5, 0.5, 0.3, 0.2);
    assert!((at(&map, 5) - 0.7).abs() < 1e-12);
    assert!(at(&map, 5) > at(&map, 6) && at(&map, 6) > at(&map, 7) && at(&map, 7) > 0.5);
    assert_eq!(at(&map, 9), 0.5);
    map.raise(0.5, 0.5, 0.3, 9.0);
    assert_eq!(at(&map, 5), 1.0);
}
