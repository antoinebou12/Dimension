use algorithms::rendering::clouds::{Cube, Ray, TILE, Weather, march, phase};

/// The part of the layer that has clouds, and the average density.
fn sky(cube: &Cube, weather: Weather) -> (f64, f64) {
    let side = 24;
    let (mut full, mut sum) = (0.0, 0.0);
    for i in 0..side * side {
        let column = (0..12).map(|k| {
            let place = [i % side, i / side].map(|v| TILE * f64::from(v) / f64::from(side));
            weather.density(cube, [place[0], (f64::from(k) + 0.5) / 12.0, place[1]])
        });
        let total: f64 = column.sum();
        sum += total / 12.0;
        full += f64::from(u8::from(total > 0.0));
    }
    let all = f64::from(side * side);
    (full / all, sum / all)
}

#[test]
fn the_weather_goes_from_blue_to_grey() {
    let cube = Cube::new(32, 1);
    let of = |cover, detail| sky(&cube, Weather { cover, detail });
    assert_eq!(of(0.0, 0.0), (0.0, 0.0));
    let covers = [0.3, 0.5, 0.7, 0.9].map(|cover| of(cover, 0.3).0);
    assert!(covers.is_sorted(), "{covers:?}");
    assert!(covers[0] < 0.35 && covers[3] > 0.8, "{covers:?}");
    // The fine noise only takes away.
    assert!(of(0.6, 0.6).1 < of(0.6, 0.0).1);
}

#[test]
fn the_cube_repeats_without_a_seam() {
    let cube = Cube::new(32, 5);
    let mut largest = [0.0_f64; 2];
    for i in 0..400 {
        let (y, z) = (f64::from(i % 20) / 20.0, f64::from(i / 20) / 20.0);
        // A step across the edge of the cube, and the same step in the middle.
        for (k, x) in [0.0, 0.5].into_iter().enumerate() {
            let [a, b] = [x - 1.0 / 64.0, x + 1.0 / 64.0].map(|x| cube.at([x, y, z])[0]);
            largest[k] = largest[k].max((a - b).abs());
        }
        let [here, there] = [[0.25, y, z], [3.25, y - 2.0, z + 1.0]].map(|place| cube.at(place));
        assert!((0..4).all(|k| (here[k] - there[k]).abs() < 1e-9));
    }
    assert!(largest[0] < 1.6 * largest[1], "{largest:?}");
}

#[test]
fn an_even_fog_follows_the_law_of_beer_with_any_number_of_steps() {
    let ray = Ray {
        from: [0.0; 3],
        way: [1.0, 0.0, 0.0],
        length: 2.0,
    };
    let sun = [0.0, 1.0, 0.0];
    for steps in [1, 3, 50] {
        let fog = march(|_| 0.7, &ray, steps, sun, 4, 0.5);
        let last = fog.last().unwrap();
        let light: f64 = fog.iter().map(|step| step.gives).sum();
        let expected = (1.0 - (-1.4_f64).exp()) * (-1.4_f64).exp();
        assert!((light - expected).abs() < 1e-12, "{steps}: {light}");
        assert_eq!(last.density, 0.7);
    }
}

#[test]
fn drops_send_light_on_but_lose_none() {
    for forward in [-0.3, 0.0, 0.8] {
        let count = 20_000;
        let sum: f64 = (0..count)
            .map(|i| phase(2.0 * (f64::from(i) + 0.5) / f64::from(count) - 1.0, forward))
            .sum();
        assert!((sum / f64::from(count) - 1.0).abs() < 1e-3);
    }
    assert!(phase(1.0, 0.8) > 100.0 * phase(-1.0, 0.8));
}
