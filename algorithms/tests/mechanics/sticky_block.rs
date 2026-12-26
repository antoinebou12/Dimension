use algorithms::mechanics::adhesion::NormalAdhesion;
use algorithms::mechanics::sticky_block::{Grip, StickyBlock};

/// Short threads: they hold best at 0.5 mm and break at 1.5 mm. `strongest` is in newtons per cell.
fn glue(strongest: f64) -> NormalAdhesion {
    NormalAdhesion::new(0.0005, 0.0015, strongest, 1.0).unwrap()
}

fn block(stiffness: f64, strongest: f64) -> StickyBlock {
    StickyBlock::new([7, 4, 7], 0.015, 1000.0, stiffness, glue(strongest)).unwrap()
}

/// Raises the gripper slowly to `height` and returns how many threads held in the end.
fn pull(block: &mut StickyBlock, height: f64, seconds: f64) -> usize {
    let frames = (60.0 * seconds) as usize;
    for frame in 1..=frames {
        let offset = [0.0, height * frame as f64 / frames as f64, 0.0];
        block.set_grip(Grip { offset, tilt: 0.0 });
        block.step(1.0 / 60.0);
    }
    block.holding()
}

#[test]
fn a_block_at_rest_stays_at_rest() {
    let mut block = block(300.0, 0.4);
    for _ in 0..240 {
        block.step(1.0 / 60.0);
    }
    assert_eq!(block.holding(), 49);
    // The gripper carries a part of the weight, and the plate the rest.
    assert!(block.force() <= 0.0 && block.force() > -4.0);
    let sides = block.points().iter().map(|p| p[0].abs());
    assert!(sides.fold(0.0, f64::max) < 0.0475);
}

#[test]
fn it_stretches_first_and_then_comes_off() {
    let mut block = block(40.0, 0.4);
    assert_eq!(pull(&mut block, 0.003, 1.0), 49);
    assert!(block.force() > 1.0, "{} N", block.force());
    assert_eq!(pull(&mut block, 0.06, 2.0), 0);
    let peak = block.peak();
    // It swings and calms down in the air. Nothing pulls at the plate any more.
    for _ in 0..180 {
        block.step(1.0 / 60.0);
    }
    assert_eq!(block.force(), 0.0);
    assert!(peak < block.strongest());
    let bottom = block.points()[24][1];
    assert!((bottom - 0.06).abs() < 0.01, "the block hangs at {bottom}");
}

#[test]
fn the_corners_let_go_first() {
    let mut block = block(40.0, 0.4);
    let mut height = 0.0;
    while block.holding() == 49 {
        height += 0.00005;
        block.set_grip(Grip {
            offset: [0.0, height, 0.0],
            tilt: 0.0,
        });
        block.step(1.0 / 240.0);
        assert!(height < 0.1);
    }
    for (i, bond) in block.bonds().iter().enumerate() {
        let corner = [0, 6, 42, 48].contains(&i);
        assert_eq!(bond.anchor.is_none(), corner, "point {i}");
    }
}

#[test]
fn a_stiff_block_holds_better_than_a_soft_one() {
    let peak = |stiffness: f64| {
        let mut block = block(stiffness, 0.4);
        assert_eq!(pull(&mut block, 0.02, 4.0), 0);
        block.peak() / block.strongest()
    };
    let (soft, stiff) = (peak(40.0), peak(2000.0));
    assert!(stiff > 1.15 * soft, "soft {soft}, stiff {stiff}");
    assert!(stiff < 1.1, "{stiff}");
}

#[test]
fn a_tilted_gripper_peels_with_less_force() {
    let mut straight = block(300.0, 0.4);
    pull(&mut straight, 0.09, 4.0);
    let mut tilted = block(300.0, 0.4);
    for frame in 1..=240 {
        let t = frame as f64 / 240.0;
        tilted.set_grip(Grip {
            offset: [0.0, 0.09 * t, 0.0],
            tilt: 0.6 * (3.0 * t).min(1.0),
        });
        tilted.step(1.0 / 60.0);
    }
    assert_eq!(tilted.holding(), 0);
    assert!(
        tilted.peak() < 0.8 * straight.peak(),
        "{} N and {} N",
        tilted.peak(),
        straight.peak()
    );
}

#[test]
fn it_sticks_again_when_pressed_on() {
    let mut block = block(300.0, 0.4);
    assert_eq!(pull(&mut block, 0.09, 3.0), 0);
    block.set_grip(Grip {
        offset: [0.01, -0.004, 0.0],
        tilt: 0.0,
    });
    for _ in 0..120 {
        block.step(1.0 / 60.0);
    }
    assert!(block.holding() >= 45, "{} threads", block.holding());
    assert!(block.force() < 0.0, "it presses");
}

#[test]
fn nothing_makes_it_explode() {
    for (stiffness, strongest) in [(1e7, 1e4), (1.0, 1e4), (1e7, 1e-3), (1.0, 1e-3)] {
        let mut block =
            StickyBlock::new([4, 3, 4], 0.02, 1000.0, stiffness, glue(strongest)).unwrap();
        for frame in 0..400 {
            // The gripper jumps from one end to the other.
            let side = if frame / 20 % 2 == 0 { 1.0 } else { -1.0 };
            block.set_grip(Grip {
                offset: [side, side, -side],
                tilt: 9.0 * side,
            });
            block.step(1.0);
        }
        for p in block.points() {
            assert!(
                p.iter().all(|x| x.abs() < 1.0),
                "{stiffness} {strongest}: {p:?}"
            );
        }
        assert!(block.peak().is_finite());
    }
    let mut block = block(100.0, 1.0);
    block.set_grip(Grip {
        offset: [f64::NAN; 3],
        tilt: 0.0,
    });
    block.step(f64::NAN);
    block.step(1.0 / 60.0);
    assert!(block.points().iter().flatten().all(|x| x.is_finite()));
}

#[test]
fn wrong_input_is_an_error() {
    assert!(StickyBlock::new([1, 4, 4], 0.01, 1000.0, 100.0, glue(1.0)).is_err());
    assert!(StickyBlock::new([4, 4, 4], 0.0, 1000.0, 100.0, glue(1.0)).is_err());
    assert!(StickyBlock::new([4, 4, 4], 0.01, 1000.0, -1.0, glue(1.0)).is_err());
}
