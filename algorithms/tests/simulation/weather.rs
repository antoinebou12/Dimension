use algorithms::simulation::weather::{Air, Climate, GROUND, Sky, ZERO, most_vapor};

const STORM: Climate = Climate {
    celsius: 29.0,
    humidity: 0.75,
    drop: 7.6,
    lid: 9500.0,
};

fn after(sky: &mut Sky, minutes: usize) {
    for _ in 0..6 * minutes {
        sky.step(10.0);
    }
}

/// Height of the highest cloud in meters.
fn top(sky: &Sky, cell: f32) -> f32 {
    let last = sky.cloud.iter().rposition(|cloud| *cloud > 2e-5);
    last.map_or(0.0, |i| (i / sky.size()[0]) as f32 * cell)
}

#[test]
fn water_changes_its_form_but_none_is_lost_and_the_heat_stays() {
    let pressure = 0.8 * GROUND;
    let mut air = Air {
        warmth: 310.0,
        vapor: 0.03,
        cloud: 0.002,
        rain: 0.001,
    };
    let water = |air: &Air| air.vapor + air.cloud + air.rain;
    let heat = |air: &Air| 1005.0 * air.kelvins(pressure) + 2.5e6 * air.vapor;
    let (first_water, first_heat) = (water(&air), heat(&air));
    for _ in 0..60 {
        air.change(pressure, 10.0);
    }
    assert!((water(&air) / first_water - 1.0).abs() < 1e-4);
    assert!((heat(&air) / first_heat - 1.0).abs() < 1e-4);
    assert!(air.rain > 0.002, "droplets have to join");
    let most = most_vapor(air.kelvins(pressure), pressure);
    assert!((air.vapor / most - 1.0).abs() < 0.01);
}

#[test]
fn a_bubble_cools_as_in_books_about_weather() {
    let day = Climate {
        celsius: 25.0,
        humidity: 0.5,
        ..STORM
    };
    // Books give 13.9 °C for this air.
    assert!((day.dew_point() - 13.9).abs() < 0.2);
    let way = day.bubble(0.0, 50.0);
    let base = way.iter().find(|point| point[3] > 0.0).unwrap()[0];
    let rule = 125.0 * (25.0 - day.dew_point());
    assert!(
        (base / rule - 1.0).abs() < 0.1,
        "cloud from {base} m, not {rule}"
    );
    let drop =
        |from: usize, to: usize| 1000.0 * (way[from][1] - way[to][1]) / (way[to][0] - way[from][0]);
    assert!((drop(0, 20) - 9.8).abs() < 0.2, "dry air: {}", drop(0, 20));
    assert!(
        (4.0..6.0).contains(&drop(32, 50)),
        "in the cloud: {}",
        drop(32, 50)
    );
}

#[test]
fn a_warm_lid_keeps_clouds_small_and_a_storm_grows_without_one() {
    let day = |climate| {
        let mut sky = Sky::new(120, 80, 140.0, climate, 0.0, |_| 0.0);
        sky.sun = 500.0;
        after(&mut sky, 90);
        sky
    };
    let fair = day(Climate {
        celsius: 22.0,
        humidity: 0.6,
        drop: 8.8,
        lid: 2400.0,
    });
    let storm = day(STORM);
    let rain = |sky: &Sky| sky.fallen.iter().sum::<f32>() / 120.0;
    assert!(
        (1500.0..4000.0).contains(&top(&fair, 140.0)),
        "{}",
        top(&fair, 140.0)
    );
    assert!(top(&storm, 140.0) > 8000.0, "{}", top(&storm, 140.0));
    assert!(rain(&storm) > 1.0 && rain(&storm) > 5.0 * rain(&fair));
}

#[test]
fn wind_leaves_its_water_at_a_mountain_and_comes_down_warm_and_dry() {
    let climate = Climate {
        celsius: 18.0,
        humidity: 0.75,
        drop: 6.5,
        lid: 9500.0,
    };
    let land = |x: f32| 2200.0 * (-((x - 7000.0) / 2000.0).powi(2)).exp();
    let mut sky = Sky::new(120, 80, 140.0, climate, 14.0, land);
    after(&mut sky, 30);
    let near = |from: usize, values: &dyn Fn(usize) -> f32| {
        (from..from + 10)
            .map(|column| values(2 * 120 + column))
            .sum::<f32>()
            / 10.0
    };
    // Compare equal distances from the summit (column 50), on flat ground on both sides.
    let warmer = near(85, &|i| sky.celsius(i)) - near(5, &|i| sky.celsius(i));
    let drier = near(85, &|i| sky.vapor[i]) / near(5, &|i| sky.vapor[i]);
    assert!(warmer > 1.0, "only {warmer} degrees warmer");
    assert!(drier < 0.92, "still {drier} of the vapor");
}

#[test]
fn a_clear_night_makes_fog_in_the_valley_and_the_sun_takes_it_away() {
    let climate = Climate {
        celsius: 9.0,
        humidity: 0.96,
        drop: 4.0,
        lid: 9500.0,
    };
    let land = |x: f32| 150.0 + 140.0 * (x / 380.0).cos();
    let mut sky = Sky::new(120, 60, 20.0, climate, 0.0, land);
    sky.sun = -100.0;
    after(&mut sky, 40);
    // The lowest place is at π × 380 m.
    let bottom = 3 * 120 + 60;
    assert!(sky.cloud[bottom] > 1e-4, "{}", sky.cloud[bottom]);
    assert!(sky.celsius(bottom) < climate.kelvins(0.0) - ZERO);
    sky.sun = 400.0;
    after(&mut sky, 50);
    assert!(sky.cloud[bottom] < 1e-5, "{}", sky.cloud[bottom]);
}

#[test]
fn invalid_height_steps_do_not_start_a_bubble_path() {
    for step in [0.0, -1.0, f32::NAN, f32::INFINITY, f32::EPSILON] {
        assert!(STORM.bubble(1.0, step).is_empty());
    }
}
