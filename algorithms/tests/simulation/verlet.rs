use algorithms::simulation::cloth::Link;
use algorithms::simulation::verlet::{Softness, VerletCloth};

/// A rope of 1 m with 20 links that hangs down.
fn rope(softness: Softness) -> VerletCloth {
    let positions = (0..=20).map(|i| [0.0, -0.05 * i as f32, 0.0]).collect();
    let link = |i| Link {
        ends: [i, i + 1],
        rest: 0.05,
    };
    let mut rope = VerletCloth::new(positions, (0..20).map(link).collect(), 0.01);
    rope.fixed.push(0);
    rope.softness = softness;
    rope
}

fn stretch(softness: Softness, steps: usize, rounds: usize) -> f32 {
    let mut rope = rope(softness);
    rope.keep = 0.97_f32.powf(1.0 / steps as f32);
    for _ in 0..600 * steps {
        rope.step(1.0 / 60.0 / steps as f32, rounds);
    }
    rope.average_stretch()
}

#[test]
fn a_flying_particle_follows_the_exact_curve() {
    // Verlet integration is exact for a constant acceleration, if the place before is right.
    let (h, v) = (0.02, [1.5, 3.0]);
    let place = |t: f32| [v[0] * t, v[1] * t - 0.5 * 9.81 * t * t, 0.0];
    let mut ball = VerletCloth::new(vec![place(0.0)], Vec::new(), 1.0);
    ball.before = vec![place(-h)];
    ball.keep = 1.0;
    for i in 1..=50 {
        ball.step(h, 1);
        let exact = place(h * i as f32);
        for k in 0..3 {
            assert!((ball.positions[0][k] - exact[k]).abs() < 1e-4);
        }
    }
}

#[test]
fn only_the_compliance_gives_the_same_stretch_for_every_setting() {
    // Link number i carries the particles below it, so Hooke's law gives the stretch of the rope.
    let compliance = 0.004;
    let hooke = compliance * 0.01 * 9.81 * 10.5 / 0.05;
    for (steps, rounds) in [(1, 64), (4, 8), (10, 3)] {
        let real = stretch(Softness::Compliance(compliance), steps, rounds);
        assert!((real / hooke - 1.0).abs() < 0.02, "{real} and {hooke}");
    }
    // With a factor, twice as many rounds make the rope about twice as stiff.
    let few = stretch(Softness::Factor(0.5), 4, 4);
    let many = stretch(Softness::Factor(0.5), 4, 8);
    assert!((few / many - 2.0).abs() < 0.2, "{few} and {many}");
}

#[test]
fn the_rope_swings_without_exploding() {
    for softness in [Softness::Factor(1.0), Softness::Compliance(0.01)] {
        let mut rope = rope(softness);
        for (i, x) in rope.positions.iter_mut().enumerate() {
            *x = [0.05 * i as f32, 0.0, 0.0];
        }
        rope.before.clone_from(&rope.positions);
        for _ in 0..600 {
            rope.step(1.0 / 60.0, 1);
            let far = rope.positions.as_flattened().iter();
            assert!(far.fold(0.0_f32, |m, x| m.max(x.abs())) < 5.0);
        }
    }
}

#[test]
fn a_cut_removes_the_threads_that_it_crosses() {
    let mut sheet = VerletCloth::strip(5, 7, 0.1, 0.01);
    let count = sheet.links.len();
    assert_eq!(sheet.cut([-1.0, -0.25], [1.0, -0.25]), 5);
    // The same cut finds nothing to cut a second time, and a line beside the cloth never does.
    assert_eq!(sheet.cut([-1.0, -0.25], [1.0, -0.25]), 0);
    assert_eq!(sheet.cut([0.3, 0.0], [0.3, -1.0]), 0);
    assert_eq!(sheet.links.len(), count - 5);
    for _ in 0..60 {
        sheet.step(1.0 / 60.0, 10);
    }
    // The lower part falls, and the upper part still hangs.
    assert!(sheet.positions[2 * 5][1] > -0.25 && sheet.positions[3 * 5][1] < -1.0);
}

#[test]
fn threads_break_under_a_wild_hand_and_nothing_explodes() {
    for (rounds, limit) in [(1, 1.2), (1, 4.0), (20, 1.2), (20, 4.0)] {
        let mut sheet = VerletCloth::strip(31, 21, 0.05, 0.01);
        let hand = 20 * 31 + 15;
        sheet.fixed.push(hand);
        let mut broken = 0;
        for i in 0..400 {
            // Back and forth and down with 3.6 m/s, as fast as the page allows.
            let side = if i / 100 % 2 == 0 { 0.012 } else { -0.012 };
            sheet.positions[hand][0] += side;
            sheet.positions[hand][1] -= 0.009;
            sheet.step(1.0 / 240.0, rounds);
            broken += sheet.snap(limit);
            let far = sheet.positions.as_flattened().iter();
            // What tore off falls less than 14 m in this time.
            assert!(far.fold(0.0_f32, |m, x| m.max(x.abs())) < 16.0);
        }
        assert!(broken > 0 && broken < 31 * 20 + 30 * 21);
    }
}
