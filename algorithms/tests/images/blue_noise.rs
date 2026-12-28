use algorithms::images::blue_noise::{
    Darts, Dither, blurred_error, distance, dither, mask, rings, waves,
};
use algorithms::more_statistic::random::Pcg32;

#[test]
fn points_keep_their_distance_and_leave_no_hole() {
    for (radius, seed) in [(0.5, 1), (0.21, 2), (0.05, 3), (0.02, 4)] {
        let points = Darts::new(radius, seed).fill();
        for (i, &a) in points.iter().enumerate() {
            assert!(points[..i].iter().all(|&b| distance(a, b) >= radius));
        }
        // Circles of half the distance never overlap, so the densest order is the one of a
        // honeycomb with 1.155 / distance² points. This method reaches a little more than half.
        let filled = points.len() as f64 * radius * radius;
        assert!(filled < 1.155, "{filled}");
        if radius < 0.1 {
            assert!(filled > 0.58, "{filled}");
        }
        // Hardly any place is still free. The method gives up after 30 tries, so it may miss a few.
        let mut random = Pcg32::new(8);
        let free = (0..4000).filter(|_| {
            let place = [random.unit(), random.unit()];
            points.iter().all(|&p| distance(place, p) >= radius)
        });
        assert!(free.count() < 40);
    }
}

#[test]
fn steps_show_every_try() {
    let mut darts = Darts::new(0.15, 5);
    let mut tries = Vec::new();
    let mut count = 1;
    while let Some(from) = darts.step(&mut tries) {
        let origin = darts.points()[from];
        assert!((1..=30).contains(&tries.len()));
        for (i, t) in tries.iter().enumerate() {
            let far = distance(origin, t.place);
            assert!((0.15 - 1e-12..0.3 + 1e-12).contains(&far));
            assert!(!t.free || i + 1 == tries.len());
        }
        if tries.last().unwrap().free {
            count += 1;
            assert_eq!(*darts.points().last().unwrap(), tries.last().unwrap().place);
        } else {
            assert_eq!(tries.len(), 30);
            assert!(!darts.active().contains(&(from as u32)));
        }
        assert_eq!(darts.points().len(), count);
        tries.clear();
    }
    assert!(darts.active().is_empty());
}

#[test]
fn waves_match_the_definition() {
    let mut random = Pcg32::new(3);
    let points: Vec<[f64; 2]> = (0..50).map(|_| [random.unit(), random.unit()]).collect();
    let side = 12;
    for (i, power) in waves(&points, side).iter().enumerate() {
        let (u, v) = ((i % side) as f64 - 6.0, (i / side) as f64 - 6.0);
        let (mut re, mut im) = (0.0, 0.0);
        for [x, y] in &points {
            let turn = std::f64::consts::TAU * (u * x + v * y);
            re += turn.cos();
            im -= turn.sin();
        }
        assert!((power - (re * re + im * im) / 50.0).abs() < 1e-9);
    }
}

#[test]
fn blue_noise_has_no_long_waves() {
    let side = 64;
    let blue = Darts::new(0.03, 1).fill();
    let count = blue.len();
    let mut random = Pcg32::new(2);
    let chance: Vec<[f64; 2]> = (0..count).map(|_| [random.unit(), random.unit()]).collect();
    let low = |points: &[[f64; 2]]| {
        let rings = rings(&waves(points, side), side);
        rings[1..12].iter().sum::<f64>() / 11.0
    };
    assert!((low(&chance) - 1.0).abs() < 0.2, "{}", low(&chance));
    assert!(low(&blue) < 0.12, "{}", low(&blue));
}

#[test]
fn every_part_of_the_mask_is_spread_evenly() {
    let side = 32;
    let ranks = mask(side, 1);
    let mut sorted = ranks.clone();
    sorted.sort_unstable();
    assert!(
        sorted
            .iter()
            .enumerate()
            .all(|(i, &rank)| usize::from(rank) == i)
    );
    // Compare the number of pixels in blocks of 8 × 8 with those of a random order.
    let mut chance = ranks.clone();
    Pcg32::new(4).shuffle(&mut chance);
    let uneven = |ranks: &[u16], part: usize| {
        let mut blocks = [0.0_f64; 16];
        for (i, _) in ranks
            .iter()
            .enumerate()
            .filter(|(_, r)| usize::from(**r) < part)
        {
            blocks[i / side / 8 * 4 + i % side / 8] += 1.0;
        }
        let mean = part as f64 / 16.0;
        (blocks.iter().map(|b| (b - mean).powi(2)).sum::<f64>() / 16.0).sqrt()
    };
    for part in [40, 100, 300, 512, 800] {
        let (blue, chance) = (uneven(&ranks, part), uneven(&chance, part));
        assert!(blue < 0.55 * chance, "{part}: {blue} and {chance}");
    }
}

#[test]
fn two_colors_look_like_the_picture_from_far_away() {
    let (width, height) = (96, 64);
    let tile = mask(32, 1);
    // From black on the left to white on the right.
    let picture: Vec<f32> = (0..width * height)
        .map(|i| (i % width) as f32 / (width - 1) as f32)
        .collect();
    let error = |how| {
        let white = dither(&picture, width, how, &tile);
        blurred_error(&picture, &white, width, 8)
    };
    let [half, chance, grid, blue, handing] = [
        Dither::Half,
        Dither::Chance,
        Dither::Grid,
        Dither::Blue,
        Dither::Handing,
    ]
    .map(error);
    assert!(half > 0.25, "{half}");
    assert!((0.03..0.08).contains(&chance), "{chance}");
    assert!(blue < 0.5 * chance, "{blue}");
    assert!(grid < 0.5 * chance, "{grid}");
    assert!(handing < 0.5 * chance, "{handing}");
    // Black stays black and white stays white, and the right share of an even gray is white.
    for how in [Dither::Grid, Dither::Blue, Dither::Handing, Dither::Chance] {
        assert!(dither(&[0.0; 256], 16, how, &tile).iter().all(|w| !w));
        assert!(dither(&[1.0; 256], 16, how, &tile).iter().all(|w| *w));
        let gray = dither(&[0.3; 128 * 128], 128, how, &tile);
        let share = gray.iter().filter(|w| **w).count() as f64 / gray.len() as f64;
        assert!((share - 0.3).abs() < 0.015, "{how:?} {share}");
    }
}
