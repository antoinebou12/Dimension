use algorithms::images::erosion::{Rain, Terrain, mountain};
use algorithms::images::noise::{NoiseKind, Recipe};

const N: usize = 64;

fn hills() -> Terrain {
    let recipe = Recipe {
        kind: NoiseKind::Layers,
        seed: 3,
        layers: 5,
        gain: 0.45,
        warp: 0.6,
    };
    Terrain::new(N, N, mountain(N, &recipe), 3)
}

/// How much higher a corner is than the mean of the ground up to four squares away.
fn above_surroundings(heights: &[f64], corner: usize) -> f64 {
    let (x, y) = (corner % N, corner / N);
    let near = |k: usize| k.saturating_sub(4)..(k + 5).min(N);
    let around: Vec<f64> = near(y)
        .flat_map(|j| near(x).map(move |i| heights[j * N + i]))
        .collect();
    heights[corner] - around.iter().sum::<f64>() / around.len() as f64
}

#[test]
fn no_earth_gets_lost() {
    for radius in 0..4 {
        for steps in [1, 5, 80] {
            let mut land = hills();
            let before = land.volume();
            land.rain(
                3000,
                &Rain {
                    radius,
                    steps,
                    ..Rain::default()
                },
            );
            let now = land.volume() + land.washed_off();
            assert!((now - before).abs() < 1e-8, "{before} became {now}");
            assert!(land.moved() > 0.0);
        }
    }
}

#[test]
fn the_ground_stays_in_its_range_even_with_extreme_rain() {
    let gentle = Rain::default();
    for rain in [
        gentle,
        Rain {
            inertia: 0.0,
            ..gentle
        },
        Rain {
            inertia: 0.9,
            ..gentle
        },
        Rain {
            capacity: 12.0,
            erosion: 1.0,
            deposition: 1.0,
            ..gentle
        },
        Rain {
            capacity: 12.0,
            erosion: 1.0,
            deposition: 0.05,
            evaporation: 0.0,
            ..gentle
        },
    ] {
        let mut land = hills();
        let range = |h: &[f64]| {
            h.iter()
                .fold((f64::MAX, f64::MIN), |(a, b), &h| (a.min(h), b.max(h)))
        };
        let (bottom, top) = range(land.heights());
        land.rain(8_000, &rain);
        // Rain never digs below the lowest place, and hardly builds anything above the highest.
        let (low, high) = range(land.heights());
        assert!(
            low >= bottom - 1e-12 && high < top + 0.05,
            "{low} to {high} with {rain:?}"
        );
    }
}

#[test]
fn water_collects_in_valleys_and_digs_them_deeper() {
    let mut land = hills();
    land.rain(12_000, &Rain::default());
    let mut corners: Vec<usize> = (0..N * N).collect();
    corners.sort_by(|&a, &b| land.water()[a].total_cmp(&land.water()[b]));
    // Mean height above the surroundings of the driest and of the wettest twentieth.
    let mean = |some: &[usize], heights: &[f64]| {
        let sum: f64 = some.iter().map(|&c| above_surroundings(heights, c)).sum();
        sum / some.len() as f64
    };
    let part = corners.len() / 20;
    let (dry, wet) = (&corners[..part], &corners[corners.len() - part..]);
    let (ridge, valley) = (mean(dry, land.heights()), mean(wet, land.heights()));
    assert!(ridge > 0.0 && valley < 0.0, "{ridge} and {valley}");
    let before = mean(wet, land.first_heights());
    assert!(valley < before, "{valley} is not deeper than {before}");
}

#[test]
fn a_single_drop_runs_downhill_and_carries_no_more_than_it_took() {
    let slope = (0..N * N)
        .map(|i| 1.0 - (i % N) as f64 / N as f64)
        .collect();
    let mut land = Terrain::new(N, N, slope, 0);
    let way = land.follow([10.0, 30.0], &Rain::default());
    assert!(way.len() > 20);
    for pair in way.windows(2) {
        assert!(pair[1].at[0] > pair[0].at[0]);
        assert!(pair[1].height < pair[0].height);
    }
    assert!(
        way.iter()
            .all(|s| s.load >= 0.0 && s.load <= land.moved() + 1e-12)
    );
    assert_eq!(land.drops(), 1);
}

#[test]
fn a_drop_on_flat_ground_stays_where_it_is() {
    let mut land = Terrain::new(8, 8, vec![0.5; 64], 0);
    assert!(land.follow([3.5, 3.5], &Rain::default()).is_empty());
    land.follow([-5.0, 99.0], &Rain::default());
    assert_eq!(land.heights(), [0.5; 64]);
}
