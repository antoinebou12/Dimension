use algorithms::simulation::cloth::{Ball, Cloth};
use algorithms::simulation::tearing::{Material, TearingCloth};

const FRAME: f32 = 1.0 / 60.0;

fn is_finite(sheet: &TearingCloth) -> bool {
    let all = |x: &Vec<[f32; 3]>| x.as_flattened().iter().all(|x| x.is_finite());
    all(&sheet.cloth.positions) && all(&sheet.cloth.velocities)
}

/// A sheet that hangs from its upper edge.
fn curtain(size: usize, spacing: f32, material: Material) -> TearingCloth {
    let mut cloth = Cloth::sheet(size, size, spacing, 0.15);
    for x in &mut cloth.positions {
        *x = [
            x[0],
            0.5 * spacing * size as f32 - x[2],
            0.1 * spacing * (x[2] / spacing).sin(),
        ];
    }
    (0..size).for_each(|i| cloth.pin(i));
    cloth.self_collision = true;
    cloth.stretch_compliance = 5e-4;
    TearingCloth::new(cloth, material)
}

#[test]
fn a_split_shares_out_the_triangles_and_the_mass() {
    let mut sheet = TearingCloth::new(Cloth::sheet(5, 5, 0.1, 0.3), Material::elastic(1.0));
    let mass = sheet.cloth.mass();
    // The plane cuts through the particle in the middle, across the x-axis.
    assert!(sheet.split(12, Some(([0.0; 3], [1.0, 0.0, 0.0]))));
    assert_eq!(sheet.cloth.positions.len(), 26);
    assert_eq!(sheet.torn_edges(), 2);
    assert_eq!(sheet.pieces(), 1);
    sheet.check().unwrap();
    for (own, side) in [(12, -1.0), (25, 1.0)] {
        for t in &sheet.cloth.triangles {
            if t.contains(&own) {
                let middle: f32 = t.map(|i| sheet.cloth.positions[i as usize][0]).iter().sum();
                assert!(middle * side > 0.0);
            }
        }
    }
    assert!((sheet.cloth.mass() - mass).abs() < 1e-6);
    // A particle at the border with all of its triangles on one side has nothing to share.
    assert!(!sheet.split(0, Some(([-0.2, 0.0, -0.2], [1.0, 0.0, 0.0]))));
}

#[test]
fn a_particle_in_the_hand_shares_its_mass_too() {
    let mut sheet = TearingCloth::new(Cloth::sheet(5, 5, 0.1, 0.3), Material::elastic(1.0));
    let mass = sheet.cloth.mass();
    sheet.cloth.grab(12, [0.0; 3]);
    assert!(sheet.split(12, Some(([0.0; 3], [1.0, 0.0, 0.0]))));
    // The hand holds one half. The other half is free, and falls.
    assert_eq!(sheet.cloth.inverse_masses[12], 0.0);
    assert!(sheet.cloth.inverse_masses[25] > 0.0);
    assert!((sheet.cloth.mass() - mass).abs() < 1e-6);
    sheet.cloth.release();
    assert!((sheet.cloth.mass() - mass).abs() < 1e-6);
    assert_eq!(
        sheet.cloth.inverse_masses[12],
        sheet.cloth.inverse_masses[25]
    );
}

#[test]
fn a_cut_from_edge_to_edge_makes_two_pieces() {
    let mut sheet = TearingCloth::new(Cloth::sheet(20, 20, 0.05, 0.2), Material::elastic(1.0));
    let mass = sheet.cloth.mass();
    // The path has corners, and does not follow the threads.
    let path = [
        [-0.6, 1.0, -0.13],
        [-0.1, 1.0, 0.2],
        [0.02, 1.0, 0.03],
        [0.6, 1.0, 0.11],
    ];
    let down = [0.0, -1.0, 0.0];
    assert!(sheet.cut(&path[..3], down) > 5);
    assert_eq!(sheet.pieces(), 1);
    sheet.check().unwrap();
    sheet.cut(&path, down);
    assert_eq!(sheet.pieces(), 2);
    sheet.check().unwrap();
    assert!((sheet.cloth.mass() - mass).abs() < 1e-5);
    // The same cut again finds nothing.
    assert_eq!(sheet.cut(&path, down), 0);
}

#[test]
fn a_thread_yields_and_keeps_a_part_of_the_stretch() {
    let foil = Material {
        yield_stretch: 0.1,
        hardening: 0.25,
        break_stretch: 1.0,
        yield_fold: f32::INFINITY,
    };
    // Up to the yield point it is elastic.
    assert_eq!(foil.flow(2.0, 2.0, 2.19), 2.0);
    // After it, both parts of the stretch grow: 0.35 = 0.1 + 0.25 · 0.2 + 0.2.
    let rest = foil.flow(2.0, 2.0, 2.7);
    assert!((rest - 2.4).abs() < 1e-6);
    // Less pull changes nothing more, and neither does the same pull again.
    assert_eq!(foil.flow(2.0, rest, 2.5), rest);
    assert!((foil.flow(2.0, rest, 2.7) - rest).abs() < 1e-6);
    // Many small steps end where one large step ends.
    let small = (0..=700).fold(2.0, |rest, i| foil.flow(2.0, rest, 2.0 + 0.001 * i as f32));
    assert!((small - rest).abs() < 1e-5);
    // Pushing it together works the same way.
    assert!(foil.flow(2.0, 2.0, 1.4) < 1.99);
    assert!(!foil.breaks(2.0, 3.99) && foil.breaks(2.0, 4.01));
}

