use algorithms::rendering::particles::{
    FRAMES, Landing, Obstacle, Particles, Rules, Source, flakes, puffs,
};

const QUIET: Rules = Rules {
    source: Source::Disk(0.5),
    place: [0.0, 1.0, 0.0],
    life: [2.0, 4.0],
    speed: [0.0; 3],
    spread: 0.0,
    pull: [0.0; 3],
    drag: 0.0,
    wind: [0.0; 3],
    swirl: 0.0,
    swirl_size: 1.0,
    landing: Landing::Stay,
};

#[test]
fn the_pool_starts_as_many_particles_as_die() {
    let mut pool = Particles::new(20_000, QUIET, 3);
    let mut before = pool.ages().to_vec();
    let mut starts = 0;
    for _ in 0..100 {
        pool.step(0.02, None);
        starts += (pool.ages().iter())
            .zip(&before)
            .filter(|(now, before)| now < before)
            .count();
        before = pool.ages().to_vec();
        assert!(before.iter().all(|age| (0.0..1.0).contains(age)));
    }
    // One divided by the life is ln(2) / 2 on average for lives between 2 and 4 seconds.
    let expected = 20_000.0 * 2.0 * 0.5 * 2.0_f64.ln();
    assert!((starts as f64 / expected - 1.0).abs() < 0.05, "{starts}");
}

#[test]
fn particles_fall_swirl_and_stay_out_of_things() {
    let rules = Rules {
        source: Source::Box([1.0, 0.5, 1.0]),
        place: [0.0, 2.0, 0.0],
        life: [50.0, 60.0],
        pull: [0.0, -9.8, 0.0],
        ..QUIET
    };
    let mut falling = Particles::new(500, rules, 1);
    let start = falling.places().to_vec();
    for _ in 0..20 {
        falling.step(0.01, None);
    }
    for (now, before) in falling.places().iter().zip(&start) {
        // Half of 9.8 times the square of the time, and a little more because of the finite steps.
        assert!((before[1] - now[1] - 0.196).abs() < 0.012);
    }

    let ball = Obstacle {
        center: [0.0, 0.6, 0.0],
        radius: 0.5,
    };
    for landing in [Landing::Stay, Landing::Slide, Landing::Bounce(0.6)] {
        let windy = Rules {
            swirl: 1.0,
            drag: 1.0,
            landing,
            ..rules
        };
        let mut pool = Particles::new(3000, windy, 1);
        for _ in 0..100 {
            pool.step(0.02, Some(ball));
        }
        let mut touches = 0;
        for [x, y, z] in pool.places() {
            let far = (x * x + (y - 0.6).powi(2) + z * z).sqrt();
            assert!(*y >= 0.0 && far > 0.499, "{landing:?} {far}");
            touches += usize::from(far < 0.501);
        }
        assert!(landing != Landing::Stay || touches > 100, "{touches}");
    }
}

#[test]
fn particles_can_fly_ahead_to_where_a_long_run_brings_them() {
    let rules = Rules {
        speed: [0.5, 1.0, 0.0],
        pull: [0.0, 0.3, 0.0],
        drag: 0.8,
        ..QUIET
    };
    let mean = |pool: &Particles| -> [f32; 2] {
        let sum = (pool.places().iter()).fold([0.0; 2], |sum, p| [sum[0] + p[0], sum[1] + p[1]]);
        sum.map(|v| v / pool.count() as f32)
    };
    let mut quick = Particles::new(20_000, rules, 1);
    let mut slow = quick.clone();
    quick.fly_ahead(None);
    for _ in 0..500 {
        slow.step(0.02, None);
    }
    let [a, b] = [&quick, &slow].map(mean);
    assert!(
        (a[0] - b[0]).abs() < 0.05 && (a[1] - b[1]).abs() < 0.05,
        "{a:?} {b:?}"
    );
}

#[test]
fn the_far_particles_come_first() {
    let rules = Rules {
        source: Source::Box([3.0; 3]),
        ..QUIET
    };
    let pool = Particles::new(30_000, rules, 9);
    let forward = [0.6, 0.0, -0.8];
    let order = pool.far_to_near(forward);
    let depth = |i: u32| {
        let [x, _, z] = pool.places()[i as usize];
        0.6 * x - 0.8 * z
    };
    // The distances are rounded to whole numbers, so tiny mistakes are fine.
    assert!((order.windows(2)).all(|pair| depth(pair[0]) > depth(pair[1]) - 2e-4));
    let mut all = order;
    all.sort_unstable();
    assert!(all.iter().enumerate().all(|(i, &p)| i == p as usize));
}

#[test]
fn pictures_fade_out_at_their_edges() {
    let side = 32;
    for picture in [puffs(side), flakes(side)] {
        assert_eq!(picture.len(), 2 * (side * FRAMES).pow(2));
        for (i, pixel) in picture.chunks(2).enumerate() {
            let (x, y) = (i % (side * FRAMES) % side, i / (side * FRAMES) % side);
            if x.min(y) == 0 || x.max(y) == side - 1 {
                // Otherwise a line would show up around each particle.
                assert!(pixel[0] < 10, "{x} {y} {}", pixel[0]);
            }
        }
        let full = picture.chunks(2).filter(|pixel| pixel[0] > 100).count();
        assert!(full > side * side, "{full}");
    }
    // The smoke gets thinner from frame to frame.
    let smoke = puffs(side);
    let density = |frame: usize| -> u32 {
        let (row, column) = (frame / FRAMES * side, frame % FRAMES * side);
        (0..side * side)
            .map(|i| (row + i / side) * side * FRAMES + column + i % side)
            .map(|i| u32::from(smoke[2 * i]))
            .sum()
    };
    let all: Vec<u32> = (0..16).map(density).collect();
    assert!(2 * density(15) < density(0) && density(15) > 0, "{all:?}");
}
