use algorithms::simulation::cloth::*;

const FRAME: f32 = 1.0 / 60.0;

fn length(d: [f32; 3]) -> f32 {
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

fn between(a: [f32; 3], b: [f32; 3]) -> f32 {
    length([a[0] - b[0], a[1] - b[1], a[2] - b[2]])
}

/// A sheet that stands on its edge and leans a little, so that it folds when it drops.
fn standing_sheet(self_collision: bool) -> Cloth {
    let mut cloth = Cloth::sheet(17, 25, 0.04, 0.2);
    for x in &mut cloth.positions {
        *x = [x[0], 0.52 + x[2], 0.08 * (6.0 * x[2]).sin()];
    }
    cloth.floor = Some(0.0);
    cloth.self_collision = self_collision;
    cloth
}

#[test]
fn a_mesh_gives_one_link_for_each_edge_and_each_fold() {
    let (columns, rows) = (7, 5);
    let cloth = Cloth::sheet(columns, rows, 0.1, 0.3);
    let cells = (columns - 1) * (rows - 1);
    let edges = (columns - 1) * rows + (rows - 1) * columns + cells;
    let border = 2 * (columns - 1 + rows - 1);
    assert_eq!(cloth.triangles.len(), 2 * cells);
    assert_eq!(cloth.stretch_links().len(), edges);
    assert_eq!(cloth.bend_links().len(), edges - border);
    // All of the mass is somewhere.
    let mass: f32 = cloth.inverse_masses.iter().map(|w| 1.0 / w).sum();
    assert!((mass - 0.3 * 0.6 * 0.4).abs() < 1e-5);
}

#[test]
fn links_of_one_color_do_not_share_a_particle() {
    let cloth = Cloth::sheet(20, 20, 0.1, 0.3);
    for links in [cloth.stretch_links(), cloth.bend_links()] {
        // Count how often the list starts again with a particle that it has already used.
        let mut colors = 1;
        let mut used = vec![0; cloth.positions.len()];
        for link in links {
            let ends = link.ends.map(|i| i as usize);
            if ends.iter().any(|&i| used[i] == colors) {
                colors += 1;
            }
            ends.into_iter().for_each(|i| used[i] = colors);
        }
        assert!(colors <= 12, "{colors} colors");
    }
}

#[test]
fn small_steps_are_better_than_many_iterations() {
    let hang = |substeps, iterations| {
        let mut cloth = Cloth::sheet(15, 15, 0.05, 0.2);
        cloth.pin(0);
        cloth.pin(14);
        (cloth.substeps, cloth.iterations) = (substeps, iterations);
        (0..180).for_each(|_| cloth.step(FRAME));
        cloth.average_stretch()
    };
    // Both correct each link 16 times in each frame.
    let (small_steps, iterations) = (hang(16, 1), hang(1, 16));
    assert!(small_steps < 0.002, "{small_steps}");
    assert!(iterations > 5.0 * small_steps, "{iterations} {small_steps}");
}

#[test]
fn nothing_enters_the_ball_or_the_floor() {
    let ball = Ball {
        center: [0.02, -0.4, 0.0],
        radius: 0.25,
    };
    let mut cloth = Cloth::sheet(25, 25, 0.04, 0.2);
    (cloth.ball, cloth.floor) = (Some(ball), Some(-0.7));
    cloth.self_collision = true;
    for _ in 0..240 {
        cloth.step(FRAME);
        for x in &cloth.positions {
            assert!(between(*x, ball.center) > ball.radius);
            assert!(x[1] > -0.7);
        }
    }
    // The middle lies on the ball and the corners hang down.
    let middle = cloth.positions[12 * 25 + 12];
    assert!((between(middle, ball.center) - ball.radius) < 0.03);
    assert!(cloth.positions[0][1] < -0.4);
}

#[test]
fn layers_stay_apart_only_with_self_collision() {
    let [with, without] = [true, false].map(|on| {
        let mut cloth = standing_sheet(on);
        let mut worst = 0;
        for _ in 0..180 {
            cloth.step(FRAME);
            worst = worst.max(cloth.crossed_pairs());
        }
        worst
    });
    assert_eq!(with, 0);
    assert!(without > 50, "{without}");
}

#[test]
fn the_list_of_pairs_is_never_too_short() {
    let mut cloth = standing_sheet(true);
    let rest = Cloth::sheet(17, 25, 0.04, 0.2).positions;
    for frame in 0..150 {
        cloth.step(FRAME);
        if frame % 15 != 0 {
            continue;
        }
        // A slow search over all pairs. The corrections of other pairs may push a pair together a
        // little, but a pair that is missing from the list would come much closer.
        for i in 0..rest.len() {
            for j in 0..i {
                let gap = cloth.thickness.min(between(rest[i], rest[j]));
                let now = between(cloth.positions[i], cloth.positions[j]);
                assert!(now > 0.6 * gap, "frame {frame}: {now} of {gap}");
            }
        }
    }
    let all = rest.len() * (rest.len() - 1) / 2;
    assert!(cloth.tested_pairs() < all / 2);
}

#[test]
fn cloth_that_falls_freely_keeps_its_shape_and_its_list() {
    let mut cloth = Cloth::sheet(12, 12, 0.05, 0.2);
    (cloth.air, cloth.self_collision) = (0.0, true);
    cloth.step(FRAME);
    assert!(cloth.tested_pairs() > 0);
    for _ in 0..10 {
        cloth.step(FRAME);
        // All particles move together, so nobody has to search again.
        assert_eq!(cloth.tested_pairs(), 0);
    }
    let time = 11.0 * FRAME;
    let fallen = -cloth.positions[0][1];
    assert!((fallen - 0.5 * 9.81 * time * time).abs() < 0.03);
    assert!(cloth.average_stretch() < 1e-4);
}

#[test]
fn a_hand_moves_one_particle_and_lets_go() {
    let mut cloth = Cloth::sheet(5, 5, 0.1, 0.2);
    cloth.pin(0);
    let weight = cloth.inverse_masses[24];
    let target = [0.1, 0.2, 0.1];
    cloth.grab(24, target);
    cloth.step(FRAME);
    assert!(between(cloth.positions[24], target) < 1e-5);
    // Another particle in the hand, and the first one is free again.
    cloth.grab(3, [0.1, 0.0, -0.2]);
    assert_eq!(
        (cloth.inverse_masses[24], cloth.inverse_masses[3]),
        (weight, 0.0)
    );
    cloth.release();
    assert!(cloth.inverse_masses[3] > 0.0);
    assert_eq!(cloth.inverse_masses[0], 0.0);
}

#[test]
fn the_wind_blows_a_flag_to_its_side() {
    let mut flag = Cloth::sheet(12, 8, 0.05, 0.1);
    // Stand it up, with the pole on the left.
    for x in &mut flag.positions {
        *x = [x[0], -x[2], 0.001 * x[0]];
    }
    (0..8).for_each(|row| flag.pin(12 * row));
    (flag.wind, flag.air) = ([0.0, 0.0, 4.0], 1.0);
    (0..180).for_each(|_| flag.step(FRAME));
    assert!(flag.positions[11][2] > 0.2);
    assert!(flag.average_stretch() < 0.01);
}

#[test]
fn an_empty_cloth_does_nothing() {
    let mut cloth = Cloth::from_mesh(Vec::new(), Vec::new(), 0.2);
    cloth.self_collision = true;
    cloth.step(FRAME);
    assert_eq!(cloth.crossed_pairs(), 0);
    assert_eq!(cloth.average_stretch(), 0.0);
}