#[test]
fn paper_holds_its_own_weight_and_tears_when_it_is_pulled() {
    let mut paper = curtain(17, 0.05, Material::elastic(0.15));
    for _ in 0..90 {
        paper.step(FRAME);
    }
    assert_eq!(paper.torn_edges(), 0);
    let (mass, held) = (paper.cloth.mass(), 8 * 17 + 8);
    let start = paper.cloth.positions[held];
    for i in 0..60 {
        let target = [start[0], start[1], start[2] + 0.02 * i as f32];
        paper.cloth.grab_patch(held, 0.12, target);
        paper.step(FRAME);
    }
    paper.cloth.release();
    assert!(paper.torn_edges() > 10);
    assert!((paper.cloth.mass() - mass).abs() < 1e-5);
    paper.check().unwrap();
}

#[test]
fn foil_keeps_the_shape_of_a_ball_and_cloth_does_not() {
    let height = |yield_stretch, yield_fold| {
        let mut cloth = Cloth::sheet(17, 17, 0.04, 0.1);
        cloth.positions.iter_mut().for_each(|x| x[1] = 0.33);
        cloth.floor = Some(0.0);
        cloth.bend_compliance = 1e-2;
        cloth.ball = Some(Ball {
            center: [0.0, 0.15, 0.0],
            radius: 0.16,
        });
        let material = Material {
            yield_stretch,
            hardening: 0.0,
            break_stretch: 1.0,
            yield_fold,
        };
        let mut sheet = TearingCloth::new(cloth, material);
        (0..120).for_each(|_| sheet.step(FRAME));
        sheet.cloth.ball = None;
        (0..120).for_each(|_| sheet.step(FRAME));
        sheet.cloth.positions[8 * 17 + 8][1]
    };
    let cloth = height(f32::INFINITY, f32::INFINITY);
    let foil = height(0.02, Material::fold(0.6));
    assert!(cloth < 0.05 && foil > 0.15, "cloth {cloth}, foil {foil}");
}

#[test]
fn nothing_explodes_with_the_largest_values_of_the_page() {
    // Softest and stiffest threads, that yield at once or never, and break at once or never.
    let mut worst = 0.0_f32;
    for (compliance, yield_stretch, break_stretch, angle, substeps) in [
        (0.0, 0.01, 0.02, 0.35, 1),
        (0.0, 0.01, 2.0, 0.35, 3),
        (1e-2, 0.01, 2.0, 3.1, 1),
        (1e-2, f32::INFINITY, 0.02, 0.35, 5),
        (1e-4, f32::INFINITY, 2.0, 0.35, 2),
    ] {
        let material = Material {
            yield_stretch,
            hardening: 0.1,
            break_stretch,
            yield_fold: Material::fold(angle),
        };
        let mut sheet = curtain(13, 0.05, material);
        sheet.cloth.stretch_compliance = compliance;
        sheet.cloth.bend_compliance = 1e-4;
        sheet.cloth.substeps = substeps;
        sheet.cloth.floor = Some(-1.0);
        let mass = sheet.cloth.mass();
        for i in 0..240 {
            // The hand jumps from one end of the picture to the other, and takes another place.
            if i < 120 {
                let side = if i % 7 < 3 { 2.0 } else { -2.0 };
                let target = [side, side, -side];
                sheet.cloth.grab_patch((i / 20) * 29 % 169, 0.1, target);
            } else {
                sheet.cloth.release();
            }
            sheet.step(FRAME / 4.0);
        }
        sheet.check().unwrap();
        assert!(is_finite(&sheet));
        assert!((sheet.cloth.mass() - mass).abs() < 1e-6);
        for _ in 0..120 {
            sheet.step(FRAME / 4.0);
        }
        worst = worst.max(sheet.kinetic_energy() / mass);
        let reach = sheet.cloth.positions.as_flattened().iter();
        assert!(reach.fold(0.0_f32, |m, x| m.max(x.abs())) < 20.0);
    }
    // A fall from the highest place of the hand gives 30 J for each kilogram.
    assert!(worst < 30.0, "{worst} J/kg");
}

#[test]
fn a_cut_sheet_of_paper_lands_without_tearing() {
    for quiet in [0, 80, 190] {
        let mut sheet = curtain(17, 0.025, Material::elastic(0.12));
        sheet.cloth.stretch_compliance = 1e-4;
        sheet.cloth.bend_compliance = 0.05;
        sheet.cloth.friction = 0.4;
        sheet.cloth.substeps = 8;
        sheet.cloth.self_collision = true;
        let lowest = |s: &TearingCloth| s.cloth.positions.iter().map(|x| x[1]).fold(9.0, f32::min);
        sheet.cloth.floor = Some(lowest(&sheet) - 0.15);
        for _ in 0..quiet {
            sheet.step(1.0 / 240.0);
        }
        let middle = 0.5 * (lowest(&sheet) + sheet.cloth.positions[0][1]);
        sheet.cut(
            &[[-1.0, middle + 0.03, 0.0], [1.0, middle - 0.03, 0.0]],
            [0.0, 0.0, 1.0],
        );
        let cut = sheet.torn_edges();
        assert_eq!(sheet.pieces(), 2);
        for _ in 0..240 {
            sheet.step(1.0 / 240.0);
        }
        assert_eq!(sheet.pieces(), 2, "cut after {quiet} steps");
        assert!(sheet.torn_edges() <= cut + 1, "cut after {quiet} steps");
    }
}
