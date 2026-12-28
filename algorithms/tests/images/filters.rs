use algorithms::images::filters::*;
use algorithms::more_statistic::Pcg32;

fn random_image(count: usize, random: &mut Pcg32) -> Vec<f32> {
    (0..count).map(|_| random.below(256) as f32).collect()
}

fn largest_difference(a: &[f32], b: &[f32]) -> f32 {
    assert_eq!(a.len(), b.len());
    let pairs = a.iter().zip(b);
    pairs.fold(0.0, |m, (a, b)| m.max((a - b).abs()))
}

#[test]
fn two_passes_give_the_same_as_the_square_kernel() {
    let mut random = Pcg32::new(1);
    for (width, height) in [(17, 9), (1, 7), (5, 1), (1, 1)] {
        let image = random_image(width * height, &mut random);
        for line in [
            box_line(1),
            box_line(4),
            gaussian_line(0.8),
            gaussian_line(2.0),
        ] {
            let slow = filter(&image, width, &square_kernel(&line));
            let fast = filter_twice(&image, width, &line);
            assert!(largest_difference(&slow, &fast) < 1e-2);
        }
    }
}

#[test]
fn blurs_keep_the_brightness_and_the_bell_has_its_width() {
    for sigma in [0.9_f32, 1.5, 4.0] {
        let line = gaussian_line(sigma);
        assert!((line.iter().sum::<f32>() - 1.0).abs() < 1e-5);
        let middle = (line.len() / 2) as f32;
        let part = |(i, w): (usize, &f32)| w * (i as f32 - middle).powi(2);
        let variance: f32 = line.iter().enumerate().map(part).sum();
        assert!((variance.sqrt() - sigma).abs() < 0.03 * sigma, "{variance}");
        let even = filter_twice(&[7.0; 30], 6, &line);
        assert!(largest_difference(&even, &[7.0; 30]) < 1e-4);
    }
    let image = [3.0, 9.0, 1.0];
    assert_eq!(filter_twice(&image, 3, &gaussian_line(0.0)), image);
}

#[test]
fn the_median_is_the_middle_of_the_sorted_window() {
    let mut random = Pcg32::new(2);
    let (width, height) = (11, 8);
    let image = random_image(width * height, &mut random);
    for radius in 0..4_i32 {
        let fast = median(&image, width, radius as usize);
        for (i, found) in fast.iter().enumerate() {
            let mut window = Vec::new();
            for dy in -radius..=radius {
                for dx in -radius..=radius {
                    let x = ((i % width) as i32 + dx).clamp(0, width as i32 - 1);
                    let y = ((i / width) as i32 + dy).clamp(0, height as i32 - 1);
                    window.push(image[y as usize * width + x as usize]);
                }
            }
            window.sort_by(f32::total_cmp);
            assert_eq!(*found, window[window.len() / 2]);
        }
    }
}

#[test]
fn the_median_removes_salt_and_pepper_and_keeps_edges() {
    let clean: Vec<f32> = (0..1024)
        .map(|i| if i % 32 < 16 { 60.0 } else { 190.0 })
        .collect();
    let mut noisy = clean.clone();
    add_salt_and_pepper(&mut noisy, 0.08, &mut Pcg32::new(3));
    let wrong = |image: &[f32]| {
        let pairs = image.iter().zip(&clean);
        pairs.filter(|(a, b)| (*a - *b).abs() > 5.0).count()
    };
    assert!((50..120).contains(&wrong(&noisy)), "{}", wrong(&noisy));
    assert!(wrong(&median(&noisy, 32, 1)) < 12);
    assert!(wrong(&filter_twice(&noisy, 32, &box_line(1))) > 400);
}

#[test]
#[should_panic(expected = "not complete rows")]
fn incomplete_rows_are_a_mistake() {
    let _ = filter_twice(&[0.0; 7], 3, &box_line(1));
}
