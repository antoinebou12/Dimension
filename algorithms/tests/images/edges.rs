use algorithms::images::edges::*;
use algorithms::more_statistic::Pcg32;
use std::f32::consts::TAU;

const SIDE: usize = 64;

/// The place of a pixel, seen from the middle of the image.
fn from_middle(i: usize) -> [f32; 2] {
    [i % SIDE, i / SIDE].map(|v| v as f32 - 0.5 * (SIDE - 1) as f32)
}

fn distance(i: usize) -> f32 {
    let [x, y] = from_middle(i);
    x.hypot(y)
}

#[test]
fn a_ramp_has_its_slope_everywhere() {
    let image: Vec<f32> = (0..80)
        .map(|i| (3 * (i % 10) + 5 * (i / 10)) as f32)
        .collect();
    let gradient = Gradient::new(&image, 10);
    for i in (1..7).flat_map(|y| (1..9).map(move |x| y * 10 + x)) {
        assert_eq!((gradient.right[i], gradient.down[i]), (3.0, 5.0));
        assert!((gradient.strength()[i] - 34.0_f32.sqrt()).abs() < 1e-5);
    }
}

#[test]
fn a_noisy_disk_gives_a_thin_closed_circle() {
    let radius = 20.0;
    let mut random = Pcg32::new(1);
    let image: Vec<f32> = (0..SIDE * SIDE)
        .map(|i| if distance(i) < radius { 200.0 } else { 40.0 })
        .map(|clean| clean + 20.0 * (random.unit_f32() - 0.5))
        .collect();
    let edges = find_edges(&image, SIDE, 1.4, 8.0, 20.0);
    let found: Vec<_> = (0..edges.len()).filter(|&i| edges[i].is_edge()).collect();
    assert!(found.iter().all(|&i| (distance(i) - radius).abs() < 1.5));
    // A thin circle has 8 r / √2 pixels if it steps diagonally, and 8 r if it never does.
    let count = found.len() as f32;
    assert!((5.5 * radius..8.0 * radius).contains(&count), "{count}");
    let mut seen = [false; 60];
    for i in found {
        let [x, y] = from_middle(i);
        seen[((y.atan2(x) / TAU).rem_euclid(1.0) * 60.0) as usize % 60] = true;
    }
    assert!(seen.iter().all(|&s| s), "the circle has a hole");
}

/// The definition: go over the whole image until nothing changes.
fn link_slowly(strength: &[f32], width: usize, low: f32, high: f32) -> Vec<bool> {
    let mut on: Vec<_> = strength.iter().map(|&s| s >= high).collect();
    loop {
        let before = on.clone();
        for i in 0..on.len() {
            let touches = |k: usize| {
                let across = (i % width).abs_diff(k % width);
                before[k] && across <= 1 && (i / width).abs_diff(k / width) <= 1
            };
            on[i] |= strength[i] >= low && (0..before.len()).any(touches);
        }
        if on == before {
            return on;
        }
    }
}

#[test]
fn weak_edges_stay_only_if_they_touch_strong_ones() {
    let mut random = Pcg32::new(4);
    for _ in 0..20 {
        let strength: Vec<f32> = (0..12 * 9).map(|_| random.unit_f32()).collect();
        let (low, high) = (0.6, 0.95);
        let fast = link_edges(&strength, 12, low, high);
        let slow = link_slowly(&strength, 12, low, high);
        for (i, edge) in fast.iter().enumerate() {
            assert_eq!(edge.is_edge(), slow[i]);
            assert_eq!(*edge == Edge::None, strength[i] < low);
        }
    }
}

#[test]
fn even_and_tiny_images_have_no_edges() {
    for (image, width) in [(vec![90.0; 64], 8), (vec![5.0], 1), (Vec::new(), 4)] {
        let edges = find_edges(&image, width, 0.0, 0.0, 0.0);
        assert!(edges.iter().all(|e| *e == Edge::None));
        assert_eq!(edges.len(), image.len());
    }
}
