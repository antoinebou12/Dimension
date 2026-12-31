//! Hair with known answers.

use physics::{CollisionShape, Followers, Hair, HairStyle, Hold, RigidBody, scalp};

const DT: f32 = 1.0 / 60.0;

fn head() -> RigidBody {
    RigidBody::kinematic([0.0; 3], CollisionShape::Sphere { radius: 0.1 })
}

fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f32>().sqrt()
}

#[test]
fn a_stiff_hair_sags_like_a_beam() {
    let head = head();
    let style = HairStyle {
        length: 0.05,
        reach: 0.1,
        ..HairStyle::default()
    };
    let mut hair = Hair::new(&[[0.1, 0.0, 0.0]], &[[1.0, 0.0, 0.0]], 30, style, &head);
    hair.config.drag = 20.0;
    for _ in 0..240 {
        hair.step(DT, &head, &[]);
    }
    let sag = -hair.points()[30][1];
    // Bending under its own weight, for a beam that is held in the middle of the first piece.
    let long = style.length * (1.0 - 0.5 / 30.0);
    let beam = long.powi(4) / (8.0 * style.reach.powi(3));
    assert!((sag / beam - 1.0).abs() < 0.03, "{sag} m, a beam {beam} m");
}

#[test]
fn hair_hangs_down_around_the_head_and_keeps_its_length() {
    let mut head = head();
    let roots: Vec<_> = scalp(200, 0.1).iter().map(|p| p.map(|v| 0.1 * v)).collect();
    let mut hair = Hair::new(&roots, &roots, 14, HairStyle::default(), &head);
    let mut longest = 0.0_f32;
    for step in 0..360 {
        // Shake the head to the side, and then hold it still.
        let t = step as f32 * DT;
        head.x[0] = if t < 2.0 {
            0.08 * (9.0 * t).sin()
        } else {
            head.x[0]
        };
        hair.step(DT, &head, &[&head]);
        longest = longest.max(hair.longest_stretch());
    }
    assert!(longest < 1.03, "a hair got {longest} times as long");
    for (i, p) in hair.points().iter().enumerate() {
        let deep = 0.1 - distance(*p, head.x);
        assert!(i % 15 < 2 || deep < 0.002, "point {i} is {deep} m inside");
    }
    let tips: Vec<_> = hair.points().iter().skip(14).step_by(15).collect();
    let low = tips.iter().filter(|p| p[1] < -0.05).count();
    assert!(low > 190, "only {low} of 200 hairs hang down");
}

#[test]
fn hair_lies_on_a_head_that_moves_up() {
    let mut head = head();
    let style = HairStyle {
        reach: 0.01,
        ..HairStyle::default()
    };
    let mut hair = Hair::new(&[[0.0, 0.1, 0.0]], &[[1.0, 0.0, 0.0]], 25, style, &head);
    head.v = [0.0, 1.0, 0.0];
    for _ in 0..90 {
        head.x[1] += DT;
        hair.step(DT, &head, &[&head]);
    }
    for p in &hair.points()[4..10] {
        let gap = distance(*p, head.x) - 0.1;
        assert!(gap.abs() < 2e-4, "{gap} m above the skin");
    }
}

#[test]
fn only_rounds_without_a_tether_let_hair_stretch() {
    let stretch = |hold| {
        let head = head();
        let root = [[0.0, -0.1, 0.0]];
        let mut hair = Hair::new(&root, &[[1.0, 0.0, 0.0]], 40, HairStyle::default(), &head);
        hair.config.hold = hold;
        (0..120).fold(0.0_f32, |most, _| {
            hair.step(DT, &head, &[]);
            most.max(hair.longest_stretch())
        })
    };
    assert!(stretch(Hold::Rounds(1)) > 1.1);
    assert!(stretch(Hold::Tethered(1)) < 1.001);
    assert!(stretch(Hold::Exact) < 1.001);
}

fn gap_to_piece(p: [f32; 3], ends: &[[f32; 3]]) -> f32 {
    let along = |k: usize| ends[1][k] - ends[0][k];
    let share: f32 = (0..3).map(|k| (p[k] - ends[0][k]) * along(k)).sum();
    let share = share / (0..3).map(|k| along(k).powi(2)).sum::<f32>();
    let share = share.clamp(0.0, 1.0);
    distance(p, [0, 1, 2].map(|k| ends[0][k] + share * along(k)))
}

#[test]
fn drawn_hairs_follow_the_simulated_ones() {
    let head = head();
    let roots: Vec<_> = scalp(50, 0.0).iter().map(|p| p.map(|v| 0.1 * v)).collect();
    let mut hair = Hair::new(&roots, &roots, 8, HairStyle::default(), &head);
    for _ in 0..30 {
        hair.step(DT, &head, &[&head]);
    }
    let same = hair.follow(&Followers::new(&hair, &roots), &head, 1);
    for (drawn, simulated) in same.chunks(9).zip(hair.points().chunks(9)) {
        // They are on the same line, but a drawn hair may end a bit earlier.
        let off = |p: [f32; 3]| {
            let gaps = simulated.windows(2).map(|ends| gap_to_piece(p, ends));
            gaps.fold(f32::INFINITY, f32::min)
        };
        assert!(drawn.iter().all(|&p| off(p) < 0.006));
        let missing = distance(drawn[8], simulated[8]);
        assert!(missing < 0.25 / 8.0 + 0.006, "{missing} m are missing");
    }
    let more: Vec<_> = scalp(500, 0.0).iter().map(|p| p.map(|v| 0.1 * v)).collect();
    let more = Followers::new(&hair, &more);
    let smooth = hair.follow(&more, &head, 4);
    assert_eq!(smooth.len(), 500 * 33);
    // Curls stay around the hair that they belong to, and start in the skin.
    let curl = 0.006;
    hair.set_style(HairStyle {
        curl,
        ..HairStyle::default()
    });
    let curly = hair.follow(&more, &head, 4);
    for (i, (a, b)) in smooth.iter().zip(&curly).enumerate() {
        let off = distance(*a, *b);
        assert!(off < 1.01 * curl, "point {i} is {off} m away");
        assert!(i % 33 > 0 || off < 1e-6);
        assert!(i % 33 < 20 || off > 0.99 * curl);
    }
}
